mod ambitos;
mod carga;
mod ordenes;

use crate::comando::{rechazos, Comando, Peticion, Resultado, Respuesta};
use crate::estado::{CambioVersion, Clase};
use crate::nucleo::{Nucleo, Paso};
use crate::proyeccion::ambito::Ambito;
use crate::proyeccion::batalla::{incorporacion, ticket, SCHEMA_VERSION};
use crate::proyeccion::ids::{self, parse_escuadra, parse_heroe};
use crate::proyeccion::{detalle_de_rechazo, referencia_creada};
use ambitos::{cambia_derechos, delta, derechos, es_jugador, foto, heroe_de_cuenta, plazas_de, reanudable, Entrega, Mesa, Reanuda, Sesion};
use base::{Punto, MS_POR_MINUTO};
use combate::cerco::horario_de_madrid;
use combate::ciclo::{Asignacion, Batalla, EscuadraDeSalida, EstadoBatalla, Instancia, MotivoSalida, SalidaBatalla, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use contrato::v1 as pb;
use pb::orden::Cuerpo;
use sha2::{Digest, Sha256};
use servidor::{ComandoSesion, Difusion, EstadoNucleo, FinDeSesion, PeticionAdmin, RelojCompartido, SesionId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant as Pared};
use carga::{utc_ms, Medidor};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

const ESPERA_MAXIMA_MS: i64 = 500;

pub const MUESTREO_VISTA_MS: i64 = 250;

const HUELLA_CADA: u64 = 512;

const FILA_DE_ENCARGOS: usize = 1024;

const ATRASO_QUE_AGRUPA: usize = 32;

struct Publicada {
    revision: u32,
    incorporacion: u32,
}

struct Conexion {
    sesion: SesionId,
    cliente: String,
    rol: pb::TipoCliente,
    moderador: bool,
    hola: pb::Hola,
    tx: mpsc::Sender<Difusion>,
    respuesta: oneshot::Sender<Result<pb::Bienvenida, pb::ErrorSesion>>,
}

enum Encargo {
    Pasos { pasos: Vec<Paso>, version: u64, huella: Option<[u8; 32]>, causante: Option<SesionId>, parado: bool },
    Conecta(Box<Conexion>),
    Vista { sesion: SesionId, vista: pb::CambiarVista },
    Frontera { sesion: SesionId, pedir: pb::PedirFrontera },
    Resultado { sesion: SesionId, difusion: Box<Difusion>, recibida: Option<Pared>, tipo: Option<String> },
    Desconecta(SesionId),
    AvisoDeReloj,
    Replica(Box<Nucleo>),
}

enum AvisoDeRepartidor {
    Vistas,
    Separado(usize),
}

struct Ficha {
    cliente: String,
    rol: pb::TipoCliente,
    moderador: bool,
    repartidor: usize,
    tx: mpsc::WeakSender<Difusion>,
}

struct Fila {
    tx: mpsc::Sender<Encargo>,
    hilo: std::thread::JoinHandle<()>,
    recuperar: bool,
    pendientes: VecDeque<Encargo>,
}

struct Principal {
    nucleo: Nucleo,
    reloj: RelojCompartido,
    repartidores: Vec<Fila>,
    cuantos: usize,
    tx_avisos: mpsc::UnboundedSender<AvisoDeRepartidor>,
    centralita: Option<servidor::Centralita>,
    con_vistas: Arc<AtomicUsize>,
    sesiones: BTreeMap<SesionId, Ficha>,
    por_cliente: BTreeMap<String, SesionId>,
    presentes: BTreeMap<SesionId, String>,
    carga: Medidor,
    tandas: u64,
    pone_la_hora: bool,
    hora_mirada: Option<Pared>,
}

struct Repartidor {
    indice: usize,
    desfase: i64,
    nucleo: Nucleo,
    reloj: RelojCompartido,
    mesa: Mesa,
    publicadas: BTreeMap<u64, Publicada>,
    entregada: u64,
    proxima_vista: base::Instante,
    minutos: i64,
    carga: carga::Parte,
    avisos: mpsc::UnboundedSender<AvisoDeRepartidor>,
    con_vistas: Arc<AtomicUsize>,
    centralita: Option<servidor::Centralita>,
    tiene_vistas: bool,
    separado: bool,
    aplazados: Vec<Encargo>,
}

fn siguiente_muestreo(t: base::Instante, desfase: i64) -> base::Instante {
    ((t - desfase).div_euclid(MUESTREO_VISTA_MS) + 1) * MUESTREO_VISTA_MS + desfase
}

fn desfase(indice: usize, cuantos: usize) -> i64 {
    indice as i64 * MUESTREO_VISTA_MS / cuantos as i64
}

fn cuantos_repartidores() -> usize {
    let pedidos = std::env::var("BRONZEAGE_REPARTIDORES").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|&n| n > 0);
    pedidos.map_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 8), |n| n.min(64))
}

pub fn lanzar(nucleo: Nucleo, reloj: RelojCompartido, rx: mpsc::Receiver<ComandoSesion>) -> JoinHandle<std::io::Result<Nucleo>> {
    lanzar_con_red(nucleo, reloj, rx, None, None)
}

pub fn lanzar_con_red(mut nucleo: Nucleo, reloj: RelojCompartido, rx: mpsc::Receiver<ComandoSesion>, red: Option<std::sync::Arc<servidor::MetricasRed>>, centralita: Option<servidor::Centralita>) -> JoinHandle<std::io::Result<Nucleo>> {
    nucleo.conectar_reloj(reloj.clone());
    nucleo.seguir_pertenencias();
    let pone_la_hora = nucleo.carpeta().is_some();
    let historial = nucleo.carpeta().and_then(|d| d.parent()).map(|p| p.join(carga::HISTORIAL_DE_CARGA));
    let cuantos = cuantos_repartidores();
    let carga = Medidor::nuevo(red, historial, cuantos);
    let (tx_avisos, avisos) = mpsc::unbounded_channel();
    let con_vistas = Arc::new(AtomicUsize::new(0));
    let mut principal = Principal { nucleo, reloj, repartidores: Vec::new(), cuantos, tx_avisos, centralita, con_vistas, sesiones: BTreeMap::new(), por_cliente: BTreeMap::new(), presentes: BTreeMap::new(), carga, tandas: 0, pone_la_hora, hora_mirada: None };
    let dentro: Vec<String> = principal.nucleo.heroes().filter(|h| !h.sintetico && !h.heroe.presencia.fuera()).map(|h| h.cuenta.clone()).collect();
    for cuenta in dentro {
        principal.presencia(&cuenta, false);
    }
    principal.nucleo.publicar_pasos(true);
    principal.repartidores = (0..cuantos).map(|i| principal.nueva_fila(i)).collect();
    tokio::task::spawn_blocking(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().expect("el runtime del actor");
        rt.block_on(principal.correr(rx, avisos))
    })
}

fn depositar(tx: &mpsc::Sender<Difusion>, d: Difusion) -> bool {
    tx.try_send(d).is_ok()
}

impl Principal {
    async fn correr(mut self, mut rx: mpsc::Receiver<ComandoSesion>, mut avisos: mpsc::UnboundedReceiver<AvisoDeRepartidor>) -> std::io::Result<Nucleo> {
        loop {
            let espera = Duration::from_millis(self.espera_ms() as u64);
            tokio::select! {
                c = rx.recv() => match c {
                    Some(c) => {
                        self.carga.fila(rx.len() + 1);
                        let inicio = self.carga.inicio();
                        self.manejar(c, inicio).await;
                        self.carga.ocupado(inicio);
                    }
                    None => break,
                },
                Some(a) = avisos.recv() => {
                    if let AvisoDeRepartidor::Separado(i) = a {
                        self.rehacer(i);
                    }
                }
                _ = tokio::time::sleep(espera) => {}
            }
            let inicio = self.carga.inicio();
            self.avanzar();
            for i in 0..self.repartidores.len() { self.recuperar_fila(i); }
            self.carga.ocupado(inicio);
            if let Some(l) = self.carga.cerrar_si_toca() {
                println!("{l}");
            }
        }
        self.avanzar();
        for fila in std::mem::take(&mut self.repartidores) {
            drop(fila.tx);
            if fila.hilo.join().is_err() { eprintln!("sesiones: repartidor caído al apagar"); }
        }
        self.nucleo.publicar_pasos(false);
        self.nucleo.apagar()?;
        Ok(self.nucleo)
    }

    fn espera_ms(&self) -> i64 {
        let (ahora, cuantos) = (self.nucleo.ahora(), self.repartidores.len());
        let muestreos = (0..cuantos).filter(|_| self.con_vistas.load(Ordering::Relaxed) > 0).map(|i| siguiente_muestreo(ahora, desfase(i, cuantos)));
        let Some(t) = self.nucleo.proximo_instante().into_iter().chain(muestreos).min() else { return ESPERA_MAXIMA_MS };
        let ms = self.reloj.con(|r, pared| {
            if r.pausado() || r.factor_milesimas() == 0 {
                None
            } else {
                Some(r.pared_de(t).map_or(0, |w| w - pared))
            }
        });
        ms.map_or(ESPERA_MAXIMA_MS, |m| m.clamp(1, ESPERA_MAXIMA_MS))
    }

    fn avanzar(&mut self) {
        let inicio = self.carga.inicio_detalle();
        self.nucleo.pulso();
        self.ajustar_hora();
        self.carga.fase("mundo", inicio);
        self.publicar(None);
    }

    fn ajustar_hora(&mut self) {
        let a_su_ritmo = self.reloj.con(|r, _| !r.pausado() && r.factor_milesimas() == 1000);
        if !self.pone_la_hora || !a_su_ritmo || self.hora_mirada.is_some_and(|m| m.elapsed() < Duration::from_secs(60)) {
            return;
        }
        self.hora_mirada = Some(Pared::now());
        let utc = utc_ms();
        let desfase = utc + horario_de_madrid(utc) - self.reloj.mundo_ahora();
        if (desfase - self.nucleo.estado().desfase_local).abs() >= MS_POR_MINUTO {
            self.nucleo.aplicar(Peticion::nueva("servidor", &format!("hora:{utc}"), Comando::AjustarHora { desfase }).de_admin());
        }
    }

    fn nueva_fila(&self, indice: usize) -> Fila {
        let (tx, encargos) = mpsc::channel(FILA_DE_ENCARGOS);
        let r = self.nuevo_repartidor(indice);
        let hilo = std::thread::Builder::new().name(format!("repartidor-{indice}")).spawn(move || r.correr(encargos)).expect("el hilo del repartidor");
        Fila { tx, hilo, recuperar: false, pendientes: VecDeque::new() }
    }

    fn nuevo_repartidor(&self, indice: usize) -> Repartidor {
        let n = self.nucleo.replica();
        let desfase = desfase(indice, self.cuantos);
        let (entregada, proxima_vista, minutos) = (n.version(), siguiente_muestreo(n.ahora(), desfase), n.minutos_dados());
        Repartidor {
            indice,
            desfase,
            nucleo: n,
            reloj: self.reloj.clone(),
            mesa: Mesa::default(),
            publicadas: BTreeMap::new(),
            entregada,
            proxima_vista,
            minutos,
            carga: self.carga.parte(indice),
            avisos: self.tx_avisos.clone(),
            con_vistas: self.con_vistas.clone(),
            centralita: self.centralita.clone(),
            tiene_vistas: false,
            separado: false,
            aplazados: Vec::new(),
        }
    }

    fn reiniciar(&mut self, i: usize) {
        eprintln!("sesiones: se reinicia el repartidor {i} en la versión {}", self.nucleo.version());
        self.repartidores[i] = self.nueva_fila(i);
        self.carga.rehecha();
    }

    fn recuperar_fila(&mut self, i: usize) {
        let fila = &mut self.repartidores[i];
        if fila.tx.is_closed() {
            self.reiniciar(i);
            return;
        }
        if !fila.recuperar || fila.tx.capacity() <= fila.pendientes.len().max(FILA_DE_ENCARGOS / 2) {
            return;
        }
        let replica = Encargo::Replica(Box::new(self.nucleo.replica()));
        let enviados = fila.tx.try_send(replica).is_ok() && fila.pendientes.drain(..).all(|e| fila.tx.try_send(e).is_ok());
        fila.recuperar = false;
        if enviados {
            self.carga.rehecha();
        } else {
            self.reiniciar(i);
        }
    }

    fn encargar(&mut self, i: usize, e: Encargo) {
        let fila = &mut self.repartidores[i];
        let e = if fila.recuperar {
            e
        } else {
            match fila.tx.try_send(e) {
                Ok(()) => return,
                Err(mpsc::error::TrySendError::Closed(e)) => {
                    self.reiniciar(i);
                    if matches!(e, Encargo::Conecta(_)) {
                        self.repartidores[i].tx.try_send(e).ok();
                    }
                    return;
                }
                Err(mpsc::error::TrySendError::Full(e)) => {
                    fila.recuperar = true;
                    e
                }
            }
        };
        if !matches!(e, Encargo::Pasos { .. } | Encargo::Replica(_)) {
            if fila.pendientes.len() >= FILA_DE_ENCARGOS - 1 {
                self.reiniciar(i);
            } else {
                fila.pendientes.push_back(e);
            }
        }
    }

    fn publicar(&mut self, causante: Option<SesionId>) {
        let pasos = self.nucleo.tomar_pasos();
        let suyo = causante.and_then(|s| self.sesiones.get(&s)).map(|f| f.repartidor);
        if pasos.is_empty() && suyo.is_none() {
            return;
        }
        let version = self.nucleo.version();
        self.tandas += u64::from(!pasos.is_empty());
        let huella = (!pasos.is_empty() && self.tandas.is_multiple_of(HUELLA_CADA)).then(|| self.nucleo.hash_estado());
        let parado = self.reloj.con(|r, _| r.pausado() || r.factor_milesimas() == 0);
        for i in 0..self.repartidores.len() {
            let causante = causante.filter(|_| suyo == Some(i));
            if !pasos.is_empty() || causante.is_some() {
                self.encargar(i, Encargo::Pasos { pasos: pasos.clone(), version, huella, causante, parado });
            }
        }
    }

    fn rehacer(&mut self, repartidor: usize) {
        eprintln!("sesiones: la réplica del repartidor {repartidor} se separó del núcleo; se rehace en la versión {} y sus sesiones reciben foto", self.nucleo.version());
        self.publicar(None);
        self.carga.rehecha();
        self.encargar(repartidor, Encargo::Replica(Box::new(self.nucleo.replica())));
    }

    fn ficha(&self, sesion: SesionId) -> Option<&Ficha> {
        self.sesiones.get(&sesion).filter(|f| f.tx.upgrade().is_some())
    }

    // shortcut: la sesión se queda en su repartidor aunque su héroe cambie después de Facción, moverla si una medida dice que pesa.
    fn repartidor_de(&self, cliente: &str, rol: pb::TipoCliente) -> usize {
        let faccion = es_jugador(rol).then(|| heroe_de_cuenta(&self.nucleo, cliente)).flatten().and_then(|h| self.nucleo.heroe(h)).and_then(|h| h.faccion);
        let clave = faccion.map_or_else(
            || {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                cliente.hash(&mut h);
                h.finish()
            },
            u64::from,
        );
        (clave % self.repartidores.len() as u64) as usize
    }

    async fn manejar(&mut self, c: ComandoSesion, recibida: Option<Pared>) {
        match c {
            ComandoSesion::Conecta { sesion, identidad, hola, difusion, respuesta } => self.conecta(sesion, identidad, hola, difusion, respuesta),
            ComandoSesion::Orden { sesion, orden } => self.orden(sesion, orden, recibida),
            ComandoSesion::Vista { sesion, vista } => {
                if let Some(f) = self.sesiones.get(&sesion) {
                    self.encargar(f.repartidor, Encargo::Vista { sesion, vista });
                }
            }
            ComandoSesion::Frontera { sesion, pedir } => {
                if let Some(f) = self.sesiones.get(&sesion) {
                    self.encargar(f.repartidor, Encargo::Frontera { sesion, pedir });
                }
            }
            ComandoSesion::Batalla { sesion, mensaje } => self.batalla(sesion, mensaje),
            ComandoSesion::Cronica { sesion, pedir } => {
                let Some(tx) = self.sesiones.get(&sesion).and_then(|f| f.tx.upgrade()) else { return };
                let runtime = tokio::runtime::Handle::current();
                self.nucleo.pedir_cronica(pedir, Box::new(move |c| {
                    if let Err(mpsc::error::TrySendError::Full(d)) = tx.try_send(Difusion::Cronica(c)) {
                        runtime.spawn(async move { tx.send(d).await.ok(); });
                    }
                }));
            }
            ComandoSesion::Desconecta { sesion, fin } => {
                if let Some(f) = self.sesiones.remove(&sesion) {
                    if self.por_cliente.get(&f.cliente) == Some(&sesion) {
                        self.por_cliente.remove(&f.cliente);
                    }
                    self.encargar(f.repartidor, Encargo::Desconecta(sesion));
                }
                if let Some(cuenta) = self.presentes.remove(&sesion) {
                    if let FinDeSesion::Reemplazada(nueva) = fin {
                        self.presentes.insert(nueva, cuenta);
                    } else if fin == FinDeSesion::Cierre && !self.presentes.values().any(|c| *c == cuenta) {
                        self.presencia(&cuenta, false);
                    }
                }
            }
            ComandoSesion::Admin(PeticionAdmin::Estado { respuesta }) => {
                respuesta.send(EstadoNucleo { version: self.nucleo.version(), instante: self.nucleo.ahora() }).ok();
            }
            ComandoSesion::Admin(PeticionAdmin::Respaldo { destino, respuesta, continuar }) => {
                let r = self.nucleo.respaldar(&destino).map(|()| EstadoNucleo { version: self.nucleo.version(), instante: self.nucleo.ahora() });
                if respuesta.send(r).is_ok() {
                    continuar.await.ok();
                }
            }
            ComandoSesion::Admin(PeticionAdmin::MisionesUnicas { respuesta }) => {
                respuesta.send(self.nucleo.estado().misiones.catalogo.a_json().to_string()).ok();
            }
            ComandoSesion::Admin(PeticionAdmin::Carga { activo, detalle, respuesta }) => {
                self.carga.fijar(activo, detalle);
                respuesta.send(self.carga.estado().to_string()).ok();
            }
        }
    }

    fn conecta(&mut self, sesion: SesionId, identidad: servidor::Identidad, hola: pb::Hola, difusion: mpsc::Sender<Difusion>, respuesta: oneshot::Sender<Result<pb::Bienvenida, pb::ErrorSesion>>) {
        if hola.mundo_hash_conocido.as_deref().is_some_and(|h| h != self.nucleo.mundo_hash()) {
            let e = pb::ErrorSesion { codigo: "mundo_distinto".into(), mensaje: "el hash del mundo cambió".into(), fatal: true };
            respuesta.send(Err(e)).ok();
            return;
        }
        let (cliente, rol, moderador) = (identidad.cliente_id, hola.cliente(), identidad.rol == servidor::RolTecnico::Moderador);
        self.nucleo.pulso();
        if let Some((vieja, f)) = self.por_cliente.insert(cliente.clone(), sesion).and_then(|vieja| Some((vieja, self.sesiones.remove(&vieja)?))) {
            self.encargar(f.repartidor, Encargo::Desconecta(vieja));
        }
        let repartidor = self.repartidor_de(&cliente, rol);
        self.sesiones.insert(sesion, Ficha { cliente: cliente.clone(), rol, moderador, repartidor, tx: difusion.downgrade() });
        if es_jugador(rol) {
            self.presentes.insert(sesion, cliente.clone());
            self.presencia(&cliente, true);
        }
        self.publicar(None);
        self.encargar(repartidor, Encargo::Conecta(Box::new(Conexion { sesion, cliente, rol, moderador, hola, tx: difusion, respuesta })));
    }

    fn presencia(&mut self, cuenta: &str, conecta: bool) {
        let Some(heroe) = self.nucleo.heroe_de_cuenta(cuenta).map(|h| h.heroe.id) else { return };
        let (comando, que) = if conecta { (Comando::Conectarse { heroe }, "conecta") } else { (Comando::Desconectarse { heroe }, "desconecta") };
        let id = format!("presencia:{que}:v{}", self.nucleo.version());
        self.nucleo.aplicar(Peticion::nueva(cuenta, &id, comando));
    }

    fn orden(&mut self, sesion: SesionId, orden: pb::Orden, recibida: Option<Pared>) {
        let Some(f) = self.ficha(sesion) else { return };
        let (cliente, admin, moderador, bot, repartidor) = (f.cliente.clone(), f.rol == pb::TipoCliente::ClienteAdminWeb, f.moderador, f.rol == pb::TipoCliente::ClienteBot, f.repartidor);
        let servidor_de_batalla = f.rol == pb::TipoCliente::ClienteServidorBatalla;
        let tipo = self.carga.detalle().then(|| carga::tipo_de_orden(&orden.cuerpo));
        let id = orden.peticion_id.clone();
        let traducida = if moderador {
            Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el moderador ve la partida y no da órdenes", self.nucleo.version()))
        } else if servidor_de_batalla {
            Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el servidor de batalla arbitra y no da órdenes", self.nucleo.version()))
        } else if let Some(r) = self.nucleo.duplicada(&cliente, &id) {
            Err(r)
        } else {
            ordenes::traducir(&self.nucleo, &orden, &cliente, admin, bot)
        };
        let respuesta = match traducida {
            Ok(p) => {
                let fase = self.carga.inicio_detalle();
                let r = self.nucleo.aplicar(p);
                self.carga.fase("aplicar órdenes", fase);
                self.publicar(Some(sesion));
                r
            }
            Err(r) => r,
        };
        if let (Some(tipo), Resultado::Rechazada { codigo, .. }) = (&tipo, &respuesta.resultado) {
            self.carga.rechazo(tipo, codigo);
        }
        let cambio_de_reloj = respuesta.aceptada() && matches!(orden.cuerpo, Some(Cuerpo::ControlarReloj(_)));
        let difusion = Difusion::Resultado(resultado_orden(&id, &respuesta, &|b| self.nucleo.uuid_de_batalla(b)));
        self.encargar(repartidor, Encargo::Resultado { sesion, difusion: Box::new(difusion), recibida, tipo });
        if cambio_de_reloj {
            for i in 0..self.repartidores.len() {
                self.encargar(i, Encargo::AvisoDeReloj);
            }
        }
    }

    fn batalla(&mut self, sesion: SesionId, mensaje: pb::MensajeDeServidorDeBatalla) {
        let Some(f) = self.ficha(sesion) else { return };
        let (servidor, repartidor) = (f.cliente.clone(), f.repartidor);
        let envio_id = mensaje.envio_id;
        let (nombre, battle_id) = identificar(&mensaje);
        let respuesta = match self.traducir_batalla(mensaje) {
            Ok((peticion_id, comando)) => {
                let r = self.nucleo.aplicar(Peticion::de_servidor_de_batalla(&servidor, &peticion_id, comando));
                self.publicar(Some(sesion));
                r
            }
            Err(r) => r,
        };
        let (resultado, rechazo) = resultado_y_rechazo(&respuesta);
        let acuse = pb::AcuseBatalla { envio_id, mensaje: nombre.into(), battle_id, resultado: resultado as i32, rechazo };
        let difusion = Difusion::Batalla(pb::MensajeParaServidorDeBatalla { cuerpo: Some(pb::mensaje_para_servidor_de_batalla::Cuerpo::Acuse(acuse)) });
        self.encargar(repartidor, Encargo::Resultado { sesion, difusion: Box::new(difusion), recibida: None, tipo: None });
    }

    fn traducir_batalla(&self, m: pb::MensajeDeServidorDeBatalla) -> Result<(String, Comando), Respuesta> {
        use pb::mensaje_de_servidor_de_batalla::Cuerpo;
        let v = self.nucleo.version();
        let invalido = |texto: &str| Respuesta::rechazo(rechazos::BATALLA_INVALIDA, texto, v);
        let batalla = |uuid: &str| self.nucleo.id_de_batalla(uuid).ok_or_else(|| Respuesta::rechazo(rechazos::BATALLA_NO_EXISTE, uuid, v));
        let heroe = |id: &str| parse_heroe(id).ok_or_else(|| invalido(&format!("héroe desconocido: {id}")));
        let escuadra = |id: &str| parse_escuadra(id).ok_or_else(|| invalido(&format!("escuadra desconocida: {id}")));
        let lado = |l: i32| match pb::LadoId::try_from(l) {
            Ok(pb::LadoId::Atacante) => Ok(Lado::Atacante),
            Ok(pb::LadoId::Defensor) => Ok(Lado::Defensor),
            _ => Err(invalido("lado desconocido")),
        };
        let tokens = |ts: Vec<pb::TokenParticipante>| ts.into_iter().map(|t| Ok(Token { heroe: heroe(&t.heroe_id)?, token: t.token, expira_en: t.expira_en_ms })).collect::<Result<Vec<_>, Respuesta>>();
        let version_de_esquema = |n: u32| if n == SCHEMA_VERSION { Ok(()) } else { Err(invalido(&format!("schemaVersion {n}: se esperaba {SCHEMA_VERSION}"))) };
        Ok(match m.cuerpo.ok_or_else(|| invalido("mensaje de batalla vacío"))? {
            Cuerpo::Asignacion(a) => {
                version_de_esquema(a.schema_version)?;
                let instancia = a.instancia.ok_or_else(|| invalido("la asignación no trae instancia"))?;
                let instancia = Instancia { host: instancia.host, puerto: u16::try_from(instancia.puerto).map_err(|_| invalido("puerto fuera de rango"))?, protocolo: instancia.protocolo };
                let id = batalla(&a.battle_id)?;
                let peticion = format!("asignacion:{}:{}", a.battle_id, a.intento_asignacion_id);
                let asignacion = Asignacion { intento: a.intento_asignacion_id, servidor: String::new(), revision: a.ticket_revision, instancia, tokens: tokens(a.tokens_participante)? };
                (peticion, Comando::RegistrarAsignacion { batalla: id, asignacion })
            }
            Cuerpo::Tokens(t) => {
                version_de_esquema(t.schema_version)?;
                let huella = t.tokens_participante.iter().fold(Sha256::new(), |h, k| h.chain_update(k.heroe_id.as_bytes()).chain_update(k.token.as_bytes()).chain_update(k.expira_en_ms.to_le_bytes()));
                let peticion = format!("tokens:{}:{}:{}", t.battle_id, t.intento_asignacion_id, crate::hex(&huella.finalize().into()));
                (peticion, Comando::RegistrarTokens { batalla: batalla(&t.battle_id)?, intento: t.intento_asignacion_id, tokens: tokens(t.tokens_participante)? })
            }
            Cuerpo::Inicio(i) => {
                version_de_esquema(i.schema_version)?;
                (format!("inicio:{}:{}:{}", i.battle_id, i.intento_asignacion_id, i.ticket_revision), Comando::ConfirmarInicio { batalla: batalla(&i.battle_id)?, intento: i.intento_asignacion_id, revision: i.ticket_revision })
            }
            Cuerpo::Salida(s) => {
                version_de_esquema(s.schema_version)?;
                let motivo = match pb::MotivoSalida::try_from(s.motivo) {
                    Ok(pb::MotivoSalida::SalidaNoConectado) => MotivoSalida::NoConectado,
                    Ok(pb::MotivoSalida::SalidaEliminado) => MotivoSalida::Eliminado,
                    Ok(pb::MotivoSalida::SalidaAbandono) => MotivoSalida::Abandono,
                    Ok(pb::MotivoSalida::SalidaDesconexion) => MotivoSalida::Desconexion,
                    _ => return Err(invalido("motivo de salida desconocido")),
                };
                let escuadras = s.escuadras.into_iter().map(|e| Ok(EscuadraDeSalida { escuadra: escuadra(&e.squad_id)?, supervivientes: i64::from(e.supervivientes), muertos: i64::from(e.muertos) })).collect::<Result<Vec<_>, Respuesta>>()?;
                let peticion = format!("salida:{}:{}", s.battle_id, s.heroe_id);
                let salida = SalidaBatalla { intento: s.intento_asignacion_id, revision: s.ticket_revision, heroe: heroe(&s.heroe_id)?, motivo, derrotado: s.derrotado, escuadras };
                (peticion, Comando::RegistrarSalida { batalla: batalla(&s.battle_id)?, salida })
            }
            Cuerpo::Resultado(r) => {
                version_de_esquema(r.schema_version)?;
                let razon = match pb::RazonVictoria::try_from(r.razon) {
                    Ok(pb::RazonVictoria::ObjetivosCapturados) => Razon::ObjetivosCapturados,
                    Ok(pb::RazonVictoria::Aniquilacion) => Razon::Aniquilacion,
                    Ok(pb::RazonVictoria::TiempoAgotado) => Razon::TiempoAgotado,
                    Ok(pb::RazonVictoria::Rendicion) => Razon::Rendicion,
                    Ok(pb::RazonVictoria::TodosAsegurados) => Razon::TodosAsegurados,
                    _ => return Err(invalido("razón de victoria desconocida")),
                };
                let objetivos = r.objetivos.into_iter().map(|o| Ok((o.objetivo_id, o.capturado_por.map(lado).transpose()?))).collect::<Result<Vec<_>, Respuesta>>()?;
                let por_escuadra = r
                    .por_escuadra
                    .into_iter()
                    .map(|e| Ok(ResultadoEscuadra { escuadra: escuadra(&e.squad_id)?, desplegados: i64::from(e.desplegados), supervivientes_al_cierre: i64::from(e.supervivientes_al_cierre), muertos: i64::from(e.muertos) }))
                    .collect::<Result<Vec<_>, Respuesta>>()?;
                let por_heroe = r
                    .por_heroe
                    .into_iter()
                    .map(|h| Ok(ResultadoHeroe { heroe: heroe(&h.heroe_id)?, participo: h.participo, sobrevivio_al_cierre: h.sobrevivio_al_cierre, derrotado: h.derrotado }))
                    .collect::<Result<Vec<_>, Respuesta>>()?;
                let peticion = format!("resultado:{}:{}", r.battle_id, r.result_id);
                let resultado = ResultadoDeBatalla {
                    resultado_id: r.result_id,
                    revision: r.ticket_revision,
                    intento: r.intento_asignacion_id,
                    inicio: r.inicio_ms,
                    fin: r.fin_ms,
                    ganador: if r.empate { Lado::Atacante } else { lado(r.ganador)? },
                    razon,
                    objetivos,
                    por_escuadra,
                    por_heroe,
                    version_servidor: r.version_servidor,
                    carros_perdidos: r.carros_perdidos,
                    empate: r.empate,
                };
                (peticion, Comando::AplicarResultado { batalla: batalla(&r.battle_id)?, resultado })
            }
        })
    }
}

impl Drop for Repartidor {
    fn drop(&mut self) {
        if self.tiene_vistas { self.con_vistas.fetch_sub(1, Ordering::Relaxed); }
    }
}

impl Repartidor {
    fn correr(mut self, mut encargos: mpsc::Receiver<Encargo>) {
        self.publicar_batallas();
        while let Some(e) = encargos.blocking_recv() {
            let inicio = self.carga.inicio();
            if encargos.len() < ATRASO_QUE_AGRUPA {
                self.atender(e);
            } else {
                let tanda = std::iter::once(e).chain(std::iter::from_fn(|| encargos.try_recv().ok()).take(FILA_DE_ENCARGOS)).collect();
                self.atender_agrupados(tanda);
            }
            self.carga.descartadas(self.mesa.tomar_descartadas());
            self.carga.sesiones(self.mesa.cuantas(), self.mesa.vistas_abiertas());
            let tiene = self.mesa.hay_vistas();
            if tiene != self.tiene_vistas {
                self.tiene_vistas = tiene;
                if tiene {
                    self.con_vistas.fetch_add(1, Ordering::Relaxed);
                } else {
                    self.con_vistas.fetch_sub(1, Ordering::Relaxed);
                }
                self.avisos.send(AvisoDeRepartidor::Vistas).ok();
            }
            self.carga.ocupado(inicio);
        }
    }

    fn atender_agrupados(&mut self, tanda: Vec<Encargo>) {
        let mut por_repartir: Option<(BTreeSet<SesionId>, bool)> = None;
        let mut resultados = Vec::new();
        for e in tanda {
            match e {
                Encargo::Pasos { pasos, version, huella, causante, parado } if !self.separado => {
                    if self.repetir(pasos, version, huella) {
                        let (causantes, ultimo) = por_repartir.get_or_insert_default();
                        causantes.extend(causante);
                        *ultimo = parado;
                    } else {
                        por_repartir = None;
                    }
                }
                Encargo::Resultado { .. } if por_repartir.is_some() => resultados.push(e),
                e => {
                    self.repartir_agrupados(por_repartir.take(), &mut resultados);
                    self.atender(e);
                }
            }
        }
        self.repartir_agrupados(por_repartir, &mut resultados);
    }

    fn repartir_agrupados(&mut self, por_repartir: Option<(BTreeSet<SesionId>, bool)>, resultados: &mut Vec<Encargo>) {
        if let Some((causantes, parado)) = por_repartir {
            self.distribuir(&causantes, parado);
        }
        for e in resultados.drain(..) {
            self.atender(e);
        }
    }

    fn repetir(&mut self, pasos: Vec<Paso>, version: u64, huella: Option<[u8; 32]>) -> bool {
        let fase = self.carga.inicio_detalle();
        let repetir = std::panic::AssertUnwindSafe(|| pasos.into_iter().all(|p| self.nucleo.seguir(p).is_none_or(|r| r.aceptada())));
        let repetidos = std::panic::catch_unwind(repetir).unwrap_or(false);
        let igual = repetidos && self.nucleo.version() == version && huella.is_none_or(|h| h == self.nucleo.hash_estado());
        self.carga.fase("repetir", fase);
        if !igual {
            self.separado = true;
            self.avisos.send(AvisoDeRepartidor::Separado(self.indice)).ok();
        }
        igual
    }

    fn atender(&mut self, e: Encargo) {
        if self.separado && !matches!(e, Encargo::Pasos { .. } | Encargo::Replica(_)) {
            return self.aplazados.push(e);
        }
        match e {
            Encargo::Pasos { pasos, version, huella, causante, parado } => {
                if !self.separado && self.repetir(pasos, version, huella) {
                    self.distribuir(&causante.into_iter().collect(), parado);
                }
            }
            Encargo::Conecta(c) => self.conecta(*c),
            Encargo::Vista { sesion, vista } => self.vista(sesion, vista),
            Encargo::Frontera { sesion, pedir } => {
                if let Some(s) = self.mesa.get(sesion) {
                    if let Some(f) = s.heroe.and_then(|h| self.nucleo.frontera_prevista(h, pedir)) {
                        depositar(&s.tx, Difusion::Frontera(f));
                    }
                }
            }
            Encargo::Resultado { sesion, difusion, recibida, tipo } => {
                if self.mesa.get(sesion).is_some_and(|s| !depositar(&s.tx, *difusion)) {
                    self.mesa.quitar(sesion);
                }
                self.carga.orden(recibida, tipo);
            }
            Encargo::Desconecta(sesion) => {
                self.mesa.quitar(sesion);
                self.centralita.iter().for_each(|c| c.ficha(sesion, None));
            }
            Encargo::AvisoDeReloj => self.avisar_reloj(),
            Encargo::Replica(n) => {
                self.nucleo = *n;
                self.separado = false;
                let mut envios = Vec::new();
                for id in self.mesa.ids() {
                    self.mesa.sincronizar(&self.nucleo, id, true, &mut envios);
                }
                (self.entregada, self.minutos) = (self.nucleo.version(), self.nucleo.minutos_dados());
                self.mesa.entregar(envios);
                self.fichas_de_chat(None);
                self.publicadas.clear();
                self.publicar_batallas();
                for e in std::mem::take(&mut self.aplazados) {
                    self.atender(e);
                }
            }
        }
    }

    fn fichas_de_chat(&mut self, solo: Option<SesionId>) {
        if let Some(c) = &self.centralita {
            self.mesa.fichas_de_chat(&self.nucleo, c, solo);
        }
    }

    fn avisar(&mut self, sesion: SesionId, codigo: &str, mensaje: String) {
        let Some(s) = self.mesa.get(sesion) else { return };
        if !depositar(&s.tx, Difusion::Aviso(pb::Aviso { codigo: codigo.into(), mensaje, reloj: None })) {
            self.mesa.quitar(sesion);
        }
    }

    fn conecta(&mut self, Conexion { sesion, cliente, rol, moderador, hola, tx, respuesta }: Conexion) {
        let v = self.nucleo.version();
        let servidor_de_batalla = (rol == pb::TipoCliente::ClienteServidorBatalla).then(|| cliente.clone());
        let mut s = Sesion::nueva(&self.nucleo, cliente, rol, tx.clone());
        s.moderador = moderador;
        let derechos = derechos(&self.nucleo, &s);
        let mut reanudan: BTreeMap<Ambito, u64> = BTreeMap::new();
        for &a in &derechos {
            let clave = a.clave(&|b| self.nucleo.uuid_de_batalla(b));
            let ki = hola.versiones_interiores_conocidas.get(&clave).copied().unwrap_or(0);
            let k = hola.versiones_conocidas.get(&clave).copied().filter(|&k| reanudable(&self.nucleo, a, k, ki));
            s.abiertos.insert(a, k.unwrap_or(v));
            reanudan.extend(k.map(|k| (a, k)));
        }
        let heroe = s.heroe.and_then(|h| self.nucleo.heroe(h));
        let (heroe_id, faccion_id) = (heroe.map(|h| ids::heroe(h.heroe.id)), heroe.and_then(|h| h.faccion).map(ids::faccion));
        let campamentos = if heroe.is_none() && es_jugador(rol) { self.campamentos_para_elegir() } else { Vec::new() };
        self.mesa.insertar(sesion, s);
        self.fichas_de_chat(Some(sesion));
        let oido = hola.versiones_conocidas.values().copied().max().unwrap_or(0);
        let mut cubos = match reanudan.values().min() {
            Some(&k) => self.mesa.repartir(&self.nucleo, self.nucleo.cambios_desde(k).into_iter().flatten(), Some(Reanuda { sesion, oido })),
            None => BTreeMap::new(),
        };
        for &a in reanudan.keys() {
            let plazas: Vec<u64> = match a {
                Ambito::Asentamiento(p) => vec![p],
                Ambito::Admin => self.nucleo.estado().asentamientos.keys().copied().collect(),
                _ => continue,
            };
            for p in plazas {
                let ki = hola.versiones_interiores_conocidas.get(&Ambito::Asentamiento(p).clave(&|b| self.nucleo.uuid_de_batalla(b))).copied().unwrap_or(0);
                if self.nucleo.version_interior(p).is_some_and(|actual| ki != actual) {
                    cubos.entry((sesion, a)).or_default().interior_de(&self.nucleo, p);
                }
            }
        }
        let (mut ambitos, mut mensajes, mut avances) = (Vec::new(), Vec::new(), Vec::new());
        for a in derechos {
            let s = self.mesa.get(sesion).expect("recién insertada");
            let (decision, mensaje) = match (reanudan.get(&a), cubos.remove(&(sesion, a))) {
                (None, _) => {
                    let f = foto(&self.nucleo, s, a, v);
                    self.mesa.recordar_foto(&self.nucleo, sesion, a);
                    (pb::DecisionReanudacion::ReanudaConFoto, Some(Difusion::Foto(f)))
                }
                (Some(&k), cubo) => match (cubo.and_then(|cubo| delta(&self.nucleo, s, a, k, v, cubo, &mut Default::default()).delta), a) {
                    (Some(mut d), _) => {
                        d.cambios.extend(self.mesa.fuera_del_registro(&self.nucleo, sesion, a));
                        if let Ambito::Faccion(f) = a {
                            let enteras: std::collections::BTreeSet<(i32, String)> = d.cambios.iter().filter(|c| c.reemplaza).map(|c| (c.entidad, c.id.clone())).collect();
                            let propias = self.mesa.propias_al_reanudar(&self.nucleo, sesion, f, &propias_conocidas(&hola));
                            d.cambios.extend(propias.into_iter().filter(|c| !enteras.contains(&(c.entidad, c.id.clone()))));
                        }
                        (pb::DecisionReanudacion::ReanudaConDeltas, Some(Difusion::Delta(d)))
                    }
                    (None, Ambito::Faccion(f)) => {
                        let propias = self.mesa.propias_al_reanudar(&self.nucleo, sesion, f, &propias_conocidas(&hola));
                        if propias.is_empty() {
                            self.mesa.recordar_foto(&self.nucleo, sesion, a);
                            (pb::DecisionReanudacion::ReanudaSinNovedad, None)
                        } else {
                            let d = pb::Delta { ambito: Some(a.a_contrato(&|b| self.nucleo.uuid_de_batalla(b))), desde: k, hasta: v, cambios: propias, eventos: Vec::new(), niebla: None, ..Default::default() };
                            (pb::DecisionReanudacion::ReanudaConDeltas, Some(Difusion::Delta(d)))
                        }
                    }
                    (None, _) if k < self.nucleo.contadores_en() => {
                        let fuera = self.mesa.fuera_del_registro(&self.nucleo, sesion, a);
                        if fuera.is_empty() {
                            (pb::DecisionReanudacion::ReanudaSinNovedad, None)
                        } else {
                            let d = pb::Delta { ambito: Some(a.a_contrato(&|b| self.nucleo.uuid_de_batalla(b))), desde: k, hasta: v, cambios: fuera, eventos: Vec::new(), niebla: None, ..Default::default() };
                            (pb::DecisionReanudacion::ReanudaConDeltas, Some(Difusion::Delta(d)))
                        }
                    }
                    (None, _) => {
                        self.mesa.recordar_foto(&self.nucleo, sesion, a);
                        (pb::DecisionReanudacion::ReanudaSinNovedad, None)
                    }
                },
            };
            if decision == pb::DecisionReanudacion::ReanudaConDeltas {
                avances.push(a);
            }
            let version_interior_actual = if let Ambito::Asentamiento(p) = a { self.nucleo.version_interior(p).unwrap_or(0) } else { 0 };
            ambitos.push(pb::AmbitoSuscrito { ambito: Some(a.a_contrato(&|b| self.nucleo.uuid_de_batalla(b))), version_actual: v, decision: decision as i32, version_interior_actual });
            mensajes.extend(mensaje);
        }
        for a in avances {
            self.mesa.avanzar(&self.nucleo, sesion, a, v, Vec::new(), None);
        }
        if let Some(s) = self.mesa.get(sesion) {
            let plazas = s.abiertos.keys().flat_map(|&a| plazas_de(&self.nucleo, a)).collect();
            let campamento = s.abiertos.keys().find_map(|a| if let Ambito::Campamento(c) = a { Some(*c) } else { None }).and_then(|c| crate::proyeccion::interior::CampamentoVisto::de(&self.nucleo, c, s.espectador()));
            let s = self.mesa.get_mut(sesion).expect("existe");
            (s.plazas, s.campamento) = (plazas, campamento);
        }
        if let Some(servidor) = servidor_de_batalla {
            mensajes.extend(self.batallas_de(&servidor).into_iter().map(Difusion::Batalla));
        }
        let bienvenida = pb::Bienvenida {
            sesion_id: format!("s{sesion}"),
            heroe_id,
            faccion_id,
            mundo: Some(pb::InfoMundo { hash: self.nucleo.mundo_hash().into(), ..Default::default() }),
            reloj: Some(self.reloj.reloj()),
            ambitos,
            campamentos_para_elegir: campamentos,
            ..Default::default()
        };
        if respuesta.send(Ok(bienvenida)).is_err() || mensajes.into_iter().any(|m| !depositar(&tx, m)) {
            self.mesa.quitar(sesion);
        }
    }

    fn campamentos_para_elegir(&self) -> Vec<pb::CampamentoParaElegir> {
        let elegibles = self.nucleo.campamentos_para_elegir();
        elegibles
            .into_iter()
            .map(|(c, puerta, origen, residentes, eligieron)| pb::CampamentoParaElegir {
                campamento_id: ids::campamento(c),
                posicion: Some(pb::Punto { x: puerta.x, y: puerta.y }),
                origen,
                eligieron_como_inicial: eligieron,
                residentes: residentes as u32,
            })
            .collect()
    }

    fn vista(&mut self, sesion: SesionId, vista: pb::CambiarVista) {
        if vista.pausa {
            let Some(s) = self.mesa.get_mut(sesion).filter(|s| s.abiertos.keys().any(|a| matches!(a, Ambito::Vista(_)))) else {
                return self.avisar(sesion, "vista.invalida", "no hay vista abierta que pausar".into());
            };
            s.pausa = true;
            return;
        }
        let esquinas = match vista.rectangulo.and_then(|r| r.min.zip(r.max)) {
            Some((a, b)) if a.x <= b.x && a.y <= b.y => (Punto::new(a.x, a.y), Punto::new(b.x, b.y)),
            _ => return self.avisar(sesion, "vista.invalida", "el rectángulo necesita sus dos esquinas, la mínima antes que la máxima".into()),
        };
        let Some(s) = self.mesa.get_mut(sesion) else { return };
        let abierta = s.abiertos.keys().any(|a| matches!(a, Ambito::Vista(_)));
        let reanuda = std::mem::take(&mut s.pausa);
        if abierta && s.vista == Some(esquinas) && !reanuda && vista.peticion == 0 {
            return;
        }
        s.vista = Some(esquinas);
        let mut envios = Vec::new();
        if abierta {
            self.mesa.reconciliar_vista_de(&self.nucleo, sesion, &mut envios);
            for (_, d) in envios.iter_mut().filter(|(id, _)| *id == sesion) {
                if let Difusion::Delta(d) = d {
                    d.peticion_vista = vista.peticion;
                }
            }
            return self.mesa.entregar(envios);
        }
        self.mesa.sincronizar(&self.nucleo, sesion, false, &mut envios);
        let abierta = self.mesa.get(sesion).is_some_and(|s| s.abiertos.keys().any(|a| matches!(a, Ambito::Vista(_))));
        self.mesa.entregar(envios);
        if !abierta {
            self.avisar(sesion, "vista.sin_derecho", "la vista del mundo es de la Facción: hace falta un héroe con Facción".into());
        }
    }

    fn distribuir(&mut self, causantes: &BTreeSet<SesionId>, parado: bool) {
        let hasta = self.nucleo.version();
        let causante = causantes.first().copied();
        let mut envios: Vec<(SesionId, Difusion)> = Vec::new();
        let registros = if hasta == self.entregada { Some(Vec::new()) } else { self.nucleo.cambios_desde(self.entregada).map(|r| r.collect::<Vec<&CambioVersion>>()) };
        let mut fase = self.carga.inicio_detalle();
        let ahora = self.nucleo.ahora();
        let todas = ahora >= self.proxima_vista || causantes.len() > 1 || (hasta != self.entregada && parado);
        match registros {
            Some(registros) => {
                self.mesa.reasignar_heroes(&self.nucleo, registros.iter().copied());
                let solo_heroes = registros.iter().all(|cv| [Clase::Faccion, Clase::Asentamiento, Clase::Campamento, Clase::Batalla].into_iter().all(|c| cv.tocados.de(c).is_empty()));
                let heroes: BTreeSet<u64> = registros.iter().flat_map(|cv| cv.tocados.de(Clase::Heroe).iter().copied()).collect();
                let de_sesion: Option<BTreeSet<u64>> = solo_heroes
                    .then(|| heroes.iter().map(|h| self.nucleo.estado().militar.heroes.get(h).and_then(|x| crate::proyeccion::audiencia::principal(self.nucleo.estado(), x))).collect::<Option<_>>())
                    .flatten();
                if let (true, Some(suyos)) = (registros.iter().any(|cv| cambia_derechos(cv)), &de_sesion) {
                    let ids: Vec<SesionId> = self.mesa.sesiones().filter(|(_, s)| s.heroe.is_some_and(|h| suyos.contains(&h))).map(|(id, _)| id).collect();
                    for id in ids {
                        self.mesa.sincronizar(&self.nucleo, id, false, &mut envios);
                    }
                }
                if de_sesion.is_none() && registros.iter().any(|cv| cambia_derechos(cv)) {
                    for id in self.mesa.ids() {
                        self.mesa.sincronizar(&self.nucleo, id, false, &mut envios);
                    }
                } else {
                    let columnas: BTreeSet<u64> = registros.iter().flat_map(|cv| cv.tocados.de(Clase::Ejercito).iter().copied()).collect();
                    if !columnas.is_empty() {
                        for id in self.mesa.a_bordo_de(&self.nucleo, &columnas) {
                            self.mesa.sincronizar(&self.nucleo, id, false, &mut envios);
                        }
                    }
                }
                let mut cubos = self.mesa.repartir(&self.nucleo, registros.iter().copied(), None);
                self.mesa.repartir_interior(&self.nucleo, &mut cubos);
                let mut avances = Vec::new();
                let mut proyectadas = ambitos::Proyectadas::default();
                for ((id, a), cubo) in cubos {
                    let Some(s) = self.mesa.get(id) else { continue };
                    let k = s.abiertos[&a];
                    let Entrega { delta: d, plazas, campamento } = delta(&self.nucleo, s, a, k, hasta, cubo, &mut proyectadas);
                    let version = if d.is_some() { hasta } else { k };
                    envios.extend(d.map(|d| (id, Difusion::Delta(d))));
                    avances.push((id, a, version, plazas, campamento));
                }
                for (id, a, version, plazas, campamento) in avances {
                    self.mesa.avanzar(&self.nucleo, id, a, version, plazas, campamento);
                }
                self.carga.fase("derechos y deltas", fase);
                fase = self.carga.inicio_detalle();
                let minutos = std::mem::replace(&mut self.minutos, self.nucleo.minutos_dados());
                let repaso = if todas || parado || minutos != self.minutos { Some(None) } else { causante.map(Some) };
                if let Some(solo) = repaso {
                    self.mesa.admin_al_dia(&self.nucleo, solo, &mut envios);
                    self.mesa.campamentos_al_dia(&self.nucleo, solo, &mut envios);
                    self.mesa.pueblos_al_dia(&self.nucleo, solo, &mut envios);
                }
                if repaso == Some(None) {
                    self.mesa.propias_al_dia(&self.nucleo, &mut envios);
                }
                self.carga.fase("fuera del registro", fase);
            }
            None => {
                for id in self.mesa.ids() {
                    self.mesa.sincronizar(&self.nucleo, id, true, &mut envios);
                }
                self.carga.fase("derechos y deltas", fase);
            }
        }
        let inicio = self.carga.inicio();
        if todas || (hasta != self.entregada && causante.is_some()) {
            let solo = if todas { None } else { causante };
            let fase = self.carga.inicio_detalle();
            self.mesa.reconciliar_vistas(&self.nucleo, solo, &mut envios);
            self.carga.fase("vistas", fase);
            let fase = self.carga.inicio_detalle();
            self.mesa.reconciliar_alijos(&self.nucleo, solo, causantes, &mut envios);
            self.carga.fase("alijos", fase);
        }
        if todas {
            self.proxima_vista = siguiente_muestreo(ahora, self.desfase);
            self.carga.muestreo();
        }
        self.carga.vistas(inicio);
        self.entregada = hasta;
        let fase = self.carga.inicio_detalle();
        self.mesa.entregar(envios);
        self.carga.fase("entregar", fase);
        let fase = self.carga.inicio_detalle();
        self.fichas_de_chat(None);
        self.carga.fase("chat", fase);
        let fase = self.carga.inicio_detalle();
        self.publicar_batallas();
        self.carga.fase("batallas", fase);
        if self.carga.detalle() {
            self.carga.canales_medio_llenos(self.mesa.canales_medio_llenos());
        }
    }

    fn mensajes_de(&self, b: &Batalla, con_ticket: bool, desde: u32) -> Vec<pb::MensajeParaServidorDeBatalla> {
        use pb::mensaje_para_servidor_de_batalla::Cuerpo;
        let mensaje = |c| pb::MensajeParaServidorDeBatalla { cuerpo: Some(c) };
        let nuevas = self.nucleo.incorporaciones_vigentes(b.id).into_iter().filter(|i| i.secuencia > desde);
        con_ticket.then(|| mensaje(Cuerpo::Ticket(ticket(&self.nucleo, b)))).into_iter().chain(nuevas.map(|i| mensaje(Cuerpo::Incorporacion(incorporacion(&self.nucleo, b, i))))).collect()
    }

    fn batallas_de(&self, servidor: &str) -> Vec<pb::MensajeParaServidorDeBatalla> {
        let t = self.nucleo.ahora();
        let suyas = |b: &&Batalla| b.pendiente_de_asignar(t) || (b.activa(t) && b.asignacion.as_ref().is_some_and(|a| a.servidor == servidor));
        self.nucleo.batallas().filter(suyas).flat_map(|b| self.mensajes_de(b, true, 0)).collect()
    }

    fn publicar_batallas(&mut self) {
        let t = self.nucleo.ahora();
        self.publicadas.retain(|id, _| self.nucleo.batalla(*id).is_some_and(|b| b.activa(t)));
        let servidores: Vec<(SesionId, String)> = self.mesa.servidores().map(|(id, s)| (id, s.cliente.clone())).collect();
        let mut envios: Vec<(SesionId, Difusion)> = Vec::new();
        for b in self.nucleo.batallas_activas() {
            let publicada = self.publicadas.get(&b.id);
            let ticket_nuevo = b.pendiente_de_asignar(t) && publicada.is_none_or(|p| p.revision != b.ticket.revision);
            if publicada.is_none() && !ticket_nuevo {
                continue;
            }
            let desde = if ticket_nuevo { 0 } else { publicada.map_or(0, |p| p.incorporacion) };
            let hasta = self.nucleo.incorporaciones_vigentes(b.id).iter().map(|i| i.secuencia).max().unwrap_or(0).max(desde);
            let dueno = b.asignacion.as_ref().filter(|_| b.estado != EstadoBatalla::Convocando).map(|a| a.servidor.as_str());
            let destinos: Vec<SesionId> = servidores.iter().filter(|(_, c)| dueno.is_none_or(|d| c == d)).map(|&(id, _)| id).collect();
            if !destinos.is_empty() {
                let mensajes = self.mensajes_de(b, ticket_nuevo, desde);
                for sesion in destinos {
                    envios.extend(mensajes.iter().map(|m| (sesion, Difusion::Batalla(m.clone()))));
                }
            }
            self.publicadas.insert(b.id, Publicada { revision: b.ticket.revision, incorporacion: hasta });
        }
        self.mesa.entregar(envios);
    }

    fn avisar_reloj(&mut self) {
        let aviso = pb::Aviso { codigo: "reloj.cambiado".into(), mensaje: "el reloj de mundo cambió".into(), reloj: Some(self.reloj.reloj()) };
        let lentas: Vec<SesionId> = self.mesa.sesiones().filter(|(_, s)| !depositar(&s.tx, Difusion::Aviso(aviso.clone()))).map(|(id, _)| id).collect();
        for id in lentas {
            self.mesa.quitar(id);
        }
    }
}

fn resultado_y_rechazo(r: &Respuesta) -> (pb::Resultado, Option<pb::RechazoOrden>) {
    match &r.resultado {
        Resultado::Aceptada => (pb::Resultado::OrdenAceptada, None),
        Resultado::SinCambios => (pb::Resultado::OrdenSinCambios, None),
        Resultado::Duplicada => (pb::Resultado::OrdenDuplicada, None),
        Resultado::Rechazada { codigo, mensaje, detalle } => {
            (pb::Resultado::OrdenRechazada, Some(pb::RechazoOrden { codigo: (*codigo).into(), mensaje: mensaje.clone(), detalle: detalle.as_ref().map(detalle_de_rechazo) }))
        }
    }
}

fn identificar(m: &pb::MensajeDeServidorDeBatalla) -> (&'static str, String) {
    use pb::mensaje_de_servidor_de_batalla::Cuerpo;
    match &m.cuerpo {
        Some(Cuerpo::Asignacion(a)) => ("asignacion", a.battle_id.clone()),
        Some(Cuerpo::Inicio(i)) => ("inicio", i.battle_id.clone()),
        Some(Cuerpo::Tokens(t)) => ("tokens", t.battle_id.clone()),
        Some(Cuerpo::Salida(s)) => ("salida", s.battle_id.clone()),
        Some(Cuerpo::Resultado(r)) => ("resultado", r.battle_id.clone()),
        None => ("", String::new()),
    }
}

pub fn resultado_orden(peticion_id: &str, r: &Respuesta, uuid_de_batalla: &dyn Fn(u64) -> String) -> pb::ResultadoOrden {
    let (resultado, rechazo) = resultado_y_rechazo(r);
    pb::ResultadoOrden {
        peticion_id: peticion_id.into(),
        resultado: resultado as i32,
        version_tras: r.version_tras,
        rechazo,
        creadas: r.tipo_creadas.map_or_else(Vec::new, |tipo| r.creadas.iter().filter_map(|&id| referencia_creada(tipo, id, uuid_de_batalla)).collect()),
        datos: None,
    }
}

fn propias_conocidas(hola: &pb::Hola) -> std::collections::BTreeMap<u64, u64> {
    hola.versiones_interiores_conocidas.iter().filter_map(|(k, &v)| Some((crate::proyeccion::ids::parse_asentamiento(k.strip_prefix("PROPIA:")?)?, v))).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_repartidor_muestrea_una_vez_por_intervalo_y_en_su_propio_instante() {
        for cuantos in 1..=8 {
            let instantes: std::collections::BTreeSet<i64> = (0..cuantos).map(|i| siguiente_muestreo(1_000, desfase(i, cuantos))).collect();
            assert_eq!(instantes.len(), cuantos, "con {cuantos} repartidores, cada uno en un instante distinto: {instantes:?}");
            assert!(instantes.iter().all(|&t| t > 1_000 && t <= 1_000 + MUESTREO_VISTA_MS), "{instantes:?}");
            for t in instantes {
                let d = t.rem_euclid(MUESTREO_VISTA_MS);
                assert_eq!(siguiente_muestreo(t, d), t + MUESTREO_VISTA_MS, "el siguiente, un intervalo después");
            }
        }
    }

    fn principal_de_prueba() -> (Principal, mpsc::Receiver<Encargo>) {
        let rutas = Arc::new(rutas::Rutas::desde_grafo(&pb::GrafoNavegacion::default()));
        let nucleo = Nucleo::nuevo(crate::Arranque {
            reglas: Default::default(), ajustes: Default::default(), semilla: 1, inicio: 0,
            rutas, mundo_hash: "h".into(), mundo: None,
        });
        let (tx, rx) = mpsc::channel(FILA_DE_ENCARGOS);
        let principal = Principal {
            nucleo, reloj: RelojCompartido::nuevo(0),
            cuantos: 1, tx_avisos: mpsc::unbounded_channel().0, centralita: None,
            repartidores: vec![Fila { tx, hilo: std::thread::spawn(|| {}), recuperar: false, pendientes: VecDeque::new() }],
            con_vistas: Arc::new(AtomicUsize::new(0)),
            sesiones: BTreeMap::new(), por_cliente: BTreeMap::new(), presentes: BTreeMap::new(),
            carga: Medidor::nuevo(None, None, 1), tandas: 0, pone_la_hora: true, hora_mirada: None,
        };
        (principal, rx)
    }

    #[test]
    fn el_servidor_pone_la_hora_de_madrid_solo_con_el_reloj_a_su_ritmo() {
        let (mut p, _rx) = principal_de_prueba();
        p.reloj.con(|r, pared| r.pausar(pared));
        p.ajustar_hora();
        assert_eq!(p.nucleo.estado().desfase_local, 0, "en pausa no se toca");
        p.reloj.con(|r, pared| r.reanudar(pared));
        p.ajustar_hora();
        let utc = utc_ms();
        let madrid = utc + horario_de_madrid(utc) - p.reloj.mundo_ahora();
        assert!((p.nucleo.estado().desfase_local - madrid).abs() < MS_POR_MINUTO);
    }

    #[test]
    fn nuc_07_un_repartidor_lleno_no_debe_detener_al_principal() {
        use std::time::Duration;
        let (mut p, rx) = principal_de_prueba();
        for _ in 0..FILA_DE_ENCARGOS {
            p.encargar(0, Encargo::AvisoDeReloj);
        }
        let mut rx = rx;
        let (tx, fin) = std::sync::mpsc::channel();
        let h = std::thread::spawn(move || {
            tx.send(()).unwrap();
            p.encargar(0, Encargo::AvisoDeReloj);
            tx.send(()).unwrap();
            p
        });
        fin.recv().unwrap();
        let libre = fin.recv_timeout(Duration::from_millis(250)).is_ok();
        while rx.try_recv().is_ok() {}
        let mut p = h.join().unwrap();
        p.recuperar_fila(0);
        assert!(matches!(rx.try_recv(), Ok(Encargo::Replica(_))));
        assert!(matches!(rx.try_recv(), Ok(Encargo::AvisoDeReloj)));
        assert!(libre, "el envío seguía pendiente al liberar una plaza");
    }

    #[test]
    fn una_fila_llena_no_se_vuelve_a_llenar_de_replicas() {
        let (mut p, mut rx) = principal_de_prueba();
        for _ in 0..=FILA_DE_ENCARGOS {
            p.encargar(0, Encargo::AvisoDeReloj);
        }
        for _ in 0..FILA_DE_ENCARGOS / 2 {
            rx.try_recv().unwrap();
            p.recuperar_fila(0);
        }
        assert!(p.repartidores[0].recuperar, "con media fila por delante todavía no se rehace");
        rx.try_recv().unwrap();
        p.recuperar_fila(0);
        assert!(!p.repartidores[0].recuperar);
        let resto: Vec<Encargo> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert_eq!(resto.iter().filter(|e| matches!(e, Encargo::Replica(_))).count(), 1);
    }

    #[test]
    fn un_repartidor_atrasado_reparte_una_vez_lo_acumulado_y_despues_los_resultados() {
        const ATRASO: u64 = 40;
        let (mut p, _rx) = principal_de_prueba();
        p.nucleo.seguir_pertenencias();
        p.nucleo.publicar_pasos(true);
        let mut r = p.nuevo_repartidor(0);
        let (tx, mut rx) = mpsc::channel(256);
        let (respuesta, _bienvenida) = oneshot::channel();
        let conexion = Conexion { sesion: 1, cliente: "admin".into(), rol: pb::TipoCliente::ClienteAdminWeb, moderador: false, hola: pb::Hola::default(), tx, respuesta };
        r.atender(Encargo::Conecta(Box::new(conexion)));
        while rx.try_recv().is_ok() {}

        let mut tanda = Vec::new();
        for k in 0..ATRASO {
            p.nucleo.crear_ejercito(0, &format!("c{k}"), 1, base::Punto::new(0, 0), 4_000, 350_000).unwrap();
            let version = p.nucleo.version();
            tanda.push(Encargo::Pasos { pasos: p.nucleo.tomar_pasos(), version, huella: None, causante: Some(1), parado: false });
            let resultado = pb::ResultadoOrden { version_tras: version, ..Default::default() };
            tanda.push(Encargo::Resultado { sesion: 1, difusion: Box::new(Difusion::Resultado(resultado)), recibida: None, tipo: None });
        }
        r.atender_agrupados(tanda);

        let recibido: Vec<Difusion> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        let (deltas, resultados) = recibido.split_at(recibido.len() - ATRASO as usize);
        assert!(matches!(deltas, [Difusion::Delta(d)] if d.hasta == p.nucleo.version()), "{recibido:?}");
        let versiones: Vec<u64> = resultados.iter().filter_map(|d| if let Difusion::Resultado(x) = d { Some(x.version_tras) } else { None }).collect();
        assert!(versiones.len() == ATRASO as usize && versiones.is_sorted(), "{versiones:?}");
        assert_eq!(r.nucleo.hash_estado(), p.nucleo.hash_estado());
    }

    #[test]
    fn nuc_08_perder_el_repartidor_no_debe_derrumbar_al_principal() {
        let (mut p, rx) = principal_de_prueba();
        drop(rx);
        p.encargar(0, Encargo::AvisoDeReloj);
        assert!(!p.repartidores[0].tx.is_closed());
    }
}

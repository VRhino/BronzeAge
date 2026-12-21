//! El actor de sesiones: consume los `ComandoSesion` de `servidor`, aplica las órdenes en el núcleo y reparte `Foto`, `Delta`, `Revocado`
//! y `ResultadoOrden` por el canal de cada sesión, cumpliendo las obligaciones documentadas en `servidor`:
//! - **`try_send` siempre**: si el canal de una sesión está lleno (cliente lento) o cerrado, la sesión se descarta (se suelta
//!   su `Sender`, y el servidor la cierra con `interno`). Nunca se bloquea el mundo por un cliente.
//! - **Causalidad**: antes del `ResultadoOrden` de una orden se reparten TODAS las `Delta` con `hasta <= version_tras`.
//! - **Conecta**: se contesta el `oneshot` con la `Bienvenida` y a continuación se depositan la `Foto` o la `Delta` de reanudación de cada ámbito.
//!
//! # Ámbitos
//! Cada sesión recibe los ámbitos del contrato 05 §3 a los que tiene derecho (`ambitos`): `HEROE:<héroe>`, `FACCION:<facción>`, `BATALLA:<uuid>` de cada batalla en que combate, `ASENTAMIENTO:<plaza>` y `CAMPAMENTO:<campamento>` mientras está
//! dentro, `VISTA:<facción>` desde que fija su rectángulo con `CambiarVista`, y `ADMIN:` en una sesión de administración. El servidor decide: cuando el estado cambia el derecho (el héroe sale de la
//! plaza, cambia de Facción...) manda `Revocado` del ámbito que pierde y la `Foto` del que gana. `Delta.desde` es la última versión que esa sesión tiene del ámbito: las versiones que no tocan nada
//! suyo no le cuestan ningún mensaje (cada sesión lleva su propia versión de cada ámbito, que avanza al recibir una `Delta` o una `Foto`). Al reconectar, `Hola.versiones_conocidas` decide por
//! ámbito: sin novedad, deltas si el registro de cambios alcanza esa versión, foto si no.
//! Lo que viaja a `HEROE` y `FACCION` lo dice el registro de cambios (`CambioVersion.pertenencias`, `proyeccion::audiencia`): a qué ámbitos pertenece cada entidad tocada y de cuáles salió (`QUITA`).
//! A `ADMIN` viaja todo lo que toca cada versión, sin redactar y sin tokens de batalla (T3e).
//!
//! # Órdenes
//! `ordenes::traducir` lleva cada orden del jugador del contrato (`orders.proto`, 145 órdenes) a su `Comando` del núcleo; el núcleo aplica la autorización. Las que el núcleo aún no
//! tiene se rechazan con `orden.no_disponible`; `OrdenDeAdministracion` solo vale en una sesión de administración.
//!
//! # Hilos (escalado, 2026-12-08)
//! El **hilo principal** tiene el núcleo y es el único que lo cambia: traduce y aplica las órdenes, avanza el mundo con el reloj y atiende a la administración. No reparte nada. Lo que
//! aplica (cada petición aceptada con su instante y cada avance de la cola: los `Paso` del núcleo, lo mismo que va al registro del disco) se lo manda a los **repartidores**, cada uno en
//! su hilo, con una **réplica** del núcleo que repite esos pasos y con sus sesiones: de la réplica salen las fotos, las deltas y lo que se ve en el mapa. El resultado de una orden sale por
//! el repartidor de su sesión, detrás de lo que repartieron sus pasos (la causalidad de arriba). Las sesiones de una Facción van al mismo repartidor (lo que ve la Facción se calcula una
//! vez); las demás, por su cuenta. Cuántos hay lo dice `BRONZEAGE_REPARTIDORES` (sin ella, uno por cada cuatro hilos de la máquina, entre 1 y 8).
//! Tras cada tanda de pasos el repartidor comprueba que su réplica queda en la misma versión que el núcleo y, cada [`HUELLA_CADA`] tandas, con el mismo estado; si no (no debería pasar:
//! los dos aplican lo mismo en el mismo orden), pide otra réplica y sus sesiones reciben foto de todo.
//!
//! # Reloj
//! El hilo principal es quien gobierna el [`RelojCompartido`]: duerme hasta el próximo evento de la cola (convertido a pared con el
//! factor vigente) o, como mucho, 500 ms, y al despertar avanza el núcleo hasta el instante de mundo. Con alguna `VISTA` abierta despierta
//! además en cada muestreo de visión (cada [`MUESTREO_VISTA_MS`] de mundo) para que los repartidores pongan al día lo que se ve: no cambia el estado del núcleo ni su versión. Cada
//! repartidor muestrea en su propio instante dentro de ese intervalo ([`desfase`]), para no disputarse los núcleos.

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
use base::Punto;
use combate::ciclo::{Asignacion, Batalla, EscuadraDeSalida, EstadoBatalla, Instancia, MotivoSalida, SalidaBatalla, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use contrato::v1 as pb;
use pb::orden::Cuerpo;
use sha2::{Digest, Sha256};
use servidor::{ComandoSesion, Difusion, EstadoNucleo, FinDeSesion, PeticionAdmin, RelojCompartido, SesionId};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant as Pared};
use carga::Medidor;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

const ESPERA_MAXIMA_MS: i64 = 500;

/// Cada cuánto (ms de mundo) se pone al día lo que ve cada `VISTA` abierta (Niebla_De_Guerra §4.1; decisión 6 del autor: este muestreo renueva el tramo ajeno).
pub const MUESTREO_VISTA_MS: i64 = 250;

/// Cada cuántas tandas de pasos va con ellas la huella del estado del núcleo, para que cada repartidor la compare con la de su réplica (calcularla cuesta leer el estado entero).
const HUELLA_CADA: u64 = 512;

/// Límite por repartidor. En saturación se condensan los pasos en una réplica actual.
const FILA_DE_ENCARGOS: usize = 1024;

/// Lo que se mandó a los servidores de batalla de una batalla: la revisión de su ticket y la última incorporación (su secuencia).
struct Publicada {
    revision: u32,
    incorporacion: u32,
}

/// Lo que el hilo principal encarga a un repartidor. Los atiende en orden.
enum Encargo {
    /// Lo que el núcleo aplicó desde la tanda anterior, para repetirlo en la réplica y repartir lo que cambió. `version` es la del núcleo después (la réplica tiene que quedar en la
    /// misma) y `huella`, cada [`HUELLA_CADA`] tandas, la de su estado. `causante` es la sesión de este repartidor cuya orden se acaba de aplicar y `parado`, si el reloj estaba parado.
    Pasos { pasos: Vec<Paso>, version: u64, huella: Option<[u8; 32]>, causante: Option<SesionId>, parado: bool },
    Conecta {
        sesion: SesionId,
        cliente: String,
        rol: pb::TipoCliente,
        moderador: bool,
        hola: pb::Hola,
        difusion: mpsc::Sender<Difusion>,
        respuesta: oneshot::Sender<Result<pb::Bienvenida, pb::ErrorSesion>>,
    },
    Vista { sesion: SesionId, vista: pb::CambiarVista },
    /// El resultado de una orden o el acuse de un mensaje de batalla: va detrás de lo que repartieron sus pasos. `recibida` (cuándo la sacó de la fila el hilo principal) y `tipo` son
    /// de una orden, para la medida de carga.
    Resultado { sesion: SesionId, difusion: Difusion, recibida: Option<Pared>, tipo: Option<String> },
    Desconecta(SesionId),
    /// El reloj de mundo cambió: se avisa a todas las sesiones.
    AvisoDeReloj,
    /// La réplica nueva del repartidor que avisó de que la suya se había separado.
    Replica(Box<Nucleo>),
}

/// Lo que un repartidor le dice al hilo principal.
enum AvisoDeRepartidor {
    /// Empezó a tener alguna `VISTA` abierta o dejó de tenerla: el hilo principal despierta para recalcular su espera.
    Vistas,
    /// Su réplica dejó de coincidir con el núcleo: pide otra.
    Separado(usize),
}

/// Lo que el hilo principal sabe de una sesión: quién es (para traducir sus órdenes) y qué repartidor la atiende.
struct Ficha {
    cliente: String,
    rol: pb::TipoCliente,
    moderador: bool,
    repartidor: usize,
    /// Su canal, sin sostenerlo: el servidor cierra la sesión cuando su repartidor lo suelta (cliente lento), y desde entonces sus órdenes no se atienden.
    tx: mpsc::WeakSender<Difusion>,
}

struct Fila {
    tx: mpsc::Sender<Encargo>,
    hilo: std::thread::JoinHandle<()>,
    recuperar: bool,
    pendientes: VecDeque<Encargo>,
}

/// El hilo principal: el núcleo y quien lo cambia.
struct Principal {
    nucleo: Nucleo,
    reloj: RelojCompartido,
    /// De cada repartidor, por dónde se le encarga y su hilo.
    repartidores: Vec<Fila>,
    cuantos: usize,
    tx_avisos: mpsc::UnboundedSender<AvisoDeRepartidor>,
    centralita: Option<servidor::Centralita>,
    /// Cuántos repartidores tienen alguna `VISTA` abierta.
    con_vistas: Arc<AtomicUsize>,
    sesiones: HashMap<SesionId, Ficha>,
    /// La sesión viva de cada cliente.
    por_cliente: HashMap<String, SesionId>,
    /// Las sesiones de jugador de Unity abiertas, con su cuenta: las que conectan y desconectan a su héroe (Proyecciones §7.1).
    presentes: BTreeMap<SesionId, String>,
    /// La medida de carga ([`carga`]).
    carga: Medidor,
    /// Las tandas de pasos mandadas a los repartidores.
    tandas: u64,
}

/// Un repartidor: una réplica del núcleo que repite lo que el hilo principal aplica, y sus sesiones.
struct Repartidor {
    indice: usize,
    /// Lo que se retrasa su muestreo de las vistas respecto del primer repartidor ([`desfase`]).
    desfase: i64,
    nucleo: Nucleo,
    reloj: RelojCompartido,
    mesa: Mesa,
    /// Lo que ya se mandó a los servidores de batalla de cada batalla activa.
    publicadas: BTreeMap<u64, Publicada>,
    /// Última versión cuyos cambios ya se repartieron.
    entregada: u64,
    /// El instante de mundo del próximo muestreo de las vistas.
    proxima_vista: base::Instante,
    /// [`Nucleo::minutos_dados`] en el último reparto: si cambió, alguna plaza dio su paso de minuto.
    minutos: i64,
    /// Su parte de la medida de carga ([`carga`]).
    carga: carga::Parte,
    avisos: mpsc::UnboundedSender<AvisoDeRepartidor>,
    con_vistas: Arc<AtomicUsize>,
    /// El padrón del chat: a ella va la ficha de cada sesión de jugador de Unity cuando cambia.
    centralita: Option<servidor::Centralita>,
    /// Si alguna de sus sesiones tenía `VISTA` abierta tras el último encargo.
    tiene_vistas: bool,
    /// La réplica dejó de coincidir con el núcleo: hasta que llegue la nueva no se repiten más pasos y lo demás espera en `aplazados`.
    separado: bool,
    aplazados: Vec<Encargo>,
}

/// El primer instante de muestreo de las vistas después de `t` para el repartidor que muestrea con ese `desfase`.
fn siguiente_muestreo(t: base::Instante, desfase: i64) -> base::Instante {
    ((t - desfase).div_euclid(MUESTREO_VISTA_MS) + 1) * MUESTREO_VISTA_MS + desfase
}

/// Lo que se retrasa el muestreo de las vistas del repartidor `indice` de `cuantos` respecto del primero: cada uno muestrea en su propio instante, repartidos por el intervalo. El
/// muestreo ya ocupa todos los núcleos (`rayon`), así que a la vez se los disputan y cada repartidor tarda lo que tardaría uno solo con todas las sesiones (medida del 2026-12-08 con
/// 2.000 sesiones: con 4 repartidores, 77 ms por segundo en vistas cada uno; con uno solo, 72).
fn desfase(indice: usize, cuantos: usize) -> i64 {
    indice as i64 * MUESTREO_VISTA_MS / cuantos as i64
}

/// Cuántos repartidores se lanzan: los de `BRONZEAGE_REPARTIDORES` o, sin ella, uno por cada cuatro hilos de la máquina, entre 1 y 8 (el resto queda para el hilo principal, los
/// sockets y el reparto en paralelo de cada repartidor).
fn cuantos_repartidores() -> usize {
    let pedidos = std::env::var("BRONZEAGE_REPARTIDORES").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|&n| n > 0);
    pedidos.map_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get() / 4).clamp(1, 8), |n| n.min(64))
}

/// Arranca el actor del núcleo. Termina (devolviendo el [`Nucleo`], ya apagado) cuando se cierran todos los emisores de `rx`.
/// Conecta el reloj al núcleo: a partir de aquí el mundo avanza al ritmo del reloj.
pub fn lanzar(nucleo: Nucleo, reloj: RelojCompartido, rx: mpsc::Receiver<ComandoSesion>) -> JoinHandle<std::io::Result<Nucleo>> {
    lanzar_con_red(nucleo, reloj, rx, None, None)
}

/// Como [`lanzar`], con los contadores de red de las sesiones (`servidor::Config::red`) para la medida de carga y la centralita del chat (`servidor::Config::centralita`), a la que cada repartidor
/// pasa la ficha de sus sesiones de jugador.
pub fn lanzar_con_red(mut nucleo: Nucleo, reloj: RelojCompartido, rx: mpsc::Receiver<ComandoSesion>, red: Option<std::sync::Arc<servidor::MetricasRed>>, centralita: Option<servidor::Centralita>) -> JoinHandle<std::io::Result<Nucleo>> {
    nucleo.conectar_reloj(reloj.clone());
    nucleo.seguir_pertenencias();
    nucleo.publicar_pasos(true);
    // El historial de la medida va junto a la carpeta del núcleo: `<partida>/carga.jsonl`.
    let historial = nucleo.carpeta().and_then(|d| d.parent()).map(|p| p.join(carga::HISTORIAL_DE_CARGA));
    let cuantos = cuantos_repartidores();
    let carga = Medidor::nuevo(red, historial, cuantos);
    let (tx_avisos, avisos) = mpsc::unbounded_channel();
    let con_vistas = Arc::new(AtomicUsize::new(0));
    // Cada repartidor en su propio hilo, con su réplica; lo que reparte, lo reparte además en paralelo con `rayon` (`Mesa::reconciliar_vistas`).
    let mut principal = Principal { nucleo, reloj, repartidores: Vec::new(), cuantos, tx_avisos, centralita, con_vistas, sesiones: HashMap::new(), por_cliente: HashMap::new(), presentes: BTreeMap::new(), carga, tandas: 0 };
    // El hilo principal también es propio (2026-11-05, escalado): no ocupa uno de los hilos de tokio que atienden los sockets, ni ellos le quitan tiempo a él. Es el único que escribe en el núcleo.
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
        // Cada repartidor termina al cerrarse su fila, con todo lo encargado ya repartido.
        for fila in std::mem::take(&mut self.repartidores) {
            drop(fila.tx);
            if fila.hilo.join().is_err() { eprintln!("sesiones: repartidor caído al apagar"); }
        }
        self.nucleo.publicar_pasos(false);
        self.nucleo.apagar()?;
        Ok(self.nucleo)
    }

    /// Milisegundos de pared hasta el próximo evento de la cola o, con alguna vista abierta, hasta el próximo muestreo de las vistas (tope 500; al menos 1 si ya vencía).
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
        self.carga.fase("mundo", inicio);
        self.publicar(None);
    }

    fn nueva_fila(&self, indice: usize) -> Fila {
        let (tx, encargos) = mpsc::channel(FILA_DE_ENCARGOS);
        let n = self.nucleo.replica();
        let desfase = desfase(indice, self.cuantos);
        let (entregada, proxima_vista, minutos) = (n.version(), siguiente_muestreo(n.ahora(), desfase), n.minutos_dados());
        let r = Repartidor {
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
        };
        let hilo = std::thread::Builder::new().name(format!("repartidor-{indice}")).spawn(move || r.correr(encargos)).expect("el hilo del repartidor");
        Fila { tx, hilo, recuperar: false, pendientes: VecDeque::new() }
    }

    fn reiniciar(&mut self, i: usize) {
        // Al soltar la mesa anterior, sus sockets se cierran y reanudan con la réplica nueva.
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
        if !fila.recuperar || fila.tx.capacity() <= fila.pendientes.len() {
            return;
        }
        // Un solo productor. Hay sitio para la foto y para todos los encargos aplazados.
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
                    // La réplica ya incluye los pasos. Las sesiones del hilo perdido se cierran.
                    if matches!(e, Encargo::Conecta { .. }) {
                        let _ = self.repartidores[i].tx.try_send(e);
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

    /// Manda a los repartidores lo que el núcleo aplicó desde la última vez, para que lo repitan y repartan lo que cambió. `causante` es la sesión cuya orden se acaba de aplicar: su
    /// repartidor reparte aunque la orden no cambiara nada (lo suyo de fuera del registro se repasa igual); sin pasos, los demás no tienen nada que hacer.
    fn publicar(&mut self, causante: Option<SesionId>) {
        let pasos = self.nucleo.tomar_pasos();
        let suyo = causante.and_then(|s| self.sesiones.get(&s)).map(|f| f.repartidor);
        if pasos.is_empty() && suyo.is_none() {
            return;
        }
        let version = self.nucleo.version();
        self.tandas += u64::from(!pasos.is_empty());
        let huella = (!pasos.is_empty() && self.tandas % HUELLA_CADA == 0).then(|| self.nucleo.hash_estado());
        let parado = self.reloj.con(|r, _| r.pausado() || r.factor_milesimas() == 0);
        for i in 0..self.repartidores.len() {
            let causante = causante.filter(|_| suyo == Some(i));
            if !pasos.is_empty() || causante.is_some() {
                self.encargar(i, Encargo::Pasos { pasos: pasos.clone(), version, huella, causante, parado });
            }
        }
    }

    /// Un repartidor avisó de que su réplica se separó del núcleo: se le da otra, sacada ahora (con todo lo aplicado ya mandado, los pasos que sigan le valen), y sus sesiones reciben foto.
    fn rehacer(&mut self, repartidor: usize) {
        eprintln!("sesiones: la réplica del repartidor {repartidor} se separó del núcleo; se rehace en la versión {} y sus sesiones reciben foto", self.nucleo.version());
        self.publicar(None);
        self.carga.rehecha();
        self.encargar(repartidor, Encargo::Replica(Box::new(self.nucleo.replica())));
    }

    /// La ficha de una sesión que su repartidor aún atiende.
    fn ficha(&self, sesion: SesionId) -> Option<&Ficha> {
        self.sesiones.get(&sesion).filter(|f| f.tx.upgrade().is_some())
    }

    /// El repartidor de una sesión que llega: las de una Facción van juntas (lo que ve la Facción se calcula una vez por repartidor); sin Facción, por su cuenta.
    // shortcut: la sesión se queda en su repartidor aunque su héroe cambie después de Facción (se la atiende igual, solo se comparte menos); moverla si una medida dice que pesa.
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
            ComandoSesion::Batalla { sesion, mensaje } => self.batalla(sesion, mensaje),
            ComandoSesion::Cronica { sesion, pedir } => {
                // La página la lee el hilo de la persistencia, no este (Sistema 6 §5.3); la respuesta va directa al canal de la sesión.
                let Some(tx) = self.sesiones.get(&sesion).and_then(|f| f.tx.upgrade()) else { return };
                let runtime = tokio::runtime::Handle::current();
                self.nucleo.pedir_cronica(pedir, Box::new(move |c| {
                    // También se llama desde el hilo de fotos. El cupo de la sesión limita las esperas.
                    if let Err(mpsc::error::TrySendError::Full(d)) = tx.try_send(Difusion::Cronica(c)) {
                        runtime.spawn(async move { let _ = tx.send(d).await; });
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
                // El relevo hereda la presencia incluso mientras espera su bienvenida.
                // Si falla, su propia baja programa la salida normal.
                if let Some(cuenta) = self.presentes.remove(&sesion) {
                    if let FinDeSesion::Reemplazada(nueva) = fin {
                        self.presentes.insert(nueva, cuenta);
                    } else if fin == FinDeSesion::Cierre && !self.presentes.values().any(|c| *c == cuenta) {
                        self.presencia(&cuenta, false);
                    }
                }
            }
            ComandoSesion::Admin(PeticionAdmin::Estado { respuesta }) => {
                let _ = respuesta.send(EstadoNucleo { version: self.nucleo.version(), instante: self.nucleo.ahora() });
            }
            ComandoSesion::Admin(PeticionAdmin::Respaldo { destino, respuesta, continuar }) => {
                let r = self.nucleo.respaldar(&destino).map(|()| EstadoNucleo { version: self.nucleo.version(), instante: self.nucleo.ahora() });
                if respuesta.send(r).is_ok() {
                    let _ = continuar.await;
                }
            }
            ComandoSesion::Admin(PeticionAdmin::CatalogoMisiones { respuesta }) => {
                let _ = respuesta.send(self.nucleo.recurrentes().catalogo.a_json().to_string());
            }
            ComandoSesion::Admin(PeticionAdmin::MisionesUnicas { respuesta }) => {
                let _ = respuesta.send(self.nucleo.estado().misiones.catalogo.a_json().to_string());
            }
            ComandoSesion::Admin(PeticionAdmin::Carga { activo, detalle, respuesta }) => {
                self.carga.fijar(activo, detalle);
                let _ = respuesta.send(self.carga.estado().to_string());
            }
        }
    }

    /// Una sesión que pide entrar: el hilo principal pone el mundo al día, le da su repartidor y conecta a su héroe; la `Bienvenida` y las fotos salen de la réplica de su repartidor,
    /// que para entonces ya repitió todo eso.
    fn conecta(&mut self, sesion: SesionId, identidad: servidor::Identidad, hola: pb::Hola, difusion: mpsc::Sender<Difusion>, respuesta: oneshot::Sender<Result<pb::Bienvenida, pb::ErrorSesion>>) {
        if hola.mundo_hash_conocido.as_deref().is_some_and(|h| h != self.nucleo.mundo_hash()) {
            let e = pb::ErrorSesion { codigo: "mundo_distinto".into(), mensaje: "el hash del mundo cambió".into(), fatal: true };
            let _ = respuesta.send(Err(e));
            return;
        }
        let (cliente, rol, moderador) = (identidad.cliente_id, hola.cliente(), identidad.rol == servidor::RolTecnico::Moderador);
        self.nucleo.pulso();
        // Una sola sesión viva por cliente: la que esta sustituye se va, esté en el repartidor que esté.
        if let Some((vieja, f)) = self.por_cliente.insert(cliente.clone(), sesion).and_then(|vieja| Some((vieja, self.sesiones.remove(&vieja)?))) {
            self.encargar(f.repartidor, Encargo::Desconecta(vieja));
        }
        let repartidor = self.repartidor_de(&cliente, rol);
        self.sesiones.insert(sesion, Ficha { cliente: cliente.clone(), rol, moderador, repartidor, tx: difusion.downgrade() });
        // El jugador que abre su socket entra en el mundo antes de su foto: cancela la salida que tuviera pendiente o vuelve con su columna (Proyecciones §7.1).
        if rol == pb::TipoCliente::ClienteUnity {
            self.presentes.insert(sesion, cliente.clone());
            self.presencia(&cliente, true);
        }
        self.publicar(None);
        self.encargar(repartidor, Encargo::Conecta { sesion, cliente, rol, moderador, hola, difusion, respuesta });
    }

    /// Presencia por la conexión (Proyecciones §7.1): abrir el socket del jugador de Unity conecta a su héroe y cerrar el último lo desconecta, con la salida a los
    /// 2:30 de la caída (quien cierra sesión a propósito manda antes `cerrarSesion` y sale ya). La orden la da el servidor en nombre de la cuenta y no pasa por la
    /// sesión: un rechazo (sin héroe, ya conectado, ya fuera) no deja rastro. Un bot lleva su presencia con sus propias órdenes. El id de la petición lleva la
    /// versión de antes, que una aceptada siempre sube: no se repite. A los mapas de los demás llega en el muestreo siguiente, como lo que el mundo hace solo, y no al momento a
    /// todos con cada jugador que entra o sale (escalado, 2026-12-08). Quien llama publica después los pasos.
    fn presencia(&mut self, cuenta: &str, conecta: bool) {
        let Some(heroe) = self.nucleo.heroe_de_cuenta(cuenta).map(|h| h.heroe.id) else { return };
        let (comando, que) = if conecta { (Comando::Conectarse { heroe }, "conecta") } else { (Comando::Desconectarse { heroe }, "desconecta") };
        let id = format!("presencia:{que}:v{}", self.nucleo.version());
        self.nucleo.aplicar(Peticion::nueva(cuenta, &id, comando));
    }

    // ───────────────────────────── Órdenes ─────────────────────────────

    fn orden(&mut self, sesion: SesionId, orden: pb::Orden, recibida: Option<Pared>) {
        let Some(f) = self.ficha(sesion) else { return };
        let (cliente, admin, moderador, bot, repartidor) = (f.cliente.clone(), f.rol == pb::TipoCliente::ClienteAdminWeb, f.moderador, f.rol == pb::TipoCliente::ClienteBot, f.repartidor);
        let servidor_de_batalla = f.rol == pb::TipoCliente::ClienteServidorBatalla;
        let tipo = self.carga.detalle().then(|| carga::tipo_de_orden(&orden.cuerpo));
        let id = orden.peticion_id.clone();
        // El moderador ve la partida (el ámbito `ADMIN`) y no da órdenes (Proyecciones §2.2, 5E); el servidor de batalla arbitra y no juega (Batalla_Unity_Ciclo §8.8; revisión del
        // 2026-11-29, hallazgo 107: con su cuenta podía crearse un héroe y arbitrar después su propia batalla).
        let traducida = if moderador {
            Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el moderador ve la partida y no da órdenes", self.nucleo.version()))
        } else if servidor_de_batalla {
            Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el servidor de batalla arbitra y no da órdenes", self.nucleo.version()))
        } else {
            ordenes::traducir(&self.nucleo, &orden, &cliente, admin, bot)
        };
        let respuesta = match traducida {
            Ok(p) => {
                let fase = self.carga.inicio_detalle();
                let r = self.nucleo.aplicar(p);
                self.carga.fase("aplicar órdenes", fase);
                // Causalidad: primero TODAS las Delta (las de eventos que vencieron justo antes y las de esta orden)...
                self.publicar(Some(sesion));
                r
            }
            Err(r) => r,
        };
        if let (Some(tipo), Resultado::Rechazada { codigo, .. }) = (&tipo, &respuesta.resultado) {
            self.carga.rechazo(tipo, codigo);
        }
        let cambio_de_reloj = respuesta.aceptada() && matches!(orden.cuerpo, Some(Cuerpo::ControlarReloj(_)));
        // ...y después el resultado, por el repartidor de la sesión.
        let difusion = Difusion::Resultado(resultado_orden(&id, &respuesta, &|b| self.nucleo.uuid_de_batalla(b)));
        self.encargar(repartidor, Encargo::Resultado { sesion, difusion, recibida, tipo });
        if cambio_de_reloj {
            for i in 0..self.repartidores.len() {
                self.encargar(i, Encargo::AvisoDeReloj);
            }
        }
    }

    /// Un mensaje del servidor de batalla (Batalla_Unity_Ciclo §8): se aplica como una orden del núcleo con el actor `batalla-servidor:<id>` (el id de su cliente)
    /// y su respuesta, si es un rechazo, vuelve a esa sesión como un `Aviso` con el código estable (el contrato 05 todavía no tiene un acuse por mensaje: es de la
    /// fase 4H). Repetir un mensaje ya aplicado no cambia nada ni avisa de nada.
    fn batalla(&mut self, sesion: SesionId, mensaje: pb::MensajeDeServidorDeBatalla) {
        let Some(f) = self.ficha(sesion) else { return };
        let (servidor, repartidor) = (f.cliente.clone(), f.repartidor);
        let envio_id = mensaje.envio_id;
        let (nombre, battle_id) = identificar(&mensaje);
        let respuesta = match self.traducir_batalla(mensaje) {
            Ok((peticion_id, comando)) => {
                let r = self.nucleo.aplicar(Peticion::de_servidor_de_batalla(&servidor, &peticion_id, comando));
                // Lo que el mensaje cambió (una revisión nueva del ticket, por ejemplo) sale antes del acuse.
                self.publicar(Some(sesion));
                r
            }
            Err(r) => r,
        };
        let (resultado, rechazo) = resultado_y_rechazo(&respuesta);
        let acuse = pb::AcuseBatalla { envio_id, mensaje: nombre.into(), battle_id, resultado: resultado as i32, rechazo };
        let difusion = Difusion::Batalla(pb::MensajeParaServidorDeBatalla { cuerpo: Some(pb::mensaje_para_servidor_de_batalla::Cuerpo::Acuse(acuse)) });
        self.encargar(repartidor, Encargo::Resultado { sesion, difusion, recibida: None, tipo: None });
    }

    /// Del mensaje del contrato al comando del núcleo, con el id de petición con que se recuerda (un reintento idéntico responde como duplicado).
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
                // El servidor lo pone el núcleo con la credencial del actor.
                let asignacion = Asignacion { intento: a.intento_asignacion_id, servidor: String::new(), revision: a.ticket_revision, instancia, tokens: tokens(a.tokens_participante)? };
                (peticion, Comando::RegistrarAsignacion { batalla: id, asignacion })
            }
            Cuerpo::Tokens(t) => {
                version_de_esquema(t.schema_version)?;
                // La petición se recuerda por su contenido: unos tokens nuevos del mismo intento no son un reintento del mensaje anterior.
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
        // Las batallas de la réplica inicial ya se entregan en la bienvenida de cada servidor.
        self.publicar_batallas();
        while let Some(e) = encargos.blocking_recv() {
            let inicio = self.carga.inicio();
            self.atender(e);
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
                let _ = self.avisos.send(AvisoDeRepartidor::Vistas);
            }
            self.carga.ocupado(inicio);
        }
    }

    fn atender(&mut self, e: Encargo) {
        // Con la réplica separada, los pasos ya no se pueden repetir (la nueva los trae aplicados) y lo demás espera a que llegue, en su orden.
        if self.separado && !matches!(e, Encargo::Pasos { .. } | Encargo::Replica(_)) {
            return self.aplazados.push(e);
        }
        match e {
            Encargo::Pasos { pasos, version, huella, causante, parado } => {
                if self.separado {
                    return;
                }
                let fase = self.carga.inicio_detalle();
                // Una réplica que ya no es como el núcleo puede tropezar donde él no tropieza: un pánico al repetir también es haberse separado, y no tumba el servicio.
                let repetir = std::panic::AssertUnwindSafe(|| pasos.into_iter().all(|p| self.nucleo.seguir(p).is_none_or(|r| r.aceptada())));
                let repetidos = std::panic::catch_unwind(repetir).unwrap_or(false);
                let igual = repetidos && self.nucleo.version() == version && huella.is_none_or(|h| h == self.nucleo.hash_estado());
                self.carga.fase("repetir", fase);
                if !igual {
                    self.separado = true;
                    let _ = self.avisos.send(AvisoDeRepartidor::Separado(self.indice));
                    return;
                }
                self.distribuir(causante, parado);
            }
            Encargo::Conecta { sesion, cliente, rol, moderador, hola, difusion, respuesta } => self.conecta(sesion, cliente, rol, moderador, hola, difusion, respuesta),
            Encargo::Vista { sesion, vista } => self.vista(sesion, vista),
            Encargo::Resultado { sesion, difusion, recibida, tipo } => {
                if self.mesa.get(sesion).is_some_and(|s| !depositar(&s.tx, difusion)) {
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
                // Lo que cada sesión tiene salió de la réplica vieja: foto de todos sus ámbitos con la nueva.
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

    /// Pone al día el padrón del chat: la ficha de `solo` o, sin ella, la de cada sesión de jugador de Unity, que va a la centralita solo si cambió desde la última.
    fn fichas_de_chat(&mut self, solo: Option<SesionId>) {
        if let Some(c) = &self.centralita {
            self.mesa.fichas_de_chat(&self.nucleo, c, solo);
        }
    }

    /// Un `Aviso` suelto a una sesión (un rechazo que no es de una orden).
    fn avisar(&mut self, sesion: SesionId, codigo: &str, mensaje: String) {
        let Some(s) = self.mesa.get(sesion) else { return };
        if !depositar(&s.tx, Difusion::Aviso(pb::Aviso { codigo: codigo.into(), mensaje, reloj: None })) {
            self.mesa.quitar(sesion);
        }
    }

    // ───────────────────────────── Conexión y reanudación ─────────────────────────────

    fn conecta(
        &mut self,
        sesion: SesionId,
        cliente: String,
        rol: pb::TipoCliente,
        moderador: bool,
        hola: pb::Hola,
        tx: mpsc::Sender<Difusion>,
        respuesta: oneshot::Sender<Result<pb::Bienvenida, pb::ErrorSesion>>,
    ) {
        let v = self.nucleo.version();
        let servidor_de_batalla = (rol == pb::TipoCliente::ClienteServidorBatalla).then(|| cliente.clone());
        let mut s = Sesion::nueva(&self.nucleo, cliente, rol, tx.clone());
        s.moderador = moderador;
        // Por cada ámbito al que tiene derecho: reanuda si el cliente conserva una versión que el registro alcanza; si no, foto.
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
        // El tramo que le falta a lo que reanuda, de la versión más vieja que conserva; de los hechos, solo los posteriores a la mayor que declara (los anteriores ya los oyó).
        let oido = hola.versiones_conocidas.values().copied().max().unwrap_or(0);
        let mut cubos = match reanudan.values().min() {
            Some(&k) => self.mesa.repartir(&self.nucleo, self.nucleo.cambios_desde(k).into_iter().flatten(), Some(Reanuda { sesion, oido })),
            None => BTreeMap::new(),
        };
        // La plaza cuyo interior avanzó desde la secuencia que trae el cliente (el paso de minuto no está en el registro del mundo) se le manda entera; en `ADMIN`, cada plaza con la secuencia que el
        // cliente da para la clave de su ámbito (`ASENTAMIENTO:as-N`). Una secuencia mayor que la de hoy solo puede llegar aquí en `ADMIN` (en `ASENTAMIENTO` pide foto): esa plaza también va entera.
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
                    // Lo que no pasa por el registro (6G: los alijos de `HEROE`; en `ADMIN`, la tecnología con sus contadores y los Aedas itinerantes) va entero en la misma `Delta`.
                    (Some(mut d), _) => {
                        d.cambios.extend(self.mesa.fuera_del_registro(&self.nucleo, sesion, a));
                        // Y en `FACCION`, lo que el paso de minuto cambió de sus plazas desde la secuencia que el cliente declara (2026-11-04); la plaza que la `Delta` ya trae entera, no.
                        if let Ambito::Faccion(f) = a {
                            let enteras: std::collections::BTreeSet<(i32, String)> = d.cambios.iter().filter(|c| c.reemplaza).map(|c| (c.entidad, c.id.clone())).collect();
                            let propias = self.mesa.propias_al_reanudar(&self.nucleo, sesion, f, &propias_conocidas(&hola));
                            d.cambios.extend(propias.into_iter().filter(|c| !enteras.contains(&(c.entidad, c.id.clone()))));
                        }
                        (pb::DecisionReanudacion::ReanudaConDeltas, Some(Difusion::Delta(d)))
                    }
                    // El mundo no se movió pero el interior de sus plazas sí: en `FACCION`, una `Delta` de la versión que tiene a la misma con su cambio parcial (2026-11-04).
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
                    // Nada del registro que el cliente vea, pero un hecho sumó a los contadores de los logros desde su versión (2026-12-02: una batalla ajena no toca su `HEROE`): lo de
                    // fuera del registro.
                    (None, _) if k < self.nucleo.contadores_en() => {
                        let fuera = self.mesa.fuera_del_registro(&self.nucleo, sesion, a);
                        if fuera.is_empty() {
                            (pb::DecisionReanudacion::ReanudaSinNovedad, None)
                        } else {
                            let d = pb::Delta { ambito: Some(a.a_contrato(&|b| self.nucleo.uuid_de_batalla(b))), desde: k, hasta: v, cambios: fuera, eventos: Vec::new(), niebla: None, ..Default::default() };
                            (pb::DecisionReanudacion::ReanudaConDeltas, Some(Difusion::Delta(d)))
                        }
                    }
                    // Lo tocado no cambió nada que el cliente vea (la ficha de la plaza sin cambios): nada que mandar. Sin novedad, el mundo no se movió: lo de fuera del registro se da por sabido.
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
        // Al terminar de reanudar el cliente tiene cada plaza de sus ámbitos como está ahora (la de la `Foto`, la entera de la `Delta` o la que ya tenía, igual a la de hoy): contra ellas se calculan los
        // cambios que vienen.
        if let Some(s) = self.mesa.get(sesion) {
            let plazas = s.abiertos.keys().flat_map(|&a| plazas_de(&self.nucleo, a)).collect();
            let campamento = s.abiertos.keys().find_map(|a| if let Ambito::Campamento(c) = a { Some(*c) } else { None }).and_then(|c| crate::proyeccion::interior::CampamentoVisto::de(&self.nucleo, c, s.espectador()));
            let s = self.mesa.get_mut(sesion).expect("existe");
            (s.plazas, s.campamento) = (plazas, campamento);
        }
        // Un servidor de batalla que llega recibe las batallas que esperan servidor y las que ya tenía asignadas.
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

    /// Lo que ve un jugador sin héroe: de cada campamento de mercenarios, dónde está y cuántos viven en él (`Bienvenida.campamentos_para_elegir`), con cuántos lo eligieron para nacer.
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

    // ───────────────────────────── El interés en el mapa ─────────────────────────────

    /// `CambiarVista`: fija el rectángulo. Si la `VISTA` aún no estaba abierta, la abre con su `Foto`; si ya lo estaba, el mismo rectángulo no manda nada y otro manda una `Delta` con lo que
    /// entra y sale, como el muestreo (vacía si nada entra ni sale) (2026-12-07, recorte de tráfico: antes se mandaba la `Foto` entera, con toda la niebla, en cada `CambiarVista`). Sin Facción, o en una sesión que no es
    /// de jugador, no hay `VISTA`: `Aviso{vista.sin_derecho}`; un rectángulo al revés o incompleto: `Aviso{vista.invalida}`.
    /// `VISTA` no viaja en la `Bienvenida` ni se reanuda (el rectángulo es de la sesión: al reconectar, el cliente la vuelve a pedir) y el cliente no puede cerrarla. Lo que se ve se reconcilia tras cada
    /// reparto y en el muestreo de [`MUESTREO_VISTA_MS`]: lo que sale del rectángulo o deja de verse, aunque nada lo toque, sale con `QUITA` en el muestreo siguiente.
    /// Con el mapa cerrado, `pausa` (2026-12-07): la `VISTA` abierta deja de seguir el rectángulo (ver `Mesa::reconciliar_vistas`) y nada se contesta; el `CambiarVista` siguiente con su
    /// rectángulo la reanuda y se contesta siempre, con la `Delta` de lo que cambió y su `peticion` en `peticion_vista`; con `peticion`, también el mismo rectángulo sin pausa (una
    /// `Delta` vacía).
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
        // El mismo rectángulo sin pausa no cambia nada; pero si trae `peticion`, se contesta igual (con una `Delta` vacía): el freno de la sesión pudo pisar una pausa con él y quien
        // la pidió espera su respuesta.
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

    // ───────────────────────────── Reparto de cambios ─────────────────────────────

    /// Reparte a cada sesión lo que cambió desde la última entrega. Primero los derechos (`Revocado` y `Foto` de los ámbitos que cambian) y después, de cada ámbito abierto, una sola `Delta`
    /// con todo lo que le toca: una pasada por los registros agrupa por ámbito (no se recorre el registro una vez por sesión). `causante` es la sesión cuya orden se acaba de aplicar.
    fn distribuir(&mut self, causante: Option<SesionId>, parado: bool) {
        let hasta = self.nucleo.version();
        let mut envios: Vec<(SesionId, Difusion)> = Vec::new();
        // El mundo puede no haber avanzado y el interior de una plaza sí (el paso de minuto no sube la versión): los registros que faltan son los de `entregada` a `hasta`, quizá ninguno.
        let registros = if hasta == self.entregada { Some(Vec::new()) } else { self.nucleo.cambios_desde(self.entregada).map(|r| r.collect::<Vec<&CambioVersion>>()) };
        let mut fase = self.carga.inicio_detalle();
        // Lo que se ve (05 §3, decisiones del autor del 2026-10-24 y del 2026-12-08): en cada muestreo, todas las vistas; tras una orden, al momento solo la de quien la dio (la causalidad es
        // suya) y las demás en el muestreo siguiente; tras un cambio que no viene de una orden, también en el muestreo siguiente (con miles de jugadores pasan varias cosas solas por segundo y
        // cada una repasaba el mapa de todos); con el reloj parado (no hay muestreo que esperar), todas al momento.
        let ahora = self.nucleo.ahora();
        let todas = ahora >= self.proxima_vista || (hasta != self.entregada && parado);
        match registros {
            Some(registros) => {
                self.mesa.reasignar_heroes(&self.nucleo, registros.iter().copied());
                // Si la tanda solo tocó héroes (lo más común: un bot recluta, compra o se mueve), los derechos que cambian son los de las sesiones de esos héroes; los
                // de las demás dependen de su propio héroe, de Facciones, plazas, campamentos y batallas (revisión del 2026-11-29: antes se recalculaban todas en
                // cada orden). Un héroe que ya no existe no dice de quién era: entonces todas.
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
                    // Una columna que para o arranca no toca a sus héroes, pero puede darles o quitarles el `CAMPAMENTO` de la puerta en que para (2026-11-10).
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
                    // Sin `Delta` el cliente sigue en la versión que tenía; la plaza que se recuerda sí avanza (su secuencia interior), para no compararla otra vez hasta el paso siguiente.
                    let version = if d.is_some() { hasta } else { k };
                    envios.extend(d.map(|d| (id, Difusion::Delta(d))));
                    avances.push((id, a, version, plazas, campamento));
                }
                for (id, a, version, plazas, campamento) in avances {
                    self.mesa.avanzar(&self.nucleo, id, a, version, plazas, campamento);
                }
                self.carga.fase("derechos y deltas", fase);
                fase = self.carga.inicio_detalle();
                // Lo que no pasa por el registro va como las vistas (2026-12-08, escalado: repasar todas las sesiones en cada reparto era lo que más ocupaba al actor con 1.000): a todas en
                // cada muestreo, con el reloj parado o cuando una plaza da su paso de minuto (lo que más lo cambia), y a quien dio la orden, al momento.
                let minutos = std::mem::replace(&mut self.minutos, self.nucleo.minutos_dados());
                let repaso = if todas || parado || minutos != self.minutos { Some(None) } else { causante.map(Some) };
                if let Some(solo) = repaso {
                    // Lo que `ADMIN` ve (6G): los contadores de la tecnología y los Aedas itinerantes.
                    self.mesa.admin_al_dia(&self.nucleo, solo, &mut envios);
                    // Y lo que cobra cada campamento a quien está dentro: los precios siguen al stock de las plazas y a la reputación, sin subir la versión.
                    self.mesa.campamentos_al_dia(&self.nucleo, solo, &mut envios);
                    // Y el almacén local del pueblo a quien está dentro y es de su Facción (2026-10-29).
                    self.mesa.pueblos_al_dia(&self.nucleo, solo, &mut envios);
                }
                // Y lo que el paso de minuto cambia de las plazas de su Facción, a cada `FACCION` (2026-11-04): una orden no lo cambia, así que solo con todas.
                if repaso == Some(None) {
                    self.mesa.propias_al_dia(&self.nucleo, &mut envios);
                }
                self.carga.fase("fuera del registro", fase);
            }
            None => {
                // Se perdió registro (no debería ocurrir en vivo): foto completa de todos los ámbitos a todos.
                for id in self.mesa.ids() {
                    self.mesa.sincronizar(&self.nucleo, id, true, &mut envios);
                }
                self.carga.fase("derechos y deltas", fase);
            }
        }
        // Los alijos a la vista del `HEROE` (6G) se renuevan igual, con la columna que anda.
        let inicio = self.carga.inicio();
        if todas || (hasta != self.entregada && causante.is_some()) {
            let solo = if todas { None } else { causante };
            let fase = self.carga.inicio_detalle();
            self.mesa.reconciliar_vistas(&self.nucleo, solo, &mut envios);
            self.carga.fase("vistas", fase);
            let fase = self.carga.inicio_detalle();
            self.mesa.reconciliar_alijos(&self.nucleo, solo, causante, &mut envios);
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
        // La región cambia sin que el núcleo dé un paso (las columnas se mueven con el reloj): cada tanda, que llega al menos cada 500 ms con el reloj en marcha, repasa el padrón.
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

    // ───────────────────────────── Tickets para los servidores de batalla ─────────────────────────────

    /// El ticket vigente de una batalla y sus incorporaciones vigentes con secuencia mayor que `desde`.
    fn mensajes_de(&self, b: &Batalla, con_ticket: bool, desde: u32) -> Vec<pb::MensajeParaServidorDeBatalla> {
        use pb::mensaje_para_servidor_de_batalla::Cuerpo;
        let mensaje = |c| pb::MensajeParaServidorDeBatalla { cuerpo: Some(c) };
        let nuevas = self.nucleo.incorporaciones_vigentes(b.id).into_iter().filter(|i| i.secuencia > desde);
        con_ticket.then(|| mensaje(Cuerpo::Ticket(ticket(&self.nucleo, b)))).into_iter().chain(nuevas.map(|i| mensaje(Cuerpo::Incorporacion(incorporacion(&self.nucleo, b, i))))).collect()
    }

    /// Lo que un servidor de batalla que acaba de conectar necesita: las batallas que esperan servidor y las que ya tenía asignadas, cada una con su ticket y sus incorporaciones.
    fn batallas_de(&self, servidor: &str) -> Vec<pb::MensajeParaServidorDeBatalla> {
        let t = self.nucleo.ahora();
        let suyas = |b: &&Batalla| b.pendiente_de_asignar(t) || (b.activa(t) && b.asignacion.as_ref().is_some_and(|a| a.servidor == servidor));
        self.nucleo.batallas().filter(suyas).flat_map(|b| self.mensajes_de(b, true, 0)).collect()
    }

    /// Publica a los servidores de batalla conectados lo que cambió en las batallas activas (decisión 7 del autor: el ticket va a todos y gana la primera asignación). El ticket sale cuando la
    /// batalla queda pendiente de asignar con una revisión que aún no se mandó (al abrirse, al acabar la convocatoria de un asedio y al reabrirse tras una salida previa al inicio); las
    /// incorporaciones, a todos mientras nadie la tiene y solo al servidor de la asignación después. Sin ningún servidor que deba oírlo no se proyecta nada (4H T6): se anota como publicado y el que
    /// llegue lo recoge entero (`batallas_de`).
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
            // Con la batalla asignada, solo el servidor que la tiene oye sus incorporaciones.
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

/// El resultado de una orden (o de un mensaje del servidor de batalla) en el contrato, y su rechazo si lo hubo.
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

/// Qué mensaje es y de qué batalla (para el acuse, aunque el mensaje no se pueda traducir).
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

/// La secuencia interior con que el cliente que reanuda tiene cada plaza de su Facción en `FACCION` (2026-11-04): `PROPIA:as-N` en `Hola.versiones_interiores_conocidas`.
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
            sesiones: HashMap::new(), por_cliente: HashMap::new(), presentes: BTreeMap::new(),
            carga: Medidor::nuevo(None, None, 1), tandas: 0,
        };
        (principal, rx)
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
    fn nuc_08_perder_el_repartidor_no_debe_derrumbar_al_principal() {
        let (mut p, rx) = principal_de_prueba();
        drop(rx);
        p.encargar(0, Encargo::AvisoDeReloj);
        assert!(!p.repartidores[0].tx.is_closed());
    }
}

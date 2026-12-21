//! El modo «tráfico» (2026-12-07, para medir cada optimización con datos reales): de qué está hecho lo que el motor manda a cada cliente.
//!
//! Apagado por defecto y en caliente ([`Trafico::fijar`]); apagado cuesta una lectura atómica por mensaje. Encendido, cada mensaje que sale por
//! la sesión se desglosa con [`desglose`] y se suma en contadores **acumulados**: solo crecen desde que se encendió, y quien lee saca la diferencia
//! entre dos lecturas (valen varios lectores y cualquier ventana). Los bytes enviados (comprimidos) de una trama se reparten entre sus partes en
//! proporción a sus bytes crudos. Lo que se sabe de cada cuenta (rol, héroe, si está conectada) se apunta siempre, al conectar y al desconectar.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

use contrato::v1::{mensaje_de_servidor as ms, AmbitoTipo, MensajeDeServidor, TipoCambio, TipoCliente, TipoEntidad};
use prost::Message as _;

/// Una parte de un mensaje y sus bytes en crudo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parte {
    /// La clase de entidad (`HEROE`, `ASENTAMIENTO`...), o `niebla`, `eventos` o `resto` (la cabecera, el ámbito, las versiones y las marcas de
    /// campo y longitud de cada parte).
    pub clase: &'static str,
    pub bytes: u64,
    /// Cuántas entidades (en una `Foto`) o cambios (en una `Delta`) de la clase; 0 en niebla, eventos y resto.
    pub n: u64,
    /// De esos cambios, cuántos son `QUITA`.
    pub quitas: u64,
}

/// Las partes de un `MensajeDeServidor`: suman su `encoded_len`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desglose {
    /// El `case` del cuerpo: `Bienvenida`, `Foto`, `Delta`, `ResultadoOrden`, `Pong`, `Revocado`, `Aviso`, `Error`, `Batalla`, `Cronica`, `Dicho`, `ChatRechazado`, `Ficha` o `AmigosConectados`.
    pub tipo: &'static str,
    /// En una `Foto` o una `Delta`, su ámbito (`HEROE`, `VISTA`...); en los demás, `None` y una sola parte `resto`.
    pub ambito: Option<&'static str>,
    pub partes: Vec<Parte>,
    /// Los bytes de cada campo de las entidades, por (clase, campo), sumados en el mensaje: para saber qué ventana del cliente paga qué (2026-12-07).
    pub campos: Vec<(&'static str, &'static str, u64)>,
}

/// Una parte `clase` más de `bytes` en `partes`, agrupada con las de su clase.
fn sumar(partes: &mut Vec<Parte>, clase: &'static str, bytes: usize, n: u64, quitas: u64) {
    let i = partes.iter().position(|p| p.clase == clase).unwrap_or_else(|| {
        partes.push(Parte { clase, bytes: 0, n: 0, quitas: 0 });
        partes.len() - 1
    });
    let p = &mut partes[i];
    (p.bytes, p.n, p.quitas) = (p.bytes + bytes as u64, p.n + n, p.quitas + quitas);
}

fn nombre_ambito(a: &Option<contrato::v1::Ambito>) -> &'static str {
    a.as_ref().and_then(|a| AmbitoTipo::try_from(a.tipo).ok()).map_or("?", |t| t.as_str_name().trim_start_matches("AMBITO_"))
}

fn nombre_entidad(t: i32) -> &'static str {
    TipoEntidad::try_from(t).map_or("?", |t| t.as_str_name())
}

/// El desglose de un mensaje (sin los `nombres_heroes`, que la sesión añade después y se cuentan aparte).
pub fn desglose(m: &MensajeDeServidor) -> Desglose {
    let (mut partes, mut campos) = (Vec::new(), Vec::new());
    let mut por_campo = |clase: &'static str, e: &contrato::v1::Entidad| {
        for (campo, bytes) in contrato::campos::bytes_por_campo(e) {
            match campos.iter_mut().find(|(c, n, _): &&mut (&str, &str, u64)| *c == clase && *n == campo) {
                Some((_, _, b)) => *b += bytes,
                None => campos.push((clase, campo, bytes)),
            }
        }
    };
    let (tipo, ambito) = match &m.cuerpo {
        Some(ms::Cuerpo::Foto(f)) => {
            for e in &f.entidades {
                let clase = e.cuerpo.as_ref().map_or("?", |c| nombre_entidad(contrato::almacen::clave(c).0));
                sumar(&mut partes, clase, e.encoded_len(), 1, 0);
                por_campo(clase, e);
            }
            if let Some(n) = &f.niebla {
                sumar(&mut partes, "niebla", n.encoded_len(), 0, 0);
            }
            ("Foto", Some(nombre_ambito(&f.ambito)))
        }
        Some(ms::Cuerpo::Delta(d)) => {
            for c in &d.cambios {
                sumar(&mut partes, nombre_entidad(c.entidad), c.encoded_len(), 1, (c.tipo == TipoCambio::CambioQuita as i32) as u64);
                if let Some(e) = &c.datos {
                    por_campo(nombre_entidad(c.entidad), e);
                }
            }
            if !d.eventos.is_empty() {
                sumar(&mut partes, "eventos", d.eventos.iter().map(|e| e.encoded_len()).sum(), 0, 0);
            }
            if let Some(n) = &d.niebla {
                sumar(&mut partes, "niebla", n.encoded_len(), 0, 0);
            }
            ("Delta", Some(nombre_ambito(&d.ambito)))
        }
        Some(ms::Cuerpo::Bienvenida(_)) => ("Bienvenida", None),
        Some(ms::Cuerpo::Resultado(_)) => ("ResultadoOrden", None),
        Some(ms::Cuerpo::Pong(_)) => ("Pong", None),
        Some(ms::Cuerpo::Revocado(_)) => ("Revocado", None),
        Some(ms::Cuerpo::Aviso(_)) => ("Aviso", None),
        Some(ms::Cuerpo::Error(_)) => ("Error", None),
        Some(ms::Cuerpo::Batalla(_)) => ("Batalla", None),
        Some(ms::Cuerpo::Cronica(_)) => ("Cronica", None),
        // Del chat solo se cuentan mensajes y bytes: el desglose no mira el texto.
        Some(ms::Cuerpo::Dicho(_)) => ("Dicho", None),
        Some(ms::Cuerpo::ChatRechazado(_)) => ("ChatRechazado", None),
        Some(ms::Cuerpo::Ficha(_)) => ("Ficha", None),
        Some(ms::Cuerpo::AmigosConectados(_)) => ("AmigosConectados", None),
        None => ("vacio", None),
    };
    let dentro: u64 = partes.iter().map(|p| p.bytes).sum();
    sumar(&mut partes, "resto", (m.encoded_len() as u64 - dentro) as usize, 0, 0);
    Desglose { tipo, ambito, partes, campos }
}

/// Mensajes, bytes en crudo y bytes enviados de una clave; en las de entidad, además cuántas entidades o cambios y cuántos `QUITA`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cifras {
    pub mensajes: u64,
    pub crudo: u64,
    /// Su parte de los bytes que salieron (con zstd si la trama se comprimió); con decimales, por el reparto proporcional.
    pub enviado: f64,
    pub n: u64,
    pub quitas: u64,
}

impl Cifras {
    fn mas(&mut self, crudo: u64, enviado: f64) {
        self.mensajes += 1;
        self.crudo += crudo;
        self.enviado += enviado;
    }
}

/// Lo acumulado desde que se encendió el modo.
#[derive(Clone, Debug, Default)]
pub struct Acumulado {
    pub total: Cifras,
    /// Por tipo de mensaje ([`Desglose::tipo`]).
    pub por_mensaje: BTreeMap<&'static str, Cifras>,
    /// Por (ámbito, `foto` | `delta`).
    pub por_ambito: BTreeMap<(&'static str, &'static str), Cifras>,
    /// Por (ámbito, `foto` | `delta`, clase de [`Parte`]): las entidades y, con su nombre, `niebla`, `eventos` y `resto`.
    pub por_parte: BTreeMap<(&'static str, &'static str, &'static str), Cifras>,
    /// Por (ámbito, `foto` | `delta`, clase, campo): lo que pesa cada campo de las entidades (`mensajes` cuenta las veces que viajó).
    pub por_campo: BTreeMap<(&'static str, &'static str, &'static str, &'static str), Cifras>,
    /// Los `nombres_heroes` que la sesión añade a los mensajes.
    pub nombres: Cifras,
}

/// Una cuenta: lo que se sabe de ella y su tráfico acumulado, que sobrevive a las reconexiones.
#[derive(Clone, Debug, Default)]
pub struct Jugador {
    /// `humano` (Unity), `bot`, `admin` o `batalla`.
    pub rol: &'static str,
    /// El héroe de su última `Bienvenida`.
    pub heroe_id: Option<String>,
    /// Sesiones abiertas ahora (más de una solo un momento, mientras una nueva sustituye a la vieja).
    pub sesiones: u32,
    pub total: Cifras,
    /// Por ámbito (sin distinguir foto y delta); lo que no es de un ámbito, en `otros`.
    pub por_ambito: BTreeMap<&'static str, Cifras>,
}

/// Una lectura del modo tráfico.
#[derive(Clone, Debug, Default)]
pub struct Lectura {
    pub activo: bool,
    /// Desde cuándo se acumula (ms desde 1970; 0 si nunca se encendió) y cuándo se leyó.
    pub desde_ms: i64,
    pub ahora_ms: i64,
    pub acumulado: Acumulado,
    /// Por cuenta (`Identidad::cliente_id`).
    pub jugadores: BTreeMap<String, Jugador>,
}

#[derive(Debug, Default)]
struct Estado {
    desde_ms: i64,
    acumulado: Acumulado,
    jugadores: HashMap<String, Jugador>,
}

/// El modo tráfico: va en [`crate::MetricasRed`], compartido por todas las sesiones.
#[derive(Debug, Default)]
pub struct Trafico {
    activo: AtomicBool,
    // shortcut: un solo Mutex para todas las sesiones con el modo encendido (apagado no se toca); contadores por sesión si el candado se nota en la medida de carga.
    estado: Mutex<Estado>,
}

pub(crate) fn ahora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn rol(t: TipoCliente) -> &'static str {
    match t {
        TipoCliente::ClienteUnity => "humano",
        TipoCliente::ClienteBot => "bot",
        TipoCliente::ClienteAdminWeb => "admin",
        TipoCliente::ClienteServidorBatalla => "batalla",
        TipoCliente::NoEspecificado => "?",
    }
}

impl Trafico {
    fn estado(&self) -> std::sync::MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn activo(&self) -> bool {
        self.activo.load(Ordering::Relaxed)
    }

    /// Lo enciende o lo apaga. Encender estando apagado pone los acumulados a cero (también los de cada cuenta) y empieza a contar desde ahora.
    pub fn fijar(&self, activo: bool) {
        let mut e = self.estado();
        if activo && !self.activo() {
            e.desde_ms = ahora_ms();
            e.acumulado = Acumulado::default();
            e.jugadores.retain(|_, j| j.sesiones > 0);
            for j in e.jugadores.values_mut() {
                (j.total, j.por_ambito) = Default::default();
            }
        }
        self.activo.store(activo, Ordering::Relaxed);
    }

    /// Una sesión de `cuenta` entró (con su `Bienvenida`). Se apunta siempre, con el modo encendido o no.
    pub fn conecta(&self, cuenta: &str, tipo: TipoCliente, heroe_id: Option<String>) {
        let mut e = self.estado();
        let j = e.jugadores.entry(cuenta.to_owned()).or_default();
        (j.rol, j.heroe_id) = (rol(tipo), heroe_id);
        j.sesiones += 1;
    }

    /// Una sesión de `cuenta` que había entrado terminó.
    pub fn desconecta(&self, cuenta: &str) {
        if let Some(j) = self.estado().jugadores.get_mut(cuenta) {
            j.sesiones = j.sesiones.saturating_sub(1);
        }
    }

    /// Cuenta un mensaje que salió hacia `cuenta` (`None`: aún sin identificar): `d` su desglose, `nombres` los bytes de `nombres_heroes`, `crudo` el total
    /// sin comprimir (con los nombres) y `enviado` los que salieron. No mira si el modo está encendido: eso lo hace quien llama.
    pub fn contar(&self, cuenta: Option<&str>, d: &Desglose, nombres: u64, crudo: u64, enviado: u64) {
        let parte = |b: u64| if crudo == 0 { 0.0 } else { enviado as f64 * b as f64 / crudo as f64 };
        let mut e = self.estado();
        let a = &mut e.acumulado;
        a.total.mas(crudo, enviado as f64);
        a.por_mensaje.entry(d.tipo).or_default().mas(crudo, enviado as f64);
        if nombres > 0 {
            a.nombres.mas(nombres, parte(nombres));
        }
        let forma = if d.tipo == "Foto" { "foto" } else { "delta" };
        if let Some(ambito) = d.ambito {
            a.por_ambito.entry((ambito, forma)).or_default().mas(crudo, enviado as f64);
            for p in &d.partes {
                let c = a.por_parte.entry((ambito, forma, p.clase)).or_default();
                c.mas(p.bytes, parte(p.bytes));
                (c.n, c.quitas) = (c.n + p.n, c.quitas + p.quitas);
            }
            for &(clase, campo, b) in &d.campos {
                a.por_campo.entry((ambito, forma, clase, campo)).or_default().mas(b, parte(b));
            }
        }
        if let Some(j) = cuenta.and_then(|c| e.jugadores.get_mut(c)) {
            j.total.mas(crudo, enviado as f64);
            j.por_ambito.entry(d.ambito.unwrap_or("otros")).or_default().mas(crudo, enviado as f64);
        }
    }

    pub fn leer(&self) -> Lectura {
        let e = self.estado();
        Lectura {
            activo: self.activo(),
            desde_ms: e.desde_ms,
            ahora_ms: ahora_ms(),
            acumulado: e.acumulado.clone(),
            jugadores: e.jugadores.iter().map(|(k, j)| (k.clone(), j.clone())).collect(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use contrato::v1::{entidad::Cuerpo, Ambito, Cambio, Delta, Entidad, EventoDominio, Foto, Heroe, NieblaProyectada};

    fn heroe(id: &str) -> Entidad {
        Entidad { cuerpo: Some(Cuerpo::Heroe(Heroe { id: id.into(), ..Default::default() })) }
    }

    #[test]
    fn el_desglose_de_una_foto_y_una_delta_suma_el_mensaje_por_clase() {
        let h = heroe("heroe-1");
        let foto = MensajeDeServidor {
            secuencia: 2,
            cuerpo: Some(ms::Cuerpo::Foto(Foto {
                ambito: Some(Ambito { tipo: AmbitoTipo::AmbitoVista as i32, id: "VISTA:f-1".into() }),
                version: 7,
                entidades: vec![h.clone(), heroe("heroe-22")],
                niebla: Some(NieblaProyectada::default()),
            })),
            ..Default::default()
        };
        let d = desglose(&foto);
        assert_eq!((d.tipo, d.ambito), ("Foto", Some("VISTA")));
        let heroes = &d.partes[0];
        assert_eq!((heroes.clase, heroes.n, heroes.bytes), ("HEROE", 2, (h.encoded_len() + heroe("heroe-22").encoded_len()) as u64));
        // por campo: los dos `id` (marca, longitud y 7 u 8 letras)
        assert_eq!(d.campos, [("HEROE", "id", 9 + 10)]);
        assert_eq!(d.partes[1], Parte { clase: "niebla", bytes: 0, n: 0, quitas: 0 });
        assert_eq!(d.partes[2].clase, "resto");
        assert_eq!(d.partes.iter().map(|p| p.bytes).sum::<u64>(), foto.encoded_len() as u64);

        let quita = Cambio { tipo: TipoCambio::CambioQuita as i32, entidad: TipoEntidad::Ejercito as i32, id: "ej-3".into(), ..Default::default() };
        let actualiza = Cambio { tipo: TipoCambio::CambioActualiza as i32, entidad: TipoEntidad::Ejercito as i32, id: "ej-4".into(), datos: Some(h), reemplaza: true, ..Default::default() };
        let evento = EventoDominio { codigo: "algo".into(), ..Default::default() };
        let delta = MensajeDeServidor {
            secuencia: 3,
            cuerpo: Some(ms::Cuerpo::Delta(Delta {
                ambito: Some(Ambito { tipo: AmbitoTipo::AmbitoHeroe as i32, id: "HEROE:heroe-1".into() }),
                desde: 7,
                hasta: 8,
                cambios: vec![quita.clone(), actualiza.clone()],
                eventos: vec![evento.clone()],
                niebla: None,
                ..Default::default()
            })),
            ..Default::default()
        };
        let d = desglose(&delta);
        assert_eq!((d.tipo, d.ambito), ("Delta", Some("HEROE")));
        assert_eq!(d.partes[0], Parte { clase: "EJERCITO", bytes: (quita.encoded_len() + actualiza.encoded_len()) as u64, n: 2, quitas: 1 });
        assert_eq!(d.partes[1], Parte { clase: "eventos", bytes: evento.encoded_len() as u64, n: 0, quitas: 0 });
        assert_eq!(d.partes.iter().map(|p| p.bytes).sum::<u64>(), delta.encoded_len() as u64);

        // Lo enviado se reparte en proporción al crudo, y encender vuelve a cero lo acumulado pero no lo que se sabe de quien está conectado.
        let t = Trafico::default();
        t.conecta("ana", TipoCliente::ClienteUnity, Some("heroe-1".into()));
        t.fijar(true);
        let crudo = delta.encoded_len() as u64;
        t.contar(Some("ana"), &d, 0, crudo, crudo / 2);
        let l = t.leer();
        let ej = l.acumulado.por_parte[&("HEROE", "delta", "EJERCITO")];
        assert!((ej.enviado - ej.crudo as f64 * (crudo / 2) as f64 / crudo as f64).abs() < 1e-9);
        assert_eq!(l.jugadores["ana"].total.mensajes, 1);
        t.fijar(false);
        t.fijar(true);
        let l = t.leer();
        assert_eq!((l.acumulado.total.mensajes, l.jugadores["ana"].total.mensajes, l.jugadores["ana"].sesiones, l.jugadores["ana"].rol), (0, 0, 1, "humano"));
    }
}

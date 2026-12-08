//! La medida de carga del motor (2026-11-05, visibilidad de rendimiento, pedido del autor), en dos niveles. Hay dos clases de hilo y cada una mide lo suyo: el **hilo principal** (aplica las órdenes y
//! avanza el mundo) lleva el [`Medidor`], y cada **repartidor** (con su réplica del núcleo y sus sesiones) anota su trozo en su [`Parte`]. El hilo principal cierra la ventana y junta lo suyo con lo de todas las partes.
//! - **Lo básico**, encendido salvo `BRONZEAGE_CARGA=0` al arrancar: cuánto tiempo de pared estuvo trabajando el hilo principal y cada repartidor, cuánto de eso fue poner al día las `VISTA`, las órdenes
//!   que atendió el motor con lo que tardó cada una (de que el hilo principal la saca de su fila a que el repartidor de la sesión deposita su resultado: media, p50, p95, p99 y la más lenta), cuántos mensajes
//!   llegó a tener esperando en la fila, las sesiones, las que tienen `VISTA`, las réplicas que hubo que rehacer y lo que movieron por la red (de los contadores de `servidor::MetricasRed`). Son un par de
//!   lecturas del reloj por mensaje.
//! - **El detalle**, apagado salvo que la administración lo encienda en caliente (`POST /v1/admin/carga`): el tiempo de cada fase (del hilo principal y de los repartidores), las órdenes por tipo (las diez
//!   más lentas), las órdenes rechazadas por tipo y código, las sesiones con el canal a medio llenar y, con la carpeta de la partida, una línea JSON por ventana en `carga.jsonl`.
//!
//! Cada [`CADA_MEDIDA`] de pared se cierra una ventana: escribe su línea `carga:` en el registro, la guarda como la última (la que devuelve `GET /v1/admin/carga`) y vuelve a cero.

use serde_json::{json, Value};
use servidor::MetricasRed;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant as Pared, SystemTime, UNIX_EPOCH};

/// Cada cuánto (de pared) se cierra una ventana de la medida.
pub const CADA_MEDIDA: Duration = Duration::from_secs(10);

/// El historial de la medida con el detalle encendido, una línea JSON por ventana, junto a la carpeta `mundo/` de la partida.
pub const HISTORIAL_DE_CARGA: &str = "carga.jsonl";

/// Cuántos tipos de orden lleva el detalle de cada ventana (los más lentos por su tiempo total).
const TIPOS_EN_DETALLE: usize = 10;

/// Cuántos rechazos (tipo de orden y código) lleva el detalle de cada ventana (los más frecuentes).
const RECHAZOS_EN_DETALLE: usize = 20;

/// Los contadores de red en un instante, para sacar la diferencia de una ventana.
#[derive(Clone, Copy, Default)]
struct Red {
    mensajes: u64,
    crudos: u64,
    enviados: u64,
    lentas: u64,
    tramas: u64,
    recibidos: u64,
}

impl Red {
    fn de(m: &MetricasRed) -> Self {
        let l = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
        Red { mensajes: l(&m.mensajes), crudos: l(&m.bytes_crudos), enviados: l(&m.bytes_enviados), lentas: l(&m.escrituras_lentas), tramas: l(&m.tramas_recibidas), recibidos: l(&m.bytes_recibidos) }
    }
}

/// Lo que se acumula en una ventana.
#[derive(Default)]
struct Ventana {
    ocupado: Duration,
    vistas: Duration,
    /// Las veces que un repartidor puso al día las vistas de sus sesiones (cada 250 ms de mundo y, con el reloj parado, en cada cambio).
    muestreos: u32,
    /// Lo que tardó cada orden, en microsegundos.
    ordenes: Vec<u32>,
    fila_maxima: usize,
    /// Sesiones que se descartaron porque su canal estaba lleno (cliente lento).
    descartadas: u32,
    // Con el detalle:
    fases: BTreeMap<&'static str, Duration>,
    /// Por tipo de orden: cuántas, tiempo total y la más lenta.
    por_tipo: BTreeMap<String, (u32, Duration, Duration)>,
    /// El máximo de sesiones con el canal a medio llenar o más en un reparto.
    canales_medio_llenos: usize,
    /// Las sesiones y las que tienen `VISTA` de un repartidor ahora mismo: se guardan, no se acumulan, y no se borran al cerrar la ventana.
    sesiones: usize,
    vistas_abiertas: usize,
    /// Órdenes rechazadas, por tipo de orden y código del rechazo (solo con el detalle).
    rechazos: BTreeMap<(String, String), u32>,
    /// Las veces que se rehízo la réplica de un repartidor.
    rehechas: u32,
}

/// Lo que comparten el hilo principal y los repartidores: si se mide y una ventana por repartidor (su mutex casi nunca tiene contienda).
struct Compartido {
    activo: AtomicBool,
    detalle: AtomicBool,
    partes: Vec<Mutex<Ventana>>,
}

impl Compartido {
    fn medir(&self) -> bool {
        self.activo.load(Ordering::Relaxed)
    }

    fn con_detalle(&self) -> bool {
        self.medir() && self.detalle.load(Ordering::Relaxed)
    }

    fn ventana(&self, indice: usize) -> MutexGuard<'_, Ventana> {
        self.partes[indice].lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Saca la ventana de un repartidor y la deja a cero, salvo sus sesiones y vistas de ahora.
    fn vaciar(&self, indice: usize) -> Ventana {
        let mut v = self.ventana(indice);
        let nueva = Ventana { sesiones: v.sesiones, vistas_abiertas: v.vistas_abiertas, ..Ventana::default() };
        std::mem::replace(&mut *v, nueva)
    }
}

/// La medida de carga del hilo principal.
pub(super) struct Medidor {
    c: Arc<Compartido>,
    desde: Pared,
    v: Ventana,
    red: Option<Arc<MetricasRed>>,
    red_antes: Red,
    /// Dónde va el historial con el detalle encendido (`<carpeta de la partida>/carga.jsonl`).
    historial: Option<PathBuf>,
    /// La última ventana cerrada, en JSON.
    ultima: Option<Value>,
}

impl Medidor {
    pub fn nuevo(red: Option<Arc<MetricasRed>>, historial: Option<PathBuf>, repartidores: usize) -> Self {
        let activo = std::env::var("BRONZEAGE_CARGA").map_or(true, |v| v.trim() != "0");
        let red_antes = red.as_deref().map(Red::de).unwrap_or_default();
        let c = Compartido { activo: AtomicBool::new(activo), detalle: AtomicBool::new(false), partes: (0..repartidores).map(|_| Mutex::default()).collect() };
        Self { c: Arc::new(c), desde: Pared::now(), v: Ventana::default(), red, red_antes, historial, ultima: None }
    }

    /// El manejador del repartidor `indice`, para que anote su trozo de la medida desde su hilo.
    pub fn parte(&self, indice: usize) -> Parte {
        Parte { c: self.c.clone(), indice }
    }

    /// El instante de empezar a medir algo (`None` con la medida apagada: no se lee el reloj).
    pub fn inicio(&self) -> Option<Pared> {
        self.c.medir().then(Pared::now)
    }

    /// Como [`Medidor::inicio`], solo con el detalle encendido.
    pub fn inicio_detalle(&self) -> Option<Pared> {
        self.c.con_detalle().then(Pared::now)
    }

    /// ¿Está el detalle encendido y la medida activa?
    pub fn detalle(&self) -> bool {
        self.c.con_detalle()
    }

    pub fn ocupado(&mut self, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            self.v.ocupado += i.elapsed();
        }
    }

    pub fn fila(&mut self, esperando: usize) {
        if self.c.medir() {
            self.v.fila_maxima = self.v.fila_maxima.max(esperando);
        }
    }

    /// El tiempo de una fase del hilo principal (solo con el detalle: `inicio` viene de [`Medidor::inicio_detalle`]).
    pub fn fase(&mut self, nombre: &'static str, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            *self.v.fases.entry(nombre).or_default() += i.elapsed();
        }
    }

    /// Una orden rechazada (solo con el detalle).
    pub fn rechazo(&mut self, tipo: &str, codigo: &str) {
        *self.v.rechazos.entry((tipo.to_owned(), codigo.to_owned())).or_default() += 1;
    }

    /// Se rehízo la réplica de un repartidor.
    pub fn rehecha(&mut self) {
        if self.c.medir() {
            self.v.rehechas += 1;
        }
    }

    /// Enciende o apaga en caliente. Al cambiar empieza una ventana nueva.
    pub fn fijar(&mut self, activo: Option<bool>, detalle: Option<bool>) {
        let (antes_a, antes_d) = (self.c.activo.load(Ordering::Relaxed), self.c.detalle.load(Ordering::Relaxed));
        let (a, d) = (activo.unwrap_or(antes_a), detalle.unwrap_or(antes_d));
        if (a, d) != (antes_a, antes_d) {
            self.c.activo.store(a, Ordering::Relaxed);
            self.c.detalle.store(d, Ordering::Relaxed);
            self.reiniciar();
        }
    }

    /// Lo que devuelve `GET /v1/admin/carga`.
    pub fn estado(&self) -> Value {
        json!({ "activo": self.c.activo.load(Ordering::Relaxed), "detalle": self.c.detalle.load(Ordering::Relaxed), "cada_s": CADA_MEDIDA.as_secs(), "ultima": self.ultima })
    }

    fn reiniciar(&mut self) {
        self.desde = Pared::now();
        self.v = Ventana::default();
        for i in 0..self.c.partes.len() {
            self.c.vaciar(i);
        }
        self.red_antes = self.red.as_deref().map(Red::de).unwrap_or_default();
    }

    /// Cierra la ventana si toca: devuelve su línea del registro (ninguna sin sesiones ni órdenes) y, con el detalle, la apunta en el historial.
    pub fn cerrar_si_toca(&mut self) -> Option<String> {
        if !self.c.medir() {
            return None;
        }
        let pared = self.desde.elapsed();
        if pared < CADA_MEDIDA {
            return None;
        }
        let red = self.red.as_deref().map(Red::de).unwrap_or_default();
        let (antes, v) = (self.red_antes, std::mem::take(&mut self.v));
        let partes: Vec<Ventana> = (0..self.c.partes.len()).map(|i| self.c.vaciar(i)).collect();
        self.desde = Pared::now();
        self.red_antes = red;
        let (sesiones, vistas) = (partes.iter().map(|p| p.sesiones).sum::<usize>(), partes.iter().map(|p| p.vistas_abiertas).sum::<usize>());
        let mut ordenes: Vec<u32> = partes.iter().flat_map(|p| p.ordenes.iter().copied()).collect();
        if sesiones == 0 && ordenes.is_empty() {
            return None;
        }
        let s = pared.as_secs_f64();
        let pct = |d: Duration| redondear(100.0 * d.as_secs_f64() / s, 1);
        let ms = |d: Duration| redondear(d.as_secs_f64() * 1e3, 2);
        ordenes.sort_unstable();
        let percentil = |p: f64| ordenes.get(((ordenes.len() as f64 * p).ceil() as usize).saturating_sub(1)).map_or(0.0, |&us| redondear(f64::from(us) / 1e3, 2));
        let media = if ordenes.is_empty() { 0.0 } else { redondear(ordenes.iter().map(|&x| f64::from(x)).sum::<f64>() / ordenes.len() as f64 / 1e3, 2) };
        let kb_s = |b: u64| redondear(b as f64 / 1024.0 / s, 1);
        let (crudos, enviados) = (red.crudos - antes.crudos, red.enviados - antes.enviados);
        let hasta_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        let repartidores: Vec<f64> = partes.iter().map(|p| pct(p.ocupado)).collect();
        let mut ventana = json!({
            "hasta_ms": hasta_ms,
            "segundos": redondear(s, 1),
            "actor_ocupado_pct": pct(v.ocupado),
            "repartidores_ocupado_pct": repartidores,
            "vistas_pct": pct(partes.iter().map(|p| p.vistas).sum::<Duration>()),
            "muestreos_por_s": redondear(f64::from(partes.iter().map(|p| p.muestreos).max().unwrap_or(0)) / s, 1),
            "ordenes": ordenes.len(),
            "ordenes_por_s": redondear(ordenes.len() as f64 / s, 1),
            "orden_ms": { "media": media, "p50": percentil(0.50), "p95": percentil(0.95), "p99": percentil(0.99), "max": percentil(1.0) },
            "fila_maxima": v.fila_maxima,
            "sesiones": sesiones,
            "vistas": vistas,
            "descartadas_por_canal_lleno": partes.iter().map(|p| p.descartadas).sum::<u32>(),
            "replicas_rehechas": v.rehechas,
            "red": {
                "mensajes_por_s": redondear((red.mensajes - antes.mensajes) as f64 / s, 1),
                "kb_por_s_crudos": kb_s(crudos),
                "kb_por_s_enviados": kb_s(enviados),
                "compresion": if crudos > 0 { redondear(enviados as f64 / crudos as f64, 3) } else { 1.0 },
                "escrituras_lentas": red.lentas - antes.lentas,
                "tramas_recibidas_por_s": redondear((red.tramas - antes.tramas) as f64 / s, 1),
                "kb_por_s_recibidos": kb_s(red.recibidos - antes.recibidos),
            },
        });
        if self.c.detalle.load(Ordering::Relaxed) {
            let (mut fases, mut por_tipo) = (v.fases, v.por_tipo);
            for p in &partes {
                for (&nombre, &d) in &p.fases {
                    *fases.entry(nombre).or_default() += d;
                }
                for (tipo, &(n, total, max)) in &p.por_tipo {
                    let e = por_tipo.entry(tipo.clone()).or_default();
                    e.0 += n;
                    e.1 += total;
                    e.2 = e.2.max(max);
                }
            }
            let mut tipos: Vec<(String, (u32, Duration, Duration))> = por_tipo.into_iter().collect();
            tipos.sort_by_key(|(_, (_, total, _))| std::cmp::Reverse(*total));
            let tipos: Vec<Value> = tipos
                .into_iter()
                .take(TIPOS_EN_DETALLE)
                .map(|(tipo, (n, total, max))| json!({ "tipo": tipo, "n": n, "media_ms": ms(total / n.max(1)), "max_ms": ms(max), "total_ms": ms(total) }))
                .collect();
            let fases: serde_json::Map<String, Value> = fases.into_iter().map(|(k, d)| (k.to_owned(), json!(ms(d)))).collect();
            let mut rechazos: Vec<((String, String), u32)> = v.rechazos.into_iter().collect();
            rechazos.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            let rechazos: Vec<Value> = rechazos.into_iter().take(RECHAZOS_EN_DETALLE).map(|((tipo, codigo), n)| json!({ "tipo": tipo, "codigo": codigo, "n": n })).collect();
            let canales_medio_llenos: usize = partes.iter().map(|p| p.canales_medio_llenos).sum();
            ventana["detalle"] = json!({ "fases_ms": fases, "ordenes_por_tipo": tipos, "canales_medio_llenos": canales_medio_llenos, "rechazos": rechazos });
            if let Some(h) = &self.historial {
                let escrito = std::fs::OpenOptions::new().create(true).append(true).open(h).and_then(|mut f| writeln!(f, "{ventana}"));
                if let Err(e) = escrito {
                    eprintln!("carga: no se pudo escribir {}: {e}", h.display());
                }
            }
        }
        let repartidores: Vec<String> = repartidores.iter().map(|p| format!("{p:?}")).collect();
        let linea = format!(
            "carga: actor ocupado {} % (repartidores {} %; vistas {} %); {} órdenes en {:.0} s, p50 {} ms, p95 {} ms, p99 {} ms, la más lenta {} ms; hasta {} esperando en la fila; {sesiones} sesiones, {vistas} con VISTA; red {} KB/s",
            ventana["actor_ocupado_pct"],
            repartidores.join(" "),
            ventana["vistas_pct"],
            ventana["ordenes"],
            s,
            ventana["orden_ms"]["p50"],
            ventana["orden_ms"]["p95"],
            ventana["orden_ms"]["p99"],
            ventana["orden_ms"]["max"],
            ventana["fila_maxima"],
            ventana["red"]["kb_por_s_enviados"],
        );
        self.ultima = Some(ventana);
        Some(linea)
    }
}

/// El trozo de la medida de un repartidor: lo anota desde su hilo, en su propia ventana.
pub(super) struct Parte {
    c: Arc<Compartido>,
    indice: usize,
}

impl Parte {
    /// El instante de empezar a medir algo (`None` con la medida apagada: no se lee el reloj).
    pub fn inicio(&self) -> Option<Pared> {
        self.c.medir().then(Pared::now)
    }

    /// Como [`Parte::inicio`], solo con el detalle encendido.
    pub fn inicio_detalle(&self) -> Option<Pared> {
        self.c.con_detalle().then(Pared::now)
    }

    /// ¿Está el detalle encendido y la medida activa?
    pub fn detalle(&self) -> bool {
        self.c.con_detalle()
    }

    pub fn ocupado(&self, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            self.c.ventana(self.indice).ocupado += i.elapsed();
        }
    }

    pub fn vistas(&self, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            self.c.ventana(self.indice).vistas += i.elapsed();
        }
    }

    pub fn muestreo(&self) {
        self.c.ventana(self.indice).muestreos += 1;
    }

    /// El tiempo de una fase del reparto (solo con el detalle: `inicio` viene de [`Parte::inicio_detalle`]).
    pub fn fase(&self, nombre: &'static str, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            *self.c.ventana(self.indice).fases.entry(nombre).or_default() += i.elapsed();
        }
    }

    /// Una orden cuyo resultado se acaba de depositar, con su tipo si el detalle está encendido. `recibida` es cuándo la sacó de la fila el hilo principal. No suma al ocupado: el tiempo incluye la espera entre
    /// hilos, y lo que trabaja cada hilo se anota aparte con `ocupado`.
    pub fn orden(&self, recibida: Option<Pared>, tipo: Option<String>) {
        let Some(i) = recibida else { return };
        let tardo = i.elapsed();
        let mut v = self.c.ventana(self.indice);
        v.ordenes.push(tardo.as_micros().min(u128::from(u32::MAX)) as u32);
        if let Some(tipo) = tipo {
            let e = v.por_tipo.entry(tipo).or_default();
            e.0 += 1;
            e.1 += tardo;
            e.2 = e.2.max(tardo);
        }
    }

    pub fn descartadas(&self, cuantas: u32) {
        if self.c.medir() {
            self.c.ventana(self.indice).descartadas += cuantas;
        }
    }

    pub fn canales_medio_llenos(&self, cuantos: usize) {
        let mut v = self.c.ventana(self.indice);
        v.canales_medio_llenos = v.canales_medio_llenos.max(cuantos);
    }

    /// Las sesiones y las que tienen `VISTA` de este repartidor ahora mismo.
    pub fn sesiones(&self, cuantas: usize, vistas: usize) {
        let mut v = self.c.ventana(self.indice);
        (v.sesiones, v.vistas_abiertas) = (cuantas, vistas);
    }
}

fn redondear(x: f64, decimales: i32) -> f64 {
    let f = 10f64.powi(decimales);
    (x * f).round() / f
}

/// El tipo de una orden del contrato para el detalle (`MarcharA`, `Construir`...): el nombre de la variante de su cuerpo.
pub(super) fn tipo_de_orden(cuerpo: &Option<contrato::v1::orden::Cuerpo>) -> String {
    let Some(c) = cuerpo else { return "vacia".into() };
    let d = format!("{c:?}");
    d.split(['(', ' ', '{']).next().unwrap_or("").to_owned()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ventana_se_cierra_con_sus_percentiles_y_con_el_detalle_va_al_historial() {
        let dir = std::env::temp_dir().join(format!("carga-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let historial = dir.join(HISTORIAL_DE_CARGA);
        let _ = std::fs::remove_file(&historial);
        let red = Arc::new(MetricasRed::default());
        let mut m = Medidor::nuevo(Some(red.clone()), Some(historial.clone()), 2);
        m.fijar(Some(true), Some(true));
        let (p0, p1) = (m.parte(0), m.parte(1));
        let antes = Pared::now() - Duration::from_millis(5);
        for _ in 0..2 {
            p0.orden(Some(antes), Some("MarcharA".into()));
        }
        p1.orden(Some(antes), Some("MarcharA".into()));
        p1.fase("vistas", Some(antes));
        p0.ocupado(Some(antes));
        p0.sesiones(1, 1);
        m.rechazo("MarcharA", crate::comando::rechazos::NO_AUTORIZADO);
        red.bytes_crudos.fetch_add(2_000, Ordering::Relaxed);
        red.bytes_enviados.fetch_add(500, Ordering::Relaxed);
        // Sin pasar la ventana, nada.
        assert!(m.cerrar_si_toca().is_none());
        m.desde -= CADA_MEDIDA;
        let linea = m.cerrar_si_toca().expect("la ventana se cierra");
        assert!(linea.starts_with("carga: actor ocupado"), "{linea}");
        let u = &m.estado()["ultima"];
        assert_eq!(u["ordenes"], json!(3));
        assert_eq!(u["sesiones"], json!(1));
        assert_eq!(u["repartidores_ocupado_pct"].as_array().unwrap().len(), 2, "{u}");
        assert!(u["orden_ms"]["p99"].as_f64().unwrap() >= 5.0, "{u}");
        assert_eq!(u["red"]["compresion"], json!(0.25));
        assert_eq!(u["detalle"]["ordenes_por_tipo"][0]["tipo"], json!("MarcharA"));
        assert_eq!(u["detalle"]["ordenes_por_tipo"][0]["n"], json!(3));
        assert_eq!(u["detalle"]["rechazos"][0], json!({ "tipo": "MarcharA", "codigo": crate::comando::rechazos::NO_AUTORIZADO, "n": 1 }));
        assert!(u["detalle"]["fases_ms"]["vistas"].as_f64().unwrap() >= 5.0, "{u}");
        let escrito = std::fs::read_to_string(&historial).unwrap();
        assert_eq!(escrito.lines().count(), 1);
        // Apagada, ni mide ni cierra.
        m.fijar(Some(false), None);
        assert!(m.inicio().is_none());
        m.desde -= CADA_MEDIDA;
        assert!(m.cerrar_si_toca().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_tipo_de_una_orden_es_el_nombre_de_su_cuerpo() {
        use contrato::v1 as pb;
        let c = Some(pb::orden::Cuerpo::MarcharA(pb::OrdenMarcharA::default()));
        assert_eq!(tipo_de_orden(&c), "MarcharA");
        assert_eq!(tipo_de_orden(&None), "vacia");
    }
}

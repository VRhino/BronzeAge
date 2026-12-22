use serde_json::{json, Value};
use servidor::MetricasRed;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant as Pared, SystemTime, UNIX_EPOCH};

pub(super) fn utc_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub const CADA_MEDIDA: Duration = Duration::from_secs(10);

pub const HISTORIAL_DE_CARGA: &str = "carga.jsonl";

const TIPOS_EN_DETALLE: usize = 10;

const RECHAZOS_EN_DETALLE: usize = 20;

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

#[derive(Default)]
struct Ventana {
    ocupado: Duration,
    vistas: Duration,
    muestreos: u32,
    ordenes: Vec<u32>,
    fila_maxima: usize,
    descartadas: u32,
    fases: BTreeMap<&'static str, Duration>,
    por_tipo: BTreeMap<String, (u32, Duration, Duration)>,
    canales_medio_llenos: usize,
    sesiones: usize,
    vistas_abiertas: usize,
    rechazos: BTreeMap<(String, String), u32>,
    rehechas: u32,
}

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

    fn vaciar(&self, indice: usize) -> Ventana {
        let mut v = self.ventana(indice);
        let nueva = Ventana { sesiones: v.sesiones, vistas_abiertas: v.vistas_abiertas, ..Ventana::default() };
        std::mem::replace(&mut *v, nueva)
    }
}

pub(super) struct Medidor {
    c: Arc<Compartido>,
    desde: Pared,
    v: Ventana,
    red: Option<Arc<MetricasRed>>,
    red_antes: Red,
    historial: Option<PathBuf>,
    ultima: Option<Value>,
}

impl Medidor {
    pub fn nuevo(red: Option<Arc<MetricasRed>>, historial: Option<PathBuf>, repartidores: usize) -> Self {
        let activo = std::env::var("BRONZEAGE_CARGA").map_or(true, |v| v.trim() != "0");
        let red_antes = red.as_deref().map(Red::de).unwrap_or_default();
        let c = Compartido { activo: AtomicBool::new(activo), detalle: AtomicBool::new(false), partes: (0..repartidores).map(|_| Mutex::default()).collect() };
        Self { c: Arc::new(c), desde: Pared::now(), v: Ventana::default(), red, red_antes, historial, ultima: None }
    }

    pub fn parte(&self, indice: usize) -> Parte {
        Parte { c: self.c.clone(), indice }
    }

    pub fn inicio(&self) -> Option<Pared> {
        self.c.medir().then(Pared::now)
    }

    pub fn inicio_detalle(&self) -> Option<Pared> {
        self.c.con_detalle().then(Pared::now)
    }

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

    pub fn fase(&mut self, nombre: &'static str, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            *self.v.fases.entry(nombre).or_default() += i.elapsed();
        }
    }

    pub fn rechazo(&mut self, tipo: &str, codigo: &str) {
        *self.v.rechazos.entry((tipo.to_owned(), codigo.to_owned())).or_default() += 1;
    }

    pub fn rehecha(&mut self) {
        if self.c.medir() {
            self.v.rehechas += 1;
        }
    }

    pub fn fijar(&mut self, activo: Option<bool>, detalle: Option<bool>) {
        let (antes_a, antes_d) = (self.c.activo.load(Ordering::Relaxed), self.c.detalle.load(Ordering::Relaxed));
        let (a, d) = (activo.unwrap_or(antes_a), detalle.unwrap_or(antes_d));
        if (a, d) != (antes_a, antes_d) {
            self.c.activo.store(a, Ordering::Relaxed);
            self.c.detalle.store(d, Ordering::Relaxed);
            self.reiniciar();
        }
    }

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
        let hasta_ms = u64::try_from(utc_ms()).unwrap_or(0);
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

pub(super) struct Parte {
    c: Arc<Compartido>,
    indice: usize,
}

impl Parte {
    pub fn inicio(&self) -> Option<Pared> {
        self.c.medir().then(Pared::now)
    }

    pub fn inicio_detalle(&self) -> Option<Pared> {
        self.c.con_detalle().then(Pared::now)
    }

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

    pub fn fase(&self, nombre: &'static str, inicio: Option<Pared>) {
        if let Some(i) = inicio {
            *self.c.ventana(self.indice).fases.entry(nombre).or_default() += i.elapsed();
        }
    }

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

    pub fn sesiones(&self, cuantas: usize, vistas: usize) {
        let mut v = self.c.ventana(self.indice);
        (v.sesiones, v.vistas_abiertas) = (cuantas, vistas);
    }
}

fn redondear(x: f64, decimales: i32) -> f64 {
    let f = 10f64.powi(decimales);
    (x * f).round() / f
}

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
        std::fs::remove_file(&historial).ok();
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
        m.fijar(Some(false), None);
        assert!(m.inicio().is_none());
        m.desde -= CADA_MEDIDA;
        assert!(m.cerrar_si_toca().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn el_tipo_de_una_orden_es_el_nombre_de_su_cuerpo() {
        use contrato::v1 as pb;
        let c = Some(pb::orden::Cuerpo::MarcharA(pb::OrdenMarcharA::default()));
        assert_eq!(tipo_de_orden(&c), "MarcharA");
        assert_eq!(tipo_de_orden(&None), "vacia");
    }
}

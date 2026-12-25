use base::{Mil, Punto};
use mundo::{Mundo, OpcionesValidacion};
use nucleo::{Comando, Nucleo, Peticion};
use rutas::Rutas;
use std::sync::{Arc, OnceLock};

pub type M = (Arc<Mundo>, Arc<Rutas>);

pub fn mundo() -> Option<&'static M> {
    static M: OnceLock<Option<M>> = OnceLock::new();
    M.get_or_init(|| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo");
        let hay: Vec<String> = std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| f.starts_with("mundo-")).collect();
        if hay.is_empty() {
            return None;
        }
        let bueno = format!("mundo-{}.bin", hash_acordado());
        assert!(hay.contains(&bueno), "el artefacto de mundo no es el acordado ({bueno}, generador/mundo-acordado.json): hay {hay:?}. Regenéralo con la semilla acordada; si sale otro hash, esta máquina no da el mismo mundo");
        let m = Mundo::cargar(&std::fs::read(dir.join(&bueno)).expect("se lee el artefacto acordado"), &OpcionesValidacion::default()).expect("artefacto válido");
        let r = Arc::new(Rutas::desde_mundo(&m));
        Some((Arc::new(m), r))
    })
    .as_ref()
}

#[macro_export]
macro_rules! con_mundo {
    () => {
        match $crate::comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

pub fn hash_acordado() -> String {
    mundo::hash_acordado(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador")).expect("generador/mundo-acordado.json")
}

pub fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

pub fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    sitio_con_parcelas(n, m, i, faccion, 3)
}

#[allow(dead_code)]
pub fn sitio_con_parcelas(n: &Nucleo, m: &Mundo, i: usize, faccion: u32, parcelas: usize) -> Punto {
    buscar_sitio(n, m, i, faccion, parcelas, false)
}

#[allow(dead_code)]
pub fn sitio_con_cantera(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    buscar_sitio(n, m, i, faccion, 3, true)
}

pub fn hacia(c: Punto, r: Mil, grados: i32) -> Punto {
    let (co, se) = trazado::cos_sen_1000(grados);
    Punto::new(c.x + r * i64::from(co) / 1000, c.y + r * i64::from(se) / 1000)
}

fn buscar_sitio(n: &Nucleo, m: &Mundo, i: usize, faccion: u32, parcelas: usize, con_cantera: bool) -> Punto {
    let c = campamento(m, i);
    for r in (0..12).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = hacia(c, r, g);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= parcelas) && abierto_al_este(m, p) && (!con_cantera || cantera_cerca(m, p)) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento {i} (con {parcelas} parcelas en el techo{})", if con_cantera { " y piedra a 15 u" } else { "" });
}

fn cantera_cerca(m: &Mundo, p: Punto) -> bool {
    m.nodos().iter().filter(|n| n.tipo == "piedra").filter_map(|n| n.posicion).any(|q| Punto::new(q.x, q.y).dist(p) < 15_000)
}

pub fn abierto_al_este(m: &Mundo, p: Punto) -> bool {
    let campamentos: Vec<Punto> = (0..m.campamentos().len()).map(|i| campamento(m, i)).collect();
    [30_000, 40_000, 45_000, 60_000, 80_000].into_iter().all(|d| {
        let q = en_tierra(m, p, d, 0);
        q.dist(Punto::new(p.x + d, p.y)) <= 4_000 && campamentos.iter().all(|c| c.dist(q) > 20_000)
    })
}

pub fn en_tierra(m: &Mundo, centro: Punto, dx: Mil, dy: Mil) -> Punto {
    cerca_de(centro, dx, dy, |q| m.transitable_en(q.x, q.y) && m.densidad_bosque_en(q.x, q.y).is_some_and(|d| d < 179))
}

pub fn pisable(m: &Mundo, centro: Punto, dx: Mil, dy: Mil) -> Punto {
    cerca_de(centro, dx, dy, |q| m.transitable_en(q.x, q.y))
}

fn cerca_de(centro: Punto, dx: Mil, dy: Mil, vale: impl Fn(&Punto) -> bool) -> Punto {
    let p = Punto::new(centro.x + dx, centro.y + dy);
    (0..100i64)
        .flat_map(|r| (0..8i64).map(move |k| (r, k)))
        .map(|(r, k)| hacia(p, r * 2_000, k as i32 * 45))
        .find(|q| vale(q))
        .expect("hay tierra cerca")
}

#[allow(dead_code)]
pub fn fundable_cerca(n: &Nucleo, centro: Punto, dx: Mil, dy: Mil, faccion: u32) -> Punto {
    let c = Punto::new(centro.x + dx, centro.y + dy);
    (0..=20)
        .flat_map(|k| (0..if k == 0 { 1 } else { 36 }).map(move |g| (k * 2_000, g * 10)))
        .map(|(r, g)| hacia(c, r, g))
        .find(|&p| n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none()))
        .expect("hay sitio fundable cerca")
}

pub fn fundar(n: &mut Nucleo, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let (plaza, lider) = fundar_sin_gobernador(n, dueno, faccion, p);
    let t = n.ahora();
    let g = n.aplicar_en(t, Peticion::nueva("admin", &format!("gobernador-{dueno}-{plaza}"), Comando::AsignarCargoLocal { heroe: lider, asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, designado: lider }).de_admin());
    assert!(g.aceptada(), "{g:?}");
    plaza
}

#[allow(dead_code)]
pub fn fundar_sin_gobernador(n: &mut Nucleo, dueno: &str, faccion: u32, p: Punto) -> (u64, u64) {
    let t = n.ahora();
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("caravana-{dueno}-{e}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    let lider = n.ejercito(e).unwrap().columna.lider;
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("fundar-{dueno}-{e}"), Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    (r.creadas[0], lider)
}

#[allow(dead_code)]
pub fn distancia_al_rio(m: &Mundo, p: Punto) -> (f64, bool) {
    let mut mejor = (f64::MAX, false);
    for r in m.rios() {
        for w in r.puntos.windows(2) {
            let (ax, ay, bx, by) = (w[0].x as f64, w[0].y as f64, w[1].x as f64, w[1].y as f64);
            let (dx, dy) = (bx - ax, by - ay);
            let l = dx * dx + dy * dy;
            let t = if l == 0.0 { 0.0 } else { (((p.x as f64 - ax) * dx + (p.y as f64 - ay) * dy) / l).clamp(0.0, 1.0) };
            let d = (p.x as f64 - ax - t * dx).hypot(p.y as f64 - ay - t * dy);
            if d < mejor.0 {
                mejor = (d, r.navegable);
            }
        }
    }
    mejor
}

#[allow(dead_code)]
pub fn nodos_junto_al_rio(m: &Mundo, orilla: &asentamiento::datos::OrillaRio, radio: Mil) -> Vec<usize> {
    m.nodos()
        .iter()
        .enumerate()
        .filter(|(_, n)| {
            let p = n.posicion.unwrap();
            let (d, navegable) = distancia_al_rio(m, Punto::new(p.x, p.y));
            m.transitable_en(p.x, p.y) && d < (if navegable { orilla.media_anchura_navegable } else { orilla.media_anchura } + radio) as f64
        })
        .map(|(i, _)| i)
        .collect()
}

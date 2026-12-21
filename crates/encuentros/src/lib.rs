pub mod rejilla;

pub use rejilla::{Encuentro, Entradas, Rejilla};

use base::{interpolar, Instante, Mil, Plan, Punto, Vertice};

pub const PRIORIDAD_ENCUENTROS: u8 = 8;

pub const HORIZONTE_MS: i64 = 1 << 40;

pub fn plan_quieto(punto: Punto, desde: Instante, generacion: u32) -> Plan {
    Plan::nuevo(generacion, vec![Vertice { p: punto, en: desde }, Vertice { p: punto, en: desde + HORIZONTE_MS }])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tramo {
    pub a: Vertice,
    pub b: Vertice,
}

impl Tramo {
    pub fn nuevo(p0: Punto, t0: Instante, p1: Punto, t1: Instante) -> Self {
        debug_assert!(t0 <= t1, "un tramo no retrocede en el tiempo");
        Self { a: Vertice { p: p0, en: t0 }, b: Vertice { p: p1, en: t1 } }
    }
    pub fn quieto(p: Punto, desde: Instante, hasta: Instante) -> Self {
        Self::nuevo(p, desde, p, hasta)
    }
    pub fn del_plan(plan: &Plan) -> impl Iterator<Item = Tramo> + '_ {
        plan.vertices.windows(2).map(|w| Tramo { a: w[0], b: w[1] })
    }
    pub fn es_quieto(&self) -> bool {
        self.a.p == self.b.p
    }
    pub fn posicion(&self, t: Instante) -> Punto {
        interpolar(self.a, self.b, t.clamp(self.a.en, self.b.en))
    }
    fn degenerado(&self) -> bool {
        self.a.en == self.b.en && !self.es_quieto()
    }
    fn duracion(&self) -> i128 {
        if self.es_quieto() { 1 } else { (self.b.en - self.a.en) as i128 }
    }
    fn delta(&self) -> (i128, i128) {
        ((self.b.p.x - self.a.p.x) as i128, (self.b.p.y - self.a.p.y) as i128)
    }
}

enum Modo {
    Convexa { vertice: i128 },
    Monotona,
}

fn buscar(l: i64, pred: &impl Fn(i64) -> bool, modo: Modo) -> Option<(i64, i64)> {
    if pred(0) {
        return Some((0, 0));
    }
    let testigo = match modo {
        Modo::Monotona => pred(l).then_some(l)?,
        Modo::Convexa { vertice } => {
            let v = vertice.clamp(0, l as i128) as i64;
            [v, (v + 1).min(l)].into_iter().find(|&s| pred(s))?
        }
    };
    let (mut lo, mut hi) = (0, testigo);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if pred(mid) { hi = mid } else { lo = mid }
    }
    Some((hi, testigo))
}

fn ultimo(testigo: i64, l: i64, pred: &impl Fn(i64) -> bool) -> i64 {
    let (mut lo, mut hi) = (testigo, l + 1);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if pred(mid) { lo = mid } else { hi = mid }
    }
    lo
}

fn punto_punto(c: (i128, i128), w: (i128, i128)) -> (i128, i128) {
    for k in (0..120).step_by(4) {
        let (cx, cy, wx, wy) = (c.0 >> k, c.1 >> k, w.0 >> k, w.1 >> k);
        let dot = cx.checked_mul(wx).zip(cy.checked_mul(wy)).and_then(|(a, b)| a.checked_add(b));
        let ww = wx.checked_mul(wx).zip(wy.checked_mul(wy)).and_then(|(a, b)| a.checked_add(b));
        if let Some((dot, ww)) = dot.zip(ww) {
            return (dot, ww);
        }
    }
    (0, 0)
}

struct Relativo {
    t0: Instante,
    l: i64,
    c: (i128, i128),
    w: (i128, i128),
    d: i128,
}

fn mcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn relativo(a: &Tramo, b: &Tramo) -> Option<Relativo> {
    if a.degenerado() || b.degenerado() {
        return None;
    }
    let (t0, t1) = (a.a.en.max(b.a.en), a.b.en.min(b.b.en));
    if t0 > t1 {
        return None;
    }
    let (da, db) = (a.duracion(), b.duracion());
    let d = da / mcd(da, db) * db;
    let (ma, mb) = (d / da, d / db);
    let ((ax, ay), (bx, by)) = (a.delta(), b.delta());
    let (ka, kb) = ((t0 - a.a.en) as i128, (t0 - b.a.en) as i128);
    let c = (
        d * (a.a.p.x - b.a.p.x) as i128 + ka * ax * ma - kb * bx * mb,
        d * (a.a.p.y - b.a.p.y) as i128 + ka * ay * ma - kb * by * mb,
    );
    let w = (ax * ma - bx * mb, ay * ma - by * mb);
    Some(Relativo { t0, l: t1 - t0, c, w, d })
}

impl Relativo {
    fn dentro(&self, radio: Mil) -> impl Fn(i64) -> bool + '_ {
        let lim = (radio as i128 * self.d) as u128;
        let lim2 = lim.saturating_mul(lim);
        move |s| {
            let s = s as i128;
            let (qx, qy) = ((self.c.0 + s * self.w.0).unsigned_abs(), (self.c.1 + s * self.w.1).unsigned_abs());
            if qx > lim || qy > lim {
                return false;
            }
            let (x2, y2) = (qx.saturating_mul(qx), qy.saturating_mul(qy));
            x2 <= lim2 && y2 <= lim2 - x2
        }
    }
    fn modo(&self) -> Modo {
        let (dot, ww) = punto_punto(self.c, self.w);
        Modo::Convexa { vertice: if ww == 0 { 0 } else { (-dot).div_euclid(ww) } }
    }
    fn intervalo(&self, radio: Mil, con_ultimo: bool) -> Option<(Instante, Instante)> {
        if radio < 0 {
            return None;
        }
        let pred = self.dentro(radio);
        let (primero, testigo) = buscar(self.l, &pred, self.modo())?;
        let fin = if con_ultimo { ultimo(testigo, self.l, &pred) } else { testigo };
        Some((self.t0 + primero, self.t0 + fin))
    }
}

pub fn primer_acercamiento(a: Tramo, b: Tramo, radio: Mil) -> Option<Instante> {
    relativo(&a, &b)?.intervalo(radio, false).map(|(primero, _)| primero)
}

pub fn intervalo_de_acercamiento(a: Tramo, b: Tramo, radio: Mil) -> Option<(Instante, Instante)> {
    relativo(&a, &b)?.intervalo(radio, true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Intercepcion {
    pub instante: Instante,
    pub punto: Punto,
}

pub fn interceptar(perseguidor: Punto, desde: Instante, velocidad: Mil, radio: Mil, presa: &Plan) -> Option<Intercepcion> {
    let (primero, ultimo) = (presa.vertices.first()?, presa.vertices.last()?);
    let antes = (desde < primero.en).then(|| Tramo::quieto(primero.p, desde, primero.en));
    let despues = Tramo::quieto(ultimo.p, ultimo.en.max(desde), ultimo.en.max(desde) + HORIZONTE_MS);
    let instante = antes
        .into_iter()
        .chain(Tramo::del_plan(presa).filter(|t| t.b.en >= desde))
        .chain(std::iter::once(despues))
        .find_map(|t| interceptar_tramo(perseguidor, desde, velocidad, radio, &t))?;
    Some(Intercepcion { instante, punto: presa.posicion_en(instante)? })
}

fn interceptar_tramo(p: Punto, desde: Instante, v: Mil, radio: Mil, t: &Tramo) -> Option<Instante> {
    if t.degenerado() || radio < 0 || v < 0 {
        return None;
    }
    let t0 = t.a.en.max(desde);
    if t0 > t.b.en {
        return None;
    }
    let da = t.duracion();
    let (dx, dy) = t.delta();
    let k = (t0 - t.a.en) as i128;
    let c = (da * (t.a.p.x - p.x) as i128 + k * dx, da * (t.a.p.y - p.y) as i128 + k * dy);
    let w = (dx, dy);
    let u0 = v as i128 * (t0 - desde) as i128 + 1000 * radio as i128;
    let (v, l) = (v as i128, t.b.en - t0);
    let pred = |s: i64| {
        let s = s as i128;
        let (cx, cy) = (c.0 + s * w.0, c.1 + s * w.1);
        let alcance = da * (u0 + v * s);
        (cx * cx + cy * cy) * 1_000_000 <= alcance * alcance
    };
    let a2 = 1_000_000 * (w.0 * w.0 + w.1 * w.1) - da * da * v * v;
    let modo = if a2 > 0 {
        let b = 2 * (1_000_000 * (c.0 * w.0 + c.1 * w.1) - da * da * u0 * v);
        Modo::Convexa { vertice: (-b).div_euclid(2 * a2) }
    } else {
        Modo::Monotona
    };
    buscar(l, &pred, modo).map(|(primero, _)| t0 + primero)
}

#[cfg(test)]
mod pruebas;

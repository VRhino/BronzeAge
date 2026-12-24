use crate::{dentro, LADO};
use base::{interpolar, Instante, Mil, Plan, Punto, Vertice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub min: Punto,
    pub max: Punto,
}

impl Rect {
    pub fn contiene(&self, p: Punto) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

pub struct Ojos {
    lista: Vec<(Punto, Mil)>,
    celdas: Vec<((i64, i64), u32)>,
}

fn celda(x: Mil, y: Mil) -> (i64, i64) {
    (x.div_euclid(LADO), y.div_euclid(LADO))
}

fn celdas_de(a: Punto, b: Punto) -> impl Iterator<Item = (i64, i64)> {
    let ((c0, f0), (c1, f1)) = (celda(a.x, a.y), celda(b.x, b.y));
    (c0..=c1).flat_map(move |c| (f0..=f1).map(move |f| (c, f)))
}

impl Ojos {
    pub fn nuevos(lista: Vec<(Punto, Mil)>) -> Self {
        let mut celdas: Vec<((i64, i64), u32)> = lista.iter().zip(0..).flat_map(|(&(c, r), i)| celdas_de(Punto::new(c.x - r, c.y - r), Punto::new(c.x + r, c.y + r)).map(move |k| (k, i))).collect();
        celdas.sort_unstable();
        Self { lista, celdas }
    }

    pub fn lista(&self) -> &[(Punto, Mil)] {
        &self.lista
    }

    fn en_celda(&self, k: (i64, i64)) -> impl Iterator<Item = u32> + '_ {
        let desde = self.celdas.partition_point(|&(c, _)| c < k);
        self.celdas[desde..].iter().take_while(move |&&(c, _)| c == k).map(|&(_, i)| i)
    }

    pub fn ve(&self, p: Punto) -> bool {
        self.en_celda(celda(p.x, p.y)).any(|i| dentro(self.lista[i as usize].0, p, self.lista[i as usize].1))
    }

    fn junto_a(&self, a: Punto, b: Punto) -> Vec<(Punto, Mil)> {
        let min = Punto::new(a.x.min(b.x) - 2, a.y.min(b.y) - 2);
        let max = Punto::new(a.x.max(b.x) + 2, a.y.max(b.y) + 2);
        let mut ids: Vec<u32> = celdas_de(min, max).flat_map(|k| self.en_celda(k)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| self.lista[i as usize]).collect()
    }
}

fn suelo(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

fn en_disco(a: Vertice, b: Vertice, c: Punto, r: Mil, desde: i128, hasta: i128) -> Option<(i128, i128)> {
    let dt = (b.en - a.en) as i128;
    let (dx, dy) = ((b.p.x - a.p.x) as i128, (b.p.y - a.p.y) as i128);
    let (ex, ey) = ((a.p.x - c.x) as i128 * dt, (a.p.y - c.y) as i128 * dt);
    let dentro = |s: i128| (ex + dx * s).pow(2) + (ey + dy * s).pow(2) <= (r as i128 * dt).pow(2);
    let aa = dx * dx + dy * dy;
    let minimo = if aa == 0 { desde } else { suelo(-(ex * dx + ey * dy), aa).clamp(desde, hasta) };
    let m = [minimo, (minimo + 1).min(hasta)].into_iter().find(|&s| dentro(s))?;
    let lo = if dentro(desde) { desde } else { partir(desde, m, |s| !dentro(s)) };
    let hi = if dentro(hasta) { hasta } else { partir(hasta, m, |s| !dentro(s)) };
    Some((lo, hi))
}

fn partir(mut fuera: i128, mut dentro: i128, es_fuera: impl Fn(i128) -> bool) -> i128 {
    while (dentro - fuera).abs() > 1 {
        let mid = fuera + (dentro - fuera) / 2;
        if es_fuera(mid) { fuera = mid } else { dentro = mid }
    }
    dentro
}

fn al_alcance(a: Vertice, b: Vertice, ojos: &[(Punto, Mil)], desde: i128, hasta: i128) -> Option<(i64, i64)> {
    let mut trozos: Vec<(i128, i128)> = ojos.iter().filter_map(|&(c, r)| en_disco(a, b, c, r, desde, hasta)).collect();
    trozos.sort_unstable();
    let mut trozos = trozos.into_iter();
    let (lo, mut hi) = trozos.next()?;
    for (l, h) in trozos {
        if l > hi {
            break;
        }
        hi = hi.max(h);
    }
    Some((lo as i64, hi as i64))
}

pub fn tramo_visible(plan: &Plan, t: Instante, horizonte_ms: i64, ojos: &Ojos) -> Vec<Vertice> {
    recortar(plan, t, horizonte_ms, |p| ojos.ve(p), |a, b| ojos.junto_a(a, b))
}

pub(crate) fn recortar(plan: &Plan, t: Instante, horizonte_ms: i64, ve: impl Fn(Punto) -> bool, junto_a: impl Fn(Punto, Punto) -> Vec<(Punto, Mil)>) -> Vec<Vertice> {
    let (Some(p0), Some(fin_plan)) = (plan.posicion_en(t), plan.fin()) else { return vec![] };
    if fin_plan <= t {
        return if ve(p0) { vec![Vertice { p: p0, en: t }] } else { vec![] };
    }
    let limite = t + horizonte_ms;
    let vertices: Vec<Vertice> = (plan.inicio() > Some(t)).then_some(Vertice { p: p0, en: t }).into_iter().chain(plan.vertices.iter().copied()).collect();
    let mut out: Vec<Vertice> = Vec::new();
    for (i, w) in vertices.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        if a.en > limite {
            break;
        }
        if a.en == b.en {
            continue;
        }
        let salto = b.en <= limite && vertices.get(i + 2).is_some_and(|c| c.en == b.en && c.p != b.p);
        let (desde, hasta) = (a.en.max(t), b.en.min(limite) - salto as i64);
        let Some((lo, hi)) = (desde <= hasta).then(|| al_alcance(a, b, &junto_a(interpolar(a, b, desde), interpolar(a, b, hasta)), (desde - a.en) as i128, (hasta - a.en) as i128)).flatten() else {
            if out.is_empty() { continue } else { break }
        };
        if out.is_empty() {
            out.push(Vertice { p: interpolar(a, b, a.en + lo), en: a.en + lo });
        } else if a.en + lo != desde {
            break;
        }
        out.push(Vertice { p: interpolar(a, b, a.en + hi), en: a.en + hi });
        if a.en + hi != hasta || salto {
            break;
        }
    }
    out
}

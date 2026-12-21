//! Horizonte de lo ajeno (Niebla_De_Guerra §5.4, Arquitectura/13 §5): de un plan ajeno solo viaja el tramo que cae
//! al alcance de los ojos que lo ven y dentro del horizonte corto, de modo que el destino final no se revela.

use base::{interpolar, Instante, Mil, Plan, Punto, Vertice};

/// Rectángulo de vista (milésimas), límites incluidos.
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

fn suelo(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// Milisegundos `[lo, hi]` dentro del tramo `a → b` (`b.en > a.en`) y de `[desde, hasta]` (relativos a `a`) en que la posición cae en el disco de centro `c` y radio `r`, límite incluido.
/// Exacto: compara cada milisegundo sin redondear la posición (`|e·dt + d·s|² ≤ (r·dt)²`), así que el borde no se corre.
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

/// Milisegundos `[lo, hi]` del primer pedazo del tramo `a → b` al alcance de algún ojo (la unión de los discos, juntando los que se solapan), dentro de `[desde, hasta]` relativos a `a`.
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

/// Tramo del plan visible en `t`: lo que cae al alcance de los `ojos` (centro y radio) y dentro de `[t, t + horizonte_ms]`, con vértices de corte
/// interpolados en el borde de los discos. Vacío si el plan no entra en lo que ven en ese horizonte.
///
/// - El plan no se revela más allá del horizonte: el último vértice es, como mucho, la posición en `t + horizonte_ms`, no el destino.
///   Solo si el plan **acaba** dentro del horizonte se ve dónde se detiene (la columna se para ahí a la vista).
/// - Devuelve solo el **primer pedazo contiguo** al alcance de los ojos; el resto, en el siguiente muestreo.
/// - Un plan que ya acabó (o de un solo punto) da un vértice en `t` si está al alcance.
pub fn tramo_visible(plan: &Plan, t: Instante, horizonte_ms: i64, ojos: &[(Punto, Mil)]) -> Vec<Vertice> {
    let (Some(p0), Some(fin_plan)) = (plan.posicion_en(t), plan.fin()) else { return vec![] };
    if fin_plan <= t {
        let visto = ojos.iter().any(|&(c, r)| (p0.x - c.x) as i128 * (p0.x - c.x) as i128 + (p0.y - c.y) as i128 * (p0.y - c.y) as i128 <= r as i128 * r as i128);
        return if visto { vec![Vertice { p: p0, en: t }] } else { vec![] };
    }
    let limite = t + horizonte_ms;
    let vertices: Vec<Vertice> = Some(Vertice { p: p0, en: t }).filter(|_| plan.inicio() > Some(t)).into_iter().chain(plan.vertices.iter().copied()).collect();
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
        let Some((lo, hi)) = (desde <= hasta).then(|| al_alcance(a, b, ojos, (desde - a.en) as i128, (hasta - a.en) as i128)).flatten() else {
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

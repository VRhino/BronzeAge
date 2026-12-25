use super::lugar::MEDIO_ANCHO_SIN_DATO;
use base::{Mil, Punto};
use mundo::Mundo;
use std::collections::BTreeMap;

const LADO_CUBO: Mil = 16_000;
pub(crate) const ALCANCE: Mil = 10_000;

#[derive(Clone, Copy, Debug)]
struct Tramo {
    a: Punto,
    b: Punto,
    navegable: bool,
    anchos: [Mil; 2],
}

pub(crate) struct Cauces {
    tramos: Vec<Tramo>,
    cubos: BTreeMap<(i64, i64), Vec<u32>>,
}

fn cubo(v: Mil) -> i64 {
    v.div_euclid(LADO_CUBO)
}

fn dist2_a_tramo(p: Punto, a: Punto, b: Punto) -> i128 {
    let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
    let (px, py) = ((p.x - a.x) as i128, (p.y - a.y) as i128);
    let l2 = dx * dx + dy * dy;
    let t = px * dx + py * dy;
    if l2 == 0 || t <= 0 {
        return px * px + py * py;
    }
    if t >= l2 {
        let (qx, qy) = ((p.x - b.x) as i128, (p.y - b.y) as i128);
        return qx * qx + qy * qy;
    }
    let c = px * dy - py * dx;
    (c * c + l2 - 1) / l2
}

impl Cauces {
    pub(crate) fn de(mundo: &Mundo) -> Self {
        let mut tramos = vec![];
        for r in mundo.rios() {
            let puntos: Vec<Punto> = r.puntos.iter().map(|q| Punto::new(q.x, q.y)).collect();
            let ancho = |k: usize| r.anchos.get(k).map_or(2 * MEDIO_ANCHO_SIN_DATO, |&a| Mil::from(a));
            tramos.extend(puntos.windows(2).enumerate().map(|(k, w)| Tramo { a: w[0], b: w[1], navegable: r.navegable, anchos: [ancho(k), ancho(k + 1)] }));
        }
        Self::de_tramos(tramos)
    }

    fn de_tramos(tramos: Vec<Tramo>) -> Self {
        let mut cubos: BTreeMap<(i64, i64), Vec<u32>> = BTreeMap::new();
        for (i, t) in tramos.iter().enumerate() {
            let (x0, x1) = (cubo(t.a.x.min(t.b.x) - ALCANCE), cubo(t.a.x.max(t.b.x) + ALCANCE));
            let (y0, y1) = (cubo(t.a.y.min(t.b.y) - ALCANCE), cubo(t.a.y.max(t.b.y) + ALCANCE));
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    cubos.entry((cx, cy)).or_default().push(i as u32);
                }
            }
        }
        Self { tramos, cubos }
    }

    pub(crate) fn junto_al_rio(&self, p: Punto, radio: Mil, media: Mil, media_navegable: Mil) -> bool {
        debug_assert!(radio + media.max(media_navegable) <= ALCANCE, "la rejilla de cauces no llega a {radio} + media anchura");
        let Some(ids) = self.cubos.get(&(cubo(p.x), cubo(p.y))) else { return false };
        ids.iter().any(|&i| {
            let t = self.tramos[i as usize];
            let limite = (if t.navegable { media_navegable } else { media } + radio) as i128;
            dist2_a_tramo(p, t.a, t.b) < limite * limite
        })
    }

    pub(crate) fn moja(&self, p: Punto, margen: Mil) -> bool {
        let Some(ids) = self.cubos.get(&(cubo(p.x), cubo(p.y))) else { return false };
        ids.iter().any(|&i| {
            let t = self.tramos[i as usize];
            let (dx, dy) = ((t.b.x - t.a.x) as i128, (t.b.y - t.a.y) as i128);
            let l2 = (dx * dx + dy * dy).max(1);
            let f = ((p.x - t.a.x) as i128 * dx + (p.y - t.a.y) as i128 * dy).clamp(0, l2);
            let ancho = (t.anchos[0] as i128 * (l2 - f) + t.anchos[1] as i128 * f) / l2;
            let limite = ancho / 2 + margen as i128;
            dist2_a_tramo(p, t.a, t.b) < limite * limite
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rio(puntos: &[(i64, i64)], navegable: bool) -> Cauces {
        let p: Vec<Punto> = puntos.iter().map(|&(x, y)| Punto::new(x, y)).collect();
        Cauces::de_tramos(p.windows(2).map(|w| Tramo { a: w[0], b: w[1], navegable, anchos: [1_000, 2_000] }).collect())
    }

    #[test]
    fn ve_un_rio_navegable_del_cubo_vecino_a_nueve_u() {
        let c = rio(&[(0, 7_500), (40_000, 7_500)], true);
        assert!(c.junto_al_rio(Punto::new(20_000, 16_500), 8_000, 750, 1_500));
    }

    #[test]
    fn mide_la_distancia_al_trazo_y_no_a_la_celda() {
        let c = rio(&[(0, 10_000), (40_000, 10_000)], false);
        assert!(c.junto_al_rio(Punto::new(20_000, 10_400), 750, 750, 1_500), "a 0,4 u, encima del agua");
        assert!(c.junto_al_rio(Punto::new(20_000, 11_499), 750, 750, 1_500), "a décimas del límite");
        assert!(!c.junto_al_rio(Punto::new(20_000, 11_500), 750, 750, 1_500), "a 1,5 u justos ya vale");
        assert!(!c.junto_al_rio(Punto::new(20_000, 30_000), 750, 750, 1_500), "lejos");
        assert!(c.junto_al_rio(Punto::new(41_000, 10_000), 750, 750, 1_500));
        assert!(!c.junto_al_rio(Punto::new(41_600, 10_000), 750, 750, 1_500));
    }

    #[test]
    fn moja_hasta_media_anchura_de_verdad_y_el_margen_se_suma() {
        let c = rio(&[(0, 0), (40_000, 0)], false);
        let en = |x, y| Punto::new(x, y);
        assert!(c.moja(en(0, 499), 0) && !c.moja(en(0, 500), 0));
        assert!(c.moja(en(20_000, 749), 0) && !c.moja(en(20_000, 750), 0), "el ancho cambia a lo largo del tramo");
        assert!(c.moja(en(40_000, -2_349), 1_350) && !c.moja(en(40_000, -2_350), 1_350));
    }

    #[test]
    fn el_navegable_pide_su_media_anchura_y_el_radio_es_el_de_lo_que_se_levanta() {
        let c = rio(&[(0, 0), (30_000, 30_000)], true);
        let p = Punto::new(15_000 + 1_414, 15_000 - 1_414);
        assert!(c.junto_al_rio(p, 750, 750, 1_500));
        assert!(!c.junto_al_rio(p, 400, 750, 1_500));
    }

    #[test]
    fn la_rejilla_encuentra_los_tramos_en_el_borde_de_su_cubo() {
        let c = rio(&[(15_900, -5_000), (15_900, 50_000)], false);
        assert!(c.junto_al_rio(Punto::new(16_100, 20_000), 750, 750, 1_500), "el punto cae en el cubo de al lado del tramo");
        assert!(c.junto_al_rio(Punto::new(15_900 + 5_000, 20_000), 4_800, 750, 1_500), "una plaza a 5 u");
    }
}

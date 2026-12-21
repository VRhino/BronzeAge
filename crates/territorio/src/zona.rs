//! Zonas de influencia y fronteras duras (Doc 1.2). Una zona es un disco que crece con cada edificio; cuando toca la de otra
//! Facción se le quita lo que cae a la vez en el disco rival y al otro lado de un semiplano que reparte la distancia según el radio de cada una, y se mueve al crecer los radios.
//! La línea exacta del semiplano no es de nadie. Las de la misma Facción se solapan y no se recortan.
//!
//! Todo lo que decide es aritmética entera exacta (`i128`, sin raíces); el polígono es solo presentación y usa `f64`.

use base::{Mil, Punto};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

/// Una zona en un instante: centro, radio (milésimas) y Facción dueña.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Disco {
    pub centro: Punto,
    pub radio: Mil,
    pub faccion: u32,
}

/// ¿Se tocan los discos? (distancia ≤ suma de radios, con igualdad: tocarse es llegar.)
pub fn se_tocan(a: &Disco, b: &Disco) -> bool {
    let r = (a.radio + b.radio) as i128;
    a.centro.dist2(b.centro) <= r * r
}

/// ¿`otro` recorta la zona de `yo`? Solo las de otra Facción que la tocan (y que no coinciden en el centro).
fn recorta(yo: &Disco, otro: &Disco) -> bool {
    yo.faccion != otro.faccion && yo.centro != otro.centro && se_tocan(yo, otro)
}

/// ¿`p` está estrictamente del lado de `yo` respecto de la frontera con `otro`? La frontera pasa a `d · r_yo / (r_yo + r_otro)` de su
/// centro, perpendicular a la recta que une los centros: `(p − c)·(o − c) < d² · r_yo / (r_yo + r_otro)`.
fn de_mi_lado(p: Punto, yo: &Disco, otro: &Disco) -> bool {
    let (vx, vy) = ((otro.centro.x - yo.centro.x) as i128, (otro.centro.y - yo.centro.y) as i128);
    let (px, py) = ((p.x - yo.centro.x) as i128, (p.y - yo.centro.y) as i128);
    let punto = px * vx + py * vy;
    punto * ((yo.radio + otro.radio) as i128) < (vx * vx + vy * vy) * yo.radio as i128
}

/// ¿`p` cae dentro de la zona real de `yo` (disco menos lo que le quitan los vecinos)? Solo se pierde lo que llega también al disco rival; la línea de la frontera no es de ninguna de las dos.
pub fn en_zona<'a>(p: Punto, yo: &Disco, vecinos: impl IntoIterator<Item = &'a Disco>) -> bool {
    let r = yo.radio as i128;
    p.dist2(yo.centro) <= r * r
        && vecinos.into_iter().all(|o| {
            let ro = o.radio as i128;
            !recorta(yo, o) || p.dist2(o.centro) > ro * ro || de_mi_lado(p, yo, o)
        })
}

/// Zona real de `yo` en polígonos de `lados` vértices: el disco menos lo que le quitan los vecinos. Cada pieza es su borde exterior (antihorario) y sus huecos
/// (horarios); un hueco aparece cuando el disco rodea a una plaza rival entera. Es presentación (`Asentamiento.zona`): no entra en ninguna decisión ni en el hash.
pub fn zona<'a>(yo: &Disco, vecinos: impl IntoIterator<Item = &'a Disco>, lados: usize) -> Vec<Vec<Vec<Punto>>> {
    let lados = lados.max(3);
    let disco = circulo(yo, yo.radio as f64, lados);
    let mordiscos: Vec<Vec<[f64; 2]>> = vecinos.into_iter().filter(|o| recorta(yo, o)).map(|o| mordisco(yo, o, lados)).filter(|m| m.len() >= 3).collect();
    let piezas = if mordiscos.is_empty() { vec![vec![disco]] } else { disco.overlay(&mordiscos, OverlayRule::Difference, FillRule::NonZero) };
    piezas.into_iter().map(|pieza| pieza.into_iter().map(|lazo| lazo.into_iter().map(|[x, y]| Punto::new(x.round() as Mil, y.round() as Mil)).collect()).collect()).collect()
}

/// El borde exterior de la pieza mayor de [`zona`].
pub fn poligono<'a>(yo: &Disco, vecinos: impl IntoIterator<Item = &'a Disco>, lados: usize) -> Vec<Punto> {
    zona(yo, vecinos, lados).into_iter().filter_map(|mut pieza| (!pieza.is_empty()).then(|| pieza.swap_remove(0))).max_by(|a, b| area(a).total_cmp(&area(b))).unwrap_or_default()
}

fn area(l: &[Punto]) -> f64 {
    (0..l.len()).map(|i| l[i].x as f64 * l[(i + 1) % l.len()].y as f64 - l[(i + 1) % l.len()].x as f64 * l[i].y as f64).sum()
}

fn circulo(d: &Disco, r: f64, lados: usize) -> Vec<[f64; 2]> {
    let (cx, cy) = (d.centro.x as f64, d.centro.y as f64);
    (0..lados).map(|i| std::f64::consts::TAU * i as f64 / lados as f64).map(|a| [cx + r * a.cos(), cy + r * a.sin()]).collect()
}

/// Lo que `otro` le quita a `yo`: su disco, trazado por fuera, más allá de la frontera.
fn mordisco(yo: &Disco, otro: &Disco, lados: usize) -> Vec<[f64; 2]> {
    let (vx, vy) = ((otro.centro.x - yo.centro.x) as f64, (otro.centro.y - yo.centro.y) as f64);
    let k = (vx * vx + vy * vy) * yo.radio as f64 / (yo.radio + otro.radio) as f64;
    let fuera = |p: [f64; 2]| (p[0] - yo.centro.x as f64) * vx + (p[1] - yo.centro.y as f64) * vy - k;
    let disco = circulo(otro, otro.radio as f64 / (std::f64::consts::PI / lados as f64).cos(), lados);
    let mut out = Vec::with_capacity(lados + 1);
    for i in 0..disco.len() {
        let (a, b) = (disco[i], disco[(i + 1) % disco.len()]);
        let (fa, fb) = (fuera(a), fuera(b));
        if fa >= 0.0 {
            out.push(a);
        }
        if (fa < 0.0) != (fb < 0.0) {
            let t = fa / (fa - fb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}
#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(x: Mil, y: Mil, r: Mil, f: u32) -> Disco {
        Disco { centro: Punto::new(x, y), radio: r, faccion: f }
    }

    #[test]
    fn disco_solo() {
        let a = d(0, 0, 10_000, 1);
        assert!(en_zona(Punto::new(10_000, 0), &a, []));
        assert!(!en_zona(Punto::new(10_001, 0), &a, []));
    }

    #[test]
    fn frontera_reparte_por_radios() {
        // A (r 6) y B (r 12) a 18: se tocan justo; la frontera pasa a 18·6/18 = 6 de A y esa línea no es de ninguna.
        let (a, b) = (d(0, 0, 6_000, 1), d(18_000, 0, 12_000, 2));
        assert!(se_tocan(&a, &b));
        assert!(en_zona(Punto::new(5_999, 0), &a, [&b]));
        assert!(!en_zona(Punto::new(6_000, 0), &a, [&b]));
        assert!(!en_zona(Punto::new(6_000, 0), &b, [&a]));
        assert!(en_zona(Punto::new(6_001, 0), &b, [&a]));
    }

    #[test]
    fn sin_contacto_no_se_recorta() {
        let (a, b) = (d(0, 0, 6_000, 1), d(30_000, 0, 6_000, 2));
        assert!(!se_tocan(&a, &b));
        assert!(en_zona(Punto::new(6_000, 0), &a, [&b]));
    }

    #[test]
    fn la_misma_faccion_se_solapa() {
        let (a, b) = (d(0, 0, 10_000, 1), d(15_000, 0, 10_000, 1));
        assert!(en_zona(Punto::new(10_000, 0), &a, [&b]));
        assert!(en_zona(Punto::new(5_000, 0), &b, [&a]));
    }

    #[test]
    fn la_frontera_se_mueve_al_crecer() {
        let a = d(0, 0, 6_000, 1);
        let b = d(20_000, 0, 6_000, 2);
        assert!(!se_tocan(&a, &b));
        let (a2, b2) = (d(0, 0, 10_000, 1), d(15_000, 0, 6_000, 2));
        // k = 15·10/16 = 9,375: la de radio mayor conserva más que la mitad, sin contar la línea.
        assert!(en_zona(Punto::new(9_374, 0), &a2, [&b2]));
        assert!(!en_zona(Punto::new(9_375, 0), &a2, [&b2]));
    }

    fn area(p: &[Punto]) -> f64 {
        let n = p.len();
        (0..n).map(|i| (p[i].x as f64 * p[(i + 1) % n].y as f64 - p[(i + 1) % n].x as f64 * p[i].y as f64) / 2.0).sum::<f64>().abs()
    }

    #[test]
    fn poligono_de_un_disco_y_recortado() {
        let a = d(0, 0, 10_000, 1);
        let ideal = std::f64::consts::PI * 1e8;
        let entero = area(&poligono(&a, [], 48));
        assert!((entero / ideal - 1.0).abs() < 0.01, "{entero} vs {ideal}");
        // Con un rival igual a 15: la frontera está a 7,5 y el polígono pierde bastante.
        let b = d(15_000, 0, 10_000, 2);
        let recortado = poligono(&a, [&b], 48);
        assert!(area(&recortado) < entero * 0.95);
        assert!(recortado.iter().all(|p| p.x <= 7_501), "ningún vértice pasa de la frontera");
        // Misma Facción: sin recorte.
        let c = d(15_000, 0, 10_000, 1);
        assert_eq!(poligono(&a, [&c], 48), poligono(&a, [], 48));
    }

    #[test]
    fn la_zona_dibujada_es_la_de_la_regla() {
        let (a, b) = (d(0, 0, 90_000, 1), d(90_000, 0, 30_000, 2));
        let dibujada: f64 = zona(&a, [&b], 96).iter().flatten().map(|l| area(l)).sum();
        let regla = (-90..=90).flat_map(|x| (-90..=90).map(move |y| Punto::new(x * 1_000, y * 1_000))).filter(|&p| en_zona(p, &a, [&b])).count() as f64 * 1e6;
        assert!((dibujada / regla - 1.0).abs() < 0.01, "{dibujada} frente a {regla}");
        assert!(poligono(&a, [&b], 96).iter().any(|p| p.x > 80_000 && p.y.abs() > 30_000), "rodea el disco rival por los lados");
    }

    #[test]
    fn una_rival_rodeada_deja_un_hueco() {
        let (a, b) = (d(0, 0, 90_000, 1), d(60_000, 0, 25_000, 2));
        let piezas = zona(&a, [&b], 96);
        assert_eq!(piezas.len(), 1);
        assert_eq!(piezas[0].len(), 2, "borde y hueco");
        assert!(super::area(&piezas[0][0]) > 0.0 && super::area(&piezas[0][1]) < 0.0);
    }
}

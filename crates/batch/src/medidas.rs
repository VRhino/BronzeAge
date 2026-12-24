use crate::geo::{Cargado, Geo};
use crate::sim::{self, Corrida};
use base::{Punto, Rng};
use nucleo::Nucleo;
use std::collections::BTreeMap;

const MIN_MS: f64 = 60_000.0;
const CELDA: i64 = 1_000;
pub const PLAZAS_POR_FOCO: f64 = 45.0;

pub struct Plaza {
    pub id: u64,
    pub pos: Punto,
    pub nivel: u32,
    pub radio: i64,
    pub anillo: usize,
    pub campamento: usize,
    pub parcelas: Vec<u32>,
}

pub fn plazas_finales(n: &Nucleo, geo: &Geo) -> Vec<Plaza> {
    n.estado()
        .asentamientos
        .values()
        .map(|a| {
            let (anillo, campamento) = geo.anillo(a.posicion);
            Plaza { id: a.id, pos: a.posicion, nivel: a.nivel(), radio: a.radio, anillo, campamento, parcelas: a.parcelas.iter().copied().collect() }
        })
        .collect()
}

pub fn pct(a: usize, b: usize) -> Option<f64> {
    (b > 0).then(|| 100.0 * a as f64 / b as f64)
}

pub fn separacion_minima(plazas: &[Plaza]) -> Option<f64> {
    plazas.iter().enumerate().flat_map(|(i, a)| plazas[i + 1..].iter().map(move |b| a.pos.dist(b.pos))).min().map(|d| d as f64 / 1000.0)
}

pub fn obras_en_pie(n: &Nucleo) -> Vec<(u32, Punto)> {
    n.estado()
        .asentamientos
        .values()
        .flat_map(|a| {
            let pueblos = a.economia.pueblos.iter().filter_map(|p| n.posicion_del_pueblo(p));
            let avanzadas = a.economia.avanzadas.iter().map(|v| v.posicion);
            std::iter::once(a.posicion).chain(pueblos).chain(avanzadas).map(move |p| (a.faccion, p))
        })
        .collect()
}

pub fn en_suelo_ajeno(n: &Nucleo) -> usize {
    let (facciones, puntos): (Vec<u32>, Vec<Punto>) = obras_en_pie(n).into_iter().unzip();
    ajenas(&facciones, &n.faccion_del_suelo(&puntos))
}

fn ajenas(facciones: &[u32], suelo: &[Option<u32>]) -> usize {
    facciones.iter().zip(suelo).filter(|(f, s)| s.is_some_and(|s| s != **f)).count()
}

pub fn ciudades_sin_sus_quince(n: &Nucleo) -> usize {
    let radio = n.estado().reglas.territorio.nucleo_ciudad;
    n.estado().asentamientos.values().filter(|a| pierde_nucleo(a.posicion, radio, |p| n.es_agua(p) || n.en_zona(a.id, p))).count()
}

fn pierde_nucleo(ciudad: Punto, radio: i64, suya: impl Fn(Punto) -> bool) -> bool {
    let (lado, centro) = (radio / CELDA, |v: i64| v.div_euclid(CELDA) * CELDA + CELDA / 2);
    let (x, y) = (centro(ciudad.x), centro(ciudad.y));
    (-lado..=lado)
        .flat_map(|dx| (-lado..=lado).map(move |dy| (dx, dy)))
        .filter(|(dx, dy)| dx * dx + dy * dy <= lado * lado)
        .any(|(dx, dy)| !suya(Punto::new(x + dx * CELDA, y + dy * CELDA)))
}

pub fn cerca_de_campamento(plazas: &[Plaza], geo: &Geo, exclusion: i64) -> usize {
    plazas.iter().filter(|p| geo.campamentos.iter().any(|c| p.pos.dist2(*c) < (exclusion as i128).pow(2))).count()
}

pub fn mayor_fraccion_y_masas_llenas(n: &Nucleo, plazas: &[Plaza], geo: &Geo) -> (Option<f64>, usize) {
    let mut mayor: Option<f64> = None;
    for p in plazas {
        let mut por_masa: BTreeMap<usize, usize> = BTreeMap::new();
        p.parcelas.iter().for_each(|&i| *por_masa.entry(geo.parcelas[i as usize].1).or_insert(0) += 1);
        for (masa, k) in por_masa.into_iter().filter(|&(m, _)| geo.total_por_masa[m] >= 2) {
            let f = 100.0 * k as f64 / geo.total_por_masa[masa] as f64;
            mayor = Some(mayor.map_or(f, |m| m.max(f)));
        }
    }
    let mut ocupadas = vec![0usize; geo.total_por_masa.len()];
    n.estado().parcelas_ocupadas.keys().for_each(|&i| ocupadas[geo.parcelas[i as usize].1] += 1);
    let llenas = ocupadas.iter().zip(&geo.total_por_masa).filter(|(o, t)| **t > 0 && o == t).count();
    (mayor, llenas)
}

pub fn nodos_por_ciudad(n: &Nucleo, plazas: &[Plaza], nodos: &[Punto]) -> Vec<usize> {
    plazas.iter().map(|p| nodos.iter().filter(|&&q| n.en_zona(p.id, q)).count()).collect()
}

pub fn contactos(n: &Nucleo, plazas: &[Plaza]) -> (Option<f64>, usize) {
    let mut por_plaza: BTreeMap<u64, usize> = BTreeMap::new();
    for &(a, b) in &n.estado().contactos {
        *por_plaza.entry(a).or_insert(0) += 1;
        *por_plaza.entry(b).or_insert(0) += 1;
    }
    let total: usize = por_plaza.values().sum();
    ((!plazas.is_empty()).then(|| total as f64 / plazas.len() as f64), por_plaza.values().copied().max().unwrap_or(0))
}

fn area(lazos: &[Vec<Punto>]) -> f64 {
    let cordon = |l: &Vec<Punto>| (0..l.len()).map(|i| (l[i].x as f64) * (l[(i + 1) % l.len()].y as f64) - (l[(i + 1) % l.len()].x as f64) * (l[i].y as f64)).sum::<f64>();
    lazos.iter().map(cordon).sum::<f64>().abs() / 2.0
}

pub fn tierra_frente_al_circulo(n: &Nucleo, plazas: &[Plaza]) -> (Option<f64>, Option<f64>, Option<f64>) {
    let completo = |r: f64| std::f64::consts::PI * r * r;
    let razones: Vec<f64> = plazas.iter().filter(|p| p.radio > 0).map(|p| 100.0 * area(&n.lazos_zona(p.id)) / completo(p.radio as f64)).collect();
    let media = (!razones.is_empty()).then(|| razones.iter().sum::<f64>() / razones.len() as f64);
    (media, razones.iter().copied().reduce(f64::min), razones.iter().copied().reduce(f64::max))
}

pub fn cobertura_de_metales(n: &Nucleo, plazas: &[Plaza], geo: &Geo) -> ([[Option<f64>; 3]; 2], [usize; 3]) {
    let (mut total, mut cubiertos, mut por_anillo) = ([[0usize; 3]; 2], [[0usize; 3]; 2], [0usize; 3]);
    for m in &geo.metales {
        total[m.tipo][m.anillo] += 1;
        por_anillo[m.anillo] += 1;
        let cubierto = plazas.iter().any(|p| n.en_zona(p.id, m.p));
        cubiertos[m.tipo][m.anillo] += cubierto as usize;
    }
    let pc = |t: usize, a: usize| pct(cubiertos[t][a], total[t][a]);
    ([[pc(0, 0), pc(0, 1), pc(0, 2)], [pc(1, 0), pc(1, 1), pc(1, 2)]], por_anillo)
}

pub struct Malla {
    pub fundables: [usize; 3],
    pub verdes: [usize; 3],
}

pub const PUNTOS_POR_ANILLO: usize = 2000;
const INTENTOS_MALLA: usize = 150_000;

pub fn sondear_malla(c: &Cargado, geo: &Geo, semilla: u64) -> Malla {
    let n = sim::nucleo_nuevo(c, semilla);
    let mut rng = Rng::derivado(semilla, "batch-territorio/malla");
    let mut m = Malla { fundables: [0; 3], verdes: [0; 3] };
    for _ in 0..INTENTOS_MALLA {
        if m.fundables.iter().all(|&k| k >= PUNTOS_POR_ANILLO) {
            break;
        }
        let p = Punto::new(rng.por_debajo(geo.ancho as u64) as i64, rng.por_debajo(geo.alto as u64) as i64);
        let anillo = geo.anillo(p).0;
        if m.fundables[anillo] >= PUNTOS_POR_ANILLO || !c.mundo.transitable_en(p.x, p.y) {
            continue;
        }
        let v = n.viabilidad(p, 1).expect("el núcleo tiene mundo");
        if v.motivo.is_none() {
            m.fundables[anillo] += 1;
            m.verdes[anillo] += (v.color == territorio::Viabilidad::Verde) as usize;
        }
    }
    m
}

pub fn tiempo_primera_plaza_min(c: &Corrida) -> Option<f64> {
    let t: Vec<f64> = c.reg.fundaciones.iter().filter(|f| f.primera).map(|f| f.tras_ms as f64 / MIN_MS).collect();
    (!t.is_empty()).then(|| t.iter().sum::<f64>() / t.len() as f64)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_construccion_en_suelo_de_otra_faccion_se_cuenta_y_en_el_propio_o_de_nadie_no() {
        assert_eq!(ajenas(&[1, 1, 1], &[Some(1), Some(2), None]), 1);
    }

    #[test]
    fn una_ciudad_pierde_sus_quince_con_una_sola_celda_ajena_dentro() {
        let ciudad = Punto::new(100_300, 100_900);
        let (borde, fuera) = (Punto::new(115_500, 100_500), Punto::new(116_500, 100_500));
        assert!(pierde_nucleo(ciudad, 15_000, |p| p != borde));
        assert!(!pierde_nucleo(ciudad, 15_000, |p| p != fuera));
    }
}

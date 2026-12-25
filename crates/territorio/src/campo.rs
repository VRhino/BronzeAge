use crate::friccion::{Friccion, AGUA, CELDA};
use crate::linde::lazos;
use base::{Mil, Punto};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub(crate) const FUERA: u32 = u32::MAX;
const LADO: usize = 64;

pub struct Campo {
    pub(crate) y0: usize,
    pub(crate) filas: Vec<(usize, Box<[u32]>)>,
}

pub(crate) fn celdas_de_radio(radio: Mil) -> usize {
    let r = u128::from(radio.unsigned_abs());
    usize::try_from(r * r * 3_141_592_653 / 1_000_000_000_000_000).unwrap_or(usize::MAX - 1)
}

pub(crate) fn celda_del_punto(f: &Friccion, p: Punto) -> (usize, usize) {
    let en = |v: Mil, n: usize| usize::try_from(v.div_euclid(CELDA).max(0)).expect("no negativo").min(n - 1);
    (en(p.x, f.ancho), en(p.y, f.alto))
}

pub(crate) struct Tabla {
    ancho: usize,
    teselas: Vec<Option<Box<[u32]>>>,
}

impl Tabla {
    pub(crate) fn nueva(ancho: usize, alto: usize) -> Tabla {
        Tabla { ancho, teselas: (0..ancho.div_ceil(LADO) * alto.div_ceil(LADO)).map(|_| None).collect() }
    }

    fn donde(&self, x: usize, y: usize) -> (usize, usize) {
        ((y / LADO) * self.ancho.div_ceil(LADO) + x / LADO, (y % LADO) * LADO + x % LADO)
    }

    pub(crate) fn de(&self, x: usize, y: usize) -> u32 {
        let (t, k) = self.donde(x, y);
        self.teselas[t].as_ref().map_or(FUERA, |v| v[k])
    }

    pub(crate) fn pon(&mut self, x: usize, y: usize, v: u32) {
        let (t, k) = self.donde(x, y);
        self.teselas[t].get_or_insert_with(|| vec![FUERA; LADO * LADO].into_boxed_slice())[k] = v;
    }
}

impl Campo {
    pub fn nuevo(f: &Friccion, sitio: Punto, radio: Mil) -> Campo {
        let cuantas = celdas_de_radio(radio).saturating_add(1);
        let (mut d, mut hecho) = (Tabla::nueva(f.ancho, f.alto), Tabla::nueva(f.ancho, f.alto));
        let (sx, sy) = celda_del_punto(f, sitio);
        let mut monton = BinaryHeap::from([Reverse((0u32, sy * f.ancho + sx))]);
        d.pon(sx, sy, 0);
        let mut asentadas: Vec<(usize, u32)> = Vec::with_capacity(cuantas.min(f.celdas.len()));
        while let Some(Reverse((coste, k))) = monton.pop() {
            let (x, y) = (k % f.ancho, k / f.ancho);
            if hecho.de(x, y) != FUERA {
                continue;
            }
            hecho.pon(x, y, 0);
            asentadas.push((k, coste));
            if asentadas.len() == cuantas {
                break;
            }
            let a = u32::from(f.celdas[k]);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (Some(px), Some(py)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else { continue };
                if px >= f.ancho || py >= f.alto {
                    continue;
                }
                let b = f.celdas[py * f.ancho + px];
                if b == AGUA {
                    continue;
                }
                let v = coste.saturating_add((a + u32::from(b)) * if dx != 0 && dy != 0 { 17 } else { 12 }).min(FUERA - 1);
                if v < d.de(px, py) {
                    d.pon(px, py, v);
                    monton.push(Reverse((v, py * f.ancho + px)));
                }
            }
        }
        asentadas.sort_unstable();
        let y0 = asentadas.first().map_or(0, |&(k, _)| k / f.ancho);
        let mut filas: Vec<(usize, Box<[u32]>)> = Vec::new();
        let mut i = 0;
        while i < asentadas.len() {
            let y = asentadas[i].0 / f.ancho;
            let j = i + asentadas[i..].partition_point(|&(k, _)| k / f.ancho == y);
            let x0 = asentadas[i].0 % f.ancho;
            let mut fila = vec![FUERA; asentadas[j - 1].0 % f.ancho - x0 + 1];
            for &(k, c) in &asentadas[i..j] {
                fila[k % f.ancho - x0] = c;
            }
            filas.resize_with(y - y0, || (0, Box::default()));
            filas.push((x0, fila.into_boxed_slice()));
            i = j;
        }
        Campo { y0, filas }
    }

    pub(crate) fn coste(&self, x: usize, y: usize) -> u32 {
        let fila = y.checked_sub(self.y0).and_then(|j| self.filas.get(j));
        fila.and_then(|(x0, v)| x.checked_sub(*x0).and_then(|i| v.get(i))).copied().unwrap_or(FUERA)
    }

    pub(crate) fn lazos_hasta(&self, radio: Mil) -> Vec<Vec<Punto>> {
        let alcance = self.alcance(radio);
        let celdas = self.filas.iter().enumerate().flat_map(move |(j, (x0, fila))| fila.iter().enumerate().filter(move |(_, &v)| v <= alcance).map(move |(i, _)| (x0 + i, self.y0 + j)));
        lazos(celdas, |x, y| self.coste(x, y) <= alcance)
    }

    pub(crate) fn alcance(&self, radio: Mil) -> u32 {
        let mut costes: Vec<u32> = self.filas.iter().flat_map(|(_, v)| v.iter().copied()).filter(|&c| c != FUERA).collect();
        let n = celdas_de_radio(radio).min(costes.len().saturating_sub(1));
        if costes.is_empty() {
            return 1;
        }
        (*costes.select_nth_unstable(n).1).max(1)
    }
}

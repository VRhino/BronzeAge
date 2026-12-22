use crate::{RADIO_VADO, TAMANO_CELDA};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Rejilla {
    columnas: usize,
    filas: usize,
    ancho: i64,
    alto: i64,
    transitable: Vec<u8>,
    coste: Vec<u16>,
    vados: BTreeMap<usize, Vec<(i64, i64)>>,
}

impl Rejilla {
    pub fn nueva(ancho: i64, alto: i64, transitable: Vec<u8>, coste: Vec<u16>, vados: impl IntoIterator<Item = (i64, i64)>) -> Self {
        let t = TAMANO_CELDA as i64;
        let (columnas, filas) = (((ancho + t - 1) / t) as usize, ((alto + t - 1) / t) as usize);
        let mut r = Self { columnas, filas, ancho, alto, transitable, coste, vados: BTreeMap::new() };
        for (x, y) in vados {
            if let Some(i) = r.celda(x, y) {
                r.vados.entry(i).or_default().push((x, y));
            }
        }
        r
    }

    pub fn columnas_y_filas(&self) -> (usize, usize) {
        (self.columnas, self.filas)
    }

    pub fn tamano(&self) -> (i64, i64) {
        (self.ancho, self.alto)
    }

    pub fn dentro(&self, x: i64, y: i64) -> bool {
        (0..self.ancho).contains(&x) && (0..self.alto).contains(&y)
    }

    pub fn celda(&self, x: i64, y: i64) -> Option<usize> {
        self.dentro(x, y).then(|| (y / TAMANO_CELDA as i64) as usize * self.columnas + (x / TAMANO_CELDA as i64) as usize)
    }

    pub fn transitable(&self, x: i64, y: i64) -> bool {
        self.celda(x, y).is_some_and(|i| self.transitable[i >> 3] >> (i & 7) & 1 == 1)
    }

    pub fn coste(&self, x: i64, y: i64) -> Option<u16> {
        if self.coste.is_empty() {
            return None;
        }
        self.celda(x, y).map(|i| self.coste[i])
    }

    pub fn costes(&self) -> &[u16] {
        &self.coste
    }

    pub fn vados_cerca(&self, x: i64, y: i64) -> impl Iterator<Item = (i64, i64)> + '_ {
        let t = TAMANO_CELDA as i64;
        let (c, f) = (x.div_euclid(t), y.div_euclid(t));
        let dentro = self.dentro(x, y);
        (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (c + dx, f + dy))).filter(move |&(c, f)| dentro && c >= 0 && f >= 0 && (c as usize) < self.columnas).flat_map(move |(c, f)| {
            self.vados.get(&(f as usize * self.columnas + c as usize)).into_iter().flatten().copied()
        })
    }

    pub fn en_vado(&self, x: i64, y: i64) -> bool {
        self.vados_cerca(x, y).any(|(vx, vy)| ((vx - x) as i128).pow(2) + ((vy - y) as i128).pow(2) <= (RADIO_VADO as i128).pow(2))
    }

    pub fn pisable(&self, x: i64, y: i64) -> bool {
        self.transitable(x, y) || self.en_vado(x, y)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_vado_junto_al_borde_se_pisa_igual_que_mirando_todos_los_vados() {
        let (ancho, alto) = (10_500, 9_000);
        let vados = [(10_499, 8_999), (0, 0), (8_000, 4_000), (3_999, 8_100)];
        let r = Rejilla::nueva(ancho, alto, vec![0; 2], Vec::new(), vados);
        for x in (-250..=ancho + 250).step_by(125) {
            for y in (-250..=alto + 250).step_by(125) {
                let a_mano = r.dentro(x, y) && vados.iter().any(|&(vx, vy)| (vx - x).pow(2) + (vy - y).pow(2) <= RADIO_VADO.pow(2));
                assert_eq!(r.pisable(x, y), a_mano, "({x}, {y})");
            }
        }
        assert!(r.pisable(10_499, 8_999) && !r.pisable(10_500, 8_999));
    }
}

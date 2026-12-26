use crate::ciudad::{celda_de, idx, CELDAS, MITAD};
use crate::geom::{Celda, Rect};

pub(crate) const VETO_CM: i32 = 400;
pub(crate) const LLANO_DE_ANCLA_CM: i32 = 150;
const PASO_DE_CUESTA_CM: i32 = 150;
const LEJOS: i64 = 100;
const DESVIO: i32 = 14;
const LADO_CM: i32 = 1365;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relieve {
    cota: Vec<i32>,
    bajo: Vec<i32>,
}

pub(crate) fn pena(milesimas: i32) -> i32 {
    let de_mas = (milesimas - 60).max(0);
    de_mas * de_mas / 400
}

pub(crate) fn tope_de_distancia2(piezas: usize) -> i64 {
    let r = 8 + LEJOS * (119 * piezas as i64).isqrt() / 1000;
    r * r
}

impl Relieve {
    pub fn nuevo(decimetros: &[i16]) -> Option<Self> {
        if decimetros.len() != CELDAS {
            return None;
        }
        let mut r = Self { cota: decimetros.iter().map(|&d| i32::from(d) * 10).collect(), bajo: Vec::new() };
        r.bajo = (0..CELDAS).map(|i| celda_de(i)).map(|c| r.desnivel(&Rect::new(c.col, c.row, 1, 1))).collect();
        Some(r)
    }

    pub fn decimetros(&self) -> impl Iterator<Item = i16> + '_ {
        self.cota.iter().map(|&c| i16::try_from(c / 10).expect("la cota entró en 16 bits"))
    }

    pub(crate) fn en(&self, c: Celda) -> i32 {
        let k = |v: i32| v.clamp(-MITAD, MITAD);
        self.cota[idx(Celda::new(k(c.col), k(c.row))).expect("la celda está en la ventana")]
    }

    fn vertice(&self, col: i32, row: i32) -> i32 {
        [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().map(|(a, b)| self.en(Celda::new(col + a, row + b))).sum::<i32>() / 4
    }

    pub(crate) fn desnivel(&self, r: &Rect) -> i32 {
        let vertices = (r.row..=r.fin_row()).flat_map(|row| (r.col..=r.fin_col()).map(move |col| (col, row)));
        let (bajo, alto) = vertices.map(|(col, row)| self.vertice(col, row)).fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        alto - bajo
    }

    pub(crate) fn cuesta(&self, a: usize, b: usize) -> i32 {
        (self.cota[a] - self.cota[b]).abs() * 1000 / LADO_CM
    }

    pub(crate) fn empinada(&self, i: usize) -> bool {
        self.bajo[i] > VETO_CM
    }

    pub(crate) fn grados_de_cuesta(&self, r: &Rect) -> i32 {
        self.desnivel(r) / PASO_DE_CUESTA_CM
    }

    pub(crate) fn por_la_ladera(&self, semilla: &[i32], celda: impl Fn(i32, i32) -> Celda) -> Vec<i32> {
        const LEJISIMOS: i64 = i64::MAX / 4;
        let cota = |k: usize, x: i32| (self.en(celda(k as i32, x)) + self.en(celda(k as i32, x + 1))) / 2;
        let columna = |x: i32| (x + DESVIO) as usize;
        let ancho = columna(DESVIO) + 1;
        let alturas: Vec<Vec<i32>> = (0..semilla.len()).map(|k| (-DESVIO..=DESVIO).map(|x| cota(k, x)).collect()).collect();
        let sube = |a: i32, b: i32| i64::from(10 + pena((a - b).abs() * 1000 / LADO_CM));
        let mut coste = vec![LEJISIMOS; ancho];
        coste[columna(semilla[0])] = 0;
        let mut desde = vec![vec![0usize; ancho]; semilla.len()];
        for k in 1..semilla.len() {
            let mut siguiente = vec![LEJISIMOS; ancho];
            let mut apunta = |x: usize, x0: usize, c: i64| {
                let total = c + 2 * i64::from((x as i32 - DESVIO - semilla[k]).abs());
                if total < siguiente[x] {
                    (siguiente[x], desde[k][x]) = (total, x0);
                }
            };
            for x0 in (0..ancho).filter(|&x| coste[x] < LEJISIMOS) {
                let recto = coste[x0] + sube(alturas[k][x0], alturas[k - 1][x0]);
                apunta(x0, x0, recto);
                for hacia in [1isize, -1] {
                    let (mut c, mut x) = (recto + 25, x0);
                    for _ in 0..if k < 4 { 0 } else { 8 } {
                        let Some(y) = x.checked_add_signed(hacia).filter(|&y| y < ancho) else { break };
                        c += sube(alturas[k][y], alturas[k][x]);
                        x = y;
                        apunta(x, x0, c);
                    }
                }
            }
            coste = siguiente;
        }
        let mut x = (0..ancho).min_by_key(|&x| coste[x]).expect("hay desvíos");
        let mut desvios = vec![0; semilla.len()];
        for k in (0..semilla.len()).rev() {
            desvios[k] = x as i32 - DESVIO;
            x = desde[k][x];
        }
        desvios
    }
}

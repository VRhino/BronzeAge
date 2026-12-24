use base::Mil;
use mundo::{Mundo, TAMANO_CELDA};
use std::collections::VecDeque;

pub(crate) const CELDA: Mil = 1000;
pub(crate) const AGUA: u16 = u16::MAX;
const SUELO: u16 = 100;
const TECHO: u16 = AGUA - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReglasTierra {
    pub exponente_coste: u32,
    pub bosque: Mil,
    pub rio: Mil,
    pub nucleo: Mil,
    pub sitio: Mil,
    pub bolsa_maxima: usize,
}

pub struct Friccion {
    pub(crate) ancho: usize,
    pub(crate) alto: usize,
    pub(crate) celdas: Vec<u16>,
}

fn celdas_en(lado: Mil, celda: Mil) -> usize {
    usize::try_from((lado + celda - 1) / celda).expect("el mundo cabe en memoria")
}

impl Friccion {
    pub fn llana(ancho: Mil, alto: Mil) -> Friccion {
        let (ancho, alto) = (celdas_en(ancho, CELDA), celdas_en(alto, CELDA));
        Friccion { ancho, alto, celdas: vec![SUELO; ancho * alto] }
    }

    pub fn de(mundo: &Mundo, r: &ReglasTierra) -> Friccion {
        let (w, h) = mundo.tamano();
        let paso = Mil::from(TAMANO_CELDA);
        let (cols, filas) = (celdas_en(w, paso), celdas_en(h, paso));
        let centro = |i: usize| Mil::try_from(i).expect("cabe") * paso + paso / 2;
        let mut coste = vec![0u16; cols * filas];
        let (mut bosque, mut agua) = (vec![0u8; cols * filas], vec![false; cols * filas]);
        for j in 0..filas {
            for i in 0..cols {
                let (x, y, k) = (centro(i).min(w - 1), centro(j).min(h - 1), j * cols + i);
                coste[k] = mundo.coste_en(x, y).unwrap_or(1000);
                bosque[k] = mundo.densidad_bosque_en(x, y).unwrap_or(0);
                agua[k] = mundo.terreno_en(x, y) == Some(contrato::v1::ClaseTerreno::TerrenoAgua);
            }
        }
        rellenar(&mut coste, cols);
        let mut f = Friccion { ancho: celdas_en(w, CELDA), alto: celdas_en(h, CELDA), celdas: Vec::new() };
        f.celdas.reserve_exact(f.ancho * f.alto);
        let octavos = |i: usize, n: usize| {
            let g = 2 * i64::try_from(i).expect("cabe") - 3;
            let w = u64::try_from(g.rem_euclid(8)).expect("resto positivo");
            let a = g.div_euclid(8);
            let en = |v: i64| usize::try_from(v.max(0)).expect("no negativo").min(n - 1);
            (en(a), en(a + 1), w)
        };
        let mut rios = vec![false; f.ancho * f.alto];
        for r in mundo.rios() {
            for par in r.puntos.windows(2) {
                trazar_rio(&mut rios, f.ancho, f.alto, (par[0].x, par[0].y), (par[1].x, par[1].y));
            }
        }
        for y in 0..f.alto {
            let (j0, j1, wy) = octavos(y, filas);
            for x in 0..f.ancho {
                let (i0, i1, wx) = octavos(x, cols);
                let esquinas = [(j0 * cols + i0, (8 - wx) * (8 - wy)), (j0 * cols + i1, wx * (8 - wy)), (j1 * cols + i0, (8 - wx) * wy), (j1 * cols + i1, wx * wy)];
                let suma = |v: &dyn Fn(usize) -> u64| esquinas.iter().map(|&(k, p)| v(k) * p).sum::<u64>();
                let celda = if suma(&|k| u64::from(agua[k])) > 32 {
                    AGUA
                } else {
                    let c = (suma(&|k| u64::from(coste[k])) + 32) / 64;
                    let b = (suma(&|k| u64::from(bosque[k])) + 32) / 64;
                    de_capas(c, b, rios[y * f.ancho + x], r)
                };
                f.celdas.push(celda);
            }
        }
        f
    }
}

pub(crate) fn de_capas(coste: u64, bosque: u64, rio: bool, r: &ReglasTierra) -> u16 {
    let mil = 1000u128.pow(r.exponente_coste);
    let extra = u128::from(r.bosque.unsigned_abs()) * u128::from(bosque) * (mil / 1000);
    let num = (u128::from(coste).pow(r.exponente_coste) * 255 + extra) * 100;
    let den = 255 * mil;
    let base = (num + den / 2) / den + if rio { u128::from(r.rio.unsigned_abs() / 10) } else { 0 };
    u16::try_from(base).unwrap_or(TECHO).clamp(SUELO, TECHO)
}

fn rellenar(coste: &mut [u16], cols: usize) {
    let mut cola: VecDeque<usize> = (0..coste.len()).filter(|&k| coste[k] > 0).collect();
    while let Some(k) = cola.pop_front() {
        let (x, n) = (k % cols, coste.len());
        for v in [(k >= cols).then(|| k - cols), (x > 0).then(|| k - 1), (x + 1 < cols).then_some(k + 1), (k + cols < n).then_some(k + cols)].into_iter().flatten() {
            if coste[v] == 0 {
                coste[v] = coste[k];
                cola.push_back(v);
            }
        }
    }
}

fn trazar_rio(rios: &mut [bool], ancho: usize, alto: usize, a: (Mil, Mil), b: (Mil, Mil)) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = (dx.abs().max(dy.abs()) + CELDA - 1) / CELDA;
    for i in 0..=n {
        let (x, y) = (a.0 + dx * i / n.max(1), a.1 + dy * i / n.max(1));
        for (ox, oy) in [(0, 0), (CELDA, 0), (0, CELDA)] {
            if let (Ok(cx), Ok(cy)) = (usize::try_from((x + ox).div_euclid(CELDA)), usize::try_from((y + oy).div_euclid(CELDA))) {
                if cx < ancho && cy < alto {
                    rios[cy * ancho + cx] = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const R: ReglasTierra = ReglasTierra { exponente_coste: 3, bosque: 1200, rio: 30_000, nucleo: 15_000, sitio: 4_000, bolsa_maxima: 160 };

    #[test]
    fn coste_al_cubo_mas_bosque_mas_rio_con_suelo_y_techo() {
        assert_eq!(de_capas(1000, 0, false, &R), 100);
        assert_eq!(de_capas(2000, 0, false, &R), 800);
        assert_eq!(de_capas(1000, 255, false, &R), 220);
        assert_eq!(de_capas(1000, 0, true, &R), 3100);
        assert_eq!(de_capas(500, 0, false, &R), 100);
        assert_eq!(de_capas(65_535, 0, false, &R), 65_534);
    }

    #[test]
    fn sin_mundo_es_llanura_de_coste_uno_sin_agua() {
        let f = Friccion::llana(10_500, 3_000);
        assert_eq!((f.ancho, f.alto), (11, 3));
        assert!(f.celdas.iter().all(|&c| c == 100));
    }

    #[test]
    fn un_rio_en_diagonal_no_deja_pasar_por_la_esquina() {
        let mut r = vec![false; 100];
        trazar_rio(&mut r, 10, 10, (0, 0), (9_999, 9_999));
        let mut visto = [false; 100];
        let mut pila = vec![90];
        while let Some(k) = pila.pop() {
            if visto[k] || r[k] {
                continue;
            }
            visto[k] = true;
            for (dx, dy) in [(-1i64, -1i64), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (x, y) = (k as i64 % 10 + dx, k as i64 / 10 + dy);
                if (0..10).contains(&x) && (0..10).contains(&y) {
                    pila.push((y * 10 + x) as usize);
                }
            }
        }
        assert!(!visto[9], "de un lado al otro sin pisar río");
    }
}

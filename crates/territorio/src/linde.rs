use crate::friccion::CELDA;
use base::{Mil, Punto};
use std::collections::BTreeMap;

const DIRECCIONES: [(isize, isize); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

pub(crate) fn lazos(celdas: impl Iterator<Item = (usize, usize)>, dentro: impl Fn(usize, usize) -> bool) -> Vec<Vec<Punto>> {
    let fuera = |x: Option<usize>, y: Option<usize>| !matches!((x, y), (Some(x), Some(y)) if dentro(x, y));
    let mut lados: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (x, y) in celdas {
        if fuera(Some(x), y.checked_sub(1)) {
            lados.entry((y, x)).or_default().push(0);
        }
        if fuera(Some(x + 1), Some(y)) {
            lados.entry((y, x + 1)).or_default().push(1);
        }
        if fuera(Some(x), Some(y + 1)) {
            lados.entry((y + 1, x + 1)).or_default().push(2);
        }
        if fuera(x.checked_sub(1), Some(y)) {
            lados.entry((y + 1, x)).or_default().push(3);
        }
    }
    let mut out = Vec::new();
    while let Some((&inicio, d)) = lados.iter().next() {
        let (mut v, mut dir) = (inicio, d[0]);
        let mut camino = Vec::new();
        loop {
            let salidas = lados.get_mut(&v).expect("el borde de un conjunto de celdas se cierra");
            let elegida = [(dir + 1) % 4, dir, (dir + 3) % 4].into_iter().find(|o| salidas.contains(o)).unwrap_or(dir);
            let Some(i) = salidas.iter().position(|&o| o == elegida) else { break };
            salidas.swap_remove(i);
            if salidas.is_empty() {
                lados.remove(&v);
            }
            dir = elegida;
            let (dx, dy) = DIRECCIONES[dir];
            let (y, x) = v;
            let mil = |n: usize| Mil::try_from(n).expect("cabe") * CELDA;
            let medio = |d: isize| Mil::try_from(d).expect("uno") * CELDA / 2;
            camino.push(Punto::new(mil(x) + medio(dx), mil(y) + medio(dy)));
            v = (y.wrapping_add_signed(dy), x.wrapping_add_signed(dx));
            if v == inicio && !lados.get(&v).is_some_and(|s| s.contains(&((dir + 1) % 4))) {
                break;
            }
        }
        out.push(sin_alineados(&camino));
    }
    out
}

fn sin_alineados(c: &[Punto]) -> Vec<Punto> {
    let n = c.len();
    (0..n)
        .filter(|&i| {
            let (a, b, d) = (c[(i + n - 1) % n], c[i], c[(i + 1) % n]);
            (b.x - a.x) * (d.y - b.y) != (b.y - a.y) * (d.x - b.x)
        })
        .map(|i| c[i])
        .collect()
}

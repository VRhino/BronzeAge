use super::*;

pub struct Rutas {
    pub(super) ids: Vec<u32>,
    pub(super) indice_de: BTreeMap<u32, u32>,
    pub(super) pos: Vec<Punto>,
    pub(super) inicio: Vec<u32>,
    pub(super) destino: Vec<u32>,
    pub(super) coste: Vec<u32>,
    pub(super) vado: Vec<bool>,
    pub(super) espaciado: i64,
    pub(super) arista_max: i64,
    pub(super) ratio_min: i64,
    pub(super) min: Punto,
    pub(super) lado: i64,
    pub(super) cols: i64,
    pub(super) filas: i64,
    pub(super) celda_inicio: Vec<u32>,
    pub(super) celda_nodos: Vec<u32>,
    pub(super) transitable: Option<Transitable>,
}

impl Rutas {
    pub fn desde_grafo(g: &GrafoNavegacion) -> Rutas {
        Self::construir(g, None)
    }

    pub fn desde_mundo(m: &Mundo) -> Rutas {
        Self::construir(m.navegacion(), Some(Transitable::de(m)))
    }

    #[cfg(test)]
    pub(super) fn con_terreno(g: &GrafoNavegacion, cols: i64, filas: i64, coste: impl Fn(i64, i64) -> u16) -> Rutas {
        Self::construir(g, Some(Transitable::de_celdas(cols, filas, coste, Vec::new())))
    }

    pub(super) fn construir(g: &GrafoNavegacion, transitable: Option<Transitable>) -> Rutas {
        let n = g.nodos.len();
        let ids: Vec<u32> = g.nodos.iter().map(|x| x.id).collect();
        let indice_de: BTreeMap<u32, u32> = ids.iter().enumerate().map(|(i, &id)| (id, i as u32)).collect();
        let pos: Vec<Punto> =
            g.nodos.iter().map(|x| x.posicion.map_or(Punto::default(), |p| Punto::new(p.x, p.y))).collect();

        let aristas: Vec<(u32, u32, u32, bool)> = g
            .aristas
            .iter()
            .filter_map(|e| Some((*indice_de.get(&e.a)?, *indice_de.get(&e.b)?, e.coste_milesimas, e.vado)))
            .collect();

        let espaciado = if g.espaciado_min > 0 {
            g.espaciado_min as i64
        } else {
            aristas.iter().map(|&(a, b, ..)| pos[a as usize].dist(pos[b as usize])).filter(|&l| l > 0).min().unwrap_or(1000)
        };

        let mut inicio = vec![0u32; n + 1];
        for &(a, b, ..) in &aristas {
            inicio[a as usize + 1] += 1;
            inicio[b as usize + 1] += 1;
        }
        for i in 0..n {
            inicio[i + 1] += inicio[i];
        }
        let total = inicio[n] as usize;
        let (mut destino, mut coste, mut vado) = (vec![0u32; total], vec![0u32; total], vec![false; total]);
        let mut cursor = inicio.clone();
        for &(a, b, c, v) in &aristas {
            for (de, a_) in [(a, b), (b, a)] {
                let k = cursor[de as usize] as usize;
                cursor[de as usize] += 1;
                (destino[k], coste[k], vado[k]) = (a_, c, v);
            }
        }

        let coste_min = transitable.as_ref().and_then(|t| t.rejilla.costes().iter().copied().filter(|&c| c > 0).min()).map_or(1000, |c| (c as i128).min(1000));
        let mut ratio_min = (coste_min << DESPLAZ) / espaciado as i128;
        for &(a, b, c, _) in &aristas {
            let l = pos[a as usize].dist(pos[b as usize]) as i128 + 1;
            ratio_min = ratio_min.min(((c as i128) << DESPLAZ) / l);
        }

        let arista_max = aristas.iter().map(|&(a, b, ..)| pos[a as usize].dist(pos[b as usize])).max().unwrap_or(0);

        let (mut min, mut max) = (Punto::new(i64::MAX, i64::MAX), Punto::new(i64::MIN, i64::MIN));
        for p in &pos {
            (min.x, min.y, max.x, max.y) = (min.x.min(p.x), min.y.min(p.y), max.x.max(p.x), max.y.max(p.y));
        }
        if n == 0 {
            (min, max) = (Punto::default(), Punto::default());
        }
        let lado = (2 * espaciado).max(1);
        let (cols, filas) = ((max.x - min.x) / lado + 1, (max.y - min.y) / lado + 1);
        let celda = |p: Punto| ((p.y - min.y) / lado * cols + (p.x - min.x) / lado) as usize;
        let enlazados: Vec<usize> = (0..n).filter(|&i| inicio[i] < inicio[i + 1]).collect();
        let mut celda_inicio = vec![0u32; (cols * filas) as usize + 1];
        for &i in &enlazados {
            celda_inicio[celda(pos[i]) + 1] += 1;
        }
        for i in 0..celda_inicio.len() - 1 {
            celda_inicio[i + 1] += celda_inicio[i];
        }
        let mut cursor = celda_inicio.clone();
        let mut celda_nodos = vec![0u32; enlazados.len()];
        for &i in &enlazados {
            let c = celda(pos[i]);
            celda_nodos[cursor[c] as usize] = i as u32;
            cursor[c] += 1;
        }

        Rutas {
            ids, indice_de, pos, inicio, destino, coste, vado, espaciado, arista_max, ratio_min: ratio_min as i64,
            min, lado, cols, filas, celda_inicio, celda_nodos, transitable,
        }
    }

    pub fn nodos(&self) -> usize {
        self.ids.len()
    }
    pub fn espaciado(&self) -> i64 {
        self.espaciado
    }

    pub fn nodos_cerca(&self, p: Punto, radio: i64) -> Vec<(u32, Punto)> {
        let mut cerca = Vec::new();
        self.para_nodos_a(p, radio, |i| cerca.push((i, self.pos[i as usize])));
        cerca.sort_unstable_by_key(|&(i, q)| (p.dist2(q), i));
        cerca
    }

    pub(super) fn enganches(&self, p: Punto, bloqueado: &dyn Fn(u32) -> bool) -> Vec<(u32, i64)> {
        let mut radio = 2 * self.espaciado;
        for _ in 0..5 {
            let mut cerca: Vec<(i128, u32)> = Vec::new();
            self.para_nodos_a(p, radio, |i| {
                if !bloqueado(i) {
                    cerca.push((p.dist2(self.pos[i as usize]), i));
                }
            });
            cerca.sort_unstable();
            let libres: Vec<(u32, i64)> = cerca
                .into_iter()
                .filter(|&(_, i)| self.transitable.as_ref().is_none_or(|t| t.libre(p, self.pos[i as usize])))
                .take(if self.transitable.is_some() { ENGANCHES } else { 1 })
                .map(|(_, i)| (i, self.coste_recto(p, self.pos[i as usize])))
                .collect();
            if !libres.is_empty() {
                return libres;
            }
            radio *= 2;
        }
        Vec::new()
    }

    pub(super) fn para_nodos_a(&self, p: Punto, radio: i64, mut f: impl FnMut(u32)) {
        if self.pos.is_empty() {
            return;
        }
        let (cx0, cx1) = (((p.x - radio - self.min.x).div_euclid(self.lado)).max(0), ((p.x + radio - self.min.x).div_euclid(self.lado)).min(self.cols - 1));
        let (cy0, cy1) = (((p.y - radio - self.min.y).div_euclid(self.lado)).max(0), ((p.y + radio - self.min.y).div_euclid(self.lado)).min(self.filas - 1));
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let c = (cy * self.cols + cx) as usize;
                for &i in &self.celda_nodos[self.celda_inicio[c] as usize..self.celda_inicio[c + 1] as usize] {
                    if p.dist2(self.pos[i as usize]) <= (radio as i128).pow(2) {
                        f(i);
                    }
                }
            }
        }
    }
}

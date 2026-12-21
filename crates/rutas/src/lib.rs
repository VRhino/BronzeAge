use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;

use base::{Instante, Mil, Plan, Punto, Vertice, MS_POR_MINUTO};
use contrato::v1::GrafoNavegacion;
use mundo::{Mundo, TAMANO_CELDA};
use rayon::prelude::*;

pub const ENGANCHES: usize = 4;
pub const MAX_SALTO: usize = 64;
const DESPLAZ: u32 = 20;
const SIN_PADRE: u32 = u32::MAX;
const UNO: i64 = 1_000_000;
pub const HOLGURA_ESTORBO: i64 = 100;

pub type ClaveArista = ((i64, i64), (i64, i64));

pub use base::clave_arista;

#[derive(Clone, Debug, Default)]
pub struct Atraccion {
    pub pesos: HashMap<ClaveArista, u32>,
    pub por_peso: i64,
    pub minimo: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Estorbos {
    pub discos: Vec<(Punto, Mil)>,
    pub factor: i64,
}

fn tramo_en_disco(a: Punto, b: Punto, c: Punto, r: Mil) -> bool {
    if c.x + r < a.x.min(b.x) || c.x - r > a.x.max(b.x) || c.y + r < a.y.min(b.y) || c.y - r > a.y.max(b.y) {
        return false;
    }
    let lim = (r - HOLGURA_ESTORBO).max(0) as i128;
    let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0 { 0 } else { ((c.x - a.x) as i128 * dx + (c.y - a.y) as i128 * dy).clamp(0, l2) };
    let (qx, qy) = if l2 == 0 { (a.x as i128, a.y as i128) } else { (a.x as i128 + dx * t / l2, a.y as i128 + dy * t / l2) };
    let (ex, ey) = (qx - c.x as i128, qy - c.y as i128);
    ex * ex + ey * ey < lim * lim
}

impl Atraccion {
    pub fn factor(&self, p: u32) -> i64 {
        if p > 0 {
            (UNO - self.por_peso * p as i64).max(self.minimo)
        } else {
            UNO
        }
    }
    fn descontar(&self, coste: i64, p: u32) -> i64 {
        (coste * self.factor(p) + UNO - 1) / UNO
    }
    fn factor_minimo(&self) -> i64 {
        self.pesos.values().map(|&p| self.factor(p)).min().unwrap_or(UNO).min(UNO)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Opciones {
    pub penalizacion_vado: i64,
    pub bloqueados: Vec<u32>,
    pub atraccion: Option<Arc<Atraccion>>,
    pub suavizar: bool,
    pub estorbos: Option<Arc<Estorbos>>,
}

impl Opciones {
    pub fn de_columna() -> Self {
        Self { suavizar: true, ..Self::default() }
    }
}

#[derive(Clone, Debug)]
pub struct Peticion {
    pub origen: Punto,
    pub destino: Punto,
    pub opciones: Opciones,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camino {
    pub puntos: Vec<Punto>,
    pub costes: Vec<i64>,
    pub nodos: Vec<u32>,
    pub espaciado: i64,
}

impl Camino {
    pub fn coste_total(&self) -> i64 {
        self.costes.iter().sum()
    }

    pub fn a_plan(&self, salida: Instante, velocidad: Mil, generacion: u32) -> Plan {
        a_plan_por_minuto(&self.puntos, &self.costes, self.espaciado, salida, velocidad.max(1).saturating_mul(60), generacion)
    }

    pub fn hasta_el_contorno(mut self, centro: Punto, radio: Mil) -> Camino {
        let dentro = |p: Punto| p.dist2(centro) <= (radio as i128) * (radio as i128);
        let Some(&origen) = self.puntos.first() else { return self };
        if dentro(origen) {
            return Camino { puntos: vec![origen], costes: vec![], nodos: vec![], espaciado: self.espaciado };
        }
        let en_tramo = |a: Punto, b: Punto, f: i64| Punto::new(a.x + ((b.x - a.x) as i128 * f as i128 / UNO as i128) as i64, a.y + ((b.y - a.y) as i128 * f as i128 / UNO as i128) as i64);
        let mas_cerca = |a: Punto, b: Punto| {
            let largo2 = b.dist2(a).max(1);
            let f = ((centro.x - a.x) as i128 * (b.x - a.x) as i128 + (centro.y - a.y) as i128 * (b.y - a.y) as i128) * UNO as i128 / largo2;
            Some(f.clamp(0, UNO as i128) as i64).filter(|&f| dentro(en_tramo(a, b, f)))
        };
        let Some((k, cerca)) = (0..self.puntos.len().saturating_sub(1)).find_map(|k| Some((k, mas_cerca(self.puntos[k], self.puntos[k + 1])?))) else { return self };
        let (a, b) = (self.puntos[k], self.puntos[k + 1]);
        let en = |f: i64| en_tramo(a, b, f);
        let (mut fuera, mut entra) = (0i64, cerca);
        while entra - fuera > 1 {
            let m = (fuera + entra) / 2;
            if dentro(en(m)) { entra = m } else { fuera = m }
        }
        let corte = en(entra);
        let coste = (self.costes.get(k).copied().unwrap_or(0) as i128 * entra as i128 / UNO as i128) as i64;
        self.puntos.truncate(k + 1);
        self.costes.truncate(k);
        if corte != a {
            self.puntos.push(corte);
            self.costes.push(coste);
        }
        self.nodos.truncate(k);
        self
    }
}

pub fn a_plan_por_minuto(puntos: &[Punto], costes: &[i64], espaciado: i64, salida: Instante, velocidad: Mil, generacion: u32) -> Plan {
    debug_assert!(costes.len() + 1 >= puntos.len(), "falta el coste de algún tramo");
    let v = velocidad.max(1) as i128;
    let por_milesima = (MS_POR_MINUTO / 1000) as i128;
    let mut acum: i128 = 0;
    let mut vertices = Vec::with_capacity(puntos.len());
    for (i, &p) in puntos.iter().enumerate() {
        if i > 0 {
            acum += costes.get(i - 1).copied().unwrap_or(0) as i128;
        }
        let ms = (acum * espaciado as i128 * por_milesima + v / 2) / v;
        vertices.push(Vertice { p, en: salida + ms as Instante });
    }
    Plan::nuevo(generacion, vertices)
}

pub struct Escritorio {
    g: Vec<i64>,
    padre: Vec<u32>,
    padre_arista: Vec<u32>,
    visto: Vec<u32>,
    bloqueado: Vec<u32>,
    cerca: Vec<u32>,
    disco: Vec<u32>,
    marca: u32,
    cola: BinaryHeap<Reverse<(i64, i64, u32, bool)>>,
}

impl Escritorio {
    pub fn nuevo(nodos: usize) -> Self {
        Self {
            g: vec![0; nodos],
            padre: vec![SIN_PADRE; nodos],
            padre_arista: vec![0; nodos],
            visto: vec![0; nodos],
            bloqueado: vec![0; nodos],
            cerca: vec![0; nodos],
            disco: vec![0; nodos],
            marca: 0,
            cola: BinaryHeap::new(),
        }
    }
}

pub struct Rutas {
    ids: Vec<u32>,
    indice_de: HashMap<u32, u32>,
    pos: Vec<Punto>,
    inicio: Vec<u32>,
    destino: Vec<u32>,
    coste: Vec<u32>,
    vado: Vec<bool>,
    espaciado: i64,
    arista_max: i64,
    ratio_min: i64,
    min: Punto,
    lado: i64,
    cols: i64,
    filas: i64,
    celda_inicio: Vec<u32>,
    celda_nodos: Vec<u32>,
    transitable: Option<Transitable>,
}

struct Transitable {
    cols: i64,
    ancho: i64,
    alto: i64,
    bits: Vec<u64>,
    vados: Vec<Punto>,
    coste: Vec<u16>,
}

impl Transitable {
    fn de(m: &Mundo) -> Self {
        let (c, f) = m.rejilla();
        let (ancho, alto) = m.tamano();
        let mut bits = vec![0u64; (c * f).div_ceil(64)];
        let t = TAMANO_CELDA as i64;
        let mut coste = if m.tiene_coste() { vec![0u16; c * f] } else { Vec::new() };
        for fila in 0..f {
            for col in 0..c {
                let (x, y, i) = ((col as i64 * t + t / 2).min(ancho - 1), (fila as i64 * t + t / 2).min(alto - 1), fila * c + col);
                if m.transitable_en(x, y) {
                    bits[i >> 6] |= 1 << (i & 63);
                }
                if !coste.is_empty() {
                    coste[i] = m.coste_en(x, y).unwrap_or(0);
                }
            }
        }
        let vados = m.rios().iter().flat_map(|r| &r.vados).map(|v| Punto::new(v.x, v.y)).collect();
        Self { cols: c as i64, ancho, alto, bits, vados, coste }
    }

    #[cfg(test)]
    fn de_celdas(cols: i64, filas: i64, coste: impl Fn(i64, i64) -> u16) -> Self {
        let n = (cols * filas) as usize;
        let (mut bits, mut c) = (vec![0u64; n.div_ceil(64)], vec![0u16; n]);
        for i in 0..n {
            c[i] = coste(i as i64 % cols, i as i64 / cols);
            if c[i] > 0 {
                bits[i >> 6] |= 1 << (i & 63);
            }
        }
        let t = TAMANO_CELDA as i64;
        Self { cols, ancho: cols * t, alto: filas * t, bits, vados: Vec::new(), coste: c }
    }

    fn tiene_coste(&self) -> bool {
        !self.coste.is_empty()
    }

    fn coste_en(&self, p: Punto) -> u16 {
        match self.celda(p) {
            Some(i) if !self.coste.is_empty() => self.coste[i],
            _ => 0,
        }
    }

    fn celda(&self, p: Punto) -> Option<usize> {
        let t = TAMANO_CELDA as i64;
        ((0..self.ancho).contains(&p.x) && (0..self.alto).contains(&p.y)).then(|| (p.y / t * self.cols + p.x / t) as usize)
    }

    fn coste_recto(&self, a: Punto, b: Punto, espaciado: i64) -> Option<i64> {
        let largo = a.dist(b);
        let n = largo / (TAMANO_CELDA as i64 / 2) + 1;
        let mut suma: i64 = 0;
        for k in 0..n {
            let q = Punto::new(a.x + (b.x - a.x) * (2 * k + 1) / (2 * n), a.y + (b.y - a.y) * (2 * k + 1) / (2 * n));
            match self.coste_en(q) {
                0 => return None,
                c => suma += c as i64,
            }
        }
        let den = n as i128 * espaciado as i128;
        Some(((suma as i128 * largo as i128 + den / 2) / den) as i64)
    }
    fn en(&self, p: Punto) -> bool {
        let Some(i) = self.celda(p) else { return false };
        self.bits[i >> 6] >> (i & 63) & 1 == 1 || self.vados.iter().any(|&v| v.dist2(p) <= (mundo::RADIO_VADO as i128).pow(2))
    }
    fn libre(&self, a: Punto, b: Punto) -> bool {
        let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
        let en_t = |(num, den): (i128, i128)| Punto::new(a.x + (dx * num / den) as i64, a.y + (dy * num / den) as i64);
        let tramo = |p: (i128, i128), q: (i128, i128)| {
            let medio = en_t((p.0 * q.1 + q.0 * p.1, 2 * p.1 * q.1));
            match self.celda(medio) {
                None => false,
                Some(i) if self.bits[i >> 6] >> (i & 63) & 1 == 1 => true,
                Some(_) => {
                    let r2 = (mundo::RADIO_VADO as i128).pow(2);
                    let (p, q) = (en_t(p), en_t(q));
                    self.vados.iter().any(|&v| v.dist2(p) <= r2 && v.dist2(q) <= r2 && v.dist2(medio) <= r2)
                }
            }
        };
        let (mut xs, mut ys) = (cruces(a.x, b.x).peekable(), cruces(a.y, b.y).peekable());
        let mut previo = (0, 1);
        loop {
            let siguiente = match (xs.peek().copied(), ys.peek().copied()) {
                (None, None) => return tramo(previo, (1, 1)),
                (Some(p), None) => {
                    xs.next();
                    p
                }
                (None, Some(q)) => {
                    ys.next();
                    q
                }
                (Some(p), Some(q)) => {
                    let orden = (p.0 * q.1).cmp(&(q.0 * p.1));
                    if orden.is_le() {
                        xs.next();
                    }
                    if orden.is_ge() {
                        ys.next();
                    }
                    if orden.is_le() { p } else { q }
                }
            };
            if !tramo(previo, siguiente) {
                return false;
            }
            previo = siguiente;
        }
    }
}

fn cruces(desde: i64, hasta: i64) -> impl Iterator<Item = (i128, i128)> {
    let t = TAMANO_CELDA as i64;
    let (lo, hi) = (desde.min(hasta).div_euclid(t) + 1, (desde.max(hasta) - 1).div_euclid(t));
    let den = (hasta - desde).unsigned_abs() as i128;
    (lo..=hi).map(move |k| if hasta > desde { k } else { hi + lo - k }).map(move |k| ((k * t - desde).unsigned_abs() as i128, den))
}

impl Rutas {
    pub fn desde_grafo(g: &GrafoNavegacion) -> Rutas {
        Self::construir(g, None)
    }

    pub fn desde_mundo(m: &Mundo) -> Rutas {
        Self::construir(m.navegacion(), Some(Transitable::de(m)))
    }

    #[cfg(test)]
    fn con_terreno(g: &GrafoNavegacion, cols: i64, filas: i64, coste: impl Fn(i64, i64) -> u16) -> Rutas {
        Self::construir(g, Some(Transitable::de_celdas(cols, filas, coste)))
    }

    fn construir(g: &GrafoNavegacion, transitable: Option<Transitable>) -> Rutas {
        let n = g.nodos.len();
        let ids: Vec<u32> = g.nodos.iter().map(|x| x.id).collect();
        let indice_de: HashMap<u32, u32> = ids.iter().enumerate().map(|(i, &id)| (id, i as u32)).collect();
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

        let coste_min = transitable.as_ref().and_then(|t| t.coste.iter().copied().filter(|&c| c > 0).min()).map_or(1000, |c| (c as i128).min(1000));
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

    pub fn ruta(&self, origen: Punto, destino: Punto, opciones: &Opciones) -> Option<Camino> {
        self.ruta_con(&mut Escritorio::nuevo(self.nodos()), origen, destino, opciones)
    }

    pub fn rutas_en_paralelo(&self, peticiones: &[Peticion]) -> Vec<Option<Camino>> {
        peticiones
            .par_iter()
            .map_init(|| Escritorio::nuevo(self.nodos()), |e, p| self.ruta_con(e, p.origen, p.destino, &p.opciones))
            .collect()
    }

    fn enganches(&self, p: Punto, bloqueado: &dyn Fn(u32) -> bool) -> Vec<(u32, i64)> {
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

    fn para_nodos_a(&self, p: Punto, radio: i64, mut f: impl FnMut(u32)) {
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

    fn coste_recto(&self, a: Punto, b: Punto) -> i64 {
        self.transitable.as_ref().and_then(|t| t.coste_recto(a, b, self.espaciado)).unwrap_or_else(|| (a.dist(b) * 1000 + self.espaciado / 2) / self.espaciado)
    }

    fn h(&self, desde: Punto, destino: Punto, factor: i64) -> i64 {
        ((desde.dist(destino) as i128 * self.ratio_min as i128 * factor as i128 / UNO as i128) >> DESPLAZ) as i64
    }

    pub fn ruta_con(&self, e: &mut Escritorio, origen: Punto, destino: Punto, opciones: &Opciones) -> Option<Camino> {
        let estorban = opciones.estorbos.as_deref().is_some_and(|x| x.factor > 1);
        self.buscar(e, origen, destino, opciones, estorban).or_else(|| if estorban { self.buscar(e, origen, destino, opciones, false) } else { None })
    }

    fn buscar(&self, e: &mut Escritorio, origen: Punto, destino: Punto, opciones: &Opciones, cerrado: bool) -> Option<Camino> {
        if let Some(t) = &self.transitable {
            if !t.en(origen) || !t.en(destino) {
                return None;
            }
        }
        let recta = |costes: Vec<i64>, puntos: Vec<Punto>| Camino { puntos, costes, nodos: Vec::new(), espaciado: self.espaciado };
        if origen == destino {
            return Some(recta(Vec::new(), vec![origen]));
        }
        let factor = opciones.estorbos.as_deref().map_or(1, |x| x.factor);
        let fuera = |p: Punto, c: Punto, r: Mil| p.dist2(c) >= ((r - HOLGURA_ESTORBO).max(0) as i128).pow(2);
        let discos: Vec<(Punto, Mil)> = match opciones.estorbos.as_deref() {
            Some(x) if factor > 1 => x.discos.iter().copied().filter(|&(c, r)| fuera(origen, c, r) && fuera(destino, c, r)).collect(),
            _ => Vec::new(),
        };
        let cruza = |a: Punto, b: Punto| discos.iter().any(|&(c, r)| tramo_en_disco(a, b, c, r));
        let caro = |a: Punto, b: Punto, coste: i64| if !discos.is_empty() && cruza(a, b) { if cerrado { i64::MAX / 4 } else { coste * factor } } else { coste };
        let directo = origen.dist(destino) <= self.espaciado && self.transitable.as_ref().is_none_or(|t| t.libre(origen, destino)) && !cruza(origen, destino);
        if directo {
            return Some(recta(vec![self.coste_recto(origen, destino)], vec![origen, destino]));
        }

        e.marca = e.marca.wrapping_add(1);
        if e.marca == 0 {
            e.visto.fill(0);
            e.bloqueado.fill(0);
            e.cerca.fill(0);
            e.marca = 1;
        }
        let marca = e.marca;
        for id in &opciones.bloqueados {
            if let Some(&i) = self.indice_de.get(id) {
                e.bloqueado[i as usize] = marca;
            }
        }
        for (k, &(c, r)) in discos.iter().enumerate() {
            self.para_nodos_a(c, r + self.arista_max, |i| (e.cerca[i as usize], e.disco[i as usize]) = (marca, k as u32));
        }
        let cruza_arista = |e: &Escritorio, u: usize, v: usize| {
            [u, v].iter().filter(|&&n| e.cerca[n] == marca).any(|&n| {
                let (c, r) = discos[e.disco[n] as usize];
                tramo_en_disco(self.pos[u], self.pos[v], c, r)
            })
        };
        let esta_bloqueado = |i: u32| e.bloqueado[i as usize] == marca;
        let atraccion = opciones.atraccion.as_deref().filter(|a| !a.pesos.is_empty());
        let fh = atraccion.map_or(UNO, Atraccion::factor_minimo);
        let sin_cruzar = |a: Punto, b: Punto| !cerrado || !cruza(a, b);
        let mut salidas = self.enganches(origen, &esta_bloqueado);
        salidas.retain(|&(s, _)| sin_cruzar(origen, self.pos[s as usize]));
        let mut llegadas = self.enganches(destino, &esta_bloqueado);
        llegadas.retain(|&(s, _)| sin_cruzar(self.pos[s as usize], destino));
        if salidas.is_empty() || llegadas.is_empty() {
            return None;
        }

        e.cola.clear();
        for &(s, c) in &salidas {
            let c = caro(origen, self.pos[s as usize], c);
            let (s_, h) = (s as usize, self.h(self.pos[s as usize], destino, fh));
            if e.visto[s_] != marca || c < e.g[s_] {
                (e.visto[s_], e.g[s_], e.padre[s_]) = (marca, c, SIN_PADRE);
                e.cola.push(Reverse((c + h, h, s, false)));
            }
        }

        let mut final_desde: Option<u32> = None;
        while let Some(Reverse((f, hu, u, meta))) = e.cola.pop() {
            if meta {
                final_desde = Some(u);
                break;
            }
            let gu = e.g[u as usize];
            if f > gu + hu {
                continue;
            }
            if let Some(&(_, c)) = llegadas.iter().find(|&&(n, _)| n == u) {
                e.cola.push(Reverse((gu + caro(self.pos[u as usize], destino, c), 0, u, true)));
            }
            for k in self.inicio[u as usize] as usize..self.inicio[u as usize + 1] as usize {
                let v = self.destino[k];
                if esta_bloqueado(v) || (cerrado && cruza_arista(e, u as usize, v as usize)) {
                    continue;
                }
                let mut coste = self.coste[k] as i64;
                if let Some(a) = atraccion {
                    if let Some(&peso) = a.pesos.get(&clave_arista(self.pos[u as usize], self.pos[v as usize])) {
                        coste = a.descontar(coste, peso);
                    }
                }
                let mut paso = coste + if self.vado[k] { opciones.penalizacion_vado } else { 0 };
                if !discos.is_empty() && cruza_arista(e, u as usize, v as usize) {
                    paso += coste * (factor - 1);
                }
                let g2 = gu + paso;
                let vi = v as usize;
                if e.visto[vi] != marca || g2 < e.g[vi] {
                    (e.visto[vi], e.g[vi], e.padre[vi], e.padre_arista[vi]) = (marca, g2, u, k as u32);
                    let h = self.h(self.pos[vi], destino, fh);
                    e.cola.push(Reverse((g2 + h, h, v, false)));
                }
            }
        }
        let ultimo = final_desde?;

        let mut rev: Vec<(u32, i64, bool)> = Vec::new();
        let mut n = ultimo;
        loop {
            let p = e.padre[n as usize];
            if p == SIN_PADRE {
                rev.push((n, 0, false));
                break;
            }
            let k = e.padre_arista[n as usize] as usize;
            rev.push((n, self.coste[k] as i64, self.vado[k]));
            n = p;
        }
        rev.reverse();
        let primero = rev[0].0;
        let c_ini = salidas.iter().find(|&&(s, _)| s == primero).expect("el origen del camino es un enganche").1;
        let c_fin = llegadas.iter().find(|&&(s, _)| s == ultimo).expect("el final del camino es un enganche").1;

        let mut puntos = vec![origen];
        let mut costes: Vec<i64> = Vec::new();
        let mut vados: Vec<bool> = Vec::new();
        let mut pendiente = 0i64;
        let mut nodos = Vec::with_capacity(rev.len());
        let mut empujar = |p: Punto, c: i64, v: bool, puntos: &mut Vec<Punto>, vados: &mut Vec<bool>| {
            if puntos.last() == Some(&p) {
                pendiente += c;
            } else {
                puntos.push(p);
                costes.push(c + std::mem::take(&mut pendiente));
                vados.push(v);
            }
        };
        for (i, &(nodo, c, v)) in rev.iter().enumerate() {
            nodos.push(self.ids[nodo as usize]);
            empujar(self.pos[nodo as usize], if i == 0 { c_ini } else { c }, v, &mut puntos, &mut vados);
        }
        empujar(destino, c_fin, false, &mut puntos, &mut vados);
        if pendiente != 0 {
            *costes.last_mut().expect("hay al menos un tramo") += pendiente;
        }
        let mut camino = Camino { puntos, costes, nodos, espaciado: self.espaciado };
        if opciones.suavizar {
            if let Some(t) = self.transitable.as_ref().filter(|t| t.tiene_coste()) {
                self.estirar(t, &mut camino, &vados, &caro);
            }
        }
        Some(camino)
    }

    fn estirar(&self, t: &Transitable, camino: &mut Camino, vados: &[bool], caro: &dyn Fn(Punto, Punto, i64) -> i64) {
        let p = &camino.puntos;
        let n = p.len();
        if n < 3 {
            return;
        }
        let tramo: Vec<i64> = (0..n - 1).map(|k| t.coste_recto(p[k], p[k + 1], self.espaciado).map_or(i64::MAX / 4, |c| caro(p[k], p[k + 1], c))).collect();
        let (mut puntos, mut costes) = (vec![p[0]], Vec::with_capacity(n - 1));
        let mut i = 0;
        while i + 1 < n {
            let tope = (i + MAX_SALTO).min(n - 1).min(vados[i..].iter().position(|&v| v).map_or(usize::MAX, |k| i + k));
            let mut salto = (i + 1, camino.costes[i]);
            for j in (i + 2..=tope).rev() {
                if !t.libre(p[i], p[j]) {
                    continue;
                }
                let sustituye = tramo[i..j].iter().fold(0i64, |s, &c| s.saturating_add(c));
                if let Some(c) = t.coste_recto(p[i], p[j], self.espaciado).filter(|&c| caro(p[i], p[j], c) <= sustituye) {
                    salto = (j, c);
                    break;
                }
            }
            puntos.push(p[salto.0]);
            costes.push(salto.1);
            i = salto.0;
        }
        if puntos.len() == n {
            return;
        }
        camino.nodos.retain(|id| self.indice_de.get(id).is_some_and(|&k| puntos.contains(&self.pos[k as usize])));
        (camino.puntos, camino.costes) = (puntos, costes);
    }
}

#[cfg(test)]
mod pruebas;

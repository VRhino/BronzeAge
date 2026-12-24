use crate::campo::{celda_del_punto, Campo, Tabla, FUERA};
use crate::friccion::{Friccion, ReglasTierra, AGUA, CELDA};
use crate::linde::lazos;
use base::{Mil, Punto};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

const NADIE: u16 = 0x7FFF;
const BOLSA: u16 = 0x8000;
const FIJA: u16 = 0x8000;
const LADO: usize = 64;
const VECINAS: [(isize, isize); 4] = [(0, -1), (-1, 0), (1, 0), (0, 1)];

type Contorno = Arc<Vec<Vec<Punto>>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pieza {
    pub pos: Punto,
    pub radio: Mil,
    pub techo: Mil,
    pub funciona: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plaza {
    pub faccion: u32,
    pub ciudad: Pieza,
    pub obras: Vec<Pieza>,
}

#[derive(Clone, Copy)]
struct Caja {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Caja {
    fn union(self, o: Caja) -> Caja {
        Caja { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    fn area(self) -> usize {
        (self.x1 - self.x0) * (self.y1 - self.y0)
    }

    fn toca(self, o: Caja) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
}

#[derive(Clone)]
struct Puesta {
    pieza: Pieza,
    celda: (usize, usize),
    campo: Option<Arc<Campo>>,
    alcance: u32,
    caja: Caja,
}

#[derive(Clone)]
struct Ficha {
    id: u64,
    plaza: Plaza,
    orden: (Mil, Mil),
    piezas: Vec<Puesta>,
    contorno: Arc<Vec<Vec<Punto>>>,
    bases: Vec<(Mil, Arc<Vec<Vec<Punto>>>)>,
}

#[derive(Clone)]
struct Tesela {
    crudo: Box<[u16]>,
    fin: Box<[u16]>,
    ranuras: Vec<u16>,
}

#[derive(Clone, Copy)]
struct Mejor {
    coste: u32,
    alcance: u32,
    orden: u32,
    ranura: u16,
}

impl Mejor {
    const NINGUNO: Mejor = Mejor { coste: 0, alcance: 0, orden: 0, ranura: NADIE };

    fn disputa(&mut self, o: Mejor) {
        if self.alcance == 0 || (u64::from(o.coste) * u64::from(self.alcance), o.orden) < (u64::from(self.coste) * u64::from(o.alcance), self.orden) {
            *self = o;
        }
    }
}

#[derive(Clone)]
pub struct Tierra {
    friccion: Arc<Friccion>,
    reglas: ReglasTierra,
    fichas: Vec<Option<Arc<Ficha>>>,
    ranuras: BTreeMap<u64, u16>,
    teselas: Vec<Option<Arc<Tesela>>>,
    facciones: BTreeMap<u32, Arc<OnceLock<Contorno>>>,
}

fn idx_de_ranura(n: u16) -> usize {
    usize::from(n)
}

fn celdas_de_lado(r: Mil) -> usize {
    usize::try_from(r / CELDA).expect("un radio no es negativo")
}

impl Tierra {
    pub fn nueva(friccion: Arc<Friccion>, reglas: ReglasTierra) -> Tierra {
        let n = friccion.ancho.div_ceil(LADO) * friccion.alto.div_ceil(LADO);
        Tierra { friccion, reglas, fichas: Vec::new(), ranuras: BTreeMap::new(), teselas: vec![None; n], facciones: BTreeMap::new() }
    }

    fn indice(&self, x: usize, y: usize) -> (usize, usize) {
        ((y / LADO) * self.friccion.ancho.div_ceil(LADO) + x / LADO, (y % LADO) * LADO + x % LADO)
    }

    fn crudo(&self, x: usize, y: usize) -> u16 {
        let (t, k) = self.indice(x, y);
        self.teselas[t].as_ref().map_or(NADIE, |v| v.crudo[k])
    }

    fn ranura_cruda(&self, x: usize, y: usize) -> u16 {
        self.crudo(x, y) & !FIJA
    }

    fn fin(&self, x: usize, y: usize) -> u16 {
        let (t, k) = self.indice(x, y);
        self.teselas[t].as_ref().map_or(NADIE, |v| v.fin[k])
    }

    fn firme(&self, x: usize, y: usize) -> u16 {
        let v = self.fin(x, y);
        if v & BOLSA != 0 { NADIE } else { v }
    }

    fn tesela(&mut self, t: usize) -> &mut Tesela {
        Arc::make_mut(self.teselas[t].get_or_insert_with(|| Arc::new(Tesela { crudo: vec![NADIE; LADO * LADO].into(), fin: vec![NADIE; LADO * LADO].into(), ranuras: Vec::new() })))
    }

    fn pon_crudo(&mut self, x: usize, y: usize, v: u16) {
        if self.crudo(x, y) != v {
            let (t, k) = self.indice(x, y);
            self.tesela(t).crudo[k] = v;
        }
    }

    fn pon_fin(&mut self, x: usize, y: usize, v: u16) {
        if self.fin(x, y) != v {
            let (t, k) = self.indice(x, y);
            self.tesela(t).fin[k] = v;
        }
    }

    fn ficha(&self, ranura: u16) -> Option<&Ficha> {
        self.fichas.get(idx_de_ranura(ranura)).and_then(|f| f.as_deref())
    }

    fn faccion_de_ranura(&self, ranura: u16) -> Option<u32> {
        self.ficha(ranura).map(|f| f.plaza.faccion)
    }

    fn agua(&self, x: usize, y: usize) -> bool {
        self.friccion.celdas[y * self.friccion.ancho + x] == AGUA
    }

    fn vecina(&self, x: usize, y: usize, (dx, dy): (isize, isize)) -> Option<(usize, usize)> {
        let (px, py) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
        (px < self.friccion.ancho && py < self.friccion.alto).then_some((px, py))
    }

    fn puesta(&self, pieza: Pieza, ciudad: bool, antes: Option<&Ficha>) -> Puesta {
        if let Some(p) = antes.and_then(|a| a.piezas.iter().enumerate().find(|(i, p)| (*i == 0) == ciudad && p.pieza == pieza)).map(|(_, p)| p) {
            return p.clone();
        }
        let f = &self.friccion;
        let celda = celda_del_punto(f, pieza.pos);
        let vieja = antes.and_then(|a| a.piezas.iter().find(|p| p.pieza.pos == pieza.pos && p.pieza.techo == pieza.techo && p.campo.is_some()));
        let campo = vieja.and_then(|p| p.campo.clone()).or_else(|| pieza.funciona.then(|| Arc::new(Campo::nuevo(f, pieza.pos, pieza.techo))));
        let lado = celdas_de_lado(if ciudad { self.reglas.nucleo } else { self.reglas.sitio });
        let mut caja = Caja { x0: celda.0.saturating_sub(lado), y0: celda.1.saturating_sub(lado), x1: (celda.0 + lado + 1).min(f.ancho), y1: (celda.1 + lado + 1).min(f.alto) };
        let mut alcance = 0;
        if let (true, Some(c)) = (pieza.funciona, &campo) {
            alcance = c.alcance(pieza.radio);
            for (j, (x0, fila)) in c.filas.iter().enumerate() {
                let Some(a) = fila.iter().position(|&v| v <= alcance) else { continue };
                let b = fila.iter().rposition(|&v| v <= alcance).unwrap_or(a);
                caja = caja.union(Caja { x0: x0 + a, y0: c.y0 + j, x1: x0 + b + 1, y1: c.y0 + j + 1 });
            }
        }
        Puesta { pieza, celda, campo, alcance, caja }
    }

    fn montar(&self, id: u64, plaza: Plaza, antes: Option<&Ficha>) -> Ficha {
        let mut piezas = vec![self.puesta(plaza.ciudad, true, antes)];
        piezas.extend(plaza.obras.iter().map(|&o| self.puesta(o, false, antes)));
        let orden = (plaza.ciudad.pos.y, plaza.ciudad.pos.x);
        let misma = antes.filter(|a| (a.plaza.ciudad.pos, a.plaza.ciudad.techo) == (plaza.ciudad.pos, plaza.ciudad.techo));
        let bases = misma.map(|a| a.bases.clone()).unwrap_or_default();
        Ficha { id, plaza, orden, piezas, contorno: antes.map_or_else(Arc::default, |a| a.contorno.clone()), bases }
    }

    pub fn actualizar(&mut self, cambios: &[(u64, Option<Plaza>)]) -> BTreeSet<u64> {
        if cambios.iter().all(|(id, plaza)| self.ficha_de(*id).map(|f| &f.plaza) == plaza.as_ref()) {
            return BTreeSet::new();
        }
        let (antes_teselas, antes_fichas) = (self.teselas.clone(), self.fichas.clone());
        let mut cajas: Vec<Caja> = Vec::new();
        let mut semillas: Vec<(usize, usize)> = Vec::new();
        let mut tocadas = BTreeSet::new();
        for (id, plaza) in cambios {
            let ranura = self.ranuras.get(id).copied();
            let vieja = ranura.and_then(|r| self.fichas[idx_de_ranura(r)].clone());
            if vieja.as_ref().map(|f| &f.plaza) == plaza.as_ref() {
                continue;
            }
            let nueva = plaza.clone().map(|p| self.montar(*id, p, vieja.as_deref()));
            let igual = matches!((&vieja, &nueva), (Some(a), Some(b)) if a.plaza.faccion == b.plaza.faccion && a.orden == b.orden);
            for (de, otra) in [(vieja.as_deref(), nueva.as_ref()), (nueva.as_ref(), vieja.as_deref())] {
                for (i, p) in de.iter().flat_map(|f| f.piezas.iter().enumerate()) {
                    let sigue = igual && otra.is_some_and(|o| o.piezas.iter().enumerate().any(|(j, q)| (i == 0) == (j == 0) && p.pieza == q.pieza));
                    if !sigue {
                        cajas.push(p.caja);
                        semillas.push(p.celda);
                    }
                }
            }
            if !igual {
                tocadas.insert(*id);
            }
            match (ranura, nueva) {
                (Some(r), Some(f)) => self.fichas[idx_de_ranura(r)] = Some(Arc::new(f)),
                (None, Some(f)) => {
                    let libre = (0..self.fichas.len()).find(|&i| self.fichas[i].is_none() && antes_fichas.get(i).is_none_or(|a| a.is_none()));
                    let i = libre.unwrap_or(self.fichas.len());
                    let r = u16::try_from(i).ok().filter(|&r| r < NADIE).expect("menos de 32767 plazas");
                    self.fichas.resize(self.fichas.len().max(i + 1), None);
                    self.fichas[i] = Some(Arc::new(f));
                    self.ranuras.insert(*id, r);
                }
                (Some(r), None) => {
                    self.fichas[idx_de_ranura(r)] = None;
                    self.ranuras.remove(id);
                }
                (None, None) => {}
            }
        }
        if cajas.is_empty() {
            return tocadas;
        }
        let cambiadas = self.rehacer_crudo(juntar(cajas), &antes_fichas);
        let mut firmes = self.soltar(&cambiadas, &semillas);
        firmes.extend(cambiadas);
        self.tapar_bolsas(&firmes);
        self.cerrar(&antes_teselas, &antes_fichas, tocadas)
    }

    fn rehacer_crudo(&mut self, cajas: Vec<Caja>, antes: &[Option<Arc<Ficha>>]) -> Vec<(usize, usize)> {
        let mut cambiadas = Vec::new();
        for c in cajas {
            let nuevo = self.reparto(c);
            let mut k = 0;
            for y in c.y0..c.y1 {
                for x in c.x0..c.x1 {
                    let (v, w) = (self.crudo(x, y), nuevo[k]);
                    k += 1;
                    let de_antes = antes.get(idx_de_ranura(v & !FIJA)).and_then(|f| f.as_ref()).map(|f| f.plaza.faccion);
                    if v != w || de_antes != self.faccion_de_ranura(w & !FIJA) {
                        self.pon_crudo(x, y, w);
                        cambiadas.push((x, y));
                    }
                }
            }
        }
        cambiadas
    }

    fn reparto(&self, c: Caja) -> Vec<u16> {
        let ancho = c.x1 - c.x0;
        let mut orden: Vec<(u32, (Mil, Mil), usize)> = self.fichas.iter().enumerate().filter_map(|(i, f)| f.as_ref().map(|f| (f.plaza.faccion, f.orden, i))).collect();
        orden.sort_unstable();
        let mut rango = vec![0u32; self.fichas.len()];
        let mut posicion = vec![0u32; self.fichas.len()];
        for (n, &(_, _, i)) in (0u32..).zip(&orden) {
            rango[i] = n;
        }
        orden.sort_unstable_by_key(|e| (e.1, e.2));
        for (n, &(_, _, i)) in (0u32..).zip(&orden) {
            posicion[i] = n;
        }
        let piezas: Vec<(u16, &Ficha, usize, &Puesta)> = self
            .fichas
            .iter()
            .enumerate()
            .filter_map(|(i, f)| Some((u16::try_from(i).ok()?, f.as_deref()?)))
            .flat_map(|(r, f)| f.piezas.iter().enumerate().map(move |(i, p)| (r, f, i, p)))
            .filter(|(_, _, _, p)| p.caja.toca(c))
            .collect();
        let alcanza = |p: &Puesta, ve: &mut dyn FnMut(usize, u32)| {
            let Some(campo) = p.campo.as_ref().filter(|_| p.pieza.funciona) else { return };
            for y in c.y0.max(campo.y0)..c.y1.min(campo.y0 + campo.filas.len()) {
                let (x0, fila) = &campo.filas[y - campo.y0];
                for x in c.x0.max(*x0)..c.x1.min(x0 + fila.len()) {
                    let v = fila[x - x0];
                    if v <= p.alcance {
                        ve((y - c.y0) * ancho + x - c.x0, v);
                    }
                }
            }
        };
        let mut gana = vec![Mejor::NINGUNO; c.area()];
        for &(ranura, _, _, p) in &piezas {
            alcanza(p, &mut |k, coste| gana[k].disputa(Mejor { coste, alcance: p.alcance, orden: rango[idx_de_ranura(ranura)], ranura }));
        }
        let mut ciudad = vec![Mejor::NINGUNO; c.area()];
        for &(ranura, f, i, p) in &piezas {
            if i == 0 {
                alcanza(p, &mut |k, coste| {
                    if self.faccion_de_ranura(gana[k].ranura) == Some(f.plaza.faccion) {
                        ciudad[k].disputa(Mejor { coste, alcance: p.alcance, orden: posicion[idx_de_ranura(ranura)], ranura });
                    }
                });
            }
        }
        let mut fijo = vec![((u8::MAX, 0u64, 0u32), NADIE); c.area()];
        for &(ranura, _, i, p) in &piezas {
            let (nivel, radio) = if i == 0 { (0, self.reglas.nucleo) } else { (1, self.reglas.sitio) };
            let (r2, lado) = (radio.unsigned_abs().pow(2), celdas_de_lado(radio));
            for y in c.y0.max(p.celda.1.saturating_sub(lado))..c.y1.min(p.celda.1 + lado + 1) {
                for x in c.x0.max(p.celda.0.saturating_sub(lado))..c.x1.min(p.celda.0 + lado + 1) {
                    let (dx, dy) = (x.abs_diff(p.celda.0), y.abs_diff(p.celda.1));
                    let d2 = u64::try_from(dx * dx + dy * dy).expect("cabe");
                    let k = (y - c.y0) * ancho + x - c.x0;
                    if d2 * 1_000_000 <= r2 && (nivel, d2, posicion[idx_de_ranura(ranura)]) < fijo[k].0 {
                        fijo[k] = ((nivel, d2, posicion[idx_de_ranura(ranura)]), ranura);
                    }
                }
            }
        }
        (0..c.area())
            .map(|k| {
                let (x, y) = (c.x0 + k % ancho, c.y0 + k / ancho);
                match () {
                    () if self.agua(x, y) => NADIE,
                    () if fijo[k].1 != NADIE => fijo[k].1 | FIJA,
                    () if ciudad[k].alcance > 0 => ciudad[k].ranura,
                    () => gana[k].ranura,
                }
            })
            .collect()
    }

    fn soltar(&mut self, cambiadas: &[(usize, usize)], piezas: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let (ancho, alto) = (self.friccion.ancho, self.friccion.alto);
        let presentes: BTreeSet<(usize, usize, u32)> = self.fichas.iter().flatten().flat_map(|f| f.piezas.iter().map(move |p| (p.celda.0, p.celda.1, f.plaza.faccion))).collect();
        let mut firmes = Vec::new();
        for &(x, y) in cambiadas {
            if self.ranura_cruda(x, y) == NADIE && self.firme(x, y) != NADIE {
                self.pon_fin(x, y, NADIE);
                firmes.push((x, y));
            }
        }
        let mut semillas: Vec<(usize, usize)> = piezas.to_vec();
        for &(x, y) in cambiadas {
            semillas.push((x, y));
            semillas.extend(VECINAS.iter().filter_map(|&d| self.vecina(x, y, d)));
        }
        const VALE: u32 = 1;
        const SUELTA: u32 = 2;
        const VISTA: u32 = 3;
        let mut marca = Tabla::nueva(ancho, alto);
        let mut repuestas = Tabla::nueva(ancho, alto);
        for (sx, sy) in semillas {
            let Some(faccion) = self.faccion_de_ranura(self.ranura_cruda(sx, sy)) else { continue };
            let mut estado = marca.de(sx, sy);
            if estado == FUERA {
                let mut trozo = vec![(sx, sy)];
                marca.pon(sx, sy, VISTA);
                let mut i = 0;
                let mut vale = false;
                while i < trozo.len() && !vale {
                    let (x, y) = trozo[i];
                    i += 1;
                    vale = presentes.contains(&(x, y, faccion));
                    for d in VECINAS {
                        let Some((px, py)) = self.vecina(x, y, d) else { continue };
                        if self.faccion_de_ranura(self.ranura_cruda(px, py)) != Some(faccion) {
                            continue;
                        }
                        match marca.de(px, py) {
                            VALE => vale = true,
                            FUERA => {
                                marca.pon(px, py, VISTA);
                                trozo.push((px, py));
                            }
                            _ => {}
                        }
                    }
                }
                estado = if vale { VALE } else { SUELTA };
                for &(x, y) in &trozo {
                    marca.pon(x, y, estado);
                    let queda = if self.crudo(x, y) & FIJA != 0 { self.ranura_cruda(x, y) } else { NADIE };
                    if !vale && self.firme(x, y) != queda {
                        self.pon_fin(x, y, queda);
                        firmes.push((x, y));
                    }
                }
            }
            if estado != VALE {
                continue;
            }
            let mut pila = vec![(sx, sy)];
            while let Some((x, y)) = pila.pop() {
                let v = self.ranura_cruda(x, y);
                let vieja = self.firme(x, y) != v;
                if (!vieja && self.crudo(x, y) & FIJA == 0) || self.faccion_de_ranura(v) != Some(faccion) || repuestas.de(x, y) != FUERA {
                    continue;
                }
                repuestas.pon(x, y, 0);
                if vieja {
                    self.pon_fin(x, y, v);
                    firmes.push((x, y));
                }
                pila.extend(VECINAS.iter().filter_map(|&d| self.vecina(x, y, d)));
            }
        }
        firmes
    }

    fn tapar_bolsas(&mut self, cambios: &[(usize, usize)]) {
        let (ancho, alto) = (self.friccion.ancho, self.friccion.alto);
        let mut cerca = Vec::new();
        let mut visto = Tabla::nueva(ancho, alto);
        for &(x, y) in cambios {
            for dy in -2isize..=2 {
                for dx in dy.abs() - 2..=2 - dy.abs() {
                    if let Some((px, py)) = self.vecina(x, y, (dx, dy)) {
                        if visto.de(px, py) == FUERA {
                            visto.pon(px, py, 0);
                            cerca.push((px, py));
                        }
                    }
                }
            }
        }
        for &(x, y) in &cerca {
            let mut pila = vec![(x, y)];
            while let Some((x, y)) = pila.pop() {
                let v = self.fin(x, y);
                if v == NADIE || v & BOLSA == 0 {
                    continue;
                }
                self.pon_fin(x, y, NADIE);
                pila.extend(VECINAS.iter().filter_map(|&d| self.vecina(x, y, d)));
            }
        }
        let suelta = |t: &Tierra, x: usize, y: usize| t.firme(x, y) == NADIE && !t.agua(x, y);
        let mut marca = Tabla::nueva(ancho, alto);
        for &(sx, sy) in &cerca {
            if marca.de(sx, sy) != FUERA || !suelta(self, sx, sy) {
                continue;
            }
            let mut trozo = vec![(sx, sy)];
            marca.pon(sx, sy, 0);
            let (mut i, mut grande) = (0, false);
            while i < trozo.len() && !grande {
                let (x, y) = trozo[i];
                i += 1;
                for d in VECINAS {
                    let Some((px, py)) = self.vecina(x, y, d) else { continue };
                    if !suelta(self, px, py) {
                        continue;
                    }
                    if marca.de(px, py) == FUERA {
                        marca.pon(px, py, 0);
                        trozo.push((px, py));
                    } else if marca.de(px, py) == 1 {
                        grande = true;
                    }
                }
                grande |= trozo.len() >= self.reglas.bolsa_maxima;
            }
            if grande {
                for &(x, y) in &trozo {
                    marca.pon(x, y, 1);
                }
                continue;
            }
            let mut votos: BTreeMap<u16, usize> = BTreeMap::new();
            let mut contadas: BTreeSet<(usize, usize)> = trozo.iter().copied().collect();
            let mut borde = trozo.clone();
            for _ in 0..2 {
                let mut siguiente = Vec::new();
                for (x, y) in borde {
                    for d in VECINAS {
                        let Some(p) = self.vecina(x, y, d) else { continue };
                        if contadas.insert(p) {
                            siguiente.push(p);
                            let v = self.firme(p.0, p.1);
                            if v != NADIE {
                                *votos.entry(v).or_default() += 1;
                            }
                        }
                    }
                }
                borde = siguiente;
            }
            let gana = votos.into_iter().filter_map(|(r, n)| Some((n, std::cmp::Reverse(self.ficha(r)?.orden), r))).max();
            if let Some((_, _, r)) = gana {
                for (x, y) in trozo {
                    self.pon_fin(x, y, r | BOLSA);
                }
            }
        }
    }

    fn cerrar(&mut self, antes: &[Option<Arc<Tesela>>], antes_fichas: &[Option<Arc<Ficha>>], mut tocadas: BTreeSet<u64>) -> BTreeSet<u64> {
        let quien = |fichas: &[Option<Arc<Ficha>>], t: Option<&Arc<Tesela>>, k: usize| {
            let r = t.map_or(NADIE, |t| t.fin[k]) & !BOLSA;
            fichas.get(idx_de_ranura(r)).and_then(|f| f.as_ref()).map(|f| (f.id, f.plaza.faccion))
        };
        for (i, vieja) in antes.iter().enumerate() {
            let nueva = self.teselas[i].clone();
            if matches!((vieja, &nueva), (Some(a), Some(b)) if Arc::ptr_eq(a, b)) || nueva.is_none() {
                continue;
            }
            let mut ranuras = BTreeSet::new();
            for k in 0..LADO * LADO {
                let (a, b) = (quien(antes_fichas, vieja.as_ref(), k), quien(&self.fichas, nueva.as_ref(), k));
                if a != b {
                    tocadas.extend(a.into_iter().chain(b).map(|(id, _)| id));
                }
                ranuras.extend(nueva.as_ref().map(|t| t.fin[k] & !BOLSA).filter(|&r| r != NADIE));
            }
            if let Some(t) = &self.teselas[i] {
                if !t.ranuras.iter().eq(ranuras.iter()) {
                    self.tesela(i).ranuras = ranuras.into_iter().collect();
                }
            }
        }
        for f in antes_fichas.iter().chain(&self.fichas).flatten().filter(|f| tocadas.contains(&f.id)) {
            self.facciones.insert(f.plaza.faccion, Arc::default());
        }
        for id in &tocadas {
            let Some(&r) = self.ranuras.get(id) else { continue };
            let contorno = Arc::new(self.lazos_de(&[r]));
            if let Some(f) = &mut self.fichas[idx_de_ranura(r)] {
                Arc::make_mut(f).contorno = contorno;
            }
        }
        tocadas
    }

    fn celdas_de(&self, ranuras: &[u16], solo_borde: bool) -> Vec<(usize, usize)> {
        let ancho = self.friccion.ancho.div_ceil(LADO);
        let mia = |v: u16| ranuras.contains(&(v & !BOLSA));
        let mut out = Vec::new();
        for (i, t) in self.teselas.iter().enumerate() {
            let Some(t) = t.as_ref().filter(|t| t.ranuras.iter().any(|r| ranuras.contains(r))) else { continue };
            for (k, &v) in t.fin.iter().enumerate() {
                if !mia(v) {
                    continue;
                }
                let (x, y) = (k % LADO, k / LADO);
                if solo_borde && x > 0 && y > 0 && x + 1 < LADO && y + 1 < LADO && mia(t.fin[k - 1]) && mia(t.fin[k + 1]) && mia(t.fin[k - LADO]) && mia(t.fin[k + LADO]) {
                    continue;
                }
                out.push(((i % ancho) * LADO + x, (i / ancho) * LADO + y));
            }
        }
        out
    }

    fn lazos_de(&self, ranuras: &[u16]) -> Vec<Vec<Punto>> {
        let dentro = |x: usize, y: usize| x < self.friccion.ancho && y < self.friccion.alto && ranuras.contains(&(self.fin(x, y) & !BOLSA));
        lazos(self.celdas_de(ranuras, true).into_iter(), dentro)
    }

    fn ranura_en(&self, p: Punto) -> Option<u16> {
        let dentro = |v: Mil, n: usize| usize::try_from(v.div_euclid(CELDA)).ok().filter(|&c| c < n);
        let (x, y) = (dentro(p.x, self.friccion.ancho)?, dentro(p.y, self.friccion.alto)?);
        Some(self.fin(x, y) & !BOLSA).filter(|&r| r != NADIE)
    }

    pub fn es_agua(&self, p: Punto) -> bool {
        let dentro = |v: Mil, n: usize| usize::try_from(v.div_euclid(CELDA)).ok().filter(|&c| c < n);
        dentro(p.x, self.friccion.ancho).zip(dentro(p.y, self.friccion.alto)).is_none_or(|(x, y)| self.agua(x, y))
    }

    pub fn dueno_de(&self, p: Punto) -> Option<u64> {
        self.ranura_en(p).and_then(|r| self.ficha(r)).map(|f| f.id)
    }

    pub fn faccion_de(&self, p: Punto) -> Option<u32> {
        self.ranura_en(p).and_then(|r| self.faccion_de_ranura(r))
    }

    fn ficha_de(&self, id: u64) -> Option<&Ficha> {
        self.ranuras.get(&id).and_then(|&r| self.ficha(r))
    }

    pub fn contorno(&self, id: u64) -> Arc<Vec<Vec<Punto>>> {
        self.ficha_de(id).map_or_else(Arc::default, |f| f.contorno.clone())
    }

    pub fn contorno_de_faccion(&self, faccion: u32) -> Arc<Vec<Vec<Punto>>> {
        let de_cero = || Arc::new(self.lazos_de(&self.ranuras.values().copied().filter(|&r| self.faccion_de_ranura(r) == Some(faccion)).collect::<Vec<_>>()));
        self.facciones.get(&faccion).map_or_else(Arc::default, |c| c.get_or_init(de_cero).clone())
    }

    pub fn celdas_de_plaza(&self, id: u64) -> impl Iterator<Item = Punto> {
        let celdas = self.ranuras.get(&id).map(|&r| self.celdas_de(&[r], false)).unwrap_or_default();
        let centro = |n: usize| Mil::try_from(n).expect("cabe") * CELDA + CELDA / 2;
        celdas.into_iter().map(move |(x, y)| Punto::new(centro(x), centro(y)))
    }

    pub fn fijar_bases(&mut self, id: u64, radios: &[Mil]) {
        let Some(&r) = self.ranuras.get(&id) else { return };
        let Some(f) = self.ficha(r).filter(|f| !f.bases.iter().map(|b| b.0).eq(radios.iter().copied())) else { return };
        let mut campo = f.piezas[0].campo.clone();
        let bases: Vec<_> = radios
            .iter()
            .map(|&radio| {
                let hecha = f.bases.iter().find(|b| b.0 == radio).map(|b| b.1.clone());
                (radio, hecha.unwrap_or_else(|| Arc::new(campo.get_or_insert_with(|| Arc::new(Campo::nuevo(&self.friccion, f.plaza.ciudad.pos, f.plaza.ciudad.techo))).lazos_hasta(radio))))
            })
            .collect();
        if let Some(f) = &mut self.fichas[idx_de_ranura(r)] {
            Arc::make_mut(f).bases = bases;
        }
    }

    pub fn bases(&self, id: u64) -> impl Iterator<Item = &[Vec<Punto>]> {
        self.ficha_de(id).into_iter().flat_map(|f| f.bases.iter().map(|b| b.1.as_slice()))
    }

    pub fn radio_que_cubre(&self, id: u64) -> Mil {
        self.ficha_de(id).map_or(0, |f| f.contorno.iter().flatten().map(|&p| p.dist(f.plaza.ciudad.pos)).max().unwrap_or(0))
    }

    pub fn linderos(&self, id: u64) -> BTreeMap<u64, Punto> {
        let mut out = BTreeMap::new();
        let Some(&r) = self.ranuras.get(&id) else { return out };
        let mia = self.faccion_de_ranura(r);
        let mil = |n: usize| Mil::try_from(n).expect("cabe") * CELDA;
        for (x, y) in self.celdas_de(&[r], true) {
            for d in VECINAS {
                let Some((px, py)) = self.vecina(x, y, d) else { continue };
                let Some(f) = self.ficha(self.fin(px, py) & !BOLSA).filter(|f| Some(f.plaza.faccion) != mia) else { continue };
                out.entry(f.id).or_insert_with(|| Punto::new((mil(x) + mil(px) + CELDA) / 2, (mil(y) + mil(py) + CELDA) / 2));
            }
        }
        out
    }

    pub fn base_gana(&self, id: u64, desde: Option<Mil>, hasta: Mil) -> impl Fn(Punto) -> bool + '_ {
        let campo = self.ficha_de(id).and_then(|f| f.piezas[0].campo.as_ref());
        let tramo = campo.map(|c| (c, desde.map(|r| c.alcance(r)), c.alcance(hasta)));
        move |p| {
            tramo.is_some_and(|(campo, min, max)| {
                let (x, y) = celda_del_punto(&self.friccion, p);
                let coste = campo.coste(x, y);
                min.is_none_or(|m| coste > m) && coste <= max
            })
        }
    }

    pub fn alcanzaria(&self, id: u64, obra: Pieza) -> BTreeMap<u32, u64> {
        let mut perdida = BTreeMap::new();
        let Some(f) = self.ficha_de(id) else { return perdida };
        let mut plaza = f.plaza.clone();
        plaza.obras.push(obra);
        let mut otra = self.clone();
        otra.actualizar(&[(id, Some(plaza))]);
        for (i, t) in otra.teselas.iter().enumerate() {
            if matches!((t, &self.teselas[i]), (Some(a), Some(b)) if Arc::ptr_eq(a, b)) {
                continue;
            }
            for k in 0..LADO * LADO {
                let de = |v: Option<&Arc<Tesela>>, quien: &Tierra| quien.faccion_de_ranura(v.map_or(NADIE, |t| t.fin[k]) & !BOLSA);
                let antes = de(self.teselas[i].as_ref(), self);
                if let Some(a) = antes.filter(|&a| a != f.plaza.faccion && de(t.as_ref(), &otra) != Some(a)) {
                    *perdida.entry(a).or_insert(0) += 1;
                }
            }
        }
        perdida
    }

    pub fn hay_tierra_a_menos_de(&self, p: Punto, d: Mil) -> bool {
        let n = d / CELDA;
        (-n..=n).flat_map(|i| (-n..=n).map(move |j| Punto::new(p.x + i * CELDA, p.y + j * CELDA))).any(|q| q.dist2(p) < i128::from(d).pow(2) && self.dueno_de(q).is_some())
    }

    pub fn a_menos_de(&self, p: Punto, d: Mil) -> BTreeSet<u32> {
        let d2 = i128::from(d).pow(2);
        self.fichas.iter().flatten().filter(|f| f.piezas.iter().any(|q| q.pieza.pos.dist2(p) < d2)).map(|f| f.plaza.faccion).collect()
    }
}

fn juntar(mut cajas: Vec<Caja>) -> Vec<Caja> {
    let mut i = 0;
    while i < cajas.len() {
        let junta = (i + 1..cajas.len()).find(|&j| cajas[i].union(cajas[j]).area() <= cajas[i].area() + cajas[j].area());
        match junta {
            Some(j) => {
                cajas[i] = cajas[i].union(cajas.swap_remove(j));
                i = 0;
            }
            None => i += 1,
        }
    }
    cajas
}

#[cfg(test)]
mod pruebas;

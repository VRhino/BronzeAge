mod niebla;
mod tramo;

pub use niebla::{niebla_proyectada, recorrido, rejilla, ultima_vez, Mascara};
pub use tramo::{tramo_visible, Ojos, Rect};

use base::{Instante, Mil, Plan, Punto};
use rayon::prelude::*;

pub type FaccionId = u32;
pub type EntidadId = u64;

pub mod radios {
    use base::Mil;
    pub const EJERCITO: Mil = 30_000;
    pub const JUGADOR_SOLO: Mil = 15_000;
    pub const CARAVANA_GRANDE: Mil = 60_000;
    pub const HORIZONTE_MS: i64 = 30_000;
    pub const RENOVAR_MS: i64 = 10_000;
    pub fn columna(con_soldados: bool) -> Mil {
        if con_soldados { EJERCITO } else { JUGADOR_SOLO }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Donde<'a> {
    Fijo(Punto),
    Plan(&'a Plan),
}

impl Donde<'_> {
    pub fn en(&self, t: Instante) -> Option<Punto> {
        match self {
            Donde::Fijo(p) => Some(*p),
            Donde::Plan(plan) => plan.posicion_en(t),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Observador<'a> {
    pub faccion: FaccionId,
    pub radio: Mil,
    pub donde: Donde<'a>,
    pub ve_grandes: bool,
}

impl<'a> Observador<'a> {
    pub fn fijo(faccion: FaccionId, centro: Punto, radio: Mil) -> Self {
        Self { faccion, radio, donde: Donde::Fijo(centro), ve_grandes: true }
    }
    pub fn movil(faccion: FaccionId, plan: &'a Plan, radio: Mil) -> Self {
        Self { faccion, radio, donde: Donde::Plan(plan), ve_grandes: true }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Movil<'a> {
    pub entidad: EntidadId,
    pub faccion: FaccionId,
    pub donde: Donde<'a>,
    pub atencion: Option<Mil>,
}

impl<'a> Movil<'a> {
    pub fn new(entidad: EntidadId, faccion: FaccionId, donde: Donde<'a>) -> Self {
        Self { entidad, faccion, donde, atencion: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Muestra {
    pub t: Instante,
    pub por_faccion: Vec<(FaccionId, Vec<EntidadId>)>,
}

impl Muestra {
    pub fn de(&self, faccion: FaccionId) -> &[EntidadId] {
        match self.por_faccion.binary_search_by_key(&faccion, |(f, _)| *f) {
            Ok(i) => &self.por_faccion[i].1,
            Err(_) => &[],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CambioVista {
    pub entran: Vec<EntidadId>,
    pub salen: Vec<EntidadId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cambios {
    pub por_faccion: Vec<(FaccionId, CambioVista)>,
}

pub fn diff(anterior: &Muestra, nueva: &Muestra) -> Cambios {
    let mut fs: Vec<FaccionId> = anterior.por_faccion.iter().chain(&nueva.por_faccion).map(|(f, _)| *f).collect();
    fs.sort_unstable();
    fs.dedup();
    let por_faccion = fs
        .into_iter()
        .filter_map(|f| {
            let (antes, ahora) = (anterior.de(f), nueva.de(f));
            let c = CambioVista { entran: restar(ahora, antes), salen: restar(antes, ahora) };
            (!c.entran.is_empty() || !c.salen.is_empty()).then_some((f, c))
        })
        .collect();
    Cambios { por_faccion }
}

fn restar(a: &[EntidadId], b: &[EntidadId]) -> Vec<EntidadId> {
    let mut out = Vec::new();
    let mut j = 0;
    for &x in a {
        while j < b.len() && b[j] < x {
            j += 1;
        }
        if j >= b.len() || b[j] != x {
            out.push(x);
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
pub struct Vision {
    alianzas: Vec<(FaccionId, FaccionId)>,
}

#[derive(Clone, Copy)]
struct Ojo {
    faccion: FaccionId,
    p: Punto,
    radio: Mil,
    ve_grandes: bool,
}

type Pos = (EntidadId, FaccionId, Punto, Option<Mil>);

const LADO: i64 = 30_000;

impl Vision {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn con_alianzas(pares: impl IntoIterator<Item = (FaccionId, FaccionId)>) -> Self {
        let mut alianzas: Vec<_> = pares.into_iter().filter(|(a, b)| a != b).map(|(a, b)| (a.min(b), a.max(b))).collect();
        alianzas.sort_unstable();
        alianzas.dedup();
        Self { alianzas }
    }

    pub fn aliados(&self, f: FaccionId) -> Vec<FaccionId> {
        let mut v: Vec<_> =
            self.alianzas.iter().filter_map(|&(a, b)| if a == f { Some(b) } else if b == f { Some(a) } else { None }).collect();
        v.sort_unstable();
        v
    }

    pub fn muestrear(&self, t: Instante, observadores: &[Observador], moviles: &[Movil]) -> Muestra {
        let mut ojos: Vec<Ojo> =
            observadores.par_iter().filter_map(|o| Some(Ojo { faccion: o.faccion, p: o.donde.en(t)?, radio: o.radio, ve_grandes: o.ve_grandes })).collect();
        let mov: Vec<Pos> = moviles.par_iter().filter_map(|m| Some((m.entidad, m.faccion, m.donde.en(t)?, m.atencion))).collect();

        let rejilla = Rejilla::nueva(&mov);
        let mut por_dueno: Vec<u32> = (0..mov.len() as u32).collect();
        por_dueno.sort_by_key(|&i| mov[i as usize].1);
        let atenciones: Vec<u32> = (0..mov.len() as u32).filter(|&i| mov[i as usize].3.is_some()).collect();
        ojos.sort_by_key(|o| o.faccion);

        let mut facciones: Vec<FaccionId> = observadores.iter().map(|o| o.faccion).chain(moviles.iter().map(|m| m.faccion)).collect();
        facciones.sort_unstable();
        facciones.dedup();

        let por_faccion = facciones
            .par_iter()
            .map(|&f| {
                let mut vistos: Vec<EntidadId> = Vec::new();
                let a = por_dueno.partition_point(|&i| mov[i as usize].1 < f);
                for &i in por_dueno[a..].iter().take_while(|&&i| mov[i as usize].1 == f) {
                    vistos.push(mov[i as usize].0);
                }
                let mut grupo = self.aliados(f);
                grupo.push(f);
                for g in grupo {
                    let a = ojos.partition_point(|o| o.faccion < g);
                    for ojo in ojos[a..].iter().take_while(|o| o.faccion == g) {
                        rejilla.en_disco(&mov, ojo.p, ojo.radio, |i| vistos.push(mov[i as usize].0));
                        for &i in atenciones.iter().filter(|_| ojo.ve_grandes) {
                            let (id, _, p, at) = mov[i as usize];
                            if dentro(ojo.p, p, at.unwrap_or(0)) {
                                vistos.push(id);
                            }
                        }
                    }
                }
                vistos.sort_unstable();
                vistos.dedup();
                (f, vistos)
            })
            .collect();
        Muestra { t, por_faccion }
    }
}

fn dentro(centro: Punto, p: Punto, radio: Mil) -> bool {
    let (dx, dy) = (centro.x - p.x, centro.y - p.y);
    dx * dx + dy * dy <= radio * radio
}

struct Rejilla {
    min: Punto,
    cols: i64,
    filas: i64,
    inicio: Vec<u32>,
    items: Vec<u32>,
}

impl Rejilla {
    fn nueva(mov: &[Pos]) -> Self {
        let (mut min, mut max) = (Punto::new(0, 0), Punto::new(0, 0));
        if let Some(&(_, _, p, _)) = mov.first() {
            (min, max) = (p, p);
        }
        for &(_, _, p, _) in mov {
            min = Punto::new(min.x.min(p.x), min.y.min(p.y));
            max = Punto::new(max.x.max(p.x), max.y.max(p.y));
        }
        let cols = (max.x - min.x) / LADO + 1;
        let filas = (max.y - min.y) / LADO + 1;
        let mut r = Rejilla { min, cols, filas, inicio: vec![0; (cols * filas) as usize + 1], items: vec![0; mov.len()] };
        for &(_, _, p, _) in mov {
            let c = r.celda(p);
            r.inicio[c + 1] += 1;
        }
        for c in 0..(cols * filas) as usize {
            r.inicio[c + 1] += r.inicio[c];
        }
        let mut relleno = r.inicio.clone();
        for (i, &(_, _, p, _)) in mov.iter().enumerate() {
            let c = r.celda(p);
            r.items[relleno[c] as usize] = i as u32;
            relleno[c] += 1;
        }
        r
    }

    fn celda(&self, p: Punto) -> usize {
        (((p.y - self.min.y) / LADO) * self.cols + (p.x - self.min.x) / LADO) as usize
    }

    fn en_disco(&self, mov: &[Pos], centro: Punto, radio: Mil, mut f: impl FnMut(u32)) {
        let c0 = (centro.x - radio - self.min.x).div_euclid(LADO).max(0);
        let c1 = (centro.x + radio - self.min.x).div_euclid(LADO).min(self.cols - 1);
        let f0 = (centro.y - radio - self.min.y).div_euclid(LADO).max(0);
        let f1 = (centro.y + radio - self.min.y).div_euclid(LADO).min(self.filas - 1);
        for fila in f0..=f1 {
            for col in c0..=c1 {
                let c = (fila * self.cols + col) as usize;
                for &i in &self.items[self.inicio[c] as usize..self.inicio[c + 1] as usize] {
                    if dentro(centro, mov[i as usize].2, radio) {
                        f(i);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

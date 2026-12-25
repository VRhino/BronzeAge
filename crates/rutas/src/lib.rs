use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::sync::Arc;

use base::{Instante, Mil, Plan, Punto, Vertice, MS_POR_MINUTO};
use contrato::v1::GrafoNavegacion;
use mundo::{Mundo, Rejilla, TAMANO_CELDA};
use rayon::prelude::*;

mod busqueda;
mod camino;
mod grafo;
#[cfg(test)]
mod pruebas;
mod transitable;

pub use busqueda::Escritorio;
pub use camino::{a_plan_por_minuto, Camino};
pub use grafo::Rutas;
use transitable::Transitable;

pub const ENGANCHES: usize = 4;
pub const MAX_SALTO: usize = 64;
const DESPLAZ: u32 = 20;
const SIN_PADRE: u32 = u32::MAX;
const POR_PUENTE: u32 = u32::MAX;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cabeza {
    pub en: Punto,
    pub nodos: Vec<u32>,
    pub origen: bool,
    pub destino: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puente {
    pub cabezas: [Cabeza; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Opciones {
    pub penalizacion_vado: i64,
    pub bloqueados: Vec<u32>,
    pub atraccion: Option<Arc<Atraccion>>,
    pub suavizar: bool,
    pub estorbos: Option<Arc<Estorbos>>,
    pub puentes: Vec<Puente>,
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

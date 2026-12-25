use crate::estado_comercio::ETIQUETA;
use asentamiento::{Costo, Recurso};
use base::{Instante, Mil, Punto};
use combate::cerco::{Arma, Armas};
use std::collections::BTreeMap;

const ETIQUETA_CERCO: u64 = 27 * ETIQUETA;

pub fn entidad_cerco(id: u64) -> u64 {
    ETIQUETA_CERCO | id
}
pub fn es_entidad_cerco(entidad: u64) -> bool {
    entidad & !(ETIQUETA - 1) == ETIQUETA_CERCO
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoCercos {
    pub cercos: BTreeMap<u64, Cerco>,
    pub plazas: BTreeMap<u64, PlazaCercada>,
    pub vetos: BTreeMap<(u32, u64), Instante>,
    pub horas: BTreeMap<u32, HoraDeAsalto>,
    pub dias_cerrados: BTreeMap<u32, i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cerco {
    pub id: u64,
    pub plaza: u64,
    pub atacante: u32,
    pub defensor: u32,
    pub lider: u64,
    pub posicion: Punto,
    pub plantado_en: Instante,
    pub desde: Instante,
    pub hora: u8,
    pub primera_hora: Instante,
    pub pagado: Costo,
    pub dotacion: (i64, usize),
    pub almacen: BTreeMap<Recurso, Mil>,
    pub ampliaciones: u8,
    pub sin_viveres_desde: Option<Instante>,
    pub ultima_salida_ganada: Option<Instante>,
    pub cita: Option<Cita>,
    pub batalla: Option<u64>,
    pub eleccion: Option<Eleccion>,
    pub reconquista: bool,
    pub armas: Armas,
    pub armando: Option<(Arma, Instante)>,
}

impl Cerco {
    pub fn libre(&self) -> bool {
        self.batalla.is_none() && self.eleccion.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cita {
    pub en: Instante,
    pub fase: u8,
    pub fases: u8,
    pub peso: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eleccion {
    pub hasta: Instante,
    pub columnas: Vec<u64>,
    pub lucharon: Vec<(u64, Vec<u64>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlazaCercada {
    pub brechas: Vec<Brecha>,
    pub siguiente_brecha: u32,
    pub ultima_brecha_en: Option<Instante>,
    pub descanso: Option<Descanso>,
    pub arrasada_hasta: Option<Instante>,
    pub reconquista: Option<Reconquista>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reconquista {
    pub faccion: u32,
    pub hasta: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brecha {
    pub id: u32,
    pub recinto: u32,
    pub desde: u32,
    pub celdas: u32,
    pub abierta_en: Instante,
    pub cierra_en: Option<Instante>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Descanso {
    pub hasta: Instante,
    pub peso: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoraDeAsalto {
    pub hora: u8,
    pub cambio: Option<(u8, Instante)>,
}

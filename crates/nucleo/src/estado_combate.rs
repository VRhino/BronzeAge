use crate::estado_comercio::ETIQUETA;
use asentamiento::avanzadas::Avanzada;
use base::{Instante, Punto};
use militar::escuadra::Escuadra;
use militar::Tropa;
use std::collections::BTreeMap;

const ETIQUETA_BANDIDOS: u64 = 9 * ETIQUETA;
const ETIQUETA_CONQUISTA: u64 = 10 * ETIQUETA;
const ETIQUETA_ANILLO: u64 = 11 * ETIQUETA;
const ETIQUETA_GUARNICION: u64 = 12 * ETIQUETA;
const ETIQUETA_AVANZADA: u64 = 14 * ETIQUETA;
const ETIQUETA_OBRA_DE_AVANZADA: u64 = 15 * ETIQUETA;
const ETIQUETA_DESCONTENTO: u64 = 25 * ETIQUETA;
const ETIQUETA_INCIDENTES: u64 = 26 * ETIQUETA;

pub fn entidad_bandidos(id: u64) -> u64 {
    ETIQUETA_BANDIDOS | id
}
pub fn es_entidad_bandidos(entidad: u64) -> bool {
    entidad & !(ETIQUETA - 1) == ETIQUETA_BANDIDOS
}
pub fn entidad_conquista(plaza: u64) -> u64 {
    ETIQUETA_CONQUISTA | plaza
}
pub fn entidad_anillo(campamento: u32) -> u64 {
    ETIQUETA_ANILLO | campamento as u64
}
pub fn entidad_guarnicion(pueblo: u64) -> u64 {
    ETIQUETA_GUARNICION | pueblo
}

pub fn entidad_avanzada(id: u64) -> u64 {
    ETIQUETA_AVANZADA | id
}
pub fn entidad_obra_de_avanzada(id: u64) -> u64 {
    ETIQUETA_OBRA_DE_AVANZADA | id
}
pub fn es_entidad_avanzada(entidad: u64) -> bool {
    entidad & !(ETIQUETA - 1) == ETIQUETA_AVANZADA
}

pub fn entidad_descontento(plaza: u64) -> u64 {
    ETIQUETA_DESCONTENTO | plaza
}

pub fn entidad_incidentes(plaza: u64) -> u64 {
    ETIQUETA_INCIDENTES | plaza
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrigenBandidos {
    Plaza(u64),
    Anillo(u32),
    Veta(u32),
    Admin,
    Fundacional(u64),
    Descontento(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampamentoBandidos {
    pub id: u64,
    pub posicion: Punto,
    pub nivel: u8,
    pub origen: OrigenBandidos,
    pub bosque: Option<u32>,
    pub ultimo_saqueo: Option<Instante>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuarnicionDePueblo {
    pub escuadra: Escuadra,
    pub repone_en: Option<Instante>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuarnicionDeAvanzada {
    pub elegidas: BTreeMap<u8, Tropa>,
    pub escuadras: Vec<Escuadra>,
    pub repone_en: Option<Instante>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlazosDeDescontento {
    pub ancla: Option<Instante>,
    pub reintento_en: Option<Instante>,
    pub aparece_en: Option<Instante>,
    pub dispersa_en: Option<Instante>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlazosDeIncidentes {
    pub resistencia_en: Option<Instante>,
    pub ocupacion_en: Option<Instante>,
    pub liberacion_en: Option<Instante>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlazosDeLevantamiento {
    pub batalla_en: Option<Instante>,
    pub en_calma_hasta: Option<Instante>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoCombate {
    pub bandidos: BTreeMap<u64, CampamentoBandidos>,
    pub siguiente_bandidos: u64,
    pub reaparecen: BTreeMap<u64, Instante>,
    pub anillos: BTreeMap<u32, Instante>,
    pub descontento: BTreeMap<u64, PlazosDeDescontento>,
    pub incidentes: BTreeMap<u64, PlazosDeIncidentes>,
    pub levantamientos: BTreeMap<u64, PlazosDeLevantamiento>,
    pub guarniciones: BTreeMap<u64, GuarnicionDePueblo>,
    pub avanzadas: BTreeMap<u64, GuarnicionDeAvanzada>,
    pub huerfanas: BTreeMap<u64, Avanzada>,
    pub destruidos: BTreeMap<u64, Vec<Instante>>,
    pub encuentros: BTreeMap<(u32, u32), Vec<Instante>>,
}

impl Default for EstadoCombate {
    fn default() -> Self {
        Self { bandidos: BTreeMap::new(), siguiente_bandidos: 1, reaparecen: BTreeMap::new(), anillos: BTreeMap::new(), descontento: BTreeMap::new(), incidentes: BTreeMap::new(), levantamientos: BTreeMap::new(), guarniciones: BTreeMap::new(), avanzadas: BTreeMap::new(), huerfanas: BTreeMap::new(), destruidos: BTreeMap::new(), encuentros: BTreeMap::new() }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado::{entidad_aeda, entidad_contrato, entidad_encargo, entidad_encargo_automatico, entidad_era, entidad_precios, entidad_residentes, entidad_tecnologia, entidad_titulos};
    use crate::estado_batallas::entidad_batalla;
    use crate::estado_comercio::{entidad_caravana, entidad_mercenarios, entidad_orden, entidad_reputacion};
    use crate::estado_fundacion::{entidad_fundacion, entidad_fundacion_pendiente};
    use crate::estado_militar::{entidad_formacion, entidad_peticion_de_convocatoria, entidad_peticion_de_union};

    #[test]
    fn ninguna_etiqueta_de_entidad_se_repite() {
        let claves = [
            entidad_orden(1),
            entidad_caravana(1),
            entidad_reputacion(1),
            entidad_mercenarios(),
            entidad_formacion(1),
            entidad_peticion_de_union(1),
            entidad_peticion_de_convocatoria(1),
            entidad_bandidos(1),
            entidad_conquista(1),
            entidad_anillo(1),
            entidad_guarnicion(1),
            entidad_batalla(1),
            entidad_avanzada(1),
            entidad_obra_de_avanzada(1),
            crate::estado_cercos::entidad_cerco(1),
            entidad_fundacion(1),
            entidad_fundacion_pendiente(1),
            entidad_titulos(),
            entidad_era(),
            entidad_tecnologia(1),
            entidad_aeda(1),
            entidad_residentes(1),
            entidad_precios(),
            entidad_encargo(1),
            entidad_encargo_automatico(1),
            entidad_contrato(1),
            entidad_descontento(1),
            entidad_incidentes(1),
            crate::estado_ausencia::entidad_relevo(1),
            crate::estado_ausencia::entidad_abandono(1),
        ];
        let mut etiquetas: Vec<u64> = claves.iter().map(|c| c / ETIQUETA).collect();
        etiquetas.sort_unstable();
        etiquetas.dedup();
        assert_eq!(etiquetas.len(), claves.len());
    }
}

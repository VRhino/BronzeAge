use crate::estado_comercio::ETIQUETA;
use combate::ciclo::Batalla;
use std::collections::BTreeMap;

const ETIQUETA_BATALLA: u64 = 13 * ETIQUETA;

pub fn entidad_batalla(id: u64) -> u64 {
    ETIQUETA_BATALLA | id
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoBatallas {
    pub batallas: BTreeMap<u64, Batalla>,
}

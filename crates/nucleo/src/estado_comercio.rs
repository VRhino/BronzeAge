use asentamiento::Recurso;
use base::{Instante, Mil, Punto};
use comercio::caravana::{Caravana, Carro, TipoCaravana};
use comercio::flujo::Cuenta;
use comercio::Carga;
use comercio::mercenarios::{MercadoMercenario, StockCampamento};
use comercio::orden_mercado::LibroOrdenes;
use comercio::red_caminos::RedCaminos;
use comercio::reputacion::Reputacion;
use comercio::trueque::AcuerdoTrueque;
use comercio::{AcuerdoId, CaravanaId, OrdenId};
use std::collections::BTreeMap;

pub(crate) const ETIQUETA: u64 = 1 << 56;
const ETIQUETA_TRUEQUE: u64 = ETIQUETA;
const ETIQUETA_ORDEN: u64 = 2 * ETIQUETA;
const ETIQUETA_CARAVANA: u64 = 3 * ETIQUETA;
const ETIQUETA_REPUTACION: u64 = 4 * ETIQUETA;
const ETIQUETA_MERCENARIOS: u64 = 5 * ETIQUETA;

pub fn entidad_trueque(id: AcuerdoId) -> u64 {
    ETIQUETA_TRUEQUE | id
}
pub fn entidad_orden(id: OrdenId) -> u64 {
    ETIQUETA_ORDEN | id
}
pub fn entidad_caravana(id: CaravanaId) -> u64 {
    ETIQUETA_CARAVANA | id
}
pub fn entidad_reputacion(faccion: u32) -> u64 {
    ETIQUETA_REPUTACION | faccion as u64
}
pub fn entidad_mercenarios() -> u64 {
    ETIQUETA_MERCENARIOS
}

pub(crate) fn id_de_entidad(entidad: u64) -> u64 {
    entidad & (ETIQUETA - 1)
}

pub fn es_entidad_caravana(entidad: u64) -> bool {
    entidad & !(ETIQUETA - 1) == ETIQUETA_CARAVANA
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trazado {
    pub puntos: Vec<Punto>,
    pub costes: Vec<i64>,
    pub paradas: Vec<(u32, Mil)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RutaAcarreo {
    pub faccion: u32,
    pub trazado: Trazado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoMercenarios {
    pub mercado: MercadoMercenario,
    pub stock: BTreeMap<u32, StockCampamento>,
    pub pulso: Option<Instante>,
}

impl Default for EstadoMercenarios {
    fn default() -> Self {
        Self { mercado: MercadoMercenario { contadores: BTreeMap::new(), repone: BTreeMap::new(), repone_en: 0 }, stock: BTreeMap::new(), pulso: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Llamada {
    pub por: u64,
    pub vence: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CausaPerdida {
    Batalla = 1,
    SinCamino = 3,
    SinPlaza = 4,
    SinPueblo = 5,
    Ruina = 6,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanaPerdida {
    pub caravana: CaravanaId,
    pub nombre: String,
    pub tipo: TipoCaravana,
    pub causa: CausaPerdida,
    pub posicion: Punto,
    pub contenido: Carga,
    pub carros: u32,
    pub en: Instante,
}

pub const VIDA_PERDIDA: Instante = 24 * 60 * base::MS_POR_MINUTO;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EstadoComercio {
    pub acuerdos: Vec<AcuerdoTrueque>,
    pub libro: LibroOrdenes,
    pub flota: Vec<Caravana>,
    pub reputacion: BTreeMap<u32, Reputacion>,
    pub ultima_caravana: BTreeMap<u64, Instante>,
    pub red: RedCaminos,
    pub reparto: BTreeMap<u64, Instante>,
    pub mercenarios: EstadoMercenarios,
    pub rutas_acarreo: BTreeMap<u64, RutaAcarreo>,
    pub carros_libres: BTreeMap<u64, Vec<Carro>>,
    pub llamadas: BTreeMap<u64, Llamada>,
    pub perdidas: BTreeMap<u64, Vec<CaravanaPerdida>>,
    pub flujo: BTreeMap<(u32, u32, Recurso), Cuenta>,
    pub importado: BTreeMap<(u64, Recurso), Cuenta>,
    pub siguiente_acuerdo: AcuerdoId,
    pub siguiente_orden: OrdenId,
    pub siguiente_caravana: CaravanaId,
}

impl Default for EstadoComercio {
    fn default() -> Self {
        Self {
            acuerdos: Vec::new(),
            libro: LibroOrdenes::default(),
            flota: Vec::new(),
            reputacion: BTreeMap::new(),
            ultima_caravana: BTreeMap::new(),
            red: RedCaminos::default(),
            reparto: BTreeMap::new(),
            mercenarios: EstadoMercenarios::default(),
            rutas_acarreo: BTreeMap::new(),
            carros_libres: BTreeMap::new(),
            llamadas: BTreeMap::new(),
            perdidas: BTreeMap::new(),
            flujo: BTreeMap::new(),
            importado: BTreeMap::new(),
            siguiente_acuerdo: 1,
            siguiente_orden: 1,
            siguiente_caravana: 1,
        }
    }
}

impl EstadoComercio {
    pub fn acuerdo(&self, id: AcuerdoId) -> Option<&AcuerdoTrueque> {
        self.acuerdos.binary_search_by_key(&id, |a| a.id).ok().map(|i| &self.acuerdos[i])
    }

    pub(crate) fn posicion_acuerdo(&self, id: AcuerdoId) -> Option<usize> {
        self.acuerdos.binary_search_by_key(&id, |a| a.id).ok()
    }

    pub fn caravana(&self, id: CaravanaId) -> Option<&Caravana> {
        self.posicion_caravana(id).map(|i| &self.flota[i])
    }

    pub(crate) fn posicion_caravana(&self, id: CaravanaId) -> Option<usize> {
        self.flota.binary_search_by_key(&id, |c| c.id).ok()
    }

    pub fn flota_de(&self, plaza: u64) -> impl Iterator<Item = &Caravana> {
        self.flota.iter().filter(move |c| c.tipo == TipoCaravana::Comercial && c.origen as u64 == plaza)
    }

    pub fn reputacion_en(&self, faccion: u32, t: Instante) -> i64 {
        self.reputacion.get(&faccion).map_or(0, |r| r.valor_en(t))
    }
}

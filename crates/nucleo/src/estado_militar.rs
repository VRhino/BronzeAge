use crate::estado_comercio::ETIQUETA;
use asentamiento::catalogo::Tipo;
use base::Instante;
use comercio::mercenarios::CupoDiario;
use comercio::Carga as Mercancia;
use militar::convocatoria::Convocatoria;
use militar::heroe::{Heroe, Residencia};
use militar::inspeccion::Informe;
use militar::mercenarios::Reclutas;
use std::collections::{BTreeMap, BTreeSet};

const ETIQUETA_FORMACION: u64 = 6 * ETIQUETA;
const ETIQUETA_PETICION_DE_UNION: u64 = 7 * ETIQUETA;
const ETIQUETA_PETICION_DE_CONVOCATORIA: u64 = 8 * ETIQUETA;
const ETIQUETA_MEDALLA: u64 = 43 * ETIQUETA;

pub fn entidad_medalla(heroe: u64) -> u64 {
    ETIQUETA_MEDALLA | heroe
}

pub fn entidad_formacion(columna: u64) -> u64 {
    ETIQUETA_FORMACION | columna
}
pub fn entidad_peticion_de_union(heroe: u64) -> u64 {
    ETIQUETA_PETICION_DE_UNION | heroe
}
pub fn entidad_peticion_de_convocatoria(heroe: u64) -> u64 {
    ETIQUETA_PETICION_DE_CONVOCATORIA | heroe
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroeNucleo {
    pub heroe: Heroe,
    pub cuenta: String,
    pub faccion: Option<u32>,
    pub almacen_personal: Mercancia,
    pub cupo: CupoDiario,
    pub columna: Option<u64>,
    pub carro: Mercancia,
    pub sintetico: bool,
    pub informes: Vec<Informe>,
    pub plazas_recordadas: BTreeMap<u32, PlazaRecordada>,
    pub residencia_cambiada_en: Option<Instante>,
    pub alijos_abiertos: BTreeSet<u32>,
    pub volver_a_base_en: Option<Instante>,
    pub politica_al_volver: Option<militar::columna::Politica>,
    pub medalla: Option<MedallaActiva>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MedallaActiva {
    pub pct: i64,
    pub queda: i64,
    pub desde: Option<Instante>,
}

impl MedallaActiva {
    pub fn corre_en(&self, t: Instante) -> bool {
        self.desde.is_some_and(|d| t < d + self.queda)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlazaRecordada {
    pub visto_en: Instante,
    pub almacen: Mercancia,
    pub cola: Vec<EdificioRecordado>,
    pub guarnicion: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdificioRecordado {
    pub id: u32,
    pub tipo: Tipo,
    pub nivel: u8,
    pub completa_en: Option<Instante>,
}

impl HeroeNucleo {
    pub fn del_motor(&self) -> bool {
        self.cuenta.is_empty()
    }

    pub fn nuevo(heroe: Heroe, cuenta: &str, faccion: Option<u32>) -> Self {
        Self {
            heroe,
            cuenta: cuenta.to_owned(),
            faccion,
            almacen_personal: Mercancia::new(),
            cupo: CupoDiario::default(),
            columna: None,
            carro: Mercancia::new(),
            sintetico: false,
            informes: Vec::new(),
            plazas_recordadas: BTreeMap::new(),
            residencia_cambiada_en: None,
            alijos_abiertos: BTreeSet::new(),
            volver_a_base_en: None,
            politica_al_volver: None,
            medalla: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relacion {
    Alianza,
    Vasallaje,
    Guerra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trato {
    Propia,
    Aliada,
    Neutral,
    Enemiga,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Aspecto {
    pub femenino: bool,
    pub cabeza: String,
    pub pelo: String,
    pub barba: String,
    pub cejas: String,
}

impl Aspecto {
    pub const PIEZA_MAX: usize = 32;

    pub fn pieza_valida(id: &str) -> bool {
        id.len() <= Self::PIEZA_MAX && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    pub fn piezas(&self) -> [(&'static str, &str); 4] {
        [("cabeza", &self.cabeza), ("pelo", &self.pelo), ("barba", &self.barba), ("cejas", &self.cejas)]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoMilitar {
    pub heroes: BTreeMap<u64, HeroeNucleo>,
    pub convocatorias: BTreeMap<u64, Convocatoria>,
    pub reclutas: BTreeMap<u32, Reclutas>,
    pub eligieron: BTreeMap<u32, u32>,
    pub nombres: BTreeMap<u64, String>,
    pub aspectos: BTreeMap<u64, Aspecto>,
    pub(crate) residentes: BTreeMap<u64, BTreeSet<u64>>,
    pub(crate) por_cuenta: BTreeMap<String, Vec<u64>>,
}

impl EstadoMilitar {
    pub fn insertar(&mut self, h: HeroeNucleo) {
        if let Some(Residencia::Asentamiento(plaza)) = h.heroe.residencia {
            self.residentes.entry(plaza as u64).or_default().insert(h.heroe.id);
        }
        let ids = self.por_cuenta.entry(h.cuenta.clone()).or_default();
        if let Err(i) = ids.binary_search(&h.heroe.id) {
            ids.insert(i, h.heroe.id);
        }
        self.heroes.insert(h.heroe.id, h);
    }

    pub fn heroes_de_cuenta(&self, cuenta: &str) -> &[u64] {
        self.por_cuenta.get(cuenta).map_or(&[], Vec::as_slice)
    }

    pub fn mudar(&mut self, id: u64, nueva: Option<Residencia>) {
        let Some(h) = self.heroes.get_mut(&id) else { return };
        if let Some(Residencia::Asentamiento(plaza)) = h.heroe.residencia {
            if let Some(set) = self.residentes.get_mut(&(plaza as u64)) {
                set.remove(&id);
                if set.is_empty() {
                    self.residentes.remove(&(plaza as u64));
                }
            }
        }
        h.heroe.residencia = nueva;
        if let Some(Residencia::Asentamiento(plaza)) = nueva {
            self.residentes.entry(plaza as u64).or_default().insert(id);
        }
    }

    pub fn residentes_de(&self, plaza: u64) -> impl Iterator<Item = &HeroeNucleo> + '_ {
        self.residentes.get(&plaza).into_iter().flatten().filter_map(|id| self.heroes.get(id))
    }

    pub fn nombre_en_uso(&self, nombre: &str) -> bool {
        let buscado = nombre.to_lowercase();
        self.nombres.values().any(|n| n.to_lowercase() == buscado)
    }

    pub fn heroe_por_nombre(&self, nombre: &str) -> Option<u64> {
        let buscado = nombre.to_lowercase();
        self.nombres.iter().find(|(_, n)| n.to_lowercase() == buscado).map(|(&id, _)| id)
    }

    pub fn heroe_de_cuenta(&self, cuenta: &str) -> Option<&HeroeNucleo> {
        self.heroes_de_cuenta(cuenta).iter().filter_map(|id| self.heroes.get(id)).find(|h| !h.sintetico)
    }

    pub(crate) fn soldados_de(&self, participantes: &[u64], ids: &[u64]) -> i64 {
        participantes.iter().filter_map(|h| self.heroes.get(h)).flat_map(|h| h.heroe.escuadras.iter()).filter(|e| ids.contains(&e.id)).map(|e| e.cantidad.max(0)).sum()
    }

    pub fn convocatoria_de(&self, heroe: u64) -> Option<&Convocatoria> {
        self.convocatorias.values().find(|c| c.integrantes.iter().any(|i| i.heroe == heroe))
    }
}

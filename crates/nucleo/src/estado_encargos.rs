use crate::comando::ObjetivoAtaque;
use crate::memoria::Sitio;
use asentamiento::Recurso;
use base::{Instante, Mil};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const CARGOS_DE_ENCARGO: [&str; 7] = ["gobernador", "tesorero", "general", "maestroObras", "maestroCaravanas", "rey", "embajador"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuenoEncargo {
    Ciudad(u64),
    Faccion(u32),
    Cerco(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjetivoEncargo {
    Porte { recurso: Recurso, destino: u64, origen: Option<u64> },
    Material { recurso: Recurso, sitio: Sitio },
    Escolta { caravana: u64 },
    Limpieza { campamento: u64 },
    Guarnicion { sitio: Sitio },
    Ataque { objetivo: ObjetivoAtaque },
    Salida,
    Asalto,
}

impl ObjetivoEncargo {
    pub fn de_carga(&self) -> bool {
        matches!(self, ObjetivoEncargo::Porte { .. } | ObjetivoEncargo::Material { .. })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paga {
    pub monedas: i64,
    pub medallas_heroe: u32,
    pub medallas_unidad: u32,
    pub planos_2: u32,
    pub planos_3: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aceptacion {
    pub avance: i64,
    pub cumplida: bool,
    pub cobrada: bool,
    pub sacado: i64,
    pub desde: Option<Instante>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncargoDeTablon {
    pub dueno: DuenoEncargo,
    pub objetivo: ObjetivoEncargo,
    pub cantidad: i64,
    pub puestos: u32,
    pub hasta: Instante,
    pub paga: Paga,
    pub texto: String,
    pub autor: u64,
    pub cargo: u8,
    pub faccion: u32,
    pub pagadora: u64,
    pub obra: bool,
    pub cerrado: bool,
    pub aceptaciones: BTreeMap<u64, Aceptacion>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cupo {
    pub dia: i64,
    pub heroe: u32,
    pub unidad: u32,
    pub semana: i64,
    pub planos_2: u32,
    pub planos_3: u32,
}

impl Cupo {
    pub(crate) fn en(mut self, dia: i64) -> Self {
        if self.dia != dia {
            (self.dia, self.heroe, self.unidad) = (dia, 0, 0);
        }
        if self.semana != dia.div_euclid(7) {
            (self.semana, self.planos_2, self.planos_3) = (dia.div_euclid(7), 0, 0);
        }
        self
    }

    pub(crate) fn gastado(&self, dia: i64) -> bool {
        (self.dia == dia && (self.heroe, self.unidad) != (0, 0)) || (self.semana == dia.div_euclid(7) && (self.planos_2, self.planos_3) != (0, 0))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiaDeHeroe {
    pub dia: i64,
    pub medallas: u32,
    pub cumplido: bool,
    pub con_participacion: u32,
}

pub const ABASTECER: usize = 0;
pub const MATERIALES: usize = 1;
pub const ESCOLTAR: usize = 2;
pub const CORTAR: usize = 3;
pub const SALIDA: usize = 4;
pub const ASALTO: usize = 5;
pub const TAREAS_DE_CERCO: [&str; 6] = ["abastecer", "materiales", "escolta", "convoy", "salida", "asalto"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilaDeCerco {
    pub puntos: u64,
    pub veces: [u32; 6],
    pub resto: [Mil; 2],
    pub escoltado: Option<i64>,
    pub dia: i64,
    pub rivales: BTreeSet<(u8, u64)>,
    pub asalto: Option<Instante>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoEncargos {
    pub encargos: BTreeMap<u64, EncargoDeTablon>,
    pub cupos: BTreeMap<u64, Cupo>,
    pub sacado: BTreeMap<(u64, u64, Recurso), (Mil, Instante)>,
    pub dias: BTreeMap<u64, DiaDeHeroe>,
    pub sin_ninguno: BTreeMap<u64, Instante>,
    pub prometido: BTreeMap<u64, Cupo>,
    pub cercos: BTreeMap<(u64, bool, u64), FilaDeCerco>,
    pub experiencia: BTreeMap<(bool, u64), (i64, u32)>,
    pub fondos: BTreeMap<u64, i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub plazo_maximo: Instante,
    pub abiertos_ciudad: usize,
    pub abiertos_ciudad_con_sala: usize,
    pub abiertos_faccion: usize,
    pub borradores: usize,
    pub automatico: Instante,
    pub puestos_automaticos: u32,
    pub guarnicion_automatica: i64,
    pub participacion: u64,
    pub experiencia: Mil,
    pub encargos_con_participacion_por_dia: u32,
    pub encargos_con_experiencia_por_dia: u32,
    pub medallas_heroe_por_dia: u32,
    pub planos_3_desde_era: u32,
    pub cupo_por_nivel: Vec<[u32; 4]>,
    pub cerco: ReglasDeCerco,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasDeCerco {
    pub puntos: [u64; 6],
    pub unidad: [Mil; 2],
    pub carga_de_escolta: Mil,
    pub del_mando: usize,
}

impl Reglas {
    pub fn cargar() -> Self {
        let v = asentamiento::datos::bloque_de(crate::participacion::DOC_PARTICIPACION, "ENCARGOS").unwrap_or_else(|e| panic!("{e}"));
        let n = |k: &str| v[k].as_u64().filter(|&n| n > 0).unwrap_or_else(|| panic!("ENCARGOS.{k}"));
        let n32 = |k: &str| u32::try_from(n(k)).unwrap_or_else(|_| panic!("ENCARGOS.{k}"));
        let ms = |k: &str, unidad: i64| i64::from(n32(k)) * unidad;
        let fila = |x: &Value| std::array::from_fn(|i| x[i].as_u64().and_then(|n| u32::try_from(n).ok()).expect("ENCARGOS.cupoPorNivel"));
        let de_cerco = |k: &str| v["cerco"][k].as_u64().filter(|&n| n > 0).unwrap_or_else(|| panic!("ENCARGOS.cerco.{k}"));
        let unidades = |k: &str| i64::try_from(de_cerco(k)).ok().and_then(|n| n.checked_mul(base::UNIDAD)).unwrap_or_else(|| panic!("ENCARGOS.cerco.{k}"));
        let cerco = ReglasDeCerco {
            puntos: TAREAS_DE_CERCO.map(de_cerco),
            unidad: [unidades("trigoPorEntrega"), unidades("materialesPorEntrega")],
            carga_de_escolta: unidades("cargaDeEscolta"),
            del_mando: usize::try_from(de_cerco("delMando")).expect("ENCARGOS.cerco.delMando"),
        };
        Reglas {
            cerco,
            plazo_maximo: ms("plazoMaximoDias", crate::estado::DIA),
            abiertos_ciudad: n32("abiertosCiudad") as usize,
            abiertos_ciudad_con_sala: n32("abiertosCiudadConSala") as usize,
            abiertos_faccion: n32("abiertosFaccion") as usize,
            borradores: n32("borradores") as usize,
            automatico: ms("automaticoHoras", 3_600_000),
            puestos_automaticos: n32("puestosAutomaticos"),
            guarnicion_automatica: ms("guarnicionAutomaticaMinutos", 1),
            participacion: n("participacion"),
            experiencia: ms("experienciaFaccion", base::UNIDAD),
            encargos_con_participacion_por_dia: n32("encargosConParticipacionPorDia"),
            encargos_con_experiencia_por_dia: n32("encargosConExperienciaPorDia"),
            medallas_heroe_por_dia: n32("medallasHeroePorDia"),
            planos_3_desde_era: n32("planosIIIDesdeEra"),
            cupo_por_nivel: v["cupoPorNivel"].as_array().filter(|a| !a.is_empty()).expect("ENCARGOS.cupoPorNivel").iter().map(fila).collect(),
        }
    }
}

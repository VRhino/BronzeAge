use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_columna::{plan_escribir, plan_leer};
use crate::codec_comercio::{carga_escribir, carga_leer};
use crate::estado_comercio::ETIQUETA;
use base::{Instante, Plan, Punto};
use comercio::Carga as Mercancia;
use std::collections::BTreeMap;
use trazado::Eje;

const ETIQUETA_FUNDACION: u64 = 16 * ETIQUETA;
const ETIQUETA_FUNDACION_PENDIENTE: u64 = 28 * ETIQUETA;

pub fn entidad_fundacion(id: u64) -> u64 {
    ETIQUETA_FUNDACION | id
}

pub fn es_entidad_fundacion(entidad: u64) -> bool {
    entidad & !(ETIQUETA - 1) == ETIQUETA_FUNDACION
}

pub fn entidad_fundacion_pendiente(columna: u64) -> u64 {
    ETIQUETA_FUNDACION_PENDIENTE | columna
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origen {
    Plaza(u64),
    Campamento(u32),
    Ninguno,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Situacion {
    Disponible,
    Adjunta(u64),
    Retornando(Plan),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanaFundacion {
    pub id: u64,
    pub faccion: Option<u32>,
    pub titular: u64,
    pub origen: Origen,
    pub posicion: Punto,
    pub contenido: Mercancia,
    pub aportes: BTreeMap<u64, Mercancia>,
    pub situacion: Situacion,
    pub caduca_en: Option<Instante>,
}

impl CaravanaFundacion {
    pub fn posicion_en(&self, t: Instante) -> Punto {
        match &self.situacion {
            Situacion::Retornando(plan) => plan.posicion_en(t).unwrap_or(self.posicion),
            _ => self.posicion,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FundacionPendiente {
    pub vence: Instante,
    pub calle: Option<Eje>,
    pub preguntas: BTreeMap<u64, Option<bool>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoFundacion {
    pub caravanas: BTreeMap<u64, CaravanaFundacion>,
    pub pendientes: BTreeMap<u64, FundacionPendiente>,
    pub fondos: BTreeMap<u32, BTreeMap<u64, Mercancia>>,
}

impl EstadoFundacion {
    pub fn de_columna(&self, ejercito: u64) -> Option<u64> {
        self.caravanas.values().find(|c| c.situacion == Situacion::Adjunta(ejercito)).map(|c| c.id)
    }
}

fn mercancias_escribir(w: &mut Escritor, m: &BTreeMap<u64, Mercancia>) {
    w.u64(m.len() as u64);
    for (&h, c) in m {
        w.u64(h);
        carga_escribir(w, c);
    }
}

fn mercancias_leer(r: &mut Lector) -> Result<BTreeMap<u64, Mercancia>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| Ok((r.u64()?, carga_leer(r)?))).collect()
}

pub(crate) fn calle_escribir(w: &mut Escritor, calle: Option<Eje>) {
    w.u8(match calle {
        None => 0,
        Some(Eje::NorteSur) => 1,
        Some(Eje::EsteOeste) => 2,
    });
}

pub(crate) fn calle_leer(r: &mut Lector) -> Result<Option<Eje>, ErrorFormato> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(Eje::NorteSur),
        2 => Some(Eje::EsteOeste),
        _ => return Err(ErrorFormato("eje de calle mayor desconocido")),
    })
}

pub(crate) fn escribir(w: &mut Escritor, f: &EstadoFundacion) {
    w.u64(f.caravanas.len() as u64);
    for c in f.caravanas.values() {
        w.u64(c.id);
        w.opt_u64(c.faccion.map(u64::from));
        w.u64(c.titular);
        match c.origen {
            Origen::Plaza(a) => {
                w.u8(0);
                w.u64(a);
            }
            Origen::Campamento(k) => {
                w.u8(1);
                w.u32(k);
            }
            Origen::Ninguno => w.u8(2),
        }
        w.punto(c.posicion);
        carga_escribir(w, &c.contenido);
        mercancias_escribir(w, &c.aportes);
        match &c.situacion {
            Situacion::Disponible => w.u8(0),
            Situacion::Adjunta(e) => {
                w.u8(1);
                w.u64(*e);
            }
            Situacion::Retornando(plan) => {
                w.u8(2);
                plan_escribir(w, plan);
            }
        }
        w.opt_i64(c.caduca_en);
    }
    w.u64(f.fondos.len() as u64);
    for (&k, m) in &f.fondos {
        w.u32(k);
        mercancias_escribir(w, m);
    }
    w.u64(f.pendientes.len() as u64);
    for (&columna, p) in &f.pendientes {
        w.u64(columna);
        w.i64(p.vence);
        calle_escribir(w, p.calle);
        w.u64(p.preguntas.len() as u64);
        for (&h, &respuesta) in &p.preguntas {
            w.u64(h);
            match respuesta {
                None => w.u8(0),
                Some(false) => w.u8(1),
                Some(true) => w.u8(2),
            }
        }
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoFundacion, ErrorFormato> {
    let mut f = EstadoFundacion::default();
    for _ in 0..r.cuenta()? {
        let id = r.u64()?;
        let faccion = r.opt_u64()?.map(u32::try_from).transpose().map_err(|_| ErrorFormato("Facción fuera de rango"))?;
        let titular = r.u64()?;
        let origen = match r.u8()? {
            0 => Origen::Plaza(r.u64()?),
            1 => Origen::Campamento(r.u32()?),
            2 => Origen::Ninguno,
            _ => return Err(ErrorFormato("origen de Caravana de Fundación desconocido")),
        };
        let (posicion, contenido, aportes) = (r.punto()?, carga_leer(r)?, mercancias_leer(r)?);
        let situacion = match r.u8()? {
            0 => Situacion::Disponible,
            1 => Situacion::Adjunta(r.u64()?),
            2 => Situacion::Retornando(plan_leer(r)?),
            _ => return Err(ErrorFormato("situación de Caravana de Fundación desconocida")),
        };
        let caduca_en = r.opt_i64()?;
        f.caravanas.insert(id, CaravanaFundacion { id, faccion, titular, origen, posicion, contenido, aportes, situacion, caduca_en });
    }
    for _ in 0..r.cuenta()? {
        let k = r.u32()?;
        f.fondos.insert(k, mercancias_leer(r)?);
    }
    for _ in 0..r.cuenta()? {
        let (columna, vence, calle) = (r.u64()?, r.i64()?, calle_leer(r)?);
        let preguntas = (0..r.cuenta()?)
            .map(|_| {
                let h = r.u64()?;
                let respuesta = match r.u8()? {
                    0 => None,
                    1 => Some(false),
                    2 => Some(true),
                    _ => return Err(ErrorFormato("respuesta de mudanza desconocida")),
                };
                Ok((h, respuesta))
            })
            .collect::<Result<_, ErrorFormato>>()?;
        f.pendientes.insert(columna, FundacionPendiente { vence, calle, preguntas });
    }
    Ok(f)
}

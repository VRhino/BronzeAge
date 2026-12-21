use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{tipo_a_u8, tipo_de_u8};
use crate::codec_militar::{contenido_escribir, contenido_leer};
use asentamiento::catalogo::Tipo;
use base::{Instante, Mil, Punto};
use militar::inspeccion::Contenido;
use std::collections::BTreeMap;
use vision::Mascara;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sitio {
    Plaza(u64),
    Pueblo(u64),
    Avanzada(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoSitio {
    Activo,
    EnObra,
    EnRuinas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatosSitio {
    pub faccion: u32,
    pub posicion: Punto,
    pub nivel: u32,
    pub radio: Mil,
    pub estado: EstadoSitio,
    pub nombre: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ficha {
    pub datos: DatosSitio,
    pub conocido_en: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vigia {
    pub desde: Instante,
    pub radio: Mil,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrigenIntel {
    Plaza(u64),
    Campamento(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mirada {
    pub id: u64,
    pub faccion: u32,
    pub origen: OrigenIntel,
    pub centro: Punto,
    pub radio: Mil,
    pub comprada_en: Instante,
    pub expira_en: Instante,
    pub libre_en: Instante,
}

impl Mirada {
    pub fn activa(&self, t: Instante) -> bool {
        self.expira_en > t
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TipoInformeRegion {
    Plazas,
    Ordenes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TipoRumor {
    VetasEstano,
}

pub(crate) fn tipo_rumor_leer(r: &mut Lector) -> Result<TipoRumor, ErrorFormato> {
    match r.u8()? {
        0 => Ok(TipoRumor::VetasEstano),
        _ => Err(ErrorFormato("tipo de rumor desconocido")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdificioVisto {
    pub tipo: Tipo,
    pub en_obra: bool,
    pub nivel_interno: u8,
    pub sitio: Option<Punto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InformeDePlaza {
    pub nivel: u32,
    pub posicion: Punto,
    pub conocido_en: Instante,
    pub edificios: Vec<EdificioVisto>,
    pub defensa: Contenido,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Memoria {
    pub rejilla: Option<(usize, usize, Mil)>,
    pub exploracion: BTreeMap<u32, Mascara>,
    pub personal: BTreeMap<u64, Mascara>,
    pub fichas: BTreeMap<u32, BTreeMap<Sitio, Ficha>>,
    pub vigias: BTreeMap<u64, Vigia>,
    pub sitios: BTreeMap<Sitio, Instante>,
    pub miradas: Vec<Mirada>,
    pub informes: BTreeMap<u32, BTreeMap<u64, InformeDePlaza>>,
    pub informes_region: BTreeMap<(u32, u8, TipoInformeRegion), Instante>,
}

impl Memoria {
    pub fn vacia(&self) -> Option<Mascara> {
        self.rejilla.map(|(c, f, t)| Mascara::nueva(c, f, t))
    }
}

fn sitio_escribir(w: &mut Escritor, s: Sitio) {
    let (clase, id) = match s {
        Sitio::Plaza(id) => (0, id),
        Sitio::Pueblo(id) => (1, id),
        Sitio::Avanzada(id) => (2, id),
    };
    w.u8(clase);
    w.u64(id);
}

fn sitio_leer(r: &mut Lector) -> Result<Sitio, ErrorFormato> {
    let (clase, id) = (r.u8()?, r.u64()?);
    Ok(match clase {
        0 => Sitio::Plaza(id),
        1 => Sitio::Pueblo(id),
        2 => Sitio::Avanzada(id),
        _ => return Err(ErrorFormato("sitio de una ficha desconocido")),
    })
}

pub(crate) fn tipo_informe_region_leer(r: &mut Lector) -> Result<TipoInformeRegion, ErrorFormato> {
    match r.u8()? {
        0 => Ok(TipoInformeRegion::Plazas),
        1 => Ok(TipoInformeRegion::Ordenes),
        _ => Err(ErrorFormato("tipo de informe de región desconocido")),
    }
}

pub(crate) fn escribir(w: &mut Escritor, m: &Memoria) {
    let Memoria { rejilla, exploracion, personal, fichas, vigias, sitios, miradas, informes, informes_region } = m;
    w.bool(rejilla.is_some());
    let (c, f, t) = rejilla.unwrap_or_default();
    w.u64(c as u64);
    w.u64(f as u64);
    w.i64(t);
    w.u64(exploracion.len() as u64);
    for (&faccion, mascara) in exploracion {
        w.u32(faccion);
        w.bytes(mascara.bytes());
    }
    w.u64(personal.len() as u64);
    for (&heroe, mascara) in personal {
        w.u64(heroe);
        w.bytes(mascara.bytes());
    }
    w.u64(fichas.len() as u64);
    for (&faccion, de) in fichas {
        w.u32(faccion);
        w.u64(de.len() as u64);
        for (&s, ficha) in de {
            sitio_escribir(w, s);
            let Ficha { datos: DatosSitio { faccion, posicion, nivel, radio, estado, nombre }, conocido_en } = ficha;
            w.u32(*faccion);
            w.punto(*posicion);
            w.u32(*nivel);
            w.i64(*radio);
            w.u8(*estado as u8);
            w.texto(nombre);
            w.i64(*conocido_en);
        }
    }
    w.u64(vigias.len() as u64);
    for (&columna, v) in vigias {
        w.u64(columna);
        w.i64(v.desde);
        w.i64(v.radio);
    }
    w.u64(sitios.len() as u64);
    for (&s, &desde) in sitios {
        sitio_escribir(w, s);
        w.i64(desde);
    }
    w.u64(miradas.len() as u64);
    for &Mirada { id, faccion, origen, centro, radio, comprada_en, expira_en, libre_en } in miradas {
        w.u64(id);
        w.u32(faccion);
        match origen {
            OrigenIntel::Plaza(a) => {
                w.u8(0);
                w.u64(a);
            }
            OrigenIntel::Campamento(c) => {
                w.u8(1);
                w.u32(c);
            }
        }
        w.punto(centro);
        [radio, comprada_en, expira_en, libre_en].into_iter().for_each(|x| w.i64(x));
    }
    w.u64(informes.len() as u64);
    for (&faccion, de) in informes {
        w.u32(faccion);
        w.u64(de.len() as u64);
        for (&plaza, InformeDePlaza { nivel, posicion, conocido_en, edificios, defensa }) in de {
            w.u64(plaza);
            w.u32(*nivel);
            w.punto(*posicion);
            w.i64(*conocido_en);
            w.u64(edificios.len() as u64);
            for &EdificioVisto { tipo, en_obra, nivel_interno, sitio } in edificios {
                w.u8(tipo_a_u8(tipo));
                w.bool(en_obra);
                w.u8(nivel_interno);
                w.bool(sitio.is_some());
                w.punto(sitio.unwrap_or(Punto::new(0, 0)));
            }
            contenido_escribir(w, defensa);
        }
    }
    w.u64(informes_region.len() as u64);
    for (&(faccion, region, tipo), &comprado_en) in informes_region {
        w.u32(faccion);
        w.u8(region);
        w.u8(tipo as u8);
        w.i64(comprado_en);
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<Memoria, ErrorFormato> {
    let hay = r.bool()?;
    let (c, f, t) = (r.u64()? as usize, r.u64()? as usize, r.i64()?);
    if hay && t <= 0 {
        return Err(ErrorFormato("rejilla de la niebla con celdas de lado no positivo"));
    }
    let rejilla = hay.then_some((c, f, t));
    let mascara = |r: &mut Lector| -> Result<Mascara, ErrorFormato> {
        let bytes = r.bytes()?;
        Ok(Mascara::desde_bytes(c, f, t.max(1), bytes))
    };
    let mut m = Memoria { rejilla, ..Memoria::default() };
    for _ in 0..r.cuenta()? {
        let faccion = r.u32()?;
        m.exploracion.insert(faccion, mascara(r)?);
    }
    for _ in 0..r.cuenta()? {
        let heroe = r.u64()?;
        m.personal.insert(heroe, mascara(r)?);
    }
    for _ in 0..r.cuenta()? {
        let faccion = r.u32()?;
        let de = m.fichas.entry(faccion).or_default();
        for _ in 0..r.cuenta()? {
            let s = sitio_leer(r)?;
            let (faccion, posicion, nivel, radio) = (r.u32()?, r.punto()?, r.u32()?, r.i64()?);
            let estado = match r.u8()? {
                0 => EstadoSitio::Activo,
                1 => EstadoSitio::EnObra,
                2 => EstadoSitio::EnRuinas,
                _ => return Err(ErrorFormato("estado de una ficha desconocido")),
            };
            let datos = DatosSitio { faccion, posicion, nivel, radio, estado, nombre: r.texto()? };
            de.insert(s, Ficha { datos, conocido_en: r.i64()? });
        }
    }
    for _ in 0..r.cuenta()? {
        let columna = r.u64()?;
        m.vigias.insert(columna, Vigia { desde: r.i64()?, radio: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        let s = sitio_leer(r)?;
        m.sitios.insert(s, r.i64()?);
    }
    for _ in 0..r.cuenta()? {
        let (id, faccion) = (r.u64()?, r.u32()?);
        let origen = match r.u8()? {
            0 => OrigenIntel::Plaza(r.u64()?),
            1 => OrigenIntel::Campamento(r.u32()?),
            _ => return Err(ErrorFormato("origen de una Mirada desconocido")),
        };
        m.miradas.push(Mirada { id, faccion, origen, centro: r.punto()?, radio: r.i64()?, comprada_en: r.i64()?, expira_en: r.i64()?, libre_en: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        let faccion = r.u32()?;
        let de = m.informes.entry(faccion).or_default();
        for _ in 0..r.cuenta()? {
            let (plaza, nivel, posicion, conocido_en) = (r.u64()?, r.u32()?, r.punto()?, r.i64()?);
            let mut edificios = Vec::new();
            for _ in 0..r.cuenta()? {
                let (tipo, en_obra, nivel_interno, hay) = (tipo_de_u8(r.u8()?)?, r.bool()?, r.u8()?, r.bool()?);
                let sitio = r.punto()?;
                edificios.push(EdificioVisto { tipo, en_obra, nivel_interno, sitio: hay.then_some(sitio) });
            }
            de.insert(plaza, InformeDePlaza { nivel, posicion, conocido_en, edificios, defensa: contenido_leer(r)? });
        }
    }
    for _ in 0..r.cuenta()? {
        let (faccion, region) = (r.u32()?, r.u8()?);
        m.informes_region.insert((faccion, region, tipo_informe_region_leer(r)?), r.i64()?);
    }
    Ok(m)
}

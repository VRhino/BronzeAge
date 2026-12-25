use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{recurso_a_u8, recurso_de_u8};
use politica::faccion::{Admision, Derrota, Faccion, Facciones, Marca};
use politica::propuestas::{Clase, Pacto, Propuesta, Propuestas};
use politica::relaciones::{EstadoRelacion, RelacionPolitica, Relaciones, TipoRelacion, Tributo};
use politica::sigilo::Sigilo;
use politica::titulos::{Titulo, TituloId};
use politica::Politica;

fn ids_escribir(w: &mut Escritor, v: &[u64]) {
    w.u64(v.len() as u64);
    v.iter().for_each(|&x| w.u64(x));
}

fn ids_leer(r: &mut Lector) -> Result<Vec<u64>, ErrorFormato> {
    (0..r.cuenta()?).map(|_| r.u64()).collect()
}

fn opt_u32_leer(r: &mut Lector) -> Result<Option<u32>, ErrorFormato> {
    r.opt_u64()?.map(|x| u32::try_from(x).map_err(|_| ErrorFormato("id de Facción fuera de rango"))).transpose()
}

pub(crate) fn admision_a_u8(a: Admision) -> u8 {
    a as u8
}

pub(crate) fn admision_de_u8(x: u8) -> Result<Admision, ErrorFormato> {
    [Admision::ConPermiso, Admision::Abierta, Admision::Cerrada].get(usize::from(x)).copied().ok_or(ErrorFormato("puerta de Facción desconocida"))
}

pub(crate) fn sigilo_escribir(w: &mut Escritor, s: &Sigilo) {
    let Sigilo { forma, campo, emblema, color_primario, color_secundario, color_emblema, orla, color_orla } = s;
    [forma, campo, emblema, color_primario, color_secundario, color_emblema, orla, color_orla].into_iter().for_each(|x| w.texto(x));
}

pub(crate) fn sigilo_leer(r: &mut Lector) -> Result<Sigilo, ErrorFormato> {
    Ok(Sigilo {
        forma: r.texto()?,
        campo: r.texto()?,
        emblema: r.texto()?,
        color_primario: r.texto()?,
        color_secundario: r.texto()?,
        color_emblema: r.texto()?,
        orla: r.texto()?,
        color_orla: r.texto()?,
    })
}

fn faccion_escribir(w: &mut Escritor, f: &Faccion) {
    let Faccion { id, nombre, sigilo, rey, embajador, capital_designada_en, experiencia, ciudadanos, solicitudes, derrota, admite_otras_en_ataques, marcas, prestigio, reclutas, admision, busca } = f;
    w.u32(*id);
    w.texto(nombre);
    sigilo_escribir(w, sigilo);
    w.opt_u64(*rey);
    w.opt_u64(*embajador);
    w.opt_i64(*capital_designada_en);
    w.i64(*experiencia);
    ids_escribir(w, ciudadanos);
    ids_escribir(w, solicitudes);
    match derrota {
        None => w.u8(0),
        Some(Derrota::Por(g)) => {
            w.u8(1);
            w.u32(*g);
        }
        Some(Derrota::Colapso) => w.u8(2),
    }
    w.bool(*admite_otras_en_ataques);
    w.u64(marcas.len() as u64);
    for (&h, m) in marcas {
        w.u64(h);
        w.u8(match m {
            Marca::Temporal => 0,
            Marca::Permanente => 1,
            Marca::Sequito => 2,
        });
    }
    w.i64(*prestigio);
    ids_escribir(w, &reclutas.iter().copied().collect::<Vec<_>>());
    w.u8(admision_a_u8(*admision));
    w.texto(busca);
}

fn faccion_leer(r: &mut Lector) -> Result<Faccion, ErrorFormato> {
    Ok(Faccion {
        id: r.u32()?,
        nombre: r.texto()?,
        sigilo: sigilo_leer(r)?,
        rey: r.opt_u64()?,
        embajador: r.opt_u64()?,
        capital_designada_en: r.opt_i64()?,
        experiencia: r.i64()?,
        ciudadanos: ids_leer(r)?,
        solicitudes: ids_leer(r)?,
        derrota: match r.u8()? {
            0 => None,
            1 => Some(Derrota::Por(r.u32()?)),
            2 => Some(Derrota::Colapso),
            _ => return Err(ErrorFormato("derrota de una Facción desconocida")),
        },
        admite_otras_en_ataques: r.bool()?,
        marcas: marcas_leer(r)?,
        prestigio: r.i64()?,
        reclutas: ids_leer(r)?.into_iter().collect(),
        admision: admision_de_u8(r.u8()?)?,
        busca: r.texto()?,
    })
}

fn marcas_leer(r: &mut Lector) -> Result<std::collections::BTreeMap<u64, Marca>, ErrorFormato> {
    (0..r.cuenta()?)
        .map(|_| {
            let h = r.u64()?;
            let m = match r.u8()? {
                0 => Marca::Temporal,
                1 => Marca::Permanente,
                2 => Marca::Sequito,
                _ => return Err(ErrorFormato("marca de ciudadanía desconocida")),
            };
            Ok((h, m))
        })
        .collect()
}

fn tributo_escribir(w: &mut Escritor, t: &Option<Tributo>) {
    w.bool(t.is_some());
    if let Some(Tributo { recurso, cantidad_por_minuto }) = t {
        w.u8(recurso_a_u8(*recurso));
        w.i64(*cantidad_por_minuto);
    }
}

fn tributo_leer(r: &mut Lector) -> Result<Option<Tributo>, ErrorFormato> {
    if !r.bool()? {
        return Ok(None);
    }
    Ok(Some(Tributo { recurso: recurso_de_u8(r.u8()?)?, cantidad_por_minuto: r.i64()? }))
}

fn relacion_escribir(w: &mut Escritor, x: &RelacionPolitica) {
    let RelacionPolitica { id, tipo, a, b, tributo, creada_en, estado, rota_por, rota_en, paz_propuesta_por, sin_rebelion_hasta } = x;
    w.u64(*id);
    w.u8(match tipo {
        TipoRelacion::Vasallaje => 0,
        TipoRelacion::Alianza => 1,
        TipoRelacion::Guerra => 2,
    });
    w.u32(*a);
    w.u32(*b);
    tributo_escribir(w, tributo);
    w.i64(*creada_en);
    w.u8(match estado {
        EstadoRelacion::Activa => 0,
        EstadoRelacion::Rota => 1,
    });
    w.opt_u64(rota_por.map(u64::from));
    w.opt_i64(*rota_en);
    w.opt_u64(paz_propuesta_por.map(u64::from));
    w.opt_i64(*sin_rebelion_hasta);
}

fn relacion_leer(r: &mut Lector) -> Result<RelacionPolitica, ErrorFormato> {
    Ok(RelacionPolitica {
        id: r.u64()?,
        tipo: match r.u8()? {
            0 => TipoRelacion::Vasallaje,
            1 => TipoRelacion::Alianza,
            2 => TipoRelacion::Guerra,
            _ => return Err(ErrorFormato("tipo de relación desconocido")),
        },
        a: r.u32()?,
        b: r.u32()?,
        tributo: tributo_leer(r)?,
        creada_en: r.i64()?,
        estado: match r.u8()? {
            0 => EstadoRelacion::Activa,
            1 => EstadoRelacion::Rota,
            _ => return Err(ErrorFormato("estado de relación desconocido")),
        },
        rota_por: opt_u32_leer(r)?,
        rota_en: r.opt_i64()?,
        paz_propuesta_por: opt_u32_leer(r)?,
        sin_rebelion_hasta: r.opt_i64()?,
    })
}

fn propuesta_escribir(w: &mut Escritor, p: &Propuesta) {
    let Propuesta { id, clase, propuesta_por, creada_en, expira_en } = p;
    w.u64(*id);
    match clase {
        Clase::Relacion { pacto, a, b, tributo } => {
            w.u8(0);
            w.u8(match pacto {
                Pacto::Alianza => 0,
                Pacto::Vasallaje => 1,
            });
            w.u32(*a);
            w.u32(*b);
            tributo_escribir(w, tributo);
        }
        Clase::Comercio { a, b } => {
            w.u8(3);
            w.u32(*a);
            w.u32(*b);
        }
        Clase::Anexion { absorbente, absorbida } => {
            w.u8(1);
            w.u32(*absorbente);
            w.u32(*absorbida);
        }
        Clase::Fusion { a, b, nombre, rey } => {
            w.u8(2);
            w.u32(*a);
            w.u32(*b);
            w.texto(nombre);
            w.u64(*rey);
        }
    }
    w.u64(*propuesta_por);
    w.i64(*creada_en);
    w.i64(*expira_en);
}

fn propuesta_leer(r: &mut Lector) -> Result<Propuesta, ErrorFormato> {
    let id = r.u64()?;
    let clase = match r.u8()? {
        0 => {
            let pacto = match r.u8()? {
                0 => Pacto::Alianza,
                1 => Pacto::Vasallaje,
                _ => return Err(ErrorFormato("pacto de una propuesta desconocido")),
            };
            Clase::Relacion { pacto, a: r.u32()?, b: r.u32()?, tributo: tributo_leer(r)? }
        }
        1 => Clase::Anexion { absorbente: r.u32()?, absorbida: r.u32()? },
        2 => Clase::Fusion { a: r.u32()?, b: r.u32()?, nombre: r.texto()?, rey: r.u64()? },
        3 => Clase::Comercio { a: r.u32()?, b: r.u32()? },
        _ => return Err(ErrorFormato("clase de propuesta desconocida")),
    };
    Ok(Propuesta { id, clase, propuesta_por: r.u64()?, creada_en: r.i64()?, expira_en: r.i64()? })
}

pub(crate) fn escribir(w: &mut Escritor, p: &Politica) {
    let Politica { facciones, relaciones, propuestas, titulos, mayor_desaparecida } = p;
    w.u64(facciones.iter().count() as u64);
    facciones.iter().for_each(|f| faccion_escribir(w, f));
    w.u64(facciones.salidas().len() as u64);
    for (&h, &t) in facciones.salidas() {
        w.u64(h);
        w.i64(t);
    }
    w.u64(relaciones.iter().count() as u64);
    relaciones.iter().for_each(|x| relacion_escribir(w, x));
    w.u64(relaciones.acuerdos().count() as u64);
    for (a, b, desde) in relaciones.acuerdos() {
        w.u32(a);
        w.u32(b);
        w.i64(desde);
    }
    w.u64(propuestas.iter().count() as u64);
    propuestas.iter().for_each(|x| propuesta_escribir(w, x));
    w.u64(titulos.len() as u64);
    for &Titulo { id, poseedor, valor } in titulos {
        w.u8(id.indice() as u8);
        w.u32(poseedor);
        w.i64(valor);
    }
    w.u32(*mayor_desaparecida);
}

pub(crate) fn leer(r: &mut Lector) -> Result<Politica, ErrorFormato> {
    let facciones: Vec<Faccion> = (0..r.cuenta()?).map(|_| faccion_leer(r)).collect::<Result<_, _>>()?;
    let salidas = (0..r.cuenta()?).map(|_| Ok((r.u64()?, r.i64()?))).collect::<Result<_, ErrorFormato>>()?;
    let relaciones: Vec<RelacionPolitica> = (0..r.cuenta()?).map(|_| relacion_leer(r)).collect::<Result<_, _>>()?;
    let acuerdos: Vec<(u32, u32, i64)> = (0..r.cuenta()?).map(|_| Ok((r.u32()?, r.u32()?, r.i64()?))).collect::<Result<_, ErrorFormato>>()?;
    let propuestas: Vec<Propuesta> = (0..r.cuenta()?).map(|_| propuesta_leer(r)).collect::<Result<_, _>>()?;
    let titulos = (0..r.cuenta()?)
        .map(|_| Ok(Titulo { id: TituloId::de_indice(u64::from(r.u8()?)).ok_or(ErrorFormato("título desconocido"))?, poseedor: r.u32()?, valor: r.i64()? }))
        .collect::<Result<_, ErrorFormato>>()?;
    let mut relaciones = Relaciones::desde(relaciones);
    acuerdos.into_iter().for_each(|(a, b, desde)| relaciones.firmar_acuerdo(a, b, desde));
    Ok(Politica { facciones: Facciones::desde(facciones, salidas), relaciones, propuestas: Propuestas::desde(propuestas), titulos, mayor_desaparecida: r.u32()? })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use asentamiento::Recurso;

    #[test]
    fn la_politica_da_la_vuelta_entera() {
        let reglas = politica::Reglas::default();
        let mut fs = Facciones::default();
        fs.crear(&reglas, 1, 10, "Micenas", None).unwrap();
        fs.otorgar(1, 11).unwrap();
        fs.asignar_embajador(1, 11).unwrap();
        fs.otorgar_marcado(1, 12, Marca::Temporal).unwrap();
        fs.otorgar_marcado(1, 13, Marca::Permanente).unwrap();
        fs.otorgar_marcado(1, 14, Marca::Sequito).unwrap();
        let mut con_recluta = fs.get(1).unwrap().clone();
        con_recluta.reclutas.insert(11);
        fs.insertar(con_recluta);
        fs.crear(&reglas, 2, 20, "Troya", None).unwrap();
        fs.solicitar(&reglas, 2, 30, false, 0).unwrap();
        fs.registrar_derrota(2, Some(1));
        fs.crear_vacia(&reglas, 3);
        fs.registrar_derrota(3, None);
        fs.otorgar(3, 40).unwrap();
        fs.dejar(40, 77, false).unwrap();
        let tributo = Some(Tributo { recurso: Recurso::Trigo, cantidad_por_minuto: 2_500 });
        let mut relaciones = Relaciones::desde([
            RelacionPolitica { id: 50, tipo: TipoRelacion::Vasallaje, a: 1, b: 2, tributo, creada_en: 9, estado: EstadoRelacion::Activa, rota_por: None, rota_en: None, paz_propuesta_por: None, sin_rebelion_hasta: Some(20) },
            RelacionPolitica { id: 51, tipo: TipoRelacion::Alianza, a: 1, b: 3, tributo: None, creada_en: 9, estado: EstadoRelacion::Rota, rota_por: Some(3), rota_en: Some(12), paz_propuesta_por: Some(1), sin_rebelion_hasta: None },
        ]);
        relaciones.firmar_acuerdo(3, 2, 33);
        let propuestas = Propuestas::desde([
            Propuesta { id: 60, clase: Clase::Relacion { pacto: Pacto::Alianza, a: 2, b: 3, tributo }, propuesta_por: 20, creada_en: 1, expira_en: 2 },
            Propuesta { id: 61, clase: Clase::Anexion { absorbente: 1, absorbida: 2 }, propuesta_por: 10, creada_en: 1, expira_en: 2 },
            Propuesta { id: 62, clase: Clase::Fusion { a: 1, b: 3, nombre: "Argos".into(), rey: 10 }, propuesta_por: 10, creada_en: 1, expira_en: 2 },
            Propuesta { id: 63, clase: Clase::Comercio { a: 1, b: 2 }, propuesta_por: 10, creada_en: 1, expira_en: 2 },
        ]);
        let titulos = vec![Titulo { id: TituloId::FaccionMasGrande, poseedor: 1, valor: 3 }, Titulo { id: TituloId::GranRey, poseedor: 2, valor: 1 }];
        let p = Politica { facciones: fs, relaciones, propuestas, titulos, mayor_desaparecida: 7 };
        let mut w = Escritor::default();
        escribir(&mut w, &p);
        let mut r = Lector::nuevo(&w.0);
        assert_eq!(leer(&mut r).unwrap(), p);
        r.fin().unwrap();
    }
}

use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_economia::{recurso_a_u8, recurso_de_u8};
use crate::comando::{objetivo_de_ataque_escribir, objetivo_de_ataque_leer};
use crate::estado_encargos::{Aceptacion, Cupo, DiaDeHeroe, DuenoEncargo, EncargoDeTablon, EstadoEncargos, ObjetivoEncargo, FilaDeCerco, Paga};
use crate::memoria::Sitio;
use std::collections::BTreeMap;

pub(crate) fn escribir_dueno_de_encargo(w: &mut Escritor, d: DuenoEncargo) {
    let (tag, id) = match d {
        DuenoEncargo::Ciudad(x) => (0, x),
        DuenoEncargo::Faccion(x) => (1, u64::from(x)),
        DuenoEncargo::Cerco(x) => (2, x),
    };
    w.u8(tag);
    w.u64(id);
}

pub(crate) fn leer_dueno_de_encargo(r: &mut Lector) -> Result<DuenoEncargo, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => DuenoEncargo::Ciudad(id),
        1 => DuenoEncargo::Faccion(u32::try_from(id).map_err(|_| ErrorFormato("Facción fuera de rango"))?),
        2 => DuenoEncargo::Cerco(id),
        _ => return Err(ErrorFormato("dueño de encargo desconocido")),
    })
}

fn escribir_sitio(w: &mut Escritor, s: Sitio) {
    let (tag, id) = match s {
        Sitio::Plaza(x) => (0, x),
        Sitio::Pueblo(x) => (1, x),
        Sitio::Avanzada(x) => (2, x),
    };
    w.u8(tag);
    w.u64(id);
}

fn leer_sitio(r: &mut Lector) -> Result<Sitio, ErrorFormato> {
    let (tag, id) = (r.u8()?, r.u64()?);
    Ok(match tag {
        0 => Sitio::Plaza(id),
        1 => Sitio::Pueblo(id),
        2 => Sitio::Avanzada(id),
        _ => return Err(ErrorFormato("sitio de encargo desconocido")),
    })
}

pub(crate) fn escribir_objetivo_de_encargo(w: &mut Escritor, o: &ObjetivoEncargo) {
    match *o {
        ObjetivoEncargo::Porte { recurso, destino, origen } => {
            w.u8(0);
            w.u8(recurso_a_u8(recurso));
            w.u64(destino);
            w.opt_u64(origen);
        }
        ObjetivoEncargo::Material { recurso, sitio } => {
            w.u8(1);
            w.u8(recurso_a_u8(recurso));
            escribir_sitio(w, sitio);
        }
        ObjetivoEncargo::Escolta { caravana } => {
            w.u8(2);
            w.u64(caravana);
        }
        ObjetivoEncargo::Limpieza { campamento } => {
            w.u8(3);
            w.u64(campamento);
        }
        ObjetivoEncargo::Guarnicion { sitio } => {
            w.u8(4);
            escribir_sitio(w, sitio);
        }
        ObjetivoEncargo::Ataque { objetivo } => {
            w.u8(5);
            objetivo_de_ataque_escribir(w, &objetivo);
        }
        ObjetivoEncargo::Salida => w.u8(6),
        ObjetivoEncargo::Asalto => w.u8(7),
    }
}

pub(crate) fn leer_objetivo_de_encargo(r: &mut Lector) -> Result<ObjetivoEncargo, ErrorFormato> {
    Ok(match r.u8()? {
        0 => ObjetivoEncargo::Porte { recurso: recurso_de_u8(r.u8()?)?, destino: r.u64()?, origen: r.opt_u64()? },
        1 => ObjetivoEncargo::Material { recurso: recurso_de_u8(r.u8()?)?, sitio: leer_sitio(r)? },
        2 => ObjetivoEncargo::Escolta { caravana: r.u64()? },
        3 => ObjetivoEncargo::Limpieza { campamento: r.u64()? },
        4 => ObjetivoEncargo::Guarnicion { sitio: leer_sitio(r)? },
        5 => ObjetivoEncargo::Ataque { objetivo: objetivo_de_ataque_leer(r)? },
        6 => ObjetivoEncargo::Salida,
        7 => ObjetivoEncargo::Asalto,
        _ => return Err(ErrorFormato("objetivo de encargo desconocido")),
    })
}

pub(crate) fn escribir_paga(w: &mut Escritor, p: Paga) {
    w.i64(p.monedas);
    for n in [p.medallas_heroe, p.medallas_unidad, p.planos_2, p.planos_3] {
        w.u32(n);
    }
}

pub(crate) fn leer_paga(r: &mut Lector) -> Result<Paga, ErrorFormato> {
    Ok(Paga { monedas: r.i64()?, medallas_heroe: r.u32()?, medallas_unidad: r.u32()?, planos_2: r.u32()?, planos_3: r.u32()? })
}

pub(crate) fn escribir(w: &mut Escritor, e: &EstadoEncargos) {
    w.u64(e.encargos.len() as u64);
    for (&id, x) in &e.encargos {
        w.u64(id);
        escribir_dueno_de_encargo(w, x.dueno);
        escribir_objetivo_de_encargo(w, &x.objetivo);
        w.i64(x.cantidad);
        w.u32(x.puestos);
        w.i64(x.hasta);
        escribir_paga(w, x.paga);
        w.texto(&x.texto);
        w.u64(x.autor);
        w.u8(x.cargo);
        w.u32(x.faccion);
        w.u64(x.pagadora);
        w.bool(x.obra);
        w.bool(x.cerrado);
        w.u64(x.aceptaciones.len() as u64);
        for (&heroe, a) in &x.aceptaciones {
            w.u64(heroe);
            w.i64(a.avance);
            w.bool(a.cumplida);
            w.bool(a.cobrada);
            w.i64(a.sacado);
            w.opt_i64(a.desde);
        }
    }
    escribir_cupos(w, &e.cupos);
    w.u64(e.sacado.len() as u64);
    for (&(heroe, ciudad, recurso), &(n, hasta)) in &e.sacado {
        w.u64(heroe);
        w.u64(ciudad);
        w.u8(recurso_a_u8(recurso));
        w.i64(n);
        w.i64(hasta);
    }
    w.u64(e.dias.len() as u64);
    for (&heroe, d) in &e.dias {
        w.u64(heroe);
        w.i64(d.dia);
        w.u32(d.medallas);
        w.bool(d.cumplido);
        w.u32(d.con_participacion);
    }
    w.u64(e.sin_ninguno.len() as u64);
    for (&plaza, &desde) in &e.sin_ninguno {
        w.u64(plaza);
        w.i64(desde);
    }
    escribir_cupos(w, &e.prometido);
    w.u64(e.cercos.len() as u64);
    for (&(cerco, defensor, heroe), f) in &e.cercos {
        w.u64(cerco);
        w.bool(defensor);
        w.u64(heroe);
        w.u64(f.puntos);
        f.veces.iter().for_each(|&n| w.u32(n));
        f.resto.iter().for_each(|&n| w.i64(n));
        w.opt_i64(f.escoltado);
        w.i64(f.dia);
        w.u64(f.rivales.len() as u64);
        for &(clase, id) in &f.rivales {
            w.u8(clase);
            w.u64(id);
        }
        w.opt_i64(f.asalto);
    }
    w.u64(e.experiencia.len() as u64);
    for (&(de_faccion, id), &(dia, n)) in &e.experiencia {
        w.bool(de_faccion);
        w.u64(id);
        w.i64(dia);
        w.u32(n);
    }
    w.u64(e.fondos.len() as u64);
    for (&plaza, &fondo) in &e.fondos {
        w.u64(plaza);
        w.i64(fondo);
    }
}

fn escribir_cupos(w: &mut Escritor, cupos: &BTreeMap<u64, Cupo>) {
    w.u64(cupos.len() as u64);
    for (&id, c) in cupos {
        w.u64(id);
        w.i64(c.dia);
        w.u32(c.heroe);
        w.u32(c.unidad);
        w.i64(c.semana);
        w.u32(c.planos_2);
        w.u32(c.planos_3);
    }
}

fn leer_cupos(r: &mut Lector) -> Result<BTreeMap<u64, Cupo>, ErrorFormato> {
    let mut cupos = BTreeMap::new();
    for _ in 0..r.cuenta()? {
        let id = r.u64()?;
        cupos.insert(id, Cupo { dia: r.i64()?, heroe: r.u32()?, unidad: r.u32()?, semana: r.i64()?, planos_2: r.u32()?, planos_3: r.u32()? });
    }
    Ok(cupos)
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoEncargos, ErrorFormato> {
    let mut e = EstadoEncargos::default();
    for _ in 0..r.cuenta()? {
        let id = r.u64()?;
        let mut x = EncargoDeTablon {
            dueno: leer_dueno_de_encargo(r)?,
            objetivo: leer_objetivo_de_encargo(r)?,
            cantidad: r.i64()?,
            puestos: r.u32()?,
            hasta: r.i64()?,
            paga: leer_paga(r)?,
            texto: r.texto()?,
            autor: r.u64()?,
            cargo: r.u8()?,
            faccion: r.u32()?,
            pagadora: r.u64()?,
            obra: r.bool()?,
            cerrado: r.bool()?,
            aceptaciones: Default::default(),
        };
        for _ in 0..r.cuenta()? {
            let heroe = r.u64()?;
            x.aceptaciones.insert(heroe, Aceptacion { avance: r.i64()?, cumplida: r.bool()?, cobrada: r.bool()?, sacado: r.i64()?, desde: r.opt_i64()? });
        }
        e.encargos.insert(id, x);
    }
    e.cupos = leer_cupos(r)?;
    for _ in 0..r.cuenta()? {
        let clave = (r.u64()?, r.u64()?, recurso_de_u8(r.u8()?)?);
        e.sacado.insert(clave, (r.i64()?, r.i64()?));
    }
    for _ in 0..r.cuenta()? {
        let heroe = r.u64()?;
        e.dias.insert(heroe, DiaDeHeroe { dia: r.i64()?, medallas: r.u32()?, cumplido: r.bool()?, con_participacion: r.u32()? });
    }
    for _ in 0..r.cuenta()? {
        e.sin_ninguno.insert(r.u64()?, r.i64()?);
    }
    e.prometido = leer_cupos(r)?;
    for _ in 0..r.cuenta()? {
        let clave = (r.u64()?, r.bool()?, r.u64()?);
        let mut f = FilaDeCerco { puntos: r.u64()?, ..Default::default() };
        for n in &mut f.veces {
            *n = r.u32()?;
        }
        for n in &mut f.resto {
            *n = r.i64()?;
        }
        (f.escoltado, f.dia) = (r.opt_i64()?, r.i64()?);
        for _ in 0..r.cuenta()? {
            f.rivales.insert((r.u8()?, r.u64()?));
        }
        f.asalto = r.opt_i64()?;
        e.cercos.insert(clave, f);
    }
    for _ in 0..r.cuenta()? {
        e.experiencia.insert((r.bool()?, r.u64()?), (r.i64()?, r.u32()?));
    }
    for _ in 0..r.cuenta()? {
        e.fondos.insert(r.u64()?, r.i64()?);
    }
    Ok(e)
}

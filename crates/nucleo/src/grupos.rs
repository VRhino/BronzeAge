use crate::codec::{ErrorFormato, Escritor, Lector};
use base::Instante;
use std::collections::BTreeMap;

pub const DOC_GRUPOS: &str = include_str!("../../../Docs/Mechanics/Grupos_Y_Chat.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub maximo: usize,
    pub invitacion: Instante,
    pub bono_experiencia: i64,
}

impl Reglas {
    pub fn cargar() -> Self {
        let v = asentamiento::datos::bloque_de(DOC_GRUPOS, "GRUPO").unwrap_or_else(|e| panic!("{e}"));
        let campo = |c: &str| v.get(c).and_then(|x| x.as_u64()).unwrap_or_else(|| panic!("bloque GRUPO: falta `{c}`"));
        Self { maximo: campo("maximo") as usize, invitacion: campo("invitacionSegundos") as Instante * 1_000, bono_experiencia: campo("bonoExperiencia") as i64 * 1_000 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grupo {
    pub id: u64,
    pub jefe: u64,
    pub miembros: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invitacion {
    pub grupo: u64,
    pub de: u64,
    pub para: u64,
    pub vence: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Solicitud {
    pub grupo: u64,
    pub heroe: u64,
    pub vence: Instante,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoGrupos {
    pub grupos: BTreeMap<u64, Grupo>,
    pub invitaciones: Vec<Invitacion>,
    pub solicitudes: Vec<Solicitud>,
}

impl EstadoGrupos {
    // shortcut: recorre todos los grupos, un índice héroe → grupo cuando haya miles.
    pub fn de_heroe(&self, heroe: u64) -> Option<&Grupo> {
        self.grupos.values().find(|g| g.miembros.contains(&heroe))
    }
}

pub(crate) fn escribir(w: &mut Escritor, e: &EstadoGrupos) {
    w.u64(e.grupos.len() as u64);
    for g in e.grupos.values() {
        w.u64(g.id);
        w.u64(g.jefe);
        w.u64(g.miembros.len() as u64);
        g.miembros.iter().for_each(|&m| w.u64(m));
    }
    w.u64(e.invitaciones.len() as u64);
    for i in &e.invitaciones {
        w.u64(i.grupo);
        w.u64(i.de);
        w.u64(i.para);
        w.i64(i.vence);
    }
    w.u64(e.solicitudes.len() as u64);
    for s in &e.solicitudes {
        w.u64(s.grupo);
        w.u64(s.heroe);
        w.i64(s.vence);
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoGrupos, ErrorFormato> {
    let mut e = EstadoGrupos::default();
    for _ in 0..r.cuenta()? {
        let (id, jefe) = (r.u64()?, r.u64()?);
        let miembros = (0..r.cuenta()?).map(|_| r.u64()).collect::<Result<Vec<_>, _>>()?;
        e.grupos.insert(id, Grupo { id, jefe, miembros });
    }
    for _ in 0..r.cuenta()? {
        e.invitaciones.push(Invitacion { grupo: r.u64()?, de: r.u64()?, para: r.u64()?, vence: r.i64()? });
    }
    for _ in 0..r.cuenta()? {
        e.solicitudes.push(Solicitud { grupo: r.u64()?, heroe: r.u64()?, vence: r.i64()? });
    }
    Ok(e)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_cifras_del_documento_y_la_foto_de_ida_y_vuelta() {
        assert_eq!(Reglas::cargar(), Reglas { maximo: 5, invitacion: 60_000, bono_experiencia: 100_000 });
        let mut e = EstadoGrupos::default();
        e.grupos.insert(3, Grupo { id: 3, jefe: 7, miembros: vec![9, 7, 4] });
        e.invitaciones.push(Invitacion { grupo: 3, de: 7, para: 11, vence: 60_000 });
        e.solicitudes.push(Solicitud { grupo: 3, heroe: 12, vence: 70_000 });
        let mut w = Escritor(Vec::new());
        escribir(&mut w, &e);
        let bytes = w.0;
        let mut r = Lector::nuevo(&bytes);
        assert_eq!(leer(&mut r).unwrap(), e);
        r.fin().unwrap();
        assert_eq!(e.de_heroe(4).map(|g| g.id), Some(3));
        assert_eq!(e.de_heroe(11), None, "invitado no es miembro");
    }
}

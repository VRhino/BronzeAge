//! Amigos y bloqueados (Grupos_Y_Chat, diseño §3): las cifras del bloque `SOCIAL`, el estado de cada héroe y su foto. Las reglas de las órdenes y la proyección son de `nucleo::social`.
//!
//! Formato en la foto (little endian de `codec`): `n u64 · n × (héroe u64 · 4 × (m u64 · m × héroe u64))`, las cuatro listas en el orden amigos, recibidas, enviadas, bloqueados.

use crate::codec::{ErrorFormato, Escritor, Lector};
use std::collections::{BTreeMap, BTreeSet};

pub const DOC_SOCIAL: &str = include_str!("../../../Docs/Mechanics/Grupos_Y_Chat.md");

/// Los topes (Grupos_Y_Chat §3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub max_amigos: usize,
    pub max_bloqueados: usize,
    /// Solicitudes de amistad pendientes, enviadas y recibidas por separado.
    pub max_solicitudes: usize,
}

impl Reglas {
    pub fn cargar() -> Self {
        let v = asentamiento::datos::bloque_de(DOC_SOCIAL, "SOCIAL").unwrap_or_else(|e| panic!("{e}"));
        let campo = |c: &str| v.get(c).and_then(|x| x.as_u64()).unwrap_or_else(|| panic!("bloque SOCIAL: falta `{c}`")) as usize;
        Self { max_amigos: campo("maxAmigos"), max_bloqueados: campo("maxBloqueados"), max_solicitudes: campo("maxSolicitudes") }
    }
}

/// Lo que un héroe tiene con los demás.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Relaciones {
    pub amigos: BTreeSet<u64>,
    pub recibidas: BTreeSet<u64>,
    pub enviadas: BTreeSet<u64>,
    pub bloqueados: BTreeSet<u64>,
}

/// Héroe → sus relaciones. Solo hay héroes con alguna.
pub type EstadoSocial = BTreeMap<u64, Relaciones>;

pub(crate) fn escribir(w: &mut Escritor, e: &EstadoSocial) {
    w.u64(e.len() as u64);
    for (h, r) in e {
        w.u64(*h);
        for lista in [&r.amigos, &r.recibidas, &r.enviadas, &r.bloqueados] {
            w.u64(lista.len() as u64);
            lista.iter().for_each(|&x| w.u64(x));
        }
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoSocial, ErrorFormato> {
    let mut e = EstadoSocial::new();
    for _ in 0..r.cuenta()? {
        let h = r.u64()?;
        let mut listas: [BTreeSet<u64>; 4] = Default::default();
        for lista in &mut listas {
            for _ in 0..r.cuenta()? {
                lista.insert(r.u64()?);
            }
        }
        let [amigos, recibidas, enviadas, bloqueados] = listas;
        e.insert(h, Relaciones { amigos, recibidas, enviadas, bloqueados });
    }
    Ok(e)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_cifras_del_bloque_y_la_foto_dan_la_vuelta() {
        assert_eq!(Reglas::cargar(), Reglas { max_amigos: 100, max_bloqueados: 100, max_solicitudes: 100 });
        let mut e = EstadoSocial::new();
        e.insert(3, Relaciones { amigos: [4, 9].into(), recibidas: [5].into(), enviadas: [6, 7].into(), bloqueados: [8].into() });
        e.insert(4, Relaciones { amigos: [3].into(), ..Default::default() });
        let mut w = Escritor::default();
        escribir(&mut w, &e);
        let mut r = Lector::nuevo(&w.0);
        assert_eq!(leer(&mut r).unwrap(), e);
        r.fin().unwrap();
    }
}

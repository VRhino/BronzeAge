use crate::codec::{ErrorFormato, Escritor, Lector};
use std::collections::BTreeMap;

pub const DOC_PARTICIPACION: &str = include_str!("../../../Docs/Mechanics/Participacion.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub defensa: u64,
    pub batalla_ganada: u64,
}

impl Reglas {
    pub fn cargar() -> Self {
        let v = asentamiento::datos::bloque_de(DOC_PARTICIPACION, "PARTICIPACION").unwrap_or_else(|e| panic!("{e}"));
        let campo = |c: &str| v.get(c).and_then(|x| x.as_u64()).unwrap_or_else(|| panic!("bloque PARTICIPACION: falta `{c}`"));
        Self { defensa: campo("defensa"), batalla_ganada: campo("batallaGanada") }
    }
}

pub type EstadoParticipacion = BTreeMap<u64, BTreeMap<u64, u64>>;

pub(crate) fn escribir(w: &mut Escritor, e: &EstadoParticipacion) {
    w.u64(e.len() as u64);
    for (plaza, heroes) in e {
        w.u64(*plaza);
        w.u64(heroes.len() as u64);
        for (h, p) in heroes {
            w.u64(*h);
            w.u64(*p);
        }
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoParticipacion, ErrorFormato> {
    let mut e = EstadoParticipacion::new();
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut heroes = BTreeMap::new();
        for _ in 0..r.cuenta()? {
            heroes.insert(r.u64()?, r.u64()?);
        }
        e.insert(plaza, heroes);
    }
    Ok(e)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_cifras_del_documento_y_la_foto_de_ida_y_vuelta() {
        assert_eq!(Reglas::cargar(), Reglas { defensa: 5, batalla_ganada: 5 });
        let e: EstadoParticipacion = [(3, [(7, 10), (9, 5)].into()), (4, [(7, 5)].into())].into();
        let mut w = Escritor(Vec::new());
        escribir(&mut w, &e);
        let bytes = w.0;
        let mut r = Lector::nuevo(&bytes);
        assert_eq!(leer(&mut r).unwrap(), e);
        r.fin().unwrap();
    }
}

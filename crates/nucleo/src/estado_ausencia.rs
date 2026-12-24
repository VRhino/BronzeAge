use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::estado::Asentamiento;
use crate::estado_comercio::ETIQUETA;
use base::Instante;
use std::collections::BTreeMap;

pub(crate) fn entidad_relevo(heroe: u64) -> u64 {
    (41 * ETIQUETA) | heroe
}

pub(crate) fn entidad_abandono(faccion: u32) -> u64 {
    (42 * ETIQUETA) | u64::from(faccion)
}

pub(crate) const ENTIDAD_REVISION: u64 = 41 * ETIQUETA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abandono {
    pub desde: Instante,
    pub caida: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoAusencia {
    pub abandonos: BTreeMap<u32, Abandono>,
    pub revision_en: Option<Instante>,
}

impl EstadoAusencia {
    pub fn abandonada(&self, faccion: u32) -> bool {
        self.abandonos.get(&faccion).is_some_and(|a| a.caida)
    }

    pub fn funciona(&self, a: &Asentamiento) -> bool {
        a.economia.tomada.is_none() && !self.abandonada(a.faccion)
    }

    pub(crate) fn escribir(&self, w: &mut Escritor) {
        w.u64(self.abandonos.len() as u64);
        for (&f, a) in &self.abandonos {
            w.u32(f);
            w.i64(a.desde);
            w.bool(a.caida);
        }
        w.opt_i64(self.revision_en);
    }

    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        let mut abandonos = BTreeMap::new();
        for _ in 0..r.cuenta()? {
            abandonos.insert(r.u32()?, Abandono { desde: r.i64()?, caida: r.bool()? });
        }
        Ok(EstadoAusencia { abandonos, revision_en: r.opt_i64()? })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_foto_guarda_los_plazos_en_tiempo_de_mundo() {
        let e = EstadoAusencia { abandonos: BTreeMap::from([(3, Abandono { desde: 5, caida: true }), (7, Abandono { desde: 9, caida: false })]), revision_en: Some(11) };
        let mut w = Escritor(vec![]);
        e.escribir(&mut w);
        let mut r = Lector::nuevo(&w.0);
        assert_eq!(EstadoAusencia::leer(&mut r).unwrap(), e);
        r.fin().unwrap();
    }
}

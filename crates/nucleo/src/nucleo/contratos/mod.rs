use super::*;
use crate::estado::SucesoContrato;
use ::mercenarios::{Ambito, Contratante, Contrato, Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;

mod aparicion;
mod conducta;
mod eleccion;
mod equipo_propio;
mod escolta;
mod fin;
mod firma;
mod guardas;
mod juramento;
mod lealtad;
mod mando;
pub(in crate::nucleo) mod puerta;
mod renombre;
mod renovacion;
mod tropa;

fn entidad_de(o: &Objetivo) -> (Clase, u64) {
    match *o {
        Objetivo::Plaza(id) => (Clase::Asentamiento, id),
        Objetivo::Pueblo(id) => (Clase::Pueblo, id),
        Objetivo::Avanzada(id) => (Clase::Avanzada, id),
        Objetivo::Caravana(id) => (Clase::Caravana, id),
        Objetivo::Bandidos(id) => (Clase::Bandidos, id),
        Objetivo::Ejercito(id) => (Clase::Ejercito, id),
        Objetivo::Convocatoria(id) => (Clase::Convocatoria, id),
        Objetivo::Faccion(id) => (Clase::Faccion, u64::from(id)),
        Objetivo::Heroe(id) => (Clase::Heroe, id),
    }
}

impl Nucleo {
    fn tocar_objetivo(&mut self, o: &Objetivo) {
        let (clase, id) = entidad_de(o);
        self.tr.tocar(clase, id);
    }

    fn faccion_del_contrato(&self, c: &Contrato) -> Option<u32> {
        match c.contratante {
            Contratante::Faccion(f) => Some(f),
            Contratante::Heroe(h) => self.heroe(h)?.faccion,
        }
    }

    fn tocar_contratante(&mut self, ambito: Ambito, c: Contratante, cedido_a: Option<u64>) {
        if let Ambito::Plaza(plaza) = ambito {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        if let Contratante::Heroe(h) = c {
            self.tr.tocar(Clase::Heroe, h);
        }
        if let Some(h) = cedido_a {
            self.tr.tocar(Clase::Heroe, h);
        }
    }

    fn oyen(mercenario: u64, c: Contratante) -> (Vec<u64>, Vec<u32>) {
        match c {
            Contratante::Faccion(f) => (vec![mercenario], vec![f]),
            Contratante::Heroe(h) => (vec![mercenario, h], vec![]),
        }
    }

    fn contratante_en_hecho(c: Contratante) -> (&'static str, i64) {
        match c {
            Contratante::Faccion(f) => ("faccion", i64::from(f)),
            Contratante::Heroe(h) => ("comandante", h as i64),
        }
    }
}

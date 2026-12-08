//! Los contratos de mercenarios dentro del núcleo (entrada 48, `Docs/Mechanics/Mercenarios_Por_Contrato.md`), el bloque de abajo: el contrato, la tarifa, la firma y el fin. Las reglas puras (tarifa, quién firma,
//! qué orden se admite, rangos y medallas) son del crate `mercenarios`; aquí está lo que mira el mundo: el despacho de sus comandos, los plazos de la cola, la vigilancia al cerrar cada versión y el
//! traslado a hechos. Cada fichero es una parte: `firma` (contratar, prorrogar), `mando` (órdenes y mudar), `fin` (despedir y fin del contrato), `equipo_propio` (la pieza que gana por nivel y las que se ofrecen al completar un contrato), `eleccion` (lo que decide quien manda: la pieza y los puntos de atributo), `tropa` (rango, premio y leva propia),
//! `renombre` (hechos que lo dan, valoración y Leal), `lealtad` (la de cada pareja de comandante y mercenario), `renovacion` (la automática del contrato personal y sus avisos), `juramento` (el contrato personal que ya no vence), `guardas` (lo que un marcado no hace), `aparicion` (los mercenarios que crea y mueve el motor, sin cuenta) y `conducta` (lo que hace el mercenario del motor para cumplir su orden).
//!
//! Encima está `sequito/` (el Séquito del héroe), que usa a este bloque y nunca al revés. Del resto del núcleo, y de `sequito/`, a este bloque solo se entra por [`puerta`]: es el único fichero con
//! funciones visibles fuera de `contratos/`; en los demás, lo que usan sus ficheros entre sí es `pub(super)`. Nadie de fuera lee `EstadoContratos` (`tests/frontera_mercenarios.rs`).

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

/// La entidad que nombra `o`, si es una (un punto no lo es): la que se mira para saber si la transición que se cierra tocó lo que nombra una orden, y la que se toca cuando un contrato o
/// una orden empiezan o dejan de nombrarla ([`Nucleo::tocar_objetivo`]).
fn entidad_de(o: &Objetivo) -> Option<(Clase, u64)> {
    Some(match *o {
        Objetivo::Plaza(id) => (Clase::Asentamiento, id),
        Objetivo::Pueblo(id) => (Clase::Pueblo, id),
        Objetivo::Avanzada(id) => (Clase::Avanzada, id),
        Objetivo::Caravana(id) => (Clase::Caravana, id),
        Objetivo::Bandidos(id) => (Clase::Bandidos, id),
        Objetivo::Ejercito(id) => (Clase::Ejercito, id),
        Objetivo::Convocatoria(id) => (Clase::Convocatoria, id),
        Objetivo::Faccion(id) => (Clase::Faccion, u64::from(id)),
        Objetivo::Heroe(id) => (Clase::Heroe, id),
        Objetivo::Punto(_) => return None,
    })
}

impl Nucleo {
    /// Toca lo que nombra `o`: lo de su Facción que nombran el contrato o la orden de un mercenario le llega por su `HEROE` (`proyeccion::audiencia`), así que cuando empiezan o dejan de
    /// nombrarlo hay que dárselo o quitárselo aunque no haya cambiado.
    fn tocar_objetivo(&mut self, o: &Objetivo) {
        if let Some((clase, id)) = entidad_de(o) {
            self.tr.tocar(clase, id);
        }
    }

    /// La Facción con la que se miden el contrato y sus órdenes: la que lo paga o, en el personal, la que tiene hoy su comandante.
    fn faccion_del_contrato(&self, c: &Contrato) -> Option<u32> {
        match c.contratante {
            Contratante::Faccion(f) => Some(f),
            Contratante::Heroe(h) => self.heroe(h)?.faccion,
        }
    }

    /// Toca a quien lee la proyección de un contrato: la plaza de la que cuelga (su pool, `Asentamiento.contratos`) y, si lo paga un héroe, el comandante. Un cedido (`cedido_a`) cuelga de una plaza, pero
    /// lo lleva en su Séquito su comandante.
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

    /// Quién oye un hecho del contrato de `mercenario`: él y la Facción que lo paga o, en el personal, él y su comandante (Mercenarios_Por_Contrato §3.4: la Facción no se entera).
    fn oyen(mercenario: u64, c: Contratante) -> (Vec<u64>, Vec<u32>) {
        match c {
            Contratante::Faccion(f) => (vec![mercenario], vec![f]),
            Contratante::Heroe(h) => (vec![mercenario, h], vec![]),
        }
    }

    /// La clave y el valor con que un hecho dice quién paga el contrato.
    fn contratante_en_hecho(c: Contratante) -> (&'static str, i64) {
        match c {
            Contratante::Faccion(f) => ("faccion", i64::from(f)),
            Contratante::Heroe(h) => ("comandante", h as i64),
        }
    }
}

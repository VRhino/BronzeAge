//! Los mercenarios por contrato dentro del núcleo (entrada 48, `Docs/Mechanics/Mercenarios_Por_Contrato.md`). Las reglas puras (tarifa, quién firma, qué orden se admite, rangos y
//! medallas) son del crate `mercenarios`; aquí está lo que mira el mundo: el despacho de los diecinueve comandos, los plazos de la cola, la vigilancia al cerrar cada versión y el
//! traslado a hechos. Cada fichero es una parte: `firma` (ofrecerse, contratar, prorrogar), `mando` (órdenes y mudar), `fin` (despedir y fin del contrato), `equipo` (el equipo y el loadout que elige el comandante), `cesion` (ceder un
//! permanente del pool a un Séquito), `tropa` (rango, premio y leva propia), `renombre` (hechos que lo dan, valoración y Leal), `xp_mando` (la XP de Mando del comandante), `lealtad` (la de cada pareja de comandante y mercenario),
//! `renovacion` (la automática del contrato personal y sus avisos) y `guardas` (lo que un marcado no hace).
//!
//! Lo que se llama desde fuera de `contratos/` es `pub(in crate::nucleo)`; lo que solo usan sus ficheros entre sí, `pub(super)`.

use super::*;
use crate::estado::{entidad_contrato, SucesoContrato, PRIO_CONTRATO};
use ::mercenarios::{Contratante, Contrato, Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;

mod cesion;
mod entrega;
mod equipo;
mod fin;
mod firma;
mod guardas;
mod lealtad;
mod mando;
mod renombre;
mod renovacion;
mod tropa;
mod xp_mando;

pub(in crate::nucleo) use mando::Desenlace;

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

    /// Los mercenarios del Séquito de `heroe` (Mercenarios_Por_Contrato §3.4): los de su contrato personal y los permanentes que su Facción le ha cedido (§6.3), aunque su fin o su devolución estén
    /// aplazados por una batalla. En el orden de prioridad que fijó (`priorizar_sequito`) y, los que no nombra, por id detrás.
    pub fn sequito_de(&self, heroe: u64) -> Vec<u64> {
        let prioridad = self.estado.contratos.prioridad_sequito.get(&heroe);
        let mut v: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.comandante() == Some(heroe)).map(|c| c.mercenario).collect();
        v.sort_by_key(|m| prioridad.and_then(|p| p.iter().position(|x| x == m)).unwrap_or(usize::MAX));
        v
    }

    /// Su comandante y su puesto en la prioridad de su Séquito, si `heroe` va en uno: lo que decide el orden de entrada en una batalla.
    pub(in crate::nucleo) fn puesto_en_sequito(&self, heroe: u64) -> Option<(u64, usize)> {
        let comandante = self.estado.contratos.contratos.get(&heroe)?.comandante()?;
        Some((comandante, self.sequito_de(comandante).iter().position(|&m| m == heroe)?))
    }

    /// Cuántos mercenarios caben en el Séquito de `heroe`: las plazas que abre su Mando (Mercenarios_Por_Contrato §8.4).
    pub fn plazas_de_sequito(&self, heroe: u64) -> usize {
        let mando = &self.estado.reglas.economia.contratos.mando;
        mando.plazas_de(mando.nivel(self.estado.contratos.mando.get(&heroe).copied().unwrap_or(0)))
    }

    /// ¿Es `heroe` un mercenario personal de alguien? No usa los almacenes de la plaza de su comandante (Mercenarios_Por_Contrato §3.4); el cedido sí, como el permanente que es.
    pub(in crate::nucleo) fn es_personal(&self, heroe: u64) -> bool {
        self.estado.contratos.contratos.get(&heroe).is_some_and(Contrato::es_personal)
    }

    /// La Facción con la que se miden el contrato y sus órdenes: la que lo paga o, en el personal, la que tiene hoy su comandante.
    pub(super) fn faccion_del_contrato(&self, c: &Contrato) -> Option<u32> {
        match c.contratante {
            Contratante::Faccion(f) => Some(f),
            Contratante::Heroe(h) => self.heroe(h)?.faccion,
        }
    }

    /// Toca a quien paga un contrato, que es lo que lee la proyección de él: la Facción, o el comandante. Un cedido (`cedido_a`) lo paga la Facción, pero lo lleva en su Séquito su comandante.
    fn tocar_contratante(&mut self, c: Contratante, cedido_a: Option<u64>) {
        match c {
            Contratante::Faccion(f) => self.tr.tocar(Clase::Faccion, u64::from(f)),
            Contratante::Heroe(h) => self.tr.tocar(Clase::Heroe, h),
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

    /// Despacha los diecinueve comandos de los contratos, cada uno a la función de su parte.
    pub(super) fn ejecutar_contratos(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::OfrecerseComoMercenario { heroe } => self.ofrecerse_como_mercenario(t, p, *heroe),
            Comando::RetirarOferta { heroe } => self.retirar_oferta(t, p, *heroe),
            Comando::ContratarMercenario { heroe, mercenario, trabajo, objetivo, plazo, residencia, pagar_con } => {
                self.contratar_mercenario(t, p, *heroe, *mercenario, *trabajo, *objetivo, *plazo, *residencia, *pagar_con)
            }
            Comando::ProrrogarContrato { heroe, mercenario, plazo, pagar_con } => self.prorrogar_contrato(t, p, *heroe, *mercenario, *plazo, *pagar_con),
            Comando::OrdenarMercenario { heroe, mercenarios, tipo, objetivo } => self.ordenar_mercenario(t, p, *heroe, mercenarios, *tipo, *objetivo),
            Comando::MudarMercenario { heroe, mercenario, plaza } => self.mudar_mercenario(t, p, *heroe, *mercenario, *plaza),
            Comando::PriorizarSequito { heroe, mercenarios } => self.priorizar_sequito(p, *heroe, mercenarios),
            Comando::DespedirMercenario { heroe, mercenario } => self.despedir_mercenario(t, p, *heroe, *mercenario),
            Comando::ValorarMercenario { heroe, mercenario, buena } => self.valorar_mercenario(t, p, *heroe, *mercenario, *buena),
            Comando::ReclamarPremioDeRango { heroe, tropa } => self.reclamar_premio_de_rango(t, p, *heroe, *tropa),
            Comando::ProponerCesion { heroe, mercenario, a } => self.proponer_cesion(t, p, *heroe, *mercenario, *a),
            Comando::ResponderCesion { heroe, mercenario, acepta } => self.responder_cesion(t, p, *heroe, *mercenario, *acepta),
            Comando::AcabarCesion { heroe, mercenario } => self.acabar_cesion(t, p, *heroe, *mercenario),
            Comando::ConfigurarRenovacion { heroe, mercenario, plazo } => self.configurar_renovacion(p, *heroe, *mercenario, *plazo),
            Comando::EntregarAlMercenario { heroe, mercenario, recurso, cantidad } => self.entregar_al_mercenario(t, p, *heroe, *mercenario, *recurso, *cantidad),
            Comando::EquiparAMercenario { heroe, mercenario, casilla, prestada } => self.equipar_a_mercenario(t, p, *heroe, *mercenario, *casilla, *prestada),
            Comando::FijarLoadoutDeMercenario { heroe, mercenario, escuadras } => self.fijar_loadout_de_mercenario(t, p, *heroe, *mercenario, escuadras),
            Comando::SoltarEquipoDeMercenario { heroe, mercenario, hueco } => self.soltar_equipo_de_mercenario(t, p, *heroe, *mercenario, *hueco),
            Comando::SoltarLoadoutDeMercenario { heroe, mercenario } => self.soltar_loadout_de_mercenario(t, p, *heroe, *mercenario),
            _ => unreachable!("solo se llama con órdenes de los contratos de mercenarios"),
        }
    }

    /// Lo que depende del mundo se mira al cerrar cada versión (decisión 18 del plan): las órdenes cuyo objetivo cayó o que la paz anuló, y los contratos que deben acabar.
    pub(super) fn vigilar_contratos(&mut self, t: Instante) {
        if self.estado.contratos.contratos.is_empty() {
            return;
        }
        self.vigilar_ordenes(t);
        self.vigilar_fines(t);
        self.vigilar_cesiones(t);
    }

    /// Pone en la cola un plazo del contrato de `mercenario` para el instante `en` (decisión 17 del plan). No sube generaciones: la cita que quede vieja (un contrato
    /// prorrogado, una orden sustituida, un contrato acabado) se ignora al vencer porque su instante ya no es el guardado.
    pub(super) fn citar_contrato(&mut self, mercenario: u64, suceso: SucesoContrato, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_contrato(mercenario));
        self.estado.cola.programar(en, PRIO_CONTRATO, clave, Carga::Contrato(suceso));
    }

    /// Vence un plazo del contrato de `mercenario` (`Carga::Contrato`).
    pub(super) fn suceso_de_contrato(&mut self, mercenario: u64, suceso: SucesoContrato, t: Instante) {
        match suceso {
            SucesoContrato::Vence => self.vence_contrato(mercenario, t),
            SucesoContrato::VenceOrden => self.vence_orden(mercenario, t),
            SucesoContrato::Leal => self.cita_leal(mercenario, t),
            SucesoContrato::VenceCesion => self.vence_cesion(mercenario, t),
            SucesoContrato::Aviso => self.aviso_de_vencimiento(mercenario, t),
        }
    }
}

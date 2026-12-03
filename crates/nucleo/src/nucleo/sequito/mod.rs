//! El Séquito del héroe dentro del núcleo (Mercenarios_Por_Contrato §3.4, §3.6, §3.7, §6.7 y §8.4), el bloque de arriba: va encima de `contratos/`, que no sabe de él. Cada fichero es una parte: `cesion`
//! (ceder un permanente del pool a un Séquito), `equipo` (el equipo y el loadout que elige el comandante), `entrega` (recursos del comandante al almacén personal del mercenario) y `xp_mando`
//! (la XP de Mando del comandante); aquí, el orden de prioridad del Séquito.
//!
//! Usa a `contratos/` solo por su `puerta`; del resto del núcleo, y de `contratos/` en dos atajos marcados con `shortcut:`, a este bloque solo se entra por [`puerta`]: es el único fichero con funciones
//! visibles fuera de `sequito/` (`tests/frontera_mercenarios.rs`).

use super::*;
use crate::estado::SucesoContrato;
use ::mercenarios::{Contrato, Objetivo, TipoOrden, Trabajo};

mod cesion;
mod entrega;
mod equipo;
pub(in crate::nucleo) mod puerta;
mod xp_mando;

impl Nucleo {
    /// `priorizar_sequito` (Mercenarios_Por_Contrato §3.4): el comandante fija el orden de su Séquito, que decide quién de los suyos entra primero en una batalla con más héroes que plazas. La lista
    /// es el Séquito entero, sin repetidos; vale desde ya y no toca las batallas que ya empezaron.
    fn priorizar_sequito(&mut self, p: &Peticion, heroe: u64, mercenarios: &[u64]) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        if self.es_bot(heroe) {
            return Err(Respuesta::rechazo(MERCENARIO_SOLO_JUGADORES, "un bot no tiene un Séquito", v));
        }
        let actual = self.sequito_de(heroe);
        let (mut pedida, mut propia) = (mercenarios.to_vec(), actual.clone());
        pedida.sort_unstable();
        propia.sort_unstable();
        if pedida.is_empty() || pedida != propia {
            return Err(Respuesta::rechazo(MERCENARIO_LISTA_INVALIDA, "la lista ha de ser tu Séquito entero, sin repetidos", v));
        }
        if actual == mercenarios {
            return Err(Respuesta::sin_cambios(v));
        }
        self.estado.contratos.prioridad_sequito.insert(heroe, mercenarios.to_vec());
        self.tr.tocar(Clase::Heroe, heroe);
        Ok(vec![])
    }
}

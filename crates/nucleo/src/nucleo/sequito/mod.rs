use super::*;
use crate::estado::SucesoContrato;
use ::mercenarios::{Objetivo, TipoOrden, Trabajo};

mod cesion;
mod contigo;
mod equipo;
pub(in crate::nucleo) mod puerta;
mod reposicion;
mod xp_mando;

impl Nucleo {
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

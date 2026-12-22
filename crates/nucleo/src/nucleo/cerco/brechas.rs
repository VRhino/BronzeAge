use super::*;
use crate::estado_cercos::Brecha;

impl Nucleo {
    pub(super) fn ejecutar_brechas(&mut self, _t: Instante, _p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, "sin cerco", self.estado.version))
    }

    pub(super) fn mirar_brechas(&mut self, _plaza: u64, _t: Instante) {}

    pub fn brechas_abiertas(&self, _plaza: u64) -> Vec<Brecha> {
        Vec::new()
    }

    pub fn puerta_abierta(&self, _plaza: u64) -> bool {
        false
    }
}

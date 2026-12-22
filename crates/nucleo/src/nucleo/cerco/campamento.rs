use super::*;

impl Nucleo {
    pub(super) fn ejecutar_campamento(&mut self, _t: Instante, _p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, "sin cerco", self.estado.version))
    }

    pub(super) fn alimentar_cercos(&mut self, _plaza: u64, _t: Instante) {}
}

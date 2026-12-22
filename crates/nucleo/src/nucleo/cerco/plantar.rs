use super::*;

impl Nucleo {
    pub(super) fn ejecutar_plantar(&mut self, _t: Instante, _p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, "sin cerco", self.estado.version))
    }
}

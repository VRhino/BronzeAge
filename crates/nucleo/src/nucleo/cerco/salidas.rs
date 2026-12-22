use super::*;

impl Nucleo {
    pub(in crate::nucleo) fn atacar_cerco(&mut self, _t: Instante, _p: &Peticion, cerco: u64) -> Result<Vec<u64>, Respuesta> {
        Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, ids::cerco(cerco), self.estado.version))
    }
}

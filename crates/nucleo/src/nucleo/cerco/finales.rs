use super::*;

impl Nucleo {
    pub(super) fn ejecutar_finales(&mut self, _t: Instante, _p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, "sin cerco", self.estado.version))
    }

    pub(super) fn reconciliar_cercos(&mut self, _plaza: u64, _t: Instante) {}

    pub(super) fn mirar_elecciones(&mut self, _plaza: u64, _t: Instante) {}

    pub fn abrir_eleccion(&mut self, _t: Instante, _cerco: u64, _columnas: Vec<u64>, _lucharon: Vec<(u64, Vec<u64>)>) {}

    pub fn perder_asalto(&mut self, _t: Instante, _cerco: u64, _presentado: bool, _jugado: bool) {}
}

use super::*;
use crate::estado_cercos::Cerco;

impl Nucleo {
    pub(super) fn ejecutar_turno(&mut self, _t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match p.comando {
            Comando::AjustarHora { .. } => Ok(vec![]),
            _ => Err(Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, "aún no hay turno", self.estado.version)),
        }
    }

    pub(super) fn cerrar_turno(&mut self, _defensor: u32, _t: Instante) {}

    pub fn peso_de(&self, _faccion: u32, _t: Instante) -> i64 {
        0
    }

    pub fn peso_de_turno(&self, _cerco: &Cerco, _en: Instante) -> i64 {
        0
    }

    pub fn lazo_roto(&self, _atacante: u32, _defensor: u32, _t: Instante) -> bool {
        false
    }

    pub fn orden_de_turno(&self, _plaza: u64, _t: Instante) -> Vec<u64> {
        Vec::new()
    }

    pub fn dar_descanso(&mut self, _plaza: u64, _peso: i64, _t: Instante) {}

    pub fn hora_de(&self, _faccion: u32, _t: Instante) -> u8 {
        self.estado.reglas.economia.combate.cerco.hora_de_partida
    }
}

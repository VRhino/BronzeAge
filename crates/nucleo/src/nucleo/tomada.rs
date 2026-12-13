//! La plaza tomada por los rebeldes (Orden_Publico §11.4): cómo entra en ese estado (pierde un levantamiento) y cómo sale de él (su Facción la retoma).

use super::*;

impl Nucleo {
    pub(super) fn es_tomada(&self, plaza: u64) -> bool {
        self.estado.asentamientos.get(&plaza).is_some_and(|a| a.economia.tomada.is_some())
    }

    /// ¿Tiene la plaza un levantamiento convocado (desde la convocatoria hasta que se cancela o su batalla se decide)?
    pub(super) fn levantamiento_convocado(&self, plaza: u64) -> bool {
        self.estado.combate.levantamientos.get(&plaza).is_some_and(|l| l.batalla_en.is_some())
    }

    /// Los rebeldes ganan el levantamiento: la plaza queda tomada.
    pub(super) fn quedar_tomada(&mut self, t: Instante, plaza: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.quedar_tomada(&self.estado.reglas.economia.datos, t);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "orden.plaza_tomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    /// La Facción dueña gana la retoma: la plaza deja de estar tomada.
    pub(super) fn retomar_plaza(&mut self, t: Instante, plaza: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.retomar(&self.estado.reglas.economia.datos, t);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "orden.plaza_retomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }
}

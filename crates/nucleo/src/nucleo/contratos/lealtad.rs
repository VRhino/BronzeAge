//! La lealtad de cada pareja de comandante y mercenario (Mercenarios_Por_Contrato §8.5): cuándo se gana y se pierde, y el descuento que da en el contrato personal. Las reglas puras (tramos,
//! topes diarios) son de [`::mercenarios::lealtad`]; aquí está lo que mira el mundo. «Día» es el día del mundo de las misiones recurrentes (`recurrentes::DIA`).

use super::*;
use crate::recurrentes::DIA;
use ::mercenarios::lealtad::Suma;

impl Nucleo {
    /// El descuento en % que da hoy la lealtad de la pareja en el contrato personal y en su renovación.
    pub(super) fn descuento_de_lealtad(&self, comandante: u64, mercenario: u64) -> u32 {
        let valor = self.estado.contratos.lealtad.get(&(comandante, mercenario)).map_or(0, |l| l.valor);
        self.estado.reglas.economia.contratos.lealtad.descuento_pct(valor)
    }

    /// Suma a la pareja lo que da `que` en el día de `t`, con sus topes diarios.
    pub(super) fn sumar_lealtad(&mut self, t: Instante, comandante: u64, mercenario: u64, que: Suma) {
        let reglas = &self.estado.reglas.economia.contratos.lealtad;
        let l = self.estado.contratos.lealtad.entry((comandante, mercenario)).or_default();
        if l.sumar(reglas, t.div_euclid(DIA), que) > 0 {
            self.tr.tocar(Clase::Heroe, comandante);
            self.tr.tocar(Clase::Heroe, mercenario);
        }
    }

    /// El despido de un contrato personal cumplido resta lealtad a la pareja.
    pub(super) fn lealtad_por_despido(&mut self, comandante: u64, mercenario: u64) {
        let reglas = &self.estado.reglas.economia.contratos.lealtad;
        if let Some(l) = self.estado.contratos.lealtad.get_mut(&(comandante, mercenario)) {
            l.perder_por_despido(reglas);
            self.tr.tocar(Clase::Heroe, comandante);
            self.tr.tocar(Clase::Heroe, mercenario);
        }
    }
}

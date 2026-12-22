use super::*;
use crate::recurrentes::DIA;
use ::mercenarios::lealtad::Suma;

impl Nucleo {
    pub(super) fn descuento_de_lealtad(&self, comandante: u64, mercenario: u64) -> u32 {
        let valor = self.estado.contratos.lealtad.get(&(comandante, mercenario)).map_or(0, |l| l.valor);
        self.estado.reglas.economia.contratos.lealtad.descuento_pct(valor)
    }

    pub(super) fn sumar_lealtad(&mut self, t: Instante, comandante: u64, mercenario: u64, que: Suma) {
        let reglas = &self.estado.reglas.economia.contratos.lealtad;
        let l = self.estado.contratos.lealtad.entry((comandante, mercenario)).or_default();
        if l.sumar(reglas, t.div_euclid(DIA), que) > 0 {
            self.tr.tocar(Clase::Heroe, comandante);
            self.tr.tocar(Clase::Heroe, mercenario);
        }
    }

    pub(super) fn lealtad_por_despido(&mut self, comandante: u64, mercenario: u64) {
        let reglas = &self.estado.reglas.economia.contratos.lealtad;
        if let Some(l) = self.estado.contratos.lealtad.get_mut(&(comandante, mercenario)) {
            l.perder_por_despido(reglas);
            self.tr.tocar(Clase::Heroe, comandante);
            self.tr.tocar(Clase::Heroe, mercenario);
        }
    }
}

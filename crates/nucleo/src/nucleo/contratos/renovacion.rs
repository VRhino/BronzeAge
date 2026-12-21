use super::firma::Bolsa;
use super::*;
use ::mercenarios::contrato::renombre_del_plazo;
use base::MS_POR_MINUTO;

impl Nucleo {
    pub(super) fn configurar_renovacion(&mut self, p: &Peticion, heroe: u64, mercenario: u64, plazo: Option<u8>) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        if !self.estado.contratos.contratos.get(&mercenario).is_some_and(|c| c.es_personal() && c.lo_paga(heroe, None)) {
            return Err(Respuesta::rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato personal vigente contigo", v));
        }
        if self.estado.contratos.contratos.get(&mercenario).is_some_and(|c| c.juramentado) {
            return Err(Respuesta::rechazo(MERCENARIO_TIPO_DE_CONTRATO, "un contrato juramentado no vence: no se renueva", v));
        }
        if plazo.is_some_and(|dias| self.estado.reglas.economia.contratos.plazo(dias).is_none()) {
            return Err(Respuesta::rechazo(MERCENARIO_PLAZO_INVALIDO, "el plazo de la renovación es uno de los de la tabla", v));
        }
        if self.estado.contratos.renovacion_auto.get(&mercenario).copied() == plazo {
            return Err(Respuesta::sin_cambios(v));
        }
        match plazo {
            Some(dias) => self.estado.contratos.renovacion_auto.insert(mercenario, dias),
            None => self.estado.contratos.renovacion_auto.remove(&mercenario),
        };
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Heroe, mercenario);
        Ok(vec![])
    }

    pub(super) fn renovar_solo(&mut self, t: Instante, mercenario: u64) -> bool {
        let Some(&plazo) = self.estado.contratos.renovacion_auto.get(&mercenario) else { return false };
        let Some(c) = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.fin_aplazado.is_none()).cloned() else { return false };
        let Contratante::Heroe(comandante) = c.contratante else { return false };
        let Ok(renombre) = renombre_del_plazo(&self.estado.reglas.economia.contratos, c.trabajo, Some(plazo)) else { return false };
        let Ok(cobro) = self.a_cobrar(comandante, Bolsa::Monedas, mercenario, Some(plazo), true, self.estado.version) else { return false };
        self.pagar(comandante, Bolsa::Monedas, cobro);
        self.alargar_contrato(t, &c, comandante, plazo, renombre, cobro);
        true
    }

    pub(super) fn citar_avisos(&mut self, mercenario: u64, vence: Instante, ahora: Instante) {
        let citas: Vec<Instante> = self.estado.reglas.economia.contratos.lealtad.avisos.iter().map(|antes| vence - antes).filter(|&en| en > ahora).collect();
        citas.into_iter().for_each(|en| self.citar_contrato(mercenario, SucesoContrato::Aviso, en));
    }

    pub(super) fn aviso_de_vencimiento(&mut self, mercenario: u64, t: Instante) {
        let Some(c) = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.es_personal()) else { return };
        let (Some(vence), Some(comandante)) = (c.vence, c.comandante()) else { return };
        let Some(antes) = self.estado.reglas.economia.contratos.lealtad.avisos.iter().copied().find(|antes| vence - antes == t) else { return };
        let datos = vec![("comandante", comandante as i64), ("mercenario", mercenario as i64), ("horas", antes / (60 * MS_POR_MINUTO))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![comandante], ..EventoNucleo::nuevo("mercenarios.aviso_vencimiento", t, datos) });
    }
}

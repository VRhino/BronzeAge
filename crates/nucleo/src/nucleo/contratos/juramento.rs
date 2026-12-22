use super::*;
use crate::comando::PagarCon;

impl Nucleo {
    pub(super) fn juramentar(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, pagar_con: Option<PagarCon>) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.comandante() == Some(heroe) && c.fin_aplazado.is_none());
        let c = c.cloned().ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo"))?;
        if !c.es_personal() {
            return Err(rechazo(MERCENARIO_TIPO_DE_CONTRATO, "solo se juramenta un contrato personal: un cedido sigue siendo de su Facción"));
        }
        if c.juramentado {
            return Err(Respuesta::sin_cambios(v));
        }
        let d = &self.estado.reglas.economia.contratos;
        let valor = self.estado.contratos.lealtad.get(&(heroe, mercenario)).map_or(0, |l| l.valor);
        if valor < d.lealtad.tope {
            return Err(rechazo(MERCENARIO_SIN_LEALTAD, "para juramentarlo hace falta la lealtad al máximo"));
        }
        let dias = d.juramento_dias;
        let bolsa = self.bolsa_de_renovacion(t, heroe, &c, pagar_con)?;
        let cobro = self.a_cobrar(heroe, bolsa, mercenario, Some(dias), true, v)?;

        self.pagar(heroe, bolsa, cobro);
        let guardado = self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer");
        (guardado.juramentado, guardado.vence, guardado.retenido_hasta) = (true, None, None);
        self.estado.contratos.renovacion_auto.remove(&mercenario);
        self.reponer_tropa(t, mercenario);
        self.tocar_contratante(c.ambito, c.contratante, c.cedido_a);
        let (oro, monedas) = cobro;
        let datos = vec![("comandante", heroe as i64), ("mercenario", mercenario as i64), ("oro", oro), ("monedas", monedas)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, heroe], ..EventoNucleo::nuevo("mercenarios.juramentado", t, datos) });
        Ok(vec![])
    }
}

use super::*;
use crate::nucleo::escolta_mercenaria::Sale;
use crate::nucleo::flota::rechazo_de_caravana;

impl Nucleo {
    pub(super) fn anadir_mercenario_a_caravana(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let i = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        self.estado.comercio.flota[i].exigir_disponible_escoltable().map_err(|e| {
            let (c, m) = rechazo_de_caravana(e);
            Respuesta::rechazo(c, m, v)
        })?;
        if !self.es_marcado(mercenario) {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_SIN_CONTRATO, "ese héroe no es un mercenario contratado", v));
        }
        self.comprobar_entrada_en_caravana(t, mercenario, caravana)?;
        match self.ordenar_mercenario(t, p, heroe, &[mercenario], TipoOrden::Guardar, Objetivo::Caravana(caravana)) {
            Ok(_) => {}
            Err(r) if matches!(r.resultado, Resultado::SinCambios) => {}
            Err(r) => return Err(r),
        }
        self.entrar_en_caravana(t, mercenario, caravana)?;
        Ok(vec![])
    }

    pub(super) fn quitar_mercenario_de_caravana(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let k = self.estado.comercio.caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        if !k.escolta_mercenarios.contains(&mercenario) {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_NO_VA_EN_LA_CARAVANA, "ese mercenario no va en la caravana", v));
        }
        let c = self.estado.contratos.contratos.get(&mercenario).ok_or_else(|| Respuesta::rechazo(rechazos::MERCENARIO_SIN_CONTRATO, "no tiene contrato vigente", v))?;
        if c.comandante() != Some(heroe) && c.firmado_por != heroe && !c.orden.is_some_and(|o| o.dada_por == heroe) {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_SIN_ALCANCE, "solo lo saca quien lo puso: su comandante o quien firmó su contrato", v));
        }
        self.sacar_de_la_escolta(t, mercenario, caravana);
        Ok(vec![])
    }

    pub(super) fn sacar_de_la_escolta(&mut self, t: Instante, mercenario: u64, caravana: u64) {
        let sale = self.estado.comercio.caravana(caravana).map(|k| if Self::parada_en_su_origen(k) { Sale::EnLaPlaza } else { Sale::AlMapa });
        self.soltar_orden_de_caravana(mercenario, t, caravana);
        if let Some(sale) = sale {
            self.salir_de_caravana(t, mercenario, caravana, sale);
        }
    }

    pub(super) fn entrar_en_caravana_por_orden(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        if !self.es_marcado(heroe) {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_SIN_CONTRATO, "solo un mercenario contratado entra en una caravana por su orden", self.estado.version));
        }
        self.entrar_en_caravana(t, heroe, caravana)?;
        Ok(vec![])
    }
}

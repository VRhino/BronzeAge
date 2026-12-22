use super::*;
use ::mercenarios::{Ambito, Cesion, Puesto};

impl Nucleo {
    fn tocar_plaza_del_contrato(&mut self, mercenario: u64) {
        if let Some(Ambito::Plaza(plaza)) = self.estado.contratos.contratos.get(&mercenario).map(|c| c.ambito) {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
    }

    fn tocar_cesion(&mut self, mercenario: u64, a: u64) {
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, a);
        self.tocar_plaza_del_contrato(mercenario);
    }

    fn hecho_de_cesion(&mut self, t: Instante, codigo: &'static str, mercenario: u64, a: u64, heroes: Vec<u64>, mut datos: Vec<(&'static str, i64)>) {
        datos.extend([("mercenario", mercenario as i64), ("comandante", a as i64)]);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    pub(super) fn proponer_cesion(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, a: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion) && c.fin_aplazado.is_none());
        let c = c.ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción, o está a punto de acabarlo"))?;
        if !self.puestos_de(heroe).iter().any(|x| matches!(x, Puesto::Rey | Puesto::Embajador)) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey o el Embajador ceden a un permanente"));
        }
        if c.trabajo != Trabajo::Permanente {
            return Err(rechazo(MERCENARIO_TIPO_DE_CONTRATO, "solo se cede a un permanente: el temporal no se cede"));
        }
        if c.cedido_a.is_some() || self.estado.contratos.cesiones.contains_key(&mercenario) {
            return Err(rechazo(MERCENARIO_CEDIDO, "ya está cedido o tiene una propuesta de cesión abierta"));
        }
        if self.es_bot(a) {
            return Err(rechazo(MERCENARIO_SOLO_JUGADORES, "el Séquito es de héroes jugadores: un bot no recibe una cesión"));
        }
        if faccion.is_none() || self.heroe(a).is_none_or(|h| h.sintetico || h.faccion != faccion) {
            return Err(rechazo(MERCENARIO_OBJETIVO_INVALIDO, "solo se cede a un ciudadano de la Facción"));
        }

        let hasta = t + self.estado.reglas.economia.contratos.plazo_cesion;
        self.estado.contratos.cesiones.insert(mercenario, Cesion { a, por: heroe, hasta, aceptada: false });
        self.citar_contrato(mercenario, SucesoContrato::VenceCesion, hasta);
        self.tocar_cesion(mercenario, a);
        self.hecho_de_cesion(t, "mercenarios.cesion_propuesta", mercenario, a, vec![mercenario, a, heroe], vec![("propone", heroe as i64), ("vence", hasta)]);
        Ok(vec![])
    }

    pub(super) fn responder_cesion(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, acepta: bool) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let cesion = self.estado.contratos.cesiones.get(&mercenario).filter(|x| x.a == heroe && !x.aceptada).copied();
        let cesion = cesion.ok_or_else(|| rechazo(MERCENARIO_SIN_CESION, "no tienes una propuesta de cesión sin contestar de ese mercenario"))?;
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        if !self.estado.contratos.contratos.get(&mercenario).is_some_and(|c| c.lo_paga(heroe, faccion) && c.fin_aplazado.is_none()) {
            return Err(rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario ya no tiene un contrato vigente con tu Facción, o está a punto de acabarlo"));
        }
        if self.es_bot(heroe) {
            return Err(rechazo(MERCENARIO_SOLO_JUGADORES, "el Séquito es de héroes jugadores: un bot no recibe una cesión"));
        }
        if acepta && self.sequito_lleno(heroe) {
            return Err(rechazo(MERCENARIO_SEQUITO_LLENO, "tu Séquito no tiene plaza libre"));
        }

        let en_batalla = self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario);
        let datos = vec![("acepta", i64::from(acepta)), ("reservada", i64::from(acepta && en_batalla))];
        self.hecho_de_cesion(t, "mercenarios.cesion_respondida", mercenario, heroe, vec![mercenario, heroe, cesion.por], datos);
        match (acepta, en_batalla) {
            (false, _) => {
                self.estado.contratos.cesiones.remove(&mercenario);
            }
            (true, true) => self.estado.contratos.cesiones.get_mut(&mercenario).expect("lo acabamos de leer").aceptada = true,
            (true, false) => self.ceder(t, mercenario),
        }
        self.tocar_cesion(mercenario, heroe);
        Ok(vec![])
    }

    pub(super) fn acabar_cesion(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion));
        let c = c.ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        let Some(comandante) = c.cedido_a else { return Err(rechazo(MERCENARIO_SIN_CESION, "ese mercenario no está cedido")) };
        if comandante != heroe && !self.puestos_de(heroe).iter().any(|x| matches!(x, Puesto::Rey | Puesto::Embajador)) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "una cesión la acaba su comandante o el Rey o el Embajador"));
        }
        if c.devolucion_aplazada {
            return Err(Respuesta::sin_cambios(v));
        }
        self.devolver_al_pool(t, mercenario);
        Ok(vec![])
    }

    pub(super) fn devolver_o_aplazar(&mut self, t: Instante, mercenario: u64) {
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien se devuelve tiene contrato");
        let (comandante, f) = (c.cedido_a.expect("quien se devuelve está cedido"), c.faccion().expect("un cedido es de una Facción"));
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").devolucion_aplazada = true;
        } else {
            self.soltar_lo_fijado(t, mercenario, comandante);
            let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer");
            (c.cedido_a, c.devolucion_aplazada) = (None, false);
            self.reiniciar_orden_del_cedido(t, mercenario);
            self.reconectar_mercenario(t, mercenario);
            self.hecho_de_cesion(t, "mercenarios.cesion_acabada", mercenario, comandante, vec![mercenario, comandante], vec![("faccion", i64::from(f))]);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, comandante);
        self.tocar_plaza_del_contrato(mercenario);
    }

    fn ceder(&mut self, t: Instante, mercenario: u64) {
        let Cesion { a, .. } = self.estado.contratos.cesiones.remove(&mercenario).expect("quien se cede tiene una propuesta");
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien se cede tiene contrato");
        c.cedido_a = Some(a);
        let f = c.faccion().expect("un permanente es de una Facción");
        self.reiniciar_orden_del_cedido(t, mercenario);
        self.tocar_cesion(mercenario, a);
        self.hecho_de_cesion(t, "mercenarios.cedido", mercenario, a, vec![mercenario, a], vec![("faccion", i64::from(f))]);
    }

    pub(super) fn vence_cesion(&mut self, mercenario: u64, t: Instante) {
        let Some(cesion) = self.estado.contratos.cesiones.get(&mercenario).filter(|x| x.hasta == t && !x.aceptada).copied() else { return };
        self.estado.contratos.cesiones.remove(&mercenario);
        self.tocar_cesion(mercenario, cesion.a);
        self.hecho_de_cesion(t, "mercenarios.cesion_caducada", mercenario, cesion.a, vec![mercenario, cesion.a, cesion.por], vec![]);
    }

    pub(super) fn vigilar_cesiones(&mut self, t: Instante) {
        if self.tr.tocados.de(Clase::Batalla).is_empty() {
            return;
        }
        let libre = |n: &Self, m: u64| !n.heroe_en_batalla(m) && !n.tropa_en_batalla(m);
        let aceptadas: Vec<(u64, Cesion)> = self.estado.contratos.cesiones.iter().filter(|(&m, x)| x.aceptada && libre(self, m)).map(|(&m, &x)| (m, x)).collect();
        for (mercenario, cesion) in aceptadas {
            let de_la_faccion = self.estado.contratos.contratos[&mercenario].faccion();
            if self.heroe(cesion.a).is_some_and(|h| h.faccion.is_some() && h.faccion == de_la_faccion) {
                self.ceder(t, mercenario);
            } else {
                self.estado.contratos.cesiones.remove(&mercenario);
                self.tocar_cesion(mercenario, cesion.a);
                self.hecho_de_cesion(t, "mercenarios.cesion_caducada", mercenario, cesion.a, vec![mercenario, cesion.a, cesion.por], vec![]);
            }
        }
        let devueltos: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.devolucion_aplazada && libre(self, c.mercenario)).map(|c| c.mercenario).collect();
        for mercenario in devueltos {
            self.devolver_al_pool(t, mercenario);
        }
    }
}

//! La cesión de un permanente del pool al Séquito de un ciudadano (Mercenarios_Por_Contrato §6.7; Sequito.md §6.3).
//!
//! # El ciclo
//! El pool son los permanentes de la Facción sin ceder: no es un lugar, y mientras están en él siguen a las órdenes de los cargos. El Rey o el Embajador proponen ceder uno a un ciudadano
//! jugador de la Facción ([`Nucleo::proponer_cesion`]); la propuesta dura `plazoCesionHoras` (cita `VenceCesion`) y un mercenario tiene como mucho una. El ciudadano la acepta o la rechaza
//! ([`Nucleo::responder_cesion`]); aceptar pide una plaza libre en su Séquito y, si el mercenario combate, la reserva y la cesión se hace al acabar la batalla
//! ([`Nucleo::vigilar_cesiones`]). La cesión no es un contrato nuevo: el permanente sigue siendo ciudadano marcado de la Facción y su contrato, de ella; solo cambia quién le ordena
//! (`Contrato::cedido_a`). Acaba cuando el Rey o el Embajador la revocan o el comandante la devuelve ([`Nucleo::acabar_cesion`]) o cuando el comandante deja la Facción
//! ([`Nucleo::sequito_sigue_a_su_comandante`]): vuelve al pool sin despido ni espera de recontrato. Cualquiera de esos fines espera a que acabe la batalla del cedido
//! (`Contrato::devolucion_aplazada`). Si acaba su contrato, sale del Séquito y de la Facción como cualquier permanente.
//!
//! # Quién lo oye
//! Las propuestas y sus respuestas, el mercenario, quien la propuso y a quien se propuso; la cesión y su fin, el mercenario, su comandante y la Facción entera: los miembros ven quién tiene
//! cedido a quién.

use super::*;
use ::mercenarios::{Cesion, Puesto};

impl Nucleo {
    /// ¿No cabe otro mercenario en el Séquito de `heroe`? Cuenta a los suyos y las plazas que reservan las cesiones ya aceptadas que esperan a que acabe una batalla.
    pub(super) fn sequito_lleno(&self, heroe: u64) -> bool {
        let reservadas = self.estado.contratos.cesiones.values().filter(|c| c.aceptada && c.a == heroe).count();
        self.sequito_de(heroe).len() + reservadas >= self.plazas_de_sequito(heroe)
    }

    /// Toca lo que lee la proyección de una propuesta: el mercenario, su Facción (que ve el pool en sus contratos) y a quien se propuso (que la ve entre las suyas).
    fn tocar_cesion(&mut self, mercenario: u64, a: u64) {
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, a);
        if let Some(f) = self.estado.contratos.contratos.get(&mercenario).and_then(Contrato::faccion) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
    }

    /// Un hecho de una cesión: lo oyen `heroes` y la Facción que nombre `datos` con la clave `faccion`, y lleva al mercenario, al comandante y lo que añada `datos`.
    fn hecho_de_cesion(&mut self, t: Instante, codigo: &'static str, mercenario: u64, a: u64, heroes: Vec<u64>, mut datos: Vec<(&'static str, i64)>) {
        datos.extend([("mercenario", mercenario as i64), ("comandante", a as i64)]);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    /// `proponer_cesion` (Sequito.md §6.3): el Rey o el Embajador proponen ceder un permanente del pool de su Facción a `a`, un ciudadano jugador de ella, que puede ser el mismo. El mercenario sigue
    /// trabajando y no se reserva plaza. Un permanente con una propuesta abierta o ya cedido no admite otra.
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

    /// `responder_cesion`: el ciudadano a quien se propuso acepta o rechaza. Aceptar es gratis y pide una plaza libre en su Séquito (`mercenario.sequito_lleno`); con el mercenario en batalla, la
    /// plaza se reserva y la cesión se hace al acabar. Se comprueba además que siga siendo ciudadano de la Facción del contrato y que éste siga vigente.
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

    /// `acabar_cesion`: el Rey o el Embajador revocan la cesión de un permanente de su Facción, o su comandante la devuelve. Vuelve al pool sin despido ni espera de recontrato; si combate, cuando acabe
    /// la batalla. Quien la acaba otra vez estando ya aplazada no cambia nada.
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

    /// El cedido `mercenario` vuelve al pool, o lo aplaza hasta que acabe su batalla (`devolucion_aplazada`; lo cumple [`Nucleo::vigilar_cesiones`]). Sus órdenes se cancelan y recupera la inicial de su
    /// contrato de permanente. Ni es un despido ni abre la espera de recontrato. El contrato ha de existir y estar cedido.
    pub(in crate::nucleo) fn devolver_al_pool(&mut self, t: Instante, mercenario: u64) {
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien se devuelve tiene contrato");
        let (comandante, f) = (c.cedido_a.expect("quien se devuelve está cedido"), c.faccion().expect("un cedido es de una Facción"));
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").devolucion_aplazada = true;
        } else {
            self.soltar_lo_fijado(t, mercenario, comandante);
            let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer");
            (c.cedido_a, c.devolucion_aplazada) = (None, false);
            self.reiniciar_orden(t, mercenario);
            self.hecho_de_cesion(t, "mercenarios.cesion_acabada", mercenario, comandante, vec![mercenario, comandante], vec![("faccion", i64::from(f))]);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, comandante);
        self.tr.tocar(Clase::Faccion, u64::from(f));
    }

    /// Hace efectiva la cesión aceptada de `mercenario`: queda cedido, se cancelan sus órdenes de antes y empieza acompañando a su comandante.
    fn ceder(&mut self, t: Instante, mercenario: u64) {
        let Cesion { a, .. } = self.estado.contratos.cesiones.remove(&mercenario).expect("quien se cede tiene una propuesta");
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien se cede tiene contrato");
        c.cedido_a = Some(a);
        let f = c.faccion().expect("un permanente es de una Facción");
        self.reiniciar_orden(t, mercenario);
        self.tocar_cesion(mercenario, a);
        self.hecho_de_cesion(t, "mercenarios.cedido", mercenario, a, vec![mercenario, a], vec![("faccion", i64::from(f))]);
    }

    /// Vence el plazo de la propuesta de cesión de `mercenario` (`SucesoContrato::VenceCesion`): si sigue abierta y venciendo en `t`, caduca y el mercenario vuelve a estar disponible; si se contestó, o
    /// es otra propuesta, esta cita quedó vieja.
    pub(super) fn vence_cesion(&mut self, mercenario: u64, t: Instante) {
        let Some(cesion) = self.estado.contratos.cesiones.get(&mercenario).filter(|x| x.hasta == t && !x.aceptada).copied() else { return };
        self.estado.contratos.cesiones.remove(&mercenario);
        self.tocar_cesion(mercenario, cesion.a);
        self.hecho_de_cesion(t, "mercenarios.cesion_caducada", mercenario, cesion.a, vec![mercenario, cesion.a, cesion.por], vec![]);
    }

    /// Al cerrar cada versión en que acabó una batalla: las cesiones aceptadas cuyo mercenario ya no combate se hacen efectivas (si su comandante sigue siendo ciudadano de la Facción del contrato; si no,
    /// caducan) y las devoluciones aplazadas se cumplen.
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

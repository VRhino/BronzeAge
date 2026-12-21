use super::puerta::Desenlace;
use super::*;
use crate::codec_contratos::tipo_orden_a_u8;
use crate::estado::Dato;
use ::mercenarios::contrato::orden_inicial;
use ::mercenarios::orden::{admite, comandante_ordena, puesto_para_ordenar, sustituye, ErrorOrden};
use ::mercenarios::{Ambito, Contrato, Orden, Puesto};
use militar::heroe::Residencia;
use std::collections::BTreeSet;

const MAXIMO_POR_ORDEN: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Caducidad {
    Plazo,
    ObjetivoPerdido,
    Salida,
    Cesion,
}

impl Caducidad {
    fn id(self) -> &'static str {
        match self {
            Caducidad::Plazo => "plazo",
            Caducidad::ObjetivoPerdido => "objetivo",
            Caducidad::Salida => "salida",
            Caducidad::Cesion => "cesion",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cierre {
    Cumplida,
    Caducada(Caducidad),
}

fn rechazo_de_orden(e: ErrorOrden) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorOrden::ObjetivoInvalido => (MERCENARIO_OBJETIVO_INVALIDO, "el objetivo no es de la clase que pide esa orden o no es de quien debe ser"),
        ErrorOrden::FueraDeContrato => (MERCENARIO_ORDEN_FUERA_DE_CONTRATO, "su trabajo no admite esa orden"),
        ErrorOrden::SinAlcance => (MERCENARIO_SIN_ALCANCE, "ninguno de tus cargos alcanza a ese mercenario con esa orden"),
    }
}

impl Nucleo {
    pub(super) fn plaza_de_residencia(&self, heroe: u64) -> Option<u64> {
        match self.heroe(heroe)?.heroe.residencia {
            Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
            _ => None,
        }
    }

    pub(super) fn va_dentro_de(&self, heroe: u64, objetivo: &Objetivo) -> bool {
        match *objetivo {
            Objetivo::Ejercito(id) => self.ejercito(id).is_some_and(|e| e.columna.participa(heroe)),
            Objetivo::Convocatoria(id) => self.convocatoria(id).is_some_and(|c| c.integrantes.iter().any(|i| i.heroe == heroe)),
            Objetivo::Caravana(id) => self.heroe(heroe).is_some_and(|h| h.heroe.presencia.ubicacion == militar::presencia::Ubicacion::Caravana(id)),
            _ => false,
        }
    }

    fn caducidad_de(&self, c: &Contrato, o: &Orden) -> Option<Caducidad> {
        let Some(s) = self.situacion(&o.objetivo) else { return Some(Caducidad::ObjetivoPerdido) };
        let ya_no_es_suyo = self.faccion_del_contrato(c).is_none_or(|f| s.duena != Some(f));
        match o.tipo {
            TipoOrden::Guardar => ya_no_es_suyo.then_some(Caducidad::ObjetivoPerdido),
            TipoOrden::Atacar => None,
            TipoOrden::Unirse if matches!(o.objetivo, Objetivo::Heroe(_)) => None,
            TipoOrden::Unirse if ya_no_es_suyo => Some(Caducidad::ObjetivoPerdido),
            TipoOrden::Unirse => (o.unido && !self.va_dentro_de(c.mercenario, &o.objetivo)).then_some(Caducidad::Salida),
        }
    }

    fn inicial_de(&self, c: &Contrato, t: Instante) -> Option<Orden> {
        let orden = orden_inicial(&self.estado.reglas.economia.contratos, c, t)?;
        self.caducidad_de(c, &orden).is_none().then_some(orden)
    }

    fn tocada(&self, c: &Contrato, o: &Orden) -> bool {
        let tocados = &self.tr.tocados;
        self.faccion_del_contrato(c).is_some_and(|f| tocados.contiene(Clase::Faccion, u64::from(f))) || {
            let (clase, id) = entidad_de(&o.objetivo);
            tocados.contiene(clase, id)
        }
    }

    pub(super) fn fijar_orden(&mut self, mercenario: u64, orden: Option<Orden>) {
        let orden = orden.map(|o| Orden { unido: o.unido || (o.tipo == TipoOrden::Unirse && self.va_dentro_de(mercenario, &o.objetivo)), ..o });
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien recibe o pierde una orden tiene contrato");
        let anterior = std::mem::replace(&mut c.orden, orden);
        let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);
        if let Some(vence) = orden.and_then(|o| o.vence) {
            self.citar_contrato(mercenario, SucesoContrato::VenceOrden, vence);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tocar_contratante(ambito, contratante, cedido_a);
        anterior.into_iter().chain(orden).for_each(|o| self.tocar_objetivo(&o.objetivo));
        self.despertar_mercenario(mercenario);
    }

    pub(super) fn hecho_de_orden(&mut self, t: Instante, codigo: &'static str, mercenario: u64, o: &Orden, valores: Vec<(&'static str, Dato)>) {
        let datos = vec![("mercenario", mercenario as i64), ("ordenante", o.dada_por as i64), ("tipo", i64::from(tipo_orden_a_u8(o.tipo)))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, o.dada_por], valores, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    fn cerrar_orden(&mut self, t: Instante, mercenario: u64, cierre: Cierre) {
        let Some((c, cerrada)) = self.estado.contratos.contratos.get(&mercenario).and_then(|c| Some((c, c.orden?))) else { return };
        let inicial = self.inicial_de(c, t);
        match cierre {
            Cierre::Cumplida => self.hecho_de_orden(t, "mercenarios.orden_cumplida", mercenario, &cerrada, vec![]),
            Cierre::Caducada(motivo) => self.hecho_de_orden(t, "mercenarios.orden_caducada", mercenario, &cerrada, vec![("motivo", Dato::Texto(motivo.id().into()))]),
        }
        self.fijar_orden(mercenario, inicial);
    }

    pub(super) fn reiniciar_orden(&mut self, t: Instante, mercenario: u64) {
        if self.orden_de(mercenario).is_some() {
            self.cerrar_orden(t, mercenario, Cierre::Caducada(Caducidad::Cesion));
        } else {
            let inicial = self.inicial_de(&self.estado.contratos.contratos[&mercenario], t);
            self.fijar_orden(mercenario, inicial);
        }
    }

    fn comprobar_lista(mercenarios: &[u64], v: u64) -> Result<(), Respuesta> {
        if !(1..=MAXIMO_POR_ORDEN).contains(&mercenarios.len()) || mercenarios.iter().collect::<BTreeSet<_>>().len() != mercenarios.len() {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_LISTA_INVALIDA, format!("una orden lleva de 1 a {MAXIMO_POR_ORDEN} mercenarios, sin repetir"), v));
        }
        Ok(())
    }

    pub(super) fn ordenar_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        Self::comprobar_lista(mercenarios, v)?;
        if tipo == TipoOrden::Guardar {
            let plaza = match objetivo {
                Objetivo::Plaza(a) => Some(a),
                Objetivo::Pueblo(x) => self.pueblo(x).map(|(a, _)| a),
                Objetivo::Avanzada(x) => self.avanzada(x).and_then(|(madre, _)| madre),
                Objetivo::Caravana(x) => self.caravana(x).map(|c| u64::from(c.origen)),
                _ => None,
            };
            if let Some(plaza) = plaza {
                self.rechazar_si_tomada(p, plaza)?;
            }
        }
        let d = self.estado.reglas.economia.contratos.clone();
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let puestos = self.puestos_de(heroe);
        let situacion = self.situacion(&objetivo);
        let mut nuevos = Vec::new();
        for &m in mercenarios {
            let nombra = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, format!("{}: {mensaje}", ids::heroe(m)), v);
            let de_orden = |e: ErrorOrden| {
                let (codigo, mensaje) = rechazo_de_orden(e);
                nombra(codigo, mensaje)
            };
            let c = self.estado.contratos.contratos.get(&m).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| nombra(MERCENARIO_SIN_CONTRATO, "no tiene un contrato vigente contigo ni con tu Facción"))?;
            if let Ambito::Plaza(suya) = c.ambito {
                self.rechazar_si_tomada(p, suya)?;
            }
            let s = situacion.as_ref().ok_or_else(|| nombra(MERCENARIO_OBJETIVO_INVALIDO, "el objetivo no existe"))?;
            let puesto = if c.comandante() == Some(heroe) {
                comandante_ordena(faccion, heroe, tipo, &objetivo, s).map_err(de_orden).map(|()| None)?
            } else {
                Some(puesto_para_ordenar(c, &puestos, tipo, &objetivo, s, heroe).map_err(de_orden)?)
            };
            admite(&d, c, tipo).map_err(de_orden)?;
            if c.orden.is_some_and(|o| o.tipo == tipo && o.objetivo == objetivo) {
                continue;
            }
            if !puesto.is_none_or(|p| sustituye(c.orden.as_ref(), p)) {
                return Err(nombra(MERCENARIO_ORDEN_DE_MAS_RANGO, "su orden vigente la dio un cargo de más rango que el tuyo"));
            }
            nuevos.push((m, puesto));
        }
        if nuevos.is_empty() {
            return Err(Respuesta::sin_cambios(v));
        }

        let vence = (tipo == TipoOrden::Atacar).then_some(t + d.plazo_orden);
        for (m, puesto) in nuevos {
            let orden = Orden { tipo, objetivo, dada_por: heroe, puesto, dada_en: t, vence, unido: false };
            self.fijar_orden(m, Some(orden));
            self.hecho_de_orden(t, "mercenarios.ordenado", m, &orden, vec![]);
        }
        Ok(vec![])
    }

    pub(super) fn terminar_orden_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenarios: &[u64]) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        Self::comprobar_lista(mercenarios, v)?;
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let puestos = self.puestos_de(heroe);
        let mut terminadas = Vec::new();
        for &m in mercenarios {
            let nombra = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, format!("{}: {mensaje}", ids::heroe(m)), v);
            let c = self.estado.contratos.contratos.get(&m).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| nombra(MERCENARIO_SIN_CONTRATO, "no tiene un contrato vigente contigo ni con tu Facción"))?;
            let inicial = self.inicial_de(c, t).map(|i| (i.tipo, i.objetivo));
            let o = c.orden.filter(|o| inicial != Some((o.tipo, o.objetivo))).ok_or_else(|| nombra(MERCENARIO_SIN_ORDEN, "no tiene una orden que terminar"))?;
            if c.comandante() != Some(heroe) {
                let s = self.situacion(&o.objetivo).ok_or_else(|| nombra(MERCENARIO_OBJETIVO_INVALIDO, "el objetivo de su orden ya no existe"))?;
                let puesto = puesto_para_ordenar(c, &puestos, o.tipo, &o.objetivo, &s, heroe).map_err(|e| {
                    let (codigo, mensaje) = rechazo_de_orden(e);
                    nombra(codigo, mensaje)
                })?;
                if !sustituye(Some(&o), puesto) {
                    return Err(nombra(MERCENARIO_ORDEN_DE_MAS_RANGO, "su orden vigente la dio un cargo de más rango que el tuyo"));
                }
            }
            terminadas.push((m, o));
        }
        for (m, o) in terminadas {
            match (o.tipo, o.objetivo) {
                (TipoOrden::Guardar, Objetivo::Caravana(caravana)) => self.sacar_de_la_escolta(t, m, caravana),
                (_, objetivo) => {
                    let inicial = self.inicial_de(&self.estado.contratos.contratos[&m], t);
                    self.fijar_orden(m, inicial);
                    // shortcut: si no puede salir ahora se queda en el ejército o la convocatoria ya sin orden, mejorarlo si se nota.
                    match objetivo {
                        Objetivo::Convocatoria(_) if self.estado.militar.convocatoria_de(m).is_some() => drop(self.separar_de_convocatoria(t, m)),
                        Objetivo::Ejercito(_) if self.va_dentro_de(m, &objetivo) => drop(self.separar_del_ejercito(t, m)),
                        _ => {}
                    }
                }
            }
            self.hecho_de_orden(t, "mercenarios.orden_terminada", m, &o, vec![("terminada_por", Dato::Numero(heroe as i64))]);
        }
        Ok(vec![])
    }

    pub(super) fn mudar_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, plaza: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, mensaje, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        if !self.puestos_de(heroe).iter().any(|x| matches!(x, Puesto::Rey | Puesto::Embajador)) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey o el Embajador mudan a un permanente"));
        }
        if c.trabajo != Trabajo::Permanente {
            return Err(rechazo(MERCENARIO_TIPO_DE_CONTRATO, "solo se muda a un permanente: el temporal sigue en su campamento"));
        }
        if c.cedido_a.is_some() {
            return Err(rechazo(MERCENARIO_CEDIDO, "está cedido a un Séquito: para mudarlo hay que revocar antes la cesión"));
        }
        if self.estado.asentamientos.get(&plaza).is_none_or(|a| Some(a.faccion) != c.faccion()) {
            return Err(rechazo(MERCENARIO_OBJETIVO_INVALIDO, "el permanente reside en una plaza de la Facción"));
        }
        if self.plaza_de_residencia(mercenario) == Some(plaza) && c.ambito == Ambito::Plaza(plaza) {
            return Err(Respuesta::sin_cambios(v));
        }

        self.trasladar_permanente(mercenario, plaza);
        let datos = vec![("mercenario", mercenario as i64), ("ordenante", heroe as i64), ("plaza", plaza as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, heroe], ..EventoNucleo::nuevo("mercenarios.mudado", t, datos) });
        Ok(vec![])
    }

    pub(super) fn trasladar_permanente(&mut self, mercenario: u64, plaza: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let vieja = self.plaza_de_residencia(mercenario);
        let guardaba_la_vieja = c.orden.filter(|o| o.tipo == TipoOrden::Guardar && vieja.is_some_and(|a| o.objetivo == Objetivo::Plaza(a)));
        let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);

        if vieja != Some(plaza) {
            self.mudar_de_residencia(mercenario, Some(Residencia::Asentamiento(plaza as u32)));
        }
        self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").ambito = Ambito::Plaza(plaza);
        self.tocar_contratante(ambito, contratante, cedido_a);
        self.tocar_contratante(Ambito::Plaza(plaza), contratante, cedido_a);
        if let Some(o) = guardaba_la_vieja {
            self.fijar_orden(mercenario, Some(Orden { objetivo: Objetivo::Plaza(plaza), ..o }));
        }
        self.despertar_mercenario(mercenario);
    }

    pub(super) fn acabar_guardia_de_caravana(&mut self, mercenario: u64, t: Instante, caravana: u64) {
        let Some(c) = self.estado.contratos.contratos.get(&mercenario) else { return };
        if !c.orden.is_some_and(|o| o.tipo == TipoOrden::Guardar && o.objetivo == Objetivo::Caravana(caravana)) {
            return;
        }
        let inicial = self.inicial_de(c, t);
        self.fijar_orden(mercenario, inicial);
    }

    pub(super) fn cumplir_ataques(&mut self, t: Instante, d: &Desenlace) {
        for &h in d.atacantes {
            let cumple = self.estado.contratos.contratos.get(&h).and_then(|c| c.orden).is_some_and(|o| o.tipo == TipoOrden::Atacar && d.atacados.contains(&o.objetivo));
            if cumple {
                self.cerrar_orden(t, h, Cierre::Cumplida);
            }
        }
    }

    pub(super) fn vigilar_ordenes(&mut self, t: Instante) {
        let tocadas: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.orden.is_some_and(|o| self.tocada(c, &o))).map(|c| c.mercenario).collect();
        for m in tocadas {
            self.vigilar_orden(t, m);
        }
    }

    pub(super) fn vigilar_orden(&mut self, t: Instante, mercenario: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let Some(o) = c.orden else { return };
        match self.caducidad_de(c, &o) {
            Some(motivo) => self.cerrar_orden(t, mercenario, Cierre::Caducada(motivo)),
            None if o.tipo == TipoOrden::Unirse && !o.unido && self.va_dentro_de(mercenario, &o.objetivo) => self.fijar_orden(mercenario, Some(Orden { unido: true, ..o })),
            None => {}
        }
    }

    pub(super) fn pasar_a_ejercito(&mut self, convocatoria: u64, ejercito: u64) {
        let (antes, ahora) = (Objetivo::Convocatoria(convocatoria), Objetivo::Ejercito(ejercito));
        let mut cambiados = Vec::new();
        for c in self.estado.contratos.contratos.values_mut() {
            let mut cambia = false;
            if c.objetivo == antes {
                c.objetivo = ahora;
                cambia = true;
            }
            if let Some(o) = c.orden.as_mut().filter(|o| o.objetivo == antes) {
                o.objetivo = ahora;
                cambia = true;
            }
            if cambia {
                cambiados.push((c.mercenario, c.ambito, c.contratante, c.cedido_a));
            }
        }
        if !cambiados.is_empty() {
            self.tocar_objetivo(&ahora);
        }
        for (mercenario, ambito, contratante, cedido_a) in cambiados {
            self.despertar_mercenario(mercenario);
            self.tr.tocar(Clase::Heroe, mercenario);
            self.tocar_contratante(ambito, contratante, cedido_a);
        }
    }

    pub(super) fn vence_orden(&mut self, mercenario: u64, t: Instante) {
        let vence = self.estado.contratos.contratos.get(&mercenario).and_then(|c| c.orden).is_some_and(|o| o.vence == Some(t));
        if vence {
            self.cerrar_orden(t, mercenario, Cierre::Caducada(Caducidad::Plazo));
        }
    }
}

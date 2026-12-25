use super::*;
use crate::codec_contratos::trabajo_a_u8;
use crate::estado::Dato;
use crate::nucleo::dentro::MOTIVO_PUERTA_CERRADA;
use ::mercenarios::contrato::gestiona;
use ::mercenarios::{Ambito, Contrato, Fin, Terminado};
use militar::columna::TipoColumna;
use militar::heroe::Residencia;

fn motivo(fin: Fin) -> &'static str {
    match fin {
        Fin::Plazo => "plazo",
        Fin::Despido => "despido",
        Fin::PlazaPerdida => "plaza_perdida",
        Fin::SinCiudadanos => "sin_ciudadanos",
        Fin::FaccionPerdida => "faccion_perdida",
    }
}

impl Nucleo {
    pub(super) fn despedir_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion));
        let c = c.ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        if c.faccion().is_some() && !gestiona(&self.puestos_de(heroe), c) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey, el Embajador y los cargos de la plaza del contrato lo despiden"));
        }
        if c.fin_aplazado.is_some() {
            return Err(Respuesta::sin_cambios(v));
        }
        self.terminar_contrato(t, mercenario, Fin::Despido);
        Ok(vec![])
    }

    pub(super) fn vence_contrato(&mut self, mercenario: u64, t: Instante) {
        let Some((retenido_hasta, vence, retiene)) = self.estado.contratos.contratos.get(&mercenario).map(|c| (c.retenido_hasta, c.vence, c.es_personal() && c.fin_aplazado.is_none())) else { return };
        if retenido_hasta == Some(t) {
            self.terminar_contrato(t, mercenario, Fin::Plazo);
        } else if retenido_hasta.is_none() && vence == Some(t) && !self.renovar_solo(t, mercenario) {
            if retiene {
                self.retener(t, mercenario);
            } else {
                self.terminar_contrato(t, mercenario, Fin::Plazo);
            }
        }
    }

    fn retener(&mut self, t: Instante, mercenario: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let (comandante, ambito, contratante, cedido_a) = (c.comandante().expect("el personal tiene comandante"), c.ambito, c.contratante, c.cedido_a);
        let valor = self.estado.contratos.lealtad.get(&(comandante, mercenario)).map_or(0, |l| l.valor);
        let hasta = t + self.estado.reglas.economia.contratos.lealtad.retencion(valor);
        self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").retenido_hasta = Some(hasta);
        self.citar_contrato(mercenario, SucesoContrato::Vence, hasta);
        self.tocar_contratante(ambito, contratante, cedido_a);
        self.tr.tocar(Clase::Heroe, mercenario);
        let datos = vec![("comandante", comandante as i64), ("mercenario", mercenario as i64), ("hasta", hasta)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], ..EventoNucleo::nuevo("mercenarios.retenido", t, datos) });
    }

    pub(super) fn vigilar_fines(&mut self, t: Instante) {
        let tocados = &self.tr.tocados;
        if [Clase::Faccion, Clase::Asentamiento, Clase::Batalla].into_iter().all(|c| tocados.de(c).is_empty()) {
            return;
        }
        let (mut acaban, mut a_la_capital, mut a_casa) = (Vec::new(), Vec::new(), Vec::new());
        for c in self.estado.contratos.contratos.values() {
            match self.fin_del_mundo(c) {
                Some(fin) => acaban.push((c.mercenario, fin)),
                None if c.trabajo == Trabajo::Permanente && c.fin_aplazado.is_none() && c.faccion().is_some_and(|f| self.plaza_caida(c, f)) => {
                    a_la_capital.extend(c.faccion().and_then(|f| self.capital_de(f)).map(|capital| (c.mercenario, capital)))
                }
                None if c.trabajo == Trabajo::Permanente
                    && c.faccion().is_some_and(|f| !self.reside_en_plaza_de(c.mercenario, f))
                    && self.heroe(c.mercenario).and_then(|h| h.heroe.residencia) != Some(Residencia::Campamento(c.campamento_base)) =>
                {
                    a_casa.push((c.mercenario, c.campamento_base))
                }
                None => {}
            }
        }
        for (mercenario, fin) in acaban {
            self.terminar_contrato(t, mercenario, fin);
        }
        for (mercenario, capital) in a_la_capital {
            self.trasladar_permanente(mercenario, capital);
        }
        for (mercenario, base) in a_casa {
            self.mudar_de_residencia(mercenario, Some(Residencia::Campamento(base)));
        }
    }

    pub(super) fn terminar_o_aplazar(&mut self, t: Instante, mercenario: u64, fin: Fin) {
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien acaba tiene contrato");
            c.fin_aplazado.get_or_insert(fin);
            let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);
            self.tr.tocar(Clase::Heroe, mercenario);
            self.tocar_contratante(ambito, contratante, cedido_a);
            return;
        }
        let c = self.estado.contratos.contratos.remove(&mercenario).expect("quien acaba tiene contrato");
        self.estado.contratos.renovacion_auto.remove(&mercenario);
        if let (Fin::Despido, Contratante::Heroe(comandante)) = (fin, c.contratante) {
            self.lealtad_por_despido(comandante, mercenario);
        }
        c.orden.iter().map(|o| o.objetivo).chain([c.objetivo]).for_each(|o| self.tocar_objetivo(&o));
        self.tocar_contratante(c.ambito, c.contratante, c.cedido_a);
        if let Some(comandante) = c.comandante() {
            // shortcut: el fin del contrato llama al Séquito para devolver lo prestado, invertirlo cuando el Séquito pueda acabar solo con el contrato.
            self.soltar_lo_fijado_al_acabar(t, mercenario, comandante);
        }
        if fin == Fin::Plazo {
            self.pieza_al_completar(t, &c);
        }
        self.repartir_puntos_solo(mercenario);
        if let Some(cesion) = self.estado.contratos.cesiones.remove(&mercenario) {
            self.tr.tocar(Clase::Heroe, cesion.a);
        }
        self.salir_de_su_caravana(t, mercenario);
        self.separar_de_su_columna(t, mercenario);
        let antes = c.faccion().or_else(|| self.estado.politica.facciones.faccion_de(mercenario));
        if self.estado.politica.facciones.marca_de(mercenario).is_some() {
            self.estado.politica.facciones.quitar(mercenario);
        }
        self.tras_cambiar_de_faccion(t, mercenario, antes);
        let base = Some(Residencia::Campamento(c.campamento_base));
        if self.heroe(mercenario).is_some_and(|h| matches!(h.heroe.residencia, Some(Residencia::Asentamiento(_))) || ((c.trabajo == Trabajo::Permanente || c.es_personal()) && h.heroe.residencia != base)) {
            self.mudar_de_residencia(mercenario, Some(Residencia::Campamento(c.campamento_base)));
        }
        self.echar_si_ya_no_entra(t, mercenario, MOTIVO_PUERTA_CERRADA);
        let apuntado = self.apuntar_al_acabar(t, &c, fin);
        self.apuntar_fin(t, &c, fin, apuntado);
        if let Some(faccion) = c.faccion() {
            self.disolver_si_vacia(t, faccion);
        }
        self.volver_a_casa(t, mercenario);
    }

    fn fin_del_mundo(&self, c: &Contrato) -> Option<Fin> {
        let mercenario = c.mercenario;
        if let Some(fin) = c.fin_aplazado {
            return (!self.heroe_en_batalla(mercenario) && !self.tropa_en_batalla(mercenario)).then_some(fin);
        }
        let faccion = c.faccion()?;
        let fs = &self.estado.politica.facciones;
        if fs.faccion_de(mercenario) != Some(faccion) || fs.marca_de(mercenario).is_none() {
            return Some(Fin::FaccionPerdida);
        }
        if self.plaza_caida(c, faccion) && (c.trabajo != Trabajo::Permanente || self.capital_de(faccion).is_none()) {
            return Some(Fin::PlazaPerdida);
        }
        fs.get(faccion).is_some_and(|f| f.sin_marca().next().is_none()).then_some(Fin::SinCiudadanos)
    }

    fn plaza_caida(&self, c: &Contrato, faccion: u32) -> bool {
        matches!(c.ambito, Ambito::Plaza(plaza) if self.estado.asentamientos.get(&plaza).is_none_or(|a| a.faccion != faccion))
    }

    fn reside_en_plaza_de(&self, heroe: u64, faccion: u32) -> bool {
        match self.heroe(heroe).and_then(|h| h.heroe.residencia) {
            Some(Residencia::Asentamiento(a)) => self.estado.asentamientos.get(&u64::from(a)).is_some_and(|p| p.faccion == faccion),
            Some(Residencia::Campamento(_)) | None => false,
        }
    }

    pub(super) fn separar_de_su_columna(&mut self, t: Instante, mercenario: u64) {
        if let Some(lider) = self.estado.militar.convocatoria_de(mercenario).map(|c| c.lider) {
            let resultado = if lider == mercenario { self.cancelar_convocatoria(t, mercenario) } else { self.separar_de_convocatoria(t, mercenario) };
            resultado.expect("el Líder de una convocatoria la cancela y quien va en ella se separa: ninguno falla");
        }
        let Ok((id, e)) = self.columna_a_bordo(mercenario) else { return };
        let c = &e.columna;
        if c.participantes.len() < 2 || (c.tipo != TipoColumna::Ejercito && !c.es_formacion()) {
            return;
        }
        if c.lider == mercenario {
            let sucesor = self.sucesor_automatico(c, mercenario).expect("queda otro participante");
            self.ceder_el_mando(t, id, mercenario, sucesor).expect("el sucesor va en la columna y no es el Líder");
        }
        self.separar_del_ejercito(t, mercenario).expect("va en un ejército con más gente y ya no es su Líder");
    }

    fn apuntar_fin(&mut self, t: Instante, c: &Contrato, fin: Fin, (renombre, palabra): (u32, bool)) {
        let d = &self.estado.reglas.economia.contratos;
        let (espera, valoracion) = (d.espera_recontrato, d.valoracion);
        let estado = &mut self.estado.contratos;
        let ficha = estado.fichas.get_mut(&c.mercenario).expect("la ficha nace con el primer ofrecimiento");
        if fin == Fin::Despido {
            ficha.historial.despidos += 1;
            estado.esperas.retain(|_, hasta| *hasta > t);
            estado.esperas.insert((c.mercenario, c.contratante), t + espera);
        } else {
            ficha.historial.terminados += 1;
        }
        estado.terminados.retain(|_, x| x.valorable_hasta > t);
        estado.terminados.insert((c.mercenario, c.contratante), Terminado { firmado_por: c.firmado_por, renombre, palabra, valorable_hasta: t + valoracion, valorado: false });
        self.tr.tocar(Clase::Heroe, c.mercenario);
        let datos = vec![Self::contratante_en_hecho(c.contratante), ("mercenario", c.mercenario as i64), ("trabajo", i64::from(trabajo_a_u8(c.trabajo)))];
        let valores = vec![("motivo", Dato::Texto(motivo(fin).into()))];
        let (mut heroes, facciones) = Self::oyen(c.mercenario, c.contratante);
        heroes.extend(c.cedido_a);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, facciones, valores, ..EventoNucleo::nuevo("mercenarios.terminado", t, datos) });
    }
}

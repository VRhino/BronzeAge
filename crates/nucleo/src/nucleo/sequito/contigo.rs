use super::*;
use crate::estado::SucesoContrato;
use ::mercenarios::{Contigo, Objetivo, Orden, TipoOrden};
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::{lugar_de, Lugar};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

use crate::nucleo::salidas::{Destino, Reservas};

enum Junto {
    Si,
    Nada,
    Despues(Instante),
}

impl Nucleo {
    fn comandante_contigo(&self, mercenario: u64) -> Option<u64> {
        let c = self.estado.contratos.contratos.get(&mercenario)?;
        let comandante = c.comandante()?;
        let contigo = c.orden.is_some_and(|o| o.tipo == TipoOrden::Unirse && o.objetivo == Objetivo::Heroe(comandante));
        contigo.then_some(comandante)
    }

    fn ubicacion_de(&self, heroe: u64) -> Option<Ubicacion> {
        Some(self.heroe(heroe)?.heroe.presencia.ubicacion)
    }

    fn huella_del_sitio(&self, sitio: Ubicacion) -> Option<(Punto, Mil)> {
        match sitio {
            Ubicacion::Asentamiento(a) => self.huella_de(Lugar::Asentamiento(a)),
            Ubicacion::Mercenarios(c) => self.huella_de(Lugar::Campamento(c)),
            Ubicacion::Pueblo(x) => Some((self.posicion_de_pueblo(x)?, self.radio_de_pueblo(self.pueblo(x)?.1))),
            Ubicacion::Avanzada(x) => Some((self.posicion_de_avanzada(x)?, self.radio_de_avanzada(self.avanzada(x)?.1))),
            Ubicacion::Cerco(x) => Some((self.cerco(x)?.posicion, 0)),
            Ubicacion::Columna(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => None,
        }
    }

    fn reside_en(&self, heroe: u64, lugar: Lugar) -> bool {
        let residencia = self.heroe(heroe).and_then(|h| h.heroe.residencia);
        match lugar {
            Lugar::Asentamiento(a) => residencia == Some(Residencia::Asentamiento(a)),
            Lugar::Campamento(c) => residencia == Some(Residencia::Campamento(c)),
        }
    }

    fn escuadras_con_su_comandante(&self, heroe: u64, lugar: Lugar) -> Vec<u64> {
        if self.reside_en(heroe, lugar) { self.escuadras_al_salir(heroe) } else { Vec::new() }
    }

    pub(super) fn vigilar_contigo(&mut self, t: Instante) {
        let tocados = &self.tr.tocados;
        let a_mirar: Vec<u64> = self
            .estado
            .contratos
            .contratos
            .values()
            .filter_map(|c| {
                let comandante = c.comandante()?;
                let toca = |clase, id| tocados.contiene(clase, id);
                let columna = self.columna_de(comandante).is_some_and(|k| toca(Clase::Ejercito, k));
                let convocatoria = self.estado.militar.convocatoria_de(comandante).is_some_and(|k| toca(Clase::Convocatoria, k.id));
                let despierta = toca(Clase::Heroe, c.mercenario) || toca(Clase::Heroe, comandante) || columna || convocatoria;
                (despierta && self.comandante_contigo(c.mercenario).is_some()).then_some(c.mercenario)
            })
            .collect();
        for mercenario in a_mirar {
            self.seguir_al_comandante(t, mercenario);
        }
        if !self.tr.tocados.de(Clase::Convocatoria).is_empty() {
            let comandantes: Vec<u64> = self.estado.contratos.contratos.values().filter_map(::mercenarios::Contrato::comandante).collect();
            comandantes.into_iter().for_each(|c| self.tr.tocar(Clase::Heroe, c));
        }
    }

    pub(super) fn cita_de_seguir(&mut self, mercenario: u64, t: Instante) {
        let vigente = self.estado.contratos.contigo.get(&mercenario).is_some_and(|c| c.cita == Some(t));
        if vigente {
            self.apuntar_cita(mercenario, None);
            self.seguir_al_comandante(t, mercenario);
        }
    }

    fn apuntar_cita(&mut self, mercenario: u64, cita: Option<Instante>) {
        let c = self.estado.contratos.contigo.entry(mercenario).or_default();
        c.cita = cita;
        if *c == Contigo::default() {
            self.estado.contratos.contigo.remove(&mercenario);
        }
    }

    fn citar_seguir(&mut self, t: Instante, mercenario: u64, en: Instante) {
        let en = en.max(t);
        if self.estado.contratos.contigo.get(&mercenario).is_some_and(|c| c.cita == Some(en)) {
            return;
        }
        self.apuntar_cita(mercenario, Some(en));
        self.citar_contrato(mercenario, SucesoContrato::Seguir, en);
    }

    pub(super) fn seguir_al_comandante(&mut self, t: Instante, mercenario: u64) {
        let Some(comandante) = self.comandante_contigo(mercenario) else { return };
        match self.juntarse(t, mercenario, comandante) {
            Junto::Si => {
                self.apuntar_cita(mercenario, None);
                self.acompanar_su_convocatoria(t, mercenario, comandante);
            }
            Junto::Nada => self.apuntar_cita(mercenario, None),
            Junto::Despues(en) => self.citar_seguir(t, mercenario, en),
        }
    }

    fn juntarse(&mut self, t: Instante, mercenario: u64, comandante: u64) -> Junto {
        let (Some(de_el), Some(del_comandante)) = (self.ubicacion_de(mercenario), self.ubicacion_de(comandante)) else { return Junto::Nada };
        if de_el == del_comandante {
            return Junto::Si;
        }
        if matches!(de_el, Ubicacion::Desconectado(_)) || matches!(del_comandante, Ubicacion::Desconectado(_)) {
            return Junto::Nada;
        }
        let reintento = t + self.estado.reglas.economia.contratos.reintento_contigo;
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            return Junto::Despues(reintento);
        }
        let la_de_su_comandante = self.estado.militar.convocatoria_de(comandante).map(|c| c.id);
        if self.estado.militar.convocatoria_de(mercenario).is_some_and(|c| Some(c.id) != la_de_su_comandante) && self.separar_de_convocatoria(t, mercenario).is_err() {
            return Junto::Despues(reintento);
        }
        let Some(propia) = self.a_la_calle(t, mercenario, de_el) else { return Junto::Despues(reintento) };
        let pos_propia = self.estado.ejercitos[&propia].posicion_en(t);
        match del_comandante {
            Ubicacion::Columna(suya) => {
                let pos_suya = self.estado.ejercitos[&suya].posicion_en(t);
                let en_la_misma_puerta = self.huella_del_sitio(de_el).is_some_and(|(c, r)| self.a_la_puerta(c, r, pos_propia) && self.a_la_puerta(c, r, pos_suya));
                let encuentro = self.estado.reglas.economia.militar.logistica.radio_encuentro;
                if en_la_misma_puerta || pos_propia.dist(pos_suya) <= encuentro {
                    return self.sumarse_a_la_columna(t, mercenario, comandante, (propia, suya)).unwrap_or(Junto::Despues(reintento));
                }
                self.marchar_hacia(t, propia, pos_suya).map_or(Junto::Despues(reintento), Junto::Despues)
            }
            sitio => {
                let Some((centro, radio)) = self.huella_del_sitio(sitio) else { return Junto::Despues(reintento) };
                if self.a_la_puerta(centro, radio, pos_propia) {
                    return if self.entrar_en_su_sitio(t, mercenario, comandante, propia, sitio) { Junto::Si } else { Junto::Despues(reintento) };
                }
                self.marchar_hacia(t, propia, centro).map_or(Junto::Despues(reintento), Junto::Despues)
            }
        }
    }

    fn a_la_calle(&mut self, t: Instante, mercenario: u64, de: Ubicacion) -> Option<u64> {
        let lugar = match de {
            Ubicacion::Asentamiento(a) => Some(Lugar::Asentamiento(a)),
            Ubicacion::Mercenarios(c) => Some(Lugar::Campamento(c)),
            _ => None,
        };
        match (de, lugar) {
            (Ubicacion::Columna(c), _) if self.estado.ejercitos.get(&c)?.columna.participantes.len() == 1 => Some(c),
            (Ubicacion::Columna(_), _) => self.separar_del_ejercito(t, mercenario).ok(),
            (_, Some(lugar)) if self.reside_en(mercenario, lugar) => {
                let escuadras = self.escuadras_con_su_comandante(mercenario, lugar);
                let plan = self.validar_salida(t, mercenario, lugar, &escuadras, &[], false, &mut Reservas::default()).ok()?;
                Some(self.aplicar_salida(t, &plan, Destino::Columna { tipo: TipoColumna::Personal, politica: Politica::Rechazar }))
            }
            _ => {
                let (centro, _) = self.huella_del_sitio(de)?;
                Some(self.salir_al_mapa(t, mercenario, centro))
            }
        }
    }

    fn sumarse_a_la_columna(&mut self, t: Instante, mercenario: u64, comandante: u64, (propia, suya): (u64, u64)) -> Option<Junto> {
        if self.estado.ejercitos[&propia].en_batalla || self.estado.ejercitos[&suya].en_batalla {
            return None;
        }
        self.fusionar_sequito(t, suya, propia).ok()?;
        self.emitir_nombrando(t, "sequito.sigue", vec![], vec![comandante, mercenario], vec![("mercenario", mercenario as i64), ("comandante", comandante as i64), ("ejercito", suya as i64)]);
        Some(Junto::Si)
    }

    fn entrar_en_su_sitio(&mut self, t: Instante, mercenario: u64, comandante: u64, propia: u64, sitio: Ubicacion) -> bool {
        if self.estado.ejercitos[&propia].en_batalla {
            return false;
        }
        let entra = match sitio {
            Ubicacion::Asentamiento(a) if self.puede_entrar_en_plaza(mercenario, u64::from(a)) => {
                self.entrar_en_plaza(t, mercenario, u64::from(a));
                true
            }
            Ubicacion::Mercenarios(c) => {
                self.entrar_en_campamento(t, mercenario, c);
                true
            }
            Ubicacion::Pueblo(x) if self.pueblo(x).is_some_and(|(_, p)| p.activo() && !p.ocupado()) && self.puede_entrar_en_pueblo(mercenario, x) == Some(true) => {
                self.quedar_dentro_de_visita(t, mercenario, propia, sitio);
                true
            }
            Ubicacion::Avanzada(x) if self.avanzada(x).is_some_and(|(_, v)| v.funciona()) && self.puede_entrar_en_avanzada(mercenario, x) == Some(true) => {
                self.quedar_dentro_de_visita(t, mercenario, propia, sitio);
                true
            }
            _ => false,
        };
        if entra {
            self.emitir_nombrando(t, "sequito.sigue", vec![], vec![comandante, mercenario], vec![("mercenario", mercenario as i64), ("comandante", comandante as i64), ("ejercito", 0)]);
        }
        entra
    }

    pub(super) fn anadir_al_ejercito(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let v = self.estado.version;
        let Some((id, lugar)) = self.estado.militar.convocatoria_de(heroe).map(|c| (c.id, c.lugar)) else {
            return Err(Respuesta::rechazo(rechazos::SEQUITO_SIN_EJERCITO, "no preparas ningún ejército", v));
        };
        if self.ubicacion_de(mercenario).and_then(lugar_de) != Some(lugar) {
            return Err(Respuesta::rechazo(rechazos::SEQUITO_NO_ESTA_PRESENTE, "ese mercenario no está en el lugar donde preparas tu ejército", v));
        }
        if self.estado.militar.convocatoria_de(mercenario).map(|c| c.id) != Some(id) {
            let escuadras = self.escuadras_con_su_comandante(mercenario, lugar);
            self.unir_sequito_a_convocatoria(t, mercenario, id, &escuadras)?;
        }
        let actual = self.estado.contratos.contratos.get(&mercenario).and_then(|c| c.orden);
        let contigo = Orden { tipo: TipoOrden::Unirse, objetivo: Objetivo::Heroe(heroe), dada_por: heroe, puesto: None, dada_en: t, vence: None, unido: false };
        let ya_contigo = actual.is_some_and(|o| (o.tipo, o.objetivo) == (contigo.tipo, contigo.objetivo));
        let c = self.estado.contratos.contigo.entry(mercenario).or_default();
        (c.anadido, c.previa) = (true, actual.filter(|_| !ya_contigo));
        if !ya_contigo {
            self.fijar_orden_del_comandante(t, mercenario, Some(contigo));
        }
        self.emitir_nombrando(t, "sequito.anadido_al_ejercito", vec![], vec![heroe, mercenario], vec![("mercenario", mercenario as i64), ("comandante", heroe as i64), ("convocatoria", id as i64)]);
        Ok(vec![])
    }

    pub(super) fn quitar_del_ejercito(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let Some(contigo) = self.estado.contratos.contigo.get(&mercenario).copied().filter(|c| c.anadido) else {
            return Err(Respuesta::rechazo(rechazos::SEQUITO_NO_VA_EN_EL_EJERCITO, "ese mercenario no lo añadiste a tu ejército", self.estado.version));
        };
        if self.estado.militar.convocatoria_de(mercenario).is_some() {
            self.separar_de_convocatoria(t, mercenario)?;
        }
        self.estado.contratos.contigo.insert(mercenario, Contigo { anadido: false, previa: None, ..contigo });
        self.apuntar_cita(mercenario, contigo.cita);
        let sigue_contigo = self.estado.contratos.contratos.get(&mercenario).and_then(|c| c.orden).is_some_and(|o| (o.tipo, o.objetivo) == (TipoOrden::Unirse, Objetivo::Heroe(heroe)));
        if sigue_contigo {
            self.fijar_orden_del_comandante(t, mercenario, contigo.previa);
        }
        self.emitir_nombrando(t, "sequito.quitado_del_ejercito", vec![], vec![heroe, mercenario], vec![("mercenario", mercenario as i64), ("comandante", heroe as i64)]);
        Ok(vec![])
    }

    fn acompanar_su_convocatoria(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        let la_de_su_comandante = self.estado.militar.convocatoria_de(comandante).map(|c| (c.id, c.lugar));
        let va_en = self.estado.militar.convocatoria_de(mercenario).map(|c| c.id);
        match (la_de_su_comandante, va_en) {
            (Some((id, _)), Some(en)) if id == en => {}
            (None, Some(_)) => {
                self.separar_de_convocatoria(t, mercenario).ok();
            }
            (Some((id, lugar)), None) if self.ubicacion_de(mercenario).and_then(lugar_de) == Some(lugar) => {
                let escuadras = self.escuadras_con_su_comandante(mercenario, lugar);
                // shortcut: si no puede entrar se queda fuera hasta el siguiente aviso, darle cita propia si se nota.
                self.unir_sequito_a_convocatoria(t, mercenario, id, &escuadras).ok();
            }
            _ => {}
        }
    }
}

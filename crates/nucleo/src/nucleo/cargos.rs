use super::*;
use crate::estado::Dato;
use militar::heroe::Residencia;
use politica::autorizacion::{Actor, Vista};
use politica::cargos::ErrorCargo;
use politica::puerta::{ErrorPuerta, Visitante};
use politica::Grupos;

struct DesdeLaPuerta<'a>(&'a Nucleo);

impl Vista for DesdeLaPuerta<'_> {
    fn duena(&self, a: u32) -> Option<u32> {
        self.0.duena(a)
    }
    fn residente(&self, h: u64, a: u32) -> bool {
        self.0.residente(h, a)
    }
    fn presente(&self, h: u64, a: u32) -> bool {
        self.0.presente(h, a) || self.0.a_la_puerta_de_plaza(h, u64::from(a))
    }
    fn cargos(&self, a: u32) -> politica::Cargos {
        self.0.cargos(a)
    }
    fn gobierna(&self, h: u64, f: u32) -> bool {
        self.0.gobierna(h, f)
    }
}

impl Nucleo {
    fn cumple(&self, comando: &Comando, yo: u64, a: u64) -> bool {
        if comando.vale_desde_la_puerta() {
            return Self::matriz(comando, Actor { yo, politica: &self.estado.politica, vista: &DesdeLaPuerta(self) }, a as u32);
        }
        Self::matriz(comando, Actor { yo, politica: &self.estado.politica, vista: self }, a as u32)
    }

    fn matriz<V: Vista>(comando: &Comando, x: Actor<V>, a: u32) -> bool {
        match comando.autoriza() {
            Autoriza::Cargo(cargos) => x.algun_cargo(a, cargos),
            Autoriza::CargoDeLaOrden => match comando {
                Comando::ComprometerRecinto { cargo, .. } | Comando::MejorarRecinto { cargo, .. } | Comando::RepararBrecha { cargo, .. } => x.cargo(a, *cargo),
                otro => unreachable!("{otro:?} no nombra cargo"),
            },
            Autoriza::ResidenteDentro => x.reside(a),
            Autoriza::AsignaCargoLocal => match comando {
                Comando::AsignarCargoLocal { cargo, .. } => x.asigna_cargo_local(a, *cargo),
                otro => unreachable!("{otro:?} no designa cargos"),
            },
            Autoriza::FijaPuerta => x.fija_puerta(a),
            Autoriza::CompraIntel => x.compra_intel_en(a),
            Autoriza::DirigeAedas => x.dirige_aedas(a),
            Autoriza::CompraTecnologiaAeda => x.compra_tecnologia_aeda(a),
            otra => unreachable!("{otra:?} no es una autorización de plaza"),
        }
    }

    pub(super) fn autorizar_en_plaza(&self, p: &Peticion, a: u64, nombrado: Option<u64>) -> Result<(), Respuesta> {
        if p.admin {
            return Ok(());
        }
        if p.comando.autoriza().es_de_plaza() {
            self.rechazar_si_tomada(p, a)?;
        }
        let puede = match nombrado {
            Some(h) => {
                self.autorizar_heroe(p, h, false)?;
                self.cumple(&p.comando, h, a)
            }
            None => self.heroes_en_el_mundo(&p.actor).any(|h| self.cumple(&p.comando, h, a)),
        };
        if puede {
            return Ok(());
        }
        let puerta = if p.comando.vale_desde_la_puerta() { " (o con tu columna a su puerta)" } else { "" };
        Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, format!("en as-{a} no tienes lo que pide la orden: {}{puerta}", quien_la_da(p.comando.autoriza())), self.estado.version))
    }

    pub(super) fn autorizar_aparcada(&self, p: &Peticion, origen: u64, aparcada: u64) -> Result<(), Respuesta> {
        self.rechazar_si_tomada(p, origen)?;
        self.rechazar_si_tomada(p, aparcada)?;
        if p.admin || self.heroes_en_el_mundo(&p.actor).any(|yo| (Actor { yo, politica: &self.estado.politica, vista: self }).opera_aparcada(origen as u32, aparcada as u32)) {
            return Ok(());
        }
        Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, format!("hace falta residir en as-{origen} y estar dentro de as-{aparcada}, donde está aparcada"), self.estado.version))
    }

    pub(super) fn autorizar_en_plaza_o_en_pueblo(&self, p: &Peticion, a: u64, pueblo: u64, cargos: &[politica::Cargo]) -> Result<(), Respuesta> {
        let en_la_plaza = self.autorizar_en_plaza(p, a, None);
        if en_la_plaza.is_ok() || self.es_tomada(a) {
            return en_la_plaza;
        }
        let dentro = |yo: u64| self.heroe(yo).is_some_and(|h| h.heroe.presencia.ubicacion == militar::presencia::Ubicacion::Pueblo(pueblo));
        if self.heroes_en_el_mundo(&p.actor).any(|yo| dentro(yo) && (Actor { yo, politica: &self.estado.politica, vista: self }).cargo_en_el_sitio(a as u32, cargos)) {
            return Ok(());
        }
        en_la_plaza
    }

    pub(super) fn autorizar_en_plaza_o_en_el_pueblo_o_a_su_puerta(&self, p: &Peticion, a: u64, pueblo: u64, cargos: &[politica::Cargo]) -> Result<(), Respuesta> {
        let en_la_plaza = self.autorizar_en_plaza_o_en_pueblo(p, a, pueblo, cargos);
        if en_la_plaza.is_ok() {
            return en_la_plaza;
        }
        let Some(puerta) = self.posicion_de_pueblo(pueblo) else { return en_la_plaza };
        let radio = self.pueblo(pueblo).map_or(0, |(_, pu)| self.radio_de_pueblo(pu));
        let a_su_puerta = |yo: u64| match self.heroe(yo).map(|h| h.heroe.presencia.ubicacion) {
            Some(militar::presencia::Ubicacion::Columna(c)) => self.estado.ejercitos.get(&c).is_some_and(|e| self.a_la_puerta(puerta, radio, e.posicion_en(self.estado.ahora))),
            _ => false,
        };
        if self.heroes_en_el_mundo(&p.actor).any(|yo| a_su_puerta(yo) && (Actor { yo, politica: &self.estado.politica, vista: self }).cargo_en_el_sitio(a as u32, cargos)) {
            return Ok(());
        }
        en_la_plaza
    }

    pub(super) fn a_la_puerta_de_plaza(&self, heroe: u64, plaza: u64) -> bool {
        let (Some(h), Some(a)) = (self.heroe(heroe), self.estado.asentamientos.get(&plaza)) else { return false };
        let militar::presencia::Ubicacion::Columna(c) = h.heroe.presencia.ubicacion else { return false };
        self.estado.ejercitos.get(&c).is_some_and(|e| self.en_la_puerta_de_plaza(a, e.posicion_en(self.estado.ahora)))
    }

    fn heroes_en_el_mundo<'a>(&'a self, cuenta: &str) -> impl Iterator<Item = u64> + 'a {
        let ids = self.estado.militar.heroes_de_cuenta(cuenta);
        ids.iter().copied().filter(|&h| self.heroe(h).is_some_and(|x| !x.heroe.presencia.fuera()))
    }

    pub(super) fn vaciar_cargos_de(&mut self, heroe: u64, a: u64) {
        if let Some(plaza) = self.estado.asentamientos.get_mut(&a) {
            if !plaza.cargos.vaciar_de(heroe).is_empty() {
                self.tr.tocar(Clase::Asentamiento, a);
                if let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) {
                    self.tr.tocar(Clase::Faccion, u64::from(f));
                }
            }
        }
    }

    pub(super) fn puerta_deja_pasar(&self, heroe: u64, plaza: u64, contar_residencia: bool) -> bool {
        let (Some(hn), Some(a)) = (self.heroe(heroe), self.estado.asentamientos.get(&plaza)) else { return false };
        let residente = contar_residencia && self.reside_como_miembro(heroe, plaza as u32);
        let v = Visitante { heroe, faccion: hn.faccion, residente };
        a.puerta.puede_entrar(&self.estado.reglas.economia.politica, &self.estado.politica.relaciones, a.faccion, v)
    }

    pub fn puerta_cerrada_a(&self, plaza: u64) -> Option<Grupos> {
        self.estado.asentamientos.get(&plaza).map(|a| a.puerta.cerrada(&self.estado.reglas.economia.politica))
    }

    pub(super) fn ejecutar_cargos(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        match &p.comando {
            Comando::AsignarCargoLocal { heroe, asentamiento, cargo, designado } => {
                let faccion = self.plaza_o_rechazo(*asentamiento)?.faccion;
                self.autorizar_en_plaza(p, *asentamiento, Some(*heroe))?;
                self.heroe(*designado).ok_or_else(|| rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(*designado)))?;
                let reside = self.reside_como_miembro(*designado, *asentamiento as u32);
                let no_ciudadano = || rechazo(rechazos::CARGO_NO_CIUDADANO, format!("{} no es ciudadano de f-{faccion}", ids::heroe(*designado)));
                let duena = self.estado.politica.facciones.get(faccion).ok_or_else(no_ciudadano)?.clone();
                let plaza = self.estado.asentamientos.get_mut(asentamiento).expect("existe");
                if plaza.cargos.es_titular(*cargo, *designado) {
                    return Err(Respuesta::sin_cambios(v));
                }
                politica::cargos::asignar_cargo_local(&mut plaza.cargos, faccion, &duena, *cargo, *designado, reside).map_err(|e| match e {
                    ErrorCargo::NoCiudadano => no_ciudadano(),
                    ErrorCargo::NoReside => rechazo(rechazos::CARGO_NO_RESIDE, format!("{} no reside en as-{asentamiento}: solo se designa a quien reside", ids::heroe(*designado))),
                    ErrorCargo::SinGobernador => rechazo(rechazos::CARGO_SIN_GOBERNADOR, "la plaza no tiene Gobernador: primero lo nombra el Rey".into()),
                    ErrorCargo::PlazaAjena => unreachable!("la Facción es la dueña de la plaza"),
                    ErrorCargo::Recluta => rechazo(rechazos::FACCION_RECLUTA, format!("{} es un Recluta: no recibe cargos", ids::heroe(*designado))),
                    ErrorCargo::Marcado => rechazo(rechazos::MERCENARIO_MARCADO, format!("{} es un mercenario con contrato: no recibe cargos", ids::heroe(*designado))),
                })?;
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.tr.tocar(Clase::Faccion, u64::from(faccion));
                let valores = vec![("cargo", Dato::Texto(cargo.clave().to_owned()))];
                let datos = vec![("asentamiento", *asentamiento as i64), ("faccion", i64::from(faccion)), ("heroe", *designado as i64)];
                self.tr.emitir(&self.estado, EventoNucleo { valores, asentamientos: vec![*asentamiento], ..EventoNucleo::nuevo("cargo.local_asignado", t, datos) });
                self.avance(t, Dueno::Faccion(faccion), "cargos", 1);
                self.armar_relevo(t, *designado);
                Ok(vec![])
            }
            Comando::FijarPuerta { heroe, asentamiento, cerrada_a } => {
                self.plaza_o_rechazo(*asentamiento)?;
                self.autorizar_en_plaza(p, *asentamiento, Some(*heroe))?;
                self.fijar_puerta(t, p, *asentamiento, *cerrada_a)
            }
            Comando::VetarJugador { heroe, asentamiento, vetado, vetar } => {
                self.plaza_o_rechazo(*asentamiento)?;
                self.autorizar_en_plaza(p, *asentamiento, Some(*heroe))?;
                self.heroe(*vetado).ok_or_else(|| rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(*vetado)))?;
                let residente = self.reside_como_miembro(*vetado, *asentamiento as u32);
                if *vetar && !p.admin && self.sitios_en_batalla(*asentamiento) {
                    return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "un pueblo o una avanzada de la plaza está en una batalla: la puerta no se toca hasta que acabe".into()));
                }
                let base = self.base_del_permanente(*vetado).filter(|_| *vetar && residente);
                let plaza = self.estado.asentamientos.get_mut(asentamiento).expect("existe");
                match plaza.puerta.vetar(*vetado, *vetar, residente && base.is_none()) {
                    Err(ErrorPuerta::Residente) => return Err(rechazo(rechazos::PUERTA_RESIDENTE, format!("{} reside en as-{asentamiento}: a un residente no se le veta", ids::heroe(*vetado)))),
                    Ok(false) => return Err(Respuesta::sin_cambios(v)),
                    Ok(true) => {}
                }
                if let Some(base) = base {
                    self.mudar_de_residencia(*vetado, Some(Residencia::Campamento(base)));
                }
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                if *vetar {
                    self.cerrar_la_puerta(t, *asentamiento);
                }
                self.emitir_propio(t, "asentamiento.veto", vec![*asentamiento], vec![("heroe", *vetado as i64), ("vetado", *vetar as i64)]);
                Ok(vec![])
            }
            _ => unreachable!("solo se llama con órdenes de cargos y de la puerta"),
        }
    }

    fn fijar_puerta(&mut self, t: Instante, p: &Peticion, plaza: u64, cerrada_a: Grupos) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        if self.puerta_cerrada_a(plaza) == Some(cerrada_a) {
            return Err(Respuesta::sin_cambios(v));
        }
        if !p.admin && self.sitios_en_batalla(plaza) {
            return Err(Respuesta::rechazo(rechazos::BATALLA_BLOQUEADO, "un pueblo o una avanzada de la plaza está en una batalla: la puerta no se toca hasta que acabe", v));
        }
        self.estado.asentamientos.get_mut(&plaza).expect("existe").puerta.fijar(cerrada_a);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.cerrar_la_puerta(t, plaza);
        self.puerta_de_los_aedas(plaza);
        let grupos = Dato::Lista(cerrada_a.iter().map(|g| Dato::Texto(g.nombre().to_owned())).collect());
        let punto = self.estado.asentamientos.get(&plaza).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { valores: vec![("cerrada_a", grupos)], asentamientos: vec![plaza], punto, ..EventoNucleo::nuevo("asentamiento.puerta_fijada", t, vec![("asentamiento", plaza as i64)]) });
        Ok(vec![])
    }
}

fn quien_la_da(a: Autoriza) -> &'static str {
    match a {
        Autoriza::Cargo(_) | Autoriza::CargoDeLaOrden => "ser el titular del cargo, residir en la plaza y estar dentro",
        Autoriza::ResidenteDentro => "residir en la plaza y estar dentro",
        Autoriza::AsignaCargoLocal => "al Gobernador lo nombra el Rey; a los demás, el Gobernador, dentro de la plaza",
        Autoriza::FijaPuerta => "ser su Gobernador, dentro de la plaza, o el Rey de su Facción",
        Autoriza::CompraIntel => "estar dentro y ser el Rey, el Embajador o el Gobernador",
        Autoriza::DirigeAedas => "estar dentro y ser el Rey de su Facción o su Gobernador",
        Autoriza::CompraTecnologiaAeda => "estar dentro y ser el Rey o el Gobernador",
        _ => "otra cosa",
    }
}

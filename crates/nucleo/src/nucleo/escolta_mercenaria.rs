use super::salidas::{Destino, Reservas};
use super::*;
use asentamiento::datos::UNO;
use comercio::caravana::{Caravana, EstadoCaravana, TipoCaravana};
use comercio::encargo::Punta;
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::Lugar;
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sale {
    EnLaPlaza,
    AlMapa,
}

impl Nucleo {
    pub(super) fn velocidad_de_viaje(&self, c: &Caravana) -> Mil {
        let factor = self.estado.asentamientos.get(&u64::from(c.origen)).map_or(UNO, |a| self.factores_de(a).velocidad);
        let propia = c.velocidad_efectiva(&self.estado.reglas.economia.comercio.flota, factor);
        // shortcut: la velocidad de la columna del mercenario se mide al entrar y al salir uno, rehacer el plan si su tropa cambia en ruta y se nota.
        c.escolta_mercenarios.iter().filter_map(|&h| self.columna_del_heroe(h)).map(|e| self.velocidad_de_columna(e) * 60).filter(|&v| v > 0).fold(propia, Mil::min)
    }

    pub(super) fn parada_en_su_origen(c: &Caravana) -> bool {
        matches!(c.estado, EstadoCaravana::Disponible | EstadoCaravana::EnTaller | EstadoCaravana::Preparando) || (c.estado == EstadoCaravana::Esperando && c.encargo.as_ref().is_some_and(|e| e.punta == Punta::Origen))
    }

    pub(super) fn comprobar_entrada_en_caravana(&mut self, t: Instante, mercenario: u64, caravana: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let i = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| rechazo(rechazos::CARAVANA_DESCONOCIDA, &ids::caravana(caravana)))?;
        let k = &self.estado.comercio.flota[i];
        if k.escolta_mercenarios.contains(&mercenario) {
            return Err(Respuesta::sin_cambios(v));
        }
        if !matches!(k.tipo, TipoCaravana::Comercial | TipoCaravana::Acarreo) {
            return Err(rechazo(rechazos::CARAVANA_NO_ES_COMERCIAL, "solo se entra en una caravana comercial o de acarreo"));
        }
        let hn = self.heroe(mercenario).ok_or_else(|| rechazo(rechazos::HEROE_DESCONOCIDO, &ids::heroe(mercenario)))?;
        if matches!(hn.heroe.presencia.ubicacion, Ubicacion::Caravana(_)) {
            return Err(rechazo(rechazos::MERCENARIO_YA_VA_EN_CARAVANA, "ya va dentro de una caravana"));
        }
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "el mercenario combate: no entra en una caravana"));
        }
        let (origen, parada) = (k.origen, Self::parada_en_su_origen(k));
        let reside = hn.heroe.residencia == Some(Residencia::Asentamiento(origen));
        match hn.heroe.presencia.ubicacion {
            Ubicacion::Asentamiento(a) if a == origen && parada => {}
            Ubicacion::Columna(c) if matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando | EstadoCaravana::Esperando) => {
                let e = &self.estado.ejercitos[&c];
                if e.columna.participantes.len() > 1 || e.columna.tipo != TipoColumna::Personal {
                    return Err(rechazo(rechazos::COLUMNA_SOLO_UNA_PERSONAL, "solo entra el mercenario que va solo en su columna"));
                }
                let radio = self.estado.reglas.economia.militar.logistica.radio_encuentro;
                if self.posicion_de_caravana(caravana, t).is_none_or(|p| e.posicion_en(t).dist(p) > radio) {
                    return Err(rechazo(rechazos::MERCENARIO_NO_ESTA_PRESENTE, "la caravana está fuera de su alcance"));
                }
            }
            _ => return Err(rechazo(rechazos::MERCENARIO_NO_ESTA_PRESENTE, "el mercenario no está en la plaza de la caravana ni a su alcance")),
        }
        if reside && matches!(hn.heroe.presencia.ubicacion, Ubicacion::Asentamiento(_)) {
            let escuadras = self.escuadras_al_salir(mercenario);
            self.validar_salida(t, mercenario, Lugar::Asentamiento(origen), &escuadras, &[], false, &mut Reservas::default())?;
        }
        Ok(())
    }

    pub(super) fn entrar_en_caravana(&mut self, t: Instante, mercenario: u64, caravana: u64) -> Result<(), Respuesta> {
        self.comprobar_entrada_en_caravana(t, mercenario, caravana)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let i = self.estado.comercio.posicion_caravana(caravana).expect("comprobada");
        let origen = self.estado.comercio.flota[i].origen;
        let reside = self.heroe(mercenario).is_some_and(|h| h.heroe.residencia == Some(Residencia::Asentamiento(origen)));
        if reside && matches!(self.heroe(mercenario).expect("existe").heroe.presencia.ubicacion, Ubicacion::Asentamiento(_)) {
            let escuadras = self.escuadras_al_salir(mercenario);
            let plan = self.validar_salida(t, mercenario, Lugar::Asentamiento(origen), &escuadras, &[], false, &mut Reservas::default())?;
            self.aplicar_salida(t, &plan, Destino::Columna { tipo: TipoColumna::Personal, politica: Politica::Rechazar });
        }
        let columna = self.estado.ejercito_de_heroe(mercenario).ok_or_else(|| rechazo(rechazos::HEROE_SIN_COLUMNA, "el mercenario no lleva columna"))?;
        let antes = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        self.quedar_dentro_de_visita(t, mercenario, columna, Ubicacion::Caravana(caravana));
        self.estado.comercio.flota[i].escolta_mercenarios.push(mercenario);
        self.tr.tocar(Clase::Caravana, caravana);
        self.tr.tocar(Clase::Heroe, mercenario);
        let despues = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        self.reescalar_caravana(caravana, t, antes, despues);
        self.emitir_nombrando(t, "mercenarios.entra_en_caravana", vec![u64::from(origen)], vec![mercenario], vec![("mercenario", mercenario as i64), ("caravana", caravana as i64)]);
        Ok(())
    }

    pub(super) fn salir_de_caravana(&mut self, t: Instante, mercenario: u64, caravana: u64, sale: Sale) {
        let Some(i) = self.estado.comercio.posicion_caravana(caravana) else { return };
        if !self.estado.comercio.flota[i].escolta_mercenarios.contains(&mercenario) {
            return;
        }
        let antes = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        let (aqui, origen) = (self.posicion_de_caravana(caravana, t).unwrap_or(self.estado.comercio.flota[i].posicion), u64::from(self.estado.comercio.flota[i].origen));
        self.estado.comercio.flota[i].escolta_mercenarios.retain(|&h| h != mercenario);
        let sale = if sale == Sale::EnLaPlaza && !(self.estado.asentamientos.contains_key(&origen) && self.puede_entrar_en_plaza(mercenario, origen)) { Sale::AlMapa } else { sale };
        match sale {
            Sale::EnLaPlaza => {
                self.entrar_en_plaza(t, mercenario, origen);
                self.soltar_orden_de_caravana(mercenario, t, caravana);
            }
            Sale::AlMapa => {
                if let Some(e) = self.heroe(mercenario).and_then(|h| h.columna).and_then(|c| self.estado.ejercitos.get_mut(&c)) {
                    e.posicion = aqui;
                }
                self.salir_al_mapa(t, mercenario, aqui);
            }
        }
        self.tr.tocar(Clase::Caravana, caravana);
        self.tr.tocar(Clase::Heroe, mercenario);
        let despues = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        self.reescalar_caravana(caravana, t, antes, despues);
        self.emitir_nombrando(t, "mercenarios.sale_de_caravana", vec![origen], vec![mercenario], vec![("mercenario", mercenario as i64), ("caravana", caravana as i64), ("enLaPlaza", i64::from(sale == Sale::EnLaPlaza))]);
    }

    pub(super) fn columnas_de_la_escolta(&self, caravana: u64) -> Vec<u64> {
        let Some(k) = self.estado.comercio.caravana(caravana) else { return vec![] };
        k.escolta_mercenarios.iter().filter_map(|&m| self.columna_del_heroe(m)).map(|e| e.id).collect()
    }

    pub(super) fn escolta_en_combate(&self, caravana: u64) -> Vec<Escuadra> {
        let Some(k) = self.estado.comercio.caravana(caravana) else { return vec![] };
        let mut v: Vec<Escuadra> = k.escolta.iter().filter_map(|c| self.escuadra(c.id).map(|(_, s)| s.clone())).collect();
        for m in &k.escolta_mercenarios {
            if let Some(h) = self.heroe(*m) {
                v.extend(h.heroe.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) && s.con_soldados()).cloned());
            }
        }
        v
    }

    pub(super) fn defensores_de_la_caravana(&self, caravana: u64, escolta: &[Escuadra]) -> Vec<u64> {
        let mut v = self.heroes_de_escolta(escolta);
        if let Some(k) = self.estado.comercio.caravana(caravana) {
            v.extend(k.escolta_mercenarios.iter().copied());
        }
        v.sort_unstable();
        v.dedup();
        v
    }

    pub(super) fn sacar_mercenarios(&mut self, t: Instante, caravana: u64, sale: Sale) {
        let Some(c) = self.estado.comercio.caravana(caravana) else { return };
        for m in c.escolta_mercenarios.clone() {
            self.salir_de_caravana(t, m, caravana, sale);
        }
    }

    pub(super) fn salir_de_su_caravana(&mut self, t: Instante, mercenario: u64) {
        if let Some(Ubicacion::Caravana(k)) = self.heroe(mercenario).map(|h| h.heroe.presencia.ubicacion) {
            self.salir_de_caravana(t, mercenario, k, Sale::AlMapa);
        }
    }

    fn reescalar_caravana(&mut self, caravana: u64, t: Instante, antes: Mil, despues: Mil) {
        if antes == despues || antes <= 0 || despues <= 0 {
            return;
        }
        let Some(c) = self.estado.comercio.caravana(caravana) else { return };
        // shortcut: una caravana que aún no ha empezado su plan no se reescala, mejorarlo si se nota.
        let Some(plan) = c.plan.as_ref().filter(|p| matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) && p.vertices.first().is_some_and(|v| v.en <= t)) else { return };
        let aqui = self.posicion_de_caravana(caravana, t).unwrap_or(c.posicion);
        let plan = super::viaje::reescalar_plan(plan, t, aqui, antes, despues);
        self.instalar_plan(caravana, plan);
    }
}

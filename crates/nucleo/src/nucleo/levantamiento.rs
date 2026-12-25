use super::combates::{DefensoresDeDentro, Tropa};
use super::contratos::puerta::{duenos_en_pie, Desenlace};
use super::*;
use crate::estado_combate::PlazosDeLevantamiento;
use asentamiento::orden::Agravio;
use combate::bandidos::resolver_ataque_fijo;
use combate::ciclo::{Batalla, Contexto};
use combate::resolucion::Bando;
use militar::escuadra::Escuadra;

pub(super) mod causa {
    pub const CONQUISTA: i64 = 2;
    pub const RUINA: i64 = 3;
}

impl Nucleo {
    pub(super) fn sincronizar_levantamiento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            self.estado.combate.levantamientos.remove(&plaza);
            return;
        }
        let ro = &self.estado.reglas.economia.datos.orden;
        let l = ro.levantamiento;
        let (faccion, punto, en_colapso) = (a.faccion, a.posicion, ro.estado(a.economia.orden.efectivo).id == "colapso");
        let recien_conquistada = a.conquistada_hasta.is_some_and(|h| t < h);
        let Some(antes) = self.estado.combate.levantamientos.get(&plaza).cloned().or_else(|| en_colapso.then(PlazosDeLevantamiento::default)) else { return };
        let mut d = antes.clone();
        d.en_calma_hasta = d.en_calma_hasta.filter(|&h| t < h);
        let convoca = en_colapso && d.batalla_en.is_none() && !recien_conquistada && d.en_calma_hasta.is_none() && self.cercos_de(plaza).next().is_none();
        if convoca {
            d.batalla_en = Some(t + l.aviso);
        }
        if d == PlazosDeLevantamiento::default() {
            self.estado.combate.levantamientos.remove(&plaza);
        } else {
            self.estado.combate.levantamientos.insert(plaza, d.clone());
        }
        if antes.batalla_en != d.batalla_en {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        if convoca {
            self.avisar_a_la_duena(t, "orden.levantamiento_convocado", plaza, punto, faccion, vec![("plaza", plaza as i64), ("batallaEn", t + l.aviso)]);
        }
        if d.batalla_en.is_some_and(|en| t >= en) && !self.bloqueos().asentamientos.contains(&(plaza as u32)) && !self.asalto_inminente(plaza, t) {
            self.abrir_levantamiento(plaza, t);
        }
    }

    pub(super) fn sofocar_levantamiento(&mut self, t: Instante, p: &Peticion, heroe: u64, plaza: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let faccion = self.plaza_o_rechazo(plaza)?.faccion;
        let id = u32::try_from(plaza).expect("plaza existente");
        let h = self.heroe(heroe).expect("autorizado");
        if h.faccion != Some(faccion) {
            return Err(rechazo(rechazos::ORDEN_NO_ES_TUYA, "solo la Facción dueña sofoca un levantamiento"));
        }
        if h.heroe.presencia.ubicacion != militar::presencia::Ubicacion::Asentamiento(id) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "hay que estar dentro de la plaza"));
        }
        if !self.levantamiento_convocado(plaza) {
            return Err(rechazo(rechazos::ORDEN_SIN_LEVANTAMIENTO, "esa plaza no tiene un levantamiento convocado"));
        }
        if self.bloqueos().asentamientos.contains(&id) {
            return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "esa plaza ya está en una batalla"));
        }
        if self.asalto_inminente(plaza, t) {
            return Err(rechazo(rechazos::CERCO_ASALTO_INMINENTE, "el asalto a la plaza es inminente: no se sofoca"));
        }
        if !hay_alguien(&self.defensa_de_plaza(plaza, t)) {
            return Err(rechazo(rechazos::ORDEN_SIN_DEFENSORES, "no hay nadie que defienda: abrirla sería perder la plaza sin luchar"));
        }
        self.estado.combate.levantamientos.entry(plaza).or_default().batalla_en = Some(t);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.abrir_levantamiento(plaza, t);
        Ok(vec![])
    }

    pub(super) fn agraviar(&mut self, plaza: u64, agravio: Agravio, t: Instante) {
        if let Some(a) = self.estado.asentamientos.get_mut(&plaza) {
            a.economia.agravios.push((agravio, t));
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
    }

    fn avisar_a_la_duena(&mut self, t: Instante, codigo: &'static str, plaza: u64, punto: Punto, faccion: u32, datos: Vec<(&'static str, i64)>) {
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, asentamientos: vec![plaza], punto: Some(punto), datos, facciones: vec![faccion], ..Default::default() });
    }

    fn abrir_levantamiento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (faccion, nivel_plaza, punto) = (a.faccion, a.economia.nivel_actual(), a.posicion);
        let defensa = self.defensa_de_plaza(plaza, t);
        if !hay_alguien(&defensa) {
            return self.concluir_levantamiento(t, plaza, true);
        }
        if !self.estado.reglas.batallas_en_unity {
            let gana = self.pelear_levantamiento(t, plaza, nivel_plaza, defensa);
            return self.concluir_levantamiento(t, plaza, gana);
        }
        let ap = self.apertura_de_levantamiento(t, plaza);
        let batalla = self.abrir_batalla(t, ap);
        let empieza = self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t);
        let facciones = self.faccion_y_aliadas(faccion);
        let datos = vec![("plaza", plaza as i64), ("batalla", batalla as i64), ("empiezaEn", empieza)];
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("orden.levantamiento_empieza"), en: t, asentamientos: vec![plaza], punto: Some(punto), datos, facciones, ..Default::default() });
    }

    pub(super) fn levantamiento_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Contexto::Levantamiento { asentamiento, nivel_plaza, .. } = &b.ticket.contexto else { unreachable!("solo un levantamiento") };
        let plaza = u64::from(*asentamiento);
        let escuadras = self.escuadras_de_guarnicion(plaza).into_iter().filter(|s| s.con_soldados()).cloned().collect();
        let defensa = DefensoresDeDentro { tropa: Tropa { escuadras, heroes: vec![] }, lucharon: vec![] };
        let gana = !hay_alguien(&defensa) || self.pelear_levantamiento(t, plaza, *nivel_plaza, defensa);
        self.concluir_levantamiento(t, plaza, gana);
        gana
    }

    pub(super) fn cerrar_levantamiento(&mut self, t: Instante, b: &Batalla, gana_el_rebelde: bool) {
        let Contexto::Levantamiento { asentamiento, .. } = &b.ticket.contexto else { unreachable!("solo un levantamiento") };
        self.concluir_levantamiento(t, u64::from(*asentamiento), gana_el_rebelde);
    }

    fn pelear_levantamiento(&mut self, t: Instante, plaza: u64, nivel: u32, d: DefensoresDeDentro) -> bool {
        let cr = self.estado.reglas.economia.combate.clone();
        let poder = self.estado.reglas.economia.datos.orden.rebeldes.plaza_por_nivel * i64::from(nivel);
        let heroes = d.tropa.heroes.clone();
        let columnas = self.columnas_de(&d.tropa.escuadras);
        let mut escuadras: Vec<Escuadra> = d.tropa.escuadras;
        let tropa_defensora = duenos_en_pie(&escuadras);
        let e = resolver_ataque_fijo(&cr, poder, Bando { escuadras: &mut escuadras, heroes: &heroes }, &mut self.estado.rng);
        self.solo_experiencia_de_bando(t, &mut escuadras, &e.bajas, &heroes, !e.gana_el_bandido);
        self.volcar_escuadras(&escuadras);
        self.recomponer_tras_bajas(&columnas, t);
        self.participacion_sin_heroe(t, plaza, &tropa_defensora, &heroes);
        self.tras_batalla(t, &Desenlace { atacados: &[], atacantes: &[], defensores: &heroes, tropa_defensora: &tropa_defensora, gana_atacante: e.gana_el_bandido, empate: false, jugada: false, nivel_bandidos: None });
        e.gana_el_bandido
    }

    fn concluir_levantamiento(&mut self, t: Instante, plaza: u64, gana_el_rebelde: bool) {
        if !self.estado.asentamientos.contains_key(&plaza) {
            return;
        }
        if gana_el_rebelde {
            self.estado.combate.levantamientos.remove(&plaza);
            return self.quedar_tomada(t, plaza);
        }
        let calma = self.estado.reglas.economia.datos.orden.levantamiento.calma;
        let d = self.estado.combate.levantamientos.entry(plaza).or_default();
        (d.batalla_en, d.en_calma_hasta) = (None, Some(t + calma));
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "orden.levantamiento_sofocado", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    pub(super) fn levantamiento_tras_conquista(&mut self, plaza: u64, vieja: u32, t: Instante) {
        let Some(punto) = self.estado.asentamientos.get(&plaza).map(|a| a.posicion) else { return };
        self.cancelar_levantamiento(plaza, vieja, causa::CONQUISTA, punto, t);
    }

    pub(super) fn levantamiento_de_plaza_arruinada(&mut self, plaza: u64, faccion: u32, punto: Punto, t: Instante) {
        self.cancelar_levantamiento(plaza, faccion, causa::RUINA, punto, t);
    }

    fn cancelar_levantamiento(&mut self, plaza: u64, faccion: u32, causa: i64, punto: Punto, t: Instante) {
        let Some(d) = self.estado.combate.levantamientos.remove(&plaza) else { return };
        if d.batalla_en.is_some() {
            self.tr.tocar(Clase::Asentamiento, plaza);
            self.avisar_a_la_duena(t, "orden.levantamiento_cancelado", plaza, punto, faccion, vec![("plaza", plaza as i64), ("causa", causa)]);
        }
    }
}

fn hay_alguien(d: &DefensoresDeDentro) -> bool {
    d.tropa.escuadras.iter().any(Escuadra::con_soldados) || !d.tropa.heroes.is_empty()
}

#[cfg(test)]
mod pruebas;

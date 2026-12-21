use super::*;
use crate::estado::{SucesoMilitar, PRIO_LLEGADA};
use crate::estado_comercio::{entidad_caravana, Llamada};
use comercio::caravana::{EstadoCaravana, TipoCaravana};
use comercio::evento::Evento as EventoComercio;
use militar::presencia::Ubicacion;
use politica::autorizacion::Actor;

// shortcut: el plazo es una constante del núcleo y no un dato de las reglas, pasarlo a las reglas si se quiere equilibrar.
const PLAZO_LLAMADA: Instante = 30_000;

impl Nucleo {
    pub(super) fn ejecutar_llamadas(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::LlamarCaravanaACasa { heroe, caravana } => self.llamar_a_casa(t, p, *heroe, *caravana),
            Comando::ResponderLlamadaDeCaravana { heroe, caravana, entregar } => self.responder_llamada(t, p, *heroe, *caravana, *entregar),
            _ => unreachable!("solo se llama con las órdenes de llamar a casa"),
        }
        .map(|()| vec![])
    }

    pub(super) fn exigir_cargo_en_origen(&self, p: &Peticion, heroe: u64, origen: u64, sin_cargo: &str) -> Result<(), Respuesta> {
        self.plaza_o_rechazo(origen)?;
        self.rechazar_si_tomada(p, origen)?;
        let Autoriza::CargoDondeSea(cargos) = p.comando.autoriza() else { unreachable!() };
        if !p.admin && !(Actor { yo: heroe, politica: &self.estado.politica, vista: self }).cargo_en_el_sitio(origen as u32, cargos) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, sin_cargo, self.estado.version));
        }
        Ok(())
    }

    fn llamar_a_casa(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        if self.estado.fundacion.caravanas.contains_key(&caravana) {
            return Err(rechazo(rechazos::CARAVANA_NO_ES_COMERCIAL, "solo se llama a casa a la caravana comercial"));
        }
        let i = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        let k = &self.estado.comercio.flota[i];
        if k.tipo != TipoCaravana::Comercial {
            return Err(rechazo(rechazos::CARAVANA_NO_ES_COMERCIAL, "solo se llama a casa a la caravana comercial"));
        }
        let origen = k.origen as u64;
        self.exigir_cargo_en_origen(p, heroe, origen, "llamar a casa a una caravana es del Gobernador, el Tesorero o el Maestro de Caravanas de su plaza de origen")?;
        match k.estado {
            EstadoCaravana::Disponible | EstadoCaravana::EnTaller | EstadoCaravana::Preparando => Err(rechazo(rechazos::CARAVANA_YA_EN_CASA, "la caravana ya está en su origen")),
            EstadoCaravana::Esperando if k.en_casa() => Err(rechazo(rechazos::CARAVANA_YA_EN_CASA, "la caravana ya está en su origen")),
            EstadoCaravana::Aparcada => {
                self.enviar_aparcada_al_origen(t, caravana, i, origen)?;
                self.avisar_llamada(t, caravana, heroe, &[heroe], None);
                Ok(())
            }
            EstadoCaravana::Adjunta => {
                let columna = self.estado.columna_de_llamada(caravana).ok_or_else(|| rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla"))?;
                if self.estado.comercio.llamadas.contains_key(&caravana) {
                    return Err(rechazo(rechazos::CARAVANA_LLAMADA_PENDIENTE, "el Líder de la columna aún no ha contestado a la llamada"));
                }
                let lider = self.estado.ejercitos[&columna].columna.lider;
                if lider == heroe {
                    self.avisar_llamada(t, caravana, heroe, &[heroe], None);
                    self.cerrar_llamada(t, caravana, columna, heroe, true, false);
                    return Ok(());
                }
                let vence = t + PLAZO_LLAMADA;
                self.estado.comercio.llamadas.insert(caravana, Llamada { por: heroe, vence });
                let clave = self.estado.generaciones.clave(entidad_caravana(caravana));
                self.estado.cola.programar(vence, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::CaducaLlamada));
                self.tr.tocar(Clase::Heroe, lider);
                self.avisar_llamada(t, caravana, heroe, &[heroe, lider], Some(vence));
                Ok(())
            }
            EstadoCaravana::EnBatalla => Err(rechazo(rechazos::CARAVANA_ESTADO_INVALIDO, "la caravana está en una batalla")),
            EstadoCaravana::EnTransito | EstadoCaravana::Retornando | EstadoCaravana::Esperando => Err(rechazo(rechazos::CARAVANA_EN_RUTA, "la caravana está en una ruta o en un encargo en marcha")),
        }
    }

    fn responder_llamada(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64, entregar: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let viva = self.estado.comercio.llamadas.get(&caravana).copied().filter(|l| l.vence > t);
        let Some((columna, llamada)) = self.estado.columna_de_llamada(caravana).zip(viva) else {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_SIN_LLAMADA, "esa caravana no tiene una llamada a casa sin contestar", v));
        };
        if self.estado.ejercitos[&columna].columna.lider != heroe {
            return Err(Respuesta::rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder de la columna contesta a la llamada", v));
        }
        self.cerrar_llamada(t, caravana, columna, llamada.por, entregar, false);
        Ok(())
    }

    pub(super) fn caduca_llamada(&mut self, caravana: u64, t: Instante) {
        let Some(llamada) = self.estado.comercio.llamadas.get(&caravana).copied().filter(|l| l.vence <= t) else { return };
        match self.estado.columna_de_llamada(caravana) {
            Some(columna) => self.cerrar_llamada(t, caravana, columna, llamada.por, true, true),
            None => drop(self.estado.comercio.llamadas.remove(&caravana)),
        }
    }

    fn cerrar_llamada(&mut self, t: Instante, caravana: u64, columna: u64, por: u64, entregar: bool, plazo: bool) {
        let lider = self.estado.ejercitos[&columna].columna.lider;
        self.estado.comercio.llamadas.remove(&caravana);
        self.tr.tocar(Clase::Heroe, lider);
        let entregada = entregar && self.entregar_a_casa(t, columna, caravana);
        let mut datos = vec![("caravana", caravana as i64), ("heroe", por as i64), ("lider", lider as i64), ("plazo", plazo as i64)];
        if entregar && !entregada {
            datos.push(("sinRuta", 1));
        }
        self.emitir_nombrando(t, if entregada { "caravana.entregada" } else { "caravana.retenida" }, vec![], vec![por, lider], datos);
    }

    fn entregar_a_casa(&mut self, t: Instante, columna: u64, caravana: u64) -> bool {
        let e = &self.estado.ejercitos[&columna];
        let dentro = match self.heroe(e.columna.lider).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Asentamiento(a)) => self.estado.asentamientos.get(&u64::from(a)).map(|a| a.posicion),
            _ => None,
        };
        let desde = dentro.unwrap_or_else(|| e.posicion_en(t));
        let Some((plan, camino)) = self.plan_de_regreso(caravana, desde, t) else { return false };
        let i = self.estado.comercio.posicion_caravana(caravana).expect("existe");
        if self.estado.comercio.flota[i].volver_por_su_cuenta(plan.clone()).is_err() {
            return false;
        }
        let mut dejado = self.soltar_de_columnas(caravana);
        let libre = self.capacidad_de_caravana(&self.estado.comercio.flota[i]) - self.estado.comercio.flota[i].carga_total();
        militar::sacar_lo_que_sobra(&mut dejado, libre);
        let k = &mut self.estado.comercio.flota[i];
        for (&r, &n) in &dejado {
            *k.contenido.entry(r).or_insert(0) += n;
        }
        (k.ruta, k.costes, k.posicion) = (camino.puntos, camino.costes, desde);
        let origen = k.origen as u64;
        self.instalar_plan(caravana, plan);
        self.emitir_comercio(t, EventoComercio::CaravanaVuelve { caravana }, vec![origen], &[("llamada", 1)]);
        true
    }

    fn avisar_llamada(&mut self, t: Instante, caravana: u64, por: u64, oyen: &[u64], vence: Option<Instante>) {
        let mut datos = vec![("caravana", caravana as i64), ("heroe", por as i64)];
        datos.extend(vence.map(|v| ("vence", v)));
        self.emitir_nombrando(t, "caravana.llamada_a_casa", vec![], oyen.to_vec(), datos);
    }
}

use super::*;
use crate::comando::ObjetivoAtaque;
use combate::resolucion::Lado;
use ::mercenarios::conducta::{paso, que_lleva, Candidata, Paso, Sitio, Vista};
use ::mercenarios::{Orden, TipoOrden};
use militar::columna::Politica;
use militar::convocatoria::{lugar_de, Lugar};
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::liderazgo;
use militar::presencia::Ubicacion;

const PASOS_POR_AVISO: usize = 4;

enum Salida {
    Hecho,
    SinCambios,
    Fallo,
}

impl Nucleo {
    pub(super) fn despertar_mercenario(&mut self, mercenario: u64) {
        if self.estado.contratos.contratos.contains_key(&mercenario) {
            self.citar_contrato(mercenario, SucesoContrato::Conducta, self.estado.ahora);
        }
    }

    pub(super) fn despertar_mercenarios(&mut self, heroes: &[u64]) {
        heroes.iter().for_each(|&h| self.despertar_mercenario(h));
    }

    pub(super) fn despertar_a_los_que_guardan(&mut self, batalla: u64) {
        let Some(b) = self.batalla(batalla) else { return };
        let guardan: Vec<u64> = self
            .estado
            .contratos
            .contratos
            .values()
            .filter(|c| {
                let guarda = c.orden.filter(|o| o.tipo == TipoOrden::Guardar).map(|o| o.objetivo).or_else(|| c.disponible_en().map(Objetivo::Plaza));
                guarda.is_some_and(|objetivo| self.lado_del_objetivo(b, &objetivo) == Some(Lado::Defensor))
            })
            .map(|c| c.mercenario)
            .collect();
        self.despertar_mercenarios(&guardan);
    }

    pub(super) fn conducta_de(&mut self, t: Instante, mercenario: u64) {
        let vigente = self.orden_de(mercenario).copied();
        let Some(orden) = vigente.or_else(|| self.orden_de_vuelta(t, mercenario)) else { return };
        let reintento = t + self.estado.reglas.economia.contratos.reintento_conducta;
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            return self.citar_contrato(mercenario, SucesoContrato::Conducta, reintento);
        }
        if self.defender(t, mercenario, &orden) {
            return;
        }
        let mut otra_vez = false;
        for _ in 0..PASOS_POR_AVISO {
            let Some(v) = self.vista_de_conducta(t, mercenario, &orden) else { break };
            let p = paso(&v);
            match (p, self.dar_paso(t, mercenario, &orden, p)) {
                (Paso::Nada, _) => break,
                (Paso::Salir | Paso::Entrar, Salida::Hecho) => continue,
                (_, Salida::Fallo) => otra_vez = true,
                // shortcut: lo que se mueve se persigue en cada reintento y no a cada paso suyo, mejorarlo si una escolta pierde su caravana.
                (Paso::Marchar, _) => otra_vez = v.objetivo_en_marcha,
                _ => {}
            }
            break;
        }
        // shortcut: una cita de reintento no se deduplica con otra pendiente, mejorarlo si se nota en la cola.
        if otra_vez {
            self.citar_contrato(mercenario, SucesoContrato::Conducta, reintento);
        }
    }

    fn orden_de_vuelta(&self, t: Instante, mercenario: u64) -> Option<Orden> {
        let plaza = self.estado.contratos.contratos.get(&mercenario)?.disponible_en()?;
        Some(Orden { tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza), dada_por: mercenario, puesto: None, dada_en: t, vence: None, unido: false })
    }

    fn defender(&mut self, t: Instante, mercenario: u64, orden: &Orden) -> bool {
        if orden.tipo != TipoOrden::Guardar {
            return false;
        }
        let batalla = self.batallas_activas().find(|b| self.lado_del_objetivo(b, &orden.objetivo) == Some(Lado::Defensor) && self.lado_para_unirse(mercenario, b.id) == Some(Lado::Defensor)).map(|b| b.id);
        batalla.is_some_and(|batalla| matches!(self.mandar(t, Comando::UnirseABatalla { heroe: mercenario, batalla, lado: Some(Lado::Defensor), escuadras: vec![] }), Salida::Hecho))
    }

    fn sitio_de_objetivo(&self, objetivo: &Objetivo, t: Instante) -> Option<(Punto, Mil)> {
        let en = |p: Punto| (p, self.radio_en(p));
        Some(match *objetivo {
            Objetivo::Plaza(id) => self.huella_de(Lugar::Asentamiento(u32::try_from(id).ok()?))?,
            Objetivo::Pueblo(id) => en(self.posicion_de_pueblo(id)?),
            Objetivo::Avanzada(id) => en(self.posicion_de_avanzada(id)?),
            Objetivo::Caravana(id) => match self.estado.comercio.caravana(id)? {
                k if Self::parada_en_su_origen(k) => self.huella_de(Lugar::Asentamiento(k.origen))?,
                _ => (self.posicion_de_caravana(id, t)?, 0),
            },
            Objetivo::Bandidos(id) => (self.campamento_de_bandidos(id)?.posicion, self.estado.reglas.economia.datos.tamanos.campamento_bandidos),
            Objetivo::Ejercito(id) => (self.ejercito(id)?.posicion_en(t), 0),
            Objetivo::Convocatoria(id) => self.huella_de(self.convocatoria(id)?.lugar)?,
            Objetivo::Faccion(_) | Objetivo::Heroe(_) => return None,
        })
    }

    fn esta_en_su_sitio(&self, orden: &Orden, dentro: Ubicacion) -> bool {
        match (orden.tipo, orden.objetivo, dentro) {
            (TipoOrden::Guardar, Objetivo::Plaza(p), Ubicacion::Asentamiento(a)) => p == u64::from(a),
            (TipoOrden::Guardar, Objetivo::Pueblo(x), Ubicacion::Pueblo(y)) => x == y,
            (TipoOrden::Guardar, Objetivo::Caravana(k), Ubicacion::Asentamiento(a)) => self.estado.comercio.caravana(k).is_some_and(|c| Self::parada_en_su_origen(c) && c.origen == a),
            (TipoOrden::Guardar, Objetivo::Caravana(k), Ubicacion::Caravana(c)) => c == k,
            (TipoOrden::Unirse, Objetivo::Convocatoria(c), _) => self.convocatoria(c).is_some_and(|c| lugar_de(dentro) == Some(c.lugar)),
            _ => false,
        }
    }

    fn escuadras_en_el_campamento(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        hn.heroe.escuadras.iter().filter(|e| e.contenedor == Contenedor::Campamento && e.cantidad > 0 && !e.en_guarnicion && e.reserva_batalla.is_none()).map(|e| e.id).collect()
    }

    pub(super) fn escuadras_de_salida(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        let mr = self.militar_de(hn.faccion);
        let candidatas: Vec<Candidata> = self
            .escuadras_en_el_campamento(mercenario)
            .into_iter()
            .filter_map(|id| {
                let e = hn.heroe.escuadra(id)?;
                Some(Candidata { id, escalon: mr.tropas.tropa(e.tropa).escalon, cantidad: e.cantidad, coste: liderazgo::coste(&mr, e.tropa) })
            })
            .collect();
        let fijado = self.estado.contratos.fijado.get(&mercenario).and_then(|f| f.loadout).and_then(|id| hn.heroe.loadouts.iter().find(|l| l.id == id));
        que_lleva(&candidatas, hn.heroe.liderazgo_base, fijado.map(|l| l.escuadras.as_slice()))
    }

    fn escuadras_en_la_columna(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        hn.heroe.escuadras.iter().filter(|e| matches!(e.contenedor, Contenedor::Ejercito(_)) && e.cantidad > 0 && e.reserva_batalla.is_none()).map(|e| e.id).collect()
    }

    fn vista_de_conducta(&self, t: Instante, mercenario: u64, orden: &Orden) -> Option<Vista> {
        let hn = self.heroe(mercenario)?;
        let dentro = hn.heroe.presencia.ubicacion;
        let sitio = match dentro {
            Ubicacion::Columna(_) => Sitio::Mapa,
            Ubicacion::Desconectado(_) => return None,
            _ if self.esta_en_su_sitio(orden, dentro) => Sitio::EnSuObjetivo,
            _ => Sitio::EnOtroLugar,
        };
        let columna = self.columna_de(mercenario).and_then(|c| self.ejercito(c));
        let destino = self.sitio_de_objetivo(&orden.objetivo, t);
        let objetivo_en_marcha = match orden.objetivo {
            Objetivo::Ejercito(id) => self.ejercito(id).is_some_and(Ejercito::marchando),
            Objetivo::Caravana(id) => self.estado.comercio.caravana(id).is_some_and(|k| matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando | EstadoCaravana::Adjunta)),
            _ => false,
        };
        let radio_encuentro = self.estado.reglas.economia.militar.logistica.radio_encuentro;
        let caravana_parada = matches!(orden.objetivo, Objetivo::Caravana(k) if self.estado.comercio.caravana(k).is_some_and(Self::parada_en_su_origen));
        let al_alcance = match (columna, destino) {
            (Some(e), Some((centro, huella))) => {
                let aqui = e.posicion_en(t);
                match (orden.tipo, orden.objetivo) {
                    (TipoOrden::Atacar, _) => Self::desde_el_borde(centro, huella, aqui) <= radio_encuentro,
                    (TipoOrden::Unirse, Objetivo::Ejercito(_)) => aqui.dist(centro) <= radio_encuentro,
                    (TipoOrden::Guardar, Objetivo::Caravana(_)) if !caravana_parada => aqui.dist(centro) <= radio_encuentro,
                    _ => self.a_la_puerta(centro, huella, aqui),
                }
            }
            _ => false,
        };
        let tropa_libre = match (orden.tipo, orden.objetivo) {
            (TipoOrden::Guardar, Objetivo::Pueblo(_) | Objetivo::Avanzada(_)) => !self.escuadras_en_la_columna(mercenario).is_empty(),
            _ => false,
        };
        Some(Vista {
            tipo: orden.tipo,
            objetivo: orden.objetivo,
            sitio,
            al_alcance,
            en_marcha: columna.is_some_and(|e| e.marchando()),
            objetivo_en_marcha,
            tropa_libre,
            caravana_parada,
            unido: self.va_dentro_de(mercenario, &orden.objetivo),
        })
    }

    fn mandar(&mut self, t: Instante, comando: Comando) -> Salida {
        let p = Peticion::nueva("", "motor", comando);
        self.motor_manda = true;
        let r = self.ejecutar(t, &p, None);
        self.motor_manda = false;
        match r.resultado {
            Resultado::Aceptada => Salida::Hecho,
            Resultado::SinCambios | Resultado::Duplicada => Salida::SinCambios,
            Resultado::Rechazada { .. } => Salida::Fallo,
        }
    }

    fn dar_paso(&mut self, t: Instante, mercenario: u64, orden: &Orden, p: Paso) -> Salida {
        let heroe = mercenario;
        let comando = match (p, orden.objetivo) {
            (Paso::Nada, _) => return Salida::SinCambios,
            (Paso::Salir, _) if matches!(self.heroe(mercenario).map(|h| h.heroe.presencia.ubicacion), Some(Ubicacion::Caravana(_))) => {
                self.salir_de_su_caravana(t, mercenario);
                return Salida::Hecho;
            }
            (Paso::Salir, _) => match self.comando_de_salir(mercenario) {
                Some(c) => c,
                None => return Salida::SinCambios,
            },
            (Paso::Marchar, objetivo) => {
                let (Some((destino, _)), Some(ejercito)) = (self.sitio_de_objetivo(&objetivo, t), self.columna_de(mercenario)) else { return Salida::SinCambios };
                Comando::MarcharA { ejercito, destino }
            }
            (Paso::Atacar, Objetivo::Bandidos(x)) => Comando::Atacar { heroe, objetivo: ObjetivoAtaque::Campamento(x), declara_guerra: false },
            (Paso::Entrar, objetivo) => match self.comando_de_entrar(mercenario, &objetivo) {
                Some(c) => c,
                None => return Salida::SinCambios,
            },
            (Paso::Guarnecer, Objetivo::Pueblo(pueblo)) => Comando::GuarnecerPueblo { heroe, pueblo, escuadras: self.escuadras_en_la_columna(mercenario) },
            (Paso::Guarnecer, Objetivo::Avanzada(avanzada)) => Comando::GuarnecerAvanzada { heroe, avanzada, escuadras: self.escuadras_en_la_columna(mercenario) },
            (Paso::Escoltar, Objetivo::Caravana(caravana)) => Comando::EntrarEnCaravana { heroe, caravana },
            (Paso::Unirse, Objetivo::Convocatoria(convocatoria)) => Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras: self.escuadras_de_salida(mercenario), carga: vec![] },
            (Paso::Unirse, Objetivo::Ejercito(ejercito)) => Comando::UnirseEnCampo { heroe, ejercito },
            _ => return Salida::SinCambios,
        };
        self.mandar(t, comando)
    }

    fn comando_de_salir(&self, mercenario: u64) -> Option<Comando> {
        let hn = self.heroe(mercenario)?;
        let heroe = mercenario;
        Some(match hn.heroe.presencia.ubicacion {
            Ubicacion::Mercenarios(campamento) => {
                let reside = hn.heroe.residencia == Some(Residencia::Campamento(campamento));
                Comando::SalirDelCampamento { campamento, heroe, escuadras: if reside { self.escuadras_de_salida(mercenario) } else { vec![] }, carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }
            }
            Ubicacion::Asentamiento(a) if hn.heroe.residencia == Some(Residencia::Asentamiento(a)) => Comando::SalirAlMundo { asentamiento: u64::from(a), heroe, escuadras: self.escuadras_de_salida(mercenario), carga: vec![] },
            Ubicacion::Asentamiento(a) => Comando::SalirDeAsentamiento { asentamiento: u64::from(a), heroe },
            Ubicacion::Pueblo(pueblo) => Comando::SalirDePueblo { pueblo, heroe },
            Ubicacion::Avanzada(avanzada) => Comando::SalirDeAvanzada { avanzada, heroe },
            Ubicacion::Cerco(cerco) => Comando::SalirDeCerco { cerco, heroe },
            Ubicacion::Columna(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => return None,
        })
    }

    fn comando_de_entrar(&self, mercenario: u64, objetivo: &Objetivo) -> Option<Comando> {
        let heroe = mercenario;
        Some(match *objetivo {
            Objetivo::Plaza(asentamiento) => Comando::EntrarEnAsentamiento { asentamiento, heroe },
            Objetivo::Pueblo(pueblo) => Comando::EntrarEnPueblo { pueblo, heroe },
            Objetivo::Caravana(k) => Comando::EntrarEnAsentamiento { asentamiento: u64::from(self.estado.comercio.caravana(k)?.origen), heroe },
            Objetivo::Convocatoria(c) => match self.convocatoria(c)?.lugar {
                Lugar::Asentamiento(a) => Comando::EntrarEnAsentamiento { asentamiento: u64::from(a), heroe },
                Lugar::Campamento(campamento) => Comando::EntrarEnCampamento { campamento, heroe },
            },
            _ => return None,
        })
    }
}

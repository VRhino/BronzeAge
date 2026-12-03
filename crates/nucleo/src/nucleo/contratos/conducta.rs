//! La conducta del mercenario del motor con orden (diseño «mercenarios al motor», paso 7; Mercenarios_Por_Contrato §6): quien lo movía era un bot, y ahora lo mueve el núcleo. No hay bucle que lo
//! recorra: lo despiertan una cita [`SucesoContrato::Conducta`] cuando nace o cambia su orden (la firma, `ordenar_mercenario`, el cierre de una orden y la vuelta de la inicial), llega su columna,
//! acaba una batalla suya o se abre una donde puede defender lo que guarda, y la cita de reintento de cuando un paso no se pudo dar ahora o su objetivo se mueve (`reintentoConductaMinutos`).
//!
//! # Qué hace
//! Al despertar mira dónde está respecto de su objetivo ([`Nucleo::vista_de_conducta`]), las reglas puras de `mercenarios::conducta` dicen el paso que toca y [`Nucleo::dar_paso`] lo da con las
//! mismas órdenes que dan los jugadores (salir, marchar, entrar, guarnecer, perseguir, atacar, unirse...), por el despacho de siempre y con sus mismas comprobaciones, la guarda de
//! `guardas.rs` incluida: el mercenario no hace nada que su orden no le permita. Salir y entrar cambian dónde está, así que tras ellos vuelve a mirar. Si hay una batalla donde puede unirse
//! defendiendo lo que guarda, se une antes que nada.
//!
//! # Lo que no hace
//! `unirse` a su comandante (Contigo) es del Séquito. Sin orden no se mueve: solo defiende lo que el motor ya garantiza. Atacar es una sola vez (la orden se cumple en la primera batalla que libra,
//! `cumplir_ataques`) y nunca declara la guerra. Al acabar el contrato vuelve a su campamento por `volver_a_casa`; una cita de conducta que queda vieja no encuentra contrato ni orden y no hace nada.

use super::*;
use crate::comando::ObjetivoAtaque;
use combate::resolucion::Lado;
use ::mercenarios::conducta::{paso, Paso, Sitio, Vista};
use ::mercenarios::{Orden, TipoOrden};
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::{lugar_de, Lugar};
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::inspeccion::Objetivo as Perseguido;
use militar::liderazgo;
use militar::persecucion::a_la_vista;
use militar::presencia::Ubicacion;
use std::cmp::Reverse;

/// Los pasos seguidos que da como mucho un mismo aviso: salir y entrar cambian dónde está y piden volver a mirar.
const PASOS_POR_AVISO: usize = 4;

/// Lo que dio de sí una orden que el motor da a su mercenario.
enum Salida {
    Hecho,
    SinCambios,
    Fallo,
}

impl Nucleo {
    // ───────────────────────────── Despertar ─────────────────────────────

    /// Despierta a `mercenario` para que cumpla su orden: una cita ya, que se cumple cuando acaba lo que está pasando. Los de una cuenta de bots no: los mueve su bot.
    pub(super) fn despertar_mercenario(&mut self, mercenario: u64) {
        if self.es_del_motor(mercenario) && self.estado.contratos.contratos.contains_key(&mercenario) {
            self.citar_contrato(mercenario, SucesoContrato::Conducta, self.estado.ahora);
        }
    }

    /// Despierta a quienes de `heroes` son mercenarios del motor con contrato: lo que los avisos de la puerta cuentan (llega una columna, acaba una batalla, se abre otra).
    pub(super) fn despertar_mercenarios(&mut self, heroes: &[u64]) {
        heroes.iter().for_each(|&h| self.despertar_mercenario(h));
    }

    /// Se abre la batalla `batalla`: quienes guardan lo que se ataca en ella pueden unirse a defenderlo.
    pub(super) fn despertar_a_los_que_guardan(&mut self, batalla: u64) {
        let Some(b) = self.batalla(batalla) else { return };
        let guardan: Vec<u64> = self
            .estado
            .contratos
            .contratos
            .values()
            .filter(|c| c.orden.is_some_and(|o| o.tipo == TipoOrden::Guardar && self.lado_del_objetivo(b, &o.objetivo) == Some(Lado::Defensor)))
            .map(|c| c.mercenario)
            .collect();
        self.despertar_mercenarios(&guardan);
    }

    // ───────────────────────────── La cita ─────────────────────────────

    /// Llega una cita de conducta: da el paso que toca a `mercenario` para cumplir su orden vigente. Una cita vieja (sin contrato, sin orden, de uno de una cuenta de bots) no hace nada.
    pub(super) fn conducta_de(&mut self, t: Instante, mercenario: u64) {
        let Some(orden) = self.orden_de(mercenario).copied().filter(|_| self.es_del_motor(mercenario)) else { return };
        let reintento = t + self.estado.reglas.economia.contratos.reintento_conducta;
        // Una batalla en curso lo aparta: al acabar lo despierta `tras_batalla`, y por si acaso reintenta.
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
                // shortcut: lo que se mueve se persigue o se vuelve a apuntar en cada reintento, no a cada paso suyo; una caravana en ruta que ya alcanzó no se sigue más, mejorarlo si una escolta la pierde.
                (Paso::Marchar, _) => otra_vez = v.objetivo_en_marcha,
                _ => {}
            }
            break;
        }
        // shortcut: una cita de reintento no se deduplica con otra pendiente; si varios avisos coinciden con una cadena de reintentos corren varias hasta que una acierta, mejorarlo si se nota en la cola.
        if otra_vez {
            self.citar_contrato(mercenario, SucesoContrato::Conducta, reintento);
        }
    }

    /// Si hay una batalla donde `mercenario` puede unirse defendiendo lo que guarda, se une. `true` si se unió.
    fn defender(&mut self, t: Instante, mercenario: u64, orden: &Orden) -> bool {
        if orden.tipo != TipoOrden::Guardar {
            return false;
        }
        let batalla = self.batallas_activas().find(|b| self.lado_del_objetivo(b, &orden.objetivo) == Some(Lado::Defensor) && self.lado_para_unirse(mercenario, b.id) == Some(Lado::Defensor)).map(|b| b.id);
        batalla.is_some_and(|batalla| matches!(self.mandar(t, Comando::UnirseABatalla { heroe: mercenario, batalla, lado: Some(Lado::Defensor), escuadras: vec![] }), Salida::Hecho))
    }

    // ───────────────────────────── Mirar ─────────────────────────────

    /// El centro y la huella de lo que nombra `objetivo`, y dónde está en `t`: para marchar hasta ahí y medir si ha llegado. La caravana parada en su origen es su plaza; la convocatoria, el lugar donde se
    /// reúne. Un objetivo que no está en el mapa (una Facción, un héroe) o que ya no existe, ninguno.
    fn sitio_de_objetivo(&self, objetivo: &Objetivo, t: Instante) -> Option<(Punto, Mil)> {
        let en = |p: Punto| (p, self.radio_en(p));
        Some(match *objetivo {
            Objetivo::Plaza(id) => self.huella_de(Lugar::Asentamiento(u32::try_from(id).ok()?))?,
            Objetivo::Pueblo(id) => en(self.posicion_de_pueblo(id)?),
            Objetivo::Avanzada(id) => en(self.posicion_de_avanzada(id)?),
            Objetivo::Caravana(id) => match self.estado.comercio.caravana(id)? {
                k if k.estado == EstadoCaravana::Disponible => self.huella_de(Lugar::Asentamiento(k.origen))?,
                _ => (self.posicion_de_caravana(id, t)?, 0),
            },
            Objetivo::Bandidos(id) => (self.campamento_de_bandidos(id)?.posicion, self.estado.reglas.economia.datos.tamanos.campamento_bandidos),
            Objetivo::Ejercito(id) => (self.ejercito(id)?.posicion_en(t), 0),
            Objetivo::Convocatoria(id) => self.huella_de(self.convocatoria(id)?.lugar)?,
            Objetivo::Punto(p) => en(p),
            Objetivo::Faccion(_) | Objetivo::Heroe(_) => return None,
        })
    }

    /// ¿Reside `mercenario` en la plaza de la que sale la caravana `caravana`? Solo él cede su escolta desde dentro.
    fn reside_en_el_origen(&self, mercenario: u64, caravana: u64) -> bool {
        let origen = self.estado.comercio.caravana(caravana).map(|k| k.origen);
        self.heroe(mercenario).is_some_and(|h| h.heroe.residencia.zip(origen).is_some_and(|(r, o)| r == Residencia::Asentamiento(o)))
    }

    /// ¿Está `dentro`, donde está el mercenario, donde su orden quiere que esté?
    fn esta_en_su_sitio(&self, mercenario: u64, orden: &Orden, dentro: Ubicacion) -> bool {
        match (orden.tipo, orden.objetivo, dentro) {
            (TipoOrden::Guardar, Objetivo::Plaza(p), Ubicacion::Asentamiento(a)) => p == u64::from(a),
            (TipoOrden::Guardar, Objetivo::Pueblo(x), Ubicacion::Pueblo(y)) => x == y,
            (TipoOrden::Guardar, Objetivo::Caravana(k), Ubicacion::Asentamiento(a)) => self.reside_en_el_origen(mercenario, k) && self.estado.comercio.caravana(k).is_some_and(|c| c.origen == a),
            (TipoOrden::Unirse, Objetivo::Convocatoria(c), _) => self.convocatoria(c).is_some_and(|c| lugar_de(dentro) == Some(c.lugar)),
            _ => false,
        }
    }

    /// Las escuadras de `mercenario` que se pueden llevar al salir de su campamento o que ceden a una escolta: las de su campamento con soldados, sin candado y fuera de la guarnición.
    fn escuadras_en_el_campamento(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        hn.heroe.escuadras.iter().filter(|e| e.contenedor == Contenedor::Campamento && e.cantidad > 0 && !e.en_guarnicion && e.reserva_batalla.is_none()).map(|e| e.id).collect()
    }

    /// Con las que sale al mapa: todas las suyas que caben en su Liderazgo, las de más coste primero (decisión mía: el bot las elegía por su poder), o las de su loadout fijado si su comandante le fijó uno.
    fn escuadras_de_salida(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        let libres = self.escuadras_en_el_campamento(mercenario);
        let fijado = self.estado.contratos.fijado.get(&mercenario).and_then(|f| f.loadout).and_then(|id| hn.heroe.loadouts.iter().find(|l| l.id == id));
        if let Some(l) = fijado {
            return libres.into_iter().filter(|e| l.escuadras.contains(e)).collect();
        }
        let mr = self.militar_de(hn.faccion);
        let mut con_coste: Vec<(i64, u64)> = libres.into_iter().filter_map(|id| Some((liderazgo::coste(&mr, hn.heroe.escuadra(id)?.tropa), id))).collect();
        con_coste.sort_by_key(|&(coste, id)| (Reverse(coste), id));
        let mut usado = 0;
        con_coste
            .into_iter()
            .filter(|&(coste, _)| {
                let cabe = usado + coste <= hn.heroe.liderazgo_base;
                usado += i64::from(cabe) * coste;
                cabe
            })
            .map(|(_, id)| id)
            .collect()
    }

    /// Las escuadras que lleva en su columna: las que deja en una guarnición.
    fn escuadras_en_la_columna(&self, mercenario: u64) -> Vec<u64> {
        let Some(hn) = self.heroe(mercenario) else { return vec![] };
        hn.heroe.escuadras.iter().filter(|e| matches!(e.contenedor, Contenedor::Ejercito(_)) && e.cantidad > 0 && e.reserva_batalla.is_none()).map(|e| e.id).collect()
    }

    /// Dónde está `mercenario` respecto de su orden, para que decidan las reglas puras. `None` si no está en ningún sitio (fuera del mundo).
    fn vista_de_conducta(&self, t: Instante, mercenario: u64, orden: &Orden) -> Option<Vista> {
        let hn = self.heroe(mercenario)?;
        let dentro = hn.heroe.presencia.ubicacion;
        let sitio = match dentro {
            Ubicacion::Columna(_) => Sitio::Mapa,
            Ubicacion::Desconectado(_) => return None,
            _ if self.esta_en_su_sitio(mercenario, orden, dentro) => Sitio::EnSuObjetivo,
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
        let (al_alcance, a_la_vista) = match (columna, destino) {
            (Some(e), Some((centro, huella))) => {
                let aqui = e.posicion_en(t);
                let alcance = match (orden.tipo, orden.objetivo) {
                    (TipoOrden::Atacar, _) => Self::desde_el_borde(centro, huella, aqui) <= radio_encuentro,
                    (TipoOrden::Unirse, Objetivo::Ejercito(_)) => aqui.dist(centro) <= radio_encuentro,
                    _ => self.a_la_puerta(centro, huella, aqui),
                };
                (alcance, self.alcance_de_vista(e.id).is_some_and(|v| a_la_vista(aqui.dist(centro), v)))
            }
            _ => (false, false),
        };
        let tropa_libre = match (orden.tipo, orden.objetivo) {
            (TipoOrden::Guardar, Objetivo::Pueblo(_) | Objetivo::Avanzada(_)) => !self.escuadras_en_la_columna(mercenario).is_empty(),
            (TipoOrden::Guardar, Objetivo::Caravana(_)) => !self.escuadras_en_el_campamento(mercenario).is_empty(),
            _ => false,
        };
        Some(Vista {
            tipo: orden.tipo,
            objetivo: orden.objetivo,
            sitio,
            al_alcance,
            en_marcha: columna.is_some_and(|e| e.marchando()),
            persiguiendo: columna.is_some_and(|e| e.persiguiendo.is_some()),
            objetivo_en_marcha,
            a_la_vista,
            tropa_libre,
            reside_en_el_origen: matches!(orden.objetivo, Objetivo::Caravana(k) if self.reside_en_el_origen(mercenario, k)),
            unido: self.va_dentro_de(mercenario, &orden.objetivo),
        })
    }

    // ───────────────────────────── Dar el paso ─────────────────────────────

    /// Da la orden `comando` al mercenario como la daría su dueño: por el despacho de siempre, con sus comprobaciones y sus hechos, y la autoridad del motor. Está dentro de un evento de la cola: no deja
    /// rastro en el registro de peticiones (se deduce del estado), y lo que el evento no cambió lo cierra la versión de siempre.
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

    /// Da el paso `p` a `mercenario` para cumplir `orden`.
    fn dar_paso(&mut self, t: Instante, mercenario: u64, orden: &Orden, p: Paso) -> Salida {
        let heroe = mercenario;
        let comando = match (p, orden.objetivo) {
            (Paso::Nada, _) => return Salida::SinCambios,
            (Paso::Salir, _) => match self.comando_de_salir(mercenario) {
                Some(c) => c,
                None => return Salida::SinCambios,
            },
            (Paso::Marchar, objetivo) => {
                let (Some((destino, _)), Some(ejercito)) = (self.sitio_de_objetivo(&objetivo, t), self.columna_de(mercenario)) else { return Salida::SinCambios };
                Comando::MarcharA { ejercito, destino }
            }
            (Paso::Perseguir, Objetivo::Ejercito(x)) => Comando::Perseguir { heroe, objetivo: Perseguido::Ejercito(x) },
            (Paso::Perseguir, Objetivo::Caravana(x)) => Comando::Perseguir { heroe, objetivo: Perseguido::Caravana(x) },
            (Paso::Atacar, objetivo) => {
                let objetivo = match objetivo {
                    Objetivo::Bandidos(x) => ObjetivoAtaque::Campamento(x),
                    Objetivo::Ejercito(x) => ObjetivoAtaque::Ejercito(x),
                    Objetivo::Caravana(x) => ObjetivoAtaque::Caravana(x),
                    Objetivo::Plaza(x) => ObjetivoAtaque::Asentamiento(x),
                    Objetivo::Pueblo(x) => ObjetivoAtaque::Pueblo(x),
                    Objetivo::Avanzada(x) => ObjetivoAtaque::Avanzada(x),
                    _ => return Salida::SinCambios,
                };
                Comando::Atacar { heroe, objetivo, declara_guerra: false }
            }
            (Paso::Entrar, objetivo) => match self.comando_de_entrar(mercenario, &objetivo) {
                Some(c) => c,
                None => return Salida::SinCambios,
            },
            (Paso::Guarnecer, Objetivo::Pueblo(pueblo)) => Comando::GuarnecerPueblo { heroe, pueblo, escuadras: self.escuadras_en_la_columna(mercenario) },
            (Paso::Guarnecer, Objetivo::Avanzada(avanzada)) => Comando::GuarnecerAvanzada { heroe, avanzada, escuadras: self.escuadras_en_la_columna(mercenario) },
            (Paso::Escoltar, Objetivo::Caravana(caravana)) => match self.comando_de_escoltar(mercenario, caravana) {
                Some(c) => c,
                None => return Salida::SinCambios,
            },
            (Paso::Unirse, Objetivo::Convocatoria(convocatoria)) => Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras: self.escuadras_de_salida(mercenario), carga: vec![] },
            (Paso::Unirse, Objetivo::Ejercito(ejercito)) => Comando::UnirseEnCampo { heroe, ejercito },
            // El resto de pasos no casa con el objetivo que las reglas puras dieron: no hay nada que mandar.
            _ => return Salida::SinCambios,
        };
        self.mandar(t, comando)
    }

    /// La orden de salir del lugar donde está: de su campamento, de su plaza (al mundo, con su tropa) o de una ajena, de un pueblo o de una avanzada (de visita sale con todo lo que entró).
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
            Ubicacion::Columna(_) | Ubicacion::Desconectado(_) => return None,
        })
    }

    /// La orden de entrar en el lugar que guarda o donde se reúne lo que acompaña, a cuya puerta está.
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

    /// La escolta de `caravana`: quien reside en su plaza de origen y está dentro cede su tropa; los demás la llevan con su ejército, que se organiza antes si va en una columna personal. Decisión mía: el bot
    /// hacía lo mismo, y la escolta solo se cede o engancha con la caravana parada en su origen (`Disponible`).
    fn comando_de_escoltar(&self, mercenario: u64, caravana: u64) -> Option<Comando> {
        let heroe = mercenario;
        if matches!(self.heroe(mercenario)?.heroe.presencia.ubicacion, Ubicacion::Asentamiento(_)) {
            return Some(Comando::AsignarEscolta { caravana, heroe, escuadras: self.escuadras_en_el_campamento(mercenario) });
        }
        let e = self.columna_del_heroe(mercenario)?;
        Some(if e.columna.tipo == TipoColumna::Personal { Comando::OrganizarEjercito { heroe, politica: Politica::Aceptar } } else { Comando::AdjuntarCaravana { caravana, ejercito: e.id } })
    }
}

//! «Contigo» (Mercenarios_Por_Contrato §3.4; diseño «mercenarios al motor», paso 6): la orden `unirse` a su comandante de un mercenario del Séquito, personal o cedido. Hoy da permiso y, desde que el motor
//! mueve a sus mercenarios, también los lleva: nadie los piensa por minuto, los despiertan los avisos.
//!
//! # Qué hace
//! 1. **Entra y sale con su comandante.** Si el comandante sale de un sitio (plaza, pueblo, avanzada, campamento) y su «Contigo» sigue dentro, sale a la calle y se suma a la columna del comandante, que
//!    pasa a ser un ejército si era personal (`Columna::unir_sequito`: no mira política ni tipo), con la tropa que cabe en su Liderazgo o la de su loadout fijado (`conducta::que_lleva`). También si el
//!    comandante sale solo. Si el comandante entra en un sitio, el mercenario que no entró con él va a su puerta y entra, si la puerta lo deja pasar.
//! 2. **Separados.** Si no están en el mismo sitio ni en la misma columna, el mercenario sale a la calle, va hacia donde está su comandante (su columna, o la puerta de su sitio) y, al llegar, se suma o entra. Va al
//!    punto donde está ahora, no a interceptarla.
//! 3. **Preparación del ejército.** Con el comandante en una convocatoria y el mercenario dentro de su lugar, entra en ella con la tropa que cabe; si el comandante se va de la convocatoria, él también.
//!
//! Si no puede ahora (una batalla, una puerta cerrada, sin ruta), reintenta con una cita `SucesoContrato::Seguir` cada `contigo.reintentoMinutos`; a una puerta cerrada le pasa lo mismo: espera fuera, en
//! su columna, y reintenta. La única cita vigente de cada mercenario es la que guarda su `Contigo::cita`: una con otro instante es vieja y se ignora.
//!
//! # Qué lo despierta
//! Al cerrar cada versión ([`Nucleo::vigilar_contigo`]) se mira a los «Contigo» de los que la transición tocó al mercenario, a su comandante, a la columna del comandante o a su convocatoria: dar o cambiar
//! la orden a «Contigo» toca al mercenario, así que también despierta. Solo se mueve a los mercenarios del motor (sin cuenta): los de una cuenta de bots se mueven con sus órdenes.
//!
//! # Añadir y quitar
//! `anadir_al_ejercito` y `quitar_del_ejercito` son del comandante sobre un miembro de su Séquito presente en el lugar donde prepara su ejército, aunque su orden no sea «Contigo»: al añadirlo se le da esa orden
//! (recordando la que tenía) y entra; al quitarlo sale de la convocatoria y vuelve a su orden anterior, o a ninguna si ya era «Contigo» por contrato.

use super::*;
use crate::estado::SucesoContrato;
use ::mercenarios::conducta::{que_lleva, Candidata};
use ::mercenarios::{Contigo, Objetivo, Orden, TipoOrden};
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::{lugar_de, Lugar};
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::liderazgo;
use militar::presencia::Ubicacion;

use crate::nucleo::salidas::{Destino, Reservas};

/// Cómo queda un «Contigo» respecto a su comandante tras intentar juntarse con él.
enum Junto {
    /// En el mismo sitio o en la misma columna.
    Si,
    /// No hay nada que hacer (alguno está desconectado).
    Nada,
    /// Aún no: ha de volver a mirar en ese instante (cuando llegue, o para reintentar).
    Despues(Instante),
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// El comandante de `mercenario` si es un mercenario del motor con la orden «Contigo» vigente.
    fn comandante_contigo(&self, mercenario: u64) -> Option<u64> {
        let c = self.estado.contratos.contratos.get(&mercenario)?;
        let comandante = c.comandante()?;
        let contigo = c.orden.is_some_and(|o| o.tipo == TipoOrden::Unirse && o.objetivo == Objetivo::Heroe(comandante));
        (contigo && self.heroe(mercenario).is_some_and(HeroeNucleo::del_motor)).then_some(comandante)
    }

    fn ubicacion_de(&self, heroe: u64) -> Option<Ubicacion> {
        Some(self.heroe(heroe)?.heroe.presencia.ubicacion)
    }

    /// El centro y el radio que ocupa en el mapa el sitio donde se está dentro (una plaza, un pueblo, una avanzada o un campamento).
    fn huella_del_sitio(&self, sitio: Ubicacion) -> Option<(Punto, Mil)> {
        match sitio {
            Ubicacion::Asentamiento(a) => self.huella_de(Lugar::Asentamiento(a)),
            Ubicacion::Mercenarios(c) => self.huella_de(Lugar::Campamento(c)),
            Ubicacion::Pueblo(x) => Some((self.posicion_de_pueblo(x)?, self.radio_de_pueblo(self.pueblo(x)?.1))),
            Ubicacion::Avanzada(x) => Some((self.posicion_de_avanzada(x)?, self.radio_de_avanzada(self.avanzada(x)?.1))),
            Ubicacion::Columna(_) | Ubicacion::Desconectado(_) => None,
        }
    }

    /// ¿Reside `heroe` en ese lugar? Quien reside saca su tropa del campamento al salir; el de visita sale con su columna.
    fn reside_en(&self, heroe: u64, lugar: Lugar) -> bool {
        let residencia = self.heroe(heroe).and_then(|h| h.heroe.residencia);
        match lugar {
            Lugar::Asentamiento(a) => residencia == Some(Residencia::Asentamiento(a)),
            Lugar::Campamento(c) => residencia == Some(Residencia::Campamento(c)),
        }
    }

    /// Las escuadras con las que sale `heroe` del lugar `lugar` con su comandante: las de su campamento que caben en su Liderazgo o las de su loadout fijado (`conducta::que_lleva`). De visita, ninguna: su tropa ya
    /// va en su columna.
    fn escuadras_con_su_comandante(&self, heroe: u64, lugar: Lugar) -> Vec<u64> {
        let Some(hn) = self.heroe(heroe).filter(|_| self.reside_en(heroe, lugar)) else { return Vec::new() };
        let mr = self.militar_de(hn.faccion);
        let candidatas: Vec<Candidata> = hn
            .heroe
            .escuadras
            .iter()
            .filter(|e| e.contenedor == Contenedor::Campamento && e.cantidad > 0 && !e.en_guarnicion && e.reserva_batalla.is_none())
            .map(|e| Candidata { id: e.id, escalon: mr.tropas.tropa(e.tropa).escalon, cantidad: e.cantidad, coste: liderazgo::coste(&mr, e.tropa) })
            .collect();
        let fijado = self.estado.contratos.fijado.get(&heroe).and_then(|f| f.loadout).and_then(|id| hn.heroe.loadouts.iter().find(|l| l.id == id));
        que_lleva(&candidatas, hn.heroe.liderazgo_base, fijado.map(|l| l.escuadras.as_slice()))
    }

    // ───────────────────────────── Despertar ─────────────────────────────

    /// Al cerrar cada versión: los «Contigo» a los que la transición pudo cambiar algo (a ellos, a su comandante, a la columna de este o a su convocatoria) miran dónde está su comandante.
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
        // Quién va en el ejército que se prepara y quién se puede añadir van en el `Heroe.sequito` del comandante: si algún ejército cambió, se le vuelve a enseñar.
        if !self.tr.tocados.de(Clase::Convocatoria).is_empty() {
            let comandantes: Vec<u64> = self.estado.contratos.contratos.values().filter_map(::mercenarios::Contrato::comandante).collect();
            comandantes.into_iter().for_each(|c| self.tr.tocar(Clase::Heroe, c));
        }
    }

    /// La cita `Seguir` de `mercenario` vence: si es la vigente, vuelve a mirar dónde está su comandante.
    pub(super) fn cita_de_seguir(&mut self, mercenario: u64, t: Instante) {
        let vigente = self.estado.contratos.contigo.get(&mercenario).is_some_and(|c| c.cita == Some(t));
        if vigente {
            self.apuntar_cita(mercenario, None);
            self.seguir_al_comandante(t, mercenario);
        }
    }

    /// Guarda, o borra, la cita de seguimiento de `mercenario`, y quita su entrada si no queda nada que recordar.
    fn apuntar_cita(&mut self, mercenario: u64, cita: Option<Instante>) {
        let c = self.estado.contratos.contigo.entry(mercenario).or_default();
        c.cita = cita;
        if *c == Contigo::default() {
            self.estado.contratos.contigo.remove(&mercenario);
        }
    }

    /// Pone la cita de seguimiento de `mercenario` en `en`, sustituyendo a la anterior (que, con otro instante, se ignorará al vencer).
    fn citar_seguir(&mut self, t: Instante, mercenario: u64, en: Instante) {
        let en = en.max(t);
        if self.estado.contratos.contigo.get(&mercenario).is_some_and(|c| c.cita == Some(en)) {
            return;
        }
        self.apuntar_cita(mercenario, Some(en));
        self.citar_contrato(mercenario, SucesoContrato::Seguir, en);
    }

    // ───────────────────────────── Seguir ─────────────────────────────

    /// Lo que hace `mercenario` con su orden «Contigo»: juntarse con su comandante y, juntos, entrar en la convocatoria que este prepara. Si no puede ahora, o va de camino, se cita para volver a mirar.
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

    /// Lleva a `mercenario` donde está su comandante: la misma columna o el mismo sitio.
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
        // Una convocatoria que no es la de su comandante no lo retiene: sale de ella.
        let la_de_su_comandante = self.estado.militar.convocatoria_de(comandante).map(|c| c.id);
        if self.estado.militar.convocatoria_de(mercenario).is_some_and(|c| Some(c.id) != la_de_su_comandante) && self.separar_de_convocatoria(t, mercenario).is_err() {
            return Junto::Despues(reintento);
        }
        let Some(propia) = self.a_la_calle(t, mercenario, de_el) else { return Junto::Despues(reintento) };
        let pos_propia = self.estado.ejercitos[&propia].posicion_en(t);
        match del_comandante {
            Ubicacion::Columna(suya) => {
                let pos_suya = self.estado.ejercitos[&suya].posicion_en(t);
                // Salió del sitio por cuya puerta sale también su comandante: están juntos aunque las dos salidas no coincidan al milímetro.
                let en_la_misma_puerta = self.huella_del_sitio(de_el).is_some_and(|(c, r)| self.a_la_puerta(c, r, pos_propia) && self.a_la_puerta(c, r, pos_suya));
                let encuentro = self.estado.reglas.economia.militar.logistica.radio_encuentro;
                if en_la_misma_puerta || pos_propia.dist(pos_suya) <= encuentro {
                    return self.sumarse_a_la_columna(t, mercenario, comandante, (propia, suya)).unwrap_or(Junto::Despues(reintento));
                }
                self.ir_hacia(t, propia, pos_suya).map_or(Junto::Despues(reintento), Junto::Despues)
            }
            sitio => {
                let Some((centro, radio)) = self.huella_del_sitio(sitio) else { return Junto::Despues(reintento) };
                if self.a_la_puerta(centro, radio, pos_propia) {
                    return if self.entrar_en_su_sitio(t, mercenario, comandante, propia, sitio) { Junto::Si } else { Junto::Despues(reintento) };
                }
                self.ir_hacia(t, propia, centro).map_or(Junto::Despues(reintento), Junto::Despues)
            }
        }
    }

    /// Saca a `mercenario` de donde esté a su propia columna personal en el mapa y la devuelve: la que ya tiene si va en una sola, separado de la que comparte si no, y a la puerta del sitio si está dentro de uno. Quien reside
    /// en el lugar saca la tropa que le toca; el de visita, su columna tal cual. `None` si no puede ahora.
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

    /// Marcha la columna `columna` hacia `destino` y devuelve cuándo llega, o `None` si no hay ruta por tierra.
    // shortcut: va al punto donde está ahora su destino y, al llegar, mira otra vez; si el destino es una columna que sigue caminando a su velocidad no la alcanza hasta que pare. Interceptarla
    // (`encuentros::interceptar`, como las persecuciones) se hará si se nota.
    fn ir_hacia(&mut self, t: Instante, columna: u64, destino: Punto) -> Option<Instante> {
        let origen = self.estado.ejercitos[&columna].posicion_en(t);
        self.metricas.rutas_calculadas += 1;
        let (hasta, opciones) = (self.destino_de_marcha(destino), self.opciones_de_columna());
        let camino = self.rutas.ruta_con(&mut self.escritorio, origen, hasta, &opciones).map(|c| self.cortar_en_el_contorno(c, destino))?;
        if camino.puntos.len() < 2 {
            return None;
        }
        self.fijar_persecucion(columna, None);
        self.poner_ruta(columna, t, camino);
        self.estado.ejercitos[&columna].plan.fin()
    }

    /// La columna personal `propia` de `mercenario` se suma a la `suya` de su comandante.
    fn sumarse_a_la_columna(&mut self, t: Instante, mercenario: u64, comandante: u64, (propia, suya): (u64, u64)) -> Option<Junto> {
        if self.estado.ejercitos[&propia].en_batalla || self.estado.ejercitos[&suya].en_batalla {
            return None;
        }
        self.fusionar_sequito(t, suya, propia).ok()?;
        self.emitir_nombrando(t, "sequito.sigue", vec![], vec![comandante, mercenario], vec![("mercenario", mercenario as i64), ("comandante", comandante as i64), ("ejercito", suya as i64)]);
        Some(Junto::Si)
    }

    /// `mercenario`, a la puerta de `sitio` en su columna personal `propia`, entra en él como su comandante, si la puerta lo deja pasar. Devuelve si entró.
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
            Ubicacion::Pueblo(x) if self.pueblo(x).is_some_and(|(_, p)| p.activo()) && self.puede_entrar_en_pueblo(mercenario, x) == Some(true) => {
                self.quedar_dentro_de_visita(t, mercenario, propia, sitio);
                true
            }
            Ubicacion::Avanzada(x) if self.avanzada(x).is_some_and(|(_, v)| v.operativa()) && self.puede_entrar_en_avanzada(mercenario, x) == Some(true) => {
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

    // ───────────────────────────── La convocatoria ─────────────────────────────

    /// `anadirAlEjercito`: `heroe` añade al ejército que prepara a `mercenario` de su Séquito, presente en el lugar de la convocatoria, aunque su orden no sea «Contigo»: entra con la tropa que cabe, pasa a tener esa orden
    /// y se recuerda la que tenía para devolvérsela al quitarlo.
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
        let contigo = Orden { tipo: TipoOrden::Unirse, objetivo: Objetivo::Heroe(heroe), dada_por: heroe, puesto: None, dada_en: t, vence: None, contra: None, unido: false };
        let ya_contigo = actual.is_some_and(|o| (o.tipo, o.objetivo) == (contigo.tipo, contigo.objetivo));
        let c = self.estado.contratos.contigo.entry(mercenario).or_default();
        (c.anadido, c.previa) = (true, actual.filter(|_| !ya_contigo));
        if !ya_contigo {
            self.fijar_orden_del_comandante(t, mercenario, Some(contigo));
        }
        self.emitir_nombrando(t, "sequito.anadido_al_ejercito", vec![], vec![heroe, mercenario], vec![("mercenario", mercenario as i64), ("comandante", heroe as i64), ("convocatoria", id as i64)]);
        Ok(vec![])
    }

    /// `quitarDelEjercito`: `heroe` quita de la convocatoria que prepara a `mercenario`, al que había añadido: sale de ella y, si sigue con la orden «Contigo», vuelve a la que tenía antes (o a ninguna).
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

    /// Con su comandante en una convocatoria, `mercenario` entra en ella si está dentro de su lugar, con la tropa que cabe en su Liderazgo; y si su comandante ya no va en la que él iba, sale de ella.
    fn acompanar_su_convocatoria(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        let la_de_su_comandante = self.estado.militar.convocatoria_de(comandante).map(|c| (c.id, c.lugar));
        let va_en = self.estado.militar.convocatoria_de(mercenario).map(|c| c.id);
        match (la_de_su_comandante, va_en) {
            (Some((id, _)), Some(en)) if id == en => {}
            (None, Some(_)) => {
                let _ = self.separar_de_convocatoria(t, mercenario);
            }
            (Some((id, lugar)), None) if self.ubicacion_de(mercenario).and_then(lugar_de) == Some(lugar) => {
                let escuadras = self.escuadras_con_su_comandante(mercenario, lugar);
                // shortcut: si no puede entrar (su tropa pasa del Liderazgo, una batalla) se queda fuera hasta el siguiente aviso, sin cita propia; lo despierta cualquier cambio suyo o del ejército que se prepara.
                let _ = self.unir_sequito_a_convocatoria(t, mercenario, id, &escuadras);
            }
            _ => {}
        }
    }
}

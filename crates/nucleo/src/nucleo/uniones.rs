//! Juntar y separar columnas, formar ejércitos, repostar y las caravanas al entrar (Movimiento_Ejercitos §8-§11, Doc 5.14): `unirseAEjercito`
//! (en la plaza), `unirseEnCampo` y su petición de 10 s, `separarseDelEjercito`, `cederLiderazgo`, `organizarEjercito`, `cancelarFormacion`,
//! `repostar`, y los plazos de una formación. Las reglas de quién puede qué son de `militar::columna`; aquí se aplican al estado, se reanotan el consumo
//! y la velocidad de lo que cambió de composición y se programan los plazos.
//!
//! Toda orden que puede fallar se **comprueba antes de tocar nada** (las reglas puras validan antes de mutar, y lo que hay que simular se simula sobre una
//! copia de la columna): un rechazo no deja rastro.

use super::*;
use crate::estado_militar::{entidad_formacion, entidad_peticion_de_union};
use crate::estado::{SucesoMilitar, PRIO_LLEGADA};
use crate::nucleo::salidas::Destino;
use ::mercenarios::Objetivo;
use asentamiento::datos::UNO;
use asentamiento::Recurso;
use militar::columna::{ErrorColumna, Politica, TipoColumna};
use militar::convocatoria::Lugar;
use militar::escuadra::Contenedor;
use militar::presencia::Ubicacion;
use militar::racion;
use militar::reclutamiento;

impl Nucleo {
    // ───────────────────────────── Fundir y desarmar ─────────────────────────────

    /// La columna `otra` entra en `base` con lo que lleva (escuadras, carro y víveres), `unidoEn = t`: sus héroes pasan a ir en `base` y `otra`
    /// desaparece. Devuelve si una formación llegó con esto al mínimo y pasó a ser un ejército. No toca nada si no se puede (§10.2).
    pub(super) fn fusionar_columna(&mut self, t: Instante, base: u64, otra: u64) -> Result<bool, ErrorColumna> {
        self.fusionar_columna_desde(t, base, otra, false)
    }

    /// Como [`Nucleo::fusionar_columna`]; con `mismo_lugar`, `otra` sale del lugar del que sale `base` (la columna que el héroe trajo de visita o conservaba en su
    /// residencia, al partir con el ejército) y no se mide la distancia: no está en el mapa, y su última posición es la puerta por la que entró, que en una plaza
    /// grande puede quedar lejos de la salida del ejército (Tamaños y distancias del mapa, 2026-11-23).
    pub(super) fn fusionar_columna_desde(&mut self, t: Instante, base: u64, otra: u64, mismo_lugar: bool) -> Result<bool, ErrorColumna> {
        self.fusionar_columnas(t, base, otra, mismo_lugar, false)
    }

    /// Como [`Nucleo::fusionar_columna`] para el Séquito de quien va en `base` (`Columna::unir_sequito`): sin mirar la política, el tipo ni la distancia, que mira quien llama.
    pub(super) fn fusionar_sequito(&mut self, t: Instante, base: u64, otra: u64) -> Result<bool, ErrorColumna> {
        self.fusionar_columnas(t, base, otra, true, true)
    }

    fn fusionar_columnas(&mut self, t: Instante, base: u64, otra: u64, mismo_lugar: bool, sequito: bool) -> Result<bool, ErrorColumna> {
        let antes = self.velocidad_de_ejercito(base).unwrap_or(0);
        let oe = self.estado.ejercitos.get(&otra).ok_or(ErrorColumna::NoVaDentro)?;
        let mr = self.militar_de(oe.columna.faccion);
        let distancia = if mismo_lugar { 0 } else { oe.posicion_en(t).dist(self.estado.ejercitos[&base].posicion_en(t)) };
        let (heroes_otra, escuadras_otra, columna_otra) = (Self::participantes_de(oe), oe.columna.escuadras.clone(), oe.columna.clone());
        let Estado { ejercitos, militar, .. } = &mut self.estado;
        let b = ejercitos.get_mut(&base).ok_or(ErrorColumna::NoVaDentro)?;
        let mut heroes = Self::participantes_de(b);
        heroes.extend(&heroes_otra);
        let soldados = &|ids: &[u64]| militar.soldados_de(&heroes, ids);
        let completa = if sequito { b.columna.unir_sequito(&mr, columna_otra, t, soldados)? } else { b.columna.unir_en_campo(&mr, columna_otra, distancia, t, soldados)? };
        let oe = ejercitos.remove(&otra).expect("existe");
        let b = ejercitos.get_mut(&base).expect("existe");
        b.caravanas_adjuntas.extend(oe.caravanas_adjuntas);
        b.caravanas_adjuntas.sort_unstable();
        // Sus Caravanas de Fundación siguen con su titular, que va ahora en `base`.
        self.reenganchar_fundaciones(otra, base);
        for h in &heroes_otra {
            self.ubicar_en_columna(*h, base);
            self.estado.generaciones.subir(entidad_peticion_de_union(*h));
        }
        self.poner_escuadras_en(&heroes_otra, &escuadras_otra, Contenedor::Ejercito(base), t);
        self.baja_de_columna(otra);
        if completa {
            self.estado.generaciones.subir(entidad_formacion(base));
            self.evento_de_columna("columna.formacion_completada", t, base, vec![], vec![("participantes", heroes.len() as i64)]);
        }
        self.recomponer_columna(base, t, antes);
        self.mando_fuera_de_mercenarios(t, base);
        Ok(completa)
    }

    /// Un mercenario no se queda de Líder si en la columna va un héroe que no lo es (Víctor, 2026-12-11): al unirse uno, el mando pasa al que no es mercenario más antiguo
    /// de la columna (como `sucesor_automatico`), con el hecho de siempre (`columna.liderazgo_cedido`). Lo llama cada forma de unirse.
    pub(super) fn mando_fuera_de_mercenarios(&mut self, t: Instante, columna: u64) {
        let Some(c) = self.estado.ejercitos.get(&columna).map(|e| &e.columna) else { return };
        let lider = c.lider;
        if !self.es_mercenario(lider) {
            return;
        }
        if let Some(sucesor) = c.sucesor(lider, &|h| !self.es_mercenario(h)) {
            self.ceder_el_mando(t, columna, lider, sucesor).expect("el sucesor va en la columna");
        }
    }

    /// Desarma la columna (una formación, o un ejército que entra en un lugar): el Líder se queda con la columna, que vuelve a ser personal (salvo que lleve
    /// caravanas adjuntas), y cada otro nace como columna personal donde estaba con lo suyo (`Columna::desarmar`). Para quieta, si marchaba. Devuelve los ids de las
    /// columnas nuevas.
    pub(super) fn desarmar_columna(&mut self, t: Instante, id: u64) -> Vec<u64> {
        let mr = self.militar_de(self.estado.ejercitos[&id].columna.faccion);
        if self.estado.ejercitos[&id].marchando() {
            self.detener(id, t);
        }
        let antes = self.velocidad_de_ejercito(id).unwrap_or(0);
        let posicion = self.estado.ejercitos[&id].posicion_en(t);
        let con_fundacion = self.estado.fundacion.de_columna(id).is_some();
        let Estado { ejercitos, militar, siguiente_id, .. } = &mut self.estado;
        let e = ejercitos.get_mut(&id).expect("existe");
        // Un ejército que entra en un lugar con caravanas adjuntas las conserva con su Líder, y una personal no las lleva: sigue siendo un ejército mientras las lleve.
        let (tipo, politica) = (e.columna.tipo, e.columna.politica);
        let heroes = Self::participantes_de(e);
        let suyas_de = |h: u64| militar.heroes.get(&h).map_or(vec![], |hn| hn.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Ejercito(id)).map(|s| s.id).collect());
        let nuevas = e.columna.desarmar(
            &mr,
            t,
            &mut || {
                *siguiente_id += 1;
                *siguiente_id - 1
            },
            &suyas_de,
            &|ids| militar.soldados_de(&heroes, ids),
        );
        if !e.caravanas_adjuntas.is_empty() || con_fundacion {
            (e.columna.tipo, e.columna.politica) = (tipo, politica);
        }
        let ids: Vec<u64> = nuevas.iter().map(|c| c.id).collect();
        for c in nuevas {
            let heroe = c.lider;
            self.estado.generaciones.subir(entidad_peticion_de_union(heroe));
            let e = self.columna_suelta(c, posicion);
            self.alta_de_columna(t, e);
            self.heroe_mut(heroe).heroe.presencia.ubicacion = Ubicacion::Columna(*ids.iter().find(|&&n| self.estado.ejercitos[&n].columna.lider == heroe).expect("recién creada"));
        }
        for &n in &ids {
            self.carga_de_mercenario_a_su_dueno(n);
        }
        // Deshacer un ejército es desarmarlo (Movimiento_Ejercitos §11): quien lo acompañó hasta aquí con su orden `unirse` cuenta una Campaña (Mercenarios_Por_Contrato §9).
        self.campana(t, &heroes, Objetivo::Ejercito(id));
        self.estado.generaciones.subir(entidad_formacion(id));
        self.recomponer_columna(id, t, antes);
        ids
    }

    /// Un mercenario no tiene almacén ni carro propio donde dejar su parte del carro común (playtest del 2026-12-07: se perdía). Al desarmar, su parte va a su comandante si va en un
    /// Séquito (a su columna o, sin ella, a su carro), y si no al almacén de la plaza de su contrato (lo que no cabe se queda con él). Igual entre de visita o en su residencia.
    fn carga_de_mercenario_a_su_dueno(&mut self, columna: u64) {
        let merc = self.estado.ejercitos[&columna].columna.lider;
        if !self.es_mercenario(merc) || self.estado.ejercitos[&columna].columna.carga.is_empty() {
            return;
        }
        let mut carga = std::mem::take(&mut self.estado.ejercitos.get_mut(&columna).expect("existe").columna.carga);
        if let Some(com) = self.estado.comandante_de(merc).filter(|&c| self.heroe(c).is_some()) {
            let destino = match self.estado.ejercito_de_heroe(com) {
                Some(c) => {
                    self.tr.tocar(Clase::Ejercito, c);
                    &mut self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga
                }
                None => &mut self.heroe_mut(com).carro,
            };
            carga.into_iter().for_each(|(r, n)| comercio::sumar(destino, r, n));
        } else if let Some(a) = self.plaza_de_contrato(merc).filter(|a| self.estado.asentamientos.contains_key(a)) {
            let almacen = &mut self.estado.asentamientos.get_mut(&a).expect("existe").economia.almacen;
            carga.iter_mut().for_each(|(&r, n)| *n -= almacen.agregar(r, *n));
            carga.retain(|_, n| *n > 0);
            self.tr.tocar(Clase::Asentamiento, a);
            self.estado.ejercitos.get_mut(&columna).expect("existe").columna.carga = carga;
        } else {
            self.estado.ejercitos.get_mut(&columna).expect("existe").columna.carga = carga;
        }
        self.tr.tocar(Clase::Ejercito, columna);
    }

    /// Deshace la formación `id` (cancelada, o vencida sin llegar al mínimo): cada uno vuelve a su columna personal con lo suyo.
    pub(super) fn deshacer_formacion(&mut self, id: u64, t: Instante) {
        let sueltas = self.desarmar_columna(t, id);
        self.evento_de_columna("columna.formacion_disuelta", t, id, vec![], vec![("columnas", sueltas.len() as i64 + 1)]);
    }

    /// `separarseDelEjercito`: `heroe` sale de su ejército con lo suyo y nace como columna personal quieta donde estaba; devuelve su id. Lo comprueba todo antes de tocar nada. Lo hace la orden
    /// y lo hace el fin del contrato de un mercenario (Mercenarios_Por_Contrato §7).
    pub(super) fn separar_del_ejercito(&mut self, t: Instante, heroe: u64) -> Result<u64, Respuesta> {
        let v = self.estado.version;
        let (id, e) = self.columna_a_bordo(heroe)?;
        let mr = self.militar_de(e.columna.faccion);
        let nuevo = self.estado.siguiente_id;
        let suyas = self.escuadras_de_heroe_en(heroe, id);
        let posicion = e.posicion_en(t);
        let heroes = Self::participantes_de(e);
        let mut copia = e.columna.clone();
        let militar = &self.estado.militar;
        let nueva = copia.separarse(&mr, heroe, &suyas, nuevo, t, &|ids| militar.soldados_de(&heroes, ids)).map_err(|e| {
            let (codigo, mensaje) = columnas::rechazo_de_columna(e);
            Respuesta::rechazo(codigo, mensaje, v)
        })?;
        // Si se va el Líder de una formación, el mando pasa como en una salida, mejor a uno conectado (`sucesor_automatico`); `separarse` solo sabe del más
        // antiguo (revisión del motor, 2026-11-29).
        if copia.lider != e.columna.lider {
            if let Some(s) = self.sucesor_automatico(&e.columna, heroe) {
                copia.lider = s;
            }
        }
        // Lo comprobado se hace de verdad: el ejército se queda con lo que quedó y el que se va nace donde estaba.
        let antes = self.velocidad_de_ejercito(id).unwrap_or(0);
        self.estado.siguiente_id += 1;
        self.estado.ejercitos.get_mut(&id).expect("existe").columna = copia;
        let e = self.columna_suelta(nueva, posicion);
        self.alta_de_columna(t, e);
        self.ubicar_en_columna(heroe, nuevo);
        self.recomponer_columna(id, t, antes);
        self.evento_de_columna("columna.separacion", t, id, vec![], vec![("heroe", heroe as i64), ("columna", nuevo as i64)]);
        Ok(nuevo)
    }

    /// Sin Facción no hay compañeros de columna, salvo el Séquito: `otra` solo se une a `base` si todos los suyos son mercenarios de un comandante que va en `base`
    /// (Mercenarios_Por_Contrato §3.4: el mercenario de quien no tiene Facción «solo le acompaña»).
    fn sin_faccion_solo_su_sequito(&self, base: &Ejercito, otra: &Ejercito) -> Result<(), ErrorColumna> {
        let comandantes = Self::participantes_de(base);
        let es_su_sequito = |h: &u64| self.estado.comandante_de(*h).is_some_and(|c| comandantes.contains(&c));
        if base.columna.faccion.is_none() && !Self::participantes_de(otra).iter().all(es_su_sequito) {
            return Err(ErrorColumna::OtraFaccion);
        }
        Ok(())
    }

    /// `cederLiderazgo`: el Líder `anterior` de la columna `id` pasa el mando a `sucesor`. Lo hace la orden y lo hace el fin del contrato de un mercenario que lidera un ejército.
    pub(super) fn ceder_el_mando(&mut self, t: Instante, id: u64, anterior: u64, sucesor: u64) -> Result<(), ErrorColumna> {
        self.estado.ejercitos.get_mut(&id).expect("existe").columna.ceder_liderazgo(anterior, sucesor)?;
        self.tr.tocar(Clase::Ejercito, id);
        self.evento_de_columna("columna.liderazgo_cedido", t, id, vec![], vec![("anterior", anterior as i64), ("sucesor", sucesor as i64)]);
        Ok(())
    }

    // ───────────────────────────── Las órdenes ─────────────────────────────

    /// Las órdenes de juntar, separar, formar y repostar. `Ok(ids)` = cambió algo y creó esos ids; rechazos y «sin cambios» salen como `Err` sin haber
    /// tocado el estado.
    pub(super) fn ejecutar_uniones(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let de_columna = |e: ErrorColumna| {
            let (c, m) = columnas::rechazo_de_columna(e);
            rechazo(c, m.into())
        };
        let mr = self.estado.reglas.economia.militar.clone();
        match &p.comando {
            Comando::UnirseAEjercito { asentamiento, heroe, ejercito, escuadras, carga } => {
                let plaza = self.plaza_o_rechazo(*asentamiento)?;
                let (faccion, posicion, radio) = (plaza.faccion, plaza.posicion, self.radio_de_plaza(plaza));
                self.autorizar_heroe(p, *heroe, false)?;
                self.sin_convocatoria(*heroe)?;
                let e = self.estado.ejercitos.get(ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)))?;
                if self.heroe(*heroe).expect("existe").heroe.residencia != Some(militar::heroe::Residencia::Asentamiento(*asentamiento as u32)) {
                    return Err(rechazo(rechazos::SALIDA_SOLO_DE_TU_RESIDENCIA, "solo un residente puede sacar tropas de esta plaza".into()));
                }
                if e.columna.faccion != Some(faccion) {
                    return Err(de_columna(ErrorColumna::OtraFaccion));
                }
                if !p.admin && !self.a_la_puerta(posicion, radio, e.posicion_en(t)) {
                    return Err(rechazo(rechazos::ASENTAMIENTO_FUERA_DE_LA_PUERTA, "el ejército no está a la puerta de la plaza".into()));
                }
                if !Self::es_ejercito(e) {
                    return Err(de_columna(ErrorColumna::NoHayEjercito));
                }
                if e.columna.politica == Politica::Rechazar {
                    return Err(de_columna(ErrorColumna::NoAdmite));
                }
                let plan = self.validar_salida(t, *heroe, Lugar::Asentamiento(*asentamiento as u32), escuadras, carga, true, &mut Default::default())?;
                self.comprobar_fusion(&plan, faccion)?;
                self.aplicar_salida(t, &plan, Destino::Unirse(*ejercito));
                self.evento_de_columna("ejercito.refuerzo", t, *ejercito, vec![*asentamiento], vec![("heroe", *heroe as i64), ("escuadras", plan.escuadras.len() as i64), ("cargaTotal", comercio::total(&plan.carga))]);
                self.avance(t, Dueno::Heroe(*heroe), "uniones", 1);
                Ok(vec![])
            }
            Comando::UnirseEnCampo { heroe, ejercito } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let (propia, e1) = self.columna_a_bordo(*heroe)?;
                let objetivo = self.estado.ejercitos.get(ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)))?;
                let distancia = e1.posicion_en(t).dist(objetivo.posicion_en(t));
                let preguntar = objetivo.columna.politica == Politica::Preguntar;
                objetivo.columna.validar_union_en_campo(&mr, &e1.columna, distancia).map_err(de_columna)?;
                self.sin_faccion_solo_su_sequito(objetivo, e1).map_err(de_columna)?;
                if !preguntar {
                    // Una columna apartada por una batalla no se funde: la batalla quedaría sobre una columna borrada (hallazgo 43; un herido a bordo no la bloquea en el candado).
                    if e1.en_batalla {
                        return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla".into()));
                    }
                    let plazas = objetivo.columna.faccion.map_or(vec![], |_| vec![]);
                    self.fusionar_columna(t, *ejercito, propia).map_err(de_columna)?;
                    self.evento_de_columna("columna.union_en_campo", t, *ejercito, plazas, vec![("heroe", *heroe as i64), ("columna", propia as i64)]);
                    self.avance(t, Dueno::Heroe(*heroe), "uniones", 1);
                    return Ok(vec![]);
                }
                let otra = e1.columna.clone();
                let expira_en = self.estado.ejercitos.get_mut(ejercito).expect("existe").columna.pedir_union(&mr, &otra, distancia, t).map_err(de_columna)?;
                // La generación es solo del héroe: subirla al pedir o al contestar anulaba el aviso de caducidad de sus peticiones a otros destinos, que quedaban colgadas
                // (hallazgo 62). El aviso ya solo quita la petición si está vencida, así que el de una renovada o contestada no hace nada.
                self.programar_caducidad_de_peticion(*ejercito, *heroe, expira_en);
                self.tr.tocar(Clase::Ejercito, *ejercito);
                self.evento_de_columna("columna.union_pedida", t, *ejercito, vec![], vec![("heroe", *heroe as i64), ("expiraEn", expira_en)]);
                Ok(vec![])
            }
            Comando::ResponderPeticionDeUnion { heroe, ejercito, solicitante, aceptar } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let e = self.estado.ejercitos.get(ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)))?;
                // Se comprueba todo sobre una copia: la petición se retira, y si se acepta, el solicitante tiene que seguir junto a la columna.
                let mut copia = e.columna.clone();
                copia.retirar_peticion(*heroe, *solicitante, t).map_err(de_columna)?;
                let propia = if *aceptar {
                    let otra = self.columna_del_heroe(*solicitante).filter(|o| self.heroe(*solicitante).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Columna(o.id)));
                    let otra = otra.ok_or_else(|| rechazo(rechazos::HEROE_SIN_COLUMNA, "el solicitante ya no va en una columna".into()))?;
                    if otra.en_batalla {
                        return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna del solicitante está apartada por una batalla".into()));
                    }
                    copia.validar_union_en_campo(&mr, &otra.columna, otra.posicion_en(t).dist(e.posicion_en(t))).map_err(de_columna)?;
                    self.sin_faccion_solo_su_sequito(e, otra).map_err(de_columna)?;
                    Some(otra.id)
                } else {
                    None
                };
                self.estado.ejercitos.get_mut(ejercito).expect("existe").columna.retirar_peticion(*heroe, *solicitante, t).expect("comprobado");
                self.tr.tocar(Clase::Ejercito, *ejercito);
                match propia {
                    Some(otra) => {
                        self.fusionar_columna(t, *ejercito, otra).expect("comprobado");
                        self.evento_de_columna("columna.union_en_campo", t, *ejercito, vec![], vec![("heroe", *solicitante as i64), ("columna", otra as i64)]);
                        self.avance(t, Dueno::Heroe(*solicitante), "uniones", 1);
                    }
                    None => self.evento_de_columna("columna.union_rechazada", t, *ejercito, vec![], vec![("heroe", *solicitante as i64)]),
                }
                Ok(vec![])
            }
            Comando::SepararseDelEjercito { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.separar_del_ejercito(t, *heroe).map(|nuevo| vec![nuevo])
            }
            Comando::CederLiderazgo { heroe, sucesor } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let (id, _) = self.columna_a_bordo(*heroe)?;
                self.ceder_el_mando(t, id, *heroe, *sucesor).map_err(de_columna)?;
                Ok(vec![])
            }
            Comando::OrganizarEjercito { heroe, politica } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let (id, e) = self.columna_a_bordo(*heroe)?;
                let heroes = Self::participantes_de(e);
                let militar = &self.estado.militar;
                // Antes de parar la columna se comprueba sobre una copia que se puede organizar.
                e.columna.clone().organizar(&mr, *politica, t, &|ids| militar.soldados_de(&heroes, ids)).map_err(de_columna)?;
                if e.marchando() {
                    self.detener(id, t);
                }
                let Estado { ejercitos, militar, .. } = &mut self.estado;
                let expira_en = ejercitos.get_mut(&id).expect("existe").columna.organizar(&mr, *politica, t, &|ids| militar.soldados_de(&heroes, ids)).expect("comprobado");
                let clave = self.estado.generaciones.clave(entidad_formacion(id));
                self.estado.cola.programar(expira_en, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::CaducaFormacion));
                self.reprogramar_columna(id, t);
                self.evento_de_columna("columna.formacion_iniciada", t, id, vec![], vec![("lider", *heroe as i64), ("expiraEn", expira_en)]);
                Ok(vec![])
            }
            Comando::CancelarFormacion { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let (id, e) = self.columna_a_bordo(*heroe)?;
                if !e.columna.es_formacion() {
                    return Err(de_columna(ErrorColumna::NoEsUnaFormacion));
                }
                if e.columna.lider != *heroe {
                    return Err(de_columna(ErrorColumna::SoloElLider));
                }
                self.deshacer_formacion(id, t);
                Ok(vec![])
            }
            Comando::Repostar { heroe, asentamiento } => self.repostar(t, p, *heroe, *asentamiento),
            _ => unreachable!("solo se llama con órdenes de juntar y separar columnas"),
        }
    }

    /// `repostar` (Movimiento_Ejercitos §8): el Líder, con la columna a la puerta de una plaza que le abre su almacén, rellena los víveres de la columna
    /// hasta donde quepan y sin bajar de la reserva de trigo de la plaza. Es la misma operación que llenarlos al salir.
    // La orden vale también para una columna personal, que además reposta sola dentro de la zona de una plaza de su Facción ([`Nucleo::repostar_en_la_zona`]). `puedeRepostarEn`
    // (5D): la plaza propia, y la de una aliada o vasalla que lo permite (`permiteReabastecerAliados`).
    fn repostar(&mut self, t: Instante, p: &Peticion, heroe: u64, asentamiento: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let mr = self.estado.reglas.economia.militar.clone();
        let plaza = self.plaza_o_rechazo(asentamiento)?;
        self.rechazar_si_tomada(p, asentamiento)?;
        let (faccion, posicion, radio) = (plaza.faccion, plaza.posicion, self.radio_de_plaza(plaza));
        self.autorizar_heroe(p, heroe, false)?;
        let (id, e) = self.columna_a_bordo(heroe)?;
        if e.columna.lider != heroe {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder reposta".into()));
        }
        if !p.admin && !self.a_la_puerta(posicion, radio, e.posicion_en(t)) {
            return Err(rechazo(rechazos::ASENTAMIENTO_FUERA_DE_LA_PUERTA, "la columna no está a la puerta de la plaza".into()));
        }
        if e.columna.faccion != Some(faccion) && !self.abre_su_almacen_a(asentamiento, e.columna.faccion) {
            return Err(rechazo(rechazos::REPOSTAR_PLAZA_CERRADA, "esa plaza no abre su almacén a esta columna".into()));
        }
        let (llevaba, cap) = (e.columna.viveres.valor_en(t), e.columna.viveres.maximo.unwrap_or(0));
        if cap - llevaba < base::UNIDAD {
            return Err(rechazo(rechazos::COLUMNA_VIVERES_LLENOS, "los víveres ya están llenos".into()));
        }
        let reserva = reclutamiento::reserva_de_trigo(&mr, self.trigo_que_come(asentamiento));
        let de_sobra = (self.estado.asentamientos[&asentamiento].economia.almacen.cantidad(Recurso::Trigo) - reserva).max(0);
        if de_sobra < base::UNIDAD {
            return Err(rechazo(rechazos::REPOSTAR_SIN_EXISTENCIAS, "la plaza no tiene trigo de sobra: solo queda la reserva".into()));
        }
        let e = self.estado.ejercitos.get_mut(&id).expect("existe");
        let tomado = racion::llenar_en_unidades(&mut e.columna.viveres, t, de_sobra);
        self.estado.asentamientos.get_mut(&asentamiento).expect("existe").economia.almacen.quitar(Recurso::Trigo, tomado);
        self.tr.tocar(Clase::Asentamiento, asentamiento);
        self.reprogramar_columna(id, t);
        self.avance(t, Dueno::Heroe(heroe), "repostajes", 1);
        // Solo es noticia lo que llena unos víveres que iban por debajo del umbral; el goteo no.
        if llevaba < cap * mr.logistica.umbral_narrar_reposte / UNO {
            self.evento_de_columna("ejercito.reabastecido", t, id, vec![asentamiento], vec![("heroe", heroe as i64), ("repuesto", tomado)]);
        }
        Ok(vec![])
    }

    /// Repostaje automático (Movimiento_Ejercitos §8, decisión del autor del 2026-10-27), en el paso de minuto de la plaza `plaza`: cada columna **personal** de su Facción (la de un mercenario personal no) que está en el
    /// mapa dentro de su zona real y no tiene los víveres llenos recibe `factorRepostajeEnZona` veces lo que come en un minuto (en unidades enteras hacia arriba, al menos una), hasta su
    /// tope y solo de lo que a la plaza le sobra por encima de su reserva de trigo; sin sobra no reposta a nadie. Las columnas van por id. No se narra: es un goteo.
    pub(super) fn repostar_en_la_zona(&mut self, plaza: u64, t: Instante) {
        let Some((yo, vecinos)) = self.zona_real(plaza) else { return };
        let factor = self.estado.reglas.economia.militar.logistica.factor_repostaje_en_zona;
        let candidatas: Vec<(u64, Mil)> = self
            .estado
            .ejercitos
            .values()
            .filter(|e| e.columna.tipo == TipoColumna::Personal && e.columna.faccion == Some(yo.faccion) && !e.en_batalla && self.columna_en_el_mapa(e) && !self.es_personal(e.columna.lider))
            .filter(|e| e.columna.viveres.maximo.unwrap_or(0) - e.columna.viveres.valor_en(t) >= base::UNIDAD)
            .filter(|e| territorio::en_zona(e.posicion_en(t), &yo, &vecinos))
            .map(|e| {
                let por_minuto = asentamiento::datos::por((-e.columna.viveres.por_minuto).max(0), factor);
                (e.id, ((por_minuto + base::UNIDAD - 1) / base::UNIDAD).max(1) * base::UNIDAD)
            })
            .collect();
        if candidatas.is_empty() {
            return;
        }
        let mr = self.estado.reglas.economia.militar.clone();
        let reserva = reclutamiento::reserva_de_trigo(&mr, self.trigo_que_come(plaza));
        let mut de_sobra = (self.estado.asentamientos[&plaza].economia.almacen.cantidad(Recurso::Trigo) - reserva).max(0);
        let mut total = 0;
        for (id, oferta) in candidatas {
            if de_sobra < base::UNIDAD {
                break;
            }
            let e = self.estado.ejercitos.get_mut(&id).expect("existe");
            let tomado = racion::llenar_en_unidades(&mut e.columna.viveres, t, oferta.min(de_sobra));
            if tomado > 0 {
                de_sobra -= tomado;
                total += tomado;
                self.reprogramar_columna(id, t);
            }
        }
        if total > 0 {
            self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen.quitar(Recurso::Trigo, total);
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
    }

    /// Dónde reposta el Líder cuando la orden no lo dice (`repostar` sin `lugar_id`): la plaza o la avanzada operativa más cercana a la puerta (`radioPuerta`) de la columna
    /// del héroe, con las plazas antes que las avanzadas y el menor id si empatan. `None` si no hay ninguna: la orden se rechaza con `repostar.sin_lugar`.
    /// Con el héroe dentro de una avanzada (2026-11-07), esa avanzada.
    pub fn lugar_de_repostar(&self, heroe: u64) -> Option<Ubicacion> {
        if let Some(dentro @ Ubicacion::Avanzada(_)) = self.heroe(heroe).map(|h| h.heroe.presencia.ubicacion) {
            return Some(dentro);
        }
        let aqui = self.columna_del_heroe(heroe)?.posicion_en(self.estado.ahora);
        // Desde el borde de cada una (2026-11-23).
        let plazas = self.estado.asentamientos.values().map(|a| (Self::desde_el_borde(a.posicion, self.radio_de_plaza(a), aqui), 0, a.id, Ubicacion::Asentamiento(a.id as u32)));
        let avanzadas = self.estado.asentamientos.values().flat_map(|a| &a.economia.avanzadas).filter(|v| v.funciona()).map(|v| (Self::desde_el_borde(v.posicion, self.radio_de_avanzada(v), aqui), 1, v.id, Ubicacion::Avanzada(v.id)));
        plazas.chain(avanzadas).filter(|&(d, ..)| d <= self.radio_puerta()).min_by_key(|&(d, rango, id, _)| (d, rango, id)).map(|(.., lugar)| lugar)
    }
}

use super::*;
use crate::codec_contratos::trabajo_a_u8;
use crate::comando::PagarCon;
use ::mercenarios::contrato::{ambito_de, duracion, gestiona, orden_inicial, puesto_para_firmar, renombre_del_plazo, tarifa_en_monedas, ErrorFirma};
use ::mercenarios::lealtad::{con_descuento, Suma};
use ::mercenarios::{Ambito, Contrato, Situacion};
use asentamiento::Recurso;
use base::UNIDAD;
use comercio::de;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use politica::Marca;

fn rechazo_de_firma(e: ErrorFirma, v: u64) -> Respuesta {
    use rechazos::*;
    let (codigo, mensaje) = match e {
        ErrorFirma::PlazoInvalido => (MERCENARIO_PLAZO_INVALIDO, "el temporal lleva uno de los plazos de la tabla y el permanente, ninguno"),
        ErrorFirma::SinAlcance => (MERCENARIO_SIN_ALCANCE, "ninguno de tus cargos puede firmar ese trabajo"),
        ErrorFirma::SinPlaza => (MERCENARIOS_SIN_PLAZA, "el Rey y el Embajador firman por la plaza donde residen: has de residir en una plaza de tu Facción"),
    };
    Respuesta::rechazo(codigo, mensaje, v)
}

impl Nucleo {
    pub(super) fn situacion(&self, o: &Objetivo) -> Option<Situacion> {
        let de = |duena: u32, plaza: u64| Situacion { duena: Some(duena), plaza: Some(plaza), ..Situacion::default() };
        let de_la_plaza = |plaza: u64| self.estado.asentamientos.get(&plaza).map(|a| de(a.faccion, plaza));
        match *o {
            Objetivo::Plaza(id) => de_la_plaza(id),
            Objetivo::Pueblo(id) => de_la_plaza(self.pueblo(id)?.0),
            Objetivo::Avanzada(id) => Some(self.avanzada(id)?.0.and_then(de_la_plaza).unwrap_or_default()),
            Objetivo::Caravana(id) => de_la_plaza(u64::from(self.caravana(id)?.origen)),
            Objetivo::Bandidos(id) => self.campamento_de_bandidos(id).map(|_| Situacion::default()),
            Objetivo::Ejercito(id) => {
                let e = self.ejercito(id).filter(|e| Self::es_ejercito(e))?;
                Some(Situacion { duena: e.columna.faccion, cabeza: Some(e.columna.lider), ..Situacion::default() })
            }
            Objetivo::Convocatoria(id) => {
                let c = self.convocatoria(id)?;
                Some(Situacion { duena: Some(c.faccion), cabeza: Some(c.lider), ..Situacion::default() })
            }
            Objetivo::Faccion(id) => self.faccion(id).map(|_| Situacion { duena: Some(id), ..Situacion::default() }),
            Objetivo::Heroe(id) => self.heroe(id).map(|_| Situacion::default()),
        }
    }

    fn bolsa_en_campamento(&self, heroe: u64, campamento: u32, pagar_con: Option<PagarCon>) -> Result<Bolsa, Respuesta> {
        let residente = self.campamento_de_residencia(heroe) == Some(campamento);
        let por_defecto = if residente && self.columna_que_lleva(heroe).is_none() { PagarCon::AlmacenPersonal } else { PagarCon::Carro };
        match pagar_con.unwrap_or(por_defecto) {
            PagarCon::AlmacenPersonal if !residente => Err(Respuesta::rechazo(
                rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA,
                "el almacén personal está en el campamento donde se reside: aquí se paga con el carro",
                self.estado.version,
            )),
            PagarCon::AlmacenPersonal => Ok(Bolsa::AlmacenPersonal),
            PagarCon::Monedas => Ok(Bolsa::Monedas),
            PagarCon::AlmacenPlaza | PagarCon::FondoPlaza => {
                Err(Respuesta::rechazo(rechazos::ORDEN_FORMA_INVALIDA, "el almacén y el fondo de la plaza solo pagan desde dentro de su taberna, no en el campamento", self.estado.version))
            }
            PagarCon::Vale => Err(Respuesta::rechazo(rechazos::ORDEN_FORMA_INVALIDA, "el vale solo paga la firma de un contrato", self.estado.version)),
            PagarCon::Carro => Ok(match self.carro_en_campamento(heroe, campamento)?.0 {
                Some(columna) => Bolsa::Columna(columna),
                None => Bolsa::CarroPropio,
            }),
        }
    }

    fn bolsa_de_firma(&self, t: Instante, heroe: u64, campamento: u32, pagar_con: Option<PagarCon>, personal: bool) -> Result<Bolsa, Respuesta> {
        if self.esta_en_el_campamento(heroe, campamento, t) {
            return self.bolsa_en_campamento(heroe, campamento, pagar_con);
        }
        let v = self.estado.version;
        let fuera_de_la_puerta = || Respuesta::rechazo(rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA, "hay que estar en el campamento del mercenario, dentro o con la columna a su puerta, o dentro de una plaza tuya con Taberna", v);
        let h = self.heroe(heroe).expect("quien firma existe");
        let Ubicacion::Asentamiento(plaza) = h.heroe.presencia.ubicacion else { return Err(fuera_de_la_puerta()) };
        let plaza = u64::from(plaza);
        if !self.estado.asentamientos.get(&plaza).is_some_and(|a| Some(a.faccion) == h.faccion) || !self.tiene_taberna_activa(plaza) {
            return Err(fuera_de_la_puerta());
        }
        if self.es_tomada(plaza) {
            return Err(Respuesta::rechazo(rechazos::ORDEN_PLAZA_TOMADA, "la plaza está tomada por los rebeldes: su taberna no contrata", v));
        }
        if !self.campamentos_de_la_region(plaza).contains(&campamento) {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_FUERA_DE_LA_REGION, "ese campamento no cae en la región de la plaza", v));
        }
        let firma_por_la_plaza = || (politica::autorizacion::Actor { yo: heroe, politica: &self.estado.politica, vista: self }).compra_intel_en(plaza as u32);
        match pagar_con.unwrap_or(if personal { PagarCon::Monedas } else { PagarCon::AlmacenPlaza }) {
            PagarCon::Monedas => Ok(Bolsa::Monedas),
            PagarCon::AlmacenPlaza | PagarCon::FondoPlaza if personal => Err(Respuesta::rechazo(rechazos::ORDEN_FORMA_INVALIDA, "un Séquito lo paga el comandante: ni el almacén ni el fondo de la plaza", v)),
            PagarCon::AlmacenPlaza if firma_por_la_plaza() => Ok(Bolsa::AlmacenPlaza(plaza)),
            PagarCon::FondoPlaza if firma_por_la_plaza() => Ok(Bolsa::FondoPlaza(plaza)),
            PagarCon::AlmacenPlaza | PagarCon::FondoPlaza => Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "con el almacén o el fondo de la plaza firma el Rey, el Embajador o el Gobernador, dentro de ella", v)),
            PagarCon::AlmacenPersonal | PagarCon::Carro | PagarCon::Vale => Err(fuera_de_la_puerta()),
        }
    }

    pub(super) fn a_cobrar(&self, heroe: u64, bolsa: Bolsa, mercenario: u64, plazo: Option<u8>, personal: bool, v: u64) -> Result<(Mil, i64), Respuesta> {
        let oro = self.tarifa_de(mercenario, plazo);
        let oro = if personal { con_descuento(oro, self.descuento_de_lealtad(heroe, mercenario)) } else { oro };
        let monedas = tarifa_en_monedas(&self.estado.reglas.economia.contratos, oro);
        let h = self.heroe(heroe).expect("quien firma existe");
        let (hay, donde) = match bolsa {
            Bolsa::Monedas => {
                if h.heroe.monedas < monedas {
                    return Err(Respuesta::rechazo(rechazos::HEROE_SIN_MONEDAS, format!("la tarifa es de {monedas} monedas y el héroe tiene {}", h.heroe.monedas), v));
                }
                return Ok((0, monedas));
            }
            Bolsa::FondoPlaza(plaza) => {
                let fondo = self.estado.asentamientos[&plaza].forja.fondo;
                if fondo < monedas {
                    return Err(Respuesta::rechazo(rechazos::MERCENARIOS_SIN_FONDO, format!("la tarifa es de {monedas} monedas y el fondo de la plaza tiene {fondo}"), v));
                }
                return Ok((0, monedas));
            }
            Bolsa::Columna(c) => (de(&self.estado.ejercitos[&c].columna.carga, Recurso::Oro), "el carro lleva"),
            Bolsa::CarroPropio => (de(&h.carro, Recurso::Oro), "el carro lleva"),
            Bolsa::AlmacenPersonal => (de(&h.almacen_personal, Recurso::Oro), "el almacén personal tiene"),
            Bolsa::AlmacenPlaza(plaza) => (self.estado.asentamientos[&plaza].economia.almacen.cantidad(Recurso::Oro), "el almacén de la plaza tiene"),
        };
        if hay < oro {
            return Err(Respuesta::rechazo(rechazos::MERCENARIOS_SIN_ORO, format!("la tarifa es de {} de oro y {donde} {}", oro / UNIDAD, hay / UNIDAD), v));
        }
        Ok((oro, 0))
    }

    fn gastar_vale(&mut self, heroe: u64, plazo: Option<u8>, v: u64) -> Result<(), Respuesta> {
        let cat = &self.estado.reglas.economia.militar.objetos;
        let casilla = plazo.and_then(|dias| {
            let h = self.heroe(heroe)?;
            h.heroe.mochila.casillas.iter().find(|(_, c)| cat.objetos.get(&c.pieza.objeto).is_some_and(|f| f.tipo == objetos::datos::Tipo::Vale(dias))).map(|(&n, _)| n)
        });
        let casilla = casilla.ok_or_else(|| Respuesta::rechazo(rechazos::MERCENARIO_SIN_VALE, "no llevas en la mochila un vale de contrato de esos días", v))?;
        self.tr.tocar(Clase::Heroe, heroe);
        self.heroe_mut(heroe).heroe.mochila.sacar(casilla, 1).expect("la casilla tiene el vale");
        Ok(())
    }

    pub(super) fn pagar(&mut self, heroe: u64, bolsa: Bolsa, (oro, monedas): (Mil, i64)) {
        let de_donde = match bolsa {
            Bolsa::Monedas => {
                self.heroe_mut(heroe).heroe.monedas -= monedas;
                return;
            }
            Bolsa::FondoPlaza(plaza) => {
                self.estado.asentamientos.get_mut(&plaza).expect("la plaza del fondo existe").forja.fondo -= monedas;
                self.tr.tocar(Clase::Asentamiento, plaza);
                return;
            }
            Bolsa::AlmacenPlaza(plaza) => {
                self.estado.asentamientos.get_mut(&plaza).expect("la plaza del almacén existe").economia.almacen.quitar(Recurso::Oro, oro);
                self.tr.tocar(Clase::Asentamiento, plaza);
                return;
            }
            Bolsa::Columna(c) => {
                self.tr.tocar(Clase::Ejercito, c);
                &mut self.estado.ejercitos.get_mut(&c).expect("la columna del carro existe").columna.carga
            }
            Bolsa::CarroPropio => &mut self.heroe_mut(heroe).carro,
            Bolsa::AlmacenPersonal => &mut self.heroe_mut(heroe).almacen_personal,
        };
        *de_donde.entry(Recurso::Oro).or_insert(0) -= oro;
        de_donde.retain(|_, n| *n > 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn contratar_mercenario(
        &mut self,
        t: Instante,
        p: &Peticion,
        heroe: u64,
        mercenario: u64,
        trabajo: Trabajo,
        plazo: Option<u8>,
        residencia: Option<u64>,
        pagar_con: Option<PagarCon>,
    ) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let d = self.estado.reglas.economia.contratos.clone();
        let de_heroe = self.heroe(heroe).and_then(|h| h.faccion);
        let contratante = match (trabajo, de_heroe) {
            (Trabajo::ServicioPersonal, _) => Contratante::Heroe(heroe),
            (_, Some(f)) => Contratante::Faccion(f),
            (_, None) => return Err(rechazo(MERCENARIO_SIN_ALCANCE, "para contratar hay que pertenecer a una Facción")),
        };
        match contratante {
            Contratante::Faccion(f) if self.es_faccion_de_bots(f) => return Err(rechazo(MERCENARIO_FACCION_DE_BOTS, "las Facciones de bots no contratan")),
            Contratante::Heroe(_) if self.es_bot(heroe) => return Err(rechazo(MERCENARIO_SOLO_JUGADORES, "un bot no contrata un Séquito")),
            // shortcut: la firma de un Séquito pregunta al Séquito si queda plaza, invertirlo cuando sea el Séquito el que contrate.
            Contratante::Heroe(_) if self.sequito_lleno(heroe) => return Err(rechazo(MERCENARIO_SEQUITO_LLENO, "tu Séquito no tiene plaza libre")),
            _ => {}
        }
        let oferta = *self.estado.contratos.ofertas.get(&mercenario).ok_or_else(|| rechazo(MERCENARIO_NO_OFRECIDO, "ese héroe no está en el tablón de ningún campamento"))?;
        if self.heroe(mercenario).is_some_and(|h| h.faccion.is_some()) {
            return Err(rechazo(FACCION_YA_PERTENECE, "el mercenario ya es ciudadano de una Facción"));
        }
        let con_vale = pagar_con == Some(PagarCon::Vale);
        let bolsa = self.bolsa_de_firma(t, heroe, oferta.campamento, if con_vale { Some(PagarCon::Monedas) } else { pagar_con }, trabajo == Trabajo::ServicioPersonal)?;
        if self.estado.contratos.esperas.get(&(mercenario, contratante)).is_some_and(|&hasta| t < hasta) {
            return Err(rechazo(MERCENARIO_RECONTRATO_EN_ESPERA, "se le despidió hace poco: aún no se le puede recontratar"));
        }
        let renombre = renombre_del_plazo(&d, trabajo, plazo).map_err(|e| rechazo_de_firma(e, v))?;
        if trabajo == Trabajo::Permanente && de_heroe.and_then(|f| self.faccion(f)).is_some_and(|f| f.sin_sitio_de_permanente(&self.estado.reglas.economia.politica)) {
            return Err(rechazo(MERCENARIO_TOPE_PERMANENTES, "la Facción ya tiene los permanentes que admite su nivel"));
        }
        let residencia = match (trabajo, residencia) {
            (Trabajo::Permanente, Some(plaza)) if self.estado.asentamientos.get(&plaza).is_some_and(|a| de_heroe == Some(a.faccion)) => Some(plaza),
            (Trabajo::Permanente, _) => return Err(rechazo(MERCENARIO_OBJETIVO_INVALIDO, "el permanente reside en una plaza de la Facción")),
            (_, Some(_)) => return Err(rechazo(MERCENARIO_OBJETIVO_INVALIDO, "solo el permanente reside en una plaza")),
            (_, None) => None,
        };
        let (objetivo, puesto) = match contratante {
            Contratante::Faccion(faccion) => (Objetivo::Faccion(faccion), Some(puesto_para_firmar(trabajo, &self.puestos_de(heroe)).map_err(|e| rechazo_de_firma(e, v))?)),
            Contratante::Heroe(_) => (Objetivo::Heroe(heroe), None),
        };
        let ambito = match (puesto, residencia) {
            (None, _) => Ambito::Personal,
            (Some(_), Some(plaza)) => Ambito::Plaza(plaza),
            (Some(puesto), None) => {
                let donde_reside = self.plaza_de_residencia(heroe).filter(|p| self.estado.asentamientos.get(p).is_some_and(|a| de_heroe == Some(a.faccion)));
                ambito_de(puesto, donde_reside).map_err(|e| rechazo_de_firma(e, v))?
            }
        };
        let (oro, monedas) = if con_vale {
            self.gastar_vale(heroe, plazo, v)?;
            (0, 0)
        } else {
            let cobro = self.a_cobrar(heroe, bolsa, mercenario, plazo, trabajo == Trabajo::ServicioPersonal, v)?;
            self.pagar(heroe, bolsa, cobro);
            cobro
        };
        self.avance(t, crate::misiones::Dueno::Heroe(heroe), "contratos", 1);
        self.resolver_eleccion(t, mercenario, None);
        self.reponer_tropa(t, mercenario);
        self.estado.contratos.ofertas.remove(&mercenario);
        self.tr.tocar(Clase::Campamento, u64::from(oferta.campamento));
        let marca = match trabajo {
            Trabajo::Permanente => Marca::Permanente,
            Trabajo::ServicioPersonal => Marca::Sequito,
            _ => Marca::Temporal,
        };
        if let Some(faccion) = de_heroe {
            self.estado.politica.facciones.otorgar_marcado(faccion, mercenario, marca).expect("el mercenario no tiene Facción y la del firmante existe");
        }
        self.tras_cambiar_de_faccion(t, mercenario, None);
        if let Some(plaza) = residencia {
            self.mudar_de_residencia(mercenario, Some(Residencia::Asentamiento(plaza as u32)));
        }
        if trabajo == Trabajo::ServicioPersonal {
            let donde = self.heroe(heroe).and_then(|h| h.heroe.residencia);
            self.mudar_de_residencia(mercenario, donde);
        }
        let mut contrato = Contrato {
            mercenario,
            contratante,
            ambito,
            trabajo,
            objetivo,
            plazo,
            firmado_por: heroe,
            puesto_firma: puesto,
            firmado_en: t,
            vence: plazo.map(|dias| t + duracion(dias)),
            campamento_base: oferta.campamento,
            orden: None,
            fin_aplazado: None,
            renombre,
            cedido_a: None,
            devolucion_aplazada: false,
            retenido_hasta: None,
            juramentado: false,
        };
        contrato.orden = orden_inicial(&d, &contrato, t);
        if let Some(vence) = contrato.vence {
            self.citar_contrato(mercenario, SucesoContrato::Vence, vence);
            if contrato.es_personal() {
                self.citar_avisos(mercenario, vence, t);
            }
        }
        if let Some(vence) = contrato.orden.and_then(|o| o.vence) {
            self.citar_contrato(mercenario, SucesoContrato::VenceOrden, vence);
        }
        contrato.orden.iter().map(|o| o.objetivo).chain([objetivo]).for_each(|o| self.tocar_objetivo(&o));
        self.tocar_contratante(contrato.ambito, contratante, None);
        self.estado.contratos.contratos.insert(mercenario, contrato);
        self.despertar_mercenario(mercenario);
        self.estado.contratos.fichas.get_mut(&mercenario).expect("la ficha nace con el primer ofrecimiento").historial.firmados += 1;
        if trabajo == Trabajo::Permanente {
            self.citar_leal(mercenario, t);
        }
        let datos = vec![
            Self::contratante_en_hecho(contratante),
            ("mercenario", mercenario as i64),
            ("firmante", heroe as i64),
            ("trabajo", i64::from(trabajo_a_u8(trabajo))),
            ("plazo", plazo.map_or(0, i64::from)),
            ("oro", oro),
            ("monedas", monedas),
            ("campamento", i64::from(oferta.campamento)),
        ];
        let (heroes, facciones) = Self::oyen(mercenario, contratante);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, facciones, ..EventoNucleo::nuevo("mercenarios.contratado", t, datos) });
        self.reponer_ofrecidos(t, oferta.campamento);
        Ok(vec![])
    }

    pub(super) fn bolsa_de_renovacion(&self, t: Instante, heroe: u64, c: &Contrato, pagar_con: Option<PagarCon>) -> Result<Bolsa, Respuesta> {
        use rechazos::*;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, self.estado.version);
        let junto_a_el = self.columnas_juntas(heroe, c.mercenario, t);
        let en_el_campamento = self.esta_en_el_campamento(heroe, c.campamento_base, t);
        let en_persona = junto_a_el || en_el_campamento;
        let a_distancia = !en_persona && c.es_personal() && pagar_con.is_none_or(|forma| forma == PagarCon::Monedas);
        if !en_persona && !a_distancia {
            return Err(rechazo(CAMPAMENTO_FUERA_DE_LA_PUERTA, "prorrogar es en persona: en el campamento base del mercenario o con tu columna junto a la suya; un contrato personal, a distancia, solo con tus monedas"));
        }
        let pagar_con = if a_distancia { Some(PagarCon::Monedas) } else { pagar_con };
        if matches!(pagar_con, Some(PagarCon::AlmacenPlaza | PagarCon::FondoPlaza | PagarCon::Vale)) {
            Err(rechazo(ORDEN_FORMA_INVALIDA, "prorrogar es en persona: ni el almacén ni el fondo de la plaza ni el vale pagan una prórroga"))
        } else if pagar_con == Some(PagarCon::Monedas) {
            Ok(Bolsa::Monedas)
        } else if en_el_campamento {
            self.bolsa_en_campamento(heroe, c.campamento_base, pagar_con)
        } else if pagar_con == Some(PagarCon::AlmacenPersonal) {
            Err(rechazo(ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA, "el almacén personal está en el campamento donde se reside: junto al mercenario se paga con el carro"))
        } else {
            let columna = self.columna_que_lleva(heroe).ok_or_else(|| rechazo(HEROE_SIN_COLUMNA, "se paga con el oro del carro de tu columna: no vas en ninguna"))?;
            self.paga_el_lider(heroe, columna)?;
            Ok(Bolsa::Columna(columna))
        }
    }

    pub(super) fn prorrogar_contrato(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, plazo: u8, pagar_con: Option<PagarCon>) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let d = self.estado.reglas.economia.contratos.clone();
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion) && c.fin_aplazado.is_none());
        let c = c.cloned().ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        if c.trabajo == Trabajo::Permanente || c.juramentado {
            return Err(rechazo(MERCENARIO_TIPO_DE_CONTRATO, "solo se prorroga un contrato temporal: el permanente y el juramentado no vencen"));
        }
        if c.faccion().is_some() && !gestiona(&self.puestos_de(heroe), &c) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey, el Embajador y los cargos de la plaza del contrato lo prorrogan"));
        }
        let renombre = renombre_del_plazo(&d, c.trabajo, Some(plazo)).map_err(|e| rechazo_de_firma(e, v))?;
        let bolsa = self.bolsa_de_renovacion(t, heroe, &c, pagar_con)?;
        let cobro = self.a_cobrar(heroe, bolsa, mercenario, Some(plazo), c.es_personal(), v)?;

        self.pagar(heroe, bolsa, cobro);
        self.alargar_contrato(t, &c, heroe, plazo, renombre, cobro);
        Ok(vec![])
    }

    pub(super) fn alargar_contrato(&mut self, t: Instante, c: &Contrato, firmante: u64, plazo: u8, renombre: u32, (oro, monedas): (Mil, i64)) {
        let mercenario = c.mercenario;
        let vence = c.retenido_hasta.map_or(c.vence.expect("un temporal tiene vencimiento"), |_| t) + duracion(plazo);
        let guardado = self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer");
        guardado.vence = Some(vence);
        guardado.retenido_hasta = None;
        guardado.renombre += renombre;
        self.reponer_tropa(t, mercenario);
        self.citar_contrato(mercenario, SucesoContrato::Vence, vence);
        if let Contratante::Heroe(comandante) = c.contratante {
            self.citar_avisos(mercenario, vence, t);
            self.sumar_lealtad(t, comandante, mercenario, Suma::Renovacion);
        }
        self.tocar_contratante(c.ambito, c.contratante, c.cedido_a);
        let datos = vec![Self::contratante_en_hecho(c.contratante), ("mercenario", mercenario as i64), ("firmante", firmante as i64), ("plazo", i64::from(plazo)), ("oro", oro), ("monedas", monedas)];
        let (heroes, facciones) = Self::oyen(mercenario, c.contratante);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, facciones, ..EventoNucleo::nuevo("mercenarios.prorrogado", t, datos) });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bolsa {
    Columna(u64),
    CarroPropio,
    AlmacenPersonal,
    Monedas,
    AlmacenPlaza(u64),
    FondoPlaza(u64),
}

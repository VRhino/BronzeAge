use super::*;
use crate::estado::Dato;
use militar::columna::TipoColumna;
use militar::convocatoria::Lugar;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use politica::autorizacion::{Actor, Vista};
use politica::faccion::ErrorFaccion;
use politica::residencia::{self, ErrorResidencia};
use politica::Cargos;

impl Vista for Nucleo {
    fn duena(&self, a: u32) -> Option<u32> {
        self.estado.asentamientos.get(&u64::from(a)).map(|p| p.faccion)
    }
    fn residente(&self, h: u64, a: u32) -> bool {
        self.reside_como_miembro(h, a)
    }
    fn presente(&self, h: u64, a: u32) -> bool {
        self.heroe(h).is_some_and(|x| x.heroe.presencia.ubicacion == Ubicacion::Asentamiento(a))
    }
    fn cargos(&self, a: u32) -> Cargos {
        self.estado.asentamientos.get(&u64::from(a)).map(|p| p.cargos).unwrap_or_default()
    }
    fn gobierna(&self, h: u64, f: u32) -> bool {
        self.plazas_de(f).any(|p| p.cargos.es_titular(politica::Cargo::Gobernador, h))
    }
}

fn rechazo_de_faccion(e: ErrorFaccion) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorFaccion::NoExiste => (FACCION_NO_EXISTE, "la Facción no existe".into()),
        ErrorFaccion::NombreVacio => (FACCION_NOMBRE_VACIO, "el nombre queda vacío".into()),
        ErrorFaccion::NombreDuplicado => (FACCION_NOMBRE_DUPLICADO, "otra Facción ya se llama así".into()),
        ErrorFaccion::SigiloInvalido => (FACCION_SIGILO_INVALIDO, "el sigilo lleva piezas que no son del catálogo o repite el color del fondo".into()),
        ErrorFaccion::SigiloDuplicado => (FACCION_SIGILO_DUPLICADO, "otra Facción lleva ese mismo sigilo".into()),
        ErrorFaccion::YaPertenece => (FACCION_YA_PERTENECE, "ya es ciudadano de una Facción: 1 héroe, 1 Facción".into()),
        ErrorFaccion::CooldownIngreso { libre_en } => (FACCION_COOLDOWN_INGRESO, format!("dejó una Facción hace poco: puede pedir el ingreso desde {libre_en}")),
        ErrorFaccion::NoHaPedido => (FACCION_NO_HA_PEDIDO, "ese héroe no ha pedido entrar en esa Facción".into()),
        ErrorFaccion::NoPertenece => (FACCION_NO_PERTENECE, "no es ciudadano de ninguna Facción".into()),
        ErrorFaccion::EnEjercito => (FACCION_EN_EJERCITO, "va en un ejército o en un ejército en preparación: primero se separa (y si es el Líder, cede antes el mando)".into()),
        ErrorFaccion::NoCiudadano => (FACCION_NO_CIUDADANO, "el designado no es ciudadano de la Facción".into()),
        ErrorFaccion::SinRey => (FACCION_SIN_REY, "la Facción no tiene Rey".into()),
        ErrorFaccion::Llena => (FACCION_LLENA, "la Facción tiene ya los miembros que caben en su nivel".into()),
        ErrorFaccion::Recluta => (FACCION_RECLUTA, "es un Recluta: no recibe el trono ni la embajada".into()),
        ErrorFaccion::PuertaCerrada => (FACCION_PUERTA_CERRADA, "la Facción tiene la puerta cerrada: no se puede pedir entrar".into()),
        ErrorFaccion::Marcado => (MERCENARIO_MARCADO, "es un mercenario con contrato: ni deja la Facción por su cuenta ni recibe el trono ni la embajada".into()),
    }
}

fn rechazo_de_residencia(e: ErrorResidencia) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorResidencia::Cooldown { libre_en } => (RESIDENCIA_COOLDOWN, format!("cambió de residencia hace poco: puede volver a hacerlo desde {libre_en}")),
        ErrorResidencia::PlazaAjena => (RESIDENCIA_PLAZA_AJENA, "solo se reside en una plaza de la propia Facción".into()),
        ErrorResidencia::YaReside => (RESIDENCIA_YA_RESIDE, "ya reside ahí".into()),
        ErrorResidencia::Vetado => (RESIDENCIA_VETADO, "la plaza no le admite como residente".into()),
    }
}

impl Nucleo {
    pub fn facciones(&self) -> impl Iterator<Item = &politica::faccion::Faccion> {
        self.estado.politica.facciones.iter()
    }

    pub fn faccion(&self, id: u32) -> Option<&politica::faccion::Faccion> {
        self.estado.politica.facciones.get(id)
    }

    // shortcut: recorre héroes y plazas y relaciones en cada `CrearFaccion` y fusión, un `mayor_faccion` en la foto si se vuelven frecuentes.
    pub(super) fn siguiente_faccion(&self) -> u32 {
        let mayor = crate::proyeccion::audiencia::facciones(&self.estado).last().copied().unwrap_or(0);
        mayor.max(self.estado.politica.mayor_desaparecida) + 1
    }

    pub(super) fn disolver_si_vacia(&mut self, t: Instante, f: u32) {
        if self.plazas_de(f).next().is_some() || !politica::traslado::disolver(&mut self.estado.politica, f) {
            return;
        }
        self.tr.tocar(Clase::Faccion, u64::from(f));
        if self.estado.comercio.reputacion.remove(&f).is_some() {
            self.estado.generaciones.subir(crate::estado_comercio::entidad_reputacion(f));
        }
        self.estado.tecnologia.por_faccion.remove(&f);
        let m = &mut self.estado.memoria;
        m.exploracion.remove(&f);
        m.fichas.remove(&f);
        m.informes.remove(&f);
        m.informes_region.retain(|&(x, _, _), _| x != f);
        m.miradas.retain(|x| x.faccion != f);
        let caravanas: Vec<(u64, Option<u64>)> = self.estado.fundacion.caravanas.values().filter(|c| c.faccion == Some(f)).map(|c| (c.id, match c.situacion {
            crate::estado_fundacion::Situacion::Adjunta(e) => Some(e),
            _ => None,
        })).collect();
        for (id, columna) in caravanas {
            let antes = columna.map(|e| (e, self.velocidad_antes(e)));
            self.devolver_fundacion(id, t, "fundacion.caravana_devuelta");
            if let Some((e, antes)) = antes {
                self.recomponer_por_fundacion(e, t, antes);
            }
        }
        self.emitir_propio(t, "faccion.disuelta", vec![], vec![("faccion", i64::from(f))]);
    }

    fn pedidas_por(&self, heroe: u64) -> Vec<u64> {
        self.facciones().filter(|f| f.solicitudes.contains(&heroe)).map(|f| u64::from(f.id)).collect()
    }

    pub(super) fn otorgar_de_administracion(&mut self, heroe: u64, faccion: u32) {
        let r = self.estado.reglas.economia.politica.clone();
        let pidio = self.pedidas_por(heroe);
        let fs = &mut self.estado.politica.facciones;
        fs.crear_vacia(&r, faccion);
        fs.otorgar(faccion, heroe).expect("el héroe no es ciudadano de otra");
        self.tr.tocar_todos(Clase::Faccion, pidio.into_iter().chain([u64::from(faccion)]));
    }

    pub(super) fn es_miembro(&self, heroe: u64) -> bool {
        let fs = &self.estado.politica.facciones;
        fs.faccion_de(heroe).and_then(|f| fs.get(f)).and_then(|f| f.rango(heroe)) != Some(politica::Rango::Recluta)
    }

    pub(super) fn exigir_miembro(&self, heroe: u64) -> Result<(), Respuesta> {
        if self.es_miembro(heroe) {
            return Ok(());
        }
        Err(Respuesta::rechazo(rechazos::FACCION_RECLUTA, "es un Recluta: ni saca del almacén ni funda para la Facción", self.estado.version))
    }

    pub(super) fn exigir_miembro_de_cuenta(&self, p: &Peticion, faccion: Option<u32>) -> Result<(), Respuesta> {
        let heroes = self.estado.militar.heroes_de_cuenta(&p.actor).iter().copied();
        let suyos: Vec<u64> = heroes.filter(|&h| self.heroe(h).is_some_and(|x| x.faccion == faccion)).collect();
        match suyos.first() {
            Some(&h) if !p.admin && !suyos.iter().any(|&h| self.es_miembro(h)) => self.exigir_miembro(h),
            _ => Ok(()),
        }
    }

    fn ingresar(&mut self, t: Instante, faccion: u32, heroe: u64) -> Result<(), ErrorFaccion> {
        let r = self.estado.reglas.economia.politica.clone();
        let (pidio, en_ejercito) = (self.pedidas_por(heroe), self.en_ejercito(heroe));
        self.estado.politica.facciones.responder(&r, faccion, heroe, true, en_ejercito)?;
        self.tr.tocar_todos(Clase::Faccion, pidio);
        self.tras_cambiar_de_faccion(t, heroe, None);
        self.emitir_propio(t, "faccion.ciudadania_union", vec![], vec![("faccion", i64::from(faccion)), ("heroe", heroe as i64)]);
        self.avance(t, Dueno::Heroe(heroe), "ciudadania", 1);
        Ok(())
    }

    fn salir_de_la_faccion(&mut self, t: Instante, heroe: u64, codigo: &'static str) -> Result<(), Respuesta> {
        let en_ejercito = self.en_ejercito(heroe);
        if self.estado.politica.facciones.faccion_de(heroe).is_some() && !en_ejercito {
            self.sin_batalla_en_su_plaza(heroe)?;
        }
        let dejada = self.estado.politica.facciones.dejar(heroe, t, en_ejercito).map_err(|e| {
            let (c, m) = rechazo_de_faccion(e);
            Respuesta::rechazo(c, m, self.estado.version)
        })?;
        self.tras_cambiar_de_faccion(t, heroe, Some(dejada));
        let mut datos = vec![("faccion", i64::from(dejada)), ("heroe", heroe as i64)];
        if let Some(Residencia::Asentamiento(a)) = self.heroe(heroe).expect("existe").heroe.residencia {
            let campamento = self.puerta_de(Lugar::Asentamiento(a)).and_then(|p| self.campamento_mas_cercano(p));
            self.mudar_de_residencia(heroe, campamento.map(Residencia::Campamento));
            datos.push(("asentamiento", i64::from(a)));
            datos.extend(campamento.map(|c| ("campamento", i64::from(c))));
        }
        datos.extend(self.echar_si_ya_no_entra(t, heroe, super::dentro::MOTIVO_PUERTA_CERRADA).map(|c| ("ejercito", c as i64)));
        self.emitir_propio(t, codigo, vec![], datos);
        self.disolver_si_vacia(t, dejada);
        Ok(())
    }

    fn manda_sobre(&self, yo: u64, faccion: u32, otro: u64) -> bool {
        let residencia = match self.heroe(otro).and_then(|h| h.heroe.residencia) {
            Some(Residencia::Asentamiento(a)) => Some(a),
            _ => None,
        };
        (Actor { yo, politica: &self.estado.politica, vista: self }).manda_sobre_recluta(faccion, residencia)
    }

    pub(super) fn tras_cambiar_de_faccion(&mut self, t: Instante, heroe: u64, antes: Option<u32>) {
        let ahora = self.estado.politica.facciones.faccion_de(heroe);
        self.tr.tocar_todos(Clase::Faccion, antes.into_iter().chain(ahora).map(u64::from));
        let h = self.heroe_mut(heroe);
        h.faccion = ahora;
        let (columna, residencia) = (h.columna, h.heroe.residencia);
        let sequito = self.sequito_de(heroe);
        if let Some(e) = columna.and_then(|c| self.estado.ejercitos.get_mut(&c)).filter(|e| e.columna.participantes.iter().all(|p| p.heroe == heroe || sequito.contains(&p.heroe))) {
            e.columna.faccion = ahora;
            self.tr.tocar(Clase::Ejercito, e.id);
        }
        self.guarnicion_de_pueblos_tras_cambiar_de_faccion(heroe);
        self.guarnicion_de_visita_tras_cambiar_de_faccion(heroe);
        self.guarnicion_de_avanzadas_tras_cambiar_de_faccion(heroe);
        self.guarnicion_de_cercos_tras_cambiar_de_faccion(heroe);
        self.escolta_tras_cambiar_de_faccion(heroe);
        match residencia {
            Some(Residencia::Campamento(c)) => self.reprogramar_anillo(c, t),
            Some(Residencia::Asentamiento(a)) if self.estado.asentamientos.get(&u64::from(a)).is_some_and(|x| Some(x.faccion) != ahora) => self.vaciar_cargos_de(heroe, u64::from(a)),
            Some(Residencia::Asentamiento(_)) | None => {}
        }
        self.sequito_sigue_a_su_comandante(t, heroe);
        self.ausencia_al_cambiar_de_faccion(t, heroe, antes);
        self.fijar_rama_al_entrar(t, heroe);
    }

    fn en_ejercito(&self, heroe: u64) -> bool {
        let columna = self.estado.ejercito_de_heroe(heroe).and_then(|c| self.estado.ejercitos.get(&c));
        columna.is_some_and(|e| e.columna.tipo == TipoColumna::Ejercito || e.columna.es_formacion()) || self.estado.militar.convocatoria_de(heroe).is_some()
    }

    fn campamento_mas_cercano(&self, p: Punto) -> Option<u32> {
        self.puertas_de_campamentos().min_by_key(|&(i, c)| (c.dist2(p), i)).map(|(i, _)| i)
    }

    fn sin_batalla_en_su_plaza(&self, heroe: u64) -> Result<(), Respuesta> {
        if self.tropa_en_batalla(heroe) {
            return Err(Respuesta::rechazo(rechazos::ESCUADRA_EN_BATALLA, "tienes tropa en una batalla: no te mudas hasta que acabe", self.estado.version));
        }
        match self.heroe(heroe).and_then(|h| h.heroe.residencia) {
            Some(Residencia::Asentamiento(a)) if self.batallas_activas().next().is_some() && self.bloqueos().asentamientos.contains(&a) => {
                Err(Respuesta::rechazo(rechazos::BATALLA_BLOQUEADO, "tu plaza está en una batalla: nadie se muda de ella hasta que acabe", self.estado.version))
            }
            _ => Ok(()),
        }
    }

    fn mudarse_por_orden(&mut self, t: Instante, heroe: u64, nueva: Option<Residencia>) -> Result<(), Respuesta> {
        self.sin_convocatoria(heroe)?;
        self.sin_batalla_en_su_plaza(heroe)?;
        self.mudar_de_residencia(heroe, nueva);
        self.heroe_mut(heroe).residencia_cambiada_en = Some(t);
        Ok(())
    }

    pub fn es_faccion_de_bots(&self, f: u32) -> bool {
        self.estado.politica.facciones.get(f).and_then(|x| x.rey).is_some_and(|r| self.es_bot(r))
    }

    pub(crate) fn admite_gente(&self, f: u32) -> bool {
        let Some(x) = self.estado.politica.facciones.get(f) else { return false };
        let ciudadanos = x.sin_marca().count();
        let maximo = politica::nivel::maximo_miembros(&self.estado.reglas.economia.politica.nivel, self.nivel_de_faccion(f));
        x.admision != politica::Admision::Cerrada && !self.es_faccion_de_bots(f) && ciudadanos > 0 && ciudadanos < maximo as usize
    }

    pub(crate) fn es_bot(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.controlador == Controlador::Bot && !h.sintetico)
    }

    fn misma_clase_que_la_faccion(&self, heroe: u64, f: u32) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let bot = self.es_bot(heroe);
        match (bot, self.es_faccion_de_bots(f)) {
            (false, true) => Err(Respuesta::rechazo(rechazos::FACCION_DE_BOTS, format!("{} es una Facción de bots: no admite jugadores", ids::faccion(f)), v)),
            (true, false) => Err(Respuesta::rechazo(rechazos::FACCION_NO_ES_DE_BOTS, format!("el Rey de {} no es un bot: un bot solo entra en Facciones de bots", ids::faccion(f)), v)),
            _ => Ok(()),
        }
    }

    pub(super) fn ejecutar_politica(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let de_faccion = |e: ErrorFaccion| {
            let (c, m) = rechazo_de_faccion(e);
            rechazo(c, m)
        };
        let de_residencia = |e: ErrorResidencia| {
            let (c, m) = rechazo_de_residencia(e);
            rechazo(c, m)
        };
        let r = self.estado.reglas.economia.politica.clone();
        let existe = |n: &Nucleo, f: u32| if n.estado.politica.facciones.existe(f) { Ok(()) } else { Err(de_faccion(ErrorFaccion::NoExiste)) };
        match &p.comando {
            Comando::CrearFaccion { heroe, nombre, sigilo } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.exigir_nombre_de_jugador(nombre, "una Facción", rechazos::FACCION_NOMBRE_LARGO, rechazos::FACCION_NOMBRE_CONTROL)?;
                let (id, pidio) = (self.siguiente_faccion(), self.pedidas_por(*heroe));
                self.estado.politica.facciones.crear(&r, id, *heroe, nombre, sigilo.clone()).map_err(de_faccion)?;
                self.tr.tocar_todos(Clase::Faccion, pidio);
                self.tras_cambiar_de_faccion(t, *heroe, None);
                let nombre = self.estado.politica.facciones.get(id).expect("acaba de nacer").nombre.clone();
                self.tr.emitir(&self.estado, EventoNucleo { valores: vec![("nombre", Dato::Texto(nombre))], ..EventoNucleo::nuevo("faccion.creada", t, vec![("faccion", i64::from(id)), ("heroe", *heroe as i64)]) });
                self.avance(t, Dueno::Heroe(*heroe), "ciudadania", 1);
                Ok(vec![u64::from(id)])
            }
            Comando::SolicitarIngreso { heroe, faccion } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                self.misma_clase_que_la_faccion(*heroe, *faccion)?;
                let en_ejercito = self.en_ejercito(*heroe);
                let nueva = self.estado.politica.facciones.solicitar(&r, *faccion, *heroe, en_ejercito, t).map_err(de_faccion)?;
                if self.estado.politica.facciones.get(*faccion).is_some_and(|f| f.admision == politica::Admision::Abierta) {
                    self.ingresar(t, *faccion, *heroe).map_err(de_faccion)?;
                    return Ok(vec![]);
                }
                if !nueva {
                    return Err(sin_cambios());
                }
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "faccion.solicitud_ingreso", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *heroe as i64)]);
                Ok(vec![])
            }
            Comando::CancelarSolicitud { heroe, faccion } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                self.estado.politica.facciones.cancelar_solicitud(*faccion, *heroe).map_err(de_faccion)?;
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "faccion.solicitud_cancelada", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *heroe as i64)]);
                Ok(vec![])
            }
            Comando::ResponderSolicitud { heroe, faccion, solicitante, aceptar } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).responde_solicitudes(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "a las solicitudes responden el Rey, el Embajador y los Gobernadores de la Facción".into()));
                }
                if *aceptar {
                    self.misma_clase_que_la_faccion(*solicitante, *faccion)?;
                    self.ingresar(t, *faccion, *solicitante).map_err(de_faccion)?;
                    return Ok(vec![]);
                }
                let pidio = self.pedidas_por(*solicitante);
                self.estado.politica.facciones.responder(&r, *faccion, *solicitante, false, false).map_err(de_faccion)?;
                self.tr.tocar_todos(Clase::Faccion, pidio);
                self.emitir_propio(t, "faccion.solicitud_denegada", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *solicitante as i64)]);
                Ok(vec![])
            }
            Comando::DejarFaccion { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.salir_de_la_faccion(t, *heroe, "faccion.abandonada")?;
                Ok(vec![])
            }
            Comando::AscenderRecluta { heroe, faccion, recluta } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !self.manda_sobre(*heroe, *faccion, *recluta) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "ascienden el Rey, el Embajador y, a los que residen en su ciudad, su Gobernador".into()));
                }
                if !self.estado.politica.facciones.ascender(*faccion, *recluta).map_err(de_faccion)? {
                    return Err(sin_cambios());
                }
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "faccion.ascenso", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *recluta as i64)]);
                Ok(vec![])
            }
            Comando::ExpulsarDeFaccion { heroe, faccion, expulsado } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                let f = self.estado.politica.facciones.get(*faccion).expect("existe");
                if !f.es_ciudadano(*expulsado) {
                    return Err(de_faccion(ErrorFaccion::NoCiudadano));
                }
                let es_rey = f.rey == Some(*heroe);
                if heroe == expulsado || !(es_rey || f.rango(*expulsado) == Some(politica::Rango::Recluta) && self.manda_sobre(*heroe, *faccion, *expulsado)) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "el Rey echa a cualquiera menos a sí mismo; el Embajador, a Reclutas, y el Gobernador, a los Reclutas de su ciudad".into()));
                }
                if self.en_ejercito(*expulsado) && self.estado.politica.facciones.marca_de(*expulsado).is_none() {
                    self.sin_batalla_en_su_plaza(*expulsado)?;
                    self.sacar_de_su_columna(t, *expulsado);
                    let solo = self.columna_a_bordo(*expulsado).ok().filter(|(id, e)| e.columna.participantes.len() == 1 && e.caravanas_adjuntas.is_empty() && self.estado.fundacion.de_columna(*id).is_none()).map(|(id, _)| id);
                    if let Some(id) = solo {
                        self.desarmar_columna(t, id);
                    }
                }
                self.salir_de_la_faccion(t, *expulsado, "faccion.expulsado")?;
                Ok(vec![])
            }
            Comando::FijarPuertaDeFaccion { heroe, faccion, puerta } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).rey_de_faccion(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "la puerta de la Facción la fija su Rey".into()));
                }
                if !self.estado.politica.facciones.fijar_admision(*faccion, *puerta).map_err(de_faccion)? {
                    return Err(sin_cambios());
                }
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                let valores = vec![("puerta", Dato::Texto(puerta.nombre().to_owned()))];
                self.tr.emitir(&self.estado, EventoNucleo { valores, ..EventoNucleo::nuevo("faccion.puerta_cambiada", t, vec![("faccion", i64::from(*faccion))]) });
                Ok(vec![])
            }
            Comando::FijarBuscaDeFaccion { heroe, faccion, texto } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).rey_de_faccion(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "lo que busca la Facción lo escribe su Rey".into()));
                }
                self.exigir_texto_de_jugador(texto, "lo que busca una Facción", r.texto_jugador_maximo, rechazos::FACCION_BUSCA_LARGA, rechazos::FACCION_BUSCA_CONTROL)?;
                if !self.estado.politica.facciones.fijar_busca(*faccion, texto.trim()).map_err(de_faccion)? {
                    return Err(sin_cambios());
                }
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                Ok(vec![])
            }
            Comando::AsignarRey { heroe, faccion, designado } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).asigna_rey(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "nombra al Rey un ciudadano si no lo hay; si lo hay, solo él traspasa el trono".into()));
                }
                if self.estado.politica.facciones.get(*faccion).is_some_and(|f| f.rey == Some(*designado)) {
                    return Err(sin_cambios());
                }
                self.estado.politica.facciones.asignar_rey(*faccion, *designado).map_err(de_faccion)?;
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "cargo.rey_asignado", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *designado as i64)]);
                self.armar_relevo(t, *designado);
                Ok(vec![])
            }
            Comando::AsignarEmbajador { heroe, faccion, designado } => {
                self.autorizar_heroe(p, *heroe, false)?;
                existe(self, *faccion)?;
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).rey_de_faccion(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "solo el Rey nombra al Embajador".into()));
                }
                if self.estado.politica.facciones.get(*faccion).is_some_and(|f| f.embajador == Some(*designado)) {
                    return Err(sin_cambios());
                }
                self.estado.politica.facciones.asignar_embajador(*faccion, *designado).map_err(de_faccion)?;
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "cargo.embajador_asignado", vec![], vec![("faccion", i64::from(*faccion)), ("heroe", *designado as i64)]);
                self.avance(t, Dueno::Faccion(*faccion), "cargos", 1);
                Ok(vec![])
            }
            Comando::CambiarResidencia { heroe, asentamiento } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let duena = self.plaza_o_rechazo(*asentamiento)?.faccion;
                self.rechazar_si_tomada(p, *asentamiento)?;
                let h = self.heroe(*heroe).expect("existe");
                let (origen, destino) = (h.heroe.residencia, Residencia::Asentamiento(*asentamiento as u32));
                let vetado = self.estado.asentamientos[asentamiento].puerta.vetados.contains(heroe);
                residencia::puede_mudarse(&r, h.residencia_cambiada_en, t, h.faccion, duena, origen == Some(destino), vetado).map_err(de_residencia)?;
                self.mudarse_por_orden(t, *heroe, Some(destino))?;
                let mut datos = vec![("heroe", *heroe as i64), ("asentamiento", *asentamiento as i64)];
                if let Some(Residencia::Asentamiento(o)) = origen {
                    datos.push(("origen", i64::from(o)));
                }
                self.emitir_propio(t, "ciudadania.residencia_cambiada", vec![*asentamiento], datos);
                Ok(vec![])
            }
            Comando::ResidirEnCampamento { heroe, campamento } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.puerta_de_campamento(*campamento).ok_or_else(|| rechazo(rechazos::CAMPAMENTO_DESCONOCIDO, ids::campamento(*campamento)))?;
                let h = self.heroe(*heroe).expect("existe");
                residencia::sin_cooldown(&r, h.residencia_cambiada_en, t).map_err(de_residencia)?;
                if h.heroe.residencia == Some(Residencia::Campamento(*campamento)) {
                    return Err(de_residencia(ErrorResidencia::YaReside));
                }
                self.mudarse_por_orden(t, *heroe, Some(Residencia::Campamento(*campamento)))?;
                let datos = vec![("heroe", *heroe as i64), ("campamento", i64::from(*campamento))];
                self.emitir_propio(t, "ciudadania.residencia_en_campamento", vec![], datos);
                Ok(vec![])
            }
            Comando::DejarResidencia { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let h = self.heroe(*heroe).expect("existe");
                let Some(Residencia::Asentamiento(a)) = h.heroe.residencia else {
                    return Err(rechazo(rechazos::RESIDENCIA_SIN_PLAZA, "no reside en ninguna plaza".into()));
                };
                residencia::sin_cooldown(&r, h.residencia_cambiada_en, t).map_err(de_residencia)?;
                let campamento = self.puerta_de(Lugar::Asentamiento(a)).and_then(|p| self.campamento_mas_cercano(p));
                self.mudarse_por_orden(t, *heroe, campamento.map(Residencia::Campamento))?;
                let mut datos = vec![("heroe", *heroe as i64), ("asentamiento", i64::from(a))];
                datos.extend(campamento.map(|c| ("campamento", i64::from(c))));
                self.emitir_propio(t, "ciudadania.residencia_dejada", vec![u64::from(a)], datos);
                Ok(vec![])
            }
            Comando::FijarFaccionDeHeroe { heroe, faccion } => {
                self.autorizar_heroe(p, *heroe, true)?;
                let antes = self.heroe(*heroe).expect("existe").faccion;
                if antes == *faccion {
                    return Err(sin_cambios());
                }
                self.estado.politica.facciones.quitar(*heroe);
                if let Some(f) = faccion {
                    self.otorgar_de_administracion(*heroe, *f);
                }
                self.tras_cambiar_de_faccion(t, *heroe, antes);
                Ok(vec![])
            }
            _ => unreachable!("solo se llama con órdenes de política"),
        }
    }
}

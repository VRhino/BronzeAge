use crate::estado_comercio::CausaPerdida;
use super::*;
use crate::estado::{PlanEnPausa, SucesoMilitar, PRIO_LLEGADA, PRIO_SALIDA, PRIO_UMBRAL};
use super::viaje::pausar_plan;
use crate::estado_militar::{entidad_formacion, entidad_peticion_de_union};
use ::mercenarios::Objetivo;
use comercio::caravana::TipoCaravana;
use militar::columna::{self, Columna, ErrorColumna, TipoColumna};
use militar::convocatoria::Lugar;
use militar::escuadra::{Contenedor, Escuadra};
use militar::presencia::Ubicacion;
use militar::racion;
use militar::racion::Estado as EstadoMarcha;

pub(super) fn rechazo_de_columna(e: ErrorColumna) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorColumna::YaVasEnEsaColumna => (COLUMNA_YA_VAS_EN_ELLA, "ya vas en esa columna"),
        ErrorColumna::NoAdmite => (COLUMNA_NO_ADMITE, "esa columna no admite a nadie más"),
        ErrorColumna::NoHayEjercito => (COLUMNA_NO_ES_EJERCITO, "solo se une a un ejército o a una formación"),
        ErrorColumna::SoloUnaPersonal => (COLUMNA_SOLO_UNA_PERSONAL, "una columna en formación no se une a otra"),
        ErrorColumna::OtraFaccion => (COLUMNA_OTRA_FACCION, "un ejército lo componen ciudadanos de una sola Facción"),
        ErrorColumna::Lejos => (COLUMNA_LEJOS, "hay que estar junto a la columna"),
        ErrorColumna::NoPregunta => (COLUMNA_NO_PREGUNTA, "la política de esa columna no es preguntar: no hay a quién pedir permiso"),
        ErrorColumna::NoVaDentro => (COLUMNA_NO_VA_DENTRO, "no vas en esa columna"),
        ErrorColumna::DeUnaPersonalNoTeSeparas => (COLUMNA_DE_UNA_PERSONAL_NO_TE_SEPARAS, "de una columna personal no te separas: es tuya"),
        ErrorColumna::ElLiderNoPuede => (COLUMNA_EL_LIDER_NO_PUEDE, "el Líder no se separa: cede antes el mando"),
        ErrorColumna::EsElUltimo => (COLUMNA_ES_EL_ULTIMO, "el último no se separa: la columna no se vacía en campo abierto"),
        ErrorColumna::SoloElLider => (COLUMNA_SOLO_EL_LIDER, "solo el Líder puede hacerlo"),
        ErrorColumna::YaEresElLider => (COLUMNA_YA_ERES_EL_LIDER, "ya eres el Líder"),
        ErrorColumna::SucesorFuera => (COLUMNA_SUCESOR_FUERA, "el sucesor tiene que ir dentro de la columna"),
        ErrorColumna::NoHayPeticion => (COLUMNA_NO_HAY_PETICION, "no hay una petición de ese héroe"),
        ErrorColumna::PeticionCaducada => (COLUMNA_PETICION_CADUCADA, "la petición caducó: el silencio vale como un no"),
        ErrorColumna::YaEsEjercito => (COLUMNA_YA_ES_EJERCITO, "un ejército no organiza otro"),
        ErrorColumna::YaOrganizando => (COLUMNA_YA_ORGANIZANDO, "ya se está organizando un ejército"),
        ErrorColumna::NoEstaSolo => (COLUMNA_NO_ESTA_SOLO, "solo se organiza un ejército yendo solo"),
        ErrorColumna::PoliticaInvalida => (COLUMNA_POLITICA_INVALIDA, "la política de una formación es aceptar o preguntar"),
        ErrorColumna::NoEsUnaFormacion => (COLUMNA_NO_ES_UNA_FORMACION, "esa columna no es una formación"),
    }
}

impl Nucleo {
    pub fn ejercito(&self, id: u64) -> Option<&Ejercito> {
        self.estado.ejercitos.get(&id)
    }

    pub fn columna_del_heroe(&self, heroe: u64) -> Option<&Ejercito> {
        self.estado.ejercitos.get(&self.estado.ejercito_de_heroe(heroe)?)
    }

    pub fn escuadras_de_columna(&self, id: u64) -> Vec<&Escuadra> {
        let Some(e) = self.estado.ejercitos.get(&id) else { return vec![] };
        self.escuadras_a_bordo(e).collect()
    }

    fn escuadras_a_bordo<'a>(&'a self, e: &'a Ejercito) -> impl Iterator<Item = &'a Escuadra> + 'a {
        e.columna.escuadras.iter().filter_map(move |&s| {
            e.columna.participantes.iter().find_map(|p| self.heroe(p.heroe)?.heroe.escuadra(s)).or_else(|| self.escuadra(s).map(|(_, esc)| esc))
        })
    }

    pub fn soldados_de_columna(&self, id: u64) -> Option<i64> {
        let e = self.estado.ejercitos.get(&id)?;
        Some(racion::soldados(self.escuadras_a_bordo(e)))
    }

    pub fn consumo_de_columna(&self, id: u64) -> Option<Mil> {
        Some(-self.estado.ejercitos.get(&id)?.columna.viveres.por_minuto)
    }

    pub fn alcance_de_vista(&self, id: u64) -> Option<Mil> {
        let e = self.estado.ejercitos.get(&id)?;
        Some(columna::alcance_de_vista(&self.estado.reglas.economia.militar, self.escuadras_de_columna(e.id)))
    }

    pub fn velocidad_de_ejercito(&self, id: u64) -> Option<Mil> {
        Some(self.velocidad_de_columna(self.estado.ejercitos.get(&id)?))
    }

    pub fn convocatoria(&self, id: u64) -> Option<&militar::convocatoria::Convocatoria> {
        self.estado.militar.convocatorias.get(&id)
    }

    pub fn convocatorias_del_lugar(&self, lugar: Lugar) -> Vec<&militar::convocatoria::Convocatoria> {
        self.estado.militar.convocatorias.values().filter(|c| c.lugar == lugar).collect()
    }

    // shortcut: va al punto donde está ahora su destino y no alcanza a una columna que sigue caminando, interceptarla con `encuentros::interceptar` si se nota.
    pub(super) fn marchar_hacia(&mut self, t: Instante, columna: u64, destino: Punto) -> Option<Instante> {
        let e = &self.estado.ejercitos[&columna];
        let (origen, faccion, hasta) = (e.posicion_en(t), e.columna.faccion, self.destino_de_marcha(destino));
        let opciones = self.opciones_de_columna(faccion, origen, hasta);
        self.metricas.rutas_calculadas += 1;
        let camino = self.rutas.ruta_con(&mut self.escritorio, origen, hasta, &opciones).map(|c| self.cortar_en_el_contorno(c, destino))?;
        if camino.puntos.len() < 2 {
            return None;
        }
        self.fijar_persecucion(columna, None);
        self.poner_ruta(columna, t, camino);
        self.estado.ejercitos[&columna].plan.fin()
    }

    pub(super) fn nuevo_id(&mut self) -> u64 {
        self.estado.siguiente_id += 1;
        self.estado.siguiente_id - 1
    }

    pub(super) fn cuenta_de(&self, heroe: u64) -> Option<&str> {
        self.heroe(heroe).map(|h| h.cuenta.as_str())
    }

    pub(super) fn manda_columna(&self, p: &Peticion, e: &Ejercito, solo_lider: bool) -> bool {
        p.admin || if solo_lider { self.cuenta_de(e.columna.lider) == Some(p.actor.as_str()) } else { e.columna.participantes.iter().any(|x| self.cuenta_de(x.heroe) == Some(p.actor.as_str())) }
    }

    pub(super) fn entrega_un_ciudadano(&self, p: &Peticion, e: &Ejercito, faccion: u32) -> bool {
        p.admin || e.columna.participantes.iter().any(|x| self.heroe(x.heroe).is_some_and(|h| h.cuenta == p.actor && h.faccion == Some(faccion)))
    }

    pub(super) fn autorizar_movimiento(&self, p: &Peticion, e: &Ejercito) -> Result<(), Respuesta> {
        let v = self.estado.version;
        if !self.manda_columna(p, e, true) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya", v));
        }
        if e.columna.es_formacion() {
            return Err(Respuesta::rechazo(rechazos::COLUMNA_EN_FORMACION, "una formación no se mueve: espera a ser un ejército", v));
        }
        if e.en_batalla {
            return Err(Respuesta::rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla: no se la puede tocar", v));
        }
        if !p.admin {
            let lider = self.heroe(e.columna.lider).map(|h| &h.heroe.presencia);
            if lider.is_some_and(|l| l.fuera()) {
                return Err(Respuesta::rechazo(rechazos::HEROE_FUERA_DEL_MUNDO, "fuera del mundo solo se puede conectar", v));
            }
            if lider.is_none_or(|l| l.ubicacion != Ubicacion::Columna(e.id)) {
                return Err(Respuesta::rechazo(rechazos::HEROE_DENTRO_DE_UN_LUGAR, "dentro de un lugar no se dirige la columna: hay que salir antes", v));
            }
        }
        Ok(())
    }

    pub(super) fn participantes_de(e: &Ejercito) -> Vec<u64> {
        e.columna.participantes.iter().map(|p| p.heroe).collect()
    }

    pub(super) fn escuadras_de_heroe_en(&self, heroe: u64, columna: u64) -> Vec<u64> {
        self.heroe(heroe).map_or(vec![], |h| h.heroe.escuadras.iter().filter(|e| e.contenedor == Contenedor::Ejercito(columna)).map(|e| e.id).collect())
    }

    pub(super) fn poner_escuadras_en(&mut self, heroes: &[u64], ids: &[u64], contenedor: Contenedor, t: Instante) {
        for h in heroes {
            self.tr.tocar(Clase::Heroe, *h);
            let Some(h) = self.estado.militar.heroes.get_mut(h) else { continue };
            for e in h.heroe.escuadras.iter_mut().filter(|e| ids.contains(&e.id)) {
                e.contenedor = contenedor;
                if !matches!(contenedor, Contenedor::Ejercito(_)) {
                    e.moral_quieta(t);
                }
            }
        }
    }

    pub(super) fn reanclar_consumo(&mut self, id: u64, t: Instante) {
        let solos = self.va_solo_un_mercenario(id) || self.acampa_en_cerco(id);
        let Estado { ejercitos, militar, reglas, .. } = &mut self.estado;
        let Some(e) = ejercitos.get_mut(&id) else { return };
        let heroes = Self::participantes_de(e);
        e.columna.reanclar_consumo(&reglas.economia.militar, t, &|ids| militar.soldados_de(&heroes, ids));
        if solos {
            racion::anotar_consumo(&mut e.columna.viveres, t, 0);
        }
    }

    fn acampa_en_cerco(&self, id: u64) -> bool {
        let en_cerco = |h| self.heroe(h).is_some_and(|x| matches!(x.heroe.presencia.ubicacion, Ubicacion::Cerco(_)));
        self.estado.ejercitos.get(&id).is_some_and(|e| !e.columna.participantes.is_empty() && e.columna.participantes.iter().all(|p| en_cerco(p.heroe)))
    }

    fn va_solo_un_mercenario(&self, id: u64) -> bool {
        self.estado.ejercitos.get(&id).is_some_and(|e| !e.columna.participantes.is_empty() && e.columna.participantes.iter().all(|p| self.es_mercenario_solo(p.heroe)))
    }

    pub(super) fn poner_marcha(&mut self, id: u64, t: Instante, estado: EstadoMarcha) {
        let solos = self.va_solo_un_mercenario(id);
        let Estado { ejercitos, militar, reglas, .. } = &mut self.estado;
        let Some(e) = ejercitos.get_mut(&id) else { return };
        let heroes = Self::participantes_de(e);
        e.columna.poner_estado(&reglas.economia.militar, t, estado, &|ids| militar.soldados_de(&heroes, ids));
        if solos {
            racion::anotar_consumo(&mut e.columna.viveres, t, 0);
        }
    }

    pub(super) fn sincronizar_hambre(&mut self, id: u64, t: Instante) {
        if self.acampa_en_cerco(id) {
            return;
        }
        let Estado { ejercitos, militar, reglas, .. } = &mut self.estado;
        let Some(e) = ejercitos.get(&id) else { return };
        let come = e.columna.viveres.valor_en(t) > 0;
        for p in &e.columna.participantes {
            let Some(h) = militar.heroes.get_mut(&p.heroe) else { continue };
            self.tr.tocar(Clase::Heroe, p.heroe);
            for esc in h.heroe.escuadras.iter_mut().filter(|s| s.contenedor == Contenedor::Ejercito(id)) {
                esc.con_racion(&reglas.economia.militar, t, come);
            }
        }
    }

    fn proxima_desercion(&self, e: &Ejercito, t: Instante) -> Option<Instante> {
        if e.columna.viveres.valor_en(t) > 0 || self.acampa_en_cerco(e.id) {
            return None;
        }
        e.columna.participantes.iter().filter_map(|p| self.heroe(p.heroe)).flat_map(|h| h.heroe.escuadras.iter()).filter(|s| s.contenedor == Contenedor::Ejercito(e.id)).filter_map(|s| s.desercion_a_partir_de(t + 1)).min()
    }

    pub(super) fn programar_desercion(&mut self, id: u64, t: Instante) {
        let Some(e) = self.estado.ejercitos.get(&id) else { return };
        if let Some(d) = self.proxima_desercion(e, t) {
            let clave = self.estado.generaciones.clave(id);
            self.estado.cola.programar(d.max(t), PRIO_UMBRAL, clave, Carga::Militar(SucesoMilitar::Desercion));
        }
    }

    pub(super) fn evento_de_columna(&mut self, codigo: &'static str, t: Instante, id: u64, plazas: Vec<u64>, datos: Vec<(&'static str, i64)>) {
        let punto = self.estado.ejercitos.get(&id).map(|e| e.posicion_en(t));
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: vec![id], asentamientos: plazas, punto, datos, ..Default::default() });
    }

    pub(super) fn alta_de_columna(&mut self, t: Instante, e: Ejercito) {
        let (id, heroes, escuadras) = (e.id, Self::participantes_de(&e), e.columna.escuadras.clone());
        for h in &heroes {
            if let Some(h) = self.estado.militar.heroes.get_mut(h) {
                h.columna = Some(id);
                self.tr.tocar(Clase::Heroe, h.heroe.id);
            }
        }
        self.estado.ejercitos.insert(id, e);
        self.poner_escuadras_en(&heroes, &escuadras, Contenedor::Ejercito(id), t);
        self.tr.tocar(Clase::Ejercito, id);
        if self.va_solo_un_mercenario(id) {
            self.reanclar_consumo(id, t);
        }
        self.sincronizar_hambre(id, t);
        self.programar_ejercito(id, t);
        self.anunciar_columna(id, Motivo::Plan);
    }

    pub(super) fn baja_de_columna(&mut self, id: u64) {
        self.fijar_fundaciones_de(id);
        self.fijar_persecucion(id, None);
        self.estado.ejercitos.remove(&id);
        self.estado.generaciones.subir(id);
        self.estado.generaciones.subir(entidad_formacion(id));
        self.tr.tocar(Clase::Ejercito, id);
        self.avisar_plan(id, false);
        self.anunciar_columna(id, Motivo::Plan);
    }

    pub(super) fn ubicar_en_columna(&mut self, heroe: u64, columna: u64) {
        if let Some(antes) = self.heroe(heroe).map(|h| h.heroe.presencia.ubicacion) {
            self.tocar_batallas_del_lugar(antes);
        }
        if let Some(h) = self.estado.militar.heroes.get_mut(&heroe) {
            self.tr.tocar(Clase::Heroe, heroe);
            h.columna = Some(columna);
            h.heroe.presencia.ubicacion = Ubicacion::Columna(columna);
        }
        self.anunciar_columna(columna, Motivo::Ritmo);
    }

    pub(super) fn columna_suelta(&self, columna: Columna, posicion: Punto) -> Ejercito {
        Ejercito { id: columna.id, columna, posicion, plan: Plan::default(), velocidad_fija: None, caravanas_adjuntas: vec![], persiguiendo: None, en_batalla: false, plan_en_pausa: None, version: 0 }
    }

    pub(super) fn disolver_columna(&mut self, t: Instante, id: u64) {
        let Some(e) = self.estado.ejercitos.get(&id) else { return };
        let (posicion, adjuntas, participantes) = (e.posicion_en(t), e.caravanas_adjuntas.clone(), Self::participantes_de(e));
        self.campana(t, &participantes, Objetivo::Ejercito(id));
        self.baja_de_columna(id);
        for c in adjuntas {
            let Some(caravana) = self.estado.comercio.caravana(c) else { continue };
            let origen = caravana.origen as u64;
            match (caravana.tipo == TipoCaravana::Comercial).then(|| self.plan_de_regreso(c, posicion, t)).flatten() {
                Some((plan, camino)) => {
                    let i = self.estado.comercio.posicion_caravana(c).expect("existe");
                    let k = &mut self.estado.comercio.flota[i];
                    if k.volver_por_su_cuenta(plan.clone()).is_err() {
                        continue;
                    }
                    (k.ruta, k.costes, k.posicion) = (camino.puntos, camino.costes, posicion);
                    self.instalar_plan(c, plan);
                    self.emitir_comercio(t, comercio::evento::Evento::CaravanaVuelve { caravana: c }, vec![origen], &[("sinNadie", 1)]);
                }
                None => drop(self.perder_caravana(t, c, Some(CausaPerdida::SinCamino))),
            }
        }
        self.evento("ejercito.disuelto", t, id, Some(posicion), vec![]);
    }

    pub(super) fn suceso_militar(&mut self, entidad: u64, suceso: SucesoMilitar, t: Instante) {
        match suceso {
            SucesoMilitar::Desercion => self.desercion_de_columna(entidad, t),
            SucesoMilitar::CaducaFormacion => self.caduca_formacion(crate::estado_comercio::id_de_entidad(entidad), t),
            SucesoMilitar::CaducaPeticion { columna } => self.caduca_peticion_de_union(columna, crate::estado_comercio::id_de_entidad(entidad), t),
            SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria } => self.caduca_peticion_de_convocatoria(convocatoria, crate::estado_comercio::id_de_entidad(entidad), t),
            SucesoMilitar::CaducaLlamada => self.caduca_llamada(crate::estado_comercio::id_de_entidad(entidad), t),
            SucesoMilitar::PresaFueraDeVista { presa, presa_generacion } => self.presa_fuera_de_vista(entidad, presa, presa_generacion, t),
            SucesoMilitar::VenceMudanza => self.vence_mudanza(crate::estado_comercio::id_de_entidad(entidad), t),
        }
    }

    fn desercion_de_columna(&mut self, id: u64, t: Instante) {
        let mr = self.estado.reglas.economia.militar.clone();
        let Some(e) = self.estado.ejercitos.get(&id) else { return };
        let heroes = Self::participantes_de(e);
        let mut bajas = Vec::new();
        for h in heroes {
            let Some(hn) = self.estado.militar.heroes.get_mut(&h) else { continue };
            self.tr.tocar(Clase::Heroe, h);
            for s in hn.heroe.escuadras.iter_mut().filter(|s| s.contenedor == Contenedor::Ejercito(id) && s.deserta_en(t)) {
                let n = s.desertar(&mr, t);
                if n > 0 {
                    bajas.push((s.plaza_origen.map(u64::from), h, s.id, n));
                }
            }
        }
        self.reanclar_consumo(id, t);
        self.reprogramar_columna(id, t);
        for (plaza, heroe, escuadra, desertores) in bajas {
            self.evento_de_columna("tropas.desercion", t, id, plaza.into_iter().collect(), vec![("heroe", heroe as i64), ("escuadra", escuadra as i64), ("desertores", desertores)]);
        }
    }

    fn caduca_formacion(&mut self, id: u64, t: Instante) {
        if !self.estado.ejercitos.get(&id).is_some_and(|e| !e.en_batalla && e.columna.formacion_vencida(t)) {
            return;
        }
        self.deshacer_formacion(id, t);
    }

    fn caduca_peticion_de_union(&mut self, columna: u64, solicitante: u64, t: Instante) {
        let Some(e) = self.estado.ejercitos.get_mut(&columna) else { return };
        let antes = e.columna.peticiones.len();
        e.columna.peticiones.retain(|p| !(p.heroe == solicitante && t >= p.expira_en));
        if e.columna.peticiones.len() == antes {
            return;
        }
        self.tr.tocar(Clase::Ejercito, columna);
        let punto = self.estado.ejercitos.get(&columna).map(|e| e.posicion_en(t));
        self.tr.emitir(&self.estado, EventoNucleo { ejercitos: vec![columna], heroes: vec![solicitante], punto, ..EventoNucleo::nuevo("columna.peticion_caducada", t, vec![("solicitante", solicitante as i64)]) });
    }

    pub(super) fn programar_caducidad_de_peticion(&mut self, columna: u64, solicitante: u64, expira_en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_peticion_de_union(solicitante));
        self.estado.cola.programar(expira_en, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::CaducaPeticion { columna }));
    }

    pub(super) fn sucesor_automatico(&self, columna: &Columna, saliente: u64) -> Option<u64> {
        let conectado = |h: u64| self.heroe(h).is_some_and(|x| !x.heroe.presencia.fuera() && x.heroe.presencia.desconecta_en.is_none());
        let libre = |h: u64| !self.es_marcado(h);
        columna
            .sucesor(saliente, &|h| conectado(h) && libre(h))
            .or_else(|| columna.sucesor(saliente, &libre))
            .or_else(|| columna.sucesor(saliente, &conectado))
            .or_else(|| columna.sucesor(saliente, &|_| true))
    }

    pub(super) fn sale_del_mundo(&mut self, id: u64, t: Instante) {
        self.salir_del_grupo_al_irse(t, id);
        let mr = self.militar_de(self.heroe(id).and_then(|h| h.faccion));
        let residencia = self.heroe(id).and_then(|h| match h.heroe.residencia {
            Some(militar::heroe::Residencia::Asentamiento(a)) => Some(a as u64),
            _ => None,
        });
        let ubicacion = self.heroe(id).expect("existe").heroe.presencia.ubicacion;
        let campamento = if let Ubicacion::Cerco(x) = ubicacion { self.cerco(x).map(|c| c.posicion) } else { None };
        let c = match (ubicacion, campamento) {
            (Ubicacion::Columna(c), _) => c,
            (_, Some(puerta)) => self.salir_al_mapa(t, id, puerta),
            _ => {
                self.sacar_del_mundo(t, id, Punto::default());
                self.emitir_propio(t, "heroe.sale_del_mundo", residencia.into_iter().collect(), vec![("heroe", id as i64)]);
                return;
            }
        };
        let sequito: Vec<u64> = self.sequito_de(id).into_iter().filter(|&m| self.heroe(m).is_some_and(|h| h.heroe.presencia.ubicacion == ubicacion) && !self.heroe_en_batalla(m)).collect();
        let e = &self.estado.ejercitos[&c];
        let todos_suyos = e.columna.participantes.iter().all(|p| p.heroe == id || sequito.contains(&p.heroe));
        let politica = (!sequito.is_empty() && todos_suyos).then_some(e.columna.politica);
        self.heroe_mut(id).politica_al_volver = politica;
        for m in sequito {
            self.sale_del_mundo(m, t);
        }
        let e = &self.estado.ejercitos[&c];
        let (posicion, suyas, antes) = (campamento.unwrap_or(e.posicion_en(t)), self.escuadras_de_heroe_en(id, c), self.velocidad_de_columna(e));
        let solo = e.columna.participantes.len() <= 1;
        let (carro, viveres) = if !solo {
            let sucesor = self.sucesor_automatico(&e.columna, id);
            let Estado { ejercitos, militar, .. } = &mut self.estado;
            let e = ejercitos.get_mut(&c).expect("existe");
            let lider_antes = e.columna.lider;
            if let Some(s) = sucesor.filter(|_| lider_antes == id) {
                e.columna.lider = s;
            }
            let heroes = Self::participantes_de(e);
            let suya = e.columna.desgajar(&mr, id, &suyas, 0, t, &|ids| militar.soldados_de(&heroes, ids)).expect("va dentro");
            let nuevo_lider = e.columna.lider;
            if lider_antes == id {
                self.evento_de_columna("columna.liderazgo_cedido", t, c, vec![], vec![("anterior", id as i64), ("sucesor", nuevo_lider as i64)]);
            }
            (suya.carga, suya.viveres.valor_en(t))
        } else {
            (e.columna.carga.clone(), e.columna.viveres.valor_en(t))
        };
                self.poner_escuadras_en(&[id], &suyas, Contenedor::Fuera, t);
        let cap = mr.logistica.capacidad_viveres;
        let hn = self.heroe_mut(id);
        hn.carro = carro;
        hn.heroe.viveres = viveres.min(cap);
        hn.columna = None;
        self.sacar_del_mundo(t, id, posicion);
        if solo {
            self.disolver_columna(t, c);
        } else {
            self.recomponer_columna(c, t, antes);
        }
        self.emitir_propio(t, "heroe.sale_del_mundo", residencia.into_iter().collect(), vec![("heroe", id as i64), ("columna", c as i64)]);
    }

    pub(super) fn volver_al_mundo(&mut self, t: Instante, id: u64) -> Vec<u64> {
        self.cambia_presencia(t, id, true);
        let mr = self.militar_de(self.heroe(id).and_then(|h| h.faccion));
        let hn = self.heroe(id).expect("existe");
        let residencia = match hn.heroe.residencia {
            Some(militar::heroe::Residencia::Asentamiento(a)) => Some(a as u64),
            _ => None,
        };
        let Ubicacion::Desconectado(punto) = hn.heroe.presencia.ubicacion else {
            self.emitir_propio(t, "heroe.vuelve_al_mundo", residencia.into_iter().collect(), vec![("heroe", id as i64)]);
            return vec![];
        };
        let escuadras: Vec<u64> = hn.heroe.escuadras.iter().filter(|e| e.contenedor == Contenedor::Fuera).map(|e| e.id).collect();
        let (faccion, carro, viveres) = (hn.faccion, hn.carro.clone(), hn.heroe.viveres);
        let columna_id = self.nuevo_id();
        let heroes = [id];
        let militar = &self.estado.militar;
        let columna = Columna::salir(&mr, columna_id, faccion, id, TipoColumna::Personal, militar::columna::Politica::Rechazar, escuadras, carro, viveres, t, &|ids| militar.soldados_de(&heroes, ids));
        let hn = self.heroe_mut(id);
        hn.carro.clear();
        hn.heroe.viveres = 0;
        let e = self.columna_suelta(columna, punto);
        self.alta_de_columna(t, e);
        self.ubicar_en_columna(id, columna_id);
        self.emitir_propio(t, "heroe.vuelve_al_mundo", residencia.into_iter().collect(), vec![("heroe", id as i64), ("columna", columna_id as i64)]);
        for m in self.sequito_de(id) {
            if self.heroe(m).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Desconectado(punto)) {
                if let Some(&suya) = self.reconectar_mercenario(t, m).first() {
                    self.fusionar_sequito(t, columna_id, suya).expect("vuelven al mismo punto, en columnas personales y de la misma Facción");
                }
            }
        }
        if let Some(politica) = self.heroe_mut(id).politica_al_volver.take() {
            self.estado.ejercitos.get_mut(&columna_id).expect("la acaba de crear").columna.politica = politica;
        }
        vec![columna_id]
    }

    pub(super) fn volver_al_campamento(&mut self, t: Instante, p: &Peticion, heroe: u64) {
        let Some(punto) = self.columna_de(heroe).map(|c| self.estado.ejercitos[&c].posicion) else { return };
        let cerco = self.estado.cercos.cercos.values().find(|c| c.posicion == punto && self.cerco_admite(c, heroe)).map(|c| c.id);
        if let Some(cerco) = cerco {
            drop(self.meter_en_cerco(t, p, cerco, heroe));
        }
    }

    pub(super) fn si_esta_fuera_sale_del_mundo(&mut self, id: u64, t: Instante) {
        if self.heroe(id).is_some_and(|h| h.heroe.presencia.fuera()) {
            self.sale_del_mundo(id, t);
        }
    }

    pub(super) fn reconectar_mercenario(&mut self, t: Instante, mercenario: u64) -> Vec<u64> {
        if !matches!(self.heroe(mercenario).map(|h| h.heroe.presencia.ubicacion), Some(Ubicacion::Desconectado(_))) {
            return vec![];
        }
        self.heroe_mut(mercenario).heroe.presencia.conectarse();
        self.volver_al_mundo(t, mercenario)
    }

    pub fn columna_entra_en_batalla(&mut self, t: Instante, id: u64) -> bool {
        let t = t.max(self.estado.ahora);
        self.procesar_hasta(t);
        let entra = self.apartar_columna(t, id);
        self.cerrar_version(t, entra);
        entra
    }

    pub fn columna_sale_de_batalla(&mut self, t: Instante, id: u64) -> bool {
        let t = t.max(self.estado.ahora);
        self.procesar_hasta(t);
        let sale = self.reponer_columna(t, id);
        self.cerrar_version(t, sale);
        sale
    }

    pub(super) fn apartar_columna(&mut self, t: Instante, id: u64) -> bool {
        let Some(e) = self.estado.ejercitos.get(&id) else { return false };
        if e.en_batalla {
            return false;
        }
        let en_marcha = e.marchando().then(|| (e.plan.clone(), self.velocidad_de_columna(e)));
        if en_marcha.is_some() {
            self.detener(id, t);
        }
        let e = self.estado.ejercitos.get_mut(&id).expect("existe");
        e.en_batalla = true;
        e.plan_en_pausa = en_marcha.map(|(plan, velocidad)| PlanEnPausa { desde: t, velocidad, plan });
        let punto = e.posicion;
        self.poner_marcha(id, t, EstadoMarcha::Apartada);
        self.reprogramar_columna(id, t);
        self.evento("ejercito.en_batalla", t, id, Some(punto), vec![]);
        true
    }

    pub(super) fn reponer_columna(&mut self, t: Instante, id: u64) -> bool {
        let Some(e) = self.estado.ejercitos.get_mut(&id).filter(|e| e.en_batalla) else { return false };
        e.en_batalla = false;
        let (punto, heroes, pausa) = (e.posicion, Self::participantes_de(e), e.plan_en_pausa.take());
        self.tr.tocar(Clase::Ejercito, id);
        match pausa {
            Some(PlanEnPausa { desde, velocidad, plan }) => {
                self.estado.ejercitos.get_mut(&id).expect("existe").plan = pausar_plan(&plan, desde, t, punto);
                self.poner_marcha(id, t, EstadoMarcha::Marchando);
                let despues = self.velocidad_de_columna(&self.estado.ejercitos[&id]);
                if !self.reescalar_marcha(id, t, velocidad, despues) {
                    self.reprogramar_columna(id, t);
                }
            }
            None => {
                self.poner_marcha(id, t, EstadoMarcha::Estacionada);
                self.reprogramar_columna(id, t);
            }
        }
        let pendientes: Vec<u64> = heroes.into_iter().filter(|&h| self.heroe(h).is_some_and(|x| x.heroe.presencia.desconecta_en.is_some() && !x.heroe.presencia.fuera())).collect();
        for h in pendientes {
            let clave = self.estado.generaciones.clave(h);
            self.estado.cola.programar(t, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
        }
        self.evento("ejercito.sale_de_batalla", t, id, Some(punto), vec![]);
        self.caduca_formacion(id, t);
        true
    }

    pub(super) fn velocidad_de_columna(&self, e: &Ejercito) -> Mil {
        let flota = &self.estado.reglas.economia.comercio.flota;
        let mut caravanas: Vec<Mil> = e.caravanas_adjuntas.iter().filter_map(|&c| self.estado.comercio.caravana(c)).map(|c| c.velocidad(flota)).filter(|&v| v > 0).collect();
        if self.estado.fundacion.de_columna(e.id).is_some() {
            caravanas.push(flota.construccion.velocidad);
        }
        let por_minuto = match e.velocidad_fija {
            Some(v) => caravanas.into_iter().chain(std::iter::once(v * 60)).min().unwrap_or(0),
            None => columna::velocidad(&self.estado.reglas.economia.militar, self.escuadras_en(e), caravanas, e.columna.participantes.len()),
        };
        let por_minuto = if e.columna.forzada { por_minuto * self.estado.reglas.economia.militar.movimiento.factor_velocidad_forzada / 1_000_000 } else { por_minuto };
        por_minuto / 60
    }

    pub(super) fn escuadras_en<'a>(&'a self, e: &'a Ejercito) -> impl Iterator<Item = &'a Escuadra> + 'a {
        e.columna.participantes.iter().filter_map(|p| self.heroe(p.heroe)).flat_map(|h| h.heroe.escuadras.iter()).filter(|s| s.contenedor == Contenedor::Ejercito(e.id))
    }

    pub(super) fn recomponer_columna(&mut self, id: u64, t: Instante, antes: Mil) {
        self.reanclar_consumo(id, t);
        let despues = self.estado.ejercitos.get(&id).map_or(0, |e| self.velocidad_de_columna(e));
        if !self.reescalar_marcha(id, t, antes, despues) {
            self.reprogramar_columna(id, t);
        }
    }

    pub(super) fn es_ejercito(e: &Ejercito) -> bool {
        e.columna.tipo == TipoColumna::Ejercito && !e.columna.es_formacion()
    }
}

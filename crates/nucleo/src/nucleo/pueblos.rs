use crate::estado_comercio::CausaPerdida;
use super::*;
use crate::nucleo::mercado::id32;
use asentamiento::edificio::Edificios;
use asentamiento::catalogo::Tipo;
use asentamiento::pueblos::{Cultivo, ErrorPueblo, Pueblo};
use asentamiento::Costo;
use super::dentro::MOTIVO_DESTRUIDO;
use comercio::acarreo;
use super::viaje::Trazado;
use comercio::viaje::{longitud_ruta, peajes_de_paradas};
use comercio::{total, Carga as Mercancia};
use militar::presencia::Ubicacion;

fn rechazo_de_pueblo(e: ErrorPueblo) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorPueblo::TipoNoPueblo => (PUEBLO_NODO_NO_EXTRAIBLE, "ese nodo no se explota con un pueblo extractor"),
        ErrorPueblo::TecnologiaFaltante => (PUEBLO_TECNOLOGIA_FALTANTE, "la Facción no tiene la tecnología que pide el extractor"),
        ErrorPueblo::NivelInsuficiente => (PUEBLO_NIVEL_INSUFICIENTE, "la plaza madre no tiene el nivel que pide ese pueblo"),
        ErrorPueblo::SinCupo => (PUEBLO_SIN_CUPO, "la plaza madre ya tiene todos los pueblos que su nivel permite"),
        ErrorPueblo::NoExiste => (PUEBLO_DESCONOCIDO, "no existe ese pueblo"),
        ErrorPueblo::NoEstaPendiente => (PUEBLO_NO_ESTA_PENDIENTE, "la obra no está pendiente de materiales"),
        ErrorPueblo::NadaQueEntregar => (PUEBLO_NADA_QUE_ENTREGAR, "la columna no lleva nada que la obra necesite"),
        ErrorPueblo::FertilidadInsuficiente => (PUEBLO_FERTILIDAD_INSUFICIENTE, "la tierra de ese punto no es bastante fértil para una aldea agrícola"),
        ErrorPueblo::NivelMaximo => (PUEBLO_NIVEL_MAXIMO, "el pueblo ya está en su último nivel"),
        ErrorPueblo::MejoraEnCurso => (PUEBLO_MEJORA_EN_CURSO, "el pueblo ya tiene una subida de nivel en marcha"),
        ErrorPueblo::SinMejora => (PUEBLO_SIN_OBRA, "el pueblo no tiene ninguna obra que cancelar"),
        ErrorPueblo::NoEstaActivo => (PUEBLO_NO_ESTA_ACTIVO, "el pueblo aún no está levantado"),
        ErrorPueblo::CultivoBloqueado => (PUEBLO_CULTIVO_BLOQUEADO, "ninguna plaza de la Facción tiene aún el nivel que pide ese cultivo"),
        ErrorPueblo::SinCorrales => (PUEBLO_SIN_CORRALES, "solo la aldea ganadera tiene rebaño"),
        ErrorPueblo::PieDeCriaCompleto => (PUEBLO_PIE_DE_CRIA_COMPLETO, "el rebaño ya está en su pie de cría"),
        ErrorPueblo::SinOro => (OBRA_RECURSOS_INSUFICIENTES, "la plaza no tiene el oro que cuestan las cabezas"),
    }
}

impl Nucleo {
    pub fn nivel_maximo_de_plazas(&self, faccion: u32) -> u32 {
        self.estado.asentamientos.values().filter(|a| a.faccion == faccion).map(|a| a.nivel()).max().unwrap_or(0)
    }

    pub fn pueblos_de(&self, plaza: u64) -> &[Pueblo] {
        self.estado.asentamientos.get(&plaza).map_or(&[], |a| &a.economia.pueblos)
    }

    pub fn pueblo(&self, id: u64) -> Option<(u64, &Pueblo)> {
        self.estado.asentamientos.values().find_map(|a| a.economia.pueblo(id).map(|p| (a.id, p)))
    }

    pub fn posicion_de_pueblo(&self, id: u64) -> Option<Punto> {
        let (_, p) = self.pueblo(id)?;
        self.posicion_del_pueblo(p)
    }

    pub fn posicion_del_pueblo(&self, p: &asentamiento::pueblos::Pueblo) -> Option<Punto> {
        crate::economia::posicion_de_pueblo(&self.geografia.as_ref()?.mapa.nodos, p)
    }

    pub fn candidatos_de_pueblo(&self, plaza: u64) -> Vec<(u32, Tipo)> {
        let (Some(geo), Some(a)) = (self.geografia.as_ref(), self.estado.asentamientos.get(&plaza)) else { return vec![] };
        let catalogo = &self.estado.reglas.economia.datos.catalogo;
        let radio = self.radio_que_cubre(plaza);
        let mut nodos = geo.mapa.piedra_en(a.posicion, radio);
        nodos.extend(geo.mapa.minerales_en(a.posicion, radio));
        nodos.sort_unstable();
        let orilla = &self.estado.reglas.economia.datos.orilla;
        let libre = |n: &u32| {
            let pos = geo.mapa.nodos[*n as usize].pos;
            !self.estado.nodos_reclamados.contains_key(n) && self.en_zona(plaza, pos) && !self.huerfana_a_menos_de(pos, self.estado.reglas.territorio.sitio) && !geo.junto_al_rio(pos, orilla.pueblo, orilla)
        };
        let alcanzable = |t: Tipo| catalogo.tipo(t).tecnologia.as_deref().is_none_or(|tec| self.tiene_tecnologia(a.faccion, tec));
        nodos.into_iter().filter(libre).map(|n| (n, geo.mapa.nodos[n as usize].tipo)).filter(|&(_, t)| alcanzable(t)).collect()
    }

    fn anillo_de_aldea(&self, plaza: u64) -> (u32, usize) {
        let k = self.pueblos_de(plaza).iter().filter(|p| p.es_aldea()).count() as u32 + 1;
        let cupo = &self.estado.reglas.economia.datos.pueblos.cupo_por_nivel;
        let niveles = self.estado.reglas.territorio.techos.len() as u32;
        (k, cupo.iter().find(|&(_, &c)| c >= k).map_or(niveles, |(&n, _)| n).clamp(1, niveles) as usize)
    }

    fn tierra_de_aldea(&self, plaza: u64) -> impl Fn(Punto) -> bool + '_ {
        let (_, nivel) = self.anillo_de_aldea(plaza);
        let techos = &self.estado.reglas.territorio.techos;
        self.tierra.base_gana(plaza, (nivel > 1).then(|| techos[nivel - 2]), techos[nivel - 1])
    }

    fn sitio_de_aldea_sin_ruta(&self, plaza: u64, pos: Punto, cultivo: Cultivo, gana: &dyn Fn(Punto) -> bool) -> Result<i64, (&'static str, String)> {
        let geo = self.geografia.as_ref().ok_or((rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado".into()))?;
        let Some(fertilidad) = geo.fertilidad_en(pos, cultivo).filter(|_| geo.es_tierra_firme(pos)) else { return Err((rechazos::PUEBLO_FUERA_DE_LA_ZONA, "ese punto no es tierra firme".into())) };
        if !self.en_zona(plaza, pos) {
            return Err((rechazos::PUEBLO_FUERA_DE_LA_ZONA, format!("el punto cae fuera de la zona de as-{plaza}")));
        }
        let orilla = &self.estado.reglas.economia.datos.orilla;
        if geo.junto_al_rio(pos, orilla.aldea, orilla) {
            return Err((rechazos::PUEBLO_JUNTO_AL_RIO, "el punto está tan cerca del río que la aldea quedaría dentro del cauce".into()));
        }
        if !gana(pos) {
            let (k, nivel) = self.anillo_de_aldea(plaza);
            return Err((rechazos::PUEBLO_FUERA_DE_SU_ANILLO, format!("La {k}.ª aldea va en la tierra que la ciudad gana en el nivel {nivel}")));
        }
        let (a_plaza, a_pueblo) = { let r = &self.estado.reglas.economia.datos.pueblos.aldea; (r.separacion_a_plaza, r.separacion_a_pueblo) };
        let nodos = &geo.mapa.nodos;
        let cerca = self.estado.asentamientos.values().any(|a| {
            a.posicion.dist(pos) < a_plaza || a.economia.pueblos.iter().filter_map(|x| crate::economia::posicion_de_pueblo(nodos, x)).any(|q| q.dist(pos) < a_pueblo)
        });
        if cerca || self.huerfana_a_menos_de(pos, self.estado.reglas.territorio.sitio) {
            return Err((rechazos::PUEBLO_DEMASIADO_CERCA, "el punto está demasiado cerca de otro pueblo, de una plaza o de unas ruinas".into()));
        }
        Ok(fertilidad)
    }

    pub fn sitio_de_aldea(&mut self, plaza: u64, cultivo: Cultivo) -> Option<Punto> {
        let a = self.estado.asentamientos.get(&plaza)?;
        let (centro, radio, faccion) = (a.posicion, self.radio_que_cubre(plaza), Some(a.faccion));
        let (separacion, minima) = { let r = &self.estado.reglas.economia.datos.pueblos.aldea; (r.separacion_a_plaza, r.fertilidad_minima) };
        let mut sitios: Vec<(i64, Punto)> = {
            let gana = self.tierra_de_aldea(plaza);
            (0..)
                .map(|k| separacion + 500 + k * 500)
                .take_while(|&d| d <= radio)
                .flat_map(|d| (0..24).map(move |g| (d, g)))
                .filter_map(|(d, g)| {
                    let (co, se) = trazado::cos_sen_1000(g * 15);
                    let p = Punto::new(centro.x + d * i64::from(co) / 1000, centro.y + d * i64::from(se) / 1000);
                    self.sitio_de_aldea_sin_ruta(plaza, p, cultivo, &gana).ok().filter(|&f| f >= minima).map(|f| (f, p))
                })
                .collect()
        };
        sitios.sort_by_key(|&(f, _)| std::cmp::Reverse(f));
        sitios.into_iter().map(|(_, p)| p).find(|&p| self.camino_sin_red(faccion, p, centro).is_some())
    }

    pub fn planta_de_pueblo(&self, id: u64) -> Option<crate::urbanismo::VistaCiudad> {
        let (_, p) = self.pueblo(id)?;
        let r = &self.estado.reglas.economia;
        let a = &r.datos.pueblos.aldea;
        let aldea = p.cultivo().map(|c| (a.granjas(c, p.nivel), a.corrales(c, p.nivel)));
        let ancla = if aldea.is_some_and(|(g, _)| g == 0) { Tipo::Corral } else { p.tipo };
        Some(crate::urbanismo::planta_de_pueblo(r, self.semilla, id, ancla, aldea))
    }

    pub(super) fn ejecutar_pueblos(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let de_pueblo = |e: ErrorPueblo| {
            let (c, m) = rechazo_de_pueblo(e);
            rechazo(c, m.into())
        };
        let datos = self.estado.reglas.economia.datos.clone();
        match &p.comando {
            Comando::MarcarPueblo { asentamiento, nodo } => {
                self.plaza_o_rechazo(*asentamiento)?;
                self.autorizar_en_plaza(p, *asentamiento, None)?;
                let geo = self.geografia.as_ref().ok_or_else(|| rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado".into()))?;
                let n = geo.mapa.nodos.get(*nodo as usize).ok_or_else(|| rechazo(rechazos::PUEBLO_NODO_DESCONOCIDO, format!("nodo-{nodo}")))?;
                let (tipo, pos) = (n.tipo, n.pos);
                if !tipo.es_de_pueblo() {
                    return Err(de_pueblo(ErrorPueblo::TipoNoPueblo));
                }
                if self.estado.nodos_reclamados.contains_key(nodo) {
                    return Err(rechazo(rechazos::PUEBLO_NODO_OCUPADO, format!("el nodo {nodo} ya está explotado")));
                }
                if !self.en_zona(*asentamiento, pos) {
                    return Err(rechazo(rechazos::PUEBLO_FUERA_DE_LA_ZONA, format!("el nodo {nodo} cae fuera de la zona de as-{asentamiento}")));
                }
                let orilla = self.estado.reglas.economia.datos.orilla;
                if geo.junto_al_rio(pos, orilla.pueblo, &orilla) {
                    return Err(rechazo(rechazos::PUEBLO_JUNTO_AL_RIO, format!("el nodo {nodo} está tan cerca del río que el pueblo quedaría dentro del cauce")));
                }
                let madre = self.estado.asentamientos[asentamiento].posicion;
                if self.camino_sin_red(Some(self.estado.asentamientos[asentamiento].faccion), pos, madre).is_none() {
                    return Err(rechazo(rechazos::PUEBLO_SIN_RUTA, format!("el nodo {nodo} no tiene ruta por tierra hasta as-{asentamiento}")));
                }
                if self.huerfana_a_menos_de(pos, self.estado.reglas.territorio.sitio) {
                    return Err(rechazo(rechazos::PUEBLO_DEMASIADO_CERCA, format!("el nodo {nodo} está bajo las ruinas de una avanzada")));
                }
                let carro = acarreo::coste_reposicion(&self.estado.reglas.economia.comercio.flota);
                let id = self.estado.siguiente_id;
                let mut ev = vec![];
                let faccion = self.estado.asentamientos[asentamiento].faccion;
                let (rt, adoptadas) = (self.estado.reglas.economia.tecnologia.clone(), self.estado.tecnologia.de(&self.estado.reglas.economia.tecnologia, faccion).adoptadas);
                let eco = &mut self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia;
                eco.iniciar_pueblo(&datos, &|t: &str| crate::estado::adopta(&rt, adoptadas, t), id, tipo, *nodo, &carro, &mut ev).map_err(de_pueblo)?;
                self.estado.siguiente_id += 1;
                self.poner_nombre_a_pueblo(*asentamiento, id);
                self.estado.nodos_reclamados.insert(*nodo, *asentamiento);
                self.anotar_sucesos(*asentamiento, t, &ev);
                Ok(Some(id))
            }
            Comando::MarcarAldea { asentamiento, punto, cultivo } => {
                self.plaza_o_rechazo(*asentamiento)?;
                self.autorizar_en_plaza(p, *asentamiento, None)?;
                let pos = *punto;
                let fertilidad = self.sitio_de_aldea_sin_ruta(*asentamiento, pos, *cultivo, &self.tierra_de_aldea(*asentamiento)).map_err(|(c, m)| rechazo(c, m))?;
                let madre = self.estado.asentamientos[asentamiento].posicion;
                if self.camino_sin_red(Some(self.estado.asentamientos[asentamiento].faccion), pos, madre).is_none() {
                    return Err(rechazo(rechazos::PUEBLO_SIN_RUTA, format!("el punto no tiene ruta por tierra hasta as-{asentamiento}")));
                }
                let carro = acarreo::coste_reposicion(&self.estado.reglas.economia.comercio.flota);
                let id = self.estado.siguiente_id;
                let mut ev = vec![];
                let nivel_en_faccion = self.nivel_maximo_de_plazas(self.estado.asentamientos[asentamiento].faccion);
                let eco = &mut self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia;
                eco.iniciar_aldea(&datos, id, pos, fertilidad, *cultivo, nivel_en_faccion, &carro, &mut ev).map_err(de_pueblo)?;
                self.estado.siguiente_id += 1;
                self.poner_nombre_a_pueblo(*asentamiento, id);
                self.anotar_sucesos(*asentamiento, t, &ev);
                Ok(Some(id))
            }
            Comando::MejorarAldea { pueblo } => {
                let (plaza, _) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.autorizar_en_plaza_o_en_pueblo(p, plaza, *pueblo, &[politica::Cargo::Gobernador, politica::Cargo::MaestroObras])?;
                let mut ev = vec![];
                self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.mejorar_pueblo(&datos, *pueblo, &mut ev).map_err(de_pueblo)?;
                self.anotar_sucesos(plaza, t, &ev);
                Ok(None)
            }
            Comando::ComprarCabezas { asentamiento, pueblo, cantidad } => {
                self.plaza_o_rechazo(*asentamiento)?;
                self.autorizar_en_plaza(p, *asentamiento, None)?;
                let pu = self.estado.asentamientos[asentamiento].economia.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                if pu.ocupado() {
                    return Err(rechazo(rechazos::ORDEN_ESTRUCTURA_OCUPADA, "los rebeldes ocupan la aldea: no se le compran cabezas".into()));
                }
                let cantidad = base::entero(*cantidad);
                if cantidad <= 0 {
                    return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "hay que comprar al menos una cabeza".into()));
                }
                self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia.comprar_cabezas(&datos, *pueblo, cantidad).map_err(de_pueblo)?;
                self.tr.tocar(Clase::Pueblo, *pueblo);
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                Ok(None)
            }
            Comando::EntregarMateriales { ejercito, pueblo } => {
                let e = self.estado.ejercitos.get(ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)))?;
                if !self.manda_columna(p, e, false) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya".into()));
                }
                let (plaza, pu) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.rechazar_si_tomada(p, plaza)?;
                let faccion = self.estado.asentamientos[&plaza].faccion;
                if e.columna.faccion != Some(faccion) {
                    return Err(rechazo(rechazos::PUEBLO_FACCION_AJENA, "la obra es de otra Facción".into()));
                }
                if !self.entrega_un_ciudadano(p, e, faccion) {
                    return Err(rechazo(rechazos::PUEBLO_FACCION_AJENA, "solo entregan los ciudadanos de la Facción de la obra".into()));
                }
                let sitio = self.posicion_de_pueblo(pu.id).expect("un pueblo está sobre un nodo del mapa");
                if !self.a_la_puerta(sitio, self.radio_de_pueblo(pu), e.posicion_en(t)) {
                    return Err(rechazo(rechazos::PUEBLO_FUERA_DE_LA_PUERTA, "la columna no está a la puerta de la obra".into()));
                }
                let disponible: Costo = self.material_de_columna(*ejercito).into_iter().collect();
                let mut ev = vec![];
                let eco = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia;
                let tomado = eco.entregar_a_pueblo(t, &datos, *pueblo, &disponible, &mut ev).map_err(de_pueblo)?;
                self.quitar_de_columna(*ejercito, &tomado);
                let lider = self.estado.ejercitos[ejercito].columna.lider;
                self.avance(t, Dueno::Heroe(lider), "entregas", 1);
                for &(recurso, n) in &tomado {
                    self.entregar_a_encargos(t, lider, crate::memoria::Sitio::Pueblo(*pueblo), recurso, n);
                }
                self.tr.tocar(Clase::Ejercito, *ejercito);
                self.anotar_sucesos(plaza, t, &ev);
                Ok(None)
            }
            Comando::CancelarObraDePueblo { pueblo } => {
                let (plaza, pu) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.autorizar_en_plaza_o_en_el_pueblo_o_a_su_puerta(p, plaza, *pueblo, &[politica::Cargo::Gobernador, politica::Cargo::MaestroObras])?;
                if !pu.activo() {
                    self.destruir_pueblo(t, plaza, *pueblo);
                    return Ok(None);
                }
                let mut ev = vec![];
                self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.cancelar_mejora_pueblo(*pueblo, &mut ev).map_err(de_pueblo)?;
                self.anotar_sucesos(plaza, t, &ev);
                Ok(None)
            }
            Comando::DestruirPueblo { pueblo } => {
                let (plaza, _) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.autorizar_en_plaza(p, plaza, None)?;
                self.destruir_pueblo(t, plaza, *pueblo);
                Ok(None)
            }
            Comando::ReponerCarro { pueblo } => {
                let (plaza, pu) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.autorizar_en_plaza(p, plaza, None)?;
                if !pu.activo() {
                    return Err(rechazo(rechazos::PUEBLO_NO_ESTA_ACTIVO, "el pueblo aún no está levantado".into()));
                }
                if pu.ocupado() {
                    return Err(rechazo(rechazos::ORDEN_ESTRUCTURA_OCUPADA, "los rebeldes ocupan el pueblo: no se le repone el carro".into()));
                }
                if pu.carro.is_some() {
                    return Err(rechazo(rechazos::PUEBLO_YA_TIENE_CARRO, "el pueblo ya tiene carro: solo se repone si no tiene ninguno".into()));
                }
                self.reponer_carro(plaza, *pueblo, t).map_err(|e| {
                    let (c, m) = flota::rechazo_de_caravana(e);
                    rechazo(c, m.into())
                })?;
                Ok(None)
            }
            Comando::MejorarCarro { pueblo } => {
                let (plaza, pu) = self.pueblo(*pueblo).ok_or_else(|| de_pueblo(ErrorPueblo::NoExiste))?;
                self.autorizar_en_plaza(p, plaza, None)?;
                if !pu.activo() {
                    return Err(rechazo(rechazos::PUEBLO_NO_ESTA_ACTIVO, "el pueblo aún no está levantado".into()));
                }
                let Some(carro) = pu.carro else {
                    return Err(rechazo(rechazos::PUEBLO_SIN_CARRO, "el pueblo no tiene carro que mejorar".into()));
                };
                let c = self.estado.comercio.caravana(carro).expect("el pueblo enlaza un carro que existe");
                if c.estado != comercio::caravana::EstadoCaravana::Disponible {
                    return Err(rechazo(rechazos::PUEBLO_CARRO_DE_VIAJE, "el carro está de viaje: se mejora cuando esté parado en su pueblo".into()));
                }
                if c.carros[0].tipo == comercio::caravana::TipoCarro::Reforzado {
                    return Err(rechazo(rechazos::PUEBLO_CARRO_YA_REFORZADO, "el carro ya es reforzado".into()));
                }
                if self.estado.asentamientos[&plaza].economia.edificios.activos(asentamiento::Tipo::Carpinteria) == 0 {
                    return Err(rechazo(rechazos::PUEBLO_SIN_CARPINTERIA, "el carro reforzado necesita una Carpintería activa en la plaza madre".into()));
                }
                let i = self.estado.comercio.posicion_caravana(carro).expect("existe");
                let flota = &self.estado.reglas.economia.comercio.flota;
                let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
                acarreo::mejorar(&mut self.estado.comercio.flota[i], flota, almacen).map_err(|e| {
                    let (c, m) = flota::rechazo_de_caravana(e);
                    rechazo(c, m.into())
                })?;
                self.tr.tocar(Clase::Caravana, carro);
                self.tr.tocar(Clase::Asentamiento, plaza);
                self.salir_acarreo(plaza, *pueblo, t);
                Ok(None)
            }
            _ => unreachable!("solo se llama con órdenes de pueblos"),
        }
    }

    // shortcut: plazas y pueblos comparten los 159 nombres de `politica::nombres` y al agotarse el pueblo nace sin nombre, ampliar la lista si una partida llena lo pide.
    fn poner_nombre_a_pueblo(&mut self, plaza: u64, id: u64) {
        let nombre = self.nombre_de_pueblo_libre(id);
        self.estado.asentamientos.get_mut(&plaza).and_then(|a| a.economia.pueblos.iter_mut().find(|x| x.id == id)).expect("recién marcado").nombre = nombre;
    }

    fn destruir_pueblo(&mut self, t: Instante, plaza: u64, pueblo: u64) {
        let mut ev = vec![];
        if let Some(puerta) = self.posicion_de_pueblo(pueblo) {
            self.vaciar_lugar(t, Ubicacion::Pueblo(pueblo), puerta, plaza, MOTIVO_DESTRUIDO);
        }
        self.liberar_guarnicion_de_pueblo(pueblo, |_| true);
        let destruido = self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.quitar_pueblo(pueblo, &mut ev).expect("existe");
        if let Some(n) = destruido.nodo() {
            self.estado.nodos_reclamados.remove(&n);
        }
        self.olvidar_ruta_de_acarreo(pueblo);
        if let Some(carro) = destruido.carro {
            self.perder_caravana(t, carro, Some(CausaPerdida::SinPueblo));
        }
        self.anotar_sucesos(plaza, t, &ev);
    }

    pub(super) fn material_de_columna(&self, ejercito: u64) -> Mercancia {
        let e = &self.estado.ejercitos[&ejercito];
        let mut todo = e.columna.carga.clone();
        for c in e.caravanas_adjuntas.iter().filter_map(|&c| self.estado.comercio.caravana(c)) {
            for (&r, &n) in &c.contenido {
                *todo.entry(r).or_insert(0) += n;
            }
        }
        todo
    }

    pub(super) fn quitar_de_columna(&mut self, ejercito: u64, tomado: &Costo) {
        let Estado { ejercitos, comercio, .. } = &mut self.estado;
        let e = ejercitos.get_mut(&ejercito).expect("existe");
        for &(r, n) in tomado {
            let mut falta = n;
            let quitar = |contenido: &mut Mercancia, falta: &mut Mil| {
                let de_aqui = (*falta).min(contenido.get(&r).copied().unwrap_or(0));
                if de_aqui > 0 {
                    *falta -= de_aqui;
                    let queda = contenido[&r] - de_aqui;
                    if queda > 0 {
                        contenido.insert(r, queda);
                    } else {
                        contenido.remove(&r);
                    }
                }
            };
            quitar(&mut e.columna.carga, &mut falta);
            for &c in &e.caravanas_adjuntas {
                if falta > 0 {
                    if let Some(i) = comercio.posicion_caravana(c) {
                        let antes = falta;
                        quitar(&mut comercio.flota[i].contenido, &mut falta);
                        if falta < antes {
                            self.tr.tocar(Clase::Caravana, c);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn saquear_rebano(&mut self, madre: u64, pueblo: u64, carros: &mut [combate::botin::CarroDeColumna]) -> Mercancia {
        let libre: Mil = carros.iter().map(|c| (c.capacidad - total(&c.carga)).max(0)).sum();
        let Estado { asentamientos, reglas, .. } = &mut self.estado;
        let Some(a) = asentamientos.get_mut(&madre) else { return Mercancia::new() };
        let cabe = |productos: &Costo| {
            let por_cabeza: Mil = productos.iter().map(|&(_, n)| n).sum();
            if por_cabeza > 0 { libre / por_cabeza } else { 0 }
        };
        let (cabezas, botin) = a.economia.saquear_rebano(&reglas.economia.datos, pueblo, cabe);
        if cabezas == 0 {
            return Mercancia::new();
        }
        self.tr.tocar(Clase::Pueblo, pueblo);
        let botin: Mercancia = botin.into_iter().collect();
        combate::botin::repartir_botin(carros, &botin);
        botin
    }

    fn enlazar_carro(&mut self, plaza: u64, pueblo: u64, carro: u64) {
        if let Some(pu) = self.estado.asentamientos.get_mut(&plaza).and_then(|a| a.economia.pueblos.iter_mut().find(|p| p.id == pueblo)) {
            pu.carro = Some(carro);
            self.tr.tocar(Clase::Pueblo, pueblo);
        }
    }

    pub(super) fn dar_carro_a_pueblo(&mut self, plaza: u64, pueblo: u64, t: Instante) {
        let Some(posicion) = self.posicion_de_pueblo(pueblo) else { return };
        if let Some(a) = self.estado.asentamientos.get(&plaza) {
            let (pos_madre, faccion) = (a.posicion, a.faccion);
            self.ruta_de_acarreo(plaza, pueblo, posicion, pos_madre, faccion, t);
        }
        let id = self.estado.comercio.siguiente_caravana;
        self.estado.comercio.siguiente_caravana += 1;
        self.estado.comercio.flota.push(acarreo::nuevo_carro(id, id32(plaza), posicion, t));
        self.tr.tocar(Clase::Caravana, id);
        self.enlazar_carro(plaza, pueblo, id);
    }

    fn reponer_carro(&mut self, plaza: u64, pueblo: u64, t: Instante) -> Result<(), comercio::caravana::ErrorCaravana> {
        let (id, posicion) = (self.estado.comercio.siguiente_caravana, self.posicion_de_pueblo(pueblo).expect("sobre un nodo"));
        let flota = &self.estado.reglas.economia.comercio.flota;
        let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
        let carro = acarreo::reponer(flota, almacen, id, id32(plaza), posicion, t)?;
        self.estado.comercio.siguiente_caravana += 1;
        self.estado.comercio.flota.push(carro);
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.enlazar_carro(plaza, pueblo, id);
        self.emitir_propio(t, "acarreo.carro_repuesto", vec![plaza], vec![("pueblo", pueblo as i64), ("caravana", id as i64)]);
        self.salir_acarreo(plaza, pueblo, t);
        Ok(())
    }

    pub(super) fn reponer_carros(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let sin_carro: Vec<u64> = a.economia.pueblos.iter().filter(|p| p.activo() && !p.ocupado() && p.carro.is_none()).map(|p| p.id).collect();
        if sin_carro.is_empty() || self.batalla_sobre(Ubicacion::Asentamiento(id32(plaza))).is_some() {
            return;
        }
        for pueblo in sin_carro {
            if self.batalla_sobre(Ubicacion::Pueblo(pueblo)).is_none() {
                self.reponer_carro(plaza, pueblo, t).ok();
            }
        }
    }

    pub(super) fn pueblo_sin_carro(&mut self, plaza: u64, carro: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        for p in a.economia.pueblos.iter_mut().filter(|p| p.carro == Some(carro)) {
            p.carro = None;
            self.tr.tocar(Clase::Pueblo, p.id);
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
    }

    pub(super) fn salir_acarreo(&mut self, plaza: u64, pueblo: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if self.cercos_de(plaza).next().is_some() {
            return;
        }
        let Some(pu) = a.economia.pueblo(pueblo) else { return };
        let Some(carro) = pu.carro.filter(|_| !pu.ocupado()) else { return };
        let flota = self.estado.reglas.economia.comercio.flota.clone();
        let datos = &self.estado.reglas.economia.datos;
        let Some(c) = self.estado.comercio.caravana(carro) else { return };
        if !acarreo::debe_salir(c, &flota, pu.existencias(datos), t) {
            return;
        }
        let carga: Mercancia = pu.carga_del_carro(datos, acarreo::capacidad(c, &flota)).into_iter().collect();
        let (pos_madre, faccion) = (a.posicion, a.faccion);
        let (r_pueblo, r_madre) = (self.radio_de_pueblo(pu), self.radio_de_plaza(a));
        let Some(pos_pueblo) = self.posicion_de_pueblo(pueblo) else { return };
        let Some(tz) = self.ruta_de_acarreo(plaza, pueblo, pos_pueblo, pos_madre, faccion, t) else { return };
        let puntos = tz.puntos.clone();
        let tz = self.trazado_entre_contornos(&tz, (pos_pueblo, r_pueblo), (pos_madre, r_madre));
        let cantidad = total(&carga);
        let local = &mut self.estado.asentamientos.get_mut(&plaza).and_then(|a| a.economia.pueblos.iter_mut().find(|p| p.id == pueblo)).expect("existe").almacen;
        for (&r, &n) in &carga {
            local.quitar(r, n);
        }
        self.tr.tocar(Clase::Pueblo, pueblo);
        let i = self.estado.comercio.posicion_caravana(carro).expect("existe");
        let plan = self.plan_de(&self.estado.comercio.flota[i], &tz.puntos, &tz.costes, t);
        let peajes = peajes_de_paradas(&tz.paradas, longitud_ruta(&tz.puntos));
        acarreo::salir(&mut self.estado.comercio.flota[i], t, id32(plaza), carga, tz.puntos, tz.costes, peajes, plan.clone()).expect("el carro está en casa");
        self.instalar_plan(carro, plan);
        self.registrar_ruta_en_red(plaza, pueblo, &puntos, t, &[carro]);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "acarreo.sale", vec![plaza], vec![("pueblo", pueblo as i64), ("caravana", carro as i64), ("carga", cantidad)]);
    }

    pub(super) fn ruta_de_acarreo(&mut self, plaza: u64, pueblo: u64, pos_pueblo: Punto, pos_madre: Punto, faccion: u32, t: Instante) -> Option<Trazado> {
        if let Some(r) = self.estado.comercio.rutas_acarreo.get(&pueblo) {
            let vale = r.faccion == faccion
                && r.trazado.paradas.iter().all(|&(c, _)| self.estado.asentamientos.contains_key(&u64::from(c)))
                && self.geografia.as_ref().is_none_or(|g| r.trazado.puntos.iter().all(|&p| g.transitable(p)))
                && !self.cruza_un_puente_cerrado(faccion, &r.trazado.puntos);
            if vale {
                return Some(r.trazado.clone());
            }
        }
        let tz = self.trazar_ruta(pueblo, plaza, pos_pueblo, pos_madre, faccion, t)?;
        self.estado.comercio.rutas_acarreo.insert(pueblo, crate::estado_comercio::RutaAcarreo { faccion, trazado: tz.clone() });
        self.registrar_ruta_en_red(plaza, pueblo, &tz.puntos, t, &[]);
        Some(tz)
    }

    pub(super) fn olvidar_ruta_de_acarreo(&mut self, pueblo: u64) {
        if self.estado.comercio.rutas_acarreo.remove(&pueblo).is_some() {
            self.invalidar_red();
        }
    }

    pub(super) fn acarreo_llega(&mut self, t: Instante, carro: u64, madre: u64, contenido: &Mercancia) {
        let Some(plaza) = self.estado.asentamientos.get_mut(&madre) else { return drop(self.perder_caravana(t, carro, Some(CausaPerdida::SinPlaza))) };
        let mut ingresado: Mil = 0;
        for (&r, &n) in contenido {
            let entra = plaza.economia.almacen.agregar(r, n);
            plaza.economia.registrar_acarreo(t, r, n);
            ingresado += entra;
        }
        self.tr.tocar(Clase::Asentamiento, madre);
        self.emitir_propio(t, "acarreo.llega", vec![madre], vec![("caravana", carro as i64), ("carga", ingresado), ("perdido", total(contenido) - ingresado)]);
    }

    pub(super) fn acarreo_en_casa(&mut self, t: Instante, madre: u64, carro: u64) {
        let Some(pueblo) = self.estado.asentamientos.get(&madre).and_then(|a| a.economia.pueblos.iter().find(|p| p.carro == Some(carro))).map(|p| p.id) else { return };
        self.emitir_propio(t, "acarreo.vuelve", vec![madre], vec![("pueblo", pueblo as i64), ("caravana", carro as i64)]);
        self.salir_acarreo(madre, pueblo, t);
    }
}

#[cfg(test)]
pub(super) mod pruebas;

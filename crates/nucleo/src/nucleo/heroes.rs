use super::*;
use crate::estado::PRIO_SALIDA;
use crate::estado_militar::HeroeNucleo;
use crate::nucleo::flota::rechazo_de_caravana;
use asentamiento::datos::{razon, Categoria, UNO};
use asentamiento::poblacion::repartir_entre_basicos;
use asentamiento::Recurso;
use comercio::caravana::{CandidataEscolta, Escuadra as EscuadraCedida, TipoCaravana};
use comercio::evento::Evento as EventoComercio;
use crate::Dato;
use militar::catalogo::{Origen, Tropa};
use militar::escuadra::Contenedor;
use militar::guarnicion;
use militar::heroe::{DatosLoadout, ErrorHeroe, Heroe, Residencia};
use objetos::datos::Atributos;
use militar::liderazgo;
use militar::presencia::{Conexion, Salida, Ubicacion};
use militar::racion;
use militar::reclutamiento::{self, ErrorReclutamiento, Pedido, Plaza};

pub(super) fn rechazo_de_heroe(e: ErrorHeroe) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorHeroe::ClaseDesconocida => (HEROE_CLASE_DESCONOCIDA, "la clase no es una de CLASES_HEROE".into()),
        ErrorHeroe::PuntosNegativos => (HEROE_PUNTOS_NEGATIVOS, "los puntos a repartir no pueden ser negativos".into()),
        ErrorHeroe::NingunPunto => (HEROE_NINGUN_PUNTO, "el reparto suma 0".into()),
        ErrorHeroe::PuntosInsuficientes { pedidos, sin_gastar } => (HEROE_PUNTOS_INSUFICIENTES, format!("se piden {pedidos} puntos y solo hay {sin_gastar} sin gastar")),
        ErrorHeroe::TopeDeAtributo => (HEROE_TOPE_DE_ATRIBUTO, "un atributo pasaría del tope".into()),
        ErrorHeroe::LoadoutSinNombre => (LOADOUT_SIN_NOMBRE, "el loadout necesita un nombre".into()),
        ErrorHeroe::LoadoutDesconocido => (LOADOUT_DESCONOCIDO, "el héroe no tiene ese loadout".into()),
        ErrorHeroe::EscuadraRepetida => (ESCUADRA_REPETIDA, "una escuadra no puede repetirse".into()),
        ErrorHeroe::EscuadraAjena => (ESCUADRA_AJENA, "la escuadra no es del héroe".into()),
        ErrorHeroe::SuperaLiderazgo => (LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe".into()),
        ErrorHeroe::SinResidencia => (GUARNICION_SIN_RESIDENCIA, "solo se guarnece la plaza donde se reside".into()),
        ErrorHeroe::EnBatalla => (ESCUADRA_EN_BATALLA, "la escuadra está reservada para una batalla".into()),
        ErrorHeroe::NoEnCampamento => (GUARNICION_NO_EN_CAMPAMENTO, "la escuadra no está en el campamento".into()),
        ErrorHeroe::YaEnGuarnicion => (GUARNICION_YA_ASIGNADA, "la escuadra ya está en la guarnición".into()),
        ErrorHeroe::SuperaElCupo { ocupado, cupo } => (GUARNICION_SUPERA_EL_CUPO, format!("la guarnición pasaría a {ocupado} de un cupo de {cupo}")),
        ErrorHeroe::NoEnGuarnicion => (GUARNICION_NO_ASIGNADA, "la escuadra no está en la guarnición".into()),
    }
}

fn rechazo_de_reclutamiento(e: ErrorReclutamiento) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorReclutamiento::NoPuedes => (RECLUTAMIENTO_NO_PUEDES, "ni resides en la plaza ni eres ciudadano de su Facción".into()),
        ErrorReclutamiento::SinTecnologia => (RECLUTAMIENTO_SIN_TECNOLOGIA, "la Facción de la plaza no ha adoptado la tecnología de esa tropa".into()),
        ErrorReclutamiento::Reservada => (RECLUTAMIENTO_RESERVADA, "la escuadra está reservada para una batalla".into()),
        ErrorReclutamiento::YaLaTienesFuera(c) => (RECLUTAMIENTO_YA_LA_TIENES_FUERA, format!("ya tienes esa escuadra y no está aquí ({c:?}): solo se repone donde está")),
        ErrorReclutamiento::SoloReponer => (RECLUTAMIENTO_SOLO_REPONER, "la plaza ha cerrado el reclutamiento a los ciudadanos que no residen en ella: solo se repone una escuadra que ya tienes aquí".into()),
        ErrorReclutamiento::SinColumna => (HEROE_SIN_COLUMNA, "sin residir aquí, la escuadra nueva va a la columna con la que entraste, y entraste sin columna".into()),
        ErrorReclutamiento::SuperaLiderazgo => (LIDERAZGO_SUPERADO, "la escuadra nueva va a tu columna y pasa del Liderazgo del héroe".into()),
        ErrorReclutamiento::AlTope => (RECLUTAMIENTO_AL_TOPE, "la escuadra ya está completa".into()),
        ErrorReclutamiento::SinPoblacion { hacen_falta, disponibles, .. } => (RECLUTAMIENTO_SIN_POBLACION, format!("hacen falta {hacen_falta} y solo hay {disponibles} que no se necesiten para producir")),
        ErrorReclutamiento::SinEdificio => (RECLUTAMIENTO_SIN_EDIFICIO, "falta el edificio activo de ese nivel".into()),
        ErrorReclutamiento::SinRecursos => (RECLUTAMIENTO_SIN_RECURSOS, "el almacén no cubre el coste".into()),
    }
}

fn come_de_la_plaza(e: &militar::escuadra::Escuadra, plaza: u64, reside: bool, eco: &asentamiento::asentamiento::Asentamiento) -> bool {
    match e.contenedor {
        Contenedor::Campamento => reside && e.en_guarnicion,
        Contenedor::Plaza(x) => x == plaza,
        Contenedor::Pueblo(p) => eco.pueblo(p).is_some(),
        Contenedor::Avanzada(v) => eco.avanzadas.iter().any(|a| a.id == v),
        Contenedor::Ejercito(_) | Contenedor::Escolta(_) | Contenedor::Cerco(_) | Contenedor::Fuera => false,
    }
}

fn comida_de_basicos(r: &asentamiento::datos::ReglasPoblacion, pausados: &[Recurso], almacen: &asentamiento::Almacen, necesidad: Mil) -> Vec<(Recurso, Mil)> {
    let basicos = r.bienes.iter().filter(|b| b.categoria == Categoria::Basico && !pausados.contains(&b.recurso) && almacen.disponible(b.recurso) > 0);
    repartir_entre_basicos(basicos, almacen, necesidad).into_iter().filter(|&(_, n)| n > 0).map(|(b, n)| (b.recurso, n)).collect()
}

pub(crate) enum Gasto {
    Poblacion(u64, Origen),
    Reclutas(u32, Mil),
}

impl Nucleo {
    pub fn heroe(&self, id: u64) -> Option<&HeroeNucleo> {
        self.estado.militar.heroes.get(&id)
    }

    pub fn heroes(&self) -> impl Iterator<Item = &HeroeNucleo> {
        self.estado.militar.heroes.values()
    }

    pub fn heroe_de_cuenta(&self, cuenta: &str) -> Option<&HeroeNucleo> {
        self.estado.militar.heroe_de_cuenta(cuenta)
    }

    pub fn heroe_herido(&self, id: u64) -> bool {
        self.heroe(id).is_some_and(|h| h.heroe.esta_herido(self.estado.ahora))
    }

    pub fn escuadra(&self, id: u64) -> Option<(&HeroeNucleo, &militar::escuadra::Escuadra)> {
        self.heroes().find_map(|h| h.heroe.escuadra(id).map(|e| (h, e)))
    }

    pub fn cupo_de_guarnicion(&self, plaza: u64) -> Option<i64> {
        let eco = &self.estado.asentamientos.get(&plaza)?.economia;
        let factor = eco.factor(&self.estado.reglas.economia.datos, "factorCupoGuarnicion");
        Some(guarnicion::cupo(&self.estado.reglas.economia.militar, &eco.edificios, asentamiento::recintos::nivel_del_mejor_completo(&eco.recintos), factor))
    }

    // shortcut: recorre todos los héroes en cada paso de minuto de cada plaza, un índice de guarniciones por plaza cuando pasen de unos miles.
    fn comensales(&self, plaza: u64) -> Vec<(u64, &militar::escuadra::Escuadra)> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return vec![] };
        let casa = Some(Residencia::Asentamiento(plaza as u32));
        self.heroes().flat_map(|h| h.heroe.escuadras.iter().filter(move |e| come_de_la_plaza(e, plaza, h.heroe.residencia == casa && !self.es_personal(h.heroe.id), &a.economia)).map(move |e| (h.heroe.id, e))).collect()
    }

    pub fn soldados_de_guarnicion(&self, plaza: u64) -> i64 {
        self.comensales(plaza).iter().map(|(_, e)| e.cantidad.max(0)).sum()
    }

    pub(super) fn residentes_en_el_paso(&self, plaza: u64) -> (Mil, u32) {
        let soldados = self.soldados_de_guarnicion(plaza);
        let racion = if soldados == 0 { 0 } else { racion::racion_guarnicion(&self.estado.reglas.economia.militar, soldados) };
        (racion, politica::residencia::ciudadanos_para_nobleza(self.estado.militar.residentes.get(&plaza).map_or(0, |ids| ids.iter().filter(|&&h| !self.es_personal(h)).count())))
    }

    pub(super) fn autorizar_heroe(&self, p: &Peticion, id: u64, aunque_este_fuera: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let h = self.heroe(id).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(id), v))?;
        if !p.admin && (h.cuenta != p.actor || (h.del_motor() && !self.motor_manda)) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el héroe no es tuyo", v));
        }
        if h.heroe.presencia.fuera() && !aunque_este_fuera {
            return Err(Respuesta::rechazo(rechazos::HEROE_FUERA_DEL_MUNDO, "fuera del mundo solo se puede conectar", v));
        }
        Ok(())
    }

    pub(super) fn exigir_nombre_de_jugador(&self, nombre: &str, que: &str, largo: &'static str, control: &'static str) -> Result<(), Respuesta> {
        let maximo = self.estado.reglas.economia.datos.largo_maximo_nombre;
        self.exigir_texto_de_jugador(nombre, &format!("el nombre de {que}"), maximo, largo, control)
    }

    pub(super) fn exigir_texto_de_jugador(&self, texto: &str, que: &str, maximo: usize, largo: &'static str, control: &'static str) -> Result<(), Respuesta> {
        let (v, limpio) = (self.estado.version, texto.trim());
        if limpio.chars().count() > maximo {
            return Err(Respuesta::rechazo(largo, format!("{que} tiene como mucho {maximo} caracteres"), v));
        }
        if limpio.chars().any(char::is_control) {
            return Err(Respuesta::rechazo(control, format!("{que} no puede llevar caracteres de control"), v));
        }
        Ok(())
    }

    pub(super) fn heroe_mut(&mut self, id: u64) -> &mut HeroeNucleo {
        self.tr.tocar(Clase::Heroe, id);
        self.estado.militar.heroes.get_mut(&id).expect("el héroe existe")
    }

    pub(super) fn columna_de(&self, heroe: u64) -> Option<u64> {
        match self.heroe(heroe)?.heroe.presencia.ubicacion {
            Ubicacion::Columna(c) => Some(c),
            _ => None,
        }
    }

    pub(super) fn columna_que_lleva(&self, heroe: u64) -> Option<u64> {
        let h = &self.heroe(heroe)?.heroe;
        let de_visita = match h.presencia.ubicacion {
            Ubicacion::Columna(c) => return Some(c),
            Ubicacion::Mercenarios(c) => h.residencia != Some(Residencia::Campamento(c)),
            Ubicacion::Asentamiento(a) => h.residencia != Some(Residencia::Asentamiento(a)),
            Ubicacion::Pueblo(_) | Ubicacion::Avanzada(_) | Ubicacion::Cerco(_) => true,
            Ubicacion::Caravana(_) => true,
            Ubicacion::Desconectado(_) => false,
        };
        self.estado.ejercito_de_heroe(heroe).filter(|c| de_visita && self.estado.ejercitos.contains_key(c))
    }

    pub(super) fn devolver_escolta(&mut self, escolta: &[EscuadraCedida]) {
        for EscuadraCedida { id, heroe, .. } in escolta {
            if let Some(e) = self.estado.militar.heroes.get_mut(heroe).and_then(|h| h.heroe.escuadra_mut(*id)) {
                if matches!(e.contenedor, Contenedor::Escolta(_)) {
                    self.tr.tocar(Clase::Heroe, *heroe);
                    e.contenedor = Contenedor::Campamento;
                }
            }
        }
    }

    pub(super) fn ejecutar_heroes(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let mr = self.estado.reglas.economia.militar.clone();
        let de_heroe = |e: ErrorHeroe| {
            let (c, m) = rechazo_de_heroe(e);
            rechazo(c, m)
        };
        match &p.comando {
            Comando::CrearHeroe { cuenta, campamento, controlador, nombre, clase, aspecto } => {
                if !p.admin && cuenta != &p.actor {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "solo la administración crea héroes ajenos".into()));
                }
                if self.estado.militar.heroe_de_cuenta(cuenta).is_some() {
                    return Err(rechazo(rechazos::HEROE_YA_EXISTE, format!("{cuenta} ya tiene su héroe")));
                }
                if self.puerta_de_campamento(*campamento).is_none() {
                    return Err(rechazo(rechazos::HEROE_CAMPAMENTO_DESCONOCIDO, ids::campamento(*campamento)));
                }
                if let Some(x) = nombre.as_deref().filter(|x| x.trim() != *x || x.is_empty() || x.chars().count() > crate::comando::NOMBRE_HEROE_MAX || x.chars().any(char::is_control)) {
                    return Err(rechazo(rechazos::HEROE_NOMBRE_INVALIDO, format!("«{x}»: el nombre lleva de 1 a {} caracteres, sin espacios a los lados", crate::comando::NOMBRE_HEROE_MAX)));
                }
                if let Some(x) = nombre.as_deref().filter(|x| self.estado.militar.nombre_en_uso(x)) {
                    return Err(rechazo(rechazos::HEROE_NOMBRE_EN_USO, format!("«{x}»: ya hay un héroe con ese nombre")));
                }
                if let Some((pieza, x)) = aspecto.piezas().into_iter().find(|(_, x)| !crate::estado_militar::Aspecto::pieza_valida(x)) {
                    return Err(rechazo(rechazos::HEROE_ASPECTO_INVALIDO, format!("{pieza} «{x}»: el id de una pieza lleva hasta {} letras, cifras, «_» o «-»", crate::estado_militar::Aspecto::PIEZA_MAX)));
                }
                let (id, loadout) = (self.estado.siguiente_id, self.estado.siguiente_id + 1);
                let heroe = Heroe::nuevo(&mr, id, *controlador, *campamento, loadout, clase).map_err(de_heroe)?;
                self.estado.siguiente_id += 2;
                self.estado.militar.insertar(HeroeNucleo::nuevo(heroe, cuenta, None));
                for d in mr.tropas.iter().filter(|d| d.escalon == militar::mercenarios::ESCALON_LEVA) {
                    self.sumar_soldados(t, id, d.tropa, d.unidades);
                }
                if let Some(x) = nombre {
                    self.estado.militar.nombres.insert(id, x.clone());
                    if let Some(d) = &self.nombres {
                        d.poner(id, x);
                    }
                }
                if *aspecto != crate::estado_militar::Aspecto::default() {
                    self.estado.militar.aspectos.insert(id, aspecto.clone());
                }
                *self.estado.militar.eligieron.entry(*campamento).or_insert(0) += 1;
                self.tr.tocar(Clase::Campamento, u64::from(*campamento));
                self.reprogramar_anillo(*campamento, t);
                self.emitir_propio(t, "heroe.creado", vec![], vec![("heroe", id as i64), ("campamento", *campamento as i64)]);
                if *controlador == militar::heroe::Controlador::Humano {
                    self.entra_un_jugador_humano(t, *campamento);
                    let h = &mut self.heroe_mut(id).heroe;
                    objetos::entregar(&mut h.mochila, &mut h.almacen_objetos, &mr.objetos, objetos::Pieza::del_catalogo("vale_contrato_7d"), 1).expect("el vale está en el catálogo");
                }
                Ok(vec![id])
            }
            Comando::ReclutarTropa { asentamiento, heroe, tropa } => self.reclutar_en_plaza(t, p, *asentamiento, *heroe, *tropa),
            Comando::ReponerCedida { heroe, escuadra } => self.reponer_cedida(t, p, *heroe, *escuadra),
            Comando::GuardarLoadout { heroe, loadout, nombre, escuadras, activo } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.exigir_nombre_de_jugador(nombre, "un loadout", rechazos::LOADOUT_NOMBRE_LARGO, rechazos::LOADOUT_NOMBRE_CONTROL)?;
                let datos = DatosLoadout { id: *loadout, nombre: nombre.clone(), escuadras: escuadras.clone(), activo: *activo };
                let Estado { militar, siguiente_id, .. } = &mut self.estado;
                let h = &mut militar.heroes.get_mut(heroe).expect("existe").heroe;
                let mut nuevo = None;
                h.guardar_loadout(&mr, datos, || {
                    nuevo = Some(*siguiente_id);
                    *siguiente_id += 1;
                    *siguiente_id - 1
                })
                .map_err(de_heroe)?;
                Ok(nuevo.into_iter().collect())
            }
            Comando::BorrarLoadout { heroe, loadout } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.heroe_mut(*heroe).heroe.borrar_loadout(*loadout).map_err(de_heroe)?;
                Ok(vec![])
            }
            Comando::RepartirPuntos { heroe, fuerza, destreza, armadura, vitalidad } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let reparto = Atributos { fuerza: *fuerza, destreza: *destreza, armadura: *armadura, vitalidad: *vitalidad };
                self.heroe_mut(*heroe).heroe.repartir_atributos(&mr, reparto).map_err(de_heroe)?;
                self.emitir_propio(t, "heroe.puntos_repartidos", vec![], vec![("heroe", *heroe as i64), ("fuerza", *fuerza), ("destreza", *destreza), ("armadura", *armadura), ("vitalidad", *vitalidad)]);
                self.avance(t, Dueno::Heroe(*heroe), "atributos", 1);
                Ok(vec![])
            }
            Comando::OrdenarEscuadras { heroe, escuadras } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let columna = self.estado.ejercito_de_heroe(*heroe);
                let Estado { militar, ejercitos, .. } = &mut self.estado;
                let h = &mut militar.heroes.get_mut(heroe).expect("existe").heroe;
                let antes: Vec<u64> = h.escuadras.iter().map(|e| e.id).collect();
                let ids_columna = columna.and_then(|c| ejercitos.get_mut(&c)).map(|e| &mut e.columna.escuadras);
                let en_columna_antes = ids_columna.as_ref().map(|v| (*v).clone());
                h.ordenar_escuadras(escuadras, ids_columna).map_err(de_heroe)?;
                let columna_igual = columna.and_then(|c| ejercitos.get(&c)).map(|e| &e.columna.escuadras) == en_columna_antes.as_ref();
                if h.escuadras.iter().map(|e| e.id).eq(antes) && columna_igual {
                    return Err(sin_cambios());
                }
                if let Some(c) = columna {
                    self.tr.tocar(Clase::Ejercito, c);
                }
                Ok(vec![])
            }
            Comando::ElegirFormacion { heroe, escuadra, formacion } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let f = mr.formaciones.por_id(formacion).ok_or_else(|| rechazo(rechazos::FORMACION_DESCONOCIDA, format!("no hay ninguna formación «{formacion}»")))?;
                let (tropa, elegida) = self.heroe(*heroe).and_then(|h| h.heroe.escuadra(*escuadra)).map(|e| (e.tropa, e.formacion)).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {escuadra} no es tuya")))?;
                if !mr.formaciones.de_tropa(tropa).contains(&f) {
                    return Err(rechazo(rechazos::FORMACION_DESCONOCIDA, format!("esa tropa no tiene la formación «{formacion}»")));
                }
                let faccion = self.heroe(*heroe).and_then(|h| h.faccion);
                if !mr.formaciones.permitida(f, |tec| faccion.is_some_and(|x| self.estado.tiene_tecnologia(x, tec))) {
                    return Err(rechazo(rechazos::FORMACION_SIN_TECNOLOGIA, format!("tu Facción no tiene la tecnología de la formación «{formacion}»")));
                }
                if mr.formaciones.vigente(tropa, elegida) == f {
                    return Err(sin_cambios());
                }
                self.heroe_mut(*heroe).heroe.escuadra_mut(*escuadra).expect("existe").formacion = f;
                self.tr.tocar(Clase::Escuadra, *escuadra);
                Ok(vec![])
            }
            Comando::AsignarGuarnicion { heroe, escuadra } => {
                self.autorizar_heroe(p, *heroe, false)?;
                if let Some(plaza) = self.plaza_de_visita(*heroe) {
                    return self.guarnecer_de_visita(t, p, *heroe, plaza, *escuadra).map(|()| vec![]);
                }
                if let Some((plaza, columna)) = self.plaza_propia_a_la_puerta(*heroe).filter(|&(_, c)| self.va_en_la_columna(*heroe, *escuadra, c)) {
                    return self.guarnecer_desde_la_puerta(t, *heroe, plaza, columna, *escuadra).map(|()| vec![]);
                }
                let Some(Residencia::Asentamiento(plaza)) = self.heroe(*heroe).expect("existe").heroe.residencia else { return Err(de_heroe(ErrorHeroe::SinResidencia)) };
                let cupo = self.cupo_de_guarnicion(plaza as u64).ok_or_else(|| de_heroe(ErrorHeroe::SinResidencia))?;
                guarnicion::asignar(&mr, &mut self.heroe_mut(*heroe).heroe, plaza, cupo, *escuadra).map_err(de_heroe)?;
                Ok(vec![])
            }
            Comando::RetirarGuarnicion { heroe, escuadra } => {
                self.autorizar_heroe(p, *heroe, false)?;
                if let Some((_, columna)) = self.plaza_propia_a_la_puerta(*heroe).filter(|&(plaza, _)| self.guarnece_la_plaza(*heroe, *escuadra, plaza)) {
                    return self.recoger_a_la_columna(t, *heroe, columna, *escuadra).map(|()| vec![]);
                }
                if let Some(plaza) = self.heroe(*heroe).expect("existe").heroe.escuadra(*escuadra).and_then(|s| if let Contenedor::Plaza(x) = s.contenedor { Some(x) } else { None }) {
                    return self.recoger_de_visita(t, *heroe, plaza, *escuadra).map(|()| vec![]);
                }
                guarnicion::retirar(&mut self.heroe_mut(*heroe).heroe, *escuadra).map_err(de_heroe)?;
                Ok(vec![])
            }
            Comando::PasarAViveres { heroe, cantidad } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let columna = self.columna_de(*heroe).ok_or_else(|| rechazo(rechazos::HEROE_SIN_COLUMNA, "los víveres son los de la columna: el héroe no va en ninguna".into()))?;
                if *cantidad <= 0 {
                    return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero".into()));
                }
                let e = self.estado.ejercitos.get_mut(&columna).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(columna)))?;
                if e.columna.lider != *heroe {
                    return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder pasa trigo del carro a los víveres".into()));
                }
                let movido = racion::pasar_a_viveres(&mut e.columna.carga, &mut e.columna.viveres, t, *cantidad);
                if movido == 0 {
                    return Err(sin_cambios());
                }
                self.reprogramar_columna(columna, t);
                self.evento("heroe.viveres", t, columna, None, vec![("heroe", *heroe as i64), ("cantidad", movido)]);
                Ok(vec![])
            }
            Comando::AsignarEscolta { caravana, heroe, escuadras } => self.asignar_escolta(t, p, *caravana, *heroe, escuadras),
            Comando::QuitarEscolta { caravana, heroe, escuadras } => self.quitar_escolta(t, p, *caravana, *heroe, escuadras.as_deref()),
            Comando::RecuperarEscolta { caravana, heroe } => self.recuperar_escolta(t, p, *caravana, *heroe),
            Comando::Desconectarse { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let Some(sale_en) = self.heroe_mut(*heroe).heroe.presencia.desconectarse(&mr, t) else { return Err(sin_cambios()) };
                self.abrir_buzon(*heroe);
                let clave = self.estado.generaciones.clave(*heroe);
                self.estado.cola.programar(sale_en, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
                self.emitir_propio(t, "heroe.se_desconecta", vec![], vec![("heroe", *heroe as i64), ("saleEn", sale_en)]);
                Ok(vec![])
            }
            Comando::CerrarSesion { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let combate = self.combate_al_salir(*heroe);
                let pendiente = self.heroe(*heroe).is_some_and(|h| h.heroe.presencia.desconecta_en.is_some());
                let salida = self.heroe_mut(*heroe).heroe.presencia.cerrar_sesion(t, combate);
                let Some(salida) = salida else { return Err(sin_cambios()) };
                if pendiente {
                    self.estado.generaciones.subir(*heroe);
                } else {
                    self.abrir_buzon(*heroe);
                }
                if salida == Salida::Sale {
                    self.sale_del_mundo(*heroe, t);
                } else {
                    let clave = self.estado.generaciones.clave(*heroe);
                    self.estado.cola.programar(t, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
                    self.emitir_propio(t, "heroe.se_desconecta", vec![], vec![("heroe", *heroe as i64), ("saleEn", t)]);
                }
                Ok(vec![])
            }
            Comando::Conectarse { heroe } => {
                self.autorizar_heroe(p, *heroe, true)?;
                match self.heroe_mut(*heroe).heroe.presencia.conectarse() {
                    Conexion::SinCambios => return Err(sin_cambios()),
                    Conexion::CancelaLaSalida => {
                        self.estado.generaciones.subir(*heroe);
                    }
                    Conexion::Vuelve => {
                        let creadas = self.volver_al_mundo(t, *heroe);
                        self.volver_al_campamento(t, p, *heroe);
                        return Ok(creadas);
                    }
                }
                Ok(vec![])
            }
            Comando::FijarTecnologias { faccion, tecnologias } => {
                match self.fijar_tecnologias(t, *faccion, tecnologias) {
                    Err(x) => return Err(rechazo(rechazos::TECNOLOGIA_DESCONOCIDA, format!("«{x}» no es una tecnología"))),
                    Ok(false) => return Err(sin_cambios()),
                    Ok(true) => {}
                }
                self.tocar_todos_los_campamentos();
                self.emitir_propio(t, "faccion.tecnologias", vec![], vec![("faccion", *faccion as i64), ("tecnologias", tecnologias.len() as i64)]);
                Ok(vec![])
            }
            Comando::ColocarHeroe { heroe, ubicacion } => {
                self.autorizar_heroe(p, *heroe, false)?;
                match ubicacion {
                    Ubicacion::Asentamiento(a) => {
                        self.plaza_o_rechazo(*a as u64)?;
                    }
                    Ubicacion::Columna(c) => {
                        if !self.estado.ejercitos.contains_key(c) {
                            return Err(rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*c)));
                        }
                        let hn = self.heroe(*heroe).expect("existe");
                        if hn.columna.is_some_and(|otra| otra != *c) {
                            return Err(rechazo(rechazos::HEROE_YA_EN_COLUMNA, "un héroe va como mucho en una columna".into()));
                        }
                        if hn.heroe.presencia.desconecta_en.is_some() {
                            return Err(rechazo(rechazos::HEROE_DESCONECTANDOSE, "un héroe que va a salir del mundo no sale a campo".into()));
                        }
                        if hn.columna == Some(*c) && hn.heroe.presencia.ubicacion == *ubicacion {
                            return Err(sin_cambios());
                        }
                        let antes = self.velocidad_de_ejercito(*c).unwrap_or(0);
                        let viveres = std::mem::take(&mut self.heroe_mut(*heroe).heroe.viveres);
                        let de_la_columna = self.militar_de(self.estado.ejercitos[c].columna.faccion);
                        let Estado { ejercitos, militar, .. } = &mut self.estado;
                        let e = ejercitos.get_mut(c).expect("existe");
                        let mut heroes = Self::participantes_de(e);
                        heroes.push(*heroe);
                        e.columna.admitir(&de_la_columna, *heroe, viveres, t, &|ids| militar.soldados_de(&heroes, ids));
                        self.ubicar_en_columna(*heroe, *c);
                        self.recomponer_columna(*c, t, antes);
                        return Ok(vec![]);
                    }
                    Ubicacion::Mercenarios(c) => {
                        if self.puerta_de_campamento(*c).is_none() {
                            return Err(rechazo(rechazos::CAMPAMENTO_DESCONOCIDO, ids::campamento(*c)));
                        }
                    }
                    Ubicacion::Desconectado(_) => return Err(rechazo(rechazos::HEROE_UBICACION_INVALIDA, "se sale del mundo desconectándose".into())),
                    Ubicacion::Pueblo(_) | Ubicacion::Avanzada(_) | Ubicacion::Cerco(_) => return Err(rechazo(rechazos::HEROE_UBICACION_INVALIDA, "en un pueblo, una avanzada o un campamento de cerco se entra con `entrarEnPueblo`, `entrarEnAvanzada` o `entrarEnCerco`".into())),
                    Ubicacion::Caravana(_) => return Err(rechazo(rechazos::HEROE_UBICACION_INVALIDA, "en una caravana se entra con `anadirMercenarioACaravana`".into())),
                }
                let h = self.heroe_mut(*heroe);
                if h.heroe.presencia.ubicacion == *ubicacion {
                    return Err(sin_cambios());
                }
                if matches!(h.heroe.presencia.ubicacion, Ubicacion::Columna(_)) {
                    return Err(rechazo(rechazos::HEROE_EN_COLUMNA, "el héroe va en una columna: entra en un lugar con `entrarEn…` o sepárate antes".into()));
                }
                h.heroe.presencia.ubicacion = *ubicacion;
                Ok(vec![])
            }
            Comando::HerirHeroe { heroe } => {
                self.autorizar_heroe(p, *heroe, true)?;
                if !self.heroe_mut(*heroe).heroe.herir(&mr, t) {
                    return Err(sin_cambios());
                }
                let hasta = self.heroe(*heroe).and_then(|h| h.heroe.herido_hasta).unwrap_or(t);
                self.emitir_propio(t, "heroe.herido", vec![], vec![("heroe", *heroe as i64), ("hasta", hasta)]);
                Ok(vec![])
            }
            _ => unreachable!("solo se llama con órdenes de los héroes"),
        }
    }

    fn reclutar_en_plaza(&mut self, t: Instante, p: &Peticion, asentamiento: u64, heroe: u64, tropa: Tropa) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let mr = self.estado.reglas.economia.militar.clone();
        let (faccion, plaza32) = (self.plaza_o_rechazo(asentamiento)?.faccion, asentamiento as u32);
        self.rechazar_si_tomada(p, asentamiento)?;
        self.autorizar_heroe(p, heroe, false)?;
        let h = self.heroe(heroe).expect("existe");
        let reside = h.heroe.residencia == Some(Residencia::Asentamiento(plaza32));
        let a = &self.estado.asentamientos[&asentamiento];
        let (vetado, cerrado) = (a.puerta.vetados.contains(&heroe), a.reclutamiento_cerrado_a_ciudadanos);
        let permiso = reclutamiento::permiso(reside, h.faccion == Some(faccion), vetado, cerrado);
        if permiso == reclutamiento::Permiso::No {
            let (c, m) = rechazo_de_reclutamiento(ErrorReclutamiento::NoPuedes);
            return Err(Respuesta::rechazo(c, m, v));
        }
        if h.heroe.presencia.ubicacion != Ubicacion::Asentamiento(plaza32) {
            return Err(Respuesta::rechazo(rechazos::HEROE_NO_ESTA_EN_LA_PLAZA, format!("el héroe no está dentro de as-{asentamiento}"), v));
        }
        let tecnologia_adoptada = self.tiene_tecnologia(faccion, &mr.tropas.tropa(tropa).tecnologia);
        let columna = if reside { None } else { self.columna_que_lleva(heroe) };
        let radio = self.estado.asentamientos.get(&asentamiento).map_or(0, |a| self.radio_de_plaza(a));
        let resumen = self
            .con_exterior(asentamiento, t, |eco, x| eco.resumen_de_reclutamiento(x.reglas))
            .ok_or_else(|| Respuesta::rechazo(rechazos::SIN_MUNDO, "el núcleo no tiene mundo cargado", v))?;
        let Estado { militar, asentamientos, ejercitos, siguiente_id, .. } = &mut self.estado;
        let plaza = asentamientos.get_mut(&asentamiento).expect("existe");
        let (posicion, eco) = (plaza.posicion, &mut plaza.economia);
        let distancia = |c: u64| ejercitos.get(&c).map(|e| Self::desde_el_borde(posicion, radio, e.posicion_en(t)));
        let sitio = Plaza {
            id: plaza32,
            edificios: &eco.edificios,
            almacen: &mut eco.almacen,
            poblacion: &mut eco.poblacion,
            disponibles: resumen.disponibles,
            factor_costo: resumen.factor_costo,
        };
        let pedido = Pedido { heroe: &mut militar.heroes.get_mut(&heroe).expect("existe").heroe, tropa, permiso, reside, tecnologia_adoptada, distancia_de_columna: &distancia, columna };
        let hecho = reclutamiento::reclutar(
            &mr,
            sitio,
            pedido,
            || {
                *siguiente_id += 1;
                *siguiente_id - 1
            },
            t,
        )
        .map_err(|e| {
            let (c, m) = rechazo_de_reclutamiento(e);
            Respuesta::rechazo(c, m, v)
        })?;
        self.tr.tocar(Clase::Asentamiento, asentamiento);
        if let Some(cid) = hecho.columna {
            let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
            self.estado.ejercitos.get_mut(&cid).expect("es la columna que lleva").columna.escuadras.push(hecho.escuadra);
            self.sincronizar_hambre(cid, t);
            self.recomponer_columna(cid, t, antes);
            self.tr.tocar(Clase::Ejercito, cid);
            self.tr.tocar(Clase::Heroe, heroe);
            self.tr.tocar(Clase::Escuadra, hecho.escuadra);
        }
        self.contar(t, tecnologia::contador::reclutamiento(tropa.nombre(), mr.tropas.tropa(tropa).edificio, hecho.cantidad.max(0) as u64, hecho.nueva));
        self.avance_de_reclutamiento(t, heroe, mr.tropas.tropa(tropa).edificio, hecho.cantidad.max(0) as u64, hecho.nueva);
        self.emitir_propio(
            t,
            "tropas.reclutadas",
            vec![asentamiento],
            vec![("heroe", heroe as i64), ("tropa", crate::codec_militar::tropa_a_u8(tropa) as i64), ("origen", hecho.origen as i64), ("reclutados", hecho.cantidad), ("escuadra", hecho.escuadra as i64), ("nueva", hecho.nueva as i64)],
        );
        Ok(if hecho.nueva { vec![hecho.escuadra] } else { vec![] })
    }

    fn reponer_cedida(&mut self, t: Instante, p: &Peticion, heroe: u64, escuadra: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        if let Some(Residencia::Asentamiento(a)) = self.heroe(heroe).expect("autorizado").heroe.residencia {
            self.rechazar_si_tomada(p, u64::from(a))?;
        }
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &self.heroe(heroe).expect("autorizado").heroe;
        let s = h.escuadra(escuadra).ok_or_else(|| rechazo(ESCUADRA_AJENA, "la escuadra no es tuya"))?.clone();
        if !matches!(s.contenedor, Contenedor::Plaza(_) | Contenedor::Pueblo(_) | Contenedor::Avanzada(_) | Contenedor::Escolta(_)) {
            return Err(rechazo(ESCUADRA_NO_CEDIDA, "la escuadra no está cedida: en tu base se repone reclutando"));
        }
        if s.reserva_batalla.is_some() {
            return Err(rechazo(ESCUADRA_EN_BATALLA, "la escuadra está reservada para una batalla"));
        }
        let (tropa, faltan) = (s.tropa, mr.tropas.tropa(s.tropa).unidades - s.cantidad);
        if faltan <= 0 {
            return Err(rechazo(RECLUTAMIENTO_AL_TOPE, "la escuadra ya está completa"));
        }
        let (costo, gasto) = self.reposicion_en_residencia(heroe, tropa, faltan, t).map_err(|(c, m)| Respuesta::rechazo(c, &m, v))?;
        if costo.iter().any(|&(r, n)| comercio::de(&self.heroe(heroe).expect("autorizado").almacen_personal, r) < n) {
            let (c, m) = if matches!(gasto, Gasto::Poblacion(..)) { (RECLUTAMIENTO_SIN_RECURSOS, "tu almacén personal no cubre el coste") } else { (MERCENARIOS_SIN_ORO, "tu almacén personal no tiene el oro") };
            return Err(rechazo(c, m));
        }
        let personal = &mut self.heroe_mut(heroe).almacen_personal;
        costo.iter().for_each(|&(r, n)| super::a_mano::quitar(personal, r, n));
        match gasto {
            Gasto::Poblacion(a, origen) => {
                let eco = &mut self.estado.asentamientos.get_mut(&a).expect("existe").economia;
                match origen {
                    Origen::Pesants => eco.poblacion.pesants -= faltan,
                    Origen::Artesanos => eco.poblacion.artesanos -= faltan,
                    Origen::Nobleza => eco.poblacion.nobleza -= faltan,
                }
                self.tr.tocar(Clase::Asentamiento, a);
            }
            Gasto::Reclutas(c, quedan) => {
                self.estado.militar.reclutas.insert(c, militar::mercenarios::Reclutas { poblacion: quedan, en: t });
                self.tr.tocar(Clase::Campamento, u64::from(c));
            }
        }
        self.heroe_mut(heroe).heroe.escuadra_mut(escuadra).expect("la acabamos de leer").cantidad += faltan;
        self.tr.tocar(Clase::Escuadra, escuadra);
        self.contar(t, tecnologia::contador::reclutamiento(tropa.nombre(), mr.tropas.tropa(tropa).edificio, faltan as u64, false));
        self.avance_de_reclutamiento(t, heroe, mr.tropas.tropa(tropa).edificio, faltan as u64, false);
        let coste = Dato::Lista(costo.iter().map(|&(r, n)| Dato::Lista(vec![Dato::Texto(r.nombre().into()), Dato::Numero(n)])).collect());
        let datos = vec![("heroe", heroe as i64), ("escuadra", escuadra as i64), ("soldados", faltan)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe], valores: vec![("coste", coste)], ..EventoNucleo::nuevo("escuadra.repuesta_a_distancia", t, datos) });
        Ok(vec![])
    }

    pub(crate) fn reposicion_en_residencia(&self, heroe: u64, tropa: Tropa, faltan: i64, t: Instante) -> Result<(asentamiento::Costo, Gasto), (&'static str, String)> {
        use rechazos::*;
        let mr = &self.estado.reglas.economia.militar;
        match self.heroe(heroe).and_then(|h| h.heroe.residencia).ok_or((HEROE_SIN_RESIDENCIA, "sin residencia no hay almacén personal".to_owned()))? {
            Residencia::Asentamiento(a) => {
                let a = u64::from(a);
                let plaza = self.estado.asentamientos.get(&a).ok_or((ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(a)))?;
                let adoptada = self.tiene_tecnologia(plaza.faccion, &mr.tropas.tropa(tropa).tecnologia);
                let resumen = plaza.economia.resumen_de_reclutamiento(&self.estado.reglas.economia.datos);
                let hecha = reclutamiento::reponer_a_distancia(mr, tropa, faltan, adoptada, &plaza.economia.edificios, resumen.disponibles, resumen.factor_costo).map_err(rechazo_de_reclutamiento)?;
                Ok((hecha.costo, Gasto::Poblacion(a, hecha.origen)))
            }
            Residencia::Campamento(c) => {
                if !self.tropas_del_campamento(c).is_some_and(|o| o.contains(&tropa)) {
                    return Err((MERCENARIOS_TROPA_NO_DISPONIBLE, "el campamento no ofrece esa tropa".into()));
                }
                let hay = self.reclutas_de(c).actual(mr, self.tope_de_reclutas(c), t);
                if hay < faltan * 1_000 {
                    return Err((MERCENARIOS_SIN_RECLUTAS, format!("hacen falta {faltan} reclutas y el campamento tiene {}", hay / 1_000)));
                }
                let (factor, sin_asentamientos) = self.condiciones_de_recluta(heroe, t);
                let oro = militar::mercenarios::precio(mr, mr.tropas.tropa(tropa), faltan, factor, sin_asentamientos);
                Ok((if oro > 0 { vec![(Recurso::Oro, oro)] } else { vec![] }, Gasto::Reclutas(c, hay - faltan * 1_000)))
            }
        }
    }

    pub(crate) fn precio_de_reponer_cedida(&self, e: &militar::escuadra::Escuadra) -> Option<asentamiento::Costo> {
        let faltan = self.estado.reglas.economia.militar.tropas.tropa(e.tropa).unidades - e.cantidad;
        let cedida = matches!(e.contenedor, Contenedor::Plaza(_) | Contenedor::Pueblo(_) | Contenedor::Avanzada(_) | Contenedor::Escolta(_));
        if !cedida || e.reserva_batalla.is_some() || faltan <= 0 {
            return None;
        }
        self.reposicion_en_residencia(e.heroe, e.tropa, faltan, self.estado.ahora).ok().map(|(c, _)| c)
    }

    pub(super) fn plaza_de_visita(&self, heroe: u64) -> Option<u64> {
        let h = &self.heroe(heroe)?.heroe;
        match h.presencia.ubicacion {
            Ubicacion::Asentamiento(a) if h.residencia != Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
            _ => None,
        }
    }

    fn columna_de_visita_en_su_faccion(&self, p: &Peticion, heroe: u64, plaza: u64) -> Result<u64, Respuesta> {
        let v = self.estado.version;
        let a = self.plaza_o_rechazo(plaza)?;
        if !p.admin && self.heroe(heroe).expect("existe").faccion != Some(a.faccion) {
            return Err(Respuesta::rechazo(rechazos::GUARNICION_FACCION_AJENA, "solo se usan las tropas que traes en una plaza de tu Facción", v));
        }
        self.columna_que_lleva(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "el héroe no trajo columna", v))
    }

    fn guarnecer_de_visita(&mut self, t: Instante, p: &Peticion, heroe: u64, plaza: u64, escuadra: u64) -> Result<(), Respuesta> {
        let cid = self.columna_de_visita_en_su_faccion(p, heroe, plaza)?;
        self.dejar_de_visita(t, heroe, plaza, cid, escuadra)
    }

    fn dejar_de_visita(&mut self, t: Instante, heroe: u64, plaza: u64, cid: u64, escuadra: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &self.heroe(heroe).expect("existe").heroe;
        let s = h.escuadra(escuadra).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {escuadra} no es tuya")))?;
        if s.reserva_batalla.is_some() {
            return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {escuadra} está reservada para una batalla")));
        }
        if s.contenedor == Contenedor::Plaza(plaza) {
            return Err(rechazo(rechazos::GUARNICION_YA_ASIGNADA, "la escuadra ya está en la guarnición".into()));
        }
        if s.contenedor != Contenedor::Ejercito(cid) {
            return Err(rechazo(rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA, format!("la escuadra {escuadra} no va en la columna con la que entraste")));
        }
        if s.cantidad <= 0 {
            return Err(rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {escuadra} está aniquilada")));
        }
        let cupo = self.cupo_de_guarnicion(plaza).unwrap_or(0);
        let ocupado = liderazgo::comprometido(&mr, h.escuadras.iter().filter(|x| x.contenedor == Contenedor::Plaza(plaza) || x.id == escuadra));
        if ocupado > cupo {
            return Err(rechazo(rechazos::GUARNICION_SUPERA_EL_CUPO, format!("la guarnición pasaría a {ocupado} de un cupo de {cupo}")));
        }
        let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
        self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.retain(|x| *x != escuadra);
        self.poner_escuadras_en(&[heroe], &[escuadra], Contenedor::Plaza(plaza), t);
        self.recomponer_columna(cid, t, antes);
        self.tr.tocar(Clase::Ejercito, cid);
        self.tr.tocar(Clase::Escuadra, escuadra);
        Ok(())
    }

    pub(super) fn plaza_propia_a_la_puerta(&self, heroe: u64) -> Option<(u64, u64)> {
        let h = self.heroe(heroe)?;
        let Ubicacion::Columna(c) = h.heroe.presencia.ubicacion else { return None };
        let f = h.faccion?;
        let aqui = self.estado.ejercitos.get(&c)?.posicion_en(self.estado.ahora);
        let r = self.radio_puerta();
        self.estado.asentamientos.values().filter(|a| a.faccion == f).map(|a| (Self::desde_el_borde(a.posicion, self.radio_de_plaza(a), aqui), a.id)).filter(|&(d, _)| d <= r).min().map(|(_, a)| (a, c))
    }

    fn va_en_la_columna(&self, heroe: u64, escuadra: u64, columna: u64) -> bool {
        self.heroe(heroe).and_then(|h| h.heroe.escuadra(escuadra)).is_some_and(|s| s.contenedor == Contenedor::Ejercito(columna))
    }

    fn guarnece_la_plaza(&self, heroe: u64, escuadra: u64, plaza: u64) -> bool {
        let Some(h) = self.heroe(heroe) else { return false };
        let reside = self.reside_como_miembro(heroe, plaza as u32);
        h.heroe.escuadra(escuadra).is_some_and(|s| s.contenedor == Contenedor::Plaza(plaza) || reside && s.contenedor == Contenedor::Campamento && s.en_guarnicion)
    }

    fn guarnecer_desde_la_puerta(&mut self, t: Instante, heroe: u64, plaza: u64, cid: u64, escuadra: u64) -> Result<(), Respuesta> {
        if !self.reside_como_miembro(heroe, plaza as u32) {
            return self.dejar_de_visita(t, heroe, plaza, cid, escuadra);
        }
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &self.heroe(heroe).expect("existe").heroe;
        let s = h.escuadra(escuadra).expect("va en la columna");
        if s.reserva_batalla.is_some() {
            return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {escuadra} está reservada para una batalla")));
        }
        if s.cantidad <= 0 {
            return Err(rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {escuadra} está aniquilada")));
        }
        let cupo = self.cupo_de_guarnicion(plaza).unwrap_or(0);
        let guarnece = |x: &militar::escuadra::Escuadra| x.contenedor == Contenedor::Plaza(plaza) || x.contenedor == Contenedor::Campamento && x.en_guarnicion || x.id == escuadra;
        let ocupado = liderazgo::comprometido(&mr, h.escuadras.iter().filter(|x| guarnece(x)));
        if ocupado > cupo {
            return Err(rechazo(rechazos::GUARNICION_SUPERA_EL_CUPO, format!("la guarnición pasaría a {ocupado} de un cupo de {cupo}")));
        }
        let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
        self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.retain(|x| *x != escuadra);
        self.poner_escuadras_en(&[heroe], &[escuadra], Contenedor::Campamento, t);
        self.heroe_mut(heroe).heroe.escuadra_mut(escuadra).expect("existe").en_guarnicion = true;
        self.recomponer_columna(cid, t, antes);
        self.tr.tocar(Clase::Ejercito, cid);
        self.tr.tocar(Clase::Escuadra, escuadra);
        Ok(())
    }

    fn recoger_a_la_columna(&mut self, t: Instante, heroe: u64, cid: u64, escuadra: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let h = &self.heroe(heroe).expect("existe").heroe;
        if h.escuadra(escuadra).is_some_and(|s| s.reserva_batalla.is_some()) {
            return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {escuadra} está reservada para una batalla")));
        }
        let mr = &self.estado.reglas.economia.militar;
        let fuera = h.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) || s.id == escuadra);
        if !liderazgo::puede_llevar(mr, h.liderazgo_base, fuera) {
            return Err(rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe".into()));
        }
        let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
        self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.push(escuadra);
        self.poner_escuadras_en(&[heroe], &[escuadra], Contenedor::Ejercito(cid), t);
        self.heroe_mut(heroe).heroe.escuadra_mut(escuadra).expect("existe").en_guarnicion = false;
        self.sincronizar_hambre(cid, t);
        self.recomponer_columna(cid, t, antes);
        self.tr.tocar(Clase::Ejercito, cid);
        self.tr.tocar(Clase::Escuadra, escuadra);
        Ok(())
    }

    fn recoger_de_visita(&mut self, t: Instante, heroe: u64, plaza: u64, escuadra: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let h = &self.heroe(heroe).expect("existe").heroe;
        if h.escuadra(escuadra).is_some_and(|s| s.reserva_batalla.is_some()) {
            return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {escuadra} está reservada para una batalla")));
        }
        if h.presencia.ubicacion != Ubicacion::Asentamiento(plaza as u32) {
            return Err(rechazo(rechazos::GUARNICION_NO_ESTAS_DENTRO, format!("para recogerla hay que estar dentro de {}", ids::asentamiento(plaza))));
        }
        if self.reside_como_miembro(heroe, plaza as u32) {
            self.poner_escuadras_en(&[heroe], &[escuadra], Contenedor::Campamento, t);
            self.tr.tocar(Clase::Escuadra, escuadra);
            return Ok(());
        }
        let cid = self.columna_que_lleva(heroe).ok_or_else(|| rechazo(rechazos::HEROE_SIN_COLUMNA, "el héroe no trajo columna".into()))?;
        let mr = &self.estado.reglas.economia.militar;
        let fuera = h.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) || s.id == escuadra);
        if !liderazgo::puede_llevar(mr, h.liderazgo_base, fuera) {
            return Err(rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe".into()));
        }
        let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
        self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.push(escuadra);
        self.poner_escuadras_en(&[heroe], &[escuadra], Contenedor::Ejercito(cid), t);
        self.sincronizar_hambre(cid, t);
        self.recomponer_columna(cid, t, antes);
        self.tr.tocar(Clase::Ejercito, cid);
        self.tr.tocar(Clase::Escuadra, escuadra);
        Ok(())
    }

    pub(super) fn liberar_guarnicion_de_visita(&mut self, plaza: u64, suelta: impl Fn(&crate::estado_militar::HeroeNucleo) -> bool) -> usize {
        let heroes: Vec<u64> = self.heroes().filter(|h| suelta(h) && h.heroe.escuadras.iter().any(|e| e.contenedor == Contenedor::Plaza(plaza))).map(|h| h.heroe.id).collect();
        let mut liberadas = 0;
        for h in heroes {
            self.tr.tocar(Clase::Heroe, h);
            for e in self.heroe_mut(h).heroe.escuadras.iter_mut().filter(|e| e.contenedor == Contenedor::Plaza(plaza)) {
                e.contenedor = Contenedor::Campamento;
                liberadas += 1;
            }
        }
        liberadas
    }

    pub(super) fn guarnicion_de_visita_tras_cambiar_de_faccion(&mut self, heroe: u64) {
        let Some(h) = self.heroe(heroe) else { return };
        let faccion = h.faccion;
        let plazas: std::collections::BTreeSet<u64> = h.heroe.escuadras.iter().filter_map(|e| if let Contenedor::Plaza(x) = e.contenedor { Some(x) } else { None }).collect();
        for x in plazas {
            if self.estado.asentamientos.get(&x).is_none_or(|a| Some(a.faccion) != faccion) {
                self.liberar_guarnicion_de_visita(x, |h| h.heroe.id == heroe);
            }
        }
    }

    pub(super) fn escolta_tras_cambiar_de_faccion(&mut self, heroe: u64) {
        let Some(h) = self.heroe(heroe) else { return };
        let faccion = h.faccion;
        let ajenas: Vec<(u64, u64)> = h
            .heroe
            .escuadras
            .iter()
            .filter_map(|e| if let Contenedor::Escolta(c) = e.contenedor { Some((e.id, c)) } else { None })
            .filter(|&(_, c)| self.estado.comercio.caravana(c).and_then(|k| self.estado.asentamientos.get(&u64::from(k.origen))).is_none_or(|a| Some(a.faccion) != faccion))
            .collect();
        for (id, c) in ajenas {
            self.heroe_mut(heroe).heroe.escuadra_mut(id).expect("es suya").contenedor = Contenedor::Campamento;
            if let Some(i) = self.estado.comercio.posicion_caravana(c) {
                self.estado.comercio.flota[i].escolta.retain(|x| x.id != id);
                self.tr.tocar(Clase::Caravana, c);
            }
            self.tr.tocar(Clase::Heroe, heroe);
        }
    }

    fn asignar_escolta(&mut self, t: Instante, p: &Peticion, caravana: u64, heroe: u64, escuadras: &[u64]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let de_caravana = |e| {
            let (c, m) = rechazo_de_caravana(e);
            Respuesta::rechazo(c, m, v)
        };
        let ci = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        self.autorizar_heroe(p, heroe, false)?;
        let origen = self.estado.comercio.flota[ci].origen as u64;
        let madre = self.plaza_o_rechazo(origen)?;
        let cupo = if self.estado.comercio.flota[ci].tipo == TipoCaravana::Acarreo {
            comercio::flota::cupo_escolta_de_acarreo(&self.estado.reglas.economia.comercio.flota, super::mercado::nivel_mercado(madre))
        } else {
            self.cupos_de(madre).escolta
        };
        if let Some(pueblo) = self.pueblo_del_carro_donde_esta(heroe, caravana) {
            let (_, cid) = self.dentro_del_pueblo(p, heroe, pueblo)?;
            return self.escoltar_desde_la_columna(t, ci, caravana, heroe, cid, escuadras, cupo, origen, rechazos::PUEBLO_ESCUADRA_FUERA_DE_TU_COLUMNA);
        }
        if let Some(cid) = self.de_visita_en_el_origen(p, heroe, origen) {
            return self.escoltar_desde_la_columna(t, ci, caravana, heroe, cid, escuadras, cupo, origen, rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA);
        }
        let nuevas = self.seleccionar_escolta(heroe, escuadras, origen).map_err(de_caravana)?;
        self.estado.comercio.flota[ci].asignar_escolta(nuevas.clone(), cupo).map_err(de_caravana)?;
        self.ceder_escolta(t, caravana, heroe, &nuevas, origen);
        Ok(vec![])
    }

    fn pueblo_del_carro_donde_esta(&self, heroe: u64, caravana: u64) -> Option<u64> {
        let Ubicacion::Pueblo(x) = self.heroe(heroe)?.heroe.presencia.ubicacion else { return None };
        (self.pueblo(x)?.1.carro == Some(caravana)).then_some(x)
    }

    fn de_visita_en_el_origen(&self, p: &Peticion, heroe: u64, origen: u64) -> Option<u64> {
        let faccion = self.estado.asentamientos.get(&origen)?.faccion;
        (self.plaza_de_visita(heroe) == Some(origen) && (p.admin || self.heroe(heroe)?.faccion == Some(faccion))).then(|| self.columna_que_lleva(heroe)).flatten()
    }

    #[allow(clippy::too_many_arguments)]
    fn escoltar_desde_la_columna(&mut self, t: Instante, ci: usize, caravana: u64, heroe: u64, cid: u64, escuadras: &[u64], cupo: i64, origen: u64, fuera_de_la_columna: &'static str) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let mr = &self.estado.reglas.economia.militar;
        let h = &self.heroe(heroe).expect("existe").heroe;
        let mut nuevas = Vec::new();
        for &id in escuadras {
            let s = h.escuadra(id).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {id} no es tuya")))?;
            if s.contenedor != Contenedor::Ejercito(cid) {
                return Err(rechazo(fuera_de_la_columna, format!("la escuadra {id} no va en tu columna")));
            }
            if s.cantidad <= 0 {
                return Err(rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {id} está aniquilada")));
            }
            if s.reserva_batalla.is_some() {
                return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {id} está reservada para una batalla")));
            }
            nuevas.push(EscuadraCedida { id, heroe, liderazgo: liderazgo::coste(mr, s.tropa) });
        }
        self.estado.comercio.flota[ci].asignar_escolta(nuevas.clone(), cupo).map_err(|e| {
            let (c, m) = rechazo_de_caravana(e);
            Respuesta::rechazo(c, m, v)
        })?;
        let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
        self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.retain(|s| !escuadras.contains(s));
        self.ceder_escolta(t, caravana, heroe, &nuevas, origen);
        self.recomponer_columna(cid, t, antes);
        self.tr.tocar(Clase::Ejercito, cid);
        Ok(vec![])
    }

    pub(super) fn seleccionar_escolta(&self, heroe: u64, escuadras: &[u64], origen: u64) -> Result<Vec<EscuadraCedida>, comercio::caravana::ErrorCaravana> {
        let mr = &self.estado.reglas.economia.militar;
        let h = &self.heroe(heroe).expect("existe").heroe;
        let candidatas: Vec<CandidataEscolta> = escuadras
            .iter()
            .map(|&id| match h.escuadra(id) {
                Some(e) => CandidataEscolta {
                    escuadra: EscuadraCedida { id, heroe, liderazgo: liderazgo::coste(mr, e.tropa) },
                    es_del_heroe: true,
                    en_campamento: e.contenedor == Contenedor::Campamento,
                    en_guarnicion: e.en_guarnicion,
                    aniquilada: e.cantidad <= 0,
                },
                None => CandidataEscolta { escuadra: EscuadraCedida { id, heroe, liderazgo: 0 }, es_del_heroe: false, en_campamento: false, en_guarnicion: false, aniquilada: false },
            })
            .collect();
        let reside = h.residencia == Some(Residencia::Asentamiento(origen as u32));
        comercio::caravana::seleccionar_escolta(reside, &candidatas)
    }

    pub(super) fn ceder_escolta(&mut self, t: Instante, caravana: u64, heroe: u64, nuevas: &[EscuadraCedida], origen: u64) {
        for e in nuevas {
            self.heroe_mut(heroe).heroe.escuadra_mut(e.id).expect("es suya").contenedor = Contenedor::Escolta(caravana);
        }
        self.emitir_comercio(t, EventoComercio::CaravanaEscoltaCedida { caravana }, vec![origen], &[("heroe", heroe as i64), ("escuadras", nuevas.len() as i64)]);
    }

    fn quitar_escolta(&mut self, t: Instante, p: &Peticion, caravana: u64, heroe: u64, escuadras: Option<&[u64]>) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let ci = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        self.autorizar_heroe(p, heroe, false)?;
        let origen = self.estado.comercio.flota[ci].origen as u64;
        let a_la_columna = self.pueblo_del_carro_donde_esta(heroe, caravana).and_then(|_| self.columna_que_lleva(heroe)).or_else(|| self.de_visita_en_el_origen(p, heroe, origen));
        if a_la_columna.is_some() {
            let mr = &self.estado.reglas.economia.militar;
            let h = &self.heroe(heroe).expect("existe").heroe;
            let suyas: Vec<u64> = self.estado.comercio.flota[ci].escolta.iter().filter(|e| e.heroe == heroe).map(|e| e.id).collect();
            let vuelven = escuadras.map_or(suyas, <[u64]>::to_vec);
            let fuera = h.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) || vuelven.contains(&s.id));
            if !liderazgo::puede_llevar(mr, h.liderazgo_base, fuera) {
                return Err(Respuesta::rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe", v));
            }
        }
        let quitadas = self.estado.comercio.flota[ci].quitar_escolta(heroe, escuadras).map_err(|e| {
            let (c, m) = rechazo_de_caravana(e);
            Respuesta::rechazo(c, m, v)
        })?;
        if quitadas.is_empty() {
            return Err(Respuesta::sin_cambios(v));
        }
        if let Some(cid) = a_la_columna {
            let ids: Vec<u64> = quitadas.iter().map(|e| e.id).collect();
            let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
            self.estado.ejercitos.get_mut(&cid).expect("existe").columna.escuadras.extend(&ids);
            self.poner_escuadras_en(&[heroe], &ids, Contenedor::Ejercito(cid), t);
            self.sincronizar_hambre(cid, t);
            self.recomponer_columna(cid, t, antes);
            self.tr.tocar(Clase::Ejercito, cid);
        } else {
            self.devolver_escolta(&quitadas);
        }
        self.emitir_comercio(t, EventoComercio::CaravanaEscoltaRetirada { caravana }, vec![origen], &[("heroe", heroe as i64), ("escuadras", quitadas.len() as i64)]);
        Ok(vec![])
    }

    fn recuperar_escolta(&mut self, t: Instante, p: &Peticion, caravana: u64, heroe: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let ci = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        self.autorizar_heroe(p, heroe, false)?;
        let k = &self.estado.comercio.flota[ci];
        if k.estado == comercio::caravana::EstadoCaravana::EnBatalla
            || self.estado.ejercitos.values().any(|e| e.en_batalla && e.caravanas_adjuntas.contains(&caravana))
            || k.escolta.iter().any(|s| s.heroe == heroe && self.escuadra(s.id).is_some_and(|(_, s)| s.reserva_batalla.is_some()))
        {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_NO_DISPONIBLE, "la caravana está en batalla", v));
        }
        let origen = k.origen as u64;
        let quitadas = self.estado.comercio.flota[ci].sacar_escolta(heroe, None);
        if quitadas.is_empty() {
            return Err(Respuesta::sin_cambios(v));
        }
        self.devolver_escolta(&quitadas);
        self.emitir_comercio(t, EventoComercio::CaravanaEscoltaRetirada { caravana }, vec![origen], &[("heroe", heroe as i64), ("escuadras", quitadas.len() as i64)]);
        Ok(vec![])
    }

    fn combate_al_salir(&self, id: u64) -> bool {
        self.columna_de(id).is_some_and(|c| self.estado.ejercitos.get(&c).is_some_and(|e| e.en_batalla)) || self.heroe_en_batalla(id)
    }

    pub(super) fn salida_del_mundo(&mut self, id: u64, t: Instante) {
        let mr = self.estado.reglas.economia.militar.clone();
        let combate = self.combate_al_salir(id);
        let perseguido = self.columna_de(id).is_some_and(|c| self.espacio.perseguidores.contains_key(&c));
        let Some(h) = self.estado.militar.heroes.get_mut(&id) else { return };
        self.tr.tocar(Clase::Heroe, id);
        match h.heroe.presencia.al_vencer_la_salida(&mr, t, combate, perseguido) {
            None | Some(Salida::EsperaAlFinDeLaBatalla) => {}
            Some(Salida::AplazadaHasta(hasta)) => {
                let clave = self.estado.generaciones.clave(id);
                self.estado.cola.programar(hasta, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
            }
            Some(Salida::Sale) => self.sale_del_mundo(id, t),
        }
    }

    pub fn comida_de_guarnicion(&self, plaza: u64, ya_comido: &[(asentamiento::Recurso, Mil)]) -> Vec<(asentamiento::Recurso, Mil)> {
        let (racion, _) = self.residentes_en_el_paso(plaza);
        let Some(a) = self.estado.asentamientos.get(&plaza).filter(|_| racion > 0) else { return vec![] };
        let datos = &self.estado.reglas.economia.datos;
        let mut queda = a.economia.almacen.clone();
        for &(r, n) in ya_comido {
            queda.consumir(r, n);
        }
        comida_de_basicos(&datos.poblacion, &a.economia.consumo_pausado, &queda, razon(racion, a.economia.saciedad(datos)))
    }

    pub(super) fn alimentar_guarnicion(&mut self, plaza: u64, t: Instante, racion: Mil, saciedad: i64) {
        if racion == 0 {
            return;
        }
        let mr = self.estado.reglas.economia.militar.clone();
        let comensales: Vec<(u64, u64)> = self.comensales(plaza).iter().map(|&(h, e)| (h, e.id)).collect();
        let sueldo = reclutamiento::sueldo_del_minuto(&mr, self.comensales(plaza).iter().map(|(_, e)| (e.tropa, e.cantidad)), t.div_euclid(base::MS_POR_MINUTO));
        let Estado { militar, asentamientos, reglas, .. } = &mut self.estado;
        let Some(a) = asentamientos.get_mut(&plaza) else { return };
        let pagado = a.economia.almacen.consumir(Recurso::Oro, sueldo);
        a.economia.tendencia.almacen[Recurso::Oro.indice()] -= pagado;
        a.economia.tendencia.consumido[Recurso::Oro.indice()] += pagado;
        a.economia.tesoro_vacio |= pagado < sueldo;
        let necesidad = razon(racion, saciedad);
        a.economia.tendencia.necesidad_guarnicion = necesidad;
        let mut consumido = 0;
        for (recurso, toma) in comida_de_basicos(&reglas.economia.datos.poblacion, &a.economia.consumo_pausado, &a.economia.almacen, necesidad) {
            let comido = a.economia.almacen.consumir(recurso, toma);
            a.economia.tendencia.almacen[recurso.indice()] -= comido;
            a.economia.tendencia.consumido[recurso.indice()] += comido;
            a.economia.tendencia.comida_guarnicion[recurso.indice()] += comido;
            consumido += comido;
        }
        let suministro = razon(consumido, necesidad).min(UNO);
        let mut deserciones = Vec::new();
        for (id, escuadra) in comensales {
            self.tr.tocar(Clase::Heroe, id);
            for e in militar.heroes.get_mut(&id).expect("existe").heroe.escuadras.iter_mut().filter(|e| e.id == escuadra && e.cantidad > 0) {
                e.paso_de_hambre(&mr, t, suministro);
                let desertores = e.desertar(&mr, t);
                if desertores > 0 {
                    deserciones.push((e.plaza_origen.map_or(plaza, u64::from), id, e.id, desertores));
                }
            }
        }
        if !deserciones.is_empty() {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        for (origen, heroe, escuadra, desertores) in deserciones {
            self.emitir_propio(t, "tropas.desercion", vec![origen], vec![("heroe", heroe as i64), ("escuadra", escuadra as i64), ("desertores", desertores)]);
        }
    }

    pub(super) fn reubicar_residentes(&mut self, plaza: u64, posicion: Punto, t: Instante) {
        let dentro: Vec<u64> = self.heroes().filter(|h| h.heroe.residencia == Some(Residencia::Asentamiento(plaza as u32)) || h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32)).map(|h| h.heroe.id).collect();
        if dentro.is_empty() {
            return;
        }
        let campamento = self.geografia.as_ref().and_then(|g| g.mapa.campamentos.iter().enumerate().min_by_key(|(_, c)| c.dist2(posicion)).map(|(i, _)| i as u32));
        for id in dentro {
            let h = self.heroe(id).expect("existe");
            let (residia, faccion) = (h.heroe.residencia == Some(Residencia::Asentamiento(plaza as u32)), h.faccion);
            let hermana = faccion.and_then(|f| self.plazas_de(f).min_by_key(|a| (a.posicion.dist2(posicion), a.id)).map(|a| a.id as u32));
            let nueva = hermana.map(Residencia::Asentamiento).or(campamento.map(Residencia::Campamento));
            if residia {
                self.mudar_de_residencia(id, nueva);
            }
            let estaba_dentro = self.heroe(id).expect("existe").heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32);
            if estaba_dentro {
                match self.heroe(id).expect("existe").columna {
                    Some(c) => {
                        self.ubicar_en_columna(id, c);
                        self.tr.tocar(Clase::Ejercito, c);
                    }
                    None => {
                        self.columna_de_salida(t, id, posicion, residia.then_some(faccion).flatten(), &[]);
                    }
                }
                self.si_esta_fuera_sale_del_mundo(id, t);
            }
            let acoge = match (residia, nueva) {
                (true, Some(Residencia::Asentamiento(a))) => vec![u64::from(a)],
                _ => vec![],
            };
            let mut datos = vec![("heroe", id as i64), ("ruina", plaza as i64), ("alMapa", estaba_dentro as i64)];
            if let Some(&a) = acoge.first() {
                datos.push(("destino", a as i64));
            }
            self.emitir_propio(t, "heroe.reubicado", acoge, datos);
        }
    }
}

//! Los héroes y su tropa dentro del núcleo (Heroe_Y_Tropa, Presencia_Y_Convocatoria §7, Reloj_Y_Eventos §7, fase 4B-1): crear al héroe, reclutar
//! en una plaza, loadouts, orden de las escuadras, puntos, guarnición con su ración, escolta de caravanas, conectarse, desconectarse y cerrar sesión, y el
//! andamiaje de administración que sustituye al sistema político hasta que llegue (Facción, tecnologías, colocar y herir). Las
//! reglas puras son el crate `militar`; aquí están el estado, el reloj, la autorización provisional y el traslado a eventos y versiones. Reclutar
//! en un campamento, y la residencia están en [`mercenarios`](super::mercenarios).
//!
//! # La ración de la guarnición sin coste por plaza ociosa
//! El «campamento» de una plaza son las escuadras en `Contenedor::Campamento` de los héroes que residen en ella, más las que dejaron en la guarnición de sus avanzadas
//! (`Contenedor::Avanzada`: comen el trigo de la madre, Doc 5.17). Come de su almacén en el paso de
//! un minuto de la plaza (que ya existe), justo después de la población: no hay evento nuevo por plaza ni por héroe. Una plaza sin residentes no
//! hace nada (una consulta al índice de residentes). La ración entra además en el `Exterior` de la economía, de modo que la reserva de la
//! auto-construcción y el déficit de trigo cuentan con ella. Con trigo para toda la ración la moral sube; con menos, baja en proporción a lo que
//! faltó (`Escuadra::paso_de_hambre`), y a moral 0 cada minuto deserta `ceil(5 %)` de la escuadra (`tropas.desercion`, atribuido a la plaza donde se
//! reclutó). Es la regla del TypeScript (`avanzarRacion`), minuto a minuto.
//!
//! # Lo provisional
//! Quien manda en un héroe es su cuenta (o la administración). La Facción del héroe, sus tecnologías, dónde está y cuándo se hiere los fija la
//! administración hasta que existan el sistema político (ciudadanía, cargos, residencia completa), el de tecnología y el combate. Desconectarse con la
//! columna en el mapa tiene su regla en [`columnas`](super::columnas) (`sale_del_mundo`).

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

/// ¿Es esta escuadra de la guarnición de la plaza `plaza` (con su economía `eco`) y come de su almacén? Solo come la guarnición real (2026-12-02, decisión del autor; hasta
/// entonces comía todo el campamento, de la plaza donde reside el héroe): la de un residente que la puso en la guarnición (`reside`: su héroe reside en ella), la que dejó de
/// visita uno de su Facción y la que guarnece uno de sus pueblos, aldeas o avanzadas. La tropa en la base del héroe sin guarnición no come ni pasa hambre.
fn come_de_la_plaza(e: &militar::escuadra::Escuadra, plaza: u64, reside: bool, eco: &asentamiento::asentamiento::Asentamiento) -> bool {
    match e.contenedor {
        Contenedor::Campamento => reside && e.en_guarnicion,
        Contenedor::Plaza(x) => x == plaza,
        Contenedor::Pueblo(p) => eco.pueblo(p).is_some(),
        Contenedor::Avanzada(v) => eco.avanzadas.iter().any(|a| a.id == v),
        Contenedor::Ejercito(_) | Contenedor::Escolta(_) | Contenedor::Fuera => false,
    }
}

/// Lo que toma la guarnición de los básicos no pausados con algo en `almacen` para cubrir `necesidad`: a partes iguales, con el relleno de los demás (Consumo_Y_Saciedad §5).
fn comida_de_basicos(r: &asentamiento::datos::ReglasPoblacion, pausados: &[Recurso], almacen: &asentamiento::Almacen, necesidad: Mil) -> Vec<(Recurso, Mil)> {
    let basicos = r.bienes.iter().filter(|b| b.categoria == Categoria::Basico && !pausados.contains(&b.recurso) && almacen.disponible(b.recurso) > 0);
    repartir_entre_basicos(basicos, almacen, necesidad).into_iter().filter(|&(_, n)| n > 0).map(|(b, n)| (b.recurso, n)).collect()
}

/// De dónde sale la gente de una reposición a distancia: la población de la plaza de residencia, o los reclutas del campamento (con los que quedan).
pub(crate) enum Gasto {
    Poblacion(u64, Origen),
    Reclutas(u32, Mil),
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// Un héroe por id.
    pub fn heroe(&self, id: u64) -> Option<&HeroeNucleo> {
        self.estado.militar.heroes.get(&id)
    }

    /// Todos los héroes, por id.
    pub fn heroes(&self) -> impl Iterator<Item = &HeroeNucleo> {
        self.estado.militar.heroes.values()
    }

    /// El héroe de una cuenta (uno por cuenta y partida).
    pub fn heroe_de_cuenta(&self, cuenta: &str) -> Option<&HeroeNucleo> {
        self.estado.militar.heroe_de_cuenta(cuenta)
    }

    /// ¿Está herido ahora? Se comprueba al leer: nada se dispara al vencer.
    pub fn heroe_herido(&self, id: u64) -> bool {
        self.heroe(id).is_some_and(|h| h.heroe.esta_herido(self.estado.ahora))
    }

    /// Una escuadra por id, con el héroe que la posee.
    pub fn escuadra(&self, id: u64) -> Option<(&HeroeNucleo, &militar::escuadra::Escuadra)> {
        self.heroes().find_map(|h| h.heroe.escuadra(id).map(|e| (h, e)))
    }

    /// Cupo de guarnición **por héroe residente** de la plaza, en puntos de Liderazgo (Heroe_Y_Tropa §7). `None` si la plaza no existe.
    pub fn cupo_de_guarnicion(&self, plaza: u64) -> Option<i64> {
        let eco = &self.estado.asentamientos.get(&plaza)?.economia;
        let extra = eco.politicas.suma(&self.estado.reglas.economia.datos.politicas, "cupoGuarnicionExtra");
        Some(guarnicion::cupo(&self.estado.reglas.economia.militar, &eco.edificios, asentamiento::recintos::nivel_del_mejor_completo(&eco.recintos), extra))
    }

    /// Las escuadras que comen del almacén de la plaza ([`come_de_la_plaza`]), con el héroe de cada una.
    // shortcut: recorre todos los héroes en cada paso de minuto de cada plaza; un índice de guarniciones por plaza cuando los héroes pasen de unos miles.
    fn comensales(&self, plaza: u64) -> Vec<(u64, &militar::escuadra::Escuadra)> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return vec![] };
        let casa = Some(Residencia::Asentamiento(plaza as u32));
        self.heroes().flat_map(|h| h.heroe.escuadras.iter().filter(move |e| come_de_la_plaza(e, plaza, h.heroe.residencia == casa && !self.es_personal(h.heroe.id), &a.economia)).map(move |e| (h.heroe.id, e))).collect()
    }

    /// Soldados en pie de la guarnición de la plaza: los que comen de su almacén ([`come_de_la_plaza`]).
    pub fn soldados_de_guarnicion(&self, plaza: u64) -> i64 {
        self.comensales(plaza).iter().map(|(_, e)| e.cantidad.max(0)).sum()
    }

    /// Lo que el paso de minuto de la plaza toma de su guarnición y de sus residentes: el trigo por minuto que come su guarnición (ración entera, sin participantes) y sus
    /// ciudadanos para la nobleza (Q8: todos los residentes).
    pub(super) fn residentes_en_el_paso(&self, plaza: u64) -> (Mil, u32) {
        let soldados = self.soldados_de_guarnicion(plaza);
        let racion = if soldados == 0 { 0 } else { racion::racion_guarnicion(&self.estado.reglas.economia.militar, soldados) };
        (racion, politica::residencia::ciudadanos_para_nobleza(self.estado.militar.residentes.get(&plaza).map_or(0, |ids| ids.iter().filter(|&&h| !self.es_personal(h)).count())))
    }

    // ───────────────────────────── Ayudas ─────────────────────────────

    /// La orden de un héroe: el héroe existe, es de quien la da (o de la administración) y está en el mundo.
    pub(super) fn autorizar_heroe(&self, p: &Peticion, id: u64, aunque_este_fuera: bool) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let h = self.heroe(id).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(id), v))?;
        if !p.admin && (h.cuenta != p.actor || (h.del_motor() && !self.motor_manda)) {
            return Err(Respuesta::rechazo(rechazos::NO_AUTORIZADO, "el héroe no es tuyo", v));
        }
        if h.heroe.presencia.fuera && !aunque_este_fuera {
            return Err(Respuesta::rechazo(rechazos::HEROE_FUERA_DEL_MUNDO, "fuera del mundo solo se puede conectar", v));
        }
        Ok(())
    }

    /// El nombre que escribe un jugador para una Facción o un loadout: recortado, como mucho `NOMBRE_ASENTAMIENTO.largoMaximo` caracteres (el tope de las plazas) y sin caracteres de control.
    /// Uno vacío pasa: lo rechaza la regla de cada cosa con su código. `que` es «una Facción» o «un loadout»; `largo` y `control`, los códigos de rechazo de cada una.
    pub(super) fn exigir_nombre_de_jugador(&self, nombre: &str, que: &str, largo: &'static str, control: &'static str) -> Result<(), Respuesta> {
        let (v, limpio, maximo) = (self.estado.version, nombre.trim(), self.estado.reglas.economia.datos.largo_maximo_nombre);
        if limpio.chars().count() > maximo {
            return Err(Respuesta::rechazo(largo, format!("el nombre de {que} tiene como mucho {maximo} caracteres"), v));
        }
        if limpio.chars().any(char::is_control) {
            return Err(Respuesta::rechazo(control, format!("el nombre de {que} no puede llevar caracteres de control"), v));
        }
        Ok(())
    }

    /// El héroe de una orden ya autorizada.
    pub(super) fn heroe_mut(&mut self, id: u64) -> &mut HeroeNucleo {
        self.tr.tocar(Clase::Heroe, id);
        self.estado.militar.heroes.get_mut(&id).expect("el héroe existe")
    }

    /// La columna en la que va el héroe, si va en una.
    pub(super) fn columna_de(&self, heroe: u64) -> Option<u64> {
        match self.heroe(heroe)?.heroe.presencia.ubicacion {
            Ubicacion::Columna(c) => Some(c),
            _ => None,
        }
    }

    /// La columna que el héroe lleva consigo: aquella en la que va o, si está de visita dentro de una plaza o un campamento donde no reside, la que trajo, que
    /// lo espera dentro con su carro y sus víveres. En su residencia es la de [`Nucleo::columna_de`]: allí el carro y los víveres pasan al héroe.
    pub(super) fn columna_que_lleva(&self, heroe: u64) -> Option<u64> {
        let h = &self.heroe(heroe)?.heroe;
        let de_visita = match h.presencia.ubicacion {
            Ubicacion::Columna(c) => return Some(c),
            Ubicacion::Mercenarios(c) => h.residencia != Some(Residencia::Campamento(c)),
            Ubicacion::Asentamiento(a) => h.residencia != Some(Residencia::Asentamiento(a)),
            // En un pueblo o una avanzada no reside nadie: siempre se está de visita.
            Ubicacion::Pueblo(_) | Ubicacion::Avanzada(_) => true,
            // Dentro de una caravana la columna lo espera fuera del mapa, como en una visita.
            Ubicacion::Caravana(_) => true,
            Ubicacion::Desconectado(_) => false,
        };
        self.estado.ejercito_de_heroe(heroe).filter(|c| de_visita && self.estado.ejercitos.contains_key(c))
    }

    /// Devuelve al campamento las escuadras que dejan de ser escolta de una caravana.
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

    // ───────────────────────────── Órdenes ─────────────────────────────

    /// Las órdenes de los héroes, su tropa y la escolta. `Ok(ids)` = cambió algo y creó esos ids; rechazos y «sin cambios» salen como `Err` sin haber
    /// tocado el estado.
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
                // El controlador no lo elige el cliente: lo pone la sesión según la cuenta (una de bot abre `CLIENTE_BOT` y su héroe nace bot; Proyecciones §4, 2026-11-01).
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
                // El aspecto (2026-11-13): sin catálogo de piezas de Conquest todavía, cada id se mira solo por su forma.
                if let Some((pieza, x)) = aspecto.piezas().into_iter().find(|(_, x)| !crate::estado_militar::Aspecto::pieza_valida(x)) {
                    return Err(rechazo(rechazos::HEROE_ASPECTO_INVALIDO, format!("{pieza} «{x}»: el id de una pieza lleva hasta {} letras, cifras, «_» o «-»", crate::estado_militar::Aspecto::PIEZA_MAX)));
                }
                let (id, loadout) = (self.estado.siguiente_id, self.estado.siguiente_id + 1);
                let heroe = Heroe::nuevo(&mr, id, *controlador, *campamento, loadout, clase).map_err(de_heroe)?;
                self.estado.siguiente_id += 2;
                self.estado.militar.insertar(HeroeNucleo::nuevo(heroe, cuenta, None));
                // Nace con las levas de escalón 1 completas y suyas, sin deuda ni coste (Equilibrio_Arranque_Progresion §10): con su Liderazgo salen las que caben.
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
                // Un residente nuevo, sin Facción: pide bandidos en el anillo de su campamento.
                self.reprogramar_anillo(*campamento, t);
                self.emitir_propio(t, "heroe.creado", vec![], vec![("heroe", id as i64), ("campamento", *campamento as i64)]);
                // Un jugador humano que entra al mundo trae mercenarios a su campamento; un bot, no (el controlador lo fija la sesión según la cuenta).
                if *controlador == militar::heroe::Controlador::Humano {
                    self.entra_un_jugador_humano(t, *campamento);
                    // Su primer contrato de mercenario de 7 días sale gratis: un vale en la mochila (Objetos_Del_Heroe §3.5).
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
                // Si va en una columna, sus escuadras ocupan en ella los mismos huecos, en el orden nuevo: es el orden en que entran en combate.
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
                // Heroe_Y_Tropa §10.4: qué familias permite la tecnología de su Facción (sin Facción, las que no piden tecnología). La escuadra reservada
                // para una batalla también: el ticket ya congeló la suya.
                self.autorizar_heroe(p, *heroe, false)?;
                let f = mr.formaciones.por_id(formacion).ok_or_else(|| rechazo(rechazos::FORMACION_DESCONOCIDA, format!("no hay ninguna formación «{formacion}»")))?;
                let faccion = self.heroe(*heroe).and_then(|h| h.faccion);
                if !mr.formaciones.permitida(f, |tec| faccion.is_some_and(|x| self.estado.tiene_tecnologia(x, tec))) {
                    return Err(rechazo(rechazos::FORMACION_SIN_TECNOLOGIA, format!("tu Facción no tiene la tecnología de la formación «{formacion}»")));
                }
                let e = self.heroe_mut(*heroe).heroe.escuadra_mut(*escuadra).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {escuadra} no es tuya")))?;
                if e.formacion == f {
                    return Err(sin_cambios());
                }
                e.formacion = f;
                self.tr.tocar(Clase::Escuadra, *escuadra);
                Ok(vec![])
            }
            Comando::AsignarGuarnicion { heroe, escuadra } => {
                self.autorizar_heroe(p, *heroe, false)?;
                // De visita en una plaza (2026-11-04): deja la escuadra de la columna con la que entró, si la plaza es de su Facción.
                if let Some(plaza) = self.plaza_de_visita(*heroe) {
                    return self.guarnecer_de_visita(t, p, *heroe, plaza, *escuadra).map(|()| vec![]);
                }
                // A la puerta (2026-11-10): con la columna a la puerta de una plaza de su Facción, deja la escuadra de la columna en su guarnición.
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
                // A la puerta (2026-11-10): la escuadra que guarnece esa plaza de su Facción vuelve a la columna.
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
            Comando::Desconectarse { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let Some(sale_en) = self.heroe_mut(*heroe).heroe.presencia.desconectarse(&mr, t) else { return Err(sin_cambios()) };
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
                // La salida con retardo que tuviera pedida deja de valer: si vuelve y se desconecta otra vez, su evento viejo no debe sacarlo antes de tiempo.
                if pendiente {
                    self.estado.generaciones.subir(*heroe);
                }
                if salida == Salida::Sale {
                    self.sale_del_mundo(*heroe, t);
                } else {
                    // Combate: sale al acabar la batalla (la reintenta `columna_sale_de_batalla`, o el fin de la batalla si defiende dentro de una plaza).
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
                    Conexion::Vuelve => return Ok(self.volver_al_mundo(t, *heroe)),
                }
                Ok(vec![])
            }
            Comando::FijarTecnologias { faccion, tecnologias } => {
                // Sobre las reglas reales (6B): las dadas aparecen (con su descubridora si nadie la tenía) y quedan adoptadas, sin tarifa.
                match self.fijar_tecnologias(t, *faccion, tecnologias) {
                    Err(x) => return Err(rechazo(rechazos::TECNOLOGIA_DESCONOCIDA, format!("«{x}» no es una tecnología"))),
                    Ok(false) => return Err(sin_cambios()),
                    Ok(true) => {}
                }
                // Lo que un campamento ofrece depende de las tecnologías de las Facciones vivas.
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
                        // Se suma como participante (con sus víveres) a una columna que no tiene por qué admitirlo; si ya la tenía, la retoma.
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
                    Ubicacion::Pueblo(_) | Ubicacion::Avanzada(_) => return Err(rechazo(rechazos::HEROE_UBICACION_INVALIDA, "en un pueblo o una avanzada se entra con `entrarEnPueblo` o `entrarEnAvanzada`".into())),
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

    /// `reclutarTropa` (Heroe_Y_Tropa §11): la cadena de condiciones de `militar::reclutamiento` contra la plaza real. El resumen de la plaza (pool
    /// por clase y «Leva Forzosa») sale de su economía. Desde el 2026-12-02 no pide reserva de trigo: la tropa nueva va a la base del héroe, que no come de la plaza.
    fn reclutar_en_plaza(&mut self, t: Instante, p: &Peticion, asentamiento: u64, heroe: u64, tropa: Tropa) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let mr = self.estado.reglas.economia.militar.clone();
        let (faccion, plaza32) = (self.plaza_o_rechazo(asentamiento)?.faccion, asentamiento as u32);
        self.rechazar_si_tomada(p, asentamiento)?;
        self.autorizar_heroe(p, heroe, false)?;
        let h = self.heroe(heroe).expect("existe");
        let reside = h.heroe.residencia == Some(Residencia::Asentamiento(plaza32));
        // Un vetado de la puerta de la plaza (5E) no recluta ni repone en ella (`puedeReclutarEn`). Un ciudadano que no reside recluta escuadras nuevas, que se van a la columna con la
        // que entró, salvo que la plaza lo haya cerrado a los ciudadanos (2026-11-10).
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
        // Desde el borde de la plaza (2026-11-23).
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
        // La escuadra nueva de un ciudadano que no reside va en su columna: la columna la apunta y recalcula lo que come y su velocidad.
        if let Some(cid) = hecho.columna {
            let antes = self.velocidad_de_ejercito(cid).unwrap_or(0);
            self.estado.ejercitos.get_mut(&cid).expect("es la columna que lleva").columna.escuadras.push(hecho.escuadra);
            self.sincronizar_hambre(cid, t);
            self.recomponer_columna(cid, t, antes);
            self.tr.tocar(Clase::Ejercito, cid);
            self.tr.tocar(Clase::Heroe, heroe);
            self.tr.tocar(Clase::Escuadra, hecho.escuadra);
        }
        // Los logros `reclutados.*` (6B), reponer incluido.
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

    /// `reponerCedida` (playtest del 2026-12-07, §4): repone hasta completa una escuadra propia cedida, desde donde esté el héroe. Pide lo mismo que reclutar esa tropa en su residencia (tecnología, edificio,
    /// población o reclutas) salvo estar dentro y la columna a la puerta; paga de su almacén personal y los soldados aparecen al instante donde está la escuadra.
    fn reponer_cedida(&mut self, t: Instante, p: &Peticion, heroe: u64, escuadra: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        // Los reclutas salen de la población de su residencia: de una plaza tomada no sale nadie.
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

    /// Lo que costaría reponer `faltan` soldados de `tropa` desde la residencia del héroe, y de dónde sale la gente, con todas las condiciones menos el pago (tecnología, edificio, población o reclutas;
    /// playtest del 2026-12-07, §4). Lo usan la orden y el precio que enseña la proyección.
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
                Ok((vec![(Recurso::Oro, militar::mercenarios::precio(mr, mr.tropas.tropa(tropa), faltan, factor, sin_asentamientos))], Gasto::Reclutas(c, hay - faltan * 1_000)))
            }
        }
    }

    /// El precio de reponer a distancia la escuadra `e` de un héroe si hoy pasaría todo menos el pago: cedida, no reservada, con soldados que faltan y con lo que pide su residencia.
    /// Vacío si no se puede. Lo enseña la proyección (`Escuadron.precio_reponer`).
    pub(crate) fn precio_de_reponer_cedida(&self, e: &militar::escuadra::Escuadra) -> asentamiento::Costo {
        let faltan = self.estado.reglas.economia.militar.tropas.tropa(e.tropa).unidades - e.cantidad;
        let cedida = matches!(e.contenedor, Contenedor::Plaza(_) | Contenedor::Pueblo(_) | Contenedor::Avanzada(_) | Contenedor::Escolta(_));
        if !cedida || e.reserva_batalla.is_some() || faltan <= 0 {
            return Vec::new();
        }
        self.reposicion_en_residencia(e.heroe, e.tropa, faltan, self.estado.ahora).map(|(c, _)| c).unwrap_or_default()
    }

    // ───────────────────────────── Guarnición de visita (Heroe_Y_Tropa §7, 2026-11-04) ─────────────────────────────

    /// La plaza donde el héroe está dentro **sin residir** en ella.
    pub(super) fn plaza_de_visita(&self, heroe: u64) -> Option<u64> {
        let h = &self.heroe(heroe)?.heroe;
        match h.presencia.ubicacion {
            Ubicacion::Asentamiento(a) if h.residencia != Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
            _ => None,
        }
    }

    /// De visita en `plaza`: la columna con la que entró, si la plaza es de su Facción (la administración no necesita serlo).
    fn columna_de_visita_en_su_faccion(&self, p: &Peticion, heroe: u64, plaza: u64) -> Result<u64, Respuesta> {
        let v = self.estado.version;
        let a = self.plaza_o_rechazo(plaza)?;
        if !p.admin && self.heroe(heroe).expect("existe").faccion != Some(a.faccion) {
            return Err(Respuesta::rechazo(rechazos::GUARNICION_FACCION_AJENA, "solo se usan las tropas que traes en una plaza de tu Facción", v));
        }
        self.columna_que_lleva(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "el héroe no trajo columna", v))
    }

    /// `asignarGuarnicion` de visita: deja una escuadra de la columna con la que entró en la guarnición de la plaza de su Facción (`Contenedor::Plaza`), dentro del mismo cupo por
    /// héroe que un residente (`cupo_de_guarnicion`) y contando solo lo que ya dejó en esa plaza.
    fn guarnecer_de_visita(&mut self, t: Instante, p: &Peticion, heroe: u64, plaza: u64, escuadra: u64) -> Result<(), Respuesta> {
        let cid = self.columna_de_visita_en_su_faccion(p, heroe, plaza)?;
        self.dejar_de_visita(t, heroe, plaza, cid, escuadra)
    }

    /// Deja la escuadra `escuadra` de la columna `cid` en la guarnición de visita de `plaza` (`Contenedor::Plaza`), dentro del cupo por héroe y contando solo lo que ya dejó en esa plaza.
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

    // ───────────────────────────── Guarnición desde la puerta (2026-11-10) ─────────────────────────────

    /// La plaza de la Facción del héroe a cuya puerta está la columna en la que va (la más cercana, si hay varias), con esa columna. `None` si no va en una columna o no está a ninguna puerta.
    pub(super) fn plaza_propia_a_la_puerta(&self, heroe: u64) -> Option<(u64, u64)> {
        let h = self.heroe(heroe)?;
        let Ubicacion::Columna(c) = h.heroe.presencia.ubicacion else { return None };
        let f = h.faccion?;
        let aqui = self.estado.ejercitos.get(&c)?.posicion_en(self.estado.ahora);
        let r = self.radio_puerta();
        self.estado.asentamientos.values().filter(|a| a.faccion == f).map(|a| (Self::desde_el_borde(a.posicion, self.radio_de_plaza(a), aqui), a.id)).filter(|&(d, _)| d <= r).min().map(|(_, a)| (a, c))
    }

    /// ¿Va la escuadra `escuadra` del héroe en la columna `columna`?
    fn va_en_la_columna(&self, heroe: u64, escuadra: u64, columna: u64) -> bool {
        self.heroe(heroe).and_then(|h| h.heroe.escuadra(escuadra)).is_some_and(|s| s.contenedor == Contenedor::Ejercito(columna))
    }

    /// ¿Guarnece la escuadra `escuadra` del héroe la plaza `plaza`? La dejada de visita (`Contenedor::Plaza`) o, si reside en ella, la de su campamento asignada a la guarnición.
    fn guarnece_la_plaza(&self, heroe: u64, escuadra: u64, plaza: u64) -> bool {
        let Some(h) = self.heroe(heroe) else { return false };
        let reside = self.reside_como_miembro(heroe, plaza as u32);
        h.heroe.escuadra(escuadra).is_some_and(|s| s.contenedor == Contenedor::Plaza(plaza) || reside && s.contenedor == Contenedor::Campamento && s.en_guarnicion)
    }

    /// `asignarGuarnicion` con la columna `cid` a la puerta de `plaza`, de su Facción: la escuadra sale de la columna a la guarnición. Si el héroe reside en la plaza, entra en su campamento
    /// asignada a la guarnición (la misma que la de dentro, con su cupo por héroe, contando también lo que dejó de visita); si no, queda de visita (`Contenedor::Plaza`) como la que deja
    /// quien está dentro sin residir.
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

    /// `retirarGuarnicion` con la columna `cid` a la puerta de `plaza`: la escuadra que la guarnece vuelve a la columna, sin pasar del Liderazgo del héroe.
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

    /// `retirarGuarnicion` de una escuadra dejada de visita: desde dentro de esa plaza, vuelve a la columna con la que entró (sin pasar de su Liderazgo); si ahora reside en ella,
    /// a su campamento.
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

    /// Las escuadras dejadas de visita en `plaza` por los héroes que cumplen `suelta` vuelven, intactas, al campamento de su héroe. Devuelve cuántas.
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

    /// `heroe` acaba de cambiar de Facción: lo que dejó de visita en plazas que ya no son de su Facción vuelve a su campamento.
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

    /// `heroe` acaba de cambiar de Facción: sus escuadras cedidas como escolta a caravanas cuyo origen ya no es de su Facción vuelven a su campamento, sin viaje, como la tropa
    /// prestada al mudarse (2026-12-01: el mercenario que acababa su contrato seguía escoltando las caravanas de la Facción que dejó).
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

    // ───────────────────────────── Escolta de caravanas (Comercio_Caravanas §5.5) ─────────────────────────────

    /// `asignarEscolta`: el héroe reside en el origen de la caravana y cede escuadras suyas del campamento, fuera de la guarnición y con soldados;
    /// la caravana, parada en su origen, las admite dentro de su cupo de Liderazgo (que no gasta el del héroe).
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
        // El carro de acarreo tiene su propio cupo: el del Mercado de la madre si lo tiene y 100 si no (Doc 3.13.8).
        let cupo = if self.estado.comercio.flota[ci].tipo == TipoCaravana::Acarreo {
            comercio::flota::cupo_escolta_de_acarreo(&self.estado.reglas.economia.comercio.flota, super::mercado::nivel_mercado(madre))
        } else {
            self.cupos_de(madre).escolta
        };
        // Dentro del pueblo del carro de acarreo, la escolta sale de la columna con la que entró el héroe (§14.0.1).
        if let Some(pueblo) = self.pueblo_del_carro_donde_esta(heroe, caravana) {
            let (_, cid) = self.dentro_del_pueblo(p, heroe, pueblo)?;
            return self.escoltar_desde_la_columna(t, ci, caravana, heroe, cid, escuadras, cupo, origen, rechazos::PUEBLO_ESCUADRA_FUERA_DE_TU_COLUMNA);
        }
        // De visita en el origen, que es de su Facción (2026-11-04): la escolta sale de la columna con la que entró.
        if let Some(cid) = self.de_visita_en_el_origen(p, heroe, origen) {
            return self.escoltar_desde_la_columna(t, ci, caravana, heroe, cid, escuadras, cupo, origen, rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA);
        }
        let nuevas = self.seleccionar_escolta(heroe, escuadras, origen).map_err(de_caravana)?;
        self.estado.comercio.flota[ci].asignar_escolta(nuevas.clone(), cupo).map_err(de_caravana)?;
        self.ceder_escolta(t, caravana, heroe, &nuevas, origen);
        Ok(vec![])
    }

    /// El pueblo cuyo carro de acarreo es `caravana`, si `heroe` está dentro de él.
    fn pueblo_del_carro_donde_esta(&self, heroe: u64, caravana: u64) -> Option<u64> {
        let Ubicacion::Pueblo(x) = self.heroe(heroe)?.heroe.presencia.ubicacion else { return None };
        (self.pueblo(x)?.1.carro == Some(caravana)).then_some(x)
    }

    /// La columna con la que entró el héroe, si está de visita dentro del origen de la caravana y el origen es de su Facción (o da la orden la administración).
    fn de_visita_en_el_origen(&self, p: &Peticion, heroe: u64, origen: u64) -> Option<u64> {
        let faccion = self.estado.asentamientos.get(&origen)?.faccion;
        (self.plaza_de_visita(heroe) == Some(origen) && (p.admin || self.heroe(heroe)?.faccion == Some(faccion))).then(|| self.columna_que_lleva(heroe)).flatten()
    }

    /// `asignarEscolta` desde la columna con la que entró el héroe: dentro del pueblo del carro de acarreo (§14.0.1, un ciudadano de la Facción de la madre) o de visita en el origen de
    /// la caravana, si es de su Facción (2026-11-04). Con el cupo de siempre.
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

    /// Las escuadras que `heroe` puede ceder de escolta a una caravana de `origen` (`seleccionarEscoltaCaravana`): reside allí y cada una es suya, está en su
    /// campamento, fuera de la guarnición y con soldados. No toca nada.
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

    /// Marca como escolta de la caravana las escuadras que ya admitió y lo avisa.
    pub(super) fn ceder_escolta(&mut self, t: Instante, caravana: u64, heroe: u64, nuevas: &[EscuadraCedida], origen: u64) {
        for e in nuevas {
            self.heroe_mut(heroe).heroe.escuadra_mut(e.id).expect("es suya").contenedor = Contenedor::Escolta(caravana);
        }
        self.emitir_comercio(t, EventoComercio::CaravanaEscoltaCedida { caravana }, vec![origen], &[("heroe", heroe as i64), ("escuadras", nuevas.len() as i64)]);
    }

    /// `quitarEscolta`: solo con la caravana parada en su origen; cada héroe retira únicamente las suyas (todas las suyas si no se dice cuáles).
    fn quitar_escolta(&mut self, t: Instante, p: &Peticion, caravana: u64, heroe: u64, escuadras: Option<&[u64]>) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let ci = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v))?;
        self.autorizar_heroe(p, heroe, false)?;
        // Dentro del pueblo del carro de acarreo vuelven a la columna con la que entró el héroe, sin pasar de su Liderazgo (§14.0.1); si no, a su campamento.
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

    // ───────────────────────────── Eventos ─────────────────────────────

    /// Si el héroe combate y su salida del mundo tiene que esperar al fin de la batalla: su columna está en batalla o, sin columna, combate dentro de una plaza asediada.
    fn combate_al_salir(&self, id: u64) -> bool {
        self.columna_de(id).is_some_and(|c| self.estado.ejercitos.get(&c).is_some_and(|e| e.en_batalla)) || self.heroe_en_batalla(id)
    }

    /// Vence la salida del mundo de un héroe que se desconectó (Reloj_Y_Eventos §7). Si combate (su columna o él mismo) espera al fin de la batalla (la reintenta
    /// `columna_sale_de_batalla`); si la persiguen, se aplaza hasta el tope: quien huye desconectándose no gana nada.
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

    // ───────────────────────────── La ración de la guarnición ─────────────────────────────

    /// Lo que comería la guarnición de la plaza en el próximo minuto (2026-11-19), por recurso, con las reglas de [`Nucleo::alimentar_guarnicion`] y sin tocar nada: su ración
    /// dividida por la saciedad de la plaza, de los básicos no pausados con lo que quede en el almacén después de `ya_comido` (lo de la población, que come antes). Vacía sin soldados.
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

    /// La guarnición de la plaza come en el paso de su minuto, justo después de la población (Reloj_Y_Eventos §2: la población come antes que las
    /// tropas): toma del almacén, de los básicos no pausados a partes iguales (los que faltan los ponen los demás), su ración dividida por la `saciedad` que la
    /// población tuvo en este mismo paso (Consumo_Y_Saciedad §5), y sin acompañamiento; con la ración entera la moral de cada escuadra sube y, sin ella, baja; con la moral a 0
    /// desertan `ceil(5 %)` de los soldados. `racion` es la del `Exterior` del mismo paso (`residentes_en_el_paso`): una plaza sin guarnición no hace nada. Comen sus [`Nucleo::comensales`] (2026-12-02). No programa ningún evento.
    pub(super) fn alimentar_guarnicion(&mut self, plaza: u64, t: Instante, racion: Mil, saciedad: i64) {
        if racion == 0 {
            return;
        }
        let mr = self.estado.reglas.economia.militar.clone();
        let comensales: Vec<(u64, u64)> = self.comensales(plaza).iter().map(|&(h, e)| (h, e.id)).collect();
        let sueldo = reclutamiento::sueldo_del_minuto(&mr, self.comensales(plaza).iter().map(|(_, e)| (e.tropa, e.cantidad)), t.div_euclid(base::MS_POR_MINUTO));
        let Estado { militar, asentamientos, reglas, .. } = &mut self.estado;
        let Some(a) = asentamientos.get_mut(&plaza) else { return };
        // El sueldo de la guarnición (Equilibrio_Arranque_Progresion §7.3) sale del oro del almacén; si no alcanza, paga lo que haya y nadie deserta por ello.
        let pagado = a.economia.almacen.consumir(Recurso::Oro, sueldo);
        a.economia.tendencia.almacen[Recurso::Oro.indice()] -= pagado;
        a.economia.tendencia.consumido[Recurso::Oro.indice()] += pagado;
        let necesidad = razon(racion, saciedad);
        a.economia.tendencia.necesidad_guarnicion = necesidad;
        let mut consumido = 0;
        for (recurso, toma) in comida_de_basicos(&reglas.economia.datos.poblacion, &a.economia.consumo_pausado, &a.economia.almacen, necesidad) {
            let comido = a.economia.almacen.consumir(recurso, toma); // flujo por minuto: la fracción va al resto oculto
            // Lo que come la guarnición es parte del paso de minuto: cuenta en la tendencia «+N/min» de cada recurso que come.
            a.economia.tendencia.almacen[recurso.indice()] -= comido;
            a.economia.tendencia.consumido[recurso.indice()] += comido;
            a.economia.tendencia.comida_guarnicion[recurso.indice()] += comido;
            consumido += comido;
        }
        // La parte de la ración que se pudo dar (ppm): con ella entera la moral sube y con menos baja en proporción a lo que faltó.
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

    // ───────────────────────────── Ruina de la plaza ─────────────────────────────

    /// Una plaza cae en ruinas (Diplomacia_Facciones §4.2): sus residentes pasan a la plaza de su Facción más cercana a la ruina si queda alguna y, si
    /// no, al campamento de mercenarios más cercano; sueltan la guarnición. Quien estaba dentro, residente o de visita, **sale al mapa con todo lo suyo** (Entrar con
    /// todo, 2026-10-22): con la columna con la que entró o, si no trajo ninguna, con una columna nueva con su carro y sus víveres; nadie pierde nada.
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
                // Las ruinas no se habitan: sale al mapa con su columna (la plaza ya no existe, pero la columna guarda dónde estaba su puerta) o con una nueva.
                match self.heroe(id).expect("existe").columna {
                    Some(c) => {
                        self.ubicar_en_columna(id, c);
                        self.tr.tocar(Clase::Ejercito, c);
                    }
                    None => {
                        self.columna_de_salida(t, id, posicion, residia.then_some(faccion).flatten(), &[]);
                    }
                }
            }
            // La plaza que lo acoge lo anuncia a su Facción (paridad, decisión del autor del 2026-10-27): el hecho se atribuye a ella si se muda a una plaza.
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

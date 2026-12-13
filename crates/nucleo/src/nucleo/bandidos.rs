//! Los bandidos en el espacio (Doc 1.9, Generacion_Del_Mundo §13, Combate §7.2, fase 4D). Un campamento de bandidos es una entidad **fija** de la rejilla de
//! encuentros, igual que una plaza: no tiene plan, pero cuenta para el cruce con las caravanas.
//!
//! # Cuándo aparecen
//! Todo es un evento de prioridad 7 (`PRIO_BANDIDOS`: los bandidos ven a las columnas tal como estaban antes de moverse), uno por cosa que espera y ninguno por
//! cosa ociosa:
//! - **Hasta `porPlaza` (10) por plaza, de golpe** (`SucesoCombate::BandidosDeLaPlaza`; 2026-11-02, decisión del autor: antes uno y a las 6 h): al fundarla llegan
//!   todos, y al destruirse uno sin oleada pendiente se programa la siguiente a `respawnMinutos` (2 h), que repone de golpe los que falten entonces. Cada uno en el
//!   bosque no reclamado más cercano a ella, sin campamento encima y con el centro a ≥ `margenZonaPlaza` (5 u) del borde de toda zona, con su tirada de nivel. Sin
//!   bosque que valga no gasta tirada y espera: cuando un bosque queda libre o válido (se va un campamento de bandidos que lo ocupaba o una plaza cae en ruinas y su
//!   zona desaparece), las plazas que esperan los suyos los vuelven a buscar en ese instante, por orden de id (el TypeScript volvía a mirar cada tick).
//! - **En el anillo de cada campamento de mercenarios** (`SucesoCombate::BandidosDelAnillo`): `clamp(residentes sin plaza × 4, 5, 10)` campamentos. Por debajo
//!   del mínimo (5) llegan **de golpe** los que falten hasta él (la partida nace con 5 en cada anillo; 2026-11-03, decisión del autor); por encima, uno cada
//!   `reaparicionMinutos` mientras falten. La cita arranca con el mundo, se renueva al crear uno o al destruirse uno del anillo, se **rehace al cambiar la demanda**
//!   (llega o se va un residente del campamento, o una Facción se queda sin plazas; [`Nucleo::reprogramar_anillo`]) y se detiene cuando no falta ninguno (el
//!   TypeScript miraba la demanda cada tick). Sin sitio válido tras `INTENTOS_ANILLO` intentos (dos tiradas cada uno) reintenta a los `reaparicionMinutos`.
//! - **Los del mundo**: el artefacto trae los campamentos de las vetas de estaño y oro (`bandidos_iniciales`); nacen con la partida, no reaparecen.
//! - **Los de administración** (`ColocarBandidos`): para escenarios y pruebas.
//!
//! # Cómo saquean (Orden_Publico §8, 2026-12-13; sustituye al acoso)
//! A una caravana que pasa a ≤ `radioAtaqueCaravana` de un campamento: el cruce es un evento exacto del mismo tipo que los encuentros
//! (`Carga::Encuentro`), pero de prioridad 7. Se programa cuando la caravana estrena plan o cuando el campamento aparece, y al vencer se mira con el estado de ese
//! instante: una caravana parada en una plaza o en la protección de un campamento de mercenarios no es presa, ni una con la carga vacía o en su protección de 60 min
//! ([`Nucleo::es_saqueable`]); y fuera de una zona solo la saquean los exteriores, dentro de la suya los interiores. El campamento tampoco actúa si espera su intervalo,
//! si es un fundacional de menos de 24 h o si es de descontento y su plaza ya no está por debajo de −10 ([`Nucleo::robo_de`]). Si actúa ([`Nucleo::saquear`]): la caravana (o las adjuntas a una columna) **se para y
//! empieza una convocatoria de 30 s**, la de un asedio, con una batalla de contexto `SaqueoCaravana` ([`Nucleo::apertura_de_saqueo`]) que reserva al campamento y a la caravana; los héroes de su Facción lo oyen
//! (`bandidos.saqueo_convocado`) y se unen con `UnirseABatalla`. Al acabar ([`Nucleo::fin_de_la_convocatoria_de_ataque_fijo`]): con servidores de batalla y algún héroe con quien jugarlo (los que se unieron, los de
//! la columna o los mercenarios de la escolta) la batalla sigue en Unity y su resultado decide; si no, **una** tirada del poder del campamento contra la escolta (cedida y mercenaria) y los que se unieron, o contra la
//! columna con sus héroes, y sin nadie que defienda, robo directo sin tirada. Agotado el tiempo de la batalla gana el defensor. Con números, si ganan los bandidos roban el porcentaje que toca de la carga de cada caravana, que sigue
//! su viaje protegida de todos los campamentos, y la Caravana de Fundación se pierde entera; si no, cae el campamento. En Unity es una batalla de caravana (autor, 2026-12-13): se juegan los carros, también el
//! de la de Fundación, y los que se quedan los bandidos se destruyen, sin porcentaje ([`Nucleo::cerrar_saqueo_por_carros`]).
//!
//! # Con servidores de batalla
//! Los bandidos no son bots ni jugadores: los compone el servidor de batallas a partir del nivel del campamento (y su origen) que lleva el contexto. Un campamento no vuelve a acosar a la misma columna mientras se
//! conserve su batalla ([`Nucleo::acoso_ya_jugado`]).

use super::contratos::puerta::Desenlace;
use super::*;
use super::botin_de_objetos::Fuente;
use crate::estado::{SucesoCombate, PRIO_BANDIDOS};
use crate::estado_combate::{entidad_anillo, entidad_bandidos, entidad_descontento, es_entidad_bandidos, CampamentoBandidos, OrigenBandidos};
use crate::estado_comercio::es_entidad_caravana;
use crate::estado_fundacion::{es_entidad_fundacion, Origen as OrigenFundacion, Situacion as SituacionFundacion};
use ::encuentros::{plan_quieto, Entradas};
use ::mercenarios::Objetivo;
use combate::bandidos::{campamentos_que_tocan, cuantos_crear_en_el_anillo, faltan_junto_a_plaza, nivel_al_azar, proxima_aparicion_en_el_anillo, punto_del_anillo, puede_acosar, reaparece_en, resolver_acoso, resolver_emboscada};
use combate::ciclo::{Batalla, ClaseCaravana, Contexto};
use combate::resolucion::{Bando, Lado};
use super::combates::caidos;
use asentamiento::orden::Robo;
use asentamiento::Recurso;
use comercio::caravana::Caravana;
use comercio::total;
use militar::Carga as Mercancia;

/// A dónde va el botín de unos bandidos vencidos al defenderse de ellos.
#[derive(Clone, Copy)]
pub(super) enum Botin {
    Columna(u64),
    Caravana(u64),
}
/// A quién saquea un campamento.
enum Saqueado {
    /// Una caravana comercial o de acarreo que viaja sola.
    Suelta(u64),
    /// Las caravanas que lleva adjuntas una columna (y la Caravana de Fundación, si lleva una).
    Columna(u64),
}

/// Cómo acabó la decisión de un saqueo ([`Nucleo::decidir_el_saqueo`]).
struct Decision {
    gana_el_bandido: bool,
    /// No había escolta con que medirse: robo sin tirada.
    directo: bool,
    poder_bandido: Mil,
    defensa: Mil,
    /// Las bajas de la defensa.
    bajas: i64,
    /// Los héroes que defendieron: si cae el campamento, cobran su botín.
    defensores: Vec<u64>,
    /// A dónde va el botín si cae el campamento, y la Facción que lo celebra.
    botin: Botin,
    faccion: Option<u32>,
    /// Los dueños de la tropa cedida a la escolta, que oyen el hecho.
    avisados: Vec<u64>,
}

use combate::caravana::{Defensa, Zona};
use militar::escuadra::Escuadra;
use std::collections::BTreeSet;

/// Lo cobrado de un campamento destruido, tal como lo llevan sus hechos: madera, piedra y trigo (lo que cupo en el carro) y las monedas.
pub(super) fn datos_del_botin(cogido: &Mercancia, monedas: i64) -> [(&'static str, i64); 4] {
    let de = |r| cogido.get(&r).copied().unwrap_or(0);
    [("madera", de(Recurso::Madera)), ("piedra", de(Recurso::Piedra)), ("trigo", de(Recurso::Trigo)), ("monedas", monedas)]
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// Un campamento de bandidos por id.
    pub fn campamento_de_bandidos(&self, id: u64) -> Option<&CampamentoBandidos> {
        self.estado.combate.bandidos.get(&id)
    }

    /// Todos los campamentos de bandidos, por id.
    pub fn campamentos_de_bandidos(&self) -> impl Iterator<Item = &CampamentoBandidos> {
        self.estado.combate.bandidos.values()
    }

    // ───────────────────────────── Alta y baja ─────────────────────────────

    /// La partida nace: los campamentos que trae el artefacto de mundo (junto a las vetas) y la primera cita de cada anillo de mercenarios. Solo en un estado
    /// nuevo; una foto ya lo trae todo.
    pub(super) fn sembrar_el_mundo(&mut self) {
        let Some(geo) = &self.geografia else { return };
        let (t, n) = (self.estado.ahora, geo.mapa.campamentos.len() as u32);
        let del_artefacto: Vec<(Punto, u8)> = geo.bandidos_del_artefacto();
        for (i, (p, nivel)) in del_artefacto.into_iter().enumerate() {
            self.poner_bandidos(p, nivel, OrigenBandidos::Veta(i as u32), None, t);
        }
        for c in 0..n {
            self.programar_anillo(c, t);
        }
        self.arranca_la_partida(t);
    }

    /// Pone un campamento de bandidos en el mapa: entra en la rejilla y programa el acoso a las caravanas que ya pasan por su radio.
    fn poner_bandidos(&mut self, posicion: Punto, nivel: u8, origen: OrigenBandidos, bosque: Option<u32>, t: Instante) -> u64 {
        let id = self.estado.combate.siguiente_bandidos;
        self.estado.combate.siguiente_bandidos += 1;
        self.estado.combate.bandidos.insert(id, CampamentoBandidos { id, posicion, nivel, origen, bosque, ultimo_saqueo: None });
        self.tr.tocar(Clase::Bandidos, id);
        let entidad = entidad_bandidos(id);
        let plan = plan_quieto(posicion, t, 0);
        self.espacio.rejilla.apuntar(entidad, self.estado.generaciones.actual(entidad), &plan);
        self.programar_acosos(entidad, &plan, Entradas::Todas);
        id
    }

    /// Destruye un campamento: sale del mapa y del espacio, sus citas pendientes mueren con su generación y, según de dónde saliera, se agenda el siguiente.
    pub(super) fn destruir_bandidos(&mut self, id: u64, t: Instante) {
        let Some(b) = self.estado.combate.bandidos.remove(&id) else { return };
        self.tr.tocar(Clase::Bandidos, id);
        let entidad = entidad_bandidos(id);
        self.estado.generaciones.subir(entidad);
        self.espacio.rejilla.quitar(entidad);
        match b.origen {
            // La oleada que repone: la primera baja la programa; las que caigan antes de que llegue las repone la misma.
            OrigenBandidos::Plaza(plaza) if !self.estado.combate.reaparecen.contains_key(&plaza) => {
                let en = reaparece_en(&self.estado.reglas.economia.combate, t);
                self.estado.combate.reaparecen.insert(plaza, en);
                self.tr.tocar(Clase::Asentamiento, plaza);
                self.programar_bandidos_de_plaza(plaza, en);
            }
            OrigenBandidos::Plaza(_) => {}
            OrigenBandidos::Anillo(c) => {
                let desde = self.estado.combate.anillos.get(&c).copied().unwrap_or(t).max(t);
                self.programar_anillo(c, desde);
            }
            // Los interiores no reaparecen (Orden_Publico §7.1, §7.4); los de descontento rehacen su cita, y con el tope lleno la destrucción reinicia el intervalo (§7.3).
            OrigenBandidos::Veta(_) | OrigenBandidos::Admin | OrigenBandidos::Fundacional(_) => {}
            OrigenBandidos::Descontento(plaza) => {
                if let Some(d) = self.estado.combate.descontento.get_mut(&plaza).filter(|d| d.aparece_en.is_none()) {
                    d.ancla = d.ancla.map(|_| t);
                }
                self.sincronizar_descontento(plaza, t);
            }
        }
        if b.bosque.is_some() {
            self.plazas_sin_bosque_buscan(t);
        }
    }

    /// La plaza cae en ruinas: sus campamentos de bandidos, exteriores e interiores, desaparecen con ella (sin botín ni reaparecer, `bandidos.campamento_disperso`, Comercio_Caravanas §10) y su plazo de reaparición también.
    pub(super) fn bandidos_de_plaza_arruinada(&mut self, plaza: u64, t: Instante) {
        let suyos: Vec<(u64, Punto)> = self
            .estado
            .combate
            .bandidos
            .values()
            .filter(|b| matches!(b.origen, OrigenBandidos::Plaza(p) | OrigenBandidos::Fundacional(p) | OrigenBandidos::Descontento(p) if p == plaza))
            .map(|b| (b.id, b.posicion))
            .collect();
        for (id, punto) in suyos {
            let datos = vec![("campamento", id as i64), ("asentamientoArruinado", plaza as i64)];
            self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto: Some(punto), ..EventoNucleo::nuevo("bandidos.campamento_disperso", t, datos) });
            self.estado.combate.bandidos.remove(&id);
            self.tr.tocar(Clase::Bandidos, id);
            self.estado.generaciones.subir(entidad_bandidos(id));
            self.espacio.rejilla.quitar(entidad_bandidos(id));
        }
        self.estado.combate.reaparecen.remove(&plaza);
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        // Su zona ya no está (y quizá tampoco su campamento): algún bosque puede valer ahora para otra plaza.
        self.plazas_sin_bosque_buscan(t);
    }

    // ───────────────────────────── Las citas ─────────────────────────────

    /// Programa la aparición del campamento de una plaza en `en`.
    pub(super) fn programar_bandidos_de_plaza(&mut self, plaza: u64, en: Instante) {
        let clave = self.estado.generaciones.clave(plaza);
        self.estado.cola.programar(en, PRIO_BANDIDOS, clave, Carga::Combate(SucesoCombate::BandidosDeLaPlaza));
    }

    /// Programa la cita del anillo del campamento de mercenarios `c` en `en`.
    fn programar_anillo(&mut self, c: u32, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_anillo(c));
        self.estado.cola.programar(en, PRIO_BANDIDOS, clave, Carga::Combate(SucesoCombate::BandidosDelAnillo));
    }

    /// La demanda del anillo de `c` cambió: su cita se rehace (la pendiente muere con la generación). Si con la demanda de ahora falta algún campamento,
    /// vence en cuanto lo permita su plazo (`bandidosEn`); si no, no queda ninguna.
    pub(super) fn reprogramar_anillo(&mut self, c: u32, t: Instante) {
        self.estado.generaciones.subir(entidad_anillo(c));
        if self.faltan_en_el_anillo(c) {
            let desde = self.estado.combate.anillos.get(&c).copied().unwrap_or(t).max(t);
            self.programar_anillo(c, desde);
        }
    }

    /// Una Facción se quedó sin plazas: sus residentes en los campamentos de mercenarios pasan a pedir bandidos.
    pub(super) fn reprogramar_anillos(&mut self, t: Instante) {
        let n = self.geografia.as_ref().map_or(0, |g| g.mapa.campamentos.len() as u32);
        for c in 0..n {
            self.reprogramar_anillo(c, t);
        }
    }

    /// Cuentan los residentes cuya Facción no tiene plazas o que no tienen Facción: son los que necesitan bandidos que los acosen. Los mercenarios del motor no: no son jugadores.
    fn residentes_sin_plaza(&self, c: u32) -> i64 {
        self.heroes().filter(|h| !h.del_motor() && h.heroe.residencia == Some(militar::heroe::Residencia::Campamento(c)) && self.sin_plaza(h)).count() as i64
    }

    /// ¿Es un héroe **sin plaza**? Reside en un campamento de mercenarios y su Facción no tiene plazas, o no tiene Facción: el mismo criterio que la demanda
    /// del anillo (Cal-5, 2026-10-24).
    fn sin_plaza(&self, h: &crate::estado_militar::HeroeNucleo) -> bool {
        matches!(h.heroe.residencia, Some(militar::heroe::Residencia::Campamento(_))) && h.faccion.is_none_or(|f| self.plazas_de(f).next().is_none())
    }

    /// El botín que gana el héroe `heroe` al destruir un campamento de ese `origen` y ese `nivel`: devuelve los recursos (para el carro) y las monedas del nivel, que
    /// ya suma a las del héroe. Las monedas son siempre; los recursos y la tabla de objetos de su nivel (`BOTIN_OBJETOS.bandidos`, Objetos_Del_Heroe §3.7, a su mochila,
    /// [`Nucleo::botin_de_objetos`]) solo si es una de las completas de su ventana (`bandidos.completas`, 8 en 24 h). **El botín de los bandidos del anillo de un campamento de
    /// mercenarios es entero para los héroes sin plaza** (Cal-5, 2026-10-24: el anillo existe para el jugador nuevo); los demás cobran **solo las monedas** del nivel (2026-12-11)
    /// y esa destrucción no cuenta en su ventana. Los de plaza, vetas y administración pagan a todos.
    pub(super) fn botin_de_bandidos_para(&mut self, heroe: u64, origen: OrigenBandidos, nivel: u8, t: Instante) -> (Mercancia, i64) {
        let reglas = &self.estado.reglas.economia.combate;
        let (recursos, monedas, completa) = if matches!(origen, OrigenBandidos::Anillo(_)) && !self.heroe(heroe).is_some_and(|h| self.sin_plaza(h)) {
            (Mercancia::new(), combate::bandidos::monedas_de_bandidos(reglas, nivel), false)
        } else {
            let mut recientes = self.estado.combate.destruidos.get(&heroe).cloned().unwrap_or_default();
            let (recursos, monedas) = combate::bandidos::botin_de_bandidos(reglas, &mut recientes, nivel, t);
            // La ventana ya podada y con esta destrucción: es completa si no pasa de las que lo son.
            let completa = recientes.len() as i64 <= reglas.bandidos.completas;
            self.estado.combate.destruidos.insert(heroe, recientes);
            (recursos, monedas, completa)
        };
        if self.heroe(heroe).is_some() {
            let h = &mut self.heroe_mut(heroe).heroe;
            h.monedas = h.monedas.saturating_add(monedas);
        }
        if completa {
            self.botin_de_objetos(t, heroe, Fuente::Bandidos(nivel));
        }
        (recursos, monedas)
    }

    /// El botín de los héroes `heroes` al destruir un campamento: todos los recursos juntos (para el carro) y el total de monedas (ya en cada héroe).
    pub(super) fn botin_de_los_heroes(&mut self, heroes: impl IntoIterator<Item = u64>, origen: OrigenBandidos, nivel: u8, t: Instante) -> (Mercancia, i64) {
        let (mut recursos, mut monedas) = (Mercancia::new(), 0);
        for h in heroes {
            let (r, m) = self.botin_de_bandidos_para(h, origen, nivel, t);
            r.into_iter().for_each(|(recurso, n)| militar::sumar(&mut recursos, recurso, n));
            monedas += m;
        }
        (recursos, monedas)
    }

    /// Los campamentos que tiene ahora el anillo de `c`.
    fn en_el_anillo(&self, c: u32) -> i64 {
        self.estado.combate.bandidos.values().filter(|b| b.origen == OrigenBandidos::Anillo(c)).count() as i64
    }

    /// ¿Le faltan campamentos al anillo de `c` con la demanda de ahora?
    fn faltan_en_el_anillo(&self, c: u32) -> bool {
        self.en_el_anillo(c) < campamentos_que_tocan(&self.estado.reglas.economia.combate, self.residentes_sin_plaza(c))
    }

    /// Los campamentos que tiene ahora la plaza.
    fn bandidos_de(&self, plaza: u64) -> i64 {
        self.estado.combate.bandidos.values().filter(|b| b.origen == OrigenBandidos::Plaza(plaza)).count() as i64
    }

    /// Un bosque pudo quedar libre o válido: la primera plaza (por id) que esperaba los suyos —le faltan y su oleada venció o no tiene— los vuelve a buscar en este
    /// instante. Si los pone todos, su aparición llama otra vez aquí y busca la siguiente; la que no encuentra bosque sigue esperando, sin gastar tirada.
    fn plazas_sin_bosque_buscan(&mut self, t: Instante) {
        let cr = &self.estado.reglas.economia.combate;
        let primera = self.estado.asentamientos.keys().copied().find(|&p| faltan_junto_a_plaza(cr, self.bandidos_de(p), self.estado.combate.reaparecen.get(&p).copied(), t) > 0);
        if let Some(plaza) = primera {
            self.programar_bandidos_de_plaza(plaza, t);
        }
    }

    /// El bosque no reclamado más cercano a `desde`: sin campamento de bandidos encima y con el centro fuera de la zona de toda plaza (más el margen). Devuelve su
    /// índice y su centro. No gasta tiradas.
    fn bosque_libre_mas_cercano(&self, desde: Punto) -> Option<(u32, Punto)> {
        let geo = self.geografia.as_ref()?;
        let mut candidatos: Vec<(i128, u32, Punto)> = geo.bosques().iter().enumerate().filter_map(|(i, b)| b.centro.as_ref().map(|c| (Punto::new(c.x, c.y).dist2(desde), i as u32, Punto::new(c.x, c.y)))).collect();
        candidatos.sort_by_key(|&(d, i, _)| (d, i));
        let margen = self.estado.reglas.economia.combate.bandidos.margen_zona_plaza;
        let ocupados: BTreeSet<u32> = self.estado.combate.bandidos.values().filter_map(|b| b.bosque).collect();
        candidatos.into_iter().find(|&(_, i, centro)| !ocupados.contains(&i) && !self.estado.asentamientos.values().any(|a| a.posicion.dist(centro) < a.radio + margen)).map(|(_, i, c)| (i, c))
    }

    /// Vence la cita de la oleada de la plaza: llegan de golpe los que le falten, cada uno en el bosque libre más cercano que quede.
    pub(super) fn bandidos_de_la_plaza(&mut self, plaza: u64, t: Instante) {
        let Some(posicion) = self.estado.asentamientos.get(&plaza).map(|a| a.posicion) else { return };
        let cr = self.estado.reglas.economia.combate.clone();
        let faltan = faltan_junto_a_plaza(&cr, self.bandidos_de(plaza), self.estado.combate.reaparecen.get(&plaza).copied(), t);
        if faltan == 0 {
            return;
        }
        if self.estado.combate.reaparecen.remove(&plaza).is_some() {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        for _ in 0..faltan {
            // Sin bosque que valga se queda esperando con los que tenga (sin oleada pendiente): ya no queda bosque para ninguna otra.
            let Some((bosque, centro)) = self.bosque_libre_mas_cercano(posicion) else { return };
            let nivel = nivel_al_azar(&cr, &mut self.estado.rng);
            let id = self.poner_bandidos(centro, nivel, OrigenBandidos::Plaza(plaza), Some(bosque), t);
            self.aparecio(id, t, vec![plaza]);
        }
        // Quizá quedaba bosque para la siguiente que espera (una ruina pudo dejar válidos varios).
        self.plazas_sin_bosque_buscan(t);
    }

    /// Los fundacionales de la plaza recién fundada (Orden_Publico §7.1): uno por sector de su zona (el primero empieza al norte), a `fundacionales.radio` de su radio, en el primer ángulo (de 10 en 10°) del sector con las
    /// comprobaciones de sitio del anillo (tierra firme, fuera del cauce) y dentro de la zona real de la plaza. El nivel es fijo: no gastan tirada. Nacen con la plaza: su `fundado_en` es su edad.
    /// shortcut: un sector sin sitio válido se queda sin su campamento, sin reintento; mejorar si el mundo real lo muestra.
    pub(super) fn fundacionales_de(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (centro, o) = (a.posicion, &self.estado.reglas.economia.datos.orden);
        let (cantidad, nivel, distancia) = (o.fundacionales_cantidad, o.fundacionales_nivel, asentamiento::datos::por(a.radio, o.fundacionales_radio));
        let valido = |p: Punto| self.es_sitio_de_bandidos_interiores(plaza, p);
        let sitios: Vec<Punto> = (0..cantidad)
            .filter_map(|k| {
                let sector = 360 / cantidad;
                (0..sector / 10).map(|j| 90 + k * sector + j * 10).map(|g| trazado::cos_sen_1000(g as i32)).map(|(cos, sen)| Punto::new(centro.x + distancia * cos as i64 / 1000, centro.y + distancia * sen as i64 / 1000)).find(|&p| valido(p))
            })
            .collect();
        for p in sitios {
            let id = self.poner_bandidos(p, nivel, OrigenBandidos::Fundacional(plaza), None, t);
            self.aparecio(id, t, vec![plaza]);
        }
    }

    /// ¿Vale `p` para un campamento interior de la plaza? Tierra firme, fuera del cauce de los ríos, dentro de la zona real de la plaza y fuera de la protección de un campamento de mercenarios.
    fn es_sitio_de_bandidos_interiores(&self, plaza: u64, p: Punto) -> bool {
        let orilla = self.estado.reglas.economia.datos.orilla;
        self.geografia.as_ref().is_some_and(|g| g.es_tierra_firme(p) && !g.junto_al_rio(p, orilla.bandidos, &orilla)) && self.en_zona(plaza, p) && !self.en_proteccion_de_campamento(p)
    }

    // ───────────────────────────── Los campamentos de descontento (Orden_Publico §7.2 a §7.4) ─────────────────────────────

    /// Los ids de los campamentos de descontento vivos de la plaza, del más antiguo al más nuevo (los ids crecen con el tiempo).
    // shortcut: recorre todos los campamentos del mundo en cada paso de minuto de cada plaza; llevar un contador por plaza si las partidas grandes lo notan.
    pub(super) fn descontentos_de(&self, plaza: u64) -> impl Iterator<Item = u64> + '_ {
        self.estado.combate.bandidos.values().filter(move |b| b.origen == OrigenBandidos::Descontento(plaza)).map(|b| b.id)
    }

    /// Pone al día los plazos de descontento de la plaza con su orden efectivo y sus campamentos de ahora: la cita de la próxima aparición (`ancla` más el intervalo del tramo) y la de la próxima
    /// dispersión. Es idempotente y solo toca la cola si cambia el instante de alguna cita. Se llama cada minuto de la plaza y al destruirse uno de sus campamentos.
    pub(super) fn sincronizar_descontento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        // Una plaza tomada congela el descontento (Orden_Publico §11.4): sin plazos ni citas; los campamentos que ya hay siguen vivos.
        if a.economia.tomada.is_some() {
            if self.estado.combate.descontento.remove(&plaza).is_some() {
                self.estado.generaciones.subir(entidad_descontento(plaza));
            }
            return;
        }
        let (ro, vivos) = (&self.estado.reglas.economia.datos.orden, self.descontentos_de(plaza).count() as u32);
        let (tramo, dispersion) = (*ro.tramo_descontento(a.economia.orden.efectivo), ro.dispersion_minutos * base::MS_POR_MINUTO);
        let antes = self.estado.combate.descontento.get(&plaza).cloned();
        if tramo.tope == 0 && vivos == 0 && antes.is_none() {
            return;
        }
        let mut d = antes.clone().unwrap_or_default();
        d.ancla = if tramo.tope == 0 { None } else { d.ancla.or(Some(t)) };
        d.aparece_en = d.ancla.filter(|_| vivos < tramo.tope).map(|ancla| (ancla + tramo.intervalo_minutos * base::MS_POR_MINUTO).max(d.reintento_en.unwrap_or(0)));
        if d.aparece_en.is_none() {
            d.reintento_en = None;
        }
        d.dispersa_en = (vivos > tramo.tope).then(|| d.dispersa_en.unwrap_or(t + dispersion));
        let citas = |x: Option<&crate::estado_combate::PlazosDeDescontento>| x.map_or((None, None), |x| (x.aparece_en, x.dispersa_en));
        let cambian = citas(antes.as_ref()) != citas(Some(&d));
        if d.ancla.is_none() && d.dispersa_en.is_none() {
            self.estado.combate.descontento.remove(&plaza);
        } else {
            self.estado.combate.descontento.insert(plaza, d.clone());
        }
        if cambian {
            // Las dos citas comparten entidad: subir su generación descarta las viejas y se programan las que valen.
            let entidad = entidad_descontento(plaza);
            self.estado.generaciones.subir(entidad);
            let clave = self.estado.generaciones.clave(entidad);
            for (en, suceso) in [(d.aparece_en, SucesoCombate::DescontentoAparece), (d.dispersa_en, SucesoCombate::DescontentoDispersa)] {
                if let Some(en) = en {
                    self.estado.cola.programar(en.max(t), PRIO_BANDIDOS, clave, Carga::Combate(suceso));
                }
            }
        }
    }

    /// Un sitio para un campamento de descontento de la plaza: hasta `intentos` puntos a 3-6 u de un camino de la red o de una ruta de acarreo de la plaza (o, sin caminos, en la corona del borde de la
    /// zona), a ≥ 12 u de la plaza y válidos como los de los fundacionales. Gasta tiradas del generador de la partida aunque no haya sitio.
    // shortcut: no mira la distancia a pueblos, aldeas ni nodos (el diseño pide «lejos» sin cifra); añadirla cuando el autor dé la distancia.
    fn sitio_de_descontento(&mut self, plaza: u64) -> Option<Punto> {
        let a = &self.estado.asentamientos[&plaza];
        let (centro, radio, u) = (a.posicion, a.radio, self.estado.reglas.economia.datos.orden.ubicacion);
        let cerca = |p: Punto| p.dist(centro) <= radio + u.camino_max;
        let de_la_red = self.estado.comercio.red.aristas().map(|&((x1, y1), (x2, y2))| (Punto::new(x1 * 1000, y1 * 1000), Punto::new(x2 * 1000, y2 * 1000)));
        let de_acarreo = a.economia.pueblos.iter().filter_map(|p| self.estado.comercio.rutas_acarreo.get(&p.id)).flat_map(|r| r.trazado.puntos.windows(2).map(|w| (w[0], w[1])));
        let tramos: Vec<(Punto, Punto)> = de_la_red.chain(de_acarreo).filter(|&(p, q)| p != q && (cerca(p) || cerca(q))).collect();
        for _ in 0..u.intentos {
            let rng = &mut self.estado.rng;
            let punto = if tramos.is_empty() {
                let (cos, sen) = trazado::cos_sen_1000(rng.por_debajo(360) as i32);
                let distancia = radio - u.corona + rng.por_debajo(u.corona as u64 + 1) as i64;
                Punto::new(centro.x + distancia * cos as i64 / 1000, centro.y + distancia * sen as i64 / 1000)
            } else {
                // Un punto del tramo y, a un lado u otro, a 3-6 u en perpendicular.
                let (p, q) = tramos[rng.por_debajo(tramos.len() as u64) as usize];
                let (a_lo_largo, lado, distancia) = (rng.por_debajo(1001) as i64, 2 * rng.por_debajo(2) as i64 - 1, u.camino_min + rng.por_debajo((u.camino_max - u.camino_min + 1) as u64) as i64);
                let largo = p.dist(q);
                let (sobre_x, sobre_y) = (p.x + (q.x - p.x) * a_lo_largo / 1000, p.y + (q.y - p.y) * a_lo_largo / 1000);
                Punto::new(sobre_x - lado * (q.y - p.y) * distancia / largo, sobre_y + lado * (q.x - p.x) * distancia / largo)
            };
            if punto.dist(centro) >= u.distancia_plaza && self.es_sitio_de_bandidos_interiores(plaza, punto) {
                return Some(punto);
            }
        }
        None
    }

    /// Vence la cita de aparición de la plaza: nace un campamento de descontento en un sitio válido, con la tirada del nivel según el de la plaza (entre el mínimo y el máximo de la tabla), y el intervalo
    /// vuelve a correr desde ahora. Sin sitio no gasta la tirada de nivel y se reintenta a los `reintentoMinutos`.
    pub(super) fn descontento_aparece(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_descontento(plaza, t);
        }
        let ro = &self.estado.reglas.economia.datos.orden;
        let ((minimo, maximo), reintento, tope) = (ro.niveles_de_descontento(a.economia.nivel), ro.reintento_minutos * base::MS_POR_MINUTO, ro.tramo_descontento(a.economia.orden.efectivo).tope);
        // El orden pudo empeorar o mejorar desde el último paso de minuto de la plaza (una conquista lo recorta): sin hueco no hay aparición.
        if self.descontentos_de(plaza).count() as u32 >= tope {
            return self.sincronizar_descontento(plaza, t);
        }
        let sitio = self.sitio_de_descontento(plaza);
        let Some(d) = self.estado.combate.descontento.get_mut(&plaza) else { return };
        match sitio {
            None => d.reintento_en = Some(t + reintento),
            Some(punto) => {
                (d.ancla, d.reintento_en) = (Some(t), None);
                let nivel = if maximo > minimo { minimo + self.estado.rng.por_debajo(u64::from(maximo - minimo) + 1) as u8 } else { minimo };
                let id = self.poner_bandidos(punto, nivel, OrigenBandidos::Descontento(plaza), None, t);
                self.aparecio(id, t, vec![plaza]);
            }
        }
        self.sincronizar_descontento(plaza, t);
    }

    /// Vence la cita de dispersión de la plaza: con el tope por debajo de los que hay, se dispersa el más antiguo que no esté en batalla (con orden ≥ −10, todos los que no lo estén), sin botín
    /// (`bandidos.campamento_disperso`). Si quedan de más, la cita se rehace a los `dispersionMinutos`.
    pub(super) fn descontento_dispersa(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_descontento(plaza, t);
        }
        let (tope, en_batalla) = (self.estado.reglas.economia.datos.orden.tramo_descontento(a.economia.orden.efectivo).tope, self.bloqueos().campamentos);
        if let Some(d) = self.estado.combate.descontento.get_mut(&plaza) {
            d.dispersa_en = None;
        }
        let sobran = (self.descontentos_de(plaza).count() as u32).saturating_sub(tope);
        let cuantos = if tope == 0 { sobran } else { sobran.min(1) };
        let dispersados: Vec<u64> = self.descontentos_de(plaza).filter(|&id| !en_batalla.contains(&(id as _))).take(cuantos as usize).collect();
        for id in dispersados {
            self.dispersar_descontento(plaza, id, t);
        }
        self.sincronizar_descontento(plaza, t);
    }

    /// Dispersa un campamento de descontento de la plaza sin botín (`bandidos.campamento_disperso`).
    fn dispersar_descontento(&mut self, plaza: u64, id: u64, t: Instante) {
        let punto = self.estado.combate.bandidos[&id].posicion;
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto: Some(punto), ..EventoNucleo::nuevo("bandidos.campamento_disperso", t, vec![("campamento", id as i64)]) });
        self.destruir_bandidos(id, t);
    }

    /// La plaza fue conquistada (Orden_Publico §12): se dispersan sus campamentos de descontento sin botín (los fundacionales y los exteriores se quedan) y sus plazos empiezan de nuevo, como si
    /// entrara ahora en el tramo. Los que estén en batalla o reservados por un saqueo se quedan; si sobran sobre el tope de la plaza, la cita de dispersión los recoge luego.
    pub(super) fn descontento_tras_conquista(&mut self, plaza: u64, t: Instante) {
        let en_batalla = self.bloqueos().campamentos;
        let suyos: Vec<u64> = self.descontentos_de(plaza).filter(|&id| !en_batalla.contains(&(id as _))).collect();
        for id in suyos {
            self.dispersar_descontento(plaza, id, t);
        }
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        self.sincronizar_descontento(plaza, t);
    }

    /// La plaza fue retomada (Orden_Publico §11.4): sus campamentos de descontento se quedan y sus plazos empiezan de nuevo, como si entrara ahora en el tramo.
    pub(super) fn descontento_tras_retoma(&mut self, plaza: u64, t: Instante) {
        if self.estado.combate.descontento.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_descontento(plaza));
        }
        self.sincronizar_descontento(plaza, t);
    }

    /// Vence la cita del anillo del campamento de mercenarios `c`.
    pub(super) fn bandidos_del_anillo(&mut self, c: u32, t: Instante) {
        let Some(centro) = self.geografia.as_ref().and_then(|g| g.mapa.campamentos.get(c as usize).copied()) else { return };
        if self.estado.combate.anillos.get(&c).is_some_and(|&desde| t < desde) {
            return;
        }
        let cr = self.estado.reglas.economia.combate.clone();
        // Por debajo del mínimo llegan de golpe los que falten hasta él; por encima, uno cada `reaparicionMinutos` mientras pida la demanda.
        let cuantos = cuantos_crear_en_el_anillo(&cr, self.en_el_anillo(c), self.residentes_sin_plaza(c));
        if cuantos == 0 {
            return;
        }
        // Fuera del cauce de los ríos con su maqueta (`ORILLA_RIO`, 2026-11-18).
        let orilla = self.estado.reglas.economia.datos.orilla;
        let valido = |s: &Self, p: Punto| {
            s.geografia.as_ref().is_some_and(|g| g.es_tierra_firme(p) && !g.junto_al_rio(p, orilla.bandidos, &orilla)) && s.zona_en(p, None) == Zona::Ninguna && !s.en_proteccion_de_campamento(p)
        };
        let mut creados = vec![];
        for _ in 0..cuantos {
            // El sorteo del punto presta el generador de la partida: se saca del estado mientras se mira el mapa y se devuelve con lo que gastó.
            let mut rng = std::mem::replace(&mut self.estado.rng, base::Rng::nuevo(0));
            let punto = punto_del_anillo(&cr, centro, &mut rng, |p| valido(self, p));
            self.estado.rng = rng;
            // Sin sitio: las tiradas de los intentos se gastaron igual (el TypeScript también las gastaba) y se reintenta más tarde.
            let Some(punto) = punto else { break };
            let nivel = nivel_al_azar(&cr, &mut self.estado.rng);
            creados.push(self.poner_bandidos(punto, nivel, OrigenBandidos::Anillo(c), None, t));
        }
        let siguiente = proxima_aparicion_en_el_anillo(&cr, t);
        if !creados.is_empty() {
            self.estado.combate.anillos.insert(c, siguiente);
            self.tr.tocar(Clase::Campamento, u64::from(c));
        }
        self.programar_anillo(c, siguiente);
        for id in creados {
            self.aparecio(id, t, vec![]);
        }
    }

    fn aparecio(&mut self, id: u64, t: Instante, plazas: Vec<u64>) {
        let b = &self.estado.combate.bandidos[&id];
        let (punto, nivel) = (b.posicion, b.nivel);
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.campamento_aparece"), en: t, ejercitos: vec![], asentamientos: plazas, punto: Some(punto), datos: vec![("campamento", id as i64), ("nivel", nivel as i64)], ..Default::default() });
    }

    // ───────────────────────────── El acoso ─────────────────────────────

    /// Programa los acosos de `entidad` (un campamento de bandidos o una caravana) con su `plan`: cada cruce a ≤ `radioAtaqueCaravana` con una caravana (si
    /// es un campamento) o con un campamento (si es una caravana) es un evento exacto de prioridad 7.
    pub(super) fn programar_acosos(&mut self, entidad: u64, plan: &Plan, entradas: Entradas) {
        let (t, radio) = (self.estado.ahora, self.estado.reglas.economia.combate.bandidos.radio_ataque_caravana);
        let es_campamento = es_entidad_bandidos(entidad);
        let clave = cola::Clave { entidad, generacion: self.estado.generaciones.actual(entidad) };
        for e in self.espacio.rejilla.encuentros_de(entidad, plan, radio, entradas) {
            let pareja = if es_campamento { self.atrae_bandidos(e.otra) } else { es_entidad_bandidos(e.otra) };
            if pareja {
                self.estado.cola.programar(e.instante.max(t), PRIO_BANDIDOS, clave, Carga::Encuentro { otra: e.otra, otra_generacion: e.otra_generacion });
            }
        }
    }

    /// ¿Atrae a los bandidos? Una caravana que viaja suelta (también la de Fundación que vuelve sola) y una columna que lleva caravanas adjuntas o una de Fundación.
    pub(super) fn atrae_bandidos(&self, entidad: u64) -> bool {
        match self.cosa(entidad) {
            Some(Cosa::Caravana(k)) => matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando),
            Some(Cosa::Fundacion(k)) => matches!(k.situacion, SituacionFundacion::Retornando(_)),
            Some(Cosa::Columna(e)) => !e.caravanas_adjuntas.is_empty() || self.estado.fundacion.de_columna(e.id).is_some(),
            _ => false,
        }
    }

    /// Vence el cruce de un campamento con una caravana suelta o con una columna que lleva caravanas (`entidad` y `otra` son los dos, en cualquier orden).
    pub(super) fn acoso_vence(&mut self, entidad: u64, otra: u64, otra_generacion: u32, t: Instante) {
        if self.estado.generaciones.actual(otra) != otra_generacion {
            return;
        }
        let (camp, presa) = if es_entidad_bandidos(entidad) { (entidad, otra) } else { (otra, entidad) };
        let idc = crate::estado_comercio::id_de_entidad(camp);
        if !es_entidad_bandidos(camp) || !self.estado.combate.bandidos.contains_key(&idc) {
            return;
        }
        // Un campamento que ya está en una batalla no acosa a nadie más (revisión del 2026-11-29): si cayera en la primera, la segunda se resolvería contra un
        // campamento que ya no existe. A un jugador ya se le rechaza atacarlo (`batalla.bloqueado`).
        if self.bloqueos().campamentos.contains(&(idc as _)) {
            return;
        }
        if es_entidad_caravana(presa) {
            let idk = crate::estado_comercio::id_de_entidad(presa);
            self.saquear(idc, Saqueado::Suelta(idk), t);
        } else if es_entidad_fundacion(presa) {
            self.acosar_fundacion(idc, crate::estado_comercio::id_de_entidad(presa), t);
        } else if self.estado.ejercitos.get(&presa).is_some_and(|e| self.columna_en_el_mapa(e) && !self.acoso_ya_jugado(idc, e.id)) {
            self.saquear(idc, Saqueado::Columna(presa), t);
        }
    }

    /// ¿Es presa de los bandidos de ese `origen` una caravana en ese estado y en ese punto? No si está parada en una plaza (`disponible`, `preparando`, `aparcada`), ni en la
    /// protección de un campamento de mercenarios, ni dentro de una zona: salvo un interior, que solo actúa dentro de la zona de su plaza (Orden_Publico §7.5) y no fuera de ella. La distancia
    /// ya la garantiza el evento (exacto); la de las posiciones redondeadas podría pasarse de una milésima.
    pub(super) fn es_presa_de_bandidos(&self, origen: OrigenBandidos, estado: EstadoCaravana, donde: Punto) -> bool {
        let inmune = match origen {
            OrigenBandidos::Fundacional(plaza) | OrigenBandidos::Descontento(plaza) => !self.en_zona(plaza, donde),
            _ => self.zona_en(donde, None) != Zona::Ninguna,
        };
        puede_acosar(&self.estado.reglas.economia.combate, estado, 0, inmune, self.en_proteccion_de_campamento(donde))
    }

    /// ¿Puede saquearla ahora un campamento de ese `origen` en `donde`? Es presa (arriba), lleva carga, no está en la protección de 60 min de su último saqueo ni apartada en una batalla
    /// (Orden_Publico §8.1).
    pub(super) fn es_saqueable(&self, origen: OrigenBandidos, k: &Caravana, donde: Punto, t: Instante) -> bool {
        k.estado != EstadoCaravana::EnBatalla && self.es_presa_de_bandidos(origen, k.estado, donde) && total(&k.contenido) > 0 && k.protegida_hasta.is_none_or(|h| t >= h)
    }

    /// Lo que roba el campamento `idc` ahora y cuánto espera tras cada saqueo, o `None` si no puede actuar: un fundacional en sus primeras 24 h, uno de descontento cuya plaza ya no está por
    /// debajo de −10 (se está dispersando) o el que aún espera su intervalo mínimo desde su último saqueo (Orden_Publico §8.1).
    fn robo_de(&self, idc: u64, t: Instante) -> Option<Robo> {
        let b = self.estado.combate.bandidos.get(&idc)?;
        let saqueo = &self.estado.reglas.economia.datos.orden.saqueo;
        let robo = match b.origen {
            OrigenBandidos::Fundacional(plaza) => {
                let a = self.estado.asentamientos.get(&plaza)?;
                (t >= a.fundado_en + saqueo.fundacional_inactivo).then(|| saqueo.interiores[0].1)?
            }
            OrigenBandidos::Descontento(plaza) => {
                let efectivo = self.estado.asentamientos.get(&plaza)?.economia.orden.efectivo;
                saqueo.interiores.iter().rev().find(|(bajo_de, _)| efectivo < *bajo_de)?.1
            }
            _ => saqueo.exteriores[b.nivel.clamp(1, 3) as usize - 1],
        };
        b.ultimo_saqueo.is_none_or(|u| t >= u + robo.intervalo).then_some(robo)
    }

    /// El saqueo (Orden_Publico §8): el campamento `idc` asalta a `objetivo`. Quiénes son presa se mira al dispararse; si hay alguna caravana comercial o de acarreo, **se para** y empieza la convocatoria de
    /// 30 s ([`Nucleo::apertura_de_saqueo`], la de un asedio): el campamento y la caravana quedan reservados, los héroes de su Facción lo oyen (`bandidos.saqueo_convocado`) y pueden unirse; al acabar se
    /// decide ([`Nucleo::fin_de_la_convocatoria_de_ataque_fijo`]). La Caravana de Fundación de una columna también se juega su carro en la batalla, aunque vaya sola (decisión del autor del 2026-12-13).
    fn saquear(&mut self, idc: u64, objetivo: Saqueado, t: Instante) {
        let (Some(b), Some(_)) = (self.estado.combate.bandidos.get(&idc), self.robo_de(idc, t)) else { return };
        let (nivel, origen) = (b.nivel, b.origen);
        let (donde, columna, adjuntas) = match objetivo {
            Saqueado::Suelta(k) => {
                let Some(c) = self.estado.comercio.caravana(k) else { return };
                (self.posicion_de_caravana(k, t).unwrap_or(c.posicion), None, vec![k])
            }
            Saqueado::Columna(c) => (self.estado.ejercitos[&c].posicion_en(t), Some(c), self.estado.ejercitos[&c].caravanas_adjuntas.iter().copied().collect()),
        };
        let caravanas: Vec<u64> = adjuntas.into_iter().filter(|&k| self.estado.comercio.caravana(k).is_some_and(|c| self.es_saqueable(origen, c, donde, t))).collect();
        let fundacion = self.fundacion_saqueable(origen, columna, donde);
        if caravanas.is_empty() && fundacion.is_none() {
            return;
        }
        let ap = self.apertura_de_saqueo(t, idc, columna, &caravanas, fundacion, donde);
        let batalla = self.abrir_batalla(t, ap);
        let (faccion, empieza) = (self.estado.batallas.batallas[&batalla].ticket.defensor.faccion, self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t));
        for k in caravanas.iter().copied().chain(fundacion) {
            let origen = match self.estado.comercio.caravana(k) {
                Some(c) => c.origen as u64,
                None => match self.estado.fundacion.caravanas.get(&k).map(|x| x.origen) {
                    Some(OrigenFundacion::Plaza(a)) => a,
                    _ => 0,
                },
            };
            let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
            let datos = vec![("campamento", idc as i64), ("caravana", k as i64), ("origen", origen as i64), ("nivel", nivel as i64), ("batalla", batalla as i64), ("empiezaEn", empieza)];
            self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.saqueo_convocado"), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(donde), datos, facciones: faccion.into_iter().collect(), ..Default::default() });
        }
    }

    /// La Caravana de Fundación que lleva la `columna`, si es presa de los bandidos de ese `origen` en `donde`.
    fn fundacion_saqueable(&self, origen: OrigenBandidos, columna: Option<u64>, donde: Punto) -> Option<u64> {
        columna.and_then(|c| self.estado.fundacion.de_columna(c)).filter(|_| self.es_presa_de_bandidos(origen, EstadoCaravana::Adjunta, donde))
    }

    /// A quién saquea la batalla `b` de un saqueo, como estaba al abrirse: la columna que lleva las caravanas (si van adjuntas, o su Caravana de Fundación) y las caravanas comerciales que siguen en el estado.
    fn objetivo_del_saqueo(&self, b: &Batalla) -> (Option<u64>, Vec<u64>) {
        let caravanas: Vec<u64> = b.bloqueo.caravanas.iter().copied().filter(|&k| self.estado.comercio.caravana(k).is_some()).collect();
        let lleva = |c: u64| self.estado.ejercitos.get(&c).is_some_and(|e| caravanas.iter().any(|k| e.caravanas_adjuntas.contains(k))) || self.estado.fundacion.de_columna(c).is_some_and(|x| b.bloqueo.caravanas.contains(&x));
        let columna = b.bloqueo.ejercitos.iter().copied().find(|&c| lleva(c));
        (columna, caravanas)
    }

    /// El saqueo de la batalla `b` sin servidor de batalla con quien jugarlo: lo deciden los números ([`Nucleo::decidir_el_saqueo`]) con la escolta y quienes se unieron en la convocatoria. Devuelve si ganan los bandidos.
    // shortcut: si al acabar el campamento ya no puede robar (la orden de su plaza mejoró) el saqueo se anula sin consecuencias; mejorar si pasa a menudo.
    pub(super) fn saqueo_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Some(idc) = b.bloqueo.campamento.map(u64::from).filter(|i| self.estado.combate.bandidos.contains_key(i)) else { return false };
        let (columna, caravanas) = self.objetivo_del_saqueo(b);
        let Some(robo) = self.robo_de(idc, t) else { return false };
        let (nivel, origen) = (self.estado.combate.bandidos[&idc].nivel, self.estado.combate.bandidos[&idc].origen);
        let (objetivo, propias) = match (columna, caravanas.first()) {
            (Some(c), _) => (Saqueado::Columna(c), vec![c]),
            (None, Some(&k)) => (Saqueado::Suelta(k), self.columnas_de_la_escolta(k)),
            (None, None) => return false,
        };
        let unidas: Vec<u64> = b.bloqueo.ejercitos.iter().copied().filter(|c| !propias.contains(c)).collect();
        let fundacion = self.fundacion_saqueable(origen, columna, b.punto);
        let d = self.decidir_el_saqueo(nivel, &objetivo, &caravanas, &unidas, t);
        let gana_el_bandido = d.gana_el_bandido;
        self.cerrar_el_saqueo(idc, columna, &caravanas, fundacion, b.punto, Some(robo), d, t);
        gana_el_bandido
    }

    /// El saqueo de la batalla `b` ya decidido (por el resultado de Unity o por agotarse el tiempo, que gana el defensor): lo aplica con las bajas de la defensa y los héroes que lucharon. Con el resultado de
    /// Unity (`carros`) se jugó como una batalla de caravana: véase [`Nucleo::cerrar_saqueo_por_carros`].
    // shortcut: si se agota el tiempo y el campamento ya no puede robar (la orden de su plaza mejoró) el saqueo se anula sin consecuencias; mejorar si pasa a menudo.
    pub(super) fn cerrar_saqueo_de_batalla(&mut self, t: Instante, b: &Batalla, gana_el_bandido: bool, defensores: Vec<u64>, bajas: i64, carros: Option<&[(u64, usize, Lado)]>) {
        let Some(idc) = b.bloqueo.campamento.map(u64::from).filter(|i| self.estado.combate.bandidos.contains_key(i)) else { return };
        let (columna, caravanas) = self.objetivo_del_saqueo(b);
        if let Some(carros) = carros {
            let botin = columna.map_or(Botin::Caravana(caravanas.first().copied().unwrap_or(0)), Botin::Columna);
            let d = Decision { gana_el_bandido, directo: false, poder_bandido: 0, defensa: 0, bajas, defensores, botin, faccion: b.ticket.defensor.faccion, avisados: vec![] };
            return self.cerrar_saqueo_por_carros(idc, b, columna, carros, d, t);
        }
        let robo = self.robo_de(idc, t);
        if gana_el_bandido && robo.is_none() {
            return;
        }
        let fundacion = self.fundacion_saqueable(self.estado.combate.bandidos[&idc].origen, columna, b.punto);
        let botin = columna.map_or(Botin::Caravana(caravanas.first().copied().unwrap_or(0)), Botin::Columna);
        let d = Decision { gana_el_bandido, directo: false, poder_bandido: 0, defensa: 0, bajas, defensores, botin, faccion: b.ticket.defensor.faccion, avisados: vec![] };
        self.cerrar_el_saqueo(idc, columna, &caravanas, fundacion, b.punto, robo, d, t);
    }

    /// El saqueo jugado en Unity, que es una batalla de caravana (decisión del autor del 2026-12-13): sus carros ya son de quien dice el resultado y los que se quedan los bandidos están destruidos
    /// ([`Nucleo::consecuencias_de_caravana`]), así que no se roba el porcentaje de los números. Si ganan los bandidos, las caravanas que siguen quedan protegidas de todos los campamentos; si no, cae el campamento.
    fn cerrar_saqueo_por_carros(&mut self, idc: u64, b: &Batalla, columna: Option<u64>, carros: &[(u64, usize, Lado)], d: Decision, t: Instante) {
        let Contexto::SaqueoCaravana { nivel, caravanas, .. } = &b.ticket.contexto else { return };
        let proteccion = self.estado.reglas.economia.datos.orden.saqueo.proteccion;
        for k in caravanas {
            let perdidos = carros.iter().filter(|&&(c, _, l)| c == k.id && l != k.lado).count() as i64;
            let (codigo, plazas, mut datos) = if k.clase == ClaseCaravana::Fundacion {
                let plazas = match self.estado.fundacion.caravanas.get(&k.id).map(|x| x.origen) {
                    Some(OrigenFundacion::Plaza(a)) if self.estado.asentamientos.contains_key(&a) => vec![a],
                    _ => vec![],
                };
                if perdidos > 0 {
                    self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
                }
                (if perdidos > 0 { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" }, plazas, vec![])
            } else {
                let origen = self.estado.comercio.caravana(k.id).map_or(0, |c| c.origen as u64);
                if let Some(i) = self.estado.comercio.posicion_caravana(k.id).filter(|_| d.gana_el_bandido) {
                    self.estado.comercio.flota[i].protegida_hasta = Some(t + proteccion);
                    self.tr.tocar(Clase::Caravana, k.id);
                }
                let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
                (if d.gana_el_bandido { "bandidos.caravana_saqueada" } else { "bandidos.saqueo_rechazado" }, plazas, vec![("origen", origen as i64), ("nivel", i64::from(*nivel))])
            };
            datos.splice(0..0, [("campamento", idc as i64), ("caravana", k.id as i64)]);
            datos.extend([("carrosPerdidos", perdidos), ("bajasEscolta", d.bajas)]);
            let ev = EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(b.punto), datos, ..Default::default() };
            self.tr.emitir(&self.estado, ev);
        }
        if d.gana_el_bandido {
            self.saqueo_resuelto(idc, t);
        } else {
            self.bandidos_vencidos(t, idc, &d.defensores, d.botin, d.faccion, b.punto);
        }
    }

    /// Lo que pasa después de decidir un saqueo, gane quien gane. Si ganan los bandidos (o no hay escolta con que medirse) roban a cada caravana el porcentaje de `robo` de su carga, que desaparece, y ella sigue su
    /// viaje protegida de todos los campamentos; la Caravana de Fundación que lleve una columna se pierde entera, como en una disputa. Si gana la defensa cae el campamento con el premio de haberlo
    /// destruido y nadie pierde nada. El intervalo del campamento empieza al resolverse.
    #[allow(clippy::too_many_arguments)]
    fn cerrar_el_saqueo(&mut self, idc: u64, columna: Option<u64>, caravanas: &[u64], fundacion: Option<u64>, donde: Punto, robo: Option<Robo>, d: Decision, t: Instante) {
        let Some(nivel) = self.estado.combate.bandidos.get(&idc).map(|b| b.nivel) else { return };
        for &k in caravanas {
            let origen = self.estado.comercio.caravana(k).map_or(0, |c| c.origen as u64);
            let plazas = vec![origen].into_iter().filter(|o| self.estado.asentamientos.contains_key(o)).collect();
            let mut datos = vec![("campamento", idc as i64), ("caravana", k as i64), ("origen", origen as i64), ("nivel", nivel as i64)];
            let codigo = if let (true, Some(robo)) = (d.gana_el_bandido, robo) {
                let robado = self.robar(t, k, robo);
                datos.extend([("porcentaje", robo.porcentaje), ("robado", robado), ("directo", i64::from(d.directo)), ("bajasEscolta", d.bajas)]);
                "bandidos.caravana_saqueada"
            } else {
                datos.extend([("poderBandido", d.poder_bandido), ("defensa", d.defensa), ("bajasEscolta", d.bajas)]);
                "bandidos.saqueo_rechazado"
            };
            let ev = EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: columna.into_iter().collect(), asentamientos: plazas, punto: Some(donde), datos, heroes: d.avisados.clone(), ..Default::default() };
            self.tr.emitir(&self.estado, ev);
        }
        if let (Some(x), Some(columna)) = (fundacion, columna) {
            let plazas = match self.estado.fundacion.caravanas.get(&x).map(|k| k.origen) {
                Some(OrigenFundacion::Plaza(a)) if self.estado.asentamientos.contains_key(&a) => vec![a],
                _ => vec![],
            };
            let datos = vec![("campamento", idc as i64), ("caravana", x as i64), ("poderBandido", d.poder_bandido), ("defensa", d.defensa), ("bajasEscolta", d.bajas)];
            let codigo = if d.gana_el_bandido { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" };
            self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos: vec![columna], asentamientos: plazas, punto: Some(donde), datos, ..Default::default() });
            if d.gana_el_bandido {
                self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
                let antes = self.velocidad_antes(columna);
                self.caer_fundacion(t, x, combate::caravana::Modalidad::Disputa);
                self.recomponer_por_fundacion(columna, t, antes);
            }
        }
        if d.gana_el_bandido {
            self.saqueo_resuelto(idc, t);
        } else {
            self.bandidos_vencidos(t, idc, &d.defensores, d.botin, d.faccion, donde);
        }
    }

    /// Quién gana el saqueo de `objetivo` a `caravanas` (las que son presa) y lo que cuesta a la defensa: el poder del campamento de ese `nivel` frente a la escolta de la caravana suelta (tropa
    /// cedida y mercenarios con la orden de guardarla, no la guarnición de la plaza) o a la columna con sus héroes, más las columnas `unidas` que se sumaron a la defensa en la convocatoria, con **una**
    /// tirada y las bajas del combate (25 % si pierde, 5 % si gana). Una caravana sin tropa que la escolte no tiene con qué medirse: robo directo, sin tirada ni combate (Orden_Publico §8.2, puntos 6 y 10).
    fn decidir_el_saqueo(&mut self, nivel: u8, objetivo: &Saqueado, caravanas: &[u64], unidas: &[u64], t: Instante) -> Decision {
        let cr = self.estado.reglas.economia.combate.clone();
        match *objetivo {
            Saqueado::Suelta(idk) => {
                let origen = self.estado.comercio.caravana(idk).map_or(0, |k| k.origen as u64);
                let faccion = self.estado.asentamientos.get(&origen).map(|a| a.faccion);
                let mut escolta = self.escolta_en_combate(idk);
                let unidos = self.tropa_de_columnas(unidas, t, cr.batalla.capacidad_resto);
                escolta.extend(unidos.escuadras);
                // La participación (Participacion §2): solo da la defensa a los héroes de la escolta cedida, a los mercenarios que la acompañan y a quienes se unieron.
                let mut defensores = self.defensores_de_la_caravana(idk, &escolta);
                defensores.extend(unidos.heroes.iter().copied());
                defensores.sort_unstable();
                defensores.dedup();
                if !escolta.iter().any(Escuadra::con_soldados) {
                    return Decision { gana_el_bandido: true, directo: true, poder_bandido: 0, defensa: 0, bajas: 0, defensores, botin: Botin::Caravana(idk), faccion, avisados: vec![] };
                }
                let a = resolver_acoso(&cr, nivel, Defensa::Escolta(&mut escolta), &mut self.estado.rng);
                self.experiencia_de_bando(t, &mut escolta, &a.bajas_escolta, &unidos.heroes, !a.gana_el_bandido);
                let columnas = self.columnas_de(&escolta);
                self.participacion_de_batalla(t, &[origen], &defensores, &[]);
                self.tras_batalla(t, &Desenlace { atacados: &[Objetivo::Caravana(idk)], atacantes: &[], defensores: &defensores, gana_atacante: a.gana_el_bandido, nivel_bandidos: None });
                self.volcar_escuadras(&escolta);
                self.recomponer_tras_bajas(&columnas, t);
                let avisados = std::mem::take(&mut self.tr.duenos_de_cedidas);
                let bajas = a.bajas_escolta.iter().map(|b| b.antes - b.despues).sum();
                Decision { gana_el_bandido: a.gana_el_bandido, directo: false, poder_bandido: a.poder_bandido, defensa: a.defensa, bajas, defensores, botin: Botin::Caravana(idk), faccion, avisados }
            }
            Saqueado::Columna(columna) => {
                let todas: Vec<u64> = std::iter::once(columna).chain(unidas.iter().copied()).collect();
                let mut tropa = self.tropa_de_columnas(&todas, t, cr.batalla.capacidad_resto);
                let columnas = self.columnas_de(&tropa.escuadras);
                let participantes: Vec<u64> = todas.iter().flat_map(|c| Self::participantes_de(&self.estado.ejercitos[c])).collect();
                let e = resolver_emboscada(&cr, nivel, Bando { escuadras: &mut tropa.escuadras, heroes: &tropa.heroes }, &mut self.estado.rng);
                self.experiencia_de_bando(t, &mut tropa.escuadras, &e.bajas, &tropa.heroes, !e.gana_el_bandido);
                self.volcar_escuadras(&tropa.escuadras);
                self.recomponer_tras_bajas(&columnas, t);
                let origenes: Vec<u64> = caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| k.origen as u64).collect();
                // La participación (Participacion §2): la defensa a los de la columna; las misiones cuentan la batalla.
                self.participacion_de_batalla(t, &origenes, &participantes, &[]);
                self.avance_de_heroes(t, &participantes, "batallas", 1);
                let atacados: Vec<Objetivo> = caravanas.iter().map(|&k| Objetivo::Caravana(k)).collect();
                self.tras_batalla(t, &Desenlace { atacados: &atacados, atacantes: &[], defensores: &participantes, gana_atacante: e.gana_el_bandido, nivel_bandidos: None });
                let faccion = self.estado.ejercitos[&columna].columna.faccion;
                Decision { gana_el_bandido: e.gana_el_bandido, directo: false, poder_bandido: e.poder_bandido, defensa: e.defensa, bajas: caidos(&e.bajas), defensores: tropa.heroes, botin: Botin::Columna(columna), faccion, avisados: vec![] }
            }
        }
    }

    /// Le quita a la caravana `k` el porcentaje de `robo` de su carga (lo robado desaparece) y la protege de todos los campamentos el tiempo que dicen las reglas (Orden_Publico §8.4). Devuelve lo robado.
    fn robar(&mut self, t: Instante, k: u64, robo: Robo) -> Mil {
        let proteccion = self.estado.reglas.economia.datos.orden.saqueo.proteccion;
        let Some(i) = self.estado.comercio.posicion_caravana(k) else { return 0 };
        let c = &mut self.estado.comercio.flota[i];
        let robado = c.perder_fraccion_de_carga(robo.porcentaje);
        c.protegida_hasta = Some(t + proteccion);
        self.tr.tocar(Clase::Caravana, k);
        total(&robado)
    }

    /// El campamento `idc` acaba de resolver un saqueo: de aquí cuenta su intervalo mínimo.
    fn saqueo_resuelto(&mut self, idc: u64, t: Instante) {
        if let Some(b) = self.estado.combate.bandidos.get_mut(&idc) {
            b.ultimo_saqueo = Some(t);
            self.tr.tocar(Clase::Bandidos, idc);
        }
    }

    /// Un campamento que ataca y pierde cae (2026-11-06, pedido del autor), con el premio de haberlo destruido: el botín de cada héroe que lo venció (a la columna que
    /// defendía o a la caravana escoltada, lo que quepa), la experiencia de bandidos de su Facción, el contador de campamentos destruidos y las misiones de bandidos.
    pub(super) fn bandidos_vencidos(&mut self, t: Instante, idc: u64, heroes: &[u64], botin: Botin, faccion: Option<u32>, donde: Punto) {
        let Some((nivel, origen)) = self.estado.combate.bandidos.get(&idc).map(|b| (b.nivel, b.origen)) else { return };
        let (recursos, monedas) = self.botin_de_los_heroes(heroes.iter().copied(), origen, nivel, t);
        let cogido = match botin {
            Botin::Columna(c) => self.cargar_botin_en(c, &recursos),
            Botin::Caravana(k) => self.cargar_botin_en_caravana(k, &recursos),
        };
        self.destruir_bandidos(idc, t);
        self.experiencia_de_bandidos(t, faccion);
        self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::BandidosCampamentosDestruidos));
        self.avance_de_heroes(t, heroes, "bandidos", 1);
        if let Some(f) = faccion {
            self.avance(t, Dueno::Faccion(f), "bandidos", 1);
        }
        let ejercitos = match botin {
            Botin::Columna(c) => vec![c],
            Botin::Caravana(_) => vec![],
        };
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("bandidos.campamento_vencido"), en: t, ejercitos, asentamientos: vec![], punto: Some(donde), datos: [("campamento", idc as i64), ("nivel", nivel as i64)].into_iter().chain(datos_del_botin(&cogido, monedas)).collect(), ..Default::default() });
    }

    /// El botín de unos bandidos vencidos en la caravana que los venció con su escolta: lo que quepa en su capacidad.
    fn cargar_botin_en_caravana(&mut self, k: u64, botin: &Mercancia) -> Mercancia {
        let flota = self.estado.reglas.economia.comercio.flota.clone();
        let Some(i) = self.estado.comercio.posicion_caravana(k) else { return Mercancia::new() };
        let c = &mut self.estado.comercio.flota[i];
        let capacidad = c.capacidad(&flota);
        let cogido = combate::botin::cargar_botin(&mut c.contenido, botin, capacidad);
        self.tr.tocar(Clase::Caravana, k);
        cogido
    }

    /// El campamento `idc` acosa con una tirada con números a la Caravana de Fundación `x` que vuelve sola (paridad con el TypeScript, P2): se defiende con los carreteros
    /// (`defensaBaseCaravana`: no lleva escolta). Si gana el bandido se la llevan entera, como en una disputa ([`Nucleo::caer_fundacion`]). La que va adjunta a una columna cae o se
    /// salva con la emboscada de la columna ([`Nucleo::emboscar_columna`]).
    fn acosar_fundacion(&mut self, idc: u64, x: u64, t: Instante) {
        let (Some(b), Some(k)) = (self.estado.combate.bandidos.get(&idc), self.estado.fundacion.caravanas.get(&x)) else { return };
        let (nivel, origen, de_bandidos) = (b.nivel, k.origen, b.origen);
        let SituacionFundacion::Retornando(_) = k.situacion else { return };
        let donde = k.posicion_en(t);
        if !self.es_presa_de_bandidos(de_bandidos, EstadoCaravana::Retornando, donde) || self.robo_de(idc, t).is_none() {
            return;
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let acoso = resolver_acoso(&cr, nivel, Defensa::Base, &mut self.estado.rng);
        let plazas = match origen {
            OrigenFundacion::Plaza(a) if self.estado.asentamientos.contains_key(&a) => vec![a],
            _ => vec![],
        };
        let datos = vec![("campamento", idc as i64), ("caravana", x as i64), ("poderBandido", acoso.poder_bandido), ("defensa", acoso.defensa), ("bajasEscolta", 0)];
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(if acoso.gana_el_bandido { "bandidos.caravana_interceptada" } else { "bandidos.caravana_escapa" }), en: t, ejercitos: vec![], asentamientos: plazas, punto: Some(donde), datos, ..Default::default() });
        if acoso.gana_el_bandido {
            self.contar(t, tecnologia::contador::Delta::uno(tecnologia::Contador::CaravanasDestruidasOCapturadas));
            self.caer_fundacion(t, x, combate::caravana::Modalidad::Disputa);
        }
        self.saqueo_resuelto(idc, t);
    }

    // ───────────────────────────── La orden de administración ─────────────────────────────

    /// `colocarBandidos` (escenarios y pruebas): un campamento de ese nivel, fuera de toda zona y de la protección de un campamento de mercenarios, donde no
    /// aparecen bandidos de verdad.
    pub(super) fn colocar_bandidos(&mut self, t: Instante, posicion: Punto, nivel: u8) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        if !(1..=3).contains(&nivel) {
            return Err(Respuesta::rechazo(rechazos::BANDIDOS_NIVEL_INVALIDO, "el nivel de un campamento de bandidos va de 1 a 3", v));
        }
        if self.zona_en(posicion, None) != Zona::Ninguna || self.en_proteccion_de_campamento(posicion) {
            return Err(Respuesta::rechazo(rechazos::BANDIDOS_SOBRE_UNA_ZONA, "los bandidos no actúan dentro de una zona de influencia ni junto a un campamento de mercenarios", v));
        }
        let id = self.poner_bandidos(posicion, nivel, OrigenBandidos::Admin, None, t);
        self.aparecio(id, t, vec![]);
        Ok(vec![id])
    }
}

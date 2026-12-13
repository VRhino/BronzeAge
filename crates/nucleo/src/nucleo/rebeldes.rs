//! La ocupación rebelde de un pueblo o una atalaya (Orden_Publico §10): el intento de ocupación y, en la estructura ocupada, la lucha contra los rebeldes («Recuperar» y el ataque de un enemigo).
//!
//! # El intento (decisión 11 del autor, 2026-12-13)
//! Defienden la guarnición de serie, la de jugadores (sin su héroe) y los héroes de dentro. Sin nadie en pie, la ocupación sale directa. Con tropas de jugadores o héroes dentro y servidores de batalla,
//! empieza una convocatoria de 30 s, la de un asedio, con una batalla de contexto `IntentoOcupacion` ([`Nucleo::apertura_de_intento`]) que reserva la estructura: lo oyen los héroes de la Facción dueña
//! (`orden.ocupacion_convocada`) y los de dentro, de ella o de sus aliadas, se unen con `UnirseABatalla`. Sin servidores, o con solo la guarnición de serie, se decide al instante con **una** tirada del
//! poder fijo de los rebeldes (`ORDEN_PUBLICO.rebeldes.poder`, por gravedad, con la tirada de ±15 % de los bandidos) contra la defensa, con las bajas fijas de 25 % el que pierde y 5 % el que gana. Si se agota el
//! tiempo de la batalla gana el defensor. Si ganan los rebeldes la estructura queda ocupada, los héroes de dentro salen a la puerta y las tropas de jugadores vuelven a su campamento con sus bajas;
//! si no, solo hay bajas. Siempre da solo experiencia ([`super::batallas::paga_solo_experiencia`]).
//!
//! # La lucha contra los rebeldes (decisiones 3 a 8 del autor, 2026-12-13)
//! Defienden los rebeldes con el poder fijo de su gravedad (la tabla de [`asentamiento::orden::ReglasOrden::poder_rebelde`] con la tirada de ±15 %), sin héroes ni escuadras. La lanza un héroe de la Facción dueña con
//! «Recuperar» ([`Nucleo::recuperar_estructura`]: convocatoria de 30 s a la que se unen como atacantes héroes de la dueña y sus aliadas, y que cancela quien la lanzó) o la abre un enemigo de la dueña al atacar la estructura
//! ocupada ([`Nucleo::atacar_ocupada`]: como un ataque a un pueblo, sin convocatoria). Con servidores de batalla se juega en Unity, y si se agota el tiempo ganan los rebeldes; sin ellos, o sin héroes con quien jugarla,
//! se decide con **una** tirada contra los atacantes, con las bajas fijas de 25 % el que pierde y 5 % el que gana. Los héroes que pierden no quedan heridos. Si vencen los atacantes la estructura se libera y vuelve a su
//! dueña, sin saqueo ni destrucción; si no, sigue ocupada. Solo da experiencia.
//!
//! # La retoma de una plaza tomada (Orden_Publico §11.4)
//! «Retomar» es `recuperarEstructura` con una plaza tomada de la Facción del héroe y su ejército a la puerta: batalla de contexto `Retoma` con convocatoria de 30 s y capacidad y duración de asedio. Defienden los rebeldes
//! con el poder `plaza_por_nivel` × el nivel fijado al quedar tomada (la muralla no cuenta). Si vencen los atacantes la plaza se retoma ([`Nucleo::retomar_plaza`]); si no sigue tomada. Solo da experiencia.

use super::combates::DefensoresDeDentro;
use super::contratos::puerta::Desenlace;
use super::dentro::MOTIVO_OCUPADO;
use super::*;
use asentamiento::avanzadas::Etapa;
use asentamiento::orden::Incidente;
use crate::comando::ObjetivoAtaque;
use crate::estado_militar::Relacion;
use super::incidentes::causa;
use combate::bandidos::{resolver_ataque_fijo, resolver_contra_poder_fijo};
use combate::ciclo::{Batalla, Contexto, EstructuraOcupable};
use combate::resolucion::Bando;
use militar::escuadra::Escuadra;
use militar::presencia::Ubicacion;

/// Una estructura de una plaza que pueden ocupar los rebeldes: un pueblo (extractor o aldea) o una avanzada (solo la atalaya).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Estructura {
    Pueblo(u64),
    Avanzada(u64),
}

/// Una estructura ocupada tal como se lucha contra sus rebeldes: lo fijado al ocuparla y lo que tiene ahora.
struct Ocupada {
    madre: u64,
    estructura: EstructuraOcupable,
    nivel: u32,
    nivel_plaza: u32,
    gravedad: u8,
    punto: Punto,
    /// El radio de lo que ocupa en el mapa, para medir el alcance.
    huella: Mil,
}

/// Lo que se recupera con `recuperarEstructura`: una estructura ocupada o, con el nivel que tenía al quedar tomada, una plaza tomada.
enum Destino {
    Estructura(Estructura, Ocupada),
    Plaza(u32),
}

/// La estructura como la entiende un incidente.
fn estructura_de(o: EstructuraOcupable) -> Estructura {
    match o {
        EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => Estructura::Pueblo(x),
        EstructuraOcupable::Atalaya(x) => Estructura::Avanzada(x),
    }
}

/// Quién defiende la estructura: su guarnición de serie, la de jugadores y los héroes de dentro con las escuadras con las que luchan.
struct Defensa {
    serie: Vec<Escuadra>,
    jugadores: Vec<Escuadra>,
    dentro: DefensoresDeDentro,
}

impl Defensa {
    /// ¿Hay alguien en pie que defienda?
    fn hay_alguien(&self) -> bool {
        self.serie.iter().chain(&self.jugadores).any(Escuadra::con_soldados) || !self.dentro.tropa.heroes.is_empty()
    }

    /// ¿Hay algo más que la guarnición de serie: tropas de jugadores o héroes? Es lo que abre una convocatoria.
    fn hay_jugadores_o_heroes(&self) -> bool {
        self.jugadores.iter().any(Escuadra::con_soldados) || !self.dentro.tropa.heroes.is_empty()
    }
}

impl Nucleo {
    /// Los rebeldes intentan ocupar `estructura`, de la plaza `plaza`, con la `gravedad` (1 a 4) del orden de la plaza en este instante.
    pub(super) fn intentar_ocupacion(&mut self, plaza: u64, estructura: Estructura, gravedad: u8, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (faccion, nivel_plaza) = (a.faccion, a.economia.nivel);
        let Some((ocupable, nivel, punto)) = self.ocupable(plaza, estructura) else { return };
        // Una estructura que ya está en una batalla (un saqueo, otro intento) no se toca: otra cosa no empieza sobre ella.
        if self.en_batalla(ocupable) {
            return;
        }
        let defensa = self.defensa_de(ocupable, faccion, true, t);
        if !defensa.hay_alguien() {
            return self.concluir_intento(t, ocupable, gravedad, true);
        }
        if !(self.estado.reglas.batallas_en_unity && defensa.hay_jugadores_o_heroes()) {
            let gana = self.pelear_intento(t, ocupable, gravedad, defensa);
            return self.concluir_intento(t, ocupable, gravedad, gana);
        }
        let ap = self.apertura_de_intento(t, ocupable, nivel, nivel_plaza, gravedad, faccion, punto);
        let batalla = self.abrir_batalla(t, ap);
        let empieza = self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t);
        let mut datos = vec![("plaza", plaza as i64), ("batalla", batalla as i64), ("empiezaEn", empieza)];
        datos.extend(datos_de_estructura(ocupable, gravedad));
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("orden.ocupacion_convocada"), en: t, asentamientos: vec![plaza], punto: Some(punto), datos, facciones: vec![faccion], ..Default::default() });
    }

    /// El intento de la batalla `b`, sin resultado de Unity ni héroes que se unieran (no se abrió partida): lo deciden los números con la guarnición. Devuelve si ganan los rebeldes.
    pub(super) fn intento_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Contexto::IntentoOcupacion { estructura, gravedad, .. } = b.ticket.contexto else { unreachable!("solo un intento de ocupación") };
        let Some(faccion) = self.madre_de_ocupable(estructura).and_then(|m| self.estado.asentamientos.get(&m)).map(|a| a.faccion) else { return false };
        let defensa = self.defensa_de(estructura, faccion, false, t);
        let gana = !defensa.hay_alguien() || self.pelear_intento(t, estructura, gravedad, defensa);
        self.concluir_intento(t, estructura, gravedad, gana);
        gana
    }

    /// El intento de la batalla `b` ya decidido por el resultado de Unity (con las bajas y la experiencia puestas por su cierre) o por agotarse el tiempo, que gana el defensor.
    pub(super) fn cerrar_intento(&mut self, t: Instante, b: &Batalla, gana_el_rebelde: bool) {
        let Contexto::IntentoOcupacion { estructura, gravedad, .. } = b.ticket.contexto else { unreachable!("solo un intento de ocupación") };
        self.concluir_intento(t, estructura, gravedad, gana_el_rebelde);
    }

    /// La estructura ocupada de ahora, con lo fijado al ocuparla; `None` si no existe, no es de una plaza o no está ocupada.
    fn ocupada(&self, e: Estructura) -> Option<Ocupada> {
        match e {
            Estructura::Pueblo(id) => {
                let (madre, p) = self.pueblo(id)?;
                let Some(Incidente::Ocupacion { gravedad, nivel_plaza, .. }) = p.incidente else { return None };
                let estructura = if p.es_aldea() { EstructuraOcupable::Aldea(id) } else { EstructuraOcupable::Extractor(id) };
                Some(Ocupada { madre, estructura, nivel: p.nivel, nivel_plaza, gravedad, punto: self.posicion_de_pueblo(id)?, huella: self.radio_de_pueblo(p) })
            }
            Estructura::Avanzada(id) => {
                let (madre, v) = self.avanzada(id)?;
                let Some(Incidente::Ocupacion { gravedad, nivel_plaza, .. }) = v.incidente else { return None };
                let huella = self.estado.reglas.economia.datos.tamanos.avanzada(v.etapa.indice() as u32 + 1);
                Some(Ocupada { madre: madre?, estructura: EstructuraOcupable::Atalaya(id), nivel: 1, nivel_plaza, gravedad, punto: v.posicion, huella })
            }
        }
    }

    /// La estructura como se juega, con su nivel y su puerta; `None` si no existe, no es de `plaza` o no es un pueblo activo o una atalaya operativa.
    fn ocupable(&self, plaza: u64, estructura: Estructura) -> Option<(EstructuraOcupable, u32, Punto)> {
        let e = &self.estado.asentamientos.get(&plaza)?.economia;
        match estructura {
            Estructura::Pueblo(id) => {
                let p = e.pueblos.iter().find(|p| p.id == id && p.activo())?;
                Some((if p.es_aldea() { EstructuraOcupable::Aldea(id) } else { EstructuraOcupable::Extractor(id) }, p.nivel, self.posicion_de_pueblo(id)?))
            }
            Estructura::Avanzada(id) => {
                let v = e.avanzadas.iter().find(|v| v.id == id && v.operativa() && v.etapa == Etapa::Atalaya)?;
                Some((EstructuraOcupable::Atalaya(id), 1, v.posicion))
            }
        }
    }

    /// La plaza madre de la estructura.
    fn madre_de_ocupable(&self, o: EstructuraOcupable) -> Option<u64> {
        match o {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => self.pueblo(x).map(|(m, _)| m),
            EstructuraOcupable::Atalaya(x) => self.avanzada(x).and_then(|(m, _)| m),
        }
    }

    fn en_batalla(&self, o: EstructuraOcupable) -> bool {
        let b = self.bloqueos();
        match o {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => b.pueblos.contains(&x),
            EstructuraOcupable::Atalaya(x) => b.avanzadas.contains(&x),
        }
    }

    /// Quién defiende la estructura ahora; `con_heroes`: si cuentan los héroes de dentro (los que se unieron a una batalla ya no están en el cálculo).
    fn defensa_de(&mut self, o: EstructuraOcupable, faccion: u32, con_heroes: bool, t: Instante) -> Defensa {
        let cupo = if con_heroes { self.estado.reglas.economia.combate.batalla.capacidad_resto } else { 0 };
        let (serie, jugadores, lugar) = match o {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => {
                self.asegurar_guarnicion_de_pueblo(x, t);
                (vec![self.estado.combate.guarniciones[&x].escuadra.clone()], self.guarnicion_de_jugadores_de_pueblo(x), Ubicacion::Pueblo(x))
            }
            EstructuraOcupable::Atalaya(x) => {
                self.asegurar_guarnicion(x, Etapa::Atalaya, t);
                (self.guarnicion_de_serie_de_avanzada(x).to_vec(), self.guarnicion_de_jugadores_de_avanzada(x), Ubicacion::Avanzada(x))
            }
        };
        let jugadores = jugadores.into_iter().filter(|s| s.con_soldados()).cloned().collect();
        Defensa { serie, jugadores, dentro: self.defensores_de_dentro(lugar, faccion, None, cupo, t) }
    }

    /// El combate con números: una tirada del poder de los rebeldes contra la defensa, con las bajas fijas, la experiencia de quien defendió y las guarniciones guardadas. Devuelve si ganan los rebeldes.
    fn pelear_intento(&mut self, t: Instante, o: EstructuraOcupable, gravedad: u8, d: Defensa) -> bool {
        let cr = self.estado.reglas.economia.combate.clone();
        let poder = self.estado.reglas.economia.datos.orden.poder_rebelde(matches!(o, EstructuraOcupable::Atalaya(_)), gravedad);
        let (n, heroes) = (d.serie.len(), d.dentro.tropa.heroes.clone());
        let columnas = self.columnas_de(&d.dentro.tropa.escuadras);
        let mut escuadras = [d.serie, d.jugadores, d.dentro.tropa.escuadras].concat();
        let e = resolver_ataque_fijo(&cr, poder, Bando { escuadras: &mut escuadras, heroes: &heroes }, &mut self.estado.rng);
        self.solo_experiencia_de_bando(t, &mut escuadras, &e.bajas, &heroes, !e.gana_el_bandido);
        self.volcar_escuadras(&escuadras[n..]);
        match o {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => self.guardar_guarnicion(x, escuadras[0].clone(), t),
            EstructuraOcupable::Atalaya(x) => self.guardar_guarnicion_de_avanzada(x, escuadras[..n].to_vec(), t),
        }
        self.recomponer_tras_bajas(&columnas, t);
        if !heroes.is_empty() {
            self.tras_batalla(t, &Desenlace { atacados: &[], atacantes: &[], defensores: &heroes, gana_atacante: e.gana_el_bandido, nivel_bandidos: None });
        }
        e.gana_el_bandido
    }

    /// Lo que pasa al decidirse un intento: ocupada si ganan los rebeldes, rechazado si no.
    fn concluir_intento(&mut self, t: Instante, o: EstructuraOcupable, gravedad: u8, gana_el_rebelde: bool) {
        if gana_el_rebelde {
            return self.ocupar(t, o, gravedad);
        }
        if let Some(madre) = self.madre_de_ocupable(o) {
            let mut datos = vec![("plaza", madre as i64)];
            datos.extend(datos_de_estructura(o, gravedad));
            self.emitir_propio(t, "orden.ocupacion_rechazada", vec![madre], datos);
        }
    }

    /// La estructura queda ocupada con la gravedad fijada y el nivel de su plaza de ahora. Los héroes de dentro salen a la puerta y las tropas de jugadores vuelven a su campamento con sus bajas.
    /// No hace nada si la estructura ya no puede ocuparse (desapareció, está en obra o ya tiene un incidente).
    fn ocupar(&mut self, t: Instante, o: EstructuraOcupable, gravedad: u8) {
        let Some(madre) = self.madre_de_ocupable(o) else { return };
        let Some(a) = self.estado.asentamientos.get_mut(&madre) else { return };
        let incidente = Some(Incidente::Ocupacion { desde: t, gravedad, nivel_plaza: a.economia.nivel });
        let (lugar, puerta) = match o {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => {
                let Some(p) = a.economia.pueblos.iter_mut().find(|p| p.id == x && p.activo() && p.incidente.is_none()) else { return };
                p.incidente = incidente;
                self.tr.tocar(Clase::Pueblo, x);
                self.liberar_guarnicion_de_pueblo(x, |_| true);
                (Ubicacion::Pueblo(x), self.posicion_de_pueblo(x))
            }
            EstructuraOcupable::Atalaya(x) => {
                let Some(v) = a.economia.avanzadas.iter_mut().find(|v| v.id == x && v.operativa() && v.incidente.is_none()) else { return };
                v.incidente = incidente;
                let puerta = v.posicion;
                self.tr.tocar(Clase::Avanzada, x);
                self.liberar_guarnicion_de_jugadores(x, false);
                (Ubicacion::Avanzada(x), Some(puerta))
            }
        };
        self.tr.tocar(Clase::Asentamiento, madre);
        if let Some(puerta) = puerta {
            self.vaciar_lugar(t, lugar, puerta, madre, MOTIVO_OCUPADO);
        }
        let mut datos = vec![("plaza", madre as i64)];
        datos.extend(datos_de_estructura(o, gravedad));
        self.emitir_propio(t, "orden.ocupacion", vec![madre], datos);
    }
}

impl Nucleo {
    /// `recuperarEstructura` (decisiones 6, 7 y 8): un héroe sano de la Facción dueña, con su ejército junto a la estructura ocupada y no reservada por otra batalla, abre la convocatoria de 30 s de la lucha contra los
    /// rebeldes (`orden.recuperacion_convocada`). Sale por la convocatoria aunque no haya servidores de batalla: ahí se decide con números al acabar. Todo se comprueba antes de tocar nada.
    pub(super) fn recuperar_estructura(&mut self, t: Instante, p: &Peticion, heroe: u64, objetivo: ObjetivoAtaque) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        // `Err(plaza)`: «Retomar» una plaza tomada (Orden_Publico §11.4), con las mismas reglas que recuperar una estructura.
        let meta = match objetivo {
            ObjetivoAtaque::Pueblo(x) => Ok(Estructura::Pueblo(x)),
            ObjetivoAtaque::Avanzada(x) => Ok(Estructura::Avanzada(x)),
            ObjetivoAtaque::Asentamiento(x) => Err(x),
            _ => return Err(rechazo(rechazos::ORDEN_FORMA_INVALIDA, "solo se recupera un pueblo o una atalaya, o se retoma una plaza")),
        };
        let (id, e) = self.columna_a_bordo(heroe)?;
        if e.en_batalla {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla"));
        }
        if e.columna.es_formacion() {
            return Err(rechazo(rechazos::COLUMNA_EN_FORMACION, "una formación no se mueve ni combate: espera a ser un ejército"));
        }
        if self.heroe(heroe).is_some_and(|h| h.heroe.esta_herido(t)) {
            return Err(rechazo(rechazos::HEROE_HERIDO, "estás herido: no puedes entrar en batalla"));
        }
        let (madre, faccion, punto, huella, destino) = match meta {
            Ok(estructura) => {
                let o = self.ocupada(estructura).ok_or_else(|| rechazo(rechazos::ORDEN_NO_OCUPADA, "esa estructura no está ocupada por los rebeldes"))?;
                // Las ocupaciones de una plaza tomada quedan congeladas: se liberan al retomarla, no una a una (Orden_Publico §11.4).
                self.rechazar_si_tomada(p, o.madre)?;
                (o.madre, self.estado.asentamientos[&o.madre].faccion, o.punto, o.huella, Destino::Estructura(estructura, o))
            }
            Err(plaza) => {
                let a = self.plaza_o_rechazo(plaza)?;
                let tomada = a.economia.tomada.ok_or_else(|| rechazo(rechazos::ORDEN_NO_TOMADA, "esa plaza no está tomada por los rebeldes"))?;
                (plaza, a.faccion, a.posicion, self.radio_de_plaza(a), Destino::Plaza(tomada.nivel_reservado))
            }
        };
        let Some(yo) = e.columna.faccion else { return Err(rechazo(rechazos::COMBATE_SIN_FACCION, "una columna sin Facción no recupera nada")) };
        if yo != faccion {
            return Err(rechazo(rechazos::ORDEN_NO_ES_TUYA, "solo la Facción dueña recupera su estructura"));
        }
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército recupera una estructura"));
        }
        // `implicados()` no mira la plaza: se comprueba aquí, como en `atacar_plaza`.
        let en_batalla = match &destino {
            Destino::Estructura(_, o) => self.en_batalla(o.estructura),
            Destino::Plaza(_) => self.bloqueos().asentamientos.contains(&(madre as u32)),
        };
        if en_batalla {
            return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "ese lugar ya está en una batalla"));
        }
        self.comprobar_agresion(e, t, punto, huella, None, false)?;
        let cr = self.estado.reglas.economia.combate.clone();
        if !self.tropa_de_columna(id, t, cr.batalla.capacidad_resto).escuadras.iter().any(Escuadra::con_soldados) {
            return Err(rechazo(rechazos::COMBATE_SIN_ATACANTES, "sin soldados no hay con quién combatir: un héroe solo no recupera una estructura"));
        }
        let ap = match &destino {
            Destino::Estructura(_, o) => self.apertura_contra_rebeldes(t, heroe, id, o.estructura, o.nivel, o.nivel_plaza, o.gravedad, o.punto, true),
            Destino::Plaza(nivel_reservado) => self.apertura_de_retoma(t, heroe, id, madre, *nivel_reservado, punto),
        };
        let batalla = self.abrir_batalla(t, ap);
        let empieza = self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t);
        // Los oyen los héroes de la Facción dueña y los de sus aliadas, que son quienes pueden unirse.
        let facciones = self.faccion_y_aliadas(faccion);
        let mut datos = vec![("plaza", madre as i64), ("batalla", batalla as i64), ("empiezaEn", empieza), ("heroe", heroe as i64)];
        let codigo = match destino {
            Destino::Estructura(estructura, _) => {
                datos.extend(self.datos_de_estructura_propia(madre, estructura));
                "orden.recuperacion_convocada"
            }
            Destino::Plaza(_) => "orden.retoma_convocada",
        };
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, asentamientos: vec![madre], punto: Some(punto), datos, facciones, ..Default::default() });
        Ok(vec![])
    }

    /// Un enemigo de la dueña ataca la estructura ocupada `estructura` con la columna `columna` (decisión 5), tras las comprobaciones de agresión de siempre: no la saquea ni la destruye, lucha contra los rebeldes
    /// (`recuperacion` falsa), con servidores de batalla en Unity y sin ellos con números al instante. Si vence, la estructura solo se libera y vuelve a su dueña.
    pub(super) fn atacar_ocupada(&mut self, t: Instante, heroe: u64, columna: u64, estructura: Estructura, guerra: Option<(u32, u32)>) {
        let Some(o) = self.ocupada(estructura) else { return };
        if self.estado.reglas.batallas_en_unity {
            let ap = self.apertura_contra_rebeldes(t, heroe, columna, o.estructura, o.nivel, o.nivel_plaza, o.gravedad, o.punto, false);
            return self.abrir_batalla_de_ataque(t, ap, guerra);
        }
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        let gana = self.pelear_contra_rebeldes(t, &[columna], o.estructura, o.gravedad);
        self.concluir_contra_rebeldes(t, o.estructura, false, gana);
    }

    /// La batalla `b` contra los rebeldes, sin resultado de Unity ni héroes que la jueguen: la deciden los números con las columnas que atacan. Devuelve si vencen los atacantes.
    pub(super) fn contra_rebeldes_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Contexto::ContraRebeldes { estructura, gravedad, recuperacion, .. } = b.ticket.contexto else { unreachable!("solo la lucha contra los rebeldes") };
        let columnas: Vec<u64> = b.bloqueo.ejercitos.iter().copied().filter(|c| self.estado.ejercitos.contains_key(c)).collect();
        let gana = self.pelear_contra_rebeldes(t, &columnas, estructura, gravedad);
        self.concluir_contra_rebeldes(t, estructura, recuperacion, gana);
        gana
    }

    /// La batalla `b` contra los rebeldes ya decidida por el resultado de Unity (con las bajas y la experiencia puestas por su cierre) o por agotarse el tiempo, que gana el defensor.
    pub(super) fn cerrar_contra_rebeldes(&mut self, t: Instante, b: &Batalla, gana_el_atacante: bool) {
        let Contexto::ContraRebeldes { estructura, recuperacion, .. } = b.ticket.contexto else { unreachable!("solo la lucha contra los rebeldes") };
        self.concluir_contra_rebeldes(t, estructura, recuperacion, gana_el_atacante);
    }

    /// El combate con números de las `columnas` contra el poder fijo de los rebeldes de esa `gravedad`: una tirada, las bajas fijas, la experiencia y las columnas recompuestas; los héroes que pierden no quedan heridos.
    /// Devuelve si vencen los atacantes.
    fn pelear_contra_rebeldes(&mut self, t: Instante, columnas: &[u64], o: EstructuraOcupable, gravedad: u8) -> bool {
        let poder = self.estado.reglas.economia.datos.orden.poder_rebelde(matches!(o, EstructuraOcupable::Atalaya(_)), gravedad);
        let capacidad = self.estado.reglas.economia.combate.batalla.capacidad_resto;
        self.pelear_contra_poder_fijo(t, columnas, poder, capacidad)
    }

    /// La retoma con números: [`Self::pelear_contra_poder_fijo`] con el poder de los rebeldes de la plaza, `plaza_por_nivel` por el nivel fijado al quedar tomada (la muralla no cuenta) y la capacidad de un asedio.
    fn pelear_retoma(&mut self, t: Instante, columnas: &[u64], nivel_plaza: u32) -> bool {
        let poder = self.estado.reglas.economia.datos.orden.rebeldes.plaza_por_nivel * Mil::from(nivel_plaza);
        let capacidad = self.estado.reglas.economia.combate.batalla.capacidad_asedio;
        self.pelear_contra_poder_fijo(t, columnas, poder, capacidad)
    }

    /// El combate con números de las `columnas` contra un `poder` fijo: una tirada, las bajas fijas, la experiencia y las columnas recompuestas; los héroes que pierden no quedan heridos. Devuelve si vencen los atacantes.
    fn pelear_contra_poder_fijo(&mut self, t: Instante, columnas: &[u64], poder: Mil, capacidad: usize) -> bool {
        let cr = self.estado.reglas.economia.combate.clone();
        let mut tropa = self.tropa_de_columnas(columnas, t, capacidad);
        let participantes: Vec<u64> = columnas.iter().flat_map(|c| Self::participantes_de(&self.estado.ejercitos[c])).collect();
        let reagrupar = self.columnas_de(&tropa.escuadras);
        let Ok(a) = resolver_contra_poder_fijo(&cr, Bando { escuadras: &mut tropa.escuadras, heroes: &tropa.heroes }, poder, &mut self.estado.rng) else { return false };
        self.solo_experiencia_de_bando(t, &mut tropa.escuadras, &a.bajas, &tropa.heroes, a.gana_el_atacante);
        self.volcar_escuadras(&tropa.escuadras);
        self.recomponer_tras_bajas(&reagrupar, t);
        self.tras_batalla(t, &Desenlace { atacados: &[], atacantes: &participantes, defensores: &[], gana_atacante: a.gana_el_atacante, nivel_bandidos: None });
        a.gana_el_atacante
    }

    /// La retoma `b` sin resultado de Unity ni héroes que la jueguen: la deciden los números con las columnas que atacan. Devuelve si vencen los atacantes.
    pub(super) fn retoma_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Contexto::Retoma { nivel_plaza, .. } = b.ticket.contexto else { unreachable!("solo la retoma") };
        let columnas: Vec<u64> = b.bloqueo.ejercitos.iter().copied().filter(|c| self.estado.ejercitos.contains_key(c)).collect();
        let gana = self.pelear_retoma(t, &columnas, nivel_plaza);
        self.cerrar_retoma(t, b, gana);
        gana
    }

    /// Lo que pasa al decidirse la retoma `b` (con números, por el resultado de Unity con las bajas ya puestas, o por agotarse el tiempo, que gana el defensor): si vencen los atacantes la plaza deja de estar tomada; si no
    /// sigue tomada (`orden.retoma_fallida`) y se puede repetir enseguida.
    pub(super) fn cerrar_retoma(&mut self, t: Instante, b: &Batalla, gana_el_atacante: bool) {
        let Contexto::Retoma { asentamiento, .. } = b.ticket.contexto else { unreachable!("solo la retoma") };
        let plaza = u64::from(asentamiento);
        if gana_el_atacante {
            self.retomar_plaza(t, plaza);
        } else {
            self.emitir_propio(t, "orden.retoma_fallida", vec![plaza], vec![("plaza", plaza as i64)]);
        }
    }

    /// Lo que pasa al decidirse la lucha contra los rebeldes: si vencen los atacantes la estructura se libera y vuelve a su dueña (`orden.liberada`, causa batalla); si no sigue ocupada, y si era una recuperación se
    /// avisa de que falló.
    fn concluir_contra_rebeldes(&mut self, t: Instante, o: EstructuraOcupable, recuperacion: bool, gana_el_atacante: bool) {
        let Some(madre) = self.madre_de_ocupable(o) else { return };
        if gana_el_atacante {
            self.terminar_incidente(madre, estructura_de(o), causa::BATALLA, t);
            self.sincronizar_incidentes(madre, t);
        } else if recuperacion {
            let mut datos = vec![("plaza", madre as i64)];
            datos.extend(self.datos_de_estructura_propia(madre, estructura_de(o)));
            self.emitir_propio(t, "orden.recuperacion_fallida", vec![madre], datos);
        }
    }
}

/// El pueblo o la avanzada, su tipo (0 extractor, 1 aldea, 2 atalaya) y la gravedad: lo que cuentan los hechos del intento.
fn datos_de_estructura(o: EstructuraOcupable, gravedad: u8) -> Vec<(&'static str, i64)> {
    let (lugar, id, tipo) = match o {
        EstructuraOcupable::Extractor(x) => ("pueblo", x, 0),
        EstructuraOcupable::Aldea(x) => ("pueblo", x, 1),
        EstructuraOcupable::Atalaya(x) => ("avanzada", x, 2),
    };
    vec![(lugar, id as i64), ("tipo", tipo), ("gravedad", i64::from(gravedad))]
}

#[cfg(test)]
mod pruebas;

impl Nucleo {
    /// La Facción y las aliadas o vasallas suyas: las que oyen una convocatoria contra los rebeldes, porque son quienes pueden unirse.
    pub(super) fn faccion_y_aliadas(&self, faccion: u32) -> Vec<u32> {
        self.estado.politica.facciones.iter().map(|f| f.id).filter(|&f| f == faccion || matches!(self.estado.relacion(f, faccion), Some(Relacion::Alianza | Relacion::Vasallaje))).collect()
    }

    /// El pueblo o la avanzada de un hecho del orden de la plaza y su tipo (0 extractor, 1 aldea, 2 atalaya), como en los hechos del intento.
    pub(super) fn datos_de_estructura_propia(&self, plaza: u64, e: Estructura) -> [(&'static str, i64); 2] {
        match e {
            Estructura::Pueblo(x) => {
                let aldea = self.estado.asentamientos.get(&plaza).and_then(|a| a.economia.pueblos.iter().find(|p| p.id == x)).is_some_and(|p| p.es_aldea());
                [("pueblo", x as i64), ("tipo", i64::from(aldea))]
            }
            Estructura::Avanzada(x) => [("avanzada", x as i64), ("tipo", 2)],
        }
    }
}

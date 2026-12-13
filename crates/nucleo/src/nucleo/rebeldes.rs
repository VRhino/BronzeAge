//! La ocupación rebelde de un pueblo o una atalaya (Orden_Publico §10): el intento de ocupación y, en la estructura ocupada, la lucha contra los rebeldes.
//!
//! # El intento (decisión 11 del autor, 2026-12-13)
//! Defienden la guarnición de serie, la de jugadores (sin su héroe) y los héroes de dentro. Sin nadie en pie, la ocupación sale directa. Con tropas de jugadores o héroes dentro y servidores de batalla,
//! empieza una convocatoria de 30 s, la de un asedio, con una batalla de contexto `IntentoOcupacion` ([`Nucleo::apertura_de_intento`]) que reserva la estructura: lo oyen los héroes de la Facción dueña
//! (`orden.ocupacion_convocada`) y los de dentro, de ella o de sus aliadas, se unen con `UnirseABatalla`. Sin servidores, o con solo la guarnición de serie, se decide al instante con **una** tirada del
//! poder fijo de los rebeldes (`ORDEN_PUBLICO.rebeldes.poder`, por gravedad, con la tirada de ±15 % de los bandidos) contra la defensa, con las bajas fijas de 25 % el que pierde y 5 % el que gana. Si se agota el
//! tiempo de la batalla gana el defensor. Si ganan los rebeldes la estructura queda ocupada, los héroes de dentro salen a la puerta y las tropas de jugadores vuelven a su campamento con sus bajas;
//! si no, solo hay bajas. Siempre da solo experiencia ([`super::batallas::paga_solo_experiencia`]).

use super::combates::DefensoresDeDentro;
use super::contratos::puerta::Desenlace;
use super::dentro::MOTIVO_OCUPADO;
use super::*;
use asentamiento::avanzadas::Etapa;
use asentamiento::orden::Incidente;
use combate::bandidos::resolver_ataque_fijo;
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

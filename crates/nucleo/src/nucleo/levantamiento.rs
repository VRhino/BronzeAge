//! El levantamiento popular de una plaza (Orden_Publico §11): cuándo se convoca, cuándo se cancela, la batalla y su resultado.
//!
//! # Plazos (decisiones del autor y del orquestador, 2026-12-13)
//! Sin citas en la cola: todo lo mira el paso de minuto de la plaza ([`Nucleo::sincronizar_levantamiento`]) con [`PlazosDeLevantamiento`]. Con el efectivo en el fondo de la escala (`colapso`)
//! empieza un contador de `colapsoMinutos` (`convoca_en`) que se borra si el orden sale del fondo antes de convocar. Cumplido, con `campamentos` campamentos de descontento vivos, sin protección en
//! vigor (la de fundar y la de después de una conquista) y fuera de la calma, se convoca: `batalla_en` a `avisoMinutos` y hecho `orden.levantamiento_convocado` a la Facción dueña. Antes de la batalla se
//! cancela con el efectivo en `cancelaDesde` o más, o con menos de `cancelaConMenosDe` campamentos. A su hora abre la batalla; si la plaza tiene otra, lo vuelve a mirar al minuto siguiente.
//!
//! # La batalla
//! Atacan los rebeldes, sin héroes ni escuadras (los compone Conquest); defienden la guarnición de la plaza y los héroes de dentro, de la Facción dueña y sus aliadas, que se unen. Con capacidad y
//! duración de asedio y convocatoria de 30 s. Sin servidores de batalla, o sin nadie en pie, se decide con **una** tirada del poder fijo de los rebeldes (`rebeldes.poderDePlazaPorNivel` por el
//! nivel operativo de la plaza, con la tirada de ±15 % de los bandidos) contra la defensa de la plaza, **sin muralla** (los rebeldes salen de dentro), con las bajas fijas de 25 % el que pierde y 5 % el que
//! gana. Sin nadie en pie la plaza queda tomada sin tirada. Si se agota el tiempo gana el defensor. Los héroes que pierden no quedan heridos ni pierden carro, y solo se paga experiencia
//! ([`super::batallas::paga_solo_experiencia`]). Si ganan los rebeldes, la plaza queda tomada ([`Nucleo::quedar_tomada`]); si no, `calmaMinutos` sin convocatorias nuevas.

use super::combates::{DefensoresDeDentro, Tropa};
use super::contratos::puerta::Desenlace;
use super::*;
use crate::estado_combate::PlazosDeLevantamiento;
use crate::estado_militar::Relacion;
use combate::bandidos::resolver_ataque_fijo;
use combate::ciclo::{Batalla, Contexto};
use combate::resolucion::Bando;
use militar::escuadra::Escuadra;

/// El `causa` del hecho `orden.levantamiento_cancelado`.
pub(super) mod causa {
    pub const ORDEN_RECUPERADO: i64 = 0;
    pub const POCOS_CAMPAMENTOS: i64 = 1;
    pub const CONQUISTA: i64 = 2;
    pub const RUINA: i64 = 3;
}

impl Nucleo {
    /// ¿Hay una batalla de levantamiento abierta sobre la plaza?
    fn batalla_de_levantamiento(&self, plaza: u64) -> bool {
        self.batallas_activas().any(|b| matches!(b.ticket.contexto, Contexto::Levantamiento { asentamiento, .. } if u64::from(asentamiento) == plaza))
    }

    /// Pone al día los plazos del levantamiento de la plaza (convocatoria, cancelación y hora de la batalla). Es idempotente y se llama cada minuto de la plaza.
    pub(super) fn sincronizar_levantamiento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            self.estado.combate.levantamientos.remove(&plaza);
            return;
        }
        let ro = &self.estado.reglas.economia.datos.orden;
        let l = ro.levantamiento;
        let (efectivo, protegida) = (a.economia.orden.efectivo, combate::conquista::esta_protegida(a.protegida_hasta, t));
        let (faccion, punto, en_colapso) = (a.faccion, a.posicion, ro.estado(efectivo).id == "colapso");
        let campamentos = self.descontentos_de(plaza).count() as u32;
        let antes = self.estado.combate.levantamientos.get(&plaza).cloned().unwrap_or_default();
        let mut d = antes.clone();
        d.en_calma_hasta = d.en_calma_hasta.filter(|&h| t < h);
        d.convoca_en = (en_colapso && d.batalla_en.is_none()).then(|| d.convoca_en.unwrap_or(t + l.colapso));
        let mut aviso = None;
        if d.batalla_en.is_some() {
            if !self.batalla_de_levantamiento(plaza) && (efectivo >= l.cancela_desde || campamentos < l.cancela_con_menos_de) {
                d.batalla_en = None;
                aviso = Some((if efectivo >= l.cancela_desde { causa::ORDEN_RECUPERADO } else { causa::POCOS_CAMPAMENTOS }, "orden.levantamiento_cancelado"));
            }
        } else if d.convoca_en.is_some_and(|c| t >= c) && campamentos >= l.campamentos && !protegida && d.en_calma_hasta.is_none() {
            (d.batalla_en, d.convoca_en) = (Some(t + l.aviso), None);
            aviso = Some((t + l.aviso, "orden.levantamiento_convocado"));
        }
        if d == PlazosDeLevantamiento::default() {
            self.estado.combate.levantamientos.remove(&plaza);
        } else {
            self.estado.combate.levantamientos.insert(plaza, d.clone());
        }
        if antes.batalla_en != d.batalla_en {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        match aviso {
            Some((en, "orden.levantamiento_convocado")) => self.avisar_a_la_duena(t, "orden.levantamiento_convocado", plaza, punto, faccion, vec![("plaza", plaza as i64), ("batallaEn", en)]),
            Some((causa, codigo)) => self.avisar_a_la_duena(t, codigo, plaza, punto, faccion, vec![("plaza", plaza as i64), ("causa", causa)]),
            None => {}
        }
        // A su hora: otra batalla sobre la plaza (también la propia ya abierta) lo deja para el minuto siguiente.
        if d.batalla_en.is_some_and(|en| t >= en) && !self.bloqueos().asentamientos.contains(&(plaza as u32)) {
            self.abrir_levantamiento(plaza, t);
        }
    }

    /// El hecho `codigo` para la Facción dueña de la plaza.
    fn avisar_a_la_duena(&mut self, t: Instante, codigo: &'static str, plaza: u64, punto: Punto, faccion: u32, datos: Vec<(&'static str, i64)>) {
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, asentamientos: vec![plaza], punto: Some(punto), datos, facciones: vec![faccion], ..Default::default() });
    }

    /// Llega la hora: sin nadie en pie la plaza queda tomada; sin servidores de batalla se decide con números; si no, abre la convocatoria de 30 s.
    fn abrir_levantamiento(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (faccion, nivel_plaza, punto) = (a.faccion, a.economia.nivel_actual(), a.posicion);
        let defensa = self.defensa_de_plaza(plaza, t);
        if !hay_alguien(&defensa) {
            return self.concluir_levantamiento(t, plaza, true);
        }
        if !self.estado.reglas.batallas_en_unity {
            let gana = self.pelear_levantamiento(t, nivel_plaza, defensa);
            return self.concluir_levantamiento(t, plaza, gana);
        }
        let gravedad = self.estado.reglas.economia.datos.orden.cadencias.gravedad(a.economia.orden.efectivo);
        let campamentos = self.descontentos_de(plaza).filter_map(|id| self.estado.combate.bandidos.get(&id)).map(|c| c.nivel).collect();
        let ap = self.apertura_de_levantamiento(t, plaza, nivel_plaza, gravedad, campamentos, faccion, punto);
        let batalla = self.abrir_batalla(t, ap);
        let empieza = self.estado.batallas.batallas[&batalla].convocatoria_hasta.unwrap_or(t);
        // Lo oyen los héroes de la Facción dueña y los de sus aliadas, que son quienes pueden unirse.
        let facciones = self.estado.politica.facciones.iter().map(|f| f.id).filter(|&f| f == faccion || matches!(self.estado.relacion(f, faccion), Some(Relacion::Alianza | Relacion::Vasallaje))).collect();
        let datos = vec![("plaza", plaza as i64), ("batalla", batalla as i64), ("empiezaEn", empieza)];
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed("orden.levantamiento_empieza"), en: t, asentamientos: vec![plaza], punto: Some(punto), datos, facciones, ..Default::default() });
    }

    /// La batalla `b` del levantamiento, sin resultado de Unity ni héroes que se unieran (no se abrió partida): la deciden los números con la guarnición. Devuelve si ganan los rebeldes.
    pub(super) fn levantamiento_con_numeros(&mut self, t: Instante, b: &Batalla) -> bool {
        let Contexto::Levantamiento { asentamiento, nivel_plaza, .. } = &b.ticket.contexto else { unreachable!("solo un levantamiento") };
        let plaza = u64::from(*asentamiento);
        let escuadras = self.escuadras_de_guarnicion(plaza).into_iter().filter(|s| s.con_soldados()).cloned().collect();
        let defensa = DefensoresDeDentro { tropa: Tropa { escuadras, heroes: vec![] }, lucharon: vec![] };
        let gana = !hay_alguien(&defensa) || self.pelear_levantamiento(t, *nivel_plaza, defensa);
        self.concluir_levantamiento(t, plaza, gana);
        gana
    }

    /// La batalla `b` del levantamiento ya decidida por el resultado de Unity (con las bajas y la experiencia puestas por su cierre) o por agotarse el tiempo, que gana el defensor.
    pub(super) fn cerrar_levantamiento(&mut self, t: Instante, b: &Batalla, gana_el_rebelde: bool) {
        let Contexto::Levantamiento { asentamiento, .. } = &b.ticket.contexto else { unreachable!("solo un levantamiento") };
        self.concluir_levantamiento(t, u64::from(*asentamiento), gana_el_rebelde);
    }

    /// El combate con números: una tirada del poder de los rebeldes (`poderDePlazaPorNivel` por `nivel`) contra la defensa, con las bajas fijas, la experiencia de quien defendió y las escuadras vueltas
    /// al estado. Devuelve si ganan los rebeldes.
    fn pelear_levantamiento(&mut self, t: Instante, nivel: u32, d: DefensoresDeDentro) -> bool {
        let cr = self.estado.reglas.economia.combate.clone();
        let poder = self.estado.reglas.economia.datos.orden.rebeldes.plaza_por_nivel * i64::from(nivel);
        let heroes = d.tropa.heroes.clone();
        let columnas = self.columnas_de(&d.tropa.escuadras);
        let mut escuadras: Vec<Escuadra> = d.tropa.escuadras;
        let e = resolver_ataque_fijo(&cr, poder, Bando { escuadras: &mut escuadras, heroes: &heroes }, &mut self.estado.rng);
        self.solo_experiencia_de_bando(t, &mut escuadras, &e.bajas, &heroes, !e.gana_el_bandido);
        self.volcar_escuadras(&escuadras);
        self.recomponer_tras_bajas(&columnas, t);
        if !heroes.is_empty() {
            self.tras_batalla(t, &Desenlace { atacados: &[], atacantes: &[], defensores: &heroes, gana_atacante: e.gana_el_bandido, nivel_bandidos: None });
        }
        e.gana_el_bandido
    }

    /// Lo que pasa al decidirse el levantamiento: si ganan los rebeldes la plaza queda tomada; si no se conserva, sin convocatorias nuevas durante `calmaMinutos` (`orden.levantamiento_sofocado`).
    fn concluir_levantamiento(&mut self, t: Instante, plaza: u64, gana_el_rebelde: bool) {
        if gana_el_rebelde {
            self.estado.combate.levantamientos.remove(&plaza);
            return self.quedar_tomada(t, plaza);
        }
        let calma = self.estado.reglas.economia.datos.orden.levantamiento.calma;
        let d = self.estado.combate.levantamientos.entry(plaza).or_default();
        (d.batalla_en, d.en_calma_hasta) = (None, Some(t + calma));
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "orden.levantamiento_sofocado", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    /// La plaza fue conquistada (Orden_Publico §12): se cancela el levantamiento convocado (`causa::CONQUISTA`, a la Facción que la perdió, `vieja`) y los plazos empiezan de nuevo.
    pub(super) fn levantamiento_tras_conquista(&mut self, plaza: u64, vieja: u32, t: Instante) {
        let Some(punto) = self.estado.asentamientos.get(&plaza).map(|a| a.posicion) else { return };
        self.cancelar_levantamiento(plaza, vieja, causa::CONQUISTA, punto, t);
    }

    /// La plaza cae en ruinas, de la Facción `faccion` y en el punto `punto`: el levantamiento convocado se cancela (`causa::RUINA`) y sus plazos se van con ella.
    pub(super) fn levantamiento_de_plaza_arruinada(&mut self, plaza: u64, faccion: u32, punto: Punto, t: Instante) {
        self.cancelar_levantamiento(plaza, faccion, causa::RUINA, punto, t);
    }

    /// Borra los plazos de la plaza y, si había un levantamiento convocado, lo avisa a `faccion` como cancelado por `causa`.
    fn cancelar_levantamiento(&mut self, plaza: u64, faccion: u32, causa: i64, punto: Punto, t: Instante) {
        let Some(d) = self.estado.combate.levantamientos.remove(&plaza) else { return };
        if d.batalla_en.is_some() {
            self.tr.tocar(Clase::Asentamiento, plaza);
            self.avisar_a_la_duena(t, "orden.levantamiento_cancelado", plaza, punto, faccion, vec![("plaza", plaza as i64), ("causa", causa)]);
        }
    }
}

/// ¿Hay alguien en pie que defienda: escuadras con soldados o héroes?
fn hay_alguien(d: &DefensoresDeDentro) -> bool {
    d.tropa.escuadras.iter().any(Escuadra::con_soldados) || !d.tropa.heroes.is_empty()
}

#[cfg(test)]
mod pruebas;

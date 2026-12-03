//! La puerta del Séquito: lo único de `sequito/` que se ve desde fuera. Usa a `contratos/` por la suya (`contratos::puerta`) y nunca al revés: `contratos/` solo la usa en dos atajos marcados con `shortcut:`
//! (`sequito_lleno` y `soltar_lo_fijado_al_acabar`). Es fina: lo que no es una consulta de una línea delega en el fichero que hace el trabajo.

use super::*;
use crate::estado::SucesoContrato;
use crate::nucleo::contratos::puerta::Desenlace;
use politica::Marca;

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// Los mercenarios del Séquito de `heroe` (Mercenarios_Por_Contrato §3.4): los de su contrato personal y los permanentes que su Facción le ha cedido (§6.3), aunque su fin o su devolución estén
    /// aplazados por una batalla. En el orden de prioridad que fijó (`priorizar_sequito`) y, los que no nombra, por id detrás.
    pub fn sequito_de(&self, heroe: u64) -> Vec<u64> {
        let prioridad = self.estado.contratos.prioridad_sequito.get(&heroe);
        let mut v: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.comandante() == Some(heroe)).map(|c| c.mercenario).collect();
        v.sort_by_key(|m| prioridad.and_then(|p| p.iter().position(|x| x == m)).unwrap_or(usize::MAX));
        v
    }

    /// Su comandante y su puesto en la prioridad de su Séquito, si `heroe` va en uno: lo que decide el orden de entrada en una batalla.
    pub(in crate::nucleo) fn puesto_en_sequito(&self, heroe: u64) -> Option<(u64, usize)> {
        let comandante = self.estado.comandante_de(heroe)?;
        Some((comandante, self.sequito_de(comandante).iter().position(|&m| m == heroe)?))
    }

    /// Lo que cuesta ahora, en monedas, reponer cada escuadra de `mercenario` que `comandante` puede reponer (Mercenarios_Por_Contrato §3.6), por id de escuadra: lo que enseña su `Heroe.sequito`.
    pub(crate) fn precios_de_reponer(&self, comandante: u64, mercenario: u64) -> Vec<(u64, i64)> {
        self.reponibles(comandante, mercenario).into_iter().map(|r| (r.escuadra, r.precio)).collect()
    }

    /// Cuántos mercenarios caben en el Séquito de `heroe`: las plazas que abre su Mando (Mercenarios_Por_Contrato §8.4).
    pub fn plazas_de_sequito(&self, heroe: u64) -> usize {
        let mando = &self.estado.reglas.economia.contratos.mando;
        mando.plazas_de(mando.nivel(self.estado.contratos.mando.get(&heroe).copied().unwrap_or(0)))
    }

    /// ¿No cabe otro mercenario en el Séquito de `heroe`? Cuenta a los suyos y las plazas que reservan las cesiones ya aceptadas que esperan a que acabe una batalla.
    pub(in crate::nucleo) fn sequito_lleno(&self, heroe: u64) -> bool {
        let reservadas = self.estado.contratos.cesiones.values().filter(|c| c.aceptada && c.a == heroe).count();
        self.sequito_de(heroe).len() + reservadas >= self.plazas_de_sequito(heroe)
    }

    // ───────────────────────────── Avisos del mundo ─────────────────────────────

    /// Tras resolverse una batalla (decisión 19 del plan): el renombre que da ([`Nucleo::renombre_de_batalla`], antes de cerrar las órdenes, que son lo que lo explica), la XP de Mando de los comandantes
    /// ([`Nucleo::mando_de_batalla`]) y, para cada mercenario que atacó alguno de los objetivos de su orden `atacar`, cumplirla, gane o pierda.
    pub(in crate::nucleo) fn tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.renombre_tras_batalla(t, d);
        self.mando_de_batalla(t, d);
        self.cumplir_ordenes_tras_batalla(t, d);
        self.conducta_tras_batalla(d);
    }

    /// La caravana `caravana` llega a su destino: lo que gana su escolta ([`Nucleo::renombre_tras_escolta`]) y la XP de Mando de los comandantes de quienes la guardaban.
    pub(in crate::nucleo) fn escolta_llega(&mut self, t: Instante, caravana: u64) {
        let guardaban = self.renombre_tras_escolta(t, caravana);
        self.mando_de_escolta(t, &guardaban);
    }

    /// El cedido `mercenario` vuelve al pool, o lo aplaza hasta que acabe su batalla (`devolucion_aplazada`; lo cumple [`Nucleo::vigilar_sequito`]). Ni es un despido ni abre la espera de recontrato.
    pub(in crate::nucleo) fn devolver_al_pool(&mut self, t: Instante, mercenario: u64) {
        self.devolver_o_aplazar(t, mercenario)
    }

    /// Su comandante acaba de cambiar de Facción (`tras_cambiar_de_faccion`): su Séquito personal le sigue con su contrato (Mercenarios_Por_Contrato §3.4). La marca `sequito` pasa a la nueva Facción, o desaparece si
    /// se queda sin ella, y las órdenes de guardar de la vieja caducan porque ya no son de la Facción de quien manda. Un cedido no: su contrato es de la Facción que el comandante deja, y vuelve al pool (§6.3).
    pub(in crate::nucleo) fn sequito_sigue_a_su_comandante(&mut self, t: Instante, comandante: u64) {
        let nueva = self.estado.politica.facciones.faccion_de(comandante);
        for mercenario in self.sequito_de(comandante) {
            if self.estado.contratos.contratos[&mercenario].faccion().is_some_and(|f| Some(f) != nueva) {
                self.devolver_al_pool(t, mercenario);
                continue;
            }
            let fs = &mut self.estado.politica.facciones;
            let antes = fs.faccion_de(mercenario);
            if antes == nueva {
                continue;
            }
            if fs.marca_de(mercenario).is_some() {
                fs.quitar(mercenario);
            }
            if let Some(f) = nueva {
                fs.otorgar_marcado(f, mercenario, Marca::Sequito).expect("el mercenario ya no tiene Facción y la del comandante existe");
            }
            self.tras_cambiar_de_faccion(t, mercenario, antes);
            self.vigilar_orden_de(t, mercenario);
        }
    }

    /// El `HEROE` del comandante enseña lo de cada mercenario de su Séquito (`Heroe.sequito`): lo que toca al mercenario o a una de sus escuadras toca a su comandante. Se mira al cerrar cada versión.
    pub(in crate::nucleo) fn tocar_comandantes(&mut self) {
        let tocados = &self.tr.tocados;
        let tocado = |m: u64| tocados.contiene(Clase::Heroe, m) || self.heroe(m).is_some_and(|h| h.heroe.escuadras.iter().any(|s| tocados.contiene(Clase::Escuadra, s.id)));
        let comandantes: Vec<u64> = self.estado.contratos.contratos.values().filter_map(|c| c.comandante().filter(|_| tocado(c.mercenario))).collect();
        self.tr.tocar_todos(Clase::Heroe, comandantes);
    }

    /// Lo que depende del mundo se mira al cerrar cada versión, después de `vigilar_contratos`: las cesiones aceptadas que esperan a que acabe una batalla y las devoluciones aplazadas.
    pub(in crate::nucleo) fn vigilar_sequito(&mut self, t: Instante) {
        if self.estado.contratos.contratos.is_empty() {
            return;
        }
        self.vigilar_cesiones(t);
        self.vigilar_contigo(t);
    }

    /// Vence la propuesta de cesión de `mercenario` (`SucesoContrato::VenceCesion`) o su cita de seguir a su comandante (`SucesoContrato::Seguir`).
    pub(in crate::nucleo) fn suceso_de_sequito(&mut self, mercenario: u64, suceso: SucesoContrato, t: Instante) {
        match suceso {
            SucesoContrato::VenceCesion => self.vence_cesion(mercenario, t),
            SucesoContrato::Seguir => self.cita_de_seguir(mercenario, t),
            _ => unreachable!("solo se llama con la cita de una cesión o de seguir al comandante"),
        }
    }

    /// Acaba lo que `comandante` tenía fijado de `mercenario` porque su contrato acaba (lo hace `soltar_lo_fijado`). Lo llama `contratos/` en un atajo.
    pub(in crate::nucleo) fn soltar_lo_fijado_al_acabar(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        self.soltar_lo_fijado(t, mercenario, comandante)
    }

    // ───────────────────────────── Comandos ─────────────────────────────

    /// Despacha los comandos del Séquito, cada uno a la función de su parte. Los de los contratos los despacha `ejecutar_contratos`.
    pub(in crate::nucleo) fn ejecutar_sequito(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::PriorizarSequito { heroe, mercenarios } => self.priorizar_sequito(p, *heroe, mercenarios),
            Comando::ProponerCesion { heroe, mercenario, a } => self.proponer_cesion(t, p, *heroe, *mercenario, *a),
            Comando::ResponderCesion { heroe, mercenario, acepta } => self.responder_cesion(t, p, *heroe, *mercenario, *acepta),
            Comando::AcabarCesion { heroe, mercenario } => self.acabar_cesion(t, p, *heroe, *mercenario),
            Comando::EquiparAMercenario { heroe, mercenario, casilla } => self.equipar_a_mercenario(t, p, *heroe, *mercenario, *casilla),
            Comando::FijarLoadoutDeMercenario { heroe, mercenario, escuadras } => self.fijar_loadout_de_mercenario(t, p, *heroe, *mercenario, escuadras),
            Comando::SoltarEquipoDeMercenario { heroe, mercenario, hueco } => self.soltar_equipo_de_mercenario(t, p, *heroe, *mercenario, *hueco),
            Comando::SoltarLoadoutDeMercenario { heroe, mercenario } => self.soltar_loadout_de_mercenario(t, p, *heroe, *mercenario),
            Comando::RecogerDeLaConsigna { heroe, casilla } => self.recoger_de_la_consigna(p, *heroe, *casilla),
            Comando::AnadirAlEjercito { heroe, mercenario } => self.anadir_al_ejercito(t, p, *heroe, *mercenario),
            Comando::QuitarDelEjercito { heroe, mercenario } => self.quitar_del_ejercito(t, p, *heroe, *mercenario),
            Comando::ReponerMercenario { heroe, mercenario, escuadra } => self.reponer_mercenario(t, p, *heroe, *mercenario, *escuadra),
            _ => unreachable!("solo se llama con órdenes del Séquito"),
        }
    }
}

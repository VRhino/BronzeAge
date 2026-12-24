use super::*;
use crate::estado::SucesoContrato;
use crate::nucleo::contratos::puerta::Desenlace;
use politica::Marca;

impl Nucleo {
    pub(in crate::nucleo) fn comandante_contigo(&self, mercenario: u64) -> Option<u64> {
        let c = self.estado.contratos.contratos.get(&mercenario)?;
        let comandante = c.comandante()?;
        let contigo = c.orden.is_some_and(|o| o.tipo == TipoOrden::Unirse && o.objetivo == Objetivo::Heroe(comandante));
        contigo.then_some(comandante)
    }

    pub fn sequito_de(&self, heroe: u64) -> Vec<u64> {
        let prioridad = self.estado.contratos.prioridad_sequito.get(&heroe);
        let mut v: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.comandante() == Some(heroe)).map(|c| c.mercenario).collect();
        v.sort_by_key(|m| prioridad.and_then(|p| p.iter().position(|x| x == m)).unwrap_or(usize::MAX));
        v
    }

    pub(in crate::nucleo) fn puesto_en_sequito(&self, heroe: u64) -> Option<(u64, usize)> {
        let comandante = self.estado.comandante_de(heroe)?;
        Some((comandante, self.sequito_de(comandante).iter().position(|&m| m == heroe)?))
    }

    pub(crate) fn precios_de_reponer(&self, comandante: u64, mercenario: u64) -> Vec<(u64, i64)> {
        self.reponibles(comandante, mercenario).into_iter().map(|r| (r.escuadra, r.precio)).collect()
    }

    pub fn plazas_de_sequito(&self, heroe: u64) -> usize {
        let mando = &self.estado.reglas.economia.contratos.mando;
        mando.plazas_de(mando.nivel(self.estado.contratos.mando.get(&heroe).copied().unwrap_or(0)))
    }

    pub(in crate::nucleo) fn sequito_lleno(&self, heroe: u64) -> bool {
        let reservadas = self.estado.contratos.cesiones.values().filter(|c| c.aceptada && c.a == heroe).count();
        self.sequito_de(heroe).len() + reservadas >= self.plazas_de_sequito(heroe)
    }

    pub(in crate::nucleo) fn tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.medir_batalla(d);
        self.renombre_tras_batalla(t, d);
        self.mando_de_batalla(t, d);
        self.cumplir_ordenes_tras_batalla(t, d);
        self.conducta_tras_batalla(d);
        if !d.atacantes.is_empty() && !d.defensores.is_empty() {
            for &h in d.atacantes.iter().chain(d.defensores) {
                self.avance(t, crate::misiones::Dueno::Heroe(h), "gente", 1);
            }
        }
        if d.gana_atacante && !d.empate {
            self.ataque_de_encargos(t, d.atacados, d.atacantes);
        }
    }

    pub(in crate::nucleo) fn escolta_llega(&mut self, t: Instante, caravana: u64) {
        self.escolta_de_encargos(t, caravana);
        let guardaban = self.renombre_tras_escolta(t, caravana);
        self.mando_de_escolta(t, &guardaban);
    }

    pub(in crate::nucleo) fn devolver_al_pool(&mut self, t: Instante, mercenario: u64) {
        self.devolver_o_aplazar(t, mercenario)
    }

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

    fn tropa_tocada(&self, m: u64) -> bool {
        let tocados = &self.tr.tocados;
        tocados.contiene(Clase::Heroe, m) || self.heroe(m).is_some_and(|h| h.heroe.escuadras.iter().any(|s| tocados.contiene(Clase::Escuadra, s.id)))
    }

    pub(in crate::nucleo) fn tocar_comandantes(&mut self) {
        let comandantes: Vec<u64> = self.estado.contratos.contratos.values().filter_map(|c| c.comandante().filter(|_| self.tropa_tocada(c.mercenario))).collect();
        self.tr.tocar_todos(Clase::Heroe, comandantes);
    }

    pub(in crate::nucleo) fn tocar_formaciones(&mut self) {
        let ejercitos: Vec<u64> = self.estado.ejercitos.values().filter(|e| e.columna.participantes.iter().any(|p| self.tropa_tocada(p.heroe))).map(|e| e.id).collect();
        let convocatorias: Vec<u64> = self.estado.militar.convocatorias.values().filter(|c| c.integrantes.iter().any(|i| self.tropa_tocada(i.heroe))).map(|c| c.id).collect();
        self.tr.tocar_todos(Clase::Ejercito, ejercitos);
        self.tr.tocar_todos(Clase::Convocatoria, convocatorias);
    }

    pub(in crate::nucleo) fn vigilar_sequito(&mut self, t: Instante) {
        if self.estado.contratos.contratos.is_empty() {
            return;
        }
        self.vigilar_cesiones(t);
        self.vigilar_contigo(t);
    }

    pub(in crate::nucleo) fn suceso_de_sequito(&mut self, mercenario: u64, suceso: SucesoContrato, t: Instante) {
        match suceso {
            SucesoContrato::VenceCesion => self.vence_cesion(mercenario, t),
            SucesoContrato::Seguir => self.cita_de_seguir(mercenario, t),
            _ => unreachable!("solo se llama con la cita de una cesión o de seguir al comandante"),
        }
    }

    pub(in crate::nucleo) fn soltar_lo_fijado_al_acabar(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        self.soltar_lo_fijado(t, mercenario, comandante)
    }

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

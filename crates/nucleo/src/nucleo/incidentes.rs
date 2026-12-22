use super::rebeldes::Estructura;
use super::*;
use crate::estado::{SucesoCombate, PRIO_BANDIDOS};
use crate::estado_combate::{entidad_incidentes, PlazosDeIncidentes};
use asentamiento::asentamiento::Asentamiento as Economia;
use asentamiento::avanzadas::Etapa;
use asentamiento::orden::Incidente;
use combate::ciclo::Bloqueos;
use std::cmp::Ordering;

pub(super) mod causa {
    pub const ADMINISTRATIVA: i64 = 0;
    pub const CONQUISTA: i64 = 1;
    pub const RUINA: i64 = 2;
    pub const BATALLA: i64 = 3;
}

fn desde(i: Incidente) -> Instante {
    match i {
        Incidente::Resistencia { desde } | Incidente::Ocupacion { desde, .. } => desde,
    }
}

fn es_resistencia(i: &Incidente) -> bool {
    matches!(i, Incidente::Resistencia { .. })
}

fn id_de(e: Estructura) -> u64 {
    match e {
        Estructura::Pueblo(id) | Estructura::Avanzada(id) => id,
    }
}

fn en_batalla(b: &Bloqueos, e: Estructura) -> bool {
    match e {
        Estructura::Pueblo(id) => b.pueblos.contains(&id),
        Estructura::Avanzada(id) => b.avanzadas.contains(&id),
    }
}

impl Nucleo {
    pub(super) fn incidentes_de(e: &Economia) -> Vec<(Estructura, Incidente)> {
        let pueblos = e.pueblos.iter().filter_map(|p| p.incidente.map(|i| (Estructura::Pueblo(p.id), i)));
        let mut v: Vec<_> = pueblos.chain(e.avanzadas.iter().filter_map(|x| x.incidente.map(|i| (Estructura::Avanzada(x.id), i)))).collect();
        v.sort_by_key(|&(e, i)| (desde(i), e));
        v
    }

    pub(crate) fn resistencias_de(e: &Economia) -> Vec<u64> {
        Self::incidentes_de(e).into_iter().filter(|(_, i)| es_resistencia(i)).map(|(e, _)| id_de(e)).collect()
    }

    pub(super) fn sincronizar_incidentes(&mut self, plaza: u64, t: Instante) {
        self.ajustar_incidentes(plaza, t, false);
    }

    fn ajustar_incidentes(&mut self, plaza: u64, t: Instante, reprogramar: bool) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            if self.estado.combate.incidentes.remove(&plaza).is_some() {
                self.estado.generaciones.subir(entidad_incidentes(plaza));
            }
            return;
        }
        let c = &self.estado.reglas.economia.datos.orden.cadencias;
        let (efectivo, incidentes) = (a.economia.orden.efectivo, Self::incidentes_de(&a.economia));
        let resistencias = incidentes.iter().filter(|(_, i)| es_resistencia(i)).count() as u32;
        let (tope, bajo) = (c.tope_de_resistencias(efectivo), efectivo < c.ocupacion_bajo_de);
        let (intervalo, retirada, espera, liberacion) = (c.resistencia_intervalo, c.resistencia_retirada, c.ocupacion_espera, c.ocupacion_liberacion);
        let hay_ocupadas = incidentes.len() as u32 > resistencias;
        let antes = self.estado.combate.incidentes.get(&plaza).cloned().unwrap_or_default();
        let mut d = antes.clone();
        d.resistencia_en = match resistencias.cmp(&tope) {
            Ordering::Equal => None,
            Ordering::Less => Some(d.resistencia_en.unwrap_or(t + intervalo)),
            Ordering::Greater => Some(d.resistencia_en.unwrap_or(t + retirada)),
        };
        d.ocupacion_en = bajo.then(|| d.ocupacion_en.unwrap_or(t + espera));
        d.liberacion_en = (!bajo && hay_ocupadas).then(|| d.liberacion_en.unwrap_or(t + liberacion));
        if d == PlazosDeIncidentes::default() {
            self.estado.combate.incidentes.remove(&plaza);
        } else {
            self.estado.combate.incidentes.insert(plaza, d.clone());
        }
        if reprogramar || antes != d {
            let entidad = entidad_incidentes(plaza);
            self.estado.generaciones.subir(entidad);
            let clave = self.estado.generaciones.clave(entidad);
            for (en, suceso) in [(d.resistencia_en, SucesoCombate::ResistenciaToca), (d.ocupacion_en, SucesoCombate::OcupacionToca), (d.liberacion_en, SucesoCombate::LiberacionToca)] {
                if let Some(en) = en {
                    self.estado.cola.programar(en.max(t), PRIO_BANDIDOS, clave, Carga::Combate(suceso));
                }
            }
        }
    }

    fn candidatas_a_incidente(&self, plaza: u64, con_atalayas: bool) -> Vec<Estructura> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return vec![] };
        let bloqueos = self.bloqueos();
        let libres: Vec<_> = a.economia.pueblos.iter().filter(|p| p.activo() && p.incidente.is_none()).collect();
        let ultima_aldea = libres.iter().filter(|p| p.es_aldea()).count() == 1;
        let pueblos = libres.iter().filter(|p| !(ultima_aldea && p.es_aldea())).map(|p| Estructura::Pueblo(p.id));
        let atalayas = a.economia.avanzadas.iter().filter(|x| con_atalayas && x.etapa == Etapa::Atalaya && x.operativa() && x.incidente.is_none()).map(|x| Estructura::Avanzada(x.id));
        pueblos.chain(atalayas).filter(|&e| !en_batalla(&bloqueos, e)).collect()
    }

    fn una_al_azar(&mut self, candidatas: &[Estructura]) -> Option<Estructura> {
        (!candidatas.is_empty()).then(|| candidatas[self.estado.rng.por_debajo(candidatas.len() as u64) as usize])
    }

    pub(super) fn resistencia_toca(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_incidentes(plaza, t);
        }
        let tope = self.estado.reglas.economia.datos.orden.cadencias.tope_de_resistencias(a.economia.orden.efectivo);
        let resistencias: Vec<Estructura> = Self::incidentes_de(&a.economia).into_iter().filter(|(_, i)| es_resistencia(i)).map(|(e, _)| e).collect();
        if let Some(d) = self.estado.combate.incidentes.get_mut(&plaza) {
            d.resistencia_en = None;
        }
        match (resistencias.len() as u32).cmp(&tope) {
            Ordering::Less => {
                let candidatas = self.candidatas_a_incidente(plaza, false);
                if let Some(Estructura::Pueblo(id)) = self.una_al_azar(&candidatas) {
                    self.poner_resistencia(plaza, id, t);
                }
            }
            Ordering::Greater => self.terminar_incidente(plaza, resistencias[0], causa::ADMINISTRATIVA, t),
            Ordering::Equal => {}
        }
        self.ajustar_incidentes(plaza, t, true);
    }

    fn poner_resistencia(&mut self, plaza: u64, pueblo: u64, t: Instante) {
        let Some(p) = self.estado.asentamientos.get_mut(&plaza).and_then(|a| a.economia.pueblos.iter_mut().find(|p| p.id == pueblo)) else { return };
        p.incidente = Some(Incidente::Resistencia { desde: t });
        self.tr.tocar(Clase::Pueblo, pueblo);
        let mut datos = vec![("plaza", plaza as i64)];
        datos.extend(self.datos_de_estructura_propia(plaza, Estructura::Pueblo(pueblo)));
        self.emitir_nombrando(t, "orden.resistencia", vec![plaza], vec![], datos);
    }

    pub(super) fn ocupacion_toca(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_incidentes(plaza, t);
        }
        let c = &self.estado.reglas.economia.datos.orden.cadencias;
        let (efectivo, tope, intervalo, bajo_de, gravedad) = (a.economia.orden.efectivo, c.ocupacion_tope, c.ocupacion_intervalo, c.ocupacion_bajo_de, c.gravedad(a.economia.orden.efectivo));
        let ocupadas = Self::incidentes_de(&a.economia).iter().filter(|(_, i)| !es_resistencia(i)).count() as u32;
        if let Some(d) = self.estado.combate.incidentes.get_mut(&plaza) {
            d.ocupacion_en = Some(t + intervalo);
        }
        if efectivo < bajo_de && ocupadas < tope {
            let candidatas = self.candidatas_a_incidente(plaza, true);
            if let Some(estructura) = self.una_al_azar(&candidatas) {
                self.intentar_ocupacion(plaza, estructura, gravedad, t);
            }
        }
        self.ajustar_incidentes(plaza, t, true);
    }

    pub(super) fn liberacion_toca(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if a.economia.tomada.is_some() {
            return self.sincronizar_incidentes(plaza, t);
        }
        let bajo = a.economia.orden.efectivo < self.estado.reglas.economia.datos.orden.cadencias.ocupacion_bajo_de;
        let mas_antigua = Self::incidentes_de(&a.economia).into_iter().find(|(_, i)| !es_resistencia(i)).map(|(e, _)| e);
        if let Some(d) = self.estado.combate.incidentes.get_mut(&plaza) {
            d.liberacion_en = None;
        }
        if let Some(e) = mas_antigua.filter(|&e| !bajo && !en_batalla(&self.bloqueos(), e)) {
            self.terminar_incidente(plaza, e, causa::ADMINISTRATIVA, t);
        }
        self.ajustar_incidentes(plaza, t, true);
    }

    pub(super) fn terminar_incidente(&mut self, plaza: u64, estructura: Estructura, causa: i64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        let previo = match estructura {
            Estructura::Pueblo(id) => a.economia.pueblos.iter_mut().find(|p| p.id == id).and_then(|p| p.incidente.take()),
            Estructura::Avanzada(id) => a.economia.avanzadas.iter_mut().find(|v| v.id == id).and_then(|v| v.incidente.take()),
        };
        let Some(previo) = previo else { return };
        let clase = if matches!(estructura, Estructura::Pueblo(_)) { Clase::Pueblo } else { Clase::Avanzada };
        self.tr.tocar(clase, id_de(estructura));
        self.avisar_fin_de_incidente(plaza, estructura, previo, causa, t);
    }

    fn avisar_fin_de_incidente(&mut self, plaza: u64, estructura: Estructura, incidente: Incidente, causa: i64, t: Instante) {
        let mut datos = vec![("plaza", plaza as i64)];
        datos.extend(self.datos_de_estructura_propia(plaza, estructura));
        if es_resistencia(&incidente) {
            self.emitir_nombrando(t, "orden.resistencia_fin", vec![plaza], vec![], datos);
        } else {
            datos.push(("causa", causa));
            self.emitir_nombrando(t, "orden.liberada", vec![plaza], vec![], datos);
        }
    }

    pub(super) fn incidentes_tras_conquista(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        for (estructura, _) in Self::incidentes_de(&a.economia) {
            self.terminar_incidente(plaza, estructura, causa::CONQUISTA, t);
        }
        if self.estado.combate.incidentes.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_incidentes(plaza));
        }
        self.sincronizar_incidentes(plaza, t);
    }

    pub(super) fn incidentes_tras_retoma(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        for (estructura, _) in Self::incidentes_de(&a.economia).into_iter().filter(|(_, i)| !es_resistencia(i)) {
            self.terminar_incidente(plaza, estructura, causa::BATALLA, t);
        }
        if self.estado.combate.incidentes.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_incidentes(plaza));
        }
        self.sincronizar_incidentes(plaza, t);
    }

    pub(super) fn incidentes_de_plaza_arruinada(&mut self, plaza: u64, incidentes: Vec<(Estructura, Incidente)>, t: Instante) {
        for (estructura, incidente) in incidentes {
            self.avisar_fin_de_incidente(plaza, estructura, incidente, causa::RUINA, t);
        }
        if self.estado.combate.incidentes.remove(&plaza).is_some() {
            self.estado.generaciones.subir(entidad_incidentes(plaza));
        }
    }
}

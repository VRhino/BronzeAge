use super::*;
use crate::estado::{Asentamiento, SIN_BANDERA};
use crate::estado_cercos::{entidad_cerco, es_entidad_cerco, Cerco};
use crate::estado_combate::{entidad_avanzada, entidad_bandidos, es_entidad_avanzada, es_entidad_bandidos};
use crate::estado_comercio::{entidad_caravana, es_entidad_caravana, id_de_entidad};
use super::persecuciones::Fin;
use ::encuentros::{plan_quieto, Entradas, Rejilla, PRIORIDAD_ENCUENTROS};
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada};
use cola::Clave;
use combate::avanzada::atacable;
use comercio::caravana::Caravana;
use militar::presencia::Ubicacion;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Espacio {
    pub rejilla: Rejilla,
    pub perseguidores: BTreeMap<u64, BTreeSet<u64>>,
    pub plazas_por_faccion: BTreeMap<u32, BTreeSet<u64>>,
    pub plazas_por_nivel: [u32; super::logros::NIVELES_INDICE],
    pub plazas_por_alcanzado: [u32; super::logros::NIVELES_INDICE],
    pub residentes_por_plaza: BTreeMap<u64, u32>,
}

impl Espacio {
    pub fn nuevo() -> Self {
        Self { rejilla: Rejilla::para_mundo_real(), perseguidores: BTreeMap::new(), plazas_por_faccion: BTreeMap::new(), plazas_por_nivel: Default::default(), plazas_por_alcanzado: Default::default(), residentes_por_plaza: BTreeMap::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motivo {
    Plan,
    Ritmo,
}

pub(super) enum Cosa<'a> {
    Columna(&'a Ejercito),
    Caravana(&'a Caravana),
    Fundacion(&'a crate::estado_fundacion::CaravanaFundacion),
    Plaza(&'a Asentamiento),
    Avanzada(&'a Avanzada, &'a Asentamiento),
    Cerco(&'a Cerco),
}

impl Nucleo {
    pub fn en_el_mapa(&self, columna: u64) -> bool {
        self.estado.ejercitos.get(&columna).is_some_and(|e| self.columna_en_el_mapa(e))
    }

    pub fn cosas_en_el_espacio(&self) -> usize {
        self.espacio.rejilla.len()
    }

    pub(super) fn columna_en_el_mapa(&self, e: &Ejercito) -> bool {
        !e.en_batalla && e.columna.participantes.iter().any(|p| self.heroe(p.heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Columna(e.id)))
    }

    pub(super) fn tiene_heroe_sano(&self, e: &Ejercito, t: Instante) -> bool {
        e.columna.participantes.iter().any(|p| self.heroe(p.heroe).is_some_and(|h| !h.heroe.esta_herido(t)))
    }

    pub(super) fn cosa(&self, entidad: u64) -> Option<Cosa<'_>> {
        if es_entidad_caravana(entidad) {
            return self.estado.comercio.caravana(id_de_entidad(entidad)).map(Cosa::Caravana);
        }
        if crate::estado_fundacion::es_entidad_fundacion(entidad) {
            return self.estado.fundacion.caravanas.get(&id_de_entidad(entidad)).map(Cosa::Fundacion);
        }
        if es_entidad_avanzada(entidad) {
            let id = id_de_entidad(entidad);
            return self.estado.asentamientos.values().find_map(|a| a.economia.avanzada(id).map(|v| Cosa::Avanzada(v, a)));
        }
        if es_entidad_cerco(entidad) {
            return self.cerco(id_de_entidad(entidad)).map(Cosa::Cerco);
        }
        self.estado.ejercitos.get(&entidad).map(Cosa::Columna).or_else(|| self.estado.asentamientos.get(&entidad).map(Cosa::Plaza))
    }

    pub(super) fn faccion_de(&self, c: &Cosa<'_>) -> Option<u32> {
        match c {
            Cosa::Columna(e) => e.columna.faccion,
            Cosa::Plaza(a) | Cosa::Avanzada(_, a) => Some(a.faccion),
            Cosa::Caravana(k) => self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion),
            Cosa::Fundacion(k) => k.faccion,
            Cosa::Cerco(c) => Some(c.atacante),
        }
    }

    pub(super) fn donde(&self, c: &Cosa<'_>, t: Instante) -> Punto {
        match c {
            Cosa::Columna(e) => e.posicion_en(t),
            Cosa::Plaza(a) => a.posicion,
            Cosa::Avanzada(v, _) => v.posicion,
            Cosa::Cerco(c) => c.posicion,
            Cosa::Caravana(k) => self.posicion_de_caravana(k.id, t).unwrap_or(k.posicion),
            Cosa::Fundacion(k) => k.posicion_en(t),
        }
    }

    pub(super) fn hostiles(&self, a: Option<u32>, b: Option<u32>) -> bool {
        !(a.is_some() && a == b) && !self.estado.aliadas(a, b)
    }

    pub(super) fn reconstruir_espacio(&mut self) {
        let t = self.estado.ahora;
        let mut puestos: Vec<(u64, Plan, Mil)> = Vec::new();
        puestos.extend(self.estado.ejercitos.values().filter(|e| self.columna_en_el_mapa(e)).map(|e| (e.id, self.plan_de_columna(e, t), 0)));
        puestos.extend(self.estado.comercio.flota.iter().filter(|k| Nucleo::caravana_en_el_mapa(k, t)).filter_map(|k| Some((entidad_caravana(k.id), k.plan.clone()?, 0))));
        let vuelven = self.estado.fundacion.caravanas.values().filter_map(|k| match &k.situacion {
            crate::estado_fundacion::Situacion::Retornando(plan) if plan.vertices.len() > 1 => Some((crate::estado_fundacion::entidad_fundacion(k.id), plan.clone(), 0)),
            _ => None,
        });
        puestos.extend(vuelven);
        puestos.extend(self.estado.asentamientos.values().map(|a| (a.id, plan_quieto(a.posicion, t, 0), self.radio_de_plaza(a))));
        let puestos_de_mapa = self.estado.asentamientos.values().flat_map(|a| a.economia.avanzadas.iter()).filter(|v| v.estado != EstadoAvanzada::EnConstruccion);
        puestos.extend(puestos_de_mapa.map(|v| (entidad_avanzada(v.id), plan_quieto(v.posicion, t, 0), self.radio_de_avanzada(v))));
        puestos.extend(self.estado.cercos.cercos.values().map(|c| (entidad_cerco(c.id), plan_quieto(c.posicion, t, 0), 0)));
        puestos.extend(self.estado.combate.bandidos.values().map(|b| (entidad_bandidos(b.id), plan_quieto(b.posicion, t, 0), 0)));
        for (entidad, plan, huella) in puestos {
            let g = if self.estado.asentamientos.contains_key(&entidad) { 0 } else { self.estado.generaciones.actual(entidad) };
            self.espacio.rejilla.apuntar_con_huella(entidad, g, &plan, huella);
        }
        self.espacio.plazas_por_faccion.clear();
        self.espacio.plazas_por_nivel = Default::default();
        self.espacio.plazas_por_alcanzado = Default::default();
        for a in self.estado.asentamientos.values() {
            self.espacio.plazas_por_faccion.entry(a.faccion).or_default().insert(a.id);
            self.espacio.plazas_por_nivel[(a.nivel_actual() as usize).min(super::logros::NIVELES_INDICE - 1)] += 1;
            self.espacio.plazas_por_alcanzado[(a.nivel() as usize).min(super::logros::NIVELES_INDICE - 1)] += 1;
        }
        self.espacio.residentes_por_plaza = super::residentes::por_plaza(&self.estado.residentes);
        for e in self.estado.ejercitos.values() {
            if let Some(presa) = e.persiguiendo {
                self.espacio.perseguidores.entry(presa).or_default().insert(e.id);
            }
        }
    }

    pub(super) fn plan_de_columna(&self, e: &Ejercito, t: Instante) -> Plan {
        if e.plan.vertices.len() > 1 {
            e.plan.clone()
        } else {
            plan_quieto(e.posicion_en(t), t, 0)
        }
    }

    pub(super) fn refrescar_huella_de_plaza(&mut self, id: u64) {
        let Some(a) = self.estado.asentamientos.get(&id) else { return };
        let (radio, posicion) = (self.radio_de_plaza(a), a.posicion);
        if self.espacio.rejilla.huella(id).is_some_and(|h| h != radio) {
            self.espacio.rejilla.apuntar_con_huella(id, 0, &plan_quieto(posicion, self.estado.ahora, 0), radio);
        }
    }

    pub(super) fn situar_plaza(&mut self, id: u64, posicion: Punto, faccion: u32) {
        let huella = self.estado.asentamientos.get(&id).map_or(0, |a| self.radio_de_plaza(a));
        self.espacio.rejilla.apuntar_con_huella(id, 0, &plan_quieto(posicion, self.estado.ahora, 0), huella);
        let nace = !self.espacio.plazas_por_faccion.contains_key(&faccion);
        self.espacio.plazas_por_faccion.entry(faccion).or_default().insert(id);
        let (nivel, alcanzado) = self.estado.asentamientos.get(&id).map(|a| (a.nivel_actual(), a.nivel())).unzip();
        self.contar_nivel(self.estado.ahora, faccion, None, nivel);
        self.contar_alcanzado(None, alcanzado);
        self.subir_estilo(id);
        self.tras_ganar_o_perder_plaza(&[faccion], nace);
    }

    pub(super) fn quitar_plaza(&mut self, id: u64, faccion: u32) {
        self.espacio.rejilla.quitar(id);
        self.cambiar_plaza_de_faccion(id, faccion, None);
    }

    pub(super) fn cambiar_plaza_de_faccion(&mut self, id: u64, de: u32, a: Option<u32>) {
        let indice = &mut self.espacio.plazas_por_faccion;
        let mut vivas_cambian = false;
        if let Some(s) = indice.get_mut(&de) {
            s.remove(&id);
            if s.is_empty() {
                indice.remove(&de);
                vivas_cambian = true;
            }
        }
        if let Some(a) = a {
            vivas_cambian |= !indice.contains_key(&a);
            indice.entry(a).or_default().insert(id);
        }
        if a.is_some() {
            self.subir_estilo(id);
        }
        match a {
            Some(_) => self.revelar_en(id),
            None => self.plaza_perdida_para_los_aedas(id),
        }
        self.tras_ganar_o_perder_plaza(&[Some(de), a].into_iter().flatten().collect::<Vec<_>>(), vivas_cambian);
    }

    fn tras_ganar_o_perder_plaza(&mut self, facciones: &[u32], vivas_cambian: bool) {
        for &f in facciones {
            self.mirar_aparicion(f);
            if self.estado.politica.facciones.get(f).is_some_and(|x| x.sin_marca().next().is_some()) {
                self.revisar_abandono(self.estado.ahora, f);
            }
        }
        if vivas_cambian {
            self.tocar_todos_los_campamentos();
        }
        self.nacer_aedas();
    }

    pub(super) fn anunciar_columna(&mut self, id: u64, motivo: Motivo) {
        let t = self.estado.ahora;
        let plan = match self.estado.ejercitos.get(&id) {
            Some(e) if self.columna_en_el_mapa(e) => self.plan_de_columna(e, t),
            _ => return self.apartar(id),
        };
        self.situar(id, plan, motivo);
    }

    pub(super) fn anunciar_caravana(&mut self, entidad: u64, plan: Option<Plan>) {
        match plan {
            Some(plan) => self.situar(entidad, plan, Motivo::Plan),
            None => self.apartar(entidad),
        }
    }

    pub(super) fn apartar(&mut self, entidad: u64) {
        self.espacio.rejilla.quitar(entidad);
        self.fijar_persecucion(entidad, None);
        self.soltar_perseguidores(entidad, Fin::ACubierto);
    }

    fn situar(&mut self, entidad: u64, plan: Plan, motivo: Motivo) {
        let (t, g) = (self.estado.ahora, self.estado.generaciones.actual(entidad));
        let entradas = if self.espacio.rejilla.contiene(entidad) { Entradas::Nuevas } else { Entradas::Todas };
        self.espacio.rejilla.apuntar(entidad, g, &plan);
        let radio = self.estado.reglas.economia.militar.logistica.radio_encuentro;
        let clave = Clave { entidad, generacion: g };
        for e in self.espacio.rejilla.encuentros_de(entidad, &plan, radio, entradas, t) {
            if self.interesa(entidad, e.otra) {
                self.estado.cola.programar(e.instante, PRIORIDAD_ENCUENTROS, clave, Carga::Encuentro { otra: e.otra, otra_generacion: e.otra_generacion });
            }
        }
        if self.atrae_bandidos(entidad) {
            self.programar_acosos(entidad, &plan, entradas);
        }
        self.seguir_a(entidad, motivo);
    }

    fn interesa(&self, entidad: u64, otra: u64) -> bool {
        let (Some(a), Some(b)) = (self.cosa(entidad), self.cosa(otra)) else { return false };
        if matches!((&a, &b), (Cosa::Caravana(_) | Cosa::Fundacion(_), Cosa::Plaza(_) | Cosa::Avanzada(..) | Cosa::Cerco(_))) {
            return false;
        }
        let (fa, fb) = (self.faccion_de(&a), self.faccion_de(&b));
        !(fa.is_some() && fa == fb)
    }

    fn ve_la_plaza(&self, a: &crate::estado::Asentamiento, p: Punto) -> bool {
        self.ojos_de(a).any(|(_, centro, radio)| super::exploracion::cerca(centro, p, radio))
    }

    pub(super) fn encuentro_vence(&mut self, entidad: u64, otra: u64, otra_generacion: u32, t: Instante) {
        if es_entidad_bandidos(entidad) || es_entidad_bandidos(otra) {
            return self.acoso_vence(entidad, otra, otra_generacion, t);
        }
        let (Some(a), Some(b)) = (self.cosa(entidad), self.cosa(otra)) else { return };
        if !matches!(b, Cosa::Plaza(_)) && self.estado.generaciones.actual(otra) != otra_generacion {
            return;
        }
        if !self.en_juego(&a, t) || !self.en_juego(&b, t) || !self.hostiles(self.faccion_de(&a), self.faccion_de(&b)) {
            return;
        }
        if let (Cosa::Columna(x), Cosa::Columna(y)) = (&a, &b) {
            if x.columna.tipo != y.columna.tipo {
                return;
            }
        }
        let (pa, pb) = (self.donde(&a, t), self.donde(&b, t));
        let punto = Punto::new((pa.x + pb.x) / 2, (pa.y + pb.y) / 2);
        let bandera = |c: &Cosa<'_>| self.faccion_de(c).unwrap_or(SIN_BANDERA) as i64;
        let (lo, hi) = (entidad.min(otra), entidad.max(otra));
        let evento = match (&a, &b) {
            (Cosa::Columna(_), Cosa::Columna(_)) => {
                let (fa, fb) = if entidad < otra { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "ejercito.encuentro".into(), en: t, ejercitos: vec![lo, hi], asentamientos: vec![], punto: Some(punto), datos: vec![("faccionA", fa), ("faccionB", fb)], ..Default::default() }
            }
            (Cosa::Columna(c), Cosa::Caravana(k)) | (Cosa::Caravana(k), Cosa::Columna(c)) => {
                let (fc, fk) = if matches!(a, Cosa::Columna(_)) { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "caravana.encuentro".into(), en: t, ejercitos: vec![c.id], asentamientos: vec![], punto: Some(punto), datos: vec![("faccionA", fc), ("faccionB", fk), ("caravana", k.id as i64)], ..Default::default() }
            }
            (Cosa::Columna(c), Cosa::Fundacion(k)) | (Cosa::Fundacion(k), Cosa::Columna(c)) => {
                let (fc, fk) = if matches!(a, Cosa::Columna(_)) { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "caravana.encuentro".into(), en: t, ejercitos: vec![c.id], asentamientos: vec![], punto: Some(punto), datos: vec![("faccionA", fc), ("faccionB", fk), ("caravana", k.id as i64)], ..Default::default() }
            }
            (Cosa::Caravana(x), Cosa::Caravana(y)) => {
                let (x, y) = if entidad < otra { (x, y) } else { (y, x) };
                let (fx, fy) = if entidad < otra { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "caravana.encuentro".into(), en: t, ejercitos: vec![], asentamientos: vec![], punto: Some(punto), datos: vec![("faccionA", fx), ("faccionB", fy), ("caravana", x.id as i64), ("caravanaB", y.id as i64)], ..Default::default() }
            }
            (Cosa::Columna(c), Cosa::Plaza(p)) | (Cosa::Plaza(p), Cosa::Columna(c)) => {
                if !self.ve_la_plaza(p, c.posicion_en(t)) {
                    return;
                }
                let (fc, fp) = if matches!(a, Cosa::Columna(_)) { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "asentamiento.encuentro".into(), en: t, ejercitos: vec![c.id], asentamientos: vec![p.id], punto: Some(punto), datos: vec![("faccionA", fc), ("faccionB", fp)], ..Default::default() }
            }
            (Cosa::Columna(c), Cosa::Avanzada(v, m)) | (Cosa::Avanzada(v, m), Cosa::Columna(c)) => {
                if !self.ve_la_plaza(m, c.posicion_en(t)) {
                    return;
                }
                let (fc, fm) = if matches!(a, Cosa::Columna(_)) { (bandera(&a), bandera(&b)) } else { (bandera(&b), bandera(&a)) };
                EventoNucleo { codigo: "avanzada.encuentro".into(), en: t, ejercitos: vec![c.id], asentamientos: vec![m.id], punto: Some(punto), datos: vec![("faccionA", fc), ("faccionB", fm), ("avanzada", v.id as i64)], ..Default::default() }
            }
            _ => return,
        };
        self.tr.emitir(&self.estado, evento);
        for (perseguidor, presa) in [(entidad, otra), (otra, entidad)] {
            if self.estado.ejercitos.get(&perseguidor).is_some_and(|e| e.persiguiendo == Some(presa)) {
                self.presa_alcanzada(perseguidor, presa, t);
            }
        }
    }

    fn en_juego(&self, c: &Cosa<'_>, t: Instante) -> bool {
        match c {
            Cosa::Columna(e) => self.columna_en_el_mapa(e) && self.tiene_heroe_sano(e, t),
            Cosa::Caravana(k) => Nucleo::caravana_en_el_mapa(k, t),
            Cosa::Fundacion(k) => matches!(k.situacion, crate::estado_fundacion::Situacion::Retornando(_)),
            Cosa::Plaza(_) | Cosa::Cerco(_) => true,
            Cosa::Avanzada(v, _) => atacable(v.estado, t),
        }
    }
}

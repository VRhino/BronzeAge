use super::*;
use crate::estado::{entidad_participacion, Dato, DIA, PRIO_ENCARGO};
use crate::participacion::Origen;
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::Residencia;
use std::cmp::Reverse;
use std::collections::BTreeSet;

const LLENO: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Miembro {
    pub heroe: u64,
    pub residencia: Option<Residencia>,
    pub cargos: Vec<String>,
    pub participacion: u64,
    pub clase: String,
}

impl Nucleo {
    pub fn participacion_en(&self, plaza: u64) -> Option<&BTreeMap<u64, u64>> {
        self.estado.participacion.get(&plaza)
    }

    pub fn miembros_de(&self, f: u32) -> Vec<Miembro> {
        let e = &self.estado;
        let Some(x) = e.politica.facciones.get(f) else { return vec![] };
        let mut suma: BTreeMap<u64, u64> = BTreeMap::new();
        for (plaza, heroes) in &e.participacion {
            if e.asentamientos.get(plaza).is_some_and(|a| a.faccion == f) {
                heroes.iter().for_each(|(&h, &p)| *suma.entry(h).or_insert(0) += p);
            }
        }
        x.ciudadanos
            .iter()
            .filter(|h| x.marcas.get(h) != Some(&politica::Marca::Sequito))
            .map(|&h| {
                let heroe = self.heroe(h).map(|hn| &hn.heroe);
                let residencia = heroe.and_then(|x| x.residencia);
                let mut cargos = Vec::new();
                if x.rey == Some(h) {
                    cargos.push("rey".to_owned());
                }
                if x.embajador == Some(h) {
                    cargos.push("embajador".to_owned());
                }
                if let Some(Residencia::Asentamiento(a)) = residencia {
                    if let Some(plaza) = e.asentamientos.get(&u64::from(a)) {
                        let locales = politica::CARGOS.into_iter().filter(|&c| plaza.cargos.es_titular(c, h));
                        cargos.extend(locales.map(|c| format!("{}@{}", c.clave(), ids::asentamiento(u64::from(a)))));
                    }
                }
                Miembro { heroe: h, residencia, cargos, participacion: suma.get(&h).copied().unwrap_or(0), clase: heroe.map(|x| x.clase(&e.reglas.economia.militar).to_owned()).unwrap_or_default() }
            })
            .collect()
    }

    pub(super) fn sumar_participacion(&mut self, origen: Origen, plaza: u64, heroes: &[u64], puntos: u64) {
        let Some(f) = self.estado.asentamientos.get(&plaza).map(|a| a.faccion) else { return };
        let heroes: Vec<u64> = heroes.iter().copied().filter(|&h| !self.es_marcado(h)).collect();
        if heroes.is_empty() || puntos == 0 {
            return;
        }
        for tabla in [&mut self.estado.participacion, &mut self.estado.actividad.semana] {
            let de_la_plaza = tabla.entry(plaza).or_default();
            for &h in &heroes {
                *de_la_plaza.entry(h).or_insert(0) += puntos;
            }
        }
        for &h in &heroes {
            self.estado.actividad.origenes.entry(h).or_default()[origen as usize] += puntos;
            self.tr.tocar(Clase::Heroe, h);
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tr.tocar(Clase::Faccion, u64::from(f));
    }

    pub(crate) fn guarnicion_al_dia(&self, heroe: u64) -> u64 {
        self.ritmo_de_guardia(heroe).values().sum::<u64>() * self.estado.reglas.economia.participacion.guarnicion_al_dia / 1_000
    }

    pub(super) fn participacion_de_batalla(&mut self, defendidas: &[u64], defensores: &[u64], ganadores: &[u64]) {
        let r = self.estado.reglas.economia.participacion.clone();
        let mut sin_repetir: Vec<u64> = defensores.to_vec();
        sin_repetir.sort_unstable();
        sin_repetir.dedup();
        let mut plazas = defendidas.to_vec();
        plazas.sort_unstable();
        plazas.dedup();
        let mut vencedores = ganadores.to_vec();
        vencedores.sort_unstable();
        vencedores.dedup();
        for plaza in plazas {
            self.sumar_participacion(Origen::Batalla, plaza, &sin_repetir, r.defensa);
        }
        let mut por_plaza: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for &h in ganadores {
            if let Some(Residencia::Asentamiento(a)) = self.heroe(h).and_then(|hn| hn.heroe.residencia) {
                let v = por_plaza.entry(u64::from(a)).or_default();
                if !v.contains(&h) {
                    v.push(h);
                }
            }
        }
        for (plaza, heroes) in por_plaza {
            self.sumar_participacion(Origen::Batalla, plaza, &heroes, r.batalla_ganada);
        }
    }

    pub(super) fn participacion_sin_heroe(&mut self, t: Instante, plaza: u64, duenos: &[u64], presentes: &[u64]) {
        let r = self.estado.reglas.economia.participacion.clone();
        let dia = t.div_euclid(DIA);
        let ausentes: BTreeSet<u64> = duenos.iter().copied().filter(|h| !presentes.contains(h) && self.heroe(*h).is_some()).collect();
        for h in ausentes {
            let hoy = self.estado.actividad.sin_heroe.get(&h).filter(|x| x.0 == dia).map_or(0, |x| x.1);
            let puntos = r.batalla_sin_heroe.min(r.sin_heroe_al_dia.saturating_sub(hoy));
            if puntos > 0 {
                self.estado.actividad.sin_heroe.insert(h, (dia, hoy + puntos));
                self.sumar_participacion(Origen::SinHeroe, plaza, &[h], puntos);
            }
        }
    }

    pub(super) fn participacion_sin_heroe_en_su_casa(&mut self, t: Instante, duenos: &[u64], presentes: &[u64]) {
        for h in duenos.iter().copied().collect::<BTreeSet<u64>>() {
            if let Some(Residencia::Asentamiento(a)) = self.heroe(h).and_then(|hn| hn.heroe.residencia) {
                self.participacion_sin_heroe(t, u64::from(a), &[h], presentes);
            }
        }
    }

    fn ritmo_de_guardia(&self, heroe: u64) -> BTreeMap<u64, u64> {
        let mut ritmo = BTreeMap::new();
        let Some(h) = self.heroe(heroe).filter(|_| !self.es_marcado(heroe)) else { return ritmo };
        let casa = match h.heroe.residencia {
            Some(Residencia::Asentamiento(a)) if !self.es_personal(heroe) => Some(u64::from(a)),
            _ => None,
        };
        let mut puestos: BTreeMap<(u8, u64), i64> = BTreeMap::new();
        for s in h.heroe.escuadras.iter().filter(|s| s.con_soldados()) {
            let puesto = match (s.contenedor, casa) {
                (Contenedor::Plaza(x), _) => (0, x),
                (Contenedor::Campamento, Some(x)) if s.en_guarnicion => (0, x),
                (Contenedor::Pueblo(x), _) => (1, x),
                (Contenedor::Avanzada(x), _) => (2, x),
                _ => continue,
            };
            let mr = &self.estado.reglas.economia.militar;
            let entera = mr.tropas.tropa(s.tropa).unidades;
            *puestos.entry(puesto).or_insert(0) += militar::liderazgo::coste(mr, s.tropa) * s.cantidad.min(entera) * LLENO as i64 / entera;
        }
        let mut libre = LLENO;
        for ((clase, x), coste) in puestos {
            let (plaza, cupo) = match clase {
                0 => (Some(x), self.cupo_de_guarnicion(x)),
                1 => (self.pueblo(x).map(|(madre, _)| madre), self.cupo_de_guarnicion_de_pueblo(x)),
                _ => (self.avanzada(x).and_then(|(madre, _)| madre), self.cupo_de_guarnicion_de_avanzada(x)),
            };
            let (Some(plaza), Some(cupo)) = (plaza, cupo.filter(|&c| c > 0)) else { continue };
            if self.estado.asentamientos.get(&plaza).is_some_and(|a| h.faccion == Some(a.faccion)) {
                let parte = (coste.unsigned_abs() / cupo.unsigned_abs()).min(libre);
                libre -= parte;
                *ritmo.entry(plaza).or_insert(0) += parte;
            }
        }
        ritmo
    }

    fn mirar_guardia(&mut self, t: Instante, heroe: u64) {
        let ritmo = self.ritmo_de_guardia(heroe);
        if !self.estado.actividad.guardias.contains_key(&heroe) && ritmo.is_empty() {
            return;
        }
        let g = self.estado.actividad.guardias.entry(heroe).or_default();
        for (&plaza, &parte) in &g.ritmo {
            *g.acumulado.entry(plaza).or_insert(0) += parte * (t - g.desde).unsigned_abs();
        }
        (g.desde, g.ritmo) = (t, ritmo);
    }

    // shortcut: un cambio del cupo que no toca al héroe (una obra en la plaza) cuenta desde la medianoche siguiente, mirar también las plazas tocadas si se abusa
    pub(super) fn vigilar_participacion(&mut self, t: Instante) {
        let tocados: Vec<u64> = self.tr.tocados.de(Clase::Heroe).to_vec();
        for h in tocados {
            self.mirar_guardia(t, h);
        }
        let hoy = t.div_euclid(DIA);
        let cupo_gastado = self.estado.encargos.cupos.values().any(|c| c.gastado(hoy));
        let a = &mut self.estado.actividad;
        if !a.cita && (cupo_gastado || !(a.guardias.is_empty() && a.semana.is_empty() && a.destacados.is_empty())) {
            a.cita = true;
            let clave = self.estado.generaciones.clave(entidad_participacion());
            self.estado.cola.programar((t.div_euclid(DIA) + 1) * DIA, PRIO_ENCARGO, clave, Carga::Participacion);
        }
    }

    pub(super) fn cita_de_participacion(&mut self, t: Instante) {
        self.estado.actividad.cita = false;
        let r = self.estado.reglas.economia.participacion.clone();
        let guardias: Vec<u64> = self.estado.actividad.guardias.keys().copied().collect();
        for h in guardias {
            self.mirar_guardia(t, h);
            let Some(g) = self.estado.actividad.guardias.get_mut(&h) else { continue };
            g.desde = t;
            let acumulado = std::mem::take(&mut g.acumulado);
            for (plaza, n) in acumulado {
                self.sumar_participacion(Origen::Guarnicion, plaza, &[h], r.guarnicion_al_dia * n / (DIA.unsigned_abs() * LLENO));
            }
        }
        self.estado.actividad.guardias.retain(|_, g| !g.ritmo.is_empty());
        let dia = t.div_euclid(DIA);
        let plazas: Vec<u64> = self.estado.encargos.cupos.iter().filter(|x| x.1.gastado(dia - 1)).map(|x| *x.0).collect();
        self.tr.tocar_todos(Clase::Asentamiento, plazas);
        let sin_ti = self.estado.actividad.sin_heroe.iter().filter(|x| x.1 .0 != dia).map(|x| *x.0);
        let del_tablon = self.estado.encargos.dias.iter().filter(|x| x.1.dia == dia - 1).map(|x| *x.0);
        let heroes: Vec<u64> = sin_ti.chain(del_tablon).collect();
        self.tr.tocar_todos(Clase::Heroe, heroes);
        self.estado.actividad.sin_heroe.retain(|_, x| x.0 == dia);
        if dia % 7 == 0 {
            self.cantar_la_semana(t, r.destacados);
        }
    }

    fn cantar_la_semana(&mut self, t: Instante, destacados: usize) {
        let con_semana = std::mem::take(&mut self.estado.actividad.origenes);
        self.tr.tocar_todos(Clase::Heroe, con_semana.into_keys());
        for plaza in std::mem::take(&mut self.estado.actividad.destacados).into_keys() {
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        for (plaza, heroes) in std::mem::take(&mut self.estado.actividad.semana) {
            let Some(f) = self.estado.asentamientos.get(&plaza).map(|a| a.faccion) else { continue };
            let mut orden: Vec<(u64, u64)> = heroes.into_iter().collect();
            orden.sort_by_key(|&(h, puntos)| (Reverse(puntos), h));
            orden.truncate(destacados);
            let lista = orden.iter().map(|&(h, _)| Dato::Texto(ids::heroe(h))).collect();
            let valores = vec![("asentamientoId", Dato::Texto(ids::asentamiento(plaza))), ("heroeIds", Dato::Lista(lista))];
            let evento = EventoNucleo { facciones: vec![f], valores, ..EventoNucleo::nuevo("participacion.semana", t, vec![]) };
            self.tr.emitir(&self.estado, evento);
            self.estado.actividad.destacados.insert(plaza, orden);
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
    }

    pub(super) fn heroes_de_escolta(&self, escolta: &[Escuadra]) -> Vec<u64> {
        let mut v: Vec<u64> = escolta.iter().filter(|s| s.con_soldados()).filter_map(|s| self.escuadra(s.id).map(|(h, _)| h.heroe.id)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

#[cfg(test)]
mod pruebas;

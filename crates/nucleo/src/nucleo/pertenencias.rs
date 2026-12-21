use super::*;
use crate::estado::Pertenencia;
use crate::proyeccion::ambito::Ambito;
use crate::proyeccion::audiencia::{self, CLASES};
use std::collections::BTreeSet;

pub(super) type Mapa = BTreeMap<(Clase, u64), Vec<Ambito>>;

fn escuadras_de(e: &Estado, heroe: u64) -> impl Iterator<Item = (u64, Vec<Ambito>)> + '_ {
    let ambitos = audiencia::de(e, Clase::Heroe, heroe);
    e.militar.heroes.get(&heroe).into_iter().flat_map(|h| &h.heroe.escuadras).map(move |s| (s.id, ambitos.clone()))
}

fn de_escuadra(e: &Estado, escuadra: u64) -> Vec<Ambito> {
    e.militar.heroes.values().find(|h| h.heroe.escuadra(escuadra).is_some()).map(|h| audiencia::de(e, Clase::Heroe, h.heroe.id)).unwrap_or_default()
}

fn de_todo(e: &Estado) -> Mapa {
    let mut m = Mapa::new();
    for clase in CLASES {
        let ahora: Vec<(u64, Vec<Ambito>)> = if clase == Clase::Escuadra {
            e.militar.heroes.keys().flat_map(|&h| escuadras_de(e, h)).collect()
        } else {
            audiencia::todas(e, clase).into_iter().map(|id| (id, audiencia::de(e, clase, id))).collect()
        };
        m.extend(ahora.into_iter().filter(|(_, a)| !a.is_empty()).map(|(id, a)| ((clase, id), a)));
    }
    m
}

impl Nucleo {
    pub fn seguir_pertenencias(&mut self) {
        if self.pertenencias.is_some() {
            return;
        }
        self.pertenencias = Some(de_todo(&self.estado));
        self.pertenencias_desde = self.estado.version;
        self.seguir_interiores();
    }

    pub fn pertenencias_desde(&self) -> u64 {
        self.pertenencias_desde
    }

    pub fn entidades_de(&self, ambito: Ambito) -> Vec<(Clase, u64)> {
        self.pertenencias.iter().flatten().filter(|(_, a)| a.contains(&ambito)).map(|(&k, _)| k).collect()
    }

    pub(super) fn cerrar_pertenencias(&mut self, tocados: &Tocados) -> Vec<Pertenencia> {
        let Some(mut mapa) = self.pertenencias.take() else { return Vec::new() };
        let e = &self.estado;
        let mut ahora: Mapa = BTreeMap::new();
        for clase in CLASES.into_iter().filter(|&c| c != Clase::Escuadra) {
            ahora.extend(tocados.de(clase).iter().map(|&id| ((clase, id), audiencia::de(e, clase, id))));
        }
        for x in tocados.de(Clase::Ejercito).iter().filter_map(|id| e.ejercitos.get(id)) {
            for &c in &x.caravanas_adjuntas {
                ahora.entry((Clase::Caravana, c)).or_insert_with(|| audiencia::de(e, Clase::Caravana, c));
            }
        }
        for &h in tocados.de(Clase::Heroe) {
            ahora.extend(escuadras_de(e, h).map(|(s, a)| ((Clase::Escuadra, s), a)));
        }
        for &s in tocados.de(Clase::Escuadra) {
            ahora.entry((Clase::Escuadra, s)).or_insert_with(|| de_escuadra(e, s));
        }
        let antes_de = |c: Clase, id: u64| mapa.get(&(c, id)).map_or(&[][..], Vec::as_slice);
        let cambia = |clase: Clase, relevante: &dyn Fn(u64, &[Ambito]) -> bool| ahora.iter().any(|(&(c, id), a)| c == clase && a.as_slice() != antes_de(c, id) && relevante(id, antes_de(c, id)));
        let cuenta_con_varios = |id: u64, antes: &[Ambito]| !antes.is_empty() || e.militar.heroes.get(&id).is_some_and(|h| e.militar.heroes.values().filter(|o| o.cuenta == h.cuenta).count() > 1);
        let mut revisar: BTreeSet<Clase> = BTreeSet::new();
        let dueno = |a: &[Ambito]| a.iter().filter(|x| matches!(x, Ambito::Faccion(_))).copied().collect::<Vec<_>>();
        let cambia_de_dueno = ahora.iter().any(|(&(c, id), a)| c == Clase::Asentamiento && !antes_de(c, id).is_empty() && dueno(a) != dueno(antes_de(c, id)));
        if cambia_de_dueno {
            revisar.extend([Clase::Pueblo, Clase::Avanzada, Clase::OrdenMercado, Clase::Acuerdo, Clase::Caravana]);
        }
        if cambia(Clase::Heroe, &cuenta_con_varios) {
            revisar.extend([Clase::Ejercito, Clase::Escuadra, Clase::Caravana]);
        }
        for clase in revisar {
            let conocidas: Vec<u64> = mapa.range((clase, 0)..=(clase, u64::MAX)).map(|(&(_, id), _)| id).collect();
            if clase == Clase::Escuadra {
                for &h in e.militar.heroes.keys() {
                    for (s, a) in escuadras_de(e, h) {
                        ahora.entry((clase, s)).or_insert(a);
                    }
                }
                for s in conocidas {
                    ahora.entry((clase, s)).or_insert_with(|| de_escuadra(e, s));
                }
            } else {
                for id in audiencia::todas(e, clase).into_iter().chain(conocidas) {
                    ahora.entry((clase, id)).or_insert_with(|| audiencia::de(e, clase, id));
                }
            }
        }
        let mut registro = Vec::new();
        for ((clase, id), a) in ahora {
            let antes = if a.is_empty() { mapa.remove(&(clase, id)) } else { mapa.insert((clase, id), a.clone()) }.unwrap_or_default();
            let quitan: Vec<Ambito> = antes.iter().filter(|x| !a.contains(x)).copied().collect();
            let anotar = if tocados.contiene(clase, id) { !a.is_empty() || !quitan.is_empty() } else { a != antes };
            if anotar {
                registro.push(Pertenencia { clase, id, ahora: a, quitan });
            }
        }
        self.pertenencias = Some(mapa);
        registro
    }
}

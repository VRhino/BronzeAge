use super::ambito::Ambito;
use crate::estado::{Clase, Estado};
use crate::estado_militar::HeroeNucleo;
use ::mercenarios::Objetivo;
use std::collections::BTreeSet;

pub const CLASES: [Clase; 17] = [
    Clase::Ejercito,
    Clase::Asentamiento,
    Clase::Faccion,
    Clase::Heroe,
    Clase::Escuadra,
    Clase::Caravana,
    Clase::Acuerdo,
    Clase::OrdenMercado,
    Clase::Pueblo,
    Clase::Avanzada,
    Clase::Convocatoria,
    Clase::Batalla,
    Clase::Relacion,
    Clase::Propuesta,
    Clase::Residente,
    Clase::Grupo,
    Clase::Cerco,
];

pub fn heroe_de_sesion(e: &Estado, cuenta: &str) -> Option<u64> {
    e.militar.heroes_de_cuenta(cuenta).iter().filter_map(|h| e.militar.heroes.get(h)).min_by_key(|h| (h.sintetico, h.heroe.id)).map(|h| h.heroe.id)
}

pub fn principal(e: &Estado, h: &HeroeNucleo) -> Option<u64> {
    if h.sintetico {
        heroe_de_sesion(e, &h.cuenta)
    } else {
        Some(h.heroe.id)
    }
}

fn heroes_de(e: &Estado, ids: impl IntoIterator<Item = u64>) -> Vec<Ambito> {
    ids.into_iter().filter_map(|h| e.militar.heroes.get(&h)).filter_map(|h| principal(e, h)).map(Ambito::Heroe).collect()
}

fn faccion_de_plaza(e: &Estado, plaza: u64) -> Option<Ambito> {
    e.asentamientos.get(&plaza).map(|a| Ambito::Faccion(a.faccion))
}

fn mercenarios_con_objetivo(e: &Estado, faccion: u32, o: Objetivo) -> Vec<Ambito> {
    let marcados = e.politica.facciones.get(faccion).into_iter().flat_map(|f| f.marcas.keys().copied());
    heroes_de(e, marcados.filter(|&m| e.mercenario_con_objetivo(m, o)))
}

pub fn de(e: &Estado, clase: Clase, id: u64) -> Vec<Ambito> {
    let mut v: Vec<Ambito> = Vec::new();
    match clase {
        Clase::Ejercito => {
            if let Some(x) = e.ejercitos.get(&id) {
                v = heroes_de(e, x.columna.participantes.iter().map(|p| p.heroe));
                v.extend(x.columna.faccion.into_iter().flat_map(|f| mercenarios_con_objetivo(e, f, Objetivo::Ejercito(id))));
            }
        }
        Clase::Heroe => v.extend(e.militar.heroes.get(&id).and_then(|h| principal(e, h)).map(Ambito::Heroe)),
        Clase::Escuadra => unreachable!("el ámbito de una escuadra es el de su dueño"),
        Clase::Caravana => {
            if let Some(c) = e.comercio.caravana(id) {
                let en_columna = e.ejercitos.values().find(|x| x.caravanas_adjuntas.contains(&id)).into_iter().flat_map(|x| x.columna.participantes.iter().map(|p| p.heroe));
                v = heroes_de(e, en_columna.chain(c.escolta.iter().map(|s| s.heroe)).chain(c.escolta_mercenarios.iter().copied()));
                let duena = faccion_de_plaza(e, u64::from(c.origen));
                v.extend(duena);
                if let Some(Ambito::Faccion(f)) = duena {
                    v.extend(mercenarios_con_objetivo(e, f, Objetivo::Caravana(id)));
                }
            } else if let Some(c) = e.fundacion.caravanas.get(&id) {
                let en_columna = match c.situacion {
                    crate::estado_fundacion::Situacion::Adjunta(x) => e.ejercitos.get(&x).map(|x| x.columna.participantes.iter().map(|p| p.heroe).collect()).unwrap_or_default(),
                    _ => Vec::new(),
                };
                v = heroes_de(e, en_columna.into_iter().chain([c.titular]));
                v.extend(c.faccion.map(Ambito::Faccion));
            }
        }
        Clase::Batalla => {
            if let Some(b) = e.batallas.batallas.get(&id) {
                let combatientes = b.heroes_que_combaten().filter_map(|h| e.militar.heroes.get(&h)).filter_map(|h| h.faccion);
                v.push(Ambito::Batalla(id));
                v.extend(b.ticket.atacante.faccion.into_iter().chain(b.ticket.defensor.faccion).chain(combatientes).map(Ambito::Faccion));
            }
        }
        Clase::Asentamiento => {
            v.extend(faccion_de_plaza(e, id));
            v.extend(e.asentamientos.get(&id).into_iter().flat_map(|a| mercenarios_con_objetivo(e, a.faccion, Objetivo::Plaza(id))));
        }
        Clase::Pueblo => {
            if let Some(a) = e.asentamientos.values().find(|a| a.economia.pueblo(id).is_some()) {
                v.extend([Ambito::Faccion(a.faccion), Ambito::Asentamiento(a.id)]);
                v.extend(mercenarios_con_objetivo(e, a.faccion, Objetivo::Pueblo(id)));
            }
        }
        Clase::Avanzada => {
            if let Some(a) = e.asentamientos.values().find(|a| a.economia.avanzada(id).is_some()) {
                v.push(Ambito::Faccion(a.faccion));
                v.extend(mercenarios_con_objetivo(e, a.faccion, Objetivo::Avanzada(id)));
            }
        }
        Clase::OrdenMercado => v.extend(e.comercio.libro.ordenes.iter().chain(&e.comercio.libro.historial).find(|o| o.id == id).and_then(|o| faccion_de_plaza(e, u64::from(o.asentamiento)))),
        Clase::Convocatoria => {
            if let Some(c) = e.militar.convocatorias.get(&id) {
                v.push(Ambito::Faccion(c.faccion));
                v.extend(mercenarios_con_objetivo(e, c.faccion, Objetivo::Convocatoria(id)));
            }
        }
        Clase::Acuerdo => v.extend(e.comercio.acuerdo(id).into_iter().flat_map(|a| [a.a, a.b]).filter_map(|p| faccion_de_plaza(e, u64::from(p)))),
        Clase::Faccion => {
            if existe_faccion(e, id as u32) {
                v.push(Ambito::Faccion(id as u32));
                v.extend(heroes_de(e, e.politica.facciones.get(id as u32).into_iter().flat_map(|f| f.marcas.keys().copied())));
            }
        }
        Clase::Relacion => v.extend(e.politica.relaciones.get(id).into_iter().flat_map(|r| [Ambito::Faccion(r.a), Ambito::Faccion(r.b)])),
        Clase::Propuesta => v.extend(e.politica.propuestas.get(id).into_iter().flat_map(|p| {
            let (a, b) = p.clase.par();
            [Ambito::Faccion(a), Ambito::Faccion(b)]
        })),
        Clase::Residente => v.extend(e.residentes.get(id as u32).map(|a| Ambito::Faccion(a.faccion))),
        Clase::Grupo => v = heroes_de(e, e.grupos.grupos.get(&id).into_iter().flat_map(|g| g.miembros.iter().copied())),
        Clase::Cerco => v.extend(e.cercos.cercos.get(&id).into_iter().flat_map(|c| [Ambito::Faccion(c.atacante), Ambito::Faccion(c.defensor)])),
        Clase::Campamento | Clase::Bandidos | Clase::Interior | Clase::Titulo | Clase::Tecnologia => {}
    }
    v.sort_unstable();
    v.dedup();
    v
}

pub fn facciones(e: &Estado) -> BTreeSet<u32> {
    e.politica
        .facciones
        .iter()
        .map(|f| &f.id)
        .chain(e.comercio.reputacion.keys())
        .chain(e.tecnologia.por_faccion.keys())
        .copied()
        .chain(e.politica.relaciones.iter().flat_map(|r| [r.a, r.b]))
        .chain(e.militar.heroes.values().filter_map(|h| h.faccion))
        .chain(e.asentamientos.values().map(|a| a.faccion))
        .collect()
}

pub fn existe_faccion(e: &Estado, f: u32) -> bool {
    e.politica.facciones.existe(f)
        || e.comercio.reputacion.contains_key(&f)
        || e.tecnologia.por_faccion.contains_key(&f)
        || e.politica.relaciones.activas().any(|r| r.incluye(f))
        || e.militar.heroes.values().any(|h| h.faccion == Some(f))
        || e.asentamientos.values().any(|a| a.faccion == f)
}

pub fn todas(e: &Estado, clase: Clase) -> Vec<u64> {
    match clase {
        Clase::Ejercito => e.ejercitos.keys().copied().collect(),
        Clase::Asentamiento => e.asentamientos.keys().copied().collect(),
        Clase::Faccion => facciones(e).into_iter().map(u64::from).collect(),
        Clase::Heroe => e.militar.heroes.keys().copied().collect(),
        Clase::Escuadra => unreachable!("las escuadras se recorren desde sus héroes"),
        Clase::Caravana => e.comercio.flota.iter().map(|c| c.id).chain(e.fundacion.caravanas.keys().copied()).collect(),
        Clase::Acuerdo => e.comercio.acuerdos.iter().map(|a| a.id).collect(),
        Clase::OrdenMercado => e.comercio.libro.ordenes.iter().chain(&e.comercio.libro.historial).map(|o| o.id).collect(),
        Clase::Pueblo => e.asentamientos.values().flat_map(|a| a.economia.pueblos.iter().map(|p| p.id)).collect(),
        Clase::Avanzada => e.asentamientos.values().flat_map(|a| a.economia.avanzadas.iter().map(|v| v.id)).collect(),
        Clase::Convocatoria => e.militar.convocatorias.keys().copied().collect(),
        Clase::Batalla => e.batallas.batallas.keys().copied().collect(),
        Clase::Relacion => e.politica.relaciones.activas().map(|r| r.id).collect(),
        Clase::Propuesta => e.politica.propuestas.iter().map(|p| p.id).collect(),
        Clase::Residente => e.residentes.aedas.iter().map(|a| u64::from(a.id)).collect(),
        Clase::Grupo => e.grupos.grupos.keys().copied().collect(),
        Clase::Cerco => e.cercos.cercos.keys().copied().collect(),
        Clase::Campamento | Clase::Bandidos | Clase::Interior | Clase::Titulo | Clase::Tecnologia => Vec::new(),
    }
}

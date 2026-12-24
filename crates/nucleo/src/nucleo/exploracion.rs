use super::*;
use crate::espacial::ojos_de_plaza;
use crate::memoria::{DatosSitio, EstadoSitio, Ficha, Memoria, Sitio, Vigia};
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada};
use base::Vertice;
use militar::columna;
use politica::{Facciones, Marca};
use std::collections::BTreeSet;
use vision::{recorrido, ultima_vez};

#[derive(Clone)]
struct Andante {
    faccion: Option<u32>,
    heroes: Vec<u64>,
    marcados: Vec<u64>,
    plan: Plan,
    quieto: Punto,
    caja: (Punto, Punto),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fijo {
    pub faccion: u32,
    pub centro: Punto,
    pub radio: Mil,
}

const LADO: Mil = 32_000;

#[derive(Clone, Default)]
struct Rejilla(BTreeMap<(i64, i64), Vec<Sitio>>);

impl Rejilla {
    fn celda(p: Punto) -> (i64, i64) {
        (p.x.div_euclid(LADO), p.y.div_euclid(LADO))
    }

    fn poner(&mut self, s: Sitio, p: Punto) {
        self.0.entry(Self::celda(p)).or_default().push(s);
    }

    fn quitar(&mut self, s: Sitio, p: Punto) {
        let c = Self::celda(p);
        if let Some(v) = self.0.get_mut(&c) {
            v.retain(|x| *x != s);
            if v.is_empty() {
                self.0.remove(&c);
            }
        }
    }

    fn en_caja(&self, a: Punto, b: Punto) -> impl Iterator<Item = Sitio> + '_ {
        let ((c0, f0), (c1, f1)) = (Self::celda(a), Self::celda(b));
        (f0..=f1).flat_map(move |f| self.0.range((c0, f)..=(c1, f)).filter(move |((_, g), _)| *g == f)).flat_map(|(_, v)| v.iter().copied())
    }
}

#[derive(Clone)]
pub(super) struct Ojos {
    columnas: BTreeMap<u64, Andante>,
    fijos: BTreeMap<Sitio, Fijo>,
    sitios: BTreeMap<Sitio, DatosSitio>,
    hijos: BTreeMap<u64, Vec<Sitio>>,
    por_sitio: Rejilla,
    por_fijo: Rejilla,
    radio_fijo: Mil,
}

impl Ojos {
    fn sitio(&mut self, s: Sitio, ahora: Option<DatosSitio>) {
        if let Some(d) = self.sitios.remove(&s) {
            self.por_sitio.quitar(s, d.posicion);
        }
        if let Some(d) = ahora {
            self.por_sitio.poner(s, d.posicion);
            self.sitios.insert(s, d);
        }
    }

    fn fijo(&mut self, s: Sitio, ahora: Option<Fijo>) {
        if let Some(o) = self.fijos.remove(&s) {
            self.por_fijo.quitar(s, o.centro);
        }
        if let Some(o) = ahora {
            self.fijos.insert(s, o);
            self.por_fijo.poner(s, o.centro);
            self.radio_fijo = self.radio_fijo.max(o.radio);
        }
    }

    fn sitios_en(&self, a: Punto, b: Punto) -> impl Iterator<Item = (Sitio, DatosSitio)> + '_ {
        self.por_sitio.en_caja(a, b).map(|s| (s, self.sitios[&s].clone())).filter(move |(_, d)| (a.x..=b.x).contains(&d.posicion.x) && (a.y..=b.y).contains(&d.posicion.y))
    }

    fn sitios_cerca(&self, centro: Punto, radio: Mil) -> Vec<(Sitio, DatosSitio)> {
        self.sitios_en(Punto::new(centro.x - radio, centro.y - radio), Punto::new(centro.x + radio, centro.y + radio)).filter(|(_, d)| cerca(centro, d.posicion, radio)).collect()
    }

    fn fijos_que_ven(&self, p: Punto) -> Vec<Fijo> {
        let r = self.radio_fijo;
        self.por_fijo.en_caja(Punto::new(p.x - r, p.y - r), Punto::new(p.x + r, p.y + r)).map(|s| self.fijos[&s]).filter(|o| cerca(o.centro, p, o.radio)).collect()
    }
}

fn andante(e: &Ejercito, facciones: &Facciones) -> Andante {
    let puntos: Vec<Vertice> = e.plan.vertices.iter().copied().chain(std::iter::once(Vertice { p: e.posicion, en: 0 })).collect();
    let heroes: Vec<u64> = e.columna.participantes.iter().map(|p| p.heroe).collect();
    let faccion = e.columna.faccion.filter(|_| !heroes.iter().all(|&h| facciones.marca_de(h) == Some(Marca::Sequito)));
    Andante { faccion, marcados: heroes.iter().copied().filter(|&h| facciones.marca_de(h).is_some()).collect(), heroes, plan: e.plan.clone(), quieto: e.posicion, caja: caja(&puntos, 0) }
}

fn en_caja(c: (Punto, Punto), p: Punto, radio: Mil) -> bool {
    (c.0.x - radio..=c.1.x + radio).contains(&p.x) && (c.0.y - radio..=c.1.y + radio).contains(&p.y)
}

pub(crate) fn cerca(a: Punto, b: Punto, radio: Mil) -> bool {
    let (x, y) = ((a.x - b.x) as i128, (a.y - b.y) as i128);
    x * x + y * y <= radio as i128 * radio as i128
}

fn caja(r: &[Vertice], radio: Mil) -> (Punto, Punto) {
    let (mut a, mut b) = (Punto::new(Mil::MAX, Mil::MAX), Punto::new(Mil::MIN, Mil::MIN));
    for v in r {
        a = Punto::new(a.x.min(v.p.x), a.y.min(v.p.y));
        b = Punto::new(b.x.max(v.p.x), b.y.max(v.p.y));
    }
    (Punto::new(a.x.saturating_sub(radio), a.y.saturating_sub(radio)), Punto::new(b.x.saturating_add(radio), b.y.saturating_add(radio)))
}

fn avistados<'a>(r: &'a [Vertice], radio: Mil, sitios: impl Iterator<Item = (Sitio, DatosSitio)> + 'a, desde: &'a BTreeMap<Sitio, Instante>) -> impl Iterator<Item = (Sitio, DatosSitio, Instante)> + 'a {
    let c = caja(r, radio);
    sitios.filter(move |(_, d)| (c.0.x..=c.1.x).contains(&d.posicion.x) && (c.0.y..=c.1.y).contains(&d.posicion.y)).filter_map(move |(s, d)| {
        let tope = desde.get(&s).copied().unwrap_or(Instante::MIN);
        let tramo: Vec<Vertice> = match r.iter().position(|v| v.en >= tope) {
            Some(0) => r.to_vec(),
            Some(i) => std::iter::once(Vertice { p: base::interpolar(r[i - 1], r[i], tope), en: tope }).chain(r[i..].iter().copied()).collect(),
            None => return None,
        };
        ultima_vez(&tramo, d.posicion, radio).map(|t| (s, d, t))
    })
}

fn datos_de_plaza(a: &crate::estado::Asentamiento, zona: Arc<Vec<Vec<Punto>>>) -> DatosSitio {
    DatosSitio { faccion: a.faccion, posicion: a.posicion, nivel: a.nivel(), zona, estado: EstadoSitio::Activo, nombre: a.nombre.clone() }
}

fn datos_de_pueblo(faccion: u32, posicion: Punto, p: &asentamiento::pueblos::Pueblo) -> DatosSitio {
    DatosSitio { faccion, posicion, nivel: 0, zona: Arc::default(), estado: if p.activo() { EstadoSitio::Activo } else { EstadoSitio::EnObra }, nombre: String::new() }
}

fn datos_de_avanzada(faccion: u32, x: &Avanzada) -> DatosSitio {
    let estado = if x.obra.is_some() || x.estado == EstadoAvanzada::EnConstruccion {
        EstadoSitio::EnObra
    } else if x.en_ruinas() {
        EstadoSitio::EnRuinas
    } else {
        EstadoSitio::Activo
    };
    DatosSitio { faccion, posicion: x.posicion, nivel: x.etapa.indice() as u32 + 1, zona: Arc::default(), estado, nombre: String::new() }
}

impl Nucleo {
    pub(crate) fn radio_de_vista(&self, e: &Ejercito) -> Mil {
        columna::alcance_de_vista(&self.estado.reglas.economia.militar, self.escuadras_de_columna(e.id))
    }

    pub(crate) fn datos_de_sitio(&self, s: Sitio) -> Option<DatosSitio> {
        let e = &self.estado;
        match s {
            Sitio::Plaza(id) => e.asentamientos.get(&id).map(|a| datos_de_plaza(a, self.tierra.contorno(id))),
            Sitio::Pueblo(id) => {
                let (madre, p) = self.pueblo(id)?;
                Some(datos_de_pueblo(e.asentamientos.get(&madre)?.faccion, self.posicion_de_pueblo(id)?, p))
            }
            Sitio::Avanzada(id) => {
                let (madre, v) = self.avanzada(id)?;
                let faccion = match madre {
                    Some(m) => e.asentamientos.get(&m)?.faccion,
                    None => 0,
                };
                Some(datos_de_avanzada(faccion, v))
            }
        }
    }

    fn sitios_con_datos(&self, a: &crate::estado::Asentamiento, zona: Arc<Vec<Vec<Punto>>>) -> Vec<(Sitio, DatosSitio)> {
        let nodos = self.geografia.as_ref().map_or(&[][..], |g| &g.mapa.nodos[..]);
        let mut v = vec![(Sitio::Plaza(a.id), datos_de_plaza(a, zona))];
        v.extend(a.economia.pueblos.iter().filter_map(|p| Some((Sitio::Pueblo(p.id), datos_de_pueblo(a.faccion, crate::economia::posicion_de_pueblo(nodos, p)?, p)))));
        v.extend(a.economia.avanzadas.iter().map(|x| (Sitio::Avanzada(x.id), datos_de_avanzada(a.faccion, x))));
        v
    }

    pub(crate) fn ojos_de<'a>(&'a self, a: &'a crate::estado::Asentamiento) -> impl Iterator<Item = (Sitio, Punto, Mil)> + 'a {
        let nodos = self.geografia.as_ref().map_or(&[][..], |g| &g.mapa.nodos[..]);
        ojos_de_plaza(&self.estado.reglas.economia.militar.vision, nodos, a, self.estado.ausencia.funciona(a))
    }

    fn fijos_de<'a>(&'a self, a: &'a crate::estado::Asentamiento) -> impl Iterator<Item = (Sitio, Fijo)> + 'a {
        self.ojos_de(a).map(|(s, centro, radio)| (s, Fijo { faccion: a.faccion, centro, radio }))
    }

    pub(crate) fn existe_sitio(&self, s: Sitio) -> bool {
        match &self.ojos {
            Some(o) => o.sitios.contains_key(&s),
            None => self.datos_de_sitio(s).is_some(),
        }
    }

    pub(crate) fn recorrido_pendiente(&self, e: &Ejercito, hasta: Instante) -> Option<(Vec<Vertice>, Mil)> {
        let v = self.estado.memoria.vigias.get(&e.id)?;
        Some((recorrido(&e.plan, e.posicion, v.desde, hasta), v.radio))
    }

    pub(crate) fn avistados_pendientes(&self, r: &[Vertice], radio: Mil) -> Vec<(Sitio, DatosSitio, Instante)> {
        let Some(o) = &self.ojos else { return Vec::new() };
        let c = caja(r, radio);
        avistados(r, radio, o.sitios_en(c.0, c.1), &self.estado.memoria.sitios).collect()
    }

    fn hijos_de(&self, a: u64) -> Vec<Sitio> {
        self.estado.asentamientos.get(&a).map_or_else(Vec::new, |p| p.economia.pueblos.iter().map(|x| Sitio::Pueblo(x.id)).chain(p.economia.avanzadas.iter().map(|x| Sitio::Avanzada(x.id))).collect())
    }

    fn madre_de(&self, s: Sitio) -> Option<u64> {
        match s {
            Sitio::Pueblo(id) => self.pueblo(id).map(|(m, _)| m),
            Sitio::Avanzada(id) => self.avanzada(id).and_then(|(m, _)| m),
            Sitio::Plaza(_) => None,
        }
    }

    pub(super) fn rehacer_ojos(&mut self) {
        if self.estado.memoria.rejilla.is_none() {
            self.ojos = None;
            return;
        }
        let mut ojos = Ojos {
            columnas: self.estado.ejercitos.values().map(|e| (e.id, andante(e, &self.estado.politica.facciones))).collect(),
            fijos: BTreeMap::new(),
            sitios: BTreeMap::new(),
            hijos: self.estado.asentamientos.keys().map(|&a| (a, self.hijos_de(a))).collect(),
            por_sitio: Rejilla::default(),
            por_fijo: Rejilla::default(),
            radio_fijo: 0,
        };
        for a in self.estado.asentamientos.values() {
            self.sitios_con_datos(a, self.tierra.contorno(a.id)).into_iter().for_each(|(s, d)| ojos.sitio(s, Some(d)));
            self.fijos_de(a).for_each(|(s, o)| ojos.fijo(s, Some(o)));
        }
        for x in self.estado.combate.huerfanas.values() {
            ojos.sitio(Sitio::Avanzada(x.id), Some(datos_de_avanzada(0, x)));
        }
        self.ojos = Some(ojos);
        let t = self.estado.ahora;
        let nuevas: Vec<(u64, Mil)> = self.estado.ejercitos.values().filter(|e| !self.estado.memoria.vigias.contains_key(&e.id)).map(|e| (e.id, self.radio_de_vista(e))).collect();
        for (id, radio) in nuevas {
            self.estado.memoria.vigias.insert(id, Vigia { desde: t, radio });
        }
    }

    pub(super) fn explorar(&mut self, t: Instante) {
        let tocados = &self.tr.tocados;
        if [Clase::Ejercito, Clase::Asentamiento, Clase::Pueblo, Clase::Avanzada, Clase::Heroe].iter().all(|&c| tocados.de(c).is_empty()) {
            return;
        }
        let Some(mut viejos) = self.ojos.take() else { return };
        let mut mem = std::mem::take(&mut self.estado.memoria);
        let (columnas_rejilla, filas_rejilla, lado) = mem.rejilla.expect("hay ojos solo con rejilla");
        let vacia = || vision::Mascara::nueva(columnas_rejilla, filas_rejilla, lado);

        let mut plazas: BTreeSet<u64> = tocados.de(Clase::Asentamiento).iter().copied().collect();
        let sueltos: Vec<Sitio> = tocados.de(Clase::Pueblo).iter().map(|&p| Sitio::Pueblo(p)).chain(tocados.de(Clase::Avanzada).iter().map(|&v| Sitio::Avanzada(v))).collect();
        plazas.extend(sueltos.iter().filter_map(|&s| self.madre_de(s)));
        let (mut nuevos_sitios, mut nuevos_fijos): (BTreeMap<Sitio, DatosSitio>, BTreeMap<Sitio, Fijo>) = (BTreeMap::new(), BTreeMap::new());
        let mut sitios: BTreeSet<Sitio> = sueltos.into_iter().collect();
        for &a in &plazas {
            sitios.insert(Sitio::Plaza(a));
            sitios.extend(viejos.hijos.get(&a).into_iter().flatten().copied());
            match self.estado.asentamientos.get(&a) {
                Some(p) => {
                    nuevos_sitios.extend(self.sitios_con_datos(p, self.tierra.contorno(a)));
                    nuevos_fijos.extend(self.fijos_de(p));
                    viejos.hijos.insert(a, self.hijos_de(a));
                }
                None => {
                    viejos.hijos.remove(&a);
                }
            }
        }
        sitios.extend(nuevos_sitios.keys().copied());
        for &s in &sitios {
            if let std::collections::btree_map::Entry::Vacant(v) = nuevos_sitios.entry(s) {
                if let Some(d) = self.datos_de_sitio(s) {
                    v.insert(d);
                }
            }
        }
        let cambiados: Vec<(Sitio, Option<DatosSitio>, Option<DatosSitio>)> =
            sitios.iter().map(|&s| (s, viejos.sitios.get(&s).cloned(), nuevos_sitios.get(&s).cloned())).filter(|(_, antes, ahora)| antes != ahora).collect();
        let fijos: Vec<(Sitio, Option<Fijo>, Option<Fijo>)> =
            sitios.iter().map(|&s| (s, viejos.fijos.get(&s).copied(), nuevos_fijos.get(&s).copied())).filter(|(_, antes, ahora)| antes != ahora).collect();

        for (s, antes, ahora) in &cambiados {
            let s = *s;
            if let (Sitio::Plaza(id), Some(d)) = (s, ahora) {
                if antes.as_ref().is_none_or(|a| a.faccion != d.faccion || a.zona != d.zona) {
                    let explorada = mem.exploracion.entry(d.faccion).or_insert_with(vacia);
                    self.tierra.celdas_de_plaza(id).for_each(|p| {
                        explorada.marcar_vision(p, 0);
                    });
                }
            }
            if let Some(d) = antes {
                let tope = mem.sitios.get(&s).copied().unwrap_or(Instante::MIN);
                for (id, ojo) in viejos.columnas.iter().filter(|(_, o)| o.faccion.is_some_and(|f| f != d.faccion)) {
                    let (Some(f), Some(v)) = (ojo.faccion, mem.vigias.get(id)) else { continue };
                    if !en_caja(ojo.caja, d.posicion, v.radio) {
                        continue;
                    }
                    if let Some(en) = ultima_vez(&recorrido(&ojo.plan, ojo.quieto, v.desde.max(tope), t), d.posicion, v.radio) {
                        mem.anotar(f, s, d.clone(), en);
                    }
                }
                for o in viejos.fijos_que_ven(d.posicion) {
                    mem.anotar(o.faccion, s, d.clone(), t);
                }
            }
            match ahora {
                Some(_) => mem.sitios.insert(s, t),
                None => mem.sitios.remove(&s),
            };
            viejos.sitio(s, ahora.clone());
        }

        let columnas: Vec<u64> = tocados.de(Clase::Ejercito).to_vec();
        for &id in &columnas {
            let (Some(ojo), Some(v)) = (viejos.columnas.get(&id), mem.vigias.get(&id).copied()) else { continue };
            let r = recorrido(&ojo.plan, ojo.quieto, v.desde, t);
            match ojo.faccion {
                Some(f) => {
                    mem.exploracion.entry(f).or_insert_with(vacia).barrer(&r, v.radio);
                    let c = caja(&r, v.radio);
                    let vistos: Vec<_> = avistados(&r, v.radio, viejos.sitios_en(c.0, c.1), &mem.sitios).collect();
                    for (s, d, en) in vistos {
                        mem.anotar(f, s, d, en);
                    }
                    let olvidar: Vec<Sitio> =
                        mem.recordado(f).into_iter().filter(|&(s, p, en)| !viejos.sitios.contains_key(&s) && ultima_vez(&r, p, v.radio).is_some_and(|visto| visto > en)).map(|(s, _, _)| s).collect();
                    for s in olvidar {
                        mem.olvidar(f, s);
                    }
                }
                None => {
                    for &h in &ojo.heroes {
                        let de_la_faccion = self.estado.militar.heroes.get(&h).and_then(|x| x.faccion).filter(|_| self.estado.politica.facciones.marca_de(h) != Some(Marca::Sequito));
                        let m = match de_la_faccion {
                            Some(f) => mem.exploracion.entry(f).or_insert_with(vacia),
                            None => mem.personal.entry(h).or_insert_with(vacia),
                        };
                        m.barrer(&r, v.radio);
                    }
                }
            }
            for &h in &ojo.marcados {
                mem.personal.entry(h).or_insert_with(vacia).barrer(&r, v.radio);
            }
        }

        for &(s, antes, ahora) in &fijos {
            if let Some(o) = antes {
                for (x, d) in viejos.sitios_cerca(o.centro, o.radio) {
                    mem.anotar(o.faccion, x, d, t);
                }
            }
            if let Some(o) = ahora {
                mem.exploracion.entry(o.faccion).or_insert_with(vacia).marcar_vision(o.centro, o.radio);
            }
            viejos.fijo(s, ahora);
        }

        if !cambiados.is_empty() || !fijos.is_empty() {
            let columnas_ven: Vec<(u32, Punto, Mil)> =
                if cambiados.is_empty() { Vec::new() } else { self.estado.ejercitos.values().filter_map(|e| Some((e.columna.faccion?, e.posicion_en(t), self.radio_de_vista(e)))).collect() };
            for (s, antes, ahora) in &cambiados {
                let s = *s;
                let Some(p) = ahora.as_ref().or(antes.as_ref()).map(|d| d.posicion) else { continue };
                let fijos_ven = viejos.fijos_que_ven(p).into_iter().map(|o| (o.faccion, o.centro, o.radio));
                for (f, _, _) in columnas_ven.iter().copied().filter(|(_, c, r)| cerca(*c, p, *r)).chain(fijos_ven) {
                    match ahora {
                        Some(d) => mem.anotar(f, s, d.clone(), t),
                        None => mem.olvidar(f, s),
                    }
                }
                if let Some(d) = ahora {
                    mem.olvidar(d.faccion, s);
                }
            }
            for o in fijos.iter().filter_map(|&(_, _, ahora)| ahora) {
                for (x, d) in viejos.sitios_cerca(o.centro, o.radio) {
                    mem.anotar(o.faccion, x, d, t);
                }
                let olvidar: Vec<Sitio> = mem.recordado(o.faccion).into_iter().filter(|&(x, p, _)| !viejos.sitios.contains_key(&x) && cerca(o.centro, p, o.radio)).map(|(x, _, _)| x).collect();
                for x in olvidar {
                    mem.olvidar(o.faccion, x);
                }
            }
        }

        for &id in &columnas {
            match self.estado.ejercitos.get(&id) {
                Some(e) => {
                    mem.vigias.insert(id, Vigia { desde: t, radio: self.radio_de_vista(e) });
                    viejos.columnas.insert(id, andante(e, &self.estado.politica.facciones));
                }
                None => {
                    mem.vigias.remove(&id);
                    viejos.columnas.remove(&id);
                }
            }
        }

        for &h in tocados.de(Clase::Heroe) {
            match self.estado.militar.heroes.get(&h).map(|x| x.faccion) {
                Some(Some(f)) if self.estado.politica.facciones.marca_de(h).is_none() => {
                    if let Some(p) = mem.personal.remove(&h) {
                        mem.exploracion.entry(f).or_insert_with(vacia).fundir(&p);
                    }
                }
                Some(_) => {}
                None => {
                    mem.personal.remove(&h);
                }
            }
        }

        self.estado.memoria = mem;
        self.ojos = Some(viejos);
    }
}

impl Memoria {
    pub(crate) fn anotar(&mut self, faccion: u32, s: Sitio, datos: DatosSitio, en: Instante) {
        if datos.faccion == faccion {
            return;
        }
        let de = self.fichas.entry(faccion).or_default();
        if de.get(&s).is_none_or(|f| en >= f.conocido_en) {
            de.insert(s, Ficha { datos, conocido_en: en });
        }
    }

    pub(crate) fn olvidar(&mut self, faccion: u32, s: Sitio) {
        if let Some(de) = self.fichas.get_mut(&faccion) {
            de.remove(&s);
            if de.is_empty() {
                self.fichas.remove(&faccion);
            }
        }
        if let (Sitio::Plaza(id), Some(de)) = (s, self.informes.get_mut(&faccion)) {
            de.remove(&id);
            if de.is_empty() {
                self.informes.remove(&faccion);
            }
        }
    }

    pub(crate) fn recordado(&self, f: u32) -> Vec<(Sitio, Punto, Instante)> {
        let fichas = self.fichas.get(&f).into_iter().flatten().map(|(&s, x)| (s, x.datos.posicion, x.conocido_en));
        fichas.chain(self.informes.get(&f).into_iter().flatten().map(|(&id, i)| (Sitio::Plaza(id), i.posicion, i.conocido_en))).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::proyeccion::vista::{Mirada, Perspectiva};
    use asentamiento::avanzadas::{Estado as EstadoAvanzada, Obra, TipoObra, Etapa};
    use asentamiento::pueblos::{Cultivo, EstadoPueblo, Pueblo, Sitio as SitioDePueblo};
    use base::MS_POR_MINUTO;
    use comercio::caravana::{Animal, Caravana, Carro, EstadoCaravana, TipoCarro};
    use politica::relaciones::{EstadoRelacion, RelacionPolitica, Relaciones, TipoRelacion};
    use vision::Rect;

    #[test]
    fn un_ojo_fijo_grande_ve_lo_que_queda_lejos_de_su_celda() {
        let mut o = Ojos { columnas: BTreeMap::new(), fijos: BTreeMap::new(), sitios: BTreeMap::new(), hijos: BTreeMap::new(), por_sitio: Rejilla::default(), por_fijo: Rejilla::default(), radio_fijo: 0 };
        o.fijo(Sitio::Plaza(1), Some(Fijo { faccion: 1, centro: Punto::new(0, 0), radio: 90_000 }));
        assert_eq!(o.fijos_que_ven(Punto::new(70_000, 0)).len(), 1);
        assert!(o.fijos_que_ven(Punto::new(91_000, 0)).is_empty());
    }

    const U: Mil = 1_000;
    const HORA: Instante = 3_600_000;

    struct Ojo {
        n: Nucleo,
        plaza: u64,
        base: Punto,
        lejos: Punto,
    }

    fn ojo() -> Option<Ojo> {
        let Some((n, plaza, _)) = super::super::tomada::pruebas::dos_plazas() else {
            eprintln!("sin artefacto de mundo real: se omite");
            return None;
        };
        let base = n.estado.asentamientos[&plaza].posicion;
        let lejos = Punto::new(base.x + 500 * U, base.y);
        Some(Ojo { n, plaza, base, lejos })
    }

    impl Ojo {
        fn ve_la(&self, faccion: u32, desde: Punto, d: Mil) -> bool {
            Mirada::de(&self.n, Perspectiva::Faccion(faccion)).ve(Punto::new(desde.x + d, desde.y))
        }

        fn ve(&self, desde: Punto, d: Mil) -> bool {
            self.ve_la(1, desde, d)
        }

        fn cambiar(&mut self, plaza: u64, f: impl FnOnce(&mut crate::estado::Asentamiento)) {
            f(self.n.estado.asentamientos.get_mut(&plaza).unwrap());
            self.n.tr.tocar(Clase::Asentamiento, plaza);
            let t = self.n.ahora();
            self.n.cerrar_version(t, true);
        }

        fn ve_justo(&self, desde: Punto, radio: Mil) -> bool {
            self.ve(desde, radio) && !self.ve(desde, radio + 1)
        }
    }

    fn pueblo(id: u64, pos: Punto, estado: EstadoPueblo) -> Pueblo {
        let sitio = SitioDePueblo::Punto { pos, fertilidad: 1_000_000, cultivo: Cultivo::Trigo };
        Pueblo { id, tipo: asentamiento::Tipo::Granja, sitio, nivel: 1, estado, mejora: None, rebano: None, almacen: asentamiento::Almacen::nuevo(1_000_000), carro: None, lleno: false, nombre: String::new(), incidente: None, saqueado_hasta: None }
    }

    fn avanzada(id: u64, posicion: Punto, etapa: Etapa) -> Avanzada {
        Avanzada { id, posicion, etapa, estado: EstadoAvanzada::Operativa, obra: None, almacen: asentamiento::Almacen::nuevo(0), incidente: None }
    }

    fn columna(o: &mut Ojo, faccion: u32, donde: Punto) -> (u64, u64) {
        let t = o.n.ahora();
        let col = o.n.crear_ejercito(t, "intruso", faccion, donde, 500, 100_000).unwrap();
        o.n.cerrar_version(t, true);
        (col, o.n.ejercito(col).unwrap().columna.lider)
    }

    fn crecer(o: &mut Ojo, radio: Mil) {
        let plaza = o.plaza;
        o.cambiar(plaza, |a| a.radio = radio);
    }

    fn tierra_sin_ojos(o: &Ojo) -> Punto {
        let m = Mirada::de(&o.n, Perspectiva::Faccion(1));
        o.n.tierra.celdas_de_plaza(o.plaza).filter(|&p| !m.ve(p)).max_by_key(|p| p.dist(o.base)).expect("hay tierra propia sin vigilar")
    }

    #[test]
    fn la_ficha_recordada_lleva_el_contorno_que_se_vio() {
        let Some(mut o) = ojo() else { return };
        let base = o.base;
        let (col, _) = columna(&mut o, 2, Punto::new(base.x + 10 * U, base.y));
        let visto = o.n.lazos_zona(o.plaza);
        let t = o.n.ahora();
        o.n.estado.ejercitos.remove(&col);
        o.n.tr.tocar(Clase::Ejercito, col);
        o.n.cerrar_version(t, true);
        crecer(&mut o, 60 * U);
        assert_ne!(o.n.lazos_zona(o.plaza), visto, "la tierra ha cambiado sin que nadie mire");
        let m = Mirada::de(&o.n, Perspectiva::Faccion(2));
        let todo = Rect { min: Punto::new(0, 0), max: Punto::new(Mil::MAX, Mil::MAX) };
        let fichas: Vec<_> = m.contenido(None, todo, &BTreeMap::new()).iter().filter_map(|v| v.cuerpo()).filter_map(|c| match c {
            contrato::v1::entidad::Cuerpo::FichaConocida(f) if f.asentamiento_id == crate::proyeccion::ids::asentamiento(o.plaza) => Some(f),
            _ => None,
        }).collect();
        assert_eq!(fichas.len(), 1);
        assert_eq!(fichas[0].zona, crate::proyeccion::contornos(&visto));
    }

    #[test]
    fn la_tierra_propia_queda_explorada_en_cuanto_es_tuya_sin_verla() {
        let Some(mut o) = ojo() else { return };
        for radio in [30, 70, 90] {
            crecer(&mut o, radio * U);
            let explorada = &o.n.estado.memoria.exploracion[&1];
            assert!(o.n.tierra.celdas_de_plaza(o.plaza).all(|p| explorada.explorado_en(p)), "radio {radio}");
        }
        let lejos = tierra_sin_ojos(&o);
        assert!(o.n.estado.memoria.exploracion[&1].explorado_en(lejos) && !o.ve(lejos, 0));
    }

    fn intruso_sin_ojos() -> Option<(Ojo, u64, u64)> {
        let mut o = ojo()?;
        crecer(&mut o, 70 * U);
        let lejos = tierra_sin_ojos(&o);
        let (col, heroe) = columna(&mut o, 2, lejos);
        assert_eq!(o.n.faccion_del_suelo(&[lejos]), [Some(1)], "dentro de la provincia");
        assert!(!o.ve(lejos, 0), "y fuera de todo ojo");
        Some((o, col, heroe))
    }

    #[test]
    fn una_columna_ajena_sin_ojos_no_viaja_en_la_vista() {
        let Some((mut o, col, heroe)) = intruso_sin_ojos() else { return };
        let se_ve = |n: &Nucleo| {
            let todo = Rect { min: Punto::new(0, 0), max: Punto::new(Mil::MAX, Mil::MAX) };
            let claves: Vec<_> = Mirada::de(n, Perspectiva::Faccion(1)).contenido(None, todo, &BTreeMap::new()).iter().map(|v| v.clave).collect();
            (claves.contains(&(contrato::v1::TipoEntidad::Ejercito as i32, col)), claves.contains(&(contrato::v1::TipoEntidad::Heroe as i32, heroe)))
        };
        assert_eq!(se_ve(&o.n), (false, false));
        let base = o.base;
        let t = o.n.ahora();
        o.n.estado.ejercitos.get_mut(&col).unwrap().posicion = base;
        o.n.tr.tocar(Clase::Ejercito, col);
        o.n.cerrar_version(t, true);
        assert_eq!(se_ve(&o.n), (true, true), "a la vista sí viaja");
    }

    #[test]
    fn una_columna_ajena_sin_ojos_no_viaja_en_los_ambitos() {
        use crate::estado::Clase;
        use crate::proyeccion::ambito::Ambito;
        let Some((o, col, heroe)) = intruso_sin_ojos() else { return };
        let suyo = o.n.estado.militar.heroes.values().find(|h| h.faccion == Some(1)).expect("un héroe de la dueña").heroe.id;
        for a in [Ambito::Faccion(1), Ambito::Asentamiento(o.plaza), Ambito::Heroe(suyo)] {
            let entidades = o.n.entidades_de(a);
            assert!(!entidades.contains(&(Clase::Ejercito, col)) && !entidades.contains(&(Clase::Heroe, heroe)), "{a:?}");
        }
    }

    #[test]
    fn una_columna_ajena_sin_ojos_no_viaja_en_el_directorio() {
        let Some((o, col, heroe)) = intruso_sin_ojos() else { return };
        let directorio = format!("{:?}", crate::proyeccion::propios::directorio_facciones(&o.n));
        for id in [crate::proyeccion::ids::ejercito(col), crate::proyeccion::ids::heroe(heroe)] {
            assert!(!directorio.contains(&format!("\"{id}\"")), "{directorio}");
        }
    }

    #[test]
    fn una_columna_ajena_sin_ojos_no_viaja_en_los_hechos() {
        let Some(mut o) = ojo() else { return };
        let (plaza, base, torre) = (o.plaza, o.base, Punto::new(o.lejos.x, o.lejos.y));
        let (col, _) = columna(&mut o, 2, base);
        let (en_la_torre, _) = columna(&mut o, 2, torre);
        o.cambiar(plaza, |a| a.economia.avanzadas.push(avanzada(9_200, torre, Etapa::Fuerte)));
        let entidad = crate::estado_combate::entidad_avanzada(9_200);
        let encuentros = |o: &mut Ojo, col: u64, otra: u64, codigo: &str| {
            o.n.tr.eventos.clear();
            let g = o.n.estado.generaciones.actual(otra);
            o.n.encuentro_vence(col, otra, g, o.n.ahora());
            o.n.tr.eventos.iter().filter(|e| e.codigo == codigo && e.ejercitos == [col]).count()
        };
        assert_eq!(encuentros(&mut o, col, plaza, "asentamiento.encuentro"), 1, "a la vista, se anuncia");
        assert_eq!(encuentros(&mut o, en_la_torre, entidad, "avanzada.encuentro"), 1);
        o.cambiar(plaza, |a| a.economia.avanzadas[0].estado = EstadoAvanzada::EnRuinas { invulnerable_hasta: None });
        assert_eq!(encuentros(&mut o, en_la_torre, entidad, "avanzada.encuentro"), 0, "unas ruinas no ven");
        o.n.quedar_tomada(MS_POR_MINUTO, plaza);
        o.n.cerrar_version(MS_POR_MINUTO, true);
        assert_eq!(encuentros(&mut o, col, plaza, "asentamiento.encuentro"), 0, "una ciudad tomada no ve");
    }

    #[test]
    fn la_ciudad_ve_20_en_todos_los_niveles() {
        let Some(mut o) = ojo() else { return };
        for radio in [30, 50, 70, 80, 90] {
            let plaza = o.plaza;
            o.cambiar(plaza, |a| a.radio = radio * U);
            assert!(o.ve_justo(o.base, 20 * U), "radio de zona {radio}");
        }
    }

    #[test]
    fn un_pueblo_terminado_ve_12_y_uno_marcado_no() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos) = (o.plaza, o.lejos);
        o.cambiar(plaza, |a| a.economia.pueblos.push(pueblo(9_001, lejos, EstadoPueblo::EnObra { completa_en: HORA })));
        assert!(!o.ve(lejos, 0));
        o.cambiar(plaza, |a| a.economia.pueblos[0].estado = EstadoPueblo::Activo);
        assert!(o.ve_justo(lejos, 12 * U));
        assert!(o.n.estado.memoria.exploracion[&1].explorado_en(Punto::new(lejos.x + 8 * U, lejos.y)), "el pueblo es un ojo fijo también para la memoria");
    }

    #[test]
    fn una_aldea_saqueada_no_ve_durante_12_horas_y_despues_si() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos) = (o.plaza, o.lejos);
        o.cambiar(plaza, |a| a.economia.pueblos.push(pueblo(9_001, lejos, EstadoPueblo::Activo)));
        let t = o.n.ahora();
        o.n.dejar_sin_sujetar(plaza, 9_001, t);
        o.n.cerrar_version(t, true);
        assert!(!o.ve(lejos, 0));
        o.n.avanzar_hasta(t + 12 * HORA - 1);
        assert!(!o.ve(lejos, 0));
        o.n.avanzar_hasta(t + 12 * HORA);
        assert!(o.ve_justo(lejos, 12 * U));
    }

    #[test]
    fn la_avanzada_ve_24_30_36_por_etapa_y_en_mejora_la_anterior() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos) = (o.plaza, o.lejos);
        o.cambiar(plaza, |a| a.economia.avanzadas.push(avanzada(9_200, lejos, Etapa::Atalaya)));
        for (etapa, radio) in [(Etapa::Atalaya, 24), (Etapa::Fuerte, 30), (Etapa::Ciudadela, 36)] {
            o.cambiar(plaza, |a| a.economia.avanzadas[0].etapa = etapa);
            assert!(o.ve_justo(lejos, radio * U), "{etapa:?}");
            let (_, v) = o.n.avanzada(9_200).unwrap();
            assert_eq!(crate::proyeccion::propios::avanzada(&o.n, Some(plaza), v).radio_vision, radio * U);
        }
        o.cambiar(plaza, |a| {
            a.economia.avanzadas[0].etapa = Etapa::Fuerte;
            a.economia.avanzadas[0].obra = Some(Obra { tipo: TipoObra::Mejorar, requerido: Default::default(), entregado: Default::default(), completa_en: Some(HORA) });
        });
        assert!(o.ve_justo(lejos, 30 * U));
    }

    #[test]
    fn una_ciudad_tomada_no_ve_ni_sus_pueblos_ni_avanzadas() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos, base) = (o.plaza, o.lejos, o.base);
        let torre = Punto::new(lejos.x, lejos.y + 100 * U);
        o.cambiar(plaza, |a| {
            a.economia.pueblos.push(pueblo(9_001, lejos, EstadoPueblo::Activo));
            a.economia.avanzadas.push(avanzada(9_200, torre, Etapa::Atalaya));
        });
        assert!(o.ve(base, 0) && o.ve(lejos, 0) && o.ve(torre, 0));
        o.n.quedar_tomada(MS_POR_MINUTO, plaza);
        o.n.cerrar_version(MS_POR_MINUTO, true);
        assert!(!o.ve(base, 0) && !o.ve(lejos, 0) && !o.ve(torre, 0));
        o.n.retomar_plaza(2 * MS_POR_MINUTO, plaza);
        o.n.cerrar_version(2 * MS_POR_MINUTO, true);
        assert!(o.ve(base, 0) && o.ve(torre, 0));
    }

    #[test]
    fn el_aliado_ve_con_los_pueblos_del_otro() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos) = (o.plaza, o.lejos);
        o.cambiar(plaza, |a| a.economia.pueblos.push(pueblo(9_001, lejos, EstadoPueblo::Activo)));
        assert!(!o.ve_la(2, lejos, 0));
        for tipo in [TipoRelacion::Alianza, TipoRelacion::Vasallaje] {
            for (a, b) in [(1, 2), (2, 1)] {
                let r = RelacionPolitica { id: 51, tipo, a, b, tributo: None, creada_en: 0, estado: EstadoRelacion::Activa, rota_por: None, rota_en: None, paz_propuesta_por: None, sin_rebelion_hasta: None };
                o.n.estado.politica.relaciones = Relaciones::desde([r]);
                assert!(o.ve_la(2, lejos, 12 * U), "{tipo:?} {a}-{b}");
            }
        }
    }

    #[test]
    fn la_caravana_grande_no_se_ve_desde_un_pueblo_y_si_desde_una_avanzada() {
        let Some(mut o) = ojo() else { return };
        let (plaza, lejos) = (o.plaza, o.lejos);
        let donde = Punto::new(lejos.x + 50 * U, lejos.y);
        let mut c = Caravana::nueva(9_300, plaza as u32, donde);
        c.estado = EstadoCaravana::Preparando;
        c.carros = vec![Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }; 3];
        o.n.estado.comercio.flota.push(c);
        o.cambiar(plaza, |a| a.economia.pueblos.push(pueblo(9_001, lejos, EstadoPueblo::Activo)));
        let se_ve = |n: &Nucleo| {
            let todo = Rect { min: Punto::new(0, 0), max: Punto::new(Mil::MAX, Mil::MAX) };
            Mirada::de(n, Perspectiva::Faccion(2)).contenido(None, todo, &BTreeMap::new()).iter().any(|v| v.clave == (contrato::v1::TipoEntidad::Caravana as i32, 9_300))
        };
        let espia = RelacionPolitica { id: 51, tipo: TipoRelacion::Alianza, a: 2, b: 3, tributo: None, creada_en: 0, estado: EstadoRelacion::Activa, rota_por: None, rota_en: None, paz_propuesta_por: None, sin_rebelion_hasta: None };
        o.n.estado.politica.relaciones = Relaciones::desde([espia]);
        let mut torre = o.n.estado.asentamientos[&plaza].clone();
        (torre.id, torre.faccion, torre.posicion) = (9_400, 3, Punto::new(lejos.x, lejos.y + 300 * U));
        torre.economia.pueblos = vec![pueblo(9_401, lejos, EstadoPueblo::Activo)];
        o.n.estado.asentamientos.insert(9_400, torre);
        assert!(!se_ve(&o.n), "a 50 u de un pueblo");
        let a = o.n.estado.asentamientos.get_mut(&9_400).unwrap();
        a.economia.pueblos.clear();
        a.economia.avanzadas = vec![avanzada(9_402, lejos, Etapa::Atalaya)];
        assert!(se_ve(&o.n), "a 50 u de una avanzada");
    }
}

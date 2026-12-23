use asentamiento::datos::{por, UNO};
use asentamiento::recintos::Recinto;
use asentamiento::recurso::{N, TODOS};
use asentamiento::Recurso;
use base::{Instante, Mil};
use comercio::caravana::EstadoCaravana;
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use nucleo::{Nucleo, ObjetivoAtaque};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Esc {
    pub tropa: Tropa,
    pub cantidad: i64,
    pub experiencia: Mil,
    pub nivel: u8,
    pub contenedor: Contenedor,
}

pub fn escuadras(n: &Nucleo) -> BTreeMap<u64, Esc> {
    let de = |s: &militar::escuadra::Escuadra| (s.id, Esc { tropa: s.tropa, cantidad: s.cantidad, experiencia: s.experiencia, nivel: s.nivel, contenedor: s.contenedor });
    let c = &n.estado().combate;
    n.heroes()
        .flat_map(|h| h.heroe.escuadras.iter().map(de))
        .chain(c.guarniciones.values().map(|g| de(&g.escuadra)))
        .chain(c.avanzadas.values().flat_map(|g| g.escuadras.iter().map(de)))
        .collect()
}

pub fn recursos(n: &Nucleo) -> [i64; N] {
    let mut v = [0i64; N];
    let e = n.estado();
    let mut sumar = |r: Recurso, q: i64| v[r.indice()] += q;
    for a in e.asentamientos.values() {
        for &r in TODOS.iter() {
            sumar(r, a.economia.almacen.disponible(r));
            a.economia.pueblos.iter().for_each(|p| sumar(r, p.almacen.disponible(r)));
            a.economia.avanzadas.iter().for_each(|x| sumar(r, x.almacen.disponible(r)));
        }
    }
    for x in e.combate.huerfanas.values() {
        TODOS.iter().for_each(|&r| sumar(r, x.almacen.disponible(r)));
    }
    e.cercos.cercos.values().flat_map(|c| c.almacen.iter()).for_each(|(&r, &q)| sumar(r, q));
    e.ejercitos.values().flat_map(|c| c.columna.carga.iter()).for_each(|(&r, &q)| sumar(r, q));
    e.comercio.flota.iter().flat_map(|c| c.contenido.iter()).for_each(|(&r, &q)| sumar(r, q));
    n.heroes().flat_map(|h| h.almacen_personal.iter().chain(h.carro.iter())).for_each(|(&r, &q)| sumar(r, q));
    v
}

pub const CHATARRA: [Recurso; 3] = [Recurso::ChatarraCobre, Recurso::ChatarraBronce, Recurso::ChatarraHierro];

type Serie = Option<(i64, bool)>;

pub fn serie(n: &Nucleo, objetivo: ObjetivoAtaque) -> Serie {
    let e = n.estado();
    let (c, cr) = (&e.combate, &e.reglas.economia.combate);
    match objetivo {
        ObjetivoAtaque::Pueblo(x) => c.guarniciones.get(&x).map(|g| (g.escuadra.cantidad, g.escuadra.cantidad >= cr.pueblos.mineros)),
        ObjetivoAtaque::Avanzada(x) => c.avanzadas.get(&x).filter(|g| !g.escuadras.is_empty()).map(|g| (g.escuadras.iter().map(|s| s.cantidad).sum(), !combate::avanzada::incompleta(cr, &g.escuadras))),
        _ => None,
    }
}

fn nacen(n: &Nucleo, objetivo: ObjetivoAtaque) -> i64 {
    let e = n.estado();
    let cr = &e.reglas.economia.combate;
    if serie(n, objetivo).is_some() {
        return 0;
    }
    match objetivo {
        ObjetivoAtaque::Pueblo(x) => n.pueblo(x).filter(|(_, p)| p.activo()).map_or(0, |_| cr.pueblos.mineros),
        ObjetivoAtaque::Avanzada(x) => n.avanzada(x).filter(|(_, a)| a.operativa()).map_or(0, |(_, a)| {
            combate::avanzada::composicion(cr, a.etapa, &n.tropas_elegidas_de_avanzada(x)).iter().map(|&t| e.reglas.economia.militar.tropas.tropa(t).unidades).sum()
        }),
        _ => 0,
    }
}

pub struct Antes {
    version: u64,
    escuadras: BTreeMap<u64, Esc>,
    heridos: BTreeMap<u64, Option<Instante>>,
    recursos: [i64; N],
    caravana: Option<(usize, i64, i64)>,
    recintos: Vec<Recinto>,
    serie: Option<(i64, bool)>,
    nacen: i64,
    carga_atacante: i64,
}

impl Antes {
    pub fn de(n: &Nucleo, columna: u64, objetivo: ObjetivoAtaque) -> Antes {
        let e = n.estado();
        let caravana = match objetivo {
            ObjetivoAtaque::Caravana(k) => e.comercio.caravana(k).map(|c| {
                let fraccion = e.reglas.economia.combate.numericas.carga_perdida_aguante;
                let salva = c.contenido.values().map(|&q| q - base::entero((q as i128 * fraccion as i128 / UNO as i128) as Mil)).sum();
                (c.carros.len(), c.contenido.values().sum(), salva)
            }),
            _ => None,
        };
        let recintos = match objetivo {
            ObjetivoAtaque::Asentamiento(p) => e.asentamientos.get(&p).map(|a| a.economia.recintos.clone()).unwrap_or_default(),
            _ => vec![],
        };
        Antes {
            version: n.version(),
            escuadras: escuadras(n),
            heridos: n.heroes().map(|h| (h.heroe.id, h.heroe.herido_hasta)).collect(),
            recursos: recursos(n),
            caravana,
            recintos,
            serie: serie(n, objetivo),
            nacen: nacen(n, objetivo),
            carga_atacante: e.ejercitos.get(&columna).map_or(0, |c| c.columna.carga.values().sum()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hecho {
    pub codigo: String,
    pub datos: Vec<(&'static str, i64)>,
}

impl Hecho {
    pub fn dato(&self, clave: &str) -> i64 {
        self.datos.iter().find(|(k, _)| *k == clave).map_or(0, |&(_, v)| v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViolacionesCombate {
    pub bajas: u64,
    pub ajenas: u64,
    pub experiencia: u64,
    pub heridos: u64,
    pub conservacion: u64,
    pub carros: u64,
    pub botin: u64,
    pub heroe_solo: u64,
    pub cascada: u64,
}

impl ViolacionesCombate {
    pub fn sumar(&mut self, o: &ViolacionesCombate) {
        self.bajas += o.bajas;
        self.ajenas += o.ajenas;
        self.experiencia += o.experiencia;
        self.heridos += o.heridos;
        self.conservacion += o.conservacion;
        self.carros += o.carros;
        self.botin += o.botin;
        self.heroe_solo += o.heroe_solo;
        self.cascada += o.cascada;
    }
}

#[derive(Debug, Default)]
pub struct Efecto {
    pub v: ViolacionesCombate,
    pub hechos: Vec<Hecho>,
    pub bajas_por_tropa: BTreeMap<Tropa, i64>,
    pub heridos: u64,
    pub serie: (Serie, Serie),
}

impl Efecto {
    pub fn combate(&self) -> Option<&Hecho> {
        del_combate(&self.hechos)
    }
}

fn del_combate(hechos: &[Hecho]) -> Option<&Hecho> {
    hechos.iter().find(|h| h.codigo.starts_with("combate.") && h.codigo != "combate.encuentro" || h.codigo == "cerco.salida")
}

fn perdida(antes: &BTreeMap<u64, Esc>, despues: &BTreeMap<u64, Esc>, ids: &[u64]) -> i64 {
    ids.iter().map(|id| antes[id].cantidad - despues.get(id).map_or(0, |e| e.cantidad)).sum()
}

pub struct Asalto {
    version: u64,
    plaza: u64,
    columnas: Vec<u64>,
    heroes: Vec<u64>,
    campamento: [i64; N],
    atacante: [i64; N],
    defensor: [i64; N],
    margen: [i64; N],
}

fn de_los_atacantes(n: &Nucleo, columnas: &[u64], heroes: &[u64]) -> [i64; N] {
    let mut v = [0i64; N];
    let cargas = columnas.iter().filter_map(|&c| n.estado().ejercitos.get(&c)).map(|c| &c.columna.carga);
    let suyos = heroes.iter().filter_map(|&h| n.heroe(h)).flat_map(|h| [&h.almacen_personal, &h.carro]);
    cargas.chain(suyos).flat_map(|x| x.iter()).for_each(|(&r, &q)| v[r.indice()] += q);
    v
}

fn de_la_plaza(n: &Nucleo, plaza: u64) -> [i64; N] {
    n.estado().asentamientos.get(&plaza).map_or([0; N], |a| std::array::from_fn(|i| a.economia.almacen.disponible(TODOS[i])))
}

pub fn creado_en_el_asalto(campamento: &[i64; N], atacante: [&[i64; N]; 2], defensor: [&[i64; N]; 2], margen: &[i64; N], botin: Mil, chatarra: i64, gana: bool) -> u64 {
    let (mut violaciones, mut metal_a, mut metal_d) = (0, 0, 0);
    for r in TODOS {
        let i = r.indice();
        let de_mas_a = atacante[1][i] - atacante[0][i] - campamento[i];
        let parte = if gana { 0 } else { por(campamento[i], botin) };
        let de_mas_d = defensor[1][i] - defensor[0][i] - margen[i] - parte;
        if CHATARRA.contains(&r) {
            (metal_a, metal_d) = (metal_a + de_mas_a.max(0), metal_d + de_mas_d.max(0));
        } else {
            violaciones += (de_mas_a > 0) as u64 + (campamento[i] > 0 && de_mas_d > 0) as u64;
        }
    }
    violaciones + (metal_a > if gana { chatarra } else { 0 }) as u64 + (metal_d > if gana { 0 } else { chatarra }) as u64
}

impl Asalto {
    pub fn antes(n: &Nucleo, cerco: u64) -> Option<Asalto> {
        let c = n.cerco(cerco)?;
        let heroes: Vec<u64> = n.heroes().filter(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco)).map(|h| h.heroe.id).collect();
        let mut columnas: Vec<u64> = heroes.iter().filter_map(|&h| n.estado().ejercito_de_heroe(h)).collect();
        columnas.sort_unstable();
        columnas.dedup();
        let mut campamento = [0i64; N];
        c.almacen.iter().for_each(|(&r, &q)| campamento[r.indice()] += q);
        // shortcut: al defensor solo se le miran los recursos que había en el campamento, con margen de un minuto de producción y lo que lleven sus caravanas; apretarlo cuando el núcleo publique lo que cambia de manos en un asalto
        let mut margen = n.estado().asentamientos.get(&c.plaza).map_or([0; N], |a| a.economia.tendencia.produccion);
        let de_la_ruta = n.estado().comercio.flota.iter().filter(|k| u64::from(k.origen) == c.plaza || k.destino.map(u64::from) == Some(c.plaza));
        de_la_ruta.flat_map(|k| k.contenido.iter()).for_each(|(&r, &q)| margen[r.indice()] += q);
        let atacante = de_los_atacantes(n, &columnas, &heroes);
        Some(Asalto { version: n.version(), plaza: c.plaza, campamento, atacante, defensor: de_la_plaza(n, c.plaza), margen, columnas, heroes })
    }

    pub fn columnas(&self) -> &[u64] {
        &self.columnas
    }

    pub fn creado(&self, n: &Nucleo, cerco: u64) -> u64 {
        let de_este = |e: &&nucleo::EventoNucleo| e.codigo.starts_with("combate.asedio") && self.columnas.iter().any(|c| e.ejercitos.contains(c));
        let hecho = n.cambios_desde(self.version).and_then(|c| c.flat_map(|c| c.eventos.iter()).find(de_este));
        let chatarra = hecho.and_then(|e| e.datos.iter().find(|x| x.0 == "chatarra")).map_or(0, |x| x.1);
        let gana = hecho.is_some_and(|e| e.codigo == "combate.asedio_conquista");
        let mut despues = de_los_atacantes(n, &self.columnas, &self.heroes);
        if let Some(c) = n.cerco(cerco) {
            c.almacen.iter().for_each(|(&r, &q)| despues[r.indice()] += q);
        }
        let botin = n.estado().reglas.economia.combate.cerco.botin_del_defensor;
        creado_en_el_asalto(&self.campamento, [&self.atacante, &despues], [&self.defensor, &de_la_plaza(n, self.plaza)], &self.margen, botin, chatarra, gana)
    }
}

pub fn comparar(n: &Nucleo, a: &Antes, t: Instante, columnas: &[u64], objetivo: ObjetivoAtaque) -> Efecto {
    let columna = columnas[0];
    let asalto = match objetivo {
        ObjetivoAtaque::Asentamiento(p) => Some(u32::try_from(p).ok().map(Residencia::Asentamiento)),
        _ => None,
    };
    let hechos: Vec<Hecho> = n.cambios_desde(a.version).map(|c| c.flat_map(|c| c.eventos.iter()).filter(|e| asalto.is_none() || !e.codigo.starts_with("combate.") || e.ejercitos.contains(&columna)).map(|e| Hecho { codigo: e.codigo.to_string(), datos: e.datos.clone() }).collect()).unwrap_or_default();
    let despues = escuadras(n);
    let e = n.estado();
    let combate = del_combate(&hechos);
    let adjuntas_perdidas = hechos.iter().any(|x| x.codigo == "ejercito.caravanas_perdidas");
    let (mut v, mut bajas_por_tropa, mut heridos) = (ViolacionesCombate::default(), BTreeMap::new(), 0);

    let atacantes: Vec<u64> = a.escuadras.iter().filter(|(_, x)| columnas.iter().any(|&c| x.contenedor == Contenedor::Ejercito(c))).map(|(&id, _)| id).collect();
    let residentes: Vec<u64> = n.heroes().filter(|h| Some(h.heroe.residencia) == asalto).flat_map(|h| h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Campamento).map(|s| s.id)).collect();
    let cuenta = |id: &u64| asalto.is_none() || atacantes.contains(id) || residentes.contains(id);
    let resto: Vec<u64> = a.escuadras.keys().copied().filter(|id| !atacantes.contains(id) && cuenta(id)).collect();
    let nacidas: i64 = despues.iter().filter(|(id, _)| !a.escuadras.contains_key(id)).map(|(_, x)| x.cantidad).sum();
    let (perdida_a, perdida_d) = (perdida(&a.escuadras, &despues, &atacantes), perdida(&a.escuadras, &despues, &resto) + a.nacen - nacidas);
    match combate {
        Some(h) => {
            let bajas_d = h.dato("bajasDefensor") + h.dato("bajasEscolta");
            let a_cero = adjuntas_perdidas || matches!(h.codigo.as_str(), "combate.caravana_interceptada" | "combate.asedio_conquista" | "combate.avanzada_destruida" | "combate.avanzada_en_ruinas" | "combate.avanzada_saqueada");
            v.bajas += (perdida_a != h.dato("bajasAtacante")) as u64;
            v.bajas += if a_cero { perdida_d < bajas_d } else { perdida_d != bajas_d } as u64;
        }
        None => v.bajas += (perdida_a != 0 || perdida_d != 0) as u64,
    }
    if let (ObjetivoAtaque::Ejercito(x), false) = (objetivo, adjuntas_perdidas) {
        let de_un_bando = |c: Contenedor| c == Contenedor::Ejercito(columna) || c == Contenedor::Ejercito(x);
        v.ajenas += a.escuadras.iter().filter(|(id, s)| !de_un_bando(s.contenedor) && despues.get(id) != Some(s)).count() as u64;
    }
    for (id, s) in &a.escuadras {
        let d = despues.get(id);
        v.experiencia += d.is_some_and(|d| d.experiencia < s.experiencia || d.nivel < s.nivel) as u64;
        let perdidos = s.cantidad - d.map_or(0, |d| d.cantidad);
        if perdidos > 0 && cuenta(id) {
            *bajas_por_tropa.entry(s.tropa).or_insert(0) += perdidos;
        }
    }

    let herido = e.reglas.economia.militar.heroe.herido;
    for h in n.heroes().filter(|h| asalto.is_none() || h.heroe.escuadras.iter().any(|s| cuenta(&s.id))) {
        let antes = a.heridos.get(&h.heroe.id).copied().flatten();
        if antes.is_some_and(|x| x > t) {
            v.heridos += (h.heroe.herido_hasta != antes) as u64;
            let perdio = |s: &&militar::escuadra::Escuadra| a.escuadras.get(&s.id).is_some_and(|x| matches!(x.contenedor, Contenedor::Ejercito(_)) && s.cantidad < x.cantidad);
            v.heridos += h.heroe.escuadras.iter().filter(perdio).count() as u64;
        } else if let Some(d) = h.heroe.herido_hasta.filter(|&d| d > t) {
            heridos += 1;
            v.heridos += (d != t + herido) as u64;
        }
    }

    let r = if asalto.is_some() { a.recursos } else { recursos(n) };
    let suma = |c: &str| hechos.iter().map(|h| h.dato(c)).sum::<i64>();
    let crece = |rc: Recurso| r[rc.indice()] - a.recursos[rc.indice()];
    let de_bandidos = |c: &str| if combate.is_some_and(|h| h.codigo == "combate.campamento_destruido") { suma(c) } else { 0 };
    let del_rebano = combate.filter(|h| h.codigo == "combate.pueblo_saqueado").map_or(0, |h| h.dato("saqueado"));
    let permitido = |rc: Recurso| match rc {
        Recurso::Madera => de_bandidos("madera"),
        Recurso::Piedra => de_bandidos("piedra"),
        Recurso::Trigo => de_bandidos("trigo"),
        Recurso::Piel | Recurso::Carne => del_rebano,
        _ => 0,
    };
    v.conservacion += TODOS.iter().filter(|&&rc| !CHATARRA.contains(&rc) && crece(rc) > permitido(rc)).count() as u64;
    v.conservacion += (crece(Recurso::Piel).max(0) + crece(Recurso::Carne).max(0) > del_rebano) as u64;
    let salida = combate.is_some_and(|h| h.codigo == "cerco.salida");
    let chatarra = if salida { chatarra_de_los_caidos(n, a, &despues) } else { suma("chatarra") };
    v.conservacion += (CHATARRA.iter().map(|&c| crece(c)).sum::<i64>() > chatarra) as u64;

    if let Some(c) = e.ejercitos.get(&columna) {
        let carga: i64 = c.columna.carga.values().sum();
        v.botin += n.capacidad_de_carga(columna).is_some_and(|cap| carga > cap) as u64;
        let cobrado = match combate {
            Some(h) if h.codigo == "combate.resuelto" && h.dato("ganaElAtacante") == 1 => Some(h.dato("botin")),
            Some(h) if h.codigo == "combate.caravana_interceptada" => Some(h.dato("botin")),
            Some(h) if h.codigo == "combate.campamento_destruido" => Some(h.dato("madera") + h.dato("piedra") + h.dato("trigo")),
            _ => None,
        };
        v.botin += cobrado.is_some_and(|b| carga - a.carga_atacante != b) as u64;
    }

    if let (ObjetivoAtaque::Caravana(k), Some((carros, carga, salva)), Some(h)) = (objetivo, a.caravana, combate) {
        let ahora = e.comercio.caravana(k).map(|c| (c.carros.len(), c.contenido.values().sum::<i64>()));
        let aguante = h.dato("aguante") == 1;
        let ok = if h.codigo == "combate.caravana_interceptada" {
            let perdidos = carros.div_ceil(2).min(if aguante { carros - 1 } else { carros });
            let carga_ok = |c: i64| if aguante { c == salva } else { c <= carga };
            h.dato("carros") == perdidos as i64 && h.dato("botin") <= carga && ahora.map_or(!aguante && perdidos == carros, |(q, c)| q == carros - perdidos && carga_ok(c))
        } else {
            ahora == Some((carros, carga))
        };
        v.carros += (!ok) as u64;
    }

    if let (ObjetivoAtaque::Campamento(_), Some(h)) = (objetivo, combate) {
        let soldados: i64 = atacantes.iter().map(|id| a.escuadras[id].cantidad).sum();
        v.heroe_solo += (soldados == 0 && h.codigo == "combate.campamento_destruido") as u64;
    }
    Efecto { v, bajas_por_tropa, heridos, serie: (a.serie, serie(n, objetivo)), hechos }
}

fn chatarra_de_los_caidos(n: &Nucleo, a: &Antes, despues: &BTreeMap<u64, Esc>) -> i64 {
    let r = &n.estado().reglas.economia.combate.chatarra;
    let mut suma = BTreeMap::new();
    for (id, s) in &a.escuadras {
        for (rec, q) in r.de_muertos(s.tropa, s.cantidad - despues.get(id).map_or(0, |d| d.cantidad)) {
            *suma.entry(rec).or_insert(0) += q;
        }
    }
    suma.into_values().map(base::entero).sum()
}

pub fn conquista(n: &Nucleo, a: &Antes, t: Instante, p: u64, faccion: u32) -> (bool, bool) {
    let e = n.estado();
    let oc = &e.reglas.economia.combate.ocupacion;
    let (dentro, reside) = (Ubicacion::Asentamiento(p as u32), Some(Residencia::Asentamiento(p as u32)));
    let mut ok = e.asentamientos.get(&p).is_some_and(|x| x.faccion == faccion && x.protegida_hasta == Some(t + oc.proteccion) && x.ocupada_hasta == Some(t + oc.duracion));
    ok &= !n.heroes().any(|x| x.heroe.presencia.ubicacion == dentro || x.heroe.residencia == reside);
    ok &= !e.comercio.flota.iter().any(|c| c.estado == EstadoCaravana::Aparcada && c.anfitriona == Some(p as u32));
    ok &= !e.comercio.acuerdos.iter().any(|x| !x.estado.terminado() && (x.a as u64 == p || x.b as u64 == p));
    if let Some(x) = e.asentamientos.get(&p) {
        for (antes, ahora) in a.recintos.iter().zip(&x.economia.recintos) {
            let dano = (antes.celdas.len() as i64 * oc.dano_muralla / UNO) as i32;
            let esperado = if antes.completo() && antes.mejora.is_none() { (antes.avance - dano).max(-1) } else { antes.avance };
            ok &= ahora.avance == esperado || ahora.avance == esperado + 1;
        }
    }
    let danada = n.cambios_desde(a.version).is_some_and(|c| c.flat_map(|c| c.eventos.iter()).any(|x| x.codigo == "asentamiento.conquistada" && x.datos.contains(&("murallaDanada", 1))));
    (ok, danada)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(r: Recurso, q: i64) -> [i64; N] {
        let mut v = [0; N];
        v[r.indice()] = q;
        v
    }

    #[test]
    fn el_asalto_no_crea_recursos() {
        let (nada, camp) = ([0; N], con(Recurso::Trigo, 100));
        let mal = |atacante: [i64; N], defensor: [i64; N], chatarra, gana| creado_en_el_asalto(&camp, [&nada, &atacante], [&nada, &defensor], &nada, UNO / 2, chatarra, gana);
        assert_eq!(mal(nada, con(Recurso::Trigo, 50), 0, false), 0, "perdido: el defensor coge la mitad");
        assert_eq!(mal(nada, con(Recurso::Trigo, 51), 0, false), 1, "perdido: coge más de la mitad");
        assert_eq!(mal(camp, nada, 0, true), 0, "lo del campamento vuelve a los carros");
        assert_eq!(mal(con(Recurso::Trigo, 101), nada, 0, true), 1, "aparece trigo en los carros");
        assert_eq!(mal(nada, con(Recurso::Trigo, 1), 0, true), 1, "ganado: el defensor no cobra nada");
        assert_eq!(mal(con(Recurso::ChatarraCobre, 3), nada, 3, true), 0);
        assert_eq!(mal(con(Recurso::ChatarraCobre, 4), nada, 3, true), 1);
        assert_eq!(mal(nada, con(Recurso::ChatarraCobre, 4), 3, false), 1);
    }
}

mod comun;
use asentamiento::catalogo::Tipo;
use asentamiento::datos::UNO;
use asentamiento::Recurso::{self, *};
use base::{Instante, Punto, MS_POR_MINUTO};
use comercio::flujo::Cuenta;
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use comercio::orden_mercado::EstadoOrden;
use comercio::precio::{comision_de_entrega, ContextoComision};
use comercio::Carga as Mercancia;
use mundo::Mundo;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Estado, Nucleo, Peticion, Reglas, Resultado, Respuesta};
use nucleo::proyeccion::{ids, propios};
use nucleo::Clase;
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;
const DIA: i64 = 24 * HORA;
const PUNTO: i64 = 1_000_000;

fn mundo() -> Option<&'static (Arc<Mundo>, Arc<Rutas>)> {
    comun::real::mundo()
}

macro_rules! con_mundo {
    () => {
        match mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

type M = (Arc<Mundo>, Arc<Rutas>);

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    let c = campamento(m, i);
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r as i64, g);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento {i}");
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

type Hecho = (Instante, Vec<u64>, Vec<(&'static str, i64)>);

fn hechos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.asentamientos.clone(), e.datos.clone())).collect()
}

fn dato(h: &Hecho, clave: &str) -> i64 {
    h.2.iter().find(|(k, _)| *k == clave).unwrap_or_else(|| panic!("el hecho no lleva «{clave}»: {h:?}")).1
}

fn mundo_de(n: &Nucleo, r: Recurso) -> i64 {
    let e = n.estado();
    e.asentamientos.values().map(|a| a.economia.almacen.cantidad(r)).sum::<i64>()
        + e.comercio.libro.ordenes.iter().filter(|o| o.recurso_apartado() == r).map(|o| o.apartado).sum::<i64>()
        + e.ejercitos.values().map(|c| c.columna.carga.get(&r).copied().unwrap_or(0)).sum::<i64>()
        + e.comercio.flota.iter().map(|c| c.contenido.get(&r).copied().unwrap_or(0)).sum::<i64>()
}

fn cantidad(n: &Nucleo, plaza: u64, r: Recurso) -> i64 {
    n.economia(plaza).unwrap().almacen.cantidad(r)
}

fn pos(n: &Nucleo, plaza: u64) -> Punto {
    n.estado().asentamientos[&plaza].posicion
}

struct Escenario {
    n: Nucleo,
    a: u64,
    b: u64,
    cuenta: u64,
}

impl Escenario {
    fn peticion(&mut self, actor: &str, c: Comando) -> Peticion {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) {
            p.de_admin()
        } else {
            p
        }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        let (t, p) = (self.n.ahora(), self.peticion(actor, c));
        self.n.aplicar_en(t, p)
    }
    fn ok_en(&mut self, t: Instante, actor: &str, c: Comando) -> Respuesta {
        let p = self.peticion(actor, c);
        let r = self.n.aplicar_en(t, p);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn rechazada(&mut self, actor: &str, c: Comando) -> &'static str {
        let r = self.ord(actor, c);
        codigo(&r)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn avanzar_hasta(&mut self, t: Instante) {
        self.n.avanzar_hasta(t);
    }
    fn columna_en(&mut self, dueno: &str, faccion: u32, plaza: u64) -> u64 {
        let p = pos(&self.n, plaza);
        let t = self.n.ahora();
        self.n.crear_ejercito(t, dueno, faccion, Punto::new(p.x + 1_000, p.y), 500, 100_000).unwrap()
    }
    fn dar(&mut self, plaza: u64, recurso: Recurso, cantidad: i64) {
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
    fn caravana_adjunta(&mut self, actor: &str, origen: u64, columna: u64, carros: u32) -> u64 {
        let id = self.ok(actor, Comando::CrearCaravana { asentamiento: origen }).creadas[0];
        for k in 0..carros {
            self.ok(actor, Comando::AnadirCarro { caravana: id, tipo: TipoCarro::Basico });
            self.ok(actor, Comando::AnadirAnimal { caravana: id, carro: k, animal: Animal::Buey });
        }
        self.ok(actor, Comando::TerminarCaravana { caravana: id });
        self.ok("admin", Comando::AdjuntarCaravana { caravana: id, ejercito: columna });
        id
    }
    fn soltar_en(&mut self, columna: u64, caravana: u64, plaza: u64) {
        let heroe = self.n.ejercito(columna).unwrap().columna.lider;
        self.ok("admin", Comando::Guarnecer { asentamiento: plaza, heroe });
        self.ok("admin", Comando::SoltarCaravana { ejercito: columna, caravana, heroe });
        self.ok("admin", Comando::SalirDeAsentamiento { asentamiento: plaza, heroe });
    }
}

fn fundar(n: &mut Nucleo, t: Instante, nombre: &str, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, Peticion::nueva("admin", &format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin()).aceptada());
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("f-{nombre}"), Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn montar(mut n: Nucleo, m: &M, con_mercado: bool, madera: i64, pausar_a: bool, hermanas: bool) -> Escenario {
    let faccion_b = if hermanas { 1 } else { 2 };
    if hermanas {
        assert!(n.aplicar_en(0, Peticion::nueva("admin", "nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }).de_admin()).aceptada());
    }
    let (pa, pb) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, faccion_b));
    let (a, b) = (fundar(&mut n, 0, "a", "ana", 1, pa), fundar(&mut n, 0, "b", "beto", faccion_b, pb));
    let mut e = Escenario { n, a, b, cuenta: 0 };
    if pausar_a {
        e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
    }
    if con_mercado {
        for (plaza, madera) in [(a, madera), (b, 350_000)] {
            e.dar(plaza, Madera, madera);
            e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
        }
        e.avanzar(9 * HORA);
        for plaza in [a, b] {
            assert!(e.n.economia(plaza).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Mercado && x.activo()), "el Mercado de as-{plaza} debería estar activo");
        }
    }
    e
}

fn escenario_con(m: &M, semilla: u64, con_mercado: bool, madera: i64, pausar_a: bool) -> Escenario {
    montar(Nucleo::nuevo(arranque(m, semilla)), m, con_mercado, madera, pausar_a, false)
}

fn escenario_hermanas(m: &M, semilla: u64) -> Escenario {
    montar(Nucleo::nuevo(arranque(m, semilla)), m, true, 350_000, false, true)
}

fn escenario(m: &M, semilla: u64, con_mercado: bool) -> Escenario {
    escenario_con(m, semilla, con_mercado, 350_000, false)
}

fn tercera_plaza(e: &mut Escenario, m: &M) -> u64 {
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let pc = sitio_rico(&e.n, &m.0, 0, 1);
    let t = e.n.ahora();
    let c = fundar(&mut e.n, t, "c", "ana", 1, pc);
    e.dar(c, Madera, 350_000);
    e.ok("admin", Comando::AnadirEdificio { asentamiento: c, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    c
}

fn comision_esperada(n: &Nucleo, origen: u64, destino: u64, carga: &[(Recurso, i64)]) -> i64 {
    let r = comercio::Reglas::cargar();
    let e = n.estado();
    let precios = n.tabla_de_precios();
    let c: Mercancia = carga.iter().copied().collect();
    let (po, pd) = (&e.asentamientos[&origen], &e.asentamientos[&destino]);
    comision_de_entrega(
        &r.comision,
        precios.valor(&c),
        &ContextoComision { misma_faccion: po.faccion == pd.faccion, factor_comision_externa: UNO, distancia_recta: po.posicion.dist(pd.posicion) },
    )
}

#[test]
fn diez_tratos_en_un_dia_entre_dos_facciones_dan_mas_3_y_no_mas_30_y_pide_un_trato_de_100_de_oro() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let a = e.a;
    e.dar(a, Oro, 3_000_000);
    let p = pos(&e.n, a);
    let trato = |e: &mut Escenario, cantidad| {
        let orden = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Cobre, cantidad, precio: Some(10 * PUNTO), a_cambio: false, duracion: None }).creadas[0];
        let t = e.n.ahora();
        let col = e.n.crear_ejercito(t, "beto", 2, Punto::new(p.x + 1_000, p.y), 500, 100_000).unwrap();
        e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Cobre, cantidad });
        e.ok("beto", Comando::ComerciarEnPlaza { ejercito: col, orden, cantidad });
    };
    let tratos = |e: &Escenario| hechos(&e.n, "faccion.experiencia").iter().filter(|h| dato(h, "motivo") == 1).count();
    trato(&mut e, 9_000);
    assert_eq!((e.n.reputacion(1), e.n.reputacion(2), tratos(&e)), (0, 0, 0), "90 de oro no llega");
    for _ in 0..10 {
        trato(&mut e, 10_000);
    }
    assert_eq!((e.n.reputacion(1), e.n.reputacion(2), tratos(&e)), (3 * PUNTO, 3 * PUNTO, 2));
    e.avanzar(DIA);
    trato(&mut e, 10_000);
    assert!(e.n.reputacion(1) > 3 * PUNTO, "al día siguiente vuelve a contar");
    assert_eq!(tratos(&e), 4);
}

#[test]
fn las_dos_partes_del_primer_trato_del_dia_se_ven_en_tratos_de_hoy_hasta_que_acaba_el_dia() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let a = e.a;
    e.dar(a, Oro, 3_000_000);
    let p = pos(&e.n, a);
    let trato = |e: &mut Escenario| {
        let orden = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Cobre, cantidad: 10_000, precio: Some(10 * PUNTO), a_cambio: false, duracion: None }).creadas[0];
        let t = e.n.ahora();
        let col = e.n.crear_ejercito(t, "beto", 2, Punto::new(p.x + 1_000, p.y), 500, 100_000).unwrap();
        e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Cobre, cantidad: 10_000 });
        e.ok("beto", Comando::ComerciarEnPlaza { ejercito: col, orden, cantidad: 10_000 });
    };
    let de = |e: &Escenario, f| propios::faccion(&e.n, f).tratos_de_hoy.into_iter().map(|x| (x.faccion_id, x.hasta_ms)).collect::<Vec<_>>();
    let versiones = |e: &Escenario| [1, 2].map(|f| e.n.version_de(Clase::Faccion, f));
    let antes = versiones(&e);
    trato(&mut e);
    let hasta = (e.n.ahora() / DIA + 1) * DIA;
    assert_eq!((de(&e, 1), de(&e, 2)), (vec![(ids::faccion(2), hasta)], vec![(ids::faccion(1), hasta)]));
    assert!(versiones(&e).iter().zip(antes).all(|(ahora, antes)| *ahora > antes), "a las dos les llega");
    assert!(propios::faccion_publica(&e.n, 1).tratos_de_hoy.is_empty(), "un tercero no los ve");
    e.avanzar_hasta(hasta);
    assert_eq!((de(&e, 1), de(&e, 2)), (vec![], vec![]));
    let decaida = e.n.reputacion(1);
    trato(&mut e);
    assert_eq!(e.n.reputacion(1), decaida + 3 * PUNTO);
    assert_eq!(de(&e, 1), [(ids::faccion(2), hasta + DIA)]);
}

#[test]
fn un_trato_dentro_de_la_misma_faccion_no_cuenta() {
    let m = con_mundo!();
    let mut e = escenario_hermanas(m, 7);
    let a = e.a;
    e.dar(a, Oro, 3_000_000);
    let orden = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Cobre, cantidad: 100_000, precio: Some(10 * PUNTO), a_cambio: false, duracion: None }).creadas[0];
    let p = pos(&e.n, a);
    let t = e.n.ahora();
    let col = e.n.crear_ejercito(t, "beto", 1, Punto::new(p.x + 1_000, p.y), 500, 100_000_000).unwrap();
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Cobre, cantidad: 100_000 });
    e.ok("beto", Comando::ComerciarEnPlaza { ejercito: col, orden, cantidad: 100_000 });
    assert_eq!(e.n.reputacion(1), 0);
    assert!(e.n.estado().comercio.primer_trato.is_empty());
}

#[test]
fn una_plaza_tiene_como_mucho_50_ordenes_activas() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let a = e.a;
    e.dar(a, Madera, 100_000);
    e.dar(a, Oro, 100_000);
    let recursos: Vec<Recurso> = asentamiento::recurso::TODOS.into_iter().filter(|&r| r != Oro).collect();
    let compras = 50 - recursos.len();
    let orden = |venta, recurso| Comando::ColocarOrdenMercado { asentamiento: a, venta, recurso, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: None };
    for &r in &recursos {
        e.dar(a, r, 1_000);
        e.ok("ana", orden(true, r));
    }
    for &r in &recursos[..compras] {
        e.ok("ana", orden(false, r));
    }
    assert_eq!(e.rechazada("ana", orden(false, recursos[compras])), rechazos::ORDEN_DEMASIADAS);
}

#[test]
fn el_albergue_de_caravanas_pide_un_mercado_y_suma_caravanas_y_carros_a_los_suyos() {
    let m = con_mundo!();
    let mut sin = escenario(m, 7, false);
    let a0 = sin.a;
    assert_eq!(sin.rechazada("admin", Comando::AnadirEdificio { asentamiento: a0, tipo: Tipo::AlbergueCaravanas }), rechazos::OBRA_FALTA_EDIFICIO);
    let mut e = escenario(m, 7, true);
    let a = e.a;
    e.ok("admin", Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::AlbergueCaravanas });
    assert_eq!(e.rechazada("admin", Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::AlbergueCaravanas }), rechazos::OBRA_UNICO);
    assert_eq!(e.n.cupos_de_flota(a).map(|c| (c.caravanas, c.carros)), Some((2, 3)), "en obra todavía no da nada");
    e.avanzar(9 * HORA);
    assert_eq!(e.n.cupos_de_flota(a).map(|c| (c.caravanas, c.carros, c.escolta)), Some((2 + 3, 3 + 5, 100)), "Mercado de nivel 1 y Albergue de nivel 1");
}

#[test]
fn preparar_reserva_la_carga_registra_el_fin_y_cancelar_la_devuelve_topada_por_la_capacidad() {
    let m = con_mundo!();
    let mut e = escenario_hermanas(m, 7);
    let (a, b) = (e.a, e.b);
    let c = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    let preparar = |carga: Vec<(Recurso, i64)>, salir_en| Comando::PrepararCaravana { caravana: c, destino: b, carga, salir_en, escolta: None };
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 1_000)], None)), rechazos::CARAVANA_NO_DISPONIBLE);
    e.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: c, carro: 0, animal: Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: c });
    let t = e.n.ahora();
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 1_000)], Some(t))), rechazos::CARAVANA_SALIDA_INVALIDA);
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 1_000)], Some(t + 3 * DIA + 1))), rechazos::CARAVANA_SALIDA_INVALIDA);
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 600_000)], Some(t + HORA))), rechazos::CARAVANA_CARGA_INVALIDA, "pasa de la capacidad de un carro con buey (500)");
    assert_eq!(e.rechazada("ana", preparar(vec![], Some(t + HORA))), rechazos::CARAVANA_CARGA_INVALIDA);
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, -5)], Some(t + HORA))), rechazos::CARAVANA_CARGA_INVALIDA);
    assert_eq!(e.rechazada("ana", preparar(vec![(Estano, 1_000)], Some(t + HORA))), rechazos::CARAVANA_SIN_STOCK);
    assert_eq!(e.rechazada("gus", preparar(vec![(Madera, 1_000)], Some(t + HORA))), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::PrepararCaravana { caravana: c, destino: 999, carga: vec![(Madera, 1_000)], salir_en: Some(t + HORA), escolta: None }), rechazos::ASENTAMIENTO_DESCONOCIDO);
    assert_eq!(e.rechazada("ana", Comando::PrepararCaravana { caravana: 999, destino: b, carga: vec![(Madera, 1_000)], salir_en: Some(t + HORA), escolta: None }), rechazos::CARAVANA_DESCONOCIDA);
    assert_eq!(e.n.caravana(c).unwrap().estado, EstadoCaravana::Disponible, "un rechazo no cambia nada");
    e.ok("ana", Comando::LlevarCaravanaAlTaller { caravana: c });
    e.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: c, carro: 1, animal: Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: c });
    let (madera_a0, madera_mundo0) = (cantidad(&e.n, a, Madera), mundo_de(&e.n, Madera));
    let (v0, h0) = (e.n.version(), e.n.hash_estado());
    let r = e.ok("ana", preparar(vec![(Madera, 150_000), (Madera, 50_000)], None));
    assert!(r.version_tras > v0 && e.n.hash_estado() != h0);
    let prep = e.n.caravana(c).unwrap();
    assert_eq!((prep.estado, prep.contenido[&Madera], prep.destino, prep.prepara_hasta), (EstadoCaravana::Preparando, 200_000, Some(b as u32), Some(t + 2 * MIN)));
    assert!(prep.ruta.len() >= 2 && prep.ruta[0] == pos(&e.n, a) && *prep.ruta.last().unwrap() == pos(&e.n, b), "la ruta por tierra de crates/rutas");
    assert_eq!(cantidad(&e.n, a, Madera), madera_a0 - 200_000);
    assert_eq!(mundo_de(&e.n, Madera), madera_mundo0, "la madera pasa del almacén a la caravana: no se crea ni se pierde");
    let ev = hechos(&e.n, "comercio.caravana_preparando");
    assert_eq!((ev.len(), ev[0].1.clone(), dato(&ev[0], "saleEn")), (1, vec![a, b], t + 2 * MIN));
    assert_eq!(e.rechazada("ana", Comando::LlevarCaravanaAlTaller { caravana: c }), rechazos::CARAVANA_NO_DISPONIBLE);
    assert_eq!(e.rechazada("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico }), rechazos::CARAVANA_NO_EN_TALLER);
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 1_000)], Some(t + HORA))), rechazos::CARAVANA_NO_DISPONIBLE);
    assert_eq!(e.rechazada("ana", Comando::CancelarCaravana { caravana: 999 }), rechazos::CARAVANA_DESCONOCIDA);
    assert_eq!(e.rechazada("gus", Comando::CancelarCaravana { caravana: c }), rechazos::NO_AUTORIZADO);
    e.avanzar_hasta(t + 2 * MIN - 1);
    assert!(hechos(&e.n, "comercio.caravana_sale").is_empty());
    assert_eq!(e.n.caravana(c).unwrap().estado, EstadoCaravana::Preparando);
    assert!(e.n.caravana(c).unwrap().plan.is_none());
    let espacio = e.n.economia(a).unwrap().almacen.espacio(Madera);
    assert!(espacio >= 100_000, "{espacio}");
    e.dar(a, Madera, espacio - 100_000);
    let (madera_antes, mundo_antes) = (cantidad(&e.n, a, Madera), mundo_de(&e.n, Madera));
    e.ok("ana", Comando::CancelarCaravana { caravana: c });
    let casco = e.n.caravana(c).unwrap();
    assert_eq!((casco.estado, casco.contenido[&Madera], casco.destino, casco.prepara_hasta, casco.ruta.len(), casco.carros.len()), (EstadoCaravana::Disponible, 100_000, None, None, 0, 2));
    assert_eq!(cantidad(&e.n, a, Madera), madera_antes + 100_000, "solo cabían 100");
    assert_eq!(mundo_de(&e.n, Madera), mundo_antes, "lo que no cupo queda a bordo");
    let cc = hechos(&e.n, "comercio.caravana_cancelada");
    assert_eq!((cc.len(), dato(&cc[0], "devuelto"), dato(&cc[0], "a_bordo")), (1, 100_000, 100_000));
    assert_eq!(e.rechazada("ana", Comando::CancelarCaravana { caravana: c }), rechazos::CARAVANA_NO_PREPARANDO);
    assert_eq!(e.rechazada("ana", preparar(vec![(Madera, 1_000)], None)), rechazos::CARAVANA_CON_CARGA);
    let ana = e.n.estado().militar.heroes_de_cuenta("ana")[0];
    comun::gobierna(&mut e.n, a, ana);
    let descarte = |cantidad| Comando::Desechar { heroe: ana, caravana: Some(c), recurso: Madera, cantidad };
    let p = Peticion::nueva("ana", "descartar", descarte(Some(30_000)));
    let ahora = e.n.ahora();
    let r = e.n.aplicar_en(ahora, p.clone());
    assert!(r.aceptada(), "{r:?}");
    let version = e.n.version();
    e.n.aplicar_en(ahora, p);
    assert_eq!(e.n.version(), version);
    assert_eq!(e.n.caravana(c).unwrap().contenido[&Madera], 70_000);
    e.ok("ana", descarte(None));
    assert_eq!(mundo_de(&e.n, Madera), mundo_antes - 100_000);
    assert_eq!(cantidad(&e.n, a, Madera), madera_antes + 100_000);
    e.avanzar(10 * MIN);
    assert!(hechos(&e.n, "comercio.caravana_sale").is_empty());
    e.ok("ana", Comando::PrepararCaravana { caravana: c, destino: b, carga: vec![(Madera, 10_000)], salir_en: None, escolta: None });
    let t2 = e.n.ahora();
    e.avanzar(2 * MIN);
    assert_eq!(hechos(&e.n, "comercio.caravana_sale").iter().map(|h| (h.0, dato(h, "caravana"))).collect::<Vec<_>>(), vec![(t2 + 2 * MIN, c as i64)]);
    assert_eq!(e.n.caravana(c).unwrap().estado, EstadoCaravana::EnTransito);
}

#[test]
fn una_aparcada_se_carga_se_descarga_y_vuelve_vacia_al_origen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let a = e.a;
    let c = tercera_plaza(&mut e, m);
    e.dar(c, Cobre, 100_000);
    e.dar(c, Madera, 100_000);
    e.dar(a, Piedra, 400_000);
    let col = e.columna_en("ana", 1, a);
    let k = e.caravana_adjunta("ana", c, col, 1);
    e.soltar_en(col, k, a);
    assert_eq!((e.n.caravana(k).unwrap().estado, e.n.caravana(k).unwrap().anfitriona), (EstadoCaravana::Aparcada, Some(a as u32)));
    let mover = |recurso, cantidad, cargar| Comando::MoverCargaAparcada { caravana: k, recurso, cantidad, cargar };
    let madera0 = cantidad(&e.n, a, Madera);
    e.ok("ana", mover(Madera, 300_000, true));
    assert_eq!((e.n.caravana(k).unwrap().contenido[&Madera], cantidad(&e.n, a, Madera)), (300_000, madera0 - 300_000), "lo pedido");
    let estano0 = cantidad(&e.n, a, Estano);
    assert!(estano0 < 200_000, "{estano0}");
    e.dar(a, Estano, 50_000);
    let estano = cantidad(&e.n, a, Estano);
    e.ok("ana", mover(Estano, 600_000, true));
    assert_eq!((e.n.caravana(k).unwrap().contenido[&Estano], cantidad(&e.n, a, Estano)), (estano, 0), "se llevó todo lo que había");
    let piedra0 = cantidad(&e.n, a, Piedra);
    e.ok("ana", mover(Piedra, 600_000, true));
    assert_eq!(e.n.caravana(k).unwrap().contenido[&Piedra], 500_000 - 300_000 - estano, "topada por lo que le queda de capacidad");
    assert_eq!(cantidad(&e.n, a, Piedra), piedra0 - (200_000 - estano));
    assert_eq!(e.rechazada("ana", mover(Piedra, 1, true)), rechazos::CARAVANA_NADA_QUE_MOVER, "ya está llena");
    assert_eq!(e.rechazada("beto", mover(Madera, 1, false)), rechazos::NO_AUTORIZADO);
    e.ok("ana", mover(Madera, 100_000, false));
    assert_eq!((e.n.caravana(k).unwrap().contenido[&Madera], cantidad(&e.n, a, Madera)), (200_000, madera0 - 200_000));
    for r in [Madera, Estano, Piedra] {
        let n = e.n.caravana(k).unwrap().contenido[&r];
        e.ok("ana", mover(r, n, false));
    }
    assert!(e.n.caravana(k).unwrap().contenido.is_empty());
    assert_eq!(cantidad(&e.n, a, Madera), madera0);
    e.ok("ana", Comando::EnviarCaravanaAlOrigen { caravana: k });
    let casa = e.n.caravana(k).unwrap();
    assert_eq!((casa.estado, casa.anfitriona, casa.posicion), (EstadoCaravana::Disponible, None, pos(&e.n, c)));
    assert_eq!(e.rechazada("ana", Comando::EnviarCaravanaAlOrigen { caravana: k }), rechazos::CARAVANA_NO_APARCADA);
    assert_eq!(e.rechazada("ana", mover(Madera, 1, true)), rechazos::CARAVANA_NO_APARCADA);
    e.ok("admin", Comando::AdjuntarCaravana { caravana: k, ejercito: col });
    let heroe = e.n.ejercito(col).unwrap().columna.lider;
    assert_eq!(e.rechazada("beto", Comando::SoltarCaravana { ejercito: col, caravana: k, heroe }), rechazos::NO_AUTORIZADO, "la columna es de Ana");
    assert_eq!(e.rechazada("admin", Comando::AdjuntarCaravana { caravana: k, ejercito: 999 }), rechazos::EJERCITO_DESCONOCIDO);
    assert_eq!(e.rechazada("admin", Comando::AdjuntarCaravana { caravana: k, ejercito: col }), rechazos::CARAVANA_ESTADO_INVALIDO, "ya está adjunta");
}

#[test]
fn en_el_mismo_instante_el_fin_de_preparacion_sale_antes_que_las_caducidades() {
    let m = con_mundo!();
    let mut e = escenario_hermanas(m, 7);
    let (a, b) = (e.a, e.b);
    let c = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    for k in 0..2 {
        e.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
        e.ok("ana", Comando::AnadirAnimal { caravana: c, carro: k, animal: Animal::Buey });
    }
    e.ok("ana", Comando::TerminarCaravana { caravana: c });
    let t0 = e.n.ahora();
    let vence = t0 + DIA;
    e.ok("ana", Comando::PrepararCaravana { caravana: c, destino: b, carga: vec![(Madera, 10_000)], salir_en: Some(vence), escolta: None });
    e.avanzar_hasta(vence - 200 * MIN);
    let orden = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Madera, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: Some(200 * MIN) }).creadas[0];
    assert_eq!((e.n.caravana(c).unwrap().prepara_hasta, e.n.libro_ordenes().orden(orden).unwrap().expira_en), (Some(vence), vence));
    e.avanzar_hasta(vence);
    let salida: Vec<String> = e
        .n
        .cambios_desde(0)
        .unwrap()
        .flat_map(|c| c.eventos.iter())
        .filter(|ev| ev.en == vence && (ev.codigo.starts_with("comercio.") || ev.codigo.starts_with("mercado.")))
        .map(|ev| ev.codigo.to_string())
        .collect();
    assert_eq!(salida, vec!["comercio.caravana_sale", "mercado.orden_expirada"], "fin de preparación y luego caducidades");
}

fn escenario_ruina(m: &M) -> (Escenario, u64, u64) {
    let mut e = montar(Nucleo::nuevo(arranque(m, 7)), m, true, 200_000, true, true);
    let (a, b) = (e.a, e.b);
    let mut caravanas = [0, 0];
    for (i, (actor, plaza)) in [("ana", a), ("beto", b)].into_iter().enumerate() {
        caravanas[i] = e.ok(actor, Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
        for k in 0..2 {
            e.ok(actor, Comando::AnadirCarro { caravana: caravanas[i], tipo: TipoCarro::Basico });
            e.ok(actor, Comando::AnadirAnimal { caravana: caravanas[i], carro: k, animal: Animal::Buey });
        }
    }
    e.ok("ana", Comando::QuitarCarro { caravana: caravanas[0], carro: 1 });
    e.ok("ana", Comando::TerminarCaravana { caravana: caravanas[0] });
    e.ok("beto", Comando::TerminarCaravana { caravana: caravanas[1] });
    (e, caravanas[0], caravanas[1])
}

fn hora_de_la_ruina(m: &M) -> Instante {
    let (mut e, ..) = escenario_ruina(m);
    let a = e.a;
    for dia in 1..=150 {
        let t = e.n.ahora().max(dia * DIA);
        e.avanzar_hasta(t);
        if e.n.economia(a).is_none() {
            return hechos(&e.n, "asentamiento.ruinas")[0].0;
        }
    }
    panic!("la plaza A no cayó en ruinas en 150 días");
}

#[test]
fn una_plaza_que_cae_en_ruinas_pierde_su_flota_y_sus_ordenes_y_hace_volver_las_que_iban() {
    let m = con_mundo!();
    let ruina = hora_de_la_ruina(m);
    let (mut e, ca, cb) = escenario_ruina(m);
    let (a, b) = (e.a, e.b);
    e.avanzar_hasta(ruina - HORA);
    assert!(e.n.economia(a).is_some());
    for plaza in [a, b] {
        e.dar(plaza, Cobre, 200_000);
    }
    let salir = e.n.ahora() + 2 * DIA;
    e.ok("ana", Comando::PrepararCaravana { caravana: ca, destino: b, carga: vec![(Cobre, 100_000)], salir_en: Some(salir), escolta: None });
    e.ok("beto", Comando::PrepararCaravana { caravana: cb, destino: a, carga: vec![(Cobre, 50_000)], salir_en: Some(salir), escolta: None });
    let cerrada = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Cobre, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: None }).creadas[0];
    e.ok("ana", Comando::CancelarOrdenMercado { orden: cerrada });
    let propia = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Cobre, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: None }).creadas[0];
    let ajena = e.ok("beto", Comando::ColocarOrdenMercado { asentamiento: b, venta: true, recurso: Cobre, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: None }).creadas[0];
    e.avanzar_hasta(ruina - 1);
    assert!(e.n.economia(a).is_some(), "la ruina llega exactamente a su hora");
    assert_eq!((e.n.reputacion(1), e.n.reputacion(2)), (0, 0));
    let b_cobre_antes = cantidad(&e.n, b, Cobre);
    assert_eq!(e.n.libro_ordenes().ordenes.len(), 2);

    e.avanzar_hasta(ruina);
    assert!(e.n.economia(a).is_none());
    assert!(e.n.caravana(ca).is_none());
    assert_eq!(hechos(&e.n, "comercio.caravana_perdida").iter().map(|h| dato(h, "caravana")).collect::<Vec<_>>(), vec![ca as i64]);
    let vuelta = e.n.caravana(cb).unwrap();
    assert_eq!((vuelta.estado, vuelta.contenido.is_empty(), vuelta.destino, vuelta.carros.len()), (EstadoCaravana::Disponible, true, None, 2));
    assert_eq!(cantidad(&e.n, b, Cobre), b_cobre_antes + 50_000, "la carga volvió al almacén de B");
    let vuelve = hechos(&e.n, "comercio.caravana_vuelve");
    assert_eq!((vuelve.len(), dato(&vuelve[0], "caravana"), dato(&vuelve[0], "devuelto"), dato(&vuelve[0], "a_bordo")), (1, cb as i64, 50_000, 0));
    let libro = e.n.libro_ordenes();
    assert!(libro.buscar(propia).is_none() && libro.buscar(cerrada).is_none());
    assert!(libro.orden(ajena).is_some());
    assert!(e.n.flota_de(a).is_empty() && !e.n.estado().comercio.ultima_caravana.contains_key(&a));
    assert!(!e.n.estado().comercio.carros_libres.contains_key(&a), "el carro libre se pierde con la plaza");
    e.avanzar(4 * DIA);
    assert!(hechos(&e.n, "comercio.caravana_sale").is_empty());
    assert_eq!((e.n.reputacion(1), e.n.reputacion(2)), (0, 0));
    assert_eq!(e.n.libro_ordenes().buscar(ajena).unwrap().estado, EstadoOrden::Expirada, "la de B caducó por su plazo");
}

#[test]
fn la_conquista_pasa_la_flota_cancela_las_ordenes_devuelve_las_caravanas_y_destruye_las_aparcadas() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let a = e.a;
    let fin = e.n.protegida_hasta(a).unwrap().max(e.n.ahora());
    e.n.avanzar_hasta(fin);
    let c = tercera_plaza(&mut e, m);
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 3 });
    let (pd, t) = (sitio_rico(&e.n, &m.0, 0, 1), e.n.ahora());
    let d = fundar(&mut e.n, t, "d", "ana", 1, pd);
    e.dar(d, Madera, 350_000);
    e.ok("admin", Comando::AnadirEdificio { asentamiento: d, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    let col_a = e.columna_en("ana", 1, a);
    let ca = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.ok("ana", Comando::AnadirCarro { caravana: ca, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::QuitarCarro { caravana: ca, carro: 0 });
    let cb = e.ok("ana", Comando::CrearCaravana { asentamiento: d }).creadas[0];
    for k in 0..2 {
        e.ok("ana", Comando::AnadirCarro { caravana: cb, tipo: TipoCarro::Basico });
        e.ok("ana", Comando::AnadirAnimal { caravana: cb, carro: k, animal: Animal::Buey });
    }
    e.ok("ana", Comando::TerminarCaravana { caravana: cb });
    e.dar(d, Cobre, 100_000);
    let salir = e.n.ahora() + 2 * DIA;
    e.ok("ana", Comando::PrepararCaravana { caravana: cb, destino: a, carga: vec![(Cobre, 20_000)], salir_en: Some(salir), escolta: None });
    let cc1 = e.caravana_adjunta("ana", c, col_a, 1);
    e.soltar_en(col_a, cc1, a);
    e.avanzar(11 * MIN);
    let cc2 = e.caravana_adjunta("ana", c, col_a, 1);
    e.soltar_en(col_a, cc2, a);
    e.dar(a, Madera, 10_000);
    e.ok("ana", Comando::MoverCargaAparcada { caravana: cc2, recurso: Madera, cantidad: 5_000, cargar: true });
    e.dar(a, Cobre, 10_000);
    let orden = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Cobre, cantidad: 1_000, precio: Some(PUNTO), a_cambio: false, duracion: None }).creadas[0];
    let cobre_apartado = cantidad(&e.n, a, Cobre);

    let ahora = e.n.ahora();
    let p = e.n.estado().asentamientos[&a].posicion;
    let gus = e.n.crear_ejercito(ahora, "gus", 2, Punto::new(p.x + 1_000, p.y), 500, 100_000).unwrap();
    let heroe_gus = e.n.ejercito(gus).unwrap().columna.lider;
    let arqueros = militar::catalogo::Tropa::ArquerosCompuesto;
    e.ok("admin", Comando::DarEscuadra { heroe: heroe_gus, tropa: arqueros, cantidad: militar::Reglas::cargar().tropas.tropa(arqueros).unidades });
    comun::cerco::conquistar(&mut e.n, "gus", heroe_gus, a);
    assert_eq!(e.n.estado().asentamientos[&a].faccion, 2, "la plaza cambió de dueño");
    assert!(e.n.economia(a).is_some());
    assert!(e.n.caravana(ca).is_some(), "la flota pasa al conquistador: no se pierde ninguna");
    assert_eq!(e.n.estado().comercio.carros_libres[&a].len(), 1, "el carro libre se queda con la plaza");
    let flota = hechos(&e.n, "comercio.flota_traspasada");
    assert_eq!((flota.len(), flota[0].1.clone(), dato(&flota[0], "caravanas")), (1, vec![a], 1));
    assert_eq!((e.n.libro_ordenes().orden(orden).is_none(), e.n.libro_ordenes().buscar(orden).map(|o| (o.estado, o.apartado))), (true, Some((EstadoOrden::Cancelada, 0))));
    let canceladas = hechos(&e.n, "mercado.orden_cancelada");
    assert_eq!((canceladas.len(), dato(&canceladas[0], "orden"), dato(&canceladas[0], "perdido")), (1, orden as i64, 0), "todo lo apartado cupo de vuelta");
    assert_eq!(cantidad(&e.n, a, Cobre), cobre_apartado + 1_000);
    let vuelta = e.n.caravana(cb).unwrap();
    assert_eq!((vuelta.estado, vuelta.contenido.is_empty()), (EstadoCaravana::Disponible, true));
    assert!(e.n.caravana(cc1).is_none() && e.n.caravana(cc2).is_none(), "las aparcadas en la plaza conquistada se destruyen");
    let perdidas = hechos(&e.n, "comercio.caravana_perdida");
    assert_eq!(perdidas.iter().map(|h| dato(h, "caravana")).collect::<Vec<_>>(), vec![cc1 as i64, cc2 as i64]);
    e.avanzar(3 * DIA);
    assert!(hechos(&e.n, "comercio.caravana_sale").is_empty());
}

fn guion(e: &mut Escenario, m: &M, avanzar: &dyn Fn(&mut Escenario, Instante)) {
    let a = e.a;
    let c_destino = tercera_plaza(e, m);
    let col = e.columna_en("beto", 2, a);
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 200_000 });
    let base = e.n.ahora();
    let c = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    for k in 0..2 {
        e.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
        e.ok("ana", Comando::AnadirAnimal { caravana: c, carro: k, animal: Animal::Buey });
    }
    e.ok("ana", Comando::TerminarCaravana { caravana: c });
    let v = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Madera, cantidad: 50_000, precio: Some(2 * PUNTO), a_cambio: false, duracion: None }).creadas[0];
    avanzar(e, base + 10 * MIN);
    e.ok_en(base + 10 * MIN, "ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Estano, cantidad: 50_000, precio: Some(PUNTO), a_cambio: false, duracion: None });
    e.ok_en(base + 10 * MIN, "beto", Comando::ComerciarEnPlaza { ejercito: col, orden: v, cantidad: 20_000 });
    e.ok_en(base + 10 * MIN, "ana", Comando::PrepararCaravana { caravana: c, destino: c_destino, carga: vec![(Madera, 100_000)], salir_en: Some(base + 3 * HORA), escolta: None });
    avanzar(e, base + HORA);
    let v2 = e.ok_en(base + HORA, "ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Cobre, cantidad: 5_000, precio: None, a_cambio: false, duracion: None }).creadas[0];
    e.ok_en(base + HORA, "ana", Comando::CancelarOrdenMercado { orden: v2 });
    avanzar(e, base + 5 * HORA);
    avanzar(e, base + DIA + HORA);
    avanzar(e, base + 3 * DIA);
    e.n.avanzar_hasta(base + 3 * DIA);
}

fn correr(m: &M, semilla: u64, avanzar: &dyn Fn(&mut Escenario, Instante)) -> Nucleo {
    let mut e = escenario(m, semilla, true);
    guion(&mut e, m, avanzar);
    e.n
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_y_da_igual_como_se_trocee_el_avance() {
    let m = con_mundo!();
    let normal = correr(m, 3, &|e, t| e.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), correr(m, 3, &|e, t| e.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), correr(m, 3, &|_, _| {}).hash_estado());
    let a_trozos = correr(m, 3, &|e, t| {
        let ahora = e.n.ahora();
        for s in 1..=5 {
            e.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado());
    assert_ne!(normal.hash_estado(), correr(m, 4, &|e, t| e.avanzar_hasta(t)).hash_estado(), "otra semilla, otro mundo");
    assert!(normal.libro_ordenes().historial.len() >= 2);
}

#[test]
fn recuperar_desde_foto_en_mitad_del_comercio_da_el_mismo_mundo() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    let primera_mitad = |e: &mut Escenario| {
        let a = e.a;
        let c_destino = tercera_plaza(e, m);
        let col = e.columna_en("beto", 2, a);
        e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 100_000 });
        let c = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
        for k in 0..2 {
            e.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
            e.ok("ana", Comando::AnadirAnimal { caravana: c, carro: k, animal: Animal::Buey });
        }
        e.ok("ana", Comando::TerminarCaravana { caravana: c });
        let salir = e.n.ahora() + 12 * HORA;
        e.ok("ana", Comando::PrepararCaravana { caravana: c, destino: c_destino, carga: vec![(Madera, 50_000)], salir_en: Some(salir), escolta: None });
        let v = e.ok("ana", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Madera, cantidad: 30_000, precio: Some(PUNTO), a_cambio: false, duracion: None }).creadas[0];
        e.ok("beto", Comando::ComerciarEnPlaza { ejercito: col, orden: v, cantidad: 10_000 });
        c
    };
    let segunda_mitad = |e: &mut Escenario, c: u64| {
        e.avanzar(7 * HORA);
        e.ok("ana", Comando::CancelarCaravana { caravana: c });
        e.avanzar(2 * DIA);
    };

    let sin_parar = {
        let mut e = escenario(m, 9, true);
        let c = primera_mitad(&mut e);
        e.avanzar(3 * HORA);
        segunda_mitad(&mut e, c);
        (e.n.hash_estado(), e.n.estado().comercio.clone())
    };

    let (a_mitad, caravana, cuenta) = {
        let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let mut e = montar(n, m, true, 350_000, false, false);
        let c = primera_mitad(&mut e);
        assert!(e.n.metricas().ordenes_aceptadas > 20, "las órdenes de comercio entran al registro");
        e.n.foto_ahora();
        e.avanzar(3 * HORA);
        e.n.apagar().unwrap();
        (e.n.hash_estado(), c, e.cuenta)
    };
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo");
    let ids: Vec<u64> = n.estado().asentamientos.keys().copied().collect();
    let mut e = Escenario { n, a: ids[0], b: ids[1], cuenta };
    segunda_mitad(&mut e, caravana);
    assert_eq!(e.n.estado().comercio, sin_parar.1, "el comercio recuperado sigue igual que el que no se interrumpió");
    assert_eq!(e.n.hash_estado(), sin_parar.0);
    e.n.apagar().unwrap();
}

fn estado_con_comercio() -> Estado {
    use comercio::caravana::{Caravana, Carro, Escuadra};
    use comercio::orden_mercado::{OrdenMercado, TipoOrden};
    use comercio::reputacion::Reputacion;
    use comercio::viaje::{plan_uniforme, Peaje};
    let mut s = Estado::nuevo(Reglas::default(), "h".into(), 1, 0);
    let cr = s.reglas.economia.comercio.clone();
    let mut o = OrdenMercado::colocar(&cr.mercado, 3, 1, TipoOrden::Venta, Madera, 9_000, Some(4), 0, 20, true, true, 9_000, 9_000, false, None).unwrap();
    o.cantidad_cumplida = 100;
    s.comercio.libro.colocar(o.clone()).unwrap();
    o.id = 2;
    o.estado = EstadoOrden::Cumplida;
    s.comercio.libro.historial.push(o);
    let mut c = Caravana::nueva(6, 1, Punto::new(5, 6));
    c.carros = vec![Carro { tipo: TipoCarro::Reforzado, animal: Some(Animal::Camello) }, Carro { tipo: TipoCarro::Basico, animal: None }];
    c.contenido.insert(Cobre, 123);
    c.destino = Some(2);
    c.estado = EstadoCaravana::Preparando;
    c.ruta = vec![Punto::new(5, 6), Punto::new(50, 60), Punto::new(500, 600)];
    c.plan = plan_uniforme(&c.ruta, 1_000, 24_000, 3);
    c.peajes = vec![Peaje { ciudad: 2, progreso: 300_000 }];
    c.prepara_hasta = Some(77_777);
    c.escolta = vec![Escuadra { id: 9, heroe: 8, liderazgo: 14 }];
    c.anfitriona = Some(1);
    c.antes_de_batalla = Some(EstadoCaravana::Retornando);
    s.comercio.flota.push(c);
    s.comercio.reputacion.insert(1, Reputacion::desde(&cr.reputacion, -12 * PUNTO, 500, 2));
    s.comercio.reputacion.insert(7, Reputacion::desde(&cr.reputacion, 40 * PUNTO, 900, 0));
    s.comercio.ultima_caravana.insert(1, 42);
    let mr = militar::Reglas::cargar();
    let columna = militar::columna::Columna::salir(&mr, 3, Some(1), 40, militar::columna::TipoColumna::Ejercito, militar::columna::Politica::Aceptar, vec![], [(Oro, 5), (Piedra, 6)].into_iter().collect(), 10, 0, &|_| 0);
    let mut col = nucleo::Ejercito { id: 3, columna, posicion: Punto::new(1, 2), plan: Default::default(), velocidad_fija: Some(500), caravanas_adjuntas: vec![6], persiguiendo: Some(9), en_batalla: true, plan_en_pausa: Some(nucleo::PlanEnPausa { desde: 5, velocidad: 400, plan: Default::default() }), version: 0 };
    col.caravanas_adjuntas.sort();
    col.columna.participantes.push(militar::columna::Participante { heroe: 41, unido_en: 7 });
    col.columna.peticiones.push(militar::columna::Peticion { heroe: 42, pedido_en: 5, expira_en: 10_005 });
    col.columna.formacion_expira_en = Some(600_000);
    col.columna.escuadras = vec![4, 5];
    col.columna.estado = militar::racion::Estado::Marchando;
    s.ejercitos.insert(3, col);
    s.comercio.red.registrar_ruta(1, 2, 1, &[Punto::new(1_000, 1_000), Punto::new(9_000, 1_000), Punto::new(9_000, 9_000)], 5);
    s.comercio.red.registrar_ruta(2, 1, 2, &[Punto::new(9_000, 9_000), Punto::new(1_000, 1_000)], 6);
    s.comercio.flujo.insert((1, 2, Cobre), Cuenta { desde: 5, valor: -800 });
    s.comercio.importado.insert((1, Vino), Cuenta { desde: 7, valor: 300 });
    s.comercio.mercenarios.mercado.contadores.insert(Cobre, 7_000);
    s.comercio.mercenarios.mercado.repone_en = 123;
    s.comercio.mercenarios.stock.insert(2, comercio::mercenarios::StockCampamento::nuevo(&cr));
    s.comercio.mercenarios.pulso = Some(999);
    s.comercio.flota[0].costes = vec![7, 8];
    s.comercio.flota[0].pausada_desde = Some(55);
    s.comercio.siguiente_orden = 4;
    s.comercio.siguiente_caravana = 7;
    s.comercio.primer_trato.insert((1, 2), 3);
    s
}

#[test]
fn el_comercio_se_serializa_de_ida_y_vuelta_y_cualquier_campo_cambia_el_hash() {
    use comercio::reputacion::Reputacion;
    let reglas = Reglas::default();
    let rep = reglas.economia.comercio.reputacion.clone();
    let base = estado_con_comercio();
    let bytes = base.serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let vuelta = Estado::deserializar(&bytes, &reglas, "h").unwrap();
    assert_eq!(vuelta.serializar(), bytes, "serializar → deserializar → serializar es idéntico");
    assert_eq!(vuelta.comercio, base.comercio);
    assert!(Estado::deserializar(b"XXXX", &reglas, "h").is_err());
    type Cambio = (&'static str, Box<dyn Fn(&mut nucleo::EstadoComercio)>);
    let cambios: Vec<Cambio> = vec![
        ("orden.a_cambio", Box::new(|c| c.libro.ordenes[0].a_cambio = true)),
        ("orden.cumplida", Box::new(|c| c.libro.ordenes[0].cantidad_cumplida += 1)),
        ("orden.precio", Box::new(|c| c.libro.ordenes[0].precio_unitario += 1)),
        ("orden.apartado", Box::new(|c| c.libro.ordenes[0].apartado += 1)),
        ("orden.expira", Box::new(|c| c.libro.ordenes[0].expira_en += 1)),
        ("orden.estado", Box::new(|c| c.libro.ordenes[0].estado = EstadoOrden::Cancelada)),
        ("historial", Box::new(|c| c.libro.historial.clear())),
        ("caravana.contenido", Box::new(|c| *c.flota[0].contenido.get_mut(&Cobre).unwrap() += 1)),
        ("caravana.carros", Box::new(|c| c.flota[0].carros[1].animal = Some(Animal::Buey))),
        ("caravana.estado", Box::new(|c| c.flota[0].estado = EstadoCaravana::Disponible)),
        ("caravana.posicion", Box::new(|c| c.flota[0].posicion = Punto::new(1, 1))),
        ("caravana.ruta", Box::new(|c| {
            c.flota[0].ruta.pop();
        })),
        ("caravana.plan", Box::new(|c| c.flota[0].plan = None)),
        ("caravana.peajes", Box::new(|c| c.flota[0].peajes[0].progreso += 1)),
        ("caravana.prepara_hasta", Box::new(|c| c.flota[0].prepara_hasta = None)),
        ("caravana.escolta", Box::new(|c| c.flota[0].escolta[0].liderazgo += 1)),
        ("caravana.anfitriona", Box::new(|c| c.flota[0].anfitriona = None)),
        ("caravana.antes_de_batalla", Box::new(|c| c.flota[0].antes_de_batalla = None)),
        ("reputacion.valor", Box::new({
            let r = rep.clone();
            move |c| {
                c.reputacion.insert(1, Reputacion::desde(&r, -11 * PUNTO, 500, 2));
            }
        })),
        ("reputacion.t0", Box::new({
            let r = rep.clone();
            move |c| {
                c.reputacion.insert(1, Reputacion::desde(&r, -12 * PUNTO, 501, 2));
            }
        })),
        ("reputacion.alianzas", Box::new({
            let r = rep.clone();
            move |c| {
                c.reputacion.insert(1, Reputacion::desde(&r, -12 * PUNTO, 500, 1));
            }
        })),
        ("reputacion.otra_faccion", Box::new(|c| {
            c.reputacion.insert(8, Reputacion::nueva(0));
        })),
        ("ultima_caravana", Box::new(|c| *c.ultima_caravana.get_mut(&1).unwrap() += 1)),
        ("caravana.costes", Box::new(|c| c.flota[0].costes[0] += 1)),
        ("caravana.pausada_desde", Box::new(|c| c.flota[0].pausada_desde = None)),
        ("red.ruta", Box::new(|c| {
            c.red.registrar_ruta(1, 2, 1, &[Punto::new(1_000, 1_000), Punto::new(9_000, 1_000)], 5);
        })),
        ("red.ultimo_lanzamiento", Box::new(|c| {
            c.red.registrar_ruta(2, 1, 2, &[Punto::new(9_000, 9_000), Punto::new(1_000, 1_000)], 7);
        })),
        ("red.arista_nueva", Box::new(|c| {
            c.red.registrar_ruta(3, 4, 1, &[Punto::new(20_000, 20_000), Punto::new(30_000, 20_000)], 6);
        })),
        ("primer_trato", Box::new(|c| *c.primer_trato.get_mut(&(1, 2)).unwrap() += 1)),
        ("flujo", Box::new(|c| c.flujo.get_mut(&(1, 2, Cobre)).unwrap().valor += 1)),
        ("importado", Box::new(|c| c.importado.get_mut(&(1, Vino)).unwrap().valor += 1)),
        ("mercenarios.contadores", Box::new(|c| *c.mercenarios.mercado.contadores.get_mut(&Cobre).unwrap() += 1)),
        ("mercenarios.repone_en", Box::new(|c| c.mercenarios.mercado.repone_en += 1)),
        ("mercenarios.stock", Box::new(|c| *c.mercenarios.stock.get_mut(&2).unwrap().stock.get_mut(&Cobre).unwrap() += 1)),
        ("mercenarios.pulso", Box::new(|c| c.mercenarios.pulso = None)),
        ("siguiente_orden", Box::new(|c| c.siguiente_orden += 1)),
        ("siguiente_caravana", Box::new(|c| c.siguiente_caravana += 1)),
    ];
    let mut vistos = std::collections::HashSet::from([base.hash()]);
    for (nombre, f) in cambios {
        let mut s = Estado::deserializar(&bytes, &reglas, "h").unwrap();
        f(&mut s.comercio);
        assert!(vistos.insert(s.hash()), "el hash no cambió (o coincidió con otro cambio) al tocar {nombre}");
    }
    type CambioColumna = (&'static str, Box<dyn Fn(&mut nucleo::Ejercito)>);
    let columna: Vec<CambioColumna> = vec![
        ("carro", Box::new(|e| *e.columna.carga.get_mut(&Oro).unwrap() += 1)),
        ("adjuntas", Box::new(|e| e.caravanas_adjuntas.push(9))),
        ("faccion", Box::new(|e| e.columna.faccion = Some(2))),
        ("tipo", Box::new(|e| e.columna.tipo = militar::columna::TipoColumna::Personal)),
        ("lider", Box::new(|e| e.columna.lider += 1)),
        ("politica", Box::new(|e| e.columna.politica = militar::columna::Politica::Preguntar)),
        ("estado", Box::new(|e| e.columna.estado = militar::racion::Estado::Estacionada)),
        ("participante.heroe", Box::new(|e| e.columna.participantes[1].heroe += 1)),
        ("participante.unido_en", Box::new(|e| e.columna.participantes[1].unido_en += 1)),
        ("participante.orden", Box::new(|e| e.columna.participantes.reverse())),
        ("peticion.heroe", Box::new(|e| e.columna.peticiones[0].heroe += 1)),
        ("peticion.pedido_en", Box::new(|e| e.columna.peticiones[0].pedido_en += 1)),
        ("peticion.expira_en", Box::new(|e| e.columna.peticiones[0].expira_en += 1)),
        ("formacion", Box::new(|e| e.columna.formacion_expira_en = None)),
        ("escuadras.orden", Box::new(|e| e.columna.escuadras.reverse())),
        ("escuadras.una_menos", Box::new(|e| {
            e.columna.escuadras.pop();
        })),
        ("viveres.valor", Box::new(|e| e.columna.viveres.valor_en_t0 += 1)),
        ("viveres.t0", Box::new(|e| e.columna.viveres.t0 += 1)),
        ("viveres.ritmo", Box::new(|e| e.columna.viveres.por_minuto -= 1)),
        ("viveres.maximo", Box::new(|e| e.columna.viveres.maximo = Some(1))),
        ("posicion", Box::new(|e| e.posicion = Punto::new(3, 2))),
        ("velocidad_fija", Box::new(|e| e.velocidad_fija = None)),
    ];
    for (nombre, f) in columna {
        let mut s = Estado::deserializar(&bytes, &reglas, "h").unwrap();
        f(s.ejercitos.get_mut(&3).unwrap());
        assert!(vistos.insert(s.hash()), "el hash no cambió (o coincidió con otro cambio) al tocar {nombre} de la columna");
    }
}

#[test]
fn la_huella_de_las_reglas_incluye_los_bloques_de_comercio_militares_combate_y_politica() {
    use sha2::{Digest, Sha256};
    let r = Reglas::default();
    let sin_comercio = asentamiento::datos::texto_de_parametros() + &asentamiento::datos::texto_de_parametros_de(nucleo::urbanismo::DOC_TRAZADO);
    let con_comercio = sin_comercio.clone() + &comercio::datos::texto_de_parametros();
    let con_militar = con_comercio.clone() + &militar::datos::texto_de_parametros();
    let con_combate = con_militar.clone() + &combate::datos::texto_de_parametros();
    let con_politica = con_combate.clone() + &politica::datos::texto_de_parametros();
    let con_misiones = con_politica.clone() + &asentamiento::datos::texto_de_parametros_de(nucleo::misiones::DOC_MISIONES);
    let con_participacion = con_misiones.clone() + &asentamiento::datos::texto_de_parametros_de(nucleo::participacion::DOC_PARTICIPACION);
    let con_recurrentes = con_participacion + &asentamiento::datos::texto_de_parametros_de(nucleo::recurrentes::DOC_RECURRENTES);
    let con_contratos = con_recurrentes.clone() + &mercenarios::datos::texto_de_parametros();
    let con_grupos = con_contratos.clone() + &asentamiento::datos::texto_de_parametros_de(nucleo::grupos::DOC_GRUPOS);
    let con_social = con_grupos.clone() + &asentamiento::datos::texto_de_parametros_de(nucleo::social::DOC_SOCIAL);
    assert_eq!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_social).into()));
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_contratos).into()), "las cifras del grupo entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_grupos).into()), "los topes de amigos y bloqueados entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_recurrentes).into()), "los contratos de mercenarios entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_misiones.clone()).into()), "los puntos de participación entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_politica).into()), "el catálogo de misiones entra en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_combate).into()), "los bloques de la política entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_militar).into()), "los bloques del combate entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(con_comercio).into()), "los bloques militares entran en la huella");
    assert_ne!(r.economia.huella(), nucleo::hex(&Sha256::digest(sin_comercio).into()));
    let bytes = estado_con_comercio().serializar();
    let huella = r.economia.huella().as_bytes().to_vec();
    let mut sucia = bytes.clone();
    let pos = sucia.windows(huella.len()).position(|w| w == &huella[..]).expect("la foto lleva la huella");
    sucia[pos] = if sucia[pos] == b'0' { b'1' } else { b'0' };
    assert!(Estado::deserializar(&sucia, &r, "h").is_err());
}

#[test]
fn los_pasos_de_las_plazas_no_tocan_el_estado_de_comercio_ni_programan_eventos() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, false);
    let antes = e.n.estado().comercio.clone();
    let eventos0 = e.n.metricas().eventos;
    e.avanzar(3 * DIA);
    assert!(e.n.metricas().eventos - eventos0 >= 2 * 3 * 1440 - 4, "corren los pasos de minuto de las dos plazas");
    assert_eq!(e.n.estado().comercio, antes);
    assert!(e.n.estado().cola.volcar().iter().all(|ev| !matches!(ev.carga, nucleo::Carga::Comercio { .. } | nucleo::Carga::Reputacion(_))));
}

#[test]
fn la_tabla_de_precios_se_rehace_cada_minuto_y_no_en_cada_cambio_del_stock_y_va_en_la_foto() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let b = e.b;
    let ahora = |n: &Nucleo| comercio::precio::TablaPrecios::de(&n.estado().reglas.economia.comercio.precio, n.estado().asentamientos.values().map(|a| &a.economia.almacen));
    let vence = e.n.estado().precios_en.expect("el plazo de la tabla está armado");
    assert!(e.n.estado().precios.is_some());
    let vigente = e.n.tabla_de_precios().into_owned();

    e.dar(b, Cobre, 300_000);
    assert_ne!(ahora(&e.n).precio(Cobre), vigente.precio(Cobre), "el cobre dado mueve el precio de ahora");
    assert_eq!(e.n.tabla_de_precios().precio(Cobre), vigente.precio(Cobre), "la orden lee la tabla vigente");
    assert_eq!(e.n.estado().precios_en, Some(vence), "y no rearma el plazo pendiente");

    e.avanzar_hasta(vence);
    assert_eq!(*e.n.tabla_de_precios(), ahora(&e.n));
    assert_ne!(e.n.tabla_de_precios().precio(Cobre), vigente.precio(Cobre));
    assert_eq!((e.n.estado().precios_en, e.n.estado().precios_rearmar), (Some(vence + MIN), false));

    let bytes = e.n.estado().serializar();
    let vuelta = Estado::deserializar(&bytes, &e.n.estado().reglas, &e.n.estado().mundo_hash).unwrap();
    assert_eq!((&vuelta.precios, vuelta.precios_en), (&e.n.estado().precios, e.n.estado().precios_en));
}

#[test]
fn quitar_carros_los_deja_libres_en_el_cupo_y_se_asignan_o_se_destruyen_y_las_del_taller_se_descartan() {
    let m = con_mundo!();
    let mut e = escenario_hermanas(m, 7);
    let (a, b) = (e.a, e.b);
    let c1 = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.avanzar(10 * MIN);
    let c2 = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    for k in 0..3 {
        e.ok("ana", Comando::AnadirCarro { caravana: c1, tipo: TipoCarro::Basico });
        e.ok("ana", Comando::AnadirAnimal { caravana: c1, carro: k, animal: Animal::Buey });
    }
    assert_eq!(e.rechazada("beto", Comando::QuitarCarro { caravana: c1, carro: 0 }), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::QuitarCarro { caravana: c1, carro: 9 }), rechazos::CARAVANA_CARRO_INEXISTENTE);
    e.ok("ana", Comando::QuitarCarro { caravana: c1, carro: 1 });
    assert_eq!(e.n.caravana(c1).unwrap().carros.len(), 2);
    assert_eq!(e.n.estado().comercio.carros_libres[&a], vec![comercio::caravana::Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }]);
    let interior = nucleo::proyeccion::interior::asentamiento(&e.n, a).unwrap();
    assert_eq!(interior.carros_libres.iter().map(|k| (k.tipo_carro.as_str(), k.animal.as_deref())).collect::<Vec<_>>(), vec![("basico", Some("buey"))], "el contrato los lleva");
    assert_eq!(e.rechazada("ana", Comando::AnadirCarro { caravana: c2, tipo: TipoCarro::Basico }), rechazos::CARAVANA_CUPO_DE_CARROS);
    assert_eq!(e.rechazada("ana", Comando::AsignarCarroLibre { caravana: c2, carro: 1 }), rechazos::CARAVANA_CARRO_LIBRE_INEXISTENTE);
    e.ok("ana", Comando::AsignarCarroLibre { caravana: c2, carro: 0 });
    assert_eq!((e.n.caravana(c2).unwrap().carros.len(), e.n.caravana(c2).unwrap().carros[0].animal), (1, Some(Animal::Buey)));
    assert!(e.n.estado().comercio.carros_libres.is_empty());
    e.ok("ana", Comando::QuitarCarro { caravana: c2, carro: 0 });
    let madera = cantidad(&e.n, a, Madera);
    assert_eq!(e.rechazada("beto", Comando::DestruirCarroLibre { asentamiento: a, carro: 0 }), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::DestruirCarroLibre { asentamiento: a, carro: 1 }), rechazos::CARAVANA_CARRO_LIBRE_INEXISTENTE);
    e.ok("ana", Comando::DestruirCarroLibre { asentamiento: a, carro: 0 });
    assert!(e.n.estado().comercio.carros_libres.is_empty());
    assert_eq!(cantidad(&e.n, a, Madera), madera, "sin devolver nada");
    e.ok("ana", Comando::TerminarCaravana { caravana: c1 });
    e.dar(a, Cobre, 10_000);
    e.ok("ana", Comando::PrepararCaravana { caravana: c1, destino: b, carga: vec![(Cobre, 1_000)], salir_en: Some(e.n.ahora() + 2 * DIA), escolta: None });
    assert_eq!(e.rechazada("ana", Comando::QuitarCarro { caravana: c1, carro: 0 }), rechazos::CARAVANA_NO_EN_TALLER);
    assert_eq!(e.rechazada("ana", Comando::DisolverCaravana { caravana: c1 }), rechazos::CARAVANA_NO_EN_TALLER);
    e.ok("ana", Comando::AnadirCarro { caravana: c2, tipo: TipoCarro::Basico });
    e.avanzar(10 * MIN);
    assert_eq!(e.rechazada("ana", Comando::CrearCaravana { asentamiento: a }), rechazos::CARAVANA_CUPO_DE_CARAVANAS);
    let madera = cantidad(&e.n, a, Madera);
    assert_eq!(e.rechazada("beto", Comando::DisolverCaravana { caravana: c2 }), rechazos::NO_AUTORIZADO);
    e.ok("ana", Comando::DisolverCaravana { caravana: c2 });
    assert!(e.n.caravana(c2).is_none());
    assert!(e.n.estado().comercio.carros_libres.is_empty(), "sus carros se pierden: no quedan libres");
    assert_eq!(cantidad(&e.n, a, Madera), madera, "sin devolver nada");
    e.ok("ana", Comando::CrearCaravana { asentamiento: a });
}

#[test]
fn com_04_camino_real_y_flujo_solo_cuentan_el_cobre_ingresado() {
    let m = con_mundo!();
    let mut e = escenario(m, 7, true);
    let (a, b) = (e.a, e.b);
    let ca = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.ok("ana", Comando::AnadirCarro { caravana: ca, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: ca, carro: 0, animal: Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: ca });
    e.dar(a, Cobre, 60_000);
    let (n, _lanzada) = comun::mercenarios::retocado(m, &e.n, |s| {
        s.asentamientos.get_mut(&b).unwrap().faccion = 1;
        s.combate.bandidos.clear();
    });
    e.n = n;
    e.ok("ana", Comando::PrepararCaravana { caravana: ca, destino: b, carga: vec![(Cobre, 60_000)], salir_en: None, escolta: None });
    while e.n.caravana(ca).unwrap().llegada_en().is_none() {
        e.avanzar(MIN);
    }
    let fin = e.n.caravana(ca).unwrap().llegada_en().unwrap();
    e.avanzar_hasta(fin - 1);
    let (n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| {
        s.asentamientos.get_mut(&b).unwrap().faccion = 2;
        s.tecnologia.era = 3;
        let almacen = &mut s.asentamientos.get_mut(&b).unwrap().economia.almacen;
        almacen.poner(Cobre, almacen.capacidad(Cobre) - 20_000);
    });
    e.n = n;
    let contador = tecnologia::Contador::ComercioEntreFacciones;
    let antes = e.n.tecnologia().contador(contador);
    let esperada = comision_esperada(&e.n, a, b, &[(Cobre, 20_000)]) / 1_000 * 1_000;
    let cobre_b = cantidad(&e.n, b, Cobre);
    e.avanzar_hasta(fin);
    let llega = &comun::mercenarios::hechos(&e.n, "comercio.caravana_llega")[0];
    assert_eq!((cantidad(&e.n, b, Cobre) - cobre_b, llega.dato("perdido")), (20_000, Some(40_000)));
    let neto = e.n.estado().comercio.flujo[&(1, 2, Cobre)].valor;
    assert!(esperada > 0);
    assert_eq!((neto, e.n.tecnologia().contador(contador) - antes, llega.dato("comision")), (20_000, 20, Some(esperada)));
}

#[test]
fn las_decisiones_cambian_el_espacio_de_comercio_los_cupos_de_flota_y_el_presupuesto_de_muralla() {
    let m = con_mundo!();
    let e = escenario(m, 7, true);
    let a = e.a;
    let espacio = |n: &Nucleo| nucleo::proyeccion::interior::asentamiento(n, a).unwrap().espacio_comercio_total;
    let cupos = |n: &Nucleo| n.cupos_de_flota(a).map(|c| (c.caravanas, c.carros)).unwrap();
    let coste = |n: &Nucleo| n.presupuesto_de_recinto(a, 1).ok().map(|p| p.coste);
    let con = |e: &Escenario, ids: &[(u32, &str)]| {
        let ids: Vec<(u32, String)> = ids.iter().map(|&(n, d)| (n, d.to_string())).collect();
        comun::mercenarios::retocado(m, &e.n, move |s| {
            let eco = &mut s.asentamientos.get_mut(&a).unwrap().economia;
            eco.decisiones = ids.into_iter().collect();
        })
    };
    let (sin, _d0) = con(&e, &[]);
    let (base_espacio, base_cupos, base_coste) = (espacio(&sin), cupos(&sin), coste(&sin).expect("se puede trazar"));
    assert!(base_espacio > 0);
    let (n, _d) = con(&e, &[(1, "caminera"), (4, "flota"), (5, "puerto_franco")]);
    assert_eq!(espacio(&n), base_espacio * 5 / 2, "Caminera (+25 %) por Puerto franco (doble)");
    assert_eq!(cupos(&n), ((base_cupos.0 * 3).div_ceil(2), (base_cupos.1 * 3).div_ceil(2)));
    let tomadas = nucleo::proyeccion::interior::asentamiento(&n, a).unwrap().decisiones;
    let explica = |id: &str, factor: &str| tomadas.iter().any(|d| d.id == id && (d.gana.contains_key(factor) || d.paga.contains_key(factor)));
    assert!(explica("flota", "factorFlota") && explica("caminera", "factorCosteMuralla") && explica("puerto_franco", "factorEspacioComercio"), "lo que cambia lo explica la decisión a la vista: {tomadas:?}");
    for (x, y) in coste(&n).unwrap().iter().zip(&base_coste) {
        assert_eq!(x.1, y.1 * 13 / 10, "Caminera encarece la muralla un 30 %");
    }
}

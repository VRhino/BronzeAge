//! El almacén personal y las caravanas a mano (5G-a, 2026-10-24; Movimiento_Ejercitos §3.3 y §9, Heroe_Y_Tropa §4.4): `guardarEnAlmacenPersonal`, `sacarDelAlmacenPersonal`, `cargarCaravana`,
//! `soltarCaravana` y `reclamarCaravana`, cada una con sus rechazos y con la conservación (lo que sale de un sitio entra en el otro, en unidades enteras). Portadas de
//! `residenciaMercenaria.test.ts` («almacén personal»), `comandosMercenarios.test.ts` y `avanzarEjercitos.test.ts` (`cargarCaravanaAdjunta`, `soltarCaravana`) del TypeScript. Sobre el artefacto
//! de mundo real (`generador/salida/mundo/mundo-*.bin`); se omiten si no está. Las pruebas por el WebSocket real están al final.

mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::Recurso::{self, *};
use base::{Punto, MS_POR_MINUTO};
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use comun::real::{campamento, en_tierra, mundo, sitio_rico, M};
use comun::sesion::*;
use contrato::v1::{self as pb, orden, TipoCliente};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Dato, Estado, LadoDelFondo, Nucleo, PagarCon, Peticion, Reglas, Resultado, Respuesta};

const HORA: i64 = 60 * MS_POR_MINUTO;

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

fn arranque(m: &M) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

/// Los datos enteros de un hecho y su texto `sentido`, si lo lleva.
type Hecho = (Vec<(&'static str, i64)>, Option<String>);

/// Cada hecho `codigo`.
fn hechos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0)
        .unwrap()
        .flat_map(|c| c.eventos.iter())
        .filter(|e| e.codigo == codigo)
        .map(|e| (e.datos.clone(), e.valores.iter().find_map(|(k, v)| if *k == "sentido" { if let Dato::Texto(s) = v { Some(s.clone()) } else { None } } else { None })))
        .collect()
}

fn dato(datos: &[(&'static str, i64)], clave: &str) -> i64 {
    datos.iter().find(|(k, _)| *k == clave).unwrap_or_else(|| panic!("falta «{clave}» en {datos:?}")).1
}

struct Esc {
    n: Nucleo,
    cuenta: u64,
}

impl Esc {
    fn nuevo(m: &M) -> Self {
        Esc { n: Nucleo::nuevo(arranque(m)), cuenta: 0 }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        // Andamiaje (5E): una orden de plaza de quien mandaba en ella antes del sistema 5 se da como administración (`comun::mandaba`).
        let p = if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) { p.de_admin() } else { p };
        let t = self.n.ahora();
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn no(&mut self, actor: &str, c: Comando) -> &'static str {
        let antes = self.n.estado().version;
        let r = self.ord(actor, c);
        assert_eq!(self.n.estado().version, antes, "un rechazo no versiona");
        codigo(&r)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn heroe(&mut self, cuenta: &str, campamento: u32) -> u64 {
        self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
    }
    fn personal(&self, h: u64, r: Recurso) -> i64 {
        self.n.heroe(h).unwrap().almacen_personal.get(&r).copied().unwrap_or(0)
    }
    fn carro(&self, col: u64, r: Recurso) -> i64 {
        self.n.ejercito(col).unwrap().columna.carga.get(&r).copied().unwrap_or(0)
    }
    fn almacen(&self, plaza: u64, r: Recurso) -> i64 {
        self.n.economia(plaza).unwrap().almacen.cantidad(r)
    }
    fn contenido(&self, k: u64, r: Recurso) -> i64 {
        self.n.caravana(k).unwrap().contenido.get(&r).copied().unwrap_or(0)
    }
    /// La columna marcha hasta `destino` y llega.
    fn llevar(&mut self, cuenta: &str, col: u64, destino: Punto) {
        // Si ya está (en el contorno de la plaza a la que va), no cambia nada.
        let r = self.ord(cuenta, Comando::MarcharA { ejercito: col, destino });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
        if let Some(fin) = self.n.ejercito(col).unwrap().plan.fin() {
            self.n.avanzar_hasta(fin);
        }
    }
    fn dar(&mut self, plaza: u64, recurso: Recurso, cantidad: i64) {
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
}

/// Funda en `p` una plaza de `faccion` con una columna de administración de `dueno`.
fn fundar(e: &mut Esc, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let t = e.n.ahora();
    let col = e.n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
    let lider = e.n.ejercito(col).unwrap().columna.lider;
    let plaza = e.ok(dueno, Comando::Fundar { ejercito: col }).creadas[0];
    // La plaza nace sin Gobernador (2026-12-11): la administración le da el Líder, como hacía de oficio el motor.
    e.ok("admin", Comando::AsignarCargoLocal { heroe: lider, asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, designado: lider });
    plaza
}

// ───────────────────────────── 1. El almacén personal, en un campamento ─────────────────────────────

#[test]
fn el_almacen_personal_se_llena_y_se_vacia_con_el_carro_dentro_o_a_la_puerta_de_la_residencia_sin_crear_ni_perder_nada() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let ana = e.heroe("ana", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 300_000 });
    // Dentro de su residencia también (decisión del autor 5G-a-2): el carro es el que lleva consigo, de 500 u.
    let con_el = |e: &Esc, r| e.n.heroe(ana).unwrap().carro.get(&r).copied().unwrap_or(0);
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 10_000 }), rechazos::CARRO_NO_LLEVA, "aún no lleva nada");
    e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 20_000 });
    e.ok("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 5_000 });
    assert_eq!((e.personal(ana, Madera), con_el(&e, Madera)), (285_000, 15_000));
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Piedra, cantidad: 600_000 });
    e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Piedra, cantidad: 999_000_000 });
    assert_eq!((con_el(&e, Piedra), e.personal(ana, Piedra)), (485_000, 115_000), "hasta las 500 u. del carro");
    e.ok("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Piedra, cantidad: 485_000 });
    assert_eq!((e.personal(ana, Piedra), con_el(&e, Piedra)), (600_000, 0));
    assert_eq!(hechos(&e.n, "heroe.almacen_personal").len(), 4);
    // Sale con el carro que trajo (15 de madera) más lo que carga del almacén.
    let col = e.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: ana, escuadras: vec![], carga: vec![(Madera, 185_000)], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    let madera = |e: &Esc| e.personal(ana, Madera) + e.carro(col, Madera);
    assert_eq!((e.personal(ana, Madera), e.carro(col, Madera), madera(&e)), (100_000, 200_000, 300_000));

    // Guarda lo pedido en unidades enteras (50,7 → 50) y lo saca hasta lo que cabe en el carro.
    e.ok("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 50_700 });
    assert_eq!((e.personal(ana, Madera), e.carro(col, Madera), madera(&e)), (150_000, 150_000, 300_000));
    let cap = e.n.capacidad_de_carga(col).unwrap();
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Piedra, cantidad: cap - 150_000 - 40_000 });
    e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 999_999_000 });
    assert_eq!((e.personal(ana, Madera), e.carro(col, Madera), madera(&e)), (110_000, 190_000, 300_000), "solo cabían 40 en el carro");
    let h = hechos(&e.n, "heroe.almacen_personal").split_off(4);
    assert_eq!(h.iter().map(|(d, s)| (dato(d, "heroe") as u64, dato(d, "cantidad"), s.clone().unwrap())).collect::<Vec<_>>(), vec![(ana, 50_000, "guarda".into()), (ana, 40_000, "saca".into())]);
    assert_eq!(dato(&h[0].0, "recurso"), dato(&h[1].0, "recurso"));
    // Con el carro lleno no se saca; sin nada guardado de un recurso, tampoco.
    assert_eq!(e.no("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 1_000 }), rechazos::CARRO_LLENO);
    assert_eq!(e.no("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: 1_000 }), rechazos::ALMACEN_SIN_EXISTENCIAS);

    // El tope del almacén es en total, de cualquier recurso: con 10 de hueco entran 10 de piedra y luego nada.
    let hueco = 2_000_000 - 110_000 - 600_000 - 10_000; // 2.000 desde el 2026-11-05
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: hueco });
    let piedra = |e: &Esc| e.personal(ana, Piedra) + e.carro(col, Piedra);
    let antes = piedra(&e);
    e.ok("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Piedra, cantidad: 100_000 });
    assert_eq!((e.personal(ana, Piedra), piedra(&e)), (610_000, antes));
    assert_eq!(e.n.heroe(ana).unwrap().almacen_personal.values().sum::<i64>(), 2_000_000);
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Piedra, cantidad: 1_000 }), rechazos::ALMACEN_PERSONAL_LLENO);
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Estano, cantidad: 1_000 }), rechazos::CARRO_NO_LLEVA);
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 999 }), rechazos::CANTIDAD_NO_POSITIVA, "menos de una unidad");
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: -5_000 }), rechazos::CANTIDAD_NO_POSITIVA);

    // Solo el Líder (el carro es común): beto se une en campo y no puede.
    let beto = e.heroe("beto", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: beto, faccion: Some(1) });
    e.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: beto, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    e.ok("beto", Comando::UnirseEnCampo { heroe: beto, ejercito: col });
    assert_eq!(e.n.heroe(beto).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(col));
    assert_eq!(e.no("beto", Comando::GuardarEnAlmacenPersonal { heroe: beto, recurso: Madera, cantidad: 1_000 }), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.no("beto", Comando::Desechar { heroe: beto, caravana: None, recurso: Madera, cantidad: None }), rechazos::COLUMNA_SOLO_EL_LIDER);
    // Tampoco paga con ese carro en el campamento: ni compra ni recluta con el oro del Líder (revisión del 2026-11-29, hallazgo 21).
    assert_eq!(e.no("beto", Comando::ComprarEnCampamento { heroe: beto, campamento: 0, recurso: Cobre, cantidad: 1_000, pagar_con: Some(PagarCon::Carro) }), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.no("beto", Comando::ReclutarEnCampamento { heroe: beto, tropa: Tropa::MiliciaLanceros, pagar_con: PagarCon::Carro }), rechazos::COLUMNA_SOLO_EL_LIDER);
    // Ni compra en la taberna del campamento, de visita, con el carro de la columna (hallazgo 99: la prueba que le faltaba al 78).
    e.ok("admin", Comando::FijarResidencia { heroe: beto, residencia: None });
    let mirada = Comando::ComprarMirada { heroe: beto, origen: nucleo::memoria::OrigenIntel::Campamento(0), centro: campamento(&m.0, 0) };
    assert_eq!(e.no("beto", mirada), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.no("beto", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: 1_000 }), rechazos::NO_AUTORIZADO, "el héroe no es suyo");

    // Lejos de la puerta de su residencia, no; y sin residencia no hay almacén.
    let lejos = en_tierra(&m.0, campamento(&m.0, 0), 30_000, 0);
    e.llevar("ana", col, lejos);
    assert_eq!(e.no("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: 1_000 }), rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA);
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 1_000 }), rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA);
    e.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: None });
    assert_eq!(e.no("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 1_000 }), rechazos::HEROE_SIN_RESIDENCIA);
}

#[test]
fn si_reside_en_una_plaza_su_almacen_personal_esta_a_la_puerta_de_esa_plaza() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let p = sitio_rico(&e.n, &m.0, 0, 1);
    let a = fundar(&mut e, "ana", 1, p);
    let ana = e.heroe("ana", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    e.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: Some(Residencia::Asentamiento(a as u32)) });
    e.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(a as u32) });
    e.dar(a, Madera, 20_000);
    let col = e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: ana, escuadras: vec![], carga: vec![(Madera, 20_000)] }).creadas[0];
    e.ok("ana", Comando::GuardarEnAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 15_000 });
    assert_eq!((e.personal(ana, Madera), e.carro(col, Madera)), (15_000, 5_000));
    // La puerta del campamento donde nació ya no es su residencia.
    e.llevar("ana", col, campamento(&m.0, 0));
    assert_eq!(e.no("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 1_000 }), rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA);
}

#[test]
fn dentro_del_campamento_el_fondo_y_el_mercado_ven_el_carro_que_lleva_el_heroe() {
    // 2026-11-02 (pedido del autor): dentro del campamento, aportar al fondo y comprar en su mercado pueden ir con el carro, no solo con el almacén personal.
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let ana = e.heroe("ana", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 100_000 });
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: 200_000 });
    e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 30_000 });
    e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Oro, cantidad: 100_000 });
    let con_el = |e: &Esc, r| e.n.heroe(ana).unwrap().carro.get(&r).copied().unwrap_or(0);
    let fondo = |e: &Esc, r| e.n.estado().fundacion.fondos.get(&0).and_then(|f| f.get(&ana)).and_then(|m| m.get(&r)).copied().unwrap_or(0);
    assert_eq!((con_el(&e, Madera), con_el(&e, Oro), e.personal(ana, Madera)), (30_000, 100_000, 70_000));

    // El fondo: del carro que lleva dentro (antes pedía la columna a la puerta) y de vuelta a él.
    e.ok("ana", Comando::AportarARefundacion { heroe: ana, recurso: Madera, cantidad: 20_000, lado: LadoDelFondo::Carro });
    assert_eq!((con_el(&e, Madera), fondo(&e, Madera), e.personal(ana, Madera)), (10_000, 20_000, 70_000));
    e.ok("ana", Comando::RetirarDeRefundacion { heroe: ana, recurso: Madera, cantidad: 5_000, lado: LadoDelFondo::Carro });
    assert_eq!((con_el(&e, Madera), fondo(&e, Madera)), (15_000, 15_000));
    assert_eq!(e.no("ana", Comando::AportarARefundacion { heroe: ana, recurso: Estano, cantidad: 1_000, lado: LadoDelFondo::Carro }), rechazos::CARRO_NO_LLEVA);

    // El mercado: con `pagar_con: Carro` paga con el oro del carro y la compra va al carro; el almacén personal no se toca.
    let personal_antes = e.n.heroe(ana).unwrap().almacen_personal.clone();
    let oro = con_el(&e, Oro);
    e.ok("ana", Comando::ComprarEnCampamento { heroe: ana, campamento: 0, recurso: Cobre, cantidad: 5_000, pagar_con: Some(PagarCon::Carro) });
    assert_eq!(con_el(&e, Cobre), 5_000);
    assert!(con_el(&e, Oro) < oro, "pagó con el oro del carro");
    assert_eq!(e.n.heroe(ana).unwrap().almacen_personal, personal_antes);
    // El residente que paga con el carro sigue con su cupo diario y no compra trigo para el carro.
    assert_eq!(e.no("ana", Comando::ComprarEnCampamento { heroe: ana, campamento: 0, recurso: Trigo, cantidad: 1_000, pagar_con: Some(PagarCon::Carro) }), rechazos::MERCENARIOS_TRIGO_NO_VA_AL_CARRO);
    // Sin lado, el residente sigue pagando con su almacén personal.
    let carro_antes = e.n.heroe(ana).unwrap().carro.clone();
    e.ok("ana", Comando::ComprarEnCampamento { heroe: ana, campamento: 0, recurso: Cobre, cantidad: 2_000, pagar_con: None });
    assert_eq!((e.personal(ana, Cobre), &e.n.heroe(ana).unwrap().carro), (2_000, &carro_antes));

    // Sin residir aquí no hay almacén personal ni carro que trajera: dentro y sin columna, nada que pagar.
    e.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: None });
    assert_eq!(e.no("ana", Comando::ComprarEnCampamento { heroe: ana, campamento: 0, recurso: Cobre, cantidad: 1_000, pagar_con: Some(PagarCon::AlmacenPersonal) }), rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA);
    assert_eq!(e.no("ana", Comando::ComprarEnCampamento { heroe: ana, campamento: 0, recurso: Cobre, cantidad: 1_000, pagar_con: None }), rechazos::HEROE_SIN_COLUMNA);
    assert_eq!(e.no("ana", Comando::AportarARefundacion { heroe: ana, recurso: Madera, cantidad: 1_000, lado: LadoDelFondo::Carro }), rechazos::HEROE_SIN_COLUMNA);
}

// ───────────────────────────── 2. Cargar, soltar y reclamar caravanas ─────────────────────────────

/// Una plaza de la Facción 1 con Mercado activo, «ana» residente con una milicia y su ejército a la puerta con una caravana de la plaza enganchada; y otra plaza de la Facción 1 lejos.
struct ConCaravana {
    e: Esc,
    a: u64,
    c: u64,
    ana: u64,
    ej: u64,
    k: u64,
}

fn con_caravana(m: &M) -> ConCaravana {
    // Sin campamentos que aparecen solos: el saqueo de una caravana abre una convocatoria que bloquea a la columna al cruzar uno (Orden_Publico §7.6).
    let a = arranque(m);
    let mut e = Esc { n: Nucleo::nuevo(Arranque { reglas: comun::sin_bandidos_que_aparecen(a.reglas.clone()), ..a }), cuenta: 0 };
    let pa = sitio_rico(&e.n, &m.0, 0, 1);
    let a = fundar(&mut e, "ana", 1, pa);
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let pc = sitio_rico(&e.n, &m.0, 0, 1);
    let c = fundar(&mut e, "ana", 1, pc);
    e.avanzar(24 * HORA);
    e.dar(a, Madera, 350_000);
    e.ok("admin", Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    e.dar(a, Cobre, 100_000);
    e.dar(a, Madera, 100_000);
    let k = e.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.ok("ana", Comando::ReservarCaravana { caravana: k, reservada: true });
    e.ok("ana", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: k });
    let ana = e.heroe("ana", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    e.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: Some(Residencia::Asentamiento(a as u32)) });
    e.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(a as u32) });
    let milicia = e.ok("ana", Comando::ReclutarTropa { asentamiento: a, heroe: ana, tropa: Tropa::MiliciaLanceros }).creadas[0];
    let ej = e.ok("ana", Comando::MovilizarEjercito { asentamiento: a, heroe: ana, escuadras: vec![milicia], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    ConCaravana { e, a, c, ana, ej, k }
}

#[test]
fn cargar_una_caravana_adjunta_saca_del_almacen_de_la_plaza_a_cuya_puerta_esta_lo_que_le_cabe() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, ej, k, .. } = con_caravana(m);
    let cargar = |recurso, cantidad, asentamiento| Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento, recurso, cantidad };
    assert_eq!(e.no("ana", cargar(Piedra, 5_000, a)), rechazos::CARAVANA_NO_ESTA_ADJUNTA, "aún no va con la columna");
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });

    e.dar(a, Piedra, 50_000);
    let piedra = |e: &Esc| e.almacen(a, Piedra) + e.contenido(k, Piedra);
    let antes = (e.almacen(a, Piedra), piedra(&e));
    let cap0 = e.n.capacidad_de_carga(ej).unwrap();
    e.ok("ana", cargar(Piedra, 20_400, a));
    assert_eq!(e.n.capacidad_de_carga(ej), Some(cap0 - 20_000), "la columna cuenta solo el hueco libre de su adjunta (5G-a-4)");
    assert_eq!((e.almacen(a, Piedra), e.contenido(k, Piedra), piedra(&e)), (antes.0 - 20_000, 20_000, antes.1), "en unidades enteras, nada se crea ni se pierde");
    let h = hechos(&e.n, "ejercito.caravana_cargada");
    assert_eq!((dato(&h[0].0, "caravana") as u64, dato(&h[0].0, "plaza") as u64, dato(&h[0].0, "cargado")), (k, a, 20_000));

    // Rechazos: menos de una unidad, sin existencias, otra plaza lejos, otra Facción y quien no va en la columna.
    assert_eq!(e.no("ana", cargar(Piedra, 500, a)), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!(e.almacen(a, LingoteBronce), 0);
    assert_eq!(e.no("ana", cargar(LingoteBronce, 5_000, a)), rechazos::ALMACEN_SIN_EXISTENCIAS);
    assert_eq!(e.no("ana", cargar(Piedra, 5_000, c)), rechazos::ASENTAMIENTO_FUERA_DE_LA_PUERTA);
    let pz = sitio_rico(&e.n, &m.0, 1, 2);
    let ajena = fundar(&mut e, "zed", 2, pz);
    e.dar(ajena, Piedra, 50_000);
    assert_eq!(e.no("admin", cargar(Piedra, 5_000, ajena)), rechazos::CARAVANA_PLAZA_AJENA, "una plaza de otra Facción no le abre su almacén");
    assert_eq!(e.no("zed", cargar(Piedra, 5_000, a)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("ana", Comando::CargarCaravana { ejercito: 999, caravana: k, asentamiento: a, recurso: Piedra, cantidad: 5_000 }), rechazos::EJERCITO_DESCONOCIDO);
    assert_eq!(e.no("ana", Comando::CargarCaravana { ejercito: ej, caravana: 999, asentamiento: a, recurso: Piedra, cantidad: 5_000 }), rechazos::CARAVANA_DESCONOCIDA);

    // El carro común ya puede ocupar parte del hueco de la adjunta: con la columna a 5 u. de su límite solo entran 5, aunque la caravana tenga más sitio.
    let libre = e.n.capacidad_de_carga(ej).unwrap() - e.n.ejercito(ej).unwrap().columna.carga.values().sum::<i64>();
    e.ok("admin", Comando::DarSuministro { ejercito: ej, recurso: Trigo, cantidad: libre - 5_000 });
    e.dar(a, Piedra, 50_000);
    e.ok("ana", cargar(Piedra, 20_000, a));
    assert_eq!(e.contenido(k, Piedra), 25_000);
    assert_eq!(e.no("ana", cargar(Piedra, 1_000, a)), rechazos::CARAVANA_SIN_CAPACIDAD);
    let carga: i64 = e.n.ejercito(ej).unwrap().columna.carga.values().sum();
    assert_eq!(e.n.capacidad_de_carga(ej), Some(carga), "llena hasta su límite, ni una unidad más");
}

#[test]
fn una_adjunta_llena_no_da_espacio_a_la_columna() {
    // Decisión del autor 5G-a-4: cada carro tiene un espacio fijo y nunca se llena por encima de su límite.
    let m = con_mundo!();
    let ConCaravana { mut e, a, ej, k, .. } = con_caravana(m);
    let cargar = |cantidad| Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento: a, recurso: Piedra, cantidad };
    let un_carro = militar::Reglas::cargar().logistica.capacidad_carro;
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    assert!(e.n.capacidad_de_carga(ej).unwrap() > un_carro, "vacía, la adjunta suma su capacidad");
    // Se llena hasta su capacidad y entonces se rechaza; lo cargado sigue siendo lo que salió del almacén.
    let mut llena = false;
    for _ in 0..40 {
        e.dar(a, Piedra, 500_000);
        let r = e.ord("ana", cargar(999_000_000));
        if !r.aceptada() {
            assert_eq!(codigo(&r), rechazos::CARAVANA_SIN_CAPACIDAD);
            llena = true;
            break;
        }
    }
    assert!(llena, "la caravana tiene un tope");
    let cargado: i64 = hechos(&e.n, "ejercito.caravana_cargada").iter().map(|(d, _)| dato(d, "cargado")).sum();
    assert_eq!(e.contenido(k, Piedra), cargado);
    assert_eq!(e.n.capacidad_de_carga(ej), Some(un_carro), "llena, no da espacio: queda el carro del héroe");
    // El botín o lo que se le dé solo entra en el carro del héroe.
    e.ok("admin", Comando::DarSuministro { ejercito: ej, recurso: Trigo, cantidad: 10 * un_carro });
    assert_eq!(e.n.ejercito(ej).unwrap().columna.carga.values().sum::<i64>(), un_carro);
}

#[test]
fn soltar_una_caravana_solo_vale_dentro_de_la_plaza_donde_entro_la_columna_y_en_otra_plaza_queda_aparcada() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, ana, ej, k } = con_caravana(m);
    let soltar = |heroe| Comando::SoltarCaravana { ejercito: ej, caravana: k, heroe };
    assert_eq!(e.no("ana", soltar(ana)), rechazos::CARAVANA_NO_ESTA_ADJUNTA);
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    e.dar(a, Piedra, 30_000);
    e.ok("ana", Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento: a, recurso: Piedra, cantidad: 30_000 });
    let beto = e.heroe("beto", 0);
    assert_eq!(e.no("ana", soltar(beto)), rechazos::NO_AUTORIZADO, "el héroe de otro");
    assert_eq!(e.no("beto", soltar(beto)), rechazos::NO_AUTORIZADO, "quien no va en la columna");

    // Solo dentro de una plaza (decisión del autor 5G-a-5): a su puerta, que es fuera, no; en mundo abierto, tampoco.
    assert_eq!(e.no("ana", soltar(ana)), rechazos::CARAVANA_SOLTAR_SOLO_DENTRO, "a la puerta");
    let pos = e.n.estado().asentamientos[&a].posicion;
    e.llevar("ana", ej, en_tierra(&m.0, pos, 30_000, 0));
    assert_eq!(e.no("ana", soltar(ana)), rechazos::CARAVANA_SOLTAR_SOLO_DENTRO, "en mundo abierto");
    // Entra de visita en C, otra plaza de su Facción (la caravana es de A): la caravana sigue enganchada y, al soltarla dentro, queda aparcada en C con lo que llevaba.
    let pc = e.n.estado().asentamientos[&c].posicion;
    e.llevar("ana", ej, pc);
    e.ok("ana", Comando::Guarnecer { asentamiento: c, heroe: ana });
    assert!(!e.n.en_el_mapa(ej) && e.n.ejercito(ej).unwrap().caravanas_adjuntas == vec![k], "dentro, con la caravana");
    e.ok("ana", soltar(ana));
    let kk = e.n.caravana(k).unwrap();
    assert_eq!((kk.estado, kk.anfitriona.map(u64::from), e.contenido(k, Piedra)), (EstadoCaravana::Aparcada, Some(c), 30_000));
    assert!(e.n.ejercito(ej).unwrap().caravanas_adjuntas.is_empty());
    assert_eq!(e.n.heroe(ana).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(c as u32), "de visita sigue dentro con su columna");
    let h = hechos(&e.n, "ejercito.caravana_soltada");
    assert_eq!((h.len(), dato(&h[0].0, "caravana") as u64, dato(&h[0].0, "plaza") as u64, dato(&h[0].0, "heroe") as u64), (1, k, c, ana));

    // Dentro de C engancha una caravana de C (la columna sigue a su puerta) y la suelta: en su origen vuelve a la flota, `disponible` (entrada 84, 2026-12-02).
    e.dar(c, Madera, 350_000);
    e.ok("admin", Comando::AnadirEdificio { asentamiento: c, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    e.dar(c, Cobre, 100_000);
    e.dar(c, Madera, 100_000);
    let k2 = e.ok("ana", Comando::CrearCaravana { asentamiento: c }).creadas[0];
    e.ok("ana", Comando::ReservarCaravana { caravana: k2, reservada: true });
    e.ok("ana", Comando::AnadirCarro { caravana: k2, tipo: TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: k2, carro: 0, animal: Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: k2 });
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k2, ejercito: ej });
    e.ok("ana", Comando::SoltarCaravana { ejercito: ej, caravana: k2, heroe: ana });
    assert_eq!((e.n.caravana(k2).unwrap().estado, e.n.caravana(k2).unwrap().anfitriona), (EstadoCaravana::Disponible, None));
    let h = hechos(&e.n, "ejercito.caravana_soltada");
    assert_eq!((h.len(), dato(&h[1].0, "enCasa")), (2, 1));
}

#[test]
fn al_entrar_en_su_plaza_la_caravana_vuelve_a_la_flota_y_su_carga_va_al_almacen_hasta_donde_quepa() {
    // El fallo que halló el autor el 2026-12-02 (cliente 0.235): salió con un ejército, enganchó y cargó una caravana de su plaza, volvió, entró y la caravana siguió
    // «Con un ejército». Entrada 84: al entrar en su origen se desengancha y queda `disponible`; lo que lleva va al almacén y lo que no cabe se queda dentro; lo que la columna
    // ya no puede llevar sin ella también va al almacén.
    let m = con_mundo!();
    let ConCaravana { mut e, a, ana, ej, k, .. } = con_caravana(m);
    let un_carro = militar::Reglas::cargar().logistica.capacidad_carro;
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    e.dar(a, Piedra, 30_000);
    e.ok("ana", Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento: a, recurso: Piedra, cantidad: 30_000 });
    e.ok("admin", Comando::DarSuministro { ejercito: ej, recurso: Madera, cantidad: un_carro + 7_000 });
    assert_eq!(e.carro(ej, Madera), un_carro + 7_000, "la columna lleva más de un carro gracias a la caravana");
    // El almacén de A, lleno de piedra: la de la caravana no cabe.
    e.dar(a, Piedra, 1_000_000_000_000);
    let (piedra, madera) = (e.almacen(a, Piedra), e.almacen(a, Madera));
    e.ok("ana", Comando::Guarnecer { asentamiento: a, heroe: ana });
    let kk = e.n.caravana(k).unwrap();
    let plaza = e.n.estado().asentamientos[&a].posicion;
    assert_eq!((kk.estado, kk.anfitriona, kk.posicion), (EstadoCaravana::Disponible, None, plaza), "vuelve a la flota de A");
    assert_eq!((e.contenido(k, Piedra), e.almacen(a, Piedra)), (30_000, piedra), "la piedra no cabe en el almacén: se queda en la caravana");
    assert_eq!(e.almacen(a, Madera), madera + 7_000, "lo que la columna ya no puede llevar sin ella, al almacén");
    let h = e.n.heroe(ana).unwrap();
    assert_eq!((h.columna, h.heroe.presencia.ubicacion, h.carro.get(&Madera).copied()), (None, Ubicacion::Asentamiento(a as u32), Some(un_carro)), "sin caravanas la columna se deshace; el carro, con el héroe");
    assert!(e.n.ejercito(ej).is_none());
    let h = hechos(&e.n, "ejercito.caravana_en_casa");
    assert_eq!((h.len(), dato(&h[0].0, "caravana") as u64, dato(&h[0].0, "plaza") as u64, dato(&h[0].0, "volcado"), dato(&h[0].0, "dejado"), dato(&h[0].0, "heroe") as u64), (1, k, a, 7_000, 0, ana));
}

#[test]
fn reclamar_solo_vale_para_la_caravana_de_fundacion_que_vuelve_sola() {
    let m = con_mundo!();
    let ConCaravana { mut e, ana, k, .. } = con_caravana(m);
    let reclamar = |heroe, caravana| Comando::ReclamarCaravana { heroe, caravana, politica: Politica::Aceptar };
    assert_eq!(e.no("ana", reclamar(ana, k)), rechazos::CARAVANA_NO_RECLAMABLE, "una caravana comercial no se reclama");
    assert_eq!(e.no("ana", reclamar(ana, 999)), rechazos::CARAVANA_DESCONOCIDA);
    assert_eq!(e.no("beto", reclamar(ana, k)), rechazos::NO_AUTORIZADO);
    let beto = e.heroe("beto", 0);
    assert_eq!(e.no("beto", reclamar(beto, k)), rechazos::HEROE_SIN_COLUMNA, "dentro de un campamento no se reclama nada");
}

#[test]
fn renombrar_una_caravana_recorta_el_nombre_lo_proyecta_y_viaja_en_la_foto() {
    // 2026-11-02 (pedido del autor): el nombre es presentación; como el de una plaza, pero sin mirar si otra se llama igual.
    let m = con_mundo!();
    let ConCaravana { mut e, a, k, .. } = con_caravana(m);
    let nombre = |e: &Esc| e.n.caravana(k).unwrap().nombre.clone();
    let proyectado = |e: &Esc| nucleo::proyeccion::propios::caravana(&e.n, e.n.caravana(k).unwrap()).nombre;
    assert_eq!((nombre(&e), proyectado(&e)), (String::new(), None), "sin nombre se muestra su id");
    // Lo da quien reside en el origen y está dentro o, desde el 2026-11-10, con su columna a la puerta: beto, residente pero en un campamento, no; dentro, sí; ana, que salió con su
    // columna y espera a la puerta, también.
    let beto = e.heroe("beto", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: beto, faccion: Some(1) });
    e.ok("admin", Comando::FijarResidencia { heroe: beto, residencia: Some(Residencia::Asentamiento(a as u32)) });
    assert_eq!(e.no("beto", Comando::RenombrarCaravana { caravana: k, nombre: "Fuera".into() }), rechazos::NO_AUTORIZADO);
    e.ok("admin", Comando::ColocarHeroe { heroe: beto, ubicacion: Ubicacion::Asentamiento(a as u32) });
    e.ok("beto", Comando::RenombrarCaravana { caravana: k, nombre: "  La de Tirinto  ".into() });
    assert_eq!((nombre(&e), proyectado(&e)), ("La de Tirinto".to_owned(), Some("La de Tirinto".to_owned())));
    let r = e.ord("ana", Comando::RenombrarCaravana { caravana: k, nombre: "La de Tirinto".into() });
    assert_eq!(r.resultado, Resultado::SinCambios, "ana, a la puerta, la manda: el mismo nombre no cambia nada");
    let renombrada: Vec<_> = e.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|x| x.codigo == "comercio.caravana_renombrada").cloned().collect();
    assert_eq!(renombrada.len(), 1);
    assert_eq!((dato(&renombrada[0].datos, "caravana") as u64, renombrada[0].valores.clone()), (k, vec![("nombre", Dato::Texto("La de Tirinto".into()))]));
    // Como mucho 32 caracteres (no bytes).
    assert_eq!(e.no("beto", Comando::RenombrarCaravana { caravana: k, nombre: "x".repeat(33) }), rechazos::CARAVANA_NOMBRE_LARGO);
    e.ok("beto", Comando::RenombrarCaravana { caravana: k, nombre: "á".repeat(32) });
    // Viaja en la foto (BAN55).
    let (reglas, hash) = (Reglas::default(), m.0.hash().to_string());
    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], b"BAN91");
    let s = Estado::deserializar(&bytes, &reglas, &hash).unwrap();
    assert_eq!(s.comercio.flota.iter().find(|c| c.id == k).unwrap().nombre, "á".repeat(32));
    // Vacío: se queda sin nombre.
    e.ok("beto", Comando::RenombrarCaravana { caravana: k, nombre: "   ".into() });
    assert_eq!((nombre(&e), proyectado(&e)), (String::new(), None));
    assert_eq!(e.no("beto", Comando::RenombrarCaravana { caravana: 9_999, nombre: "Otra".into() }), rechazos::CARAVANA_DESCONOCIDA);
}

// ───────────────────────────── 3. Por el WebSocket real ─────────────────────────────

// ───────────────────────────── El carro frente al almacén de una plaza (2026-10-29) ─────────────────────────────

#[test]
fn dentro_de_una_plaza_o_a_su_puerta_el_ciudadano_carga_su_carro_del_almacen_y_su_faccion_y_las_aliadas_dejan_en_el() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, ana, ej, .. } = con_caravana(m);
    let cargar = |heroe, plaza, recurso, cantidad| Comando::CargarDePlaza { heroe, asentamiento: plaza, recurso, cantidad };
    let dejar = |heroe, plaza, recurso, cantidad| Comando::DejarEnPlaza { heroe, asentamiento: plaza, recurso, cantidad };
    // A la puerta (2026-11-19): su Líder saca al carro de la columna y deja en el almacén sin entrar.
    e.dar(a, Madera, 10_000);
    let (almacen, carro) = (e.almacen(a, Madera), e.carro(ej, Madera));
    e.ok("ana", cargar(ana, a, Madera, 10_000));
    assert_eq!((e.almacen(a, Madera), e.carro(ej, Madera)), (almacen - 10_000, carro + 10_000));
    e.ok("ana", dejar(ana, a, Madera, 4_000));
    assert_eq!((e.almacen(a, Madera), e.carro(ej, Madera)), (almacen - 6_000, carro + 6_000), "a la puerta también se deja");
    // Lejos de la puerta, ni saca ni deja.
    let lejos = en_tierra(&m.0, e.n.estado().asentamientos[&a].posicion, 20_000, 0);
    e.llevar("ana", ej, lejos);
    assert_eq!(e.no("ana", cargar(ana, a, Madera, 1_000)), rechazos::HEROE_NO_ESTA_EN_LA_PLAZA);
    assert_eq!(e.no("ana", dejar(ana, a, Madera, 1_000)), rechazos::HEROE_NO_ESTA_EN_LA_PLAZA);

    // De visita en C (de su Facción, no reside): carga en el carro de la columna con la que entró, en unidades enteras, y lo deja de vuelta.
    let pc = e.n.estado().asentamientos[&c].posicion;
    e.llevar("ana", ej, pc);
    e.ok("ana", Comando::Guarnecer { asentamiento: c, heroe: ana });
    e.dar(c, Madera, 40_000);
    let (almacen, carro) = (e.almacen(c, Madera), e.carro(ej, Madera));
    e.ok("ana", cargar(ana, c, Madera, 25_500));
    assert_eq!((e.almacen(c, Madera), e.carro(ej, Madera)), (almacen - 25_000, carro + 25_000), "unidades enteras: nada se crea ni se pierde");
    // El último: el primero es el de la puerta de A.
    let h = hechos(&e.n, "almacen.cargado_en_carro");
    let h = h.last().unwrap();
    assert_eq!((dato(&h.0, "plaza") as u64, dato(&h.0, "heroe") as u64, dato(&h.0, "cantidad")), (c, ana, 25_000));
    e.ok("ana", dejar(ana, c, Madera, 5_000));
    assert_eq!((e.almacen(c, Madera), e.carro(ej, Madera)), (almacen - 20_000, carro + 20_000));
    assert_eq!(e.no("ana", dejar(ana, c, Oro, 1_000)), rechazos::CARRO_NO_LLEVA);
    assert_eq!(e.no("ana", cargar(ana, c, Cobre, 1_000)), rechazos::ALMACEN_SIN_EXISTENCIAS);
    assert_eq!(e.no("ana", cargar(ana, c, Madera, 0)), rechazos::CANTIDAD_NO_POSITIVA);

    // Cerrado por el Gobernador (aquí, la administración): la ciudadana ya no saca; dejar sigue valiendo.
    e.ok("admin", Comando::CerrarAlmacenACiudadanos { asentamiento: c, cerrado: true });
    assert!(e.n.estado().asentamientos[&c].almacen_cerrado_a_ciudadanos);
    assert_eq!(e.no("ana", cargar(ana, c, Madera, 1_000)), rechazos::ALMACEN_CERRADO);
    e.ok("ana", dejar(ana, c, Madera, 1_000));
    let r = e.ord("admin", Comando::CerrarAlmacenACiudadanos { asentamiento: c, cerrado: true });
    assert_eq!(r.resultado, Resultado::SinCambios);

    // Gus, de F2, dentro de C: no saca; deja solo si F2 es aliada (estaño, no oro: el almacén de oro de C ya se llena solo con la recaudación).
    let t = e.n.ahora();
    let gus_col = e.n.crear_ejercito(t, "gus", 2, en_tierra(&m.0, pc, 1_000, 0), 500, 100_000).unwrap();
    let gus = e.n.ejercito(gus_col).unwrap().columna.lider;
    e.ok("admin", Comando::DarSuministro { ejercito: gus_col, recurso: Estano, cantidad: 8_000 });
    e.ok("admin", comun::acceso(c, true, true, false));
    e.llevar("gus", gus_col, pc);
    e.ok("gus", Comando::Guarnecer { asentamiento: c, heroe: gus });
    assert_eq!(e.no("gus", cargar(gus, c, Madera, 1_000)), rechazos::ALMACEN_SOLO_CIUDADANOS);
    assert_eq!(e.no("gus", dejar(gus, c, Estano, 3_000)), rechazos::ALMACEN_NI_FACCION_NI_ALIADA);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Alianza) });
    let estano = e.almacen(c, Estano);
    e.ok("gus", dejar(gus, c, Estano, 3_000));
    assert_eq!((e.almacen(c, Estano), e.carro(gus_col, Estano)), (estano + 3_000, 5_000));

}

#[test]
fn en_su_residencia_el_carro_que_trajo_carga_del_almacen_sin_bajar_el_trigo_de_su_reserva_y_su_tesorero_y_su_gobernador_sacan_aunque_este_cerrado() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, ana, ej, .. } = con_caravana(m);
    e.ok("ana", Comando::Guarnecer { asentamiento: a, heroe: ana });
    assert!(e.n.ejercito(ej).is_none(), "sin caravanas, la columna se deshace y el carro va con ella");
    e.dar(a, Madera, 20_000);
    let madera = e.almacen(a, Madera);
    e.ok("ana", Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 15_000 });
    assert_eq!((e.almacen(a, Madera), e.n.heroe(ana).unwrap().carro.get(&Madera).copied()), (madera - 15_000, Some(15_000)));
    // Con el almacén cerrado a los ciudadanos, la residente sin cargo no saca; su Tesorero (2026-11-19) y su Gobernador, sí.
    e.ok("admin", Comando::CerrarAlmacenACiudadanos { asentamiento: a, cerrado: true });
    assert_eq!(e.no("ana", Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 1_000 }), rechazos::ALMACEN_CERRADO);
    e.ok("admin", Comando::AsignarCargoLocal { heroe: ana, asentamiento: a, cargo: asentamiento::Cargo::Tesorero, designado: ana });
    e.ok("ana", Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 1_000 });
    e.ok("ana", Comando::DejarEnPlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 1_000 });
    comun::gobierna(&mut e.n, a, ana);
    e.ok("ana", Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 1_000 });
    e.ok("ana", Comando::DejarEnPlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 1_000 });
    // Vuelve a dejarlo.
    e.ok("ana", Comando::DejarEnPlaza { heroe: ana, asentamiento: a, recurso: Madera, cantidad: 15_000 });
    assert_eq!(e.almacen(a, Madera), madera);
    assert!(e.n.heroe(ana).unwrap().carro.get(&Madera).is_none());
    // El trigo: como mucho lo que sobra de su reserva.
    let trigo = e.almacen(a, Trigo);
    let r = e.ord("ana", Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Trigo, cantidad: trigo + 1_000_000 });
    let quedan = e.almacen(a, Trigo);
    assert!(quedan > 0 || !r.aceptada(), "nunca se lleva todo el trigo: quedan {quedan} de {trigo} ({r:?})");
}

fn heroes(entidades: impl IntoIterator<Item = Option<pb::Entidad>>) -> Vec<pb::Heroe> {
    entidades.into_iter().flatten().filter_map(|e| if let Some(pb::entidad::Cuerpo::Heroe(h)) = e.cuerpo { Some(h) } else { None }).collect()
}

fn madera_de(h: &pb::Heroe) -> i64 {
    h.almacen_personal.as_ref().and_then(|c| c.por_id.get("madera")).copied().unwrap_or(0)
}

#[tokio::test]
async fn por_la_sesion_el_almacen_personal_se_guarda_y_se_saca_y_el_heroe_lo_ve_con_su_capacidad() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let mut e = Esc::nuevo(m);
    let ana = e.heroe("ana", 0);
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 100_000 });
    e.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: ana, escuadras: vec![], carga: vec![(Madera, 80_000)], politica: Politica::Rechazar, caravana_fundacion: None });
    let w = arrancar_con(e.n).await;
    let (mut c, f) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    let h = heroes(f.entidades.into_iter().map(Some));
    assert_eq!((h.len(), madera_de(&h[0]), h[0].capacidad_almacen_personal), (1, 20_000, 2_000_000), "el héroe propio con su almacén y su capacidad");

    let guardar = orden::Cuerpo::GuardarEnAlmacenPersonal(pb::OrdenGuardarEnAlmacenPersonal { recurso: "madera".into(), cantidad: 50_000 });
    let (deltas, r) = dar(&mut c, "g1", guardar).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let d = del_heroe(&deltas);
    assert_eq!(heroes(d.iter().flat_map(|d| d.cambios.iter().map(|x| x.datos.clone()))).iter().map(madera_de).collect::<Vec<_>>(), vec![70_000]);
    assert!(d.iter().flat_map(|d| &d.eventos).any(|x| x.codigo == "heroe.almacen_personal"), "el hecho llega al héroe");

    let sacar = orden::Cuerpo::SacarDelAlmacenPersonal(pb::OrdenSacarDelAlmacenPersonal { recurso: "madera".into(), cantidad: 30_000 });
    let (deltas, r) = dar(&mut c, "s1", sacar).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    assert_eq!(heroes(del_heroe(&deltas).iter().flat_map(|d| d.cambios.iter().map(|x| x.datos.clone()))).iter().map(madera_de).collect::<Vec<_>>(), vec![40_000]);

    let piedra = orden::Cuerpo::GuardarEnAlmacenPersonal(pb::OrdenGuardarEnAlmacenPersonal { recurso: "piedra".into(), cantidad: 1_000 });
    let (_, r) = dar(&mut c, "g2", piedra).await;
    assert_eq!(rechazo(&r), "carro.no_lleva");
    let descarte = orden::Cuerpo::Desechar(pb::OrdenDesechar {
        heroe_id: format!("heroe-{ana}"), vehiculo: Some(pb::orden_desechar::Vehiculo::CarroHeroe(true)),
        recurso: "madera".into(), cantidad: 5_000, todo: false, confirmar: true,
    });
    let (_, r) = dar(&mut c, "d1", descarte).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let reclamar = orden::Cuerpo::ReclamarCaravana(pb::OrdenReclamarCaravana { heroe_id: format!("heroe-{ana}"), caravana_id: "car-9".into(), politica_de_union: None });
    let (_, r) = dar(&mut c, "r1", reclamar).await;
    assert_eq!(rechazo(&r), "caravana.desconocida", "ya no es `orden.no_disponible`");
    let n = w.parar().await;
    assert_eq!(n.heroe(ana).unwrap().almacen_personal.get(&Madera), Some(&40_000));
    assert_eq!(n.columna_del_heroe(ana).unwrap().columna.carga[&Madera], 55_000);
}

#[tokio::test]
async fn por_la_sesion_se_carga_una_caravana_adjunta_y_al_entrar_en_su_plaza_vuelve_a_la_flota() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let ConCaravana { mut e, a, ana, ej, k, .. } = con_caravana(m);
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    e.dar(a, Piedra, 40_000);
    let w = arrancar_con(e.n).await;
    let (mut c, _) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    let (ejs, ks, as_) = (format!("ej-{ej}"), format!("car-{k}"), format!("as-{a}"));
    let cargar = orden::Cuerpo::CargarCaravana(pb::OrdenCargarCaravana { ejercito_id: ejs.clone(), caravana_id: ks.clone(), asentamiento_id: as_, recurso: "piedra".into(), cantidad: 25_000 });
    let (deltas, r) = dar(&mut c, "c1", cargar).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let caravanas: Vec<pb::Caravana> = deltas.iter().flat_map(|d| &d.cambios).filter_map(|x| x.datos.as_ref()).filter_map(|e| if let Some(pb::entidad::Cuerpo::Caravana(k)) = &e.cuerpo { Some(k.clone()) } else { None }).collect();
    assert!(!caravanas.is_empty(), "la caravana cargada llega a quien la lleva");
    assert!(deltas.iter().flat_map(|d| &d.eventos).any(|x| x.codigo == "ejercito.caravana_cargada"));
    let soltar = orden::Cuerpo::SoltarCaravana(pb::OrdenSoltarCaravana { ejercito_id: ejs, caravana_id: ks, heroe_id: format!("heroe-{ana}") });
    let (_, r) = dar(&mut c, "c2", soltar.clone()).await;
    assert_eq!(rechazo(&r), "caravana.soltar_solo_dentro", "a la puerta se está fuera");
    let guarnecer = orden::Cuerpo::Guarnecer(pb::OrdenGuarnecer { asentamiento_id: format!("as-{a}"), heroe_id: format!("heroe-{ana}") });
    // Dentro de su origen ya no hace falta soltarla: al entrar vuelve a la flota con su carga en el almacén (entrada 84, 2026-12-02).
    let (deltas, r) = dar(&mut c, "c3", guarnecer).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    assert!(deltas.iter().flat_map(|d| &d.eventos).any(|x| x.codigo == "ejercito.caravana_en_casa"));
    let n = w.parar().await;
    let kk = n.caravana(k).unwrap();
    assert_eq!((kk.estado, kk.contenido.is_empty()), (EstadoCaravana::Disponible, true));
}

fn caravana_con_resto(m: &M) -> ConCaravana {
    let mut caso = con_caravana(m);
    let ConCaravana { ref mut e, a, ana, ej, k, .. } = caso;
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    e.dar(a, Cobre, 30_000);
    e.ok("ana", Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento: a, recurso: Cobre, cantidad: 30_000 });
    e.dar(a, Cobre, 1_000_000_000);
    e.ok("ana", Comando::Guarnecer { asentamiento: a, heroe: ana });
    assert_eq!(e.n.caravana(k).unwrap().estado, EstadoCaravana::Disponible);
    assert_eq!(e.contenido(k, Cobre), 30_000);
    caso
}

fn balance_de_caravanas(e: &Esc, r: Recurso) -> i64 {
    let s = e.n.estado();
    s.asentamientos.values().map(|a| a.economia.almacen.cantidad(r)).sum::<i64>()
        + s.comercio.flota.iter().map(|k| k.contenido.get(&r).copied().unwrap_or(0)).sum::<i64>()
}

#[test]
fn com_02_preparar_mas_cobre_no_borra_el_que_volvio_del_ejercito() {
    let m = con_mundo!();
    let ConCaravana { mut e, c, k, .. } = caravana_con_resto(m);
    let antes = balance_de_caravanas(&e, Cobre);
    let respuesta = e.ord("ana", Comando::PrepararCaravana { caravana: k, destino: c, carga: vec![(Cobre, 10_000)], salir_en: None, escolta: None });
    assert!(!respuesta.aceptada());
    assert_eq!(balance_de_caravanas(&e, Cobre), antes, "{respuesta:?}, a bordo {}", e.contenido(k, Cobre));
}

#[test]
fn com_01_el_reparto_de_trigo_respeta_el_cobre_que_volvio_del_ejercito() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, k, ana, .. } = caravana_con_resto(m);
    e.dar(a, Trigo, 50_000);
    e.ok("ana", Comando::ReservarCaravana { caravana: k, reservada: false });
    let tr = e.ok("ana", Comando::ProponerTrueque { a, b: c, lineas_a: vec![(Trigo, 10_000)], lineas_b: vec![(Piedra, 10_000)] }).creadas[0];
    let antes = [Cobre, Trigo].map(|r| balance_de_caravanas(&e, r));
    e.ok("ana", Comando::AceptarTrueque { acuerdo: tr });
    assert_eq!([Cobre, Trigo].map(|r| balance_de_caravanas(&e, r)), antes, "a bordo {:?}", e.n.caravana(k).unwrap().contenido);
    assert_eq!(e.contenido(k, Cobre), 30_000);
    e.ok("admin", Comando::AsignarCargoLocal { heroe: ana, asentamiento: a, cargo: asentamiento::Cargo::Tesorero, designado: ana });
    let desechar = |cantidad| Comando::Desechar { heroe: ana, caravana: Some(k), recurso: Cobre, cantidad };
    e.ok("ana", desechar(Some(10_000)));
    assert_eq!(e.n.caravana(k).unwrap().estado, EstadoCaravana::Disponible);
    e.ok("ana", desechar(None));
    assert_eq!(e.n.caravana(k).unwrap().estado, EstadoCaravana::EnTransito);
    assert_eq!((e.contenido(k, Cobre), e.contenido(k, Trigo)), (0, 10_000));
}

#[test]
fn com_02_el_cobre_ocupa_sitio_al_preparar_trigo() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, k, .. } = caravana_con_resto(m);
    let capacidad = e.n.capacidad_de_caravana(e.n.caravana(k).unwrap());
    e.dar(a, Trigo, capacidad);
    assert!(e.almacen(a, Trigo) >= capacidad);
    let antes = [Cobre, Trigo].map(|r| balance_de_caravanas(&e, r));
    let respuesta = e.ord("ana", Comando::PrepararCaravana { caravana: k, destino: c, carga: vec![(Trigo, capacidad)], salir_en: None, escolta: None });
    let carga = e.n.caravana(k).unwrap().carga_total();
    assert_eq!([Cobre, Trigo].map(|r| balance_de_caravanas(&e, r)), antes);
    assert!(!respuesta.aceptada());
    assert!(carga <= capacidad, "{respuesta:?}: {carga} de {capacidad}");
}

#[test]
fn desechar_carro_personal_solo_lo_elegido_y_sin_abonar_al_almacen() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let ana = e.heroe("ana", 0);
    for recurso in [Madera, Piedra] {
        e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso, cantidad: 20_000 });
        e.ok("ana", Comando::SacarDelAlmacenPersonal { heroe: ana, recurso, cantidad: 10_000 });
    }
    let orden = |cantidad| Comando::Desechar { heroe: ana, caravana: None, recurso: Madera, cantidad };
    assert_eq!(e.no("beto", orden(None)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("ana", orden(Some(0))), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!(e.no("ana", orden(Some(10_001))), rechazos::CARRO_NO_LLEVA);
    assert!(!e.n.aplicar_en(e.n.ahora(), Peticion::nueva("ana", "", orden(None))).aceptada());
    e.ok("ana", orden(Some(125)));
    assert_eq!(e.n.heroe(ana).unwrap().carro[&Madera], 9_875);
    e.ok("ana", orden(None));
    let carro = &e.n.heroe(ana).unwrap().carro;
    assert!(!carro.contains_key(&Madera));
    assert_eq!(carro[&Piedra], 10_000);
    assert_eq!(e.personal(ana, Madera), 10_000);
}

#[test]
fn desechar_en_marcha_exige_cargo_y_respeta_la_batalla_y_el_plan() {
    let m = con_mundo!();
    let ConCaravana { mut e, a, c, ana, ej, k } = con_caravana(m);
    e.ok("ana", Comando::AdjuntarCaravana { caravana: k, ejercito: ej });
    e.dar(a, Piedra, 50_000);
    e.ok("ana", Comando::CargarCaravana { ejercito: ej, caravana: k, asentamiento: a, recurso: Piedra, cantidad: 20_000 });
    let orden = || Comando::Desechar { heroe: ana, caravana: Some(k), recurso: Piedra, cantidad: None };
    let aplicar = |e: &mut Esc, id| e.n.aplicar_en(e.n.ahora(), Peticion::nueva("ana", id, orden()));
    assert!(!aplicar(&mut e, "sin-cargo").aceptada());
    e.ok("admin", Comando::AsignarCargoLocal { heroe: ana, asentamiento: a, cargo: asentamiento::Cargo::Tesorero, designado: ana });
    let destino = e.n.estado().asentamientos[&c].posicion;
    e.ok("ana", Comando::MarcharA { ejercito: ej, destino });
    assert!(e.n.columna_entra_en_batalla(e.n.ahora(), ej));
    assert!(!aplicar(&mut e, "batalla").aceptada());
    assert_eq!(e.contenido(k, Piedra), 20_000);
    assert!(e.n.columna_sale_de_batalla(e.n.ahora(), ej));
    let plan = e.n.ejercito(ej).unwrap().plan.clone();
    let antes = e.n.capacidad_de_carga(ej).unwrap();
    let r = aplicar(&mut e, "en-marcha");
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.capacidad_de_carga(ej), Some(antes + 20_000));
    assert_eq!(e.n.ejercito(ej).unwrap().plan, plan);
    assert_eq!(e.n.caravana(k).unwrap().estado, EstadoCaravana::Adjunta);
}

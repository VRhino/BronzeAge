//! Los encargos de caravana: rutas y envíos automáticos entre plazas (Comercio_Caravanas §5.8). Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está. Cada prueba mide una regla: el ciclo (llega, deja, recoge y sale), los tiempos por carro, la espera de
//! existencias, el sobrante, los peajes, cancelar y cambiar, el envío a una plaza ajena (sin Mercado, y comerciando con sus órdenes), los rechazos, quién da el encargo, la rejilla y la foto.

mod comun;

use asentamiento::{Cargo, Recurso::{self, *}};
use asentamiento::datos::UNO;
use asentamiento::catalogo::Tipo;
use base::{Instante, Punto, MS_POR_MINUTO};
use comercio::caravana::{Animal, Caravana, EstadoCaravana, TipoCarro};
use comercio::encargo::{Encargo, Fase, LineaDejar, LineaRecoger, Modo, Parada, Punta};
use comercio::orden_mercado::EstadoOrden;
use comercio::precio::acunado_externo;
use comun::real::{fundar, sitio_rico, M};

/// La parada mínima de un encargo (`ENCARGO.paradaMinimaMinutos`, 2 min; bloque E, 2026-11-23).
const PARADA_MINIMA: Instante = 2 * MS_POR_MINUTO;
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Resultado, Respuesta};
use rutas::Opciones;

const PUNTO: i64 = UNO;
const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;
const DIA: i64 = 24 * HORA;

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

/// Las reglas por defecto sin acoso ni anillo de bandidos: estas pruebas miden otra cosa.
fn arranque(m: &M, semilla: u64) -> Arranque {
    let mut reglas = Reglas::default();
    let b = &mut std::sync::Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    Arranque { reglas, ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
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
        + e.comercio.flota.iter().map(|c| c.contenido.get(&r).copied().unwrap_or(0)).sum::<i64>()
}

fn cantidad(n: &Nucleo, plaza: u64, r: Recurso) -> i64 {
    n.economia(plaza).unwrap().almacen.cantidad(r)
}

fn pos(n: &Nucleo, plaza: u64) -> Punto {
    n.estado().asentamientos[&plaza].posicion
}

/// Lo que recoge (`recurso`, `cantidad`) y los recursos que deja sin tope, en una parada de plaza propia.
fn parada(recoger: &[(Recurso, i64)], dejar: &[Recurso]) -> Parada {
    Parada {
        recoger: recoger.iter().map(|&(recurso, cantidad)| LineaRecoger { recurso, cantidad, precio_max: None }).collect(),
        dejar: dejar.iter().map(|&recurso| LineaDejar { recurso, tope: None, precio_min: None }).collect(),
        ..Parada::default()
    }
}

fn encargar(caravana: u64, destino: u64, modo: Modo, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada) -> Comando {
    Comando::EncargarCaravana { caravana, destino, modo, salir_en, en_origen, en_destino, mas: vec![] }
}

/// Una ruta compuesta (2026-11-23): el destino y las paradas de después, en orden.
fn circuito(caravana: u64, destino: u64, modo: Modo, en_origen: Parada, en_destino: Parada, mas: Vec<(u64, Parada)>) -> Comando {
    Comando::EncargarCaravana { caravana, destino, modo, salir_en: None, en_origen, en_destino, mas }
}

fn cambiar(caravana: u64, destino: u64, salir_en: Option<Instante>, en_origen: Parada, en_destino: Parada) -> Comando {
    Comando::CambiarEncargo { caravana, destino, salir_en, en_origen, en_destino, mas: vec![] }
}

/// Dos plazas de la Facción 1 con Mercado (`a` y `b`, de campamentos distintos), con el tiempo parado en el instante en que el Mercado de `a` ya está activo.
struct Escenario {
    n: Nucleo,
    a: u64,
    b: u64,
    cuenta: u64,
}

impl Escenario {
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let t = self.n.ahora();
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    /// Una orden que se rechaza, sin tocar el estado: ni su hash ni su versión cambian.
    fn rechazada(&mut self, actor: &str, c: Comando) -> &'static str {
        let (hash, version) = (self.n.hash_estado(), self.n.version());
        let r = self.ord(actor, c);
        let codigo = codigo(&r);
        assert_eq!((self.n.hash_estado(), self.n.version()), (hash, version), "un rechazo ({codigo}) no cambia el estado");
        codigo
    }
    fn admin(&mut self, c: Comando) -> Respuesta {
        self.ok("admin", c)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn avanzar_hasta(&mut self, t: Instante) {
        self.n.avanzar_hasta(t);
    }
    fn dar(&mut self, plaza: u64, recurso: Recurso, cantidad: i64) {
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
    /// Una caravana de `carros` carros con buey en la plaza.
    fn caravana(&mut self, plaza: u64, carros: u32) -> u64 {
        let id = self.admin(Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
        for k in 0..carros {
            self.admin(Comando::AnadirCarro { caravana: id, tipo: TipoCarro::Basico });
            self.admin(Comando::AnadirAnimal { caravana: id, carro: k, animal: Animal::Buey });
        }
        self.admin(Comando::TerminarCaravana { caravana: id });
        id
    }
    fn k(&self, id: u64) -> &Caravana {
        self.n.caravana(id).expect("existe la caravana")
    }
    fn encargo(&self, id: u64) -> &Encargo {
        self.k(id).encargo.as_ref().expect("tiene encargo")
    }
    fn a_bordo(&self, id: u64, r: Recurso) -> i64 {
        self.k(id).contenido.get(&r).copied().unwrap_or(0)
    }
    fn fin_del_plan(&self, id: u64) -> Instante {
        self.k(id).plan.as_ref().and_then(|p| p.fin()).expect("la caravana tiene plan")
    }
    fn tiempo_carga(&self) -> i64 {
        self.n.estado().reglas.economia.comercio.encargo.tiempo_carga
    }
    fn tiempo_descarga(&self) -> i64 {
        self.n.estado().reglas.economia.comercio.encargo.tiempo_descarga
    }
    /// (estado, punta, fase) de la caravana con encargo.
    fn situacion(&self, id: u64) -> (EstadoCaravana, Punta, Fase) {
        let e = self.encargo(id);
        (self.k(id).estado, e.punta, e.fase)
    }
    /// Avanza hasta justo antes del fin del plan (sigue en camino) y hasta el fin (llegó). Devuelve el instante de llegada.
    fn viajar(&mut self, id: u64) -> Instante {
        assert!(matches!(self.k(id).estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando), "no va de camino: {:?}", self.k(id).estado);
        let fin = self.fin_del_plan(id);
        self.avanzar_hasta(fin - 1);
        assert!(matches!(self.k(id).estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando), "aún no ha llegado");
        self.avanzar_hasta(fin);
        assert_eq!(self.k(id).estado, EstadoCaravana::Esperando, "llegó a su parada");
        fin
    }
    /// La caravana vuelve a su origen, descarga y el envío termina. Devuelve el instante en que termina.
    fn viajar_y_terminar(&mut self, id: u64) -> Instante {
        let llegada = self.viajar(id);
        let fin = llegada + self.tiempo_descarga();
        self.avanzar_hasta(fin);
        fin
    }
    /// Un héroe de la Facción 1, residente en `plaza` y dentro de ella.
    fn heroe_residente(&mut self, cuenta: &str, plaza: u64) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.admin(Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        self.admin(Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        self.admin(Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }
}

/// Funda las dos plazas de la Facción 1 (`a` con el Rey de la Facción) y les construye el Mercado.
fn escenario_de(n: Nucleo, m: &M) -> Escenario {
    let mut n = n;
    let pa = sitio_rico(&n, &m.0, 0, 1);
    let a = fundar(&mut n, "rey", 1, pa);
    let mut e = Escenario { n, a, b: 0, cuenta: 0 };
    e.admin(Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let pb = sitio_rico(&e.n, &m.0, 3, 1);
    e.b = fundar(&mut e.n, "rey_b", 1, pb);
    for plaza in [e.a, e.b] {
        e.admin(Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        e.dar(plaza, Madera, 350_000);
        e.admin(Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
    }
    e.avanzar(9 * HORA);
    for plaza in [e.a, e.b] {
        assert!(e.n.economia(plaza).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Mercado && x.activo()), "el Mercado de as-{plaza} debería estar activo");
    }
    e
}

fn escenario(m: &M, semilla: u64) -> Escenario {
    escenario_de(Nucleo::nuevo(arranque(m, semilla)), m)
}

/// Funda una plaza de la Facción 2 junto al campamento 1: una plaza ajena a la que ir.
fn con_ajena(e: &mut Escenario, m: &M) -> u64 {
    let p = sitio_rico(&e.n, &m.0, 1, 2);
    fundar(&mut e.n, "beto", 2, p)
}

/// Funda en el trayecto de A a B una plaza de la Facción 3 y la deja en el camino.
fn plaza_en_el_camino(e: &mut Escenario, m: &M) -> u64 {
    let (pa, pb) = (pos(&e.n, e.a), pos(&e.n, e.b));
    let camino = m.1.ruta(pa, pb, &Opciones::default()).unwrap();
    let (desde, hasta) = (camino.puntos.len() * 35 / 100, camino.puntos.len() * 65 / 100);
    let p = camino.puntos[desde..hasta]
        .iter()
        .copied()
        .find(|&p| p.dist(pa) > 40_000 && p.dist(pb) > 40_000 && e.n.viabilidad(p, 3).is_some_and(|v| v.motivo.is_none()))
        .expect("un sitio fundable en el camino");
    fundar(&mut e.n, "carlos", 3, p)
}

/// Una plaza de la Facción 2 con su Mercado activo y su oro, para comerciar con sus órdenes (Comercio_Caravanas §5.8.8).
fn ajena_con_mercado(e: &mut Escenario, m: &M) -> u64 {
    let c = con_ajena(e, m);
    e.admin(Comando::FijarNivelFaccion { faccion: 2, nivel: 2 });
    e.admin(Comando::AlternarAutoConstruccion { asentamiento: c, pausada: true });
    e.dar(c, Madera, 350_000);
    e.admin(Comando::AnadirEdificio { asentamiento: c, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    assert!(e.n.economia(c).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Mercado && x.activo()), "el Mercado de as-{c} debería estar activo");
    e.dar(c, Oro, 400_000);
    c
}

/// Firma el acuerdo comercial de la Facción 1 con la 2: lo propone el Rey de la 1 y lo acepta el de la 2.
fn acuerdo(e: &mut Escenario) {
    let (rey_1, rey_2) = (e.n.faccion(1).unwrap().rey.unwrap(), e.n.faccion(2).unwrap().rey.unwrap());
    let propuesta = e.ok("rey", Comando::ProponerAcuerdoComercial { heroe: rey_1, a: 1, b: 2 }).creadas[0];
    e.ok("beto", Comando::ResponderRelacion { heroe: rey_2, propuesta, aceptar: true });
}

/// Coloca en la plaza `plaza` (de la Facción 2) una orden de venta o de compra de `cantidad` del recurso a `precio` por unidad.
fn orden(e: &mut Escenario, plaza: u64, venta: bool, recurso: Recurso, cantidad: i64, precio: i64) -> u64 {
    e.ok("admin", Comando::ColocarOrdenMercado { asentamiento: plaza, venta, recurso, cantidad, precio: Some(precio) }).creadas[0]
}

/// Una línea de la parada de una plaza ajena: deja `recurso` (hasta `tope`) a precio mínimo `precio_min`.
fn vende(recurso: Recurso, tope: Option<i64>, precio_min: i64) -> LineaDejar {
    LineaDejar { recurso, tope, precio_min: Some(precio_min) }
}

/// Una línea de la parada de una plaza ajena: recoge `cantidad` de `recurso` a precio máximo `precio_max`.
fn compra(recurso: Recurso, cantidad: i64, precio_max: i64) -> LineaRecoger {
    LineaRecoger { recurso, cantidad, precio_max: Some(precio_max) }
}

/// Lanza ya un envío de `car` a `destino`, espera a que cargue en el origen y llega: devuelve el instante de llegada, con el destino ya tratado hasta ese instante.
fn enviar_y_llegar(e: &mut Escenario, car: u64, destino: u64, en_origen: Parada, en_destino: Parada) -> Instante {
    e.admin(encargar(car, destino, Modo::Envio, None, en_origen, en_destino));
    e.avanzar_hasta(e.encargo(car).fin_paso.expect("carga en el origen"));
    e.viajar(car)
}

/// Los hechos `mercado.comercio_en_plaza` de la caravana, en orden: (orden, cantidad).
fn servidas(e: &Escenario, car: u64) -> Vec<(i64, i64)> {
    let todos = hechos(&e.n, "mercado.comercio_en_plaza");
    assert!(todos.iter().all(|h| dato(h, "entreFacciones") == 1 && dato(h, "caravana") == car as i64 && h.2.iter().all(|(k, _)| *k != "ejercito")), "{todos:?}");
    todos.iter().map(|h| (dato(h, "orden"), dato(h, "cantidad"))).collect()
}

/// Lo que se acuñó al servir órdenes (Equilibrio_Arranque_Progresion §8.2): la suma del `acunado` de los hechos `mercado.comercio_en_plaza`.
fn acunado(e: &Escenario) -> i64 {
    hechos(&e.n, "mercado.comercio_en_plaza").iter().map(|h| dato(h, "acunado")).sum()
}

// ───────────────────────────── 1. El ciclo ─────────────────────────────

#[test]
fn una_ruta_compuesta_recorre_el_circuito_dejando_y_recogiendo_en_cada_parada_y_cierra_el_circulo_en_el_origen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.admin(Comando::FijarNivelFaccion { faccion: 1, nivel: 3 });
    let pc = sitio_rico(&e.n, &m.0, 5, 1);
    let c = fundar(&mut e.n, "rey_c", 1, pc);
    e.dar(a, Cobre, 300_000);
    e.dar(b, Estano, 300_000);
    e.dar(c, Estano, 300_000);
    let car = e.caravana(a, 1);
    let (cobre_b, cobre_c, estano_a) = (cantidad(&e.n, b, Cobre), cantidad(&e.n, c, Cobre), cantidad(&e.n, a, Estano));
    // A recoge 100 de cobre y deja el estaño; B deja 50 de cobre y recoge 30 de estaño; C deja el resto del cobre y recoge 20 de estaño (Comercio_Caravanas §5.8.11).
    let en_b = Parada { dejar: vec![LineaDejar { recurso: Cobre, tope: Some(50_000), precio_min: None }], ..parada(&[(Estano, 30_000)], &[]) };
    e.admin(circuito(car, b, Modo::Ruta, parada(&[(Cobre, 100_000)], &[Estano]), en_b, vec![(c, parada(&[(Estano, 20_000)], &[Cobre]))]));
    assert_eq!(e.encargo(car).mas.len(), 1);
    let sale = |e: &mut Escenario| {
        let limite = e.n.ahora() + HORA;
        while e.k(car).estado == EstadoCaravana::Esperando {
            e.avanzar(MIN);
            assert!(e.n.ahora() < limite, "debería haber salido");
        }
    };
    sale(&mut e);
    assert_eq!((e.k(car).estado, e.encargo(car).punta, e.encargo(car).tramo, e.k(car).destino), (EstadoCaravana::EnTransito, Punta::Destino, 0, Some(b as u32)));
    // En B deja la mitad del cobre y recoge estaño; de ahí no vuelve: sigue a C.
    e.viajar(car);
    sale(&mut e);
    assert_eq!(cantidad(&e.n, b, Cobre) - cobre_b, 50_000);
    assert_eq!((e.k(car).estado, e.encargo(car).tramo, e.k(car).destino), (EstadoCaravana::EnTransito, 1, Some(c as u32)), "de B a C, todavía de ida");
    assert_eq!((e.a_bordo(car, Cobre), e.a_bordo(car, Estano)), (50_000, 30_000));
    // En C deja el resto del cobre, recoge estaño y cierra el círculo hacia A.
    e.viajar(car);
    assert_eq!((e.encargo(car).punta, e.encargo(car).tramo), (Punta::Destino, 1));
    sale(&mut e);
    assert_eq!(cantidad(&e.n, c, Cobre) - cobre_c, 50_000);
    assert_eq!((e.k(car).estado, e.encargo(car).punta, e.k(car).destino), (EstadoCaravana::Retornando, Punta::Origen, Some(c as u32)));
    assert_eq!(e.a_bordo(car, Estano), 50_000);
    // En A suma la vuelta, deja todo el estaño y vuelve a recoger cobre.
    e.viajar(car);
    assert_eq!(e.encargo(car).vueltas, 1);
    sale(&mut e);
    assert_eq!((cantidad(&e.n, a, Estano) - estano_a, e.a_bordo(car, Cobre), e.encargo(car).tramo), (50_000, 100_000, 0));
    assert!(hechos(&e.n, "comercio.caravana_descarga").iter().all(|h| dato(h, "comision") == 0), "una ruta no acuña");
    // El contrato lleva las paradas de después del destino y en qué tramo va.
    let vista = nucleo::proyeccion::propios::caravana(&e.n, e.k(car)).encargo.expect("con encargo");
    assert_eq!((vista.mas_paradas.len(), vista.mas_paradas[0].asentamiento_id.clone(), vista.tramo), (1, format!("as-{c}"), 0));
    // La red de caminos guarda cada tramo por su cuenta (revisión del 2026-11-29, hallazgo 93): antes, B → C y C → A se pisaban bajo (A, C).
    let tramos: Vec<(u64, u64)> = e.n.estado().comercio.red.rutas().map(|r| (u64::from(r.origen), u64::from(r.destino))).collect();
    for tramo in [(a, b), (b, c), (a, c)] {
        assert!(tramos.contains(&tramo), "{tramo:?} en {tramos:?}");
    }
}

#[test]
fn una_ruta_entre_dos_plazas_propias_da_varias_vueltas_sin_comision() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 300_000);
    e.dar(b, Estano, 300_000);
    let car = e.caravana(a, 1);
    let (cobre, estano) = (mundo_de(&e.n, Cobre), mundo_de(&e.n, Estano));
    let (cobre_a, cobre_b, estano_a, estano_b) = (cantidad(&e.n, a, Cobre), cantidad(&e.n, b, Cobre), cantidad(&e.n, a, Estano), cantidad(&e.n, b, Estano));
    let (carga, descarga, t0) = (e.tiempo_carga(), e.tiempo_descarga(), e.n.ahora());

    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[Estano]), parada(&[(Estano, 50_000)], &[Cobre])));
    // Sin hora de salida empieza ya a cargar en el origen: toma del almacén y sube a bordo; sale al acabar el tiempo de carga de su único carro.
    assert_eq!(e.situacion(car), (EstadoCaravana::Esperando, Punta::Origen, Fase::Carga));
    assert_eq!((e.encargo(car).fin_paso, e.a_bordo(car, Cobre), cantidad(&e.n, a, Cobre)), (Some(t0 + carga), 100_000, cobre_a - 100_000));
    let dado = hechos(&e.n, "comercio.encargo_dado");
    assert_eq!((dado.len(), dato(&dado[0], "caravana"), dato(&dado[0], "destino"), dato(&dado[0], "modo")), (1, car as i64, b as i64, 0));
    let h = &hechos(&e.n, "comercio.caravana_carga")[0];
    assert_eq!((h.0, h.1.clone(), dato(h, "cobre"), dato(h, "carros"), dato(h, "finPaso")), (t0, vec![a], 100_000, 1, t0 + carga));
    e.avanzar_hasta(t0 + carga - 1);
    assert_eq!(e.k(car).estado, EstadoCaravana::Esperando);
    e.avanzar_hasta(t0 + carga);
    assert_eq!((e.k(car).estado, e.encargo(car).punta, e.k(car).destino), (EstadoCaravana::EnTransito, Punta::Destino, Some(b as u32)));
    assert_eq!(hechos(&e.n, "comercio.caravana_sale").len(), 1);

    // Llega al destino: deja el cobre, recoge estaño y sale de vuelta cargada.
    let llegada = e.viajar(car);
    assert_eq!(e.situacion(car), (EstadoCaravana::Esperando, Punta::Destino, Fase::Descarga));
    assert_eq!((e.encargo(car).fin_paso, e.a_bordo(car, Cobre), cantidad(&e.n, b, Cobre) - cobre_b), (Some(llegada + descarga), 0, 100_000));
    let h = &hechos(&e.n, "comercio.caravana_descarga")[0];
    assert_eq!((h.0, h.1.clone(), dato(h, "cobre"), dato(h, "tirado"), dato(h, "aBordo"), dato(h, "carros"), dato(h, "finPaso"), dato(h, "comision")), (llegada, vec![b, a], 100_000, 0, 0, 1, llegada + descarga, 0));
    e.avanzar_hasta(llegada + descarga);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Estano), cantidad(&e.n, b, Estano)), (Fase::Carga, 50_000, estano_b - 50_000));
    e.avanzar_hasta(llegada + descarga + carga);
    assert_eq!((e.k(car).estado, e.encargo(car).punta, e.encargo(car).vueltas), (EstadoCaravana::Retornando, Punta::Origen, 0));

    // Vuelve al origen: suma una vuelta, deja el estaño y recoge cobre otra vez.
    let vuelta = e.viajar(car);
    assert_eq!((e.encargo(car).vueltas, e.situacion(car)), (1, (EstadoCaravana::Esperando, Punta::Origen, Fase::Descarga)));
    assert_eq!((e.a_bordo(car, Estano), cantidad(&e.n, a, Estano) - estano_a), (0, 50_000));
    e.avanzar_hasta(vuelta + descarga);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Cobre)), (Fase::Carga, 100_000));
    e.avanzar_hasta(vuelta + descarga + carga);
    assert_eq!((e.k(car).estado, e.encargo(car).vueltas), (EstadoCaravana::EnTransito, 1));

    // Una segunda vuelta entera, ya por el camino que abrió la primera.
    e.viajar(car);
    e.avanzar_hasta(e.n.ahora() + descarga + carga);
    e.viajar(car);
    assert_eq!(e.encargo(car).vueltas, 2);
    assert_eq!(cantidad(&e.n, b, Cobre) - cobre_b, 200_000, "en cada ida deja 100 de cobre");
    // Ni se acuña ni se pierde nada, y ninguna descarga cobró comisión.
    let carga_total = e.a_bordo(car, Cobre) + e.a_bordo(car, Estano);
    assert_eq!((mundo_de(&e.n, Cobre), mundo_de(&e.n, Estano)), (cobre, estano), "{carga_total} a bordo");
    assert!(hechos(&e.n, "comercio.caravana_descarga").iter().all(|h| dato(h, "comision") == 0));
    assert!(hechos(&e.n, "comercio.caravana_llega").is_empty());
    // La ida y la vuelta son una sola ruta de la red (revisión del 2026-11-29, hallazgo 93): el camino pesa uno, como el de una caravana lanzada a mano.
    let tramos: Vec<(u64, u64)> = e.n.estado().comercio.red.rutas().map(|r| (u64::from(r.origen), u64::from(r.destino))).collect();
    assert_eq!(tramos, vec![(a, b)]);
}

#[test]
fn descartar_una_caravana_del_taller_libera_su_escolta_y_su_cupo_y_un_encargo_no_la_usa_en_el_taller() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    let k = e.caravana(a, 1);
    e.admin(Comando::LlevarCaravanaAlTaller { caravana: k });
    assert_eq!(e.rechazada("admin", encargar(k, b, Modo::Envio, None, Parada::default(), Parada::default())), rechazos::CARAVANA_NO_DISPONIBLE, "en el taller nada la usa");
    let carla = e.heroe_residente("carla", a);
    let milicia = e.admin(Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("carla", Comando::AsignarEscolta { caravana: k, heroe: carla, escuadras: vec![milicia] });
    assert!(matches!(e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap().contenedor, Contenedor::Escolta(_)));
    // Descartarla la destruye con sus carros: la escolta vuelve al campamento y el cupo (2) queda libre.
    e.admin(Comando::DisolverCaravana { caravana: k });
    assert!(e.n.caravana(k).is_none());
    assert_eq!(e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap().contenedor, Contenedor::Campamento);
    for _ in 0..2 {
        e.avanzar(11 * MIN);
        e.admin(Comando::CrearCaravana { asentamiento: a });
    }
    e.avanzar(11 * MIN);
    assert_eq!(e.rechazada("admin", Comando::CrearCaravana { asentamiento: a }), rechazos::CARAVANA_CUPO_DE_CARAVANAS);
}

#[test]
fn un_envio_programado_a_otra_plaza_propia_espera_su_hora_deja_sin_acunar_vuelve_y_termina_cumplido() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    e.dar(b, Estano, 100_000);
    let car = e.caravana(a, 1);
    // Una escolta cedida antes del encargo viaja con ella.
    let carla = e.heroe_residente("carla", a);
    let milicia = e.admin(Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: car });
    e.ok("carla", Comando::AsignarEscolta { caravana: car, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: car });
    let contenedor = |e: &Escenario| e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap().contenedor;
    assert!(matches!(contenedor(&e), Contenedor::Escolta(_)));
    let (cobre_a, cobre_b, estano_a) = (cantidad(&e.n, a, Cobre), cantidad(&e.n, b, Cobre), cantidad(&e.n, a, Estano));
    let (carga, descarga, salir) = (e.tiempo_carga(), e.tiempo_descarga(), e.n.ahora() + 2 * HORA);

    e.admin(encargar(car, b, Modo::Envio, Some(salir), parada(&[(Cobre, 50_000)], &[Estano]), parada(&[(Estano, 20_000)], &[Cobre])));
    // Espera su hora: aún no ha tomado nada del almacén.
    assert_eq!((e.situacion(car), e.encargo(car).fin_paso, e.k(car).contenido.is_empty()), ((EstadoCaravana::Esperando, Punta::Origen, Fase::Espera), None, true));
    assert_eq!((cantidad(&e.n, a, Cobre), e.k(car).escolta.len()), (cobre_a, 1));
    assert_eq!(hechos(&e.n, "comercio.encargo_dado").iter().map(|h| dato(h, "modo")).collect::<Vec<_>>(), vec![1]);
    e.avanzar_hasta(salir - 1);
    assert_eq!((e.situacion(car).2, e.k(car).contenido.is_empty()), (Fase::Espera, true));
    e.avanzar_hasta(salir);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Cobre), e.encargo(car).fin_paso), (Fase::Carga, 50_000, Some(salir + carga)));
    e.avanzar_hasta(salir + carga);
    assert_eq!(e.k(car).estado, EstadoCaravana::EnTransito);

    // En el destino, de su misma Facción, deja sin acuñar nada (Equilibrio_Arranque_Progresion §8.2).
    let llegada = e.fin_del_plan(car);
    e.avanzar_hasta(llegada - 1);
    let (oro_b, oro_a) = (cantidad(&e.n, b, Oro), cantidad(&e.n, a, Oro));
    e.avanzar_hasta(llegada);
    let h = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![b, a]).expect("descarga en el destino");
    assert_eq!(dato(&h, "comision"), 0);
    assert_eq!(cantidad(&e.n, b, Cobre) - cobre_b, 50_000);
    assert_eq!(e.n.capital_de(1), Some(a), "A es la capital de la Facción de B");
    assert!((cantidad(&e.n, a, Oro) - oro_a).abs() <= 1_000, "no se acuña nada en la capital (solo, a lo sumo, una unidad de su recaudación)");
    assert!((cantidad(&e.n, b, Oro) - oro_b).abs() <= 1_000, "ni en el destino");
    e.avanzar_hasta(llegada + descarga + carga);
    assert_eq!((e.k(car).estado, e.a_bordo(car, Estano)), (EstadoCaravana::Retornando, 20_000));

    // Vuelve, deja y termina cumplido: queda disponible y la escolta vuelve al campamento.
    let vuelta = e.viajar(car);
    assert_eq!(e.situacion(car), (EstadoCaravana::Esperando, Punta::Origen, Fase::Descarga));
    assert_eq!(e.encargo(car).fin_paso, Some(vuelta + descarga));
    e.avanzar_hasta(vuelta + descarga - 1);
    assert_eq!(e.k(car).estado, EstadoCaravana::Esperando);
    e.avanzar_hasta(vuelta + descarga);
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), k.contenido.is_empty(), k.escolta.is_empty(), k.destino), (EstadoCaravana::Disponible, true, true, true, None));
    assert_eq!(contenedor(&e), Contenedor::Campamento);
    assert_eq!(cantidad(&e.n, a, Estano) - estano_a, 20_000);
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), fin[0].0, dato(&fin[0], "motivo"), dato(&fin[0], "volcado"), dato(&fin[0], "perdido")), (1, vuelta + descarga, 0, 0, 0));
    // Libre otra vez: no se mueve más.
    e.avanzar(HORA);
    assert_eq!((e.k(car).estado, hechos(&e.n, "comercio.caravana_sale").len()), (EstadoCaravana::Disponible, 2));
}

// ───────────────────────────── 2. Esperar existencias ─────────────────────────────

#[test]
fn esperar_existencias_espera_con_su_pulso_de_un_minuto_y_carga_en_cuanto_hay_todo() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Estano, 20_000);
    let car = e.caravana(a, 1);
    let hay = cantidad(&e.n, a, Estano);
    let t0 = e.n.ahora();
    let origen = Parada { esperar_existencias: true, ..parada(&[(Estano, hay + 30_000)], &[]) };
    e.admin(encargar(car, b, Modo::Ruta, None, origen, Parada::default()));
    // Espera sin tomar nada, y el hecho dice qué falta.
    assert_eq!((e.situacion(car), e.encargo(car).fin_paso, e.k(car).contenido.is_empty(), cantidad(&e.n, a, Estano)), ((EstadoCaravana::Esperando, Punta::Origen, Fase::Espera), None, true, hay));
    let espera = hechos(&e.n, "comercio.caravana_espera");
    assert_eq!((espera.len(), espera[0].0, espera[0].1.clone(), dato(&espera[0], "estano")), (1, t0, vec![a], 30_000));
    // Cada minuto repite la carga con el almacén de entonces, y el hecho no se repite.
    e.avanzar_hasta(t0 + 4 * MIN + MIN / 2);
    assert_eq!((e.situacion(car).2, hechos(&e.n, "comercio.caravana_espera").len()), (Fase::Espera, 1));
    e.dar(a, Estano, 30_000);
    e.avanzar_hasta(t0 + 5 * MIN - 1);
    assert_eq!((e.situacion(car).2, e.k(car).contenido.is_empty()), (Fase::Espera, true), "no carga hasta su pulso");
    e.avanzar_hasta(t0 + 5 * MIN);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Estano), cantidad(&e.n, a, Estano)), (Fase::Carga, hay + 30_000, 0));
    let carga = hechos(&e.n, "comercio.caravana_carga");
    assert_eq!((carga.len(), carga[0].0, dato(&carga[0], "estano")), (1, t0 + 5 * MIN, hay + 30_000));
    // Y ya no hay más pulsos: el siguiente tramo sale a su hora.
    e.avanzar_hasta(t0 + 5 * MIN + e.tiempo_carga());
    assert_eq!(e.k(car).estado, EstadoCaravana::EnTransito);
}

#[test]
fn sin_esperar_existencias_sale_con_lo_que_haya() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Estano, 20_000);
    let car = e.caravana(a, 1);
    let hay = cantidad(&e.n, a, Estano);
    let t0 = e.n.ahora();
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Estano, hay + 30_000)], &[]), Parada::default()));
    assert_eq!((e.situacion(car), e.a_bordo(car, Estano), cantidad(&e.n, a, Estano)), ((EstadoCaravana::Esperando, Punta::Origen, Fase::Carga), hay, 0));
    assert!(hechos(&e.n, "comercio.caravana_espera").is_empty());
    e.avanzar_hasta(t0 + e.tiempo_carga());
    assert_eq!((e.k(car).estado, e.a_bordo(car, Estano)), (EstadoCaravana::EnTransito, hay));
}

// ───────────────────────────── 3. Tiempos por carro ─────────────────────────────

#[test]
fn dos_carros_que_mueven_algo_tardan_el_doble_que_uno_y_una_parada_sin_nada_que_mover_no_tarda() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 350_000);
    e.dar(a, Estano, 350_000);
    let car = e.caravana(a, 2);
    let (carga, descarga, t0) = (e.tiempo_carga(), e.tiempo_descarga(), e.n.ahora());
    // Cada carro con buey carga 500: 100 de cobre ocupan un carro y 600 (de dos recursos: un almacén no cabe tanto de uno) los dos.
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    let h = &hechos(&e.n, "comercio.caravana_carga")[0];
    assert_eq!((dato(h, "carros"), e.encargo(car).fin_paso), (1, Some(t0 + carga)));
    e.admin(Comando::CancelarEncargo { caravana: car });
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 300_000), (Estano, 300_000)], &[]), parada(&[], &[Cobre, Estano])));
    let h = &hechos(&e.n, "comercio.caravana_carga")[1];
    assert_eq!((dato(h, "carros"), e.encargo(car).fin_paso), (2, Some(t0 + 2 * carga)), "dos carros: el doble de tiempo");
    e.avanzar_hasta(t0 + 2 * carga);
    // La descarga de los 600 también ocupa los dos carros; luego no recoge nada y sale en el mismo instante en que acaba.
    let llegada = e.viajar(car);
    let h = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![b, a]).unwrap();
    assert_eq!((dato(&h, "carros"), dato(&h, "finPaso"), e.encargo(car).fin_paso), (2, llegada + 2 * descarga, Some(llegada + 2 * descarga)));
    e.avanzar_hasta(llegada + 2 * descarga);
    assert_eq!((e.k(car).estado, e.k(car).contenido.is_empty()), (EstadoCaravana::Retornando, true), "recoger nada no tarda");
    assert!(hechos(&e.n, "comercio.caravana_carga").iter().all(|h| h.1 != vec![b, a]));
    // En el origen no deja nada: ni espera ni descarga; pasa derecho a cargar lo que quedaba (50 de cada recurso, un carro).
    let vuelta = e.viajar(car);
    let h = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![a]).unwrap();
    assert_eq!((h.0, dato(&h, "carros"), dato(&h, "finPaso")), (vuelta, 0, 0));
    assert_eq!((e.situacion(car).2, e.encargo(car).fin_paso, e.a_bordo(car, Cobre)), (Fase::Carga, Some(vuelta + carga), 50_000));
    assert_eq!(e.a_bordo(car, Estano), 50_000);
}

// ───────────────────────────── 4. El sobrante ─────────────────────────────

#[test]
fn desechar_sobrante_con_el_almacen_lleno_tira_y_sin_desechar_se_queda_a_bordo() {
    let m = con_mundo!();
    for desechar in [true, false] {
        let mut e = escenario(m, 7);
        let (a, b) = (e.a, e.b);
        e.dar(a, Cobre, 100_000);
        let hueco = e.n.economia(b).unwrap().almacen.espacio(Cobre);
        e.dar(b, Cobre, hueco - 30_000);
        let cobre = mundo_de(&e.n, Cobre);
        let car = e.caravana(a, 1);
        let destino = Parada { desechar_sobrante: desechar, ..parada(&[], &[Cobre]) };
        e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), destino));
        let (cobre_b, cobre_mundo) = (cantidad(&e.n, b, Cobre), mundo_de(&e.n, Cobre));
        assert_eq!(cobre_mundo, cobre);
        e.avanzar(e.tiempo_carga());
        e.viajar(car);
        // Entran 30 (lo que cabe); el resto de 70 se tira o sigue a bordo.
        let h = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![b, a]).unwrap();
        assert_eq!((dato(&h, "cobre"), cantidad(&e.n, b, Cobre) - cobre_b), (30_000, 30_000));
        if desechar {
            assert_eq!((dato(&h, "tirado"), dato(&h, "aBordo"), e.a_bordo(car, Cobre)), (70_000, 0, 0));
            assert_eq!(mundo_de(&e.n, Cobre), cobre - 70_000, "lo tirado desaparece");
        } else {
            assert_eq!((dato(&h, "tirado"), dato(&h, "aBordo"), e.a_bordo(car, Cobre)), (0, 70_000, 70_000));
            assert_eq!(mundo_de(&e.n, Cobre), cobre, "lo que sigue a bordo no se pierde");
        }
        assert_eq!(dato(&h, "carros"), 1, "el sobrante también se mueve");
    }
}

// ───────────────────────────── 5. Peajes ─────────────────────────────

#[test]
fn una_plaza_ajena_en_el_camino_cobra_peaje_a_la_ida_y_a_la_vuelta_cargada() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    let c = plaza_en_el_camino(&mut e, m);
    e.dar(a, Cobre, 100_000);
    e.dar(b, Estano, 100_000);
    let car = e.caravana(a, 1);
    let (cobre_c, estano_c) = (cantidad(&e.n, c, Cobre), cantidad(&e.n, c, Estano));
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[Estano]), parada(&[(Estano, 100_000)], &[Cobre])));
    e.avanzar(e.tiempo_carga());
    assert_eq!((e.k(car).estado, e.k(car).peajes.len(), e.k(car).peajes[0].ciudad), (EstadoCaravana::EnTransito, 1, c as u32), "la ruta pasa por la ciudad ajena");
    // A la ida cobra el 2 % del valor de lo que lleva, en oro de la capital: la carga no se toca.
    e.viajar(car);
    let peajes = hechos(&e.n, "comercio.peaje_paso");
    assert_eq!((peajes.len(), peajes[0].1.contains(&c), dato(&peajes[0], "oroPagado") > 0, peajes[0].2.iter().any(|(k, _)| *k == "cobre")), (1, true, true, false));
    assert_eq!(cantidad(&e.n, c, Cobre) - cobre_c, 0);
    // Descarga lo que queda, recoge estaño y a la vuelta, cargada, paga otra vez.
    e.avanzar(e.tiempo_descarga() + e.tiempo_carga());
    assert_eq!((e.k(car).estado, e.a_bordo(car, Estano), e.k(car).peajes.len()), (EstadoCaravana::Retornando, 100_000, 1));
    e.viajar(car);
    let peajes = hechos(&e.n, "comercio.peaje_paso");
    assert_eq!((peajes.len(), peajes[1].1.contains(&c), dato(&peajes[1], "oroPagado") > 0, peajes[1].2.iter().any(|(k, _)| *k == "estano")), (2, true, true, false), "la vuelta cargada paga en oro");
    assert_eq!(cantidad(&e.n, c, Estano) - estano_c, 0);
    let h = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![a]).unwrap();
    assert_eq!(dato(&h, "estano"), 100_000, "y deja en el origen toda la carga");
}

// ───────────────────────────── 6. Cancelar ─────────────────────────────

#[test]
fn cancelar_esperando_en_el_origen_termina_ya_y_la_carga_vuelve_al_almacen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let cobre = cantidad(&e.n, a, Cobre);
    let t0 = e.n.ahora();
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    assert_eq!((e.a_bordo(car, Cobre), cantidad(&e.n, a, Cobre)), (100_000, cobre - 100_000));
    e.avanzar(MIN);
    e.admin(Comando::CancelarEncargo { caravana: car });
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), k.contenido.is_empty(), cantidad(&e.n, a, Cobre)), (EstadoCaravana::Disponible, true, true, cobre));
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), fin[0].0, dato(&fin[0], "motivo"), dato(&fin[0], "volcado"), dato(&fin[0], "perdido")), (1, t0 + MIN, 1, 100_000, 0));
    // Sus eventos pendientes se descartaron: no sale al acabar la carga.
    e.avanzar(HORA);
    assert_eq!((e.k(car).estado, hechos(&e.n, "comercio.caravana_sale").len()), (EstadoCaravana::Disponible, 0));
    // Ya no tiene encargo que cancelar.
    assert_eq!(e.rechazada("admin", Comando::CancelarEncargo { caravana: car }), rechazos::ENCARGO_NO_TIENE);
}


#[test]
fn cancelar_en_ruta_llega_sin_dejar_ni_recoger_vuelve_y_termina_en_el_origen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    e.dar(b, Estano, 100_000);
    let car = e.caravana(a, 1);
    let (cobre_a, cobre_b, estano_b) = (cantidad(&e.n, a, Cobre), cantidad(&e.n, b, Cobre), cantidad(&e.n, b, Estano));
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), parada(&[(Estano, 50_000)], &[Cobre])));
    e.avanzar(e.tiempo_carga());
    let mitad = e.n.ahora() + (e.fin_del_plan(car) - e.n.ahora()) / 2;
    e.avanzar_hasta(mitad);
    e.admin(Comando::CancelarEncargo { caravana: car });
    assert_eq!((e.k(car).estado, e.encargo(car).cancelado), (EstadoCaravana::EnTransito, true), "acaba el tramo en curso");
    let (hash, r) = (e.n.hash_estado(), e.ord("admin", Comando::CancelarEncargo { caravana: car }));
    assert_eq!((r.resultado, e.n.hash_estado()), (Resultado::SinCambios, hash), "cancelar lo ya cancelado no cambia nada");

    // Al llegar al destino no deja ni recoge: da la vuelta con lo que lleva en cuanto pasa la parada mínima (2 min, bloque E, 2026-11-23).
    let llegada = e.fin_del_plan(car);
    e.avanzar_hasta(llegada);
    assert_eq!(e.k(car).estado, EstadoCaravana::Esperando, "dentro de la plaza los 2 min de parada");
    e.avanzar_hasta(llegada + PARADA_MINIMA);
    assert_eq!((e.k(car).estado, e.a_bordo(car, Cobre), cantidad(&e.n, b, Cobre), cantidad(&e.n, b, Estano)), (EstadoCaravana::Retornando, 100_000, cobre_b, estano_b));
    assert!(hechos(&e.n, "comercio.caravana_descarga").is_empty() && hechos(&e.n, "comercio.caravana_carga").iter().all(|h| h.1 != vec![b, a]));
    // Y al llegar al origen termina, y su carga vuelve al almacén.
    let vuelta = e.fin_del_plan(car);
    e.avanzar_hasta(vuelta);
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), k.contenido.is_empty(), cantidad(&e.n, a, Cobre)), (EstadoCaravana::Disponible, true, true, cobre_a));
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), fin[0].0, dato(&fin[0], "motivo"), dato(&fin[0], "volcado")), (1, vuelta, 1, 100_000));
}

#[test]
fn cancelar_esperando_en_el_destino_sale_ya_de_vuelta_sin_dejar_ni_recoger_mas() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let (cobre_a, cobre_b, hay) = (cantidad(&e.n, a, Cobre), cantidad(&e.n, b, Cobre), cantidad(&e.n, b, Estano));
    // En el destino no deja nada y espera un estaño que no hay.
    let destino = Parada { esperar_existencias: true, ..parada(&[(Estano, hay + 50_000)], &[]) };
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), destino));
    e.avanzar(e.tiempo_carga());
    let llegada = e.viajar(car);
    assert_eq!((e.situacion(car), e.a_bordo(car, Cobre)), ((EstadoCaravana::Esperando, Punta::Destino, Fase::Espera), 100_000));
    e.avanzar_hasta(llegada + 3 * MIN);
    e.admin(Comando::CancelarEncargo { caravana: car });
    assert_eq!((e.k(car).estado, e.encargo(car).cancelado, e.encargo(car).punta, e.a_bordo(car, Cobre)), (EstadoCaravana::Retornando, true, Punta::Origen, 100_000));
    // Aunque ahora hubiera estaño, ya no espera: sus pulsos se descartaron.
    e.dar(b, Estano, 50_000);
    let vuelta = e.fin_del_plan(car);
    e.avanzar_hasta(vuelta);
    assert_eq!((e.k(car).estado, cantidad(&e.n, a, Cobre), cantidad(&e.n, b, Cobre)), (EstadoCaravana::Disponible, cobre_a, cobre_b));
    assert_eq!(cantidad(&e.n, b, Estano), hay + 50_000, "no recogió nada");
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), dato(&fin[0], "motivo"), dato(&fin[0], "volcado")), (1, 1, 100_000));
}

/// «Detener ruta» (pedido del autor del 2026-11-04): de camino, la caravana acaba esa ida y vuelta comerciando como siempre (deja y recoge en el destino y deja en el origen) y, al descargar en
/// el origen, se queda sin encargo. Cada paso lleva su inicio y su fin, para la barra de tiempo del cliente.
#[test]
fn detener_una_ruta_de_camino_acaba_la_ida_y_vuelta_comerciando_y_termina_al_descargar_en_el_origen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 300_000);
    e.dar(b, Estano, 300_000);
    let car = e.caravana(a, 1);
    let (cobre_b, estano_a) = (cantidad(&e.n, b, Cobre), cantidad(&e.n, a, Estano));
    let (carga, descarga, t0) = (e.tiempo_carga(), e.tiempo_descarga(), e.n.ahora());
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[Estano]), parada(&[(Estano, 50_000)], &[Cobre])));
    assert_eq!((e.encargo(car).inicio_paso, e.encargo(car).fin_paso), (Some(t0), Some(t0 + carga)), "la carga en el origen, de su inicio a su fin");
    e.avanzar(carga);
    let mitad = e.n.ahora() + (e.fin_del_plan(car) - e.n.ahora()) / 2;
    e.avanzar_hasta(mitad);
    e.admin(Comando::DetenerEncargo { caravana: car });
    assert_eq!((e.k(car).estado, e.encargo(car).detener, e.encargo(car).cancelado), (EstadoCaravana::EnTransito, true, false), "sigue su camino");
    let (hash, r) = (e.n.hash_estado(), e.ord("admin", Comando::DetenerEncargo { caravana: car }));
    assert_eq!((r.resultado, e.n.hash_estado()), (Resultado::SinCambios, hash), "detener lo ya detenido no cambia nada");

    // En el destino comercia como siempre: deja el cobre y recoge el estaño.
    let llegada = e.viajar(car);
    assert_eq!((e.situacion(car).2, e.encargo(car).inicio_paso, e.encargo(car).fin_paso), (Fase::Descarga, Some(llegada), Some(llegada + descarga)));
    e.avanzar_hasta(llegada + descarga);
    assert_eq!((e.situacion(car).2, e.encargo(car).inicio_paso, e.encargo(car).fin_paso), (Fase::Carga, Some(llegada + descarga), Some(llegada + descarga + carga)));
    e.avanzar_hasta(llegada + descarga + carga);
    assert_eq!((cantidad(&e.n, b, Cobre) - cobre_b, e.a_bordo(car, Estano)), (100_000, 50_000));

    // De vuelta deja el estaño en el origen y, al acabar la descarga, termina en vez de volver a cargar.
    let vuelta = e.viajar(car);
    assert_eq!((e.situacion(car).2, e.encargo(car).inicio_paso), (Fase::Descarga, Some(vuelta)));
    e.avanzar_hasta(vuelta + descarga);
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), cantidad(&e.n, a, Estano) - estano_a), (EstadoCaravana::Disponible, true, 50_000));
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), fin[0].0, dato(&fin[0], "motivo")), (1, vuelta + descarga, 4));
    e.avanzar(HORA);
    assert_eq!(e.k(car).estado, EstadoCaravana::Disponible, "no vuelve a salir");
}

/// Detener una ruta que espera en su origen la termina ya, como al cancelar; un envío ya acaba solo al volver.
#[test]
fn detener_esperando_en_el_origen_termina_ya_y_un_envio_no_cambia() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 200_000);
    let car = e.caravana(a, 1);
    let cobre = cantidad(&e.n, a, Cobre);
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    e.admin(Comando::DetenerEncargo { caravana: car });
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), cantidad(&e.n, a, Cobre)), (EstadoCaravana::Disponible, true, cobre));
    assert_eq!(dato(&hechos(&e.n, "comercio.encargo_terminado")[0], "motivo"), 4);
    assert_eq!(e.rechazada("admin", Comando::DetenerEncargo { caravana: car }), rechazos::ENCARGO_NO_TIENE);
    e.admin(encargar(car, b, Modo::Envio, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    let (hash, r) = (e.n.hash_estado(), e.ord("admin", Comando::DetenerEncargo { caravana: car }));
    assert_eq!((r.resultado, e.n.hash_estado()), (Resultado::SinCambios, hash), "un envío no se detiene: ya acaba solo");
}

/// Una caravana en casa (esperando en su origen con encargo, o `disponible`) se descarga a mano en el almacén de su plaza, todo o una parte y solo lo que cabe (pedido del autor del 2026-11-04,
/// también con ruta). De camino no: `caravana.no_aparcada`. Cargar a mano sigue siendo solo de la aparcada.
#[test]
fn una_caravana_en_casa_se_descarga_a_mano_en_su_almacen_aunque_tenga_ruta() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 200_000);
    let car = e.caravana(a, 1);
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    assert_eq!((e.situacion(car), e.a_bordo(car, Cobre)), ((EstadoCaravana::Esperando, Punta::Origen, Fase::Carga), 100_000));
    let cobre = cantidad(&e.n, a, Cobre);
    let descargar = |n: i64| Comando::MoverCargaAparcada { caravana: car, recurso: Cobre, cantidad: n, cargar: false };
    e.admin(descargar(40_000));
    assert_eq!((e.a_bordo(car, Cobre), cantidad(&e.n, a, Cobre)), (60_000, cobre + 40_000), "una parte");
    assert_eq!(e.encargo(car).fase, Fase::Carga, "el encargo sigue");
    assert_eq!(e.rechazada("admin", Comando::MoverCargaAparcada { caravana: car, recurso: Cobre, cantidad: 10_000, cargar: true }), rechazos::CARAVANA_NO_APARCADA);
    assert_eq!(e.rechazada("admin", Comando::MoverCargaAparcada { caravana: car, recurso: Estano, cantidad: 10_000, cargar: false }), rechazos::CARAVANA_NADA_QUE_MOVER);
    e.admin(descargar(1_000_000));
    assert_eq!((e.a_bordo(car, Cobre), cantidad(&e.n, a, Cobre)), (0, cobre + 100_000), "todo lo que lleva");
    // De camino no se descarga.
    e.dar(a, Cobre, 100_000);
    e.admin(Comando::CancelarEncargo { caravana: car });
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    e.avanzar(e.tiempo_carga());
    assert_eq!(e.k(car).estado, EstadoCaravana::EnTransito);
    assert_eq!(e.rechazada("admin", descargar(10_000)), rechazos::CARAVANA_NO_APARCADA);
}

// ───────────────────────────── 7. Cambiar ─────────────────────────────

#[test]
fn cambiar_las_paradas_valen_desde_el_paso_siguiente_y_no_tocan_el_paso_en_curso() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 300_000);
    e.dar(b, Estano, 300_000);
    let car = e.caravana(a, 1);
    let t0 = e.n.ahora();
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[]), Parada::default()));
    // Mientras carga cambia las dos paradas: la carga en curso sigue como era; lo nuevo vale desde el paso siguiente.
    e.avanzar(MIN);
    let antes = e.encargo(car).clone();
    e.admin(cambiar(car, b, None, parada(&[(Cobre, 20_000)], &[Estano]), parada(&[(Estano, 50_000)], &[Cobre])));
    let ahora = e.encargo(car);
    assert_eq!((ahora.vueltas, ahora.punta, ahora.fase, ahora.fin_paso, ahora.cancelado), (antes.vueltas, antes.punta, antes.fase, antes.fin_paso, antes.cancelado));
    assert_eq!((ahora.en_origen.recoger.len(), ahora.en_destino.dejar.len(), e.a_bordo(car, Cobre), ahora.fin_paso), (1, 1, 100_000, Some(t0 + e.tiempo_carga())));
    e.avanzar_hasta(t0 + e.tiempo_carga());
    e.viajar(car);
    // En el destino ya rige la parada nueva: deja el cobre y recoge estaño.
    assert_eq!(e.a_bordo(car, Cobre), 0);
    e.avanzar(e.tiempo_descarga());
    assert_eq!(e.a_bordo(car, Estano), 50_000);
    e.avanzar(e.tiempo_carga());
    // Y en el origen, la nueva: deja el estaño y recoge solo 20 de cobre.
    e.viajar(car);
    e.avanzar(e.tiempo_descarga());
    assert_eq!((e.a_bordo(car, Estano), e.a_bordo(car, Cobre)), (0, 20_000));
}

#[test]
fn cambiar_una_espera_de_existencias_se_recoge_en_su_proximo_pulso() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Estano, 20_000);
    let car = e.caravana(a, 1);
    let hay = cantidad(&e.n, a, Estano);
    let t0 = e.n.ahora();
    e.admin(encargar(car, b, Modo::Ruta, None, Parada { esperar_existencias: true, ..parada(&[(Estano, hay + 30_000)], &[]) }, Parada::default()));
    e.avanzar_hasta(t0 + MIN + MIN / 2);
    // Ahora pide lo que hay: no carga en el acto, sino en el pulso siguiente.
    e.admin(cambiar(car, b, None, Parada { esperar_existencias: true, ..parada(&[(Estano, hay)], &[]) }, Parada::default()));
    assert_eq!((e.situacion(car).2, e.k(car).contenido.is_empty()), (Fase::Espera, true));
    e.avanzar_hasta(t0 + 2 * MIN - 1);
    assert!(e.k(car).contenido.is_empty());
    e.avanzar_hasta(t0 + 2 * MIN);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Estano)), (Fase::Carga, hay));
}

#[test]
fn cambiar_el_destino_solo_se_puede_esperando_en_el_origen() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(c, Estano, 10_000);
    orden(&mut e, c, true, Estano, 10_000, PUNTO);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let con_precios = |recurso, cantidad| Parada { recoger: vec![LineaRecoger { recurso, cantidad, precio_max: Some(3_000_000) }], ..Parada::default() };
    let salir = e.n.ahora() + 2 * HORA;
    e.admin(encargar(car, b, Modo::Envio, Some(salir), parada(&[(Cobre, 50_000)], &[]), Parada::default()));
    // Esperando en el origen sí: el envío pasa a una plaza ajena (con precios en esa parada).
    assert_eq!(e.rechazada("admin", cambiar(car, c, None, Parada::default(), parada(&[(Estano, 1_000)], &[]))), rechazos::ENCARGO_FALTA_PRECIO);
    e.admin(cambiar(car, c, Some(salir), Parada::default(), con_precios(Estano, 1_000)));
    assert_eq!((e.encargo(car).destino, e.encargo(car).modo), (c as u32, Modo::Envio));
    // En ruta ya no: el destino es el que lleva, pero las paradas sí se pueden cambiar.
    e.avanzar_hasta(salir + e.tiempo_carga());
    assert_eq!(e.k(car).estado, EstadoCaravana::EnTransito);
    assert_eq!(e.rechazada("admin", cambiar(car, b, None, Parada::default(), con_precios(Estano, 1_000))), rechazos::CARAVANA_NO_DISPONIBLE);
    e.admin(cambiar(car, c, None, Parada::default(), con_precios(Estano, 2_000)));
    assert_eq!(e.encargo(car).en_destino.recoger[0].cantidad, 2_000);
}

#[test]
fn cambiar_la_hora_de_un_envio_que_espera_la_reprograma_y_despues_ya_no_cuenta() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let (t0, carga) = (e.n.ahora(), e.tiempo_carga());
    let origen = parada(&[(Cobre, 50_000)], &[]);
    e.admin(encargar(car, b, Modo::Envio, Some(t0 + 2 * HORA), origen.clone(), Parada::default()));
    // Una hora fuera del máximo se rechaza; dentro, se reprograma: a la hora vieja no pasa nada.
    assert_eq!(e.rechazada("admin", cambiar(car, b, Some(t0 + 4 * DIA), origen.clone(), Parada::default())), rechazos::CARAVANA_SALIDA_INVALIDA);
    e.admin(cambiar(car, b, Some(t0 + 4 * HORA), origen.clone(), Parada::default()));
    assert_eq!(e.encargo(car).salir_en, Some(t0 + 4 * HORA));
    e.avanzar_hasta(t0 + 2 * HORA + carga);
    assert_eq!((e.situacion(car).2, e.k(car).contenido.is_empty()), (Fase::Espera, true));
    e.avanzar_hasta(t0 + 4 * HORA);
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Cobre)), (Fase::Carga, 50_000));
    // Ya cargando, la hora no cuenta: se conserva la que había y solo cambia lo demás.
    let nueva = parada(&[(Cobre, 30_000)], &[]);
    e.admin(cambiar(car, b, Some(t0 + 6 * HORA), nueva.clone(), Parada::default()));
    assert_eq!((e.encargo(car).salir_en, e.encargo(car).fase), (Some(t0 + 4 * HORA), Fase::Carga));
    assert_eq!(e.ord("admin", cambiar(car, b, Some(t0 + 7 * HORA), nueva, Parada::default())).resultado, Resultado::SinCambios, "sin cambios reales");
}

#[test]
fn cambiar_un_envio_que_espera_sin_hora_empieza_ya_la_carga() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let origen = parada(&[(Cobre, 50_000)], &[]);
    e.admin(encargar(car, b, Modo::Envio, Some(e.n.ahora() + 2 * HORA), origen.clone(), Parada::default()));
    e.admin(cambiar(car, b, None, origen, Parada::default()));
    assert_eq!((e.situacion(car).2, e.a_bordo(car, Cobre), e.encargo(car).salir_en), (Fase::Carga, 50_000, None));
    e.avanzar(e.tiempo_carga());
    assert_eq!(e.k(car).estado, EstadoCaravana::EnTransito);
    // Pasa la hora vieja y le da tiempo a ir y volver (unas tres horas entre las dos plazas del mundo de la semilla 42).
    e.avanzar(5 * HORA);
    assert_eq!(hechos(&e.n, "comercio.caravana_carga").len(), 1, "la hora vieja no la hace cargar otra vez");
    assert_eq!((e.k(car).estado, hechos(&e.n, "comercio.encargo_terminado").len()), (EstadoCaravana::Disponible, 1));
}

// ───────────────────────────── 8. Un envío a una plaza ajena ─────────────────────────────

/// El hecho `comercio.encargo_cancelado` de la caravana, si lo hay: (plaza, motivo, recurso).
fn aviso_de_cancelacion(e: &Escenario, car: u64) -> Vec<(i64, String, Option<String>)> {
    let texto = |ev: &nucleo::EventoNucleo, k: &str| ev.valores.iter().find_map(|(c, v)| (*c == k).then(|| if let nucleo::Dato::Texto(t) = v { t.clone() } else { panic!("{k} no es texto") }));
    let eventos = e.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|ev| ev.codigo == "comercio.encargo_cancelado" && ev.dato("caravana") == Some(car as i64)).cloned().collect::<Vec<_>>();
    eventos.iter().map(|ev| (ev.dato("plaza").unwrap(), texto(ev, "motivo").unwrap(), texto(ev, "recurso"))).collect()
}

#[test]
fn una_parada_en_plaza_ajena_exige_acuerdo_mercado_y_una_orden_que_sirva_cada_linea() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    let sin_mercado = con_ajena(&mut e, m);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let origen = parada(&[(Cobre, 50_000)], &[]);
    let vender = Parada { dejar: vec![vende(Cobre, None, PUNTO)], ..Parada::default() };
    assert_eq!(e.rechazada("admin", encargar(car, sin_mercado, Modo::Envio, None, origen.clone(), vender.clone())), rechazos::ENCARGO_SIN_ACUERDO, "sin acuerdo comercial");
    acuerdo(&mut e);
    assert_eq!(e.rechazada("admin", encargar(car, sin_mercado, Modo::Envio, None, origen.clone(), vender.clone())), rechazos::MERCADO_SIN_MERCADO, "con acuerdo, sin Mercado activo");
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Envio, None, origen.clone(), vender.clone())), rechazos::ENCARGO_SIN_ORDEN, "ninguna orden de compra de cobre");
    // Una orden de compra que paga menos que el mínimo de la línea, o una de venta (el otro sentido), no sirven.
    let barata = orden(&mut e, c, false, Cobre, 100_000, PUNTO / 2);
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Envio, None, origen.clone(), vender.clone())), rechazos::ENCARGO_SIN_ORDEN, "paga menos que el mínimo");
    e.dar(c, Cobre, 100_000);
    orden(&mut e, c, true, Cobre, 50_000, PUNTO);
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Envio, None, origen.clone(), vender.clone())), rechazos::ENCARGO_SIN_ORDEN, "una orden de venta no compra lo que lleva");
    // Al recoger, la orden de venta tiene que cobrar como mucho el máximo de la línea.
    e.dar(c, Madera, 100_000);
    orden(&mut e, c, true, Madera, 50_000, 2 * PUNTO);
    let comprar = Parada { recoger: vec![compra(Madera, 10_000, PUNTO)], ..Parada::default() };
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Envio, None, origen.clone(), comprar)), rechazos::ENCARGO_SIN_ORDEN, "cobra más que el máximo");
    // Con una orden de compra que paga lo que pide la línea se da el envío, y una ruta igual.
    e.ok("admin", Comando::CancelarOrdenMercado { orden: barata });
    orden(&mut e, c, false, Cobre, 100_000, PUNTO);
    e.admin(encargar(car, c, Modo::Envio, None, origen.clone(), vender.clone()));
    e.avanzar(11 * MIN);
    let otra = e.caravana(a, 1);
    e.admin(encargar(otra, c, Modo::Ruta, None, origen, vender));
    assert_eq!((e.encargo(car).modo, e.encargo(otra).modo), (Modo::Envio, Modo::Ruta));
}

#[test]
fn un_envio_a_una_plaza_ajena_con_mercado_vende_a_sus_ordenes_de_compra_y_con_lo_cobrado_compra_en_el_mismo_viaje() {
    let m = con_mundo!();
    // Con más sitio de oro que el de serie, a la plaza ajena le queda, tras acuñar en su capital lo que recibe, para cobrar la madera (los almacenes de 2.000 de oro).
    let mut arr = arranque(m, 7);
    std::sync::Arc::make_mut(&mut arr.reglas.economia.datos).capacidad_inicial = 2_000_000;
    let mut e = escenario_de(Nucleo::nuevo(arr), m);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    // El oro de la capital de la caravana está a tope y lo que recauda durante el viaje no se suma al que paga.
    e.dar(a, Oro, 10_000_000);
    e.dar(a, Cobre, 300_000);
    e.dar(a, Estano, 300_000);
    e.dar(c, Madera, 100_000);
    let (compra_cobre, compra_estano) = (orden(&mut e, c, false, Cobre, 300_000, PUNTO / 2), orden(&mut e, c, false, Estano, 300_000, PUNTO / 2));
    let venta_madera = orden(&mut e, c, true, Madera, 100_000, PUNTO);
    let car = e.caravana(a, 2);
    // 600 de mercancía ocupan los dos carros; a cambio compra 100 de madera, que ocupa uno.
    let en_origen = parada(&[(Cobre, 300_000), (Estano, 300_000)], &[Madera, Oro]);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO / 2), vende(Estano, None, PUNTO / 2)], recoger: vec![compra(Madera, 100_000, 2 * PUNTO)], ..Parada::default() };
    let (madera_a, oro_a) = (cantidad(&e.n, a, Madera), cantidad(&e.n, a, Oro));
    let llegada = enviar_y_llegar(&mut e, car, c, en_origen, en_destino);

    // Vende: la plaza recibe la mercancía y paga su oro, y los dos carros tardan lo suyo.
    let d = hechos(&e.n, "comercio.caravana_descarga").into_iter().find(|h| h.1 == vec![c, a]).expect("descarga en la plaza ajena");
    assert_eq!((d.0, dato(&d, "cobre"), dato(&d, "estano"), dato(&d, "tirado"), dato(&d, "comision"), dato(&d, "carros")), (llegada, 300_000, 300_000, 0, 0, 2));
    assert_eq!((dato(&d, "finPaso"), e.encargo(car).fin_paso), (llegada + 2 * e.tiempo_descarga(), Some(llegada + 2 * e.tiempo_descarga())));
    assert_eq!((cantidad(&e.n, c, Cobre), cantidad(&e.n, c, Estano)), (300_000, 300_000));
    let oro_cobrado = hechos(&e.n, "mercado.comercio_en_plaza").iter().map(|h| dato(h, "oroMovido")).sum::<i64>();
    let tope = e.n.economia(a).unwrap().almacen.capacidad(Oro);
    assert!(oro_cobrado > 0 && oro_a + oro_cobrado > tope, "lo cobrado ({oro_cobrado}) no cabe del todo en el oro de la capital ({oro_a} de {tope})");
    assert_eq!(cantidad(&e.n, a, Oro), tope, "entra en la capital del comprador, topado; lo que no cabe se pierde");
    assert_eq!(e.a_bordo(car, Oro), 0, "la caravana no lleva el oro: va a su capital");
    assert_eq!((e.a_bordo(car, Cobre), e.a_bordo(car, Estano)), (0, 0));
    assert_eq!(servidas(&e, car).len(), 2);

    // Compra con lo cobrado, sin esperar existencias: un carro de madera.
    let fin_descarga = llegada + 2 * e.tiempo_descarga();
    e.avanzar_hasta(fin_descarga);
    let k = hechos(&e.n, "comercio.caravana_carga").into_iter().find(|h| h.1 == vec![c, a]).expect("carga en la plaza ajena");
    assert_eq!((k.0, dato(&k, "madera"), dato(&k, "carros"), dato(&k, "finPaso")), (fin_descarga, 100_000, 1, fin_descarga + e.tiempo_carga()));
    assert_eq!((e.situacion(car).2, e.encargo(car).fin_paso), (Fase::Carga, Some(fin_descarga + e.tiempo_carga())));
    assert_eq!((e.a_bordo(car, Madera), e.n.libro_ordenes().buscar(venta_madera).unwrap().cantidad_cumplida), (100_000, 100_000), "la madera sale de lo que la plaza tenía apartado");
    assert!(cantidad(&e.n, a, Oro) < tope, "pagó la madera con el oro de su capital");
    assert_eq!(servidas(&e, car).len(), 3);
    for orden in [compra_cobre, compra_estano, venta_madera] {
        assert!(e.n.libro_ordenes().orden(orden).is_none() && e.n.libro_ordenes().buscar(orden).is_some_and(|o| o.estado == EstadoOrden::Cumplida), "cumplida entera: pasa al historial");
    }
    e.avanzar_hasta(fin_descarga + e.tiempo_carga());
    assert_eq!(e.k(car).estado, EstadoCaravana::Retornando);

    // Vuelve con la madera y la deja en el origen: el envío queda cumplido. El oro nunca viajó a bordo.
    assert_eq!(e.a_bordo(car, Oro), 0);
    e.viajar_y_terminar(car);
    assert_eq!(cantidad(&e.n, a, Madera) - madera_a, 100_000);
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), dato(&fin[0], "motivo"), e.k(car).estado), (1, 0, EstadoCaravana::Disponible));
}

#[test]
fn en_una_plaza_ajena_vende_de_la_orden_que_mejor_paga_a_la_que_peor_y_respeta_precios_y_topes_y_cumple_a_medias_o_entera() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(a, Estano, 100_000);
    e.dar(c, Madera, 200_000);
    // Hay una orden por recurso y sentido, y cada línea del encargo tiene la suya (el precio de la orden respeta el de la línea al darlo). Compran estaño a 2: solo 30 de 100 por el tope de la línea.
    let estano = orden(&mut e, c, false, Estano, 100_000, 2 * PUNTO);
    // Venden madera a 1,5, que entra en el máximo de 2 (aunque se pidan 100, solo hay 40).
    let madera_15 = orden(&mut e, c, true, Madera, 40_000, PUNTO * 3 / 2);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Estano, Some(30_000), PUNTO)], recoger: vec![compra(Madera, 100_000, 2 * PUNTO)], ..Parada::default() };
    let llegada = enviar_y_llegar(&mut e, car, c, parada(&[(Estano, 100_000)], &[Madera, Oro]), en_destino);
    e.avanzar_hasta(llegada + e.tiempo_descarga() + e.tiempo_carga());

    // Por el orden de las líneas: el estaño (topado), luego la madera.
    assert_eq!(servidas(&e, car), vec![(estano as i64, 30_000), (madera_15 as i64, 40_000)]);
    assert_eq!((e.a_bordo(car, Estano), e.a_bordo(car, Madera)), (70_000, 40_000), "lo que no se vende sigue a bordo");
    let l = e.n.libro_ordenes();
    let estado = |id: u64| l.buscar(id).map(|o| (o.estado, o.cantidad_cumplida)).unwrap();
    assert_eq!(estado(madera_15), (EstadoOrden::Cumplida, 40_000));
    assert!(l.historial.iter().any(|o| o.id == madera_15) && l.orden(madera_15).is_none(), "una orden cumplida pasa al historial");
    assert_eq!(estado(estano), (EstadoOrden::Activa, 30_000), "la del tope queda a medias");
}

/// Un envío de 100 de cobre de A a la plaza ajena `c`, que le compra a un oro; `desechar` pone `desecharSobrante` en la parada de `c`. Devuelve la caravana y la orden de compra de `c`.
fn envio_a_la_ajena(e: &mut Escenario, c: u64, modo: Modo, desechar: bool) -> (u64, u64) {
    let a = e.a;
    e.dar(a, Cobre, 100_000);
    let compra_cobre = orden(e, c, false, Cobre, 100_000, PUNTO);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], desechar_sobrante: desechar, ..Parada::default() };
    e.admin(encargar(car, c, modo, None, parada(&[(Cobre, 100_000)], &[Cobre]), en_destino));
    e.avanzar_hasta(e.encargo(car).fin_paso.expect("carga en el origen"));
    (car, compra_cobre)
}

/// Al llegar, si la parada ya no vale: avisa, el encargo entero se cancela y la caravana vuelve a su origen, donde deja lo que lleva y queda disponible.
fn comprobar_cancelada_al_llegar(e: &mut Escenario, car: u64, c: u64, motivo: &str) {
    let (a, cobre) = (e.a, mundo_de(&e.n, Cobre));
    let llegada = e.fin_del_plan(car);
    e.avanzar_hasta(llegada);
    assert_eq!(aviso_de_cancelacion(e, car), vec![(c as i64, motivo.to_owned(), (motivo == "sin_orden").then(|| "cobre".to_owned()))]);
    assert!(hechos(&e.n, "comercio.caravana_descarga").is_empty() && hechos(&e.n, "mercado.comercio_en_plaza").is_empty(), "no comercia");
    assert_eq!((e.k(car).estado, e.encargo(car).cancelado, e.a_bordo(car, Cobre)), (EstadoCaravana::Retornando, true, 100_000), "vuelve ya, sin esperar la parada mínima, con lo que llevaba");
    let vuelta = e.fin_del_plan(car);
    e.avanzar_hasta(vuelta);
    let fin = hechos(&e.n, "comercio.encargo_terminado");
    assert_eq!((fin.len(), dato(&fin[0], "motivo"), dato(&fin[0], "volcado")), (1, 1, 100_000), "termina cancelado y vuelca lo que traía");
    let k = e.k(car);
    assert_eq!((k.estado, k.encargo.is_none(), k.contenido.is_empty(), cantidad(&e.n, a, Cobre)), (EstadoCaravana::Disponible, true, true, 100_000), "disponible en su origen");
    assert_eq!(mundo_de(&e.n, Cobre), cobre, "no se tiró nada");
}

#[test]
fn si_la_orden_desaparece_antes_de_llegar_el_envio_se_cancela_avisa_y_la_caravana_vuelve_con_su_carga_sin_tirar_nada() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    // El almacén de la plaza no tiene sitio para el cobre, y la parada desecha el sobrante: en una plaza ajena nunca se tira nada.
    let hueco = e.n.economia(c).unwrap().almacen.espacio(Cobre);
    e.dar(c, Cobre, hueco);
    let (car, compra_cobre) = envio_a_la_ajena(&mut e, c, Modo::Envio, true);
    e.ok("admin", Comando::CancelarOrdenMercado { orden: compra_cobre });
    comprobar_cancelada_al_llegar(&mut e, car, c, "sin_orden");
}

#[test]
fn si_la_orden_desaparece_antes_de_llegar_una_ruta_tambien_se_cancela_entera() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    let (car, compra_cobre) = envio_a_la_ajena(&mut e, c, Modo::Ruta, false);
    e.ok("admin", Comando::CancelarOrdenMercado { orden: compra_cobre });
    comprobar_cancelada_al_llegar(&mut e, car, c, "sin_orden");
    e.avanzar(3 * HORA);
    assert_eq!((e.k(car).estado, hechos(&e.n, "comercio.caravana_sale").len()), (EstadoCaravana::Disponible, 2), "solo la ida y la vuelta: la ruta no da otra");
}

#[test]
fn si_el_acuerdo_se_rompe_por_guerra_antes_de_llegar_el_encargo_se_cancela_igual() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    let (car, _) = envio_a_la_ajena(&mut e, c, Modo::Envio, false);
    let rey_1 = e.n.faccion(1).unwrap().rey.unwrap();
    e.ok("rey", Comando::DeclararGuerra { heroe: rey_1, a: 1, b: 2 });
    comprobar_cancelada_al_llegar(&mut e, car, c, "sin_acuerdo");
}

#[test]
fn la_plaza_de_una_faccion_aliada_se_trata_como_cualquier_ajena() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    let (rey_1, rey_2) = (e.n.faccion(1).unwrap().rey.unwrap(), e.n.faccion(2).unwrap().rey.unwrap());
    let propuesta = e.ok("rey", Comando::ProponerRelacion { heroe: rey_1, a: 1, b: 2, vasallaje: false, tributo: None }).creadas[0];
    e.ok("beto", Comando::ResponderRelacion { heroe: rey_2, propuesta, aceptar: true });
    assert_eq!(e.n.relacion(1, 2), Some(nucleo::Relacion::Alianza));
    e.dar(a, Cobre, 100_000);
    let compra_cobre = orden(&mut e, c, false, Cobre, 100_000, PUNTO);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], ..Parada::default() };
    enviar_y_llegar(&mut e, car, c, parada(&[(Cobre, 100_000)], &[Oro]), en_destino);
    assert_eq!(servidas(&e, car), vec![(compra_cobre as i64, 100_000)], "vende como a cualquier plaza de otra Facción, con la comisión de fuera");
    let h = &hechos(&e.n, "mercado.comercio_en_plaza")[0];
    assert!(dato(h, "comision") > 0 && dato(h, "oroMovido") < dato(h, "valor"));
}

#[test]
fn el_oro_se_conserva_lo_que_paga_la_plaza_es_lo_que_cobra_la_caravana_y_la_comision_se_queda_sin_acunar_nada() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(a, Cobre, 300_000);
    e.dar(c, Madera, 50_000);
    let compra_cobre = orden(&mut e, c, false, Cobre, 120_000, 2 * PUNTO);
    orden(&mut e, c, true, Madera, 50_000, PUNTO);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], recoger: vec![compra(Madera, 50_000, 2 * PUNTO)], ..Parada::default() };
    e.admin(encargar(car, c, Modo::Envio, None, parada(&[(Cobre, 120_000)], &[Madera, Oro]), en_destino));
    e.avanzar_hasta(e.encargo(car).fin_paso.unwrap());
    let llegada = e.fin_del_plan(car);
    e.avanzar_hasta(llegada - 1);
    let (oro_mundo, apartado_c, oro_c, oro_a) = (mundo_de(&e.n, Oro), e.n.libro_ordenes().buscar(compra_cobre).unwrap().apartado, cantidad(&e.n, c, Oro), cantidad(&e.n, a, Oro));
    e.avanzar_hasta(llegada);
    // La venta: lo que sale del almacén de la plaza es lo que entra a la caravana, y la comisión no se paga: valor − comisión = oro movido (a la unidad entera).
    let ventas = hechos(&e.n, "mercado.comercio_en_plaza");
    let (valor, comision, movido) = (ventas.iter().map(|h| dato(h, "valor")).sum::<i64>(), ventas.iter().map(|h| dato(h, "comision")).sum::<i64>(), ventas.iter().map(|h| dato(h, "oroMovido")).sum::<i64>());
    assert!(comision > 0 && (valor - comision - movido).abs() < 1_000 * ventas.len() as i64, "valor {valor}, comisión {comision}, movido {movido}");
    let tope = e.n.economia(a).unwrap().almacen.capacidad(Oro);
    assert!(oro_a + movido <= tope, "cabe entero en la capital: {oro_a} + {movido} de {tope}");
    // Cumplida, la orden suelta lo que le sobra del oro apartado (la comisión que no se paga) y vuelve al almacén de la plaza, que pagó lo movido de lo apartado.
    assert_eq!((e.n.libro_ordenes().buscar(compra_cobre).unwrap().apartado, e.a_bordo(car, Oro)), (0, 0), "el oro de la plaza va a la capital, no a la caravana");
    // Entre Facciones, vender acuña en la capital de quien recibe (la plaza ajena, que es la de la Facción 2).
    let acunado_venta = acunado(&e);
    assert!(acunado_venta > 0);
    assert!((apartado_c - (cantidad(&e.n, c, Oro) - oro_c - acunado_venta) - movido).abs() < 1_000 * e.n.estado().asentamientos.len() as i64, "lo paga de lo apartado");
    assert!((cantidad(&e.n, a, Oro) - oro_a - movido).abs() <= 1_000, "y lo cobra la capital (más, a lo sumo, una unidad de su recaudación)");
    assert!((acunado_venta..=acunado_venta + 1_000 * e.n.estado().asentamientos.len() as i64).contains(&(mundo_de(&e.n, Oro) - oro_mundo)), "al vender solo entra lo acuñado y la recaudación");
    // La compra paga con ese oro y el mundo sigue igual. En los minutos de la descarga las plazas siguen recaudando (unas décimas de oro por minuto), así que
    // cada una puede completar una unidad: es lo único que entra.
    let (oro_a, oro_c) = (cantidad(&e.n, a, Oro), cantidad(&e.n, c, Oro));
    e.avanzar_hasta(llegada + e.tiempo_descarga());
    assert!(e.a_bordo(car, Madera) == 50_000 && e.a_bordo(car, Oro) == 0);
    let (pagado, cobrado) = (oro_a - cantidad(&e.n, a, Oro), cantidad(&e.n, c, Oro) - oro_c);
    let plazas = e.n.estado().asentamientos.len() as i64;
    let movido = dato(hechos(&e.n, "mercado.comercio_en_plaza").last().unwrap(), "oroMovido");
    // La compra acuña en la capital de A (la Facción que recibe la madera): paga lo movido y recibe lo acuñado. Cada plaza puede completar una unidad con su recaudación en esos minutos.
    let acunado_compra = dato(hechos(&e.n, "mercado.comercio_en_plaza").last().unwrap(), "acunado");
    assert!(movido > 0 && acunado_compra > 0 && (movido - acunado_compra - pagado).abs() <= 1_000 * plazas && (cobrado - movido).abs() <= 1_000 * plazas, "movido {movido}, pagado por la capital {pagado}, cobrado por la plaza {cobrado}");
    assert!((acunado(&e)..=acunado(&e) + 1_000 * plazas).contains(&(mundo_de(&e.n, Oro) - oro_mundo)), "ni al comprar entra más oro que lo acuñado y la recaudación");
}

/// Un envío de A a la plaza ajena `c` con lo que lleve cada parada, hasta el instante anterior a la llegada (para tomar las cuentas de oro justo antes de comerciar).
fn enviar_hasta_la_llegada(e: &mut Escenario, car: u64, c: u64, en_origen: Parada, en_destino: Parada) -> Instante {
    e.admin(encargar(car, c, Modo::Envio, None, en_origen, en_destino));
    e.avanzar_hasta(e.encargo(car).fin_paso.unwrap());
    let llegada = e.fin_del_plan(car);
    e.avanzar_hasta(llegada - 1);
    llegada
}

/// Pasados los pasos de descarga y carga de la llegada.
fn comerciar_tras_llegar(e: &mut Escenario, car: u64, llegada: Instante) {
    e.avanzar_hasta(llegada + e.tiempo_descarga() + e.tiempo_carga() + 1);
    assert_eq!(e.a_bordo(car, Oro), 0, "la caravana nunca lleva el oro");
}

#[test]
fn un_encargo_compra_sin_llevar_oro_y_lo_paga_su_capital() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(a, Cobre, 10_000);
    e.dar(c, Madera, 50_000);
    orden(&mut e, c, true, Madera, 50_000, PUNTO);
    let car = e.caravana(a, 1);
    assert_eq!(e.a_bordo(car, Oro), 0);
    let en_destino = Parada { recoger: vec![compra(Madera, 50_000, 2 * PUNTO)], ..Parada::default() };
    let llegada = enviar_hasta_la_llegada(&mut e, car, c, parada(&[(Cobre, 10_000)], &[]), en_destino);
    let (oro_a, oro_c) = (cantidad(&e.n, a, Oro), cantidad(&e.n, c, Oro));
    comerciar_tras_llegar(&mut e, car, llegada);
    let movido = dato(hechos(&e.n, "mercado.comercio_en_plaza").last().expect("compró"), "oroMovido");
    let plazas = e.n.estado().asentamientos.len() as i64;
    assert_eq!((e.a_bordo(car, Madera), e.a_bordo(car, Oro)), (50_000, 0), "compró sin oro a bordo");
    assert!(movido > 0 && (oro_a - cantidad(&e.n, a, Oro) - movido).abs() <= 1_000 * plazas, "lo paga la capital: {movido} de {oro_a} a {}", cantidad(&e.n, a, Oro));
    assert!((cantidad(&e.n, c, Oro) - oro_c - movido).abs() <= 1_000 * plazas, "y lo cobra la plaza");
}

#[test]
fn un_encargo_que_vende_cobra_en_su_capital_y_no_a_bordo() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(a, Cobre, 50_000);
    let compra_cobre = orden(&mut e, c, false, Cobre, 50_000, 2 * PUNTO);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], ..Parada::default() };
    let llegada = enviar_hasta_la_llegada(&mut e, car, c, parada(&[(Cobre, 50_000)], &[]), en_destino);
    let (oro_a, oro_c, apartado_c) = (cantidad(&e.n, a, Oro), cantidad(&e.n, c, Oro), e.n.libro_ordenes().buscar(compra_cobre).unwrap().apartado);
    comerciar_tras_llegar(&mut e, car, llegada);
    let movido = dato(hechos(&e.n, "mercado.comercio_en_plaza").last().expect("vendió"), "oroMovido");
    let tope = e.n.economia(a).unwrap().almacen.capacidad(Oro);
    let plazas = e.n.estado().asentamientos.len() as i64;
    assert!(movido > 0 && oro_a + movido <= tope);
    assert_eq!((e.a_bordo(car, Cobre), e.a_bordo(car, Oro)), (0, 0), "vendió todo y no lleva oro");
    assert!((cantidad(&e.n, a, Oro) - oro_a - movido).abs() <= 1_000 * plazas, "lo cobra la capital: {movido}");
    // Y entre Facciones acuña en la capital de quien recibe el cobre (la plaza ajena, de la Facción 2).
    assert!((apartado_c - (cantidad(&e.n, c, Oro) - oro_c - acunado(&e)) - movido).abs() <= 1_000 * plazas, "y lo paga la plaza de lo que tenía apartado: el sobrante vuelve a su almacén");
}

#[test]
fn una_caravana_que_vende_en_una_plaza_ajena_acuna_con_el_bonus_de_distancia_en_la_capital_de_quien_recibe() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    e.dar(a, Cobre, 50_000);
    orden(&mut e, c, false, Cobre, 50_000, 2 * PUNTO);
    let car = e.caravana(a, 1);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], ..Parada::default() };
    let llegada = enviar_hasta_la_llegada(&mut e, car, c, parada(&[(Cobre, 50_000)], &[]), en_destino);
    // `tasaExterna` × el valor a precio de referencia (no al de la orden) × el bonus por la distancia en línea recta entre el origen de la caravana y la plaza (hasta ×1,5).
    let valor = e.n.tabla_de_precios().valor(&[(Cobre, 50_000)].into_iter().collect());
    let comision = comercio::Reglas::cargar().comision;
    let (con_bonus, sin_bonus) = (acunado_externo(&comision, valor, UNO, Some(pos(&e.n, a).dist(pos(&e.n, c)))), acunado_externo(&comision, valor, UNO, None));
    assert!(base::entero(con_bonus) > base::entero(sin_bonus), "la prueba ha de distinguir el bonus: {con_bonus} contra {sin_bonus}");
    comerciar_tras_llegar(&mut e, car, llegada);
    assert_eq!(acunado(&e), base::entero(con_bonus));
}

#[test]
fn lo_que_no_cabe_en_el_almacen_de_la_capital_que_cobra_se_pierde() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    let c = ajena_con_mercado(&mut e, m);
    acuerdo(&mut e);
    // El oro de A (capital) está a su tope: lo que se cobra por 100 de cobre a 3 de oro no le cabe.
    e.dar(a, Cobre, 100_000);
    e.dar(a, Oro, 10_000_000);
    e.dar(c, Oro, 400_000);
    orden(&mut e, c, false, Cobre, 100_000, 3 * PUNTO);
    let car = e.caravana(a, 1);
    let tope = e.n.economia(a).unwrap().almacen.capacidad(Oro);
    let en_destino = Parada { dejar: vec![vende(Cobre, None, PUNTO)], ..Parada::default() };
    let llegada = enviar_hasta_la_llegada(&mut e, car, c, parada(&[(Cobre, 100_000)], &[]), en_destino);
    let (oro_a, oro_mundo) = (cantidad(&e.n, a, Oro), mundo_de(&e.n, Oro));
    comerciar_tras_llegar(&mut e, car, llegada);
    let movido = dato(hechos(&e.n, "mercado.comercio_en_plaza").last().expect("vendió"), "oroMovido");
    assert!(oro_a + movido > tope, "lo cobrado ({movido}) no cabe en {oro_a} de {tope}");
    assert_eq!(cantidad(&e.n, a, Oro), tope, "la capital se llena");
    let plazas = e.n.estado().asentamientos.len() as i64;
    assert!(mundo_de(&e.n, Oro) - oro_mundo <= 1_000 * plazas - (oro_a + movido - tope) + acunado(&e), "el exceso se pierde: no queda a bordo ni en otra plaza (aparte de lo acuñado)");
}

// ───────────────────────────── 9. Rechazos y autorización ─────────────────────────────

#[test]
fn cada_rechazo_del_encargo_sale_con_su_codigo_y_no_cambia_el_estado() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    let c = con_ajena(&mut e, m);
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let ahora = e.n.ahora();
    let vacia = Parada::default;
    // Sin encargo no hay qué cambiar ni cancelar.
    assert_eq!(e.rechazada("admin", Comando::CancelarEncargo { caravana: car }), rechazos::ENCARGO_NO_TIENE);
    assert_eq!(e.rechazada("admin", cambiar(car, b, None, vacia(), vacia())), rechazos::ENCARGO_NO_TIENE);
    // Lo que valida el crate, en su orden.
    assert_eq!(e.rechazada("admin", encargar(car, a, Modo::Ruta, None, vacia(), vacia())), rechazos::ENCARGO_MISMO_ORIGEN);
    // Desde el 2026-11-23 una ruta también va a una plaza ajena, con precio en cada línea (rutas compuestas).
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Ruta, None, vacia(), parada(&[(Estano, 1_000)], &[]))), rechazos::ENCARGO_FALTA_PRECIO);
    assert_eq!(e.rechazada("admin", circuito(car, b, Modo::Ruta, vacia(), vacia(), vec![(c, vacia()), (a, vacia())])), rechazos::ENCARGO_PARADA_REPETIDA, "la última no puede ser el origen");
    assert_eq!(e.rechazada("admin", circuito(car, b, Modo::Ruta, vacia(), vacia(), vec![(c, vacia()), (b, vacia()), (c, vacia()), (b, vacia())])), rechazos::ENCARGO_DEMASIADAS_PARADAS);
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Ruta, Some(ahora + HORA), vacia(), vacia())), rechazos::CARAVANA_SALIDA_INVALIDA, "una ruta sale en cuanto se le da");
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Envio, Some(ahora), vacia(), vacia())), rechazos::CARAVANA_SALIDA_INVALIDA);
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Envio, Some(ahora + 4 * DIA), vacia(), vacia())), rechazos::CARAVANA_SALIDA_INVALIDA);
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 500)], &[]), vacia())), rechazos::ENCARGO_LINEA_INVALIDA);
    assert_eq!(e.rechazada("admin", encargar(car, c, Modo::Envio, None, vacia(), parada(&[(Estano, 1_000)], &[]))), rechazos::ENCARGO_FALTA_PRECIO);
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Ruta, None, vacia(), parada(&[], &[Cobre]))), rechazos::ENCARGO_DEJA_SIN_RECOGER, "nadie recoge el cobre que deja");
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 400_000), (Estano, 200_000)], &[]), vacia())), rechazos::ENCARGO_SUPERA_CAPACIDAD);
    // Una caravana que no está disponible no recibe encargo.
    e.avanzar(11 * MIN);
    let preparando = e.caravana(a, 1);
    e.admin(Comando::PrepararCaravana { caravana: preparando, destino: b, carga: vec![(Cobre, 1_000)], salir_en: Some(e.n.ahora() + HORA), escolta: None });
    assert_eq!(e.rechazada("admin", encargar(preparando, b, Modo::Ruta, None, vacia(), vacia())), rechazos::CARAVANA_NO_DISPONIBLE);
    // Con un encargo dado, otro no.
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 10_000)], &[]), vacia()));
    assert_eq!(e.rechazada("admin", encargar(car, b, Modo::Ruta, None, vacia(), vacia())), rechazos::ENCARGO_YA_TIENE);
    // Cambiar se valida igual que encargar, con el modo de siempre.
    assert_eq!(e.rechazada("admin", cambiar(car, c, None, vacia(), parada(&[(Estano, 1_000)], &[]))), rechazos::ENCARGO_FALTA_PRECIO);
    assert_eq!(e.rechazada("admin", cambiar(car, a, None, vacia(), vacia())), rechazos::ENCARGO_MISMO_ORIGEN);
    assert_eq!(e.rechazada("admin", cambiar(car, b, None, parada(&[(Cobre, 500)], &[]), vacia())), rechazos::ENCARGO_LINEA_INVALIDA);
    assert_eq!(e.rechazada("admin", cambiar(car, b, None, parada(&[(Cobre, 600_000)], &[]), vacia())), rechazos::ENCARGO_SUPERA_CAPACIDAD);
}

#[test]
fn el_maestro_de_caravanas_da_el_encargo_y_el_general_no() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    let rey = e.n.faccion(1).and_then(|f| f.rey).expect("F1 tiene Rey");
    let (ana, bea, eli) = (e.heroe_residente("ana", a), e.heroe_residente("bea", a), e.heroe_residente("eli", a));
    e.ok("rey", Comando::AsignarCargoLocal { heroe: rey, asentamiento: a, cargo: Cargo::Gobernador, designado: ana });
    e.ok("ana", Comando::AsignarCargoLocal { heroe: ana, asentamiento: a, cargo: Cargo::MaestroCaravanas, designado: eli });
    e.ok("ana", Comando::AsignarCargoLocal { heroe: ana, asentamiento: a, cargo: Cargo::General, designado: bea });
    e.dar(a, Cobre, 100_000);
    let car = e.caravana(a, 1);
    let ruta = || encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 10_000)], &[]), Parada::default());
    assert_eq!(e.rechazada("bea", ruta()), rechazos::NO_AUTORIZADO, "el General no");
    assert_eq!(e.rechazada("bea", Comando::CancelarEncargo { caravana: car }), rechazos::NO_AUTORIZADO);
    e.ok("eli", ruta());
    assert_eq!(e.k(car).estado, EstadoCaravana::Esperando, "el Maestro de Caravanas da el encargo");
    assert_eq!(e.rechazada("bea", cambiar(car, b, None, Parada::default(), Parada::default())), rechazos::NO_AUTORIZADO);
    e.ok("eli", Comando::CancelarEncargo { caravana: car });
    assert_eq!(e.k(car).estado, EstadoCaravana::Disponible, "y también lo cancela");
}

// ───────────────────────────── 10. Dentro de la plaza ─────────────────────────────

#[test]
fn una_caravana_esperando_no_esta_en_la_rejilla_de_encuentros() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, b) = (e.a, e.b);
    e.dar(a, Cobre, 100_000);
    e.dar(b, Estano, 100_000);
    let car = e.caravana(a, 1);
    let en_la_rejilla = e.n.cosas_en_el_espacio();
    // Esperando en el origen, igual que `disponible`: no está.
    e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 10_000)], &[Estano]), parada(&[(Estano, 10_000)], &[Cobre])));
    assert_eq!((e.k(car).estado, e.n.cosas_en_el_espacio()), (EstadoCaravana::Esperando, en_la_rejilla));
    // En camino sí está; esperando en el destino, otra vez no.
    e.avanzar(e.tiempo_carga());
    assert_eq!((e.k(car).estado, e.n.cosas_en_el_espacio()), (EstadoCaravana::EnTransito, en_la_rejilla + 1));
    e.viajar(car);
    assert_eq!(e.n.cosas_en_el_espacio(), en_la_rejilla);
    e.avanzar(e.tiempo_descarga() + e.tiempo_carga());
    assert_eq!((e.k(car).estado, e.n.cosas_en_el_espacio()), (EstadoCaravana::Retornando, en_la_rejilla + 1));
}

// ───────────────────────────── 11. La foto ─────────────────────────────

#[test]
fn recuperar_desde_foto_con_una_caravana_a_mitad_de_encargo_sigue_el_ciclo_igual() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    // Una ruta cuya caravana acaba de llegar al destino: en plena descarga, con su fin pendiente en la cola.
    let primera_mitad = |e: &mut Escenario| {
        let (a, b) = (e.a, e.b);
        e.dar(a, Cobre, 100_000);
        e.dar(b, Estano, 100_000);
        let car = e.caravana(a, 1);
        e.admin(encargar(car, b, Modo::Ruta, None, parada(&[(Cobre, 100_000)], &[Estano]), parada(&[(Estano, 50_000)], &[Cobre])));
        e.avanzar(e.tiempo_carga());
        e.viajar(car);
        e.avanzar(MIN / 2);
        assert_eq!(e.situacion(car), (EstadoCaravana::Esperando, Punta::Destino, Fase::Descarga));
    };
    let segunda_mitad = |e: &mut Escenario| e.avanzar(10 * HORA);

    let sin_parar = {
        let mut e = escenario(m, 9);
        primera_mitad(&mut e);
        e.avanzar(10 * MIN);
        segunda_mitad(&mut e);
        (e.n.hash_estado(), e.n.estado().comercio.clone())
    };

    let (a_mitad, cuenta) = {
        let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let mut e = escenario_de(n, m);
        primera_mitad(&mut e);
        e.n.foto_ahora();
        e.avanzar(10 * MIN);
        e.n.apagar().unwrap();
        (e.n.hash_estado(), e.cuenta)
    };
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo, con el encargo a mitad");
    let ids: Vec<u64> = n.estado().asentamientos.keys().copied().collect();
    let mut e = Escenario { n, a: ids[0], b: ids[1], cuenta };
    segunda_mitad(&mut e);
    assert_eq!(e.n.estado().comercio, sin_parar.1, "el comercio recuperado sigue igual que el que no se interrumpió");
    assert_eq!(e.n.hash_estado(), sin_parar.0);
    assert!(e.n.estado().comercio.flota[0].encargo.as_ref().unwrap().vueltas >= 2, "siguió dando vueltas");
    e.n.apagar().unwrap();
}

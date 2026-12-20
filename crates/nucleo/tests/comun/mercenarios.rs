//! Ayudas de las pruebas de los mercenarios por contrato (entrada 48): dar órdenes con un id de petición propio, mercenarios del motor en el tablón de un campamento, firmantes con su cargo y su oro
//! en el carro, y leer lo que queda en el estado. Sobre el artefacto de mundo real (`super::real`); solo usan la API pública del núcleo.

use super::real::M;
use asentamiento::{Cargo, Recurso};
use base::Mil;
use mercenarios::{Contrato, Trabajo};
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use contrato::v1::entidad::Cuerpo;
use nucleo::proyeccion::ids;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::{Ajustes, Arranque, Clase, Comando, Estado, EventoNucleo, Nucleo, Peticion, Reglas, Respuesta, Resultado};
use persistencia::{Almacen, Config, Foto, Sincronia};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tempfile::TempDir;

/// El oro con el que sale un firmante de su campamento si la prueba no dice otra cosa: 500 de oro.
pub const ORO: Mil = 500_000;

/// El núcleo de las pruebas de mercenarios sobre el mundo real: sin anillo de bandidos en los campamentos (ni caravanas atacadas) para que nadie estorbe en la puerta, sin mercenarios al
/// arrancar (los que haga falta los trae [`mercenario_ofrecido`], como un jugador humano que llega) y sin leva propia (`levaPropia` vacío) para que un mercenario recién nacido no tenga tropa
/// y su tarifa sea la de su nivel solo. La leva propia, con [`nucleo_con_leva`]; los mercenarios de las reglas, con [`nucleo_con_aparicion`].
pub fn nucleo(m: &M) -> Nucleo {
    nucleo_con(m, |_| {})
}

/// Como [`nucleo`], con las reglas que `ajustar` cambie: un catálogo de misiones recurrentes propio, las batallas en Unity...
pub fn nucleo_con(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    nucleo_con_semilla(m, SEMILLA, ajustar)
}

/// Como [`nucleo_con`], con otra semilla: la clase con la que nace un mercenario sale de ella y de su id, y las pruebas de equipo piden una de peso medio.
pub fn nucleo_con_semilla(m: &M, semilla: u64, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = con_llegadas(reglas_sin_estorbos());
    Arc::make_mut(&mut reglas.economia.contratos).leva_propia.clear();
    ajustar(&mut reglas);
    Nucleo::nuevo(Arranque { semilla, ..arranque(m, reglas) })
}

/// Como [`nucleo`], con la leva propia de las reglas: el mercenario que nace recibe sus cuatro escuadras (y su tarifa las cuenta).
pub fn nucleo_con_leva(m: &M) -> Nucleo {
    Nucleo::nuevo(arranque(m, con_llegadas(reglas_sin_estorbos())))
}

/// Como [`nucleo`], pero con los mercenarios del motor de las reglas (mínimo por campamento, uno por humano, máximo, y la leva propia de cada uno), que `ajustar` puede cambiar.
pub fn nucleo_con_aparicion(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = reglas_sin_estorbos();
    ajustar(&mut reglas);
    Nucleo::nuevo(arranque(m, reglas))
}

/// Las reglas sin mínimo por campamento y con un mercenario por cada jugador humano que llega: nacen los que cada prueba trae, y solo esos.
fn con_llegadas(mut reglas: Reglas) -> Reglas {
    let a = &mut Arc::make_mut(&mut reglas.economia.contratos).aparicion;
    (a.minimo, a.por_humano) = (0, 1);
    reglas
}

fn reglas_sin_estorbos() -> Reglas {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    // Los firmantes salen con más tropa de la que cabe en los 14 con que nace un héroe.
    super::con_liderazgo_de_tope(reglas)
}

const SEMILLA: u64 = 48;

fn arranque(m: &M, reglas: Reglas) -> Arranque {
    Arranque { reglas, ajustes: Ajustes::default(), semilla: SEMILLA, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

/// Un núcleo con el estado de `n` tras `retocar`, que cambia lo que ningún comando da todavía (una ficha con rango y premios, una escuadra herida). Pasa por la foto, como un reinicio del
/// servidor, y escribe en un directorio temporal que vive lo que viva el `TempDir` devuelto.
pub fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut Estado)) -> (Nucleo, TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(Arranque { semilla: n.estado().semilla, ..arranque(m, reglas) }, dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

/// Da la orden `c` como `actor` (la cuenta del héroe, o `"admin"` para la administración) en el instante de ahora, con un id de petición que no se repite en todo el binario de pruebas.
pub fn dar(n: &mut Nucleo, actor: &str, c: Comando) -> Respuesta {
    static PETICIONES: AtomicU64 = AtomicU64::new(0);
    let id = format!("mc-{}", PETICIONES.fetch_add(1, Ordering::Relaxed));
    let firmado = if let Comando::ContratarMercenario { mercenario, .. } = &c { Some(*mercenario) } else { None };
    let p = Peticion::nueva(actor, &id, c);
    let t = n.ahora();
    let r = n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
    if let Some(mercenario) = firmado.filter(|_| r.aceptada()) {
        recoger(n, mercenario);
    }
    r
}

/// Da la orden y exige que se acepte: devuelve su respuesta (con las entidades que `creadas`).
pub fn ok(n: &mut Nucleo, actor: &str, c: Comando) -> Respuesta {
    let d = format!("{c:?}");
    let r = dar(n, actor, c);
    assert!(r.aceptada(), "{d} {r:?}");
    r
}

/// Da la orden y exige que se rechace sin dejar rastro (ni versión nueva ni cambio en el estado): devuelve el código del rechazo. Antes deja que se cumpla lo que tocaba ya (la salida de una
/// columna, por ejemplo, cita sus hechos para este mismo instante): la versión que sube por eso no es rastro del rechazo.
pub fn rechazo(n: &mut Nucleo, actor: &str, c: Comando) -> &'static str {
    n.avanzar_hasta(n.ahora());
    let antes = (n.version(), n.hash_estado());
    let r = dar(n, actor, c);
    assert_eq!((n.version(), n.hash_estado()), antes, "el rechazo {r:?} dejó rastro");
    match r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

/// Da la orden y exige que no cambie nada (`SinCambios`, sin versión nueva).
pub fn sin_cambios(n: &mut Nucleo, actor: &str, c: Comando) {
    n.avanzar_hasta(n.ahora());
    let antes = (n.version(), n.hash_estado());
    let r = dar(n, actor, c);
    assert_eq!(r.resultado, Resultado::SinCambios, "{r:?}");
    assert_eq!((n.version(), n.hash_estado()), antes);
}

/// Un héroe nuevo de la cuenta `cuenta` en el campamento `campamento`, residente y dentro. El bot lo crea la administración; el humano, su cuenta.
pub fn heroe_en(n: &mut Nucleo, cuenta: &str, campamento: u32, controlador: Controlador) -> u64 {
    let actor = if controlador == Controlador::Bot { "admin" } else { cuenta };
    ok(n, actor, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
}

/// Un mercenario del motor ofrecido en el tablón del campamento `campamento`, el que nace al llegar a él el jugador humano `cuenta` (que queda ahí, como cualquier héroe). Devuelve su id.
pub fn mercenario_ofrecido(n: &mut Nucleo, cuenta: &str, campamento: u32) -> u64 {
    let antes: Vec<u64> = n.estado().contratos.ofertas.keys().copied().collect();
    heroe_en(n, cuenta, campamento, Controlador::Humano);
    let nuevos: Vec<u64> = n.estado().contratos.ofertas.iter().filter(|(h, o)| o.campamento == campamento && !antes.contains(h)).map(|(&h, _)| h).collect();
    assert_eq!(nuevos.len(), 1, "al llegar un humano nace un mercenario (¿`porJugadorHumano` de las reglas?): {nuevos:?}");
    nuevos[0]
}

/// Lo que cobra hoy el tablón por contratar a `mercenario`, ofrecido en el campamento `campamento` (oro en milésimas): `plazo` son los días de un temporal, o `None` el permanente. Lo que vale su
/// equipo propio, y con él su tarifa, depende de la clase con la que nace.
pub fn tarifa(n: &Nucleo, campamento: u32, mercenario: u64, plazo: Option<u8>) -> Mil {
    let Some((_, _, Cuerpo::CampamentoMercenarios(c))) = propios::proyectar(n, Espectador::Admin, Clase::Campamento, u64::from(campamento)).existen.into_iter().next() else { panic!("se esperaba el campamento") };
    let oferta = c.tablon.iter().find(|o| o.heroe_id == ids::heroe(mercenario)).expect("el mercenario está en el tablón");
    oferta.tarifas.iter().find(|t| t.plazo_dias == plazo.map(u32::from)).expect("la tarifa de ese plazo").oro
}

/// Un héroe de la cuenta `cuenta` y la Facción `faccion` que sale del campamento `campamento` con `oro` en el carro de su columna, que queda a la puerta: puede firmar allí.
/// Reside en el campamento. Si la Facción no tenía ciudadanos, es su Rey (el primer ciudadano de una Facción vacía lo es); si no, un ciudadano sin cargo.
pub fn firmante(n: &mut Nucleo, cuenta: &str, faccion: u32, campamento: u32, oro: Mil, controlador: Controlador) -> u64 {
    let heroe = heroe_en(n, cuenta, campamento, controlador);
    ok(n, "admin", Comando::FijarFaccionDeHeroe { heroe, faccion: Some(faccion) });
    ok(n, "admin", Comando::DarAlmacenPersonal { heroe, recurso: Recurso::Oro, cantidad: oro });
    salir_con_oro(n, cuenta, heroe, campamento, oro);
    heroe
}

/// El héroe, residente de `campamento` y dentro, sale con `oro` del almacén personal en el carro: su columna queda a la puerta.
pub fn salir_con_oro(n: &mut Nucleo, cuenta: &str, heroe: u64, campamento: u32, oro: Mil) {
    ok(n, cuenta, Comando::SalirDelCampamento { campamento, heroe, escuadras: vec![], carga: vec![(Recurso::Oro, oro)], politica: Politica::Rechazar, caravana_fundacion: None });
}

/// Hace a `designado` titular de `cargo` en `plaza`: la administración lo muda antes a ella (hay que residir, Q4) y `quien`, con la cuenta `cuenta`, lo designa. Al Gobernador lo designa el Rey de
/// la Facción dueña; a los demás, el Gobernador dentro de su plaza.
pub fn con_cargo(n: &mut Nucleo, cuenta: &str, quien: u64, plaza: u64, cargo: Cargo, designado: u64) {
    ok(n, "admin", Comando::FijarResidencia { heroe: designado, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    ok(n, cuenta, Comando::AsignarCargoLocal { heroe: quien, asentamiento: plaza, cargo, designado });
}

/// `heroe` pasa a residir en la plaza `plaza` (la administración lo muda): el Rey y el Embajador firman los contratos por la plaza donde residen (Mercenarios_Por_Contrato §2).
pub fn residir_en(n: &mut Nucleo, heroe: u64, plaza: u64) {
    ok(n, "admin", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
}

/// La orden de contratar de `heroe` (que la da su cuenta): devuelve la respuesta tal cual, para comprobar el código o la aceptación.
pub fn contratar(n: &mut Nucleo, heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>) -> Respuesta {
    let cuenta = n.heroe(heroe).expect("el firmante existe").cuenta.clone();
    dar(n, &cuenta, Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con: None })
}

/// `heroe` (que la da su cuenta) manda a `mercenario` guardar la plaza de su Facción: una orden que no es «Contigo», para que no se una a su columna.
pub fn guardar_la_plaza(n: &mut Nucleo, heroe: u64, mercenario: u64) {
    let cuenta = n.heroe(heroe).expect("quien ordena existe").cuenta.clone();
    let faccion = n.heroe(heroe).and_then(|h| h.faccion).expect("quien ordena tiene Facción");
    let plaza = n.estado().asentamientos.values().find(|a| a.faccion == faccion).expect("la Facción tiene plaza").id;
    ok(n, &cuenta, Comando::OrdenarMercenario { heroe, mercenarios: vec![mercenario], tipo: mercenarios::TipoOrden::Guardar, objetivo: mercenarios::Objetivo::Plaza(plaza) });
}

thread_local! {
    static MOTOR_LIBRE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A partir de aquí, en este hilo (una prueba), el motor lleva al mercenario recién contratado a donde le toca, sin que [`recoger`] lo devuelva a su campamento: para las pruebas que miran
/// justo esa conducta.
pub fn motor_libre() {
    MOTOR_LIBRE.set(true);
}

/// Al firmarse un contrato el motor cita al mercenario y éste sale solo del campamento a cumplir su orden (o se une a la columna que acompaña). Para que una prueba lo encuentre donde estaba
/// (dentro, con su tropa), la administración lo separa de esa columna y lo vuelve a meter en el campamento 0 (el de todas estas pruebas) en el mismo instante, a la puerta. Mientras no
/// pase el tiempo, el motor no lo saca otra vez.
pub fn recoger(n: &mut Nucleo, mercenario: u64) {
    if MOTOR_LIBRE.get() {
        return;
    }
    n.avanzar_hasta(n.ahora());
    // Quien acompaña a una columna se une a ella al instante, y si lo separan vuelve: ése se queda donde el motor lo pone.
    if contrato(n, mercenario).and_then(|c| c.orden).is_some_and(|o| o.tipo == mercenarios::TipoOrden::Unirse) {
        return;
    }
    let Some(columna) = n.estado().ejercito_de_heroe(mercenario) else { return };
    if n.ejercito(columna).is_some_and(|e| e.columna.participantes.len() > 1) {
        ok(n, "admin", Comando::SepararseDelEjercito { heroe: mercenario });
    }
    ok(n, "admin", Comando::EntrarEnCampamento { campamento: 0, heroe: mercenario });
}

/// Como [`contratar`], pero exige que se rechace sin dejar rastro y devuelve el código.
pub fn contratar_rechazado(n: &mut Nucleo, heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>) -> &'static str {
    let cuenta = n.heroe(heroe).expect("el firmante existe").cuenta.clone();
    rechazo(n, &cuenta, Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con: None })
}

/// El contrato vigente del mercenario, si lo tiene.
pub fn contrato(n: &Nucleo, mercenario: u64) -> Option<Contrato> {
    n.estado().contratos.contratos.get(&mercenario).cloned()
}

/// Deja que el motor devuelva a `heroe` a su campamento y lo ofrezca de nuevo (al acabar un contrato lo hace solo): avanza el reloj lo justo, hasta seis horas, y exige que esté en el tablón.
pub fn espera_a_que_se_ofrezca(n: &mut Nucleo, heroe: u64) {
    let tope = n.ahora() + 6 * 60 * base::MS_POR_MINUTO;
    n.avanzar_hasta(n.ahora());
    while !ofrecido(n, heroe) && n.ahora() < tope {
        n.avanzar_hasta(n.ahora() + base::MS_POR_MINUTO);
    }
    assert!(ofrecido(n, heroe), "el motor lo ofrece de nuevo");
}

/// ¿Está el héroe en un tablón?
pub fn ofrecido(n: &Nucleo, heroe: u64) -> bool {
    n.estado().contratos.ofertas.contains_key(&heroe)
}

/// El oro que lleva el carro de la columna del héroe (en milésimas).
pub fn oro_del_carro(n: &Nucleo, heroe: u64) -> Mil {
    let columna = n.estado().ejercito_de_heroe(heroe).expect("el héroe va en una columna");
    n.ejercito(columna).expect("la columna existe").columna.carga.get(&Recurso::Oro).copied().unwrap_or(0)
}

/// El oro del almacén personal del héroe (en milésimas).
pub fn oro_personal(n: &Nucleo, heroe: u64) -> Mil {
    n.heroe(heroe).expect("el héroe existe").almacen_personal.get(&Recurso::Oro).copied().unwrap_or(0)
}

/// Los hechos de ese código que ha dado el núcleo desde el principio (en uno recuperado de una foto, [`retocado`], desde la foto), en orden.
pub fn hechos(n: &Nucleo, codigo: &str) -> Vec<EventoNucleo> {
    let desde = (0..=n.version()).find(|&v| n.cambios_desde(v).is_some()).expect("el registro de cambios llega a la versión de ahora");
    // Lleno, el registro ya tiró versiones por la retención y se contaría de menos sin avisar (revisión del motor, 2026-11-29, hallazgo 86).
    assert!(n.version() - desde < nucleo::Ajustes::default().retencion_cambios as u64, "el registro de cambios ya recortó versiones: se contaría de menos");
    n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
}

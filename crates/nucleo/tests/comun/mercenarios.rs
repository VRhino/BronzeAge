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

pub const ORO: Mil = 500_000;

pub fn nucleo(m: &M) -> Nucleo {
    nucleo_con(m, |_| {})
}

pub fn nucleo_con(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    nucleo_con_semilla(m, SEMILLA, ajustar)
}

pub fn nucleo_con_semilla(m: &M, semilla: u64, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = con_llegadas(reglas_sin_estorbos());
    Arc::make_mut(&mut reglas.economia.contratos).leva_propia.clear();
    ajustar(&mut reglas);
    Nucleo::nuevo(Arranque { semilla, ..arranque(m, reglas) })
}

pub fn nucleo_con_leva(m: &M) -> Nucleo {
    Nucleo::nuevo(arranque(m, con_llegadas(reglas_sin_estorbos())))
}

pub fn nucleo_con_aparicion(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = reglas_sin_estorbos();
    ajustar(&mut reglas);
    Nucleo::nuevo(arranque(m, reglas))
}

fn con_llegadas(mut reglas: Reglas) -> Reglas {
    let a = &mut Arc::make_mut(&mut reglas.economia.contratos).aparicion;
    (a.minimo, a.por_humano) = (0, 1);
    reglas
}

fn reglas_sin_estorbos() -> Reglas {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    super::con_liderazgo_de_tope(reglas)
}

const SEMILLA: u64 = 48;

fn arranque(m: &M, reglas: Reglas) -> Arranque {
    Arranque { reglas, ajustes: Ajustes::default(), semilla: SEMILLA, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

pub fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut Estado)) -> (Nucleo, TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(Arranque { semilla: n.estado().semilla, ..arranque(m, reglas) }, dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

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

pub fn ok(n: &mut Nucleo, actor: &str, c: Comando) -> Respuesta {
    let d = format!("{c:?}");
    let r = dar(n, actor, c);
    assert!(r.aceptada(), "{d} {r:?}");
    r
}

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

pub fn sin_cambios(n: &mut Nucleo, actor: &str, c: Comando) {
    n.avanzar_hasta(n.ahora());
    let antes = (n.version(), n.hash_estado());
    let r = dar(n, actor, c);
    assert_eq!(r.resultado, Resultado::SinCambios, "{r:?}");
    assert_eq!((n.version(), n.hash_estado()), antes);
}

pub fn heroe_en(n: &mut Nucleo, cuenta: &str, campamento: u32, controlador: Controlador) -> u64 {
    let actor = if controlador == Controlador::Bot { "admin" } else { cuenta };
    ok(n, actor, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
}

pub fn mercenario_ofrecido(n: &mut Nucleo, cuenta: &str, campamento: u32) -> u64 {
    let antes: Vec<u64> = n.estado().contratos.ofertas.keys().copied().collect();
    heroe_en(n, cuenta, campamento, Controlador::Humano);
    let nuevos: Vec<u64> = n.estado().contratos.ofertas.iter().filter(|(h, o)| o.campamento == campamento && !antes.contains(h)).map(|(&h, _)| h).collect();
    assert_eq!(nuevos.len(), 1, "al llegar un humano nace un mercenario (¿`porJugadorHumano` de las reglas?): {nuevos:?}");
    nuevos[0]
}

pub fn tarifa(n: &Nucleo, campamento: u32, mercenario: u64, plazo: Option<u8>) -> Mil {
    let Some((_, _, Cuerpo::CampamentoMercenarios(c))) = propios::proyectar(n, Espectador::Admin, Clase::Campamento, u64::from(campamento)).existen.into_iter().next() else { panic!("se esperaba el campamento") };
    let oferta = c.tablon.iter().find(|o| o.heroe_id == ids::heroe(mercenario)).expect("el mercenario está en el tablón");
    oferta.tarifas.iter().find(|t| t.plazo_dias == plazo.map(u32::from)).expect("la tarifa de ese plazo").oro
}

pub fn firmante(n: &mut Nucleo, cuenta: &str, faccion: u32, campamento: u32, oro: Mil, controlador: Controlador) -> u64 {
    let heroe = heroe_en(n, cuenta, campamento, controlador);
    ok(n, "admin", Comando::FijarFaccionDeHeroe { heroe, faccion: Some(faccion) });
    ok(n, "admin", Comando::DarAlmacenPersonal { heroe, recurso: Recurso::Oro, cantidad: oro });
    salir_con_oro(n, cuenta, heroe, campamento, oro);
    heroe
}

pub fn salir_con_oro(n: &mut Nucleo, cuenta: &str, heroe: u64, campamento: u32, oro: Mil) {
    ok(n, cuenta, Comando::SalirDelCampamento { campamento, heroe, escuadras: vec![], carga: vec![(Recurso::Oro, oro)], politica: Politica::Rechazar, caravana_fundacion: None });
}

pub fn con_cargo(n: &mut Nucleo, cuenta: &str, quien: u64, plaza: u64, cargo: Cargo, designado: u64) {
    ok(n, "admin", Comando::FijarResidencia { heroe: designado, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    ok(n, cuenta, Comando::AsignarCargoLocal { heroe: quien, asentamiento: plaza, cargo, designado });
}

pub fn residir_en(n: &mut Nucleo, heroe: u64, plaza: u64) {
    ok(n, "admin", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
}

pub fn contratar(n: &mut Nucleo, heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>) -> Respuesta {
    let cuenta = n.heroe(heroe).expect("el firmante existe").cuenta.clone();
    dar(n, &cuenta, Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con: None })
}

pub fn guardar_la_plaza(n: &mut Nucleo, heroe: u64, mercenario: u64) {
    let cuenta = n.heroe(heroe).expect("quien ordena existe").cuenta.clone();
    let faccion = n.heroe(heroe).and_then(|h| h.faccion).expect("quien ordena tiene Facción");
    let plaza = n.estado().asentamientos.values().find(|a| a.faccion == faccion).expect("la Facción tiene plaza").id;
    ok(n, &cuenta, Comando::OrdenarMercenario { heroe, mercenarios: vec![mercenario], tipo: mercenarios::TipoOrden::Guardar, objetivo: mercenarios::Objetivo::Plaza(plaza) });
}

thread_local! {
    static MOTOR_LIBRE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn motor_libre() {
    MOTOR_LIBRE.set(true);
}

pub fn recoger(n: &mut Nucleo, mercenario: u64) {
    if MOTOR_LIBRE.get() {
        return;
    }
    n.avanzar_hasta(n.ahora());
    if contrato(n, mercenario).and_then(|c| c.orden).is_some_and(|o| o.tipo == mercenarios::TipoOrden::Unirse) {
        return;
    }
    let Some(columna) = n.estado().ejercito_de_heroe(mercenario) else { return };
    if n.ejercito(columna).is_some_and(|e| e.columna.participantes.len() > 1) {
        ok(n, "admin", Comando::SepararseDelEjercito { heroe: mercenario });
    }
    ok(n, "admin", Comando::EntrarEnCampamento { campamento: 0, heroe: mercenario });
}

pub fn contratar_rechazado(n: &mut Nucleo, heroe: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>, residencia: Option<u64>) -> &'static str {
    let cuenta = n.heroe(heroe).expect("el firmante existe").cuenta.clone();
    rechazo(n, &cuenta, Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con: None })
}

pub fn contrato(n: &Nucleo, mercenario: u64) -> Option<Contrato> {
    n.estado().contratos.contratos.get(&mercenario).cloned()
}

pub fn espera_a_que_se_ofrezca(n: &mut Nucleo, heroe: u64) {
    let tope = n.ahora() + 6 * 60 * base::MS_POR_MINUTO;
    n.avanzar_hasta(n.ahora());
    while !ofrecido(n, heroe) && n.ahora() < tope {
        n.avanzar_hasta(n.ahora() + base::MS_POR_MINUTO);
    }
    assert!(ofrecido(n, heroe), "el motor lo ofrece de nuevo");
}

pub fn ofrecido(n: &Nucleo, heroe: u64) -> bool {
    n.estado().contratos.ofertas.contains_key(&heroe)
}

pub fn oro_del_carro(n: &Nucleo, heroe: u64) -> Mil {
    let columna = n.estado().ejercito_de_heroe(heroe).expect("el héroe va en una columna");
    n.ejercito(columna).expect("la columna existe").columna.carga.get(&Recurso::Oro).copied().unwrap_or(0)
}

pub fn oro_personal(n: &Nucleo, heroe: u64) -> Mil {
    n.heroe(heroe).expect("el héroe existe").almacen_personal.get(&Recurso::Oro).copied().unwrap_or(0)
}

pub fn hechos(n: &Nucleo, codigo: &str) -> Vec<EventoNucleo> {
    let desde = (0..=n.version()).find(|&v| n.cambios_desde(v).is_some()).expect("el registro de cambios llega a la versión de ahora");
    assert!(n.version() - desde < nucleo::Ajustes::default().retencion_cambios as u64, "el registro de cambios ya recortó versiones: se contaría de menos");
    n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
}

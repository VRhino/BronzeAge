mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::orden::Fiesta;
use asentamiento::poblacion::PoliticaAlimentaria;
use asentamiento::{Cargo, Recurso};
use comun::real::{fundar, sitio_rico, M};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Detalle, ErrorFormato, Estado, Nucleo, Peticion, Reglas, Relacion, Respuesta, Resultado};
use politica::{Grupo, Grupos};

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

fn arranque(m: &M) -> Arranque {
    let mut reglas = Reglas::default();
    let b = &mut std::sync::Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    Arranque { reglas, ajustes: Ajustes::default(), semilla: 5, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

struct E {
    n: Nucleo,
    plaza: u64,
    rey: u64,
    ana: u64,
    bea: u64,
    eli: u64,
    cai: u64,
    dan: u64,
    cuenta: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = Nucleo::nuevo(arranque(m));
        let p = sitio_rico(&n, &m.0, 0, 1);
        let plaza = fundar(&mut n, "rey", 1, p);
        let rey = n.faccion(1).and_then(|f| f.rey).expect("F1 tiene Rey");
        let mut e = E { n, plaza, rey, ana: 0, bea: 0, eli: 0, cai: 0, dan: 0, cuenta: 0 };
        e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        for r in [Recurso::Madera, Recurso::Piedra, Recurso::Oro, Recurso::Trigo] {
            e.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 300_000 });
        }
        e.ana = e.residente_dentro("ana");
        e.bea = e.residente_dentro("bea");
        e.eli = e.residente_dentro("eli");
        e.cai = e.heroe("cai", Some(1));
        e.dan = e.heroe("dan", Some(2));
        e
    }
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
    fn no(&mut self, actor: &str, c: Comando) -> &'static str {
        let r = self.ord(actor, c);
        codigo(&r)
    }
    fn heroe(&mut self, cuenta: &str, faccion: Option<u32>) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        if faccion.is_some() {
            self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion });
        }
        h
    }
    fn residente_dentro(&mut self, cuenta: &str) -> u64 {
        let h = self.heroe(cuenta, Some(1));
        let plaza = self.plaza as u32;
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza) });
        h
    }
    fn titular(&self, c: Cargo) -> Option<u64> {
        self.n.estado().asentamientos[&self.plaza].cargos.titular(c)
    }
    fn asignar(&mut self, actor: &str, heroe: u64, cargo: Cargo, designado: u64) -> Respuesta {
        let plaza = self.plaza;
        self.ord(actor, Comando::AsignarCargoLocal { heroe, asentamiento: plaza, cargo, designado })
    }
    fn hechos(&self, codigo: &str) -> Vec<nucleo::EventoNucleo> {
        self.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }
    fn ubicacion(&self, h: u64) -> Ubicacion {
        self.n.heroe(h).unwrap().heroe.presencia.ubicacion
    }
    fn salir(&mut self, cuenta: &str, h: u64) {
        let plaza = self.plaza;
        self.ok(cuenta, Comando::SalirAlMundo { asentamiento: plaza, heroe: h, escuadras: vec![], carga: vec![] });
    }
    fn entrar(&mut self, cuenta: &str, h: u64) {
        let plaza = self.plaza;
        self.ok(cuenta, Comando::EntrarEnAsentamiento { asentamiento: plaza, heroe: h });
    }
}

#[test]
fn al_gobernador_lo_nombra_el_rey_sin_estar_presente_y_a_los_demas_el_gobernador_dentro_y_solo_a_quien_reside() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli, cai, dan) = (e.rey, e.ana, e.bea, e.eli, e.cai, e.dan);
    assert_eq!(e.titular(Cargo::Gobernador), Some(rey), "quien funda es su Gobernador de oficio");
    let h = e.hechos("cargo.local_asignado");
    assert_eq!((h.len(), h[0].dato("heroe"), h[0].asentamientos.clone()), (1, Some(rey as i64), vec![e.plaza]));
    assert_eq!(e.ubicacion(rey), Ubicacion::Asentamiento(e.plaza as u32), "el Rey entró al fundar");
    e.salir("rey", rey);
    assert!(matches!(e.ubicacion(rey), Ubicacion::Columna(_)), "el Rey está fuera, en su columna");
    e.ok("admin", Comando::FijarResidencia { heroe: rey, residencia: Some(Residencia::Campamento(0)) });
    assert!(Cargo::Gobernador as usize == 0 && e.titular(Cargo::Gobernador).is_none(), "sin residir no hay cargo");

    assert_eq!(codigo(&e.asignar("ana", ana, Cargo::Gobernador, ana)), rechazos::NO_AUTORIZADO, "una residente sin cargo no se nombra Gobernadora");
    assert_eq!(codigo(&e.asignar("rey", rey, Cargo::Tesorero, ana)), rechazos::NO_AUTORIZADO, "el Rey no designa a los otros cuatro");
    assert_eq!(codigo(&e.asignar("ana", rey, Cargo::Gobernador, ana)), rechazos::NO_AUTORIZADO, "nadie actúa a nombre de otro");
    assert_eq!(codigo(&e.asignar("rey", rey, Cargo::Gobernador, cai)), rechazos::CARGO_NO_RESIDE, "cai es de F1 pero reside en un campamento");
    assert_eq!(codigo(&e.asignar("rey", rey, Cargo::Gobernador, dan)), rechazos::CARGO_NO_CIUDADANO);
    assert_eq!(codigo(&e.asignar("rey", rey, Cargo::Gobernador, 9_999)), rechazos::HEROE_DESCONOCIDO);
    assert_eq!(codigo(&e.asignar("admin", rey, Cargo::Tesorero, bea)), rechazos::CARGO_SIN_GOBERNADOR, "sin Gobernador no hay Tesorero, tampoco por la administración");
    assert!(e.titular(Cargo::Gobernador).is_none(), "un rechazo no deja rastro");

    let v = e.n.version();
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert_eq!((e.titular(Cargo::Gobernador), e.n.version()), (Some(ana), v + 1));
    assert_eq!(e.asignar("rey", rey, Cargo::Gobernador, ana).resultado, Resultado::SinCambios);
    let h = e.hechos("cargo.local_asignado");
    assert_eq!((h.len(), h[1].dato("heroe"), h[1].dato("asentamiento"), h[1].asentamientos.clone()), (2, Some(ana as i64), Some(e.plaza as i64), vec![e.plaza]));
    assert!(h[1].valores.iter().any(|(k, v)| *k == "cargo" && *v == nucleo::Dato::Texto("gobernador".into())));

    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert!(e.asignar("ana", ana, Cargo::General, ana).aceptada());
    assert_eq!(codigo(&e.asignar("bea", bea, Cargo::MaestroObras, eli)), rechazos::NO_AUTORIZADO, "el Tesorero no designa");
    e.salir("ana", ana);
    assert_eq!(codigo(&e.asignar("ana", ana, Cargo::MaestroObras, eli)), rechazos::NO_AUTORIZADO, "una Gobernadora de campaña no designa desde el camino");
    assert_eq!(e.titular(Cargo::Gobernador), Some(ana), "pero sigue siéndolo");
    e.entrar("ana", ana);
    assert!(e.asignar("ana", ana, Cargo::MaestroObras, eli).aceptada());
    assert!(e.asignar("rey", rey, Cargo::Gobernador, bea).aceptada());
    assert_eq!((e.titular(Cargo::Gobernador), e.titular(Cargo::General)), (Some(bea), Some(ana)));
    use nucleo::proyeccion::{ids, interior, propios};
    let ficha = propios::proyectar(&e.n, propios::Espectador::Heroe(Some(rey)), nucleo::Clase::Asentamiento, e.plaza).existen.remove(0).2;
    let contrato::v1::entidad::Cuerpo::Asentamiento(ficha) = ficha else { panic!("la ficha de la plaza") };
    let cargos = ficha.cargos.expect("la ficha lleva los cargos");
    assert_eq!((cargos.gobernador_id, cargos.tesorero_id, cargos.maestro_obras_id, cargos.general_id), (Some(ids::heroe(bea)), Some(ids::heroe(bea)), Some(ids::heroe(eli)), Some(ids::heroe(ana))));
    assert_eq!(interior::asentamiento(&e.n, e.plaza).and_then(|p| p.cargos), Some(contrato::v1::Cargos { gobernador_id: Some(ids::heroe(bea)), tesorero_id: Some(ids::heroe(bea)), maestro_obras_id: Some(ids::heroe(eli)), general_id: Some(ids::heroe(ana)), maestro_caravanas_id: None }));
}

#[test]
fn el_cargo_se_vacia_al_dejar_de_residir_o_de_ser_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli) = (e.rey, e.ana, e.bea, e.eli);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroObras, eli).aceptada());
    e.ok("bea", Comando::DejarResidencia { heroe: bea });
    assert_eq!(e.titular(Cargo::Tesorero), None);
    e.ok("admin", Comando::FijarResidencia { heroe: eli, residencia: Some(Residencia::Campamento(0)) });
    assert_eq!(e.titular(Cargo::MaestroObras), None);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: None });
    assert_eq!((e.titular(Cargo::Gobernador), e.n.heroe(ana).unwrap().heroe.residencia), (None, Some(Residencia::Asentamiento(e.plaza as u32))));
}

#[test]
fn la_matriz_pide_el_titular_del_cargo_que_resida_y_este_dentro() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli, plaza) = (e.rey, e.ana, e.bea, e.eli, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroObras, eli).aceptada());
    let obra = Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Vivienda };

    assert_eq!(e.no("bea", obra.clone()), rechazos::NO_AUTORIZADO, "el Tesorero no construye");
    assert_eq!(e.no("rey", obra.clone()), rechazos::NO_AUTORIZADO, "el Rey sin cargo y fuera, tampoco");
    assert_eq!(e.no("dan", obra.clone()), rechazos::NO_AUTORIZADO);
    e.ok("eli", obra.clone());
    e.ok("ana", obra.clone());
    e.ok("ana", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: false });
    assert_eq!(e.no("bea", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true }), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("ana", Comando::CalibrarReserva { asentamiento: plaza, recurso: Recurso::Trigo, valor: 50_000 }), rechazos::NO_AUTORIZADO);
    e.ok("bea", Comando::CalibrarReserva { asentamiento: plaza, recurso: Recurso::Trigo, valor: 50_000 });
    e.ok("bea", Comando::AlternarReabastecerAliados { asentamiento: plaza, permitido: true });
    assert_eq!(e.no("eli", Comando::SolicitarAscenso { asentamiento: plaza }), rechazos::NO_AUTORIZADO);
    assert_ne!(e.no("ana", Comando::SolicitarAscenso { asentamiento: plaza }), rechazos::NO_AUTORIZADO, "la Gobernadora lo pide (y lo rechaza la economía)");
    assert_eq!(e.no("bea", Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() }), rechazos::NO_AUTORIZADO, "decide solo el Gobernador");
    e.ok("ana", Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() });
    assert_eq!(e.no("bea", Comando::ComprometerRecinto { asentamiento: plaza, cargo: Cargo::Tesorero, nivel: 1 }), rechazos::MURALLAS_SIN_CARGO, "es el Tesorero, pero el Tesorero no encarga murallas");
    assert_ne!(e.no("bea", Comando::CrearCaravana { asentamiento: plaza }), rechazos::NO_AUTORIZADO, "residente dentro: lo que falte es el Mercado");
    assert_eq!(e.no("cai", Comando::CrearCaravana { asentamiento: plaza }), rechazos::NO_AUTORIZADO, "de la Facción pero sin residir");
    e.salir("ana", ana);
    assert_eq!(e.no("ana", obra.clone()), rechazos::NO_AUTORIZADO);
    e.ok("admin", obra);
}

#[test]
fn la_politica_alimentaria_la_eligen_el_gobernador_o_el_tesorero_con_enfriamiento_de_24_horas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli, plaza) = (e.rey, e.ana, e.bea, e.eli, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroObras, eli).aceptada());
    let elegir = |politica| Comando::ElegirPoliticaAlimentaria { asentamiento: plaza, politica };
    assert_eq!(e.no("eli", elegir(PoliticaAlimentaria::Austeridad)), rechazos::NO_AUTORIZADO, "el Maestro de Obras no");
    assert_eq!(e.n.economia(plaza).unwrap().politica_alimentaria, PoliticaAlimentaria::Normal);
    assert_eq!(e.ord("ana", elegir(PoliticaAlimentaria::Normal)).resultado, Resultado::SinCambios, "la misma: sin cambio y sin plazo");
    e.ok("ana", elegir(PoliticaAlimentaria::Austeridad));
    let t0 = e.n.ahora();
    let eco = e.n.economia(plaza).unwrap();
    assert_eq!((eco.politica_alimentaria, eco.politica_alimentaria_cambiada_en), (PoliticaAlimentaria::Austeridad, Some(t0)));

    let libre = t0 + 1440 * 60_000;
    e.n.avanzar_hasta(libre - 60_000);
    let r = e.ord("bea", elegir(PoliticaAlimentaria::Racionamiento));
    assert!(matches!(&r.resultado, Resultado::Rechazada { codigo: rechazos::POLITICA_ALIMENTARIA_EN_ENFRIAMIENTO, detalle: Some(Detalle::DisponibleEn { instante }), .. } if *instante == libre), "{r:?}");
    assert_eq!(e.n.economia(plaza).unwrap().politica_alimentaria, PoliticaAlimentaria::Austeridad);
    e.n.avanzar_hasta(libre);
    e.ok("bea", elegir(PoliticaAlimentaria::Racionamiento));
    assert_eq!(e.n.economia(plaza).unwrap().politica_alimentaria, PoliticaAlimentaria::Racionamiento);
}

#[test]
fn las_fiestas_las_celebra_el_gobernador_o_el_tesorero_cobran_de_una_vez_y_su_factor_sale_en_el_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli, plaza) = (e.rey, e.ana, e.bea, e.eli, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroObras, eli).aceptada());
    let fiesta = |f| Comando::CelebrarFiesta { asentamiento: plaza, fiesta: f };
    assert_eq!(e.no("eli", fiesta(Fiesta::Banquete)), rechazos::NO_AUTORIZADO, "el Maestro de Obras no");
    let oro0 = e.n.economia(plaza).unwrap().almacen.cantidad(Recurso::Oro);
    assert_eq!(e.no("bea", fiesta(Fiesta::Banquete)), rechazos::FIESTA_SIN_BIENES);
    assert_eq!(e.n.economia(plaza).unwrap().almacen.cantidad(Recurso::Oro), oro0);
    for r in [Recurso::Carne, Recurso::Pan] {
        e.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 300_000 });
    }
    assert_eq!(e.no("bea", fiesta(Fiesta::Festival)), rechazos::FIESTA_NIVEL_INSUFICIENTE, "el festival, desde la plaza 3");
    let eco = e.n.economia(plaza).unwrap();
    let (habitantes, antes) = (eco.poblacion.total(), [Recurso::Oro, Recurso::Carne, Recurso::Pan].map(|r| eco.almacen.cantidad(r)));
    let t = e.n.ahora();
    e.ok("bea", fiesta(Fiesta::Banquete));
    let eco = e.n.economia(plaza).unwrap();
    let pagado: Vec<i64> = [Recurso::Oro, Recurso::Carne, Recurso::Pan].iter().zip(antes).map(|(&r, a)| a - eco.almacen.cantidad(r)).collect();
    let arriba = |milesimas: i64| (habitantes * milesimas + 999) / 1_000 * 1_000;
    assert_eq!(pagado, vec![arriba(250), arriba(50), arriba(50)]);
    assert_eq!(eco.ultima_fiesta, Some((Fiesta::Banquete, t)));
    assert_eq!(e.no("ana", fiesta(Fiesta::Banquete)), rechazos::FIESTA_EN_CURSO);
    e.n.avanzar_hasta(t + 60_000);
    let eco = e.n.economia(plaza).unwrap();
    assert!(eco.orden.calculo.factores.contains(&("fiesta".to_string(), 10_000)), "{:?}", eco.orden.calculo.factores);
    assert!(eco.orden.efectivo <= 30_100, "el orden no salta: {}", eco.orden.efectivo);
    let dentro = nucleo::proyeccion::interior::asentamiento(&e.n, plaza).unwrap();
    assert_eq!(dentro.fiesta.clone().map(|f| (f.id, f.hasta_ms)), Some(("banquete".to_string(), t + 24 * 3_600_000)));
    assert_eq!(dentro.fiesta_descanso_hasta_ms, Some(t + 72 * 3_600_000));
    assert_eq!(nucleo::proyeccion::propios::solo_lo_propio(&dentro).fiesta_descanso_hasta_ms, dentro.fiesta_descanso_hasta_ms);
    let (bytes, reglas) = (e.n.estado().serializar(), e.n.estado().reglas.clone());
    let vuelta = Estado::deserializar(&bytes, &reglas, &e.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.asentamientos[&plaza].economia.ultima_fiesta, Some((Fiesta::Banquete, t)));
    assert_eq!((vuelta.serializar(), vuelta.hash()), (bytes, e.n.hash_estado()));
}

#[test]
fn el_mercado_y_la_flota_se_mandan_tambien_con_la_columna_a_la_puerta_y_las_obras_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, plaza) = (e.rey, e.ana, e.bea, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    e.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Madera, cantidad: 400_000 });
    e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
    let t = e.n.ahora() + 9 * 3_600_000;
    e.n.avanzar_hasta(t);
    assert!(e.n.economia(plaza).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Mercado && x.activo()), "el Mercado, activo");
    let orden = Comando::ColocarOrdenMercado { asentamiento: plaza, venta: true, recurso: Recurso::Madera, cantidad: 1_000, precio: None, a_cambio: false, duracion: None };
    let obra = Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Vivienda };

    e.salir("bea", bea);
    e.salir("ana", ana);
    assert!(matches!(e.ubicacion(bea), Ubicacion::Columna(_)));
    let id = e.ok("bea", orden.clone()).creadas[0];
    e.ok("ana", Comando::CancelarOrdenMercado { orden: id });
    e.ok("bea", Comando::CrearCaravana { asentamiento: plaza });
    assert_eq!(e.no("ana", obra.clone()), rechazos::NO_AUTORIZADO, "las obras, solo dentro");
    assert_eq!(e.no("eli", Comando::ColocarOrdenMercado { asentamiento: plaza, venta: true, recurso: Recurso::Madera, cantidad: 1_000, precio: None, a_cambio: false, duracion: None }), rechazos::NO_AUTORIZADO, "sin el cargo, ni dentro");
    assert_eq!(e.no("cai", Comando::CrearCaravana { asentamiento: plaza }), rechazos::NO_AUTORIZADO, "de la Facción pero sin residir");

    let radio = e.n.estado().reglas.economia.militar.movimiento.radio_puerta;
    let puerta = e.n.estado().asentamientos[&plaza].posicion;
    let t = e.n.ahora();
    let borde = e.n.radio_en(puerta);
    let lejos = e.n.crear_ejercito(t, "fay", 1, base::Punto { x: puerta.x + borde + 3 * radio, y: puerta.y }, 500, 100_000).unwrap();
    let fay = e.n.ejercito(lejos).unwrap().columna.lider;
    e.ok("admin", Comando::FijarResidencia { heroe: fay, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    let r = e.ord("fay", Comando::CrearCaravana { asentamiento: plaza });
    assert_eq!(codigo(&r), rechazos::NO_AUTORIZADO, "residente, pero lejos");
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("columna a su puerta")), "{r:?}");
    assert_eq!(e.no("fay", orden), rechazos::NO_AUTORIZADO);
}

#[test]
fn la_puerta_por_defecto_cierra_a_neutrales_y_enemigos_la_fija_el_gobernador_o_el_rey_y_solo_el_gobernador_veta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, cai, dan, plaza) = (e.rey, e.ana, e.bea, e.cai, e.dan, e.plaza);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(Relacion::Alianza) });
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 4, relacion: Some(Relacion::Guerra) });
    let (ali, ene, nadie) = (e.heroe("ali", Some(3)), e.heroe("ene", Some(4)), e.heroe("nadie", None));
    let puede = |e: &E| [cai, ali, dan, nadie, ene].map(|h| e.n.puede_entrar_en_plaza(h, plaza));

    assert_eq!(e.n.puerta_cerrada_a(plaza), Some(Grupos::de([Grupo::Neutrales, Grupo::Enemigos])));
    assert_eq!(puede(&e), [true, true, false, false, false]);
    assert!(e.n.estado().asentamientos[&plaza].puerta.admite_aedas(&e.n.estado().reglas.economia.politica));

    let fijar = |heroe: u64, grupos: &[Grupo]| Comando::FijarPuerta { heroe, asentamiento: plaza, cerrada_a: Grupos::de(grupos.iter().copied()) };
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert_eq!(e.no("bea", fijar(bea, &[])), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("dan", fijar(dan, &[])), rechazos::NO_AUTORIZADO);
    assert_eq!(e.ord("rey", fijar(rey, &[Grupo::Neutrales, Grupo::Enemigos])).resultado, Resultado::SinCambios, "es la de por defecto");
    e.ok("rey", fijar(rey, &[]));
    assert_eq!(puede(&e), [true; 5], "abierta a todos");
    for h in [dan, ali, cai] {
        e.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    }
    e.ok("ana", fijar(ana, &[Grupo::Neutrales, Grupo::Aedas]));
    assert_eq!(puede(&e), [true, true, false, false, true]);
    assert!(!e.n.estado().asentamientos[&plaza].puerta.admite_aedas(&e.n.estado().reglas.economia.politica));
    assert!(matches!(e.ubicacion(dan), Ubicacion::Columna(_)), "el neutral sale");
    assert_eq!((e.ubicacion(ali), e.ubicacion(cai)), (Ubicacion::Asentamiento(plaza as u32), Ubicacion::Asentamiento(plaza as u32)));
    let fijadas = e.hechos("asentamiento.puerta_fijada");
    assert_eq!(fijadas.len(), 2);
    assert!(fijadas[1].valores.iter().any(|(k, v)| *k == "cerrada_a" && *v == nucleo::Dato::Lista(vec![nucleo::Dato::Texto("neutrales".into()), nucleo::Dato::Texto("aedas".into())])));

    let vetar = |heroe: u64, vetado: u64, si: bool| Comando::VetarJugador { heroe, asentamiento: plaza, vetado, vetar: si };
    assert_eq!(e.no("rey", vetar(rey, cai, true)), rechazos::NO_AUTORIZADO, "el Rey fija la puerta pero no veta");
    assert_eq!(e.no("ana", vetar(ana, bea, true)), rechazos::PUERTA_RESIDENTE);
    assert_eq!(e.no("ana", vetar(ana, 9_999, true)), rechazos::HEROE_DESCONOCIDO);
    e.ok("ana", vetar(ana, cai, true));
    assert_eq!(e.ord("ana", vetar(ana, cai, true)).resultado, Resultado::SinCambios);
    assert!(!e.n.puede_entrar_en_plaza(cai, plaza) && matches!(e.ubicacion(cai), Ubicacion::Columna(_)), "vetado: sale, aunque sea de la Facción");
    assert_eq!(e.n.estado().asentamientos[&plaza].puerta.vetados.iter().copied().collect::<Vec<_>>(), vec![cai]);
    let vetos = e.hechos("asentamiento.veto");
    assert_eq!((vetos.len(), vetos[0].dato("heroe"), vetos[0].dato("vetado")), (1, Some(cai as i64), Some(1)));
    e.ok("ana", vetar(ana, cai, false));
    assert!(e.n.puede_entrar_en_plaza(cai, plaza));
}

#[test]
fn un_vetado_no_repone_en_la_plaza_ni_se_muda_a_ella() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, cai, plaza) = (e.rey, e.ana, e.cai, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    e.ok("admin", Comando::ColocarHeroe { heroe: cai, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let antes = e.no("cai", Comando::ReclutarTropa { asentamiento: plaza, heroe: cai, tropa: militar::catalogo::Tropa::MiliciaLanceros });
    e.ok("ana", Comando::VetarJugador { heroe: ana, asentamiento: plaza, vetado: cai, vetar: true });
    let despues = e.no("cai", Comando::ReclutarTropa { asentamiento: plaza, heroe: cai, tropa: militar::catalogo::Tropa::MiliciaLanceros });
    assert_eq!((antes, despues), (rechazos::HEROE_SIN_COLUMNA, rechazos::RECLUTAMIENTO_NO_PUEDES), "el veto cambia el permiso: de reclutar a su columna (y no la trajo) a no poder");
    assert_eq!(e.no("cai", Comando::CambiarResidencia { heroe: cai, asentamiento: plaza }), rechazos::RESIDENCIA_VETADO);
}

#[test]
fn los_cargos_y_la_puerta_viajan_en_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, cai, plaza) = (e.rey, e.ana, e.bea, e.cai, e.plaza);
    let hash0 = e.n.hash_estado();
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    let hash1 = e.n.hash_estado();
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    e.ok("ana", Comando::FijarPuerta { heroe: ana, asentamiento: plaza, cerrada_a: Grupos::de([Grupo::Enemigos]) });
    let hash2 = e.n.hash_estado();
    e.ok("ana", Comando::VetarJugador { heroe: ana, asentamiento: plaza, vetado: cai, vetar: true });
    assert!(hash0 != hash1 && hash1 != hash2 && hash2 != e.n.hash_estado(), "cada pieza mueve el hash");
    let bytes = e.n.estado().serializar();
    assert!(bytes.starts_with(nucleo::FORMATO.as_bytes()));
    let reglas = e.n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&bytes, &reglas, &e.n.estado().mundo_hash).unwrap();
    let a = &vuelta.asentamientos[&plaza];
    assert_eq!((a.cargos.titular(Cargo::Gobernador), a.cargos.titular(Cargo::Tesorero), a.puerta.cerrada_a, a.puerta.vetados.len()), (Some(ana), Some(bea), Some(Grupos::de([Grupo::Enemigos])), 1));
    assert_eq!((vuelta.serializar(), vuelta.hash()), (bytes.clone(), e.n.hash_estado()));
}

#[test]
fn el_maestro_de_caravanas_lo_nombra_el_gobernador_y_no_decide_por_la_ciudad() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli) = (e.rey, e.ana, e.bea, e.eli);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    assert_eq!(codigo(&e.asignar("bea", bea, Cargo::MaestroCaravanas, eli)), rechazos::NO_AUTORIZADO, "el Tesorero no designa");
    assert_eq!(codigo(&e.asignar("rey", rey, Cargo::MaestroCaravanas, eli)), rechazos::NO_AUTORIZADO, "el Rey no designa a los otros cinco");
    assert!(e.asignar("ana", ana, Cargo::MaestroCaravanas, eli).aceptada());
    assert_eq!(e.titular(Cargo::MaestroCaravanas), Some(eli));
    let plaza = e.plaza;
    assert_eq!(e.no("eli", Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() }), rechazos::NO_AUTORIZADO);
}

#[test]
fn el_maestro_de_caravanas_se_vacia_al_dejar_de_residir() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, eli) = (e.rey, e.ana, e.eli);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroCaravanas, eli).aceptada());
    e.ok("eli", Comando::DejarResidencia { heroe: eli });
    assert_eq!(e.titular(Cargo::MaestroCaravanas), None);
}

#[test]
fn el_maestro_de_caravanas_va_en_la_proyeccion_de_los_cargos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, eli) = (e.rey, e.ana, e.eli);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::MaestroCaravanas, eli).aceptada());
    use nucleo::proyeccion::{ids, interior};
    let cargos = interior::asentamiento(&e.n, e.plaza).and_then(|p| p.cargos).expect("el interior lleva los cargos");
    assert_eq!((cargos.maestro_caravanas_id, cargos.gobernador_id), (Some(ids::heroe(eli)), Some(ids::heroe(ana))));
}

#[test]
fn el_maestro_de_caravanas_viaja_en_la_foto_y_solo_se_lee_el_formato_vigente() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, bea, eli, plaza) = (e.rey, e.ana, e.bea, e.eli, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    assert!(e.asignar("ana", ana, Cargo::Tesorero, bea).aceptada());
    let reglas = e.n.estado().reglas.clone();
    let hash = e.n.estado().mundo_hash.clone();
    let vigente = e.n.estado().serializar();
    let con_magia = |magia: &str| [magia.as_bytes(), &vigente[nucleo::FORMATO.len()..]].concat();
    for n in 10..nucleo::FORMATO[3..].parse().unwrap() {
        let magia = format!("BAN{n}");
        assert!(Estado::deserializar(&con_magia(&magia), &reglas, &hash).is_err_and(|ErrorFormato(m)| m.contains(nucleo::FORMATO) && m.contains("ya no se admite")), "{magia}");
    }
    assert!(Estado::deserializar(&con_magia("XXXXX"), &reglas, &hash).is_err_and(|ErrorFormato(m)| m == "no es un estado del núcleo"));

    assert!(e.asignar("ana", ana, Cargo::MaestroCaravanas, eli).aceptada());
    let bytes = e.n.estado().serializar();
    let vuelta = Estado::deserializar(&bytes, &reglas, &hash).unwrap();
    assert_eq!(vuelta.asentamientos[&plaza].cargos.titular(Cargo::MaestroCaravanas), Some(eli));
    assert_eq!(vuelta.asentamientos[&plaza].cargos.titular(Cargo::Tesorero), Some(bea));
    assert_eq!((vuelta.serializar(), vuelta.hash()), (bytes, e.n.hash_estado()));
}

#[test]
fn las_partidas_de_los_nucleos_0_145_y_0_146_se_abren_con_las_reglas_de_hoy_y_ninguna_otra_ajena() {
    let m = con_mundo!();
    let e = E::nuevo(m);
    let (reglas, hash) = (e.n.estado().reglas.clone(), e.n.estado().mundo_hash.clone());
    let mut con_nivel_3 = e.n.estado().clone();
    let suyo = *con_nivel_3.combate.bandidos.keys().next().unwrap();
    let del_anillo = con_nivel_3.combate.bandidos.get_mut(&suyo).unwrap();
    (del_anillo.origen, del_anillo.nivel) = (nucleo::OrigenBandidos::Anillo(0), 3);
    assert_eq!(Estado::deserializar(&con_nivel_3.serializar(), &reglas, &hash).unwrap().combate.bandidos[&suyo].nivel, 1, "los de nivel 3 que ya rodeaban un campamento bajan al 1");
    let (foto, vigente) = (e.n.estado().serializar(), reglas.economia.huella().as_bytes().to_vec());
    let i = foto.windows(vigente.len()).position(|w| w == vigente).unwrap();
    let con_huella = |h: &str| [&foto[..i], h.as_bytes(), &foto[i + vigente.len()..]].concat();
    for anterior in ["04bad5956abeb685e5434f53580bc3cd3e0cd9a364557319e3f8499944d9c7c6", "4e2f0ca38b074656447fe9153a92f766e215a8344a7444e210fdfc37c9675b22"] {
        let abierta = Estado::deserializar(&con_huella(anterior), &reglas, &hash).unwrap();
        assert_eq!(abierta.serializar(), foto, "la foto siguiente ya lleva las reglas de hoy");
    }
    assert!(Estado::deserializar(&con_huella(&"0".repeat(64)), &reglas, &hash).is_err());
}

#[test]
fn sin_gobernador_nadie_decide_por_la_ciudad() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let plaza = e.plaza;
    let decidir = Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() };
    while let Some(h) = e.titular(Cargo::Gobernador) {
        e.ok("admin", Comando::FijarResidencia { heroe: h, residencia: None });
    }
    for quien in ["rey", "ana", "bea", "eli", "cai", "dan"] {
        assert_eq!(e.no(quien, decidir.clone()), rechazos::NO_AUTORIZADO, "{quien}");
    }
}

#[test]
fn la_via_rapida_solo_la_pone_la_administracion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, ana, plaza) = (e.rey, e.ana, e.plaza);
    assert!(e.asignar("rey", rey, Cargo::Gobernador, ana).aceptada());
    let poner = |activa| Comando::FijarViaRapida { asentamiento: plaza, activa };
    assert_eq!(e.no("ana", poner(true)), rechazos::NO_AUTORIZADO);
    e.ok("admin", poner(true));
    assert_eq!(e.ord("admin", poner(true)).resultado, Resultado::SinCambios);
    let via = |n: &Nucleo| nucleo::proyeccion::interior::asentamiento(n, plaza).unwrap().via_rapida;
    assert!(via(&e.n));
    e.ok("admin", poner(false));
    assert!(!via(&e.n));
}

#[test]
fn arrasada_de_nivel_5_a_3_pierde_las_decisiones_de_los_niveles_4_y_5() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let plaza = e.plaza;
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 5 });
    for d in ["compacta", "cosecha", "leva", "flota", "aranceles"] {
        e.ok("admin", Comando::ElegirDecision { asentamiento: plaza, decision: d.into() });
    }
    let t = e.n.ahora();
    assert!(e.n.bajar_nivel_de_plaza(t, plaza, 3));
    let p = nucleo::proyeccion::interior::asentamiento(&e.n, plaza).unwrap();
    assert_eq!(p.decisiones.iter().map(|d| (d.nivel, d.id.as_str())).collect::<Vec<_>>(), vec![(1, "compacta"), (2, "cosecha"), (3, "leva")]);
    assert!(p.decisiones_elegibles.is_empty());
}

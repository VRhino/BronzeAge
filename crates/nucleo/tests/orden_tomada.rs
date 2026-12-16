//! Las órdenes sobre una plaza tomada por los rebeldes (Orden_Publico §10): lo que se rechaza con `orden.plaza_tomada`, lo que sigue valiendo, volver a la base, lo que corta el encargo
//! recurrente y que la conquista borra el estado. Sobre el artefacto de mundo real; se omiten si no está. Las transiciones (quedar tomada, retomar) están en las pruebas de `nucleo/tomada.rs`.

mod comun;

use asentamiento::asentamiento::Tomada;
use asentamiento::Recurso::{Madera, Trigo};
use base::Punto;
use comun::mercenarios::retocado;
use comun::real::{fundar, sitio_rico, M};
use militar::catalogo::Tropa;
use militar::heroe::Controlador;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Estado, Nucleo, ObjetivoAtaque, Peticion, PlazosDeLevantamiento, Reglas, Relacion, Resultado};
use politica::Grupos;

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
    Arranque { reglas: comun::con_liderazgo_de_tope(reglas), ajustes: Ajustes::default(), semilla: 5, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn tomada() -> Option<Tomada> {
    Some(Tomada { desde: 0, suelo_poblacion: 10, nivel_reservado: 1 })
}

/// Dos plazas de la Facción 1: `a` (de «rey», Gobernador, Tesorero y Maestro de Obras, dentro de ella y con su carro cargado) y `b` (de «rey_b»); `eli`, de la Facción 1 sin residencia.
struct E {
    n: Nucleo,
    a: u64,
    b: u64,
    rey: u64,
    eli: u64,
    car: u64,
    cuenta: u64,
    _dir: Option<tempfile::TempDir>,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = Nucleo::nuevo(arranque(m));
        let pa = sitio_rico(&n, &m.0, 0, 1);
        let a = fundar(&mut n, "rey", 1, pa);
        assert!(n.aplicar_en(0, Peticion::nueva("admin", "nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }).de_admin()).aceptada());
        let pb = sitio_rico(&n, &m.0, 1, 1);
        let b = fundar(&mut n, "rey_b", 1, pb);
        let rey = n.faccion(1).and_then(|f| f.rey).expect("F1 tiene Rey");
        comun::gobierna(&mut n, a, rey);
        let mut e = E { n, a, b, rey, eli: 0, car: 0, cuenta: 0, _dir: None };
        e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
        for r in [Madera, Trigo, asentamiento::Recurso::Oro] {
            e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: r, cantidad: 300_000 });
        }
        e.ok("admin", Comando::DarRecursos { asentamiento: b, recurso: Madera, cantidad: 300_000 });
        for plaza in [a, b] {
            e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: asentamiento::catalogo::Tipo::Mercado });
        }
        let t = e.n.ahora() + 9 * 60 * base::MS_POR_MINUTO;
        e.n.avanzar_hasta(t);
        e.car = e.ok("admin", Comando::CrearCaravana { asentamiento: a }).creadas[0];
        e.eli = e.ok("eli", Comando::CrearHeroe { cuenta: "eli".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: e.eli, faccion: Some(1) });
        e
    }
    fn orden(&mut self, actor: &str, c: Comando) -> nucleo::Respuesta {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let t = self.n.ahora();
        self.n.aplicar_en(t, p)
    }
    #[track_caller]
    fn ok(&mut self, actor: &str, c: Comando) -> nucleo::Respuesta {
        let r = self.orden(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    /// El código con que se rechaza la orden, o `None` si se acepta.
    fn codigo(&mut self, actor: &str, c: Comando) -> Option<&'static str> {
        match self.orden(actor, c).resultado {
            Resultado::Rechazada { codigo, .. } => Some(codigo),
            _ => None,
        }
    }
    /// Retoca el estado (el núcleo se recupera de su foto con el cambio).
    fn retocar(&mut self, m: &M, retocar: impl FnOnce(&mut Estado)) {
        let (n, dir) = retocado(m, &self.n, retocar);
        (self.n, self._dir) = (n, Some(dir));
    }
    fn tomar(&mut self, m: &M, plaza: u64) {
        self.retocar(m, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.tomada = tomada());
    }
}

/// La administración de la plaza `a` (con `b` por la otra punta de los trueques): lo que el Gobernador, el Tesorero o el Maestro de Obras ordenan sobre ella.
fn administracion(a: u64, b: u64, rey: u64, car: u64) -> Vec<(&'static str, Comando)> {
    use asentamiento::catalogo::Tipo;
    use asentamiento::poblacion::PoliticaAlimentaria;
    use asentamiento::Cargo;
    vec![
        ("construir", Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::Vivienda }),
        ("ascenso", Comando::SolicitarAscenso { asentamiento: a }),
        ("política", Comando::ActivarPolitica { asentamiento: a, politica: "x".into(), cargo: Cargo::Gobernador }),
        ("recinto", Comando::ComprometerRecinto { asentamiento: a, cargo: Cargo::Gobernador, nivel: 1 }),
        ("política alimentaria", Comando::ElegirPoliticaAlimentaria { asentamiento: a, politica: PoliticaAlimentaria::Bonanza }),
        ("pausar consumo", Comando::PausarConsumo { asentamiento: a, recurso: Trigo, pausado: true }),
        ("fiesta", Comando::CelebrarFiesta { asentamiento: a, fiesta: asentamiento::orden::Fiesta::Banquete }),
        ("reserva", Comando::CalibrarReserva { asentamiento: a, recurso: Madera, valor: 1_000 }),
        ("auto-construcción", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: false }),
        ("receta", Comando::AlternarReceta { asentamiento: a, recurso: Madera, pausada: true }),
        ("orden de mercado", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Madera, cantidad: 1_000, precio: None }),
        ("crear caravana", Comando::CrearCaravana { asentamiento: a }),
        ("puerta", Comando::FijarPuerta { heroe: rey, asentamiento: a, cerrada_a: Grupos::default() }),
        ("veto", Comando::VetarJugador { heroe: rey, asentamiento: a, vetado: 999, vetar: true }),
        ("almacén cerrado", Comando::CerrarAlmacenACiudadanos { asentamiento: a, cerrado: true }),
        ("marcar pueblo", Comando::MarcarPueblo { asentamiento: a, nodo: 0 }),
        ("avanzada", Comando::ColocarAvanzada { asentamiento: a, heroe: rey, posicion: Punto::new(0, 0) }),
        ("renombrar", Comando::RenombrarAsentamiento { heroe: rey, asentamiento: a, nombre: "Nueva".into() }),
        ("tecnología de un Aeda", Comando::ComprarTecnologiaAeda { heroe: rey, asentamiento: a, tecnologia: 0 }),
        ("trueque desde ella", Comando::ProponerTrueque { a, b, lineas_a: vec![(Madera, 1_000)], lineas_b: vec![(Trigo, 1_000)] }),
        ("trueque hacia ella", Comando::ProponerTrueque { a: b, b: a, lineas_a: vec![(Madera, 1_000)], lineas_b: vec![(Trigo, 1_000)] }),
        ("sacar del almacén", Comando::CargarDePlaza { heroe: rey, asentamiento: a, recurso: Trigo, cantidad: 1_000 }),
        ("dejar lo que no es comida", Comando::DejarEnPlaza { heroe: rey, asentamiento: a, recurso: Madera, cantidad: 1_000 }),
        ("repostar", Comando::Repostar { heroe: rey, asentamiento: a }),
        ("reclutar", Comando::ReclutarTropa { asentamiento: a, heroe: rey, tropa: Tropa::EspadachinesBronce }),
        ("mercenario a guardarla", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![999], tipo: mercenarios::TipoOrden::Guardar, objetivo: mercenarios::Objetivo::Plaza(a) }),
        ("llamar una caravana a casa", Comando::LlamarCaravanaACasa { heroe: rey, caravana: car }),
        ("mirada en su taberna", Comando::ComprarMirada { heroe: rey, origen: nucleo::memoria::OrigenIntel::Plaza(a), centro: Punto::new(0, 0) }),
        ("reponer una cedida con su gente", Comando::ReponerCedida { heroe: rey, escuadra: 999 }),
    ]
}

#[test]
fn cada_familia_de_administracion_se_rechaza_en_una_plaza_tomada_y_no_en_una_libre() {
    let m = con_mundo!();
    let mut libre = E::nuevo(m);
    let mut tomada = E::nuevo(m);
    let a = tomada.a;
    tomada.tomar(m, a);
    for (nombre, c) in administracion(libre.a, libre.b, libre.rey, libre.car) {
        assert_ne!(libre.codigo("rey", c.clone()), Some(rechazos::ORDEN_PLAZA_TOMADA), "{nombre}: una plaza libre no es una tomada");
        assert_eq!(tomada.codigo("rey", c), Some(rechazos::ORDEN_PLAZA_TOMADA), "{nombre}");
    }
}

#[test]
fn la_administracion_del_servidor_no_se_rechaza_en_una_plaza_tomada() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let a = e.a;
    e.tomar(m, a);
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Madera, cantidad: 1_000 });
    e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: false });
}

#[test]
fn en_una_plaza_tomada_se_entra_y_se_sale_se_deja_comida_y_el_residente_se_muda_a_otra_pero_no_a_ella() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (a, b, rey, eli) = (e.a, e.b, e.rey, e.eli);
    // El carro del Gobernador, con comida y con madera, antes de que la tomen.
    e.ok("rey", Comando::CargarDePlaza { heroe: rey, asentamiento: a, recurso: Trigo, cantidad: 50_000 });
    e.ok("rey", Comando::CargarDePlaza { heroe: rey, asentamiento: a, recurso: Madera, cantidad: 20_000 });
    e.tomar(m, a);
    assert_eq!(e.codigo("rey", Comando::DejarEnPlaza { heroe: rey, asentamiento: a, recurso: Madera, cantidad: 20_000 }), Some(rechazos::ORDEN_PLAZA_TOMADA), "la madera no");
    e.ok("rey", Comando::DejarEnPlaza { heroe: rey, asentamiento: a, recurso: Trigo, cantidad: 50_000 });
    // Salir con lo propio vale; sacar algo del almacén al salir, no; y se vuelve a entrar.
    let con_carga = Comando::SalirAlMundo { asentamiento: a, heroe: rey, escuadras: vec![], carga: vec![(Madera, 10_000)] };
    assert_eq!(e.codigo("rey", con_carga), Some(rechazos::ORDEN_PLAZA_TOMADA));
    e.ok("rey", Comando::SalirAlMundo { asentamiento: a, heroe: rey, escuadras: vec![], carga: vec![] });
    // Guarnecerla desde su puerta vale.
    let puerta = e.n.estado().asentamientos[&a].posicion;
    let t = e.n.ahora();
    let ejercito = e.n.crear_ejercito(t, "rey", 1, Punto::new(puerta.x + 1_000, puerta.y), 500, 100_000).unwrap();
    let lider = e.n.ejercito(ejercito).unwrap().columna.lider;
    e.ok("admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: 10 });
    e.ok("rey", Comando::Guarnecer { asentamiento: a, heroe: lider });
    e.ok("rey", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: rey });
    // Mudarse: a otra plaza de la Facción, sí; a la tomada, no.
    assert_eq!(e.codigo("eli", Comando::CambiarResidencia { heroe: eli, asentamiento: a }), Some(rechazos::ORDEN_PLAZA_TOMADA));
    e.ok("eli", Comando::CambiarResidencia { heroe: eli, asentamiento: b });
}

#[test]
fn volver_a_la_base_se_rechaza_a_una_plaza_tomada_o_con_levantamiento_convocado_sin_gastar_el_enfriamiento() {
    let m = con_mundo!();
    for (caso, codigo) in [(0, None), (1, Some(rechazos::ORDEN_PLAZA_TOMADA)), (2, Some(rechazos::ORDEN_LEVANTAMIENTO_CONVOCADO))] {
        let mut e = E::nuevo(m);
        let (a, rey) = (e.a, e.rey);
        e.ok("rey", Comando::SalirAlMundo { asentamiento: a, heroe: rey, escuadras: vec![], carga: vec![] });
        e.retocar(m, |s| match caso {
            1 => s.asentamientos.get_mut(&a).unwrap().economia.tomada = tomada(),
            2 => {
                s.combate.levantamientos.insert(a, PlazosDeLevantamiento { batalla_en: Some(1_000), ..Default::default() });
            }
            _ => {}
        });
        let hash = e.n.hash_estado();
        assert_eq!(e.codigo("rey", Comando::VolverABase { heroe: rey }), codigo, "caso {caso}");
        if codigo.is_some() {
            assert_eq!(e.n.hash_estado(), hash, "un rechazo no gasta el enfriamiento ni deja rastro");
            assert!(e.n.heroe(rey).unwrap().volver_a_base_en.is_none());
        } else {
            assert!(e.n.heroe(rey).unwrap().volver_a_base_en.is_some(), "una plaza normal sí lo gasta");
        }
    }
}

/// A (Facción 1) asedia a B (Facción 2) con `retocar(estado, B)` aplicado, y sigue hasta el fin de la convocatoria. Devuelve el núcleo, la B y el héroe del ejército.
fn asedio(m: &M, retocar: impl FnOnce(&mut Estado, u64)) -> (Nucleo, u64, u64, tempfile::TempDir) {
    let mut n = Nucleo::nuevo(arranque(m));
    let pa = sitio_rico(&n, &m.0, 0, 1);
    let (a, _) = comun::real::fundar_sin_gobernador(&mut n, "ana", 1, pa);
    let pb = sitio_rico(&n, &m.0, 0, 2);
    let (b, _) = comun::real::fundar_sin_gobernador(&mut n, "beto", 2, pb);
    for plaza in [a, b] {
        assert!(n.aplicar_en(0, Peticion::nueva("admin", &format!("puerta-{plaza}"), comun::acceso(plaza, true, true, false)).de_admin()).aceptada());
    }
    n.avanzar_hasta(base::MS_POR_MINUTO * 60 * 24);
    for plaza in [a, b] {
        n.avanzar_hasta(n.protegida_hasta(plaza).unwrap_or(0).max(n.ahora()));
    }
    let pos = n.estado().asentamientos[&b].posicion;
    let e = n.crear_ejercito(n.ahora(), "ana", 1, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let h = n.ejercito(e).unwrap().columna.lider;
    for tropa in [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::LancerosPesados] {
        let cantidad = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
        assert!(n.aplicar_en(n.ahora(), Peticion::nueva("admin", &format!("tropa-{tropa:?}"), Comando::DarEscuadra { heroe: h, tropa, cantidad }).de_admin()).aceptada());
    }
    assert!(n.aplicar_en(n.ahora(), Peticion::nueva("admin", "guerra", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) }).de_admin()).aceptada());
    let (mut n, dir) = retocado(m, &n, |e| retocar(e, b));
    let r = n.aplicar_en(n.ahora(), Peticion::nueva("ana", "asedio", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Asentamiento(b), declara_guerra: true }));
    assert!(r.aceptada(), "un enemigo asedia la plaza tomada: {r:?}");
    let fin = n.batallas_activas().filter_map(|x| x.convocatoria_hasta).max().expect("el asedio tiene su convocatoria");
    n.avanzar_hasta(fin);
    (n, b, h, dir)
}

#[test]
fn un_enemigo_asedia_y_conquista_una_plaza_tomada_y_la_conquista_borra_el_estado_con_el_orden_en_menos_40() {
    let m = con_mundo!();
    let (n, b, _, _dir) = asedio(m, |e, b| {
        let eco = &mut e.asentamientos.get_mut(&b).unwrap().economia;
        eco.tomada = tomada();
        eco.retomada_hasta = Some(1_000_000_000);
        eco.orden.efectivo = -100_000;
    });
    let a = &n.estado().asentamientos[&b];
    assert_eq!(a.faccion, 1, "la plaza cayó");
    assert_eq!((a.economia.tomada, a.economia.retomada_hasta, a.economia.orden.efectivo), (None, None, -40_000));
}

#[test]
fn un_encargo_recurrente_que_cargaba_en_una_plaza_tomada_termina_sin_sacar_nada_del_almacen() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let a = e.a;
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: asentamiento::Recurso::Estano, cantidad: 20_000 });
    let car = e.car;
    e.ok("admin", Comando::AnadirCarro { caravana: car, tipo: comercio::caravana::TipoCarro::Basico });
    e.ok("admin", Comando::AnadirAnimal { caravana: car, carro: 0, animal: comercio::caravana::Animal::Buey });
    e.ok("admin", Comando::TerminarCaravana { caravana: car });
    let hay = e.n.economia(a).unwrap().almacen.cantidad(asentamiento::Recurso::Estano);
    // Espera existencias que no hay: reintenta cada minuto.
    let pide = comercio::encargo::Parada { recoger: vec![comercio::encargo::LineaRecoger { recurso: asentamiento::Recurso::Estano, cantidad: hay + 30_000, precio_max: None }], esperar_existencias: true, ..Default::default() };
    e.ok("admin", Comando::EncargarCaravana { caravana: car, destino: e.b, modo: comercio::encargo::Modo::Ruta, salir_en: None, en_origen: pide, en_destino: Default::default(), mas: vec![] });
    assert_eq!(e.n.caravana(car).unwrap().estado, comercio::caravana::EstadoCaravana::Esperando);
    e.tomar(m, a);
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: asentamiento::Recurso::Estano, cantidad: 30_000 });
    e.n.avanzar_hasta(e.n.ahora() + 3 * base::MS_POR_MINUTO);
    let k = e.n.caravana(car).unwrap();
    assert!(k.encargo.is_none() && k.contenido.is_empty(), "el encargo terminó sin cargar");
    assert!(e.n.economia(a).unwrap().almacen.cantidad(asentamiento::Recurso::Estano) >= hay + 30_000, "el almacén sigue entero");
}

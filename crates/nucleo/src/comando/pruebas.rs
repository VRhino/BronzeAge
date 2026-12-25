use super::*;
use combate::ciclo::{EscuadraDeSalida, Instancia, MotivoSalida};
use combate::resultado::{Razon, ResultadoEscuadra, ResultadoHeroe};
use comercio::encargo::{LineaDejar, LineaRecoger};

#[test]
fn el_alias_fijar_acceso_ya_no_se_lee_del_registro() {
    let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
    let mut viejo = b[..b.len() - 9].to_vec();
    viejo.push(117);
    viejo.extend(3u64.to_le_bytes());
    viejo.extend([1, 0, 1]);
    let e = Peticion::decodificar(&viejo).expect_err("el 117 está retirado");
    assert!(e.0.contains("FijarAcceso"), "{}", e.0);
}

#[test]
fn aparcar_caravana_ya_no_se_lee_del_registro() {
    let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
    let mut viejo = b[..b.len() - 9].to_vec();
    viejo.push(40);
    viejo.extend(1u64.to_le_bytes());
    viejo.extend(3u64.to_le_bytes());
    let e = Peticion::decodificar(&viejo).expect_err("el 40 está retirado");
    assert!(e.0.contains("AparcarCaravana"), "{}", e.0);
}

#[test]
fn ofrecerse_y_retirar_oferta_ya_no_se_leen_del_registro() {
    let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
    for codigo in [198, 199] {
        let mut viejo = b[..b.len() - 9].to_vec();
        viejo.push(codigo);
        viejo.extend(3u64.to_le_bytes());
        let e = Peticion::decodificar(&viejo).expect_err("el comando está retirado");
        assert!(e.0.contains("OfrecerseComoMercenario"), "{}", e.0);
    }
}

#[test]
fn pedir_y_reponer_el_prestamo_ya_no_se_leen_del_registro() {
    let b = Peticion::nueva("ana", "p", Comando::VaciarCarro { heroe: 2 }).codificar();
    for codigo in [52, 53] {
        let mut viejo = b[..b.len() - 9].to_vec();
        viejo.push(codigo);
        viejo.extend(3u64.to_le_bytes());
        let e = Peticion::decodificar(&viejo).expect_err("el comando está retirado");
        assert!(e.0.contains("PedirPrestamo"), "{}", e.0);
    }
}

#[test]
fn las_ordenes_de_economia_dan_la_vuelta_por_el_registro() {
    let comandos = vec![
        Comando::AnadirEdificio { asentamiento: 3, tipo: Tipo::Lenera },
        Comando::QuitarDeCola { asentamiento: 3, edificio: 17 },
        Comando::CancelarConstruccion { asentamiento: 3, edificio: 17 },
        Comando::MoverEnCola { asentamiento: 3, edificio: 17, arriba: true },
        Comando::MejorarEdificio { asentamiento: 3, edificio: 4 },
        Comando::AsignarBuey { asentamiento: 3, edificio: 4 },
        Comando::ElegirReceta { asentamiento: 3, edificio: 4, insumo: Recurso::Cebada },
        Comando::AlternarAutoConstruccion { asentamiento: 3, pausada: true },
        Comando::AlternarReceta { asentamiento: 3, recurso: Recurso::LingoteBronce, pausada: false },
        Comando::CalibrarReserva { asentamiento: 3, recurso: Recurso::Madera, valor: 12_345 },
        Comando::SolicitarAscenso { asentamiento: 3 },
        Comando::ElegirDecision { asentamiento: 3, decision: "aranceles".into() },
        Comando::FijarViaRapida { asentamiento: 3, activa: true },
    ];
    for c in comandos {
        let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "x".into(), version_esperada: Some(9), comando: c };
        assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
    }
    let mut b = Peticion::nueva("a", "i", Comando::AnadirEdificio { asentamiento: 1, tipo: Tipo::Granja }).codificar();
    *b.last_mut().unwrap() = 200;
    assert!(Peticion::decodificar(&b).is_err());
}

#[test]
fn las_ordenes_de_comercio_dan_la_vuelta_por_el_registro() {
    let comandos = vec![
        Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Pueblo(6) },
        Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(7) },
        Comando::ColocarOrdenMercado { asentamiento: 3, venta: true, recurso: Recurso::Piedra, cantidad: 9, precio: Some(-4), a_cambio: false, duracion: None },
        Comando::ColocarOrdenMercado { asentamiento: 3, venta: false, recurso: Recurso::Piedra, cantidad: 9, precio: None, a_cambio: true, duracion: Some(86_400_000) },
        Comando::CancelarOrdenMercado { orden: 2 },
        Comando::ComerciarEnPlaza { ejercito: 1, orden: 2, cantidad: 3_000 },
        Comando::ComerciarACambio { ejercito: 1, venta: 2, compra: 3, cantidad: 4_000 },
        Comando::CrearCaravana { asentamiento: 3 },
        Comando::AnadirCarro { caravana: 1, tipo: TipoCarro::Reforzado },
        Comando::AnadirAnimal { caravana: 1, carro: 0, animal: Animal::Camello },
        Comando::MoverCarro { de: 1, a: 2, carro: 1 },
        Comando::QuitarCarro { caravana: 1, carro: 2 },
        Comando::AsignarCarroLibre { caravana: 1, carro: 0 },
        Comando::DestruirCarroLibre { asentamiento: 3, carro: 1 },
        Comando::DisolverCaravana { caravana: 1 },
        Comando::LlevarCaravanaAlTaller { caravana: 1 },
        Comando::TerminarCaravana { caravana: 1 },
        Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![(Recurso::Madera, 1_000)], salir_en: Some(77), escolta: None },
        Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![], salir_en: None, escolta: None },
        Comando::PrepararCaravana { caravana: 1, destino: 4, carga: vec![(Recurso::Cobre, 5)], salir_en: None, escolta: Some((2, vec![5, 6])) },
        Comando::CancelarCaravana { caravana: 1 },
        Comando::MoverCargaAparcada { caravana: 1, recurso: Recurso::Trigo, cantidad: 5, cargar: false },
        Comando::EnviarCaravanaAlOrigen { caravana: 1 },
        Comando::DarRecursos { asentamiento: 3, recurso: Recurso::Oro, cantidad: 1_000 },
        Comando::DarSuministro { ejercito: 2, recurso: Recurso::Oro, cantidad: 1_000 },
        Comando::AdjuntarCaravana { caravana: 1, ejercito: 2 },
        Comando::ComprarEnCampamento { heroe: 2, campamento: 7, recurso: Recurso::Cobre, cantidad: 5_000, pagar_con: None },
        Comando::ComprarEnCampamento { heroe: 2, campamento: 7, recurso: Recurso::Madera, cantidad: 3_000, pagar_con: Some(PagarCon::Carro) },
        Comando::RepostarEnCampamento { heroe: 2, campamento: 7 },
        Comando::MarcarPueblo { asentamiento: 3, nodo: 70_001 },
        Comando::EntregarMateriales { ejercito: 2, pueblo: 9 },
        Comando::DestruirPueblo { pueblo: 9 },
        Comando::CancelarObraDePueblo { pueblo: 9 },
        Comando::ReponerCarro { pueblo: 9 },
        Comando::MejorarCarro { pueblo: 9 },
        Comando::MarcarAldea { asentamiento: 3, punto: Punto::new(1_500, -2_000), cultivo: Cultivo::Vid },
        Comando::MejorarAldea { pueblo: 9 },
        Comando::RenombrarPueblo { heroe: 2, pueblo: 9, nombre: "Tirinto".into() },
    ];
    for c in comandos {
        let p = Peticion { actor: "ana".into(), admin: true, peticion_id: "y".into(), version_esperada: None, comando: c };
        assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
    }
    let mut b = Peticion::nueva("a", "i", Comando::AnadirCarro { caravana: 1, tipo: TipoCarro::Basico }).codificar();
    *b.last_mut().unwrap() = 9;
    assert!(Peticion::decodificar(&b).is_err());
}

#[test]
fn las_ordenes_de_la_faccion_y_la_residencia_dan_la_vuelta_por_el_registro() {
    let sigilo = politica::Reglas::default().sigilo.sigilo_libre("f-1", [].iter());
    let comandos = vec![
        Comando::CrearFaccion { heroe: 2, nombre: "Micenas".into(), sigilo: None },
        Comando::CrearFaccion { heroe: 2, nombre: "Troya".into(), sigilo: Some(sigilo) },
        Comando::SolicitarIngreso { heroe: 2, faccion: 3 },
        Comando::AscenderRecluta { heroe: 2, faccion: 3, recluta: 4 },
        Comando::ExpulsarDeFaccion { heroe: 2, faccion: 3, expulsado: 4 },
        Comando::FijarPuertaDeFaccion { heroe: 2, faccion: 3, puerta: politica::Admision::Cerrada },
        Comando::FijarBuscaDeFaccion { heroe: 2, faccion: 3, texto: "gente de armas".into() },
        Comando::CancelarSolicitud { heroe: 2, faccion: 3 },
        Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: true },
        Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: false },
        Comando::DejarFaccion { heroe: 2 },
        Comando::AsignarRey { heroe: 2, faccion: 3, designado: 9 },
        Comando::AsignarEmbajador { heroe: 2, faccion: 3, designado: 9 },
        Comando::CambiarResidencia { heroe: 2, asentamiento: 5 },
        Comando::ResidirEnCampamento { heroe: 2, campamento: 4 },
        Comando::DejarResidencia { heroe: 2 },
    ];
    for c in comandos {
        let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "pol".into(), version_esperada: None, comando: c };
        assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
    }
    assert_eq!(Comando::ResponderSolicitud { heroe: 2, faccion: 3, solicitante: 9, aceptar: true }.implicados().heroes, vec![2, 9]);
    assert_eq!(Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 3, solicitante: 9, aceptar: true }.implicados().heroes, vec![2, 9]);
    assert_eq!(Comando::CrearFaccion { heroe: 2, nombre: "x".into(), sigilo: None }.tipo_creado(), Some(TipoCreado::Faccion));
}

#[test]
fn las_ordenes_de_avanzadas_dan_la_vuelta_por_el_registro() {
    let comandos = vec![
        Comando::ColocarAvanzada { asentamiento: 3, heroe: 2, posicion: Punto::new(-5, 77_000) },
        Comando::EntregarMaterialesAAvanzada { ejercito: 9, avanzada: 12 },
        Comando::MejorarAvanzada { heroe: 2, avanzada: 12 },
        Comando::RepararAvanzada { heroe: 2, avanzada: 12 },
        Comando::DestruirAvanzada { heroe: 2, avanzada: 12 },
        Comando::ElegirTropaDeAvanzada { heroe: 2, avanzada: 12, tropa: Tropa::LancerosMimbre },
        Comando::GuarnecerAvanzada { heroe: 2, avanzada: 12, escuadras: vec![5, 6] },
        Comando::RetirarDeAvanzada { heroe: 2, avanzada: 12, escuadras: vec![6] },
        Comando::RepostarEnAvanzada { heroe: 2, avanzada: 12 },
        Comando::DepositarEnAvanzada { ejercito: 9, avanzada: 12, recurso: Recurso::Trigo, cantidad: 40_000 },
        Comando::CancelarObraDeAvanzada { heroe: 2, avanzada: 12 },
    ];
    for c in comandos {
        let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "av".into(), version_esperada: Some(4), comando: c };
        assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
    }
    let mut b = Peticion::nueva("a", "i", Comando::ElegirTropaDeAvanzada { heroe: 1, avanzada: 1, tropa: Tropa::Arqueros }).codificar();
    *b.last_mut().unwrap() = 200;
    assert!(Peticion::decodificar(&b).is_err());
    for c in [
        Comando::EntregarMaterialesAAvanzada { ejercito: 9, avanzada: 12 },
        Comando::MejorarAvanzada { heroe: 2, avanzada: 12 },
        Comando::CancelarObraDeAvanzada { heroe: 2, avanzada: 12 },
        Comando::GuarnecerAvanzada { heroe: 2, avanzada: 12, escuadras: vec![] },
        Comando::DepositarEnAvanzada { ejercito: 9, avanzada: 12, recurso: Recurso::Oro, cantidad: 1 },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(12), declara_guerra: false },
        Comando::RecuperarEstructura { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(12) },
    ] {
        assert_eq!(c.implicados().avanzadas, vec![12], "{c:?}");
    }
    assert!(Comando::ColocarAvanzada { asentamiento: 3, heroe: 2, posicion: Punto::new(0, 0) }.implicados().avanzadas.is_empty());
}

#[test]
fn las_ordenes_de_heroes_dan_la_vuelta_por_el_registro() {
    let comandos = vec![
        Comando::FijarResidencia { heroe: 2, residencia: Some(Residencia::Campamento(7)) },
        Comando::FijarResidencia { heroe: 2, residencia: Some(Residencia::Asentamiento(3)) },
        Comando::FijarResidencia { heroe: 2, residencia: None },
        Comando::DarAlmacenPersonal { heroe: 2, recurso: Recurso::Oro, cantidad: 9 },
        Comando::CrearHeroe { cuenta: "ana".into(), campamento: 4, controlador: Controlador::Bot, nombre: None, clase: "dagas".into(), aspecto: Default::default() },
        Comando::CrearHeroe { cuenta: "ana".into(), campamento: 4, controlador: Controlador::Humano, nombre: Some("Arkanthos".into()), clase: "arco_lanza".into(), aspecto: crate::estado_militar::Aspecto { femenino: true, cabeza: "head_03".into(), pelo: "hair_01".into(), barba: String::new(), cejas: "eyebrows_02".into() } },
        Comando::MarchaForzada { ejercito: 7, activa: true },
        Comando::ReclutarTropa { asentamiento: 3, heroe: 2, tropa: Tropa::Espartiatas },
        Comando::ReclutarEnCampamento { heroe: 2, tropa: Tropa::LancerosMimbre, pagar_con: PagarCon::Carro },
        Comando::ReclutarEnCampamento { heroe: 2, tropa: Tropa::MiliciaLanceros, pagar_con: PagarCon::AlmacenPersonal },
        Comando::GuardarLoadout { heroe: 2, loadout: None, nombre: "Asalto".into(), escuadras: vec![5, 6], activo: None },
        Comando::GuardarLoadout { heroe: 2, loadout: Some(8), nombre: "Defensa".into(), escuadras: vec![], activo: Some(true) },
        Comando::GuardarLoadout { heroe: 2, loadout: Some(8), nombre: "Defensa".into(), escuadras: vec![5], activo: Some(false) },
        Comando::BorrarLoadout { heroe: 2, loadout: 8 },
        Comando::RepartirPuntos { heroe: 2, fuerza: 3, destreza: 0, armadura: 1, vitalidad: -2 },
        Comando::OrdenarEscuadras { heroe: 2, escuadras: vec![6, 5, 4] },
        Comando::AsignarGuarnicion { heroe: 2, escuadra: 5 },
        Comando::RetirarGuarnicion { heroe: 2, escuadra: 5 },
        Comando::PasarAViveres { heroe: 2, cantidad: 30_000 },
        Comando::AsignarEscolta { caravana: 1, heroe: 2, escuadras: vec![5, 6] },
        Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: None },
        Comando::RecuperarEscolta { caravana: 4, heroe: 2 },
        Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: Some(vec![]) },
        Comando::QuitarEscolta { caravana: 1, heroe: 2, escuadras: Some(vec![5]) },
        Comando::AnadirMercenarioACaravana { heroe: 2, caravana: 1, mercenario: 8 },
        Comando::QuitarMercenarioDeCaravana { heroe: 2, caravana: 1, mercenario: 8 },
        Comando::EntrarEnCaravana { heroe: 8, caravana: 1 },
        Comando::Desconectarse { heroe: 2 },
        Comando::Conectarse { heroe: 2 },
        Comando::CerrarSesion { heroe: 2 },
        Comando::RenombrarCaravana { caravana: 4, nombre: "La de Tirinto".into() },
        Comando::ElegirFormacion { heroe: 2, escuadra: 5, formacion: "testudo".into() },
        Comando::ReponerCedida { heroe: 2, escuadra: 5 },
        Comando::EquiparObjeto { heroe: 2, casilla: 71 },
        Comando::DesequiparObjeto { heroe: 2, hueco: Hueco::Casco },
        Comando::DesequiparObjeto { heroe: 2, hueco: Hueco::Montura },
        Comando::GuardarObjeto { heroe: 2, casilla: 3, cantidad: 7 },
        Comando::SacarObjeto { heroe: 2, casilla: 143, cantidad: 1 },
        Comando::ComprarObjeto { heroe: 2, objeto: "dagas_cobre".into() },
        Comando::VenderObjeto { heroe: 2, casilla: 4, cantidad: 3 },
        Comando::ForjarObjeto { heroe: 2, objeto: "torso_pesada_bronce".into() },
        Comando::UsarObjeto { heroe: 2, casilla: 0, escuadra: Some(5) },
        Comando::UsarObjeto { heroe: 2, casilla: 1, escuadra: None },
        Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Aliados, abierta: true, recargo_pct: 0 },
        Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Neutrales, abierta: false, recargo_pct: 500 },
        Comando::ConfigurarForja { asentamiento: 5, grupo: politica::Grupo::Enemigos, abierta: true, recargo_pct: 200 },
        Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["arco_compuesto".into(), "leva_comunal".into()] },
        Comando::FijarFaccionDeHeroe { heroe: 2, faccion: Some(3) },
        Comando::FijarFaccionDeHeroe { heroe: 2, faccion: None },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Asentamiento(3) },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Columna(9) },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Mercenarios(1) },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Desconectado(Punto::new(5, -7)) },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Pueblo(6) },
        Comando::ColocarHeroe { heroe: 2, ubicacion: Ubicacion::Avanzada(7) },
        Comando::HerirHeroe { heroe: 2 },
        Comando::SalirAlMundo { asentamiento: 3, heroe: 2, escuadras: vec![5, 6], carga: vec![(Recurso::Madera, 1_000)] },
        Comando::MovilizarEjercito { asentamiento: 3, heroe: 2, escuadras: vec![5], carga: vec![], politica: Politica::Preguntar, caravana_fundacion: Some(8) },
        Comando::SalirDelCampamento { campamento: 4, heroe: 2, escuadras: vec![], carga: vec![(Recurso::Oro, 9)], politica: Politica::Aceptar, caravana_fundacion: None },
        Comando::EntrarEnAsentamiento { asentamiento: 3, heroe: 2 },
        Comando::SalirDeAsentamiento { asentamiento: 3, heroe: 2 },
        Comando::Guarnecer { asentamiento: 3, heroe: 2 },
        Comando::EntrarEnCampamento { campamento: 4, heroe: 2 },
        Comando::UnirseAEjercito { asentamiento: 3, heroe: 2, ejercito: 9, escuadras: vec![5], carga: vec![(Recurso::Trigo, 7)] },
        Comando::UnirseEnCampo { heroe: 2, ejercito: 9 },
        Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 9, solicitante: 4, aceptar: true },
        Comando::ResponderPeticionDeUnion { heroe: 2, ejercito: 9, solicitante: 4, aceptar: false },
        Comando::ResponderMudanzaAlFundar { heroe: 2, mudarse: true },
        Comando::ResponderMudanzaAlFundar { heroe: 2, mudarse: false },
        Comando::CancelarFundacionPendiente { heroe: 2 },
        Comando::SepararseDelEjercito { heroe: 2 },
        Comando::CederLiderazgo { heroe: 2, sucesor: 3 },
        Comando::OrganizarEjercito { heroe: 2, politica: Politica::Aceptar },
        Comando::CancelarFormacion { heroe: 2 },
        Comando::Repostar { heroe: 2, asentamiento: 3 },
        Comando::ConvocarEjercito { heroe: 2, escuadras: vec![6, 5], carga: vec![], politica: Politica::Preguntar },
        Comando::UnirseAConvocatoria { heroe: 2, convocatoria: 8, escuadras: vec![5], carga: vec![(Recurso::Oro, 1)] },
        Comando::ResponderPeticionDeConvocatoria { heroe: 2, convocatoria: 8, solicitante: 4, aceptar: false },
        Comando::CambiarSeleccionDeConvocatoria { heroe: 2, escuadras: vec![], carga: vec![] },
        Comando::SepararseDeConvocatoria { heroe: 2 },
        Comando::CancelarConvocatoria { heroe: 2 },
        Comando::PartirConvocatoria { heroe: 2, caravana_fundacion: Some(3), caravanas: vec![(4, vec![(Recurso::Piedra, 5_000)]), (5, vec![])] },
        Comando::Perseguir { heroe: 2, objetivo: Objetivo::Ejercito(9) },
        Comando::Perseguir { heroe: 2, objetivo: Objetivo::Caravana(4) },
        Comando::DejarDePerseguir { heroe: 2 },
        Comando::Inspeccionar { heroe: 2, objetivo: Objetivo::Asentamiento(5) },
        Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Vasallaje) },
        Comando::FijarRelacion { a: 3, b: 2, relacion: None },
        Comando::Desechar { heroe: 2, caravana: Some(5), recurso: Recurso::Madera, cantidad: None },
        Comando::Desechar { heroe: 2, caravana: None, recurso: Recurso::Oro, cantidad: Some(123) },
        Comando::VaciarCarro { heroe: 2 },
        Comando::VolverABase { heroe: 2 },
        Comando::PedirAmistad { heroe: 2, nombre: "Arkanthos".into() },
        Comando::ResponderAmistad { heroe: 2, de: 9, si: true },
        Comando::QuitarAmistad { heroe: 2, otro: 9 },
        Comando::Bloquear { heroe: 2, nombre: "Arkanthos".into() },
        Comando::Desbloquear { heroe: 2, otro: 9 },
        Comando::EntrarEnPueblo { pueblo: 6, heroe: 2 },
        Comando::SalirDePueblo { pueblo: 6, heroe: 2 },
        Comando::EntrarEnAvanzada { avanzada: 7, heroe: 2 },
        Comando::SalirDeAvanzada { avanzada: 7, heroe: 2 },
        Comando::ComprometerRecinto { asentamiento: 3, cargo: Cargo::MaestroObras, nivel: 2 },
        Comando::MejorarRecinto { asentamiento: 3, cargo: Cargo::Gobernador, recinto: 1 },
        Comando::AbandonarRecinto { asentamiento: 3, recinto: 2 },
        Comando::ComprarMirada { heroe: 2, origen: OrigenIntel::Plaza(3), centro: Punto::new(40_000, -7) },
        Comando::ComprarMirada { heroe: 2, origen: OrigenIntel::Campamento(1), centro: Punto::new(0, 9) },
        Comando::ComprarInformePlaza { heroe: 2, origen: OrigenIntel::Campamento(4), asentamiento: 5 },
        Comando::ComprarInformePlaza { heroe: 2, origen: OrigenIntel::Plaza(3), asentamiento: 6 },
        Comando::ComprarInformeRegion { heroe: 2, asentamiento: 3, tipo: TipoInformeRegion::Plazas },
        Comando::ComprarInformeRegion { heroe: 2, asentamiento: 3, tipo: TipoInformeRegion::Ordenes },
        Comando::GuardarEnAlmacenPersonal { heroe: 2, recurso: Recurso::Oro, cantidad: 30_000 },
        Comando::SacarDelAlmacenPersonal { heroe: 2, recurso: Recurso::Madera, cantidad: 7_000 },
        Comando::CargarCaravana { ejercito: 9, caravana: 4, asentamiento: 3, recurso: Recurso::Piedra, cantidad: 12_000 },
        Comando::DescargarCaravana { ejercito: 9, caravana: 4, asentamiento: 3, recurso: Recurso::Piedra, cantidad: 12_000 },
        Comando::ReclamarCaravana { heroe: 2, caravana: 4, politica: Politica::Preguntar },
        Comando::SoltarCaravana { ejercito: 9, caravana: 4, heroe: 2 },
        Comando::LlamarCaravanaACasa { heroe: 2, caravana: 4 },
        Comando::ResponderLlamadaDeCaravana { heroe: 2, caravana: 4, entregar: true },
        Comando::ResponderLlamadaDeCaravana { heroe: 2, caravana: 4, entregar: false },
        Comando::ProponerRelacion { heroe: 2, a: 1, b: 3, vasallaje: false, tributo: None },
        Comando::ProponerRelacion { heroe: 2, a: 1, b: 3, vasallaje: true, tributo: Some((Recurso::Madera, 4_000)) },
        Comando::ResponderRelacion { heroe: 2, propuesta: 40, aceptar: true },
        Comando::RetirarRelacion { heroe: 2, propuesta: 40 },
        Comando::DeclararGuerra { heroe: 2, a: 1, b: 3 },
        Comando::ProponerPaz { heroe: 2, relacion: 41, faccion: 3 },
        Comando::RomperRelacion { heroe: 2, relacion: 41, iniciador: 1 },
        Comando::ProponerAcuerdoComercial { heroe: 2, a: 1, b: 3 },
        Comando::RomperAcuerdoComercial { heroe: 2, a: 1, b: 3 },
        Comando::RebelionVasallo { heroe: 2, relacion: 41 },
        Comando::AdmitirOtrasFacciones { heroe: 2, faccion: 1, admitir: true },
        Comando::AlternarReabastecerAliados { asentamiento: 3, permitido: true },
        Comando::AportarARefundacion { heroe: 2, recurso: Recurso::Oro, cantidad: 40_000, lado: LadoDelFondo::Carro },
        Comando::RetirarDeRefundacion { heroe: 2, recurso: Recurso::Madera, cantidad: 3_000, lado: LadoDelFondo::Almacen },
        Comando::ComprarCaravanaDeRefundacion { heroe: 2 },
        Comando::LanzarCaravanaFundacion { heroe: 2, asentamiento: 5 },
        Comando::DesarmarCaravanaFundacion { heroe: 2, caravana: 4 },
        Comando::AsignarCargoLocal { heroe: 2, asentamiento: 5, cargo: Cargo::Tesorero, designado: 3 },
        Comando::FijarPuerta { heroe: 2, asentamiento: 5, cerrada_a: Grupos::de([politica::Grupo::Neutrales, politica::Grupo::Aedas]) },
        Comando::VetarJugador { heroe: 2, asentamiento: 5, vetado: 7, vetar: true },
        Comando::ProponerAnexion { heroe: 2, absorbente: 1, absorbida: 3 },
        Comando::ResponderAnexion { heroe: 2, propuesta: 40, aceptar: true },
        Comando::RetirarAnexion { heroe: 2, propuesta: 40 },
        Comando::ProponerFusion { heroe: 2, a: 1, b: 3, nombre: "Argos".into(), rey: 5 },
        Comando::ResponderFusion { heroe: 2, propuesta: 41, aceptar: false },
        Comando::RetirarFusion { heroe: 2, propuesta: 41 },
        Comando::AbrirAlijo { heroe: 2, alijo: 7 },
        Comando::ReclamarRecompensa { heroe: 2, dueno: crate::misiones::Dueno::Asentamiento(5), mision: "A2".into() },
        Comando::ReclamarRecompensa { heroe: 2, dueno: crate::misiones::Dueno::Faccion(3), mision: "F1".into() },
        Comando::ColgarEncargo { heroe: 2, dueno: crate::estado_encargos::DuenoEncargo::Faccion(3), objetivo: crate::estado_encargos::ObjetivoEncargo::Porte { recurso: asentamiento::Recurso::Piedra, destino: 5, origen: Some(6) }, cantidad: 100_000, puestos: 3, plazo: 1_000, paga: crate::estado_encargos::Paga { monedas: 100, medallas_heroe: 2, medallas_unidad: 1, planos_2: 1, planos_3: 0 }, texto: "muralla".into() },
        Comando::ColgarEncargo { heroe: 2, dueno: crate::estado_encargos::DuenoEncargo::Ciudad(5), objetivo: crate::estado_encargos::ObjetivoEncargo::Guarnicion { sitio: crate::memoria::Sitio::Pueblo(8) }, cantidad: 60, puestos: 1, plazo: 1_000, paga: Default::default(), texto: String::new() },
        Comando::AceptarEncargo { heroe: 2, encargo: 9 },
        Comando::DejarEncargo { heroe: 2, encargo: 9 },
        Comando::RetirarEncargo { heroe: 2, encargo: 9 },
        Comando::CobrarEncargo { heroe: 2, encargo: 9 },
        Comando::PremiarEncargo { heroe: 2, encargo: 9, premio: Default::default() },
        Comando::ElegirRama { heroe: 2, rama: crate::misiones::Rama::Fundar },
        Comando::SaltarCapitulo { heroe: 2, capitulo: 3 },
        Comando::ArmarEnCerco { heroe: 2, cerco: 3, arma: combate::cerco::Arma::Torre },
        Comando::FijarMisionesUnicas { catalogo: "{}".into() },
        Comando::GuarnecerPueblo { heroe: 2, pueblo: 9, escuadras: vec![4, 5] },
        Comando::RetirarDePueblo { heroe: 2, pueblo: 9, escuadras: vec![4] },
        Comando::CargarDePueblo { heroe: 2, pueblo: 9, recurso: Recurso::Trigo, cantidad: 20_000 },
        Comando::DejarEnPueblo { heroe: 2, pueblo: 9, recurso: Recurso::Piel, cantidad: 5_000 },
        Comando::CargarDePlaza { heroe: 2, asentamiento: 5, recurso: Recurso::Madera, cantidad: 20_000 },
        Comando::DejarEnPlaza { heroe: 2, asentamiento: 5, recurso: Recurso::Oro, cantidad: 3_000 },
        Comando::CerrarAlmacenACiudadanos { asentamiento: 5, cerrado: true },
        Comando::CerrarReclutamientoACiudadanos { asentamiento: 5, cerrado: true },
        Comando::PausarConsumo { asentamiento: 5, recurso: Recurso::Carne, pausado: true },
        Comando::ElegirPoliticaAlimentaria { asentamiento: 5, politica: PoliticaAlimentaria::Racionamiento },
        Comando::CelebrarFiesta { asentamiento: 5, fiesta: Fiesta::Festival },
        Comando::SofocarLevantamiento { heroe: 2, asentamiento: 5 },
        Comando::ComprarCabezas { asentamiento: 5, pueblo: 6, cantidad: 3_000 },
        Comando::ComprarRumor { heroe: 2, origen: OrigenIntel::Campamento(1), tipo: TipoRumor::VetasEstano },
        Comando::EncargarCaravana {
            caravana: 4,
            destino: 6,
            modo: Modo::Envio,
            salir_en: Some(90_000),
            en_origen: Parada { recoger: vec![LineaRecoger { recurso: Recurso::Oro, cantidad: 50_000, precio_max: None }], esperar_existencias: true, dejar: vec![], desechar_sobrante: false },
            en_destino: Parada {
                recoger: vec![LineaRecoger { recurso: Recurso::Trigo, cantidad: 100_000, precio_max: Some(2_000_000) }],
                esperar_existencias: false,
                dejar: vec![LineaDejar { recurso: Recurso::Madera, tope: Some(30_000), precio_min: Some(1_500_000) }, LineaDejar { recurso: Recurso::Cobre, tope: None, precio_min: Some(4_000_000) }],
                desechar_sobrante: true,
            },
            mas: vec![],
        },
        Comando::EncargarCaravana { caravana: 4, destino: 6, modo: Modo::Ruta, salir_en: None, en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![(8, Parada { recoger: vec![LineaRecoger { recurso: Recurso::Queso, cantidad: 2_000, precio_max: None }], ..Parada::default() })] },
        Comando::CambiarEncargo { caravana: 4, destino: 7, salir_en: None, en_origen: Parada { dejar: vec![LineaDejar { recurso: Recurso::Piedra, tope: None, precio_min: None }], ..Parada::default() }, en_destino: Parada::default(), mas: vec![(9, Parada::default())] },
        Comando::CancelarEncargo { caravana: 4 },
        Comando::DetenerEncargo { caravana: 4 },
        Comando::TomarOrdenADistancia { asentamiento: 3, orden: 9, cantidad: 40_000 },
        Comando::AdoptarTecnologia { heroe: 2, faccion: 1, tecnologia: 2 },
        Comando::ComprarTecnologiaAeda { heroe: 2, asentamiento: 5, tecnologia: 2 },
        Comando::EmpezarEpica { heroe: 2, asentamiento: 3, aeda: 4, tecnologia: 5 },
        Comando::AbandonarEpica { heroe: 2, asentamiento: 3, aeda: 4 },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(3), residencia: None, pagar_con: None },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(5), pagar_con: None },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPersonal) },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(5), pagar_con: Some(PagarCon::Carro) },
        Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 7, pagar_con: None },
        Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 3, pagar_con: Some(PagarCon::AlmacenPersonal) },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::Monedas) },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPlaza) },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::FondoPlaza) },
        Comando::ContratarMercenario { heroe: 2, mercenario: 8, trabajo: Trabajo::Temporal, plazo: Some(7), residencia: None, pagar_con: Some(PagarCon::Vale) },
        Comando::ProrrogarContrato { heroe: 2, mercenario: 8, plazo: 1, pagar_con: Some(PagarCon::Monedas) },
        Comando::OrdenarMercenario { heroe: 2, mercenarios: vec![8, 9], tipo: TipoOrden::Atacar, objetivo: ObjetivoMercenario::Bandidos(7) },
        Comando::TerminarOrdenMercenario { heroe: 2, mercenarios: vec![8, 9] },
        Comando::OrdenarMercenario { heroe: 2, mercenarios: vec![8], tipo: TipoOrden::Unirse, objetivo: ObjetivoMercenario::Convocatoria(12) },
        Comando::MudarMercenario { heroe: 2, mercenario: 8, plaza: 6 },
        Comando::PriorizarSequito { heroe: 2, mercenarios: vec![9, 8] },
        Comando::DespedirMercenario { heroe: 2, mercenario: 8 },
        Comando::ValorarMercenario { heroe: 2, mercenario: 8, buena: false },
        Comando::ElegirPremioDeTropa { heroe: 2, mercenario: 8, tropa: Tropa::Arqueros },
        Comando::ProponerCesion { heroe: 2, mercenario: 8, a: 5 },
        Comando::ResponderCesion { heroe: 5, mercenario: 8, acepta: true },
        Comando::ResponderCesion { heroe: 5, mercenario: 8, acepta: false },
        Comando::AcabarCesion { heroe: 2, mercenario: 8 },
        Comando::Juramentar { heroe: 2, mercenario: 8, pagar_con: None },
        Comando::Juramentar { heroe: 2, mercenario: 8, pagar_con: Some(PagarCon::Monedas) },
        Comando::ReponerMercenario { heroe: 2, mercenario: 8, escuadra: None },
        Comando::ReponerMercenario { heroe: 2, mercenario: 8, escuadra: Some(21) },
        Comando::ConfigurarRenovacion { heroe: 2, mercenario: 8, plazo: Some(3) },
        Comando::ConfigurarRenovacion { heroe: 2, mercenario: 8, plazo: None },
        Comando::EquiparAMercenario { heroe: 2, mercenario: 8, casilla: 5 },
        Comando::EquiparAMercenario { heroe: 2, mercenario: 8, casilla: 0 },
        Comando::FijarLoadoutDeMercenario { heroe: 2, mercenario: 8, escuadras: vec![21, 20] },
        Comando::SoltarEquipoDeMercenario { heroe: 2, mercenario: 8, hueco: Hueco::Botas },
        Comando::SoltarLoadoutDeMercenario { heroe: 2, mercenario: 8 },
        Comando::RecogerDeLaConsigna { heroe: 2, casilla: 4 },
        Comando::AnadirAlEjercito { heroe: 2, mercenario: 8 },
        Comando::QuitarDelEjercito { heroe: 2, mercenario: 8 },
        Comando::ElegirPiezaDeMercenario { heroe: 2, mercenario: 8, hueco: Hueco::Torso },
        Comando::RepartirPuntosDeMercenario { heroe: 2, mercenario: 8, fuerza: 3, destreza: 0, armadura: 1, vitalidad: 2 },
        Comando::InvitarAGrupo { heroe: 2, nombre: "Beto".into() },
        Comando::ResponderInvitacionGrupo { heroe: 2, grupo: 9, si: true },
        Comando::PedirEntrarEnGrupo { heroe: 2, nombre: "Beto".into() },
        Comando::ResponderSolicitudGrupo { heroe: 2, solicitante: 5, si: false },
        Comando::SalirDelGrupo { heroe: 2 },
        Comando::ExpulsarDelGrupo { heroe: 2, miembro: 5 },
        Comando::PasarMandoDelGrupo { heroe: 2, miembro: 5 },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Ejercito(9), declara_guerra: false },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Caravana(4), declara_guerra: true },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Campamento(1), declara_guerra: false },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Asentamiento(5), declara_guerra: true },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Pueblo(6), declara_guerra: false },
        Comando::Atacar { heroe: 2, objetivo: ObjetivoAtaque::Avanzada(7), declara_guerra: false },
        Comando::ColocarBandidos { posicion: Punto::new(-5, 9_000), nivel: 3 },
        Comando::DarEscuadra { heroe: 4, tropa: Tropa::Arqueros, cantidad: 12 },
        Comando::FijarControlador { heroe: 4, controlador: Controlador::Humano },
        Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: None, escuadras: vec![] },
        Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: Some(Lado::Atacante), escuadras: vec![] },
        Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: Some(Lado::Defensor), escuadras: vec![] },
        Comando::UnirseABatalla { heroe: 4, batalla: 77, lado: None, escuadras: vec![8, 9] },
        Comando::CancelarBatalla { heroe: 4, batalla: 77 },
        Comando::BajarseDeBatalla { heroe: 4, batalla: 77 },
        Comando::ElegirEscuadrasDeBatalla { heroe: 4, batalla: 77, escuadras: vec![8, 9] },
        Comando::DarMonedas { heroe: 4, cantidad: 250 },
        Comando::DarFondoMonedas { asentamiento: 3, cantidad: 900 },
        Comando::ColocarAeda { asentamiento: 3, residente: false },
        Comando::ColocarAeda { asentamiento: 3, residente: true },
        Comando::RegistrarAsignacion {
            batalla: 77,
            asignacion: Asignacion { intento: "a1".into(), servidor: "srv".into(), revision: 2, instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() }, tokens: vec![Token { heroe: 4, token: "t".into(), expira_en: 99 }] },
        },
        Comando::ConfirmarInicio { batalla: 77, intento: "a1".into(), revision: 2 },
        Comando::RegistrarTokens { batalla: 77, intento: "a1".into(), tokens: vec![Token { heroe: 5, token: "u".into(), expira_en: 100 }] },
        Comando::RegistrarSalida {
            batalla: 77,
            salida: SalidaBatalla { intento: "a1".into(), revision: 2, heroe: 4, motivo: MotivoSalida::Eliminado, derrotado: true, escuadras: vec![EscuadraDeSalida { escuadra: 8, supervivientes: 3, muertos: 7 }] },
        },
        Comando::AplicarResultado {
            batalla: 77,
            resultado: ResultadoDeBatalla {
                resultado_id: "r1".into(),
                revision: 2,
                intento: "a1".into(),
                inicio: 10,
                fin: 90,
                ganador: Lado::Defensor,
                razon: Razon::TiempoAgotado,
                objetivos: vec![("bandera".into(), None), ("torre".into(), Some(Lado::Atacante))],
                por_escuadra: vec![ResultadoEscuadra { escuadra: 8, desplegados: 10, supervivientes_al_cierre: 3, muertos: 7 }],
                por_heroe: vec![
                    ResultadoHeroe { heroe: 4, participo: true, sobrevivio_al_cierre: false, derrotado: Some(true) },
                    ResultadoHeroe { heroe: 5, participo: true, sobrevivio_al_cierre: true, derrotado: None },
                    ResultadoHeroe { heroe: 6, participo: false, sobrevivio_al_cierre: true, derrotado: Some(false) },
                ],
                version_servidor: "v1".into(),
                carros_perdidos: vec!["0".into(), "2".into()],
                empate: false,
            },
        },
    ];
    for c in comandos {
        let p = Peticion { actor: "ana".into(), admin: false, peticion_id: "z".into(), version_esperada: Some(3), comando: c };
        assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
    }
    let mut b = Peticion::nueva("a", "i", Comando::ReclutarTropa { asentamiento: 1, heroe: 1, tropa: Tropa::Arqueros }).codificar();
    *b.last_mut().unwrap() = 200;
    assert!(Peticion::decodificar(&b).is_err());
    let mut b = Peticion::nueva("a", "i", Comando::ReclutarEnCampamento { heroe: 1, tropa: Tropa::Arqueros, pagar_con: PagarCon::Carro }).codificar();
    *b.last_mut().unwrap() = 7;
    assert!(Peticion::decodificar(&b).is_err());
    let mut b = Peticion::nueva("a", "i", Comando::CrearHeroe { cuenta: "a".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: String::new(), aspecto: Default::default() }).codificar();
    let n = b.len();
    b[n - 5] = 7;
    assert!(Peticion::decodificar(&b).is_err());
    let mut b = Peticion::nueva("a", "i", Comando::UnirseABatalla { heroe: 1, batalla: 1, lado: None, escuadras: vec![] }).codificar();
    *b.last_mut().unwrap() = 9;
    assert!(Peticion::decodificar(&b).is_err());
    let mut b = Peticion::nueva("a", "i", Comando::Atacar { heroe: 1, objetivo: ObjetivoAtaque::Pueblo(3), declara_guerra: false }).codificar();
    let n = b.len();
    b[n - 10] = 9;
    assert!(Peticion::decodificar(&b).is_err());
    let encargo = Comando::EncargarCaravana { caravana: 4, destino: 6, modo: Modo::Ruta, salir_en: None, en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![(8, Parada::default())] };
    assert_eq!(encargo.implicados().asentamientos, vec![6, 8]);
}

#[test]
fn el_ajuste_de_hora_da_la_vuelta_por_el_registro() {
    let p = Peticion::nueva("admin", "h", Comando::AjustarHora { desfase: -3_600_000 }).de_admin();
    assert_eq!(Peticion::decodificar(&p.codificar()).unwrap(), p);
}

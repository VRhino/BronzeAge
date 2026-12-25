use super::*;
use std::collections::BTreeSet;

struct Mundo;

impl Consulta for Mundo {
    fn version(&self) -> u64 {
        5
    }
    fn heroe_de_cuenta(&self, cuenta: &str) -> Option<u64> {
        (cuenta == "ana").then_some(7)
    }
    fn columna_de(&self, heroe: u64) -> Option<u64> {
        (heroe != 99).then_some(heroe * 10)
    }
    fn posicion_de_plaza(&self, plaza: u64) -> Option<Punto> {
        (plaza == 3).then(|| Punto::new(30_000, 40_000))
    }
    fn lugar_de_repostar(&self, heroe: u64) -> Option<Ubicacion> {
        match heroe {
            7 => Some(Ubicacion::Asentamiento(3)),
            8 => Some(Ubicacion::Avanzada(6)),
            _ => None,
        }
    }
    fn campamento_del_heroe(&self, heroe: u64) -> Option<u32> {
        (heroe == 7).then_some(4)
    }
    fn obra(&self, id: u64) -> Option<Obra> {
        match id {
            5 => Some(Obra::Pueblo),
            6 => Some(Obra::Avanzada),
            _ => None,
        }
    }
    fn batalla(&self, uuid: &str) -> Option<u64> {
        (uuid == "uuid-9").then_some(9)
    }
    fn alijo(&self, id: &str) -> Option<u32> {
        (id == "alijo-veta-2").then_some(12)
    }
    fn tecnologia(&self, id: &str) -> Option<u8> {
        (id == "metalurgia_cobre").then_some(2)
    }
}

fn s(x: &str) -> String {
    x.into()
}
fn v(x: &[&str]) -> Vec<String> {
    x.iter().map(|&x| x.into()).collect()
}
fn carga(x: &[(&str, i64)]) -> Option<pb::Cantidades> {
    Some(pb::Cantidades { por_id: x.iter().map(|&(k, n)| (k.into(), n)).collect() })
}
fn pb_punto(x: i64, y: i64) -> Option<pb::Punto> {
    Some(pb::Punto { x, y })
}

macro_rules! orden {
    ($v:ident, $t:ident $(,)?) => {
        Cuerpo::$v(pb::$t::default())
    };
    ($v:ident, $t:ident $(, $campo:ident : $valor:expr)+ $(,)?) => {{
        let mut o = pb::$t::default();
        $(o.$campo = $valor;)+
        Cuerpo::$v(o)
    }};
}

fn en(cuerpo: Cuerpo) -> pb::Orden {
    pb::Orden { peticion_id: "p1".into(), version_esperada: Some(4), cuerpo: Some(cuerpo) }
}

fn traduce(cuerpo: Cuerpo, admin: bool) -> Result<Comando, &'static str> {
    match traducir(&Mundo, &en(cuerpo), "ana", admin, false) {
        Ok(p) => Ok(p.comando),
        Err(r) => match r.resultado {
            crate::comando::Resultado::Rechazada { codigo, .. } => Err(codigo),
            otro => panic!("un rechazo de la traducción es una Rechazada: {otro:?}"),
        },
    }
}

fn codigo_de(r: Result<Peticion, Respuesta>) -> &'static str {
    match r.expect_err("se esperaba un rechazo").resultado {
        crate::comando::Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("un rechazo de la traducción es una Rechazada: {otro:?}"),
    }
}

fn nombre(d: &impl std::fmt::Debug) -> String {
    format!("{d:?}").split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_owned()
}

use asentamiento::orden::Fiesta;
use asentamiento::pueblos::Cultivo;
use asentamiento::Recurso::{Carne, Madera, Oro, Piedra, Trigo};

fn ordenes_traducidas() -> Vec<(Cuerpo, Comando)> {
    use pb::objetivo_mercenario::Tipo as Mercenario;
    use pb::orden_atacar::objetivo::Tipo as Ataca;
    use pb::orden_marchar_a::objetivo::Tipo as Marcha;
    let (h, esc) = (s("heroe-7"), v(&["esc-1", "esc-2"]));
    let madera = || vec![(Madera, 5_000)];
    let tropa = Tropa::MiliciaLanceros;
    let pueblo = || s("pueblo-4");
    vec![
        (orden!(CrearHeroe, OrdenCrearHeroe, display_name: s("Aquiles"), campamento_id: s("camp-4"), class_definition_id: s("dagas"), genero: s("masculino")), Comando::CrearHeroe { cuenta: "ana".into(), campamento: 4, controlador: Controlador::Humano, nombre: Some("Aquiles".into()), clase: "dagas".into(), aspecto: Default::default() }),
        (orden!(ReclutarTropa, OrdenReclutarTropa, asentamiento_id: s("as-3"), heroe_id: h.clone(), tropa_id: s(tropa.nombre()), origen: Some(s("pesants"))), Comando::ReclutarTropa { asentamiento: 3, heroe: 7, tropa }),
        (orden!(ReclutarEnCampamento, OrdenReclutarEnCampamento, tropa_id: s(tropa.nombre()), pagar_con: Some(s("carro"))), Comando::ReclutarEnCampamento { heroe: 7, tropa, pagar_con: PagarCon::Carro }),
        (
            orden!(GuardarLoadout, OrdenGuardarLoadout, loadout_id: Some(s("loadout-12")), display_name: s("Plan B"), squad_ids: esc.clone(), activo: Some(true)),
            Comando::GuardarLoadout { heroe: 7, loadout: Some(12), nombre: "Plan B".into(), escuadras: vec![1, 2], activo: Some(true) },
        ),
        (orden!(BorrarLoadout, OrdenBorrarLoadout, loadout_id: s("loadout-12")), Comando::BorrarLoadout { heroe: 7, loadout: 12 }),
        (
            orden!(RepartirPuntos, OrdenRepartirPuntos, atributos: Some(pb::orden_repartir_puntos::Atributos { fuerza: Some(2), vitalidad: Some(1), ..Default::default() })),
            Comando::RepartirPuntos { heroe: 7, fuerza: 2, destreza: 0, armadura: 0, vitalidad: 1 },
        ),
        (orden!(OrdenarEscuadras, OrdenOrdenarEscuadras, escuadron_ids: v(&["esc-2", "esc-1"])), Comando::OrdenarEscuadras { heroe: 7, escuadras: vec![2, 1] }),
        (orden!(ReponerCedida, OrdenReponerCedida, heroe_id: h.clone(), escuadra_id: s("esc-4")), Comando::ReponerCedida { heroe: 7, escuadra: 4 }),
        (orden!(ElegirFormacion, OrdenElegirFormacion, escuadron_id: s("esc-2"), formacion: s("testudo")), Comando::ElegirFormacion { heroe: 7, escuadra: 2, formacion: "testudo".into() }),
        (orden!(EquiparObjeto, OrdenEquiparObjeto, casilla: 4), Comando::EquiparObjeto { heroe: 7, casilla: 4 }),
        (orden!(DesequiparObjeto, OrdenDesequiparObjeto, hueco: s("montura")), Comando::DesequiparObjeto { heroe: 7, hueco: objetos::datos::Hueco::Montura }),
        (orden!(GuardarObjeto, OrdenGuardarObjeto, casilla: 4, cantidad: 3), Comando::GuardarObjeto { heroe: 7, casilla: 4, cantidad: 3 }),
        (orden!(SacarObjeto, OrdenSacarObjeto, casilla: 140, cantidad: 1), Comando::SacarObjeto { heroe: 7, casilla: 140, cantidad: 1 }),
        (orden!(ComprarObjeto, OrdenComprarObjeto, objeto: s("dagas_cobre")), Comando::ComprarObjeto { heroe: 7, objeto: "dagas_cobre".into() }),
        (orden!(VenderObjeto, OrdenVenderObjeto, casilla: 2, cantidad: 5), Comando::VenderObjeto { heroe: 7, casilla: 2, cantidad: 5 }),
        (orden!(ForjarObjeto, OrdenForjarObjeto, objeto: s("dagas_bronce")), Comando::ForjarObjeto { heroe: 7, objeto: "dagas_bronce".into() }),
        (orden!(UsarObjeto, OrdenUsarObjeto, casilla: 3, escuadron_id: Some(s("esc-2"))), Comando::UsarObjeto { heroe: 7, casilla: 3, escuadra: Some(2) }),
        (orden!(AsignarGuarnicion, OrdenAsignarGuarnicion, squad_id: s("esc-5")), Comando::AsignarGuarnicion { heroe: 7, escuadra: 5 }),
        (orden!(RetirarGuarnicion, OrdenRetirarGuarnicion, squad_id: s("esc-5")), Comando::RetirarGuarnicion { heroe: 7, escuadra: 5 }),
        (orden!(PasarAViveres, OrdenPasarAViveres, cantidad: 25_000), Comando::PasarAViveres { heroe: 7, cantidad: 25_000 }),
        (orden!(AsignarEscolta, OrdenAsignarEscolta, caravana_id: s("car-2"), heroe_id: h.clone(), escuadron_ids: v(&["esc-1"])), Comando::AsignarEscolta { caravana: 2, heroe: 7, escuadras: vec![1] }),
        (orden!(QuitarEscolta, OrdenQuitarEscolta, caravana_id: s("car-2"), heroe_id: h.clone(), escuadron_ids: v(&["esc-1"])), Comando::QuitarEscolta { caravana: 2, heroe: 7, escuadras: Some(vec![1]) }),
        (orden!(Desconectarse, OrdenDesconectarse, heroe_id: h.clone()), Comando::Desconectarse { heroe: 7 }),
        (orden!(Conectarse, OrdenConectarse, heroe_id: h.clone()), Comando::Conectarse { heroe: 7 }),
        (orden!(CerrarSesion, OrdenCerrarSesion, heroe_id: h.clone()), Comando::CerrarSesion { heroe: 7 }),
        (orden!(ComprarEnCampamento, OrdenComprarEnCampamento, recurso: s("trigo"), cantidad: 3_000, campamento_id: Some(s("camp-9"))), Comando::ComprarEnCampamento { heroe: 7, campamento: 9, recurso: Trigo, cantidad: 3_000, pagar_con: None }),
        (orden!(ComprarEnCampamento, OrdenComprarEnCampamento, recurso: s("madera"), cantidad: 2_000, pagar_con: Some(s("carro"))), Comando::ComprarEnCampamento { heroe: 7, campamento: 4, recurso: Madera, cantidad: 2_000, pagar_con: Some(PagarCon::Carro) }),
        (orden!(RepostarEnCampamento, OrdenRepostarEnCampamento, campamento_id: Some(s("camp-9"))), Comando::RepostarEnCampamento { heroe: 7, campamento: 9 }),
        (
            orden!(MarcharA, OrdenMarcharA, heroe_id: h.clone(), objetivo: Some(pb::orden_marchar_a::Objetivo { tipo: Some(Marcha::Punto(pb::Punto { x: 8_000, y: 4_000 })) })),
            Comando::MarcharA { ejercito: 70, destino: Punto::new(8_000, 4_000) },
        ),
        (orden!(EstacionarEjercito, OrdenEstacionarEjercito, ejercito_id: s("ej-3")), Comando::Estacionar { ejercito: 3 }),
        (orden!(MarchaForzada, OrdenMarchaForzada, ejercito_id: s("ej-3"), activa: true), Comando::MarchaForzada { ejercito: 3, activa: true }),
        (orden!(ControlarReloj, OrdenControlarReloj, accion: s("fijar_factor"), factor_milesimas: Some(600_000)), Comando::Reloj(AccionReloj::FijarFactor(600_000))),
        (orden!(Fundar, OrdenFundar), Comando::Fundar { ejercito: 70, calle: None }),
        (orden!(Fundar, OrdenFundar, calle_mayor: pb::EjeDeCalle::NorteSur.into()), Comando::Fundar { ejercito: 70, calle: Some(trazado::Eje::NorteSur) }),
        (orden!(Fundar, OrdenFundar, calle_mayor: pb::EjeDeCalle::EsteOeste.into()), Comando::Fundar { ejercito: 70, calle: Some(trazado::Eje::EsteOeste) }),
        (
            orden!(SalirAlMundo, OrdenSalirAlMundo, asentamiento_id: s("as-3"), heroe_id: h.clone(), escuadron_ids: esc.clone(), carga: carga(&[("madera", 5_000)])),
            Comando::SalirAlMundo { asentamiento: 3, heroe: 7, escuadras: vec![1, 2], carga: madera() },
        ),
        (
            orden!(MovilizarEjercito, OrdenMovilizarEjercito, asentamiento_id: s("as-3"), heroe_id: h.clone(), escuadron_ids: esc.clone(), politica_de_union: Some(s("preguntar")), carga: carga(&[("madera", 5_000)]), caravana_fundacion_id: Some(s("car-8"))),
            Comando::MovilizarEjercito { asentamiento: 3, heroe: 7, escuadras: vec![1, 2], carga: madera(), politica: Politica::Preguntar, caravana_fundacion: Some(8) },
        ),
        (
            orden!(SalirDelCampamento, OrdenSalirDelCampamento, campamento_id: s("camp-4"), heroe_id: h.clone(), escuadron_ids: esc.clone(), carga: carga(&[("madera", 5_000)])),
            Comando::SalirDelCampamento { campamento: 4, heroe: 7, escuadras: vec![1, 2], carga: madera(), politica: Politica::Rechazar, caravana_fundacion: None },
        ),
        (orden!(EntrarEnAsentamiento, OrdenEntrarEnAsentamiento, asentamiento_id: s("as-3"), heroe_id: h.clone()), Comando::EntrarEnAsentamiento { asentamiento: 3, heroe: 7 }),
        (orden!(SalirDeAsentamiento, OrdenSalirDeAsentamiento, asentamiento_id: s("as-3"), heroe_id: h.clone()), Comando::SalirDeAsentamiento { asentamiento: 3, heroe: 7 }),
        (orden!(Guarnecer, OrdenGuarnecer, asentamiento_id: s("as-3"), heroe_id: h.clone()), Comando::Guarnecer { asentamiento: 3, heroe: 7 }),
        (orden!(EntrarEnCampamento, OrdenEntrarEnCampamento, campamento_id: s("camp-4"), heroe_id: h.clone()), Comando::EntrarEnCampamento { campamento: 4, heroe: 7 }),
        (
            orden!(UnirseAEjercito, OrdenUnirseAEjercito, ejercito_id: s("ej-3"), asentamiento_id: s("as-3"), heroe_id: h.clone(), escuadron_ids: esc.clone()),
            Comando::UnirseAEjercito { asentamiento: 3, heroe: 7, ejercito: 3, escuadras: vec![1, 2], carga: vec![] },
        ),
        (orden!(UnirseEnCampo, OrdenUnirseEnCampo, ejercito_id: s("ej-3"), heroe_id: h.clone()), Comando::UnirseEnCampo { heroe: 7, ejercito: 3 }),
        (
            orden!(ResponderPeticionDeUnion, OrdenResponderPeticionDeUnion, ejercito_id: s("ej-3"), heroe_id: h.clone(), solicitante_id: s("heroe-8"), aceptar: true),
            Comando::ResponderPeticionDeUnion { heroe: 7, ejercito: 3, solicitante: 8, aceptar: true },
        ),
        (orden!(ResponderMudanzaAlFundar, OrdenResponderMudanzaAlFundar, heroe_id: h.clone(), mudarse: true), Comando::ResponderMudanzaAlFundar { heroe: 7, mudarse: true }),
        (orden!(CancelarFundacionPendiente, OrdenCancelarFundacionPendiente, heroe_id: h.clone()), Comando::CancelarFundacionPendiente { heroe: 7 }),
        (orden!(SepararseDelEjercito, OrdenSepararseDelEjercito, heroe_id: h.clone()), Comando::SepararseDelEjercito { heroe: 7 }),
        (orden!(CederLiderazgo, OrdenCederLiderazgo, ejercito_id: s("ej-3"), heroe_id: h.clone(), sucesor_id: s("heroe-8")), Comando::CederLiderazgo { heroe: 7, sucesor: 8 }),
        (orden!(OrganizarEjercito, OrdenOrganizarEjercito, heroe_id: h.clone(), politica_de_union: s("aceptar")), Comando::OrganizarEjercito { heroe: 7, politica: Politica::Aceptar }),
        (orden!(CancelarFormacion, OrdenCancelarFormacion, heroe_id: h.clone()), Comando::CancelarFormacion { heroe: 7 }),
        (orden!(Repostar, OrdenRepostar, heroe_id: h.clone(), lugar_id: Some(s("as-3"))), Comando::Repostar { heroe: 7, asentamiento: 3 }),
        (orden!(Repostar, OrdenRepostar, heroe_id: h.clone(), lugar_id: Some(s("av-6"))), Comando::RepostarEnAvanzada { heroe: 7, avanzada: 6 }),
        (
            orden!(ConvocarEjercito, OrdenConvocarEjercito, heroe_id: h.clone(), politica_de_union: s("aceptar"), escuadron_ids: esc.clone(), carga: carga(&[("madera", 5_000)])),
            Comando::ConvocarEjercito { heroe: 7, escuadras: vec![1, 2], carga: madera(), politica: Politica::Aceptar },
        ),
        (
            orden!(UnirseAConvocatoria, OrdenUnirseAConvocatoria, heroe_id: h.clone(), convocatoria_id: s("conv-2"), escuadron_ids: esc.clone(), carga: carga(&[("madera", 5_000)])),
            Comando::UnirseAConvocatoria { heroe: 7, convocatoria: 2, escuadras: vec![1, 2], carga: madera() },
        ),
        (
            orden!(ResponderPeticionDeConvocatoria, OrdenResponderPeticionDeConvocatoria, heroe_id: h.clone(), convocatoria_id: s("conv-2"), solicitante_id: s("heroe-8"), aceptar: false),
            Comando::ResponderPeticionDeConvocatoria { heroe: 7, convocatoria: 2, solicitante: 8, aceptar: false },
        ),
        (
            orden!(CambiarSeleccionDeConvocatoria, OrdenCambiarSeleccionDeConvocatoria, heroe_id: h.clone(), escuadron_ids: esc.clone(), carga: carga(&[("madera", 5_000)])),
            Comando::CambiarSeleccionDeConvocatoria { heroe: 7, escuadras: vec![1, 2], carga: madera() },
        ),
        (orden!(SepararseDeConvocatoria, OrdenSepararseDeConvocatoria, heroe_id: h.clone()), Comando::SepararseDeConvocatoria { heroe: 7 }),
        (orden!(CancelarConvocatoria, OrdenCancelarConvocatoria, heroe_id: h.clone()), Comando::CancelarConvocatoria { heroe: 7 }),
        (orden!(PartirConvocatoria, OrdenPartirConvocatoria, heroe_id: h.clone(), caravana_fundacion_id: Some(s("car-3")), caravanas: vec![pb::CaravanaAlPartir { caravana_id: s("car-2"), carga: carga(&[("madera", 5_000)]) }]), Comando::PartirConvocatoria { heroe: 7, caravana_fundacion: Some(3), caravanas: vec![(2, vec![(Madera, 5_000)])] }),
        (
            orden!(Perseguir, OrdenPerseguir, heroe_id: h.clone(), objetivo: Some(pb::orden_perseguir::Objetivo { tipo: Some(pb::orden_perseguir::objetivo::Tipo::CaravanaId(s("car-2"))) })),
            Comando::Perseguir { heroe: 7, objetivo: Objetivo::Caravana(2) },
        ),
        (orden!(DejarDePerseguir, OrdenDejarDePerseguir, heroe_id: h.clone()), Comando::DejarDePerseguir { heroe: 7 }),
        (
            orden!(Inspeccionar, OrdenInspeccionar, heroe_id: h.clone(), objetivo: Some(pb::orden_inspeccionar::Objetivo { tipo: Some(pb::orden_inspeccionar::objetivo::Tipo::AsentamientoId(s("as-3"))) })),
            Comando::Inspeccionar { heroe: 7, objetivo: Objetivo::Asentamiento(3) },
        ),
        (
            orden!(Atacar, OrdenAtacar, heroe_id: h.clone(), objetivo: Some(pb::orden_atacar::Objetivo { tipo: Some(Ataca::PuebloId(pueblo())) }), declara_guerra: Some(true)),
            Comando::Atacar { heroe: 7, objetivo: ObjetivoAtaque::Pueblo(4), declara_guerra: true },
        ),
        (
            orden!(RecuperarEstructura, OrdenRecuperarEstructura, heroe_id: h.clone(), estructura: Some(pb::orden_recuperar_estructura::Estructura::PuebloId(pueblo()))),
            Comando::RecuperarEstructura { heroe: 7, objetivo: ObjetivoAtaque::Pueblo(4) },
        ),
        (
            orden!(RecuperarEstructura, OrdenRecuperarEstructura, heroe_id: h.clone(), estructura: Some(pb::orden_recuperar_estructura::Estructura::AvanzadaId(s("av-6")))),
            Comando::RecuperarEstructura { heroe: 7, objetivo: ObjetivoAtaque::Avanzada(6) },
        ),
        (orden!(UnirseABatalla, OrdenUnirseABatalla, heroe_id: h.clone(), battle_id: s("uuid-9"), lado: Some(s("defensor"))), Comando::UnirseABatalla { heroe: 7, batalla: 9, lado: Some(Lado::Defensor), escuadras: vec![] }),
        (orden!(UnirseABatalla, OrdenUnirseABatalla, heroe_id: h.clone(), battle_id: s("uuid-9"), escuadron_ids: esc.clone()), Comando::UnirseABatalla { heroe: 7, batalla: 9, lado: None, escuadras: vec![1, 2] }),
        (orden!(CancelarBatalla, OrdenCancelarBatalla, battle_id: s("uuid-9")), Comando::CancelarBatalla { heroe: 7, batalla: 9 }),
        (orden!(BajarseDeBatalla, OrdenBajarseDeBatalla, battle_id: s("uuid-9")), Comando::BajarseDeBatalla { heroe: 7, batalla: 9 }),
        (orden!(ElegirEscuadrasDeBatalla, OrdenElegirEscuadrasDeBatalla, battle_id: s("uuid-9"), escuadron_ids: esc.clone()), Comando::ElegirEscuadrasDeBatalla { heroe: 7, batalla: 9, escuadras: vec![1, 2] }),
        (orden!(ColocarAvanzada, OrdenColocarAvanzada, asentamiento_id: s("as-3"), heroe_id: h.clone(), posicion: pb_punto(1_000, 2_000)), Comando::ColocarAvanzada { asentamiento: 3, heroe: 7, posicion: Punto::new(1_000, 2_000) }),
        (orden!(EntregarEnObra, OrdenEntregarEnObra, heroe_id: h.clone(), obra_id: s("obra-6"), materiales: carga(&[("madera", 1)])), Comando::EntregarMaterialesAAvanzada { ejercito: 70, avanzada: 6 }),
        (orden!(EntregarEnObra, OrdenEntregarEnObra, heroe_id: h.clone(), obra_id: s("obra-5")), Comando::EntregarMateriales { ejercito: 70, pueblo: 5 }),
        (orden!(CancelarObra, OrdenCancelarObra, heroe_id: h.clone(), obra_id: s("obra-6")), Comando::CancelarObraDeAvanzada { heroe: 7, avanzada: 6 }),
        (orden!(CancelarObra, OrdenCancelarObra, heroe_id: h.clone(), obra_id: s("obra-5")), Comando::CancelarObraDePueblo { pueblo: 5 }),
        (orden!(MejorarAvanzada, OrdenMejorarAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6")), Comando::MejorarAvanzada { heroe: 7, avanzada: 6 }),
        (orden!(RepararAvanzada, OrdenRepararAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6")), Comando::RepararAvanzada { heroe: 7, avanzada: 6 }),
        (orden!(DestruirAvanzada, OrdenDestruirAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6")), Comando::DestruirAvanzada { heroe: 7, avanzada: 6 }),
        (orden!(ElegirTropaDeAvanzada, OrdenElegirTropaDeAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6"), tropa_id: s(tropa.nombre())), Comando::ElegirTropaDeAvanzada { heroe: 7, avanzada: 6, tropa }),
        (orden!(GuarnecerAvanzada, OrdenGuarnecerAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6"), escuadron_ids: esc.clone()), Comando::GuarnecerAvanzada { heroe: 7, avanzada: 6, escuadras: vec![1, 2] }),
        (orden!(RetirarDeAvanzada, OrdenRetirarDeAvanzada, heroe_id: h.clone(), avanzada_id: s("av-6"), escuadron_ids: esc.clone()), Comando::RetirarDeAvanzada { heroe: 7, avanzada: 6, escuadras: vec![1, 2] }),
        (orden!(DepositarEnAvanzada, OrdenDepositarEnAvanzada, ejercito_id: s("ej-3"), avanzada_id: s("av-6"), recurso: s("oro"), cantidad: 9_000), Comando::DepositarEnAvanzada { ejercito: 3, avanzada: 6, recurso: Oro, cantidad: 9_000 }),
        (orden!(PlantarCerco, OrdenPlantarCerco, heroe_id: h.clone(), asentamiento_id: s("as-3"), declara_guerra: Some(true)), Comando::PlantarCerco { heroe: 7, asentamiento: 3, declara_guerra: true }),
        (orden!(LevantarCerco, OrdenLevantarCerco, heroe_id: h.clone(), cerco_id: s("cerco-6")), Comando::LevantarCerco { heroe: 7, cerco: 6 }),
        (orden!(EntrarEnCerco, OrdenEntrarEnCerco, cerco_id: s("cerco-6"), heroe_id: h.clone()), Comando::EntrarEnCerco { cerco: 6, heroe: 7 }),
        (orden!(SalirDeCerco, OrdenSalirDeCerco, cerco_id: s("cerco-6"), heroe_id: h.clone()), Comando::SalirDeCerco { cerco: 6, heroe: 7 }),
        (orden!(GuarnecerCerco, OrdenGuarnecerCerco, heroe_id: h.clone(), cerco_id: s("cerco-6"), escuadron_ids: esc.clone()), Comando::GuarnecerCerco { heroe: 7, cerco: 6, escuadras: vec![1, 2] }),
        (orden!(RetirarDeCerco, OrdenRetirarDeCerco, heroe_id: h.clone(), cerco_id: s("cerco-6"), escuadron_ids: esc.clone()), Comando::RetirarDeCerco { heroe: 7, cerco: 6, escuadras: vec![1, 2] }),
        (orden!(DepositarEnCerco, OrdenDepositarEnCerco, ejercito_id: s("ej-3"), cerco_id: s("cerco-6"), recurso: s("trigo"), cantidad: 9_000), Comando::DepositarEnCerco { ejercito: 3, cerco: 6, recurso: Trigo, cantidad: 9_000 }),
        (orden!(Repostar, OrdenRepostar, heroe_id: h.clone(), lugar_id: Some(s("cerco-6"))), Comando::RepostarEnCerco { heroe: 7, cerco: 6 }),
        (orden!(AmpliarAlmacenDeCerco, OrdenAmpliarAlmacenDeCerco, heroe_id: h.clone(), cerco_id: s("cerco-6")), Comando::AmpliarAlmacenDeCerco { heroe: 7, cerco: 6 }),
        (orden!(ArmarEnCerco, OrdenArmarEnCerco, heroe_id: h.clone(), cerco_id: s("cerco-6"), arma: pb::ArmaDeAsedio::ArmaTorre as i32), Comando::ArmarEnCerco { heroe: 7, cerco: 6, arma: Arma::Torre }),
        (orden!(FijarHoraDeAsalto, OrdenFijarHoraDeAsalto, heroe_id: h.clone(), faccion_id: s("f-1"), hora: 20), Comando::FijarHoraDeAsalto { heroe: 7, faccion: 1, hora: 20 }),
        (
            orden!(ElegirFinDeCerco, OrdenElegirFinDeCerco, heroe_id: h.clone(), cerco_id: s("cerco-6"), fin: pb::FinDeAsalto::FinVasalla as i32, tributo_recurso: Some(s("oro")), tributo_por_minuto: Some(5)),
            Comando::ElegirFinDeCerco { heroe: 7, cerco: 6, fin: FinDeAsalto::Vasalla, tributo: Some((Oro, 5)) },
        ),
        (orden!(RepararBrecha, OrdenRepararBrecha, asentamiento_id: s("as-3"), cargo: s("maestroObras"), brecha: 2), Comando::RepararBrecha { asentamiento: 3, cargo: Cargo::MaestroObras, brecha: 2 }),
        (orden!(Atacar, OrdenAtacar, heroe_id: h.clone(), objetivo: Some(pb::orden_atacar::Objetivo { tipo: Some(pb::orden_atacar::objetivo::Tipo::CercoId(s("cerco-6"))) })), Comando::Atacar { heroe: 7, objetivo: ObjetivoAtaque::Cerco(6), declara_guerra: false }),
        (orden!(EntrarEnAvanzada, OrdenEntrarEnAvanzada, avanzada_id: s("av-6"), heroe_id: h.clone()), Comando::EntrarEnAvanzada { avanzada: 6, heroe: 7 }),
        (orden!(SalirDeAvanzada, OrdenSalirDeAvanzada, avanzada_id: s("av-6"), heroe_id: h.clone()), Comando::SalirDeAvanzada { avanzada: 6, heroe: 7 }),
        (
            orden!(FijarPuerta, OrdenFijarPuerta, asentamiento_id: s("as-3"), heroe_id: h.clone(), cerrada_a: v(&["enemigos", "neutrales"])),
            Comando::FijarPuerta { heroe: 7, asentamiento: 3, cerrada_a: politica::Grupos::de([politica::Grupo::Neutrales, politica::Grupo::Enemigos]) },
        ),
        (
            orden!(VetarJugador, OrdenVetarJugador, asentamiento_id: s("as-3"), heroe_id: h.clone(), vetado_id: s("heroe-9"), vetar: true),
            Comando::VetarJugador { heroe: 7, asentamiento: 3, vetado: 9, vetar: true },
        ),
        (
            orden!(AsignarCargoLocal, OrdenAsignarCargoLocal, asentamiento_id: s("as-3"), cargo: s("tesorero"), heroe_id: s("heroe-9")),
            Comando::AsignarCargoLocal { heroe: 7, asentamiento: 3, cargo: Cargo::Tesorero, designado: 9 },
        ),
        (orden!(ComprometerRecinto, OrdenComprometerRecinto, asentamiento_id: s("as-3"), cargo: s("gobernador"), nivel: s("2")), Comando::ComprometerRecinto { asentamiento: 3, cargo: Cargo::Gobernador, nivel: 2 }),
        (orden!(MejorarRecinto, OrdenMejorarRecinto, asentamiento_id: s("as-3"), cargo: s("maestroObras"), recinto_id: s("recinto-3-1")), Comando::MejorarRecinto { asentamiento: 3, cargo: Cargo::MaestroObras, recinto: 1 }),
        (orden!(AbandonarRecinto, OrdenAbandonarRecinto, asentamiento_id: s("as-3"), recinto_id: s("recinto-3-1")), Comando::AbandonarRecinto { asentamiento: 3, recinto: 1 }),
        (
            orden!(ComprarMirada, OrdenComprarMirada, origen: Some(pb::orden_comprar_mirada::Origen { tipo: s("campamento"), id: s("camp-2") }), centro: Some(pb::Punto { x: 40_000, y: 9_000 })),
            Comando::ComprarMirada { heroe: 7, origen: OrigenIntel::Campamento(2), centro: Punto::new(40_000, 9_000) },
        ),
        (
            orden!(ComprarInformePlaza, OrdenComprarInformePlaza, origen: Some(pb::orden_comprar_informe_plaza::Origen { tipo: s("asentamiento"), id: s("as-3") }), asentamiento_id: s("as-8")),
            Comando::ComprarInformePlaza { heroe: 7, origen: OrigenIntel::Plaza(3), asentamiento: 8 },
        ),
        (orden!(ComprarInformeRegion, OrdenComprarInformeRegion, asentamiento_id: s("as-3"), tipo: s("plazas")), Comando::ComprarInformeRegion { heroe: 7, asentamiento: 3, tipo: TipoInformeRegion::Plazas }),
        (orden!(ComprarInformeRegion, OrdenComprarInformeRegion, asentamiento_id: s("as-3"), tipo: s("ordenes")), Comando::ComprarInformeRegion { heroe: 7, asentamiento: 3, tipo: TipoInformeRegion::Ordenes }),
        (
            orden!(ComprarRumor, OrdenComprarRumor, origen: Some(pb::orden_comprar_rumor::Origen { tipo: s("campamento"), id: s("camp-2") }), tipo: s("vetas_estano")),
            Comando::ComprarRumor { heroe: 7, origen: OrigenIntel::Campamento(2), tipo: TipoRumor::VetasEstano },
        ),
        (orden!(AnadirEdificioManualmente, OrdenAnadirEdificioManualmente, asentamiento_id: s("as-3"), cargo: s("gobernador"), tipo: s("granja")), Comando::AnadirEdificio { asentamiento: 3, tipo: Tipo::Granja }),
        (orden!(QuitarDeCola, OrdenQuitarDeCola, asentamiento_id: s("as-3"), cargo: s("gobernador"), edificio_id: s("ed-3-7")), Comando::QuitarDeCola { asentamiento: 3, edificio: 7 }),
        (orden!(CancelarConstruccion, OrdenCancelarConstruccion, asentamiento_id: s("as-3"), cargo: s("maestroObras"), edificio_id: s("ed-3-7")), Comando::CancelarConstruccion { asentamiento: 3, edificio: 7 }),
        (orden!(MoverEnCola, OrdenMoverEnCola, asentamiento_id: s("as-3"), cargo: s("gobernador"), edificio_id: s("ed-3-7"), direccion: s("abajo")), Comando::MoverEnCola { asentamiento: 3, edificio: 7, arriba: false }),
        (orden!(MejorarEdificioAhora, OrdenMejorarEdificioAhora, asentamiento_id: s("as-3"), cargo: s("maestroObras"), edificio_id: s("ed-3-7")), Comando::MejorarEdificio { asentamiento: 3, edificio: 7 }),
        (orden!(AsignarBuey, OrdenAsignarBuey, asentamiento_id: s("as-3"), cargo: s("gobernador"), edificio_id: s("ed-3-7")), Comando::AsignarBuey { asentamiento: 3, edificio: 7 }),
        (
            orden!(ElegirReceta, OrdenElegirReceta, asentamiento_id: s("as-3"), cargo: s("maestroObras"), edificio_id: s("ed-3-7"), insumo: s("cebada")),
            Comando::ElegirReceta { asentamiento: 3, edificio: 7, insumo: Recurso::Cebada },
        ),
        (orden!(CelebrarFiesta, OrdenCelebrarFiesta, asentamiento_id: s("as-3"), fiesta: s("festival")), Comando::CelebrarFiesta { asentamiento: 3, fiesta: Fiesta::Festival }),
        (orden!(SofocarLevantamiento, OrdenSofocarLevantamiento, heroe_id: s("heroe-7"), asentamiento_id: s("as-3")), Comando::SofocarLevantamiento { heroe: 7, asentamiento: 3 }),
        (orden!(ComprarCabezas, OrdenComprarCabezas, asentamiento_id: s("as-3"), pueblo_id: pueblo(), cantidad: 2_000), Comando::ComprarCabezas { asentamiento: 3, pueblo: 4, cantidad: 2_000 }),
        (orden!(AlternarAutoConstruccion, OrdenAlternarAutoConstruccion, asentamiento_id: s("as-3"), pausada: true), Comando::AlternarAutoConstruccion { asentamiento: 3, pausada: true }),
        (orden!(AlternarReceta, OrdenAlternarReceta, asentamiento_id: s("as-3"), recurso: s("madera"), pausada: true), Comando::AlternarReceta { asentamiento: 3, recurso: Madera, pausada: true }),
        (orden!(PausarConsumo, OrdenPausarConsumo, asentamiento_id: s("as-3"), recurso: s("carne"), pausado: true), Comando::PausarConsumo { asentamiento: 3, recurso: Carne, pausado: true }),
        (
            orden!(PausarConsumo, OrdenPausarConsumo, asentamiento_id: s("as-3"), recurso: s("aceiteSesamo"), pausado: true),
            Comando::PausarConsumo { asentamiento: 3, recurso: Recurso::AceiteSesamo, pausado: true },
        ),
        (
            orden!(ElegirPoliticaAlimentaria, OrdenElegirPoliticaAlimentaria, asentamiento_id: s("as-3"), politica: s("racionamiento")),
            Comando::ElegirPoliticaAlimentaria { asentamiento: 3, politica: PoliticaAlimentaria::Racionamiento },
        ),
        (orden!(CalibrarReservaManual, OrdenCalibrarReservaManual, asentamiento_id: s("as-3"), recurso: s("trigo"), valor: 50_000), Comando::CalibrarReserva { asentamiento: 3, recurso: Trigo, valor: 50_000 }),
        (orden!(SolicitarAscenso, OrdenSolicitarAscenso, asentamiento_id: s("as-3")), Comando::SolicitarAscenso { asentamiento: 3 }),
        (orden!(ElegirDecision, OrdenElegirDecision, asentamiento_id: s("as-3"), decision_id: s("leva")), Comando::ElegirDecision { asentamiento: 3, decision: "leva".into() }),
        (
            orden!(ColocarOrdenMercado, OrdenColocarOrdenMercado, asentamiento_id: s("as-3"), tipo: s("venta"), recurso: s("madera"), cantidad: 4_000, precio: Some(1_500)),
            Comando::ColocarOrdenMercado { asentamiento: 3, venta: true, recurso: Madera, cantidad: 4_000, precio: Some(1_500), a_cambio: false, duracion: None },
        ),
        (orden!(CancelarOrdenMercado, OrdenCancelarOrdenMercado, orden_id: s("ord-2")), Comando::CancelarOrdenMercado { orden: 2 }),
        (orden!(ComerciarEnPlaza, OrdenComerciarEnPlaza, heroe_id: h.clone(), asentamiento_id: s("as-3"), orden_id: s("ord-2"), cantidad: 4_000), Comando::ComerciarEnPlaza { ejercito: 70, orden: 2, cantidad: 4_000 }),
        (orden!(ColocarOrdenMercado, OrdenColocarOrdenMercado, asentamiento_id: s("as-3"), tipo: s("compra"), recurso: s("cobre"), cantidad: 4_000, a_cambio: true, duracion_ms: Some(86_400_000)), Comando::ColocarOrdenMercado { asentamiento: 3, venta: false, recurso: asentamiento::Recurso::Cobre, cantidad: 4_000, precio: None, a_cambio: true, duracion: Some(86_400_000) }),
        (orden!(ComerciarACambio, OrdenComerciarACambio, heroe_id: h.clone(), asentamiento_id: s("as-3"), orden_venta_id: s("ord-2"), orden_compra_id: s("ord-3"), cantidad: 4_000), Comando::ComerciarACambio { ejercito: 70, venta: 2, compra: 3, cantidad: 4_000 }),
        (orden!(CrearCaravana, OrdenCrearCaravana, asentamiento_id: s("as-3")), Comando::CrearCaravana { asentamiento: 3 }),
        (orden!(AgregarCarroCaravana, OrdenAgregarCarroCaravana, caravana_id: s("car-2"), tipo_carro: s("reforzado")), Comando::AnadirCarro { caravana: 2, tipo: TipoCarro::Reforzado }),
        (orden!(ComprarAnimalCaravana, OrdenComprarAnimalCaravana, caravana_id: s("car-2"), carro_indice: 1, tipo_animal: s("camello")), Comando::AnadirAnimal { caravana: 2, carro: 1, animal: Animal::Camello }),
        (orden!(MoverCarroCaravana, OrdenMoverCarroCaravana, desde_caravana_id: s("car-2"), hacia_caravana_id: s("car-3"), carro_indice: 1), Comando::MoverCarro { de: 2, a: 3, carro: 1 }),
        (orden!(QuitarCarroCaravana, OrdenQuitarCarroCaravana, caravana_id: s("car-2"), carro_indice: 1), Comando::QuitarCarro { caravana: 2, carro: 1 }),
        (orden!(AsignarCarroLibre, OrdenAsignarCarroLibre, caravana_id: s("car-2"), carro_indice: 0), Comando::AsignarCarroLibre { caravana: 2, carro: 0 }),
        (orden!(DestruirCarroLibre, OrdenDestruirCarroLibre, asentamiento_id: s("as-3"), carro_indice: 2), Comando::DestruirCarroLibre { asentamiento: 3, carro: 2 }),
        (orden!(DisolverCaravana, OrdenDisolverCaravana, caravana_id: s("car-2")), Comando::DisolverCaravana { caravana: 2 }),
        (orden!(LlevarCaravanaAlTaller, OrdenLlevarCaravanaAlTaller, caravana_id: s("car-2")), Comando::LlevarCaravanaAlTaller { caravana: 2 }),
        (orden!(TerminarCaravana, OrdenTerminarCaravana, caravana_id: s("car-2")), Comando::TerminarCaravana { caravana: 2 }),
        (orden!(RenombrarCaravana, OrdenRenombrarCaravana, caravana_id: s("car-2"), nombre: s(" La de Tirinto ")), Comando::RenombrarCaravana { caravana: 2, nombre: " La de Tirinto ".into() }),
        (
            orden!(PrepararCaravana, OrdenPrepararCaravana, caravana_id: s("car-2"), heroe_id: h.clone(), destino_asentamiento_id: s("as-4"), carga: carga(&[("madera", 5_000)]), salir_en: Some(9_000)),
            Comando::PrepararCaravana { caravana: 2, destino: 4, carga: madera(), salir_en: Some(9_000), escolta: None },
        ),
        (orden!(CancelarCaravana, OrdenCancelarCaravana, caravana_id: s("car-2")), Comando::CancelarCaravana { caravana: 2 }),
        (
            orden!(MoverCargaCaravanaAparcada, OrdenMoverCargaCaravanaAparcada, heroe_id: h.clone(), caravana_id: s("car-2"), asentamiento_id: s("as-3"), recurso: s("madera"), cantidad: 1_000, sentido: s("descargar")),
            Comando::MoverCargaAparcada { caravana: 2, recurso: Madera, cantidad: 1_000, cargar: false },
        ),
        (orden!(EnviarCaravanaAlOrigen, OrdenEnviarCaravanaAlOrigen, heroe_id: h.clone(), caravana_id: s("car-2"), asentamiento_id: s("as-3")), Comando::EnviarCaravanaAlOrigen { caravana: 2 }),
        (orden!(AdjuntarCaravana, OrdenAdjuntarCaravana, ejercito_id: s("ej-3"), caravana_id: s("car-2"), heroe_id: h.clone()), Comando::AdjuntarCaravana { caravana: 2, ejercito: 3 }),
        (
            orden!(
                EncargarCaravana,
                OrdenEncargarCaravana,
                caravana_id: s("car-2"),
                destino_asentamiento_id: s("as-4"),
                modo: s("ruta"),
                parada_origen: Some(pb::ParadaEncargo { recoger: vec![pb::LineaRecoger { recurso: s("madera"), cantidad: 30_000, precio_max: None }], esperar_existencias: true, ..Default::default() }),
                parada_destino: Some(pb::ParadaEncargo { dejar: vec![pb::LineaDejar { recurso: s("madera"), tope: Some(50_000), precio_min: None }], desechar_sobrante: true, ..Default::default() })
            ),
            Comando::EncargarCaravana {
                caravana: 2,
                destino: 4,
                modo: Modo::Ruta,
                salir_en: None,
                en_origen: Parada { recoger: vec![LineaRecoger { recurso: Madera, cantidad: 30_000, precio_max: None }], esperar_existencias: true, ..Parada::default() },
                en_destino: Parada { dejar: vec![LineaDejar { recurso: Madera, tope: Some(50_000), precio_min: None }], desechar_sobrante: true, ..Parada::default() },
                mas: vec![],
            },
        ),
        (
            orden!(CambiarEncargo, OrdenCambiarEncargo, caravana_id: s("car-2"), destino_asentamiento_id: s("as-5"), salir_en_ms: Some(90_000)),
            Comando::CambiarEncargo { caravana: 2, destino: 5, salir_en: Some(90_000), en_origen: Parada::default(), en_destino: Parada::default(), mas: vec![] },
        ),
        (orden!(CancelarEncargo, OrdenCancelarEncargo, caravana_id: s("car-2")), Comando::CancelarEncargo { caravana: 2 }),
        (orden!(DetenerEncargo, OrdenDetenerEncargo, caravana_id: s("car-2")), Comando::DetenerEncargo { caravana: 2 }),
        (orden!(TomarOrdenADistancia, OrdenTomarOrdenADistancia, asentamiento_id: s("as-3"), orden_id: s("ord-9"), cantidad: 40_000), Comando::TomarOrdenADistancia { asentamiento: 3, orden: 9, cantidad: 40_000 }),
        (orden!(MarcarPueblo, OrdenMarcarPueblo, asentamiento_id: s("as-3"), heroe_id: h.clone(), nodo_id: s("nodo-12")), Comando::MarcarPueblo { asentamiento: 3, nodo: 12 }),
        (orden!(DestruirPueblo, OrdenDestruirPueblo, heroe_id: h.clone(), pueblo_id: pueblo()), Comando::DestruirPueblo { pueblo: 4 }),
        (orden!(ReponerCarroDeAcarreo, OrdenReponerCarroDeAcarreo, heroe_id: h.clone(), pueblo_id: pueblo()), Comando::ReponerCarro { pueblo: 4 }),
        (orden!(MejorarCarroDeAcarreo, OrdenMejorarCarroDeAcarreo, heroe_id: h.clone(), pueblo_id: pueblo()), Comando::MejorarCarro { pueblo: 4 }),
        (orden!(MarcarAldea, OrdenMarcarAldea, asentamiento_id: s("as-3"), heroe_id: h.clone(), punto: pb_punto(1_000, 2_000)), Comando::MarcarAldea { asentamiento: 3, punto: Punto::new(1_000, 2_000), cultivo: Cultivo::Trigo }),
        (orden!(MarcarAldea, OrdenMarcarAldea, asentamiento_id: s("as-3"), heroe_id: h.clone(), punto: pb_punto(1_000, 2_000), cultivo: Some(s("oliva"))), Comando::MarcarAldea { asentamiento: 3, punto: Punto::new(1_000, 2_000), cultivo: Cultivo::Oliva }),
        (orden!(MejorarAldea, OrdenMejorarAldea, heroe_id: h.clone(), pueblo_id: pueblo()), Comando::MejorarAldea { pueblo: 4 }),
        (orden!(EntrarEnPueblo, OrdenEntrarEnPueblo, pueblo_id: pueblo(), heroe_id: h.clone()), Comando::EntrarEnPueblo { pueblo: 4, heroe: 7 }),
        (orden!(GuarnecerPueblo, OrdenGuarnecerPueblo, pueblo_id: pueblo(), escuadron_ids: v(&["esc-1", "esc-2"])), Comando::GuarnecerPueblo { heroe: 7, pueblo: 4, escuadras: vec![1, 2] }),
        (orden!(RetirarDePueblo, OrdenRetirarDePueblo, pueblo_id: pueblo(), escuadron_ids: v(&["esc-2"])), Comando::RetirarDePueblo { heroe: 7, pueblo: 4, escuadras: vec![2] }),
        (orden!(CargarDePueblo, OrdenCargarDePueblo, pueblo_id: pueblo(), recurso: s("trigo"), cantidad: 20_000), Comando::CargarDePueblo { heroe: 7, pueblo: 4, recurso: Trigo, cantidad: 20_000 }),
        (orden!(DejarEnPueblo, OrdenDejarEnPueblo, pueblo_id: pueblo(), recurso: s("trigo"), cantidad: 5_000), Comando::DejarEnPueblo { heroe: 7, pueblo: 4, recurso: Trigo, cantidad: 5_000 }),
        (orden!(SalirDePueblo, OrdenSalirDePueblo, pueblo_id: pueblo(), heroe_id: h.clone()), Comando::SalirDePueblo { pueblo: 4, heroe: 7 }),
        (orden!(Desechar, OrdenDesechar, heroe_id: h.clone(), vehiculo: Some(pb::orden_desechar::Vehiculo::CarroHeroe(true)), recurso: s("madera"), cantidad: 500, confirmar: true),
            Comando::Desechar { heroe: 7, caravana: None, recurso: Madera, cantidad: Some(500) }),
        (orden!(Desechar, OrdenDesechar, heroe_id: h.clone(), vehiculo: Some(pb::orden_desechar::Vehiculo::CaravanaId(s("car-2"))), recurso: s("madera"), todo: true, confirmar: true),
            Comando::Desechar { heroe: 7, caravana: Some(2), recurso: Madera, cantidad: None }),
        (orden!(VaciarCarro, OrdenVaciarCarro, heroe_id: h.clone()), Comando::VaciarCarro { heroe: 7 }),
        (orden!(VolverABase, OrdenVolverABase, heroe_id: h.clone()), Comando::VolverABase { heroe: 7 }),
        (orden!(PedirAmistad, OrdenPedirAmistad, nombre: s("Arkanthos")), Comando::PedirAmistad { heroe: 7, nombre: "Arkanthos".into() }),
        (orden!(ResponderAmistad, OrdenResponderAmistad, heroe_id: s("heroe-9"), si: true), Comando::ResponderAmistad { heroe: 7, de: 9, si: true }),
        (orden!(QuitarAmistad, OrdenQuitarAmistad, heroe_id: s("heroe-9")), Comando::QuitarAmistad { heroe: 7, otro: 9 }),
        (orden!(Bloquear, OrdenBloquear, nombre: s("Arkanthos")), Comando::Bloquear { heroe: 7, nombre: "Arkanthos".into() }),
        (orden!(Desbloquear, OrdenDesbloquear, heroe_id: s("heroe-9")), Comando::Desbloquear { heroe: 7, otro: 9 }),
        (orden!(GuardarEnAlmacenPersonal, OrdenGuardarEnAlmacenPersonal, recurso: s("oro"), cantidad: 30_000), Comando::GuardarEnAlmacenPersonal { heroe: 7, recurso: Oro, cantidad: 30_000 }),
        (orden!(SacarDelAlmacenPersonal, OrdenSacarDelAlmacenPersonal, recurso: s("madera"), cantidad: 5_000), Comando::SacarDelAlmacenPersonal { heroe: 7, recurso: Madera, cantidad: 5_000 }),
        (
            orden!(CargarCaravana, OrdenCargarCaravana, ejercito_id: s("ej-3"), caravana_id: s("car-2"), asentamiento_id: s("as-4"), recurso: s("piedra"), cantidad: 9_000),
            Comando::CargarCaravana { ejercito: 3, caravana: 2, asentamiento: 4, recurso: Piedra, cantidad: 9_000 },
        ),
        (
            orden!(DescargarCaravana, OrdenDescargarCaravana, ejercito_id: s("ej-3"), caravana_id: s("car-2"), asentamiento_id: s("as-4"), recurso: s("piedra"), cantidad: 9_000),
            Comando::DescargarCaravana { ejercito: 3, caravana: 2, asentamiento: 4, recurso: Piedra, cantidad: 9_000 },
        ),
        (orden!(RecuperarEscolta, OrdenRecuperarEscolta, caravana_id: s("car-2"), heroe_id: h.clone()), Comando::RecuperarEscolta { caravana: 2, heroe: 7 }),
        (orden!(ReclamarCaravana, OrdenReclamarCaravana, heroe_id: h.clone(), caravana_id: s("car-2")), Comando::ReclamarCaravana { heroe: 7, caravana: 2, politica: Politica::Rechazar }),
        (orden!(SoltarCaravana, OrdenSoltarCaravana, ejercito_id: s("ej-3"), caravana_id: s("car-2"), heroe_id: h.clone()), Comando::SoltarCaravana { ejercito: 3, caravana: 2, heroe: 7 }),
        (orden!(LlamarCaravanaACasa, OrdenLlamarCaravanaACasa, heroe_id: h.clone(), caravana_id: s("car-2")), Comando::LlamarCaravanaACasa { heroe: 7, caravana: 2 }),
        (orden!(ResponderLlamadaDeCaravana, OrdenResponderLlamadaDeCaravana, heroe_id: h.clone(), caravana_id: s("car-2"), entregar: true), Comando::ResponderLlamadaDeCaravana { heroe: 7, caravana: 2, entregar: true }),
        (orden!(InvitarAGrupo, OrdenInvitarAGrupo, nombre: s("Beto")), Comando::InvitarAGrupo { heroe: 7, nombre: "Beto".into() }),
        (orden!(ResponderInvitacionGrupo, OrdenResponderInvitacionGrupo, grupo_id: s("grupo-9"), si: true), Comando::ResponderInvitacionGrupo { heroe: 7, grupo: 9, si: true }),
        (orden!(PedirEntrarEnGrupo, OrdenPedirEntrarEnGrupo, nombre: s("Beto")), Comando::PedirEntrarEnGrupo { heroe: 7, nombre: "Beto".into() }),
        (orden!(ResponderSolicitudGrupo, OrdenResponderSolicitudGrupo, heroe_id: s("heroe-5"), si: false), Comando::ResponderSolicitudGrupo { heroe: 7, solicitante: 5, si: false }),
        (orden!(SalirDelGrupo, OrdenSalirDelGrupo), Comando::SalirDelGrupo { heroe: 7 }),
        (orden!(ExpulsarDelGrupo, OrdenExpulsarDelGrupo, heroe_id: s("heroe-5")), Comando::ExpulsarDelGrupo { heroe: 7, miembro: 5 }),
        (orden!(PasarMandoDelGrupo, OrdenPasarMandoDelGrupo, heroe_id: s("heroe-5")), Comando::PasarMandoDelGrupo { heroe: 7, miembro: 5 }),
        (orden!(CrearFaccion, OrdenCrearFaccion, nombre: s("Micenas")), Comando::CrearFaccion { heroe: 7, nombre: "Micenas".into(), sigilo: None }),
        (
            orden!(
                CrearFaccion,
                OrdenCrearFaccion,
                nombre: s("Troya"),
                sigilo: Some(pb::orden_crear_faccion::Sigilo {
                    forma_id: s("a"),
                    campo_id: s("b"),
                    emblema_id: s("c"),
                    color_primario_id: s("d"),
                    color_secundario_id: s("e"),
                    color_emblema_id: s("f"),
                    orla_id: s("g"),
                    color_orla_id: s("h"),
                })
            ),
            Comando::CrearFaccion {
                heroe: 7,
                nombre: "Troya".into(),
                sigilo: Some(politica::sigilo::Sigilo {
                    forma: s("a"),
                    campo: s("b"),
                    emblema: s("c"),
                    color_primario: s("d"),
                    color_secundario: s("e"),
                    color_emblema: s("f"),
                    orla: s("g"),
                    color_orla: s("h"),
                }),
            },
        ),
        (orden!(SolicitarIngreso, OrdenSolicitarIngreso, faccion_id: s("f-2")), Comando::SolicitarIngreso { heroe: 7, faccion: 2 }),
        (orden!(AscenderRecluta, OrdenAscenderRecluta, faccion_id: s("f-2"), heroe_id: s("heroe-9")), Comando::AscenderRecluta { heroe: 7, faccion: 2, recluta: 9 }),
        (orden!(ExpulsarDeFaccion, OrdenExpulsarDeFaccion, faccion_id: s("f-2"), heroe_id: s("heroe-9")), Comando::ExpulsarDeFaccion { heroe: 7, faccion: 2, expulsado: 9 }),
        (orden!(FijarPuertaDeFaccion, OrdenFijarPuertaDeFaccion, faccion_id: s("f-2"), puerta: pb::PuertaDeFaccion::Abierta as i32), Comando::FijarPuertaDeFaccion { heroe: 7, faccion: 2, puerta: politica::Admision::Abierta }),
        (orden!(FijarBuscaDeFaccion, OrdenFijarBuscaDeFaccion, faccion_id: s("f-2"), texto: s("gente de armas")), Comando::FijarBuscaDeFaccion { heroe: 7, faccion: 2, texto: s("gente de armas") }),
        (orden!(CancelarSolicitud, OrdenCancelarSolicitud, faccion_id: s("f-2")), Comando::CancelarSolicitud { heroe: 7, faccion: 2 }),
        (orden!(ResponderSolicitud, OrdenResponderSolicitud, faccion_id: s("f-2"), heroe_id: s("heroe-9"), aceptar: true), Comando::ResponderSolicitud { heroe: 7, faccion: 2, solicitante: 9, aceptar: true }),
        (orden!(DejarFaccion, OrdenDejarFaccion), Comando::DejarFaccion { heroe: 7 }),
        (orden!(AsignarRey, OrdenAsignarRey, faccion_id: s("f-2"), heroe_id: s("heroe-9")), Comando::AsignarRey { heroe: 7, faccion: 2, designado: 9 }),
        (orden!(AsignarEmbajador, OrdenAsignarEmbajador, faccion_id: s("f-2"), heroe_id: s("heroe-9")), Comando::AsignarEmbajador { heroe: 7, faccion: 2, designado: 9 }),
        (orden!(CambiarResidencia, OrdenCambiarResidencia, destino_id: s("as-3"), heroe_id: h.clone()), Comando::CambiarResidencia { heroe: 7, asentamiento: 3 }),
        (orden!(ResidirEnCampamento, OrdenResidirEnCampamento, heroe_id: h.clone(), campamento_id: s("camp-4")), Comando::ResidirEnCampamento { heroe: 7, campamento: 4 }),
        (orden!(DejarResidencia, OrdenDejarResidencia, heroe_id: h), Comando::DejarResidencia { heroe: 7 }),
        (orden!(DesignarCapital, OrdenDesignarCapital, faccion_id: s("f-2"), asentamiento_id: s("as-3")), Comando::DesignarCapital { heroe: 7, faccion: 2, asentamiento: 3 }),
        (orden!(RenombrarAsentamiento, OrdenRenombrarAsentamiento, asentamiento_id: s("as-3"), nombre: s(" Tirinto ")), Comando::RenombrarAsentamiento { heroe: 7, asentamiento: 3, nombre: " Tirinto ".into() }),
        (orden!(RenombrarPueblo, OrdenRenombrarPueblo, pueblo_id: s("pueblo-4"), nombre: s(" Tirinto ")), Comando::RenombrarPueblo { heroe: 7, pueblo: 4, nombre: " Tirinto ".into() }),
        (
            orden!(ProponerRelacion, OrdenProponerRelacion, tipo: s("vasallaje"), faccion_a_id: s("f-1"), faccion_b_id: s("f-2"), tributo_recurso: Some(s("madera")), tributo_cantidad: Some(4_000)),
            Comando::ProponerRelacion { heroe: 7, a: 1, b: 2, vasallaje: true, tributo: Some((Recurso::Madera, 4_000)) },
        ),
        (orden!(ResponderRelacion, OrdenResponderRelacion, propuesta_id: s("prop-40"), aceptar: true), Comando::ResponderRelacion { heroe: 7, propuesta: 40, aceptar: true }),
        (orden!(RetirarRelacion, OrdenRetirarRelacion, propuesta_id: s("prop-40")), Comando::RetirarRelacion { heroe: 7, propuesta: 40 }),
        (orden!(DeclararGuerra, OrdenDeclararGuerra, faccion_a_id: s("f-1"), faccion_b_id: s("f-2")), Comando::DeclararGuerra { heroe: 7, a: 1, b: 2 }),
        (orden!(ProponerPaz, OrdenProponerPaz, relacion_id: s("rel-41"), faccion_id: s("f-2")), Comando::ProponerPaz { heroe: 7, relacion: 41, faccion: 2 }),
        (orden!(RomperRelacion, OrdenRomperRelacion, relacion_id: s("rel-41"), iniciador_faccion_id: s("f-1")), Comando::RomperRelacion { heroe: 7, relacion: 41, iniciador: 1 }),
        (orden!(ProponerAcuerdoComercial, OrdenProponerAcuerdoComercial, faccion_a_id: s("f-1"), faccion_b_id: s("f-2")), Comando::ProponerAcuerdoComercial { heroe: 7, a: 1, b: 2 }),
        (orden!(RomperAcuerdoComercial, OrdenRomperAcuerdoComercial, faccion_a_id: s("f-1"), faccion_b_id: s("f-2")), Comando::RomperAcuerdoComercial { heroe: 7, a: 1, b: 2 }),
        (orden!(FijarMisionesUnicas, OrdenFijarMisionesUnicas, catalogo: s("{}")), Comando::FijarMisionesUnicas { catalogo: "{}".into() }),
        (orden!(RebelionVasallo, OrdenRebelionVasallo, relacion_id: s("rel-41")), Comando::RebelionVasallo { heroe: 7, relacion: 41 }),
        (orden!(AdmitirOtrasFacciones, OrdenAdmitirOtrasFacciones, faccion_id: s("f-1"), admitir: true), Comando::AdmitirOtrasFacciones { heroe: 7, faccion: 1, admitir: true }),
        (orden!(AlternarReabastecerAliados, OrdenAlternarReabastecerAliados, asentamiento_id: s("as-3"), permitido: true), Comando::AlternarReabastecerAliados { asentamiento: 3, permitido: true }),
        (orden!(CerrarAlmacenACiudadanos, OrdenCerrarAlmacenACiudadanos, asentamiento_id: s("as-3"), cerrado: true), Comando::CerrarAlmacenACiudadanos { asentamiento: 3, cerrado: true }),
        (orden!(CerrarReclutamientoACiudadanos, OrdenCerrarReclutamientoACiudadanos, asentamiento_id: s("as-3"), cerrado: true), Comando::CerrarReclutamientoACiudadanos { asentamiento: 3, cerrado: true }),
        (orden!(ConfigurarForja, OrdenConfigurarForja, asentamiento_id: s("as-3"), grupo: s("enemigos"), recargo_pct: 200), Comando::ConfigurarForja { asentamiento: 3, grupo: politica::Grupo::Enemigos, abierta: false, recargo_pct: 200 }),
        (orden!(CargarDePlaza, OrdenCargarDePlaza, asentamiento_id: s("as-3"), recurso: s("madera"), cantidad: 20_000), Comando::CargarDePlaza { heroe: 7, asentamiento: 3, recurso: Recurso::Madera, cantidad: 20_000 }),
        (orden!(DejarEnPlaza, OrdenDejarEnPlaza, asentamiento_id: s("as-3"), recurso: s("oro"), cantidad: 3_000), Comando::DejarEnPlaza { heroe: 7, asentamiento: 3, recurso: Recurso::Oro, cantidad: 3_000 }),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), plazo_dias: Some(3)),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Temporal, plazo: Some(3), residencia: None, pagar_con: None },
        ),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("permanente"), residencia_asentamiento_id: Some(s("as-3"))),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(3), pagar_con: None },
        ),
        (orden!(ProrrogarContrato, OrdenProrrogarContrato, mercenario_id: s("heroe-9"), plazo_dias: 7), Comando::ProrrogarContrato { heroe: 7, mercenario: 9, plazo: 7, pagar_con: None }),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), plazo_dias: Some(1), pagar_con: Some(s("almacenPersonal"))),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPersonal) },
        ),
        (orden!(ProrrogarContrato, OrdenProrrogarContrato, mercenario_id: s("heroe-9"), plazo_dias: 3, pagar_con: Some(s("carro"))), Comando::ProrrogarContrato { heroe: 7, mercenario: 9, plazo: 3, pagar_con: Some(PagarCon::Carro) }),
        (orden!(ProrrogarContrato, OrdenProrrogarContrato, mercenario_id: s("heroe-9"), plazo_dias: 3, pagar_con: Some(s("monedas"))), Comando::ProrrogarContrato { heroe: 7, mercenario: 9, plazo: 3, pagar_con: Some(PagarCon::Monedas) }),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), plazo_dias: Some(1), pagar_con: Some(s("almacenPlaza"))),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::AlmacenPlaza) },
        ),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), plazo_dias: Some(1), pagar_con: Some(s("fondoPlaza"))),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::FondoPlaza) },
        ),
        (
            orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), plazo_dias: Some(1), pagar_con: Some(s("monedas"))),
            Comando::ContratarMercenario { heroe: 7, mercenario: 9, trabajo: Trabajo::Temporal, plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::Monedas) },
        ),
        (
            orden!(OrdenarMercenario, OrdenOrdenarMercenario, mercenario_ids: v(&["heroe-9", "heroe-10"]), tipo: s("atacar"), objetivo: Some(pb::ObjetivoMercenario { tipo: Some(Mercenario::CampamentoId(s("band-3"))) })),
            Comando::OrdenarMercenario { heroe: 7, mercenarios: vec![9, 10], tipo: TipoOrden::Atacar, objetivo: ObjetivoMercenario::Bandidos(3) },
        ),
        (orden!(TerminarOrdenMercenario, OrdenTerminarOrdenMercenario, mercenario_ids: v(&["heroe-9", "heroe-10"])), Comando::TerminarOrdenMercenario { heroe: 7, mercenarios: vec![9, 10] }),
        (orden!(MudarMercenario, OrdenMudarMercenario, mercenario_id: s("heroe-9"), asentamiento_id: s("as-4")), Comando::MudarMercenario { heroe: 7, mercenario: 9, plaza: 4 }),
        (orden!(PriorizarSequito, OrdenPriorizarSequito, mercenario_ids: v(&["heroe-10", "heroe-9"])), Comando::PriorizarSequito { heroe: 7, mercenarios: vec![10, 9] }),
        (orden!(DespedirMercenario, OrdenDespedirMercenario, mercenario_id: s("heroe-9")), Comando::DespedirMercenario { heroe: 7, mercenario: 9 }),
        (orden!(ValorarMercenario, OrdenValorarMercenario, mercenario_id: s("heroe-9"), buena: true), Comando::ValorarMercenario { heroe: 7, mercenario: 9, buena: true }),
        (orden!(ElegirPremioDeTropa, OrdenElegirPremioDeTropa, mercenario_id: s("heroe-9"), tropa_id: s("arqueros")), Comando::ElegirPremioDeTropa { heroe: 7, mercenario: 9, tropa: Tropa::Arqueros }),
        (orden!(ProponerCesion, OrdenProponerCesion, mercenario_id: s("heroe-9"), comandante_id: s("heroe-5")), Comando::ProponerCesion { heroe: 7, mercenario: 9, a: 5 }),
        (orden!(ResponderCesion, OrdenResponderCesion, mercenario_id: s("heroe-9"), acepta: true), Comando::ResponderCesion { heroe: 7, mercenario: 9, acepta: true }),
        (orden!(AcabarCesion, OrdenAcabarCesion, mercenario_id: s("heroe-9")), Comando::AcabarCesion { heroe: 7, mercenario: 9 }),
        (orden!(JuramentarMercenario, OrdenJuramentarMercenario, mercenario_id: s("heroe-9")), Comando::Juramentar { heroe: 7, mercenario: 9, pagar_con: None }),
        (orden!(JuramentarMercenario, OrdenJuramentarMercenario, mercenario_id: s("heroe-9"), pagar_con: Some(s("monedas"))), Comando::Juramentar { heroe: 7, mercenario: 9, pagar_con: Some(PagarCon::Monedas) }),
        (orden!(ReponerMercenario, OrdenReponerMercenario, mercenario_id: s("heroe-9")), Comando::ReponerMercenario { heroe: 7, mercenario: 9, escuadra: None }),
        (orden!(ReponerMercenario, OrdenReponerMercenario, mercenario_id: s("heroe-9"), escuadra_id: Some(s("esc-4"))), Comando::ReponerMercenario { heroe: 7, mercenario: 9, escuadra: Some(4) }),
        (orden!(ConfigurarRenovacion, OrdenConfigurarRenovacion, mercenario_id: s("heroe-9"), plazo_dias: Some(3)), Comando::ConfigurarRenovacion { heroe: 7, mercenario: 9, plazo: Some(3) }),
        (orden!(ConfigurarRenovacion, OrdenConfigurarRenovacion, mercenario_id: s("heroe-9")), Comando::ConfigurarRenovacion { heroe: 7, mercenario: 9, plazo: None }),
        (orden!(EquiparAMercenario, OrdenEquiparAMercenario, mercenario_id: s("heroe-9"), casilla: 3), Comando::EquiparAMercenario { heroe: 7, mercenario: 9, casilla: 3 }),
        (orden!(FijarLoadoutDeMercenario, OrdenFijarLoadoutDeMercenario, mercenario_id: s("heroe-9"), squad_ids: v(&["esc-2", "esc-1"])), Comando::FijarLoadoutDeMercenario { heroe: 7, mercenario: 9, escuadras: vec![2, 1] }),
        (orden!(SoltarEquipoDeMercenario, OrdenSoltarEquipoDeMercenario, mercenario_id: s("heroe-9"), hueco: s("casco")), Comando::SoltarEquipoDeMercenario { heroe: 7, mercenario: 9, hueco: objetos::datos::Hueco::Casco }),
        (orden!(ElegirPiezaDeMercenario, OrdenElegirPiezaDeMercenario, mercenario_id: s("heroe-9"), hueco: s("torso")), Comando::ElegirPiezaDeMercenario { heroe: 7, mercenario: 9, hueco: objetos::datos::Hueco::Torso }),
        (
            orden!(RepartirPuntosDeMercenario, OrdenRepartirPuntosDeMercenario, mercenario_id: s("heroe-9"), atributos: Some(pb::orden_repartir_puntos::Atributos { fuerza: Some(2), vitalidad: Some(1), ..Default::default() })),
            Comando::RepartirPuntosDeMercenario { heroe: 7, mercenario: 9, fuerza: 2, destreza: 0, armadura: 0, vitalidad: 1 },
        ),
        (orden!(SoltarLoadoutDeMercenario, OrdenSoltarLoadoutDeMercenario, mercenario_id: s("heroe-9")), Comando::SoltarLoadoutDeMercenario { heroe: 7, mercenario: 9 }),
        (orden!(AnadirMercenarioACaravana, OrdenAnadirMercenarioACaravana, heroe_id: s("heroe-7"), caravana_id: s("car-2"), mercenario_id: s("heroe-9")), Comando::AnadirMercenarioACaravana { heroe: 7, caravana: 2, mercenario: 9 }),
        (orden!(QuitarMercenarioDeCaravana, OrdenQuitarMercenarioDeCaravana, heroe_id: s("heroe-7"), caravana_id: s("car-2"), mercenario_id: s("heroe-9")), Comando::QuitarMercenarioDeCaravana { heroe: 7, caravana: 2, mercenario: 9 }),
        (orden!(EntrarEnCaravana, OrdenEntrarEnCaravana, heroe_id: s("heroe-7"), caravana_id: s("car-2")), Comando::EntrarEnCaravana { heroe: 7, caravana: 2 }),
        (orden!(AnadirAlEjercito, OrdenAnadirAlEjercito, mercenario_id: s("heroe-9")), Comando::AnadirAlEjercito { heroe: 7, mercenario: 9 }),
        (orden!(QuitarDelEjercito, OrdenQuitarDelEjercito, mercenario_id: s("heroe-9")), Comando::QuitarDelEjercito { heroe: 7, mercenario: 9 }),
        (orden!(RecogerDeLaConsigna, OrdenRecogerDeLaConsigna, casilla: 2), Comando::RecogerDeLaConsigna { heroe: 7, casilla: 2 }),
        (
            orden!(AportarARefundacion, OrdenAportarARefundacion, recurso: s("oro"), cantidad: 40_000, lado: s("carro")),
            Comando::AportarARefundacion { heroe: 7, recurso: Oro, cantidad: 40_000, lado: crate::comando::LadoDelFondo::Carro },
        ),
        (
            orden!(RetirarDeRefundacion, OrdenRetirarDeRefundacion, recurso: s("madera"), cantidad: 3_000, lado: s("almacen")),
            Comando::RetirarDeRefundacion { heroe: 7, recurso: Madera, cantidad: 3_000, lado: crate::comando::LadoDelFondo::Almacen },
        ),
        (orden!(ComprarCaravanaDeRefundacion, OrdenComprarCaravanaDeRefundacion), Comando::ComprarCaravanaDeRefundacion { heroe: 7 }),
        (orden!(LanzarCaravanaFundacion, OrdenLanzarCaravanaFundacion, origen_asentamiento_id: s("as-3")), Comando::LanzarCaravanaFundacion { heroe: 7, asentamiento: 3 }),
        (orden!(DesarmarCaravanaFundacion, OrdenDesarmarCaravanaFundacion, caravana_id: s("car-4")), Comando::DesarmarCaravanaFundacion { heroe: 7, caravana: 4 }),
        (orden!(ProponerAnexion, OrdenProponerAnexion, faccion_a_id: s("f-1"), faccion_b_id: s("f-2")), Comando::ProponerAnexion { heroe: 7, absorbente: 1, absorbida: 2 }),
        (orden!(ResponderAnexion, OrdenResponderAnexion, propuesta_id: s("prop-40"), aceptar: true), Comando::ResponderAnexion { heroe: 7, propuesta: 40, aceptar: true }),
        (orden!(RetirarAnexion, OrdenRetirarAnexion, propuesta_id: s("prop-40")), Comando::RetirarAnexion { heroe: 7, propuesta: 40 }),
        (
            orden!(ProponerFusion, OrdenProponerFusion, faccion_a_id: s("f-1"), faccion_b_id: s("f-2"), nuevo_nombre: s(" Argos "), nuevo_rey_id: s("heroe-9")),
            Comando::ProponerFusion { heroe: 7, a: 1, b: 2, nombre: " Argos ".into(), rey: 9 },
        ),
        (orden!(ResponderFusion, OrdenResponderFusion, propuesta_id: s("prop-41"), aceptar: false), Comando::ResponderFusion { heroe: 7, propuesta: 41, aceptar: false }),
        (orden!(RetirarFusion, OrdenRetirarFusion, propuesta_id: s("prop-41")), Comando::RetirarFusion { heroe: 7, propuesta: 41 }),
        (orden!(AbrirAlijo, OrdenAbrirAlijo, alijo_id: s("alijo-veta-2")), Comando::AbrirAlijo { heroe: 7, alijo: 12 }),
        (orden!(ReclamarRecompensa, OrdenReclamarRecompensa, dueno_id: s("as-4"), mision_id: s("A2")), Comando::ReclamarRecompensa { heroe: 7, dueno: crate::misiones::Dueno::Asentamiento(4), mision: "A2".into() }),
        (
            orden!(ColgarEncargo, OrdenColgarEncargo, dueno_id: s("as-4"), objetivo: Some(pb::ObjetivoDeEncargo { tipo: s("porte"), objetivo_id: s("as-5"), recurso: Some(s("piedra")), origen_id: Some(s("as-4")) }), cantidad: 100_000, puestos: 3, plazo_ms: 60_000, paga: Some(pb::PagaDeEncargo { monedas: 100, medallas_heroe: 2, medallas_unidad: 1, planos_2: 1, planos_3: 0 }), texto: s("muralla")),
            Comando::ColgarEncargo { heroe: 7, dueno: crate::estado_encargos::DuenoEncargo::Ciudad(4), objetivo: crate::estado_encargos::ObjetivoEncargo::Porte { recurso: Recurso::Piedra, destino: 5, origen: Some(4) }, cantidad: 100_000, puestos: 3, plazo: 60_000, paga: crate::estado_encargos::Paga { monedas: 100, medallas_heroe: 2, medallas_unidad: 1, planos_2: 1, planos_3: 0 }, texto: "muralla".into() },
        ),
        (orden!(ElegirRama, OrdenElegirRama, rama: s("fundar")), Comando::ElegirRama { heroe: 7, rama: crate::misiones::Rama::Fundar }),
        (orden!(SaltarCapitulo, OrdenSaltarCapitulo, capitulo: 3), Comando::SaltarCapitulo { heroe: 7, capitulo: 3 }),
        (orden!(AceptarEncargo, OrdenAceptarEncargo, encargo_id: s("encargo-9")), Comando::AceptarEncargo { heroe: 7, encargo: 9 }),
        (orden!(DejarEncargo, OrdenDejarEncargo, encargo_id: s("encargo-9")), Comando::DejarEncargo { heroe: 7, encargo: 9 }),
        (orden!(RetirarEncargo, OrdenRetirarEncargo, encargo_id: s("encargo-9")), Comando::RetirarEncargo { heroe: 7, encargo: 9 }),
        (orden!(CobrarEncargo, OrdenCobrarEncargo, encargo_id: s("encargo-9")), Comando::CobrarEncargo { heroe: 7, encargo: 9 }),
        (orden!(PremiarEncargo, OrdenPremiarEncargo, encargo_id: s("encargo-9"), premio: Some(pb::PagaDeEncargo { medallas_heroe: 1, ..Default::default() })), Comando::PremiarEncargo { heroe: 7, encargo: 9, premio: crate::estado_encargos::Paga { medallas_heroe: 1, ..Default::default() } }),
        (orden!(AdoptarTecnologia, OrdenAdoptarTecnologia, faccion_id: s("f-1"), tecnologia_id: s("metalurgia_cobre")), Comando::AdoptarTecnologia { heroe: 7, faccion: 1, tecnologia: 2 }),
        (orden!(EmpezarEpica, OrdenEmpezarEpica, asentamiento_id: s("as-3"), aeda_id: s("aeda-r4"), tecnologia_id: s("metalurgia_cobre")), Comando::EmpezarEpica { heroe: 7, asentamiento: 3, aeda: 4, tecnologia: 2 }),
        (orden!(AbandonarEpica, OrdenAbandonarEpica, asentamiento_id: s("as-3"), aeda_id: s("aeda-r4")), Comando::AbandonarEpica { heroe: 7, asentamiento: 3, aeda: 4 }),
        (
            orden!(ComprarTecnologiaAeda, OrdenComprarTecnologiaAeda, asentamiento_id: s("as-3"), tecnologia_id: s("metalurgia_cobre")),
            Comando::ComprarTecnologiaAeda { heroe: 7, asentamiento: 3, tecnologia: 2 },
        ),
    ]
}

fn ordenes_no_disponibles() -> Vec<Cuerpo> {
    macro_rules! vacias {
        ($($v:ident),* $(,)?) => { vec![$(Cuerpo::$v(Default::default())),*] };
    }
    vacias![
    ]
}

fn n(x: i64) -> Kind {
    Kind::NumberValue(x as f64)
}
fn t(x: &str) -> Kind {
    Kind::StringValue(x.into())
}
fn estructura(campos: Vec<(&str, Kind)>) -> Struct {
    Struct { fields: campos.into_iter().map(|(k, v)| (k.into(), prost_types::Value { kind: Some(v) })).collect() }
}
fn punto_kind(x: i64, y: i64) -> Kind {
    Kind::StructValue(estructura(vec![("x", n(x)), ("y", n(y))]))
}

fn administracion(codigo: &str, campos: Vec<(&str, Kind)>) -> Cuerpo {
    Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(estructura(campos)) })
}

fn ordenes_de_administracion() -> Vec<(Cuerpo, Comando)> {
    let tecnologias = Kind::ListValue(prost_types::ListValue { values: vec![prost_types::Value { kind: Some(t("escudos_ligeros")) }] });
    vec![
        (
            administracion("crear_ejercito", vec![("cuenta", t("ana")), ("faccion_id", t("f-1")), ("posicion", punto_kind(8_000, 9_000)), ("velocidad", n(4_000)), ("viveres", n(350_000))]),
            Comando::CrearEjercito { cuenta: "ana".into(), faccion: 1, posicion: Punto::new(8_000, 9_000), velocidad: 4_000, viveres: 350_000 },
        ),
        (administracion("fijar_nivel_faccion", vec![("faccion_id", t("f-2")), ("nivel", n(3))]), Comando::FijarNivelFaccion { faccion: 2, nivel: 3 }),
        (administracion("dar_caravana_fundacion", vec![("ejercito_id", t("ej-3"))]), Comando::DarCaravanaFundacion { ejercito: 3 }),
        (administracion("fijar_nivel_asentamiento", vec![("asentamiento_id", t("as-3")), ("nivel", n(2))]), Comando::FijarNivelAsentamiento { asentamiento: 3, nivel: 2 }),
        (administracion("fijar_via_rapida", vec![("asentamiento_id", t("as-3")), ("activa", Kind::BoolValue(true))]), Comando::FijarViaRapida { asentamiento: 3, activa: true }),
        (administracion("agrandar_zona", vec![("asentamiento_id", t("as-3"))]), Comando::AgrandarZona { asentamiento: 3 }),
        (administracion("reclamar_parcela", vec![("asentamiento_id", t("as-3"))]), Comando::ReclamarParcela { asentamiento: 3 }),
        (administracion("soltar_parcela", vec![("asentamiento_id", t("as-3")), ("parcela", n(4))]), Comando::SoltarParcela { asentamiento: 3, parcela: 4 }),
        (administracion("dar_recursos", vec![("asentamiento_id", t("as-3")), ("recurso", t("oro")), ("cantidad", n(5_000))]), Comando::DarRecursos { asentamiento: 3, recurso: Oro, cantidad: 5_000 }),
        (administracion("dar_suministro", vec![("ejercito_id", t("ej-3")), ("recurso", t("trigo")), ("cantidad", n(7_000))]), Comando::DarSuministro { ejercito: 3, recurso: Trigo, cantidad: 7_000 }),
        (administracion("dar_almacen_personal", vec![("heroe_id", t("heroe-7")), ("recurso", t("madera")), ("cantidad", n(1_000))]), Comando::DarAlmacenPersonal { heroe: 7, recurso: Madera, cantidad: 1_000 }),
        (administracion("fijar_residencia", vec![("heroe_id", t("heroe-7")), ("residencia", t("camp-4"))]), Comando::FijarResidencia { heroe: 7, residencia: Some(Residencia::Campamento(4)) }),
        (administracion("fijar_tecnologias", vec![("faccion_id", t("f-1")), ("tecnologias", tecnologias)]), Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["escudos_ligeros".into()] }),
        (administracion("fijar_faccion_de_heroe", vec![("heroe_id", t("heroe-7")), ("faccion_id", t("f-1"))]), Comando::FijarFaccionDeHeroe { heroe: 7, faccion: Some(1) }),
        (administracion("colocar_heroe", vec![("heroe_id", t("heroe-7")), ("ubicacion", t("as-3"))]), Comando::ColocarHeroe { heroe: 7, ubicacion: Ubicacion::Asentamiento(3) }),
        (administracion("abrir_asalto", vec![("heroe_id", t("heroe-7")), ("asentamiento_id", t("as-3"))]), Comando::AbrirAsalto { heroe: 7, asentamiento: 3 }),
        (administracion("herir_heroe", vec![("heroe_id", t("heroe-7"))]), Comando::HerirHeroe { heroe: 7 }),
        (administracion("fijar_relacion", vec![("faccion_a_id", t("f-1")), ("faccion_b_id", t("f-2")), ("relacion", t("guerra"))]), Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) }),
        (administracion("colocar_bandidos", vec![("posicion", punto_kind(1_000, 2_000)), ("nivel", n(2))]), Comando::ColocarBandidos { posicion: Punto::new(1_000, 2_000), nivel: 2 }),
        (administracion("dar_escuadra", vec![("heroe_id", t("heroe-7")), ("tropa_id", t("milicia_lanceros")), ("cantidad", n(25))]), Comando::DarEscuadra { heroe: 7, tropa: Tropa::MiliciaLanceros, cantidad: 25 }),
        (administracion("fijar_controlador", vec![("heroe_id", t("heroe-7")), ("controlador", t("bot"))]), Comando::FijarControlador { heroe: 7, controlador: Controlador::Bot }),
        (administracion("dar_monedas", vec![("heroe_id", t("heroe-7")), ("cantidad", n(250))]), Comando::DarMonedas { heroe: 7, cantidad: 250 }),
        (administracion("dar_fondo_monedas", vec![("asentamiento_id", t("as-3")), ("cantidad", n(1_000))]), Comando::DarFondoMonedas { asentamiento: 3, cantidad: 1_000 }),
        (administracion("colocar_aeda", vec![("asentamiento_id", t("as-3"))]), Comando::ColocarAeda { asentamiento: 3, residente: false }),
        (administracion("colocar_aeda", vec![("asentamiento_id", t("as-3")), ("residente", Kind::BoolValue(true))]), Comando::ColocarAeda { asentamiento: 3, residente: true }),
    ]
}

#[test]
fn cada_orden_del_jugador_se_traduce_a_su_comando_con_los_datos_de_la_peticion() {
    for (cuerpo, esperado) in ordenes_traducidas() {
        let p = traducir(&Mundo, &en(cuerpo.clone()), "ana", false, false).unwrap_or_else(|r| panic!("{cuerpo:?}: {r:?}"));
        assert_eq!(p.comando, esperado, "{cuerpo:?}");
        assert_eq!((p.actor.as_str(), p.admin, p.peticion_id.as_str(), p.version_esperada), ("ana", false, "p1", Some(4)));
    }
    assert!(traducir(&Mundo, &en(orden!(Fundar, OrdenFundar)), "ana", true, false).unwrap().admin, "la sesión de administración lo pone en la petición");
}

#[test]
fn el_heroe_de_una_sesion_de_bot_nace_bot_y_el_de_un_jugador_humano() {
    let crear = || orden!(CrearHeroe, OrdenCrearHeroe, display_name: s("Aquiles"), campamento_id: s("camp-4"));
    let controlador = |bot| match traducir(&Mundo, &en(crear()), "ana", false, bot).unwrap().comando {
        Comando::CrearHeroe { controlador, .. } => controlador,
        otro => panic!("{otro:?}"),
    };
    assert_eq!((controlador(true), controlador(false)), (Controlador::Bot, Controlador::Humano));
}

#[test]
fn las_ordenes_sin_comando_en_el_nucleo_se_rechazan_con_un_codigo_estable() {
    let sin_comando = ordenes_no_disponibles();
    assert_eq!(sin_comando.len(), 0);
    for cuerpo in sin_comando {
        assert_eq!(traduce(cuerpo.clone(), false), Err(rechazos::ORDEN_NO_DISPONIBLE), "{cuerpo:?}");
        assert_eq!(traduce(cuerpo.clone(), true), Err(rechazos::ORDEN_NO_DISPONIBLE), "también para el administrador: {cuerpo:?}");
    }
    let vacia = pb::Orden { peticion_id: "p".into(), ..Default::default() };
    assert_eq!(codigo_de(traducir(&Mundo, &vacia, "ana", false, false)), rechazos::ORDEN_NO_SOPORTADA);
    let con_id = |id: String| pb::Orden { peticion_id: id, ..Default::default() };
    assert_eq!(codigo_de(traducir(&Mundo, &con_id("p".repeat(64)), "ana", false, false)), rechazos::ORDEN_NO_SOPORTADA, "llega a mirar el cuerpo");
    assert_eq!(codigo_de(traducir(&Mundo, &con_id("p".repeat(65)), "ana", false, false)), rechazos::PETICION_ID_LARGO);
}

#[test]
fn la_administracion_solo_se_traduce_en_una_sesion_de_administracion() {
    let filas = ordenes_de_administracion();
    assert_eq!(filas.len(), 25);
    for (cuerpo, esperado) in filas {
        assert_eq!(traduce(cuerpo.clone(), true), Ok(esperado), "{cuerpo:?}");
        assert_eq!(traduce(cuerpo.clone(), false), Err(rechazos::NO_AUTORIZADO), "un jugador no administra: {cuerpo:?}");
    }
    let admin = |codigo, campos| traduce(administracion(codigo, campos), true);
    assert_eq!(admin("fijar_residencia", vec![("heroe_id", t("heroe-7"))]), Ok(Comando::FijarResidencia { heroe: 7, residencia: None }));
    assert_eq!(admin("fijar_faccion_de_heroe", vec![("heroe_id", t("heroe-7")), ("faccion_id", Kind::NullValue(0))]), Ok(Comando::FijarFaccionDeHeroe { heroe: 7, faccion: None }));
    assert_eq!(admin("fijar_relacion", vec![("faccion_a_id", t("f-1")), ("faccion_b_id", t("f-2"))]), Ok(Comando::FijarRelacion { a: 1, b: 2, relacion: None }));
    assert_eq!(admin("colocar_heroe", vec![("heroe_id", t("heroe-7")), ("ubicacion", t("ej-3"))]), Ok(Comando::ColocarHeroe { heroe: 7, ubicacion: Ubicacion::Columna(3) }));
    assert_eq!(admin("colocar_heroe", vec![("heroe_id", t("heroe-7")), ("ubicacion", t("camp-1"))]), Ok(Comando::ColocarHeroe { heroe: 7, ubicacion: Ubicacion::Mercenarios(1) }));
    assert_eq!(admin("fijar_residencia", vec![("heroe_id", t("heroe-7")), ("residencia", t("ej-3"))]), Err(rechazos::ORDEN_FORMA_INVALIDA), "la residencia es una plaza o un campamento");
    assert_eq!(admin("herir_heroe", vec![]), Err(rechazos::ORDEN_FORMA_INVALIDA), "falta un parámetro");
    assert_eq!(admin("herir_heroe", vec![("heroe_id", n(7))]), Err(rechazos::ORDEN_FORMA_INVALIDA), "de otro tipo");
    assert_eq!(admin("herir_heroe", vec![("heroe_id", t("pepe"))]), Err(rechazos::HEROE_DESCONOCIDO));
    assert_eq!(admin("fijar_nivel_faccion", vec![("faccion_id", t("f-1")), ("nivel", Kind::NumberValue(2.5))]), Err(rechazos::ORDEN_FORMA_INVALIDA), "un nivel no es fraccionario");
    assert_eq!(admin("fijar_nivel_faccion", vec![("faccion_id", t("f-1")), ("nivel", n(-1))]), Err(rechazos::ORDEN_FORMA_INVALIDA), "ni negativo");
    assert_eq!(admin("dar_recursos", vec![("asentamiento_id", t("as-3")), ("recurso", t("mithril")), ("cantidad", n(1))]), Err(rechazos::ORDEN_FORMA_INVALIDA));
    assert_eq!(admin("hacer_magia", vec![]), Err(rechazos::ORDEN_FORMA_INVALIDA), "un código que no existe");
    let sin_parametros = Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: "agrandar_zona".into(), parametros: None });
    assert_eq!(traduce(sin_parametros, true), Err(rechazos::ORDEN_FORMA_INVALIDA));
}

#[test]
fn lo_que_la_orden_deja_implicito_se_resuelve_preguntando_al_mundo() {
    use pb::orden_marchar_a::objetivo::Tipo as Marcha;
    let h = || s("heroe-7");
    let marcha = |tipo| orden!(MarcharA, OrdenMarcharA, heroe_id: h(), objetivo: Some(pb::orden_marchar_a::Objetivo { tipo: Some(tipo) }));
    assert_eq!(traduce(marcha(Marcha::AsentamientoId(s("as-3"))), false), Ok(Comando::MarcharA { ejercito: 70, destino: Punto::new(30_000, 40_000) }));
    assert_eq!(traduce(marcha(Marcha::AsentamientoId(s("as-9"))), false), Err(rechazos::ASENTAMIENTO_DESCONOCIDO));
    assert_eq!(traduce(orden!(MarcharA, OrdenMarcharA, heroe_id: h()), false), Err(rechazos::ORDEN_FORMA_INVALIDA), "sin objetivo");
    assert_eq!(traduce(orden!(MarcharA, OrdenMarcharA, heroe_id: s("heroe-99"), objetivo: Some(pb::orden_marchar_a::Objetivo { tipo: Some(Marcha::Punto(pb::Punto { x: 1, y: 2 })) })), false), Err(rechazos::HEROE_SIN_COLUMNA));
    let reposta = |heroe: &str| orden!(Repostar, OrdenRepostar, heroe_id: s(heroe));
    assert_eq!(traduce(reposta("heroe-7"), false), Ok(Comando::Repostar { heroe: 7, asentamiento: 3 }));
    assert_eq!(traduce(reposta("heroe-8"), false), Ok(Comando::RepostarEnAvanzada { heroe: 8, avanzada: 6 }));
    assert_eq!(traduce(reposta("heroe-9"), false), Err(rechazos::REPOSTAR_SIN_LUGAR));
    assert_eq!(traduce(orden!(CancelarObra, OrdenCancelarObra, heroe_id: h(), obra_id: s("obra-5")), false), Ok(Comando::CancelarObraDePueblo { pueblo: 5 }));
    assert_eq!(traduce(orden!(EntregarEnObra, OrdenEntregarEnObra, heroe_id: h(), obra_id: s("obra-7")), false), Err(rechazos::OBRA_DE_MAPA_DESCONOCIDA));
    assert_eq!(traduce(orden!(EntregarEnObra, OrdenEntregarEnObra, heroe_id: h(), obra_id: s("pueblo-5")), false), Err(rechazos::OBRA_DE_MAPA_DESCONOCIDA));
    assert_eq!(traduce(orden!(RepostarEnCampamento, OrdenRepostarEnCampamento), false), Ok(Comando::RepostarEnCampamento { heroe: 7, campamento: 4 }));
    assert_eq!(traduce(orden!(ComprarEnCampamento, OrdenComprarEnCampamento, recurso: s("trigo"), cantidad: 1_000), false), Ok(Comando::ComprarEnCampamento { heroe: 7, campamento: 4, recurso: Trigo, cantidad: 1_000, pagar_con: None }));
    for cuerpo in [orden!(Fundar, OrdenFundar), orden!(CancelarBatalla, OrdenCancelarBatalla, battle_id: s("uuid-9")), orden!(RepostarEnCampamento, OrdenRepostarEnCampamento), orden!(PedirAmistad, OrdenPedirAmistad, nombre: s("Arkanthos")), orden!(Bloquear, OrdenBloquear, nombre: s("Arkanthos"))] {
        assert_eq!(codigo_de(traducir(&Mundo, &en(cuerpo), "beto", false, false)), rechazos::HEROE_DESCONOCIDO);
    }
    assert_eq!(traduce(orden!(CancelarBatalla, OrdenCancelarBatalla, battle_id: s("uuid-1")), false), Err(rechazos::BATALLA_NO_EXISTE));
    assert_eq!(traduce(orden!(QuitarEscolta, OrdenQuitarEscolta, caravana_id: s("car-2"), heroe_id: h()), false), Ok(Comando::QuitarEscolta { caravana: 2, heroe: 7, escuadras: None }));
    assert_eq!(traduce(orden!(FijarPuerta, OrdenFijarPuerta, asentamiento_id: s("as-3"), heroe_id: h()), false), Ok(Comando::FijarPuerta { heroe: 7, asentamiento: 3, cerrada_a: politica::Grupos::default() }));
    assert_eq!(
        traduce(orden!(FijarPuerta, OrdenFijarPuerta, asentamiento_id: s("as-3"), heroe_id: h(), cerrada_a: v(&["aedas", "aliados", "aedas"])), false),
        Ok(Comando::FijarPuerta { heroe: 7, asentamiento: 3, cerrada_a: politica::Grupos::de([politica::Grupo::Aliados, politica::Grupo::Aedas]) })
    );
    let destino = Some(pb::orden_movilizar_ejercito::Objetivo { tipo: Some(pb::orden_movilizar_ejercito::objetivo::Tipo::AsentamientoId(s("as-3"))) });
    assert_eq!(traduce(orden!(MovilizarEjercito, OrdenMovilizarEjercito, asentamiento_id: s("as-3"), heroe_id: h(), objetivo: destino), false), Err(rechazos::OBJETIVO_NO_SOPORTADO));
    let destino = Some(pb::orden_salir_del_campamento::Objetivo { tipo: Some(pb::orden_salir_del_campamento::objetivo::Tipo::Punto(pb::Punto { x: 1, y: 2 })) });
    assert_eq!(traduce(orden!(SalirDelCampamento, OrdenSalirDelCampamento, campamento_id: s("camp-1"), heroe_id: h(), objetivo: destino), false), Err(rechazos::OBJETIVO_NO_SOPORTADO));
    assert_eq!(
        traduce(orden!(PrepararCaravana, OrdenPrepararCaravana, caravana_id: s("car-2"), heroe_id: h(), destino_asentamiento_id: s("as-4"), escolta_escuadron_ids: v(&["esc-1", "esc-2"])), false),
        Ok(Comando::PrepararCaravana { caravana: 2, destino: 4, carga: vec![], salir_en: None, escolta: Some((7, vec![1, 2])) })
    );
}

#[test]
fn un_id_sin_la_forma_de_su_entidad_o_un_valor_fuera_de_su_catalogo_se_rechazan_con_su_codigo() {
    use pb::objetivo_mercenario::Tipo as Mercenario;
    use pb::orden_atacar::objetivo::Tipo as Ataca;
    let h = || s("heroe-7");
    let casos: Vec<(Cuerpo, &str)> = vec![
        (orden!(EstacionarEjercito, OrdenEstacionarEjercito, ejercito_id: s("heroe-3")), rechazos::EJERCITO_DESCONOCIDO),
        (orden!(Desconectarse, OrdenDesconectarse, heroe_id: s("ana")), rechazos::HEROE_DESCONOCIDO),
        (orden!(CancelarOrdenMercado, OrdenCancelarOrdenMercado, orden_id: s("acu-1")), rechazos::ORDEN_DESCONOCIDA),
        (orden!(CrearCaravana, OrdenCrearCaravana, asentamiento_id: s("av-1")), rechazos::ASENTAMIENTO_DESCONOCIDO),
        (orden!(MarcarPueblo, OrdenMarcarPueblo, asentamiento_id: s("as-3"), heroe_id: h(), nodo_id: s("12")), rechazos::PUEBLO_NODO_DESCONOCIDO),
        (orden!(QuitarDeCola, OrdenQuitarDeCola, asentamiento_id: s("as-3"), edificio_id: s("ed-4-7")), rechazos::EDIFICIO_DESCONOCIDO),
        (orden!(AsignarBuey, OrdenAsignarBuey, asentamiento_id: s("as-3"), edificio_id: s("ed-4-7")), rechazos::EDIFICIO_DESCONOCIDO),
        (orden!(ElegirReceta, OrdenElegirReceta, asentamiento_id: s("as-3"), edificio_id: s("ed-4-7"), insumo: s("uva")), rechazos::EDIFICIO_DESCONOCIDO),
        (orden!(AbandonarRecinto, OrdenAbandonarRecinto, asentamiento_id: s("as-3"), recinto_id: s("recinto-4-1")), rechazos::MURALLAS_RECINTO_DESCONOCIDO),
        (orden!(AbrirAlijo, OrdenAbrirAlijo, alijo_id: s("alijo-99")), rechazos::ALIJO_DESCONOCIDO),
        (orden!(ResponderInvitacionGrupo, OrdenResponderInvitacionGrupo, grupo_id: s("as-9"), si: true), rechazos::GRUPO_INVITACION_CADUCADA),
        (orden!(ExpulsarDelGrupo, OrdenExpulsarDelGrupo, heroe_id: s("grupo-5")), rechazos::HEROE_DESCONOCIDO),
        (orden!(AdoptarTecnologia, OrdenAdoptarTecnologia, faccion_id: s("f-1"), tecnologia_id: s("no_existe")), rechazos::TECNOLOGIA_DESCONOCIDA),
        (orden!(EmpezarEpica, OrdenEmpezarEpica, asentamiento_id: s("as-3"), aeda_id: s("aeda-4"), tecnologia_id: s("metalurgia_cobre")), rechazos::EPICA_NO_VIVE_AQUI),
        (orden!(EmpezarEpica, OrdenEmpezarEpica, asentamiento_id: s("as-3"), aeda_id: s("aeda-r4"), tecnologia_id: s("no_existe")), rechazos::TECNOLOGIA_DESCONOCIDA),
        (orden!(AbandonarEpica, OrdenAbandonarEpica, asentamiento_id: s("as-3"), aeda_id: s("r4")), rechazos::EPICA_NO_VIVE_AQUI),
        (orden!(ComprarTecnologiaAeda, OrdenComprarTecnologiaAeda, asentamiento_id: s("as-3"), tecnologia_id: s("no_existe")), rechazos::TECNOLOGIA_DESCONOCIDA),
        (orden!(Atacar, OrdenAtacar, heroe_id: h(), objetivo: Some(pb::orden_atacar::Objetivo { tipo: Some(Ataca::CampamentoId(s("camp-1"))) })), rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO),
        (orden!(Atacar, OrdenAtacar, heroe_id: h()), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(OrdenarEscuadras, OrdenOrdenarEscuadras, escuadron_ids: v(&["esc-1", "ej-2"])), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(AlternarReceta, OrdenAlternarReceta, asentamiento_id: s("as-3"), recurso: s("mithril")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(CelebrarFiesta, OrdenCelebrarFiesta, asentamiento_id: s("as-3"), fiesta: s("orgia")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ReclutarTropa, OrdenReclutarTropa, asentamiento_id: s("as-3"), heroe_id: h(), tropa_id: s("dragones")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(DesequiparObjeto, OrdenDesequiparObjeto, hueco: s("anillo")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprometerRecinto, OrdenComprometerRecinto, asentamiento_id: s("as-3"), cargo: s("gobernador"), nivel: s("alto")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ConvocarEjercito, OrdenConvocarEjercito, heroe_id: h(), politica_de_union: s("siempre")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ColocarOrdenMercado, OrdenColocarOrdenMercado, asentamiento_id: s("as-3"), tipo: s("regalo"), recurso: s("madera")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(AgregarCarroCaravana, OrdenAgregarCarroCaravana, caravana_id: s("car-2"), tipo_carro: s("dorado")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarAnimalCaravana, OrdenComprarAnimalCaravana, caravana_id: s("car-2"), carro_indice: -1, tipo_animal: s("buey")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarAnimalCaravana, OrdenComprarAnimalCaravana, caravana_id: s("car-2"), carro_indice: 0, tipo_animal: s("dragon")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(MoverEnCola, OrdenMoverEnCola, asentamiento_id: s("as-3"), edificio_id: s("ed-3-1"), direccion: s("al lado")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(Desechar, OrdenDesechar, heroe_id: h(), recurso: s("madera"), todo: true, confirmar: true), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(Desechar, OrdenDesechar, heroe_id: h(), vehiculo: Some(pb::orden_desechar::Vehiculo::CarroHeroe(true)), recurso: s("madera"), todo: true), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(Desechar, OrdenDesechar, heroe_id: h(), vehiculo: Some(pb::orden_desechar::Vehiculo::CarroHeroe(true)), recurso: s("madera"), cantidad: 500, todo: true, confirmar: true), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(MoverCargaCaravanaAparcada, OrdenMoverCargaCaravanaAparcada, caravana_id: s("car-2"), recurso: s("madera"), sentido: s("tirar")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(EncargarCaravana, OrdenEncargarCaravana, caravana_id: s("car-2"), destino_asentamiento_id: s("as-4"), modo: s("circular")), rechazos::ORDEN_FORMA_INVALIDA),
        (
            orden!(CambiarEncargo, OrdenCambiarEncargo, caravana_id: s("car-2"), destino_asentamiento_id: s("as-4"), parada_destino: Some(pb::ParadaEncargo { dejar: vec![pb::LineaDejar { recurso: s("mithril"), ..Default::default() }], ..Default::default() })),
            rechazos::ORDEN_FORMA_INVALIDA,
        ),
        (orden!(FijarPuerta, OrdenFijarPuerta, asentamiento_id: s("as-3"), heroe_id: h(), cerrada_a: v(&["vecinos"])), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ConfigurarForja, OrdenConfigurarForja, asentamiento_id: s("as-3"), grupo: s("aedas"), abierta: true), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ConfigurarForja, OrdenConfigurarForja, asentamiento_id: s("as-3"), grupo: s("vecinos")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(AsignarCargoLocal, OrdenAsignarCargoLocal, asentamiento_id: s("as-3"), cargo: s("rey"), heroe_id: h()), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(UnirseABatalla, OrdenUnirseABatalla, heroe_id: h(), battle_id: s("uuid-9"), lado: Some(s("espectador"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ReclutarEnCampamento, OrdenReclutarEnCampamento, tropa_id: s("milicia_lanceros"), pagar_con: Some(s("honor"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ReclutarEnCampamento, OrdenReclutarEnCampamento, tropa_id: s("milicia_lanceros"), pagar_con: Some(s("monedas"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarEnCampamento, OrdenComprarEnCampamento, recurso: s("madera"), cantidad: 2_000, campamento_id: Some(s("camp-9")), pagar_con: Some(s("monedas"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(SalirAlMundo, OrdenSalirAlMundo, asentamiento_id: s("as-3"), heroe_id: h(), carga: carga(&[("mithril", 1)])), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ColocarAvanzada, OrdenColocarAvanzada, asentamiento_id: s("as-3"), heroe_id: h()), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarMirada, OrdenComprarMirada, centro: Some(pb::Punto { x: 1, y: 2 })), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarMirada, OrdenComprarMirada, origen: Some(pb::orden_comprar_mirada::Origen { tipo: s("muelle"), id: s("as-3") }), centro: Some(pb::Punto { x: 1, y: 2 })), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarInformePlaza, OrdenComprarInformePlaza, origen: Some(pb::orden_comprar_informe_plaza::Origen { tipo: s("campamento"), id: s("as-3") }), asentamiento_id: s("as-8")), rechazos::CAMPAMENTO_DESCONOCIDO),
        (orden!(ComprarInformeRegion, OrdenComprarInformeRegion, asentamiento_id: s("as-3"), tipo: s("mercenarios")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ComprarRumor, OrdenComprarRumor, origen: Some(pb::orden_comprar_rumor::Origen { tipo: s("campamento"), id: s("camp-2") }), tipo: s("vetas_oro")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(PausarConsumo, OrdenPausarConsumo, asentamiento_id: s("as-3"), recurso: s("ambrosia"), pausado: true), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ElegirPoliticaAlimentaria, OrdenElegirPoliticaAlimentaria, asentamiento_id: s("as-3"), politica: s("festin")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(TomarOrdenADistancia, OrdenTomarOrdenADistancia, asentamiento_id: s("as-3"), orden_id: s("as-9"), cantidad: 1), rechazos::ORDEN_DESCONOCIDA),
        (orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("saquear")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("atacar")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(OrdenarMercenario, OrdenOrdenarMercenario, mercenario_ids: v(&["heroe-9"]), tipo: s("ir_a"), objetivo: Some(pb::ObjetivoMercenario { tipo: Some(Mercenario::AsentamientoId(s("as-3"))) })), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(OrdenarMercenario, OrdenOrdenarMercenario, mercenario_ids: v(&["heroe-9"]), tipo: s("atacar"), objetivo: Some(pb::ObjetivoMercenario { tipo: Some(Mercenario::CampamentoId(s("camp-1"))) })), rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO),
        (orden!(ProrrogarContrato, OrdenProrrogarContrato, mercenario_id: s("heroe-9"), plazo_dias: 300), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ConfigurarRenovacion, OrdenConfigurarRenovacion, mercenario_id: s("heroe-9"), plazo_dias: Some(300)), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ProrrogarContrato, OrdenProrrogarContrato, mercenario_id: s("heroe-9"), plazo_dias: 3, pagar_con: Some(s("trueque"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(ContratarMercenario, OrdenContratarMercenario, mercenario_id: s("heroe-9"), trabajo: s("temporal"), pagar_con: Some(s("tesoro"))), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(OrdenarMercenario, OrdenOrdenarMercenario, mercenario_ids: v(&["heroe-9"]), tipo: s("huir"), objetivo: Some(pb::ObjetivoMercenario { tipo: Some(Mercenario::AsentamientoId(s("as-3"))) })), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(OrdenarMercenario, OrdenOrdenarMercenario, mercenario_ids: v(&["heroe-9", "esc-2"]), tipo: s("guardar"), objetivo: Some(pb::ObjetivoMercenario { tipo: Some(Mercenario::AsentamientoId(s("as-3"))) })), rechazos::HEROE_DESCONOCIDO),
        (orden!(ElegirPremioDeTropa, OrdenElegirPremioDeTropa, mercenario_id: s("heroe-9"), tropa_id: s("dragones")), rechazos::ORDEN_FORMA_INVALIDA),
        (orden!(MarcarAldea, OrdenMarcarAldea, asentamiento_id: s("as-3"), heroe_id: h(), punto: pb_punto(1_000, 2_000), cultivo: Some(s("lino"))), rechazos::ORDEN_FORMA_INVALIDA),
    ];
    for (cuerpo, codigo) in casos {
        assert_eq!(traduce(cuerpo.clone(), false), Err(codigo), "{cuerpo:?}");
    }
    let r = traducir(&Mundo, &en(orden!(EstacionarEjercito, OrdenEstacionarEjercito, ejercito_id: s("x"))), "ana", false, false).unwrap_err();
    assert_eq!(r.version_tras, 5);
}

fn variantes_de_comando() -> BTreeSet<String> {
    include_str!("../../comando.rs")
        .lines()
        .skip_while(|l| *l != "pub enum Comando {")
        .skip(1)
        .take_while(|l| *l != "}")
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|l| l.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn todo_comando_esta_clasificado_y_toda_orden_del_contrato_esta_mapeada_o_es_no_disponible() {
    let del_jugador: BTreeSet<String> = ordenes_traducidas().iter().map(|(_, c)| nombre(c)).collect();
    let de_administracion: BTreeSet<String> = ordenes_de_administracion().iter().map(|(_, c)| nombre(c)).collect();
    let del_servidor_de_batalla: BTreeSet<String> = ["RegistrarAsignacion", "ConfirmarInicio", "RegistrarTokens", "RegistrarSalida", "AplicarResultado"].map(String::from).into();
    let del_servidor: BTreeSet<String> = ["AjustarHora"].map(String::from).into();
    let todos = variantes_de_comando();
    assert_eq!((todos.len(), del_jugador.len(), de_administracion.len(), del_servidor_de_batalla.len()), (297, 267, 24, 5));
    let clasificados: Vec<&String> = del_jugador.iter().chain(&de_administracion).chain(&del_servidor_de_batalla).chain(&del_servidor).collect();
    assert_eq!(clasificados.len(), todos.len(), "una variante en dos orígenes");
    let sin_clasificar: Vec<&String> = todos.iter().filter(|v| !clasificados.contains(v)).collect();
    let inexistentes: Vec<&&String> = clasificados.iter().filter(|v| !todos.contains(**v)).collect();
    assert!(sin_clasificar.is_empty() && inexistentes.is_empty(), "comandos sin clasificar: {sin_clasificar:?}; clasificados que no existen: {inexistentes:?}");

    let tabla = ordenes_traducidas().into_iter().map(|(c, _)| c).chain(ordenes_no_disponibles()).chain(ordenes_de_administracion().into_iter().take(1).map(|(c, _)| c));
    let tabla: BTreeSet<String> = tabla.map(|c| nombre(&c)).collect();
    let proto = include_str!("../../../../../proto/bronzeage/v1/orders.proto");
    let en_el_contrato = proto.lines().skip_while(|l| !l.contains("oneof cuerpo {")).skip(1).take_while(|l| l.trim() != "}").map(str::trim).filter(|l| !l.starts_with("//") && l.ends_with(';')).count();
    assert_eq!((tabla.len(), en_el_contrato), (264, 264), "una orden del contrato sin mapear ni clasificar como no disponible");
}

#[test]
fn cada_comando_de_jugador_y_de_administracion_da_la_vuelta_por_el_registro() {
    for (_, comando) in ordenes_traducidas().into_iter().chain(ordenes_de_administracion()) {
        let p = Peticion::nueva("ana", "x", comando);
        assert_eq!(Peticion::decodificar(&p.codificar()), Ok(p));
    }
}

fn en_el_contrato(variante: &str) -> String {
    let mut s = String::new();
    for (i, c) in variante.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
    }
    s
}

fn quien(a: crate::comando::Autoriza) -> &'static str {
    use crate::comando::Autoriza::*;
    match a {
        Administracion => "administración",
        ServidorDeBatalla => "servidor de batalla",
        SuCuenta => "su cuenta",
        CuentaDelHeroe => "la cuenta del héroe",
        CuentaDelHeroeAunqueFuera => "la cuenta del héroe, aunque esté fuera",
        ReyDeLaFaccion => "la cuenta del héroe, Rey de la Facción",
        AcogeEnLaFaccion => "la cuenta del héroe, Rey, Embajador o Gobernador de la Facción",
        CiudadanoDeLaFaccion => "la cuenta del héroe, ciudadano de la Facción (con Rey, solo él)",
        GobernadorDeLaPlaza => "la cuenta del héroe, Gobernador de la plaza, residente",
        AutoridadDiplomatica => "la cuenta del héroe, Rey o Embajador de la Facción",
        Cargo([asentamiento::Cargo::Gobernador]) => "el Gobernador de la plaza, residente y dentro",
        Cargo([asentamiento::Cargo::Tesorero]) => "el Tesorero de la plaza, residente y dentro",
        Cargo([asentamiento::Cargo::Gobernador, asentamiento::Cargo::MaestroObras]) => "el Gobernador o el Maestro de Obras de la plaza, residente y dentro",
        Cargo([asentamiento::Cargo::Gobernador, asentamiento::Cargo::Tesorero]) => "el Gobernador o el Tesorero de la plaza, residente y dentro",
        Cargo([asentamiento::Cargo::Gobernador, asentamiento::Cargo::General]) => "el Gobernador o un General de la plaza, residente y dentro",
        Cargo([asentamiento::Cargo::Gobernador, asentamiento::Cargo::Tesorero, asentamiento::Cargo::MaestroCaravanas]) => "el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza, residente y dentro",
        Cargo(otros) => unreachable!("sin texto para los cargos {otros:?}"),
        CargoDeLaOrden => "el titular del cargo de la orden, residente y dentro",
        CargoDondeSea([asentamiento::Cargo::Gobernador, asentamiento::Cargo::Tesorero, asentamiento::Cargo::MaestroCaravanas]) => "el Gobernador, el Tesorero o el Maestro de Caravanas de la plaza de origen, residente, esté donde esté",
        CargoDondeSea(otros) => unreachable!("sin texto para los cargos {otros:?}"),
        ResidenteDentro => "un residente de la plaza, dentro",
        OperaAparcada => "un residente del origen, dentro de la plaza donde está aparcada",
        AsignaCargoLocal => "el Rey (Gobernador) o el Gobernador, residente y dentro (los demás)",
        FijaPuerta => "el Gobernador, residente y dentro, o el Rey de la Facción",
        CompraIntel => "la cuenta del héroe; en una plaza, dentro y Rey, Embajador o Gobernador",
        DirigeAedas => "el Rey de la dueña o el Gobernador de la plaza, dentro",
        CompraTecnologiaAeda => "la cuenta del héroe, dentro de la plaza y Rey o Gobernador",
        LiderDeLaColumna => "el Líder de la columna",
        ReclamaMision => "la cuenta del héroe: la suya, de su plaza si es su Gobernador (o residente sin Gobernador), de su Facción si es su Rey",
        ParticipanteDeLaColumna => "un participante de la columna",
    }
}

#[test]
fn la_matriz_de_autorizacion_del_documento_es_la_del_codigo() {
    let doc = include_str!("../../../../../Docs/Mechanics/Proyecciones_Y_Autorizacion.md");
    let bloque = doc.split("<!-- autorizacion -->").nth(1).and_then(|b| b.split("<!-- /autorizacion -->").next()).expect("el documento tiene el bloque de la matriz");
    let sin = |s: &str| s.trim().trim_matches('`').to_owned();
    let documento: BTreeSet<(String, String, String)> = bloque
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let c: Vec<&str> = l.split('|').collect();
            (sin(c[1]), sin(c[2]), c[3].trim().to_owned())
        })
        .collect();
    let quien_da = |c: &Comando| format!("{}{}", quien(c.autoriza()), if c.vale_desde_la_puerta() { " o con su columna a la puerta" } else { "" });
    let mut codigo: BTreeSet<(String, String, String)> = ordenes_traducidas().iter().map(|(o, c)| (en_el_contrato(&nombre(o)), nombre(c), quien_da(c))).collect();
    for (o, c) in ordenes_de_administracion() {
        let Cuerpo::Administracion(a) = o else { unreachable!() };
        codigo.insert((format!("administracion:{}", a.codigo), nombre(&c), quien_da(&c)));
    }
    for (m, c) in [("asignacion", "RegistrarAsignacion"), ("inicio", "ConfirmarInicio"), ("tokens", "RegistrarTokens"), ("salida", "RegistrarSalida"), ("resultado", "AplicarResultado")] {
        codigo.insert((format!("servidor:{m}"), c.to_owned(), "servidor de batalla".to_owned()));
    }
    codigo.extend(ordenes_no_disponibles().iter().map(|o| (en_el_contrato(&nombre(o)), "—".to_owned(), "no disponible".to_owned())));
    let fila = |(o, c, q): &(String, String, String)| format!("| `{o}` | {} | {q} |", if c == "—" { c.clone() } else { format!("`{c}`") });
    let faltan: Vec<String> = codigo.difference(&documento).map(fila).collect();
    let sobran: Vec<String> = documento.difference(&codigo).map(fila).collect();
    assert!(faltan.is_empty() && sobran.is_empty(), "la matriz del documento no es la del código.\nFaltan o no coinciden (como las dice el código):\n{}\nSobran (como las dice el documento):\n{}", faltan.join("\n"), sobran.join("\n"));
    assert_eq!(codigo.len(), 268 + 24 + 5, "cada combinación de orden, comando y permiso, la administración, el servidor de batalla y las no disponibles");
}

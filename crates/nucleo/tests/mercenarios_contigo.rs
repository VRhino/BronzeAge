mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, Orden, TipoOrden, Trabajo};
use contrato::v1::{self as pb, entidad::Cuerpo};
use militar::columna::Politica;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::{Clase, Comando, Nucleo};

const MIN: Instante = MS_POR_MINUTO;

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

fn con_rey_y_mercenario(m: &M) -> (Nucleo, u64, u64) {
    let mut n = mc::nucleo_con_aparicion(m, |_| {});
    let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
    fundar(&mut n, "fundador", 1, sa);
    fundar(&mut n, "gus", 2, sb);
    let mercenario = *n.estado().contratos.ofertas.keys().find(|h| n.heroe(**h).unwrap().heroe.presencia.ubicacion == Ubicacion::Mercenarios(0)).unwrap();
    let r = mc::contratar(&mut n, rey, mercenario, Trabajo::ServicioPersonal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    (n, rey, mercenario)
}

fn donde(n: &Nucleo, heroe: u64) -> Ubicacion {
    n.heroe(heroe).unwrap().heroe.presencia.ubicacion
}

fn juntos(n: &Nucleo, a: u64, b: u64) -> bool {
    donde(n, a) == donde(n, b)
}

fn orden_de(n: &Nucleo, mercenario: u64) -> Option<(TipoOrden, Objetivo)> {
    mc::contrato(n, mercenario).and_then(|c| c.orden).map(|o: Orden| (o.tipo, o.objetivo))
}

fn ordenar(n: &mut Nucleo, rey: u64, mercenario: u64, tipo: TipoOrden, objetivo: Objetivo) {
    mc::ok(n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![mercenario], tipo, objetivo });
}

fn guardar_la_plaza(n: &Nucleo) -> Objetivo {
    Objetivo::Plaza(n.estado().asentamientos.values().find(|a| a.faccion == 1).expect("la plaza del Rey").id)
}

fn alejar(n: &mut Nucleo, rey: u64, mercenario: u64, m: &M) {
    let plaza = guardar_la_plaza(n);
    ordenar(n, rey, mercenario, TipoOrden::Guardar, plaza);
    mc::ok(n, "admin", Comando::SepararseDelEjercito { heroe: mercenario });
    let columna = n.estado().ejercito_de_heroe(mercenario).expect("sale en su columna");
    mc::ok(n, "admin", Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, campamento(&m.0, 0), 20_000, 0) });
    let llegada = n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    n.avanzar_hasta(llegada);
}

fn entrar_juntos(n: &mut Nucleo, rey: u64, mercenario: u64) {
    mc::ok(n, "rey", Comando::EntrarEnCampamento { campamento: 0, heroe: rey });
    n.avanzar_hasta(n.ahora() + MIN);
    assert_eq!((donde(n, rey), donde(n, mercenario)), (Ubicacion::Mercenarios(0), Ubicacion::Mercenarios(0)), "el mercenario entró con su comandante");
}

fn a_la_plaza(n: &mut Nucleo, rey: u64, mercenario: u64) -> u64 {
    let (plaza, destino) = n.estado().asentamientos.values().find(|a| a.faccion == 1).map(|a| (a.id, a.posicion)).expect("la plaza del Rey");
    let columna = n.estado().ejercito_de_heroe(rey).expect("va en su columna");
    mc::ok(n, "rey", Comando::MarcharA { ejercito: columna, destino });
    let llegada = n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    n.avanzar_hasta(llegada);
    mc::ok(n, "rey", Comando::Guarnecer { asentamiento: plaza, heroe: rey });
    n.avanzar_hasta(n.ahora() + MIN);
    assert_eq!((donde(n, rey), donde(n, mercenario)), (Ubicacion::Asentamiento(plaza as u32), Ubicacion::Asentamiento(plaza as u32)), "el mercenario entró con su comandante");
    plaza
}

#[test]
fn al_contratarlo_con_contigo_sale_del_campamento_y_se_suma_a_la_columna_de_su_comandante() {
    let m = con_mundo!();
    let (n, rey, mercenario) = con_rey_y_mercenario(m);
    assert!(matches!(donde(&n, rey), Ubicacion::Columna(_)));
    assert!(juntos(&n, rey, mercenario), "{:?} {:?}", donde(&n, rey), donde(&n, mercenario));
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    assert_eq!(n.ejercito(columna).unwrap().columna.participantes.len(), 2, "van los dos en la misma columna");
}

#[test]
fn entra_con_su_comandante_y_sale_con_el_dentro_de_su_columna() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    entrar_juntos(&mut n, rey, mercenario);
    mc::ok(&mut n, "rey", Comando::SalirDelCampamento { campamento: 0, heroe: rey, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    n.avanzar_hasta(n.ahora() + MIN);
    assert!(matches!(donde(&n, rey), Ubicacion::Columna(_)));
    assert!(juntos(&n, rey, mercenario), "salió dentro de la columna de su comandante");
}

#[test]
fn separado_va_a_buscar_a_su_comandante_y_se_une_a_su_columna() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    alejar(&mut n, rey, mercenario, m);
    assert!(!juntos(&n, rey, mercenario));
    ordenar(&mut n, rey, mercenario, TipoOrden::Unirse, Objetivo::Heroe(rey));
    n.avanzar_hasta(n.ahora() + 600 * MIN);
    assert!(juntos(&n, rey, mercenario), "{:?} {:?}", donde(&n, rey), donde(&n, mercenario));
}

#[test]
fn si_no_puede_ahora_reintenta_con_una_cita_que_sobrevive_a_la_foto() {
    let m = con_mundo!();
    let (mut a, rey, mercenario) = con_rey_y_mercenario(m);
    alejar(&mut a, rey, mercenario, m);
    ordenar(&mut a, rey, mercenario, TipoOrden::Unirse, Objetivo::Heroe(rey));
    assert!(a.estado().contratos.contigo.get(&mercenario).is_some_and(|c| c.cita.is_some()), "va de camino: queda una cita para volver a mirar");
    let (mut c, _dir) = mc::retocado(m, &a, |_| {});
    assert_eq!(c.hash_estado(), a.hash_estado(), "la foto se lee igual");
    a.avanzar_hasta(a.ahora() + 600 * MIN);
    c.avanzar_hasta(c.ahora() + 600 * MIN);
    assert!(juntos(&a, rey, mercenario) && juntos(&c, rey, mercenario), "la cita sobrevive a la foto");
    assert_eq!(c.hash_estado(), a.hash_estado());
}

#[test]
fn entra_solo_en_el_ejercito_que_su_comandante_prepara() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    entrar_juntos(&mut n, rey, mercenario);
    let id = mc::ok(&mut n, "rey", Comando::ConvocarEjercito { heroe: rey, escuadras: vec![], carga: vec![], politica: Politica::Preguntar }).creadas[0];
    n.avanzar_hasta(n.ahora() + MIN);
    let convocatoria = n.estado().militar.convocatoria_de(mercenario).expect("entró solo");
    assert_eq!(convocatoria.id, id);
    mc::ok(&mut n, "rey", Comando::CancelarConvocatoria { heroe: rey });
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none());
}

#[test]
fn el_comandante_anade_y_quita_a_un_mercenario_que_vuelve_a_su_orden_anterior() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    let plaza = a_la_plaza(&mut n, rey, mercenario);
    let guardar = Objetivo::Plaza(plaza);
    ordenar(&mut n, rey, mercenario, TipoOrden::Guardar, guardar);
    mc::ok(&mut n, "rey", Comando::ConvocarEjercito { heroe: rey, escuadras: vec![], carga: vec![], politica: Politica::Preguntar });
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none(), "con otra orden no entra solo");
    mc::ok(&mut n, "rey", Comando::AnadirAlEjercito { heroe: rey, mercenario });
    assert!(n.estado().militar.convocatoria_de(mercenario).is_some());
    assert_eq!(orden_de(&n, mercenario), Some((TipoOrden::Unirse, Objetivo::Heroe(rey))));
    assert_eq!(mc::hechos(&n, "sequito.anadido_al_ejercito").len(), 1);
    mc::ok(&mut n, "rey", Comando::QuitarDelEjercito { heroe: rey, mercenario });
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none());
    assert_eq!(orden_de(&n, mercenario), Some((TipoOrden::Guardar, guardar)), "vuelve a la que tenía");
    assert_eq!(mc::hechos(&n, "sequito.quitado_del_ejercito").len(), 1);
    n.avanzar_hasta(n.ahora() + MIN);
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none(), "y no vuelve a entrar");
}

#[test]
fn quitar_a_uno_que_ya_era_contigo_lo_deja_sin_orden_y_no_vuelve_a_entrar() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    entrar_juntos(&mut n, rey, mercenario);
    mc::ok(&mut n, "rey", Comando::ConvocarEjercito { heroe: rey, escuadras: vec![], carga: vec![], politica: Politica::Preguntar });
    n.avanzar_hasta(n.ahora() + MIN);
    assert!(n.estado().militar.convocatoria_de(mercenario).is_some(), "entró solo");
    mc::ok(&mut n, "rey", Comando::AnadirAlEjercito { heroe: rey, mercenario });
    mc::ok(&mut n, "rey", Comando::QuitarDelEjercito { heroe: rey, mercenario });
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none());
    assert_eq!(orden_de(&n, mercenario), None, "ya era «Contigo»: queda sin orden");
    n.avanzar_hasta(n.ahora() + MIN);
    assert!(n.estado().militar.convocatoria_de(mercenario).is_none());
}

#[test]
fn rechazos_de_anadir_y_quitar() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    entrar_juntos(&mut n, rey, mercenario);
    assert_eq!(mc::rechazo(&mut n, "rey", Comando::AnadirAlEjercito { heroe: rey, mercenario }), "sequito.sin_ejercito");
    assert_eq!(mc::rechazo(&mut n, "rey", Comando::QuitarDelEjercito { heroe: rey, mercenario }), "sequito.no_va_en_el_ejercito");
    let otro = mc::heroe_en(&mut n, "otro", 0, Controlador::Humano);
    assert_eq!(mc::rechazo(&mut n, "rey", Comando::AnadirAlEjercito { heroe: rey, mercenario: otro }), "mercenario.sin_contrato");
}

fn su_sequito(n: &Nucleo, comandante: u64) -> Vec<pb::Contrato> {
    match propios::proyectar(n, Espectador::Heroe(Some(comandante)), Clase::Heroe, comandante).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h.sequito,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn el_sequito_dice_quien_va_en_el_ejercito_y_a_quien_se_puede_anadir() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    let plaza = a_la_plaza(&mut n, rey, mercenario);
    ordenar(&mut n, rey, mercenario, TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!((su_sequito(&n, rey)[0].convocatoria_id.clone(), su_sequito(&n, rey)[0].disponible_para_ejercito), (None, false), "sin ejército en preparación no hay a quién añadir");
    let id = mc::ok(&mut n, "rey", Comando::ConvocarEjercito { heroe: rey, escuadras: vec![], carga: vec![], politica: Politica::Preguntar }).creadas[0];
    assert_eq!((su_sequito(&n, rey)[0].convocatoria_id.clone(), su_sequito(&n, rey)[0].disponible_para_ejercito), (None, true), "presente y disponible");
    mc::ok(&mut n, "rey", Comando::AnadirAlEjercito { heroe: rey, mercenario });
    assert_eq!((su_sequito(&n, rey)[0].convocatoria_id.clone(), su_sequito(&n, rey)[0].disponible_para_ejercito), (Some(nucleo::proyeccion::ids::convocatoria(id)), false), "va en el ejército");
}

#[test]
fn al_desarmar_la_parte_del_carro_del_mercenario_del_sequito_va_a_su_comandante() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    mc::ok(&mut n, "admin", Comando::DarSuministro { ejercito: columna, recurso: asentamiento::Recurso::Madera, cantidad: 600_000 });
    let llevaba: i64 = n.ejercito(columna).unwrap().columna.carga.values().sum();
    a_la_plaza(&mut n, rey, mercenario);
    let carro = |n: &Nucleo, h: u64| -> i64 {
        let hn = n.heroe(h).unwrap();
        hn.carro.values().sum::<i64>() + hn.columna.map_or(0, |c| n.ejercito(c).unwrap().columna.carga.values().sum())
    };
    assert_eq!(carro(&n, mercenario), 0, "el mercenario no se queda nada");
    assert_eq!(carro(&n, rey), llevaba, "su comandante lo tiene todo");
}

#[test]
fn al_salir_del_mundo_su_mercenario_sale_con_el_y_vuelven_juntos() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    mc::ok(&mut n, "rey", Comando::CerrarSesion { heroe: rey });
    let fuera = |n: &Nucleo, h| n.heroe(h).unwrap().heroe.presencia.fuera;
    assert!(fuera(&n, rey) && fuera(&n, mercenario) && n.ejercito(columna).is_none(), "salen los dos y no queda columna");
    mc::ok(&mut n, "rey", Comando::Conectarse { heroe: rey });
    assert!(!fuera(&n, rey) && !fuera(&n, mercenario) && juntos(&n, rey, mercenario), "{:?} {:?}", donde(&n, rey), donde(&n, mercenario));
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    assert_eq!((n.ejercito(columna).unwrap().columna.participantes.len(), n.ejercito(columna).unwrap().columna.lider), (2, rey));
}

#[test]
fn si_su_contrato_acaba_estando_fuera_el_mercenario_vuelve_al_mundo_y_a_casa() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    mc::ok(&mut n, "rey", Comando::CerrarSesion { heroe: rey });
    mc::ok(&mut n, "admin", Comando::FijarFaccionDeHeroe { heroe: rey, faccion: None });
    let t = n.ahora() + 60 * 24 * 60 * MIN;
    n.avanzar_hasta(t);
    assert!(mc::contrato(&n, mercenario).is_none(), "el contrato venció");
    assert!(!n.heroe(mercenario).unwrap().heroe.presencia.fuera, "no se queda fuera del mundo sin nadie que lo traiga: {:?}", donde(&n, mercenario));
}

#[test]
fn quien_crea_una_faccion_en_columna_con_su_mercenario_cambia_la_columna_con_el() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_aparicion(m, |_| {});
    let libre = mc::heroe_en(&mut n, "libre", 0, Controlador::Humano);
    mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: libre, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
    mc::salir_con_oro(&mut n, "libre", libre, 0, mc::ORO);
    let mercenario = *n.estado().contratos.ofertas.keys().find(|h| n.heroe(**h).unwrap().heroe.presencia.ubicacion == Ubicacion::Mercenarios(0)).unwrap();
    let r = mc::contratar(&mut n, libre, mercenario, Trabajo::ServicioPersonal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    assert!(juntos(&n, libre, mercenario), "{:?} {:?}", donde(&n, libre), donde(&n, mercenario));
    mc::ok(&mut n, "libre", Comando::CrearFaccion { heroe: libre, nombre: "Micenas".into(), sigilo: None });
    let columna = n.estado().ejercito_de_heroe(libre).unwrap();
    assert_eq!(n.ejercito(columna).unwrap().columna.faccion, n.heroe(libre).unwrap().faccion);
    assert!(n.heroe(libre).unwrap().faccion.is_some() && juntos(&n, libre, mercenario));
}

#[test]
fn al_fundar_no_se_pregunta_ni_se_espera_al_mercenario_y_no_se_muda() {
    let m = con_mundo!();
    let (mut n, rey, mercenario) = con_rey_y_mercenario(m);
    let vieja = guardar_la_plaza(&n);
    let Objetivo::Plaza(vieja) = vieja else { unreachable!() };
    let centro = n.estado().asentamientos[&vieja].posicion;
    let sitio = comun::real::fundable_cerca(&n, centro, 70_000, 0, 1);
    mc::ok(&mut n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    for h in [rey, mercenario] {
        mc::dar(&mut n, "admin", Comando::FijarResidencia { heroe: h, residencia: Some(militar::heroe::Residencia::Asentamiento(vieja as u32)) });
    }
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    mc::ok(&mut n, "rey", Comando::MarcharA { ejercito: columna, destino: sitio });
    let llegada = n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    n.avanzar_hasta(llegada);
    mc::ok(&mut n, "admin", Comando::DarCaravanaFundacion { ejercito: columna });
    mc::ok(&mut n, "rey", Comando::Fundar { ejercito: columna });
    mc::ok(&mut n, "rey", Comando::ResponderMudanzaAlFundar { heroe: rey, mudarse: false });
    assert!(n.estado().fundacion.pendientes.is_empty(), "con el jugador contestado se funda ya");
    assert_eq!(n.heroe(mercenario).unwrap().heroe.residencia, Some(militar::heroe::Residencia::Asentamiento(vieja as u32)), "el mercenario no se muda");
}

#[test]
fn una_columna_va_por_el_camino_y_tarda_menos() {
    let m = con_mundo!();
    let (n, rey, _) = con_rey_y_mercenario(m);
    let columna = n.estado().ejercito_de_heroe(rey).unwrap();
    let (origen, t) = (n.ejercito(columna).unwrap().posicion_en(n.ahora()), n.ahora());
    let destino = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    let ruta = m.1.ruta(origen, destino, &rutas::Opciones::default()).unwrap().puntos;
    let marcha = |mut n: Nucleo| {
        mc::ok(&mut n, "rey", Comando::MarcharA { ejercito: columna, destino });
        n.ejercito(columna).unwrap().plan.fin().expect("marcha") - t
    };
    let (sin, _a) = mc::retocado(m, &n, |_| {});
    let (con, _b) = mc::retocado(m, &n, |e| {
        for x in 0..2 {
            e.comercio.red.registrar_ruta(x, x + 1_000, 1, &ruta, t);
        }
    });
    let (sin, con) = (marcha(sin), marcha(con));
    assert!(con * 4 < sin * 3, "por el camino {con} ms, a campo través {sin} ms");
}

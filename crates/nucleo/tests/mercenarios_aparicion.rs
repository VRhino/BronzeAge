//! Los mercenarios que crea el motor (diseño «mercenarios al motor», paso 4; Mercenarios_Por_Contrato §3.1): nacen sin cuenta y ofrecidos (mínimo por campamento y uno por humano que entra),
//! el menos apto se retira al pasar del máximo, y al acabar su contrato vuelven a su campamento y se ofrecen de nuevo. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{Comando, Nucleo};
use std::collections::BTreeSet;
use std::sync::Arc;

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

/// Los ofrecidos del tablón del campamento `c`, por id.
fn ofrecidos(n: &Nucleo, c: u32) -> Vec<u64> {
    n.estado().contratos.ofertas.iter().filter(|(_, o)| o.campamento == c).map(|(&h, _)| h).collect()
}

/// Los héroes del motor (sin cuenta) que hay, por id.
fn del_motor(n: &Nucleo) -> Vec<u64> {
    n.heroes().filter(|h| h.cuenta.is_empty()).map(|h| h.heroe.id).collect()
}

fn campamentos(m: &M) -> u32 {
    m.0.campamentos().len() as u32
}

/// Las reglas con el mínimo de ofrecidos, el máximo y los que nacen por humano que se pidan.
fn con(minimo: u32, maximo: u32, por_humano: u32) -> impl FnOnce(&mut nucleo::Reglas) {
    move |r| {
        let a = &mut Arc::make_mut(&mut r.economia.contratos).aparicion;
        (a.minimo, a.maximo, a.por_humano) = (minimo, maximo, por_humano);
    }
}

/// Facción 1 con su Rey a la puerta del campamento 0 con oro y su plaza, y la plaza de la Facción 2: lo que hace falta para contratar.
fn con_rey(m: &M, mut n: Nucleo) -> (Nucleo, u64) {
    let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
    fundar(&mut n, "fundador", 1, sa);
    fundar(&mut n, "gus", 2, sb);
    (n, rey)
}

#[test]
fn al_arrancar_cada_campamento_tiene_tres_ofrecidos_del_motor_completos() {
    let m = con_mundo!();
    let n = mc::nucleo_con_aparicion(m, |_| {});
    let total = campamentos(m);
    for c in 0..total {
        assert_eq!(ofrecidos(&n, c).len(), 3, "campamento {c}");
    }
    assert_eq!(n.estado().contratos.ofertas.len() as u32, 3 * total, "ni uno más: nadie nace fuera de un tablón");
    assert_eq!(del_motor(&n).len() as u32, 3 * total);
    let (mut nombres, mut clases) = (BTreeSet::new(), BTreeSet::new());
    for (&id, oferta) in &n.estado().contratos.ofertas {
        let h = n.heroe(id).expect("el ofrecido existe");
        assert_eq!((h.cuenta.as_str(), h.faccion, h.heroe.nivel, h.heroe.controlador), ("", None, 1, Controlador::Bot));
        assert_eq!(h.heroe.residencia, Some(Residencia::Campamento(oferta.campamento)), "reside en su campamento base");
        assert_eq!(h.heroe.presencia.ubicacion, Ubicacion::Mercenarios(oferta.campamento), "y está dentro");
        let ficha = &n.estado().contratos.fichas[&id];
        assert_eq!((ficha.rango, ficha.renombre, ficha.leva_recibida), (1, 0, true), "a sueldo y con su leva propia");
        assert_eq!(h.heroe.escuadras.len(), n.estado().reglas.economia.contratos.leva_propia.len(), "la leva propia completa");
        assert!(nombres.insert(n.estado().militar.nombres[&id].clone()), "los nombres no se repiten");
        clases.insert(h.heroe.clase(&n.estado().reglas.economia.militar).to_owned());
    }
    assert!(clases.len() > 1, "la clase se reparte entre las que hay: {clases:?}");
}

#[test]
fn contratar_a_uno_hace_nacer_otro_hasta_el_minimo() {
    let m = con_mundo!();
    let (mut n, rey) = con_rey(m, mc::nucleo_con_aparicion(m, con(3, 100, 0)));
    assert_eq!(ofrecidos(&n, 0).len(), 3);
    let (mercenario, antes) = (ofrecidos(&n, 0)[0], del_motor(&n).len());
    let r = mc::contratar(&mut n, rey, mercenario, Trabajo::ServicioPersonal, Objetivo::Heroe(rey), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    assert!(!mc::ofrecido(&n, mercenario));
    assert_eq!(ofrecidos(&n, 0).len(), 3, "al salir uno del tablón nace otro: vuelve al mínimo");
    assert_eq!(del_motor(&n).len(), antes + 1);
    assert_eq!(mc::hechos(&n, "mercenarios.nacido").len() as u32, 3 * campamentos(m) + 1, "los del arranque y el que repone al contratado");
}

#[test]
fn un_humano_que_entra_suma_uno_en_su_campamento_y_un_bot_no() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_aparicion(m, |_| {});
    assert_eq!((ofrecidos(&n, 0).len(), ofrecidos(&n, 1).len()), (3, 3));
    mc::heroe_en(&mut n, "bot", 0, Controlador::Bot);
    assert_eq!(ofrecidos(&n, 0).len(), 3, "un bot que nace no hace nacer a nadie");
    mc::heroe_en(&mut n, "ana", 1, Controlador::Humano);
    assert_eq!((ofrecidos(&n, 0).len(), ofrecidos(&n, 1).len()), (3, 4), "el humano suma uno en su campamento, no en otro");
}

#[test]
fn al_pasar_del_maximo_se_va_el_menos_apto_sin_dejar_rastro() {
    let m = con_mundo!();
    let n = mc::nucleo_con_aparicion(m, con(3, 4, 1));
    let ids = ofrecidos(&n, 0);
    assert_eq!(ids.len(), 3);
    // Uno con su ficha, sus esperas y su lealtad que el menos apto se llevaría; los niveles dicen quién es el peor.
    let (peor, otros) = (ids[0], [ids[1], ids[2]]);
    let (mut n, _dir) = mc::retocado(m, &n, |e| {
        e.militar.heroes.get_mut(&peor).unwrap().heroe.nivel = 1;
        for &o in &otros {
            e.militar.heroes.get_mut(&o).unwrap().heroe.nivel = 5;
        }
        e.contratos.esperas.insert((peor, mercenarios::Contratante::Faccion(1)), 1_000);
    });
    // Un humano entra en el campamento 0: nace uno (4), y otro más pasaría del máximo.
    mc::heroe_en(&mut n, "ana", 0, Controlador::Humano);
    assert_eq!(ofrecidos(&n, 0).len(), 4);
    mc::heroe_en(&mut n, "beto", 0, Controlador::Humano);
    let ahora = ofrecidos(&n, 0);
    assert_eq!(ahora.len(), 4, "el máximo manda");
    assert!(!ahora.contains(&peor), "se fue el de menor nivel");
    assert!(n.heroe(peor).is_none() && !mc::ofrecido(&n, peor));
    assert!(!n.estado().contratos.fichas.contains_key(&peor));
    assert!(n.estado().contratos.esperas.keys().all(|(m, _)| *m != peor));
    assert!(!n.estado().militar.nombres.contains_key(&peor));
    assert!(!n.estado().militar.heroes_de_cuenta("").contains(&peor));
    assert_eq!(mc::hechos(&n, "mercenarios.retirado").len(), 1);
    for o in otros {
        assert!(n.heroe(o).is_some() && mc::ofrecido(&n, o), "los demás siguen");
    }
}

/// El Rey contrata a un mercenario del campamento 0 para su servicio personal y le manda ir a un punto: con «Contigo» se sumaría a su columna, y estas pruebas son de lo que pasa al acabar el contrato.
fn contratar_uno(n: &mut Nucleo, rey: u64, m: &M) -> u64 {
    let mercenario = ofrecidos(n, 0)[0];
    let r = mc::contratar(n, rey, mercenario, Trabajo::ServicioPersonal, Objetivo::Heroe(rey), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    let punto = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![mercenario], tipo: mercenarios::TipoOrden::IrA, objetivo: Objetivo::Punto(punto) });
    mercenario
}

/// La administración saca al mercenario del campamento 0 y lo manda lejos; llega allí.
fn llevar_lejos(n: &mut Nucleo, m: &M, mercenario: u64) {
    // Contratado a la puerta, ya va en la columna de su comandante: se separa; si no, sale del campamento.
    if n.estado().ejercito_de_heroe(mercenario).is_some() {
        mc::ok(n, "admin", Comando::SepararseDelEjercito { heroe: mercenario });
    } else {
        mc::ok(n, "admin", Comando::SalirDelCampamento { campamento: 0, heroe: mercenario, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
    }
    let columna = n.estado().ejercito_de_heroe(mercenario).expect("sale en su columna");
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(n, "admin", Comando::MarcharA { ejercito: columna, destino: lejos });
    let llegada = n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    n.avanzar_hasta(llegada);
}

fn despedir(n: &mut Nucleo, rey: u64, mercenario: u64) {
    mc::ok(n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario });
}

#[test]
fn al_acabar_el_contrato_con_el_mercenario_dentro_de_su_campamento_se_ofrece_al_momento() {
    let m = con_mundo!();
    let (mut n, rey) = con_rey(m, mc::nucleo_con_aparicion(m, |_| {}));
    let mercenario = contratar_uno(&mut n, rey, m);
    despedir(&mut n, rey, mercenario);
    n.avanzar_hasta(n.ahora() + 120 * MIN);
    assert!(mc::ofrecido(&n, mercenario), "de vuelta en el tablón");
    let h = n.heroe(mercenario).unwrap();
    assert_eq!((h.heroe.residencia, h.heroe.presencia.ubicacion), (Some(Residencia::Campamento(0)), Ubicacion::Mercenarios(0)));
    assert_eq!(mc::hechos(&n, "mercenarios.de_vuelta").len(), 1);
}

#[test]
fn al_acabar_el_contrato_lejos_el_mercenario_viaja_a_su_campamento_entra_y_se_ofrece() {
    let m = con_mundo!();
    let (mut n, rey) = con_rey(m, mc::nucleo_con_aparicion(m, |_| {}));
    let mercenario = contratar_uno(&mut n, rey, m);
    llevar_lejos(&mut n, m, mercenario);
    despedir(&mut n, rey, mercenario);
    assert!(!mc::ofrecido(&n, mercenario), "aún está en camino");
    let en_columna = n.heroe(mercenario).unwrap().heroe.presencia.ubicacion;
    assert!(matches!(en_columna, Ubicacion::Columna(_)), "{en_columna:?}");
    n.avanzar_hasta(n.ahora() + 600 * MIN);
    assert!(mc::ofrecido(&n, mercenario), "llegó, entró y se ofrece");
    assert_eq!(n.heroe(mercenario).unwrap().heroe.presencia.ubicacion, Ubicacion::Mercenarios(0));
    assert_eq!(mc::hechos(&n, "mercenarios.de_vuelta").len(), 1);
}

#[test]
fn dos_ejecuciones_iguales_dan_el_mismo_estado() {
    let m = con_mundo!();
    // Los ids de petición van fijos: los de `mc::dar` salen de un contador del binario y cambiarían entre una ejecución y otra.
    let correr = || {
        let mut n = mc::nucleo_con_aparicion(m, con(3, 4, 1));
        for (i, cuenta) in ["ana", "beto", "carla"].into_iter().enumerate() {
            let c = Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() };
            assert!(n.aplicar_en(n.ahora(), nucleo::Peticion::nueva(cuenta, &format!("fijo-{i}"), c)).aceptada());
        }
        n.avanzar_hasta(n.ahora() + 120 * MIN);
        n
    };
    let (a, b) = (correr(), correr());
    assert_eq!(ofrecidos(&a, 0).len(), 4, "el máximo manda: nacieron tres y se retiraron los menos aptos");
    assert_eq!(a.hash_estado(), b.hash_estado(), "mismo arranque, mismas órdenes, mismo estado");
}

#[test]
fn la_foto_con_mercenarios_del_motor_y_una_vuelta_pendiente_se_lee_igual_y_sigue_igual() {
    let m = con_mundo!();
    let (mut a, rey) = con_rey(m, mc::nucleo_con_aparicion(m, con(3, 5, 1)));
    let mercenario = contratar_uno(&mut a, rey, m);
    llevar_lejos(&mut a, m, mercenario);
    despedir(&mut a, rey, mercenario);
    assert!(!mc::ofrecido(&a, mercenario), "viaja de vuelta: la cita de volver está en la cola");
    let (mut c, _dir) = mc::retocado(m, &a, |_| {});
    assert_eq!(c.hash_estado(), a.hash_estado(), "la foto se lee igual");
    a.avanzar_hasta(a.ahora() + 600 * MIN);
    c.avanzar_hasta(c.ahora() + 600 * MIN);
    assert!(mc::ofrecido(&a, mercenario) && mc::ofrecido(&c, mercenario), "la cita de volver sobrevive a la foto");
    assert_eq!(c.hash_estado(), a.hash_estado());
}

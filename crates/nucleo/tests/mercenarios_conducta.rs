//! La conducta del mercenario del motor con orden (diseño «mercenarios al motor», paso 7; Mercenarios_Por_Contrato §6): lo mueve el núcleo, sin bot, con las órdenes `guardar`, `ir_a`,
//! `atacar` y `unirse`. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, TipoOrden, Trabajo};
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::{Comando, Nucleo};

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

const MIN: Instante = MS_POR_MINUTO;

/// El Rey de la Facción 1 con su plaza, la plaza de la Facción 2 y, del campamento 0, un mercenario del motor contratado un día para defender la plaza.
fn con_defensor(m: &M) -> (Nucleo, u64, u64, u64) {
    let mut n = mc::nucleo_con_aparicion(m, |_| {});
    let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
    let plaza = fundar(&mut n, "fundador", 1, sa);
    fundar(&mut n, "gus", 2, sb);
    mc::residir_en(&mut n, rey, plaza);
    let mercenario = *n.estado().contratos.ofertas.iter().find(|(_, o)| o.campamento == 0).map(|(h, _)| h).unwrap();
    let r = mc::contratar(&mut n, rey, mercenario, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    (n, rey, mercenario, plaza)
}

/// Avanza de a poco hasta que `listo` se cumpla (o falla a las 40 horas de mundo).
fn hasta(n: &mut Nucleo, listo: impl Fn(&Nucleo) -> bool) {
    for _ in 0..2400 {
        if listo(n) {
            return;
        }
        n.avanzar_hasta(n.ahora() + 1 * MIN);
    }
    panic!("no llegó a cumplirse en 40 horas de mundo");
}

#[test]
fn guardar_una_plaza_es_salir_ir_entrar_y_quedarse_dentro() {
    let m = con_mundo!();
    let (mut n, _, mercenario, plaza) = con_defensor(m);
    assert!(matches!(n.heroe(mercenario).unwrap().heroe.presencia.ubicacion, Ubicacion::Mercenarios(0)), "empieza en su campamento");
    hasta(&mut n, |n| n.heroe(mercenario).unwrap().heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32));
    // Dentro se queda: pasa el tiempo y sigue ahí.
    n.avanzar_hasta(n.ahora() + 120 * MIN);
    assert_eq!(n.heroe(mercenario).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(plaza as u32));
}

#[test]
fn ir_a_un_punto_es_ir_y_quedarse_alli() {
    let m = con_mundo!();
    let (mut n, rey, mercenario, _) = con_defensor(m);
    let punto = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    let r = mc::dar(&mut n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![mercenario], tipo: TipoOrden::IrA, objetivo: Objetivo::Punto(punto) });
    assert!(r.aceptada(), "{r:?}");
    let cerca = |n: &Nucleo| n.columna_del_heroe(mercenario).is_some_and(|e| !e.marchando() && e.posicion_en(n.ahora()).dist(punto) < 2_000);
    hasta(&mut n, cerca);
    n.avanzar_hasta(n.ahora() + 120 * MIN);
    assert!(cerca(&n), "se queda donde le mandaron");
}

#[test]
fn atacar_unos_bandidos_es_ir_y_atacar_una_vez_y_la_orden_se_cumple() {
    let m = con_mundo!();
    let (mut n, rey, mercenario, plaza) = con_defensor(m);
    let centro = n.estado().asentamientos[&plaza].posicion;
    let mut bandidos = None;
    'busca: for radio in (0..40).map(|k| 4_000 + 2_000 * k) {
        for grado in (0..360).step_by(45) {
            let p = pisable(&m.0, comun::real::hacia(centro, radio, grado), 0, 0);
            let r = mc::dar(&mut n, "admin", Comando::ColocarBandidos { posicion: p, nivel: 1 });
            if r.aceptada() {
                bandidos = Some(r.creadas[0]);
                break 'busca;
            }
        }
    }
    let bandidos = bandidos.expect("sitio para unos bandidos");
    let r = mc::dar(&mut n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![mercenario], tipo: TipoOrden::Atacar, objetivo: Objetivo::Bandidos(bandidos) });
    assert!(r.aceptada(), "{r:?}");
    hasta(&mut n, |n| !mc::hechos(n, "mercenarios.orden_cumplida").is_empty());
    assert_eq!(mc::hechos(&n, "mercenarios.orden_cumplida").len(), 1, "un solo ataque");
}

#[test]
fn contigo_no_es_de_este_paso_y_sin_orden_no_se_mueve() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_aparicion(m, |_| {});
    let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let mercenario = *n.estado().contratos.ofertas.iter().find(|(_, o)| o.campamento == 0).map(|(h, _)| h).unwrap();
    let r = mc::contratar(&mut n, rey, mercenario, Trabajo::ServicioPersonal, Objetivo::Heroe(rey), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    n.avanzar_hasta(n.ahora() + 300 * MIN);
    assert_eq!(n.heroe(mercenario).unwrap().heroe.presencia.ubicacion, Ubicacion::Mercenarios(0), "su orden es unirse a su comandante: lo hace el Séquito");
}

#[test]
fn la_cita_de_conducta_pendiente_sobrevive_a_la_foto_y_sigue_igual() {
    let m = con_mundo!();
    let (n, _, mercenario, plaza) = con_defensor(m);
    let (mut a, _dir) = mc::retocado(m, &n, |_| {});
    let mut b = n;
    assert_eq!(a.hash_estado(), b.hash_estado());
    let llegada = |x: &mut Nucleo| {
        hasta(x, |x| x.heroe(mercenario).unwrap().heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32));
        x.hash_estado()
    };
    assert_eq!(llegada(&mut a), llegada(&mut b));
}

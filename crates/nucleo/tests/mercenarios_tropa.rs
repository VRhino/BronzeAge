//! El rango y la tropa del mercenario (entrada 48; Mercenarios_Por_Contrato §8.1 y §8.3): la leva propia que recibe el bot la primera vez que se ofrece, la tropa que se repone al firmar y al prorrogar y la licencia que ya no deja reclutar.
//! Los premios de tropa de cada rango, en `mercenarios_premios.rs`. Ningún comando da todavía renombre: el rango se pone con `mc::retocado`, que pasa el estado por la foto. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use asentamiento::{Recurso, Tipo};
use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use nucleo::{rechazos, Comando, Nucleo, PagarCon};
use tempfile::TempDir;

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

const HORA: Instante = 60 * MS_POR_MINUTO;

/// La leva propia, en el orden de `levaPropia`.
const LEVA: [Tropa; 4] = [Tropa::MiliciaLanceros, Tropa::Granjeros, Tropa::Mineros, Tropa::Lenadores];

/// Un campamento cuyo edificio militar es el barracón (donde se reclutan los lanceros de mimbre y los espadachines).
fn barracon(n: &Nucleo, m: &M) -> u32 {
    (0..m.0.campamentos().len() as u32).find(|&c| n.edificio_militar(c) == Some(Tipo::Barracon)).expect("el mundo tiene un campamento con barracón")
}

/// Las escuadras del héroe como `(tropa, soldados)`, en orden de creación.
fn escuadras(n: &Nucleo, heroe: u64) -> Vec<(Tropa, i64)> {
    n.heroe(heroe).unwrap().heroe.escuadras.iter().map(|e| (e.tropa, e.cantidad)).collect()
}

/// Los soldados de una escuadra completa de `tropa`.
fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

/// La tecnología ha sido descubierta (aparecida para la Facción 1) y nadie la tiene adoptada: el campamento no la abre hasta pasadas 72 horas.
fn descubierta(n: &mut Nucleo, tecnologia: &str) {
    mc::ok(n, "admin", Comando::FijarTecnologias { faccion: 1, tecnologias: vec![tecnologia.into()] });
    mc::ok(n, "admin", Comando::FijarTecnologias { faccion: 1, tecnologias: vec![] });
}

/// `n` con el rango alcanzado por `bot` ganando justo el renombre que pide (y, con él, una escuadra de premio por rango): lo único que da hoy un rango.
fn con_rango(m: &M, n: &Nucleo, bots: &[(u64, u8)]) -> (Nucleo, TempDir) {
    mc::retocado(m, n, |e| {
        let d = e.reglas.economia.contratos.clone();
        for &(bot, rango) in bots {
            e.contratos.fichas.get_mut(&bot).unwrap().sumar_renombre(&d, d.rangos[usize::from(rango) - 1].renombre);
        }
    })
}

/// El bot reclutando `tropa` con el oro de su almacén personal.
fn reclutar(bot: u64, tropa: Tropa) -> Comando {
    Comando::ReclutarEnCampamento { heroe: bot, tropa, pagar_con: PagarCon::AlmacenPersonal }
}

// ───────────────────────────── La leva propia ─────────────────────────────

#[test]
fn la_leva_propia_llega_al_primer_ofrecimiento_y_no_al_segundo() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_leva(m);
    let bot = mc::heroe_en(&mut n, "bot-1", 0, Controlador::Bot);
    assert!(escuadras(&n, bot).is_empty());

    let r = mc::ok(&mut n, "bot-1", Comando::OfrecerseComoMercenario { heroe: bot });
    // Una escuadra completa de cada tropa de la leva, suya (no prestada, ni de ninguna plaza) y en su campamento; la orden las devuelve.
    assert_eq!(escuadras(&n, bot), LEVA.map(|t| (t, completa(t))));
    assert_eq!(r.creadas, n.heroe(bot).unwrap().heroe.escuadras.iter().map(|e| e.id).collect::<Vec<_>>());
    for e in &n.heroe(bot).unwrap().heroe.escuadras {
        assert_eq!((e.contenedor, e.prestada, e.plaza_origen, e.nivel), (Contenedor::Campamento, None, None, 1), "{:?}", e.tropa);
    }
    assert!(n.estado().contratos.fichas[&bot].leva_recibida);
    let hechos = mc::hechos(&n, "mercenarios.leva_recibida");
    assert_eq!((hechos.len(), hechos[0].dato("heroe"), hechos[0].dato("escuadras")), (1, Some(bot as i64), Some(4)));
    assert_eq!((hechos[0].heroes.clone(), hechos[0].facciones.clone()), (vec![bot], vec![]), "lo oye el mercenario");

    // Retirarse y volver a ofrecerse no da otra: es una sola vez.
    mc::ok(&mut n, "bot-1", Comando::RetirarOferta { heroe: bot });
    assert!(mc::ok(&mut n, "bot-1", Comando::OfrecerseComoMercenario { heroe: bot }).creadas.is_empty());
    assert_eq!(escuadras(&n, bot), LEVA.map(|t| (t, completa(t))));
    assert_eq!(mc::hechos(&n, "mercenarios.leva_recibida").len(), 1);

    // No es prestada: al mudarse de residencia se queda con ella (la tropa prestada se retira).
    mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let sitio = sitio_rico(&n, &m.0, 3, 1);
    let plaza = fundar(&mut n, "fundador", 1, sitio);
    mc::ok(&mut n, "admin", Comando::FijarResidencia { heroe: bot, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    assert_eq!(escuadras(&n, bot), LEVA.map(|t| (t, completa(t))));
}

#[test]
fn quien_ya_tenia_una_escuadra_de_la_leva_la_recibe_completa_y_no_otra_mas() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_leva(m);
    let bot = mc::heroe_en(&mut n, "bot-1", 0, Controlador::Bot);
    mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::Granjeros, cantidad: 10 });

    mc::ok(&mut n, "bot-1", Comando::OfrecerseComoMercenario { heroe: bot });
    // Una escuadra por tropa en toda la partida: la que tenía se completa, y solo las otras tres son nuevas.
    let mut tropas = escuadras(&n, bot);
    tropas.sort();
    let mut esperadas = LEVA.map(|t| (t, completa(t)));
    esperadas.sort();
    assert_eq!(tropas, esperadas);
    assert_eq!(mc::hechos(&n, "mercenarios.leva_recibida")[0].dato("escuadras"), Some(3));
}

#[test]
fn la_leva_propia_ya_no_se_repone_pagando_en_el_campamento() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_leva(m);
    let bot = mc::mercenario_ofrecido(&mut n, "bot-1", 0);
    assert!(!n.tropas_del_campamento(0).unwrap().contains(&Tropa::Granjeros), "el campamento no la ofrece");
    let (mut n, _dir) = mc::retocado(m, &n, |e| {
        e.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.iter_mut().find(|s| s.tropa == Tropa::Granjeros).unwrap().cantidad = 12;
    });
    mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: bot, recurso: Recurso::Oro, cantidad: 100_000 });
    let reclutas = n.reclutas_de_campamento(0).unwrap();
    // Sin pagar la leva propia no se repone, aunque tenga el oro: el mercenario no recluta.
    assert_eq!(mc::rechazo(&mut n, "bot-1", reclutar(bot, Tropa::Granjeros)), rechazos::MERCENARIOS_TROPA_NO_DISPONIBLE);
    assert_eq!((escuadras(&n, bot).iter().find(|e| e.0 == Tropa::Granjeros).copied(), mc::oro_personal(&n, bot), n.reclutas_de_campamento(0)), (Some((Tropa::Granjeros, 12)), 100_000, Some(reclutas)));
}

// ───────────────────────────── Reponer la tropa ─────────────────────────────

/// Un comandante con Facción y monedas, un bot ofrecido con la leva propia herida (granjeros 12 y mineros 3), una escuadra prestada por un campamento y herida (lanceros, 5) y otra propia en batalla
/// (leñadores, 4): al firmar le reponen gratis las dos propias que no combaten, y las otras dos se quedan como están.
#[test]
fn al_firmar_y_al_prorrogar_el_mercenario_llega_con_su_tropa_propia_completa_gratis() {
    let m = con_mundo!();
    let mut n = mc::nucleo_con_leva(m);
    let (bot, cmd) = (mc::mercenario_ofrecido(&mut n, "bot-1", 0), mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano));
    let (mut n, _dir) = mc::retocado(m, &n, |e| {
        let escuadras = &mut e.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras;
        for (tropa, cantidad) in [(Tropa::Granjeros, 12), (Tropa::Mineros, 3), (Tropa::MiliciaLanceros, 5), (Tropa::Lenadores, 4)] {
            let s = escuadras.iter_mut().find(|s| s.tropa == tropa).unwrap();
            s.cantidad = cantidad;
            match tropa {
                Tropa::MiliciaLanceros => s.prestada = Some(0),
                Tropa::Lenadores => s.reserva_batalla = Some(1),
                _ => {}
            }
        }
    });
    mc::ok(&mut n, "admin", Comando::DarMonedas { heroe: cmd, cantidad: 10_000 });
    let (monedas, almacen) = (n.heroe(cmd).unwrap().heroe.monedas, mc::oro_personal(&n, bot));
    mc::ok(&mut n, "cmd", Comando::ContratarMercenario { heroe: cmd, mercenario: bot, trabajo: Trabajo::ServicioPersonal, objetivo: Objetivo::Heroe(cmd), plazo: Some(1), residencia: None, pagar_con: Some(PagarCon::Monedas) });
    let por_tropa = |n: &Nucleo, t: Tropa| escuadras(n, bot).into_iter().find(|e| e.0 == t).unwrap().1;
    assert_eq!([Tropa::Granjeros, Tropa::Mineros].map(|t| por_tropa(&n, t)), [completa(Tropa::Granjeros), completa(Tropa::Mineros)], "las propias, completas");
    assert_eq!([Tropa::MiliciaLanceros, Tropa::Lenadores].map(|t| por_tropa(&n, t)), [5, 4], "ni la prestada ni la que está en una batalla");
    assert_eq!((mc::oro_personal(&n, bot), n.heroe(bot).unwrap().heroe.monedas > 0), (almacen, true), "gratis");
    assert!(n.heroe(cmd).unwrap().heroe.monedas < monedas);

    // Al prorrogar llega completo otra vez.
    let (mut n, _dir) = mc::retocado(m, &n, |e| {
        e.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.iter_mut().find(|s| s.tropa == Tropa::Granjeros).unwrap().cantidad = 1;
    });
    mc::ok(&mut n, "cmd", Comando::ProrrogarContrato { heroe: cmd, mercenario: bot, plazo: 1, pagar_con: Some(PagarCon::Monedas) });
    assert_eq!(por_tropa(&n, Tropa::Granjeros), completa(Tropa::Granjeros));
}

// ───────────────────────────── La licencia ya no deja reclutar ─────────────────────────────

#[test]
fn la_licencia_ya_no_deja_reclutar() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let camp = barracon(&n, m);
    let (sin_rango, lanza, capitan) = (mc::mercenario_ofrecido(&mut n, "bot-1", camp), mc::mercenario_ofrecido(&mut n, "bot-2", camp), mc::mercenario_ofrecido(&mut n, "bot-3", camp));
    let (mut n, _dir) = con_rango(m, &n, &[(lanza, 2), (capitan, 3)]);
    for bot in [sin_rango, lanza, capitan] {
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: bot, recurso: Recurso::Oro, cantidad: 900_000 });
    }
    // Dos tecnologías de su edificio descubiertas hace una hora y, por tanto, aún cerradas a todos los campamentos: lanceros de mimbre (escalón 2) y espadachines de bronce (escalón 3).
    descubierta(&mut n, "escudos_ligeros");
    descubierta(&mut n, "aleacion_bronce");
    let descubiertas = n.ahora();
    n.avanzar_hasta(descubiertas + HORA);

    // Con licencia de rango 2 o 3 no reclutan lo que su licencia abriría: el campamento no se lo ofrece.
    let no = rechazos::MERCENARIOS_TROPA_NO_DISPONIBLE;
    assert_eq!(mc::rechazo(&mut n, "bot-2", reclutar(lanza, Tropa::LancerosMimbre)), no);
    assert_eq!(mc::rechazo(&mut n, "bot-3", reclutar(capitan, Tropa::EspadachinesBronce)), no);
    assert!(escuadras(&n, lanza).is_empty() && escuadras(&n, capitan).is_empty());
    // A las 72 horas el campamento abre la tecnología a todos, como a cualquier residente.
    n.avanzar_hasta(descubiertas + 72 * HORA);
    mc::ok(&mut n, "bot-1", reclutar(sin_rango, Tropa::LancerosMimbre));
}

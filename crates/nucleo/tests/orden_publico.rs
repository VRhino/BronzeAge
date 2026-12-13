//! El orden público en el núcleo (Orden_Publico fase 1): lo que el núcleo le pasa al medidor de cada plaza (la guarnición propia, los Aedas residentes y la ocupación tras una
//! conquista), el límite que deja una conquista y la foto. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use comun::mercenarios::retocado;
use comun::real::{fundar_sin_gobernador, sitio_rico};
use militar::catalogo::Tropa;
use militar::escuadra::Escuadra;
use militar::heroe::Residencia;
use nucleo::{Ajustes, Arranque, Comando, Estado, Nucleo, ObjetivoAtaque, Peticion, Reglas, Relacion};

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;
const DIA: Instante = 24 * HORA;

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

fn arranque(m: &comun::real::M, reglas: Reglas) -> Arranque {
    Arranque { reglas, ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn admin(id: &str, comando: Comando) -> Peticion {
    Peticion::nueva("admin", id, comando).de_admin()
}

fn sin_bandidos() -> Reglas {
    let mut r = comun::sin_aparicion(Reglas::default());
    let b = &mut std::sync::Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    r
}

fn factor(n: &Nucleo, plaza: u64, id: &str) -> Option<i64> {
    n.economia(plaza).unwrap().orden.calculo.factores.iter().find(|f| f.0 == id).map(|f| f.1)
}

// ───────────────────────────── La guarnición, los Aedas y la foto ─────────────────────────────

/// Una plaza de la Facción 1 con su fundador (que reside en ella), el mundo real y nada más.
fn plaza_sola(m: &comun::real::M) -> (Nucleo, u64, u64) {
    let mut n = Nucleo::nuevo(arranque(m, sin_bandidos()));
    let p = sitio_rico(&n, &m.0, 0, 1);
    let (plaza, lider) = fundar_sin_gobernador(&mut n, "ana", 1, p);
    (n, plaza, lider)
}

/// El núcleo de `n` con `retocar` aplicado a su estado, dos minutos después (el paso de minuto de la plaza recalcula el orden).
fn con(m: &comun::real::M, n: &Nucleo, retocar: impl FnOnce(&mut Estado)) -> (Nucleo, tempfile::TempDir) {
    let (mut n, dir) = retocado(m, n, retocar);
    n.avanzar_hasta(n.ahora() + 2 * MIN);
    (n, dir)
}

/// Mete en la guarnición de la plaza una escuadra del héroe: propia (con `cantidad` soldados) o prestada por un campamento de mercenarios.
fn guarnecer(e: &mut Estado, heroe: u64, id: u64, tropa: Tropa, cantidad: i64, prestada: bool) {
    let mr = e.reglas.economia.militar.clone();
    let mut s = if prestada { Escuadra::prestada(&mr, id, heroe, tropa, 0, 0) } else { Escuadra::nueva(&mr, id, heroe, tropa, cantidad, None, 0) };
    s.cantidad = cantidad;
    s.en_guarnicion = true;
    e.militar.heroes.get_mut(&heroe).unwrap().heroe.escuadras.push(s);
}

#[test]
fn g_es_el_liderazgo_de_la_guarnicion_propia_por_los_vivos_sobre_el_tamano_completo_y_los_mercenarios_no_suman() {
    let m = con_mundo!();
    let (n, plaza, lider) = plaza_sola(m);
    assert_eq!(n.estado().militar.heroes[&lider].heroe.residencia, Some(Residencia::Asentamiento(plaza as u32)), "el fundador reside en la plaza");
    let g = |retocar: &dyn Fn(&mut Estado)| {
        let (n, _dir) = con(m, &n, |e| retocar(e));
        n.economia(plaza).unwrap().orden.calculo.guarnicion
    };
    // Una milicia (Liderazgo 14, 25 por escuadra) completa y con 10 vivos: 14.000 y 14.000 × 10 / 25 = 5.600. Unos leñadores (Liderazgo 7, 30 por escuadra) con 1 superviviente:
    // 7.000 / 30 = 233 (se multiplica antes de dividir; al revés saldría 0).
    assert_eq!(g(&|_| {}), 0, "sin guarnición");
    assert_eq!(g(&|e| guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 25, false)), 14_000);
    assert_eq!(g(&|e| guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 10, false)), 5_600);
    assert_eq!(g(&|e| guarnecer(e, lider, 9_002, Tropa::Lenadores, 1, false)), 233);
    // Se suman las escuadras, y una aniquilada no suma nada.
    assert_eq!(
        g(&|e| {
            guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 10, false);
            guarnecer(e, lider, 9_002, Tropa::Lenadores, 30, false);
            guarnecer(e, lider, 9_003, Tropa::Hequetai, 0, false);
        }),
        12_600
    );
    // La tropa prestada por un campamento de mercenarios no cuenta, completa o no.
    assert_eq!(g(&|e| guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 25, true)), 0);
    assert_eq!(g(&|e| {
        guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 25, true);
        guarnecer(e, lider, 9_002, Tropa::Lenadores, 30, false);
    }), 7_000);
    // Lo que no es guarnición (la tropa en el campamento del héroe) tampoco.
    assert_eq!(g(&|e| {
        guarnecer(e, lider, 9_001, Tropa::MiliciaLanceros, 25, false);
        e.militar.heroes.get_mut(&lider).unwrap().heroe.escuadras[0].en_guarnicion = false;
    }), 0);
}

#[test]
fn los_aedas_residentes_suman_5_cada_uno_hasta_15() {
    let m = con_mundo!();
    let (n, plaza, _) = plaza_sola(m);
    let aedas = |cuantos: u32| {
        let (n, _dir) = con(m, &n, |e| (0..cuantos).for_each(|_| { e.residentes.llega(plaza as u32, 1, 0); }));
        factor(&n, plaza, "aedas")
    };
    assert_eq!([0, 1, 2, 3, 5].map(aedas), [None, Some(5_000), Some(10_000), Some(15_000), Some(15_000)]);
}

#[test]
fn la_foto_conserva_el_orden_de_la_plaza_con_su_calculo() {
    let m = con_mundo!();
    let (n, plaza, _) = plaza_sola(m);
    // Con dos Aedas el objetivo está por encima del efectivo: sube poco a poco y la foto se hace con el efectivo a medias y su desglose.
    let (mut n, _dir) = con(m, &n, |e| (0..2).for_each(|_| { e.residentes.llega(plaza as u32, 1, 0); }));
    n.avanzar_hasta(n.ahora() + 10 * MIN);
    let antes = n.economia(plaza).unwrap().orden.clone();
    assert!(antes.efectivo > 30_000 && antes.efectivo < antes.calculo.objetivo, "{antes:?}");
    assert_eq!(antes.calculo.factores, vec![("aedas".to_string(), 10_000)]);
    let reglas = n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.asentamientos[&plaza].economia.orden, antes);
    assert_eq!(vuelta.hash(), n.hash_estado());
}

// ───────────────────────────── La conquista ─────────────────────────────

/// Dos plazas vecinas, la A de «ana» (Facción 1) y la B de «beto» (Facción 2) con su orden efectivo en `efectivo_b`, y un ejército de «ana» a la puerta de la B listo para
/// asediarla: devuelve el núcleo, la B, el héroe de «ana» y el directorio de la foto.
fn asedio(m: &comun::real::M, efectivo_b: i64) -> (Nucleo, u64, u64, u64, tempfile::TempDir) {
    let mut reglas = Reglas::default();
    let combate = std::sync::Arc::make_mut(&mut reglas.economia.combate);
    combate.bandidos.anillo_maximo = combate.bandidos.anillo_minimo;
    let mut n = Nucleo::nuevo(arranque(m, comun::con_liderazgo_de_tope(reglas)));
    let pa = sitio_rico(&n, &m.0, 0, 1);
    let (a, _) = fundar_sin_gobernador(&mut n, "ana", 1, pa);
    let pb = sitio_rico(&n, &m.0, 0, 2);
    let (b, _) = fundar_sin_gobernador(&mut n, "beto", 2, pb);
    assert!(n.economia(a).unwrap().orden.calculo.factores.is_empty() && n.plaza_protegida(a), "una plaza recién fundada está protegida y no lleva el factor de conquista");
    assert_eq!(n.estado().asentamientos[&a].conquistada_hasta, None);
    for plaza in [a, b] {
        assert!(n.aplicar_en(0, admin(&format!("puerta-{plaza}"), comun::acceso(plaza, true, true, false))).aceptada());
    }
    n.avanzar_hasta(DIA);
    for plaza in [a, b] {
        n.avanzar_hasta(n.protegida_hasta(plaza).unwrap_or(0).max(n.ahora()));
    }
    // El ejército de «ana» a 1 u de la puerta de la B, con tropa de sobra.
    let pos = n.estado().asentamientos[&b].posicion;
    let e = n.crear_ejercito(n.ahora(), "ana", 1, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let h = n.ejercito(e).unwrap().columna.lider;
    for tropa in [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::LancerosPesados] {
        let cantidad = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
        assert!(n.aplicar_en(n.ahora(), admin(&format!("tropa-{tropa:?}"), Comando::DarEscuadra { heroe: h, tropa, cantidad })).aceptada());
    }
    assert!(n.aplicar_en(n.ahora(), admin("guerra", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) })).aceptada());
    let (mut n, dir) = retocado(m, &n, |e| e.asentamientos.get_mut(&b).unwrap().economia.orden.efectivo = efectivo_b);
    let r = n.aplicar_en(n.ahora(), Peticion::nueva("ana", "asedio", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Asentamiento(b), declara_guerra: true }));
    assert!(r.aceptada(), "{r:?}");
    let fin = n.batallas_activas().filter_map(|x| x.convocatoria_hasta).max().expect("el asedio tiene su convocatoria");
    n.avanzar_hasta(fin);
    (n, b, h, fin as u64, dir)
}

#[test]
fn la_conquista_deja_el_efectivo_entre_menos_40_y_mas_30_y_el_factor_conquista_dura_24_horas() {
    let m = con_mundo!();
    // Una plaza que estaba muy mal queda en −40 y una que estaba muy bien, en +30 (en el instante de la conquista, antes del primer paso de minuto).
    for (antes, despues) in [(-90_000, -40_000), (90_000, 30_000), (10_000, 10_000)] {
        let (n, b, _, _, _dir) = asedio(m, antes);
        let a = &n.estado().asentamientos[&b];
        assert_eq!(a.faccion, 1, "la plaza cayó");
        assert_eq!(a.economia.orden.efectivo, despues, "efectivo antes de la conquista: {antes}");
    }
    let (mut n, b, _, _, _dir) = asedio(m, 10_000);
    let t = n.estado().asentamientos[&b].protegida_hasta.expect("recién conquistada") - DIA;
    assert_eq!(n.estado().asentamientos[&b].conquistada_hasta, Some(t + DIA), "la marca dura lo que la protección");
    n.avanzar_hasta(t + 2 * MIN);
    assert_eq!(factor(&n, b, "conquista"), Some(-30_000));
    n.avanzar_hasta(t + DIA - MIN);
    assert_eq!(factor(&n, b, "conquista"), Some(-30_000), "dura las 24 h enteras");
    n.avanzar_hasta(t + DIA + 2 * MIN);
    assert_eq!(factor(&n, b, "conquista"), None, "luego desaparece");
    assert_eq!(n.estado().asentamientos[&b].protegida_hasta, None);
}

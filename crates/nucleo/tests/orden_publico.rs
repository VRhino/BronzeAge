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
    asedio_con(m, efectivo_b, |_, _| {})
}

/// Como [`asedio`], con `retocar(estado, B)` aplicado a la vez que el efectivo de la B.
fn asedio_con(m: &comun::real::M, efectivo_b: i64, retocar: impl FnOnce(&mut Estado, u64)) -> (Nucleo, u64, u64, u64, tempfile::TempDir) {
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
    let (mut n, dir) = retocado(m, &n, |e| {
        e.asentamientos.get_mut(&b).unwrap().economia.orden.efectivo = efectivo_b;
        retocar(e, b);
    });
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

// ───────────────────────────── Los campamentos de descontento (fase 2) ─────────────────────────────

use nucleo::{CampamentoBandidos, OrigenBandidos, SucesoCombate};

/// Una plaza sola cuyo efectivo ni sube ni baja por su cuenta (para fijarlo donde se quiera) y con `ajustar` aplicado a las reglas del orden.
fn plaza_congelada(m: &comun::real::M, ajustar: impl FnOnce(&mut asentamiento::orden::ReglasOrden)) -> (Nucleo, u64) {
    let mut reglas = sin_bandidos();
    let o = &mut std::sync::Arc::make_mut(&mut reglas.economia.datos).orden;
    (o.deterioro_por_minuto, o.recuperacion_por_minuto) = (0, 0);
    ajustar(o);
    let mut n = Nucleo::nuevo(arranque(m, reglas));
    let p = sitio_rico(&n, &m.0, 0, 1);
    let (plaza, _) = fundar_sin_gobernador(&mut n, "ana", 1, p);
    (n, plaza)
}

/// El núcleo de `n` con el efectivo de la plaza en `efectivo` (y `retocar` aplicado), dos minutos después: el primer paso de minuto de la plaza ya ajustó sus plazos de descontento.
fn con_efectivo(m: &comun::real::M, n: &Nucleo, plaza: u64, efectivo: i64, retocar: impl FnOnce(&mut Estado)) -> (Nucleo, tempfile::TempDir) {
    con(m, n, |e| {
        e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = efectivo;
        retocar(e);
    })
}

fn descontentos(n: &Nucleo, plaza: u64) -> Vec<&CampamentoBandidos> {
    n.campamentos_de_bandidos().filter(|b| b.origen == OrigenBandidos::Descontento(plaza)).collect()
}

/// Las citas de descontento vigentes en la cola.
fn citas(n: &Nucleo) -> Vec<(Instante, SucesoCombate)> {
    let e = n.estado();
    let mut v: Vec<_> = e.cola.volcar().into_iter().filter(|x| e.generaciones.es_vigente(x.clave)).filter_map(|x| match x.carga {
        nucleo::Carga::Combate(s @ (SucesoCombate::DescontentoAparece | SucesoCombate::DescontentoDispersa)) => Some((x.instante, s)),
        _ => None,
    }).collect();
    v.sort_by_key(|&(t, _)| t);
    v
}

/// Los hechos con ese código desde la versión `desde` (el registro de cambios no sobrevive a un reinicio desde foto).
fn hechos(n: &Nucleo, desde: u64, codigo: &str) -> usize {
    n.cambios_desde(desde).expect("el registro llega a esa versión").flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).count()
}

#[test]
fn con_orden_de_menos_10_o_mejor_no_aparece_nada_ni_hay_cita() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -10_000, |_| {});
    n.avanzar_hasta(n.ahora() + 2 * DIA);
    assert!(descontentos(&n, plaza).is_empty());
    assert!(n.estado().combate.descontento.is_empty() && citas(&n).is_empty());
}

#[test]
fn en_descontento_aparece_el_primero_al_cumplirse_el_intervalo_y_no_antes_y_con_el_tope_lleno_no_hay_cita() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    // Orden −20: un campamento como mucho, cada 4 h desde que entra en el tramo (el primer paso de minuto tras bajar).
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -20_000, |_| {});
    let (ancla, v0) = (n.estado().combate.descontento[&plaza].ancla.expect("entró en el tramo"), n.estado().version);
    assert!(ancla <= n.ahora());
    assert_eq!(citas(&n), vec![(ancla + 4 * HORA, SucesoCombate::DescontentoAparece)]);
    n.avanzar_hasta(ancla + 4 * HORA - 1);
    assert!(descontentos(&n, plaza).is_empty(), "no antes de cumplir el intervalo");
    n.avanzar_hasta(ancla + 4 * HORA);
    let (aparecidos, previos) = (descontentos(&n, plaza), hechos(&n, v0, "bandidos.campamento_aparece"));
    assert_eq!(aparecidos.len(), 1);
    assert_eq!(previos, 1);
    let d = &n.estado().combate.descontento[&plaza];
    assert_eq!((d.ancla, d.aparece_en, d.reintento_en), (Some(ancla + 4 * HORA), None, None), "la última aparición es el ancla y con el tope lleno no hay cita");
    assert!(citas(&n).is_empty());
    n.avanzar_hasta(n.ahora() + DIA);
    assert_eq!(descontentos(&n, plaza).len(), 1, "el tope se respeta");
}

#[test]
fn el_tope_y_el_ritmo_dependen_del_tramo_y_el_sitio_cae_dentro_de_la_zona_a_12_u_o_mas_de_la_plaza() {
    let m = con_mundo!();
    let (n0, plaza) = plaza_congelada(m, |_| {});
    let centro = n0.estado().asentamientos[&plaza].posicion;
    for (efectivo, tope) in [(-20_000, 1), (-30_000, 2), (-50_000, 4), (-80_000, 6)] {
        let (mut n, _dir) = con_efectivo(m, &n0, plaza, efectivo, |_| {});
        n.avanzar_hasta(n.ahora() + 12 * HORA);
        let vivos = descontentos(&n, plaza);
        assert_eq!(vivos.len(), tope, "orden {efectivo}");
        // La zona crece con los edificios: sin caminos, el campamento cae en la corona de 12 u de su borde de entonces, así que a lo sumo en el radio de ahora.
        let radio = n.estado().asentamientos[&plaza].radio;
        for c in vivos {
            let d = c.posicion.dist(centro);
            assert!((12_000..=radio).contains(&d), "a {d} de la plaza (radio {radio})");
            assert!(n.en_zona(plaza, c.posicion));
            assert_eq!(c.nivel, 1, "plaza de nivel 1");
        }
    }
}

#[test]
fn con_caminos_el_campamento_nace_a_entre_3_y_6_u_de_uno() {
    let m = con_mundo!();
    let (n0, plaza) = plaza_congelada(m, |_| {});
    let c = n0.estado().asentamientos[&plaza].posicion;
    // Un camino recto a 16 u al este de la plaza, de punta a punta de su zona (extremos en unidades enteras).
    let x = (c.x / 1000 + 16) * 1000;
    let (a, b) = (Punto::new(x, (c.y / 1000 - 16) * 1000), Punto::new(x, (c.y / 1000 + 16) * 1000));
    let (mut n, _dir) = con_efectivo(m, &n0, plaza, -80_000, |e| {
        e.comercio.red.registrar_ruta(1, 2, 1, &[a, b], 0);
    });
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    let vivos = descontentos(&n, plaza);
    assert_eq!(vivos.len(), 6);
    for v in vivos {
        let (dx, dy) = ((v.posicion.x - x) as f64 / 1000.0, v.posicion.y as f64 / 1000.0);
        let (dy_a, dy_b) = (a.y as f64 / 1000.0, b.y as f64 / 1000.0);
        let (px, py) = (0.0, dy.clamp(dy_a, dy_b));
        let distancia = ((dx - px).powi(2) + (dy - py).powi(2)).sqrt();
        assert!((2.99..=6.01).contains(&distancia), "a {distancia} u del camino");
        assert!(v.posicion.dist(c) >= 12_000);
    }
}

#[test]
fn el_nivel_del_campamento_sale_del_nivel_de_la_plaza() {
    let m = con_mundo!();
    let (n0, plaza) = plaza_congelada(m, |_| {});
    for (nivel, permitidos) in [(1, vec![1]), (2, vec![1, 2]), (3, vec![2]), (4, vec![2, 3]), (5, vec![3])] {
        let (mut n, _dir) = con_efectivo(m, &n0, plaza, -80_000, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.nivel = nivel);
        n.avanzar_hasta(n.ahora() + 6 * HORA);
        let niveles: Vec<u8> = descontentos(&n, plaza).iter().map(|c| c.nivel).collect();
        assert_eq!(niveles.len(), 6, "plaza de nivel {nivel}");
        assert!(niveles.iter().all(|x| permitidos.contains(x)), "plaza de nivel {nivel}: {niveles:?}");
        if permitidos.len() == 2 {
            assert!(permitidos.iter().all(|x| niveles.contains(x)), "con dos niveles posibles salen los dos: {niveles:?}");
        }
    }
}

#[test]
fn sin_sitio_se_reintenta_a_los_30_minutos_sin_gastar_la_tirada_de_nivel() {
    let m = con_mundo!();
    // Sin intentos no hay sitio válido nunca.
    let (n, plaza) = plaza_congelada(m, |o| o.ubicacion.intentos = 0);
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -20_000, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.nivel = 2);
    let ancla = n.estado().combate.descontento[&plaza].ancla.unwrap();
    let rng = |n: &Nucleo| n.estado().rng.clone().por_debajo(1 << 40);
    n.avanzar_hasta(ancla + 4 * HORA - 1);
    let antes = rng(&n);
    n.avanzar_hasta(ancla + 4 * HORA);
    assert!(descontentos(&n, plaza).is_empty());
    let d = &n.estado().combate.descontento[&plaza];
    assert_eq!((d.ancla, d.reintento_en, d.aparece_en), (Some(ancla), Some(ancla + 4 * HORA + 30 * MIN), Some(ancla + 4 * HORA + 30 * MIN)));
    assert_eq!(citas(&n), vec![(ancla + 4 * HORA + 30 * MIN, SucesoCombate::DescontentoAparece)]);
    assert_eq!(rng(&n), antes, "ni el sitio ni el nivel gastaron tirada");
    n.avanzar_hasta(ancla + 5 * HORA);
    assert_eq!(n.estado().combate.descontento[&plaza].aparece_en, Some(ancla + 5 * HORA + 30 * MIN), "y vuelve a reintentar");
}

#[test]
fn al_cambiar_de_tramo_se_recalcula_con_la_misma_ancla_y_si_ya_venció_sale_uno_solo_en_el_paso_siguiente() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let (n, _dir) = con_efectivo(m, &n, plaza, -20_000, |_| {});
    let ancla = n.estado().combate.descontento[&plaza].ancla.unwrap();
    let mut n = n;
    n.avanzar_hasta(ancla + 90 * MIN);
    assert!(descontentos(&n, plaza).is_empty());
    // Orden −50 (4 como mucho, uno por hora): con la ancla de hace 90 minutos ya venció; sale uno en el paso siguiente y no dos.
    let (mut n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -50_000);
    let t = n.ahora();
    assert_eq!(descontentos(&n, plaza).len(), 1, "uno solo");
    // Salió en el primer paso tras el cambio (con la ancla vieja, no una hora después de él) y es la ancla nueva.
    let ultima = n.estado().combate.descontento[&plaza].ancla.unwrap();
    assert!(ultima > ancla + 90 * MIN && ultima <= t, "{ultima} {t}");
    n.avanzar_hasta(ultima + HORA - 1);
    assert_eq!(descontentos(&n, plaza).len(), 1);
    n.avanzar_hasta(ultima + HORA);
    assert_eq!(descontentos(&n, plaza).len(), 2, "el siguiente, una hora después del primero");
    // Salir del tramo y volver a entrar reinicia la ancla: no sale uno al entrar.
    let (n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = 50_000);
    assert_eq!(n.estado().combate.descontento[&plaza].ancla, None);
    let (n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -80_000);
    assert_eq!(descontentos(&n, plaza).len(), 2, "al entrar no aparece ninguno");
    let reentrada = n.estado().combate.descontento[&plaza].ancla.unwrap();
    assert_eq!(n.estado().combate.descontento[&plaza].aparece_en, Some(reentrada + 30 * MIN));
}

#[test]
fn bajado_el_tope_se_dispersa_uno_cada_2_horas_el_mas_antiguo_primero_sin_tocar_otros_origenes() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |_| {});
    n.avanzar_hasta(n.ahora() + 4 * HORA);
    let ids: Vec<u64> = descontentos(&n, plaza).iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), 6);
    let otros = |n: &Nucleo| n.campamentos_de_bandidos().filter(|b| b.origen != OrigenBandidos::Descontento(plaza)).map(|b| b.id).collect::<Vec<_>>();
    let ajenos = otros(&n);
    assert!(n.campamentos_de_bandidos().any(|b| b.origen == OrigenBandidos::Fundacional(plaza)), "la plaza tiene sus fundacionales");
    // El orden mejora a −30 (tope 2): cuatro de más, uno cada 2 h, desde el primer paso de minuto tras la mejora.
    let (mut n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -30_000);
    let v0 = n.estado().version;
    let desde = n.estado().combate.descontento[&plaza].dispersa_en.expect("hay cita de dispersión") - 2 * HORA;
    assert_eq!(citas(&n), vec![(desde + 2 * HORA, SucesoCombate::DescontentoDispersa)]);
    for k in 0..4 {
        n.avanzar_hasta(desde + (2 * k + 2) * HORA - 1);
        assert_eq!(descontentos(&n, plaza).len(), 6 - k as usize, "antes de la hora {}", 2 * k + 2);
        n.avanzar_hasta(desde + (2 * k + 2) * HORA);
        let vivos: Vec<u64> = descontentos(&n, plaza).iter().map(|c| c.id).collect();
        assert_eq!(vivos, ids[k as usize + 1..], "se va el más antiguo");
    }
    assert!(n.estado().combate.descontento[&plaza].dispersa_en.is_none() && citas(&n).is_empty(), "en el tope ya no hay cita");
    n.avanzar_hasta(n.ahora() + DIA);
    assert_eq!(descontentos(&n, plaza).len(), 2);
    assert_eq!(otros(&n), ajenos, "los fundacionales y los exteriores no se dispersan");
    assert_eq!(hechos(&n, v0, "bandidos.campamento_disperso"), 4);
}

#[test]
fn con_orden_de_menos_10_o_mejor_se_dispersan_todos_a_la_vez_y_empeorar_cancela_la_dispersion() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |_| {});
    n.avanzar_hasta(n.ahora() + 4 * HORA);
    assert_eq!(descontentos(&n, plaza).len(), 6);
    // Con el orden en −5 todos se van, a la vez, a las 2 h.
    let (mut todos, _d1) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -5_000);
    let en = todos.estado().combate.descontento[&plaza].dispersa_en.unwrap();
    todos.avanzar_hasta(en - 1);
    assert_eq!(descontentos(&todos, plaza).len(), 6);
    todos.avanzar_hasta(en);
    assert!(descontentos(&todos, plaza).is_empty());
    assert!(todos.estado().combate.descontento.is_empty() && citas(&todos).is_empty(), "sin tramo y sin campamentos no queda nada");
    // Si el orden vuelve a empeorar antes, la dispersión se cancela.
    let (cancela, _d2) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -30_000);
    assert!(cancela.estado().combate.descontento[&plaza].dispersa_en.is_some());
    let (mut cancela, _d3) = con(m, &cancela, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -80_000);
    assert_eq!(cancela.estado().combate.descontento[&plaza].dispersa_en, None);
    cancela.avanzar_hasta(cancela.ahora() + 6 * HORA);
    assert_eq!(descontentos(&cancela, plaza).len(), 6);
}

#[test]
fn la_conquista_dispersa_los_campamentos_de_descontento_sin_botin_y_reinicia_el_intervalo() {
    let m = con_mundo!();
    let (n, b, _, fin, _dir) = asedio_con(m, -80_000, |e, b| {
        let posicion = e.asentamientos[&b].posicion;
        for _ in 0..2 {
            let id = e.combate.siguiente_bandidos;
            e.combate.siguiente_bandidos += 1;
            e.combate.bandidos.insert(id, CampamentoBandidos { id, posicion, nivel: 1, origen: OrigenBandidos::Descontento(b), bosque: None, ultimo_saqueo: None });
        }
    });
    assert_eq!(n.estado().asentamientos[&b].faccion, 1, "la plaza cayó");
    assert!(descontentos(&n, b).is_empty(), "los de descontento se dispersan");
    assert!(n.campamentos_de_bandidos().any(|c| c.origen == OrigenBandidos::Fundacional(b)), "el fundacional se queda");
    let v0 = n.estado().version;
    let d = &n.estado().combate.descontento[&b];
    // El plazo empieza en la conquista: ni el ancla ni la cita vienen de antes.
    assert!(d.ancla.is_some_and(|a| a >= fin as Instante), "el ancla es la conquista");
    let aparece = d.aparece_en.expect("hay tramo con campamentos tras la conquista");
    assert_eq!(citas(&n), vec![(aparece, SucesoCombate::DescontentoAparece)]);
    let mut n = n;
    n.avanzar_hasta(aparece - 1);
    assert!(descontentos(&n, b).is_empty(), "no antes de cumplirse el intervalo desde la conquista");
    assert_eq!(hechos(&n, v0, "bandidos.campamento_aparece"), 0);
}

#[test]
fn cada_campamento_de_descontento_vivo_resta_5_hasta_30_y_los_fundacionales_no_cuentan() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let con_vivos = |cuantos: u64| {
        con_efectivo(m, &n, plaza, -80_000, |e| {
            let posicion = e.asentamientos[&plaza].posicion;
            for _ in 0..cuantos {
                let id = e.combate.siguiente_bandidos;
                e.combate.siguiente_bandidos += 1;
                e.combate.bandidos.insert(id, CampamentoBandidos { id, posicion, nivel: 1, origen: OrigenBandidos::Descontento(plaza), bosque: None, ultimo_saqueo: None });
            }
        })
    };
    assert!(n.campamentos_de_bandidos().any(|b| b.origen == OrigenBandidos::Fundacional(plaza)));
    for (cuantos, puntos) in [(0, None), (1, Some(-5_000)), (3, Some(-15_000)), (6, Some(-30_000)), (8, Some(-30_000))] {
        let (n, _dir) = con_vivos(cuantos);
        assert_eq!(factor(&n, plaza, "campamentos"), puntos, "{cuantos} campamentos");
        let c = &n.economia(plaza).unwrap().orden.calculo;
        assert_eq!((c.objetivo, c.sin_incidentes), (30_000 + puntos.unwrap_or(0), 30_000));
        let o = nucleo::proyeccion::interior::asentamiento(&n, plaza).unwrap().orden_publico.unwrap();
        assert_eq!((o.hacia, o.sin_incidentes), (c.objetivo, 30_000));
    }
}

#[test]
fn la_foto_conserva_la_cita_la_ancla_y_la_dispersion_y_dos_ejecuciones_dan_lo_mismo() {
    let m = con_mundo!();
    let marcha = || {
        let (n, plaza) = plaza_congelada(m, |_| {});
        let (mut n, dir) = con_efectivo(m, &n, plaza, -80_000, |_| {});
        n.avanzar_hasta(n.ahora() + 100 * MIN);
        (n, plaza, dir)
    };
    let (n, plaza, _dir) = marcha();
    // Con la cita de aparición viva, y la de dispersión recién armada tras mejorar el orden.
    let (mut n, _d) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -50_000);
    assert!(n.estado().combate.descontento[&plaza].dispersa_en.is_some() && n.estado().combate.descontento[&plaza].aparece_en.is_none() || descontentos(&n, plaza).len() <= 4);
    n.avanzar_hasta(n.ahora() + 10 * MIN);
    let plazos = n.estado().combate.descontento[&plaza].clone();
    assert!(plazos.ancla.is_some());
    let reglas = n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.combate.descontento[&plaza], plazos);
    assert_eq!(vuelta.hash(), n.hash_estado());
    // Reiniciar desde la foto y seguir da lo mismo que seguir sin reiniciar.
    let (mut reiniciado, _d2) = retocado(m, &n, |_| {});
    let hasta = n.ahora() + 6 * HORA;
    n.avanzar_hasta(hasta);
    reiniciado.avanzar_hasta(hasta);
    assert_eq!(reiniciado.hash_estado(), n.hash_estado());
    // Y dos ejecuciones desde cero llegan al mismo estado.
    let (a, _, _da) = marcha();
    let (b, _, _db) = marcha();
    assert_eq!(a.hash_estado(), b.hash_estado());
    assert_eq!(a.campamentos_de_bandidos().map(|c| (c.posicion, c.nivel)).collect::<Vec<_>>(), b.campamentos_de_bandidos().map(|c| (c.posicion, c.nivel)).collect::<Vec<_>>());
}

#[test]
fn si_la_plaza_cae_en_ruinas_sus_campamentos_de_descontento_y_sus_citas_se_van_con_ella() {
    let m = con_mundo!();
    let (mut n, plaza) = plaza_congelada(m, |_| {});
    // Sin auto-construcción no hay Leñera, ni madera para el mantenimiento: acaba en ruinas.
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true })).aceptada());
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |_| {});
    n.avanzar_hasta(n.ahora() + 4 * HORA);
    assert_eq!(descontentos(&n, plaza).len(), 6);
    assert!(!n.estado().combate.descontento.is_empty());
    let v0 = n.estado().version;
    let mut dias = 0;
    while n.economia(plaza).is_some() {
        dias += 1;
        assert!(dias <= 60, "debería haber caído en ruinas");
        n.avanzar_hasta(n.ahora() + DIA);
    }
    assert!(descontentos(&n, plaza).is_empty());
    assert!(n.estado().combate.descontento.is_empty() && citas(&n).is_empty());
    assert!(hechos(&n, v0, "bandidos.campamento_disperso") >= 6, "se dispersan con la plaza");
}

// ───────────────────────────── Las resistencias y las ocupaciones (fase 3, cadencias) ─────────────────────────────

use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, Etapa};
use asentamiento::orden::{Incidente, TramoResistencia};
use asentamiento::pueblos::{Cultivo, EstadoPueblo, Pueblo, Sitio};

fn pueblo(id: u64, aldea: bool, incidente: Option<Incidente>) -> Pueblo {
    let sitio = if aldea { Sitio::Punto { pos: Punto::new(0, 0), fertilidad: 100, cultivo: Cultivo::Trigo } } else { Sitio::Nodo(0) };
    let tipo = if aldea { asentamiento::Tipo::Granja } else { asentamiento::Tipo::Mina };
    Pueblo { id, tipo, sitio, nivel: 1, estado: EstadoPueblo::Activo, mejora: None, rebano: None, almacen: asentamiento::Almacen::nuevo(1_000_000), carro: None, lleno: false, nombre: String::new(), incidente }
}

fn avanzada(id: u64, etapa: Etapa) -> Avanzada {
    Avanzada { id, posicion: Punto::new(0, 0), etapa, estado: EstadoAvanzada::Operativa, obra: None, almacen: asentamiento::Almacen::nuevo(0), incidente: None }
}

/// Los incidentes de la plaza: (estructura, resistencia?) con su `desde`.
fn incidentes(n: &Nucleo, plaza: u64) -> Vec<(u64, bool, Instante)> {
    let e = n.economia(plaza).unwrap();
    let mut v: Vec<_> = e.pueblos.iter().filter_map(|p| p.incidente.map(|i| (p.id, i))).chain(e.avanzadas.iter().filter_map(|a| a.incidente.map(|i| (a.id, i)))).map(|(id, i)| match i {
        Incidente::Resistencia { desde } => (id, true, desde),
        Incidente::Ocupacion { desde, .. } => (id, false, desde),
    }).collect();
    v.sort_by_key(|&(id, _, d)| (d, id));
    v
}

fn ocupadas(n: &Nucleo, plaza: u64) -> usize {
    incidentes(n, plaza).iter().filter(|x| !x.1).count()
}

fn resistencias(n: &Nucleo, plaza: u64) -> usize {
    incidentes(n, plaza).iter().filter(|x| x.1).count()
}

/// Las citas de incidentes vigentes en la cola.
fn citas_de_incidentes(n: &Nucleo) -> Vec<(Instante, SucesoCombate)> {
    let e = n.estado();
    let mut v: Vec<_> = e.cola.volcar().into_iter().filter(|x| e.generaciones.es_vigente(x.clave)).filter_map(|x| match x.carga {
        nucleo::Carga::Combate(s @ (SucesoCombate::ResistenciaToca | SucesoCombate::OcupacionToca | SucesoCombate::LiberacionToca)) => Some((x.instante, s)),
        _ => None,
    }).collect();
    v.sort_by_key(|&(t, _)| t);
    v
}

/// Una plaza congelada con esas estructuras y ese efectivo (`ajustar` retoca las reglas del orden). Devuelve el núcleo dos minutos después.
fn con_estructuras(m: &comun::real::M, efectivo: i64, extractores: u64, aldeas: u64, atalayas: u64, fuertes: u64, ajustar: impl FnOnce(&mut asentamiento::orden::ReglasOrden)) -> (Nucleo, u64, tempfile::TempDir) {
    let (n, plaza) = plaza_congelada(m, ajustar);
    let (n, dir) = con_efectivo(m, &n, plaza, efectivo, |e| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        (0..extractores).for_each(|i| eco.pueblos.push(pueblo(9_000 + i, false, None)));
        (0..aldeas).for_each(|i| eco.pueblos.push(pueblo(9_100 + i, true, None)));
        (0..atalayas).for_each(|i| eco.avanzadas.push(avanzada(9_200 + i, Etapa::Atalaya)));
        (0..fuertes).for_each(|i| eco.avanzadas.push(avanzada(9_300 + i, if i % 2 == 0 { Etapa::Fuerte } else { Etapa::Ciudadela })));
    });
    (n, plaza, dir)
}

/// Sin resistencias (tope 0 en todo el rango), para medir solo las ocupaciones.
fn sin_resistencias(o: &mut asentamiento::orden::ReglasOrden) {
    o.cadencias.resistencias = vec![TramoResistencia { desde: -100_000, tope: 0 }];
}

/// Sin ocupaciones (el umbral por debajo de todo), para medir solo las resistencias.
fn sin_ocupaciones(o: &mut asentamiento::orden::ReglasOrden) {
    o.cadencias.ocupacion_bajo_de = -100_001;
}

#[test]
fn la_gravedad_y_el_tope_de_resistencias_cambian_en_los_bordes() {
    let reglas = Reglas::default();
    let c = &reglas.economia.datos.orden.cadencias;
    for (efectivo, gravedad) in [(-70_001, 1), (-79_999, 1), (-80_000, 2), (-89_999, 2), (-90_000, 3), (-99_999, 3), (-100_000, 4)] {
        assert_eq!(c.gravedad(efectivo), gravedad, "orden {efectivo}");
    }
    for (efectivo, tope) in [(-39_999, 0), (-40_000, 0), (-40_001, 1), (-70_000, 1), (-70_001, 2), (-100_000, 2)] {
        assert_eq!(c.tope_de_resistencias(efectivo), tope, "orden {efectivo}");
    }
}

#[test]
fn una_resistencia_cada_2_horas_hasta_el_tope_del_tramo_y_no_mas() {
    let m = con_mundo!();
    for (efectivo, tope) in [(-30_000, 0), (-50_000, 1), (-80_000, 2)] {
        let (mut n, plaza, _dir) = con_estructuras(m, efectivo, 4, 3, 0, 0, sin_ocupaciones);
        let ancla = citas_de_incidentes(&n).first().map_or(n.ahora(), |c| c.0 - 2 * HORA);
        assert_eq!(citas_de_incidentes(&n).len(), usize::from(tope > 0));
        n.avanzar_hasta(ancla + 2 * HORA - 2 * MIN);
        assert_eq!(resistencias(&n, plaza), 0, "orden {efectivo}: ninguna antes de las 2 h");
        n.avanzar_hasta(ancla + 2 * HORA + MIN);
        assert_eq!(resistencias(&n, plaza), tope.min(1), "orden {efectivo}: una a las 2 h");
        n.avanzar_hasta(ancla + 4 * HORA + MIN);
        assert_eq!(resistencias(&n, plaza), tope.min(2), "orden {efectivo}: dos a las 4 h");
        n.avanzar_hasta(ancla + 12 * HORA);
        assert_eq!(resistencias(&n, plaza), tope, "orden {efectivo}: el tope se respeta");
        assert!(citas_de_incidentes(&n).is_empty(), "con el tope lleno no hay cita");
    }
}

#[test]
fn si_sobran_se_retira_una_cada_2_horas_la_mas_antigua_primero() {
    let m = con_mundo!();
    let (n, plaza, _dir) = con_estructuras(m, -80_000, 0, 0, 0, 0, sin_ocupaciones);
    let (mut n, _d) = con_efectivo(m, &n, plaza, -30_000, |e| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.pueblos.push(pueblo(9_001, false, Some(Incidente::Resistencia { desde: 50 })));
        eco.pueblos.push(pueblo(9_002, false, Some(Incidente::Resistencia { desde: 10 })));
    });
    let v0 = n.estado().version;
    let ancla = citas_de_incidentes(&n)[0].0 - 2 * HORA;
    assert_eq!(citas_de_incidentes(&n).len(), 1);
    n.avanzar_hasta(ancla + 2 * HORA - 2 * MIN);
    assert_eq!(resistencias(&n, plaza), 2);
    n.avanzar_hasta(ancla + 2 * HORA + MIN);
    assert_eq!(incidentes(&n, plaza).iter().map(|x| x.0).collect::<Vec<_>>(), vec![9_001], "se va la de desde 10");
    n.avanzar_hasta(ancla + 4 * HORA + MIN);
    assert_eq!(resistencias(&n, plaza), 0);
    assert_eq!(hechos(&n, v0, "orden.resistencia_fin"), 2);
}

#[test]
fn nunca_una_resistencia_sobre_la_ultima_aldea_sin_incidente() {
    let m = con_mundo!();
    // Una sola aldea: nada, aunque el tramo admita dos.
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 0, 1, 0, 0, sin_ocupaciones);
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    assert_eq!(resistencias(&n, plaza), 0);
    // Dos aldeas: solo una de las dos, aunque el tope sea 2.
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 0, 2, 0, 0, sin_ocupaciones);
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    assert_eq!(resistencias(&n, plaza), 1);
    // Con un extractor sí llegan las dos: la aldea que queda y el extractor.
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 1, 2, 0, 0, sin_ocupaciones);
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    assert_eq!(resistencias(&n, plaza), 2);
    assert!(incidentes(&n, plaza).iter().filter(|x| x.0 >= 9_100).count() <= 1);
}

#[test]
fn la_ocupacion_llega_tras_4_horas_seguidas_bajo_70_un_intento_cada_4_horas_y_con_tope_2() {
    let m = con_mundo!();
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 3, 3, 2, 0, sin_resistencias);
    let ancla = citas_de_incidentes(&n)[0].0 - 4 * HORA;
    assert!(ancla <= n.ahora() && ancla > n.ahora() - 2 * MIN, "la cuenta empezó en el primer paso de minuto bajo −70");
    assert_eq!(citas_de_incidentes(&n), vec![(ancla + 4 * HORA, SucesoCombate::OcupacionToca)]);
    n.avanzar_hasta(ancla + 4 * HORA - 1);
    assert_eq!(ocupadas(&n, plaza), 0);
    n.avanzar_hasta(ancla + 4 * HORA);
    assert_eq!(ocupadas(&n, plaza), 1);
    n.avanzar_hasta(ancla + 8 * HORA - 1);
    assert_eq!(ocupadas(&n, plaza), 1);
    n.avanzar_hasta(ancla + 8 * HORA);
    assert_eq!(ocupadas(&n, plaza), 2);
    n.avanzar_hasta(ancla + 24 * HORA);
    assert_eq!(ocupadas(&n, plaza), 2, "el tope es 2");
    // La gravedad es la del orden de ese instante (−80: media).
    let eco = n.economia(plaza).unwrap();
    assert!(eco.pueblos.iter().filter_map(|p| p.incidente).chain(eco.avanzadas.iter().filter_map(|a| a.incidente)).all(|i| matches!(i, Incidente::Ocupacion { gravedad: 2, .. })));
}

#[test]
fn fuertes_y_ciudadelas_nunca_se_ocupan_y_sin_objetivo_no_hay_intento() {
    let m = con_mundo!();
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 0, 0, 0, 4, sin_resistencias);
    n.avanzar_hasta(n.ahora() + 24 * HORA);
    assert!(incidentes(&n, plaza).is_empty());
    // Sin acumular: aparece un objetivo y el intento llega en su turno, de uno en uno.
    let (n2, _d) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.avanzadas.extend([avanzada(9_500, Etapa::Atalaya), avanzada(9_501, Etapa::Atalaya)]));
    let mut n2 = n2;
    n2.avanzar_hasta(n2.ahora() + 4 * HORA + MIN);
    assert_eq!(ocupadas(&n2, plaza), 1, "un intento por intervalo, sin acumular los perdidos");
}

#[test]
fn si_el_orden_sube_a_menos_70_la_cuenta_de_las_4_horas_se_reinicia() {
    let m = con_mundo!();
    let (mut n, plaza, _dir) = con_estructuras(m, -80_000, 3, 0, 0, 0, sin_resistencias);
    n.avanzar_hasta(n.ahora() + 3 * HORA);
    let (mut n, _d) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -70_000);
    assert!(citas_de_incidentes(&n).is_empty() && n.estado().combate.incidentes.is_empty(), "en −70 no hay ocupación ni cita");
    n.avanzar_hasta(n.ahora() + 2 * HORA);
    let (mut n, _d) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -80_000);
    let nueva = n.estado().combate.incidentes[&plaza].ocupacion_en.expect("la cuenta vuelve a empezar");
    assert!(nueva >= n.ahora() - 2 * MIN + 4 * HORA - 2 * MIN);
    n.avanzar_hasta(nueva - 1);
    assert_eq!(ocupadas(&n, plaza), 0, "las 3 h de antes no cuentan");
    n.avanzar_hasta(nueva);
    assert_eq!(ocupadas(&n, plaza), 1);
}

fn ocupacion(desde: Instante) -> Option<Incidente> {
    Some(Incidente::Ocupacion { desde, gravedad: 1, nivel_plaza: 1 })
}

#[test]
fn con_menos_de_70_o_mejor_se_libera_una_ocupacion_cada_4_horas_la_mas_antigua_primero() {
    let m = con_mundo!();
    let (n, plaza, _dir) = con_estructuras(m, -80_000, 0, 0, 0, 0, sin_resistencias);
    let (mut n, _d) = con_efectivo(m, &n, plaza, -60_000, |e| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.pueblos.push(pueblo(9_001, false, ocupacion(50)));
        eco.pueblos.push(pueblo(9_002, false, ocupacion(10)));
        eco.avanzadas.push(Avanzada { incidente: ocupacion(30), ..avanzada(9_200, Etapa::Atalaya) });
    });
    let (ancla, v0) = (citas_de_incidentes(&n)[0].0 - 4 * HORA, n.estado().version);
    assert_eq!(citas_de_incidentes(&n), vec![(ancla + 4 * HORA, SucesoCombate::LiberacionToca)]);
    n.avanzar_hasta(ancla + 4 * HORA - 1);
    assert_eq!(ocupadas(&n, plaza), 3);
    n.avanzar_hasta(ancla + 4 * HORA);
    assert_eq!(incidentes(&n, plaza).iter().map(|x| x.0).collect::<Vec<_>>(), vec![9_200, 9_001], "se fue la de desde 10");
    n.avanzar_hasta(ancla + 8 * HORA);
    assert_eq!(incidentes(&n, plaza).iter().map(|x| x.0).collect::<Vec<_>>(), vec![9_001], "luego la de desde 30");
    n.avanzar_hasta(ancla + 12 * HORA);
    assert_eq!(ocupadas(&n, plaza), 0);
    assert_eq!(hechos(&n, v0, "orden.liberada"), 3);
    assert!(citas_de_incidentes(&n).is_empty());
}

#[test]
fn la_liberacion_administrativa_se_cancela_si_el_orden_vuelve_a_bajar_de_menos_70() {
    let m = con_mundo!();
    let (n, plaza, _dir) = con_estructuras(m, -80_000, 0, 0, 0, 0, sin_resistencias);
    let (mut n, _d) = con_efectivo(m, &n, plaza, -60_000, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.pueblos.push(pueblo(9_001, false, ocupacion(10))));
    n.avanzar_hasta(n.ahora() + 3 * HORA);
    let (mut n, _d) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -80_000);
    assert!(n.estado().combate.incidentes[&plaza].liberacion_en.is_none());
    n.avanzar_hasta(n.ahora() + 3 * HORA);
    assert_eq!(ocupadas(&n, plaza), 1, "no se libera estando por debajo de −70");
}

#[test]
fn la_conquista_libera_todas_las_resistencias_y_ocupaciones_y_reinicia_los_plazos() {
    let m = con_mundo!();
    let (n, b, _, fin, _dir) = asedio_con(m, -80_000, |e, b| {
        let eco = &mut e.asentamientos.get_mut(&b).unwrap().economia;
        eco.pueblos.push(pueblo(9_001, false, Some(Incidente::Resistencia { desde: 10 })));
        eco.pueblos.push(pueblo(9_002, false, ocupacion(20)));
        eco.avanzadas.push(Avanzada { incidente: ocupacion(30), ..avanzada(9_200, Etapa::Atalaya) });
    });
    assert_eq!(n.estado().asentamientos[&b].faccion, 1, "la plaza cayó");
    assert!(incidentes(&n, b).is_empty(), "todo liberado");
    let d = n.estado().combate.incidentes.get(&b);
    assert!(d.is_none_or(|d| d.ocupacion_en.is_none_or(|en| en >= fin as Instante + 4 * HORA)), "los plazos empiezan en la conquista");
}

#[test]
fn si_la_plaza_cae_en_ruinas_sus_incidentes_y_citas_se_van_con_ella() {
    let m = con_mundo!();
    let (mut n, plaza) = plaza_congelada(m, |_| {});
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true })).aceptada());
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.pueblos.push(pueblo(9_002, false, ocupacion(20))));
    assert!(!citas_de_incidentes(&n).is_empty());
    let v0 = n.estado().version;
    let mut dias = 0;
    while n.economia(plaza).is_some() {
        dias += 1;
        assert!(dias <= 60, "debería haber caído en ruinas");
        n.avanzar_hasta(n.ahora() + DIA);
    }
    assert!(n.estado().combate.incidentes.is_empty() && citas_de_incidentes(&n).is_empty());
    assert!(hechos(&n, v0, "orden.liberada") >= 1);
}

#[test]
fn la_foto_a_mitad_de_los_plazos_y_dos_ejecuciones_dan_lo_mismo() {
    let m = con_mundo!();
    let marcha = || {
        let (mut n, plaza, dir) = con_estructuras(m, -80_000, 3, 2, 2, 0, |_| {});
        n.avanzar_hasta(n.ahora() + 3 * HORA);
        (n, plaza, dir)
    };
    let (mut n, plaza, _dir) = marcha();
    let plazos = n.estado().combate.incidentes[&plaza].clone();
    assert!(plazos.ocupacion_en.is_some() && plazos.resistencia_en.is_some() || resistencias(&n, plaza) > 0);
    let reglas = n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.combate.incidentes[&plaza], plazos);
    assert_eq!(vuelta.hash(), n.hash_estado());
    let (mut reiniciado, _d2) = retocado(m, &n, |_| {});
    let hasta = n.ahora() + 12 * HORA;
    n.avanzar_hasta(hasta);
    reiniciado.avanzar_hasta(hasta);
    assert_eq!(reiniciado.hash_estado(), n.hash_estado());
    assert!(ocupadas(&n, plaza) > 0 && resistencias(&n, plaza) > 0);
    let (mut a, pa, _da) = marcha();
    let (mut b, pb, _db) = marcha();
    a.avanzar_hasta(hasta);
    b.avanzar_hasta(hasta);
    assert_eq!(incidentes(&a, pa), incidentes(&b, pb));
    assert_eq!(a.hash_estado(), b.hash_estado());
}

// ───────────────────────────── La plaza tomada: sus efectos (fase 4, bloque A) ─────────────────────────────

use asentamiento::asentamiento::Tomada;

/// Pone la plaza tomada desde `desde`, con el nivel que tenga ahora como reservado.
fn tomar(e: &mut Estado, plaza: u64, desde: Instante) {
    let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
    eco.tomada = Some(Tomada { desde, suelo_poblacion: 20, nivel_reservado: eco.nivel_actual() });
}

#[test]
fn una_plaza_tomada_cuenta_en_el_cupo_de_su_nivel_reservado_y_al_dejar_de_estarlo_en_el_operativo() {
    let m = con_mundo!();
    let (mut n, plaza, _) = plaza_sola(m);
    assert!(n.aplicar_en(0, admin("nf", Comando::FijarNivelFaccion { faccion: 1, nivel: 5 })).aceptada());
    let ocupadas = |n: &Nucleo, nivel: u32| n.cupos_de_faccion(1).niveles.iter().find(|x| x.0 == nivel).unwrap().2;
    let degradada = |e: &mut Estado| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        (eco.nivel, eco.medidor.nivel_actual) = (3, 3);
    };
    let (n3, _d3) = con(m, &n, degradada);
    assert_eq!((ocupadas(&n3, 3), ocupadas(&n3, 2)), (1, 0), "sin tomar, cuenta por su nivel operativo");
    // Tomada con el 3 reservado y ya degradada al 2: sigue ocupando el cupo del 3 y no el del 2.
    let (n2, _d2) = con(m, &n, |e| {
        degradada(e);
        let ahora = 0;
        tomar(e, plaza, ahora);
        e.asentamientos.get_mut(&plaza).unwrap().economia.medidor.nivel_actual = 2;
    });
    assert_eq!((ocupadas(&n2, 3), ocupadas(&n2, 2)), (1, 0));
    // Al dejar de estar tomada vuelve a contar por el operativo.
    let (nr, _dr) = con(m, &n2, |e| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.tomada = None;
    });
    assert_eq!((ocupadas(&nr, 3), ocupadas(&nr, 2)), (0, 1));
}

#[test]
fn en_tomada_no_aparecen_campamentos_de_descontento_ni_se_dispersan_los_que_hay_y_sus_plazos_se_quitan() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |_| {});
    n.avanzar_hasta(n.ahora() + 4 * HORA);
    let vivos: Vec<u64> = descontentos(&n, plaza).iter().map(|c| c.id).collect();
    assert_eq!(vivos.len(), 6, "sin tomar, aparecen hasta el tope");
    // Tomada y con el orden en −100 (tope 6): sin plazos, y con las citas viejas no pasa nada. Aunque el orden se «recuperase» hasta −10 (que dispersa todos), no se dispersa ninguno.
    let ahora = n.ahora();
    let (mut n, _dir) = con(m, &n, |e| tomar(e, plaza, ahora));
    assert!(n.estado().combate.descontento.is_empty() && citas(&n).is_empty());
    n.avanzar_hasta(n.ahora() + 2 * DIA);
    assert_eq!(descontentos(&n, plaza).iter().map(|c| c.id).collect::<Vec<_>>(), vivos, "los que hay siguen vivos");
    let (mut n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -10_000);
    n.avanzar_hasta(n.ahora() + DIA);
    assert_eq!(descontentos(&n, plaza).len(), 6, "ni siquiera con el orden que dispersaría todos");
    assert!(n.estado().combate.descontento.is_empty() && citas(&n).is_empty());
    // Con la plaza tomada desde el principio, tampoco aparece ninguno nuevo.
    let (n0, plaza0) = plaza_congelada(m, |_| {});
    let (mut n0, _d0) = con_efectivo(m, &n0, plaza0, -80_000, |e| tomar(e, plaza0, 0));
    n0.avanzar_hasta(n0.ahora() + 2 * DIA);
    assert!(descontentos(&n0, plaza0).is_empty() && n0.estado().combate.descontento.is_empty() && citas(&n0).is_empty());
}

#[test]
fn en_tomada_no_nacen_resistencias_ni_ocupaciones_ni_se_liberan_y_las_que_hay_se_conservan() {
    let m = con_mundo!();
    let (n, plaza) = plaza_congelada(m, |_| {});
    let resistencia = |e: &mut Estado| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.pueblos.push(pueblo(9_000, false, Some(Incidente::Resistencia { desde: 0 })));
        eco.pueblos.push(pueblo(9_001, false, Some(Incidente::Ocupacion { desde: 0, gravedad: 1, nivel_plaza: 1 })));
        (0..4).for_each(|i| eco.pueblos.push(pueblo(9_100 + i, false, None)));
    };
    // Sin tomar y con el orden en −80, nacen más resistencias y hay citas.
    let (mut libre, _dl) = con_efectivo(m, &n, plaza, -80_000, resistencia);
    assert!(!citas_de_incidentes(&libre).is_empty());
    libre.avanzar_hasta(libre.ahora() + 12 * HORA);
    assert!(resistencias(&libre, plaza) > 1);
    // Tomada: nada nuevo, nada liberado (con el orden en −10 se liberarían) y ni una cita.
    let (mut n, _dir) = con_efectivo(m, &n, plaza, -80_000, |e| {
        resistencia(e);
        tomar(e, plaza, 0);
    });
    assert!(citas_de_incidentes(&n).is_empty() && !n.estado().combate.incidentes.contains_key(&plaza));
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    assert_eq!((resistencias(&n, plaza), ocupadas(&n, plaza)), (1, 1));
    let (mut n, _dir) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -10_000);
    n.avanzar_hasta(n.ahora() + 12 * HORA);
    assert_eq!((resistencias(&n, plaza), ocupadas(&n, plaza)), (1, 1));
    assert!(citas_de_incidentes(&n).is_empty());
}

#[test]
fn la_proyeccion_enseña_la_plaza_tomada_a_un_extraño_sin_los_campos_propios_y_al_interior_con_ellos() {
    use nucleo::proyeccion::{interior, propios, vista};
    let m = con_mundo!();
    let (n, plaza, _) = plaza_sola(m);
    let dia = n.estado().reglas.economia.datos.orden.tomada.deterioro;
    let (n, _dir) = con(m, &n, |e| {
        let eco = &mut e.asentamientos.get_mut(&plaza).unwrap().economia;
        (eco.nivel, eco.medidor.nivel_actual) = (3, 3);
        tomar(e, plaza, 5 * MIN);
        e.asentamientos.get_mut(&plaza).unwrap().economia.retomada_hasta = Some(9 * MIN);
    });
    let fuera = vista::plaza_avistada(&n, plaza);
    let t = fuera.tomada.expect("a la vista de todos");
    assert_eq!((t.desde_ms, t.nivel, t.poblacion_minima, t.proximo_deterioro_ms), (5 * MIN, 3, 0, None), "sin los campos propios");
    assert_eq!(fuera.retomada_hasta_ms, None);
    let dentro = interior::asentamiento(&n, plaza).unwrap();
    let t = dentro.tomada.expect("en el interior");
    assert_eq!((t.desde_ms, t.nivel, t.poblacion_minima, t.proximo_deterioro_ms), (5 * MIN, 3, 20, Some(5 * MIN + dia)));
    assert_eq!(dentro.retomada_hasta_ms, Some(9 * MIN));
    assert_eq!(propios::solo_lo_propio(&dentro).tomada, dentro.tomada, "la plaza propia lo recibe por FACCION");
    // En el nivel 1 ya no pierde más: no hay próximo deterioro.
    let (n1, _d1) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.medidor.nivel_actual = 1);
    assert_eq!(interior::asentamiento(&n1, plaza).unwrap().tomada.unwrap().proximo_deterioro_ms, None);
    // Sin tomar, nada.
    let (n0, _d0) = con(m, &n, |e| e.asentamientos.get_mut(&plaza).unwrap().economia.tomada = None);
    assert!(vista::plaza_avistada(&n0, plaza).tomada.is_none() && interior::asentamiento(&n0, plaza).unwrap().tomada.is_none());
}

#[test]
fn la_proyeccion_da_el_fin_del_empuje_de_fundacion_mientras_dura_y_nada_despues() {
    use nucleo::proyeccion::{interior, propios};
    let m = con_mundo!();
    let (n, plaza, _) = plaza_sola(m);
    let fundado = n.estado().asentamientos[&plaza].fundado_en;
    let dentro = interior::asentamiento(&n, plaza).unwrap();
    assert_eq!(dentro.empuje_hasta_ms, Some(fundado + 24 * 60 * MIN));
    assert_eq!(propios::solo_lo_propio(&dentro).empuje_hasta_ms, dentro.empuje_hasta_ms, "la plaza propia lo recibe por FACCION");
    // Una plaza fundada hace 25 horas ya no está en el empuje: ausente.
    let (n2, _dir) = con(m, &n, |e| {
        let a = e.asentamientos.get_mut(&plaza).unwrap();
        a.fundado_en -= 25 * 60 * MIN;
        a.economia.fundado_en -= 25 * 60 * MIN;
    });
    assert_eq!(interior::asentamiento(&n2, plaza).unwrap().empuje_hasta_ms, None);
}

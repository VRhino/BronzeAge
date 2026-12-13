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

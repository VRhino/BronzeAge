use super::*;
use base::{Rng, Vertice};

const U: Mil = 1000;

fn plan(vs: &[(Mil, Mil, Instante)]) -> Plan {
    Plan::nuevo(1, vs.iter().map(|&(x, y, en)| Vertice { p: Punto::new(x, y), en }).collect())
}

fn o(v: &[(Punto, Mil)]) -> Ojos {
    Ojos::nuevos(v.to_vec())
}

fn pt(x: Mil, y: Mil) -> Punto {
    Punto::new(x, y)
}

#[test]
fn entra_y_sale_de_la_vista() {
    let columna = plan(&[(0, 100 * U, 0), (200 * U, 100 * U, 200_000)]);
    let obs = [Observador::fijo(1, pt(100 * U, 100 * U), 30 * U)];
    let mov = [Movil::new(7, 2, Donde::Plan(&columna))];
    let v = Vision::new();
    let m0 = v.muestrear(0, &obs, &mov);
    let m1 = v.muestrear(100_000, &obs, &mov);
    let m2 = v.muestrear(200_000, &obs, &mov);
    assert_eq!(m0.de(1), &[] as &[u64]);
    assert_eq!(m1.de(1), &[7]);
    assert_eq!(m2.de(1), &[] as &[u64]);
    assert_eq!(diff(&m0, &m1).por_faccion, vec![(1, CambioVista { entran: vec![7], salen: vec![] })]);
    assert_eq!(diff(&m1, &m2).por_faccion, vec![(1, CambioVista { entran: vec![], salen: vec![7] })]);
    assert!(diff(&m1, &m1).por_faccion.is_empty());
    assert_eq!(m0.de(2), &[7]);
}

#[test]
fn el_radio_no_es_estricto_y_la_plaza_ve_solo_su_zona() {
    let obs = [Observador::fijo(1, pt(0, 0), 30 * U)];
    let fijo = |x| Donde::Fijo(pt(x, 0));
    let mov = [Movil::new(1, 2, fijo(30 * U)), Movil::new(2, 2, fijo(30 * U + 1)), Movil::new(3, 2, fijo(60 * U))];
    assert_eq!(Vision::new().muestrear(0, &obs, &mov).de(1), &[1]);
}

#[test]
fn aliados_comparten_lo_visible_pero_no_lo_explorado() {
    let columna_c = plan(&[(500 * U, 500 * U, 0), (500 * U, 500 * U, 1)]);
    let obs = [
        Observador::fijo(2, pt(500 * U, 500 * U), radios::EJERCITO),
        Observador::fijo(1, pt(0, 0), radios::EJERCITO),
    ];
    let mov = [Movil::new(9, 3, Donde::Plan(&columna_c))];
    let sin = Vision::new().muestrear(0, &obs, &mov);
    assert_eq!((sin.de(1), sin.de(2), sin.de(4)), (&[] as &[u64], &[9u64][..], &[] as &[u64]));
    let con = Vision::con_alianzas([(2, 1)]);
    let m = con.muestrear(0, &obs, &mov);
    assert_eq!((m.de(1), m.de(2)), (&[9u64][..], &[9u64][..]));
    assert_eq!(con.aliados(1), vec![2]);
}

#[test]
fn caravana_grande_llama_la_atencion_desde_mas_lejos() {
    let obs = [Observador::fijo(1, pt(0, 0), radios::EJERCITO)];
    let mut grande = Movil::new(1, 2, Donde::Fijo(pt(50 * U, 0)));
    let normal = Movil::new(2, 2, Donde::Fijo(pt(50 * U, 0)));
    grande.atencion = Some(radios::CARAVANA_GRANDE);
    assert_eq!(Vision::new().muestrear(0, &obs, &[grande, normal]).de(1), &[1]);
    grande.donde = Donde::Fijo(pt(61 * U, 0));
    assert_eq!(Vision::new().muestrear(0, &obs, &[grande]).de(1), &[] as &[u64]);
}

fn mundo_aleatorio(semilla: u64, n_mov: usize, n_fac: u32) -> (Vec<Plan>, Vec<Plan>, Vec<(u32, bool)>) {
    let mut rng = Rng::nuevo(semilla);
    let plan_al_azar = |rng: &mut Rng| {
        let n = 1 + rng.por_debajo(4) as usize;
        let mut t = 0;
        let vs: Vec<_> = (0..n)
            .map(|_| {
                t += rng.por_debajo(60_000) as i64;
                (rng.por_debajo(400_000) as i64, rng.por_debajo(300_000) as i64, t)
            })
            .collect();
        plan(&vs)
    };
    let moviles: Vec<_> = (0..n_mov).map(|_| plan_al_azar(&mut rng)).collect();
    let obs: Vec<_> = (0..n_mov / 2).map(|_| plan_al_azar(&mut rng)).collect();
    let meta = (0..n_mov).map(|_| (rng.por_debajo(n_fac as u64) as u32, rng.por_debajo(20) == 0)).collect();
    (moviles, obs, meta)
}

fn armar<'a>(pm: &'a [Plan], po: &'a [Plan], meta: &[(u32, bool)], n_fac: u32) -> (Vec<Observador<'a>>, Vec<Movil<'a>>) {
    let obs = po.iter().enumerate().map(|(i, p)| Observador::movil(i as u32 % n_fac, p, if i % 3 == 0 { 12 * U } else { 30 * U })).collect();
    let mov = pm
        .iter()
        .zip(meta)
        .enumerate()
        .map(|(i, (p, &(f, grande)))| {
            let mut m = Movil::new(i as u64, f, Donde::Plan(p));
            m.atencion = grande.then_some(radios::CARAVANA_GRANDE);
            m
        })
        .collect();
    (obs, mov)
}

fn fuerza_bruta(v: &Vision, t: Instante, obs: &[Observador], mov: &[Movil]) -> Muestra {
    let mut fs: Vec<u32> = obs.iter().map(|o| o.faccion).chain(mov.iter().map(|m| m.faccion)).collect();
    fs.sort_unstable();
    fs.dedup();
    let por_faccion = fs
        .into_iter()
        .map(|f| {
            let mut grupo = v.aliados(f);
            grupo.push(f);
            let mut ids = vec![];
            for m in mov {
                let Some(p) = m.donde.en(t) else { continue };
                let visto = m.faccion == f
                    || obs.iter().filter(|o| grupo.contains(&o.faccion)).any(|o| {
                        let c = o.donde.en(t).unwrap();
                        c.dist2(p) <= (o.radio as i128).pow(2) || m.atencion.is_some_and(|a| c.dist2(p) <= (a as i128).pow(2))
                    });
                if visto {
                    ids.push(m.entidad);
                }
            }
            ids.sort_unstable();
            (f, ids)
        })
        .collect();
    Muestra { t, por_faccion }
}

fn con_hilos<T: Send>(n: usize, f: impl FnOnce() -> T + Send) -> T {
    rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap().install(f)
}

#[test]
fn coincide_con_fuerza_bruta_y_no_depende_de_los_hilos() {
    let n_fac = 12;
    let (pm, po, meta) = mundo_aleatorio(7, 600, n_fac);
    let (obs, mov) = armar(&pm, &po, &meta, n_fac);
    let v = Vision::con_alianzas([(0, 1), (1, 2), (5, 9)]);
    for t in [0, 90_000, 250_000] {
        let esperado = fuerza_bruta(&v, t, &obs, &mov);
        let a = con_hilos(1, || v.muestrear(t, &obs, &mov));
        let b = con_hilos(8, || v.muestrear(t, &obs, &mov));
        assert_eq!(a, esperado, "rejilla == fuerza bruta en t={t}");
        assert_eq!(a, b, "1 y 8 hilos dan lo mismo");
        assert!(a.por_faccion.iter().map(|(_, v)| v.len()).sum::<usize>() > 100, "la prueba debe ver cosas");
    }
}

#[test]
fn el_orden_de_entrada_no_cambia_la_muestra() {
    let n_fac = 6;
    let (pm, po, meta) = mundo_aleatorio(3, 200, n_fac);
    let (obs, mov) = armar(&pm, &po, &meta, n_fac);
    let v = Vision::new();
    let a = v.muestrear(60_000, &obs, &mov);
    let (mut obs2, mut mov2) = (obs.clone(), mov.clone());
    obs2.reverse();
    mov2.reverse();
    assert_eq!(a, v.muestrear(60_000, &obs2, &mov2));
}

const T: i64 = 4000;

fn marcadas(m: &Mascara) -> Vec<(usize, usize)> {
    (0..m.filas()).flat_map(|f| (0..m.columnas()).map(move |c| (c, f))).filter(|&(c, f)| m.get(c, f)).collect()
}

#[test]
fn niebla_reglas_del_documento() {
    let mut n = Mascara::nueva(10, 10, T);
    assert!(n.marcar_vision(pt(2 * T + 2000, 3 * T + 2000), 0));
    assert!(n.get(2, 3) && !n.get(3, 3));
    assert!(!n.marcar_vision(pt(2 * T + 2000, 3 * T + 2000), 0), "sin novedad: false");
    let mut m = Mascara::nueva(10, 10, T);
    m.marcar_vision(pt(2 * T + 100, 3 * T + 100), 100);
    assert!(m.get(2, 3) && !m.get(3, 3) && !m.get(2, 4));
    let mut k = Mascara::nueva(10, 10, T);
    k.marcar_vision(pt(5 * T + 2000, 5 * T + 2000), 4000);
    assert_eq!(marcadas(&k), vec![(5, 4), (4, 5), (5, 5), (6, 5), (5, 6)]);
    k.marcar_vision(pt(-1000, -1000), 50_000);
    assert!(k.get(0, 0) && k.explorado_en(pt(10, 10)) && !k.explorado_en(pt(-1, 10)));
}

#[test]
fn niebla_orden_de_bits_volcado_y_restauracion() {
    let mut n = Mascara::nueva(10, 10, T);
    n.marcar_vision(pt(9 * T + 2000, 2000), 0);
    assert_eq!(n.bytes().len(), 13);
    assert_eq!((n.bytes()[0], n.bytes()[1]), (0, 0b10));
    n.marcar_vision(pt(2000, 2000), 0);
    assert_eq!((n.bytes()[0], n.bytes()[1]), (1, 0b10));
    assert_eq!(Mascara::desde_bytes(10, 10, T, n.bytes()), n);
    assert_eq!(Mascara::desde_bytes(10, 10, T, &[0xff]).contar(), 8);
    assert_eq!(Mascara::desde_bytes(10, 10, T, &[0xff; 40]).contar(), 100);
    let mut a = Mascara::desde_bytes(10, 10, T, &[0b1]);
    a.fundir(&Mascara::desde_bytes(10, 10, T, &[0b10]));
    assert_eq!(a.bytes()[0], 0b11, "fundir es el OR de lo explorado");
    assert_eq!(rejilla(2_667_000, 2_000_000, 5_000), (534, 400), "la rejilla del mapa real con celdas de 5 unidades");
}

#[test]
fn barrer_marca_lo_que_vio_por_el_camino_y_nada_mas() {
    let p = plan(&[(20 * U, 30 * U, 0), (180 * U, 150 * U, 200_000), (60 * U, 210 * U, 330_000)]);
    let r = recorrido(&p, pt(0, 0), 0, 400_000);
    assert!(r.windows(2).all(|w| (w[1].p.x - w[0].p.x).abs().max((w[1].p.y - w[0].p.y).abs()) <= 100 * U), "los tramos largos se parten");
    let mut barrido = Mascara::nueva(60, 60, T);
    assert!(barrido.barrer(&r, 30 * U));
    let (mut dentro, mut fuera) = (Mascara::nueva(60, 60, T), Mascara::nueva(60, 60, T));
    for t in (0..=330_000).step_by(100) {
        let q = p.posicion_en(t).unwrap();
        dentro.marcar_vision(q, 30 * U);
        fuera.marcar_vision(q, 30 * U + 100);
    }
    let mut union = barrido.clone();
    union.fundir(&dentro);
    assert_eq!(union, barrido, "todo lo que se ve desde el camino queda barrido");
    let mut techo = fuera.clone();
    techo.fundir(&barrido);
    assert_eq!(techo, fuera, "y nada que no se viera");
    assert!(!barrido.barrer(&r, 30 * U), "barrer dos veces lo mismo no descubre nada");
    let mut quieto = Mascara::nueva(60, 60, T);
    quieto.barrer(&recorrido(&Plan::default(), pt(100 * U, 100 * U), 0, 50_000), 15 * U);
    let mut disco = Mascara::nueva(60, 60, T);
    disco.marcar_vision(pt(100 * U, 100 * U), 15 * U);
    assert_eq!(quieto, disco);
}

#[test]
fn ultima_vez_da_el_instante_en_que_el_punto_salio_de_la_vista() {
    let p = plan(&[(0, 0, 0), (100 * U, 0, 100_000)]);
    let r = recorrido(&p, pt(0, 0), 0, 200_000);
    let t = ultima_vez(&r, pt(50 * U, 10 * U), 30 * U).unwrap();
    assert!((78_283..=78_285).contains(&t), "{t}");
    assert_eq!(ultima_vez(&r, pt(50 * U, 31 * U), 30 * U), None, "nunca a menos de 30");
    assert_eq!(ultima_vez(&r, pt(100 * U, 20 * U), 30 * U), Some(200_000), "lo ve todavía al acabar el recorrido");
    assert_eq!(ultima_vez(&r, pt(-30 * U, 0), 30 * U), Some(0), "solo en el primer instante (no estricto)");
    let r = recorrido(&p, pt(0, 0), 0, 50_000);
    assert_eq!(ultima_vez(&r, pt(80 * U, 0), 30 * U), Some(50_000));
}

#[test]
fn tramo_visible_corta_en_el_horizonte_y_no_revela_el_destino() {
    let p = plan(&[(0, 0, 0), (1000 * U, 0, 1_000_000)]);
    let tr = tramo_visible(&p, 100_000, 30_000, &o(&[(pt(100 * U, 0), 10_000 * U)]));
    assert_eq!(tr, vec![Vertice { p: pt(100 * U, 0), en: 100_000 }, Vertice { p: pt(130 * U, 0), en: 130_000 }]);
    assert!(tr.iter().all(|v| v.p.x < 1000 * U), "ningún vértice llega al destino");
}

#[test]
fn tramo_visible_se_recorta_al_alcance_de_los_ojos_y_conserva_vertices_intermedios() {
    let p = plan(&[(0, 0, 0), (100 * U, 0, 100_000), (100 * U, 100 * U, 200_000)]);
    assert_eq!(tramo_visible(&p, 0, 60_000, &o(&[(pt(0, 0), 30 * U)])), vec![Vertice { p: pt(0, 0), en: 0 }, Vertice { p: pt(30 * U, 0), en: 30_000 }]);
    let dos = [(pt(0, 0), 30 * U), (pt(50 * U, 0), 30 * U)];
    assert_eq!(tramo_visible(&p, 0, 60_000, &o(&dos)), vec![Vertice { p: pt(0, 0), en: 0 }, Vertice { p: pt(60 * U, 0), en: 60_000 }]);
    assert_eq!(tramo_visible(&p, 0, 150_000, &o(&dos)).last(), Some(&Vertice { p: pt(80 * U, 0), en: 80_000 }), "sale del segundo por x = 80");
    assert_eq!(tramo_visible(&p, 0, 100_000, &o(&[(pt(50 * U, 0), 10 * U)])), vec![Vertice { p: pt(40 * U, 0), en: 40_000 }, Vertice { p: pt(60 * U, 0), en: 60_000 }]);
    let tr = tramo_visible(&p, 50_000, 100_000, &o(&[(pt(100 * U, 0), 60 * U)]));
    assert_eq!(tr.len(), 3);
    assert_eq!(tr[1], Vertice { p: pt(100 * U, 0), en: 100_000 });
    assert_eq!(tr[2], Vertice { p: pt(100 * U, 50 * U), en: 150_000 });
    let d = plan(&[(0, 0, 0), (100 * U, 100 * U, 100_000)]);
    let fin = *tramo_visible(&d, 0, 100_000, &o(&[(pt(0, 0), 50 * U)])).last().unwrap();
    assert!(fin.en == 35_355 && (fin.p.x as i128).pow(2) + (fin.p.y as i128).pow(2) <= (50 * U as i128).pow(2), "{fin:?}");
}

#[test]
fn tramo_visible_vacio_fuera_del_alcance_o_del_horizonte() {
    let p = plan(&[(0, 0, 0), (1000 * U, 0, 1_000_000)]);
    assert!(tramo_visible(&p, 0, 30_000, &o(&[(pt(550 * U, 0), 50 * U)])).is_empty(), "entra después del horizonte");
    assert!(tramo_visible(&p, 0, 30_000, &o(&[(pt(20 * U, 150 * U), 50 * U)])).is_empty(), "lejos de los ojos");
    assert!(tramo_visible(&p, 0, 30_000, &o(&[])).is_empty(), "sin ojos no se ve nada");
    assert!(tramo_visible(&Plan::default(), 0, 30_000, &o(&[(pt(0, 0), U)])).is_empty());
    let q = plan(&[(5 * U, 5 * U, 0)]);
    assert_eq!(tramo_visible(&q, 99, 30_000, &o(&[(pt(0, 0), 10 * U)])), vec![Vertice { p: pt(5 * U, 5 * U), en: 99 }]);
    assert!(tramo_visible(&q, 99, 30_000, &o(&[(pt(20 * U, 20 * U), 10 * U)])).is_empty());
}

#[test]
fn la_caravana_grande_no_se_ve_desde_un_pueblo_y_si_desde_una_avanzada() {
    let mut grande = Movil::new(1, 2, Donde::Fijo(pt(50 * U, 0)));
    grande.atencion = Some(radios::CARAVANA_GRANDE);
    let avanzada = Observador::fijo(1, pt(0, 0), 24 * U);
    let pueblo = Observador { ve_grandes: false, ..Observador::fijo(1, pt(0, 0), 12 * U) };
    assert_eq!(Vision::new().muestrear(0, &[avanzada], &[grande]).de(1), &[1]);
    assert_eq!(Vision::new().muestrear(0, &[pueblo], &[grande]).de(1), &[] as &[u64]);
    grande.donde = Donde::Fijo(pt(10 * U, 0));
    assert_eq!(Vision::new().muestrear(0, &[pueblo], &[grande]).de(1), &[1]);
}

#[test]
fn la_rejilla_de_ojos_es_identica_a_mirar_uno_a_uno() {
    let mut rng = Rng::nuevo(23);
    let mut al_azar = |n: u64| rng.por_debajo(n) as i64;
    let (mut vistos, mut recortados) = (0, 0);
    for _ in 0..40 {
        let lista: Vec<(Punto, Mil)> = (0..80).map(|_| (pt(al_azar(400_000) - 50_000, al_azar(400_000) - 50_000), [1, 12_000, 20_000, 30_000, 36_000, 90_000][usize::try_from(al_azar(6)).unwrap()])).collect();
        let lista = &lista[..usize::try_from(al_azar(81)).unwrap()];
        let rejilla = o(lista);
        let uno_a_uno = |p: Punto| lista.iter().any(|&(c, r)| c.dist2(p) <= (r as i128).pow(2));
        for _ in 0..200 {
            let p = pt(al_azar(400_000) - 50_000, al_azar(400_000) - 50_000);
            assert_eq!(rejilla.ve(p), uno_a_uno(p), "{p:?}");
            vistos += rejilla.ve(p) as usize;
        }
        for &(c, r) in lista {
            for p in [pt(c.x + r, c.y), pt(c.x - r, c.y), pt(c.x, c.y + r)] {
                assert!(rejilla.ve(p), "el borde del disco cuenta: {p:?}");
            }
        }
        for _ in 0..100 {
            let mut t = 0;
            let vs: Vec<_> = (0..1 + al_azar(5)).map(|_| { t += al_azar(20_000); (al_azar(400_000) - 50_000, al_azar(400_000) - 50_000, t) }).collect();
            let p = plan(&vs);
            let ahora = al_azar(40_000);
            let esperado = crate::tramo::recortar(&p, ahora, radios::HORIZONTE_MS, uno_a_uno, |_, _| lista.to_vec());
            assert_eq!(tramo_visible(&p, ahora, radios::HORIZONTE_MS, &rejilla), esperado, "{vs:?} en {ahora}");
            recortados += (esperado.len() > 1) as usize;
        }
    }
    assert!(vistos > 500 && recortados > 500, "la prueba debe ver cosas: {vistos} puntos, {recortados} tramos");
}

#[test]
#[ignore = "medición: cargo test --release -p vision medir_la_rejilla -- --ignored --nocapture"]
fn medir_la_rejilla_de_ojos() {
    let mut rng = Rng::nuevo(5);
    let mut al_azar = |n: u64| rng.por_debajo(n) as i64;
    let mapa = 2_600_000;
    for (nombre, total, radio) in [("hoy (804 fijos)", 804, 90_000), ("más ojos (1.608)", 1608, 20_000)] {
        let lista: Vec<(Punto, Mil)> = (0..total / 6 + 1000 / 6).map(|_| (pt(al_azar(mapa), al_azar(mapa)), radio)).collect();
        let puntos: Vec<Punto> = (0..2000).map(|_| pt(al_azar(mapa), al_azar(mapa))).collect();
        let planes: Vec<Plan> = (0..1000).map(|_| { let (x, y) = (al_azar(mapa), al_azar(mapa)); plan(&[(x, y, 0), (x + 90_000, y + 40_000, 180_000)]) }).collect();
        let medir = |f: &dyn Fn() -> usize| {
            let t = std::time::Instant::now();
            let n: usize = (0..20).map(|_| f()).sum();
            (t.elapsed().as_secs_f64() * 50.0, n)
        };
        let uno = |p: Punto| lista.iter().any(|&(c, r)| c.dist2(p) <= (r as i128).pow(2));
        let (ms_uno, a) = medir(&|| puntos.iter().filter(|&&p| uno(p)).count() + planes.iter().map(|p| crate::tramo::recortar(p, 0, radios::HORIZONTE_MS, uno, |_, _| lista.clone()).len()).sum::<usize>());
        let (ms_rejilla, b) = medir(&|| {
            let r = o(&lista);
            puntos.iter().filter(|&&p| r.ve(p)).count() + planes.iter().map(|p| tramo_visible(p, 0, radios::HORIZONTE_MS, &r).len()).sum::<usize>()
        });
        assert_eq!(a, b);
        println!("{nombre}: {} ojos de la vista, 2000 ve + 1000 tramos: uno a uno {ms_uno:.2} ms, con rejilla (montarla incluido) {ms_rejilla:.2} ms", lista.len());
    }
}

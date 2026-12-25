use super::*;
use base::Rng;

const R: ReglasTierra = ReglasTierra { exponente_coste: 3, bosque: 1200, rio: 30_000, nucleo: 15_000, sitio: 4_000, bolsa_maxima: 160 };

fn u(x: i64, y: i64) -> Punto {
    Punto::new(x * 1000 + 500, y * 1000 + 500)
}

fn mundo(ancho: usize, alto: usize, f: impl Fn(usize, usize) -> u16) -> Arc<Friccion> {
    Arc::new(Friccion { ancho, alto, celdas: (0..ancho * alto).map(|k| f(k % ancho, k / ancho)).collect() })
}

fn llano(ancho: usize, alto: usize) -> Arc<Friccion> {
    mundo(ancho, alto, |_, _| 100)
}

fn pieza(x: i64, y: i64, radio: i64) -> Pieza {
    Pieza { pos: u(x, y), radio: radio * 1000, techo: radio.max(40) * 1000, funciona: true }
}

fn obra(x: i64, y: i64, radio: i64) -> Pieza {
    Pieza { pos: u(x, y), radio: radio * 1000, techo: radio * 1000, funciona: true }
}

fn plaza(faccion: u32, x: i64, y: i64, radio: i64) -> Plaza {
    Plaza { faccion, ciudad: pieza(x, y, radio), obras: Vec::new() }
}

fn tierra(f: &Arc<Friccion>, plazas: &[(u64, Plaza)]) -> Tierra {
    let mut t = Tierra::nueva(f.clone(), R);
    let todas: Vec<_> = plazas.iter().map(|(i, p)| (*i, Some(p.clone()))).collect();
    t.actualizar(&todas);
    t
}

fn dueno(t: &Tierra, x: i64, y: i64) -> Option<u64> {
    t.dueno_de(u(x, y))
}

fn mapa(t: &Tierra) -> Vec<(Option<u64>, Option<u32>)> {
    let (w, h) = (t.friccion.ancho as i64, t.friccion.alto as i64);
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| (t.dueno_de(u(x, y)), t.faccion_de(u(x, y)))).collect()
}

fn area(lazo: &[Punto]) -> f64 {
    (0..lazo.len()).map(|i| (lazo[i].x * lazo[(i + 1) % lazo.len()].y - lazo[(i + 1) % lazo.len()].x * lazo[i].y) as f64 / 2e6).sum()
}

fn accidentado(ancho: usize, alto: usize) -> Arc<Friccion> {
    let mut rng = Rng::nuevo(7);
    let mut celdas = vec![100u16; ancho * alto];
    for _ in 0..90 {
        let (cx, cy, r) = (rng.por_debajo(ancho as u64) as usize, rng.por_debajo(alto as u64) as usize, 2 + rng.por_debajo(9) as usize);
        let v = [AGUA, 900, 2_500, 250, 400][rng.por_debajo(5) as usize];
        for y in cy.saturating_sub(r)..(cy + r).min(alto) {
            for x in cx.saturating_sub(r)..(cx + r).min(ancho) {
                celdas[y * ancho + x] = v;
            }
        }
    }
    for k in 0..alto {
        for x in [50 + k / 4, 51 + k / 4] {
            celdas[k * ancho + x] = 3_100;
        }
    }
    Arc::new(Friccion { ancho, alto, celdas })
}

#[test]
fn rehecho_por_partes_es_igual_que_calcularlo_entero_y_no_depende_del_orden() {
    let f = accidentado(130, 100);
    let mut rng = Rng::nuevo(42);
    let mut n = |m: u64| rng.por_debajo(m) as i64;
    let mut plazas: BTreeMap<u64, Plaza> = BTreeMap::new();
    let mut t = Tierra::nueva(f.clone(), R);
    let mut siguiente = 0;
    for paso in 0..300 {
        let ids: Vec<u64> = plazas.keys().copied().collect();
        let op = if ids.len() < 6 { 0 } else { n(9) };
        let id = if op == 0 { siguiente += 1; siguiente } else { ids[n(ids.len() as u64) as usize] };
        let mut p = plazas.get(&id).cloned();
        let cerca = |c: i64, lado: i64, d: i64| (c / 1000 + d - 18).clamp(1, lado);
        match (op, &mut p) {
            (0, _) if ids.len() < 14 => p = Some(plaza(1 + n(3) as u32, 5 + n(120), 5 + n(90), 8 + n(22))),
            (1, _) => p = None,
            (2, Some(p)) => {
                let (x, y) = (cerca(p.ciudad.pos.x, 128, n(37)), cerca(p.ciudad.pos.y, 98, n(37)));
                p.obras.push(obra(x, y, [6, 8, 12][n(3) as usize]));
            }
            (3, Some(p)) if !p.obras.is_empty() => drop(p.obras.remove(n(p.obras.len() as u64) as usize)),
            (4, Some(p)) if !p.obras.is_empty() => {
                let i = n(p.obras.len() as u64) as usize;
                p.obras[i].radio = [12, 18, 24][n(3) as usize] * 1000;
                p.obras[i].techo = p.obras[i].radio;
            }
            (5, Some(p)) => p.ciudad.radio = (p.ciudad.radio + 1000 * (1 + n(4))).min(40_000),
            (6, Some(p)) if !p.obras.is_empty() => {
                let i = n(p.obras.len() as u64) as usize;
                p.obras[i].funciona = !p.obras[i].funciona;
            }
            (7, Some(p)) => {
                p.ciudad.funciona = !p.ciudad.funciona;
                for o in &mut p.obras {
                    o.funciona = p.ciudad.funciona;
                }
            }
            (8, Some(p)) => p.faccion = 1 + n(3) as u32,
            _ => {}
        }
        match &p {
            Some(p) => drop(plazas.insert(id, p.clone())),
            None => drop(plazas.remove(&id)),
        }
        let antes = mapa(&t);
        let tocadas = t.actualizar(&[(id, p)]);
        let ahora = mapa(&t);
        for (a, b) in antes.iter().zip(&ahora) {
            if a != b {
                assert!(a.0.into_iter().chain(b.0).all(|i| tocadas.contains(&i)), "paso {paso}: una plaza cambia sin decirlo");
            }
        }
        let entera = tierra(&f, &plazas.clone().into_iter().collect::<Vec<_>>());
        let difieren = ahora.iter().zip(mapa(&entera)).filter(|(a, b)| **a != *b).count();
        assert_eq!(difieren, 0, "paso {paso}, op {op}: por partes difiere de entero");
        for &i in plazas.keys() {
            assert_eq!(t.contorno(i), entera.contorno(i), "paso {paso}: contorno de {i}");
        }
        for faccion in 1..=3 {
            assert_eq!(t.contorno_de_faccion(faccion), entera.contorno_de_faccion(faccion), "paso {paso}, op {op}: contorno de la Facción {faccion}");
        }
        if paso % 25 == 0 {
            let mut una = Tierra::nueva(f.clone(), R);
            for (&i, p) in plazas.iter().rev() {
                una.actualizar(&[(i, Some(p.clone()))]);
            }
            assert_eq!(mapa(&una), ahora, "paso {paso}: depende del orden");
        }
        for p in plazas.values() {
            let c = celda_del_punto(&f, p.ciudad.pos);
            for (dx, dy) in [(0i64, 0i64), (9, 9), (-9, -9), (14, 0), (0, -14)] {
                let (x, y) = (c.0 as i64 + dx, c.1 as i64 + dy);
                let pisa = plazas.values().any(|o| o.ciudad.pos != p.ciudad.pos && o.ciudad.pos.dist(u(x, y)) <= 15_000);
                if (0..130).contains(&x) && (0..100).contains(&y) && f.celdas[y as usize * 130 + x as usize] != AGUA && !pisa {
                    assert_eq!(t.faccion_de(u(x, y)), Some(p.faccion), "paso {paso}: la ciudad pierde sus 15 u");
                }
            }
        }
    }
}

#[test]
fn el_agua_no_es_de_nadie() {
    let f = mundo(60, 60, |x, _| if x == 35 { AGUA } else { 100 });
    let t = tierra(&f, &[(1, plaza(1, 30, 30, 20))]);
    assert_eq!(dueno(&t, 34, 30), Some(1));
    assert_eq!(dueno(&t, 35, 30), None);
    assert_eq!(dueno(&t, 46, 30), None, "más allá de sus 15 u, el otro lado no se alcanza");
}

#[test]
fn una_ciudad_no_pierde_sus_quince_unidades_ante_un_rival_mas_fuerte() {
    let f = llano(160, 100);
    let t = tierra(&f, &[(1, plaza(1, 50, 50, 8)), (2, plaza(2, 80, 50, 60))]);
    for x in 35..=65 {
        assert_eq!(dueno(&t, x, 50), Some(1), "{x}");
    }
    assert_eq!(dueno(&t, 66, 50), Some(2));
}

#[test]
fn a_igual_proporcion_gana_la_faccion_de_numero_menor() {
    let f = llano(121, 80);
    for (a, b) in [(1, 2), (2, 1)] {
        let t = tierra(&f, &[(10, plaza(a, 30, 40, 40)), (20, plaza(b, 90, 40, 40))]);
        assert_eq!(t.faccion_de(u(60, 40)), Some(1));
        assert_eq!(t.faccion_de(u(59, 40)), Some(a));
        assert_eq!(t.faccion_de(u(61, 40)), Some(b));
    }
}

#[test]
fn la_provincia_la_ponen_las_ciudades_y_lo_que_no_alcanza_ninguna_es_de_quien_lo_construyo() {
    let f = llano(200, 100);
    let mut a = plaza(1, 30, 50, 20);
    a.obras = vec![obra(52, 50, 24)];
    let t = tierra(&f, &[(1, a), (2, plaza(1, 100, 50, 30))]);
    assert_eq!(dueno(&t, 72, 50), Some(2), "la avanzada de 1 llega mejor, pero la ciudad 2 también llega: es de 2");
    assert_eq!(dueno(&t, 52, 70), Some(1), "donde no llega ninguna ciudad, de la plaza que lo construyó");
}

#[test]
fn donde_se_pisan_dos_sitios_gana_el_mas_cercano_y_luego_la_posicion_menor() {
    let f = llano(80, 40);
    let mut a = plaza(1, 10, 20, 8);
    a.obras = vec![obra(40, 20, 6)];
    let mut b = plaza(2, 70, 20, 8);
    b.obras = vec![obra(46, 20, 6)];
    let t = tierra(&f, &[(1, a), (2, b)]);
    assert_eq!((dueno(&t, 42, 20), dueno(&t, 44, 20)), (Some(1), Some(2)));
    assert_eq!(dueno(&t, 43, 20), Some(1), "a 3 u de cada uno: la plaza de posición (y, x) menor");
}

#[test]
fn una_bolsa_de_menos_de_160_se_la_queda_quien_la_rodea() {
    for (ancho, alto, queda) in [(11, 11, Some(1)), (12, 13, Some(1)), (10, 16, None), (13, 13, None)] {
        let f = mundo(100, 100, move |x, y| if (57..57 + ancho).contains(&x) && (50 - alto / 2..50 - alto / 2 + alto).contains(&y) { 60_000 } else { 100 });
        let t = tierra(&f, &[(1, plaza(1, 40, 50, 40))]);
        assert_eq!(dueno(&t, 57 + ancho as i64 / 2, 50), queda, "bolsa de {ancho}x{alto}");
    }
}

#[test]
fn al_reabrirse_el_paso_vuelve_tambien_lo_que_queda_tras_un_sitio_guardado() {
    let f = mundo(130, 23, |x, y| if y == 18 && !(100..102).contains(&x) { AGUA } else { 100 });
    let mut b = plaza(2, 125, 2, 8);
    b.ciudad.funciona = false;
    let mut t = tierra(&f, &[(1, plaza(1, 60, 10, 40)), (2, b.clone())]);
    assert_eq!(dueno(&t, 10, 20), Some(1));
    let mut cortada = b.clone();
    cortada.obras = vec![Pieza { funciona: false, ..obra(100, 18, 8) }];
    t.actualizar(&[(2, Some(cortada))]);
    assert_eq!((dueno(&t, 10, 20), dueno(&t, 60, 20)), (None, Some(1)), "solo quedan las 15 u");
    t.actualizar(&[(2, Some(b))]);
    assert_eq!(dueno(&t, 10, 20), Some(1));
}

#[test]
fn la_tierra_suelta_sin_nada_propio_dentro_no_es_de_nadie() {
    let f = mundo(90, 60, |x, y| if x == 40 && !(28..=32).contains(&y) { AGUA } else { 100 });
    let libre = tierra(&f, &[(1, plaza(1, 25, 30, 40))]);
    assert_eq!(dueno(&libre, 50, 30), Some(1));
    let cortada = tierra(&f, &[(1, plaza(1, 25, 30, 40)), (2, plaza(2, 40, 30, 8))]);
    assert_eq!(dueno(&cortada, 40, 30), Some(2));
    assert_eq!(dueno(&cortada, 60, 30), None, "quedó separada de todo lo de 1");
}

#[test]
fn una_ciudad_que_no_funciona_se_queda_en_15_y_sus_obras_en_4() {
    let f = llano(160, 80);
    let mut p = plaza(1, 40, 40, 40);
    p.obras = vec![obra(90, 40, 18)];
    p.ciudad.funciona = false;
    p.obras[0].funciona = false;
    let t = tierra(&f, &[(1, p)]);
    assert_eq!((dueno(&t, 55, 40), dueno(&t, 56, 40)), (Some(1), None));
    assert_eq!((dueno(&t, 94, 40), dueno(&t, 95, 40)), (Some(1), None));
}

#[test]
fn las_provincias_vecinas_comparten_los_puntos_y_los_huecos_giran_al_reves() {
    let f = mundo(100, 80, |x, y| if (28..34).contains(&x) && (37..43).contains(&y) { AGUA } else { 100 });
    let t = tierra(&f, &[(1, plaza(1, 20, 40, 30)), (2, plaza(1, 70, 40, 30))]);
    let (a, b) = (t.contorno(1), t.contorno(2));
    let puntos = |c: &[Vec<Punto>]| c.iter().flatten().map(|p| (p.x, p.y)).collect::<BTreeSet<_>>();
    assert!(puntos(&a).intersection(&puntos(&b)).count() > 5, "la linde es la misma");
    let mut areas: Vec<f64> = a.iter().map(|l| area(l)).collect();
    areas.sort_by(f64::total_cmp);
    assert!(areas.len() == 2 && areas[0] < 0.0 && areas[1] > 0.0, "exterior antihorario y hueco horario: {areas:?}");
    let celdas = mapa(&t).iter().filter(|c| c.0 == Some(1)).count() as f64;
    assert!((areas.iter().sum::<f64>() / celdas - 1.0).abs() < 0.05);
    let union = t.contorno_de_faccion(1);
    assert!(union.len() < a.len() + b.len(), "la de la Facción no tiene la linde interior");
}

#[test]
fn el_contorno_de_una_faccion_se_guarda_y_solo_se_rehace_cuando_cambia_la_tierra_de_sus_ciudades() {
    let f = llano(220, 80);
    let mut t = tierra(&f, &[(1, plaza(1, 40, 40, 20)), (2, plaza(2, 170, 40, 20))]);
    let rehecho = |t: &mut Tierra, cambio: (u64, Option<Plaza>)| {
        let antes = [t.contorno_de_faccion(1), t.contorno_de_faccion(2)];
        t.actualizar(&[cambio]);
        let ahora = [t.contorno_de_faccion(1), t.contorno_de_faccion(2)];
        let de_cero = [1, 2].map(|f| Arc::new(t.lazos_de(&t.ranuras.values().copied().filter(|&r| t.faccion_de_ranura(r) == Some(f)).collect::<Vec<_>>())));
        assert_eq!(ahora, de_cero, "lo guardado es lo calculado de cero");
        [0, 1].map(|i| !Arc::ptr_eq(&antes[i], &ahora[i]))
    };
    assert_eq!(rehecho(&mut t, (1, Some(plaza(1, 40, 40, 20)))), [false, false], "sin cambio, lo guardado");
    assert_eq!(rehecho(&mut t, (1, Some(plaza(1, 40, 40, 25)))), [true, false], "cambia la zona de una ciudad");
    assert_eq!(rehecho(&mut t, (3, Some(plaza(1, 90, 40, 10)))), [true, false], "una ciudad entra en la Facción");
    assert_eq!(rehecho(&mut t, (3, Some(plaza(2, 90, 40, 10)))), [true, true], "pasa de una a otra");
    assert_eq!(rehecho(&mut t, (3, None)), [false, true], "cae en ruinas");
}

#[test]
fn consultas_del_nucleo() {
    let f = llano(160, 80);
    let t = tierra(&f, &[(1, plaza(1, 40, 40, 20)), (2, plaza(2, 74, 40, 20))]);
    assert!((19_000..24_000).contains(&t.radio_que_cubre(1)), "{}", t.radio_que_cubre(1));
    let lindero = t.linderos(1);
    assert_eq!(lindero.keys().copied().collect::<Vec<_>>(), [2]);
    assert_eq!(lindero[&2].x, 58_000);
    assert!(t.base_gana(1, None, 20_000)(u(58, 40)), "sin rivales la base llega más allá de la linde");
    assert!(!t.base_gana(1, None, 20_000)(u(70, 40)));
    let corona = t.base_gana(1, Some(10_000), 20_000);
    assert!(corona(u(55, 40)) && !corona(u(45, 40)) && !corona(u(70, 40)), "solo lo que gana entre los dos radios");
    assert_eq!(t.alcanzaria(1, obra(52, 40, 18)).into_keys().collect::<Vec<_>>(), [2]);
    assert!(t.alcanzaria(1, obra(20, 40, 8)).is_empty());
    assert_eq!(t.a_menos_de(u(48, 40), 8_001), BTreeSet::from([1]));
    assert!(t.a_menos_de(u(48, 40), 8_000).is_empty());
}

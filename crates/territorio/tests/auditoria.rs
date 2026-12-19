use base::Punto;
use territorio::{
    contornos, elegir_parcela, en_zona, poligono, se_tocan, validar, Disco, DistanciasDeFundacion,
    Motivo, Parcela, Terreno,
};

fn p(x: i64, y: i64) -> Punto {
    Punto::new(x, y)
}
fn disco(x: i64, radio: i64, faccion: u32) -> Disco {
    Disco {
        centro: p(x, 0),
        radio,
        faccion,
    }
}
fn distancias() -> DistanciasDeFundacion {
    DistanciasDeFundacion {
        separacion_plazas: 60000,
        exclusion_campamento: 60000,
        distancia_nodo: 10000,
    }
}

#[test]
fn ter_01_03_a_una_milesima_de_la_frontera() {
    let a = disco(0, 50000, 1);
    let b = disco(80000, 50000, 2);
    for x in [39999, 40001] {
        assert_eq!(en_zona(p(x, 0), &a, [&b]), x < 40000);
        assert_eq!(en_zona(p(x, 0), &b, [&a]), x > 40000);
    }
    let propia = disco(80000, 50000, 1);
    assert!(en_zona(p(40000, 0), &a, [&propia]) && en_zona(p(40000, 0), &propia, [&a]));
}

#[test]
fn ter_01_12_no_fundar_sobre_el_limite_con_separacion_suficiente() {
    let plazas = [disco(0, 70000, 1), disco(120000, 70000, 2)];
    for x in [59999, 60000, 60001] {
        assert_eq!(
            validar(p(x, 0), Terreno::Firme, &plazas, [], [], &distancias()),
            Err(Motivo::DentroDeZona)
        );
    }
}

#[test]
fn ter_02_solo_se_recorta_donde_llegan_ambas_plazas() {
    let a = disco(0, 90000, 1);
    let b = disco(90000, 30000, 2);
    let q = p(68000, 40000);
    assert!(en_zona(q, &a, []));
    assert!(!en_zona(q, &b, []));
    assert!(!en_zona(q, &b, [&a]));
    assert!(en_zona(p(67499, 40000), &a, [&b]));
    // A la misma distancia horizontal, dentro del solapamiento manda la roja.
    assert!(!en_zona(p(68000, 0), &a, [&b]));
    assert!(en_zona(p(68000, 0), &b, [&a]));
    assert!(en_zona(q, &a, [&b]));
}

#[test]
fn ter_04_suma_de_radios_antes_de_convertir() {
    let a = disco(-2, i64::MAX, 1);
    let b = disco(i64::MAX, 2, 2);
    assert!(se_tocan(&a, &b));
}

#[test]
fn ter_04_extremos_del_mapa_no_desbordan() {
    let a = disco(0, 90000, 1);
    for q in [p(i64::MAX, i64::MAX), p(i64::MIN, 0), p(2667000, 2000000)] {
        assert!(!en_zona(q, &a, [&disco(60000, 50000, 2)]));
    }
}

fn rect(x: i64, y: i64, w: i64, h: i64) -> Vec<Punto> {
    vec![p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)]
}
fn area2(v: &[Punto]) -> i128 {
    v.iter()
        .zip(v.iter().cycle().skip(1))
        .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
        .sum()
}
fn comprobar(rectangulos: &[Vec<Punto>], area: i128, n: usize) {
    let lazos = contornos(rectangulos);
    assert_eq!(lazos.len(), n, "{lazos:?}");
    assert_eq!(
        lazos.iter().map(|v| area2(v)).sum::<i128>(),
        area * 2,
        "{lazos:?}"
    );
    for v in lazos {
        assert!(v.len() >= 3);
        // En estos rectángulos toda arista, incluido el cierre implícito, es horizontal o vertical.
        for (a, b) in v.iter().zip(v.iter().cycle().skip(1)) {
            assert!(a != b && (a.x == b.x || a.y == b.y), "{v:?}");
        }
    }
}

#[test]
fn ter_05_06_lazos_con_separacion_de_una_milesima() {
    for x in [0, 2_000_000] {
        let a = rect(x, 0, 10000, 10000);
        for dx in [9999, 10000, 10001] {
            let b = rect(x + dx, 0, 10000, 10000);
            for par in [[a.clone(), b.clone()], [b.clone(), a.clone()]] {
                comprobar(
                    &par,
                    i128::from(dx.min(10000) + 10000) * 10000,
                    if dx > 10000 { 2 } else { 1 },
                );
            }
        }
    }
}

#[test]
fn ter_07_15_repetir_un_vertice_no_altera_la_union() {
    let a = rect(0, 0, 10000, 10000);
    let mut b = rect(5000, 0, 10000, 10000);
    b.insert(1, b[0]);
    comprobar(&[a.clone(), b.clone()], 150000000, 1);
    comprobar(&[b, a], 150000000, 1);
}

#[test]
fn ter_08_13_contornos_de_plazas_separadas() {
    for n in [16, 64, 256] {
        let pols: Vec<_> = (0..n)
            .map(|i| poligono(&disco(i * 70000, 24000, 1), [], 48))
            .collect();
        let inicio = std::time::Instant::now();
        let lazos = contornos(&pols);
        println!("plazas={n} tiempo={:?}", inicio.elapsed());
        assert_eq!(lazos.len(), n as usize);
        assert!(lazos.iter().all(|v| area2(v) == area2(&pols[0])));
    }
}

#[test]
fn ter_09_la_parcela_mas_cercana_antes_del_indice() {
    let parcela = |x, y| Parcela {
        bosque: 1,
        centro: p(x, y),
        densidad: 800,
    };
    let ps = [parcela(2000, 2000), parcela(2000, 10000)];
    let ciudad = p(18000, 6001);
    assert!(ps[0].centro.dist2(ciudad) > ps[1].centro.dist2(ciudad));
    assert_eq!(elegir_parcela(&ps, ciudad, |_| true, |_| true), Some(1));
}

#[test]
fn ter_09_14_empate_exacto_y_ocupacion() {
    let ps = [-10000, 10000].map(|x| Parcela {
        bosque: 1,
        centro: p(x, 0),
        densidad: 800,
    });
    assert_eq!(elegir_parcela(&ps, p(0, 0), |_| true, |_| true), Some(0));
    assert_eq!(elegir_parcela(&ps, p(0, 0), |i| i != 0, |_| true), Some(1));
}

#[test]
fn ter_10_11_17_distancia_configurada_y_nodos_visitados() {
    for minimo in [10000, 12000] {
        let mut d = distancias();
        d.distancia_nodo = minimo;
        for diferencia in [-1, 0, 1] {
            let mut vistos = 0;
            let nodos = std::iter::once(p(minimo + diferencia, 0))
                .chain(std::iter::repeat_n(p(100000, 0), 9999))
                .inspect(|_| vistos += 1);
            let r = validar(p(0, 0), Terreno::Firme, &[], [], nodos, &d);
            assert_eq!(
                r,
                if diferencia < 0 {
                    Err(Motivo::CercaDeNodo)
                } else {
                    Ok(())
                }
            );
            println!("minimo={minimo} diferencia={diferencia} vistos={vistos}");
        }
    }
}

#[test]
fn ter_12_16_fundar_y_zona_coinciden_lejos_de_centros() {
    let plazas = [disco(0, 90000, 1), disco(120000, 60000, 2)];
    for x in (50000..=100000).step_by(1000) {
        let q = p(x, 60000);
        let ocupada = plazas.iter().any(|a| en_zona(q, a, &plazas));
        assert_eq!(
            validar(q, Terreno::Firme, &plazas, [], [], &distancias()).is_err(),
            ocupada
        );
    }
}
#[test]
fn ter_05_07_control_sin_vertice_repetido() {
    comprobar(
        &[rect(0, 0, 10000, 10000), rect(5000, 0, 10000, 10000)],
        150000000,
        1,
    );
}

#[test]
fn ter_06_separacion_de_dos_milesimas() {
    comprobar(
        &[rect(0, 0, 10000, 10000), rect(10002, 0, 10000, 10000)],
        200000000,
        2,
    );
}
#[test]
fn ter_01_frontera_neutral_sin_privilegios() {
    let a = disco(0, 50000, 1);
    let b = disco(80000, 50000, 2);
    for y in [0, 10000, 30000] {
        let q = p(40000, y);
        assert_eq!((en_zona(q, &a, [&b]), en_zona(q, &b, [&a])), (false, false));
    }
}

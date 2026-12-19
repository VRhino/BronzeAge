use base::{Plan, Punto, Vertice};
use encuentros::*;

fn p(x: i64) -> Punto {
    Punto::new(x, 0)
}
fn plan(xs: &[(i64, i64)]) -> Plan {
    Plan::nuevo(
        1,
        xs.iter().map(|&(x, en)| Vertice { p: p(x), en }).collect(),
    )
}

#[test]
fn enc_01_dos_tramos_largos_empiezan_en_el_limite() {
    // Distancia inicial 3-4-5. El segundo tramo se aleja ligeramente más rápido.
    for d in [600_000, 66_000_000] {
        let a = Tramo::nuevo(p(0), 0, p(1000), d);
        let b = Tramo::nuevo(Punto::new(4000, 3000), 0, Punto::new(5000, 3000), d - 1);
        assert_eq!(primer_acercamiento(a, b, 4999), None);
        assert_eq!(
            intervalo_de_acercamiento(a, b, 5000),
            Some((0, 0)),
            "duración {d}"
        );
    }
}

#[test]
fn enc_02_intercepcion_temprana_en_tramo_largo() {
    // La presa recorre una milésima por segundo. El alcance crece 4999 por segundo respecto de ella.
    for segundos in [60, 60_000] {
        let presa = plan(&[(5000, 0), (5000 + segundos, segundos * 1000)]);
        assert_eq!(
            interceptar(p(0), 0, 5000, 0, &presa).unwrap().instante,
            1001
        );
    }
}

#[test]
fn enc_03_salto_final_solo_en_destino() {
    let mut r = Rejilla::para_mundo_real();
    let a = plan(&[(0, 0), (1000, 10), (11000, 10)]);
    r.apuntar(2, 1, &plan_quieto(p(6000), 0, 1));
    r.apuntar(3, 1, &plan_quieto(p(11000), 0, 1));
    let vistos = r.encuentros_de(1, &a, 2000, Entradas::Todas);
    assert_eq!(
        vistos
            .iter()
            .map(|e| (e.otra, e.instante))
            .collect::<Vec<_>>(),
        vec![(3, 10)]
    );
}

#[test]
fn enc_03_salto_interior_sin_contacto_en_el_vertice_descartado() {
    let mut r = Rejilla::para_mundo_real();
    let a = plan(&[(0, 0), (1000, 10), (11000, 10), (12000, 20)]);
    r.apuntar(2, 1, &plan_quieto(p(3000), 0, 1));
    assert!(r.encuentros_de(1, &a, 2000, Entradas::Todas).is_empty());
}

#[test]
fn enc_04_huellas_hasta_el_margen_incluido() {
    let mut r = Rejilla::para_mundo_real();
    let a = plan_quieto(p(0), 0, 1);
    r.apuntar_con_huella(1, 1, &a, 6500);
    r.apuntar_con_huella(2, 1, &plan_quieto(p(15000), 0, 1), 6500);
    assert!(r.encuentros_de(1, &a, 1999, Entradas::Todas).is_empty());
    assert_eq!(r.encuentros_de(1, &a, 2000, Entradas::Todas).len(), 1);
}

#[test]
#[should_panic(expected = "mayor que el margen")]
fn enc_04_documenta_la_precondicion_al_superar_el_margen() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar_con_huella(2, 1, &plan_quieto(p(0), 0, 1), 13001);
    r.encuentros_de(1, &plan_quieto(p(1000), 0, 1), 2000, Entradas::Todas);
}

#[test]
fn enc_05_14_prediccion_recta_y_perseguidor_inmovil() {
    let presa = plan_quieto(p(10000), 0, 1);
    assert_eq!(interceptar(p(0), 0, 0, 2000, &presa), None);
    assert_eq!(
        interceptar(p(0), 0, 1, 2000, &presa).unwrap().instante,
        8_000_000
    );
    assert_eq!(
        interceptar(p(0), 0, 1000, 2000, &presa).unwrap().instante,
        8000
    );
}

#[test]
fn enc_06_la_distancia_exacta_decide_antes_del_redondeo() {
    let a = Tramo::nuevo(p(2001), 0, p(1998), 2);
    let b = Tramo::quieto(p(0), 0, 2);
    // En t=1 la posición racional es 1999,5 y la posición entera publicada es 2000.
    assert_eq!(a.posicion(1), p(2000));
    assert_eq!(primer_acercamiento(a, b, 2000), Some(1));
    let c = Tramo::nuevo(p(1999), 0, p(2002), 2);
    assert_eq!(c.posicion(1), p(2000));
    assert_eq!(intervalo_de_acercamiento(c, b, 2000), Some((0, 0)));
}

#[test]
fn enc_07_13_tangencia_con_duraciones_coprimas() {
    // Ambas rectas cambian una milésima por ms en sentidos contrarios.
    for d in [1000, 66_000_000, 200_000_000] {
        let a = Tramo::nuevo(p(0), 0, p(d), d);
        let b = Tramo::nuevo(Punto::new(d, 2), 0, Punto::new(1, 2), d - 1);
        assert_eq!(
            intervalo_de_acercamiento(a, b, 2),
            Some((d / 2, d / 2)),
            "d={d}"
        );
    }
}

#[test]
fn enc_08_09_10_sin_duplicados_al_reapuntar_y_quitar() {
    let mut r = Rejilla::para_mundo_real();
    let a = plan(&[(0, 0), (10000, 5000)]);
    for id in 1..=128 {
        r.apuntar(id, 1, &a);
    }
    for id in 2..=128 {
        r.apuntar(id, 2, &a);
    }
    assert_eq!(r.candidatos(1).len(), 127);
    let v = r.encuentros_de(1, &a, 2000, Entradas::Todas);
    assert_eq!(v.len(), 127);
    assert!(v.iter().all(|e| e.otra_generacion == 2));
    for id in 2..=128 {
        r.quitar(id);
    }
    assert!(r.candidatos(1).is_empty());
}

#[test]
fn enc_11_candidata_del_rectangulo_sin_contacto() {
    let mut r = Rejilla::para_mundo_real();
    let a = Plan::nuevo(
        1,
        vec![
            Vertice { p: p(0), en: 0 },
            Vertice {
                p: Punto::new(100000, 100000),
                en: 200000,
            },
        ],
    );
    r.apuntar(1, 1, &a);
    r.apuntar(2, 1, &plan_quieto(p(100000), 0, 1));
    assert_eq!(r.candidatos(1), vec![2]);
    assert!(r.encuentros_de(1, &a, 2000, Entradas::Todas).is_empty());
}

#[test]
fn enc_12_un_vertice_espera_hasta_el_relevo() {
    let mut r = Rejilla::para_mundo_real();
    let visita = plan(&[(0, 500000), (10000, 510000)]);
    r.apuntar(1, 1, &visita);
    for fijo in [plan_quieto(p(5000), 100, 1), plan(&[(5000, 100)])] {
        r.apuntar(2, 1, &fijo);
        let temprano = plan(&[(5000, 0), (5000, 99)]);
        assert!(r
            .encuentros_de(3, &temprano, 2000, Entradas::Todas)
            .is_empty());
        for (id, plan) in [(1, &visita), (2, &fijo)] {
            let v = r.encuentros_de(id, plan, 2000, Entradas::Todas);
            assert_eq!(v.first().map(|e| e.instante), Some(503000));
        }
        r.apuntar(2, 2, &plan(&[(100000, 200)]));
        assert!(r
            .encuentros_de(1, &visita, 2000, Entradas::Todas)
            .is_empty());
    }
}

#[test]
fn enc_12_el_punto_aparece_en_su_instante() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan(&[(5000, 100)]));
    let v = r.encuentros_de(1, &plan_quieto(p(5000), 0, 1), 2000, Entradas::Todas);
    assert_eq!(v.first().map(|e| e.instante), Some(100));
}

#[test]
fn enc_03_salto_de_una_milesima_en_el_umbral_de_dos_unidades() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan_quieto(p(3000), 0, 1));
    for x in [999, 1000, 1001] {
        let a = plan(&[(0, 0), (1000, 1000), (x, 1000), (0, 2000)]);
        let v = r.encuentros_de(1, &a, 2000, Entradas::Todas);
        assert_eq!(
            v.first().map(|e| e.instante),
            if x >= 1000 { Some(1000) } else { None },
            "x={x}"
        );
    }
}

#[test]
fn enc_12_al_reemplazar_un_punto_solo_cuenta_la_posicion_nueva() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan(&[(5000, 100)]));
    r.apuntar(2, 2, &plan(&[(100000, 200)]));
    let previa = plan_quieto(p(5000), 201, 1);
    let nueva = plan_quieto(p(100000), 201, 1);
    assert!(r
        .encuentros_de(1, &previa, 2000, Entradas::Todas)
        .is_empty());
    let v = r.encuentros_de(1, &nueva, 2000, Entradas::Todas);
    assert_eq!(
        v.first().map(|e| (e.instante, e.otra_generacion)),
        Some((201, 2))
    );
}

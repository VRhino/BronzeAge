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
fn enc_12_un_vertice_espera_hasta_el_relevo() {
    let mut r = Rejilla::para_mundo_real();
    let visita = plan(&[(0, 500000), (10000, 510000)]);
    r.apuntar(1, 1, &visita);
    for fijo in [plan_quieto(p(5000), 100, 1), plan(&[(5000, 100)])] {
        r.apuntar(2, 1, &fijo);
        let temprano = plan(&[(5000, 0), (5000, 99)]);
        assert!(r
            .encuentros_de(3, &temprano, 2000, Entradas::Todas, 0)
            .is_empty());
        for (id, plan) in [(1, &visita), (2, &fijo)] {
            let v = r.encuentros_de(id, plan, 2000, Entradas::Todas, 0);
            assert_eq!(v.first().map(|e| e.instante), Some(503000));
        }
        r.apuntar(2, 2, &plan(&[(100000, 200)]));
        assert!(r
            .encuentros_de(1, &visita, 2000, Entradas::Todas, 0)
            .is_empty());
    }
}

#[test]
fn enc_12_el_punto_aparece_en_su_instante() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan(&[(5000, 100)]));
    let v = r.encuentros_de(1, &plan_quieto(p(5000), 0, 1), 2000, Entradas::Todas, 0);
    assert_eq!(v.first().map(|e| e.instante), Some(100));
}

#[test]
fn enc_12_al_reemplazar_un_punto_solo_cuenta_la_posicion_nueva() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan(&[(5000, 100)]));
    r.apuntar(2, 2, &plan(&[(100000, 200)]));
    let previa = plan_quieto(p(5000), 201, 1);
    let nueva = plan_quieto(p(100000), 201, 1);
    assert!(r
        .encuentros_de(1, &previa, 2000, Entradas::Todas, 0)
        .is_empty());
    let v = r.encuentros_de(1, &nueva, 2000, Entradas::Todas, 0);
    assert_eq!(
        v.first().map(|e| (e.instante, e.otra_generacion)),
        Some((201, 2))
    );
}

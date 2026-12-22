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
fn enc_03_salto_final_solo_en_destino() {
    let mut r = Rejilla::para_mundo_real();
    let a = plan(&[(0, 0), (1000, 10), (11000, 10)]);
    r.apuntar(2, 1, &plan_quieto(p(6000), 0, 1));
    r.apuntar(3, 1, &plan_quieto(p(11000), 0, 1));
    let vistos = r.encuentros_de(1, &a, 2000, Entradas::Todas, 0);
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
    assert!(r.encuentros_de(1, &a, 2000, Entradas::Todas, 0).is_empty());
}

#[test]
fn enc_03_salto_de_una_milesima_en_el_umbral_de_dos_unidades() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan_quieto(p(3000), 0, 1));
    for x in [999, 1000, 1001] {
        let a = plan(&[(0, 0), (1000, 1000), (x, 1000), (0, 2000)]);
        let v = r.encuentros_de(1, &a, 2000, Entradas::Todas, 0);
        assert_eq!(
            v.first().map(|e| e.instante),
            if x >= 1000 { Some(1000) } else { None },
            "x={x}"
        );
    }
}

#[test]
fn base_07_la_rejilla_y_el_plan_coinciden_en_un_salto_interior() {
    let mut r = Rejilla::para_mundo_real();
    r.apuntar(2, 1, &plan_quieto(p(11000), 0, 1));
    let a = plan(&[(0, 0), (1000, 1000), (11000, 1000), (12000, 2000)]);
    let v = r.encuentros_de(1, &a, 2000, Entradas::Todas, 0);
    assert_eq!(v.first().map(|e| (e.instante, Some(e.punto))), Some((1000, a.posicion_en(1000))));
}

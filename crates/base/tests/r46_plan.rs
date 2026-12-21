use base::{interpolar, Plan, Punto, Vertice};

fn vertice(x: i64, en: i64) -> Vertice {
    Vertice { p: Punto::new(x, 0), en }
}

#[test]
fn base_07_la_posicion_coincide_con_el_tramo_al_partir() {
    let plan = Plan::nuevo(0, vec![vertice(0, 5), vertice(10, 5), vertice(20, 15)]);
    assert_eq!(plan.posicion_en(4), Some(Punto::default()));
    assert_eq!(plan.posicion_en(6), Some(Punto::new(11, 0)));
    let (a, b) = plan.tramo_en(5).unwrap();
    let ultimo = Punto::new(10, 0);
    assert_eq!(interpolar(a, b, 5), ultimo);
    assert_eq!(plan.posicion_en(5), Some(ultimo));
}

#[test]
fn base_07_salto_interior_y_final_mandan_el_ultimo_vertice() {
    let plan = Plan::nuevo(0, vec![vertice(0, 0), vertice(5, 5), vertice(15, 5), vertice(20, 10), vertice(30, 10)]);
    for (t, x) in [(4, 4), (5, 15), (6, 16), (9, 19), (10, 30), (11, 30)] {
        assert_eq!(plan.posicion_en(t), Some(Punto::new(x, 0)), "instante {t}");
    }
    let salto_final = Plan::nuevo(0, vec![vertice(0, 0), vertice(5, 5), vertice(15, 5)]);
    assert_eq!(salto_final.posicion_en(4), Some(Punto::new(4, 0)));
    assert_eq!(salto_final.posicion_en(5), Some(Punto::new(15, 0)));
    assert_eq!(salto_final.posicion_en(6), Some(Punto::new(15, 0)));
}

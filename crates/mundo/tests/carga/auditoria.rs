use super::*;

#[test]
fn mun_02_la_ultima_celda_no_alarga_el_mapa() {
    let mut a = base();
    let (x, y) = (ANCHO - 1000, ALTO - 1000);
    a.manifiesto.as_mut().unwrap().tamano = punto(x, y);
    let op = OpcionesValidacion {
        tamano_esperado: Some((x, y)),
        ..opciones()
    };
    let m = Mundo::cargar(&sellar(&mut a), &op).unwrap();
    assert!(m.transitable_en(x - 1, y - 1));
    for (i, j) in [(x, y - 1), (x - 1, y), (-1, 0), (0, -1)] {
        assert_eq!(m.altura_en(i, j), None, "({i},{j})");
        assert!(!m.pisable_en(i, j));
    }
}

#[test]
fn mun_02_un_alijo_no_cabe_en_el_sobrante_de_celda() {
    let mut a = base();
    a.manifiesto.as_mut().unwrap().tamano = punto(ANCHO - 1, ALTO);
    let op = OpcionesValidacion {
        tamano_esperado: None,
        ..opciones()
    };
    a.alijos[0].posicion = punto(ANCHO - 2, 0);
    Mundo::cargar(&sellar(&mut a), &op).unwrap();
    a.alijos[0].posicion = punto(ANCHO - 1, 0);
    assert!(Mundo::cargar(&sellar(&mut a), &op).is_err());
}

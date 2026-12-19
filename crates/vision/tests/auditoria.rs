use base::{Plan, Punto, Vertice};
use vision::{recorrido, tramo_visible, ultima_vez, Donde, Movil, Observador, Vision};

fn p(x: i64, y: i64) -> Punto {
    Punto::new(x, y)
}
fn plan(v: &[(i64, i64, i64)]) -> Plan {
    Plan::nuevo(
        1,
        v.iter()
            .map(|&(x, y, en)| Vertice { p: p(x, y), en })
            .collect(),
    )
}

// Referencia independiente. Se compara cada milisegundo sin dividir ni redondear la posición.
fn dentro(v: &Plan, t: i64, r: i64) -> bool {
    let (a, b) = (v.vertices[0], v.vertices[1]);
    let dt = i128::from(b.en - a.en);
    let num = |x: i64, y: i64| i128::from(x) * dt + i128::from(y - x) * i128::from(t - a.en);
    num(a.p.x, b.p.x).pow(2) + num(a.p.y, b.p.y).pow(2) <= (i128::from(r) * dt).pow(2)
}

#[test]
fn vis_01_un_punto_quieto_se_ve_hasta_el_relevo() {
    let v = Vision::new();
    let ojos = [Observador::fijo(1, p(0, 0), 15000)];
    let fijo = plan(&[(15000, 0, 250)]);
    let fuera = plan(&[(15001, 0, 500)]);
    for (t, ruta, visible) in [(250, &fijo, true), (499, &fijo, true), (500, &fuera, false)] {
        let muestra = v.muestrear(t, &ojos, &[Movil::new(7, 2, Donde::Plan(ruta))]);
        assert_eq!(muestra.de(1).contains(&7), visible);
        assert_eq!(
            !tramo_visible(ruta, t, 30000, &[(p(0, 0), 15000)]).is_empty(),
            visible
        );
    }
}

#[test]
fn vis_01_salto_inicial_manda_el_ultimo_vertice() {
    let a = plan(&[(15000, 0, 250), (15001, 0, 250), (16000, 0, 1250)]);
    let m = Vision::new().muestrear(
        250,
        &[Observador::fijo(1, p(0, 0), 15000)],
        &[Movil::new(7, 2, Donde::Plan(&a))],
    );
    assert!(m.de(1).is_empty());
}

#[test]
fn vis_02_ultimo_milisegundo_sin_redondear_la_raiz_antes_de_tiempo() {
    let a = plan(&[(173, 14999, 0), (175, 14999, 1000)]);
    let esperado = (0..=1000).rev().find(|&t| dentro(&a, t, 15000));
    let r = recorrido(&a, p(0, 0), 0, 1000);
    assert_eq!(ultima_vez(&r, p(0, 0), 15000), esperado);
}

#[test]
fn vis_02_tangencia_y_una_milesima_fuera() {
    for y in [15000, 15001] {
        let a = plan(&[(-500, y, 0), (500, y, 1000)]);
        let esperado = (0..=1000).rev().find(|&t| dentro(&a, t, 15000));
        assert_eq!(ultima_vez(&a.vertices, p(0, 0), 15000), esperado);
        let recorte = tramo_visible(&a, 0, 1000, &[(p(0, 0), 15000)]);
        assert_eq!(recorte.last().map(|v| v.en), esperado);
    }
}

#[test]
fn vis_02_salto_instantaneo_no_observa_el_espacio_intermedio() {
    let a = plan(&[
        (-20000, 0, 0),
        (-20000, 0, 250),
        (20000, 0, 250),
        (20000, 0, 500),
    ]);
    let r = recorrido(&a, p(0, 0), 0, 500);
    assert_eq!(ultima_vez(&r, p(0, 0), 15000), None);
}

#[test]
fn vis_03_recorte_conserva_el_ultimo_instante_dentro() {
    let a = plan(&[(173, 14999, 0), (175, 14999, 1000)]);
    let esperado = (0..=1000).rev().find(|&t| dentro(&a, t, 15000));
    let recorte = tramo_visible(&a, 0, 1000, &[(p(0, 0), 15000)]);
    assert_eq!(recorte.last().map(|v| v.en), esperado);
}

#[test]
fn vis_03_el_horizonte_no_alarga_el_tramo_visible() {
    let a = plan(&[(14999, 0, 0), (15002, 0, 60000)]);
    let esperado = (0..=30000).rev().find(|&t| dentro(&a, t, 15000));
    for horizonte in [60000, 30000] {
        let recorte = tramo_visible(&a, 0, horizonte, &[(p(0, 0), 15000)]);
        assert_eq!(
            recorte.last().map(|v| v.en),
            esperado,
            "horizonte {horizonte}"
        );
    }
}

#[test]
fn vis_03_no_inventa_movimiento_antes_de_un_salto() {
    let a = plan(&[
        (0, 0, 0),
        (1000, 0, 1000),
        (21000, 0, 1000),
        (22000, 0, 2000),
    ]);
    let recorte = tramo_visible(&a, 0, 2000, &[(p(0, 0), 15000)]);
    let ultimo = recorte.last().unwrap();
    assert_eq!(Some(ultimo.p), a.posicion_en(ultimo.en));
}

#[test]
fn vis_03_dos_ojos_separados_no_revelan_el_segundo_tramo() {
    let a = plan(&[(0, 0, 0), (80000, 0, 80000)]);
    let ojos = [(p(0, 0), 15000), (p(50000, 0), 15000)];
    let v = tramo_visible(&a, 0, 80000, &ojos);
    assert_eq!(v.iter().map(|x| x.en).collect::<Vec<_>>(), vec![0, 15000]);
    let segundo = tramo_visible(&a, 35000, 30000, &ojos);
    assert_eq!(
        segundo.iter().map(|x| x.en).collect::<Vec<_>>(),
        vec![35000, 65000]
    );
}

#[test]
fn vis_03_marcha_de_media_unidad_por_segundo_en_el_borde() {
    // 30,001 unidades en 60 s. La última milésima se reparte entre los dos medios minutos.
    let a = plan(&[(0, 0, 0), (30001, 0, 60000)]);
    let esperado = (0..=30000).rev().find(|&t| dentro(&a, t, 15000));
    let v = tramo_visible(&a, 0, 30000, &[(p(0, 0), 15000)]);
    assert_eq!(v.last().map(|x| x.en), esperado);
}

#[test]
fn vis_02_la_mascara_y_el_recuerdo_coinciden_al_saltar() {
    // Centros de celda. El punto central está a 20 u de ambos extremos, fuera de los dos radios.
    let a = plan(&[
        (2500, 2500, 0),
        (2500, 2500, 250),
        (42500, 2500, 250),
        (42500, 2500, 500),
    ]);
    let r = recorrido(&a, p(0, 0), 0, 500);
    let centro = p(22500, 2500);
    let mut m = vision::Mascara::nueva(9, 1, 5000);
    m.barrer(&r, 15000);
    let visto = ultima_vez(&r, centro, 15000);
    println!(
        "celdas={} centro={} ultima_vez={visto:?}",
        m.contar(),
        m.explorado_en(centro)
    );
    assert!(m.get(0, 0) && m.get(8, 0));
    assert_eq!(m.explorado_en(centro), visto.is_some());
}

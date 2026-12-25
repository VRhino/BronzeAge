use base::{Plan, Punto, Vertice};
use vision::{tramo_visible, Donde, Movil, Observador, Vision};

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
            !tramo_visible(ruta, t, 30000, &vision::Ojos::nuevos(vec![(p(0, 0), 15000)])).is_empty(),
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

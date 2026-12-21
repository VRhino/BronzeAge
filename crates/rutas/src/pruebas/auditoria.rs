use super::*;

#[test]
fn rut_01_un_tramo_no_puede_cortar_la_esquina_de_una_celda_cerrada() {
    let g = GrafoNavegacion {
        espaciado_min: 8000,
        ..Default::default()
    };
    let r = Rutas::con_terreno(&g, 3, 3, |x, y| if (x, y) == (0, 0) { 0 } else { 1000 });
    let (a, b) = (Punto::new(3000, 4850), Punto::new(6000, 1850));
    let t = r.transitable.as_ref().unwrap();
    assert!(t.en(a) && t.en(b) && !t.en(Punto::new(3925, 3925)));
    assert!(r.ruta(a, b, &suave()).is_none());
}

#[test]
fn rut_04_quinto_enganche_conectado() {
    let mut g = reticula(12, 1, |_, _| true, |_, _| false);
    g.aristas.retain(|e| e.a >= 2 && e.b >= 2);
    let mut control = g.clone();
    for i in 0..2 {
        g.nodos.push(NodoGrafo {
            id: 20 + i,
            posicion: Some(PuntoPb {
                x: 4000,
                y: 5000 + i as i64 * 1000,
            }),
        });
    }
    control.nodos.retain(|n| n.id >= 2);
    for grafo in [&control, &g] {
        let r = Rutas::con_terreno(grafo, 24, 2, |_, _| 1000);
        assert!(
            r.ruta(c(0, 0), c(11, 0), &suave()).is_some(),
            "{} nodos",
            r.nodos()
        );
    }
}

#[test]
fn rut_05_primer_cruce_sin_vertice_dentro() {
    let cam = Camino {
        puntos: vec![c(0, 0), c(2, 0), c(1, 0)],
        costes: vec![2000, 1000],
        nodos: vec![],
        espaciado: ESP,
    };
    let corte = cam.hasta_el_contorno(c(1, 0), 2000);
    assert_eq!(corte.puntos, vec![c(0, 0), Punto::new(10000, 4000)]);
    assert_eq!(corte.coste_total(), 750);
}

#[test]
fn rut_09_16_heuristica_no_supera_el_coste_con_descuento() {
    let mut g = reticula(8, 1, |_, _| true, |_, _| false);
    for e in &mut g.aristas {
        e.coste_milesimas = 999;
    }
    let r = Rutas::desde_grafo(&g);
    let red = atraccion_por(&(0..8).map(|x| (x, 0)).collect::<Vec<_>>(), 5);
    let coste = 7 * red.descontar(999, 5);
    let estimacion = r.h(c(0, 0), c(7, 0), red.factor_minimo());
    assert!(estimacion <= coste, "estimación={estimacion}, recorrido={coste}");
}

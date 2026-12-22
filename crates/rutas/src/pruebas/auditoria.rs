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

#[test]
fn rut_02_coste_directo_con_terreno() {
    let r = con_terreno(4, 2, |_, _| 2000, |_, _| false);
    let (a, b) = (c(0, 0), c(1, 0));
    let cam = r.ruta(a, b, &suave()).unwrap();
    let capa = r
        .transitable
        .as_ref()
        .unwrap()
        .coste_recto(a, b, ESP)
        .unwrap();
    assert_eq!(cam.coste_total(), capa);
}

#[test]
fn rut_03_coste_al_enganchar() {
    let r = con_terreno(9, 2, |_, _| 2000, |_, _| false);
    let a = Punto::new(2000, 4000);
    let cam = r.ruta(a, c(8, 0), &Opciones::default()).unwrap();
    let capa = r
        .transitable
        .as_ref()
        .unwrap()
        .coste_recto(a, cam.puntos[1], ESP)
        .unwrap();
    assert_eq!(cam.costes[0], capa);
}

#[test]
fn rut_24_con_alternativa_larga_se_rodea_la_plaza() {
    let g = reticula(
        9,
        65,
        |x, y| y == 0 || y == 64 || x == 0 || x == 8,
        |_, _| false,
    );
    let r = Rutas::desde_grafo(&g);
    let p = c(4, 0);
    let evitar = Opciones {
        bloqueados: vec![4],
        ..Default::default()
    };
    let rodeo = r.ruta(c(0, 0), c(8, 0), &evitar).unwrap();
    assert!(!mete(&rodeo, p, 2000));
    let cam = r
        .ruta(c(0, 0), c(8, 0), &con_plaza(p, 2000, 50, false))
        .unwrap();
    assert!(!mete(&cam, p, 2000));
}

#[test]
fn rut_09_16_control_sin_descuentos_con_costes_distintos() {
    let mut g = reticula(12, 9, |_, _| true, |_, _| false);
    for e in &mut g.aristas {
        e.coste_milesimas = 700 + (e.a * 41 + e.b * 23) % 1300;
    }
    let r = Rutas::desde_grafo(&g);
    for y in 0..9 {
        let (a, b) = (c(0, y), c(11, 8 - y));
        let cam = r.ruta(a, b, &Opciones::default()).unwrap();
        assert_eq!(cam.coste_total(), dijkstra(&r, a, b));
    }
}

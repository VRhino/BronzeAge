use super::*;

#[test]
fn rut_01_un_tramo_no_puede_cortar_la_esquina_de_una_celda_cerrada() {
    let g = GrafoNavegacion {
        espaciado_min: 8000,
        ..Default::default()
    };
    let r = Rutas::con_terreno(&g, 3, 3, |x, y| if (x, y) == (0, 0) { 0 } else { 1000 });
    let (a, b) = (Punto::new(3000, 4850), Punto::new(6000, 1850));
    // La recta x+y=7850 pasa por (3925,3925) durante el cruce.
    let t = r.transitable.as_ref().unwrap();
    assert!(t.en(a) && t.en(b) && !t.en(Punto::new(3925, 3925)));
    assert!(r.ruta(a, b, &suave()).is_none());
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
    println!("directo={} capa={capa}", cam.coste_total());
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
    println!("enganche={} capa={capa}", cam.costes[0]);
    assert_eq!(cam.costes[0], capa);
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
    // El primer nodo conectado queda a dos espaciados. Añadir aislados no corta esa conexión.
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
fn rut_06_el_orden_de_dos_plazas_no_abre_la_primera() {
    let r = abierta(13, 13);
    let plaza = (c(6, 6), 2000);
    let otra = (c(6, 7), 2000);
    for discos in [vec![otra, plaza], vec![plaza, otra]] {
        let op = Opciones {
            estorbos: Some(Arc::new(Estorbos { discos, factor: 50 })),
            ..Default::default()
        };
        let cam = r.ruta(c(1, 6), c(11, 6), &op).unwrap();
        assert!(!mete(&cam, plaza.0, plaza.1), "{:?}", cam.puntos);
    }
}

#[test]
fn rut_07_una_arista_gratuita_no_teletransporta() {
    let mut g = reticula(5, 1, |_, _| true, |_, _| false);
    g.aristas[1].coste_milesimas = 0;
    let r = Rutas::desde_grafo(&g);
    if let Some(cam) = r.ruta(c(0, 0), c(4, 0), &Opciones::default()) {
        assert!(cam.costes.iter().all(|&v| v > 0), "{:?}", cam.costes);
    }
}

#[test]
fn rut_08_velocidad_no_positiva_se_trata_como_uno() {
    let cam = abierta(4, 1)
        .ruta(c(0, 0), c(3, 0), &Opciones::default())
        .unwrap();
    let fin = |v| cam.a_plan(0, v, 1).vertices.last().unwrap().en;
    assert_eq!((fin(-1), fin(0)), (fin(1), fin(1)));
    let minuto = |v| {
        a_plan_por_minuto(&cam.puntos, &cam.costes, ESP, 0, v, 1)
            .vertices
            .last()
            .unwrap()
            .en
    };
    assert_eq!((minuto(-1), minuto(0)), (minuto(1), minuto(1)));
}

#[test]
fn rut_09_16_heuristica_no_supera_el_coste_con_descuento() {
    let mut g = reticula(8, 1, |_, _| true, |_, _| false);
    for e in &mut g.aristas {
        e.coste_milesimas = 999;
    }
    let r = Rutas::desde_grafo(&g);
    let red = atraccion_por(&(0..8).map(|x| (x, 0)).collect::<Vec<_>>(), 5);
    let coste = 7 * (999 * red.factor(5) / UNO);
    let estimacion = r.h(c(0, 0), c(7, 0), red.factor_minimo());
    assert!(
        estimacion <= coste,
        "estimación={estimacion}, recorrido={coste}"
    );
}

#[test]
fn rut_12_13_18_suavizar_conserva_el_vado_en_un_camino_largo() {
    let r = con_terreno(150, 1, |_, _| 1000, |a, b| a.0 == 75 && b.0 == 76);
    let cam = r.ruta(c(0, 0), c(149, 0), &suave()).unwrap();
    assert!(cam.puntos.windows(2).any(|p| p == [c(75, 0), c(76, 0)]));
    assert_eq!(cam.costes.len() + 1, cam.puntos.len());
}

#[test]
fn rut_14_15_dos_aristas_distintas_comparten_clave_redondeada() {
    let a = c(0, 0);
    let b = c(1, 0);
    let desplazado = |p: Punto| Punto::new(p.x + 400, p.y);
    assert_eq!(
        clave_arista(a, b),
        clave_arista(desplazado(a), desplazado(b))
    );
}

#[test]
fn rut_17_20_instantes_iguales_respetan_la_posicion_final() {
    let cam = Camino {
        puntos: vec![c(0, 0), c(1, 0), c(2, 0)],
        costes: vec![1, 1000],
        nodos: vec![],
        espaciado: ESP,
    };
    let plan = cam.a_plan(100, 20000, 2);
    assert_eq!(plan.vertices[1].en, 100);
    assert_eq!(plan.posicion_en(100), Some(c(1, 0)));
    assert_eq!(plan.posicion_en(500), Some(c(2, 0)));
}

#[test]
fn rut_19_el_plan_no_termina_antes_de_salir() {
    let cam = abierta(2, 1).ruta(c(0, 0), c(1, 0), &suave()).unwrap();
    let salida = i64::MAX - 1;
    let plan = cam.a_plan(salida, 1000, 1);
    assert!(plan.vertices.last().unwrap().en >= salida);
}

#[test]
fn rut_21_el_recorte_conserva_los_nodos_ya_recorridos() {
    let r = abierta(7, 1);
    let cam = r.ruta(c(0, 0), c(6, 0), &Opciones::default()).unwrap();
    assert_eq!(cam.nodos, vec![0, 1, 2, 3, 4, 5, 6]);
    let corte = cam.hasta_el_contorno(c(6, 0), 2000);
    assert_eq!(corte.nodos, vec![0, 1, 2, 3, 4, 5]);
}

#[test]
fn rut_23_escritorio_pequeno_no_provoca_panico() {
    let r = abierta(8, 1);
    let mut e = Escritorio::nuevo(1);
    let _ = r.ruta_con(&mut e, c(0, 0), c(7, 0), &Opciones::default());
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
    println!(
        "rodeo={} elegido={}",
        rodeo.coste_total(),
        cam.coste_total()
    );
    assert!(!mete(&cam, p, 2000));
}

#[test]
#[ignore = "requiere MUNDO_BIN"]
fn rut_10_11_30_borde_real() {
    let bytes = std::fs::read(std::env::var_os("MUNDO_BIN").unwrap()).unwrap();
    let m = Mundo::cargar(&bytes, &mundo::OpcionesValidacion::default()).unwrap();
    let r = Rutas::desde_mundo(&m);
    let (x, alto) = m.tamano();
    let mut cruces = 0;
    for y in (2000..alto).step_by(4000) {
        if m.transitable_en(x - 1, y)
            && r.ruta(Punto::new(x - 1, y), Punto::new(x, y), &suave())
                .is_some()
        {
            cruces += 1;
        }
    }
    println!("mundo={} filas con salida al borde={cruces}", m.hash());
    assert_eq!(cruces, 0);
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

#[test]
fn rut_22_26_27_reutilizar_escritorio_no_arrastra_discos() {
    let r = abierta(13, 13);
    let mut e = Escritorio::nuevo(r.nodos());
    let (a, b) = (c(1, 6), c(11, 6));
    let recta = r.ruta(a, b, &Opciones::default()).unwrap();
    let mut discos = vec![(c(6, 6), 12000)];
    discos.extend((0..200).map(|i| (c(100 + i, 100), 2000)));
    let op = Opciones {
        estorbos: Some(Arc::new(Estorbos { discos, factor: 50 })),
        ..Default::default()
    };
    assert_ne!(r.ruta_con(&mut e, a, b, &op).unwrap(), recta);
    assert_eq!(
        r.ruta_con(&mut e, a, b, &Opciones::default()).unwrap(),
        recta
    );
}

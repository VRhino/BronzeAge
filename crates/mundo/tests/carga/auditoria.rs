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

#[test]
fn mun_05_mar_por_borde_o_por_dos_mil_celdas() {
    for n in [1999, 2000] {
        let m = cargar_con(|a| {
            let mut t =
                zstd::bulk::decompress(&a.terreno.as_ref().unwrap().datos, COLS * FILAS).unwrap();
            for i in 0..n {
                t[(100 + i / 50) * COLS + 200 + i % 50] = ClaseTerreno::TerrenoAgua as u8;
            }
            t[0] = ClaseTerreno::TerrenoAgua as u8;
            a.terreno = Some(raster(EncodingRaster::EncodingU8, &t));
        })
        .unwrap();
        assert!(m.mar_en(0, 0));
        assert!(m.mar_en(4000, 4000));
        assert!(!m.mar_en(8000, 8000));
        assert_eq!(m.mar_en(800_000, 400_000), n == 2000);
    }
}

#[test]
fn mun_10_11_18_orilla_en_el_limite_y_un_paso_antes() {
    for desplazamiento in [2799, 2800, 2801] {
        let y = 600_000 + desplazamiento;
        let r = cargar_con(|a| {
            a.rios.push(Rio {
                id: "control".into(),
                puntos: vec![Punto { x: 590_000, y }, Punto { x: 610_000, y }],
                ..Default::default()
            })
        });
        if desplazamiento < 2800 {
            assert!(matches!(r, Err(ErrorMundo::NodoEnLaOrilla { .. })));
        } else {
            r.unwrap();
        }
    }
}

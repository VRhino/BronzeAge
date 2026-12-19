use super::*;
use mundo::{validar_relieve, ErrorRelieve, RelieveFino};

#[test]
fn mun_01_parcela_fuera_del_mapa() {
    assert!(cargar_con(|a| a.parcelas[0].centro = punto(-1, 300_000)).is_err());
}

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
fn mun_03_bandidos_con_bosque_inexistente() {
    assert!(cargar_con(|a| a.bandidos_iniciales[0].bosque_id = "ausente".into()).is_err());
}

fn paquete(lado: u32, bytes: usize) -> Vec<u8> {
    let mut p = PaqueteRelieve {
        paso: 500,
        lado_tesela: lado,
        columnas: 3,
        filas: 3,
        teselas_x: 1,
        teselas_y: 1,
        hash_artefacto: "control".into(),
        teselas: vec![TeselaRelieve {
            altura: zstd::bulk::compress(&vec![0; bytes], 1).unwrap(),
            agua: vec![],
        }],
        ..Default::default()
    };
    p.hash = sha256_hex(&p.encode_to_vec());
    p.encode_to_vec()
}

#[test]
fn mun_04_no_construir_relieve_sin_lado() {
    let bytes = paquete(0, 18);
    assert!(validar_relieve(&bytes, "control", (1000, 1000)).is_err());
    assert!(
        RelieveFino::desde(&bytes).is_err(),
        "lado cero en la división de donde()"
    );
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
fn mun_06_altura_excesiva_se_rechaza() {
    let bytes = paquete(2, 1 << 20);
    assert!(matches!(
        validar_relieve(&bytes, "control", (1000, 1000)),
        Err(ErrorRelieve::Longitud { .. } | ErrorRelieve::Descompresion { .. })
    ));
}

#[test]
fn mun_07_nodo_aislado_fuera_del_mapa() {
    assert!(
        cargar_con(|a| a.navegacion.as_mut().unwrap().nodos[3].posicion = punto(-1, 0)).is_err()
    );
}

#[test]
fn mun_08_09_catalogo_de_alijos_y_reparto_original() {
    for recurso in ["oro", "madera", "piedra", "trigo"] {
        cargar_con(|a| a.alijos[0].recurso = recurso.into()).unwrap();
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

#[test]
fn mun_12_radio_cero_devuelve_error() {
    assert!(Mundo::cargar(
        &sellar(&mut base()),
        &OpcionesValidacion {
            rp: 0,
            ..opciones()
        }
    )
    .is_err());
}

#[test]
fn mun_13_ancho_extremo_devuelve_error() {
    let mut a = base();
    a.manifiesto.as_mut().unwrap().tamano = punto(i64::MAX, ALTO);
    assert!(Mundo::cargar(
        &sellar(&mut a),
        &OpcionesValidacion {
            tamano_esperado: None,
            ..opciones()
        }
    )
    .is_err());
}

#[test]
fn mun_13_lado_extremo_no_convierte_la_tesela_en_vacia() {
    assert!(validar_relieve(&paquete(u32::MAX, 0), "control", (1000, 1000)).is_err());
}

#[test]
fn mun_14_22_dos_nombres_para_la_misma_region() {
    assert!(cargar_con(|a| a.regiones.push(RegionDeMundo {
        id: 0,
        nombre: "Otro".into()
    }))
    .is_err());
}

#[test]
fn mun_14_region_no_representable_en_un_byte() {
    assert!(cargar_con(|a| a.regiones.push(RegionDeMundo {
        id: 256,
        nombre: "Otro".into()
    }))
    .is_err());
}

fn desconocido(capa: &mut Option<Raster>) {
    let r = capa.as_mut().unwrap();
    let mut t = zstd::bulk::decompress(&r.datos, COLS * FILAS).unwrap();
    t[0] = 255;
    *r = raster(EncodingRaster::EncodingU8, &t);
}

#[test]
fn mun_15_terreno_desconocido() {
    assert!(cargar_con(|a| desconocido(&mut a.terreno)).is_err());
}

#[test]
fn mun_15_anillo_desconocido_fuera_de_metales() {
    assert!(cargar_con(|a| desconocido(&mut a.anillos)).is_err());
}

#[test]
fn mun_16_21_cada_cultivo_conserva_su_capa() {
    let m = cargar_con(|_| {}).unwrap();
    assert_eq!(m.fertilidad_vid_en(4000, 8000), Some(200));
    assert_eq!(m.fertilidad_oliva_en(4000, 8000), Some(1));
    assert_eq!(m.fertilidad_cebada_en(4000, 8000), Some(12));
    assert_eq!(m.fertilidad_sesamo_en(4000, 8000), Some(55));
}

#[test]
fn mun_17_19_la_segunda_instalacion_conserva_el_primer_relieve() {
    let m = cargar_con(|_| {}).unwrap();
    let bytes = paquete(2, 18);
    validar_relieve(&bytes, "control", (1000, 1000)).unwrap();
    m.poner_relieve(RelieveFino::desde(&bytes).unwrap());
    let mut otro = PaqueteRelieve::decode(bytes.as_slice()).unwrap();
    otro.paso = 600;
    otro.hash.clear();
    otro.hash = sha256_hex(&otro.encode_to_vec());
    validar_relieve(&otro.encode_to_vec(), "control", (1000, 1000)).unwrap();
    m.poner_relieve(RelieveFino::desde(&otro.encode_to_vec()).unwrap());
    assert_eq!(m.relieve().unwrap().paso(), 500);
}

#[test]
fn mun_23_separacion_exacta_y_una_milesima_menos() {
    cargar_con(|_| {}).unwrap();
    assert!(matches!(
        cargar_con(|a| a.campamentos[1].posicion = punto(799_999, 200_000)),
        Err(ErrorMundo::CampamentosCercanos { .. })
    ));
}

#[test]
fn mun_24_formato_hexadecimal_estandar() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn mun_03_bandidos_con_campamento_inexistente() {
    cargar_con(|a| a.bandidos_iniciales[0].campamento_mercenarios_id = Some("c0".into())).unwrap();
    assert!(cargar_con(
        |a| a.bandidos_iniciales[0].campamento_mercenarios_id = Some("ausente".into())
    )
    .is_err());
}

#[test]
fn mun_03_bandidos_con_veta_inexistente() {
    assert!(cargar_con(|a| a.bandidos_iniciales[0].veta_id = Some("ausente".into())).is_err());
}

#[test]
fn mun_07_nodo_repetido_se_rechaza() {
    assert!(matches!(
        cargar_con(|a| a.navegacion.as_mut().unwrap().nodos[3].id = 1),
        Err(ErrorMundo::IdRepetido { .. })
    ));
}

#[test]
fn mun_12_radio_negativo_devuelve_error() {
    assert!(Mundo::cargar(
        &sellar(&mut base()),
        &OpcionesValidacion {
            rp: -1,
            ..opciones()
        }
    )
    .is_err());
}

#[test]
fn mun_01_densidad_positiva_sin_exigir_el_circulo() {
    // Mismo bosque y posición exterior al círculo. Solo cambia la densidad local.
    let cargar = |valor| {
        cargar_con(|a| {
            a.parcelas[0].centro = punto(700_000, 320_000);
            let mut densidad = vec![128; COLS * FILAS];
            densidad[80 * COLS + 175] = valor;
            a.densidad_bosque = Some(raster(EncodingRaster::EncodingU8, &densidad));
        })
    };
    cargar(1).unwrap();
    assert!(cargar(0).is_err());
}

use super::*;
use contrato::v1::{ArtefactoDeMundo, CapaDeMundo, EncodingRaster, Manifiesto, Punto as PuntoPb, Raster, RegionDeMundo, Rio};
use prost::Message;

const ANCHO: i64 = 42_000;
const ALTO: i64 = 22_000;

fn mundo_con_un_vado_en_el_borde(vado: Punto) -> Mundo {
    let (cols, filas) = (11usize, 6usize);
    let n = cols * filas;
    let mut transitable = vec![0u8; n.div_ceil(8)];
    for i in (0..n).filter(|&i| i != 2 * cols + 10) {
        transitable[i >> 3] |= 1 << (i & 7);
    }
    let mut capas = Vec::new();
    let mut raster = |nombre: &str, encoding: EncodingRaster, crudo: &[u8]| {
        let datos = zstd::bulk::compress(crudo, 3).unwrap();
        capas.push(CapaDeMundo { nombre: nombre.into(), sha256: mundo::sha256_hex(&datos), bytes: datos.len() as u64, ..Default::default() });
        Some(Raster { columnas: cols as u32, filas: filas as u32, tamano_celda: TAMANO_CELDA, encoding: encoding as i32, datos, zstd: true })
    };
    let cero = vec![0u8; n];
    let u8 = EncodingRaster::EncodingU8;
    let mut a = ArtefactoDeMundo {
        altura: raster("altura", EncodingRaster::EncodingU16Le, &vec![0u8; 2 * n]),
        terreno: raster("terreno", u8, &cero),
        fertilidad: raster("fertilidad", u8, &cero),
        fertilidad_vid: raster("fertilidad_vid", u8, &cero),
        fertilidad_oliva: raster("fertilidad_oliva", u8, &cero),
        fertilidad_cebada: raster("fertilidad_cebada", u8, &cero),
        fertilidad_sesamo: raster("fertilidad_sesamo", u8, &cero),
        region: raster("region", u8, &cero),
        humedad: raster("humedad", u8, &cero),
        densidad_bosque: raster("densidad_bosque", u8, &cero),
        anillos: raster("anillos", u8, &cero),
        transitable: raster("transitable", EncodingRaster::EncodingBits, &transitable),
        regiones: vec![RegionDeMundo { id: 0, nombre: "Única".into() }],
        rios: vec![Rio { id: "rio".into(), vados: vec![PuntoPb { x: vado.x, y: vado.y }], ..Default::default() }],
        ..Default::default()
    };
    a.manifiesto = Some(Manifiesto { tamano: Some(PuntoPb { x: ANCHO, y: ALTO }), capas, ..Default::default() });
    a.manifiesto.as_mut().unwrap().hash = mundo::sha256_hex(&a.encode_to_vec());
    let opciones = mundo::OpcionesValidacion { tamano_esperado: None, ..Default::default() };
    Mundo::cargar(&a.encode_to_vec(), &opciones).expect("artefacto válido")
}

#[test]
fn un_vado_en_la_ultima_celda_junto_al_borde_se_pisa_igual_en_el_mundo_y_en_las_rutas() {
    let vado = Punto::new(ANCHO - 200, 10_000);
    let m = mundo_con_un_vado_en_el_borde(vado);
    let r = Rutas::desde_mundo(&m);
    let t = r.transitable.as_ref().unwrap();
    for x in (36_000..=ANCHO + 1_000).step_by(50).chain([ANCHO - 1]) {
        for y in (7_000..=13_000).step_by(50).chain([0, ALTO - 1, ALTO]) {
            assert_eq!(t.en(Punto::new(x, y)), m.pisable_en(x, y), "({x}, {y})");
        }
    }
    assert!(m.pisable_en(ANCHO - 1, 10_000) && !m.transitable_en(ANCHO - 1, 10_000), "el vado, junto al borde");
    assert!(!m.pisable_en(ANCHO, 10_000), "fuera del mundo no, aunque esté a menos de RADIO_VADO");
    assert!(m.pisable_en(ANCHO - 1, 2_000) && m.pisable_en(ANCHO - 1, ALTO - 1), "la última columna y la última fila, a medias, sí");
    assert!(t.libre(vado, Punto::new(ANCHO - 1, 10_000)));
    assert!(t.libre(vado, Punto::new(vado.x, 10_000 + mundo::RADIO_VADO)));
    assert!(!t.libre(vado, Punto::new(vado.x, 10_000 + mundo::RADIO_VADO + 1)));
    let o = Opciones::default();
    assert!(r.ruta(vado, Punto::new(ANCHO - 1, 10_000), &o).is_some());
    assert!(r.ruta(vado, Punto::new(ANCHO, 10_000), &o).is_none());
}

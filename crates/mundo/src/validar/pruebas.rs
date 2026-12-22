use super::*;
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::time::Instant;

#[test]
#[ignore = "mide: carga del mundo acordado, capas, relieve, ríos, regiones, campamentos y sha256 en hex"]
fn coste_de_cargar_el_mundo() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo");
    let lee = |prefijo: &str| {
        let f = std::fs::read_dir(&dir).ok()?.flatten().find(|e| e.file_name().to_string_lossy().starts_with(prefijo))?;
        std::fs::read(f.path()).ok()
    };
    let Some(bytes) = lee("mundo-") else {
        eprintln!("sin artefacto en {dir:?}: se omite");
        return;
    };
    let t = Instant::now();
    let m = Mundo::cargar(&bytes, &OpcionesValidacion::default()).expect("artefacto válido");
    eprintln!("artefacto {} bytes; cargar y validar {:?}", bytes.len(), t.elapsed());

    let a = m.artefacto();
    let capas = [&a.altura, &a.terreno, &a.fertilidad, &a.fertilidad_vid, &a.fertilidad_oliva, &a.fertilidad_cebada, &a.fertilidad_sesamo,
        &a.region, &a.humedad, &a.densidad_bosque, &a.anillos, &a.transitable, &a.coste];
    let comprimidas: usize = capas.iter().copied().flatten().map(|r| r.datos.len()).sum();
    let sueltas = 2 * m.altura.len() + m.terreno.len() + m.fertilidad.len() + m.fertilidad_vid.len() + m.fertilidad_oliva.len() + m.fertilidad_cebada.len()
        + m.fertilidad_sesamo.len() + m.region.len() + m.humedad.len() + m.densidad_bosque.len() + m.anillos.len() + (m.rejilla().0 * m.rejilla().1).div_ceil(8) + 2 * m.rejilla_de_paso().costes().len();
    eprintln!("capas: {sueltas} bytes descomprimidas y {comprimidas} comprimidas retenidas en el artefacto");

    let t = Instant::now();
    nodos_fuera_de_la_orilla(&m).unwrap();
    let tramos: usize = m.rios().iter().map(|r| r.puntos.len().saturating_sub(1)).sum();
    eprintln!("índice de ríos: {} ríos, {tramos} tramos, {} nodos en {:?}", m.rios().len(), m.nodos().len(), t.elapsed());

    let t = Instant::now();
    for _ in 0..1_000_000 {
        black_box(m.nombre_region(black_box(m.regiones().last().unwrap().id as u8)));
    }
    eprintln!("nombre_region: {} regiones, {:?} por millón (el peor caso)", m.regiones().len(), t.elapsed());

    let t = Instant::now();
    campamentos(&m, OpcionesValidacion::default().separacion_campamentos * MILESIMAS).unwrap();
    eprintln!("campamentos: {} en {:?}", m.campamentos().len(), t.elapsed());

    let datos = &a.altura.as_ref().unwrap().datos;
    let t = Instant::now();
    for _ in 0..1000 {
        black_box(Sha256::digest(black_box(&datos[..64])));
    }
    let solo = t.elapsed();
    let t = Instant::now();
    for _ in 0..1000 {
        black_box(sha256_hex(black_box(&datos[..64])));
    }
    eprintln!("sha256 de 64 bytes, mil veces: {solo:?}; con el hex {:?}; llamadas por carga: {}", t.elapsed(), 1 + capas.iter().copied().flatten().count());

    let Some(relieve) = lee("relieve-") else {
        eprintln!("sin paquete de relieve: se omite");
        return;
    };
    let t = Instant::now();
    crate::validar_relieve(&relieve, m.hash(), m.tamano()).unwrap();
    let validar = t.elapsed();
    let t = Instant::now();
    black_box(crate::RelieveFino::desde(&relieve).unwrap());
    eprintln!("relieve {} bytes: validar {validar:?}, decodificar otra vez {:?}", relieve.len(), t.elapsed());
}

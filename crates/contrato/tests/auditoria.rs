use contrato::{
    almacen::{clave, Almacen},
    campamento,
    campos::bytes_por_campo,
    niebla::{aplicar_niebla, cambio_de_niebla},
    parcial::{self, Envio},
    v1::{self as pb, entidad::Cuerpo, mensaje_de_servidor as ms},
};
use prost::Message;
fn entidad(c: Cuerpo) -> pb::Entidad {
    pb::Entidad { cuerpo: Some(c) }
}
fn heroe(id: &str, nivel: u32, version: u64) -> pb::Entidad {
    entidad(Cuerpo::Heroe(pb::Heroe {
        id: id.into(),
        nivel,
        version,
        display_name: "Ana".into(),
        ..Default::default()
    }))
}
fn vista() -> Option<pb::Ambito> {
    Some(pb::Ambito {
        tipo: pb::AmbitoTipo::AmbitoVista as i32,
        id: "a".into(),
    })
}
fn foto(e: pb::Entidad) -> Almacen {
    let mut a = Almacen::default();
    a.aplicar(&ms::Cuerpo::Foto(pb::Foto {
        ambito: vista(),
        version: 1,
        entidades: vec![e],
        ..Default::default()
    }));
    a
}
#[test]
fn con_03_repetir_un_campo_en_la_delta_no_borra_el_valor_recibido() {
    let anterior = heroe("a", 1, 1);
    let nueva = heroe("a", 2, 2);
    let k = clave(anterior.cuerpo.as_ref().unwrap());
    let mut a = foto(anterior);
    let cambio = pb::Cambio {
        tipo: pb::TipoCambio::CambioActualiza as i32,
        entidad: k.0,
        id: k.1.clone(),
        datos: Some(nueva.clone()),
        campos: vec!["version".into(), "nivel".into(), "nivel".into()],
        ..Default::default()
    };
    a.aplicar(&ms::Cuerpo::Delta(pb::Delta {
        ambito: vista(),
        desde: 1,
        hasta: 2,
        cambios: vec![cambio],
        ..Default::default()
    }));
    let v = &a.ambitos["VISTA:a"];
    assert_eq!(v.version, 2);
    let Some(Cuerpo::Heroe(h)) = v.entidades.get(&k) else {
        panic!()
    };
    assert_eq!((h.nivel, h.version), (2, 2));
}
#[test]
fn con_01_04_05_13_las_dos_mascaras_reconstruyen_el_mismo_campamento() {
    let mut actual = pb::CampamentoMercenarios {
        id: "c".into(),
        ..Default::default()
    };
    let envolver = |x| entidad(Cuerpo::CampamentoMercenarios(x));
    let (mut huella, _) = parcial::envio(None, &envolver(actual.clone()));
    let mut cliente = envolver(actual.clone()).cuerpo.unwrap();
    for version in 1..=64 {
        let mut nuevo = actual.clone();
        nuevo.version = version;
        nuevo.tablon = vec![pb::OfertaMercenario::default(); (version % 5) as usize];
        nuevo.mercado = (version % 2 == 1).then(|| pb::Cantidades {
            por_id: [("trigo".into(), version as i64)].into(),
        });
        let (campos, datos) = campamento::mascara(&actual, &nuevo).unwrap();
        campamento::aplicar(&mut actual, &datos, &campos);
        assert_eq!(actual, nuevo);
        let e = envolver(nuevo);
        let (h, Envio::Parcial(mut mascara, delta)) = parcial::envio(Some(&huella), &e) else {
            panic!()
        };
        let mut esperados = campos;
        mascara.sort();
        esperados.sort();
        assert_eq!(mascara, esperados);
        assert!(parcial::aplicar(
            &mut cliente,
            delta.cuerpo.as_ref().unwrap(),
            &mascara
        ));
        assert_eq!(Some(&cliente), e.cuerpo.as_ref());
        assert_eq!(parcial::envio(Some(&h), &e).1, Envio::Nada);
        huella = h;
    }
}
#[test]
fn con_07_una_huella_de_otro_heroe_exige_envio_entero() {
    let (h, _) = parcial::envio(None, &heroe("a", 3, 1));
    assert_eq!(parcial::envio(Some(&h), &heroe("b", 3, 1)).1, Envio::Entera);
}
#[test]
fn con_10_12_14_la_vista_omite_solo_version_en_la_comparacion_de_heroes() {
    let a = foto(heroe("a", 1, 1));
    let b = foto(heroe("a", 1, 2));
    assert_ne!(
        a.ambitos["VISTA:a"].entidades,
        b.ambitos["VISTA:a"].entidades
    );
    assert_eq!(a.contenido(), b.contenido());
    assert_ne!(a.contenido(), foto(heroe("a", 2, 2)).contenido());
    let hola = a.hola("prueba", pb::TipoCliente::ClienteUnity);
    assert!(hola.versiones_conocidas.is_empty());
    assert_eq!(hola.version_protocolo, 1);
}
#[test]
fn con_11_un_campo_desconocido_no_impide_aplicar_los_conocidos() {
    let mut antes = heroe("a", 1, 1).cuerpo.unwrap();
    let datos = heroe("a", 4, 2).cuerpo.unwrap();
    assert!(parcial::aplicar(
        &mut antes,
        &datos,
        &["futuro".into(), "nivel".into()]
    ));
    assert_eq!(Some(antes), heroe("a", 4, 1).cuerpo);
}
fn niebla(n: usize) -> pb::NieblaProyectada {
    pb::NieblaProyectada {
        tamano_celda: 5000,
        columnas: 8 * n as u32,
        filas: 1,
        celdas: vec![0; n],
        visibles: vec![0; n],
        ..Default::default()
    }
}
#[test]
fn con_08_un_tramo_invalido_no_deja_la_niebla_a_medias() {
    let antes = niebla(8);
    let mut cliente = Some(antes.clone());
    let delta = pb::NieblaProyectada {
        parcial: true,
        tramos_celdas: vec![pb::TramoDeNiebla {
            desde: 0,
            datos: vec![1],
        }],
        tramos_visibles: vec![pb::TramoDeNiebla {
            desde: 8,
            datos: vec![2],
        }],
        celdas: vec![],
        visibles: vec![],
        ..antes.clone()
    };
    let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        aplicar_niebla(&mut cliente, &delta)
    }))
    .is_ok();
    assert_eq!((ok, cliente == Some(antes)), (true, true));
}
#[test]
fn con_08_sin_base_no_se_aplica_un_parcial() {
    let mut cliente = None;
    aplicar_niebla(
        &mut cliente,
        &pb::NieblaProyectada {
            parcial: true,
            ..Default::default()
        },
    );
    assert!(cliente.is_none());
}
#[test]
fn con_09_18_comparar_bytes_reales_de_niebla_y_reconstruir() {
    let mut peor = (0, 0, 0);
    for n in 1..=192 {
        let antes = niebla(n);
        for paso in [1, 8, 9, 10, 16, 128] {
            let mut ahora = antes.clone();
            for i in (1..n).step_by(paso) {
                ahora.celdas[i] = 1;
                ahora.visibles[i] = 2;
            }
            let delta = cambio_de_niebla(&antes, &ahora);
            let mut cliente = Some(antes.clone());
            aplicar_niebla(&mut cliente, &delta);
            assert_eq!(cliente.as_ref(), Some(&ahora));
            let extra = delta.encoded_len().saturating_sub(ahora.encoded_len());
            if extra > peor.0 {
                peor = (extra, n, paso);
            }
        }
    }
    assert_eq!(peor.0, 0, "exceso, longitud y paso: {peor:?}");
}
#[test]
fn con_06_18_el_desglose_suma_el_cuerpo_con_repetidos_y_longitudes_multibyte() {
    for n in [0, 1, 127, 128, 16384] {
        let p = pb::Asentamiento {
            id: "p".into(),
            nombre: Some("x".repeat(n)),
            fundadores_ids: vec!["a".into(), "b".into()],
            version: u64::MAX,
            ..Default::default()
        };
        let total = p.encoded_len() as u64;
        let partes = bytes_por_campo(&entidad(Cuerpo::Asentamiento(p)));
        assert_eq!(partes.iter().map(|x| x.1).sum::<u64>(), total);
        assert_eq!(partes.iter().filter(|x| x.0 == "fundadores_ids").count(), 1);
        assert!(partes.iter().all(|x| x.0 != "?"));
    }
}
#[test]
fn con_16_17_cada_dorado_tiene_fuente_y_binario() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contratos/golden");
    for entrada in std::fs::read_dir(dir).unwrap() {
        let p = entrada.unwrap().path();
        if matches!(p.extension().and_then(|x| x.to_str()), Some("json" | "bin")) {
            assert!(
                p.with_extension("json").is_file() && p.with_extension("bin").is_file(),
                "{}",
                p.display()
            );
        }
    }
}

#[test]
fn con_09_la_niebla_parcial_no_debe_pesar_mas_que_la_entera() {
    // Tres tramos separados por ocho bytes iguales. El primero necesita una longitud
    // de varios bytes y los otros dos llevan desplazamientos mayores que 127.
    let antes = niebla(149);
    let mut ahora = antes.clone();
    for mascara in [&mut ahora.celdas, &mut ahora.visibles] {
        mascara[1..131].fill(1);
        mascara[139] = 1;
        mascara[148] = 1;
    }
    let cambio = cambio_de_niebla(&antes, &ahora);
    let mut cliente = Some(antes);
    aplicar_niebla(&mut cliente, &cambio);
    assert_eq!(cliente.as_ref(), Some(&ahora));
    assert!(
        cambio.encoded_len() <= ahora.encoded_len(),
        "envío {} bytes, entera {} bytes",
        cambio.encoded_len(),
        ahora.encoded_len()
    );
}

#[test]
fn con_01_02_13_cambiar_solo_el_nombre_con_listas_de_tamano_creciente() {
    use std::{hint::black_box, time::Instant};
    for n in [1, 64, 512] {
        let mut plaza = pb::Asentamiento {
            id: "p".into(),
            nombre: Some("A".into()),
            fundadores_ids: (0..n).map(|i| format!("h-{i}")).collect(),
            ..Default::default()
        };
        let antes = entidad(Cuerpo::Asentamiento(plaza.clone()));
        plaza.nombre = Some("B".into());
        let ahora = entidad(Cuerpo::Asentamiento(plaza));
        let (h, _) = parcial::envio(None, &antes);
        let (_, Envio::Parcial(campos, datos)) = parcial::envio(Some(&h), &ahora) else {
            panic!()
        };
        let mut destino = antes.cuerpo.unwrap();
        let inicio = Instant::now();
        for _ in 0..200 {
            black_box(parcial::envio(Some(&h), black_box(&ahora)));
        }
        let envio = inicio.elapsed();
        let inicio = Instant::now();
        for _ in 0..200 {
            assert!(parcial::aplicar(
                black_box(&mut destino),
                datos.cuerpo.as_ref().unwrap(),
                &campos
            ));
        }
        let aplicar = inicio.elapsed();
        assert_eq!(Some(destino), ahora.cuerpo);
        println!(
            "listas={n} entidad={} datos={} envio_us={} aplicar_us={} repeticiones=200",
            ahora.encoded_len(),
            datos.encoded_len(),
            envio.as_micros(),
            aplicar.as_micros()
        );
    }
}

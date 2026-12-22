use politica::{Politica, Reglas};

fn escenario() -> (Politica, Reglas) {
    let r = Reglas::cargar();
    let mut p = Politica::default();
    for (id, h, nombre) in [(1, 10, "Argos"), (2, 20, "Tebas"), (3, 30, "Corinto")] {
        p.facciones.crear(&r, id, h, nombre, None).unwrap();
    }
    (p, r)
}

#[test]
fn pol_01_la_salida_de_un_tercero_no_revoca_la_embajada_del_rey() {
    let (mut p, _) = escenario();
    let f = &mut p.facciones;
    f.otorgar(1, 11).unwrap();
    f.asignar_embajador(1, 10).unwrap();
    f.dejar(11, 10, false).unwrap();
    assert_eq!(
        (f.get(1).unwrap().rey, f.get(1).unwrap().embajador),
        (Some(10), Some(10))
    );
}

#[test]
fn pol_01_si_sale_el_embajador_queda_vacante_sin_tocar_al_rey() {
    let (mut p, _) = escenario();
    let f = &mut p.facciones;
    f.otorgar(1, 11).unwrap();
    f.asignar_embajador(1, 11).unwrap();
    f.dejar(11, 10, false).unwrap();
    assert_eq!(
        (f.get(1).unwrap().rey, f.get(1).unwrap().embajador),
        (Some(10), None)
    );
}

#[test]
fn pol_02_una_anexion_cae_si_quien_la_propuso_ya_no_es_rey_ni_embajador() {
    let (mut p, r) = escenario();
    p.facciones.otorgar(1, 11).unwrap();
    p.proponer_anexion(&r, 7, 1, 2, 10, 0).unwrap();
    p.facciones.asignar_rey(1, 11).unwrap();
    let antes = p.clone();
    assert!(p.responder_anexion(&r, 7, true, false, 1).is_err());
    assert_eq!(p, antes);
    p.facciones.asignar_embajador(1, 10).unwrap();
    assert!(p.responder_anexion(&r, 7, true, false, 1).unwrap().is_some());
}

#[test]
#[ignore = "mide: índice de ciudadanía, propuestas y recorridos con 500 Facciones y 2.000 héroes; en release"]
fn coste_de_los_recorridos_de_facciones() {
    let r = Reglas::cargar();
    let mut p = Politica::default();
    for f in 1..=500u32 {
        let rey = u64::from(f) * 10;
        p.facciones.crear(&r, f, rey, &format!("Faccion {f}"), None).unwrap();
        (1..4).for_each(|i| p.facciones.otorgar(f, rey + i).unwrap());
    }
    for f in 0..250u32 {
        p.proponer_anexion(&r, u64::from(f) + 1, 2 * f + 1, 2 * f + 2, u64::from(2 * f + 1) * 10, 0).unwrap();
    }
    let us = |nombre: &str, veces: u32, f: &mut dyn FnMut()| {
        let i0 = std::time::Instant::now();
        (0..veces).for_each(|_| f());
        println!("{nombre}: {:.2} µs", i0.elapsed().as_secs_f64() * 1e6 / f64::from(veces));
    };
    us("faccion_de", 100_000, &mut || {
        std::hint::black_box(p.facciones.faccion_de(std::hint::black_box(2_503)));
    });
    us("nombre_libre", 1_000, &mut || {
        std::hint::black_box(p.facciones.nombre_libre(std::hint::black_box("Troya"), &[]));
    });
    us("reconstruir el índice", 1_000, &mut || {
        std::hint::black_box(politica::Facciones::desde(p.facciones.iter().cloned(), Default::default()));
    });
    us("copiar las Facciones (base de lo anterior)", 1_000, &mut || {
        std::hint::black_box(p.facciones.iter().cloned().collect::<Vec<_>>());
    });
    us("copiar la política", 100, &mut || {
        std::hint::black_box(p.clone());
    });
    let mut q = p.clone();
    us("proponer con 250 caducadas (incluye copiar la política)", 100, &mut || {
        q = p.clone();
        q.proponer_anexion(&r, 999, 1, 2, 10, i64::MAX / 2).unwrap();
    });
    println!("propuestas tras la poda: {}", q.propuestas.iter().count());
}

#[test]
fn pol_05_10_la_fusion_revalida_el_cupo_al_aceptar() {
    let (mut p, r) = escenario();
    for h in 100..128 {
        p.facciones.otorgar(1 + (h % 2) as u32, h).unwrap();
    }
    p.facciones
        .otorgar_marcado(1, 200, politica::Marca::Permanente)
        .unwrap();
    p.proponer_fusion(&r, 1, 1, 2, "Union", 10, 0).unwrap();
    p.facciones.otorgar(2, 201).unwrap();
    let antes = p.clone();
    assert_eq!(
        p.responder_fusion(&r, 1, true, false, 1),
        Err(politica::propuestas::ErrorPropuesta::Llena)
    );
    assert_eq!(p, antes);
    p.facciones.dejar(201, 2, false).unwrap();
    assert!(p.responder_fusion(&r, 1, true, false, 3).unwrap().is_some());
}

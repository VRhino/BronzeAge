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
    let salida = f.dejar(11, 10, false).unwrap();
    assert_eq!(
        (
            salida.sucesion,
            salida.embajador_vaciado,
            f.get(1).unwrap().embajador
        ),
        (None, false, Some(10))
    );
}

#[test]
fn pol_01_si_sale_el_embajador_queda_vacante_sin_tocar_al_rey() {
    let (mut p, _) = escenario();
    let f = &mut p.facciones;
    f.otorgar(1, 11).unwrap();
    f.asignar_embajador(1, 11).unwrap();
    assert!(f.dejar(11, 10, false).unwrap().embajador_vaciado);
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

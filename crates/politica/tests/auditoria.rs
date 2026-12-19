//! Auditoría política. Las entradas incoherentes se inyectan solo en objetos locales.
use politica::{
    propuestas::Union, relaciones::TipoRelacion, traslado, Facciones, Marca, Politica, Reglas,
    Relaciones,
};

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
fn pol_02_una_fusion_revalida_al_rey_aunque_el_elegido_sea_el_de_la_otra_faccion() {
    let (mut p, r) = escenario();
    p.facciones.otorgar(1, 11).unwrap();
    p.proponer_fusion(&r, 1, 1, 2, "Union", 20, 0).unwrap();
    p.facciones.asignar_rey(1, 11).unwrap();
    let antes = p.clone();
    assert!(p.responder_fusion(&r, 1, true, false, 1).is_err());
    assert_eq!(p, antes);
}

#[test]
fn pol_03_crear_otra_faccion_con_el_mismo_id_no_reemplaza_a_la_anterior() {
    let (mut p, r) = escenario();
    let antes = p.clone();
    let rechazo = p.facciones.crear(&r, 1, 99, "Nueva", None).is_err();
    assert_eq!(
        (
            rechazo,
            p.facciones.get(1).unwrap().rey,
            p.facciones.faccion_de(99)
        ),
        (true, Some(10), None)
    );
    assert_eq!(p, antes);
}

#[test]
fn pol_04_un_id_reutilizado_no_cambia_una_alianza_ajena() {
    let (mut p, _) = escenario();
    p.relaciones
        .crear(&p.facciones, 1, TipoRelacion::Alianza, 1, 2, None, 0)
        .unwrap();
    let antes = p.relaciones.clone();
    let rechazo = p
        .relaciones
        .crear(&p.facciones, 1, TipoRelacion::Guerra, 2, 3, None, 1)
        .is_err();
    assert_eq!(
        (
            rechazo,
            p.relaciones.estan_aliadas(1, 2),
            p.relaciones.en_guerra(1, 2)
        ),
        (true, true, false)
    );
    assert_eq!(p.relaciones, antes);
}

#[test]
fn pol_05_07_anexion_hereda_vasallaje_y_excluye_las_marcas() {
    let (mut p, r) = escenario();
    p.facciones.otorgar(2, 21).unwrap();
    p.facciones.otorgar_marcado(2, 22, Marca::Temporal).unwrap();
    p.relaciones
        .crear(&p.facciones, 4, TipoRelacion::Vasallaje, 2, 3, None, 0)
        .unwrap();
    p.proponer_anexion(&r, 7, 1, 2, 10, 0).unwrap();
    let antes = p.clone();
    assert!(p.responder_anexion(&r, 7, true, true, 1).is_err());
    assert_eq!(p, antes);
    assert!(p
        .responder_anexion(&r, 7, true, false, 2)
        .unwrap()
        .is_some());
    traslado::anexionar(&mut p, 1, 2);
    assert!(!p.facciones.existe(2));
    assert_eq!(p.facciones.get(1).unwrap().ciudadanos, [10, 20, 21]);
    assert_eq!(p.facciones.faccion_de(22), None);
    assert_eq!(p.relaciones.senora_de(3), Some(1));
    assert!(p.relaciones.activa_entre(2, 3).is_none());
    assert_eq!(
        Relaciones::desde(p.relaciones.iter().cloned()),
        p.relaciones
    );
    assert_eq!(
        Facciones::desde(p.facciones.iter().cloned(), p.facciones.salidas().clone()),
        p.facciones
    );
}

#[test]
fn pol_06_fusion_valida_conserva_al_elegido_y_el_orden_de_ingreso() {
    let (mut p, r) = escenario();
    p.proponer_fusion(&r, 1, 1, 2, "Union", 20, 0).unwrap();
    let u = p.responder_fusion(&r, 1, true, false, 1).unwrap().unwrap();
    traslado::fusionar(&mut p, &r, 4, &u).unwrap();
    let f = p.facciones.get(4).unwrap();
    assert_eq!((f.rey, f.ciudadanos.as_slice()), (Some(20), &[10, 20][..]));
    assert_eq!(p.facciones.faccion_de(20), Some(4));
}

#[test]
fn pol_06_no_fusionar_con_un_rey_ajeno_si_se_omite_la_validacion_previa() {
    let (mut p, r) = escenario();
    assert!(p.proponer_fusion(&r, 1, 1, 2, "Union", 30, 0).is_err());
    let antes = p.clone();
    let union = Union::Fusion {
        a: 1,
        b: 2,
        nombre: "Union".into(),
        rey: 30,
    };
    let resultado = traslado::fusionar(&mut p, &r, 4, &union);
    assert!(
        resultado.is_none(),
        "rey {:?}, ciudadanos {:?}",
        p.facciones.get(4).unwrap().rey,
        p.facciones.get(4).unwrap().ciudadanos
    );
    assert_eq!(p, antes);
}

#[test]
fn pol_07_reconstruir_no_debe_dar_dos_ciudadanias_al_mismo_heroe() {
    let (p, _) = escenario();
    let a = p.facciones.get(1).unwrap().clone();
    let mut b = p.facciones.get(2).unwrap().clone();
    b.ciudadanos.push(10);
    let fs = Facciones::desde([a, b], Default::default());
    for f in fs.iter() {
        for &h in &f.ciudadanos {
            assert_eq!(fs.faccion_de(h), Some(f.id));
        }
    }
}

#[test]
fn pol_08_la_propuesta_caduca_en_el_limite_y_se_poda_al_renovar() {
    let (mut p, r) = escenario();
    let fin = p.proponer_anexion(&r, 1, 1, 2, 10, 0).unwrap().expira_en;
    assert!(p.propuestas.vigente(1, fin - 1).is_ok());
    assert!(p.responder_anexion(&r, 1, true, false, fin).is_err());
    assert!(p.propuestas.get(1).is_some());
    p.proponer_anexion(&r, 2, 1, 2, 10, fin).unwrap();
    assert!(p.propuestas.get(1).is_none());
    assert!(p.propuestas.vigente(2, fin).is_ok());
}

#[test]
fn pol_09_agotar_los_ocho_sigilos_de_un_catalogo_minimo_no_debe_abortar() {
    let mut s = Reglas::cargar().sigilo;
    s.formas.truncate(1);
    s.campos.truncate(1);
    s.emblemas.truncate(1);
    s.orlas.truncate(1);
    s.colores.truncate(2);
    let mut ocupados = Vec::new();
    for _ in 0..8 {
        let nuevo = s.sigilo_libre("prueba", ocupados.iter());
        assert!(!ocupados.contains(&nuevo));
        ocupados.push(nuevo);
    }
    let _ = s.sigilo_libre("prueba", ocupados.iter());
}

#[test]
fn pol_11_la_sucesion_se_guia_por_ingreso_y_salta_a_los_mercenarios() {
    for orden in [[19, 11], [11, 19]] {
        let (mut p, _) = escenario();
        let f = &mut p.facciones;
        for (h, m) in [
            (12, Marca::Temporal),
            (13, Marca::Permanente),
            (14, Marca::Sequito),
        ] {
            f.otorgar_marcado(1, h, m).unwrap();
            assert!(f.asignar_rey(1, h).is_err());
            assert!(f.asignar_embajador(1, h).is_err());
        }
        for h in orden {
            f.otorgar(1, h).unwrap();
        }
        f.asignar_embajador(1, orden[0]).unwrap();
        let mut copia = Facciones::desde(f.iter().cloned(), f.salidas().clone());
        let salida = copia.dejar(10, 1, false).unwrap();
        assert_eq!(salida.sucesion, Some(Some(orden[0])));
        assert!(salida.embajador_vaciado);
        assert_eq!(copia.get(1).unwrap().rey, Some(orden[0]));
    }
}

#[test]
fn pol_05_10_la_fusion_revalida_el_cupo_al_aceptar_y_excluye_mercenarios() {
    let (mut p, r) = escenario();
    for h in 100..128 {
        p.facciones.otorgar(1 + (h % 2) as u32, h).unwrap();
    }
    p.facciones
        .otorgar_marcado(1, 200, Marca::Permanente)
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
    let u = p.responder_fusion(&r, 1, true, false, 3).unwrap().unwrap();
    traslado::fusionar(&mut p, &r, 4, &u).unwrap();
    assert_eq!(p.facciones.get(4).unwrap().ciudadanos.len(), 30);
    assert_eq!(p.facciones.faccion_de(200), None);
}

use mercenarios::{
    contrato::*,
    datos::DOC,
    lealtad::{Lealtad, Suma},
    orden::*,
    *,
};

fn temporal() -> Contrato {
    Contrato {
        mercenario: 50,
        contratante: Contratante::Faccion(1),
        ambito: Ambito::Plaza(3),
        trabajo: Trabajo::Temporal,
        objetivo: Objetivo::Faccion(1),
        plazo: Some(3),
        firmado_por: 10,
        puesto_firma: Some(Puesto::General(3)),
        firmado_en: 0,
        vence: Some(duracion(3)),
        campamento_base: 7,
        orden: None,
        fin_aplazado: None,
        renombre: 0,
        cedido_a: None,
        devolucion_aplazada: false,
        retenido_hasta: None,
        juramentado: false,
    }
}

#[test]
fn mer_01_firma_y_orden_coinciden_si_ambos_cargos_son_aptos() {
    let g = Puesto::General(3);
    let p = Puesto::Gobernador(3);
    let s = Situacion {
        duena: Some(1),
        plaza: Some(3),
        cabeza: Some(10),
    };
    let mut pares = vec![];
    for puestos in [[g, p], [p, g]] {
        let firma = puesto_para_firmar(Trabajo::Temporal, &puestos).unwrap();
        let orden = puesto_para_ordenar(
            &temporal(),
            &puestos,
            TipoOrden::Guardar,
            &Objetivo::Plaza(3),
            &s,
            10,
        )
        .unwrap();
        assert_eq!(ambito_de(firma, None), ambito_de(orden, None));
        assert_eq!(
            puesto_para_ordenar(
                &temporal(),
                &puestos,
                TipoOrden::Unirse,
                &Objetivo::Ejercito(9),
                &s,
                10
            ),
            Ok(g)
        );
        pares.push((firma, orden));
    }
    assert!(pares.iter().all(|(a, b)| a == b), "{pares:?}");
}

#[test]
fn mer_02_el_ataque_del_sequito_se_filtra_por_contrato() {
    let d = Datos::cargar();
    let mut c = temporal();
    let tipo = TipoOrden::Atacar;
    assert!(admite(&d, &c, tipo).is_ok());
    assert!(comandante_ordena(
        Some(1),
        10,
        tipo,
        &Objetivo::Bandidos(8),
        &Situacion::default()
    )
    .is_ok());
    c.trabajo = Trabajo::Permanente;
    c.cedido_a = Some(10);
    assert_eq!(admite(&d, &c, tipo), Err(ErrorOrden::FueraDeContrato));
    c.cedido_a = None;
    c.trabajo = Trabajo::ServicioPersonal;
    c.contratante = Contratante::Heroe(10);
    c.objetivo = Objetivo::Heroe(10);
    assert_eq!(admite(&d, &c, tipo), Err(ErrorOrden::FueraDeContrato));
}

#[test]
fn mer_03_tarifa_con_resultado_representable_no_desborda_en_pasos_intermedios() {
    let d = Datos::cargar();
    let propio = 100_000_000_000_000i64;
    let valor = i128::from(propio) + i128::from(d.oro_por_nivel) * 255;
    let bruto = valor
        * i128::from(d.permanente_pct)
        * i128::from(d.rangos[4].tarifa_pct)
        * i128::from(d.factor_oro_pct);
    let esperado = i64::try_from((bruto + 999_999_999) / 1_000_000_000 * 1000).unwrap();
    assert_eq!(tarifa(&d, None, 255, propio, 5).unwrap(), esperado);
}

#[test]
fn mer_04_indices_invalidos_no_deben_provocar_panico() {
    let d = Datos::cargar();
    let mut fallos = vec![];
    for i in [0, 6, 255] {
        if !matches!(
            std::panic::catch_unwind(|| tarifa(&d, None, 1, 0, i)),
            Ok(Err(_))
        ) {
            fallos.push(("rango", i));
        }
        if std::panic::catch_unwind(|| precio_reponer(&d, i, 1)).is_err() {
            fallos.push(("escalon", i));
        }
    }
    assert!(fallos.is_empty(), "{fallos:?}");
}

fn cambiar(antes: &str, despues: &str) -> String {
    assert!(DOC.contains(antes), "{antes}");
    DOC.replacen(antes, despues, 1)
}
#[test]
fn mer_05_rechazar_conversion_gratuita() {
    assert!(Datos::desde(&cambiar(r#""monedasPorOro": 100"#, r#""monedasPorOro": 0"#)).is_err());
}
#[test]
fn mer_06_los_tres_reintentos_deben_avanzar_el_reloj() {
    let mut aceptados = vec![];
    for (clave, n) in [
        ("reintentoConductaMinutos", 10),
        ("reintentoVueltaMinutos", 30),
        ("reintentoMinutos", 10),
    ] {
        let doc = cambiar(&format!(r#""{clave}": {n}"#), &format!(r#""{clave}": 0"#));
        if Datos::desde(&doc).is_ok() {
            aceptados.push(clave);
        }
    }
    assert!(aceptados.is_empty(), "{aceptados:?}");
}
#[test]
fn mer_07_el_ultimo_nivel_representable_aun_incrementa_la_tarifa() {
    let d = Datos::cargar();
    assert!(tarifa(&d, None, 255, 0, 1).unwrap() > tarifa(&d, None, 254, 0, 1).unwrap());
}
#[test]
fn mer_08_un_dia_anterior_no_reabre_el_tope_diario() {
    let d = Datos::cargar();
    let mut l = Lealtad::default();
    let sumar = |l: &mut Lealtad, dia| l.sumar(&d.lealtad, dia, Suma::DiaDeServicio);
    assert!(sumar(&mut l, 2) > 0);
    let antes = l;
    let pagos = [sumar(&mut l, 1), sumar(&mut l, 2)];
    assert_eq!((pagos, l), ([0, 0], antes));
}
#[test]
fn mer_10_caracterizar_longitud_de_nombres_del_catalogo() {
    let largo = "A".repeat(4096);
    let d = Datos::desde(&cambiar("\"Arkan\"", &format!("\"{largo}\""))).unwrap();
    assert!(d.aparicion.nombres.contains(&largo));
}
#[test]
fn mer_11_subir_de_rango_no_reduce_la_licencia() {
    let d = Datos::cargar();
    let mut f = Ficha::nueva();
    let mut anterior = f.licencia(&d);
    for fila in &d.rangos {
        f.sumar_renombre(&d, fila.renombre - f.renombre);
        let actual = f.licencia(&d);
        assert!(actual >= anterior && actual <= 5);
        anterior = actual;
    }
}

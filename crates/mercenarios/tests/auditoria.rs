use mercenarios::{contrato::*, orden::*, *};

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
    assert!(pares == [(g, g), (g, g)], "{pares:?}");
}

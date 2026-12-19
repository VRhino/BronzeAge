//! Auditoría de objetos. Las mutaciones del catálogo son locales a cada prueba.
use base::Rng;
use objetos::{
    datos::{Cifras, Consumo, Hueco, Tipo},
    inventario::{ErrorInventario, Forjada},
    *,
};

fn daga(cat: &Catalogo, id: u64) -> Pieza {
    let Tipo::Arma { combate, .. } = &cat.objetos["dagas_cobre"].tipo else {
        unreachable!()
    };
    Pieza {
        objeto: "dagas_cobre".into(),
        forjada: Some(Forjada {
            id,
            cifras: combate.cifras,
        }),
    }
}

#[test]
fn obj_01_saldo_sin_margen_no_consume_la_pieza() {
    let cat = Catalogo::default();
    let mut m = Inventario::vacio(1);
    m.meter(&cat, daga(&cat, 7), 1).unwrap();
    let antes = m.clone();
    let mut saldo = i64::MAX;
    assert!(cat.objetos["dagas_cobre"].precio * cat.venta_pct / 100 > 0);
    assert!(tienda::vender(&mut m, &cat, 0, 1, &mut saldo).is_err());
    assert_eq!((m, saldo), (antes, i64::MAX));
}

#[test]
fn obj_01_precio_alto_no_produce_un_cobro_incorrecto() {
    let mut cat = Catalogo::default();
    cat.objetos.get_mut("dagas_cobre").unwrap().precio = i64::MAX;
    let mut m = Inventario::vacio(1);
    m.meter(&cat, daga(&cat, 8), 1).unwrap();
    let esperado = (i128::from(i64::MAX) * i128::from(cat.venta_pct) / 100) as i64;
    let mut saldo = 0;
    let antes = m.clone();
    match tienda::vender(&mut m, &cat, 0, 1, &mut saldo) {
        Ok(v) => {
            assert_eq!((v, saldo), (esperado, esperado));
            assert!(m.casillas.is_empty());
        }
        Err(_) => assert_eq!((m, saldo), (antes, 0)),
    }
}

#[test]
fn obj_02_05_catalogo_actual_tiers_cantidades_y_monturas() {
    let cat = Catalogo::cargar();
    for (id, f) in &cat.objetos {
        if let Some(t) = f.tier {
            assert!((1..=5).contains(&t), "{id}");
        }
        if let Tipo::Consumible(Consumo::MonturaDe(lista)) = &f.tipo {
            assert!(!lista.is_empty());
            for (p, _) in lista {
                assert_eq!(cat.objetos[p].tipo, Tipo::Montura);
            }
        }
    }
    let b = &cat.botin;
    for t in b
        .bandidos
        .values()
        .chain([&b.unity, &b.mision_diaria, &b.alijo])
    {
        for datos::Entrada::Fija {
            cantidad, objeto, ..
        } in &t.0
        {
            assert!(*cantidad > 0 && cat.objetos.contains_key(objeto));
        }
    }
}

#[test]
fn obj_03_dos_identidades_no_se_fusionan_aunque_la_ficha_sea_apilable() {
    let mut cat = Catalogo::default();
    cat.objetos.get_mut("dagas_cobre").unwrap().apilable = true;
    let mut m = Inventario::vacio(2);
    for id in [17, 18] {
        let antes = m.clone();
        if m.meter(&cat, daga(&cat, id), 1).is_err() {
            assert_eq!(m, antes);
            return;
        }
    }
    assert_eq!(m.casillas.len(), 2, "{:?}", m.casillas);
    assert_eq!(m.sacar(0, 1).unwrap(), daga(&cat, 17));
    assert_eq!(m.sacar(1, 1).unwrap(), daga(&cat, 18));
}

#[test]
fn obj_03_07_traslado_fallido_y_reintento_conservan_id_y_cifras() {
    let cat = Catalogo::default();
    let mut m = Inventario::vacio(1);
    let mut a = Inventario::vacio(1);
    m.meter(&cat, daga(&cat, 1), 1).unwrap();
    a.meter(&cat, daga(&cat, 2), 1).unwrap();
    let antes = (m.clone(), a.clone());
    assert_eq!(m.pasar(&mut a, &cat, 0, 1), Err(ErrorInventario::NoCabe));
    assert_eq!((&m, &a), (&antes.0, &antes.1));
    assert_eq!(a.sacar(0, 1).unwrap(), daga(&cat, 2));
    m.pasar(&mut a, &cat, 0, 1).unwrap();
    assert_eq!(a.sacar(0, 1).unwrap(), daga(&cat, 1));
    assert!(m.casillas.is_empty());
}

#[test]
fn obj_04_restaurar_una_pieza_propia_es_reversible() {
    let cat = Catalogo::default();
    let mut e = Equipo::inicial(&cat, "espada_escudo_mediano").unwrap();
    let antes = e.clone();
    for h in Hueco::ARMADURA {
        let p = e.retirar(h);
        assert!(e.restaurar(h, p).is_none());
    }
    assert_eq!(e, antes);
}

#[test]
fn obj_04_restaurar_no_deberia_poner_una_montura_en_el_casco() {
    let cat = Catalogo::default();
    let mut e = Equipo::inicial(&cat, "espada_escudo_mediano").unwrap();
    let p = e.montura.clone().unwrap();
    assert_eq!(Equipo::hueco_de(&cat, &p), Ok(Hueco::Montura));
    e.restaurar(Hueco::Casco, Some(p));
    assert!(e.casco.is_none());
}

#[test]
fn obj_05_un_cofre_invalido_no_se_gasta_ni_entrega_material_como_montura() {
    let mut cat = Catalogo::default();
    let mut m = Inventario::vacio(1);
    m.meter(&cat, Pieza::del_catalogo("cofre_monturas"), 1)
        .unwrap();
    let antes = m.clone();
    cat.objetos.get_mut("cofre_monturas").unwrap().tipo =
        Tipo::Consumible(Consumo::MonturaDe(vec![("crisol".into(), 1_000_000)]));
    let resultado = consumible::usar(&mut m, &cat, 0, &mut Rng::nuevo(1));
    assert!(resultado.is_err(), "{resultado:?}");
    assert_eq!(m, antes);
}

#[test]
fn obj_06_error_de_pila_no_equivale_a_falta_de_espacio() {
    let cat = Catalogo::default();
    let mut m = Inventario::vacio(1);
    let mut a = Inventario::vacio(1);
    let p = Pieza::del_catalogo("crisol");
    m.meter(&cat, p.clone(), u32::MAX).unwrap();
    let antes = m.clone();
    assert_eq!(
        entregar(&mut m, &mut a, &cat, p, 1),
        Err(ErrorInventario::Cantidad)
    );
    assert_eq!(m, antes);
    assert!(a.casillas.is_empty());
}

#[test]
fn obj_08_dos_candidatas_empatan_y_se_elige_la_primera_clave() {
    let mut cat = Catalogo::default();
    let e = Equipo::inicial(&cat, "espada_escudo_mediano").unwrap();
    let elegir = |c: &Catalogo| {
        mejora::candidata(c, &e, Hueco::Montura, 3, 7, &mut Rng::nuevo(5))
            .unwrap()
            .objeto
    };
    let original = elegir(&cat);
    cat.objetos
        .insert("aaa_montura".into(), cat.objetos[&original].clone());
    assert_eq!(elegir(&cat), "aaa_montura");
}

#[test]
fn obj_09_una_diferencia_menor_de_una_milesima_ordena_el_peor_hueco() {
    let mut cat = Catalogo::default();
    let mut e = Equipo::inicial(&cat, "espada_escudo_mediano").unwrap();
    for (h, id, extra) in [
        (Hueco::Casco, "casco_media_cobre", 1),
        (Hueco::Torso, "torso_media_cobre", 0),
    ] {
        let Tipo::Armadura { combate, .. } = &mut cat.objetos.get_mut(id).unwrap().tipo else {
            unreachable!()
        };
        let Cifras::Armadura { salud, .. } = &mut combate.cifras else {
            unreachable!()
        };
        *salud = 2000;
        let mut cifras = combate.cifras;
        if let Cifras::Armadura { salud, .. } = &mut cifras {
            *salud += extra;
        }
        e.restaurar(
            h,
            Some(Pieza {
                objeto: id.into(),
                forjada: Some(Forjada {
                    id: extra as u64 + 1,
                    cifras,
                }),
            }),
        );
    }
    let orden = mejora::huecos_por_peor(&cat, &e);
    let pos = |h| orden.iter().position(|x| *x == h).unwrap();
    assert!(pos(Hueco::Torso) < pos(Hueco::Casco));
}

#[test]
fn obj_02_rangos_antes_de_convertir_los_datos_del_documento() {
    use serde_json::Value;
    fn revisar(v: &Value) {
        match v {
            Value::Array(a) => a.iter().for_each(revisar),
            Value::Object(o) => {
                for (k, x) in o {
                    match k.as_str() {
                        "tier" if !x.is_null() => {
                            assert!(matches!(x.as_u64(), Some(1..=5)), "{o:?}")
                        }
                        "cantidad" | "crisoles" | "casillasMochila" | "casillasAlmacen" => assert!(
                            x.as_u64()
                                .is_some_and(|n| n > 0 && u32::try_from(n).is_ok()),
                            "{o:?}"
                        ),
                        _ => revisar(x),
                    }
                }
            }
            _ => {}
        }
    }
    for nombre in ["OBJETOS", "BOTIN_OBJETOS"] {
        let marca = format!("<!-- parametros:{nombre} -->");
        let cuerpo = datos::OBJETOS_DEL_HEROE
            .split_once(&marca)
            .unwrap()
            .1
            .split_once("<!-- /parametros -->")
            .unwrap()
            .0;
        let json = cuerpo
            .trim()
            .strip_prefix("```json")
            .unwrap()
            .strip_suffix("```")
            .unwrap();
        revisar(&serde_json::from_str(json).unwrap());
    }
}

#[test]
fn obj_03_08_el_catalogo_no_apila_equipo_ni_ofrece_dos_monturas_del_mismo_tier() {
    let cat = Catalogo::default();
    let mut tiers = std::collections::BTreeSet::new();
    for (id, f) in &cat.objetos {
        if matches!(
            f.tipo,
            Tipo::Arma { .. } | Tipo::Armadura { .. } | Tipo::Montura
        ) {
            assert!(!f.apilable, "{id}");
        }
        if f.tipo == Tipo::Montura {
            assert!(tiers.insert(f.tier.unwrap()), "{id}");
        }
    }
    assert_eq!(tiers.len(), 5);
}

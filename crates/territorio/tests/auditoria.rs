use base::Punto;
use territorio::{en_zona, validar, Disco, DistanciasDeFundacion, Motivo, Terreno};

fn p(x: i64, y: i64) -> Punto {
    Punto::new(x, y)
}
fn disco(x: i64, radio: i64, faccion: u32) -> Disco {
    Disco {
        centro: p(x, 0),
        radio,
        faccion,
    }
}
fn distancias() -> DistanciasDeFundacion {
    DistanciasDeFundacion {
        separacion_plazas: 60000,
        exclusion_campamento: 60000,
        distancia_nodo: 10000,
    }
}

#[test]
fn ter_01_03_a_una_milesima_de_la_frontera() {
    let a = disco(0, 50000, 1);
    let b = disco(80000, 50000, 2);
    for x in [39999, 40001] {
        assert_eq!(en_zona(p(x, 0), &a, [&b]), x < 40000);
        assert_eq!(en_zona(p(x, 0), &b, [&a]), x > 40000);
    }
    let propia = disco(80000, 50000, 1);
    assert!(en_zona(p(40000, 0), &a, [&propia]) && en_zona(p(40000, 0), &propia, [&a]));
}

#[test]
fn ter_01_12_no_fundar_sobre_el_limite_con_separacion_suficiente() {
    let plazas = [disco(0, 70000, 1), disco(120000, 70000, 2)];
    for x in [59999, 60000, 60001] {
        assert_eq!(
            validar(p(x, 0), Terreno::Firme, &plazas, [], [], &distancias()),
            Err(Motivo::DentroDeZona)
        );
    }
}

#[test]
fn ter_02_solo_se_recorta_donde_llegan_ambas_plazas() {
    let a = disco(0, 90000, 1);
    let b = disco(90000, 30000, 2);
    let q = p(68000, 40000);
    assert!(en_zona(q, &a, []));
    assert!(!en_zona(q, &b, []));
    assert!(!en_zona(q, &b, [&a]));
    assert!(en_zona(p(67499, 40000), &a, [&b]));
    // A la misma distancia horizontal, dentro del solapamiento manda la roja.
    assert!(!en_zona(p(68000, 0), &a, [&b]));
    assert!(en_zona(p(68000, 0), &b, [&a]));
    assert!(en_zona(q, &a, [&b]));
}

#[test]
fn ter_01_frontera_neutral_sin_privilegios() {
    let a = disco(0, 50000, 1);
    let b = disco(80000, 50000, 2);
    for y in [0, 10000, 30000] {
        let q = p(40000, y);
        assert_eq!((en_zona(q, &a, [&b]), en_zona(q, &b, [&a])), (false, false));
    }
}

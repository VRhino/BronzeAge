use cola::{Clave, Cola, Evento, Generaciones, PRIORIDAD_MAX, PRIORIDAD_MIN};
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

const K: Clave = Clave {
    entidad: 1,
    generacion: 0,
};

#[test]
fn col_01_reprogramar_no_reactiva_citas_viejas() {
    let mut c = Cola::nueva();
    let mut g = Generaciones::nuevas();
    for i in 0..10_000 {
        c.programar(1000, 3, g.clave(1), i);
        g.subir(1);
    }
    c.programar(1000, 3, g.clave(1), 10_000);
    let vigente = |k| g.es_vigente(k);
    assert!(c.siguiente_hasta(999, &vigente).is_none());
    eprintln!("antes del plazo: {} entradas físicas, una vigente", c.len());
    assert_eq!(c.siguiente_hasta(1000, &vigente).unwrap().carga, 10_000);
    assert!(c.siguiente_hasta(1000, &vigente).is_none());
    assert_eq!(c.descartados(), 10_000);
}

#[test]
fn col_02_las_claves_antiguas_no_reviven_al_restaurar_sin_citas() {
    let mut g = Generaciones::nuevas();
    let mut c = Cola::nueva();
    for id in 1..=4096 {
        c.programar(1, 1, g.clave(id), ());
        g.subir(id);
    }
    assert!(c.siguiente_hasta(1, &|k| g.es_vigente(k)).is_none());
    assert!(c.is_empty());
    let pares = g.volcar();
    eprintln!("cola vacía, {} generaciones guardadas", pares.len());
    let copia = Generaciones::restaurar(pares);
    assert!(!copia.es_vigente(K));
    assert_eq!(copia.actual(4096), 1);
    assert_eq!(copia.actual(4097), 0);
}

#[test]
fn col_03_coste_de_volcar_antes_de_filtrar() {
    struct Carga<'a>(&'a Cell<usize>);
    impl Clone for Carga<'_> {
        fn clone(&self) -> Self {
            self.0.set(self.0.get() + 1);
            Self(self.0)
        }
    }
    let clones = Cell::new(0);
    let mut c = Cola::nueva();
    let mut g = Generaciones::nuevas();
    for t in (1..=1000).rev() {
        c.programar(t, 2, g.clave(1), Carga(&clones));
        g.subir(1);
    }
    c.programar(1001, 1, g.clave(1), Carga(&clones));
    let foto: Vec<_> = c
        .volcar()
        .into_iter()
        .filter(|e| g.es_vigente(e.clave))
        .collect();
    eprintln!(
        "{} copias para {} eventos vigentes",
        clones.get(),
        foto.len()
    );
    assert_eq!(foto.len(), 1);
    assert_eq!(foto[0].instante, 1001);
    assert_eq!(c.siguiente_secuencia(), 1001);
}

fn evento(secuencia: u64) -> Evento<()> {
    Evento {
        instante: 1,
        prioridad: 2,
        secuencia,
        clave: K,
        carga: (),
    }
}

#[test]
fn col_04_restaurar_no_debe_reutilizar_la_siguiente_secuencia() {
    let mut valida = Cola::restaurar(vec![evento(7)], 8);
    assert_eq!(valida.programar(1, 2, K, ()), 8);
    if let Ok(c) = catch_unwind(|| Cola::restaurar(vec![evento(7)], 7)) {
        assert!(c
            .volcar()
            .iter()
            .all(|e| e.secuencia < c.siguiente_secuencia()));
    }
}

#[test]
fn col_04_no_aceptar_generaciones_contradictorias_segun_el_orden() {
    let a = Generaciones::restaurar([(1, 2), (1, 3)]);
    let b = Generaciones::restaurar([(1, 3), (1, 2)]);
    assert_eq!(
        a.actual(1),
        b.actual(1),
        "el orden de lectura decide qué eventos reviven"
    );
}

#[test]
fn col_06_la_cola_por_si_sola_admite_un_plazo_anterior() {
    let mut c = Cola::nueva();
    c.programar(100, 1, K, ());
    assert_eq!(c.siguiente_hasta(100, &|_| true).unwrap().instante, 100);
    c.programar(99, 1, K, ());
    assert_eq!(c.siguiente_hasta(100, &|_| true).unwrap().instante, 99);
}

#[test]
fn col_07_una_alta_durante_el_despacho_solo_compite_con_las_pendientes() {
    let mut c = Cola::nueva();
    c.programar(10, 5, K, "causa");
    c.programar(10, 6, K, "pendiente");
    let sacar = |c: &mut Cola<&'static str>| c.siguiente_hasta(10, &|_| true).unwrap().carga;
    assert_eq!(sacar(&mut c), "causa");
    c.programar(10, 1, K, "consecuencia");
    assert_eq!(sacar(&mut c), "consecuencia");
    assert_eq!(sacar(&mut c), "pendiente");
}

#[test]
fn col_08_el_agotamiento_no_reactiva_la_generacion_cero() {
    let mut g = Generaciones::restaurar([(1, u32::MAX - 1)]);
    assert_eq!(g.subir(1), u32::MAX);
    let intento = catch_unwind(AssertUnwindSafe(|| g.subir(1)));
    assert!(
        !g.es_vigente(K),
        "revivió la clave inicial tras {intento:?}"
    );
    assert!(
        intento.is_err() || g.actual(1) != u32::MAX,
        "se reutilizó la generación vigente"
    );
}

#[test]
fn col_08_agotar_secuencias_no_reutiliza_la_primera() {
    let mut c = Cola::restaurar(vec![evento(0)], u64::MAX - 1);
    assert_eq!(c.programar(1, 2, K, ()), u64::MAX - 1);
    let _ = catch_unwind(AssertUnwindSafe(|| c.programar(1, 2, K, ())));
    assert!(c
        .volcar()
        .iter()
        .all(|e| e.secuencia < c.siguiente_secuencia()));
}

#[test]
fn col_09_prioridades_invalidas_no_mutan_la_cola() {
    let mut c = Cola::nueva();
    for p in [0, PRIORIDAD_MAX + 1, u8::MAX] {
        assert!(catch_unwind(AssertUnwindSafe(|| c.programar(1, p, K, ()))).is_err());
        assert_eq!((c.len(), c.siguiente_secuencia()), (0, 0));
    }
    assert_eq!(c.programar(1, PRIORIDAD_MIN, K, ()), 0);
    assert_eq!(c.programar(1, PRIORIDAD_MAX, K, ()), 1);
}

#[test]
fn col_10_carga_mixta_por_oleadas_con_foto_y_empates() {
    let mut c = Cola::nueva();
    let mut g = Generaciones::nuevas();
    let mut referencia = Vec::new();
    for t in 0..100 {
        for id in 0..100 {
            if (t + id) % 4 == 0 {
                g.subir(id);
            }
            let clave = g.clave(id);
            let en = (t + id % 9) as i64;
            let p = (id % 10 + 1) as u8;
            let sec = c.programar(en, p, clave, id);
            referencia.push((en, p, sec, id, clave));
        }
        if t == 50 {
            c = Cola::restaurar(c.volcar(), c.siguiente_secuencia());
            g = Generaciones::restaurar(g.volcar());
        }
        let limite = if t == 99 { i64::MAX } else { t as i64 };
        let mut esperado: Vec<_> = referencia
            .iter()
            .filter(|e| e.0 <= limite && g.es_vigente(e.4))
            .map(|e| (e.0, e.1, e.2, e.3))
            .collect();
        esperado.sort_unstable();
        referencia.retain(|e| e.0 > limite);
        let real: Vec<_> = std::iter::from_fn(|| c.siguiente_hasta(limite, &|k| g.es_vigente(k)))
            .map(|e| (e.instante, e.prioridad, e.secuencia, e.carga))
            .collect();
        assert_eq!(real, esperado, "oleada {t}");
    }
    assert!(c.is_empty());
    assert_eq!(c.siguiente_secuencia(), 10_000);
}

#[test]
fn col_11_descartados_es_un_contador_local_y_la_secuencia_persiste() {
    let mut c = Cola::nueva();
    c.programar(10, 1, K, ());
    c.programar(11, 1, K, ());
    assert!(c.siguiente_hasta(10, &|_| false).is_none());
    assert_eq!((c.len(), c.descartados()), (1, 1));
    let copia = Cola::restaurar(c.volcar(), c.siguiente_secuencia());
    assert_eq!(
        (
            copia.len(),
            copia.descartados(),
            copia.siguiente_secuencia()
        ),
        (1, 0, 2)
    );
}

#[test]
fn col_12_la_prioridad_precede_a_la_secuencia_en_un_empate() {
    let mut c = Cola::nueva();
    for p in (1..=10).rev() {
        c.programar(5, p, K, ());
    }
    for p in 1..=10 {
        let ev = c.siguiente_hasta(5, &|_| true).unwrap();
        assert_eq!((ev.prioridad, ev.secuencia), (p, u64::from(10 - p)));
    }
}

use base::{
    entero, entero_arriba, interpolar, isqrt, Plan, Punto, RelojMundo, Ritmo, Rng, Vertice,
    MS_POR_MINUTO,
};

fn vertice(x: i64, en: i64) -> Vertice {
    Vertice {
        p: Punto::new(x, 0),
        en,
    }
}

#[test]
fn base_01_cuadrados_y_vecinos() {
    assert_eq!(isqrt(0), 0);
    for r in [1_i128, 99, 1 << 26, (1 << 53) + 1, i64::MAX as i128] {
        assert_eq!(isqrt(r * r - 1), r - 1);
        assert_eq!(isqrt(r * r), r);
        assert_eq!(isqrt(r * r + 1), r);
    }
}

const RAIZ_MAX: i128 = 13_043_817_825_332_782_212;

#[test]
fn base_01_raiz_del_maximo() {
    raiz_acotada(i128::MAX, RAIZ_MAX);
}

#[test]
fn base_01_antes_del_ultimo_cuadrado() {
    raiz_acotada(RAIZ_MAX * RAIZ_MAX - 1, RAIZ_MAX - 1);
}

#[test]
fn base_01_ultimo_cuadrado() {
    raiz_acotada(RAIZ_MAX * RAIZ_MAX, RAIZ_MAX);
}

#[test]
fn base_01_despues_del_ultimo_cuadrado() {
    raiz_acotada(RAIZ_MAX * RAIZ_MAX + 1, RAIZ_MAX);
}

fn raiz_acotada(n: i128, esperado: i128) {
    use std::process::Command;
    use std::time::{Duration, Instant};

    // En release la corrección por cuadrados puede no terminar. Aislar cada entrada
    // evita que un bloqueo impida comprobar las demás o duplique el resumen de libtest.
    assert!(esperado <= n / esperado && esperado + 1 > n / (esperado + 1));
    if std::env::var_os("BRONZEAGE_PRUEBA_RAIZ_HIJO").is_some() {
        assert_eq!(isqrt(std::hint::black_box(n)), esperado);
        return;
    }
    let mut hijo = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .stdout(std::process::Stdio::null())
        .env("BRONZEAGE_PRUEBA_RAIZ_HIJO", "1")
        .spawn()
        .unwrap();
    let inicio = Instant::now();
    loop {
        if let Some(estado) = hijo.try_wait().unwrap() {
            assert!(estado.success(), "isqrt({n}) falló: {estado}");
            return;
        }
        if inicio.elapsed() > Duration::from_secs(5) {
            hijo.kill().unwrap();
            hijo.wait().unwrap();
            panic!("isqrt({n}) no terminó en 5 s");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn base_02_la_distancia_no_cambia_de_signo_al_superar_i64() {
    let a = Punto::default();
    assert_eq!(a.dist(Punto::new(i64::MAX, 0)), i64::MAX);
    let b = Punto::new(i64::MIN, 0);
    assert_eq!(a.dist2(b), 1_i128 << 126);
    let d = a.dist(b);
    assert!(d >= 0, "distancia negativa: {d}");
}

#[test]
fn base_03_interpolar_extremos_con_resultado_representable() {
    assert_eq!(interpolar(vertice(-3, 0), vertice(2, 2), 1).x, -1);
    assert_eq!(
        interpolar(vertice(i64::MIN, 0), vertice(i64::MAX, 2), 1).x,
        -1
    );
}

#[test]
fn base_03_intervalo_largo_entre_instantes() {
    let r = Ritmo {
        por_minuto: 1,
        ..Ritmo::constante(0, i64::MIN)
    };
    assert_eq!(
        r.valor_en(0),
        ((1_i128 << 63) / i128::from(MS_POR_MINUTO)) as i64
    );
}

#[test]
fn base_04_reanclar_a_mitad_de_minuto_conserva_el_consumo() {
    let r = Ritmo {
        por_minuto: -1,
        ..Ritmo::constante(1, 0)
    };
    assert_eq!(r.valor_en(60_000), 0);
    let mitad = r.reanclado(30_000, -1);
    assert_eq!(mitad.valor_en(30_000), r.valor_en(30_000));
    assert_eq!(mitad.valor_en(60_000), r.valor_en(60_000));
}

#[test]
fn base_05_la_pared_no_anticipa_el_vencimiento() {
    let mut r = RelojMundo::nuevo(100, 50);
    r.fijar_factor(100, 1500);
    assert_eq!(r.pared_de(53), Some(102));
    let pared = r.pared_de(52).unwrap();
    assert!(r.mundo_en(pared - 1) < 52);
    assert!(
        r.mundo_en(pared) >= 52,
        "en pared {pared} el mundo sigue en {}",
        r.mundo_en(pared)
    );
}

#[test]
fn base_05_pausar_y_reanudar_conserva_el_resto_del_reloj() {
    let mut reloj = RelojMundo::nuevo(0, 0);
    reloj.fijar_factor(0, 500);
    let continuo = reloj.mundo_en(2);
    assert_eq!(continuo, 1);
    reloj.pausar(1);
    reloj.reanudar(101);
    assert_eq!(reloj.mundo_en(102), continuo);
}

#[test]
fn base_06_el_constructor_comprueba_el_orden_temporal() {
    let valido = Plan::nuevo(1, vec![vertice(0, 0), vertice(1, 1)]);
    assert_eq!(valido.fin(), Some(1));
    let intento = std::panic::catch_unwind(|| Plan::nuevo(1, vec![vertice(0, 1), vertice(1, 0)]));
    if let Ok(plan) = intento {
        assert!(
            plan.vertices.windows(2).all(|p| p[0].en <= p[1].en),
            "plan desordenado aceptado"
        );
    }
}

#[test]
fn base_07_la_posicion_coincide_con_el_tramo_al_partir() {
    let plan = Plan::nuevo(0, vec![vertice(0, 5), vertice(10, 5), vertice(20, 15)]);
    assert_eq!(plan.posicion_en(4), Some(Punto::default()));
    assert_eq!(plan.posicion_en(6), Some(Punto::new(11, 0)));
    let (a, b) = plan.tramo_en(5).unwrap();
    let ultimo = Punto::new(10, 0);
    assert_eq!(interpolar(a, b, 5), ultimo);
    assert_eq!(plan.posicion_en(5), Some(ultimo));
}

#[test]
fn base_08_el_techo_del_minimo_cabe_en_i64() {
    assert_eq!(entero(-1001), -2000);
    assert_eq!(entero_arriba(-1001), -1000);
    let esperado = (i64::MIN / 1000) * 1000;
    assert_eq!(entero_arriba(i64::MIN), esperado);
}

#[test]
fn base_09_reanudar_un_reloj_activo_no_retrocede() {
    let mut r = RelojMundo::nuevo(0, 100);
    r.pausar(10);
    r.reanudar(20);
    assert_eq!(r.mundo_en(25), 115);
    r.reanudar(25);
    assert_eq!(r.mundo_en(25), 115);
}

#[test]
fn base_10_no_inventa_un_vencimiento_fuera_del_rango() {
    let r = Ritmo {
        por_minuto: 1,
        ..Ritmo::constante(0, 0)
    };
    let ultimo = i64::MAX / MS_POR_MINUTO;
    assert_eq!(r.instante_de_valor(ultimo, 0), Some(ultimo * MS_POR_MINUTO));
    assert_eq!(r.instante_de_valor(ultimo + 1, 0), None);
}

#[test]
fn base_10_no_desborda_al_sumar_el_ancla() {
    let r = Ritmo {
        por_minuto: MS_POR_MINUTO,
        ..Ritmo::constante(0, i64::MAX - 1)
    };
    assert_eq!(r.instante_de_valor(1, r.t0), Some(i64::MAX));
    assert_eq!(r.instante_de_valor(2, r.t0), None);
}

#[test]
fn base_10_no_devuelve_una_pared_negativa_por_estrechamiento() {
    let mut reloj = RelojMundo::nuevo(0, 0);
    reloj.fijar_factor(0, 500);
    let ultimo = i64::MAX / 2;
    assert_eq!(reloj.pared_de(ultimo), Some(ultimo * 2));
    assert_eq!(reloj.pared_de(ultimo + 1), None);
}

#[test]
fn base_11_el_cruce_es_el_primer_milisegundo_en_ambos_sentidos() {
    for tasa in [-125_000_i64, -7000, 7000, 125_000] {
        let r = Ritmo {
            por_minuto: tasa,
            ..Ritmo::constante(0, 0)
        };
        for objetivo in 1..=12 {
            let alcanza = |t| r.valor_en(t) * tasa.signum() >= objetivo;
            let esperado = (0..=110).find(|&t| alcanza(t));
            assert_eq!(r.instante_de_valor(objetivo * tasa.signum(), 0), esperado);
        }
    }
}

#[test]
fn base_12_el_limite_cero_no_consume_azar_silenciosamente() {
    let mut rng = Rng::nuevo(42);
    assert_eq!(rng.por_debajo(1), 0);
    let antes = rng.estado();
    let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rng.por_debajo(0)));
    assert_eq!(
        (resultado.is_err(), rng.estado()),
        (true, antes),
        "límite vacío, resultado {resultado:?}"
    );
}

#[test]
fn base_13_secuencia_conocida_y_reanudacion_desde_foto() {
    let mut r = Rng::derivado(42, "movimiento");
    assert_eq!(r.estado(), 13_237_337_961_010_168_178);
    assert_eq!(r.siguiente(), 14_146_209_770_477_380_101);
    assert_eq!(r.siguiente(), 4_760_029_418_080_829_689);
    let mut copia = Rng::nuevo(r.estado());
    for esperado in [15_009_181_538_523_432_248, 9_868_396_920_580_492_377] {
        assert_eq!(r.siguiente(), esperado);
        assert_eq!(copia.siguiente(), esperado);
    }
}

#[test]
fn base_14_tramo_y_posicion_con_tiempos_distintos() {
    let p = Plan::nuevo(3, vec![vertice(0, 2), vertice(7, 5), vertice(-8, 10)]);
    for t in 2..10 {
        let (a, b) = p.tramo_en(t).unwrap();
        assert!(a.en <= t && t < b.en);
        assert_eq!(p.posicion_en(t), Some(interpolar(a, b, t)));
    }
    assert!(p.tramo_en(1).is_none() && p.tramo_en(10).is_none());
    assert_eq!(p.posicion_en(10), Some(vertice(-8, 10).p));
}

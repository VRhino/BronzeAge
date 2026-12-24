use super::*;

fn frontera(m: &M, invertir: bool) -> (Escenario, u64, Punto, i64, i64) {
    let mut n = Nucleo::nuevo(arranque(m, 7));
    let p = sitio_rico(&n, &m.0, 0, 1);
    let (q, medio, dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)]
        .into_iter()
        .find_map(|(dx, dy)| {
            (32000..49000).step_by(500).find_map(|k| {
                let sitio = |d| Punto::new(p.x + d * dx, p.y + d * dy);
                let q = sitio(2 * k);
                if !(k - 1..=k + 1).all(|d| m.0.transitable_en(sitio(d).x, sitio(d).y)) {
                    return None;
                }
                if !n
                    .viabilidad(q, 2)
                    .is_some_and(|v| v.motivo.is_none() && !v.condenada)
                {
                    return None;
                }
                m.1.ruta(p, sitio(k), &rutas::Opciones::de_columna())?;
                Some((q, sitio(k), dx, dy))
            })
        })
        .expect("dos plazas con frontera transitable");
    let (a, b) = if invertir {
        let b = fundar(&mut n, 0, "rival", 2, q);
        (fundar(&mut n, 0, "ana", 1, p), b)
    } else {
        let a = fundar(&mut n, 0, "ana", 1, p);
        (a, fundar(&mut n, 0, "rival", 2, q))
    };
    let mut e = Escenario { n, a, cuenta: 0 };
    for id in [a, b] {
        e.ok(
            "admin",
            Comando::AlternarAutoConstruccion {
                asentamiento: id,
                pausada: true,
            },
        );
        e.ok(
            "admin",
            Comando::FijarNivelAsentamiento {
                asentamiento: id,
                nivel: 2,
            },
        );
        while e.n.radio_zona(id).unwrap() < 50000 {
            let antes = e.n.radio_zona(id);
            e.ok("admin", Comando::AgrandarZona { asentamiento: id });
            assert!(e.n.radio_zona(id) > antes);
        }
        assert_eq!(e.n.radio_zona(id), Some(50000));
    }
    let linea = (0..1000)
        .map(|i| Punto::new(p.x + i * 100 * dx, p.y + i * 100 * dy))
        .find(|&q| e.n.faccion_del_suelo(&[q])[0] != Some(1))
        .expect("la tierra de la primera acaba antes de la segunda");
    assert!(linea.dist(medio) < p.dist(medio));
    (e, b, linea, dx, dy)
}

#[test]
#[ignore = "requiere el mundo acordado"]
fn ter_01_03_mismo_suelo_al_invertir_las_altas() {
    let m = mundo().expect("mundo acordado");
    let medir = |invertir| {
        let (e, b, p, dx, dy) = frontera(m, invertir);
        let suelo = e.n.faccion_del_suelo(&[
            Punto::new(p.x - 1000 * dx, p.y - 1000 * dy),
            p,
            Punto::new(p.x + 1000 * dx, p.y + 1000 * dy),
        ]);
        println!(
            "a={} b={b} centro={p:?} suelo={suelo:?} zonas={:?}",
            e.a,
            (e.n.en_zona(e.a, p), e.n.en_zona(b, p))
        );
        assert_eq!((suelo[0], suelo[2]), (Some(1), Some(2)));
        (p, suelo[1])
    };
    let primero = medir(false);
    let segundo = medir(true);
    assert_eq!(primero.0, segundo.0);
    assert_eq!(primero.1, segundo.1, "la línea no depende del orden de las altas");
}

#[test]
#[ignore = "requiere el mundo acordado"]
fn ter_03_marcha_y_repostaje_sobre_la_linea() {
    let m = mundo().expect("mundo acordado");
    let mut cambios = Vec::new();
    for invertir in [false, true] {
        let (mut e, b, p, dx, dy) = frontera(m, invertir);
        e.avanzar(4 * HORA);

        e.dar(e.a, Trigo, 5_000_000);
        let (h, milicia) = e.con_milicia("ana");
        let col = e
            .ok(
                "ana",
                Comando::SalirAlMundo {
                    asentamiento: e.a,
                    heroe: h,
                    escuadras: vec![milicia],
                    carga: vec![],
                },
            )
            .creadas[0];
        for lado in [0, 1000, -1000] {
            let destino = Punto::new(p.x + lado * dx, p.y + lado * dy);
            e.ok(
                "ana",
                Comando::MarcharA {
                    ejercito: col,
                    destino,
                },
            );
            let fin = e.ejercito(col).plan.fin().unwrap();
            e.n.avanzar_hasta(fin);
            assert_eq!(e.ejercito(col).posicion_en(fin), destino);
            let inicio = e.viveres(col);
            e.avanzar(3 * HORA);
            assert_eq!(
                (e.n.radio_zona(e.a), e.n.radio_zona(b)),
                (Some(50000), Some(50000))
            );
            let cambio = e.viveres(col) - inicio;
            println!(
                "lado={lado} suelo={:?} zonas={:?} cambio={cambio}",
                e.n.faccion_del_suelo(&[destino]),
                (e.n.en_zona(e.a, destino), e.n.en_zona(b, destino))
            );
            if lado == 0 {
                cambios.push(cambio);
            }
            if lado > 0 {
                assert!(cambio < -1000);
            }
            if lado < 0 {
                assert!(cambio > 0);
            }
        }
    }
    assert!(
        cambios.iter().all(|&c| c < -1000),
        "se repuso trigo en la frontera: {cambios:?}"
    );
}

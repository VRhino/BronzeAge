use asentamiento::datos::UNO;
use asentamiento::{Almacen, Recurso};
use base::{Instante, Mil, Punto, Rng};
use comercio::caravana::{transicion_valida, Animal, Carro, Caravana, EstadoCaravana, Llegada, TipoCarro};
use comercio::entrega::{entregar, DatosEntrega};
use comercio::precio::{ContextoComision, TablaPrecios};
use comercio::viaje::{plan_uniforme, Peaje};
use comercio::Reglas;
use Recurso::*;

const MIN: i64 = 60_000;
const A: u32 = 10;
const B: u32 = 20;
const CIUDAD: u32 = 30;

fn p(x: i64, y: i64) -> Punto {
    Punto::new(x * 1000, y * 1000)
}

fn pos(id: u32) -> Punto {
    match id {
        A => p(0, 0),
        B => p(100, 0),
        _ => p(50, 0),
    }
}

fn buey(id: u64, origen: u32) -> Caravana {
    let mut c = Caravana::nueva(id, origen, pos(origen));
    c.carros = vec![Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }];
    c
}

fn almacen(items: &[(Recurso, Mil)]) -> Almacen {
    let mut a = Almacen::nuevo(10_000_000);
    for &(r, n) in items {
        a.poner(r, n);
    }
    a
}

fn mundo(r: Recurso, almacenes: &[&Almacen], caravanas: &[&Caravana]) -> Mil {
    almacenes.iter().map(|a| a.cantidad(r)).sum::<Mil>() + caravanas.iter().map(|c| c.contenido.get(&r).copied().unwrap_or(0)).sum::<Mil>()
}

#[test]
fn caso_limite_llevar_la_carga_al_propio_origen_no_acuna() {
    let r = Reglas::cargar();
    let mut alm = almacen(&[]);
    let precios = TablaPrecios::de(&r.precio, [&alm]);
    let lleva = [(Cobre, 100_000)].into_iter().collect();
    let d = DatosEntrega {
        comision: ContextoComision { misma_faccion: true, factor_comision_externa: UNO, distancia_recta: 0 },
        reputacion_origen: 0,
        oro_origen: 0,
        precios: &precios,
        acunable: &lleva,
    };
    let e = entregar(&r, &lleva, &mut alm, None, &d);
    assert_eq!((e.comision, alm.cantidad(Oro)), (0, 0));
}

fn recorrido_aleatorio(semilla: u64) -> (Vec<EstadoCaravana>, Almacen, Caravana) {
    let r = Reglas::cargar();
    let mut rng = Rng::nuevo(semilla);
    let mut alm = almacen(&[(Madera, 2_000_000), (Oro, 500_000)]);
    let mut c = buey(1, A);
    let mut historia = vec![c.estado];
    let mut ahora: Instante = 0;
    let ruta = vec![pos(A), pos(B)];
    for _ in 0..400 {
        ahora += rng.por_debajo(5 * MIN as u64 + 1) as i64;
        let antes = c.estado;
        let total_antes = alm.cantidad(Madera) + c.contenido.get(&Madera).copied().unwrap_or(0);
        match rng.por_debajo(9) {
            0 => {
                let lanz = comercio::caravana::Lanzamiento {
                    destino: B,
                    carga: [(Madera, 1_000 * (1 + rng.por_debajo(450) as i64))].into_iter().collect(),
                    escolta_nueva: vec![],
                    cupo_escolta: 100,
                    salir_en: (rng.por_debajo(2) == 0).then(|| ahora + 1 + rng.por_debajo(60 * MIN as u64) as i64),
                    factor_capacidad: UNO,
                    ruta: Some(ruta.clone()),
                    peajes: vec![Peaje { ciudad: CIUDAD, progreso: 500_000 }],
                };
                if let Ok(prep) = c.preparar(&r.flota, lanz, &mut alm, ahora) {
                    if prep.estado == EstadoCaravana::EnTransito {
                        c.poner_plan(plan_uniforme(&ruta, ahora, c.velocidad(&r.flota), 1).unwrap()).unwrap();
                    }
                }
            }
            1 => {
                c.cancelar(&mut alm).ok();
            }
            2 => {
                if let Some(t) = c.prepara_hasta {
                    let plan = plan_uniforme(&ruta, t, c.velocidad(&r.flota), 1).unwrap();
                    c.salir(ahora.max(t), plan).ok();
                    ahora = ahora.max(t);
                }
            }
            3 => {
                if let Some(t) = c.llegada_en() {
                    ahora = ahora.max(t);
                    if let Ok(Llegada::Casa { contenido, .. }) = c.llegar(ahora) {
                        for (rec, n) in contenido {
                            alm.agregar(rec, n);
                        }
                    } else if c.estado == EstadoCaravana::Retornando {
                    }
                }
            }
            4 => {
                drop(c.cobrar_peajes(ahora, r.peaje, &TablaPrecios::de(&r.precio, [&alm]), &mut 0));
            }
            5 => {
                c.adjuntar().ok();
            }
            6 => {
                c.aparcar(CIUDAD, pos(CIUDAD)).ok();
            }
            7 => {
                c.entrar_en_batalla().ok();
            }
            _ => {
                c.salir_de_batalla().ok();
            }
        }
        let despues = c.estado;
        assert!(antes == despues || transicion_valida(antes, despues), "{antes:?} → {despues:?} no es una transición válida");
        let total_despues = alm.cantidad(Madera) + c.contenido.get(&Madera).copied().unwrap_or(0);
        assert!(total_despues <= total_antes, "ninguna operación crea mercancía de la nada");
        assert!(c.contenido.values().all(|&n| n > 0), "el contenido no guarda ceros");
        if c.estado == EstadoCaravana::Preparando {
            assert!(c.prepara_hasta.is_some());
        } else {
            assert!(c.prepara_hasta.is_none());
        }
        if historia.last() != Some(&c.estado) {
            historia.push(c.estado);
        }
    }
    (historia, alm, c)
}

#[test]
fn las_transiciones_de_una_caravana_siempre_son_validas_y_deterministas() {
    for semilla in 0..40 {
        let (h1, a1, c1) = recorrido_aleatorio(semilla);
        let (h2, a2, c2) = recorrido_aleatorio(semilla);
        assert_eq!((&h1, &a1, &c1), (&h2, &a2, &c2), "semilla {semilla}");
        assert!(h1.windows(2).all(|w| transicion_valida(w[0], w[1])));
    }
    let vistos: std::collections::BTreeSet<String> = (0..40).flat_map(|s| recorrido_aleatorio(s).0).map(|e| format!("{e:?}")).collect();
    assert!(vistos.len() >= 5, "estados alcanzados: {vistos:?}");
}

fn pedido_de_trigo(n: Mil) -> comercio::caravana::Lanzamiento {
    comercio::caravana::Lanzamiento {
        destino: B,
        carga: [(Trigo, n)].into_iter().collect(),
        escolta_nueva: vec![],
        cupo_escolta: 100,
        salir_en: None,
        factor_capacidad: UNO,
        ruta: Some(vec![pos(A), pos(B)]),
        peajes: vec![],
    }
}

#[test]
fn com_01_02_carro_vacio_conserva_el_trigo() {
    let r = Reglas::cargar();
    {
        let mut a = almacen(&[(Trigo, 30_000)]);
        let mut b = almacen(&[]);
        let mut c = buey(1, A);
        let ruta = [pos(A), pos(B)];
        let prep = c.preparar(&r.flota, pedido_de_trigo(10_000), &mut a, 0).unwrap();
        let plan = plan_uniforme(&ruta, prep.sale_en, c.velocidad(&r.flota), 1).unwrap();
        c.salir(prep.sale_en, plan).unwrap();
        assert_eq!(c.contenido[&Trigo], 10_000);
        assert_eq!(mundo(Trigo, &[&a, &b], &[&c]), 30_000);
        let Llegada::Entrega { contenido, destino, .. } = c.llegar(c.llegada_en().unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(destino, B);
        assert_eq!(b.agregar(Trigo, contenido[&Trigo]), 10_000);
        assert_eq!(mundo(Trigo, &[&a, &b], &[&c]), 30_000);
    }
}

#[test]
fn com_07_cancelar_con_hueco_parcial_y_repetir() {
    let r = Reglas::cargar();
    let mut a = Almacen::nuevo(30_000);
    a.poner(Trigo, 30_000);
    let mut c = buey(1, A);
    c.preparar(&r.flota, pedido_de_trigo(10_000), &mut a, 0).unwrap();
    assert_eq!(a.agregar(Trigo, 7_000), 7_000);
    c.cancelar(&mut a).unwrap();
    assert_eq!(a.cantidad(Trigo), 30_000);
    assert_eq!(c.contenido.get(&Trigo), Some(&7_000));
    assert_eq!(c.estado, EstadoCaravana::Disponible);
    assert!(c.cancelar(&mut a).is_err());
    assert_eq!(a.cantidad(Trigo), 30_000);
}

#[test]
fn com_01_02_una_caravana_con_resto_no_se_prepara() {
    let r = Reglas::cargar();
    let mut a = almacen(&[(Trigo, 20_000)]);
    let mut c = buey(1, A);
    c.contenido.insert(Cobre, 3_000);
    assert!(c.preparar(&r.flota, pedido_de_trigo(10_000), &mut a, 0).is_err());
    assert_eq!((a.cantidad(Trigo), c.carga_total()), (20_000, 3_000));
}

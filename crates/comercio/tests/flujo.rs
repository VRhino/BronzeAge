//! Pruebas de extremo a extremo de las reglas puras del comercio: un trueque entero (proponer → aceptar → reparto → viaje con peaje →
//! entrega → abono → cierre), los invariantes de §14 (conservación de recursos y de oro, estados válidos), el determinismo y los casos
//! límite de §15. El núcleo (fase 3B) hará lo mismo con eventos reales; aquí se ejecuta a mano, en el orden que él seguirá.

use asentamiento::datos::UNO;
use asentamiento::{Almacen, Recurso};
use base::{Instante, Mil, Punto, Rng};
use comercio::caravana::{candidatas_de_reparto, transicion_valida, Animal, Carro, Caravana, EstadoCaravana, Llegada, TipoCarro};
use comercio::entrega::{entregar, DatosEntrega};
use comercio::precio::{ContextoComision, TablaPrecios};
use comercio::reparto::{asignar_origen, lados_pendientes, origenes, EntornoReparto};
use comercio::reputacion::Reputacion;
use comercio::trueque::{AcuerdoTrueque, EstadoTrueque, Vencimiento};
use comercio::viaje::{longitud_ruta, peajes_de_paradas, plan_uniforme, Peaje};
use comercio::{Carga, Lado, Reglas};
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

/// Todo lo que hay de un recurso en el mundo del test: tres almacenes y lo que va en las caravanas.
fn mundo(r: Recurso, almacenes: &[&Almacen], caravanas: &[&Caravana]) -> Mil {
    almacenes.iter().map(|a| a.cantidad(r)).sum::<Mil>() + caravanas.iter().map(|c| c.contenido.get(&r).copied().unwrap_or(0)).sum::<Mil>()
}

struct Resultado {
    a: Almacen,
    b: Almacen,
    ciudad: Almacen,
    acuerdo: AcuerdoTrueque,
    comisiones: Mil,
    viajes: usize,
    cierres: usize,
}

/// Un trueque entre dos Facciones (1 y 2) con una ciudad ajena (3) cruzada a mitad de camino en el viaje de A hacia B. Como el peaje se
/// lleva el 2 % de lo que va de A a B, la línea de A queda corta y hace falta otro viaje (§4.4): se reparte, se viaja y se abona hasta que
/// se salda, con las mismas dos caravanas (se reutilizan, no se reconstruyen).
fn trueque_completo() -> Resultado {
    trueque(true)
}

/// El mismo trueque; `con_peaje` dice si el viaje de A hacia B cruza la ciudad ajena.
fn trueque(con_peaje: bool) -> Resultado {
    let r = Reglas::cargar();
    let mut alm_a = almacen(&[(Madera, 300_000)]);
    let mut alm_b = almacen(&[(Cobre, 100_000)]);
    let mut ciudad = almacen(&[]);
    let mut acuerdo = AcuerdoTrueque::proponer(&r.trueque, 1, A, B, &[(Madera, 100_000)], &[(Cobre, 30_000)], 0, true).unwrap();
    let mut ahora = 10 * MIN;
    acuerdo.aceptar(&r.trueque, ahora, true).unwrap();
    let facciones = (1, 2);
    let mut caravanas = vec![buey(1, A), buey(2, B)];
    let (mut comisiones, mut viajes, mut cierres) = (0, 0, 0);
    let distancia = |a: u32, b: u32| pos(a).dist(pos(b));

    while acuerdo.estado == EstadoTrueque::Activo && viajes < 10 {
        // Reparto: qué asigno ahora.
        let existe = |_| true;
        let en_ruta = |_, _: Lado| false;
        let e = EntornoReparto { ahora, distancia: &distancia, existe: &existe, en_ruta: &en_ruta };
        let pendientes = lados_pendientes(&r.asignacion, std::slice::from_ref(&acuerdo), &e);
        let mut salidas = Vec::new();
        for origen in origenes(&pendientes) {
            let alm = if origen == A { &mut alm_a } else { &mut alm_b };
            let cands = candidatas_de_reparto(&caravanas, &r.flota, origen, UNO);
            let mut trazar = |o: u32, _d: u32| {
                let ruta = if o == A { vec![pos(A), pos(CIUDAD), pos(B)] } else { vec![pos(B), pos(A)] };
                let peajes = if o == A && con_peaje { peajes_de_paradas(&[(CIUDAD, longitud_ruta(&ruta[..2]))], longitud_ruta(&ruta)) } else { vec![] };
                Some((ruta, peajes))
            };
            salidas.extend(asignar_origen(origen, &pendientes, &cands, alm, &mut trazar));
        }
        assert!(!salidas.is_empty(), "mientras quede algo pendiente y haya caravanas libres, el reparto envía");
        for s in salidas {
            let (ruta, peajes) = s.trazado;
            let c = caravanas.iter_mut().find(|c| c.id == s.caravana).unwrap();
            let plan = plan_uniforme(&ruta, ahora, c.velocidad(&r.flota), 1).unwrap();
            c.salir_por_reparto(s.destino, s.carga, s.acuerdo, s.lado, ruta, peajes, plan).unwrap();
            viajes += 1;
        }
        // Conservación: lo que salió de los almacenes va en las caravanas.
        let (c0, c1) = (&caravanas[0], &caravanas[1]);
        assert_eq!(mundo(Madera, &[&alm_a, &alm_b, &ciudad], &[c0, c1]), 300_000);
        assert_eq!(mundo(Cobre, &[&alm_a, &alm_b, &ciudad], &[c0, c1]), 100_000);

        // Peajes y llegadas, en orden de instante.
        let tasa = r.peaje;
        let precios_peaje = TablaPrecios::de(&r.precio, [&alm_a, &alm_b, &ciudad]);
        for c in caravanas.iter_mut().filter(|c| c.estado == EstadoCaravana::EnTransito) {
            let t = c.proximo_peaje();
            for cobro in t.map(|t| c.cobrar_peajes(t, tasa, &precios_peaje, &mut 0)).unwrap_or_default() {
                assert_eq!(cobro.ciudad, CIUDAD);
                for (rec, n) in cobro.cobrado {
                    ciudad.agregar(rec, n);
                }
            }
        }
        let precios = TablaPrecios::de(&r.precio, [&alm_a, &alm_b, &ciudad]);
        let mut orden: Vec<usize> = (0..caravanas.len()).filter(|&i| caravanas[i].estado == EstadoCaravana::EnTransito).collect();
        orden.sort_by_key(|&i| caravanas[i].llegada_en());
        for i in orden {
            let fin = caravanas[i].llegada_en().unwrap();
            ahora = ahora.max(fin);
            let Llegada::Entrega { destino, contenido, origen_acuerdo } = caravanas[i].llegar(fin).unwrap() else { panic!() };
            let (_, lado) = origen_acuerdo.unwrap();
            let (origen, dest) = if destino == B { (&mut alm_a, &mut alm_b) } else { (&mut alm_b, &mut alm_a) };
            let d = DatosEntrega {
                comision: ContextoComision { misma_faccion: false, factor_comision_externa: UNO, distancia_recta: pos(A).dist(pos(B)) },
                reputacion_origen: 0,
                oro_origen: origen.cantidad(Oro),
                precios: &precios,
                acunable: &contenido,
            };
            let e = entregar(&r, &contenido, dest, None, &d);
            comisiones += e.comision;
            if let Some(c) = acuerdo.abonar(lado, &contenido, facciones) {
                assert!(c.entre_facciones);
                cierres += 1;
            }
        }
        // Las caravanas vuelven a casa por la ruta de ida y quedan libres para el siguiente envío.
        for c in caravanas.iter_mut().filter(|c| c.estado == EstadoCaravana::Retornando) {
            let fin = c.llegada_en().unwrap();
            ahora = ahora.max(fin);
            let Llegada::Casa { contenido, .. } = c.llegar(fin).unwrap() else { panic!() };
            assert!(contenido.is_empty(), "el regreso va vacío");
            assert_eq!(c.estado, EstadoCaravana::Disponible);
        }
    }
    Resultado { a: alm_a, b: alm_b, ciudad, acuerdo, comisiones, viajes, cierres }
}

#[test]
fn un_trueque_entero_entre_facciones_se_cumple_y_conserva_los_recursos() {
    let r = trueque(false);
    assert_eq!(r.acuerdo.estado, EstadoTrueque::Cumplido);
    assert_eq!(r.cierres, 1, "el cierre y su recompensa salen una sola vez");
    assert_eq!(r.viajes, 2, "sin peaje, un viaje por lado");
    assert_eq!(r.acuerdo.pendiente(Lado::A), vec![]);
    assert_eq!((r.a.cantidad(Cobre), r.b.cantidad(Madera)), (30_000, 100_000), "todo llegó entero");
    assert_eq!(r.a.cantidad(Madera) + r.b.cantidad(Madera) + r.ciudad.cantidad(Madera), 300_000);
    assert_eq!(r.a.cantidad(Cobre) + r.b.cantidad(Cobre), 100_000);
    // El oro del mundo es exactamente lo acuñado en comisiones.
    assert_eq!(r.a.cantidad(Oro) + r.b.cantidad(Oro) + r.ciudad.cantidad(Oro), r.comisiones);
    assert!(r.comisiones > 0);
}

#[test]
fn con_un_peaje_en_el_camino_la_ultima_unidad_llega_porque_el_peaje_nunca_deja_la_carga_en_cero() {
    // EE-4 + EE-6 y la decisión del autor del 2026-10-24: el peaje cobra como mínimo una unidad, pero nunca deja la carga en cero, y ya no se salda una
    // línea a la que falta menos de una. Ida 1: A→B 100 (peaje 2) y B→A 30; ida 2: A→B 2 (peaje 1, llega 1); ida 3: A→B 1, que pasa sin pagar y
    // salda la línea. Tres viajes de A y uno de B; la ciudad se queda 3. Nada se pierde: lo que no está en A ni en B está en la ciudad.
    let r = trueque_completo();
    assert_eq!((r.acuerdo.estado, r.viajes, r.cierres), (EstadoTrueque::Cumplido, 4, 1));
    assert_eq!(r.acuerdo.pendiente(Lado::A), vec![]);
    assert_eq!((r.b.cantidad(Madera), r.ciudad.cantidad(Madera)), (100_000, 3_000));
    assert_eq!(r.a.cantidad(Madera) + r.b.cantidad(Madera) + r.ciudad.cantidad(Madera), 300_000);
    assert_eq!(r.a.cantidad(Oro) + r.b.cantidad(Oro) + r.ciudad.cantidad(Oro), r.comisiones);
}

#[test]
fn el_mismo_trueque_dos_veces_da_exactamente_lo_mismo() {
    let (x, y) = (trueque_completo(), trueque_completo());
    assert_eq!((x.a, x.b, x.ciudad, x.acuerdo, x.comisiones, x.viajes), (y.a, y.b, y.ciudad, y.acuerdo, y.comisiones, y.viajes));
}

#[test]
fn con_el_peaje_la_linea_queda_corta_y_el_trueque_no_se_salda() {
    // Si el peaje se lleva un 2 %, la línea de 100 de madera solo recibe 98: hace falta otro viaje (§4.4).
    let r = Reglas::cargar();
    let mut a = AcuerdoTrueque::proponer(&r.trueque, 1, A, B, &[(Madera, 100_000)], &[(Cobre, 30_000)], 0, true).unwrap();
    a.aceptar(&r.trueque, 0, true).unwrap();
    let llevaba: Carga = [(Madera, 98_000)].into_iter().collect();
    assert!(a.abonar(Lado::A, &llevaba, (1, 2)).is_none());
    let cobre: Carga = [(Cobre, 30_000)].into_iter().collect();
    assert!(a.abonar(Lado::B, &cobre, (1, 2)).is_none());
    assert_eq!(a.pendiente(Lado::A), vec![(Madera, 2_000)], "queda un 2 % por enviar");
    assert_eq!(a.estado, EstadoTrueque::Activo);
}

#[test]
fn caso_limite_un_casco_vacio_o_sin_animal_no_bloquea_el_reparto() {
    let r = Reglas::cargar();
    let casco = Caravana::nueva(1, A, pos(A));
    let sin_animal = {
        let mut c = Caravana::nueva(2, A, pos(A));
        c.carros = vec![Carro { tipo: TipoCarro::Basico, animal: None }];
        c
    };
    let buena = buey(3, A);
    let caravanas = [casco, sin_animal, buena];
    let c = candidatas_de_reparto(&caravanas, &r.flota, A, UNO);
    assert_eq!(c.iter().map(|x| x.caravana).collect::<Vec<_>>(), vec![3], "el casco vacío y el carro sin animal no ocupan el turno");
}

#[test]
fn caso_limite_un_destino_inalcanzable_no_gasta_la_caravana() {
    let r = Reglas::cargar();
    let mut acuerdo = AcuerdoTrueque::proponer(&r.trueque, 1, A, B, &[(Madera, 100_000)], &[(Cobre, 1_000)], 0, true).unwrap();
    acuerdo.aceptar(&r.trueque, 0, true).unwrap();
    let (d, ex, er) = (|_, _| 1_000, |_| true, |_, _: Lado| false);
    let e = EntornoReparto { ahora: 0, distancia: &d, existe: &ex, en_ruta: &er };
    let pendientes = lados_pendientes(&r.asignacion, &[acuerdo], &e);
    let mut alm = almacen(&[(Madera, 500_000)]);
    let caravanas = [buey(1, A)];
    let cands = candidatas_de_reparto(&caravanas, &r.flota, A, UNO);
    let salidas: Vec<comercio::reparto::Asignacion<()>> = asignar_origen(A, &pendientes, &cands, &mut alm, &mut |_, _| None);
    assert!(salidas.is_empty());
    assert_eq!(alm.cantidad(Madera), 500_000, "la carga se queda en el almacén");
}

#[test]
fn caso_limite_un_expirado_que_se_salda_pasa_a_cumplido_y_reparte_la_recompensa() {
    let r = Reglas::cargar();
    let mut a = AcuerdoTrueque::proponer(&r.trueque, 1, A, B, &[(Madera, 100_000)], &[(Cobre, 30_000)], 0, true).unwrap();
    a.aceptar(&r.trueque, 0, true).unwrap();
    let Some(Vencimiento::Incumplido { reputacion }) = a.vencer(a.expira_en, (1, 2)) else { panic!() };
    assert_eq!(reputacion.len(), 2, "los dos lados deben todo");
    let mut rep = Reputacion::nueva(0);
    for (_, s) in &reputacion {
        rep.aplicar(&r.reputacion, 0, *s);
    }
    assert_eq!(rep.valor_en(0), -16_000_000, "−8 −8 sobre la misma cuenta de prueba");
    // Llegan tarde las dos cargas: se salda, pasa a cumplido y reparte el bonus aunque ya se hubiera penalizado.
    a.abonar(Lado::A, &[(Madera, 100_000)].into_iter().collect(), (1, 2));
    let cierre = a.abonar(Lado::B, &[(Cobre, 30_000)].into_iter().collect(), (1, 2)).unwrap();
    assert!(cierre.tras_vencer);
    assert_eq!(a.estado, EstadoTrueque::Cumplido);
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

/// Invariante de §14: una caravana sometida a operaciones al azar solo hace transiciones permitidas, nunca pierde ni crea carga fuera de
/// las vías previstas y el resultado es el mismo con la misma semilla.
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
                let _ = c.cancelar(&mut alm);
            }
            2 => {
                if let Some(t) = c.prepara_hasta {
                    let plan = plan_uniforme(&ruta, t, c.velocidad(&r.flota), 1).unwrap();
                    let _ = c.salir(ahora.max(t), plan);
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
                        // era una entrega: el contenido salió y se da por entregado (fuera del almacén del test)
                    }
                }
            }
            4 => {
                let _ = c.cobrar_peajes(ahora, r.peaje, &TablaPrecios::de(&r.precio, [&alm]), &mut 0);
            }
            5 => {
                let _ = c.adjuntar();
            }
            6 => {
                let _ = c.aparcar(CIUDAD, pos(CIUDAD));
            }
            7 => {
                let _ = c.entrar_en_batalla();
            }
            _ => {
                let _ = c.salir_de_batalla();
            }
        }
        let despues = c.estado;
        assert!(antes == despues || transicion_valida(antes, despues), "{antes:?} → {despues:?} no es una transición válida");
        // La carga que se pierde solo puede ser la que se entregó/cobró; el almacén más la caravana nunca crean madera.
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
    // El recorrido aleatorio llega a usar la mayoría de los estados.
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

fn lado_de_trigo() -> comercio::reparto::LadoPendiente {
    comercio::reparto::LadoPendiente {
        acuerdo: 1,
        lado: Lado::A,
        origen: A,
        destino: B,
        lineas: vec![(Trigo, 10_000)],
        score: 1,
    }
}

#[test]
fn com_01_02_carro_vacio_conserva_el_trigo_por_ambas_vias() {
    let r = Reglas::cargar();
    for manual in [true, false] {
        let mut a = almacen(&[(Trigo, 30_000)]);
        let mut b = almacen(&[]);
        let mut c = buey(1, A);
        let ruta = [pos(A), pos(B)];
        if manual {
            let prep = c.preparar(&r.flota, pedido_de_trigo(10_000), &mut a, 0).unwrap();
            let plan = plan_uniforme(&ruta, prep.sale_en, c.velocidad(&r.flota), 1).unwrap();
            c.salir(prep.sale_en, plan).unwrap();
        } else {
            let candidatas = candidatas_de_reparto(std::slice::from_ref(&c), &r.flota, A, UNO);
            let s = asignar_origen(A, &[lado_de_trigo()], &candidatas, &mut a, &mut |_, _| Some(ruta.to_vec()))
                .pop()
                .unwrap();
            let plan = plan_uniforme(&s.trazado, 0, c.velocidad(&r.flota), 1).unwrap();
            c.salir_por_reparto(s.destino, s.carga, s.acuerdo, s.lado, s.trazado, vec![], plan)
                .unwrap();
        }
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
fn com_06_sin_ruta_no_se_retira_stock_en_ninguna_via() {
    let r = Reglas::cargar();
    let mut a = almacen(&[(Trigo, 30_000)]);
    let antes = a.clone();
    let mut c = buey(1, A);
    let mut p = pedido_de_trigo(10_000);
    p.ruta = None;
    assert!(c.preparar(&r.flota, p, &mut a, 0).is_err());
    assert_eq!(a, antes);
    assert_eq!(c, buey(1, A));
    let candidatas = candidatas_de_reparto(&[c], &r.flota, A, UNO);
    assert!(asignar_origen(A, &[lado_de_trigo()], &candidatas, &mut a, &mut |_, _| None::<()>).is_empty());
    assert_eq!(a, antes);
}

#[test]
fn com_06_una_candidata_obsoleta_deja_el_lote_fuera_del_almacen_al_fallar_la_salida() {
    // Se fuerza el cambio de estado entre las dos llamadas. No simula concurrencia del núcleo.
    let r = Reglas::cargar();
    let mut a = almacen(&[(Trigo, 30_000)]);
    let mut c = buey(1, A);
    let candidatas = candidatas_de_reparto(std::slice::from_ref(&c), &r.flota, A, UNO);
    let s = asignar_origen(A, &[lado_de_trigo()], &candidatas, &mut a, &mut |_, _| Some(vec![pos(A), pos(B)]))
        .pop()
        .unwrap();
    c.adjuntar().unwrap();
    let plan = plan_uniforme(&s.trazado, 0, c.velocidad(&r.flota), 1).unwrap();
    assert!(c
        .salir_por_reparto(s.destino, s.carga, s.acuerdo, s.lado, s.trazado, vec![], plan)
        .is_err());
    assert_eq!(mundo(Trigo, &[&a], &[&c]), 20_000);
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
    assert!(c.contenido.is_empty());
    assert_eq!(c.estado, EstadoCaravana::Disponible);
    assert!(c.cancelar(&mut a).is_err());
    assert_eq!(a.cantidad(Trigo), 30_000);
}

#[test]
fn com_08_09_el_exceso_de_trigo_no_sustituye_al_cobre_y_el_cierre_tardio_es_unico() {
    let r = Reglas::cargar();
    let mut a = AcuerdoTrueque::proponer(&r.trueque, 1, A, B, &[(Trigo, 90_000), (Cobre, 10_000)], &[(Piedra, 20_000)], 0, true).unwrap();
    a.aceptar(&r.trueque, 0, true).unwrap();
    let abonar = |a: &mut AcuerdoTrueque, l, r, n| a.abonar(l, &[(r, n)].into_iter().collect(), (1, 2));
    assert!(abonar(&mut a, Lado::A, Trigo, 100_000).is_none());
    assert_eq!(a.fraccion_incumplida(Lado::A), 100_000);
    assert!(abonar(&mut a, Lado::B, Piedra, 20_000).is_none());
    assert!(a.vencer(a.expira_en, (1, 2)).is_some());
    assert!(abonar(&mut a, Lado::A, Cobre, 10_000).unwrap().tras_vencer);
    let cerrado = a.clone();
    assert!(abonar(&mut a, Lado::A, Cobre, 10_000).is_none());
    assert_eq!(a, cerrado);
}

#[test]
fn com_11_el_orden_de_flota_desempata_sin_duplicar_el_lote() {
    let r = Reglas::cargar();
    for ids in [[2, 1], [1, 2]] {
        let mut a = almacen(&[(Trigo, 30_000)]);
        let cs = candidatas_de_reparto(&ids.map(|id| buey(id, A)), &r.flota, A, UNO);
        let lotes = asignar_origen(A, &[lado_de_trigo()], &cs, &mut a, &mut |_, _| Some(()));
        assert_eq!(lotes.len(), 1);
        assert_eq!(lotes[0].caravana, ids[0]);
        assert_eq!(lotes[0].carga[&Trigo] + a.cantidad(Trigo), 30_000);
    }
}

#[test]
fn com_12_13_batalla_no_se_reabre_y_la_perdida_del_carro_se_contabiliza() {
    let r = Reglas::cargar();
    let mut c = buey(1, A);
    c.adjuntar().unwrap();
    c.contenido.insert(Cobre, 30_000);
    c.entrar_en_batalla().unwrap();
    let antes = c.clone();
    assert!(c.entrar_en_batalla().is_err());
    assert_eq!(c, antes);
    let baja = c.aplicar_perdida_de_carros(&r.flota, &[0]).unwrap();
    assert!(baja.destruida);
    assert_eq!(baja.carga_perdida[&Cobre], 30_000);
    assert!(c.contenido.is_empty());
}

fn mostrador_de_prueba() -> comercio::mostrador::ContextoMostrador {
    comercio::mostrador::ContextoMostrador {
        ahora: 1,
        es_lider: true,
        en_puerta: true,
        mercado_activo: true,
        misma_faccion: true,
        factor_comision_externa: UNO,
    }
}

#[test]
fn com_03_el_oro_redondeado_no_sobrepasa_el_espacio_del_carro() {
    use comercio::{
        mostrador::{comerciar, Carro as Saldos, ErrorMostrador},
        orden_mercado::{OrdenMercado, TipoOrden},
    };
    let r = Reglas::cargar();
    for tipo in [TipoOrden::Compra, TipoOrden::Venta] {
        for precio in [100_000, 500_000, 970_000, 1_000_000, 1_031_000, 1_500_000, 3_000_000] {
            for espacio in [0, 1, 499, 999, 1_000, 1_001, 2_000, 9_000] {
                for oro_ocupa in [true, false] {
                    let mut o =
                        OrdenMercado::colocar(&r.mercado, 1, A, tipo, Madera, 20_000, Some(precio), 0, 0, true, true, 100_000, 100_000).unwrap();
                    let mut plaza = almacen(&[]);
                    let carro = Saldos {
                        oro: 100_000,
                        oro_ocupa,
                        recurso: 20_000,
                        espacio,
                    };
                    let antes = o.clone();
                    match comerciar(&r, &mut o, A, &mut plaza, &carro, 20_000, &mostrador_de_prueba()) {
                        Ok(s) => {
                            let uso = s.delta_carro_recurso + if oro_ocupa { s.delta_carro_oro } else { 0 };
                            assert!(uso <= espacio, "{tipo:?}, precio {precio}, espacio {espacio}, {s:?}");
                            assert_eq!(s.oro_movido % 1000, 0);
                            assert_eq!(s.cantidad % 1000, 0);
                        }
                        Err(ErrorMostrador::NadaQueServir) => {
                            assert_eq!(o, antes);
                            assert_eq!(plaza, almacen(&[]));
                        }
                        Err(e) => panic!("{e:?}"),
                    }
                }
            }
        }
    }
}

#[test]
fn com_10_comprar_por_unidades_agota_el_oro_antes_de_servir_toda_la_orden() {
    use comercio::{
        mostrador::{comerciar, Carro as Saldos},
        orden_mercado::{EstadoOrden, OrdenMercado, TipoOrden},
    };
    let r = Reglas::cargar();
    let mut o = OrdenMercado::colocar(
        &r.mercado,
        1,
        A,
        TipoOrden::Compra,
        Madera,
        3000,
        Some(500_000),
        0,
        0,
        true,
        true,
        100_000,
        100_000,
    )
    .unwrap();
    let mut plaza = almacen(&[]);
    let mut carro = Saldos {
        oro: 0,
        oro_ocupa: true,
        recurso: 3000,
        espacio: 0,
    };
    assert_eq!(o.apartado, 2000);
    for _ in 0..2 {
        let s = comerciar(&r, &mut o, A, &mut plaza, &carro, 1000, &mostrador_de_prueba()).unwrap();
        carro.recurso += s.delta_carro_recurso;
        carro.oro += s.delta_carro_oro;
    }
    assert_eq!((carro.oro, plaza.cantidad(Madera), o.apartado), (2000, 2000, 0));
    assert_eq!((o.estado, o.pendiente()), (EstadoOrden::Cumplida, 1000));
}

#[test]
fn com_01_02_tres_de_cobre_con_trigo_y_cancelacion() {
    let r = Reglas::cargar();
    let mut fallos = vec![];
    for manual in [true, false] {
        let mut a = Almacen::nuevo(100_000);
        a.poner(Cobre, 100_000);
        a.poner(Trigo, 20_000);
        let b = almacen(&[]);
        let mut c = buey(1, A);
        c.contenido.insert(Cobre, 3_000);
        let saldos = |a: &Almacen, c: &Caravana| [Cobre, Trigo].map(|rec| {
            (a.cantidad(rec), c.contenido.get(&rec).copied().unwrap_or(0), b.cantidad(rec))
        });
        let antes = saldos(&a, &c);
        if manual {
            if c.preparar(&r.flota, pedido_de_trigo(10_000), &mut a, 0).is_ok() {
                eprintln!("manual en preparación {:?}", saldos(&a, &c));
                c.cancelar(&mut a).unwrap();
            }
        } else {
            let cs = candidatas_de_reparto(std::slice::from_ref(&c), &r.flota, A, UNO);
            for s in asignar_origen(A, &[lado_de_trigo()], &cs, &mut a, &mut |_, _| Some(vec![pos(A), pos(B)])) {
                let plan = plan_uniforme(&s.trazado, 0, c.velocidad(&r.flota), 1).unwrap();
                c.salir_por_reparto(s.destino, s.carga, s.acuerdo, s.lado, s.trazado, vec![], plan).unwrap();
                let en_ruta = c.clone();
                assert!(c.cancelar(&mut a).is_err());
                assert_eq!(c, en_ruta);
            }
        }
        let despues = saldos(&a, &c);
        eprintln!("manual={manual}, (origen, caravana, destino) por cobre y trigo: {antes:?} -> {despues:?}");
        if despues.map(|(o, t, d)| o + t + d) != antes.map(|(o, t, d)| o + t + d) {
            fallos.push((manual, despues));
        }
    }
    assert!(fallos.is_empty(), "{fallos:?}");
}

mod comun;

use comun::*;
use std::collections::{HashSet, VecDeque};
use trazado::*;

const P: ParametrosMuralla = ParametrosMuralla { franja_de_ronda: 1, paso_torres: [0, 8, 5], puertas_maximas: 4, ancho_maximo_puerta: 2, desplazamiento_maximo_puerta: 3, separacion_de_puertas: 7 };

fn ciudades() -> Vec<Sim> {
    (0..20u64).map(|k| ciudad_de(100 + k, Perfil::TODOS[k as usize % 4], 35 + 5 * k as usize)).collect()
}

fn trazar(c: &Ciudad, nivel: u8) -> Trazo {
    trazar_recinto(c, &P, nivel).unwrap_or_else(|e| panic!("sin trazo: {e:?}"))
}

fn celdas_de(t: &Trazo) -> HashSet<Celda> {
    t.celdas.iter().map(|c| c.celda).collect()
}

fn alcanzables_desde_fuera(muro: &HashSet<Celda>) -> HashSet<Celda> {
    let m = MITAD + 1;
    let mut vistas = HashSet::new();
    let mut cola = VecDeque::new();
    for i in -m..=m {
        for c in [Celda::new(i, -m), Celda::new(i, m), Celda::new(-m, i), Celda::new(m, i)] {
            if vistas.insert(c) {
                cola.push_back(c);
            }
        }
    }
    while let Some(Celda { col, row }) = cola.pop_front() {
        for (dc, dr) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let n = Celda::new(col + dc, row + dr);
            if n.col.abs() <= m && n.row.abs() <= m && !muro.contains(&n) && vistas.insert(n) {
                cola.push_back(n);
            }
        }
    }
    vistas
}

fn red_de(c: &Ciudad) -> HashSet<Celda> {
    c.calles().into_iter().chain(c.caminos()).collect()
}

#[test]
fn el_trazo_cierra_no_pisa_y_encierra_al_centro_en_20_ciudades() {
    for (k, s) in ciudades().iter().enumerate() {
        let t = trazar(&s.c, 2);
        let muro = celdas_de(&t);
        assert_eq!(muro.len(), t.celdas.len(), "ciudad {k}: celdas repetidas");
        let fuera = alcanzables_desde_fuera(&muro);
        let centro = s.c.piezas().iter().find(|p| p.rol == Rol::Centro).unwrap();
        assert!(centro.rect.celdas().all(|c| !fuera.contains(&c)), "ciudad {k}: el anillo no aísla el Centro Urbano");
        for p in s.c.piezas() {
            assert!(p.rect.celdas().all(|c| !muro.contains(&c)), "ciudad {k}: el anillo pisa la pieza {}", p.id);
        }
        assert!(muro.iter().all(|c| c.col.abs() <= MITAD && c.row.abs() <= MITAD));
        assert!(t.dentro.contains(&centro.id), "ciudad {k}");
        assert!(t.afueras_dentro.is_empty(), "ciudad {k}: granjas dentro {:?}", t.afueras_dentro);
        assert!(t.dentro.len() > t.fuera.len(), "ciudad {k}: {} dentro y {} fuera", t.dentro.len(), t.fuera.len());
        let urbanas = s.c.piezas().iter().filter(|p| p.categoria != Categoria::Afueras).count();
        assert_eq!(t.dentro.len() + t.fuera.len(), urbanas, "ciudad {k}");
        let interior = interior_de(&s.c, &t.celdas).expect("hay centro");
        assert_eq!(interior.area(), t.area_encerrada, "ciudad {k}");
        assert!(t.dentro.iter().all(|&id| s.c.pieza(id).unwrap().rect.celdas().all(|c| interior.contiene(c))));
    }
}

#[test]
fn el_anillo_es_la_capa_exterior_del_interior_y_se_recorre_sin_perder_celdas() {
    for (k, s) in ciudades().iter().enumerate() {
        let t = trazar(&s.c, 3);
        let interior = interior_de(&s.c, &t.celdas).unwrap();
        let mut capa = HashSet::new();
        for col in -MITAD..=MITAD {
            for row in -MITAD..=MITAD {
                let c = Celda::new(col, row);
                if interior.contiene(c) {
                    for (dc, dr) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                        let n = Celda::new(col + dc, row + dr);
                        if !interior.contiene(n) {
                            capa.insert(n);
                        }
                    }
                }
            }
        }
        assert_eq!(capa, celdas_de(&t), "ciudad {k}");
        let n = t.celdas.len();
        let saltos = (0..n)
            .filter(|&i| {
                let (a, b) = (t.celdas[i].celda, t.celdas[(i + 1) % n].celda);
                (a.col - b.col).abs() > 1 || (a.row - b.row).abs() > 1
            })
            .count();
        assert!(saltos <= 6, "ciudad {k}: {saltos} saltos en un anillo de {n} celdas");
    }
}

#[test]
fn las_puertas_son_una_por_cruce_y_conectan_con_la_red() {
    for (k, s) in ciudades().iter().enumerate() {
        let t = trazar(&s.c, 1);
        assert!(t.puertas() >= 1, "ciudad {k}: sin puertas");
        let red = red_de(&s.c);
        for c in t.celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta) {
            assert!(red.contains(&c.celda), "ciudad {k}: la puerta {:?} no está en la red", c.celda);
        }
        let mut c = s.c.clone();
        c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, false)]);
        assert!(conexa(&c), "ciudad {k}: el muro parte la red");
        let sin_salida = sin_frente(&c);
        assert!(sin_salida.is_empty(), "ciudad {k}: piezas sin salida {sin_salida:?}");
        let con_red = t.celdas.iter().filter(|c| red.contains(&c.celda)).count();
        assert!(t.puertas() <= con_red, "ciudad {k}");
    }
}

#[test]
fn con_el_anillo_puesto_la_red_sigue_siendo_un_solo_componente() {
    for (k, s) in ciudades().iter().enumerate().step_by(3) {
        let t = trazar(&s.c, 2);
        let mut c = s.c.clone();
        c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, false)]);
        for cm in &t.celdas {
            assert_eq!(
                c.esta_ocupada(cm.celda) && !c.es_calle(cm.celda) && !c.es_camino(cm.celda),
                cm.clase != ClaseCelda::Puerta,
                "ciudad {k} {cm:?}"
            );
        }
        verificar(&c, s.radio());
    }
}

#[test]
fn las_torres_no_existen_en_la_empalizada_y_estan_separadas_en_los_otros_niveles() {
    for (k, s) in ciudades().iter().enumerate() {
        assert_eq!(trazar(&s.c, 1).torres(), 0, "ciudad {k}");
        for (nivel, paso) in [(2u8, 8usize), (3, 5)] {
            let t = trazar(&s.c, nivel);
            let pos: Vec<usize> = (0..t.celdas.len()).filter(|&i| t.celdas[i].clase == ClaseCelda::Torre).collect();
            assert!(!pos.is_empty(), "ciudad {k} nivel {nivel}: sin torres");
            assert!(pos.windows(2).all(|w| w[1] - w[0] >= paso), "ciudad {k} nivel {nivel}: torres juntas {pos:?}");
            assert_eq!(t.puertas(), trazar(&s.c, 1).puertas(), "ciudad {k}");
        }
    }
}

#[test]
fn al_mejorar_las_torres_se_recalculan_sobre_el_mismo_anillo_sin_juntarse() {
    for (k, s) in ciudades().iter().enumerate() {
        let (n2, n3) = (trazar(&s.c, 2), trazar(&s.c, 3));
        let interior = interior_de(&s.c, &n2.celdas).unwrap();
        let mut mejorado = n2.celdas.clone();
        marcar_torres(&mut mejorado, &interior, &P, 3);
        assert_eq!(mejorado, n3.celdas, "ciudad {k}: mejorar = trazar directamente al nivel nuevo");
        let pos: Vec<usize> = (0..mejorado.len()).filter(|&i| mejorado[i].clase == ClaseCelda::Torre).collect();
        assert!(pos.windows(2).all(|w| w[1] - w[0] >= 5), "ciudad {k}: torres juntas tras mejorar {pos:?}");
        marcar_torres(&mut mejorado, &interior, &P, 1);
        assert!(mejorado.iter().all(|c| c.clase != ClaseCelda::Torre));
    }
}

#[test]
fn el_trazo_es_determinista_y_no_depende_de_como_se_reconstruya_la_ciudad() {
    for s in ciudades().iter().step_by(4) {
        let t = trazar(&s.c, 2);
        assert_eq!(trazar(&s.c, 2), t);
        let c = Ciudad::desde_partes(s.c.semilla(), *s.c.params(), LAYOUT_VERSION, s.c.piezas().to_vec(), Vec::new(), None).unwrap();
        assert_eq!(trazar(&c, 2), t);
    }
}

#[test]
fn sin_centro_urbano_no_hay_trazo() {
    let c = Ciudad::vacia(1, Parametros::default());
    assert_eq!(trazar_recinto(&c, &P, 1), Err(ErrorMuralla::SinCentroUrbano));
}

fn ciudad_con_brazo(ultima: i32) -> Ciudad {
    let con_brazo = |semilla: u64| {
        let mut s = Sim::nueva(semilla, Perfil::Nucleos, 5);
        for (id, col) in (100..).zip((10..ultima).step_by(4).chain([ultima])) {
            let ped = s.pedido(T_VIVIENDA, id);
            s.c.colocar(&ped, Colocacion { rect: Rect::new(col, 0, 1, 1), rotado: false }).ok()?;
        }
        Some(s.c)
    };
    (3..).find_map(con_brazo).expect("alguna semilla deja libre el lado este")
}

#[test]
fn si_el_anillo_no_cabe_en_la_ventana_se_rechaza_sin_recortar() {
    let t = trazar_recinto(&ciudad_con_brazo(92), &P, 1).expect("cabe");
    assert_eq!(t.celdas.iter().map(|c| c.celda.col).max(), Some(MITAD));
    assert_eq!(trazar_recinto(&ciudad_con_brazo(93), &P, 1), Err(ErrorMuralla::FueraDeVentana));
}

fn crecer(mut s: Sim, veces: usize) -> (Sim, Trazo) {
    let t = trazar(&s.c, 1);
    s.c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, true)]);
    for i in 0..veces {
        s.construir([T_VIVIENDA, T_ALMACEN, T_VIVIENDA, T_FUNDICION, T_BARRACON, T_VIVIENDA][i % 6]);
    }
    (s, t)
}

#[test]
fn al_ampliar_la_muralla_se_estira_y_no_pierde_nada_de_lo_que_encerraba() {
    let (mut siguen, mut antes) = (0, 0);
    for k in 0..12u64 {
        let (s, vieja) = crecer(ciudad_de(200 + k, Perfil::TODOS[k as usize % 4], 40), 60);
        let dentro = interior_de(&s.c, &vieja.celdas).unwrap();
        let afuera = edificios_extramuros(&s.c, &dentro);
        assert!(afuera >= 6, "k{k}: {afuera} fuera");
        let nueva = trazar(&s.c, 1);
        assert!(nueva.dentro.len() > vieja.dentro.len() && nueva.area_encerrada > vieja.area_encerrada, "k{k}");
        assert!(vieja.dentro.iter().all(|id| nueva.dentro.contains(id)), "k{k}: un edificio se queda sin muralla");
        siguen += celdas_de(&nueva).intersection(&celdas_de(&vieja)).count();
        antes += vieja.celdas.len();
    }
    eprintln!("siguen {siguen} de {antes} celdas de muralla");
    assert!(siguen * 5 > antes, "solo {siguen} de {antes} celdas siguen en su sitio");
}

#[test]
fn el_extramuros_de_un_anillo_son_los_edificios_urbanos_que_deja_fuera() {
    for (k, s) in ciudades().iter().enumerate() {
        let t = trazar(&s.c, 2);
        let interior = interior_de(&s.c, &t.celdas).unwrap();
        assert_eq!(edificios_extramuros(&s.c, &interior), t.fuera.len(), "ciudad {k}");
    }
}

#[test]
fn el_trazo_es_rapido() {
    let s = ciudad_de(130, Perfil::Nucleos, 150);
    let t0 = std::time::Instant::now();
    let t = trazar(&s.c, 3);
    let dt = t0.elapsed();
    eprintln!("anillo de {} celdas en {dt:?}", t.celdas.len());
    let tope = if cfg!(debug_assertions) { 5.0 } else { 0.5 };
    assert!(dt.as_secs_f64() < tope, "demasiado lento: {dt:?}");
}

#[test]
fn con_la_empalizada_temprana_la_granja_conserva_su_camino_y_la_ciudad_crece_por_fuera() {
    let mut s = ciudad_de(501, Perfil::TODOS[1], 45);
    let t = trazar(&s.c, 1);
    assert!(!t.red_de_puertas.is_empty() && t.tras_pieza == s.c.piezas().iter().map(|p| p.id).max().unwrap());
    s.c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, true)]);
    let interior = interior_de(&s.c, &t.celdas).unwrap();
    let anillo = celdas_de(&t);
    let con_frente = |c: &Ciudad, p: &Pieza| p.rect.adyacentes().into_iter().any(|x| c.es_calle(x) || c.es_camino(x));
    let granjas: Vec<&Pieza> = s.c.piezas().iter().filter(|p| p.categoria == Categoria::Afueras).collect();
    assert!(granjas.len() >= 4 && granjas.iter().all(|p| con_frente(&s.c, p)), "las granjas conservan su camino");
    let fuera = red_de(&s.c).into_iter().filter(|x| !interior.contiene(*x) && !anillo.contains(x)).count();
    assert!(fuera > 0, "queda red fuera del anillo");
    verificar(&s.c, s.radio());
    let antes = s.c.piezas().len();
    for i in 0..60 {
        s.construir([T_VIVIENDA, T_ALMACEN, T_GRANJA][i % 3]);
    }
    let crece_fuera = s.c.piezas()[antes..].iter().filter(|p| p.categoria != Categoria::Afueras && !p.rect.celdas().all(|x| interior.contiene(x))).count();
    assert!(crece_fuera > 0, "la ciudad crece por fuera del muro");
    verificar(&s.c, s.radio());
    let rehecha = Ciudad::desde_partes(s.c.semilla(), *s.c.params(), LAYOUT_VERSION, s.c.piezas().to_vec(), s.c.recintos().to_vec(), None).unwrap();
    assert_eq!(red_de(&rehecha), red_de(&s.c), "colocar y reconstruir dan la misma red");
}

#[test]
fn ningun_anillo_pasa_de_cuatro_puertas_y_la_red_sigue_conectada_en_200_ciudades() {
    let con_trazo: Vec<(Sim, Trazo)> = (0..200u64).map(|k| ciudad_de(1000 + k, Perfil::TODOS[k as usize % 4], 35 + 5 * (k as usize % 22))).filter_map(|s| trazar_recinto(&s.c, &P, 1).ok().map(|t| (s, t))).collect();
    let mut reparto = [0usize; 6];
    con_trazo.iter().for_each(|(_, t)| reparto[t.puertas().min(5)] += 1);
    eprintln!("puertas por anillo en {} de 200 ciudades: 0 → {}, 1 → {}, 2 → {}, 3 → {}, 4 → {}, más de 4 → {}", con_trazo.len(), reparto[0], reparto[1], reparto[2], reparto[3], reparto[4], reparto[5]);
    assert!(con_trazo.len() >= 190, "solo {} de 200 ciudades se pueden amurallar", con_trazo.len());
    let mut fallos = Vec::new();
    for (k, (s, t)) in con_trazo.iter().enumerate() {
        assert!((1..=P.puertas_maximas).contains(&t.puertas()), "ciudad {k}: {} puertas", t.puertas());
        let anchas: Vec<usize> = aberturas(&t.celdas).iter().map(Vec::len).filter(|&n| n > P.ancho_maximo_puerta).collect();
        assert!(anchas.is_empty(), "ciudad {k}: puertas de {anchas:?} celdas");
        let mut c = s.c.clone();
        c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, true)]);
        let sin_salida = sin_frente(&c);
        if !conexa(&c) || !sin_salida.is_empty() {
            fallos.push((k, s.c.semilla(), t.puertas(), conexa(&c), sin_salida));
        } else {
            verificar(&c, s.radio());
        }
    }
    assert!(fallos.is_empty(), "ciudades con la red partida o piezas sin salida (ciudad, semilla, puertas, red conexa, piezas sin salida): {fallos:?}");
}

fn tiene_dos_y_dos_rectas(t: &Trazo, abertura: &[usize]) -> bool {
    let muro: HashSet<Celda> = t.celdas.iter().filter(|c| c.clase != ClaseCelda::Puerta).map(|c| c.celda).collect();
    let celdas: Vec<Celda> = abertura.iter().map(|&k| t.celdas[k].celda).collect();
    let (menor, mayor) = (*celdas.iter().min().unwrap(), *celdas.iter().max().unwrap());
    let (en_fila, en_columna) = (celdas.iter().all(|c| c.row == menor.row), celdas.iter().all(|c| c.col == menor.col));
    let lado = |desde: Celda, paso: (i32, i32)| (1..=2).all(|k| muro.contains(&Celda::new(desde.col + paso.0 * k, desde.row + paso.1 * k)));
    (en_fila && lado(menor, (-1, 0)) && lado(mayor, (1, 0))) || (en_columna && lado(menor, (0, -1)) && lado(mayor, (0, 1)))
}

#[test]
fn casi_toda_puerta_tiene_dos_celdas_rectas_de_muro_a_cada_lado_en_200_ciudades() {
    let con_trazo: Vec<(Sim, Trazo)> = (0..200u64).map(|k| ciudad_de(1000 + k, Perfil::TODOS[k as usize % 4], 35 + 5 * (k as usize % 22))).filter_map(|s| trazar_recinto(&s.c, &P, 2).ok().map(|t| (s, t))).collect();
    assert!(con_trazo.len() >= 190, "solo {} de 200 ciudades se pueden amurallar", con_trazo.len());
    let (mut puertas, mut quebradas) = (0, Vec::new());
    for (k, (s, t)) in con_trazo.iter().enumerate() {
        let muro = celdas_de(t);
        let fuera = alcanzables_desde_fuera(&muro);
        let centro = s.c.piezas().iter().find(|p| p.rol == Rol::Centro).unwrap();
        assert!(centro.rect.celdas().all(|c| !fuera.contains(&c)), "ciudad {k}: el anillo no aísla el Centro Urbano");
        assert!(s.c.piezas().iter().all(|p| p.rect.celdas().all(|c| !muro.contains(&c))), "ciudad {k}: el anillo pisa una pieza");
        for ab in aberturas(&t.celdas) {
            puertas += 1;
            if !tiene_dos_y_dos_rectas(t, &ab) {
                quebradas.push((k, t.celdas[ab[0]].celda));
            }
        }
    }
    eprintln!("puertas sin 2+2 celdas rectas: {} de {puertas} en {} ciudades", quebradas.len(), con_trazo.len());
    assert!(quebradas.len() * 8 <= puertas, "demasiadas puertas sin enderezar: {} de {puertas}", quebradas.len());
}

#[test]
fn ampliar_la_muralla_no_deja_edificios_sin_calle() {
    let (mut s, _) = crecer(ciudad_de(1034, Perfil::Nucleos, 28), 30);
    let nueva = trazar(&s.c, 1);
    s.c.set_recintos(vec![Recinto::desde_celdas(&nueva.celdas, &nueva.red_de_puertas, nueva.tras_pieza, false)]);
    assert_eq!(sin_frente(&s.c), Vec::<u32>::new());
    verificar(&s.c, s.radio());
}

#[test]
fn el_muro_deja_una_celda_libre_a_cada_lado_y_una_explanada_ante_cada_puerta() {
    for (k, s) in ciudades().iter_mut().enumerate() {
        let t = trazar(&s.c, 2);
        s.c.set_recintos(vec![Recinto::desde_celdas(&t.celdas, &t.red_de_puertas, t.tras_pieza, true)]);
        for i in 0..20 {
            s.construir([T_VIVIENDA, T_ALMACEN, T_FUNDICION, T_VIVIENDA][i % 4]);
        }
        let muro = celdas_de(&t);
        let dentro = interior_de(&s.c, &t.celdas).unwrap();
        for p in s.c.piezas() {
            assert!(p.rect.ensanchado(1).celdas().all(|c| !muro.contains(&c)), "ciudad {k}: la pieza {} toca el muro", p.id);
        }
        for puerta in t.celdas.iter().filter(|c| c.clase == ClaseCelda::Puerta) {
            for l in Lado::TODOS.into_iter().map(Lado::hacia) {
                let ante = |n: i32| Celda::new(puerta.celda.col + l.0 * n, puerta.celda.row + l.1 * n);
                if !dentro.contiene(ante(1)) && !muro.contains(&ante(1)) {
                    assert!((1..=5).all(|n| s.c.piezas().iter().all(|p| !p.rect.contiene(ante(n)))), "ciudad {k}: edificios ante la puerta {:?}", puerta.celda);
                }
            }
        }
    }
}

#[test]
fn junto_al_rio_el_agua_cierra_la_muralla_y_nada_se_construye_en_ella() {
    for k in 0..8u64 {
        let mut s = llenar(Sim::junto_al_agua(300 + k, Perfil::TODOS[k as usize % 4], 5, Some(rio(9, 5))), 70);
        let moja = |c: Celda| (9..14).contains(&c.row);
        let t = trazar(&s.c, 2);
        assert!(t.celdas.iter().all(|c| !moja(c.celda)), "ciudad {k}: muro en el agua");
        let interior = interior_de(&s.c, &t.celdas).unwrap();
        assert!(!interior.contiene(Celda::new(0, 20)), "ciudad {k}: el recinto se escapa por el río");
        assert!(s.c.piezas().iter().all(|p| p.rect.celdas().all(|c| c.row < 7)), "ciudad {k}: dos celdas libres hasta la orilla, y nadie cruza sin puente");
        verificar(&s.c, s.radio());
        assert!(s.c.agua().unwrap().admite_puente(), "ciudad {k}: un río de cinco celdas se puede cruzar");
        s.c.abrir_puente();
        let puente = s.c.agua().unwrap().celdas_de_puente();
        assert_eq!(puente.len(), 10, "ciudad {k}: la calle mayor, de dos celdas, sobre cinco de agua");
        assert!(puente.iter().all(|&c| s.c.es_camino(c)) && conexa(&s.c), "ciudad {k}");
        let guardada = s.c.agua().map(|a| a.sitio().clone());
        let rehecha = Ciudad::desde_partes(s.c.semilla(), *s.c.params(), LAYOUT_VERSION, s.c.piezas().to_vec(), s.c.recintos().to_vec(), guardada).unwrap();
        assert_eq!((rehecha.agua(), rehecha.piezas(), rehecha.calles(), rehecha.caminos()), (s.c.agua(), s.c.piezas(), s.c.calles(), s.c.caminos()), "ciudad {k}: guardar y cargar da la misma ciudad");
    }
}

#[test]
fn un_rio_mas_ancho_que_el_puente_mas_largo_no_se_cruza() {
    let s = Sim::junto_al_agua(300, Perfil::Nucleos, 3, Some(rio(9, 10)));
    assert!(!s.c.agua().unwrap().admite_puente());
}

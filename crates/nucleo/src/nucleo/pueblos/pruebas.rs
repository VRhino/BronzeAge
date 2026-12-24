use super::super::tomada::pruebas::dos_plazas;
use super::super::Nucleo;
use super::*;
use crate::{Comando, Peticion};
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, Etapa};
use asentamiento::Almacen;

pub(in super::super) fn alrededor(c: Punto, desde: Mil, hasta: Mil) -> impl Iterator<Item = Punto> {
    (desde..=hasta).step_by(1_000).flat_map(move |r| (0..72).map(move |g| {
        let (co, se) = trazado::cos_sen_1000(g * 5);
        Punto::new(c.x + r * i64::from(co) / 1000, c.y + r * i64::from(se) / 1000)
    }))
}

pub(in super::super) fn avanzada(id: u64, posicion: Punto, estado: EstadoAvanzada) -> Avanzada {
    Avanzada { id, posicion, etapa: Etapa::Ciudadela, estado, obra: None, almacen: Almacen::nuevo(0), incidente: None }
}

pub(in super::super) fn ordenar(n: &mut Nucleo, c: Comando) -> Option<&'static str> {
    let p = Peticion::nueva("admin", &format!("s{}", n.estado.version), c).de_admin();
    match n.aplicar_en(n.ahora(), p).resultado {
        crate::Resultado::Rechazada { codigo, .. } => Some(codigo),
        _ => None,
    }
}

pub(in super::super) fn puntos_propios(n: &Nucleo, plaza: u64, centro: Punto) -> impl Iterator<Item = Punto> + '_ {
    let mut rng = base::Rng::nuevo(7);
    (0..4_000)
        .map(move |_| {
            let mut en = |c: Mil| (c / 1_000 - 80 + rng.por_debajo(160) as Mil) * 1_000 + 500;
            Punto::new(en(centro.x), en(centro.y))
        })
        .filter(move |&p| n.en_zona(plaza, p))
}

#[test]
fn estar_entre_las_bases_de_dos_niveles_es_lo_que_responde_el_anillo_de_aldea() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    n.estado.asentamientos.remove(&b);
    assert_eq!(ordenar(&mut n, Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 3 }), None);
    let centro = n.estado.asentamientos[&a].posicion;
    n.estado.asentamientos.get_mut(&a).expect("existe").radio = 70_000;
    n.rehacer_tierra();
    let mut anillos = std::collections::BTreeSet::new();
    for aldeas in [0, 2] {
        for k in 0..aldeas {
            sumar_aldea(&mut n, a, 9_001 + k, Punto::new(centro.x + 1_000 * (k as Mil + 1), centro.y));
        }
        n.rehacer_tierra();
        let bases = crate::proyeccion::interior::asentamiento(&n, a).expect("existe").base_por_nivel;
        let nivel = n.anillo_de_aldea(a).1;
        anillos.insert(nivel);
        let gana = n.tierra_de_aldea(a);
        let (mut si, mut no) = (0, 0);
        for p in puntos_propios(&n, a, centro) {
            let entre = crate::proyeccion::dentro(&bases[nivel - 1].zona, p) && !(nivel > 1 && crate::proyeccion::dentro(&bases[nivel - 2].zona, p));
            match n.sitio_de_aldea_sin_ruta(a, p, Cultivo::Trigo, &gana) {
                Err((rechazos::PUEBLO_FUERA_DE_SU_ANILLO, _)) => assert!(!entre, "{p:?} nivel {nivel}"),
                Ok(_) | Err((rechazos::PUEBLO_DEMASIADO_CERCA, _)) => assert!(entre, "{p:?} nivel {nivel}"),
                Err(_) => continue,
            }
            (si, no) = (si + usize::from(entre), no + usize::from(!entre));
        }
        assert!(si > 20 && no > 20, "nivel {nivel}: {si} {no}");
    }
    assert_eq!(anillos.len(), 2, "{anillos:?}");
}

fn sumar_aldea(n: &mut Nucleo, plaza: u64, id: u64, pos: Punto) {
    let datos = n.estado.reglas.economia.datos.clone();
    let carro = acarreo::coste_reposicion(&n.estado.reglas.economia.comercio.flota);
    let eco = &mut n.estado.asentamientos.get_mut(&plaza).expect("existe").economia;
    eco.iniciar_aldea(&datos, id, pos, datos.pueblos.aldea.fertilidad_minima, Cultivo::Trigo, 5, &carro, &mut vec![]).expect("cabe la aldea");
}

#[test]
fn la_tercera_aldea_va_a_mas_de_50_u_si_se_gana_en_el_nivel_2_y_no_a_menos_de_50_si_se_gana_en_el_3() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    n.estado.asentamientos.remove(&b);
    assert_eq!(ordenar(&mut n, Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 5 }), None);
    let casa = n.estado.asentamientos[&a].posicion;
    let centros: Vec<Punto> = (0..40).flat_map(|k| alrededor(casa, 40_000 + k * 25_000, 40_000 + k * 25_000).step_by(9)).filter(|&p| n.geografia.as_ref().expect("mundo").es_tierra_firme(p)).collect();
    for (k, id) in [(1i64, 9_001u64), (2, 9_002)] {
        sumar_aldea(&mut n, a, id, Punto::new(casa.x + k * 1_000, casa.y));
    }
    let probar = |n: &Nucleo, p: Punto| n.sitio_de_aldea_sin_ruta(a, p, Cultivo::Trigo, &n.tierra_de_aldea(a));
    for centro in centros {
        let plaza = n.estado.asentamientos.get_mut(&a).expect("existe");
        (plaza.posicion, plaza.radio) = (centro, 70_000);
        plaza.economia.pueblos.truncate(2);
        n.rehacer_tierra();
        let (lejos, cerca) = {
            let gana = n.tierra_de_aldea(a);
            let de = |p: Punto| n.sitio_de_aldea_sin_ruta(a, p, Cultivo::Trigo, &gana);
            let Some(lejos) = alrededor(centro, 51_000, 90_000).find(|&p| de(p).is_ok()) else { continue };
            (lejos, alrededor(centro, 31_000, 49_000).filter(|&p| matches!(de(p), Err((rechazos::PUEBLO_FUERA_DE_SU_ANILLO, _)))).collect::<Vec<_>>())
        };
        sumar_aldea(&mut n, a, 9_003, Punto::new(casa.x + 3_000, casa.y));
        n.rehacer_tierra();
        let luego = {
            let gana = n.tierra_de_aldea(a);
            cerca.iter().copied().find(|&p| n.sitio_de_aldea_sin_ruta(a, p, Cultivo::Trigo, &gana).is_ok())
        };
        let Some(luego) = luego else { continue };
        assert!(centro.dist(lejos) > 50_000 && centro.dist(luego) < 50_000);
        n.estado.asentamientos.get_mut(&a).expect("existe").economia.pueblos.truncate(2);
        n.rehacer_tierra();
        assert_eq!(probar(&n, luego), Err((rechazos::PUEBLO_FUERA_DE_SU_ANILLO, "La 3.ª aldea va en la tierra que la ciudad gana en el nivel 2".into())));
        assert!(probar(&n, lejos).is_ok());
        return;
    }
    panic!("ningún sitio del mundo tiene las dos tierras");
}

#[test]
fn nadie_pone_aldea_ni_pueblo_sobre_las_ruinas_sin_dueno_de_una_avanzada() {
    let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let centro = n.estado.asentamientos[&a].posicion;
    let aldea = alrededor(centro, 13_000, 30_000).find(|&p| n.sitio_de_aldea_sin_ruta(a, p, Cultivo::Trigo, &n.tierra_de_aldea(a)).is_ok()).expect("sitio de aldea");
    let (nodo, _) = *n.candidatos_de_pueblo(a).first().expect("hay un nodo libre");
    let pos_nodo = n.geografia.as_ref().expect("mundo").mapa.nodos[nodo as usize].pos;
    for (id, p) in [(9_001, aldea), (9_002, pos_nodo)] {
        n.estado.combate.huerfanas.insert(id, avanzada(id, p, EstadoAvanzada::EnRuinas { invulnerable_hasta: None }));
    }
    assert_eq!(ordenar(&mut n, Comando::MarcarAldea { asentamiento: a, punto: aldea, cultivo: Cultivo::Trigo }), Some(rechazos::PUEBLO_DEMASIADO_CERCA));
    assert!(n.candidatos_de_pueblo(a).iter().all(|c| c.0 != nodo), "el panel tampoco lo ofrece");
    assert_eq!(ordenar(&mut n, Comando::MarcarPueblo { asentamiento: a, nodo }), Some(rechazos::PUEBLO_DEMASIADO_CERCA));
}

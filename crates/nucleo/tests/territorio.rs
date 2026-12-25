mod comun;

use base::{Punto, MS_POR_MINUTO};
use mundo::Mundo;
use nucleo::{rechazos, Arranque, Ajustes, Comando, Nucleo, Peticion, Reglas, Resultado};
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;

fn mundo() -> Option<&'static (Arc<Mundo>, Arc<Rutas>)> {
    comun::real::mundo()
}

macro_rules! con_mundo {
    () => {
        match mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn arranque(m: &(Arc<Mundo>, Arc<Rutas>)) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn nuevo(m: &(Arc<Mundo>, Arc<Rutas>)) -> Nucleo {
    Nucleo::nuevo(arranque(m))
}

fn admin(id: &str, c: Comando) -> Peticion {
    Peticion::nueva("admin", id, c).de_admin()
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

fn campamento_en_claro(n: &Nucleo, m: &Mundo) -> Punto {
    (0..m.campamentos().len()).map(|i| campamento(m, i)).find(|&c| n.viabilidad(c, 1).and_then(|v| v.motivo) == Some(territorio::Motivo::CercaDeCampamento)).expect("algún campamento en claro")
}

fn sitio(n: &Nucleo, m: &Mundo, i: usize, r: i64, grado0: i64, faccion: u32, exigir_verde: bool) -> Punto {
    let c = campamento(m, i);
    for r in (0..8).map(|k| r + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r, (grado0 + g) as i32);
            if let Some(v) = n.viabilidad(p, faccion) {
                if v.motivo.is_none() && (!exigir_verde || v.color == territorio::Viabilidad::Verde) {
                    return p;
                }
            }
        }
    }
    panic!("sin sitio fundable cerca del campamento {i}");
}

fn fundar_en(n: &mut Nucleo, t: i64, nombre: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, "ana", faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, admin(&format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    let r = n.aplicar_en(t, Peticion::nueva("ana", &format!("f-{nombre}"), Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn codigo(r: &nucleo::Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn eventos(n: &Nucleo, codigo: &str) -> Vec<(i64, Vec<u64>)> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.asentamientos.clone())).collect()
}

#[test]
fn fundar_y_sus_rechazos() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 60_000, 0, 1, false);
    let e = n.crear_ejercito(0, "ana", 1, p, 500, 100_000).unwrap();

    assert_eq!(codigo(&n.aplicar_en(0, Peticion::nueva("ana", "f0", Comando::Fundar { ejercito: e, calle: None }))), rechazos::SIN_CARAVANA);
    assert!(n.aplicar_en(0, admin("c", Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    assert_eq!(codigo(&n.aplicar_en(0, Peticion::nueva("luis", "f1", Comando::Fundar { ejercito: e, calle: None }))), rechazos::NO_AUTORIZADO);

    let v0 = n.version();
    let r = n.aplicar_en(MIN, Peticion::nueva("ana", "f2", Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    let id = r.creadas[0];
    assert!(n.version() > v0);
    let a = &n.estado().asentamientos[&id];
    assert_eq!((a.faccion, a.nivel(), a.posicion, a.fundado_en), (1, 1, p, MIN));
    assert_eq!(n.radio_zona(id), Some(24_000));
    assert_eq!(n.estado().fundacion.de_columna(e), None, "la caravana se gasta");
    assert_eq!(eventos(&n, "fundacion.asentamiento_fundado"), vec![(MIN, vec![id])]);
    assert!(n.ejercito(e).is_none(), "la columna entra en la plaza");
    assert_eq!(codigo(&n.aplicar_en(MIN, Peticion::nueva("ana", "f3", Comando::Fundar { ejercito: e, calle: None }))), rechazos::EJERCITO_DESCONOCIDO);

    let cerca = (0..36)
        .map(|k| comun::real::hacia(p, 40_000, k * 10))
        .find(|&q| n.viabilidad(q, 2).and_then(|v| v.motivo) == Some(territorio::Motivo::CercaDePlaza))
        .expect("algún rumbo con suelo a 40 de la plaza");
    for (nombre, q, esperado) in [("cerca", cerca, "fundacion.cerca_de_plaza"), ("encima", p, "fundacion.dentro_de_zona")] {
        let e2 = n.crear_ejercito(MIN, "ana", 2, q, 500, 1).unwrap();
        n.aplicar_en(MIN, admin(&format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e2 }));
        let r = n.aplicar_en(MIN, Peticion::nueva("ana", &format!("f-{nombre}"), Comando::Fundar { ejercito: e2, calle: None }));
        assert_eq!(codigo(&r), esperado, "{nombre}");
    }
    let c0 = campamento_en_claro(&n, &m.0);
    let e3 = n.crear_ejercito(MIN, "ana", 3, c0, 500, 1).unwrap();
    n.aplicar_en(MIN, admin("c-campa", Comando::DarCaravanaFundacion { ejercito: e3 }));
    assert_eq!(codigo(&n.aplicar_en(MIN, Peticion::nueva("ana", "f-campa", Comando::Fundar { ejercito: e3, calle: None }))), "fundacion.cerca_de_campamento");
    let e4 = n.crear_ejercito(MIN, "ana", 4, Punto::new(-5_000, 0), 500, 1).unwrap();
    n.aplicar_en(MIN, admin("c-fuera", Comando::DarCaravanaFundacion { ejercito: e4 }));
    assert_eq!(codigo(&n.aplicar_en(MIN, Peticion::nueva("ana", "f-fuera", Comando::Fundar { ejercito: e4, calle: None }))), "fundacion.fuera_del_mapa");
}

#[test]
fn en_bosque_denso_no_se_funda() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let (ancho, alto) = m.0.tamano();
    let lejos = |p: Punto| (0..m.0.campamentos().len()).all(|i| campamento(&m.0, i).dist2(p) > 60_000i128 * 60_000);
    let buscar = |vale: &dyn Fn(u8) -> bool| {
        (0..alto / 4_000).flat_map(|f| (0..ancho / 4_000).map(move |c| Punto::new(c * 4_000 + 2_000, f * 4_000 + 2_000)))
            .find(|p| m.0.transitable_en(p.x, p.y) && n.viabilidad(*p, 1).is_some() && lejos(*p) && m.0.densidad_bosque_en(p.x, p.y).is_some_and(vale))
            .expect("hay sitio así en el mundo")
    };
    let denso = buscar(&|d| d >= 179);
    let claro = buscar(&|d| d < 178 && d > 100);
    assert_eq!(n.viabilidad(denso, 1).unwrap().motivo.map(|x| x.codigo()), Some("fundacion.bosque_denso"));
    let e = n.crear_ejercito(0, "ana", 1, denso, 500, 1).unwrap();
    n.aplicar_en(0, admin("c-denso", Comando::DarCaravanaFundacion { ejercito: e }));
    assert_eq!(codigo(&n.aplicar_en(0, Peticion::nueva("ana", "f-denso", Comando::Fundar { ejercito: e, calle: None }))), "fundacion.bosque_denso");
    let v = n.viabilidad(claro, 1).unwrap();
    assert!(v.motivo.is_none_or(|x| x.codigo() != "fundacion.bosque_denso"), "{v:?}");
}

#[test]
fn el_cap_de_fundacion_sube_con_el_nivel_de_faccion() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let primera = sitio(&n, &m.0, 0, 60_000, 0, 1, false);
    fundar_en(&mut n, 0, "a", 1, primera);
    let segunda = sitio(&n, &m.0, 0, 90_000, 90, 1, false);
    let e = n.crear_ejercito(0, "ana", 1, segunda, 500, 1).unwrap();
    n.aplicar_en(0, admin("cb", Comando::DarCaravanaFundacion { ejercito: e }));
    let intento = |n: &mut Nucleo, id: &str| n.aplicar_en(0, Peticion::nueva("ana", id, Comando::Fundar { ejercito: e, calle: None }));
    assert_eq!(codigo(&intento(&mut n, "i1")), rechazos::CAP_ALCANZADO, "nivel 1 de Facción: una plaza");
    assert!(n.aplicar_en(0, admin("n2", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 })).aceptada());
    assert!(intento(&mut n, "i2").aceptada(), "nivel 2: dos plazas");
    assert_eq!(n.plazas_de(1).count(), 2);
}

fn edificios(n: &mut Nucleo, t: i64, id: u64, cuantos: usize) -> usize {
    (0..cuantos).filter(|i| n.aplicar_en(t, admin(&format!("e{id}-{t}-{i}-{}", n.version()), Comando::AgrandarZona { asentamiento: id })).aceptada()).count()
}

#[test]
fn la_zona_solo_crece_con_edificios_hasta_el_techo_de_su_nivel() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 1, 60_000, 0, 1, false);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    n.avanzar_hasta(10 * MIN);
    assert_eq!(n.radio_zona(id), Some(24_000));
    assert_eq!(edificios(&mut n, 11 * MIN, id, 10), 3, "de 24 a 30: tres edificios, los demás ya no agrandan");
    assert_eq!(n.radio_zona(id), Some(30_000));
    let t = 12 * MIN;
    assert!(n.aplicar_en(t, admin("n2", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 2 })).aceptada());
    assert_eq!(n.radio_zona(id), Some(30_000));
    assert_eq!(edificios(&mut n, t, id, 12), 10, "techo 50");
    assert!(n.aplicar_en(t, admin("n3", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 })).aceptada());
    assert_eq!(edificios(&mut n, t, id, 12), 10, "techo 70");
    assert_eq!(n.radio_zona(id), Some(70_000));
    assert_eq!(codigo(&n.aplicar_en(t, admin("n1", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 1 }))), rechazos::NIVEL_INVALIDO);
    assert_eq!(codigo(&n.aplicar_en(t, admin("n9", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 9 }))), rechazos::NIVEL_INVALIDO);
}

fn mejor_fertilidad(n: &Nucleo, id: u64, m: &Mundo, p: Punto) -> i64 {
    let radio = n.lazos_zona(id).iter().flatten().map(|&v| v.dist(p)).max().expect("contorno");
    let en = |q: Punto| m.fertilidad_en(q.x, q.y);
    let muestras = (0..40).map(|i| {
        let (a, r) = (i as f64 / 40.0 * std::f64::consts::TAU, radio as f64 * (i % 5) as f64 / 5.0);
        Punto::new(p.x + (r * a.cos()) as i64, p.y + (r * a.sin()) as i64)
    });
    en(p).into_iter().chain(muestras.filter(|&q| n.en_zona(id, q)).filter_map(en)).max().unwrap() as i64 * 1_000_000 / 255
}

#[test]
fn las_granjas_rinden_con_la_mejor_fertilidad_de_la_zona() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 1, 60_000, 0, 1, false);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    let f = n.fertilidad_de_zona(id).unwrap();
    assert_eq!(f, mejor_fertilidad(&n, id, &m.0, p));
    assert!(f >= m.0.fertilidad_en(p.x, p.y).unwrap() as i64 * 1_000_000 / 255);
    assert!((0..=1_000_000).contains(&f));
    assert!(n.aplicar_en(0, admin("n3", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 })).aceptada());
    edificios(&mut n, MIN, id, 20);
    let r = n.radio_zona(id).unwrap();
    assert!(r > 24_000);
    assert_eq!(n.fertilidad_de_zona(id).unwrap(), mejor_fertilidad(&n, id, &m.0, p));
    assert_eq!(n.fertilidad_de_zona(id + 1_000), None, "sin plaza no hay fertilidad");
}

fn par(n: &mut Nucleo, m: &Mundo, d: i64, f: (u32, u32), t: i64) -> (u64, u64, Punto, Punto) {
    let pa = sitio(n, m, 2, 70_000, 0, f.0, false);
    let a = fundar_en(n, t, "pa", f.0, pa);
    for g in 0..360 {
        let pb = comun::real::hacia(pa, d, g);
        if n.viabilidad(pb, f.1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && !v.condenada) {
            let b = fundar_en(n, t, "pb", f.1, pb);
            return (a, b, pa, pb);
        }
    }
    panic!("sin sitio para la segunda plaza");
}

fn crecer_hasta_tocarse(n: &mut Nucleo, a: u64, b: u64, t: i64) -> (i64, i64) {
    for (id, x) in [(a, "na"), (b, "nb")] {
        assert!(n.aplicar_en(t, admin(x, Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 })).aceptada());
    }
    for i in 0..40 {
        let antes = n.radio_zona(a).unwrap() + n.radio_zona(b).unwrap();
        let ti = t + i * MIN;
        edificios(n, ti, if i % 2 == 0 { a } else { b }, 1);
        if !n.estado().contactos.is_empty() {
            return (ti, antes);
        }
    }
    panic!("las zonas no llegaron a tocarse");
}

#[test]
fn las_zonas_de_dos_facciones_se_anuncian_la_primera_vez_que_se_tocan() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let (a, b, pa, pb) = par(&mut n, &m.0, 100_000, (1, 2), 0);
    n.avanzar_hasta(30 * 24 * 60 * MIN);
    assert!(eventos(&n, "zona.frontera").is_empty());
    let (t, _) = crecer_hasta_tocarse(&mut n, a, b, 31 * 24 * 60 * MIN);
    let ev = eventos(&n, "zona.frontera");
    assert_eq!(ev, vec![(t, vec![a.min(b), a.max(b)])]);
    let punto = n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).find(|e| e.codigo == "zona.frontera").and_then(|e| e.punto).expect("lleva punto");
    let junto: std::collections::BTreeSet<Option<u64>> = [(-1_000, 0), (1_000, 0), (0, -1_000), (0, 1_000), (0, 0)].iter().map(|&(x, y)| [a, b].into_iter().find(|&id| n.en_zona(id, Punto::new(punto.x + x, punto.y + y)))).collect();
    assert!(junto.contains(&Some(a)) && junto.contains(&Some(b)), "el punto está en el borde común: {junto:?}");
    assert!(n.en_zona(a, pa) && n.en_zona(b, pb) && !n.en_zona(a, pb));
    let ra = n.radio_zona(a).unwrap();
    edificios(&mut n, t + MIN, a, 1);
    assert!(n.radio_zona(a).unwrap() > ra);
    assert_eq!(eventos(&n, "zona.frontera").len(), 1);
}

#[test]
fn las_zonas_de_la_misma_faccion_se_reparten_sin_frontera() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    n.aplicar_en(0, admin("nf", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }));
    let (a, b, pa, pb) = par(&mut n, &m.0, 100_000, (1, 1), 0);
    for (id, x) in [(a, "na"), (b, "nb")] {
        n.aplicar_en(0, admin(x, Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 }));
        edificios(&mut n, 0, id, 25);
    }
    assert_eq!((n.radio_zona(a), n.radio_zona(b)), (Some(70_000), Some(70_000)), "70 + 70 > 100: se llegan a tocar");
    assert!((0..=100).map(|k| Punto::new(pa.x + (pb.x - pa.x) * k / 100, pa.y + (pb.y - pa.y) * k / 100)).all(|q| !(n.en_zona(a, q) && n.en_zona(b, q))), "cada punto es de una sola ciudad");
    assert!(n.en_zona(a, pa) && n.en_zona(b, pb));
    assert!(eventos(&n, "zona.frontera").is_empty());
    assert!(n.estado().contactos.is_empty());
}

#[test]
fn las_parcelas_respetan_zona_y_exclusividad() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    n.aplicar_en(0, admin("n3", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 }));
    edificios(&mut n, 80 * MIN, id, 14);
    let mut tomadas = Vec::new();
    loop {
        let r = n.aplicar_en(80 * MIN, admin(&format!("p{}", tomadas.len()), Comando::ReclamarParcela { asentamiento: id }));
        match &r.resultado {
            Resultado::Aceptada => tomadas.push(r.creadas[0] as u32),
            Resultado::Rechazada { codigo, .. } => {
                assert_eq!(*codigo, rechazos::PARCELA_SIN_LIBRES);
                break;
            }
            otro => panic!("{otro:?}"),
        }
    }
    assert!(!tomadas.is_empty(), "un sitio verde tiene al menos una parcela");
    let parcelas = m.0.parcelas();
    for &i in &tomadas {
        let c = parcelas[i as usize].centro.unwrap();
        assert!(n.en_zona(id, Punto::new(c.x, c.y)));
    }
    assert_eq!(tomadas.len(), tomadas.iter().collect::<std::collections::BTreeSet<_>>().len());
    let primera = tomadas[0];
    assert!(n.aplicar_en(80 * MIN, admin("s", Comando::SoltarParcela { asentamiento: id, parcela: primera })).aceptada());
    assert!(!n.estado().parcelas_ocupadas.contains_key(&primera));
    assert_eq!(codigo(&n.aplicar_en(80 * MIN, admin("s2", Comando::SoltarParcela { asentamiento: id, parcela: primera }))), rechazos::PARCELA_AJENA);
    assert_eq!(codigo(&n.aplicar_en(80 * MIN, Peticion::nueva("ana", "p-usuario", Comando::ReclamarParcela { asentamiento: id }))), rechazos::NO_AUTORIZADO);
}

#[test]
fn la_viabilidad_avisa_pero_no_impide() {
    let m = con_mundo!();
    let n = nuevo(m);
    let c = campamento_en_claro(&n, &m.0);
    let en_campamento = n.viabilidad(c, 1).unwrap();
    assert_eq!(en_campamento.motivo, Some(territorio::Motivo::CercaDeCampamento));
    assert_eq!(en_campamento.color, territorio::Viabilidad::Rojo);
    let verde = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let v = n.viabilidad(verde, 1).unwrap();
    assert!(v.parcelas_libres > 0 && v.piedra > 0 && v.motivo.is_none());
}

#[test]
fn el_territorio_sobrevive_a_la_foto_y_al_registro() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m) };
    let hash = {
        let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let (a, b, ..) = par(&mut n, &m.0, 64_000, (1, 2), 0);
        let (t, _) = crecer_hasta_tocarse(&mut n, a, b, MIN);
        n.aplicar_en(t, admin("p", Comando::ReclamarParcela { asentamiento: a }));
        n.foto_ahora();
        edificios(&mut n, t + MIN, b, 3);
        n.avanzar_hasta(t + 60 * MIN);
        n.apagar().unwrap();
        (n.hash_estado(), n.estado().asentamientos.keys().map(|&id| n.lazos_zona(id)).collect::<Vec<_>>())
    };
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert_eq!(n.hash_estado(), hash.0, "foto + registro reconstruyen el mismo mundo");
    assert_eq!(n.estado().asentamientos.keys().map(|&id| n.lazos_zona(id)).collect::<Vec<_>>(), hash.1, "y la tierra, que no va en la foto, sale igual");
    assert_eq!(n.estado().asentamientos.len(), 2);
    assert_eq!(n.estado().contactos.len(), 1);
}

#[test]
fn el_contorno_que_recorta_una_vecina_que_crece_llega_a_lo_que_se_recuerda() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let (a, b, pa, pb) = par(&mut n, &m.0, 100_000, (1, 2), 0);
    for (id, x) in [(a, "pausa-a"), (b, "pausa-b")] {
        assert!(n.aplicar_en(0, admin(x, Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    }
    let (t, _) = crecer_hasta_tocarse(&mut n, a, b, MIN);
    let junto = (0..36).map(|k| comun::real::hacia(pa, 10_000, k * 10)).find(|&q| m.0.transitable_en(q.x, q.y) && q.dist(pb) > pa.dist(pb)).expect("tierra al otro lado de la vecina");
    let col = n.crear_ejercito(t, "carla", 3, junto, 500, 100_000).unwrap();
    let antes = n.lazos_zona(a);
    assert!(edificios(&mut n, t + MIN, b, 1) == 1 && n.lazos_zona(a) != antes, "la vecina recorta más a la primera, que no se toca");
    let lejos = (0..36).map(|k| comun::real::hacia(pa, 90_000, k * 10)).find(|&q| m.0.transitable_en(q.x, q.y) && m.1.ruta(junto, q, &rutas::Opciones::de_columna()).is_some()).expect("un destino lejos");
    assert!(n.aplicar_en(t + 2 * MIN, Peticion::nueva("carla", "irse", Comando::MarcharA { ejercito: col, destino: lejos })).aceptada());
    n.avanzar_hasta(t + 60 * MIN);
    let ficha = &n.estado().memoria.fichas[&3][&nucleo::memoria::Sitio::Plaza(a)];
    assert_eq!(*ficha.datos.zona, n.lazos_zona(a));
}

#[test]
fn la_plaza_se_proyecta_al_contrato() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 60_000, 0, 1, false);
    let id = fundar_en(&mut n, 5 * MIN, "a", 1, p);
    let a = &n.estado().asentamientos[&id];
    let e = nucleo::proyeccion::ficha_de_asentamiento(a, &n.lazos_zona(id), None);
    assert_eq!((e.id.as_str(), e.faccion_id.as_str(), e.nivel), (format!("as-{id}").as_str(), "f-1", 1));
    assert_eq!(e.radio_potencial, 24_000);
    let lazos: Vec<usize> = e.zona.iter().map(|l| l.puntos.len()).collect();
    assert_eq!(lazos, n.lazos_zona(id).iter().map(Vec::len).collect::<Vec<_>>(), "la ficha lleva el contorno de su tierra");
    assert!(lazos.iter().all(|&k| k >= 4));
    assert!(e.protegida_hasta_ms.is_some() && e.protegida_hasta_ms == a.protegida_hasta, "la ficha de fuera dice hasta cuándo está protegida (2026-11-11)");
}

#[test]
fn las_reglas_del_territorio_salen_de_los_bloques_del_documento() {
    let t = Reglas::default().territorio;
    assert_eq!((t.radio_inicial, t.crecimiento_por_edificio), (24_000, 2_000), "zona de 24 desde el 2026-11-23 (12 desde el 2026-11-05)");
    assert_eq!(t.techos, vec![30_000, 50_000, 70_000, 80_000, 90_000]);
    assert_eq!(t.separacion_plazas, 60_000, "2026-11-23: 60 u (20 desde el 2026-11-05, 10 el 2026-11-04, antes 30)");
    assert_eq!(t.exclusion_campamento, 60_000);
    assert_eq!(t.distancia_nodo, 10_000, "regla nueva del 2026-11-23 (12 hasta el 2026-11-25)");
}

#[test]
fn no_se_funda_a_menos_de_diez_de_un_nodo() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let mapa = nucleo::economia::Mapa::de(&m.0);
    let nodos: Vec<Punto> = mapa.nodos.iter().map(|x| x.pos).collect();
    let lejos_de_todos = |p: Punto, r: i64| nodos.iter().all(|q| q.dist(p) >= r);
    let (cerca, justo) = nodos
        .iter()
        .flat_map(|&c| (0..36).map(move |g| (c, g * 10)))
        .map(|(c, g)| (comun::real::hacia(c, 9_000, g), comun::real::hacia(c, 10_000, g), c))
        .find(|&(p, q, c)| {
            nodos.iter().filter(|&&o| o != c).all(|o| o.dist(p) >= 10_000 && o.dist(q) >= 10_000) && c.dist(q) >= 10_000
                && n.viabilidad(q, 1).is_some_and(|v| v.motivo.is_none())
                && n.viabilidad(p, 1).is_some_and(|v| v.motivo == Some(territorio::Motivo::CercaDeNodo))
        })
        .map(|(p, q, _)| (p, q))
        .expect("algún nodo con suelo fundable a 9 y a 10 u");
    assert!(!lejos_de_todos(cerca, 10_000) && lejos_de_todos(justo, 10_000));
    let e = n.crear_ejercito(0, "ana", 1, cerca, 500, 100_000).unwrap();
    assert!(n.aplicar_en(0, admin("c-nodo", Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    let rastro = n.hash_estado();
    assert_eq!(codigo(&n.aplicar_en(0, Peticion::nueva("ana", "f-nodo", Comando::Fundar { ejercito: e, calle: None }))), "fundacion.cerca_de_nodo");
    assert_eq!(n.hash_estado(), rastro, "el rechazo no deja rastro");
    fundar_en(&mut n, 0, "justo", 1, justo);
}

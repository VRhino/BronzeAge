mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::c;
use nucleo::{Carga, Comando, Dato, Estado, EventoNucleo, Nucleo, Peticion};
use tecnologia::estado::Primero;
use tecnologia::{Conjunto, Contador};

const DIA: Instante = 24 * 60 * MS_POR_MINUTO;
const SEMANA: Instante = 7 * DIA;

fn admin(n: &mut Nucleo, id: &str, c: Comando) {
    let r = n.aplicar_en(n.ahora(), Peticion::nueva("admin", id, c).de_admin());
    assert!(r.aceptada(), "{r:?}");
}

fn hechos(n: &Nucleo, codigo: &str) -> Vec<EventoNucleo> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
}

fn mundo_quieto() -> Nucleo {
    let mut n = comun::nucleo(10, 3);
    n.crear_ejercito(0, "ana", 1, c(2, 1), 500, 100_000).unwrap();
    n
}

#[test]
fn la_era_cambia_por_plazo_en_su_cita_global_y_la_ultima_no_tiene_cita() {
    let mut n = mundo_quieto();
    let r = n.estado().reglas.economia.tecnologia.clone();
    assert_eq!((n.tecnologia().era, n.orden_era()), (0, 1));
    admin(&mut n, "t", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["escudos_ligeros".into()] });
    assert_eq!(n.estado().era_en, Some(r.eras[0].plazo));
    let plazo_1 = r.eras[0].plazo;
    n.avanzar_hasta(plazo_1 - 1);
    assert!(hechos(&n, "era.comienza").is_empty());
    n.avanzar_hasta(plazo_1);
    let h = hechos(&n, "era.comienza");
    assert_eq!(h.len(), 1);
    assert!(h[0].publico && h[0].en == plazo_1);
    assert_eq!((h[0].dato("orden"), h[0].dato("porPlazo"), h[0].valores.clone()), (Some(2), Some(1), vec![("era", Dato::Texto(r.eras[1].id.clone()))]));
    assert_eq!((n.tecnologia().era, n.tecnologia().era_desde, n.orden_era()), (1, plazo_1, 2));
    assert_eq!(n.estado().era_en, Some(plazo_1 + r.eras[1].plazo));
    n.avanzar_hasta(plazo_1 + r.eras[1].plazo);
    assert_eq!((n.tecnologia().era, hechos(&n, "era.comienza").len()), (2, 2));
    let mut desde = plazo_1 + r.eras[1].plazo;
    for era in 2..4 {
        assert_eq!(n.estado().era_en, Some(desde + r.eras[era].plazo));
        desde += r.eras[era].plazo;
        n.avanzar_hasta(desde);
        assert_eq!(n.tecnologia().era as usize, era + 1);
    }
    assert_eq!(n.estado().era_en, None);
    n.avanzar_hasta(desde + 30 * SEMANA);
    assert_eq!(n.estado().cola.volcar().into_iter().map(|e| e.carga).collect::<Vec<_>>(), [Carga::Revision], "solo queda la revisión diaria de ciudades");
    assert_eq!(n.tecnologia().era, 4);
}

#[test]
fn un_mundo_sin_facciones_no_arma_la_cita_de_la_era() {
    let mut n = comun::nucleo(10, 3);
    n.avanzar_hasta(6 * SEMANA);
    assert_eq!((n.estado().era_en, n.eventos_en_cola(), n.tecnologia().era), (None, 0, 0));
}

fn guion(avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    let mut n = mundo_quieto();
    admin(&mut n, "t", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["escudos_ligeros".into(), "metalurgia_cobre".into()] });
    avanzar(&mut n, 5 * SEMANA + DIA);
    n
}

#[test]
fn la_era_es_la_misma_normal_acelerada_y_a_trozos() {
    let de_una = guion(&|n, t| n.avanzar_hasta(t));
    let a_trozos = guion(&|n, t| {
        let mut x = n.ahora();
        while x < t {
            x = (x + 7 * DIA / 3).min(t);
            n.avanzar_hasta(x);
        }
    });
    assert_eq!(de_una.hash_estado(), a_trozos.hash_estado());
    assert_eq!(de_una.tecnologia().era, 1);
}

#[test]
fn la_foto_lleva_el_estado_de_tecnologia_y_cada_campo_cambia_el_hash() {
    let mut n = mundo_quieto();
    admin(&mut n, "t", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["escudos_ligeros".into()] });
    let reglas = n.estado().reglas.clone();
    let mundo_hash = n.estado().mundo_hash.clone();
    let bytes = n.estado().serializar();
    assert!(bytes.starts_with(nucleo::FORMATO.as_bytes()));
    let vuelta = Estado::deserializar(&bytes, &reglas, &mundo_hash).unwrap();
    assert_eq!(vuelta.serializar(), bytes);
    assert_eq!((vuelta.tecnologia.clone(), vuelta.era_en), (n.estado().tecnologia.clone(), n.estado().era_en));
    assert!(vuelta.cola.volcar().iter().any(|e| e.carga == Carga::Era), "la cita de la Era viaja en la cola");


    type Cambio = (&'static str, Box<dyn Fn(&mut Estado)>);
    let cambios: Vec<Cambio> = vec![
        ("era", Box::new(|s| s.tecnologia.era += 1)),
        ("era_desde", Box::new(|s| s.tecnologia.era_desde += 1)),
        ("contador", Box::new(|s| s.tecnologia.contadores[Contador::BatallasLibradas.indice()] += 1)),
        ("otro contador", Box::new(|s| s.tecnologia.contadores[Contador::PlazasEnNivel3.indice()] += 1)),
        ("resto", Box::new(|s| s.tecnologia.restos[Contador::ExtraidoCobre.indice()] += 1)),
        ("logro", Box::new(|s| s.tecnologia.logros[3] = Some(9))),
        ("plazas al cumplir", Box::new(|s| s.tecnologia.plazas_al_cumplir[3] += 2)),
        ("primero", Box::new(|s| s.tecnologia.primeros[3] = Some(Primero { faccion: 2, en: 1 }))),
        ("primero.en", Box::new(|s| s.tecnologia.primeros.iter_mut().flatten().for_each(|p| p.en += 1))),
        ("cantadas", Box::new(|s| s.tecnologia.cantadas.poner(4))),
        ("aparecidas", Box::new(|s| s.tecnologia.por_faccion.get_mut(&1).unwrap().aparecidas.poner(5))),
        ("adoptadas", Box::new(|s| s.tecnologia.por_faccion.get_mut(&1).unwrap().adoptadas.quitar(0))),
        ("reveladas", Box::new(|s| s.tecnologia.por_faccion.get_mut(&1).unwrap().reveladas.poner(6))),
        ("otra Facción", Box::new(|s| {
            s.tecnologia.por_faccion.insert(2, tecnologia::TecnologiasFaccion { aparecidas: Conjunto(3), adoptadas: Conjunto(3), reveladas: Conjunto::VACIO });
        })),
        ("era_en", Box::new(|s| s.era_en = None)),
    ];
    let mut vistos = std::collections::HashSet::from([vuelta.hash()]);
    for (nombre, f) in cambios {
        let mut s = Estado::deserializar(&bytes, &reglas, &mundo_hash).unwrap();
        f(&mut s);
        assert!(vistos.insert(s.hash()), "el hash no cambió (o coincidió con otro cambio) al tocar {nombre}");
        let de_nuevo = Estado::deserializar(&s.serializar(), &reglas, &mundo_hash).unwrap();
        assert_eq!(de_nuevo.serializar(), s.serializar(), "{nombre} da la vuelta");
    }
}

#[test]
fn fijar_tecnologias_las_hace_aparecer_y_adoptar_sin_quitar_lo_aparecido_y_la_descubridora_es_la_primera() {
    let mut n = mundo_quieto();
    n.crear_ejercito(0, "beto", 2, c(5, 1), 500, 100_000).unwrap();
    let rt = n.estado().reglas.economia.tecnologia.clone();
    let cobre = rt.buscar("metalurgia_cobre").unwrap();
    admin(&mut n, "t1", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["metalurgia_cobre".into()] });
    n.avanzar_hasta(MS_POR_MINUTO);
    admin(&mut n, "t2", Comando::FijarTecnologias { faccion: 2, tecnologias: vec!["metalurgia_cobre".into()] });
    assert_eq!(n.tecnologia().primeros[cobre as usize], Some(Primero { faccion: 1, en: 0 }), "la primera que la tuvo");
    admin(&mut n, "t3", Comando::FijarTecnologias { faccion: 1, tecnologias: vec![] });
    let f1 = n.tecnologia().de(&rt, 1);
    assert!(f1.aparecidas.contiene(cobre) && !f1.adoptadas.contiene(cobre) && f1.adoptadas == rt.de_arranque);
    assert!(f1.adoptadas.es_subconjunto_de(f1.aparecidas));
    assert!(!n.tiene_tecnologia(1, "metalurgia_cobre") && n.tiene_tecnologia(2, "metalurgia_cobre") && n.tiene_tecnologia(1, "leva_comunal"));
    assert!(n.tecnologia().logros.iter().all(Option::is_none) && n.tecnologia().era == 0);
}

#[test]
fn el_record_de_plazas_por_nivel_actual_sube_con_el_indice_y_no_baja() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let a = nucleo::Arranque { reglas: comun::reglas(), ajustes: nucleo::Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
    let mut n = Nucleo::nuevo(a);
    let p1 = comun::real::sitio_rico(&n, &m.0, 0, 1);
    let x = comun::real::fundar(&mut n, "ana", 1, p1);
    let p2 = comun::real::sitio_rico(&n, &m.0, 3, 2);
    let y = comun::real::fundar(&mut n, "beto", 2, p2);
    let record = |n: &Nucleo, c: Contador| n.tecnologia().contador(c);
    assert_eq!((n.plazas_en_nivel(1), n.plazas_en_nivel(2), record(&n, Contador::PlazasEnNivel2)), (2, 0, 0));
    admin(&mut n, "n1", Comando::FijarNivelAsentamiento { asentamiento: x, nivel: 3 });
    assert_eq!((n.plazas_en_nivel(2), n.plazas_en_nivel(3), record(&n, Contador::PlazasEnNivel2), record(&n, Contador::PlazasEnNivel3)), (1, 1, 1, 1));
    admin(&mut n, "n2", Comando::FijarNivelAsentamiento { asentamiento: y, nivel: 2 });
    assert_eq!((n.plazas_en_nivel(2), n.plazas_en_nivel(3), record(&n, Contador::PlazasEnNivel2), record(&n, Contador::PlazasEnNivel3)), (2, 1, 2, 1));
    let reglas = n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&n.estado().serializar(), &reglas, m.0.hash()).unwrap();
    assert_eq!(vuelta.tecnologia.contador(Contador::PlazasEnNivel2), 2);
}

#[test]
fn las_ciudades_activas_se_fijan_al_tercer_dia_y_solo_bajan() {
    use nucleo::proyeccion::propios::{estado_tecnologia, Espectador};
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let a = nucleo::Arranque { reglas: comun::sin_bandidos_que_aparecen(comun::reglas()), ajustes: nucleo::Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
    let mut n = Nucleo::nuevo(a);
    let pendiente = |n: &Nucleo, c: Contador| n.tecnologia().umbral_pendiente(&n.estado().reglas.economia.tecnologia, c);
    let vigente = |n: &Nucleo| n.tecnologia().ciudades[0];
    let p1 = comun::real::sitio_rico(&n, &m.0, 0, 1);
    comun::real::fundar(&mut n, "ana", 1, p1);
    let p2 = comun::real::sitio_rico(&n, &m.0, 3, 2);
    comun::real::fundar(&mut n, "beto", 2, p2);
    let beto = n.faccion(2).unwrap().rey.unwrap();
    n.avanzar_hasta(3 * DIA - 1);
    assert_eq!((vigente(&n), pendiente(&n, Contador::BandidosCampamentosDestruidos)), (None, None), "sin cifra no hay umbral por ciudad");
    assert_eq!(pendiente(&n, Contador::ConquistasConMurallaCompleta), Some(1), "las hazañas, sí");
    assert_eq!(estado_tecnologia(&n, Espectador::Heroe(None)).ciudades_activas, [0, 0, 0, 0, 0]);
    n.avanzar_hasta(3 * DIA);
    assert_eq!((vigente(&n), pendiente(&n, Contador::BandidosCampamentosDestruidos)), (Some(2), Some(40)), "20 × 2");
    assert_eq!(pendiente(&n, Contador::ExtraidoPiedra), Some(300_000), "150.000 × 2");
    let publico = estado_tecnologia(&n, Espectador::Heroe(None));
    assert_eq!(publico.ciudades_activas, [2, 0, 0, 0, 0]);
    let de = |c: &str| publico.logros_pendientes.iter().filter(|l| l.contador == c).map(|l| l.umbral).collect::<Vec<_>>();
    assert_eq!((de("bandidos.campamentosDestruidos"), de("extraido.cobre"), de("asedios.resistidosConResidentes")), (vec![40], vec![2_000, 4_000], vec![]), "las de otra Era aún no tienen cifra");
    let p3 = comun::real::sitio_rico(&n, &m.0, 1, 3);
    comun::real::fundar(&mut n, "cira", 3, p3);
    n.avanzar_hasta(6 * DIA);
    assert_eq!(vigente(&n), Some(2), "fundar a mitad de Era no sube ninguna cifra");
    let cira = n.faccion(3).unwrap().rey.unwrap();
    for (cuenta, heroe) in [("beto", beto), ("cira", cira)] {
        let r = n.aplicar_en(n.ahora(), Peticion::nueva(cuenta, "fuera", Comando::CerrarSesion { heroe }));
        assert!(r.aceptada(), "{r:?}");
    }
    n.avanzar_hasta(13 * DIA);
    assert_eq!(vigente(&n), Some(2), "a los 7 días aún cuentan");
    n.avanzar_hasta(14 * DIA);
    assert_eq!(vigente(&n), Some(1), "con 8 días sin conexión ya no, y la cifra baja");
    assert_eq!(pendiente(&n, Contador::BandidosCampamentosDestruidos), Some(20));
    for (cuenta, heroe) in [("beto", beto), ("cira", cira)] {
        let r = n.aplicar_en(n.ahora(), Peticion::nueva(cuenta, "dentro", Comando::Conectarse { heroe }));
        assert!(r.aceptada(), "{r:?}");
    }
    let plazo = estado_tecnologia(&n, Espectador::Heroe(None)).era_plazo_hasta_ms.expect("la Era I tiene plazo");
    n.avanzar_hasta(plazo + 3 * DIA);
    assert_eq!(n.tecnologia().era, 1);
    assert_eq!(estado_tecnologia(&n, Espectador::Heroe(None)).ciudades_activas, [1, 3, 0, 0, 0], "cada Era conserva la suya");
}

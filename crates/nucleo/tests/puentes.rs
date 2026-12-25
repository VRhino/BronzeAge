mod comun;

use asentamiento::{Recurso, Tipo};
use base::Punto;
use comun::real::{fundar, hacia, M};
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Relacion, Respuesta, Resultado};

const HORA: i64 = 3_600_000;

fn arranque(m: &M) -> Arranque {
    Arranque { reglas: comun::sin_bandidos_que_aparecen(Reglas::default()), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn plaza_con_rio(m: &M) -> (Nucleo, u64, Punto) {
    let vacio = Nucleo::nuevo(arranque(m));
    let puntos = m.0.rios().iter().flat_map(|r| r.puntos.iter().step_by(12)).map(|v| Punto::new(v.x, v.y));
    let sitios = puntos.flat_map(|q| (0..6).map(move |g| hacia(q, 2_200, g * 60))).filter(|&p| vacio.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none()));
    for p in sitios.take(60) {
        let mut n = Nucleo::nuevo(arranque(m));
        let id = fundar(&mut n, "ana", 1, p);
        let alcanza = n.vista_ciudad(id).unwrap().radio_ul / trazado::CELDA_UL;
        let cabezas = n.ciudad(id).unwrap().agua().and_then(|a| a.cabezas_de_puente());
        if cabezas.is_some_and(|[cerca, _]| cerca.iter().all(|c| c.col * c.col + c.row * c.row <= alcanza * alcanza)) {
            return (n, id, p);
        }
    }
    panic!("ninguna ciudad de río llega a su puente");
}

fn ok(n: &mut Nucleo, i: &str, c: Comando) -> Respuesta {
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", i, c).de_admin());
    assert!(r.aceptada(), "{r:?}");
    r
}

fn fuera_de_la_ciudad(m: &M, centro: Punto, orilla: Punto, otra: Punto) -> Punto {
    let lejos = orilla.dist(otra);
    let paso = |k: i64| Punto::new(orilla.x + (orilla.x - otra.x) * k * 500 / lejos, orilla.y + (orilla.y - otra.y) * k * 500 / lejos);
    (1..60).map(paso).find(|&q| q.dist(centro) > 9_000 && m.0.transitable_en(q.x, q.y)).expect("hay tierra tras la cabeza del puente")
}

#[test]
fn el_puente_se_construye_a_nivel_3_y_solo_lo_cruza_quien_puede() {
    let m = con_mundo!();
    let (mut n, id, p) = plaza_con_rio(m);
    let ana = |i: &str| comun::como_dueno(Peticion::nueva("ana", i, Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Puente }));
    let t = n.ahora();
    assert_eq!(codigo(&n.aplicar_en(t, ana("pronto"))), rechazos::OBRA_NIVEL_INSUFICIENTE);
    ok(&mut n, "a1", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true });
    ok(&mut n, "a2", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 3 });
    let llenar = |n: &mut Nucleo, i: &str| {
        for recurso in [Recurso::Madera, Recurso::Piedra, Recurso::Trigo] {
            let t = n.ahora();
            n.aplicar_en(t, Peticion::nueva("admin", &format!("{i}-{recurso:?}"), Comando::DarRecursos { asentamiento: id, recurso, cantidad: 60_000_000 }).de_admin());
        }
    };
    llenar(&mut n, "antes");
    ok(&mut n, "almacen", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Almacen });
    n.avanzar_hasta(t + 12 * HORA);
    llenar(&mut n, "despues");
    let t = n.ahora();
    let r = n.aplicar_en(t, ana("puente"));
    assert!(r.aceptada(), "{r:?}");
    assert!(!n.ciudad(id).unwrap().agua().unwrap().puente_hecho());
    assert_eq!(codigo(&n.aplicar_en(t, ana("otro"))), rechazos::OBRA_UNICO);

    let cabezas = n.ciudad(id).unwrap().agua().unwrap().cabezas_de_puente().unwrap();
    let [a, b] = cabezas.map(|[u, v]| Punto::new(p.x + (u.col + v.col + 1) as i64 * 91, p.y + (u.row + v.row + 1) as i64 * 91));
    let (desde, hasta) = (fuera_de_la_ciudad(m, p, a, b), fuera_de_la_ciudad(m, p, b, a));
    let cruza = |n: &mut Nucleo, quien: &str, faccion: u32| {
        let t = n.ahora();
        let e = n.crear_ejercito(t, quien, faccion, desde, 500, 100_000).unwrap();
        let r = n.aplicar_en(t, Peticion::nueva(quien, &format!("cruza-{e}"), Comando::MarcharA { ejercito: e, destino: hasta }));
        r.aceptada() && [a, b].iter().all(|c| n.ejercito(e).unwrap().plan.vertices.iter().any(|v| v.p == *c))
    };
    assert!(!cruza(&mut n, "ana", 1), "en obras no se cruza");
    n.avanzar_hasta(t + 12 * HORA);
    assert!(n.ciudad(id).unwrap().agua().unwrap().puente_hecho());
    assert!(cruza(&mut n, "ana2", 1), "los de la ciudad");
    assert!(!cruza(&mut n, "beto", 2), "los demás dan la vuelta");
    ok(&mut n, "alianza", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Alianza) });
    assert!(cruza(&mut n, "beto2", 2), "los aliados");
}

mod comun;
use comun::real::{self, sitio_rico};
use contrato::v1::RecompensaMision;
use base::UNIDAD;
use militar::heroe::Controlador;
use nucleo::misiones::Dueno;
use nucleo::proyeccion::{interior, propios};
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas};

macro_rules! con_mundo {
    () => {
        match real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn nucleo(m: &real::M) -> Nucleo {
    Nucleo::nuevo(Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) })
}

fn recurso(clave: &str, cantidad: i64) -> RecompensaMision {
    RecompensaMision { tipo: "recurso".into(), clave: clave.into(), cantidad }
}

#[test]
fn la_cadena_de_heroe_lleva_su_lista_y_ninguna_fija() {
    let m = con_mundo!();
    let mut n = nucleo(m);
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("ana", "h", Comando::CrearHeroe { cuenta: "ana".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }));
    assert!(r.aceptada(), "{r:?}");
    let vistas = propios::misiones(&n, Dueno::Heroe(r.creadas[0]));
    let h1 = vistas.iter().find(|v| v.id == "H1").expect("H1 está activa");
    assert_eq!((h1.participacion, h1.recompensa_experiencia), (0, 0));
    assert_eq!(h1.recompensas, [RecompensaMision { tipo: "tropa".into(), clave: "milicia_lanceros".into(), cantidad: 25 }]);
}

#[test]
fn la_plaza_y_la_faccion_llevan_su_fija_y_su_lista() {
    let m = con_mundo!();
    let mut n = nucleo(m);
    let p = sitio_rico(&n, &m.0, 0, 1);
    let a = real::fundar(&mut n, "ana", 1, p);
    let plaza = interior::asentamiento(&n, a).unwrap();
    let a1 = plaza.misiones.iter().find(|v| v.id == "A1").expect("A1 está activa");
    assert_eq!((a1.participacion, a1.recompensa_experiencia), (10, 0));
    assert_eq!(a1.recompensas, [recurso("trigo", 30 * UNIDAD)]);
    let faccion = propios::faccion(&n, 1);
    let f1 = faccion.misiones.iter().find(|v| v.id == "F1").expect("F1 está activa");
    assert_eq!((f1.participacion, f1.recompensa_experiencia), (0, 10 * UNIDAD));
    assert!(f1.recompensas.is_empty());
}

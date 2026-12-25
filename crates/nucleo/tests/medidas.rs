mod comun;

use base::{Punto, MS_POR_MINUTO};
use comun::cerco::{acabar, asaltar};
use comun::real::{sitio_rico, M};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Respuesta};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

fn abrir(m: &M, dir: &Path, medidas: bool) -> Nucleo {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let ajustes = Ajustes { medidas, latido_ms: 0, ..Ajustes::default() };
    let ar = Arranque { reglas, ajustes, semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
    Nucleo::con_persistencia(ar, dir, Default::default()).expect("abre")
}

fn ok(n: &mut Nucleo, actor: &str, c: Comando) -> Respuesta {
    let p = Peticion::nueva(actor, &format!("m{}", n.version()), c);
    let r = n.aplicar_en(n.ahora(), if actor == "admin" { p.de_admin() } else { p });
    assert!(r.aceptada(), "{r:?}");
    r
}

fn fundar(n: &mut Nucleo, m: &M, dueno: &str, faccion: u32) -> (u64, Punto) {
    let p = sitio_rico(n, &m.0, 0, faccion);
    let e = n.crear_ejercito(n.ahora(), dueno, faccion, p, 500, 100_000).expect("columna");
    ok(n, "admin", Comando::DarCaravanaFundacion { ejercito: e });
    (ok(n, dueno, Comando::Fundar { ejercito: e, calle: None }).creadas[0], p)
}

fn crear(n: &mut Nucleo, cuenta: &str, controlador: Controlador) -> u64 {
    ok(n, cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
}

fn lineas(dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join("medidas.jsonl")).expect("hay medidas").lines().map(|l| serde_json::from_str(l).expect("cada línea es JSON")).collect()
}

fn hechos<'a>(ls: &'a [Value], codigo: &str) -> Vec<(&'a Value, &'a Value)> {
    ls.iter().flat_map(|l| l["hechos"].as_array().expect("lista").iter().map(move |h| (l, h))).filter(|(_, h)| h["codigo"] == codigo).collect()
}

fn ordenes<'a>(ls: &'a [Value], nombre: &str) -> Vec<&'a Value> {
    ls.iter().map(|l| &l["orden"]).filter(|o| o["nombre"] == nombre).collect()
}

#[test]
fn un_cerco_entero_queda_medido_y_un_corte_solo_repite_lo_ya_escrito() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().expect("directorio temporal");
    let mut n = abrir(m, dir.path(), true);
    let ana = crear(&mut n, "ana", Controlador::Humano);
    let bot = crear(&mut n, "bot", Controlador::Bot);
    let (casa, _) = fundar(&mut n, m, "rey", 1);
    let (plaza, p) = fundar(&mut n, m, "bea", 2);
    let columna = n.crear_ejercito(n.ahora(), "leo", 1, Punto::new(p.x + 3_000, p.y), 500, 100_000).expect("columna");
    let leo = n.ejercito(columna).expect("existe").columna.lider;
    let casa = casa as u32;
    ok(&mut n, "admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    ok(&mut n, "admin", Comando::FijarResidencia { heroe: ana, residencia: Some(Residencia::Asentamiento(casa)) });
    ok(&mut n, "admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(casa) });
    ok(&mut n, "admin", Comando::DarEscuadra { heroe: leo, tropa: Tropa::EspadachinesBronce, cantidad: 5 });
    let fin = n.protegida_hasta(plaza).expect("recién fundada");
    n.avanzar_hasta(fin);
    let escuadras = n.heroe(ana).expect("existe").heroe.escuadras.iter().map(|e| e.id).take(1).collect();
    let ejercito = ok(&mut n, "ana", Comando::SalirAlMundo { asentamiento: casa.into(), heroe: ana, escuadras, carga: vec![] }).creadas[0];
    ok(&mut n, "ana", Comando::MarcharA { ejercito, destino: Punto::new(p.x + 3_000, p.y) });
    n.avanzar_hasta(fin + 6 * 60 * MS_POR_MINUTO);
    let batalla = asaltar(&mut n, "leo", leo, plaza);
    let cerco = n.cercos_de(plaza).next().expect("plantado").id;
    ok(&mut n, "ana", Comando::EntrarEnCerco { cerco, heroe: ana });
    ok(&mut n, "ana", Comando::Desconectarse { heroe: ana });
    acabar(&mut n, batalla);
    n.esperar_fotos();

    let antes = lineas(dir.path());
    let creados: Vec<_> = hechos(&antes, "heroe.creado").iter().map(|(l, h)| (h["datos"]["heroe"].as_u64(), l["orden"]["heroe"].as_u64())).collect();
    assert_eq!(creados, [(Some(ana), Some(ana)), (Some(bot), None)], "la orden de un bot no se apunta");
    assert_eq!(ordenes(&antes, "Desconectarse")[0]["heroe"], ana);
    let ayuda = ordenes(&antes, "EntrarEnCerco");
    assert_eq!((ayuda.len(), &ayuda[0]["heroe"], &ayuda[0]["cerco"], &ayuda[0]["faccion"], &ayuda[0]["plaza"]), (1, &ana.into(), &cerco.into(), &1.into(), &casa.into()));
    assert_eq!(hechos(&antes, "cerco.plantado")[0].1["datos"]["cerco"], cerco);
    let asalto = hechos(&antes, "combate.asedio_conquista");
    let batalla = &asalto[0].0["batallas"][0];
    assert_eq!((asalto.len(), &batalla["ganaAtacante"], &batalla["bandidos"]), (1, &true.into(), &Value::Null));
    assert!(batalla["atacantes"].as_array().is_some_and(|a| a.contains(&leo.into())), "{batalla}");
    let fin = hechos(&antes, "cerco.acabado");
    assert_eq!((fin.len(), &fin[0].1["datos"]["cerco"], &fin[0].1["datos"]["motivo"]), (1, &cerco.into(), &5.into()));

    drop(n);
    let mut n = abrir(m, dir.path(), true);
    ok(&mut n, "ana", Comando::Conectarse { heroe: ana });
    n.apagar().expect("apaga");
    let despues = lineas(dir.path());
    let (viejas, nuevas) = despues.split_at(antes.len());
    assert_eq!(viejas, antes);
    assert_eq!(nuevas.last().expect("hay más")["orden"]["nombre"], "Conectarse");
    for l in &nuevas[..nuevas.len() - 1] {
        assert!(antes.contains(l), "al recuperar solo se repite lo ya escrito: {l}");
    }
}

#[test]
fn sin_pedirlo_no_se_mide() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().expect("directorio temporal");
    let mut n = abrir(m, dir.path(), false);
    crear(&mut n, "ana", Controlador::Humano);
    n.apagar().expect("apaga");
    assert!(!dir.path().join("medidas.jsonl").exists());
}

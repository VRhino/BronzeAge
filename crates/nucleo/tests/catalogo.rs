use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FUENTES: [&str; 2] = ["src", "../comercio/src"];
const AVISOS: [&str; 3] = ["reloj.cambiado", "vista.invalida", "vista.sin_derecho"];

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn es_codigo(s: &str) -> bool {
    s.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '.') && s.matches('.').count() == 1)
}

fn ficheros(dir: &Path, salida: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            ficheros(&p, salida);
        } else if p.extension().is_some_and(|x| x == "rs") && p.file_name().is_some_and(|n| n != "datos.rs") {
            salida.push(p);
        }
    }
}

fn emitidos() -> BTreeSet<String> {
    let mut rs = Vec::new();
    FUENTES.iter().for_each(|f| ficheros(&raiz().join(f), &mut rs));
    let mut codigos = BTreeSet::new();
    for p in rs {
        for linea in std::fs::read_to_string(&p).unwrap().lines() {
            let l = linea.trim_start();
            if l.starts_with("pub const ") && l.contains(": &str = \"") || l.starts_with("//") {
                continue;
            }
            codigos.extend(l.split('"').skip(1).step_by(2).filter(|s| es_codigo(s) && !AVISOS.contains(s)).map(str::to_owned));
        }
    }
    codigos
}

fn catalogo() -> BTreeMap<String, String> {
    let dir = raiz().join("../../Docs/Mechanics");
    let mut cat = BTreeMap::new();
    for e in std::fs::read_dir(&dir).unwrap().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "md") {
            continue;
        }
        let texto = std::fs::read_to_string(&p).unwrap();
        let Some((_, resto)) = texto.split_once("<!-- eventos -->") else { continue };
        let bloque = resto.split_once("<!-- /eventos -->").expect("el bloque se cierra").0;
        let json = bloque.trim().trim_start_matches("```json").trim_end_matches("```");
        let codigos: Vec<String> = serde_json::from_str(json).unwrap_or_else(|e| panic!("el bloque de {} no es una lista: {e}", p.display()));
        let doc = p.file_stem().unwrap().to_string_lossy().into_owned();
        for c in codigos {
            assert!(es_codigo(&c), "{c} (en {doc}) no es un código `familia.nombre`");
            if let Some(otro) = cat.insert(c.clone(), doc.clone()) {
                panic!("{c} está en el catálogo de {otro} y en el de {doc}");
            }
        }
    }
    cat
}

#[test]
fn todo_codigo_que_emite_el_nucleo_esta_en_el_catalogo_de_mechanics() {
    let (emitidos, cat) = (emitidos(), catalogo());
    assert!(emitidos.len() > 200 && emitidos.contains("ejercito.llega") && emitidos.contains("cronica.entrada"), "la lectura del código encuentra los hechos: {}", emitidos.len());
    let fuera: Vec<&String> = emitidos.iter().filter(|c| !cat.contains_key(*c)).collect();
    assert!(fuera.is_empty(), "códigos que el núcleo emite y ningún documento de Docs/Mechanics cataloga (bloque `<!-- eventos -->`): {fuera:?}");
}

#[test]
fn lo_que_el_catalogo_tiene_y_el_nucleo_no_emite_es_paridad_pendiente() {
    let (emitidos, cat) = (emitidos(), catalogo());
    let paridad = std::fs::read_to_string(raiz().join("../../Docs/Mecanicas a desarrollar.md")).unwrap();
    let pendientes: Vec<(&String, &String)> = cat.iter().filter(|(c, _)| !emitidos.contains(*c)).collect();
    let sin_fila: Vec<&(&String, &String)> = pendientes.iter().filter(|(c, _)| !paridad.contains(&format!("`{c}`"))).collect();
    assert!(sin_fila.is_empty(), "códigos del catálogo que el núcleo no emite sin su fila de paridad en «Mecanicas a desarrollar»: {sin_fila:?}");
    eprintln!("{} códigos en el catálogo, {} emitidos, {} pendientes", cat.len(), emitidos.len(), pendientes.len());
}

fn rechazos_del_codigo() -> Vec<(String, String)> {
    let fuente = std::fs::read_to_string(raiz().join("src/comando/rechazos.rs")).unwrap();
    fuente
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub const "))
        .map(|c| {
            let (constante, resto) = c.split_once(':').expect("una constante");
            (resto.split('"').nth(1).expect("su código").to_owned(), constante.to_owned())
        })
        .collect()
}

#[test]
fn cada_rechazo_del_nucleo_esta_en_el_catalogo_de_rechazos() {
    let doc = std::fs::read_to_string(raiz().join("../../Docs/Coordinacion/07_Catalogo_de_Rechazos.md")).unwrap();
    let filas: Vec<(String, String)> = doc
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let trozos: Vec<&str> = l.split('`').collect();
            assert!(trozos.len() >= 5 && l.trim_end().split(" | ").count() >= 3, "una fila sin código, constante o descripción: {l}");
            (trozos[1].to_owned(), trozos[3].to_owned())
        })
        .collect();
    let codigo = rechazos_del_codigo();
    let (en_doc, en_codigo): (BTreeSet<_>, BTreeSet<_>) = (filas.iter().collect(), codigo.iter().collect());
    assert_eq!(en_codigo.difference(&en_doc).collect::<Vec<_>>(), Vec::<&&(String, String)>::new(), "rechazos sin fila en 07_Catalogo_de_Rechazos.md");
    assert_eq!(en_doc.difference(&en_codigo).collect::<Vec<_>>(), Vec::<&&(String, String)>::new(), "filas de 07_Catalogo_de_Rechazos.md que no están en el código");
    let unicos: BTreeSet<&str> = codigo.iter().map(|(c, _)| c.as_str()).collect();
    assert!(unicos.len() > 300 && unicos.contains("no_autorizado") && unicos.contains("guerra.confirmar"), "{} rechazos", unicos.len());
    assert_eq!((unicos.len(), unicos.len()), (codigo.len(), filas.len()), "un código en dos constantes o en dos filas");
}

#[test]
fn no_queda_ninguna_orden_hecho_ni_parametro_de_trueque() {
    let mut fuentes = Vec::new();
    for dir in FUENTES {
        ficheros(&raiz().join(dir), &mut fuentes);
    }
    fuentes.extend(["orders", "entities", "common", "session"].map(|n| raiz().join(format!("../../proto/bronzeage/v1/{n}.proto"))));
    let mut restos: Vec<String> = Vec::new();
    for f in &fuentes {
        for l in std::fs::read_to_string(f).unwrap().lines() {
            let l = l.split("//").next().unwrap_or_default();
            if l.to_lowercase().contains("trueque") && !l.trim_start().starts_with("reserved") && !l.contains("orden_forma_invalida") && !l.contains("ORDEN_FORMA_INVALIDA") && !l.contains("fn ") {
                restos.push(format!("{}: {}", f.display(), l.trim()));
            }
        }
    }
    let bloques = std::fs::read_to_string(raiz().join("../../Docs/Mechanics/Comercio_Caravanas.md")).unwrap().replace('\r', "");
    restos.extend(bloques.split("<!-- parametros:").skip(1).filter_map(|b| b.split("```").nth(1)).filter(|b| b.to_lowercase().contains("trueque")).map(str::to_owned));
    assert!(restos.is_empty(), "quedan restos del trueque:\n{}", restos.join("\n"));
}

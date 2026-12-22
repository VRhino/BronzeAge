use std::fs;
use std::path::{Path, PathBuf};

const CAMPOS: [&str; 13] = ["ofertas", "contratos", "fichas", "esperas", "terminados", "cesiones", "mando", "prioridad_sequito", "lealtad", "renovacion_auto", "fijado", "contigo", "elecciones"];

fn fuentes(dir: &Path, v: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            fuentes(&p, v);
        } else if p.extension().is_some_and(|x| x == "rs") {
            v.push(p);
        }
    }
}

fn lineas(p: &Path) -> Vec<(usize, String)> {
    let s = fs::read_to_string(p).unwrap();
    s.lines().enumerate().map(|(i, l)| (i + 1, l.to_owned())).collect()
}

fn codigo(l: &str) -> &str {
    let t = l.trim_start();
    if t.starts_with("//") {
        return "";
    }
    l.split("//").next().unwrap_or("")
}

fn nombra(l: &str, nombre: &str, llamada: bool) -> bool {
    let es_id = |c: char| c.is_alphanumeric() || c == '_';
    l.match_indices(nombre).any(|(i, _)| {
        let antes = l[..i].chars().next_back().is_none_or(|c| !es_id(c));
        let resto = &l[i + nombre.len()..];
        antes && resto.chars().next().is_none_or(|c| !es_id(c)) && (!llamada || resto.starts_with('('))
    })
}

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn relativo(p: &Path) -> String {
    p.strip_prefix(raiz()).unwrap().to_string_lossy().replace('\\', "/")
}

fn lee_estado(l: &str) -> bool {
    l.match_indices(".contratos.").any(|(i, _)| {
        let antes = &l[..i];
        let resto = &l[i + ".contratos.".len()..];
        !antes.ends_with("economia") && CAMPOS.iter().any(|c| nombra(resto.split(|x: char| !(x.is_alphanumeric() || x == '_')).next().unwrap_or(""), c, false))
    })
}

fn visible_fuera(l: &str) -> bool {
    let t = l.trim_start();
    ["pub ", "pub(crate) ", "pub(in crate::nucleo) "].iter().any(|p| t.starts_with(p)) && !t.starts_with("pub(in crate::nucleo) mod puerta;")
}

#[test]
fn nadie_de_fuera_lee_el_estado_de_contratos() {
    let mut v = Vec::new();
    fuentes(&raiz(), &mut v);
    let mut fallos = Vec::new();
    for p in v {
        let r = relativo(&p);
        if r.starts_with("nucleo/contratos/") || r.starts_with("nucleo/sequito/") || ["estado.rs", "codec_contratos.rs", "proyeccion/mercenarios.rs"].contains(&r.as_str()) {
            continue;
        }
        for (n, l) in lineas(&p) {
            if lee_estado(codigo(&l)) {
                fallos.push(format!("{r}:{n}: regla 1, fuera del subsistema no se lee el estado de contratos: pregunta por la puerta de `contratos/` o de `sequito/`\n    {}", l.trim()));
            }
        }
    }
    assert!(fallos.is_empty(), "\n{}", fallos.join("\n"));
}

#[test]
fn solo_la_puerta_es_visible_fuera_de_su_bloque() {
    let mut fallos = Vec::new();
    for bloque in ["contratos", "sequito"] {
        let mut v = Vec::new();
        fuentes(&raiz().join("nucleo").join(bloque), &mut v);
        assert!(v.iter().any(|p| p.ends_with("puerta.rs")), "{bloque}/puerta.rs no existe");
        for p in v {
            if p.ends_with("puerta.rs") {
                continue;
            }
            let es_mod = p.ends_with("mod.rs");
            for (n, l) in lineas(&p) {
                let c = codigo(&l);
                if visible_fuera(c) || (es_mod && c.trim_start().starts_with("pub(super) ")) {
                    fallos.push(format!("{}:{n}: regla 2, lo visible fuera de {bloque}/ va en {bloque}/puerta.rs; aquí, a lo sumo `pub(super)`\n    {}", relativo(&p), l.trim()));
                }
            }
        }
    }
    assert!(fallos.is_empty(), "\n{}", fallos.join("\n"));
}

#[test]
fn contratos_no_conoce_al_sequito() {
    let puerta = lineas(&raiz().join("nucleo/sequito/puerta.rs"));
    let mut funciones = Vec::new();
    for (_, l) in &puerta {
        let t = codigo(l).trim_start();
        if let Some(i) = t.find(" fn ") {
            if t.starts_with("pub") {
                funciones.push(t[i + 4..].split('(').next().unwrap().trim().to_owned());
            }
        }
    }
    assert!(!funciones.is_empty(), "sequito/puerta.rs no declara ninguna función");
    let mut v = Vec::new();
    fuentes(&raiz().join("nucleo/contratos"), &mut v);
    let mut fallos = Vec::new();
    for p in v {
        let ls = lineas(&p);
        for (i, (n, l)) in ls.iter().enumerate() {
            let c = codigo(l);
            let nombra_sequito = nombra(c, "sequito", false) && (c.contains("sequito::") || c.contains("mod sequito"));
            let llama = funciones.iter().find(|f| nombra(c, f, true));
            let atajo = l.contains("shortcut:") || (i > 0 && ls[i - 1].1.contains("shortcut:"));
            if (nombra_sequito || llama.is_some()) && !atajo {
                let que = llama.map_or("nombra a `sequito`".to_owned(), |f| format!("llama a `{f}`, de la puerta del Séquito"));
                fallos.push(format!("{}:{n}: regla 3, `contratos/` no usa al Séquito ({que}); si no se puede invertir, márcalo con `// shortcut: <el límite>, <cuándo mejorarlo>`\n    {}", relativo(&p), l.trim()));
            }
        }
    }
    assert!(fallos.is_empty(), "\n{}", fallos.join("\n"));
}

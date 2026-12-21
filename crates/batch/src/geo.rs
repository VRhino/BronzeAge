use base::Punto;
use mundo::{Mundo, OpcionesValidacion};
use rutas::Rutas;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const ANILLOS: [&str; 3] = ["foco", "frontera", "lejana"];
const LIMITE_FOCO: i64 = 150_000;
const LIMITE_FRONTERA: i64 = 250_000;

pub struct Cargado {
    pub mundo: Arc<Mundo>,
    pub rutas: Arc<Rutas>,
}

pub struct Metal {
    pub tipo: usize,
    pub anillo: usize,
    pub p: Punto,
}

pub struct Geo {
    pub campamentos: Vec<Punto>,
    pub piedra: Vec<Punto>,
    pub metales: Vec<Metal>,
    pub parcelas: Vec<(Punto, usize)>,
    pub total_por_masa: Vec<usize>,
    pub ancho: i64,
    pub alto: i64,
}

macro_rules! pt {
    ($o:expr) => {
        $o.as_ref().map(|p| Punto::new(p.x, p.y)).unwrap_or_default()
    };
}

pub fn artefacto_en(dir: &Path) -> Result<PathBuf, String> {
    let mut hallados: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("no se puede leer {}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("mundo-") && n.to_string_lossy().ends_with(".bin")))
        .collect();
    hallados.sort();
    match hallados.len() {
        1 => Ok(hallados.remove(0)),
        0 => Err(format!("no hay ningún mundo-*.bin en {}", dir.display())),
        n => {
            let acordado = mundo::hash_acordado(&dir.join("../..")).map(|h| format!("mundo-{h}.bin"));
            hallados.into_iter().find(|p| acordado.as_deref().is_some_and(|a| p.file_name().is_some_and(|f| f == a))).ok_or_else(|| format!("hay {n} artefactos en {}: indica uno con --mundo", dir.display()))
        }
    }
}

pub fn carpeta_por_defecto() -> PathBuf {
    let local = PathBuf::from("generador/salida/mundo");
    if local.is_dir() {
        local
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo")
    }
}

pub fn cargar(ruta: &Path) -> Result<Cargado, String> {
    let bytes = std::fs::read(ruta).map_err(|e| format!("no se puede leer {}: {e}", ruta.display()))?;
    let mundo = Mundo::cargar(&bytes, &OpcionesValidacion::default()).map_err(|e| format!("artefacto no válido: {e:?}"))?;
    let rutas = Arc::new(Rutas::desde_mundo(&mundo));
    Ok(Cargado { mundo: Arc::new(mundo), rutas })
}

impl Geo {
    pub fn de(m: &Mundo) -> Geo {
        let campamentos: Vec<Punto> = m.campamentos().iter().map(|c| pt!(c.posicion)).collect();
        let masas: HashMap<&str, usize> = m.bosques().iter().enumerate().map(|(i, b)| (b.id.as_str(), i)).collect();
        let parcelas: Vec<(Punto, usize)> = m.parcelas().iter().map(|p| (pt!(p.centro), masas[p.bosque_id.as_str()])).collect();
        let mut total_por_masa = vec![0; masas.len()];
        parcelas.iter().for_each(|&(_, b)| total_por_masa[b] += 1);
        let piedra = m.nodos().iter().filter(|n| n.tipo == "piedra").map(|n| pt!(n.posicion)).collect();
        let metales = m
            .nodos()
            .iter()
            .filter_map(|n| {
                let tipo = ["estano", "oro"].iter().position(|t| *t == n.tipo)?;
                let p = pt!(n.posicion);
                let anillo = n.anillo.as_deref().and_then(|a| ANILLOS.iter().position(|x| *x == a)).unwrap_or_else(|| anillo_de(&campamentos, p).0);
                Some(Metal { tipo, anillo, p })
            })
            .collect();
        let (ancho, alto) = m.tamano();
        Geo { campamentos, piedra, metales, parcelas, total_por_masa, ancho, alto }
    }

    pub fn anillo(&self, p: Punto) -> (usize, usize) {
        anillo_de(&self.campamentos, p)
    }
}

pub fn anillo_de(campamentos: &[Punto], p: Punto) -> (usize, usize) {
    let (i, d) = campamentos.iter().enumerate().map(|(i, c)| (i, p.dist(*c))).min_by_key(|&(_, d)| d).unwrap_or((0, i64::MAX));
    let anillo = if d <= LIMITE_FOCO {
        0
    } else if d <= LIMITE_FRONTERA {
        1
    } else {
        2
    };
    (anillo, i)
}

#[cfg(test)]
mod pruebas {
    use super::artefacto_en;

    #[test]
    fn con_varios_artefactos_toma_el_acordado() {
        let raiz = std::env::temp_dir().join(format!("batch-artefacto-{}", std::process::id()));
        let dir = raiz.join("salida").join("mundo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(raiz.join("mundo-acordado.json"), "{\n  \"semilla\": 42,\n  \"hash\": \"bbb\"\n}\n").unwrap();
        for f in ["mundo-aaa.bin", "mundo-bbb.bin"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        assert_eq!(artefacto_en(&dir).unwrap().file_name().unwrap(), "mundo-bbb.bin");
        std::fs::remove_file(dir.join("mundo-bbb.bin")).unwrap();
        std::fs::write(dir.join("mundo-ccc.bin"), b"").unwrap();
        assert!(artefacto_en(&dir).unwrap_err().contains("hay 2 artefactos"));
        std::fs::remove_dir_all(&raiz).unwrap();
    }
}

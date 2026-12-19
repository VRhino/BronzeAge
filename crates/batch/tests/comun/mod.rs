use batch::{cargar, carpeta_por_defecto, Cargado};
use std::sync::OnceLock;

pub fn mundo() -> &'static Cargado {
    static MUNDO: OnceLock<Cargado> = OnceLock::new();
    MUNDO.get_or_init(|| {
        let acuerdo: serde_json::Value = serde_json::from_str(include_str!("../../../../generador/mundo-acordado.json")).unwrap();
        let hash = acuerdo["hash"].as_str().expect("falta el hash del mundo acordado");
        let ruta = carpeta_por_defecto().join(format!("mundo-{hash}.bin"));
        cargar(&ruta).unwrap_or_else(|e| panic!("no se pudo cargar el mundo acordado {}: {e}", ruta.display()))
    })
}

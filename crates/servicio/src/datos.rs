use asentamiento::Recurso;
use nucleo::Reglas;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const DOCUMENTOS: &[(&str, &str)] = &[
    ("Batalla_Unity_Ciclo", include_str!("../../../Docs/Mechanics/Batalla_Unity_Ciclo.md")),
    ("Campamentos_Mercenarios", include_str!("../../../Docs/Mechanics/Campamentos_Mercenarios.md")),
    ("Cerco", include_str!("../../../Docs/Mechanics/Cerco.md")),
    ("Combate", include_str!("../../../Docs/Mechanics/Combate.md")),
    ("Comercio_Caravanas", include_str!("../../../Docs/Mechanics/Comercio_Caravanas.md")),
    ("Diplomacia_Facciones", include_str!("../../../Docs/Mechanics/Diplomacia_Facciones.md")),
    ("Economia_Construccion", include_str!("../../../Docs/Mechanics/Economia_Construccion.md")),
    ("Fundacion_Y_Refundacion", include_str!("../../../Docs/Mechanics/Fundacion_Y_Refundacion.md")),
    ("Generacion_Del_Mundo", include_str!("../../../Docs/Mechanics/Generacion_Del_Mundo.md")),
    ("Grupos_Y_Chat", include_str!("../../../Docs/Mechanics/Grupos_Y_Chat.md")),
    ("Heroe_Y_Tropa", include_str!("../../../Docs/Mechanics/Heroe_Y_Tropa.md")),
    ("Mercenarios_Por_Contrato", include_str!("../../../Docs/Mechanics/Mercenarios_Por_Contrato.md")),
    ("Misiones", include_str!("../../../Docs/Mechanics/Misiones.md")),
    ("Misiones_Recurrentes", include_str!("../../../Docs/Mechanics/Misiones_Recurrentes.md")),
    ("Misiones_Textos", include_str!("../../../Docs/Mechanics/Misiones_Textos.md")),
    ("Movimiento_Ejercitos", include_str!("../../../Docs/Mechanics/Movimiento_Ejercitos.md")),
    ("Murallas", include_str!("../../../Docs/Mechanics/Murallas.md")),
    ("Niebla_De_Guerra", include_str!("../../../Docs/Mechanics/Niebla_De_Guerra.md")),
    ("Orden_Publico", include_str!("../../../Docs/Mechanics/Orden_Publico.md")),
    ("Objetos_Del_Heroe", include_str!("../../../Docs/Mechanics/Objetos_Del_Heroe.md")),
    ("Participacion", include_str!("../../../Docs/Mechanics/Participacion.md")),
    ("Presencia_Y_Convocatoria", include_str!("../../../Docs/Mechanics/Presencia_Y_Convocatoria.md")),
    ("Proyecciones_Y_Autorizacion", include_str!("../../../Docs/Mechanics/Proyecciones_Y_Autorizacion.md")),
    ("Reloj_Y_Eventos", include_str!("../../../Docs/Mechanics/Reloj_Y_Eventos.md")),
    ("Tecnologia_Aedas", include_str!("../../../Docs/Mechanics/Tecnologia_Aedas.md")),
    ("Trazado_Urbano", include_str!("../../../Docs/Mechanics/Trazado_Urbano.md")),
];

pub fn bloques(nombre_doc: &str, doc: &str) -> Map<String, Value> {
    let mut fuera = Map::new();
    let mut resto = doc;
    while let Some(i) = resto.find("<!-- parametros:") {
        let desde = &resto[i + "<!-- parametros:".len()..];
        let (nombre, tras) = desde.split_once("-->").unwrap_or_else(|| panic!("{nombre_doc}: marca de bloque sin cerrar"));
        let fin = tras.find("<!-- /parametros -->").unwrap_or_else(|| panic!("{nombre_doc}: el bloque {nombre} no se cierra"));
        let cuerpo = tras[..fin].trim();
        let cuerpo = cuerpo.strip_prefix("```json").and_then(|c| c.strip_suffix("```")).unwrap_or_else(|| panic!("{nombre_doc}: el bloque {nombre} no es json"));
        let v: Value = serde_json::from_str(cuerpo).unwrap_or_else(|e| panic!("{nombre_doc}: bloque {nombre}: {e}"));
        fuera.insert(nombre.trim().to_owned(), v);
        resto = &tras[fin..];
    }
    fuera
}

#[derive(Clone, Debug)]
pub struct DatosDeJuego {
    pub version: String,
    pub json: Vec<u8>,
}

fn por_recurso(c: &BTreeMap<Recurso, i64>) -> Value {
    Value::Object(c.iter().map(|(r, &n)| (r.nombre().to_owned(), json!(n))).collect())
}

pub fn datos_de_juego(r: &Reglas) -> DatosDeJuego {
    let documentos: Map<String, Value> = DOCUMENTOS.iter().map(|(n, d)| ((*n).to_owned(), Value::Object(bloques(n, d)))).collect();
    let t = &r.territorio;
    let v = json!({
        "huella_reglas": r.economia.huella(),
        "reglas": {
            "territorio": {
                "radio_inicial": t.radio_inicial,
                "techos": t.techos,
                "crecimiento_por_edificio": t.crecimiento_por_edificio,
                "separacion_plazas": t.separacion_plazas,
                "exclusion_campamento": t.exclusion_campamento,
                "distancia_nodo": t.distancia_nodo,
            },
            "viveres_bajos_pct": r.viveres_bajos_pct,
            "limite_idempotencia": r.limite_idempotencia,
            "batallas_en_unity": r.batallas_en_unity,
        },
        "derivados": {
            "costo_caravana_fundacion": por_recurso(&r.costo_caravana_fundacion()),
            "costo_refundacion": por_recurso(&r.costo_refundacion()),
        },
        "documentos": documentos,
    });
    let json = serde_json::to_vec(&v).expect("JSON");
    let version = Sha256::digest(&json).iter().map(|b| format!("{b:02x}")).collect();
    DatosDeJuego { version, json }
}

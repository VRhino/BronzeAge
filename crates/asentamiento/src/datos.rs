//! Las cifras del sistema. Fuente única: los bloques `<!-- parametros:NOMBRE -->` de `Docs/Mechanics/Economia_Construccion.md`,
//! que se incrustan en el binario y se leen al arrancar. Cambiar una cifra es cambiar el documento; no hay copia que se desincronice.
//!
//! Los decimales de los datos (0,12, 1,5…) se convierten una sola vez, al cargar, a enteros: **ppm** (millonésimas) para tasas y
//! factores, **milésimas** (`Mil`) para cantidades. Después todo es aritmética entera.

use crate::poblacion::{EstadoAlimentario, PoliticaAlimentaria};
use crate::recurso::Recurso;
use base::Mil;
use serde_json::Value;
use std::collections::BTreeMap;

/// El documento incrustado: de él salen todas las cifras.
pub const ECONOMIA: &str = include_str!("../../../Docs/Mechanics/Economia_Construccion.md");

/// El documento de los recintos de muralla: de él sale el bloque `MURALLA` (sus costes, su obra y su bono defensivo).
pub const MURALLAS: &str = include_str!("../../../Docs/Mechanics/Murallas.md");

/// El documento del orden público: de él sale el bloque `ORDEN_PUBLICO` (el medidor de orden de cada plaza).
pub const ORDEN_PUBLICO: &str = include_str!("../../../Docs/Mechanics/Orden_Publico.md");

/// 1,0 en ppm.
pub const UNO: i64 = 1_000_000;

/// El JSON del bloque `parametros:nombre` de un documento.
pub fn bloque_de(doc: &str, nombre: &str) -> Result<Value, String> {
    let marca = format!("<!-- parametros:{nombre} -->");
    let ini = doc.find(&marca).ok_or_else(|| format!("no hay bloque «{nombre}»"))? + marca.len();
    let resto = &doc[ini..];
    let fin = resto.find("<!-- /parametros -->").ok_or_else(|| format!("el bloque «{nombre}» no se cierra"))?;
    let cuerpo = resto[..fin].trim();
    let cuerpo = cuerpo.strip_prefix("```json").and_then(|c| c.strip_suffix("```")).ok_or_else(|| format!("el bloque «{nombre}» no es json"))?;
    serde_json::from_str(cuerpo).map_err(|e| format!("bloque «{nombre}»: {e}"))
}

/// Los bloques `<!-- parametros:... -->` del documento, uno tras otro y sin la prosa que los rodea: es lo que define las reglas, así que
/// su hash es la identidad de las reglas (editar el texto del documento no la cambia; editar una cifra, sí). Con el bloque `MURALLA` de los recintos.
pub fn texto_de_parametros() -> String {
    let muralla = bloque_de(MURALLAS, "MURALLA").unwrap_or_else(|e| panic!("{e}"));
    texto_de_parametros_de(ECONOMIA) + &format!("<!-- parametros:MURALLA -->\n{muralla}\n<!-- /parametros -->\n") + &texto_de_parametros_de(ORDEN_PUBLICO)
}

/// Lo mismo para cualquier documento de Mechanics (el núcleo suma así los bloques del Trazado urbano a la identidad de las reglas). Los finales de
/// línea se normalizan a `\n`: un checkout con CRLF y otro con LF dan la misma huella (decisión técnica, 2026-10-24).
pub fn texto_de_parametros_de(doc: &str) -> String {
    let (mut fuera, mut resto) = (String::new(), doc);
    while let Some(i) = resto.find("<!-- parametros:") {
        let desde = &resto[i..];
        let fin = desde.find("<!-- /parametros -->").map_or(desde.len(), |f| f + "<!-- /parametros -->".len());
        fuera.push_str(&desde[..fin].replace('\r', ""));
        fuera.push('\n');
        resto = &desde[fin..];
    }
    fuera
}

/// Un bloque de Economia_Construccion. Los datos están compilados dentro: si falta o no es json es un error de programación.
pub fn bloque(nombre: &str) -> Value {
    exigir_bloque(ECONOMIA, nombre)
}

pub fn exigir_bloque(doc: &str, nombre: &str) -> Value {
    bloque_de(doc, nombre).unwrap_or_else(|e| panic!("{e}"))
}

/// Decimal a ppm (redondeado).
pub fn ppm(x: f64) -> i64 {
    (x * UNO as f64).round() as i64
}

/// Decimal a milésimas (redondeado).
pub fn mil(x: f64) -> Mil {
    (x * 1000.0).round() as Mil
}

pub fn num(v: &Value, ruta: &str) -> f64 {
    ruta.split('.').try_fold(v, |v, k| v.get(k)).and_then(Value::as_f64).unwrap_or_else(|| panic!("falta el número «{ruta}»"))
}

/// Producto de ppm: `a × b / 1,0`, redondeado al más cercano (las mitades se alejan de cero), para que los errores de
/// redondeo de una cadena de factores no se acumulen siempre hacia el mismo lado.
pub fn por(a: i64, b: i64) -> i64 {
    let p = a as i128 * b as i128;
    ((p + p.signum() * (UNO as i128 / 2)) / UNO as i128) as i64
}

/// `a / b` en ppm (`a × 1,0 / b`), redondeado al más cercano; `b > 0`.
pub fn razon(a: i64, b: i64) -> i64 {
    let n = a as i128 * UNO as i128;
    ((n + n.signum() * (b as i128 / 2)) / b as i128) as i64
}

#[derive(Clone, Debug)]
pub struct Hambre {
    /// 0..100 en milésimas.
    pub nutricion_inicial: Mil,
    /// Nutrición (milésimas) a la que termina la recuperación tras tocar 0.
    pub umbral_recuperacion: Mil,
    pub factor_crecimiento_minimo: i64,
    pub umbral_muerte: Mil,
    /// Cobertura instantánea (ppm) por debajo de la cual, con nutrición 0 y hambruna media, hay mortalidad.
    pub umbral_cobertura_mortalidad: i64,
    /// Fracción de pesants y artesanos que muere por minuto con hambre sostenida (ppm).
    pub muerte_por_minuto: i64,
    pub muerte_nobleza_por_minuto: i64,
}

/// Lo que fija un estado alimentario (`ESTADO_ALIMENTARIO.estados`).
#[derive(Clone, Copy, Debug)]
pub struct DatosEstado {
    /// Cobertura media mínima (ppm) para estar en este estado.
    pub cobertura_desde: i64,
    /// Nutrición que gana o pierde por minuto (milésimas).
    pub nutricion_por_minuto: Mil,
    /// Multiplicador del crecimiento (ppm).
    pub factor_crecimiento: i64,
}

/// Un tramo de nutrición (`ESTADO_ALIMENTARIO.bandasNutricion`): sus factores sobre los talleres no alimentarios y la recaudación (ppm).
#[derive(Clone, Copy, Debug)]
pub struct BandaNutricion {
    pub nutricion_desde: Mil,
    pub factor_produccion: i64,
    pub factor_recaudacion: i64,
}

/// `ESTADO_ALIMENTARIO` y `POLITICAS_ALIMENTARIAS` (Economia_Construccion §9.2).
#[derive(Clone, Debug)]
pub struct ReglasAlimentarias {
    /// Minutos de la ventana de cobertura.
    pub ventana: usize,
    /// Tolerancia (ppm) de toda comparación de cobertura.
    pub tolerancia: i64,
    /// Tope de la cobertura instantánea (ppm).
    pub cobertura_maxima: i64,
    /// Un estado por [`EstadoAlimentario`], en su orden.
    pub estados: [DatosEstado; 5],
    /// De mayor a menor nutrición.
    pub bandas: Vec<BandaNutricion>,
    pub enfriamiento_minutos: i64,
    /// Ración (ppm) y factor de recaudación (ppm) por [`PoliticaAlimentaria`], en su orden.
    pub raciones: [i64; 4],
    pub factores_recaudacion: [i64; 4],
    /// Cobertura instantánea y media (ppm) que da el bonus de Bonanza, y el bonus (ppm).
    pub bonanza_cobertura_minima: i64,
    pub bonanza_factor: i64,
}

#[derive(Clone, Debug)]
pub struct ReglasPoblacion {
    pub pesants_inicial: Mil,
    pub tasa_pesants: i64,
    /// La tasa de los pesants durante el empuje de fundación y lo que dura desde `fundado_en` (ms).
    pub tasa_pesants_empuje: i64,
    pub duracion_empuje: i64,
    pub tasa_artesanos: i64,
    pub tasa_nobleza: i64,
    pub min_ciudadanos_nobleza: u32,
    /// Trigo por habitante y minuto (ppm de unidad).
    pub consumo_por_habitante: i64,
    pub hambre: Hambre,
    pub alimentaria: ReglasAlimentarias,
    /// Oro por habitante y minuto (ppm), por clase.
    pub impuesto_pesants: i64,
    pub impuesto_artesanos: i64,
    pub impuesto_nobleza: i64,
    /// La recaudación con la cesta vacía (ppm; `IMPUESTOS.factorMinimo`), lo que rinde la parte producida en la propia Facción frente a la importada (`rindePropio`) y la ventana de lo importado,
    /// en minutos (`cestaImportadaMinutos`: la misma que `cestaImportadaHoras` de Comercio).
    pub impuesto_minimo: i64,
    pub rinde_propio: i64,
    pub minutos_de_cesta: i64,
    /// `BIENES_DE_CONSUMO.bienes`: los bienes de comida, el trigo incluido (Consumo_Y_Saciedad §2), en el orden del bloque.
    pub bienes: Vec<BienDeConsumo>,
    /// `BIENES_DE_CONSUMO.acompanamientoPorCabeza`: lo que pide cada intermedio o lujo por habitante y minuto (ppm de unidad).
    pub acompanamiento_por_cabeza: i64,
}

/// La categoría de un bien de consumo (Consumo_Y_Saciedad §2): los básicos reparten el grueso de la comida y los demás la acompañan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categoria {
    Basico,
    Intermedio,
    Lujo,
}

/// Un bien de comida de `BIENES_DE_CONSUMO` (Consumo_Y_Saciedad §2): todas las clases lo comen; sube la saciedad con su `aporte` y da su modificador de
/// crecimiento a las `clases` que lo reciben.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BienDeConsumo {
    pub recurso: Recurso,
    pub categoria: Categoria,
    /// Lo que suma a la saciedad con su parte entera comida (ppm).
    pub aporte: i64,
    /// Qué clases reciben su modificador de crecimiento: pesants, artesanos y nobleza, en ese orden.
    pub clases: [bool; 3],
    /// El factor de crecimiento con su parte entera (ppm: ×2 es 2.000.000).
    pub modificador: i64,
}

impl BienDeConsumo {
    /// `b` es `BIENES_DE_CONSUMO`.
    fn de(b: &Value) -> Vec<Self> {
        let clase = |c: &Value| ["pesants", "artesanos", "nobleza"].iter().position(|n| Some(*n) == c.as_str()).unwrap_or_else(|| panic!("clase «{c}» en BIENES_DE_CONSUMO"));
        b["bienes"]
            .as_object()
            .expect("BIENES_DE_CONSUMO.bienes")
            .iter()
            .map(|(k, v)| {
                let mut clases = [false; 3];
                v["clases"].as_array().expect("clases").iter().for_each(|c| clases[clase(c)] = true);
                let recurso = Recurso::desde_nombre(k).unwrap_or_else(|| panic!("recurso «{k}» en BIENES_DE_CONSUMO"));
                let categoria = match v["categoria"].as_str() {
                    Some("basico") => Categoria::Basico,
                    Some("intermedio") => Categoria::Intermedio,
                    Some("lujo") => Categoria::Lujo,
                    c => panic!("categoría {c:?} en BIENES_DE_CONSUMO"),
                };
                BienDeConsumo { recurso, categoria, aporte: ppm(num(v, "aporte")), clases, modificador: ppm(num(v, "modificador")) }
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct Politica {
    pub id: String,
    pub cargo: String,
    pub nombre: String,
    /// Factores multiplicativos (`factorProduccionTrigo`…), en ppm.
    pub factores: BTreeMap<String, i64>,
    /// Aditivos (`cupoCaravanaExtra`…).
    pub sumas: BTreeMap<String, i64>,
    pub perfil_trazado: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SlotsCargo {
    pub base: u32,
    pub maximo: u32,
}

#[derive(Clone, Debug)]
pub struct ReglasPoliticas {
    pub slots: BTreeMap<String, SlotsCargo>,
    pub nivel_faccion_por_slot_extra_gobernador: u32,
    pub slot_sala_consejo: u32,
    pub duracion_minutos: i64,
    pub catalogo: Vec<Politica>,
}

#[derive(Clone, Debug)]
pub struct Reglas {
    pub poblacion: ReglasPoblacion,
    pub politicas: ReglasPoliticas,
    /// Capacidad inicial de cada recurso en un asentamiento nuevo, en milésimas.
    pub capacidad_inicial: Mil,
    pub catalogo: crate::catalogo::Catalogo,
    pub construccion: crate::catalogo::ReglasConstruccion,
    pub mantenimiento: crate::mantenimiento::ReglasMantenimiento,
    pub nivel: crate::nivel::ReglasNivel,
    /// `PUEBLOS_EXTRACTORES`: los pueblos extractores y sus obras de mapa (Doc 4.2.2).
    pub pueblos: crate::pueblos::ReglasPueblos,
    /// `AVANZADAS`: las obras de mapa de las avanzadas (Doc 5.17).
    pub avanzadas: crate::avanzadas::ReglasAvanzadas,
    /// `TAMANOS_MAPA`: lo que mide cada elemento en el mapa del mundo, en radio (para pintar y colocar).
    pub tamanos: TamanosMapa,
    /// `MURALLA` (de `Murallas.md`): los recintos de muralla, su coste, su obra y su bono defensivo.
    pub muralla: crate::recintos::ReglasMuralla,
    /// `FUNDACION.materialesIniciales`: lo que trae una plaza recién fundada.
    pub materiales_iniciales: Vec<(Recurso, Mil)>,
    /// `FUNDACION.viviendasIniciales`.
    pub viviendas_iniciales: u32,
    /// `FUNDACION.maxJugadoresFundacionGrupal`: cuántos héroes de la columna pasan a residir en la plaza que fundan (Fundacion_Y_Refundacion §5).
    pub max_fundadores: usize,
    /// `NOMBRE_ASENTAMIENTO.largoMaximo`: el nombre de una plaza, como mucho tantos caracteres (5C-6, decisión del autor del 2026-10-24).
    pub largo_maximo_nombre: usize,
    /// `FUNDACION.costoMaderaExtraCaravana`: la madera de fabricar la Caravana de Fundación en sí (Fundacion_Y_Refundacion §3).
    pub madera_extra_caravana: Mil,
    /// `FUNDACION.caducidadCaravanaHoras`, en ms: lo que dura suelta una Caravana de Fundación antes de caducar.
    pub caducidad_caravana: i64,
    /// `FUNDACION.densidadBosqueMaximaParaFundar`, en milésimas: con esa densidad de bosque o más no se funda (decisión del autor del 2026-10-28).
    pub densidad_bosque_maxima_fundar: Mil,
    /// `FUNDACION.pendienteMaximaParaFundar`, en milésimas (m/m): con más pendiente no se funda (decisión del autor del 2026-10-31,
    /// que sustituye a la prohibición de fundar en cima: se funda según la pendiente, no según la altura).
    pub pendiente_maxima_fundar: Mil,
    /// `OCUPACION.fraccionCosteReconstruccion` (de `Murallas.md`), en ppm: lo que cuesta y tarda reconstruir un edificio dañado por un saqueo,
    /// sobre su coste y su tiempo de catálogo (y lo que devuelve quitarlo de la cola).
    pub fraccion_reconstruccion: i64,
    /// `ORDEN_PUBLICO` (de `Orden_Publico.md`): el medidor de orden de cada plaza, sus factores y sus estados.
    pub orden: crate::orden::ReglasOrden,
    /// `ORILLA_RIO`: a qué distancia del trazo de un río se puede levantar cada cosa (Economia_Construccion §14.3, decisión del autor del 2026-11-18).
    pub orilla: OrillaRio,
}

/// `ORILLA_RIO`, en milésimas: la media anchura del cauce dibujado y el radio de cada maqueta. Un sitio vale si su distancia al trazo de todo río
/// es al menos la media anchura de ese río más el radio de lo que se levanta. La plaza lleva su reserva (`radio.plaza`, la de la plaza de nivel 5 y algo
/// de holgura) y los bandidos su cifra; el pueblo, la aldea y la avanzada, su tamaño real más grande de `TAMANOS_MAPA` (decisión del autor del 2026-11-23).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrillaRio {
    pub media_anchura: Mil,
    pub media_anchura_navegable: Mil,
    pub plaza: Mil,
    pub pueblo: Mil,
    pub aldea: Mil,
    pub avanzada: Mil,
    pub bandidos: Mil,
}

impl OrillaRio {
    pub fn de(b: &Value, tamanos: &TamanosMapa) -> Self {
        let r = &b["radio"];
        let m = |v: &Value, k: &str| mil(v[k].as_f64().unwrap_or_else(|| panic!("ORILLA_RIO.{k}")));
        OrillaRio {
            media_anchura: m(b, "mediaAnchura"),
            media_anchura_navegable: m(b, "mediaAnchuraNavegable"),
            plaza: m(r, "plaza"),
            pueblo: tamanos.pueblo,
            aldea: tamanos.aldea_mayor(),
            avanzada: tamanos.avanzada_mayor(),
            bandidos: m(r, "bandidos"),
        }
    }
}

/// `TAMANOS_MAPA.radio` (Economia_Construccion §14.1; decisión del autor del 2026-10-27, tamaños reales desde el 2026-11-23): el **radio**, en milésimas
/// de unidad de mapa, del disco que ocupa cada elemento en el mapa del mundo. El motor es su dueño y los clientes dibujan a esa medida. La plaza mide
/// lo mismo con cualquier zona: crece solo al subir de nivel o al levantar la muralla. Los índices de las listas son el nivel menos uno (la avanzada, su etapa).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TamanosMapa {
    pub plaza_sin_muralla: Vec<Mil>,
    pub plaza_con_muralla: Vec<Mil>,
    pub pueblo: Mil,
    /// La aldea con sus campos, por nivel.
    pub aldea: Vec<Mil>,
    /// Solo el caserío de la aldea de labor, por nivel; la ganadera mide lo mismo en todos.
    pub caserio_de_aldea: Vec<Mil>,
    pub caserio_de_aldea_ganadera: Mil,
    /// Atalaya, fuerte y ciudadela.
    pub avanzada: Vec<Mil>,
    pub campamento_mercenarios: Mil,
    pub campamento_bandidos: Mil,
    pub nodo: Mil,
    pub alijo: Mil,
    pub heroe: Mil,
    pub columna: Mil,
    pub ejercito: Mil,
    pub caravana: Mil,
}

/// El valor de ese nivel (o etapa, desde 1) de una lista; fuera de la tabla, el último.
fn del_nivel(lista: &[Mil], nivel: u32) -> Mil {
    lista[(nivel.max(1) as usize).min(lista.len()) - 1]
}

impl TamanosMapa {
    fn de(b: &Value) -> Self {
        let r = &b["radio"];
        let d = |k: &str| mil(num(r, k));
        let lista = |v: &Value, k: &str, claves: &[&str]| -> Vec<Mil> { claves.iter().map(|c| mil(num(&v[k], c))).collect() };
        const NIVELES: [&str; 5] = ["1", "2", "3", "4", "5"];
        TamanosMapa {
            plaza_sin_muralla: lista(&r["plaza"], "sinMuralla", &NIVELES),
            plaza_con_muralla: lista(&r["plaza"], "conMuralla", &NIVELES),
            pueblo: d("pueblo"),
            aldea: lista(r, "aldea", &NIVELES[..3]),
            caserio_de_aldea: lista(r, "caserioDeAldea", &NIVELES[..3]),
            caserio_de_aldea_ganadera: d("caserioDeAldeaGanadera"),
            avanzada: lista(r, "avanzada", &["atalaya", "fuerte", "ciudadela"]),
            campamento_mercenarios: d("campamentoMercenarios"),
            campamento_bandidos: d("campamentoBandidos"),
            nodo: d("nodo"),
            alijo: d("alijo"),
            heroe: d("heroe"),
            columna: d("columna"),
            ejercito: d("ejercito"),
            caravana: d("caravana"),
        }
    }

    /// Lo que mide una plaza de ese nivel, con o sin muralla (`tieneMuralla`).
    pub fn plaza(&self, nivel: u32, muralla: bool) -> Mil {
        del_nivel(if muralla { &self.plaza_con_muralla } else { &self.plaza_sin_muralla }, nivel)
    }

    /// Lo que mide una aldea de ese nivel con sus campos.
    pub fn aldea(&self, nivel: u32) -> Mil {
        del_nivel(&self.aldea, nivel)
    }

    /// La aldea más grande (la de su último nivel): lo que reserva al colocarla.
    pub fn aldea_mayor(&self) -> Mil {
        self.aldea.iter().copied().max().unwrap_or(0)
    }

    /// Lo que mide una avanzada en esa etapa (1 atalaya, 2 fuerte, 3 ciudadela).
    pub fn avanzada(&self, etapa: u32) -> Mil {
        del_nivel(&self.avanzada, etapa)
    }

    /// La avanzada más grande (la ciudadela): lo que reserva al colocarla, para que al mejorarse no pise nada.
    pub fn avanzada_mayor(&self) -> Mil {
        self.avanzada.iter().copied().max().unwrap_or(0)
    }
}

impl Reglas {
    pub fn cargar() -> Self {
        Self::de(&|n| match n {
            "MURALLA" | "OCUPACION" => bloque_de(MURALLAS, n).unwrap_or_else(|e| panic!("{e}")),
            "ORDEN_PUBLICO" => bloque_de(ORDEN_PUBLICO, n).unwrap_or_else(|e| panic!("{e}")),
            _ => bloque(n),
        })
    }

    fn de(b: &dyn Fn(&str) -> Value) -> Self {
        let (p, i, h, c) = (b("POBLACION"), b("IMPUESTOS"), b("POBLACION"), b("BIENES_DE_CONSUMO"));
        let hambre = Hambre {
            nutricion_inicial: mil(num(&h, "hambre.nutricionInicial")),
            umbral_recuperacion: mil(num(&h, "hambre.umbralRecuperacion")),
            factor_crecimiento_minimo: ppm(num(&h, "hambre.factorCrecimientoMinimo")),
            umbral_muerte: mil(num(&h, "hambre.umbralMuertePorHambre")),
            umbral_cobertura_mortalidad: ppm(num(&h, "hambre.umbralCoberturaMortalidad")),
            muerte_por_minuto: ppm(num(&h, "hambre.fraccionMuertePorMinutoHambre")),
            muerte_nobleza_por_minuto: ppm(num(&h, "hambre.fraccionMuertePorMinutoHambreNobleza")),
        };
        let (ea, pa) = (b("ESTADO_ALIMENTARIO"), b("POLITICAS_ALIMENTARIAS"));
        let estado = |e: EstadoAlimentario| {
            let d = ea["estados"].as_array().and_then(|l| l.iter().find(|d| d["id"] == e.nombre())).unwrap_or_else(|| panic!("falta el estado «{}»", e.nombre()));
            DatosEstado { cobertura_desde: ppm(num(d, "coberturaDesde")), nutricion_por_minuto: mil(num(d, "nutricionPorMinuto")), factor_crecimiento: ppm(num(d, "factorCrecimiento")) }
        };
        let politica = |p: PoliticaAlimentaria, campo: &str| ppm(num(&pa, &format!("politicas.{}.{campo}", p.nombre())));
        let alimentaria = ReglasAlimentarias {
            ventana: num(&ea, "ventanaCoberturaMinutos") as usize,
            tolerancia: ppm(num(&ea, "toleranciaCobertura")),
            cobertura_maxima: ppm(num(&ea, "coberturaInstantaneaMaxima")),
            estados: EstadoAlimentario::TODOS.map(estado),
            bandas: ea["bandasNutricion"]
                .as_array()
                .expect("bandasNutricion")
                .iter()
                .map(|d| BandaNutricion { nutricion_desde: mil(num(d, "nutricionDesde")), factor_produccion: ppm(num(d, "factorProduccion")), factor_recaudacion: ppm(num(d, "factorRecaudacion")) })
                .collect(),
            enfriamiento_minutos: num(&pa, "enfriamientoMinutos") as i64,
            raciones: PoliticaAlimentaria::TODAS.map(|p| politica(p, "racion")),
            factores_recaudacion: PoliticaAlimentaria::TODAS.map(|p| politica(p, "factorRecaudacion")),
            bonanza_cobertura_minima: ppm(num(&pa, "bonanza.coberturaMinima")),
            bonanza_factor: ppm(num(&pa, "bonanza.factorCrecimiento")),
        };
        let poblacion = ReglasPoblacion {
            pesants_inicial: mil(num(&p, "pesants.inicial")),
            tasa_pesants: ppm(num(&p, "pesants.tasaCrecimientoBase")),
            tasa_pesants_empuje: ppm(num(&p, "empujeFundacion.tasaCrecimientoPesants")),
            duracion_empuje: num(&p, "empujeFundacion.duracionHoras") as i64 * 3_600_000,
            tasa_artesanos: ppm(num(&p, "artesanos.tasaCrecimientoBase")),
            tasa_nobleza: ppm(num(&p, "nobleza.tasaCrecimientoBase")),
            min_ciudadanos_nobleza: num(&p, "nobleza.minCiudadanos") as u32,
            consumo_por_habitante: ppm(num(&p, "consumoComidaPorHabitante")),
            hambre,
            alimentaria,
            impuesto_pesants: ppm(num(&i, "tasaPesants")),
            impuesto_artesanos: ppm(num(&i, "tasaArtesanos")),
            impuesto_nobleza: ppm(num(&i, "tasaNobleza")),
            impuesto_minimo: ppm(num(&i, "factorMinimo")),
            rinde_propio: ppm(num(&i, "rindePropio")),
            minutos_de_cesta: num(&i, "cestaImportadaMinutos") as i64,
            bienes: BienDeConsumo::de(&c),
            acompanamiento_por_cabeza: ppm(num(&c, "acompanamientoPorCabeza")),
        };

        let pol = b("POLITICAS");
        let slots = pol["slotsPorCargo"]
            .as_object()
            .expect("slotsPorCargo")
            .iter()
            .map(|(k, v)| (k.clone(), SlotsCargo { base: num(v, "base") as u32, maximo: num(v, "maximo") as u32 }))
            .collect();
        let catalogo = b("POLITICA_CATALOGO")
            .as_array()
            .expect("POLITICA_CATALOGO es una lista")
            .iter()
            .map(|d| {
                let (mut factores, mut sumas) = (BTreeMap::new(), BTreeMap::new());
                for (k, v) in d.as_object().expect("política") {
                    match (k.as_str(), v.as_f64()) {
                        (c, Some(x)) if c.starts_with("factor") => drop(factores.insert(c.to_string(), ppm(x))),
                        (c, Some(x)) if c.starts_with("cupo") => drop(sumas.insert(c.to_string(), x as i64)),
                        _ => {}
                    }
                }
                let texto = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_string);
                Politica { id: texto("id").expect("id"), cargo: texto("cargo").expect("cargo"), nombre: texto("nombre").expect("nombre"), factores, sumas, perfil_trazado: texto("perfilTrazado") }
            })
            .collect();
        let politicas = ReglasPoliticas {
            slots,
            nivel_faccion_por_slot_extra_gobernador: num(&pol, "nivelFaccionPorSlotExtraGobernador") as u32,
            slot_sala_consejo: num(&pol, "slotSalaConsejo") as u32,
            duracion_minutos: num(&pol, "duracionMinutosPorDefecto") as i64,
            catalogo,
        };
        let tamanos = TamanosMapa::de(&b("TAMANOS_MAPA"));
        let orilla = OrillaRio::de(&b("ORILLA_RIO"), &tamanos);
        let fundacion = b("FUNDACION");
        let materiales_iniciales = fundacion["materialesIniciales"]
            .as_object()
            .expect("materialesIniciales")
            .iter()
            .map(|(k, v)| (Recurso::desde_nombre(k).expect("recurso de materialesIniciales"), mil(v.as_f64().expect("cantidad"))))
            .collect();
        Reglas {
            materiales_iniciales,
            viviendas_iniciales: fundacion["viviendasIniciales"].as_u64().expect("viviendasIniciales") as u32,
            max_fundadores: fundacion["maxJugadoresFundacionGrupal"].as_u64().expect("maxJugadoresFundacionGrupal") as usize,
            largo_maximo_nombre: b("NOMBRE_ASENTAMIENTO")["largoMaximo"].as_u64().expect("largoMaximo") as usize,
            madera_extra_caravana: mil(num(&fundacion, "costoMaderaExtraCaravana")),
            caducidad_caravana: num(&fundacion, "caducidadCaravanaHoras") as i64 * 3_600_000,
            densidad_bosque_maxima_fundar: mil(num(&fundacion, "densidadBosqueMaximaParaFundar")),
            pendiente_maxima_fundar: mil(num(&fundacion, "pendienteMaximaParaFundar")),
            fraccion_reconstruccion: ppm(num(&b("OCUPACION"), "fraccionCosteReconstruccion")),
            orilla,
            poblacion,
            politicas,
            capacidad_inicial: mil(num(&b("ALMACEN"), "capacidadInicialPorRecurso")),
            catalogo: crate::catalogo::Catalogo::de(&b("EDIFICIO_CATALOGO")),
            construccion: crate::catalogo::ReglasConstruccion::de(b),
            mantenimiento: crate::mantenimiento::ReglasMantenimiento::de(&b("MANTENIMIENTO")),
            nivel: crate::nivel::ReglasNivel::de(&b("NIVEL_ASENTAMIENTO"), &b("ASCENSO_ASENTAMIENTO")),
            pueblos: crate::pueblos::ReglasPueblos::de(&b("PUEBLOS_EXTRACTORES"), &b("ESPECIES")),
            avanzadas: crate::avanzadas::ReglasAvanzadas::de(&b("AVANZADAS"), &tamanos),
            tamanos,
            muralla: crate::recintos::ReglasMuralla::de(&b("MURALLA")),
            orden: crate::orden::ReglasOrden::de(&b("ORDEN_PUBLICO")),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_costes_de_los_datos_son_unidades_enteras() {
        // C3b: un coste se cobra en unidades enteras (hacia arriba si saliera fracción); los de los bloques ya lo son, así que nada se redondea al pagarlos.
        let r = Reglas::cargar();
        let mut costes: Vec<(String, &crate::recurso::Costo)> = vec![("coste adicional de pueblo".into(), &r.pueblos.coste_adicional)];
        for &t in crate::catalogo::TIPOS {
            let def = r.catalogo.tipo(t);
            costes.push((format!("{t:?}"), &def.costo));
            costes.extend(def.niveles.iter().enumerate().map(|(i, n)| (format!("{t:?} mejora {i}"), &n.costo_mejora)));
        }
        costes.extend(r.nivel.ascenso.iter().map(|(n, a)| (format!("ascenso {n}"), &a.costo)));
        costes.extend(r.muralla.tarifa_por_celda.iter().enumerate().map(|(i, c)| (format!("celda de muralla {i}"), c)));
        for e in [crate::avanzadas::Etapa::Atalaya, crate::avanzadas::Etapa::Fuerte, crate::avanzadas::Etapa::Ciudadela] {
            costes.push((format!("{e:?}"), r.avanzadas.costo(e)));
        }
        costes.push(("materiales iniciales".into(), &r.materiales_iniciales));
        for (nombre, c) in costes {
            assert!(c.iter().all(|&(_, n)| n % 1_000 == 0), "{nombre}: {c:?}");
        }
    }

    #[test]
    fn los_bloques_se_leen_del_documento() {
        let doc = "x\n<!-- parametros:A -->\n```json\n{\"n\": 2.5}\n```\n<!-- /parametros -->\ny";
        assert_eq!(bloque_de(doc, "A").unwrap()["n"], 2.5);
        assert!(bloque_de(doc, "B").is_err());
        assert!(bloque_de("<!-- parametros:A -->\n```json\n{", "A").is_err());
    }

    #[test]
    fn la_identidad_de_las_reglas_son_sus_bloques_y_no_la_prosa() {
        let t = texto_de_parametros();
        assert!(t.starts_with("<!-- parametros:") && t.contains("\"materialesIniciales\""));
        assert!(!t.contains("Implementado en Rust") && !t.contains("## 1. Cómo corre"), "la prosa del documento no entra");
        assert_eq!(t.matches("<!-- parametros:").count(), t.matches("<!-- /parametros -->").count());
    }

    #[test]
    fn la_identidad_de_las_reglas_no_depende_de_los_finales_de_linea() {
        let lf = "prosa\n<!-- parametros:A -->\n```json\n{\"n\": 2.5}\n```\n<!-- /parametros -->\nmás prosa\n";
        assert_eq!(texto_de_parametros_de(&lf.replace('\n', "\r\n")), texto_de_parametros_de(lf));
        assert!(!texto_de_parametros().contains('\r'));
    }

    #[test]
    fn las_reglas_cargan_con_las_cifras_de_mechanics() {
        let r = Reglas::cargar();
        let p = &r.poblacion;
        assert_eq!((p.pesants_inicial, p.tasa_pesants, p.tasa_artesanos, p.tasa_nobleza), (60_000, 24_000, 30_000, 2_000));
        assert_eq!((p.tasa_pesants_empuje, p.duracion_empuje), (60_000, 24 * 3_600_000));
        assert_eq!((p.consumo_por_habitante, p.min_ciudadanos_nobleza), (10_000, 3));
        assert_eq!((p.hambre.nutricion_inicial, p.hambre.umbral_recuperacion, p.hambre.umbral_cobertura_mortalidad), (100_000, 40_000, 350_000));
        assert_eq!((p.hambre.factor_crecimiento_minimo, p.hambre.muerte_por_minuto, p.hambre.muerte_nobleza_por_minuto), (200_000, 500, 100));
        assert_eq!((p.impuesto_pesants, p.impuesto_artesanos, p.impuesto_nobleza), (4_000, 15_000, 60_000));
        // Economia_Construccion §9.2: política, estado y nutrición.
        let a = &p.alimentaria;
        assert_eq!((a.ventana, a.tolerancia, a.cobertura_maxima, a.enfriamiento_minutos), (15, 1_000, 1_100_000, 1440));
        assert_eq!(a.raciones, [1_100_000, UNO, 850_000, 650_000]);
        assert_eq!(a.factores_recaudacion, [UNO, UNO, 900_000, UNO]);
        assert_eq!(a.estados.map(|e| (e.cobertura_desde, e.nutricion_por_minuto, e.factor_crecimiento)), [(UNO, 250, UNO), (850_000, 0, 500_000), (650_000, -20, 0), (350_000, -60, 0), (0, -140, 0)]);
        assert_eq!((a.bandas.len(), a.bandas[2].nutricion_desde, a.bandas[4].factor_recaudacion), (5, 40_000, 650_000));
        assert_eq!((a.bonanza_cobertura_minima, a.bonanza_factor), (1_100_000, 1_250_000));
        // Consumo_Y_Saciedad §2: los ocho bienes, el trigo con ellos; el aporte sube con la categoría y el modificador solo llega a las clases de siempre.
        let bien = |r: Recurso| p.bienes.iter().find(|b| b.recurso == r).unwrap();
        assert_eq!(bien(Recurso::Pan), &BienDeConsumo { recurso: Recurso::Pan, categoria: Categoria::Basico, aporte: 150_000, clases: [true, false, false], modificador: 2_000_000 });
        assert_eq!(bien(Recurso::Carne), &BienDeConsumo { recurso: Recurso::Carne, categoria: Categoria::Basico, aporte: 150_000, clases: [true; 3], modificador: 1_200_000 });
        assert_eq!(bien(Recurso::Trigo), &BienDeConsumo { recurso: Recurso::Trigo, categoria: Categoria::Basico, aporte: 0, clases: [false; 3], modificador: UNO });
        assert_eq!((bien(Recurso::Queso).clases, bien(Recurso::Vino).clases, bien(Recurso::Aceite).aporte), ([false, true, false], [false, false, true], 500_000));
        assert_eq!((bien(Recurso::Cerveza).categoria, bien(Recurso::Cerveza).aporte, bien(Recurso::AceiteSesamo).categoria), (Categoria::Intermedio, 300_000, Categoria::Lujo));
        assert_eq!((p.bienes.len(), p.acompanamiento_por_cabeza), (8, 400));
        assert_eq!(r.capacidad_inicial, 800_000, "almacenes al doble desde el 2026-11-05");
        assert_eq!(r.politicas.catalogo.len(), 14);
        assert_eq!(r.politicas.slots["gobernador"].maximo, 5);
        assert!(!r.politicas.slots.contains_key("sacerdote") && r.politicas.catalogo.iter().all(|p| p.cargo != "sacerdote"));
        let flota = r.politicas.catalogo.iter().find(|p| p.id == "cupo_caravana_extra").unwrap();
        assert_eq!(flota.sumas["cupoCaravanaExtra"], 1);
    }

    #[test]
    fn producto_de_ppm() {
        assert_eq!(por(UNO, UNO), UNO);
        assert_eq!(por(800_000, 1_500_000), 1_200_000);
        assert_eq!(por(3, 500_000), 2, "1,5 redondea a 2");
        assert_eq!(por(-3, 500_000), -2);
        assert_eq!(razon(1, 3), 333_333);
        assert_eq!(razon(2, 3), 666_667);
    }
}

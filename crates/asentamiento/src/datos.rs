use crate::poblacion::{EstadoAlimentario, PoliticaAlimentaria};
use crate::recurso::Recurso;
use base::Mil;
use serde_json::Value;
use std::collections::BTreeMap;

pub const ECONOMIA: &str = include_str!("../../../Docs/Mechanics/Economia_Construccion.md");

pub const MURALLAS: &str = include_str!("../../../Docs/Mechanics/Murallas.md");

pub const ORDEN_PUBLICO: &str = include_str!("../../../Docs/Mechanics/Orden_Publico.md");

pub const UNO: i64 = 1_000_000;

pub fn bloque_de(doc: &str, nombre: &str) -> Result<Value, String> {
    let marca = format!("<!-- parametros:{nombre} -->");
    let ini = doc.find(&marca).ok_or_else(|| format!("no hay bloque «{nombre}»"))? + marca.len();
    let resto = &doc[ini..];
    let fin = resto.find("<!-- /parametros -->").ok_or_else(|| format!("el bloque «{nombre}» no se cierra"))?;
    let cuerpo = resto[..fin].trim();
    let cuerpo = cuerpo.strip_prefix("```json").and_then(|c| c.strip_suffix("```")).ok_or_else(|| format!("el bloque «{nombre}» no es json"))?;
    serde_json::from_str(cuerpo).map_err(|e| format!("bloque «{nombre}»: {e}"))
}

pub fn texto_de_parametros() -> String {
    let muralla = bloque_de(MURALLAS, "MURALLA").unwrap_or_else(|e| panic!("{e}"));
    texto_de_parametros_de(ECONOMIA) + &format!("<!-- parametros:MURALLA -->\n{muralla}\n<!-- /parametros -->\n") + &texto_de_parametros_de(ORDEN_PUBLICO)
}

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

pub fn bloque(nombre: &str) -> Value {
    exigir_bloque(ECONOMIA, nombre)
}

pub fn exigir_bloque(doc: &str, nombre: &str) -> Value {
    bloque_de(doc, nombre).unwrap_or_else(|e| panic!("{e}"))
}

pub fn ppm(x: f64) -> i64 {
    (x * UNO as f64).round() as i64
}

pub fn mil(x: f64) -> Mil {
    (x * 1000.0).round() as Mil
}

pub fn num(v: &Value, ruta: &str) -> f64 {
    ruta.split('.').try_fold(v, |v, k| v.get(k)).and_then(Value::as_f64).unwrap_or_else(|| panic!("falta el número «{ruta}»"))
}

pub fn por(a: i64, b: i64) -> i64 {
    let p = a as i128 * b as i128;
    ((p + p.signum() * (UNO as i128 / 2)) / UNO as i128) as i64
}

pub fn razon(a: i64, b: i64) -> i64 {
    let n = a as i128 * UNO as i128;
    ((n + n.signum() * (b as i128 / 2)) / b as i128) as i64
}

#[derive(Clone, Debug)]
pub struct Hambre {
    pub nutricion_inicial: Mil,
    pub umbral_recuperacion: Mil,
    pub factor_crecimiento_minimo: i64,
    pub umbral_muerte: Mil,
    pub umbral_cobertura_mortalidad: i64,
    pub muerte_por_minuto: i64,
    pub muerte_nobleza_por_minuto: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct DatosEstado {
    pub cobertura_desde: i64,
    pub nutricion_por_minuto: Mil,
    pub factor_crecimiento: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct BandaNutricion {
    pub nutricion_desde: Mil,
    pub factor_produccion: i64,
    pub factor_recaudacion: i64,
}

#[derive(Clone, Debug)]
pub struct ReglasAlimentarias {
    pub ventana: usize,
    pub tolerancia: i64,
    pub cobertura_maxima: i64,
    pub estados: [DatosEstado; 5],
    pub bandas: Vec<BandaNutricion>,
    pub enfriamiento_minutos: i64,
    pub raciones: [i64; 4],
    pub factores_recaudacion: [i64; 4],
    pub bonanza_cobertura_minima: i64,
    pub bonanza_factor: i64,
}

#[derive(Clone, Debug)]
pub struct ReglasPoblacion {
    pub pesants_inicial: Mil,
    pub tasa_pesants: i64,
    pub tasa_pesants_empuje: i64,
    pub duracion_empuje: i64,
    pub tasa_artesanos: i64,
    pub tasa_nobleza: i64,
    pub min_ciudadanos_nobleza: u32,
    pub consumo_por_habitante: i64,
    pub hambre: Hambre,
    pub alimentaria: ReglasAlimentarias,
    pub impuesto_pesants: i64,
    pub impuesto_artesanos: i64,
    pub impuesto_nobleza: i64,
    pub impuesto_minimo: i64,
    pub rinde_propio: i64,
    pub minutos_de_cesta: i64,
    pub bienes: Vec<BienDeConsumo>,
    pub acompanamiento_por_cabeza: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Categoria {
    Basico,
    Intermedio,
    Lujo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BienDeConsumo {
    pub recurso: Recurso,
    pub categoria: Categoria,
    pub aporte: i64,
    pub clases: [bool; 3],
    pub modificador: i64,
}

impl BienDeConsumo {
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
    pub factores: BTreeMap<String, i64>,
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
    pub capacidad_inicial: Mil,
    pub catalogo: crate::catalogo::Catalogo,
    pub construccion: crate::catalogo::ReglasConstruccion,
    pub mantenimiento: crate::mantenimiento::ReglasMantenimiento,
    pub nivel: crate::nivel::ReglasNivel,
    pub pueblos: crate::pueblos::ReglasPueblos,
    pub avanzadas: crate::avanzadas::ReglasAvanzadas,
    pub tamanos: TamanosMapa,
    pub muralla: crate::recintos::ReglasMuralla,
    pub materiales_iniciales: Vec<(Recurso, Mil)>,
    pub viviendas_iniciales: u32,
    pub max_fundadores: usize,
    pub largo_maximo_nombre: usize,
    pub madera_extra_caravana: Mil,
    pub caducidad_caravana: i64,
    pub densidad_bosque_maxima_fundar: Mil,
    pub pendiente_maxima_fundar: Mil,
    pub fraccion_reconstruccion: i64,
    pub fraccion_reconstruccion_arrasado: i64,
    pub orden: crate::orden::ReglasOrden,
    pub orilla: OrillaRio,
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TamanosMapa {
    pub plaza_sin_muralla: Vec<Mil>,
    pub plaza_con_muralla: Vec<Mil>,
    pub pueblo: Mil,
    pub aldea: Vec<Mil>,
    pub caserio_de_aldea: Vec<Mil>,
    pub caserio_de_aldea_ganadera: Mil,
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

    pub fn plaza(&self, nivel: u32, muralla: bool) -> Mil {
        del_nivel(if muralla { &self.plaza_con_muralla } else { &self.plaza_sin_muralla }, nivel)
    }

    pub fn aldea(&self, nivel: u32) -> Mil {
        del_nivel(&self.aldea, nivel)
    }

    pub fn aldea_mayor(&self) -> Mil {
        self.aldea.iter().copied().max().unwrap_or(0)
    }

    pub fn avanzada(&self, etapa: u32) -> Mil {
        del_nivel(&self.avanzada, etapa)
    }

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
            fraccion_reconstruccion_arrasado: ppm(num(&b("OCUPACION"), "fraccionReconstruccionArrasado")),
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
        let a = &p.alimentaria;
        assert_eq!((a.ventana, a.tolerancia, a.cobertura_maxima, a.enfriamiento_minutos), (15, 1_000, 1_100_000, 1440));
        assert_eq!(a.raciones, [1_100_000, UNO, 850_000, 650_000]);
        assert_eq!(a.factores_recaudacion, [UNO, UNO, 900_000, UNO]);
        assert_eq!(a.estados.map(|e| (e.cobertura_desde, e.nutricion_por_minuto, e.factor_crecimiento)), [(UNO, 250, UNO), (850_000, 0, 500_000), (650_000, -20, 0), (350_000, -60, 0), (0, -140, 0)]);
        assert_eq!((a.bandas.len(), a.bandas[2].nutricion_desde, a.bandas[4].factor_recaudacion), (5, 40_000, 650_000));
        assert_eq!((a.bonanza_cobertura_minima, a.bonanza_factor), (1_100_000, 1_250_000));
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

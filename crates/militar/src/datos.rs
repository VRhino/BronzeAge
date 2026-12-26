use crate::catalogo::Catalogo;
use asentamiento::datos::{mil, por, ppm, texto_de_parametros_de};
use asentamiento::Tipo;
use base::{Mil, MS_POR_MINUTO};
use serde_json::Value;

pub use asentamiento::datos::{exigir_bloque as bloque, num};

pub const HEROE_Y_TROPA: &str = include_str!("../../../Docs/Mechanics/Heroe_Y_Tropa.md");
pub const MOVIMIENTO: &str = include_str!("../../../Docs/Mechanics/Movimiento_Ejercitos.md");
pub const COMBATE: &str = include_str!("../../../Docs/Mechanics/Combate.md");
pub const PRESENCIA: &str = include_str!("../../../Docs/Mechanics/Presencia_Y_Convocatoria.md");
pub const CAMPAMENTOS: &str = include_str!("../../../Docs/Mechanics/Campamentos_Mercenarios.md");
pub const NIEBLA: &str = include_str!("../../../Docs/Mechanics/Niebla_De_Guerra.md");
pub const TECNOLOGIA: &str = include_str!("../../../Docs/Mechanics/Tecnologia_Aedas.md");

pub fn texto_de_parametros() -> String {
    [HEROE_Y_TROPA, MOVIMIENTO, COMBATE, PRESENCIA, CAMPAMENTOS, NIEBLA, TECNOLOGIA, objetos::datos::OBJETOS_DEL_HEROE].iter().map(|d| texto_de_parametros_de(d)).collect()
}

pub fn entero(v: &Value, ruta: &str) -> i64 {
    num(v, ruta) as i64
}

pub fn entero_como<T: TryFrom<i64>>(v: &Value, ruta: &str) -> T {
    T::try_from(entero(v, ruta)).unwrap_or_else(|_| panic!("«{ruta}» no cabe en su tipo"))
}

pub fn lista(v: &Value, ruta: &str) -> Vec<f64> {
    ruta.split('.').try_fold(v, |v, k| v.get(k)).and_then(Value::as_array).unwrap_or_else(|| panic!("falta la lista «{ruta}»")).iter().map(|x| x.as_f64().expect("número")).collect()
}

fn por_escalon(v: &Value) -> [f64; 5] {
    std::array::from_fn(|i| num(v, &(i + 1).to_string()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasLiderazgo {
    pub base: i64,
    pub nivel_del_tope: u32,
    pub tope: i64,
    pub coste_por_escalon: [i64; 5],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasHeroe {
    pub monedas_iniciales: i64,
    pub tope_atributo: i64,
    pub herido: i64,
    pub medalla: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasProgresion {
    pub experiencia_base: Mil,
    pub incrementos: Vec<(u32, Mil)>,
    pub nivel_de_tope: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasGuarnicion {
    pub por_nivel_edificio: Vec<i64>,
    pub por_nivel_caballerizas: Vec<i64>,
    pub recinto_completo_por_nivel: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasReclutamiento {
    pub oro_por_banda: [Mil; 5],
    pub sueldo_por_dia: i64,
    pub oro_por_caballo: Mil,
    pub horizonte_comida: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasLogistica {
    pub capacidad_carro: Mil,
    pub capacidad_viveres: Mil,
    pub factor_marcha: i64,
    pub factor_estacionado: i64,
    pub radio_encuentro: Mil,
    pub umbral_narrar_reposte: i64,
    pub factor_repostaje_en_zona: i64,
    pub bonus_viveres: BonusViveres,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusViveres {
    pub tecnologia: String,
    pub factor: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMovimiento {
    pub velocidad_jugador: Mil,
    pub consumo_por_participante: Mil,
    pub radio_puerta: Mil,
    pub vida_peticion_union: i64,
    pub radio_inspeccion: Mil,
    pub factor_velocidad_forzada: i64,
    pub factor_consumo_forzada: i64,
    pub factor_paso_por_plaza: i64,
    pub volver_a_base: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasFormacion {
    pub minimo: usize,
    pub plazo: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasVision {
    pub ejercito: Mil,
    pub jugador_solo: Mil,
    pub ciudad: Mil,
    pub pueblo: Mil,
    pub avanzada: [Mil; 3],
    pub tamano_celda: Mil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMilitar {
    pub racion_por_soldado: Mil,
    pub regeneracion_moral: Mil,
    pub degradacion_moral: Mil,
    pub desercion: i64,
    pub bonus_poder_por_nivel: i64,
    pub nivel_maximo: u8,
    pub experiencia_para_subir: Vec<Mil>,
    pub experiencia_unity_victoria: Mil,
    pub experiencia_unity_derrota: Mil,
    pub experiencia_heroe_bandidos: Vec<Mil>,
    pub experiencia_heroe_jugadores: Mil,
    pub experiencia_heroe_rebeldes: Mil,
    pub experiencia_heroe_derrota: Mil,
    pub experiencia_heroe_parte_con_numeros: i64,
    pub tecnologia_bonus_experiencia: String,
    pub bonus_experiencia: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasInspeccion {
    pub informe: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasIntel {
    pub radio_mirada: Mil,
    pub duracion_mirada: i64,
    pub enfriamiento_mirada: i64,
    pub oro_base: Mil,
    pub oro_por_unidad: Mil,
    pub oro_por_nivel: Mil,
    pub enfriamiento_informe: i64,
    pub cupo_campamento: u32,
    pub oro_region: Mil,
    pub enfriamiento_region: i64,
    pub caducidad_region: i64,
    pub oro_rumor_estano: Mil,
    pub radio_rumor_estano: Mil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasPresencia {
    pub retardo_desconexion: i64,
    pub avisos_por_codigo: usize,
    pub tope_aplazamiento: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMercenarios {
    pub recargo: i64,
    pub descuento_sin_asentamientos: i64,
    pub nivel_edificios: u8,
    pub valor_equipo_en_oro: Mil,
    pub poblacion_por_vivienda: i64,
    pub poblacion_por_hora: i64,
    pub poblacion_por_heroe: i64,
    pub oro_por_soldado_de_leva: Mil,
    pub edificios_militares: Vec<Tipo>,
    pub viviendas: usize,
    pub radio_proteccion: Mil,
    pub porcentaje_facciones: i64,
    pub racion_cada: i64,
}

pub use tecnologia::datos::ReglasTecnologias;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub tropas: Catalogo,
    pub version_catalogo_tropas: u32,
    pub liderazgo: ReglasLiderazgo,
    pub heroe: ReglasHeroe,
    pub progresion: ReglasProgresion,
    pub guarnicion: ReglasGuarnicion,
    pub reclutamiento: ReglasReclutamiento,
    pub logistica: ReglasLogistica,
    pub movimiento: ReglasMovimiento,
    pub formacion: ReglasFormacion,
    pub formaciones: crate::formaciones::ReglasFormaciones,
    pub vision: ReglasVision,
    pub militar: ReglasMilitar,
    pub presencia: ReglasPresencia,
    pub inspeccion: ReglasInspeccion,
    pub intel: ReglasIntel,
    pub mercenarios: ReglasMercenarios,
    pub tecnologias: ReglasTecnologias,
    pub objetos: objetos::Catalogo,
}

impl Reglas {
    pub fn cargar() -> Self {
        let (l, h, g) = (bloque(HEROE_Y_TROPA, "LIDERAZGO"), bloque(HEROE_Y_TROPA, "HEROE"), bloque(HEROE_Y_TROPA, "GUARNICION"));
        let (oro, lg, mv) = (bloque(HEROE_Y_TROPA, "RECLUTAMIENTO_ORO_POR_BANDA"), bloque(MOVIMIENTO, "LOGISTICA"), bloque(MOVIMIENTO, "MOVIMIENTO"));
        let (fm, vs, mi) = (bloque(MOVIMIENTO, "FORMACION_EJERCITO"), bloque(MOVIMIENTO, "VISION"), bloque(COMBATE, "MILITAR"));
        let (pr, me) = (bloque(PRESENCIA, "PRESENCIA"), bloque(CAMPAMENTOS, "MERCENARIOS"));
        let enteros = |v: Vec<f64>| v.into_iter().map(|x| x as i64).collect::<Vec<_>>();
        Reglas {
            tropas: Catalogo::de(&bloque(HEROE_Y_TROPA, "TROPAS_RECLUTABLES")),
            version_catalogo_tropas: entero_como(&bloque(HEROE_Y_TROPA, "VERSION_CATALOGO_TROPAS"), "version"),
            formaciones: crate::formaciones::ReglasFormaciones::de(&bloque(HEROE_Y_TROPA, "FORMACIONES"), &bloque(HEROE_Y_TROPA, "TROPAS_RECLUTABLES")),
            liderazgo: ReglasLiderazgo { base: entero(&l, "base"), nivel_del_tope: entero_como(&l, "nivelDelTope"), tope: entero(&l, "tope"), coste_por_escalon: por_escalon(&l["costePorEscalon"]).map(|x| x as i64) },
            heroe: ReglasHeroe { monedas_iniciales: entero(&h, "monedasIniciales"), tope_atributo: entero(&h, "topeAtributo"), herido: entero(&h, "heridoMinutos") * MS_POR_MINUTO, medalla: entero(&h, "medallaMinutos") * MS_POR_MINUTO },
            progresion: {
                let p = bloque(HEROE_Y_TROPA, "PROGRESION_HEROE");
                let incrementos = p["incrementos"].as_array().expect("PROGRESION_HEROE.incrementos").iter().map(|t| (entero_como(t, "desdeNivel"), mil(num(t, "suma")))).collect::<Vec<_>>();
                assert!(incrementos.windows(2).all(|w| w[0].0 < w[1].0) && incrementos.first().is_some_and(|t| t.0 >= 2), "PROGRESION_HEROE.incrementos: desde el nivel 2 y por nivel ascendente");
                ReglasProgresion { experiencia_base: mil(num(&p, "experienciaBase")), incrementos, nivel_de_tope: entero_como(&p, "nivelDeTope") }
            },
            guarnicion: ReglasGuarnicion {
                por_nivel_edificio: enteros(lista(&g, "cupoPorNivelEdificio")),
                por_nivel_caballerizas: enteros(lista(&g, "cupoPorNivelCaballerizas")),
                recinto_completo_por_nivel: enteros(lista(&g, "recintoCompletoPorNivel")),
            },
            reclutamiento: ReglasReclutamiento {
                oro_por_banda: por_escalon(&oro).map(mil),
                sueldo_por_dia: ppm(num(&bloque(HEROE_Y_TROPA, "SUELDO_GUARNICION"), "fraccionDelPrecioPorDia")),
                oro_por_caballo: mil(bloque(HEROE_Y_TROPA, "ORO_POR_CABALLO").as_f64().expect("ORO_POR_CABALLO")),
                horizonte_comida: entero(&bloque(HEROE_Y_TROPA, "RESERVA_CONSTRUCCION"), "horizonteMinutosComida"),
            },
            logistica: ReglasLogistica {
                capacidad_carro: mil(num(&lg, "capacidadCarroPorJugador")),
                capacidad_viveres: mil(num(&lg, "capacidadViveresPorHeroe")),
                factor_marcha: ppm(num(&lg, "factorConsumoEnMarcha")),
                factor_estacionado: ppm(num(&lg, "factorConsumoEstacionado")),
                radio_encuentro: mil(num(&lg, "radioEncuentro")),
                umbral_narrar_reposte: ppm(num(&lg, "umbralNarrarReposte")),
                factor_repostaje_en_zona: ppm(num(&lg, "factorRepostajeEnZona")),
                bonus_viveres: BonusViveres {
                    tecnologia: lg["bonusViveres"]["tecnologia"].as_str().expect("bonusViveres.tecnologia").to_owned(),
                    factor: ppm(num(&lg, "bonusViveres.factor")),
                },
            },
            movimiento: ReglasMovimiento {
                velocidad_jugador: mil(num(&mv, "velocidadJugador")),
                consumo_por_participante: mil(num(&mv, "consumoPorParticipante")),
                radio_puerta: mil(num(&mv, "radioPuerta")),
                vida_peticion_union: entero(&mv, "vidaPeticionUnionSegundos") * 1000,
                radio_inspeccion: mil(num(&mv, "radioInspeccion")),
                factor_velocidad_forzada: ppm(num(&mv, "factorVelocidadMarchaForzada")),
                factor_consumo_forzada: ppm(num(&mv, "factorConsumoMarchaForzada")),
                factor_paso_por_plaza: entero(&mv, "factorPasoPorPlaza"),
                volver_a_base: entero(&mv, "volverABaseHoras") * 60 * MS_POR_MINUTO,
            },
            formacion: ReglasFormacion { minimo: entero_como(&fm, "minimo"), plazo: entero(&fm, "plazoMinutos") * MS_POR_MINUTO },
            vision: ReglasVision { ejercito: mil(num(&vs, "ejercito")), jugador_solo: mil(num(&vs, "jugadorSolo")), ciudad: mil(num(&vs, "ciudad")), pueblo: mil(num(&vs, "pueblo")), avanzada: ["atalaya", "fuerte", "ciudadela"].map(|k| mil(num(&vs["avanzada"], k))), tamano_celda: mil(num(&bloque(NIEBLA, "EXPLORACION"), "tamanoCelda")) },
            militar: ReglasMilitar {
                racion_por_soldado: mil(num(&mi, "racionPorSoldadoPorMinuto")),
                regeneracion_moral: mil(num(&mi, "regeneracionMoralPorMinuto")),
                degradacion_moral: mil(num(&mi, "degradacionMoralSinRacion")),
                desercion: ppm(num(&mi, "desercionFraccionPorMinutoSinMoral")),
                bonus_poder_por_nivel: ppm(num(&mi, "bonusPoderPorNivelEscuadra")),
                nivel_maximo: entero_como(&mi, "nivelMaximoEscuadra"),
                experiencia_para_subir: lista(&mi, "experienciaParaSubirEscuadra").into_iter().map(mil).collect(),
                experiencia_unity_victoria: mil(num(&mi, "experienciaUnityPorVictoria")),
                experiencia_unity_derrota: mil(num(&mi, "experienciaUnityPorDerrota")),
                experiencia_heroe_bandidos: lista(&mi, "experienciaHeroeBandidos").into_iter().map(mil).collect(),
                experiencia_heroe_jugadores: mil(num(&mi, "experienciaHeroeJugadores")),
                experiencia_heroe_rebeldes: mil(num(&mi, "experienciaHeroeRebeldes")),
                experiencia_heroe_derrota: mil(num(&mi, "experienciaHeroeDerrota")),
                experiencia_heroe_parte_con_numeros: entero(&mi, "experienciaHeroeParteConNumeros"),
                tecnologia_bonus_experiencia: mi["bonusExperiencia"]["tecnologia"].as_str().expect("bonusExperiencia.tecnologia").to_owned(),
                bonus_experiencia: ppm(num(&mi, "bonusExperiencia.pct") / 100.0),
            },
            presencia: ReglasPresencia { retardo_desconexion: entero(&pr, "retardoDesconexionMs"), avisos_por_codigo: entero_como(&pr, "avisosPorCodigo"), tope_aplazamiento: entero(&pr, "topeAplazamientoMs") },
            inspeccion: ReglasInspeccion { informe: entero(&bloque(NIEBLA, "INSPECCION"), "informeMinutos") * MS_POR_MINUTO },
            intel: {
                let i = bloque(NIEBLA, "INTEL");
                ReglasIntel {
                    radio_mirada: mil(num(&i, "mirada.radio")),
                    duracion_mirada: entero(&i, "mirada.duracionMinutos") * MS_POR_MINUTO,
                    enfriamiento_mirada: entero(&i, "mirada.cooldownMinutos") * MS_POR_MINUTO,
                    oro_base: mil(num(&i, "mirada.oroBase")),
                    oro_por_unidad: mil(num(&i, "mirada.oroPorUnidad")),
                    oro_por_nivel: mil(num(&i, "informe.oroPorNivel")),
                    enfriamiento_informe: entero(&i, "informe.cooldownMinutos") * MS_POR_MINUTO,
                    cupo_campamento: entero_como(&i, "campamento.cupoMiradas"),
                    oro_region: mil(num(&i, "region.oro")),
                    enfriamiento_region: entero(&i, "region.cooldownMinutos") * MS_POR_MINUTO,
                    caducidad_region: entero(&i, "region.caducidadMinutos") * MS_POR_MINUTO,
                    oro_rumor_estano: mil(num(&i, "rumores.vetasEstano.oro")),
                    radio_rumor_estano: mil(num(&i, "rumores.vetasEstano.radio")),
                }
            },
            mercenarios: ReglasMercenarios {
                recargo: ppm(num(&me, "recargo")),
                descuento_sin_asentamientos: ppm(num(&me, "descuentoSinAsentamientos")),
                nivel_edificios: entero_como(&me, "nivelEdificios"),
                valor_equipo_en_oro: mil(num(&me, "valorEquipoEnOro")),
                poblacion_por_vivienda: entero(&me, "poblacionPorVivienda"),
                poblacion_por_hora: entero(&me, "poblacionPorHora"),
                poblacion_por_heroe: entero(&me, "poblacionPorHeroe"),
                oro_por_soldado_de_leva: mil(num(&me, "oroPorSoldadoDeLeva")),
                edificios_militares: nombres(&me, "edificiosMilitares").iter().map(|n| Tipo::desde_nombre(n).unwrap_or_else(|| panic!("edificio «{n}» desconocido"))).collect(),
                viviendas: nombres(&me, "edificiosFijos").iter().filter(|n| *n == "vivienda").count(),
                radio_proteccion: mil(num(&me, "radioProteccion")),
                porcentaje_facciones: ppm(num(&me, "tecnologia.porcentajeFacciones")),
                racion_cada: entero(&me, "racion.cadaMinutos") * MS_POR_MINUTO,
            },
            tecnologias: ReglasTecnologias::cargar(),
            objetos: objetos::Catalogo::default(),
        }
    }

    pub fn de_faccion(&self, tiene: impl Fn(&str) -> bool) -> Reglas {
        let mut r = self.clone();
        if tiene(&r.logistica.bonus_viveres.tecnologia) {
            r.logistica.capacidad_viveres = por(r.logistica.capacidad_viveres, r.logistica.bonus_viveres.factor);
        }
        r
    }
}

fn nombres(v: &Value, ruta: &str) -> Vec<String> {
    v.get(ruta).and_then(Value::as_array).unwrap_or_else(|| panic!("falta la lista «{ruta}»")).iter().map(|x| x.as_str().expect("texto").to_owned()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use asentamiento::datos::bloque_de;
    use std::collections::BTreeMap;

    fn bloques_de(doc: &str) -> BTreeMap<String, Value> {
        let mut m = BTreeMap::new();
        let mut resto = doc;
        while let Some(i) = resto.find("<!-- parametros:") {
            let nombre = resto[i + 16..].split(" -->").next().unwrap().to_owned();
            if let Ok(b) = bloque_de(doc, &nombre) {
                m.insert(nombre, b);
            }
            resto = &resto[i + 16..];
        }
        m
    }

    #[test]
    fn los_bloques_repetidos_entre_documentos_coinciden() {
        const BATALLA: &str = include_str!("../../../Docs/Mechanics/Batalla_Unity_Ciclo.md");
        let docs = [HEROE_Y_TROPA, MOVIMIENTO, COMBATE, PRESENCIA, CAMPAMENTOS, NIEBLA, TECNOLOGIA, BATALLA, include_str!("../../../Docs/Mechanics/Reloj_Y_Eventos.md")];
        let todos: Vec<_> = docs.iter().map(|d| bloques_de(d)).collect();
        let mut repetidos = 0;
        for (i, a) in todos.iter().enumerate() {
            for b in &todos[i + 1..] {
                for (nombre, va) in a {
                    if let Some(vb) = b.get(nombre) {
                        repetidos += 1;
                        assert_eq!(va, vb, "el bloque «{nombre}» dice cosas distintas en dos documentos");
                    }
                }
            }
        }
        assert!(repetidos >= 5, "HEROE, CHATARRA, VISION, PRESENCIA y MERCENARIOS están en dos documentos ({repetidos})");
    }

    #[test]
    fn la_logistica_de_campana_da_a_su_faccion_un_50_por_ciento_mas_de_viveres_por_heroe() {
        let r = Reglas::cargar();
        assert_eq!(r.de_faccion(|t| t == "logistica_campana").logistica.capacidad_viveres, 52_500);
        assert_eq!(r.de_faccion(|t| t == "cuerpo_oficiales").logistica.capacidad_viveres, 35_000, "otra tecnología no");
        assert_eq!(r.de_faccion(|t| t == "logistica_campana").logistica.capacidad_carro, r.logistica.capacidad_carro, "solo los víveres");
    }

    #[test]
    fn las_cifras_vigentes_son_las_de_los_bloques_sin_correcciones() {
        let r = Reglas::cargar();
        assert_eq!((r.liderazgo.base, r.liderazgo.nivel_del_tope, r.liderazgo.tope, r.liderazgo.coste_por_escalon), (14, 25, 100, [7, 14, 22, 32, 45]));
        assert_eq!(r.progresion, ReglasProgresion { experiencia_base: 3_000, incrementos: vec![(2, 3_000), (10, 10_000), (20, 20_000)], nivel_de_tope: 50 });
        assert_eq!((r.heroe.monedas_iniciales, r.heroe.tope_atributo, r.heroe.herido), (1_500, 100, 2 * MS_POR_MINUTO));
        assert_eq!(r.version_catalogo_tropas, 6, "la de las cifras de combate de las tropas (Heroe_Y_Tropa §12)");
        assert_eq!(r.guarnicion.por_nivel_edificio, vec![7, 14, 22]);
        assert_eq!(r.guarnicion.por_nivel_caballerizas, vec![0, 14, 32]);
        assert_eq!(r.guarnicion.recinto_completo_por_nivel, vec![10, 15, 20]);
        assert_eq!((r.reclutamiento.oro_por_banda, r.reclutamiento.sueldo_por_dia), ([4_000, 10_000, 20_000, 40_000, 80_000], 250_000));
        assert_eq!((r.reclutamiento.oro_por_caballo, r.reclutamiento.horizonte_comida), (5_000, 8));
        assert_eq!((r.logistica.capacidad_carro, r.logistica.capacidad_viveres, r.logistica.radio_encuentro), (500_000, 35_000, 2_000));
        assert_eq!((r.logistica.umbral_narrar_reposte, r.logistica.factor_repostaje_en_zona), (500_000, 1_250_000));
        assert_eq!((r.logistica.factor_marcha, r.logistica.factor_estacionado), (500_000, 50_000));
        assert_eq!(r.logistica.bonus_viveres, BonusViveres { tecnologia: "logistica_campana".into(), factor: 1_500_000 });
        assert_eq!((r.movimiento.velocidad_jugador, r.movimiento.consumo_por_participante, r.movimiento.radio_puerta), (66_000, 50, 1_000));
        assert_eq!((r.movimiento.vida_peticion_union, r.movimiento.radio_inspeccion, r.inspeccion.informe), (10_000, 8_000, 10 * MS_POR_MINUTO));
        assert_eq!((r.formacion.minimo, r.formacion.plazo), (3, 10 * MS_POR_MINUTO));
        assert_eq!((r.vision.ejercito, r.vision.jugador_solo), (30_000, 15_000));
        assert_eq!((r.vision.ciudad, r.vision.pueblo, r.vision.avanzada), (20_000, 12_000, [24_000, 30_000, 36_000]));
        assert_eq!((r.presencia.retardo_desconexion, r.presencia.tope_aplazamiento), (150_000, 300_000));
        let i = &r.intel;
        assert_eq!((i.oro_region, i.enfriamiento_region, i.caducidad_region), (60_000, 360 * MS_POR_MINUTO, 200 * MS_POR_MINUTO), "el informe de región, de precio fijo (tanda 69)");
    }

    #[test]
    fn la_ficha_militar_de_las_escuadras() {
        let m = Reglas::cargar().militar;
        assert_eq!((m.racion_por_soldado, m.regeneracion_moral, m.degradacion_moral), (15, 5_000, 20_000));
        assert_eq!((m.desercion, m.bonus_poder_por_nivel, m.nivel_maximo), (50_000, 30_000, 10));
        assert_eq!(m.experiencia_para_subir, vec![10_000, 25_000, 50_000, 100_000, 150_000, 200_000, 250_000, 275_000, 315_000], "la curva de 1.375 (Heroe_Y_Tropa §10.2)");
        assert_eq!((m.experiencia_unity_victoria, m.experiencia_unity_derrota), (4_000, 2_000));
        assert_eq!((m.tecnologia_bonus_experiencia.as_str(), m.bonus_experiencia), ("ejercito_permanente", 100_000));
        assert!(Reglas::cargar().tecnologias.todas.contains(&m.tecnologia_bonus_experiencia), "la tecnología del bonus existe");
    }

    #[test]
    fn los_mercenarios_y_el_campamento() {
        let m = Reglas::cargar().mercenarios;
        assert_eq!((m.recargo, m.descuento_sin_asentamientos, m.nivel_edificios), (1_500_000, 600_000, 3));
        assert_eq!((m.valor_equipo_en_oro, m.poblacion_por_vivienda, m.poblacion_por_hora, m.poblacion_por_heroe, m.oro_por_soldado_de_leva), (8_000, 10, 30, 30, 1_000));
        assert_eq!((m.edificios_militares, m.viviendas, m.porcentaje_facciones), (vec![Tipo::Barracon, Tipo::GaleriaDeTiro, Tipo::Caballerizas], 16, 500_000));
        assert_eq!(m.racion_cada, 30 * MS_POR_MINUTO, "la ración gratis del campamento, cada 30 minutos");
        assert_eq!(m.radio_proteccion, 10_000, "nadie inicia un combate a 10 unidades de un campamento");
    }

    #[test]
    fn las_tecnologias_son_las_del_bloque_y_las_de_arranque_las_dos_del_inicio() {
        let t = Reglas::cargar().tecnologias;
        let mut arranque = t.de_arranque.clone();
        arranque.sort();
        assert_eq!(arranque, vec!["hostigamiento_tribal".to_owned(), "leva_comunal".to_owned()]);
        assert!(t.todas.len() > 10 && t.todas.contains(&"leva_comunal".to_owned()) && t.todas.contains(&"arco_compuesto".to_owned()));
        let r = Reglas::cargar();
        assert!(r.tropas.iter().all(|d| t.todas.contains(&d.tecnologia)), "toda tropa pide una tecnología que existe");
    }

    #[test]
    fn la_identidad_son_los_bloques_y_no_la_prosa() {
        let t = texto_de_parametros();
        assert!(t.contains("\"mineros\"") && t.contains("capacidadViveresPorHeroe") && t.contains("poderPorHeroe") && t.contains("retardoDesconexionMs"));
        assert!(!t.contains("umbralRecalculo") && !t.contains("umbralCapturaCaravana") && !t.contains("radioReabastecimiento"));
        assert_eq!(t.matches("<!-- parametros:").count(), t.matches("<!-- /parametros -->").count());
    }
}

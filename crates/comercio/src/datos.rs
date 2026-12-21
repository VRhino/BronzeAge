use asentamiento::datos::{exigir_bloque as bloque, mil, num, ppm, texto_de_parametros_de};
use asentamiento::Recurso;
use base::{Instante, Mil, MS_POR_MINUTO};
use serde_json::Value;
use std::collections::BTreeMap;

pub const COMERCIO: &str = include_str!("../../../Docs/Mechanics/Comercio_Caravanas.md");
pub const TECNOLOGIA: &str = include_str!("../../../Docs/Mechanics/Tecnologia_Aedas.md");
pub const MOVIMIENTO: &str = include_str!("../../../Docs/Mechanics/Movimiento_Ejercitos.md");

pub const PUNTO: i64 = 1_000_000;

pub fn texto_de_parametros() -> String {
    [COMERCIO, TECNOLOGIA, MOVIMIENTO].iter().map(|d| texto_de_parametros_de(d)).collect()
}

fn costo(v: &Value) -> Vec<(Recurso, Mil)> {
    let mut c: Vec<_> = v
        .as_object()
        .expect("costo")
        .iter()
        .map(|(k, x)| (Recurso::desde_nombre(k).unwrap_or_else(|| panic!("recurso «{k}»")), mil(x.as_f64().expect("cantidad"))))
        .collect();
    c.sort();
    c
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasComision {
    pub tasa_misma_faccion: i64,
    pub tasa_externa: i64,
    pub bonus_por_distancia_max: i64,
    pub distancia_para_bonus_max: Mil,
    pub vida_flujo_neto: Instante,
    pub vida_cesta_importada: Instante,
}

impl ReglasPrecio {
    pub fn base_de(&self, r: Recurso) -> Option<i64> {
        self.base.get(&r).or_else(|| self.derivados.get(&r)).copied()
    }

    pub fn cotizados(&self) -> impl Iterator<Item = Recurso> + '_ {
        self.base.keys().chain(self.derivados.keys()).copied()
    }
}

fn precios_derivados(base: &BTreeMap<Recurso, i64>, catalogo: &asentamiento::Catalogo) -> BTreeMap<Recurso, i64> {
    let mut derivados: BTreeMap<Recurso, i64> = BTreeMap::new();
    loop {
        let mut cambio = false;
        for rec in catalogo.recetas().filter(|rec| !base.contains_key(&rec.produce)) {
            let suma = rec.consume_por_unidad.iter().map(|&(i, n)| base.get(&i).or_else(|| derivados.get(&i)).map(|&p| n * p / 1_000)).sum::<Option<i64>>();
            if let Some(p) = suma.filter(|&p| p > 0 && derivados.get(&rec.produce).is_none_or(|&antes| p < antes)) {
                derivados.insert(rec.produce, p);
                cambio = true;
            }
        }
        if !cambio {
            return derivados;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasPrecio {
    pub base: BTreeMap<Recurso, i64>,
    pub derivados: BTreeMap<Recurso, i64>,
    pub stock_objetivo_global: Mil,
    pub factor_min: i64,
    pub factor_max: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasTrueque {
    pub plazo: i64,
    pub retencion_terminados: i64,
    pub max_propuestos_por_plaza: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasAsignacion {
    pub peso_urgencia_expiracion: i64,
    pub peso_urgencia_volumen: i64,
    pub peso_cercania: i64,
    pub distancia_referencia: Mil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefCarro {
    pub capacidad_base: Mil,
    pub costo: Vec<(Recurso, Mil)>,
    pub exige_carpinteria: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefAnimal {
    pub factor_carga: i64,
    pub velocidad: Mil,
    pub costo: Vec<(Recurso, Mil)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefCategoria {
    pub capacidad: Mil,
    pub velocidad: Mil,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasFlota {
    pub basico: DefCarro,
    pub reforzado: DefCarro,
    pub buey: DefAnimal,
    pub caballo: DefAnimal,
    pub camello: DefAnimal,
    pub cooldown_creacion: i64,
    pub k_preparacion_por_carro: i64,
    pub preparacion_minima: i64,
    pub max_programacion: i64,
    pub espera_acarreo: i64,
    pub liderazgo_por_nivel_mercado: Vec<i64>,
    pub militar: DefCategoria,
    pub construccion: DefCategoria,
    pub contrabando: DefCategoria,
    pub carros_caravana_grande: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasEncargo {
    pub tiempo_carga: i64,
    pub tiempo_descarga: i64,
    pub parada_minima: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasRed {
    pub caducidad: i64,
    pub escalon_camino: u32,
    pub escalon_calzada: u32,
    pub logro_rutas: u32,
    pub logro_facciones: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMercado {
    pub historial_por_plaza: usize,
    pub plazo_orden: i64,
    pub max_activas_por_plaza: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasReputacion {
    pub decaimiento_por_minuto: i64,
    pub bonus_trueque_cumplido: i64,
    pub penalizacion_trueque_incumplido: i64,
    pub bonus_liberar_vasallo_voluntario: i64,
    pub penalizacion_rebelion_para_senora: i64,
    pub penalizacion_romper_alianza: i64,
    pub penalizacion_atacar_aliado: i64,
    pub bonus_defender_vasallo: i64,
    pub penalizacion_no_defender_vasallo: i64,
    pub penalizacion_guerra_tras_romper_alianza: i64,
    pub ventana_guerra_tras_romper_alianza: i64,
    pub bonus_por_minuto_alianza_activa: i64,
    pub umbral_bajo_para_embajador: i64,
    pub umbral_bajo_para_comision: i64,
    pub factor_comision_por_reputacion_baja: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMercenarios {
    pub cada: i64,
    pub proporcion_repone: i64,
    pub tope_por_bien: Mil,
    pub stock_inicial: Mil,
    pub pilas: BTreeMap<Recurso, Mil>,
    pub cupo_diario: BTreeMap<Recurso, Mil>,
    pub precio_fijo: BTreeMap<Recurso, i64>,
    pub margen: i64,
    pub capacidad_almacen_personal: Mil,
    pub capacidad_viveres_por_heroe: Mil,
    pub porcentaje_refundacion: i64,
    pub excluidos_refundacion: Vec<Recurso>,
    pub fuera_de_venta: Vec<Recurso>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Navegacion {
    pub atraccion_por_peso: i64,
    pub atraccion_min: i64,
    pub factor_camino: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub comision: ReglasComision,
    pub precio: ReglasPrecio,
    pub trueque: ReglasTrueque,
    pub asignacion: ReglasAsignacion,
    pub flota: ReglasFlota,
    pub encargo: ReglasEncargo,
    pub peaje: i64,
    pub red: ReglasRed,
    pub mercado: ReglasMercado,
    pub reputacion: ReglasReputacion,
    pub mercenarios: ReglasMercenarios,
    pub navegacion: Navegacion,
}

impl Reglas {
    pub fn cargar() -> Self {
        Self::de(&|n| bloque(COMERCIO, n))
    }

    fn de(b: &dyn Fn(&str) -> Value) -> Self {
        let c = b("COMISION");
        let comision = ReglasComision {
            tasa_misma_faccion: ppm(num(&c, "tasaMismaFaccion")),
            tasa_externa: ppm(num(&c, "tasaExterna")),
            bonus_por_distancia_max: ppm(num(&c, "bonusPorDistanciaMax")),
            distancia_para_bonus_max: mil(num(&c, "distanciaParaBonusMax")),
            vida_flujo_neto: num(&c, "flujoNetoDias") as i64 * 24 * 60 * MS_POR_MINUTO,
            vida_cesta_importada: num(&c, "cestaImportadaHoras") as i64 * 60 * MS_POR_MINUTO,
        };
        let pb = b("PRECIO_BASE");
        let base = pb
            .as_object()
            .expect("PRECIO_BASE")
            .iter()
            .map(|(k, v)| (Recurso::desde_nombre(k).unwrap_or_else(|| panic!("recurso «{k}»")), ppm(v.as_f64().expect("precio"))))
            .collect();
        let pr = b("PRECIO_REFERENCIA");
        let derivados = precios_derivados(&base, &asentamiento::Catalogo::de(&asentamiento::datos::bloque("EDIFICIO_CATALOGO")));
        let precio = ReglasPrecio { base, derivados, stock_objetivo_global: mil(num(&pr, "stockObjetivoGlobal")), factor_min: ppm(num(&pr, "factorMin")), factor_max: ppm(num(&pr, "factorMax")) };
        let t = b("TRUEQUE");
        let trueque = ReglasTrueque { plazo: num(&t, "plazoMinutosPorDefecto") as i64 * MS_POR_MINUTO, retencion_terminados: num(&t, "retencionTerminadosMinutos") as i64 * MS_POR_MINUTO, max_propuestos_por_plaza: num(&t, "maxPropuestosPorPlaza") as usize };
        let a = b("ASIGNACION_CARAVANA");
        let asignacion = ReglasAsignacion {
            peso_urgencia_expiracion: ppm(num(&a, "pesoUrgenciaExpiracion")),
            peso_urgencia_volumen: ppm(num(&a, "pesoUrgenciaVolumen")),
            peso_cercania: ppm(num(&a, "pesoCercania")),
            distancia_referencia: mil(num(&a, "distanciaReferencia")),
        };
        let (cc, ac) = (b("CARRO_CATALOGO"), b("ANIMAL_CATALOGO"));
        let carro = |k: &str| DefCarro { capacidad_base: mil(num(&cc, &format!("{k}.capacidadBase"))), costo: costo(&cc[k]["costo"]), exige_carpinteria: cc[k]["fabrica"] == "carpinteria" };
        let animal = |k: &str| DefAnimal {
            factor_carga: ppm(num(&ac, &format!("{k}.factorCarga"))),
            velocidad: mil(num(&ac, &format!("{k}.velocidad"))),
            costo: costo(&ac[k]["costo"]),
        };
        let (cat, esc, prep, cool) = (b("CARAVANA_CATALOGO"), b("CARAVANA_ESCOLTA"), b("CARAVANA_PREPARACION"), b("CARAVANA_COOLDOWN"));
        let categoria = |k: &str| DefCategoria { capacidad: mil(num(&cat, &format!("{k}.capacidad"))), velocidad: mil(num(&cat, &format!("{k}.velocidad"))) };
        let vision = bloque(MOVIMIENTO, "VISION");
        let flota = ReglasFlota {
            basico: carro("basico"),
            reforzado: carro("reforzado"),
            buey: animal("buey"),
            caballo: animal("caballo"),
            camello: animal("camello"),
            cooldown_creacion: num(&cool, "cooldownMinutos") as i64 * MS_POR_MINUTO,
            k_preparacion_por_carro: num(&prep, "kPorCarro") as i64 * MS_POR_MINUTO,
            preparacion_minima: num(&prep, "minimoMinutos") as i64 * MS_POR_MINUTO,
            max_programacion: num(&prep, "maxProgramacionDias") as i64 * 24 * 60 * MS_POR_MINUTO,
            espera_acarreo: num(&b("ACARREO"), "esperaMinutos") as i64 * MS_POR_MINUTO,
            liderazgo_por_nivel_mercado: esc["liderazgoPorNivelMercado"].as_array().expect("liderazgoPorNivelMercado").iter().map(|x| x.as_i64().expect("liderazgo")).collect(),
            militar: categoria("militar"),
            construccion: categoria("construccion"),
            contrabando: categoria("contrabando"),
            carros_caravana_grande: num(&vision, "caravanaGrande.carros") as usize,
        };
        let en = b("ENCARGO");
        let encargo = ReglasEncargo {
            tiempo_carga: num(&en, "tiempoCargaMinutosPorCarro") as i64 * MS_POR_MINUTO,
            tiempo_descarga: num(&en, "tiempoDescargaMinutosPorCarro") as i64 * MS_POR_MINUTO,
            parada_minima: num(&en, "paradaMinimaMinutos") as i64 * MS_POR_MINUTO,
        };
        let rc = b("RED_CAMINOS");
        let red = ReglasRed {
            caducidad: num(&rc, "caducidadMinutos") as i64 * MS_POR_MINUTO,
            escalon_camino: num(&rc, "escalonCamino") as u32,
            escalon_calzada: num(&rc, "escalonCalzada") as u32,
            logro_rutas: num(&rc, "logroRutas") as u32,
            logro_facciones: num(&rc, "logroFacciones") as u32,
        };
        let m = b("MERCADO");
        let mercado = ReglasMercado { historial_por_plaza: num(&m, "historialPorPlaza") as usize, plazo_orden: num(&m, "plazoOrdenMinutos") as i64 * MS_POR_MINUTO, max_activas_por_plaza: num(&m, "maxActivasPorPlaza") as usize };
        let p = |k: &str| (num(&b("REPUTACION"), k) * PUNTO as f64).round() as i64;
        let reputacion = ReglasReputacion {
            decaimiento_por_minuto: p("decaimientoPorMinuto"),
            bonus_trueque_cumplido: p("bonusTruequeCumplido"),
            penalizacion_trueque_incumplido: p("penalizacionTruequeIncumplido"),
            bonus_liberar_vasallo_voluntario: p("bonusLiberarVasalloVoluntario"),
            penalizacion_rebelion_para_senora: p("penalizacionRebelionParaSenora"),
            penalizacion_romper_alianza: p("penalizacionRomperAlianza"),
            penalizacion_atacar_aliado: p("penalizacionAtacarAliado"),
            bonus_defender_vasallo: p("bonusDefenderVasallo"),
            penalizacion_no_defender_vasallo: p("penalizacionNoDefenderVasallo"),
            penalizacion_guerra_tras_romper_alianza: p("penalizacionGuerraTrasRomperAlianza"),
            ventana_guerra_tras_romper_alianza: num(&b("REPUTACION"), "ventanaGuerraTrasRomperAlianzaDias") as i64 * 24 * 60 * MS_POR_MINUTO,
            bonus_por_minuto_alianza_activa: p("bonusPorMinutoAlianzaActiva"),
            umbral_bajo_para_embajador: p("umbralBajoParaEmbajador"),
            umbral_bajo_para_comision: p("umbralBajoParaComision"),
            factor_comision_por_reputacion_baja: ppm(num(&b("REPUTACION"), "factorComisionPorReputacionBaja")),
        };
        let mer = bloque(TECNOLOGIA, "MERCENARIOS");
        let por_recurso = |ruta: &str| -> BTreeMap<Recurso, Mil> {
            mer["mercado"][ruta].as_object().expect(ruta).iter().map(|(k, v)| (Recurso::desde_nombre(k).expect("recurso"), mil(v.as_f64().expect("cantidad")))).collect()
        };
        let mercenarios = ReglasMercenarios {
            cada: num(&mer, "mercado.cadaHoras") as i64 * 60 * MS_POR_MINUTO,
            proporcion_repone: ppm(num(&mer, "mercado.proporcionRepone")),
            tope_por_bien: mil(num(&mer, "mercado.topePorBien")),
            stock_inicial: mil(num(&mer, "mercado.stockInicial")),
            pilas: por_recurso("pilas"),
            cupo_diario: por_recurso("cupoDiario"),
            precio_fijo: mer["mercado"]["precioFijo"].as_object().expect("precioFijo").iter().map(|(k, v)| (Recurso::desde_nombre(k).expect("recurso"), ppm(v.as_f64().expect("precio")))).collect(),
            margen: ppm(num(&mer, "mercado.margen")),
            capacidad_almacen_personal: mil(num(&b("ALMACEN_PERSONAL"), "capacidad")),
            capacidad_viveres_por_heroe: mil(num(&bloque(MOVIMIENTO, "LOGISTICA"), "capacidadViveresPorHeroe")),
            porcentaje_refundacion: ppm(num(&mer, "refundacion.porcentajeCoste")),
            excluidos_refundacion: mer["refundacion"]["excluir"].as_array().expect("refundacion.excluir").iter().map(|r| Recurso::desde_nombre(r.as_str().expect("recurso")).expect("recurso de refundacion.excluir")).collect(),
            fuera_de_venta: mer["mercado"]["fueraDeVenta"].as_array().expect("mercado.fueraDeVenta").iter().map(|r| Recurso::desde_nombre(r.as_str().expect("recurso")).expect("recurso de mercado.fueraDeVenta")).collect(),
        };
        let nv = b("NAVEGACION");
        let navegacion = Navegacion {
            atraccion_por_peso: ppm(num(&nv, "atraccionPorPeso")),
            atraccion_min: ppm(num(&nv, "atraccionMin")),
            factor_camino: ppm(num(&b("COSTE_MOVIMIENTO"), "factorCamino")),
        };
        Reglas {
            comision,
            precio,
            trueque,
            asignacion,
            flota,
            encargo,
            peaje: ppm(num(&b("PEAJE_PASO"), "tasa")),
            red,
            mercado,
            reputacion,
            mercenarios,
            navegacion,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_reglas_cargan_con_las_cifras_vigentes() {
        let r = Reglas::cargar();
        assert_eq!((r.comision.tasa_misma_faccion, r.comision.tasa_externa, r.comision.bonus_por_distancia_max), (30_000, 80_000, 1_500_000));
        assert_eq!(r.comision.distancia_para_bonus_max, 120_000);
        assert_eq!(r.asignacion.distancia_referencia, 120_000);
        assert_eq!((r.asignacion.peso_urgencia_expiracion, r.asignacion.peso_urgencia_volumen, r.asignacion.peso_cercania), (500_000, 300_000, 200_000));
        assert_eq!(r.precio.base[&Recurso::Piedra], 1_200_000);
        assert!(!r.precio.base.contains_key(&Recurso::Oro), "el oro no cotiza");
        assert_eq!((r.precio.stock_objetivo_global, r.precio.factor_min, r.precio.factor_max), (500_000, 400_000, 3_000_000));
        assert_eq!((r.trueque.plazo, r.trueque.retencion_terminados), (1440 * 60_000, 10_080 * 60_000));
        assert_eq!((r.flota.basico.capacidad_base, r.flota.reforzado.capacidad_base), (500_000, 800_000));
        assert!(r.flota.reforzado.exige_carpinteria && !r.flota.basico.exige_carpinteria);
        assert_eq!((r.flota.buey.velocidad, r.flota.caballo.velocidad, r.flota.camello.velocidad), (24_000, 36_000, 28_500));
        assert_eq!((r.flota.buey.factor_carga, r.flota.caballo.factor_carga, r.flota.camello.factor_carga), (1_000_000, 500_000, 750_000));
        assert_eq!(r.flota.buey.costo, vec![(Recurso::Oro, 12_000)]);
        assert_eq!(r.flota.basico.costo, vec![(Recurso::Madera, 20_000)]);
        assert_eq!((r.flota.cooldown_creacion, r.flota.k_preparacion_por_carro, r.flota.max_programacion), (10 * 60_000, 2 * 60_000, 3 * 24 * 60 * 60_000));
        assert_eq!(r.flota.liderazgo_por_nivel_mercado, vec![100, 200, 300]);
        assert_eq!(r.flota.carros_caravana_grande, 3);
        assert_eq!((r.encargo.tiempo_carga, r.encargo.tiempo_descarga), (2 * 60_000, 2 * 60_000));
        assert_eq!((r.flota.militar.velocidad, r.flota.construccion.capacidad), (12_000, 150_000));
        assert_eq!(r.peaje, 20_000);
        assert_eq!((r.red.caducidad, r.red.escalon_camino, r.red.escalon_calzada, r.red.logro_rutas, r.red.logro_facciones), (4320 * 60_000, 2, 6, 10, 3));
        assert_eq!((r.mercado.historial_por_plaza, r.mercado.plazo_orden), (200, 200 * 60_000));
    }

    #[test]
    fn la_reputacion_usa_las_decisiones_del_autor() {
        let r = Reglas::cargar().reputacion;
        assert_eq!((r.decaimiento_por_minuto, r.bonus_por_minuto_alianza_activa), (2_000, 500));
        assert!(r.bonus_por_minuto_alianza_activa < r.decaimiento_por_minuto);
        assert_eq!((r.bonus_trueque_cumplido, r.penalizacion_trueque_incumplido), (5 * PUNTO, -8 * PUNTO));
        assert_eq!((r.umbral_bajo_para_comision, r.umbral_bajo_para_embajador), (-40 * PUNTO, -40 * PUNTO));
        assert_eq!(r.factor_comision_por_reputacion_baja, 1_500_000);
        assert_eq!(r.ventana_guerra_tras_romper_alianza, 3 * 86_400_000);
    }

    #[test]
    fn mercenarios_y_navegacion_vigentes() {
        let r = Reglas::cargar();
        let m = &r.mercenarios;
        assert_eq!((m.cada, m.proporcion_repone, m.tope_por_bien, m.stock_inicial, m.margen), (3 * 3_600_000, 30_000, 300_000, 100_000, 1_300_000));
        assert_eq!(m.pilas[&Recurso::Piedra], 60_000);
        assert_eq!(m.cupo_diario[&Recurso::Madera], 60_000);
        assert_eq!((m.capacidad_almacen_personal, m.capacidad_viveres_por_heroe), (2_000_000, 35_000), "almacén personal al doble desde el 2026-11-05");
        assert_eq!((m.porcentaje_refundacion, m.excluidos_refundacion.as_slice()), (400_000, [Recurso::Oro].as_slice()), "la refundación no pide oro (tanda 69)");
        let n = &r.navegacion;
        assert_eq!((n.atraccion_por_peso, n.atraccion_min, n.factor_camino), (100_000, 500_000, 500_000));
    }

    #[test]
    fn la_identidad_son_los_bloques_y_no_la_prosa() {
        let t = texto_de_parametros();
        assert!(t.contains("tasaMismaFaccion") && t.contains("\"cadaHoras\"") && t.contains("capacidadViveresPorHeroe"));
        assert!(!t.contains("Reescrito el 2026-10-13"));
        assert_eq!(t.matches("<!-- parametros:").count(), t.matches("<!-- /parametros -->").count());
    }
}

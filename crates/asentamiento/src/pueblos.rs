//! Pueblos extractores y obras de mapa (Economia_Construccion §14, Doc 4.2.2). Un pueblo es el extractor de mapa de siempre (Cantera o mina)
//! plantado sobre su nodo, o una **aldea agrícola** (§14.2, mecánica 50) plantada en un punto de la zona sin nodo, con sus granjas y sus
//! corrales; los dos llevan un almacén local y un carro de acarreo (que vive en la flota, crate `comercio`). **No es un asentamiento**: sin
//! zona, nivel de asentamiento, cargos ni medidor. Es un elemento de su plaza madre, que paga su mantenimiento (cuenta como un edificio activo)
//! y le pone los trabajadores (sus pesants); por eso no está entre los `edificios` de la ciudad, que son del interior.
//!
//! # La obra de mapa
//! No pasa por la cola de construcción. Se marca sobre un nodo (o, la aldea, sobre un punto) y queda **pendiente de materiales** (ocupa cupo
//! desde ese momento); los materiales se entregan en el sitio, y con todo entregado arranca una obra corta (la del extractor del catálogo; la
//! de la aldea, la de su nivel 1). Al acabar, el pueblo queda activo. El fin de obra se resuelve en el paso de minuto de la plaza (precisión
//! de un minuto, sin evento propio). La aldea sube de nivel con otra obra de mapa igual (`mejora`) mientras sigue produciendo.
//!
//! # La extracción
//! Un minuto de extracción es `produccionBase × ratioManoObra × factorTecnología` contra el almacén **local**; con el almacén lleno se para
//! (y avisa una sola vez, `PuebloLleno`). Un nodo agotado espera a regenerarse. Un pueblo no entra en el reemplazo automático ni en
//! `EXTRACCION_MAXIMOS`. La aldea cultiva un solo cultivo (trigo, uva o aceituna; sus granjas, con la fertilidad de su punto) y, si el cultivo
//! lleva corrales, cría su **rebaño** (mecánica 51): las cabezas crecen cada minuto hasta el tope de sus corrales, dan leche sin sacrificarse, y
//! lo que pasa del pie de cría se sacrifica y entra como piel y carne. Lo que produce la aldea va contra un almacén local **compartido**: la
//! capacidad cuenta todos sus recursos juntos, y el carro se los lleva. El carro, el viaje y la llegada son del núcleo.

use crate::almacen::Almacen;
use crate::asentamiento::{Asentamiento, Evento};
use crate::catalogo::{costo, Tipo};
use crate::orden::Incidente;
use crate::datos::{mil, por, ppm, Reglas, UNO};
use crate::produccion::{Contexto, Fuentes, Mano};
use crate::recurso::{Costo, Recurso};
use base::{Instante, Mil, Punto, MS_POR_MINUTO};
use serde_json::Value;
use std::collections::BTreeMap;

/// Un nivel de la aldea agrícola: cuántas granjas y corrales tiene y lo que cuesta llegar a él (el 1 es la obra de la aldea).
#[derive(Clone, Debug)]
pub struct NivelAldea {
    pub granjas: u32,
    pub corrales: u32,
    /// Lo que pide la obra de ese nivel (en el 1, además del coste adicional y del carro con su buey).
    pub coste: Costo,
    pub obra_minutos: i64,
}

/// Un nivel de un pueblo extractor (Cantera o mina; `PUEBLOS_EXTRACTORES.extractor.niveles`, decisión del autor del 2026-11-10): cuánto multiplica
/// la producción base y los trabajadores del extractor, el nivel de la plaza madre que pide y lo que cuesta llegar a él (el 1 es la obra del pueblo).
#[derive(Clone, Debug)]
pub struct NivelExtractor {
    pub factor: i64,
    pub nivel_madre: u32,
    pub coste: Costo,
    pub obra_minutos: i64,
}

/// `PUEBLOS_EXTRACTORES.extractor`: los niveles de la Cantera y las minas de pueblo y el material raro que da cada una (la mina de oro no).
#[derive(Clone, Debug)]
pub struct ReglasExtractor {
    pub niveles: BTreeMap<u32, NivelExtractor>,
    pub raros: BTreeMap<Tipo, Recurso>,
}

impl ReglasExtractor {
    pub fn nivel_maximo(&self) -> u32 {
        self.niveles.keys().next_back().copied().unwrap_or(1)
    }

    pub fn nivel(&self, n: u32) -> &NivelExtractor {
        self.niveles.get(&n).unwrap_or_else(|| panic!("el extractor no tiene nivel {n} en PUEBLOS_EXTRACTORES"))
    }
}

/// Una especie de rebaño (`ESPECIES`, §14.3): por corral, cuántas cabezas caben y cuántas se guardan para criar; cuánto crece el rebaño por hora,
/// la leche que da sin sacrificarse y lo que da cada cabeza sacrificada. Las cabezas van en milésimas.
#[derive(Clone, Debug)]
pub struct Especie {
    pub tope_por_corral: Mil,
    pub pie_por_corral: Mil,
    /// Crecimiento por hora, en ppm de las cabezas que hay.
    pub crecimiento_por_hora: i64,
    /// Leche por cabeza viva y hora, como multiplicador de las cabezas (ppm): cabezas en milésimas por esto da milésimas de leche.
    pub leche_por_cabeza_y_hora: i64,
    /// Lo que da cada cabeza sacrificada.
    pub productos: Costo,
}

/// Lo que siembra una aldea agrícola (tanda 69 §12): se elige al marcarla y no cambia. La Granja de la ciudad es siempre de trigo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cultivo {
    Trigo,
    Vid,
    Oliva,
    // Los de las zonas húmedas (2026-11-09), al final por la foto.
    Cebada,
    Sesamo,
    /// La aldea ganadera (2026-11-11): solo corrales, sin granjas. Va como un «cultivo» más para elegirla al marcar la aldea.
    Ganado,
}

impl Cultivo {
    /// En el orden de la foto (la posición es su código).
    pub const TODOS: [Cultivo; 6] = [Cultivo::Trigo, Cultivo::Vid, Cultivo::Oliva, Cultivo::Cebada, Cultivo::Sesamo, Cultivo::Ganado];

    /// El id que ven los clientes y que traen los bloques.
    pub fn nombre(self) -> &'static str {
        match self {
            Cultivo::Trigo => "trigo",
            Cultivo::Vid => "vid",
            Cultivo::Oliva => "oliva",
            Cultivo::Cebada => "cebada",
            Cultivo::Sesamo => "sesamo",
            Cultivo::Ganado => "ganado",
        }
    }

    pub fn desde_nombre(n: &str) -> Option<Cultivo> {
        Cultivo::TODOS.into_iter().find(|c| c.nombre() == n)
    }
}

/// `PUEBLOS_EXTRACTORES.aldea.cultivos`: lo que dan las granjas de un cultivo y cuánto por minuto cada una (`produccion`, 0 sin granjas), desde qué nivel de la plaza madre se siembra, si la aldea lleva corrales
/// y si lleva granjas (`granjas`, por defecto sí; la ganadera no, 2026-11-11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglaCultivo {
    pub produce: Recurso,
    pub produccion: Mil,
    pub nivel_madre: u32,
    pub corrales: bool,
    pub granjas: bool,
}

/// `PUEBLOS_EXTRACTORES.aldea`: las cifras de la aldea agrícola (§14.2).
#[derive(Clone, Debug)]
pub struct ReglasAldea {
    /// Nivel mínimo de la plaza madre para levantar una aldea.
    pub nivel_madre_minimo: u32,
    /// Fertilidad mínima del terreno en el punto (ppm).
    pub fertilidad_minima: i64,
    /// Distancia mínima (milésimas de unidad) del punto al centro de toda plaza (`separacionAPlaza`: 15 u, la reserva de la plaza de nivel 5).
    pub separacion_a_plaza: Mil,
    /// Distancia mínima a todo otro pueblo, extractor o aldea, de cualquier Facción (`separacionAPueblo`: 7,5 u, dos aldeas de nivel 3).
    /// Decisión del autor del 2026-11-23: antes un solo dato (`separacionMinima`, 3 u) hacía los dos trabajos.
    pub separacion_a_pueblo: Mil,
    /// Guarnición de serie: granjeros sin dueño de la IA, fuera de cupo (se reponen al ritmo de los mineros).
    pub granjeros: u32,
    pub niveles: BTreeMap<u32, NivelAldea>,
    /// La especie con la que nace el rebaño de sus corrales.
    pub especie_inicial: String,
    /// Parte de las cabezas que se lleva quien gana el saqueo de la aldea (ppm).
    pub saqueo_rebano: i64,
    /// `ESPECIES`, por id.
    pub especies: BTreeMap<String, Especie>,
    pub cultivos: BTreeMap<Cultivo, ReglaCultivo>,
}

impl ReglasAldea {
    pub fn nivel_maximo(&self) -> u32 {
        self.niveles.keys().next_back().copied().unwrap_or(1)
    }

    pub fn especie(&self, id: &str) -> &Especie {
        self.especies.get(id).unwrap_or_else(|| panic!("no hay especie «{id}» en ESPECIES"))
    }

    pub fn cultivo(&self, c: Cultivo) -> &ReglaCultivo {
        self.cultivos.get(&c).unwrap_or_else(|| panic!("no hay cultivo «{}» en PUEBLOS_EXTRACTORES", c.nombre()))
    }

    /// Los corrales de una aldea de `cultivo` y `nivel`: los de su nivel si el cultivo los lleva, ninguno si no.
    pub fn corrales(&self, cultivo: Cultivo, nivel: u32) -> u32 {
        if self.cultivo(cultivo).corrales { self.nivel(nivel).corrales } else { 0 }
    }

    /// Las granjas de una aldea de `cultivo` y `nivel`: las de su nivel si el cultivo las lleva (la ganadera, ninguna).
    pub fn granjas(&self, cultivo: Cultivo, nivel: u32) -> u32 {
        if self.cultivo(cultivo).granjas { self.nivel(nivel).granjas } else { 0 }
    }

    fn nivel(&self, n: u32) -> &NivelAldea {
        self.niveles.get(&n).unwrap_or_else(|| panic!("la aldea no tiene nivel {n} en PUEBLOS_EXTRACTORES"))
    }
}

/// `PUEBLOS_EXTRACTORES`: las cifras de los pueblos y sus obras. El carro con su buey no está aquí: su coste es el de la flota
/// (`comercio::acarreo::coste_reposicion`) y lo pone quien llama.
#[derive(Clone, Debug)]
pub struct ReglasPueblos {
    /// Nivel mínimo de la plaza madre para un extractor (el de la aldea está en `aldea`).
    pub nivel_madre_minimo: u32,
    /// Pueblos que admite la madre por nivel, de cualquier tipo (1 / 3 / 4 / 5 / 6).
    pub cupo_por_nivel: BTreeMap<u32, u32>,
    /// Capacidad del almacén local, por recurso en un extractor (que extrae uno solo) y en total en la aldea.
    pub capacidad_almacen: Mil,
    /// Lo que la obra cuesta además del extractor (o del nivel 1 de la aldea) y del carro con su buey.
    pub coste_adicional: Costo,
    /// Casas de la planta del pueblo (presentación, `nucleo::urbanismo::planta_de_pueblo`).
    pub casas_de_la_planta: u32,
    /// Guarnición de serie: mineros sin dueño de la IA, fuera de cupo (el sistema militar los pondrá).
    pub mineros: u32,
    /// Minutos que tarda en volver cada minero (o granjero) de esa guarnición, uno a uno, desde la primera baja.
    pub minutos_por_minero: i64,
    /// Guarnición de jugadores (§14.0.1): cupo de Liderazgo **por héroe** en un pueblo de nivel 1 y lo que suma cada nivel más (de la aldea o, desde
    /// el 2026-11-10, del extractor).
    pub cupo_guarnicion: i64,
    pub cupo_guarnicion_por_nivel: i64,
    /// Cuánto de material común da cada unidad de raro (Economia_Construccion §5.2): el extractor saca `1 / comunPorRaro` de lo que extrae.
    pub comun_por_raro: i64,
    pub extractor: ReglasExtractor,
    pub aldea: ReglasAldea,
}

impl ReglasPueblos {
    /// El cupo de la guarnición de jugadores de un pueblo de nivel `nivel`, por héroe, en puntos de Liderazgo.
    pub fn cupo_de_guarnicion(&self, nivel: u32) -> i64 {
        self.cupo_guarnicion + i64::from(nivel.saturating_sub(1)) * self.cupo_guarnicion_por_nivel
    }

    /// `b` es `PUEBLOS_EXTRACTORES`; `especies`, `ESPECIES`.
    pub fn de(b: &Value, especies: &Value) -> Self {
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or_else(|| panic!("falta «{k}» en PUEBLOS_EXTRACTORES"));
        let a = &b["aldea"];
        let aldea = ReglasAldea {
            nivel_madre_minimo: num(&b["nivelMadreMinimo"], "aldea") as u32,
            fertilidad_minima: ppm(num(a, "fertilidadMinima")),
            separacion_a_plaza: mil(num(a, "separacionAPlaza")),
            separacion_a_pueblo: mil(num(a, "separacionAPueblo")),
            granjeros: num(&a["granjeros"], "escuadra") as u32,
            niveles: a["niveles"]
                .as_object()
                .expect("aldea.niveles")
                .iter()
                .map(|(k, v)| {
                    let n = NivelAldea { granjas: num(v, "granjas") as u32, corrales: num(v, "corrales") as u32, coste: costo(v.get("coste")), obra_minutos: num(v, "obraMinutos") as i64 };
                    (k.parse().expect("nivel"), n)
                })
                .collect(),
            especie_inicial: a["especieInicial"].as_str().expect("aldea.especieInicial").to_owned(),
            saqueo_rebano: ppm(num(a, "saqueoRebano")),
            cultivos: a["cultivos"]
                .as_object()
                .expect("aldea.cultivos")
                .iter()
                .map(|(k, v)| {
                    let produce = v["produce"].as_str().and_then(Recurso::desde_nombre).unwrap_or_else(|| panic!("«produce» del cultivo «{k}»"));
                    let regla = ReglaCultivo { produce, produccion: mil(v.get("produccion").map_or(0.0, |_| num(v, "produccion"))), nivel_madre: num(v, "nivelMadre") as u32, corrales: v["corrales"].as_bool().expect("corrales"), granjas: v.get("granjas").map_or(true, |g| g.as_bool().expect("granjas")) };
                    (Cultivo::desde_nombre(k).unwrap_or_else(|| panic!("cultivo «{k}» desconocido")), regla)
                })
                .collect(),
            especies: especies
                .as_object()
                .expect("ESPECIES")
                .iter()
                .map(|(k, v)| {
                    let e = Especie {
                        tope_por_corral: mil(num(v, "topePorCorral")),
                        pie_por_corral: mil(num(v, "pieDeCriaPorCorral")),
                        crecimiento_por_hora: ppm(num(v, "crecimientoPorHora")),
                        leche_por_cabeza_y_hora: ppm(num(v, "lechePorCabezaYHora")),
                        productos: costo(v.get("productos")),
                    };
                    (k.clone(), e)
                })
                .collect(),
        };
        let extractor = ReglasExtractor {
            niveles: b["extractor"]["niveles"]
                .as_object()
                .expect("extractor.niveles")
                .iter()
                .map(|(k, v)| {
                    // El nivel 1 no tiene obra ni pide nivel a la madre; los demás los dicen, y una errata o un decimal no pasan como 1 o 0 (hallazgo 56).
                    let (nivel_madre, obra_minutos) = if k == "1" {
                        (1, 0)
                    } else {
                        let campo = |c: &str| v.get(c).and_then(Value::as_u64).unwrap_or_else(|| panic!("extractor.niveles.{k}.{c}: entero obligatorio"));
                        (campo("nivelMadre") as u32, campo("obraMinutos") as i64)
                    };
                    (k.parse().expect("nivel"), NivelExtractor { factor: crate::catalogo::entero(num(v, "factor"), "extractor.niveles.factor"), nivel_madre, coste: costo(v.get("coste")), obra_minutos })
                })
                .collect(),
            raros: b["extractor"]["raros"]
                .as_object()
                .expect("extractor.raros")
                .iter()
                .map(|(k, v)| (Tipo::desde_nombre(k).unwrap_or_else(|| panic!("tipo «{k}» en extractor.raros")), v.as_str().and_then(Recurso::desde_nombre).unwrap_or_else(|| panic!("recurso del raro de «{k}»"))))
                .collect(),
        };
        Self {
            nivel_madre_minimo: num(&b["nivelMadreMinimo"], "extractor") as u32,
            cupo_por_nivel: b["cupoPorNivel"].as_object().expect("cupoPorNivel").iter().map(|(k, v)| (k.parse().expect("nivel"), v.as_u64().expect("cupo") as u32)).collect(),
            capacidad_almacen: mil(num(b, "capacidadAlmacenLocal")),
            coste_adicional: costo(b.get("costeAdicional")),
            casas_de_la_planta: num(b, "casasDeLaPlanta") as u32,
            mineros: num(&b["mineros"], "escuadra") as u32,
            minutos_por_minero: num(&b["mineros"], "minutosPorMinero") as i64,
            cupo_guarnicion: num(&b["guarnicionJugadores"], "cupo") as i64,
            cupo_guarnicion_por_nivel: num(&b["guarnicionJugadores"], "porNivel") as i64,
            comun_por_raro: num(b, "comunPorRaro") as i64,
            extractor,
            aldea,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EstadoPueblo {
    /// «Pendiente de materiales»: lo que pide la obra y lo que ya se entregó (los mismos recursos, en el mismo orden).
    Pendiente { requerido: Costo, entregado: Costo },
    /// Con todo entregado, levantándose hasta `completa_en`.
    EnObra { completa_en: Instante },
    Activo,
}

/// El rebaño de una aldea: su especie (id de `ESPECIES`) y sus cabezas, en milésimas (crece de minuto en minuto).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rebano {
    pub especie: String,
    pub cabezas: Mil,
}

/// Dónde está plantado un pueblo: un extractor, sobre su nodo; la aldea agrícola, en un punto de la zona, con su cultivo y la fertilidad del
/// terreno en ese punto (ppm, la que manda en sus granjas; el terreno no cambia, así que se lee una vez al marcarla).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    Nodo(u32),
    Punto { pos: Punto, fertilidad: i64, cultivo: Cultivo },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pueblo {
    /// Id de mundo (el mismo contador que ejércitos y plazas).
    pub id: u64,
    /// El extractor del catálogo; la aldea agrícola es `Granja` (sobre un punto).
    pub tipo: Tipo,
    pub sitio: Sitio,
    /// Nivel del pueblo (1 al levantarse): de la aldea, o del extractor (desde el 2026-11-10; antes siempre 1).
    pub nivel: u32,
    pub estado: EstadoPueblo,
    /// La subida de nivel de un pueblo activo (`Pendiente` o `EnObra`; nunca `Activo`): sigue produciendo con su nivel de antes.
    pub mejora: Option<EstadoPueblo>,
    /// El rebaño de los corrales de una aldea activa (nace con la aldea); `None` en un extractor o mientras la aldea es una obra.
    pub rebano: Option<Rebano>,
    /// Lo extraído, a la espera del carro. Vacío mientras no está activo.
    pub almacen: Almacen,
    /// La caravana de acarreo (id de la flota); `None` mientras no tiene carro.
    pub carro: Option<u64>,
    /// El almacén se llenó y la extracción está parada (para avisar solo al llenarse).
    pub lleno: bool,
    /// Su nombre (de la lista de las ciudades, libre entre plazas y pueblos; lo cambia el Gobernador de la madre). Lo pone el núcleo al marcarlo: aquí nace vacío.
    pub nombre: String,    /// La resistencia o la ocupación que sufre (Orden_Publico §8); `None` sin incidente.
    pub incidente: Option<Incidente>,
}

impl Pueblo {
    pub fn activo(&self) -> bool {
        self.estado == EstadoPueblo::Activo
    }

    /// ¿Lo ocupan los rebeldes (Orden_Publico §8.1)? Un pueblo ocupado sigue siendo suyo y cuenta para el mantenimiento y los cupos, pero no produce ni se usa.
    pub fn ocupado(&self) -> bool {
        matches!(self.incidente, Some(Incidente::Ocupacion { .. }))
    }

    /// Lo que rinde el pueblo activo por minuto, **quepa o no** en su almacén (2026-12-02, decisión del autor: con el almacén lleno se enseña lo que dan sus edificios),
    /// con la mano de obra de pesants `mano` de su madre (ppm). El extractor, su producción base por el factor de su nivel; la aldea, la cosecha de sus granjas; los
    /// corrales, la leche de las cabezas vivas y, de la piel y la carne, la media de lo que crece el rebaño (el sacrificio llega a golpes de una cabeza entera). Es lo que
    /// usa [`Asentamiento::extraer_pueblos`] y lo que enseña la proyección. `factor_orden` (el del orden público de la madre) solo lo lleva el extractor: la comida de la
    /// aldea no. Un pueblo ocupado no rinde nada; el extractor en resistencia rinde `resistenciaFactorExtractor` de lo que le sale por el orden; la aldea en resistencia no cambia.
    pub fn produccion(&self, r: &Reglas, mano: i64, factor_trigo: i64, factor_orden: i64, factor_tecnologia: &dyn Fn(Recurso) -> i64) -> Vec<(Recurso, Mil)> {
        if !self.activo() || self.ocupado() {
            return vec![];
        }
        match self.sitio {
            Sitio::Nodo(_) => {
                let Some((recurso, base)) = r.catalogo.tipo(self.tipo).produccion else { return vec![] };
                // El nivel del extractor multiplica su producción base (10 / 20 / 30 en las minas, 2026-11-10).
                let base = base * r.pueblos.extractor.nivel(self.nivel).factor;
                let resistencia = if matches!(self.incidente, Some(Incidente::Resistencia { .. })) { r.orden.resistencia_factor_extractor } else { UNO };
                let comun = por(por(por(por(base, mano), factor_orden), resistencia), factor_tecnologia(recurso));
                let mut v = vec![(recurso, comun)];
                v.extend(self.raro(r).map(|raro| (raro, comun / r.pueblos.comun_por_raro)));
                v
            }
            Sitio::Punto { fertilidad, cultivo, .. } => {
                let a = &r.pueblos.aldea;
                let granja = a.cultivo(cultivo).produccion;
                let cosecha = por(por(por(granja * i64::from(a.granjas(cultivo, self.nivel)), fertilidad), mano), factor_trigo);
                let mut v = if cosecha > 0 { vec![(a.cultivo(cultivo).produce, cosecha)] } else { vec![] };
                if let Some(reb) = &self.rebano {
                    let (esp, factor) = (a.especie(&reb.especie), factor_tecnologia(Recurso::Piel));
                    v.push((Recurso::Leche, leche(reb.cabezas, esp, mano, factor)));
                    // Por debajo del pie de cría lo que crece se queda en el rebaño: aún no hay piel ni carne.
                    if reb.cabezas >= esp.pie_por_corral * i64::from(a.corrales(cultivo, self.nivel)) {
                        let crece = crecimiento(reb.cabezas, esp, mano, factor);
                        v.extend(esp.productos.iter().map(|&(x, n)| (x, n * crece / 1000)));
                    }
                }
                v
            }
        }
    }

    /// El material raro que da además de su recurso (solo un extractor que lo tiene: la mina de oro no); el de la aldea ganadera va con su piel (`ESPECIES`).
    pub fn raro(&self, r: &Reglas) -> Option<Recurso> {
        r.pueblos.extractor.raros.get(&self.tipo).copied()
    }

    /// ¿Es una aldea agrícola?
    pub fn es_aldea(&self) -> bool {
        matches!(self.sitio, Sitio::Punto { .. })
    }

    /// ¿Es una aldea con corrales (la ganadera, desde el 2026-11-11)?
    pub fn tiene_corrales(&self, r: &Reglas) -> bool {
        self.cultivo().is_some_and(|c| r.pueblos.aldea.cultivo(c).corrales)
    }

    /// El nombre del tipo de pueblo que ven los clientes: el id de catálogo del extractor, o `aldeaAgricola`.
    pub fn nombre_de_tipo(&self) -> &'static str {
        if self.es_aldea() { "aldeaAgricola" } else { self.tipo.nombre() }
    }

    /// El nodo sobre el que está (un extractor).
    pub fn nodo(&self) -> Option<u32> {
        match self.sitio {
            Sitio::Nodo(n) => Some(n),
            Sitio::Punto { .. } => None,
        }
    }

    /// El cultivo de una aldea (`None` en un extractor).
    pub fn cultivo(&self) -> Option<Cultivo> {
        match self.sitio {
            Sitio::Punto { cultivo, .. } => Some(cultivo),
            Sitio::Nodo(_) => None,
        }
    }

    /// El recurso principal: el que extrae un extractor; el de su cultivo (trigo, uva o aceituna), en la aldea.
    pub fn recurso(&self, r: &Reglas) -> Recurso {
        if let Some(c) = self.cultivo() {
            return r.pueblos.aldea.cultivo(c).produce;
        }
        r.catalogo.tipo(self.tipo).produccion.expect("un extractor produce un recurso").0
    }

    /// Lo que guarda el almacén local, en el orden en que lo carga el carro: el recurso del extractor y su raro, o el del cultivo de la aldea y, si lleva
    /// corrales, piel, carne, leche y piel de toro.
    pub fn recursos(&self, r: &Reglas) -> Vec<Recurso> {
        let regla = self.cultivo().map(|c| r.pueblos.aldea.cultivo(c));
        // La ganadera no tiene granjas: solo lo del rebaño.
        let mut recursos = if regla.is_some_and(|x| !x.granjas) { vec![] } else { vec![self.recurso(r)] };
        recursos.extend(self.raro(r));
        if regla.is_some_and(|x| x.corrales) {
            recursos.extend([Recurso::Piel, Recurso::Carne, Recurso::Leche, Recurso::PielDeToro]);
        }
        recursos
    }

    /// Lo guardado en el almacén local (unidades enteras, milésimas), sumando sus recursos.
    pub fn existencias(&self, r: &Reglas) -> Mil {
        self.recursos(r).into_iter().map(|x| self.almacen.cantidad(x)).sum()
    }

    /// Lo que se lleva el carro de capacidad `capacidad` si sale ahora: el almacén local hasta llenarlo, recurso a recurso.
    pub fn carga_del_carro(&self, r: &Reglas, capacidad: Mil) -> Costo {
        let mut queda = capacidad;
        let mut carga = Costo::new();
        for x in self.recursos(r) {
            let n = self.almacen.cantidad(x).min(queda);
            if n > 0 {
                carga.push((x, n));
                queda -= n;
            }
        }
        carga
    }

    /// Lo que todavía falta entregar a una obra pendiente, la del pueblo o la de la subida de nivel de la aldea (vacío si no hay ninguna o ya
    /// está todo).
    pub fn falta(&self) -> Costo {
        match (&self.estado, &self.mejora) {
            (EstadoPueblo::Pendiente { requerido, entregado }, _) | (_, Some(EstadoPueblo::Pendiente { requerido, entregado })) => falta_de(requerido, entregado),
            _ => vec![],
        }
    }
}

/// Lo que falta de `requerido` por haberse entregado `entregado` (los mismos recursos, en el mismo orden): solo lo que aún pide la obra.
pub(crate) fn falta_de(requerido: &Costo, entregado: &Costo) -> Costo {
    requerido.iter().zip(entregado).map(|(&(rec, pide), &(_, hay))| (rec, pide - hay)).filter(|&(_, n)| n > 0).collect()
}

/// Toma de `disponible` lo que falta a una obra de mapa, recurso a recurso, y lo anota en `entregado`. Devuelve lo tomado, para que quien entrega lo
/// quite de donde lo llevaba. Es la entrega de materiales de un pueblo y de una avanzada.
pub(crate) fn tomar_materiales(requerido: &Costo, entregado: &mut Costo, disponible: &[(Recurso, Mil)]) -> Costo {
    let mut tomado = Costo::new();
    for (&(rec, pide), (_, hay)) in requerido.iter().zip(entregado.iter_mut()) {
        let ofrece = disponible.iter().filter(|&&(d, _)| d == rec).map(|&(_, n)| n).sum::<Mil>();
        let toma = (pide - *hay).min(ofrece);
        if toma > 0 {
            *hay += toma;
            tomado.push((rec, toma));
        }
    }
    tomado
}

/// Horas de la ventana con la que el acarreo cuenta en la solvencia del ascenso (Economia_Construccion §11).
pub const HORAS_VENTANA: i64 = 24;

/// Lo que el acarreo ingresó en el almacén de la plaza durante una hora de mundo. La ventana de 24 h son los cubos con `hora` en
/// `(ahora − 24, ahora]`: entre 23 y 24 horas de historia, la hora en curso incluida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IngresoAcarreo {
    pub recurso: Recurso,
    /// Hora de mundo (`instante / 3 600 000`).
    pub hora: i64,
    pub cantidad: Mil,
}

fn hora_de(t: Instante) -> i64 {
    t.div_euclid(60 * MS_POR_MINUTO)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPueblo {
    /// Solo van por pueblo los minerales y la Cantera.
    TipoNoPueblo,
    TecnologiaFaltante,
    NivelInsuficiente,
    SinCupo,
    NoExiste,
    NoEstaPendiente,
    /// Lo que se ofrece no sirve a lo que falta.
    NadaQueEntregar,
    /// El punto de la aldea no llega a la fertilidad mínima.
    FertilidadInsuficiente,
    /// El pueblo ya está en su último nivel.
    NivelMaximo,
    /// El pueblo ya tiene una subida de nivel marcada o en obra.
    MejoraEnCurso,
    /// El pueblo no tiene ninguna subida de nivel que cancelar (2026-11-19).
    SinMejora,
    NoEstaActivo,
    /// La plaza madre no tiene el nivel que pide el cultivo elegido (`cultivos.<cultivo>.nivelMadre`).
    CultivoBloqueado,
}

/// Un minuto de cría (§14.3): el rebaño crece `crecimientoPorHora / 60` de sus cabezas (por la mano de obra y el factor de tecnología del ganado)
/// hasta el tope de sus `corrales`; las vivas dan `lechePorCabezaYHora / 60` de leche cada una, con los mismos factores (la fracción queda en el
/// resto del almacén), y las cabezas enteras que pasan del pie de cría se sacrifican y entran en `almacen`. Leche y sacrificio caben en `hueco`, la
/// leche primero. Con el almacén lleno no entra nada y el rebaño sigue creciendo hasta el tope.
fn criar(reb: &mut Rebano, esp: &Especie, corrales: i64, mano: i64, factor: i64, almacen: &mut Almacen, hueco: Mil) {
    let (tope, pie) = (esp.tope_por_corral * corrales, esp.pie_por_corral * corrales);
    reb.cabezas = (reb.cabezas + crecimiento(reb.cabezas, esp, mano, factor)).min(tope);
    let leche = leche(reb.cabezas, esp, mano, factor).min(hueco);
    almacen.producir(Recurso::Leche, leche);
    let hueco = hueco - leche;
    let por_cabeza: Mil = esp.productos.iter().map(|&(_, n)| n).sum();
    let sobran = (reb.cabezas - pie).max(0) / 1000;
    let caben = if por_cabeza > 0 { hueco / por_cabeza } else { sobran };
    let k = sobran.min(caben);
    if k > 0 {
        reb.cabezas -= k * 1000;
        for &(x, n) in &esp.productos {
            almacen.producir(x, n * k);
        }
    }
}

/// Lo que crece en un minuto un rebaño de `cabezas` (milésimas de cabeza): `crecimientoPorHora / 60` de ellas, por la mano de obra y el factor de tecnología.
fn crecimiento(cabezas: Mil, esp: &Especie, mano: i64, factor: i64) -> Mil {
    por(por(por(cabezas, esp.crecimiento_por_hora), mano), factor) / 60
}

/// La leche de un minuto de `cabezas` vivas: `lechePorCabezaYHora / 60` cada una, por la mano de obra y el factor de tecnología.
fn leche(cabezas: Mil, esp: &Especie, mano: i64, factor: i64) -> Mil {
    por(por(por(cabezas, esp.leche_por_cabeza_y_hora), mano), factor) / 60
}

/// Suma de costes por recurso, ordenada.
fn sumar(partes: &[&Costo]) -> Costo {
    let mut total: BTreeMap<Recurso, Mil> = BTreeMap::new();
    for &(rec, n) in partes.iter().copied().flatten() {
        *total.entry(rec).or_insert(0) += n;
    }
    total.into_iter().collect()
}

/// Una obra pendiente de materiales por `requerido`, sin nada entregado.
fn pendiente(requerido: Costo) -> EstadoPueblo {
    let entregado = requerido.iter().map(|&(rec, _)| (rec, 0)).collect();
    EstadoPueblo::Pendiente { requerido, entregado }
}

impl Asentamiento {
    pub fn pueblo(&self, id: u64) -> Option<&Pueblo> {
        self.pueblos.iter().find(|p| p.id == id)
    }

    /// Cuántos pueblos admite ahora la plaza (pendientes, en obra y activos, de cualquier tipo): el cupo de su nivel operativo.
    pub fn cupo_de_pueblos(&self, r: &Reglas) -> u32 {
        r.pueblos.cupo_por_nivel.range(..=self.nivel_actual()).next_back().map_or(0, |(_, &c)| c)
    }

    /// Lo que rinde ahora por minuto el pueblo `p` de la plaza ([`Pueblo::produccion`]), con la mano de obra de pesants de la plaza y el «Edicto de Cosecha»
    /// de sus políticas, como en el paso de minuto; `factor_tecnologia` es el de las adoptadas de su Facción.
    pub fn produccion_de_pueblo(&self, r: &Reglas, p: &Pueblo, factor_tecnologia: &dyn Fn(Recurso) -> i64) -> Vec<(Recurso, Mil)> {
        let (pesants, artesanos, _) = self.poblacion.enteros();
        let mano = crate::produccion::mano_de_obra(&r.catalogo, &self.edificios, pesants, artesanos, self.trabajadores_de_pueblos(r));
        p.produccion(r, mano.pesants, self.politicas.factor(&r.politicas, "factorProduccionTrigo"), self.estado_orden(r).factor_produccion, factor_tecnologia)
    }

    /// Aldeas agrícolas activas de la plaza (la misión A1 las cuenta).
    pub fn aldeas_activas(&self) -> u32 {
        self.pueblos.iter().filter(|p| p.es_aldea() && p.activo()).count() as u32
    }

    /// Lo que cuesta levantar un pueblo de ese tipo: su extractor, el coste adicional y el carro con su buey (`carro`, de la flota).
    pub fn costo_de_pueblo(r: &Reglas, tipo: Tipo, carro: &Costo) -> Costo {
        sumar(&[&r.catalogo.tipo(tipo).costo, &r.pueblos.coste_adicional, carro])
    }

    /// Lo que cuesta levantar una aldea agrícola: su nivel 1, el coste adicional y el carro con su buey.
    pub fn costo_de_aldea(r: &Reglas, carro: &Costo) -> Costo {
        sumar(&[&r.pueblos.aldea.nivel(1).coste, &r.pueblos.coste_adicional, carro])
    }

    /// Lo que pidió la obra del pueblo `p` (la suya o la de su subida de nivel), sacado de las reglas: en cuanto arranca (`EnObra`) ya no se guarda
    /// y el cliente sigue enseñando los materiales (2026-12-02). `carro`, como al marcarla.
    pub fn costo_de_obra(r: &Reglas, p: &Pueblo, carro: &Costo) -> Costo {
        match (p.activo(), p.es_aldea()) {
            (false, false) => Self::costo_de_pueblo(r, p.tipo, carro),
            (false, true) => Self::costo_de_aldea(r, carro),
            (true, true) => r.pueblos.aldea.nivel(p.nivel + 1).coste.clone(),
            (true, false) => r.pueblos.extractor.nivel(p.nivel + 1).coste.clone(),
        }
    }

    /// Pueblos activos (aldeas agrícolas y extractores): cuentan como un edificio activo más al pagar el mantenimiento de la madre, y el gate del nivel 2 pide uno
    /// (decisión del autor del 2026-10-31).
    pub(crate) fn pueblos_activos(&self) -> usize {
        self.pueblos.iter().filter(|p| p.activo()).count()
    }

    /// Trabajadores (pesants, milésimas) que piden los pueblos activos: se suman a los de los extractores de la ciudad. Una aldea pide los de
    /// sus granjas y sus corrales; un extractor, los de su tipo por el factor de su nivel.
    pub(crate) fn trabajadores_de_pueblos(&self, r: &Reglas) -> Mil {
        let de = |t: Tipo| r.catalogo.tipo(t).trabajadores;
        self.pueblos
            .iter()
            .filter(|p| p.activo())
            .map(|p| match p.cultivo() {
                Some(c) => {
                    let a = &r.pueblos.aldea;
                    i64::from(a.granjas(c, p.nivel)) * de(Tipo::Granja) + i64::from(a.corrales(c, p.nivel)) * de(Tipo::Corral)
                }
                None => de(p.tipo) * r.pueblos.extractor.nivel(p.nivel).factor,
            })
            .sum()
    }

    fn admite_otro_pueblo(&self, r: &Reglas, nivel_minimo: u32) -> Result<(), ErrorPueblo> {
        if self.nivel_actual() < nivel_minimo {
            return Err(ErrorPueblo::NivelInsuficiente);
        }
        if self.pueblos.len() as u32 >= self.cupo_de_pueblos(r) {
            return Err(ErrorPueblo::SinCupo);
        }
        Ok(())
    }

    /// Marca la obra de un pueblo sobre un nodo (que el núcleo ya comprobó libre, de ese tipo y dentro de la zona): queda pendiente de
    /// materiales y ocupa cupo. `carro` es el coste del carro con su buey.
    #[allow(clippy::too_many_arguments)]
    pub fn iniciar_pueblo(&mut self, r: &Reglas, tiene_tecnologia: &dyn Fn(&str) -> bool, id: u64, tipo: Tipo, nodo: u32, carro: &Costo, ev: &mut Vec<Evento>) -> Result<(), ErrorPueblo> {
        if !tipo.es_de_pueblo() {
            return Err(ErrorPueblo::TipoNoPueblo);
        }
        if r.catalogo.tipo(tipo).tecnologia.as_deref().is_some_and(|t| !tiene_tecnologia(t)) {
            return Err(ErrorPueblo::TecnologiaFaltante);
        }
        self.admite_otro_pueblo(r, r.pueblos.nivel_madre_minimo)?;
        let estado = pendiente(Self::costo_de_pueblo(r, tipo, carro));
        self.pueblos.push(Pueblo { id, tipo, sitio: Sitio::Nodo(nodo), nivel: 1, estado, mejora: None, rebano: None, almacen: Almacen::nuevo(r.pueblos.capacidad_almacen), carro: None, lleno: false, nombre: String::new(), incidente: None });
        ev.push(Evento::PuebloMarcado { id, tipo, nodo });
        Ok(())
    }

    /// Marca la obra de una aldea agrícola de `cultivo` en `pos` (que el núcleo ya comprobó dentro de la zona, con ruta y separada de los demás
    /// pueblos), con la `fertilidad` del terreno en ese punto: queda pendiente de materiales y ocupa cupo.
    ///
    /// El cultivo se desbloquea por la Facción (2026-11-09): `nivel_en_faccion` es el mayor nivel **alcanzado** (`Asentamiento.nivel`, no el
    /// operativo) entre las plazas de la Facción que existen ahora, y la madre puede ser de cualquier nivel. Si esa plaza se pierde, las aldeas
    /// que ya hay siguen; solo se cierran las nuevas de ese cultivo.
    #[allow(clippy::too_many_arguments)]
    pub fn iniciar_aldea(&mut self, r: &Reglas, id: u64, pos: Punto, fertilidad: i64, cultivo: Cultivo, nivel_en_faccion: u32, carro: &Costo, ev: &mut Vec<Evento>) -> Result<(), ErrorPueblo> {
        self.admite_otro_pueblo(r, r.pueblos.aldea.nivel_madre_minimo)?;
        if nivel_en_faccion < r.pueblos.aldea.cultivo(cultivo).nivel_madre {
            return Err(ErrorPueblo::CultivoBloqueado);
        }
        if fertilidad < r.pueblos.aldea.fertilidad_minima {
            return Err(ErrorPueblo::FertilidadInsuficiente);
        }
        let estado = pendiente(Self::costo_de_aldea(r, carro));
        let sitio = Sitio::Punto { pos, fertilidad, cultivo };
        self.pueblos.push(Pueblo { id, tipo: Tipo::Granja, sitio, nivel: 1, estado, mejora: None, rebano: None, almacen: Almacen::nuevo(r.pueblos.capacidad_almacen), carro: None, lleno: false, nombre: String::new(), incidente: None });
        ev.push(Evento::AldeaMarcada { id, pos });
        Ok(())
    }

    /// Marca la subida de nivel de un pueblo activo, aldea o extractor (este, desde el 2026-11-10): otra obra de mapa pendiente de materiales (los
    /// del nivel siguiente). Mientras, el pueblo sigue produciendo con su nivel de ahora. El extractor pide además que la plaza madre tenga (en
    /// su nivel operativo) el nivel que pide el siguiente (`extractor.niveles.<n>.nivelMadre`).
    pub fn mejorar_pueblo(&mut self, r: &Reglas, id: u64, ev: &mut Vec<Evento>) -> Result<(), ErrorPueblo> {
        let nivel_madre = self.nivel_actual();
        let p = self.pueblos.iter_mut().find(|p| p.id == id).ok_or(ErrorPueblo::NoExiste)?;
        if !p.activo() {
            return Err(ErrorPueblo::NoEstaActivo);
        }
        if p.mejora.is_some() {
            return Err(ErrorPueblo::MejoraEnCurso);
        }
        let aldea = p.es_aldea();
        let maximo = if aldea { r.pueblos.aldea.nivel_maximo() } else { r.pueblos.extractor.nivel_maximo() };
        if p.nivel >= maximo {
            return Err(ErrorPueblo::NivelMaximo);
        }
        let nivel = p.nivel + 1;
        let coste = if aldea {
            r.pueblos.aldea.nivel(nivel).coste.clone()
        } else {
            let n = r.pueblos.extractor.nivel(nivel);
            if nivel_madre < n.nivel_madre {
                return Err(ErrorPueblo::NivelInsuficiente);
            }
            n.coste.clone()
        };
        p.mejora = Some(pendiente(coste));
        ev.push(if aldea { Evento::AldeaMejoraMarcada { id, nivel } } else { Evento::ExtractorMejoraMarcada { id, nivel } });
        Ok(())
    }

    /// Entrega materiales a una obra pendiente (la del pueblo o la de la subida de nivel de la aldea): toma de `disponible` lo que falta, recurso
    /// a recurso, y lo anota. Con todo entregado arranca la obra (la del extractor del catálogo, o la del nivel de la aldea). Devuelve lo tomado,
    /// para que quien entrega lo quite de donde lo llevaba.
    pub fn entregar_a_pueblo(&mut self, t: Instante, r: &Reglas, id: u64, disponible: &[(Recurso, Mil)], ev: &mut Vec<Evento>) -> Result<Costo, ErrorPueblo> {
        let p = self.pueblos.iter().find(|p| p.id == id).ok_or(ErrorPueblo::NoExiste)?;
        let base = match (p.es_aldea(), p.activo()) {
            (false, false) => r.catalogo.tipo(p.tipo).tiempo_minutos,
            (false, true) => r.pueblos.extractor.niveles.get(&(p.nivel + 1)).map_or(0, |n| n.obra_minutos),
            (true, false) => r.pueblos.aldea.nivel(1).obra_minutos,
            (true, true) => r.pueblos.aldea.niveles.get(&(p.nivel + 1)).map_or(0, |n| n.obra_minutos),
        };
        let minutos = self.minutos_de_obra(r, base);
        let p = self.pueblos.iter_mut().find(|p| p.id == id).expect("está");
        let obra = match (&mut p.estado, &mut p.mejora) {
            (EstadoPueblo::Pendiente { .. }, _) => &mut p.estado,
            (EstadoPueblo::Activo, Some(m @ EstadoPueblo::Pendiente { .. })) => m,
            _ => return Err(ErrorPueblo::NoEstaPendiente),
        };
        let EstadoPueblo::Pendiente { requerido, entregado } = obra else { unreachable!("pendiente") };
        let tomado = tomar_materiales(requerido, entregado, disponible);
        if tomado.is_empty() {
            return Err(ErrorPueblo::NadaQueEntregar);
        }
        ev.push(Evento::PuebloEntrega { id, cantidad: tomado.iter().map(|&(_, n)| n).sum() });
        if requerido.iter().zip(entregado.iter()).all(|(a, b)| a.1 == b.1) {
            let completa_en = t + minutos * MS_POR_MINUTO;
            *obra = EstadoPueblo::EnObra { completa_en };
            ev.push(Evento::PuebloObraIniciada { id, completa_en });
        }
        Ok(tomado)
    }

    /// Cancela a mano la subida de nivel de un pueblo activo (2026-11-19), pendiente de materiales o ya levantándose: el pueblo sigue en su nivel y lo entregado
    /// no se devuelve.
    pub fn cancelar_mejora_pueblo(&mut self, id: u64, ev: &mut Vec<Evento>) -> Result<(), ErrorPueblo> {
        let p = self.pueblos.iter_mut().find(|p| p.id == id).ok_or(ErrorPueblo::NoExiste)?;
        if p.mejora.take().is_none() {
            return Err(ErrorPueblo::SinMejora);
        }
        ev.push(Evento::PuebloMejoraCancelada { id, nivel: p.nivel + 1 });
        Ok(())
    }

    /// Cancela la obra o destruye el pueblo a mano: libera el cupo y no recupera nada. Devuelve el pueblo para que el núcleo libere su nodo
    /// y su carro.
    pub fn quitar_pueblo(&mut self, id: u64, ev: &mut Vec<Evento>) -> Option<Pueblo> {
        let i = self.pueblos.iter().position(|p| p.id == id)?;
        ev.push(Evento::PuebloDestruido { id });
        Some(self.pueblos.remove(i))
    }

    /// Las obras de mapa cuyo instante llegó pasan a activas, y las subidas de nivel de las aldeas suben (paso de construcción del minuto).
    pub(crate) fn completar_pueblos(&mut self, t: Instante, r: &Reglas, ev: &mut Vec<Evento>) {
        for p in &mut self.pueblos {
            if matches!(p.estado, EstadoPueblo::EnObra { completa_en } if t >= completa_en) {
                p.estado = EstadoPueblo::Activo;
                // El primer rebaño llega con la obra: el pie de cría de sus corrales (la aldea de un cultivo sin corrales no tiene).
                if let Some(c) = p.cultivo().filter(|&c| r.pueblos.aldea.cultivo(c).corrales) {
                    let a = &r.pueblos.aldea;
                    let cabezas = a.especie(&a.especie_inicial).pie_por_corral * i64::from(a.corrales(c, p.nivel));
                    p.rebano = Some(Rebano { especie: a.especie_inicial.clone(), cabezas });
                }
                ev.push(Evento::PuebloCompletado { id: p.id });
            }
            if matches!(p.mejora, Some(EstadoPueblo::EnObra { completa_en }) if t >= completa_en) {
                p.mejora = None;
                p.nivel += 1;
                // Los corrales nuevos llegan con su pie de cría, como los de la obra: si no, el pie sube y no se sacrifica nada en horas.
                if let (Some(c), Some(reb)) = (p.cultivo(), p.rebano.as_mut()) {
                    let a = &r.pueblos.aldea;
                    let nuevos = i64::from(a.corrales(c, p.nivel)) - i64::from(a.corrales(c, p.nivel - 1));
                    reb.cabezas += a.especie(&reb.especie).pie_por_corral * nuevos.max(0);
                }
                ev.push(if p.es_aldea() { Evento::AldeaSubio { id: p.id, nivel: p.nivel } } else { Evento::ExtractorSubio { id: p.id, nivel: p.nivel } });
            }
        }
    }

    /// Un minuto de extracción de los pueblos activos contra su almacén local. Avisa (`PuebloLleno`) en el minuto en que el almacén se llena.
    pub(crate) fn extraer_pueblos(&mut self, r: &Reglas, mano: &Mano, ctx: &Contexto, fuentes: &mut dyn Fuentes, ev: &mut Vec<Evento>) {
        for p in self.pueblos.iter_mut().filter(|p| p.activo() && !p.ocupado()) {
            let lleno = match p.sitio {
                Sitio::Nodo(nodo) => {
                    let Some(&(recurso, deseado)) = p.produccion(r, mano.pesants, ctx.factor_trigo, ctx.factor_orden, ctx.factor_tecnologia).first() else { continue };
                    let pedido = deseado.min(p.almacen.hueco(recurso));
                    let salido = if pedido > 0 { fuentes.extraer(nodo, pedido) } else { 0 };
                    p.almacen.producir(recurso, salido);
                    if let Some(raro) = p.raro(r) {
                        // shortcut: la división trunca (10 de cobre dan 0,333 y no 0,3333…: un 0,1 % menos de raro), llevar el resto si algún día importa.
                        p.almacen.producir(raro, salido / r.pueblos.comun_por_raro);
                    }
                    p.almacen.hueco(recurso) == 0
                }
                Sitio::Punto { cultivo, .. } => {
                    let a = &r.pueblos.aldea;
                    let produce = a.cultivo(cultivo).produce;
                    // La cosecha de sus granjas va la primera de lo que rinde (la ganadera no tiene granjas y su piel es del rebaño).
                    let cosecha = if a.granjas(cultivo, p.nivel) > 0 { p.produccion(r, mano.pesants, ctx.factor_trigo, ctx.factor_orden, ctx.factor_tecnologia).first().map_or(0, |&(_, n)| n) } else { 0 };
                    // El almacén local de la aldea es uno para todo lo que produce: lo que ya hay de un recurso quita sitio a los demás.
                    let recursos = p.recursos(r);
                    let hueco = |al: &Almacen| (r.pueblos.capacidad_almacen - recursos.iter().map(|&x| al.disponible(x)).sum::<Mil>()).max(0);
                    let entra = cosecha.min(hueco(&p.almacen));
                    if entra > 0 {
                        p.almacen.producir(produce, entra);
                    }
                    let libre = hueco(&p.almacen);
                    if let Some(reb) = &mut p.rebano {
                        criar(reb, a.especie(&reb.especie), i64::from(a.corrales(cultivo, p.nivel)), mano.pesants, (ctx.factor_tecnologia)(Recurso::Piel), &mut p.almacen, libre);
                    }
                    hueco(&p.almacen) == 0
                }
            };
            if lleno && !p.lleno {
                ev.push(Evento::PuebloLleno { id: p.id });
            }
            p.lleno = lleno;
        }
    }

    /// El saqueo de una aldea se lleva la parte `saqueoRebano` de sus cabezas enteras, hasta lo que quepa en `cabe` (cabezas); devuelve las cabezas que se lleva y
    /// lo que valen sacrificadas (lo que entra en los carros del atacante). Nada en un extractor o sin rebaño.
    pub fn saquear_rebano(&mut self, r: &Reglas, id: u64, cabe: impl Fn(&Costo) -> i64) -> (i64, Costo) {
        let Some(reb) = self.pueblos.iter_mut().find(|p| p.id == id).and_then(|p| p.rebano.as_mut()) else { return (0, vec![]) };
        let esp = r.pueblos.aldea.especie(&reb.especie);
        let quiere = por(reb.cabezas, r.pueblos.aldea.saqueo_rebano) / 1000;
        let cabezas = quiere.min(cabe(&esp.productos)).max(0);
        reb.cabezas -= cabezas * 1000;
        (cabezas, esp.productos.iter().map(|&(x, n)| (x, n * cabezas)).collect())
    }

    /// Anota lo que un carro de acarreo acaba de traer a la plaza, quepa o no en su almacén (decisión del autor del 2026-11-01: con la Cantera
    /// fuera de la ciudad, una plaza con la piedra llena no puede quedarse sin solvencia; hasta entonces, solo lo que cupo). Suma en la hora de `t`
    /// y descarta lo que ya salió de la ventana, así el vector no pasa de 24 horas por recurso.
    pub fn registrar_acarreo(&mut self, t: Instante, recurso: Recurso, ingresado: Mil) {
        if ingresado <= 0 {
            return;
        }
        let hora = hora_de(t);
        self.ingresos_acarreo.retain(|i| i.hora > hora - HORAS_VENTANA);
        match self.ingresos_acarreo.iter_mut().find(|i| i.recurso == recurso && i.hora == hora) {
            Some(i) => i.cantidad += ingresado,
            None => self.ingresos_acarreo.push(IngresoAcarreo { recurso, hora, cantidad: ingresado }),
        }
    }

    /// Lo que el acarreo trae por minuto a la plaza, de media desde que llega (`t` es la hora de la pregunta): es lo que cuenta como acarreo en la
    /// solvencia del ascenso (Doc 4.5). Suma lo que trajo en la ventana de las últimas 24 h, quepa o no en el almacén (desde el 2026-11-01), y lo
    /// divide entre los minutos que van desde el principio de la hora de su primera llegada en la ventana, más una hora (lo que tardó el primer
    /// carro en llenarse y viajar), con 24 h como mucho (decisión del autor del 2026-11-03: hasta entonces, siempre entre 1.440 minutos, y una
    /// cantera nueva no contaba entera hasta llevar un día entregando). Una que lleva un día entregando cuenta como antes.
    pub(crate) fn acarreo_por_minuto(&self, t: Instante, recurso: Recurso) -> Mil {
        let hora = hora_de(t);
        let mut cubos = self.ingresos_acarreo.iter().filter(|i| i.recurso == recurso && i.hora > hora - HORAS_VENTANA && i.hora <= hora).peekable();
        if cubos.peek().is_none() {
            return 0;
        }
        let (total, primera) = cubos.fold((0, hora), |(total, primera), i| (total + i.cantidad, primera.min(i.hora)));
        let minutos = ((t - primera * 60 * MS_POR_MINUTO) / MS_POR_MINUTO + 60).min(HORAS_VENTANA * 60);
        total / minutos
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::produccion::mano_de_obra;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Mundo(HashMap<u32, Mil>);

    impl Fuentes for Mundo {
        fn densidad_parcela(&self, _: u32) -> i64 {
            0
        }
        fn extraer(&mut self, n: u32, pedido: Mil) -> Mil {
            let s = self.0.entry(n).or_insert(1_000_000);
            let sale = pedido.min(*s);
            *s -= sale;
            sale
        }
    }

    fn ctx<'a>() -> Contexto<'a> {
        Contexto { fertilidad: UNO, factor_trigo: UNO, factor_talleres: UNO, factor_nutricion: UNO, factor_orden: UNO, factor_tecnologia: &|_| UNO, tiene_tecnologia: &|_| true, recetas_pausadas: &[], recetas_paradas: &[] }
    }

    fn carro() -> Costo {
        vec![(Recurso::Madera, 20_000), (Recurso::Oro, 12_000)]
    }

    /// Una plaza de nivel 2 con pesants de sobra.
    fn madre(r: &Reglas) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], 3);
        a.nivel = 2;
        a.medidor.nivel_actual = 2;
        a
    }

    fn marcar(a: &mut Asentamiento, r: &Reglas, id: u64, tipo: Tipo) -> Result<(), ErrorPueblo> {
        a.iniciar_pueblo(r, &|_| true, id, tipo, id as u32, &carro(), &mut vec![])
    }

    #[test]
    fn las_cifras_salen_del_documento() {
        let r = Reglas::cargar().pueblos;
        assert_eq!((r.nivel_madre_minimo, r.capacidad_almacen, r.mineros, r.minutos_por_minero, r.casas_de_la_planta), (1, 1_000_000, 30, 12, 6), "almacén local al doble desde el 2026-11-05");
        assert_eq!(r.cupo_por_nivel.values().copied().collect::<Vec<_>>(), vec![2, 3, 4, 5, 6]);
        assert_eq!(r.coste_adicional, vec![(Recurso::Madera, 50_000)]);
        let a = &r.aldea;
        assert_eq!((a.nivel_madre_minimo, a.fertilidad_minima, a.separacion_a_plaza, a.separacion_a_pueblo, a.granjeros, a.nivel_maximo()), (1, 300_000, 15_000, 7_500, 30, 3));
        assert_eq!(a.niveles.values().map(|n| (n.granjas, n.corrales)).collect::<Vec<_>>(), vec![(2, 1), (4, 2), (6, 4)], "la ganadera, con 4 corrales en el nivel 3 desde el 2026-12-02");
        // Tanda 69 §12: la vid desde el nivel 3 de la madre y la oliva desde el 4, las dos sin corrales; la cebada desde el 3 y el sésamo desde el 4
        // (2026-11-09). Desde el 2026-11-11 el trigo va sin corrales y la ganadera, desde el nivel 1, lleva corrales y ninguna granja.
        let cultivo = |c: Cultivo| (a.cultivos[&c].produce, a.cultivos[&c].nivel_madre, a.cultivos[&c].corrales, a.cultivos[&c].granjas);
        assert_eq!(
            Cultivo::TODOS.map(cultivo),
            [
                (Recurso::Trigo, 1, false, true),
                (Recurso::Uva, 3, false, true),
                (Recurso::Aceituna, 4, false, true),
                (Recurso::Cebada, 3, false, true),
                (Recurso::Sesamo, 4, false, true),
                (Recurso::Piel, 1, true, false)
            ]
        );
        // Cada cultivo con su producción por granja (2026-12-05, Comida y logística §4.1); la ganadera no tiene granjas.
        assert_eq!(Cultivo::TODOS.map(|c| a.cultivos[&c].produccion), [8_000, 2_000, 1_000, 2_000, 1_000, 0]);
    }

    #[test]
    fn un_pueblo_de_cobre_cuesta_100_de_madera_y_12_de_oro() {
        let r = Reglas::cargar();
        // 30 de la mina de cobre + 50 + 20 del carro; 12 de oro del buey (el ejemplo del documento).
        assert_eq!(Asentamiento::costo_de_pueblo(&r, Tipo::MinaCobre, &carro()), vec![(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)]);
        assert_eq!(Asentamiento::costo_de_pueblo(&r, Tipo::Cantera, &carro()), vec![(Recurso::Madera, 90_000), (Recurso::Oro, 12_000)]);
    }

    #[test]
    fn exige_madre_de_nivel_1_cupo_y_un_extractor_de_pueblo() {
        let r = Reglas::cargar();
        // Desde el 2026-10-31 un extractor se funda ya en el nivel 1 (antes pedía el 2); desde el 2026-11-01 el cupo del nivel 1 es dos (antes
        // uno), para que quepan la Cantera, que ya no se construye en la plaza, y la aldea agrícola.
        let mut a = Asentamiento::fundar(&r, 0, &[], 3);
        assert_eq!(a.cupo_de_pueblos(&r), 2, "en el nivel 1 caben dos pueblos");
        assert_eq!((marcar(&mut a, &r, 1, Tipo::MinaCobre), marcar(&mut a, &r, 2, Tipo::Cantera)), (Ok(()), Ok(())));
        assert_eq!(marcar(&mut a, &r, 3, Tipo::Cantera), Err(ErrorPueblo::SinCupo));
        let mut a = madre(&r);
        assert_eq!(marcar(&mut a, &r, 1, Tipo::Corral), Err(ErrorPueblo::TipoNoPueblo));
        assert_eq!(marcar(&mut a, &r, 1, Tipo::Granja), Err(ErrorPueblo::TipoNoPueblo));
        assert_eq!(a.iniciar_pueblo(&r, &|_| false, 1, Tipo::MinaHierro, 1, &carro(), &mut vec![]), Err(ErrorPueblo::TecnologiaFaltante), "el hierro pide tecnología");
        assert_eq!((marcar(&mut a, &r, 1, Tipo::MinaCobre), marcar(&mut a, &r, 2, Tipo::Cantera), marcar(&mut a, &r, 3, Tipo::Mina)), (Ok(()), Ok(()), Ok(())));
        assert_eq!(marcar(&mut a, &r, 4, Tipo::Mina), Err(ErrorPueblo::SinCupo), "3 pueblos en el nivel 2, contando los pendientes");
        for (nivel, cupo) in [(3, 4), (4, 5), (5, 6)] {
            (a.nivel, a.medidor.nivel_actual) = (nivel, nivel);
            assert_eq!(a.cupo_de_pueblos(&r), cupo);
        }
    }

    #[test]
    fn la_via_rapida_de_la_plaza_acorta_la_obra_del_pueblo_al_arrancar() {
        use crate::politicas::Activador;
        let r = Reglas::cargar();
        let mut a = madre(&r);
        marcar(&mut a, &r, 1, Tipo::MinaCobre).unwrap();
        a.politicas.activar(&r.politicas, "via_rapida", &Activador { cargo: crate::Cargo::Gobernador, cargo_ocupado: true, nivel_faccion: 1, sala_consejo: false }, 0).unwrap();
        let factor = a.politicas.factor(&r.politicas, "factorTiempoConstruccion");
        assert!(factor < crate::datos::UNO, "la Vía Rápida acorta");
        a.entregar_a_pueblo(1_000, &r, 1, &[(Recurso::Madera, 500_000), (Recurso::Oro, 12_000)], &mut vec![]).unwrap();
        let fin = 1_000 + crate::obras::minutos(20, factor) * MS_POR_MINUTO;
        assert_eq!(a.pueblo(1).unwrap().estado, EstadoPueblo::EnObra { completa_en: fin }, "los 20 min de la mina de cobre, por el factor");
    }

    #[test]
    fn la_obra_arranca_con_todo_entregado_y_acaba_en_el_paso_de_minuto_siguiente() {
        let r = Reglas::cargar();
        let mut a = madre(&r);
        marcar(&mut a, &r, 1, Tipo::MinaCobre).unwrap();
        assert_eq!(a.pueblo(1).unwrap().falta(), vec![(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)]);
        let mut ev = vec![];
        // Una entrega parcial no arranca nada; sobra lo que no hace falta.
        let t = a.entregar_a_pueblo(1_000, &r, 1, &[(Recurso::Madera, 60_000), (Recurso::Piedra, 9_000)], &mut ev).unwrap();
        assert_eq!(t, vec![(Recurso::Madera, 60_000)]);
        assert_eq!(a.pueblo(1).unwrap().falta(), vec![(Recurso::Madera, 40_000), (Recurso::Oro, 12_000)]);
        assert_eq!(a.entregar_a_pueblo(1_000, &r, 1, &[(Recurso::Piedra, 5)], &mut ev), Err(ErrorPueblo::NadaQueEntregar));
        let t = a.entregar_a_pueblo(2_000, &r, 1, &[(Recurso::Madera, 500_000), (Recurso::Oro, 12_000)], &mut ev).unwrap();
        assert_eq!(t, vec![(Recurso::Madera, 40_000), (Recurso::Oro, 12_000)]);
        let fin = 2_000 + 20 * MS_POR_MINUTO;
        assert_eq!(a.pueblo(1).unwrap().estado, EstadoPueblo::EnObra { completa_en: fin }, "20 min de obra de mina de cobre");
        assert_eq!(Asentamiento::costo_de_obra(&r, a.pueblo(1).unwrap(), &carro()), vec![(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)], "en obra, lo pedido sale de las reglas");
        assert!(ev.contains(&Evento::PuebloObraIniciada { id: 1, completa_en: fin }));
        assert_eq!(a.entregar_a_pueblo(3_000, &r, 1, &[(Recurso::Madera, 1)], &mut ev), Err(ErrorPueblo::NoEstaPendiente));
        // No acaba antes de su hora; en el paso que la alcanza, queda activo.
        a.completar_pueblos(fin - 1, &r, &mut ev);
        assert!(!a.pueblo(1).unwrap().activo());
        a.completar_pueblos(fin, &r, &mut ev);
        assert!(a.pueblo(1).unwrap().activo() && ev.contains(&Evento::PuebloCompletado { id: 1 }));
    }

    #[test]
    fn destruirlo_libera_el_cupo_sin_recuperar_nada() {
        let r = Reglas::cargar();
        let mut a = madre(&r);
        marcar(&mut a, &r, 1, Tipo::MinaCobre).unwrap();
        marcar(&mut a, &r, 2, Tipo::Cantera).unwrap();
        marcar(&mut a, &r, 5, Tipo::Cantera).unwrap();
        a.entregar_a_pueblo(0, &r, 1, &[(Recurso::Madera, 50_000)], &mut vec![]).unwrap();
        let almacen = a.almacen.clone();
        assert!(a.quitar_pueblo(1, &mut vec![]).is_some() && a.quitar_pueblo(1, &mut vec![]).is_none());
        assert_eq!(a.almacen, almacen, "lo entregado no vuelve");
        assert_eq!(marcar(&mut a, &r, 3, Tipo::Mina), Ok(()), "el cupo quedó libre");
    }

    /// Un pueblo activo de cobre en la plaza, con pesants de sobra.
    fn con_pueblo_activo(r: &Reglas) -> Asentamiento {
        let mut a = madre(r);
        marcar(&mut a, r, 1, Tipo::MinaCobre).unwrap();
        a.pueblos[0].estado = EstadoPueblo::Activo;
        a
    }

    #[test]
    fn cada_extractor_da_su_raro_a_uno_por_cada_30_de_lo_que_extrae_y_la_mina_de_oro_ninguno() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        let casos = [(Tipo::Cantera, Recurso::Piedra, Recurso::Alumbre), (Tipo::MinaCobre, Recurso::Cobre, Recurso::CobreArsenical), (Tipo::MinaEstano, Recurso::Estano, Recurso::CasiteritaPura), (Tipo::MinaHierro, Recurso::Hierro, Recurso::HierroMeteorico)];
        for (tipo, comun, raro) in casos {
            let mut a = madre(&r);
            marcar(&mut a, &r, 1, tipo).unwrap();
            a.pueblos[0].estado = EstadoPueblo::Activo;
            assert_eq!((a.pueblos[0].recurso(&r), a.pueblos[0].raro(&r), a.pueblos[0].recursos(&r)), (comun, Some(raro), vec![comun, raro]), "{tipo:?}");
            let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
            // El nivel 1 da 1 de raro cada 3 minutos (10 de común por minuto); el 2 y el 3, el doble y el triple.
            for nivel in 1..=3 {
                a.pueblos[0].nivel = nivel;
                let rinde = a.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec);
                assert_eq!(rinde, vec![(comun, 10_000 * i64::from(nivel)), (raro, 10_000 * i64::from(nivel) / 30)], "{tipo:?} nivel {nivel}");
            }
            // Contra el almacén: 30 minutos de nivel 1 son 300 de común y 9,99 de raro (la división trunca).
            a.pueblos[0].nivel = 1;
            let (mut w, mut ev) = (Mundo::default(), vec![]);
            for _ in 0..30 {
                a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
            }
            assert_eq!((a.pueblos[0].almacen.disponible(comun), a.pueblos[0].almacen.disponible(raro)), (300_000, 9_990), "{tipo:?}");
        }
        let mut a = madre(&r);
        marcar(&mut a, &r, 1, Tipo::Mina).unwrap();
        a.pueblos[0].estado = EstadoPueblo::Activo;
        assert_eq!((a.pueblos[0].raro(&r), a.pueblos[0].recursos(&r)), (None, vec![Recurso::Oro]), "la mina de oro no da raro");
    }

    #[test]
    fn extrae_contra_su_almacen_se_llena_una_vez_y_para() {
        let r = Reglas::cargar();
        let mut a = con_pueblo_activo(&r);
        let (mut w, mut ev) = (Mundo::default(), vec![]);
        w.0.insert(1, 2_000_000); // un yacimiento mayor que el almacén local (1.000)
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
        assert_eq!(mano.requeridos_pesants, 12_000, "la Granja de la fundación (4) y los 8 del pueblo");
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert_eq!(a.pueblos[0].almacen.cantidad(Recurso::Cobre), 10_000, "10 por minuto con la mano de obra completa");
        assert_eq!(a.almacen.cantidad(Recurso::Cobre), 0, "lo extraído se queda en el pueblo, no en la plaza");
        for _ in 0..200 {
            a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        }
        assert_eq!((a.pueblos[0].almacen.cantidad(Recurso::Cobre), w.0[&1]), (1_000_000, 1_000_000), "para al llenarse y no gasta el yacimiento");
        assert_eq!(ev, vec![Evento::PuebloLleno { id: 1 }], "avisa una sola vez");
        // Al vaciarse el almacén vuelve a extraer y a poder avisar.
        a.pueblos[0].almacen.quitar(Recurso::Cobre, 1_000_000);
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert!(!a.pueblos[0].lleno && a.pueblos[0].almacen.cantidad(Recurso::Cobre) == 10_000);
    }

    #[test]
    fn el_nodo_agotado_espera_sin_mudarse_y_faltando_pesants_se_extrae_proporcionalmente_menos() {
        let r = Reglas::cargar();
        let mut a = con_pueblo_activo(&r);
        let mut w = Mundo::default();
        w.0.insert(1, 3_000);
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 3, 0, a.trabajadores_de_pueblos(&r));
        assert_eq!(mano.pesants, 250_000, "3 pesants para 12 que piden la Granja y el pueblo: 2,5 por minuto");
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut vec![]);
        assert_eq!((a.pueblos[0].almacen.cantidad(Recurso::Cobre), a.pueblos[0].almacen.disponible(Recurso::Cobre)), (2_000, 2_500));
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut vec![]);
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut vec![]);
        assert_eq!((a.pueblos[0].almacen.cantidad(Recurso::Cobre), a.pueblos[0].nodo()), (3_000, Some(1)), "agotado: espera, no cambia de nodo");
    }

    #[test]
    fn el_acarreo_cuenta_en_la_solvencia_lo_que_llega_de_media_desde_que_llega_hasta_24_horas() {
        let r = Reglas::cargar();
        let mut a = con_pueblo_activo(&r);
        const H: Instante = 60 * MS_POR_MINUTO;
        assert_eq!(a.acarreo_por_minuto(0, Recurso::Cobre), 0, "sin llegadas no cuenta nada, tenga o no carro");
        a.pueblos[0].carro = Some(9);
        assert_eq!(a.acarreo_por_minuto(0, Recurso::Cobre), 0, "la producción nominal ya no cuenta");
        // 144 u en 3 llegadas (dos en la misma hora); otro recurso, aparte; una llegada sin sitio no suma.
        a.registrar_acarreo(2 * H, Recurso::Cobre, 48_000);
        a.registrar_acarreo(2 * H + 30 * MS_POR_MINUTO, Recurso::Cobre, 48_000);
        a.registrar_acarreo(10 * H, Recurso::Cobre, 48_000);
        a.registrar_acarreo(10 * H, Recurso::Piedra, 1_440_000);
        a.registrar_acarreo(10 * H, Recurso::Cobre, 0);
        assert_eq!(a.ingresos_acarreo.len(), 3, "dos cubos de cobre (horas 2 y 10) y uno de piedra");
        // Media desde que llega (2026-11-03): el cobre, desde la hora 2 más una, 9 horas: 144 u / 540 min; la piedra, recién llegada, entre una hora.
        assert_eq!((a.acarreo_por_minuto(10 * H, Recurso::Cobre), a.acarreo_por_minuto(10 * H, Recurso::Piedra)), (266, 24_000));
        assert_eq!(a.acarreo_por_minuto(10 * H + 30 * MS_POR_MINUTO, Recurso::Piedra), 16_000, "media hora después, entre 90 minutos");
        // A partir de un día de historia, entre 1.440 minutos, como antes: en la hora 25 sigue el cubo de la hora 2 (23 horas atrás); en la 26 ya salió.
        assert_eq!(a.acarreo_por_minuto(25 * H, Recurso::Cobre), 100, "144 u / 1440 min");
        assert_eq!(a.acarreo_por_minuto(26 * H, Recurso::Cobre), 47, "queda el cubo de la hora 10: 48 u / 1020 min, desde la hora 10 más una");
        assert_eq!(a.acarreo_por_minuto(34 * H, Recurso::Cobre), 0, "y a las 24 horas de la última llegada, nada");
    }

    #[test]
    fn registrar_poda_lo_que_salio_de_la_ventana_y_el_vector_no_crece() {
        let r = Reglas::cargar();
        let mut a = con_pueblo_activo(&r);
        for h in 0..100 {
            a.registrar_acarreo(h * 60 * MS_POR_MINUTO, Recurso::Cobre, 1_000);
        }
        assert_eq!(a.ingresos_acarreo.len(), HORAS_VENTANA as usize, "24 cubos horarios como mucho");
        assert_eq!(a.ingresos_acarreo.first().map(|i| i.hora), Some(76));
    }

    /// Una plaza de nivel 1 con una aldea marcada en un punto de fertilidad 0,5.
    fn con_aldea(r: &Reglas, cultivo: Cultivo) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], 3);
        a.iniciar_aldea(r, 1, Punto::new(5_000, 0), 500_000, cultivo, 1, &carro(), &mut vec![]).unwrap();
        a
    }

    #[test]
    fn la_aldea_se_marca_desde_el_nivel_1_en_tierra_fertil_y_ocupa_el_cupo() {
        let r = Reglas::cargar();
        let mut a = Asentamiento::fundar(&r, 0, &[], 3);
        let mut ev = vec![];
        assert_eq!(a.iniciar_aldea(&r, 1, Punto::new(5_000, 0), 299_999, Cultivo::Trigo, 1, &carro(), &mut ev), Err(ErrorPueblo::FertilidadInsuficiente));
        a.iniciar_aldea(&r, 1, Punto::new(5_000, 0), 300_000, Cultivo::Trigo, 1, &carro(), &mut ev).unwrap();
        assert_eq!(ev, vec![Evento::AldeaMarcada { id: 1, pos: Punto::new(5_000, 0) }]);
        let p = a.pueblo(1).unwrap();
        assert!(p.es_aldea() && p.nodo().is_none() && p.nivel == 1 && p.mejora.is_none());
        // Nivel 1 (30) + 50 + el carro (20 de madera y 12 de oro): lo mismo que una mina de cobre.
        assert_eq!(p.falta(), vec![(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)]);
        a.iniciar_aldea(&r, 2, Punto::new(9_000, 0), UNO, Cultivo::Trigo, 1, &carro(), &mut ev).unwrap();
        assert_eq!(a.iniciar_aldea(&r, 3, Punto::new(0, 9_000), UNO, Cultivo::Trigo, 1, &carro(), &mut ev), Err(ErrorPueblo::SinCupo), "en el nivel 1, dos pueblos");
        assert_eq!(a.aldeas_activas(), 0, "pendiente no cuenta");
    }

    #[test]
    fn la_aldea_de_trigo_cultiva_con_la_fertilidad_de_su_punto_sin_corrales_y_llena_su_almacen() {
        let r = Reglas::cargar();
        let mut a = con_aldea(&r, Cultivo::Trigo);
        a.pueblos[0].estado = EstadoPueblo::Activo;
        assert_eq!(a.aldeas_activas(), 1);
        let (mut w, mut ev) = (Mundo::default(), vec![]);
        // Desde el 2026-11-11 la aldea de trigo no lleva corrales (los tiene la ganadera).
        assert_eq!(a.trabajadores_de_pueblos(&r), 8_000, "2 granjas, 4 cada una, y ningún corral");
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 40, 0, a.trabajadores_de_pueblos(&r));
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        let p = &a.pueblos[0];
        assert_eq!((p.almacen.cantidad(Recurso::Trigo), p.almacen.cantidad(Recurso::Piel), p.almacen.disponible(Recurso::Leche)), (8_000, 0, 0), "2 × 8 × 0,5 de trigo");
        assert!(p.rebano.is_none() && w.0.is_empty(), "sin rebaño y sin tocar ningún nodo");
        for _ in 0..130 {
            a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        }
        let p = &a.pueblos[0];
        assert_eq!(p.existencias(&r), 1_000_000, "se llena y para");
        assert_eq!(ev, vec![Evento::PuebloLleno { id: 1 }]);
        assert_eq!(p.carga_del_carro(&r, 500_000), vec![(Recurso::Trigo, 500_000)], "el carro se lleva su trigo");
    }

    #[test]
    fn la_aldea_ganadera_cria_sin_granjas_y_da_piel_carne_y_leche_contra_un_almacen_compartido() {
        let r = Reglas::cargar();
        let mut a = con_aldea(&r, Cultivo::Ganado);
        a.pueblos[0].estado = EstadoPueblo::Activo;
        a.pueblos[0].rebano = Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 });
        let (mut w, mut ev) = (Mundo::default(), vec![]);
        assert_eq!(a.trabajadores_de_pueblos(&r), 4_000, "1 corral y ninguna granja");
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 40, 0, a.trabajadores_de_pueblos(&r));
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        let p = &a.pueblos[0];
        assert_eq!((p.almacen.cantidad(Recurso::Trigo), p.almacen.cantidad(Recurso::Piel)), (0, 0), "no cultiva; el pie de cría no se sacrifica");
        assert_eq!(p.rebano.as_ref().unwrap().cabezas, 20_050, "20 cabezas × 15 % por hora = 0,05 por minuto");
        // La leche sale del rebaño vivo, sin sacrificar: `cabezas × lechePorCabezaYHora / 60` por minuto, con la fracción en el resto del almacén.
        let leche = r.pueblos.aldea.especie("vacuno").leche_por_cabeza_y_hora;
        assert_eq!(leche, 6 * UNO, "6 de leche por cabeza y hora desde el 2026-12-05");
        assert_eq!(p.almacen.disponible(Recurso::Leche), por(20_050, leche) / 60);
        assert!(w.0.is_empty(), "no toca ningún nodo");
        // A los 20 minutos hay una cabeza entera por encima del pie: se sacrifica y da 60 de piel y 60 de carne.
        let mut minutos = 1;
        while a.pueblos[0].almacen.cantidad(Recurso::Piel) == 0 {
            a.pueblos[0].almacen = Almacen::nuevo(r.pueblos.capacidad_almacen);
            a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
            minutos += 1;
        }
        assert_eq!((minutos, a.pueblos[0].almacen.cantidad(Recurso::Piel), a.pueblos[0].rebano.as_ref().unwrap().cabezas), (20, 60_000, 20_016), "el rebaño crece sobre lo que ya creció");
        assert_eq!(a.pueblos[0].almacen.cantidad(Recurso::Carne), 60_000, "la carne sale al sacrificar, junto a la piel: 60 por cabeza (ESPECIES, desde el 2026-12-05)");
        assert_eq!(a.pueblos[0].almacen.cantidad(Recurso::PielDeToro), 2_000, "y 2 de piel de toro: 1 por cada 30 de piel (Economia_Construccion §5.2)");
        assert_eq!(a.pueblos[0].carga_del_carro(&r, 500_000)[0].0, Recurso::Piel, "el carro empieza por la piel");
    }

    #[test]
    fn el_carro_de_cada_aldea_lleva_solo_lo_suyo() {
        let r = Reglas::cargar();
        let todo = [Recurso::Trigo, Recurso::Piel, Recurso::Carne, Recurso::Leche, Recurso::Uva];
        let mut ganadera = con_aldea(&r, Cultivo::Ganado);
        let g = &mut ganadera.pueblos[0];
        for x in todo {
            g.almacen.poner(x, 10_000);
        }
        assert_eq!((g.recurso(&r), g.recursos(&r)), (Recurso::Piel, vec![Recurso::Piel, Recurso::Carne, Recurso::Leche, Recurso::PielDeToro]));
        g.almacen.poner(Recurso::PielDeToro, 10_000);
        let carga = g.carga_del_carro(&r, 500_000);
        assert_eq!(carga, vec![(Recurso::Piel, 10_000), (Recurso::Carne, 10_000), (Recurso::Leche, 10_000), (Recurso::PielDeToro, 10_000)], "ni trigo ni uva");
        assert_eq!(g.carga_del_carro(&r, 25_000).iter().map(|x| x.1).sum::<Mil>(), 25_000, "el carro se llena en ese orden y no pasa de su capacidad");
        let mut trigo = con_aldea(&r, Cultivo::Trigo);
        let t = &mut trigo.pueblos[0];
        for x in todo {
            t.almacen.poner(x, 10_000);
        }
        assert_eq!(t.recursos(&r), vec![Recurso::Trigo]);
        assert_eq!(t.carga_del_carro(&r, 500_000), vec![(Recurso::Trigo, 10_000)]);
        let mut vid = Asentamiento::fundar(&r, 0, &[], 3);
        vid.nivel = 3;
        vid.medidor.nivel_actual = 3;
        vid.iniciar_aldea(&r, 1, Punto::new(5_000, 0), UNO, Cultivo::Vid, 3, &carro(), &mut vec![]).unwrap();
        let v = &mut vid.pueblos[0];
        for x in todo {
            v.almacen.poner(x, 10_000);
        }
        assert_eq!(v.recursos(&r), vec![Recurso::Uva]);
        assert_eq!(v.carga_del_carro(&r, 500_000), vec![(Recurso::Uva, 10_000)]);
    }

    #[test]
    fn lo_que_rinde_un_pueblo_por_minuto_no_para_con_el_almacen_lleno_y_la_ganadera_da_la_media_de_su_rebano() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        // El extractor: 10 de cobre por minuto con la mano de obra completa, también con el almacén lleno (lo que dan sus edificios, 2026-12-02).
        let mut a = con_pueblo_activo(&r);
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec), vec![(Recurso::Cobre, 10_000), (Recurso::CobreArsenical, 333)], "más 1 de cobre arsenical por cada 30 de cobre");
        a.pueblos[0].almacen.producir(Recurso::Cobre, 1_000_000);
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec), vec![(Recurso::Cobre, 10_000), (Recurso::CobreArsenical, 333)], "lleno, sigue diciendo lo que da");
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants / 2, UNO, UNO, &sin_tec), vec![(Recurso::Cobre, 5_000), (Recurso::CobreArsenical, 166)], "con media mano de obra, la mitad");
        // La ganadera: la leche de sus 20 cabezas y, de la piel y la carne, lo que crece el rebaño (0,05 cabezas por minuto) por lo que da cada cabeza.
        let mut g = con_aldea(&r, Cultivo::Ganado);
        g.pueblos[0].estado = EstadoPueblo::Activo;
        g.pueblos[0].rebano = Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 });
        let mano = mano_de_obra(&r.catalogo, &g.edificios, 40, 0, g.trabajadores_de_pueblos(&r));
        let rinde = g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec);
        assert_eq!(rinde, vec![(Recurso::Leche, 2_000), (Recurso::Carne, 3_000), (Recurso::Piel, 3_000), (Recurso::PielDeToro, 100)], "20 × 6 / 60 de leche; 0,05 × 60 de piel y 0,05 × 60 de carne; 0,05 × 2 de piel de toro (1 por cada 30 de piel)");
        // Lo mismo que entra en su almacén al extraer (la leche, en el mismo minuto).
        let (mut w, mut ev) = (Mundo::default(), vec![]);
        g.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert_eq!(g.pueblos[0].almacen.disponible(Recurso::Leche), por(20_050, 6 * UNO) / 60, "la extracción usa las cabezas tras crecer");
        // Un pueblo que aún es obra no rinde nada.
        g.pueblos[0].estado = EstadoPueblo::EnObra { completa_en: 1 };
        assert!(g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec).is_empty());
    }

    #[test]
    fn la_leche_cabe_en_el_hueco_y_no_toca_las_cabezas() {
        let r = Reglas::cargar();
        // Una especie que no crece, para ver solo la leche de las cabezas que hay.
        let esp = &Especie { crecimiento_por_hora: 0, ..r.pueblos.aldea.especie("vacuno").clone() };
        let mut reb = Rebano { especie: "vacuno".into(), cabezas: esp.pie_por_corral };
        let mut almacen = Almacen::nuevo(r.pueblos.capacidad_almacen);
        criar(&mut reb, esp, 1, UNO, UNO, &mut almacen, 1_000_000);
        assert_eq!((reb.cabezas, almacen.disponible(Recurso::Leche)), (esp.pie_por_corral, por(esp.pie_por_corral, esp.leche_por_cabeza_y_hora) / 60));
        // Con menos hueco que leche, solo entra lo que cabe, y el sacrificio (sin hueco) no se hace aunque sobren cabezas.
        let mut lleno = Rebano { especie: "vacuno".into(), cabezas: esp.tope_por_corral };
        let mut poco = Almacen::nuevo(r.pueblos.capacidad_almacen);
        criar(&mut lleno, esp, 1, UNO, UNO, &mut poco, 500);
        assert_eq!((poco.disponible(Recurso::Leche), poco.cantidad(Recurso::Piel), lleno.cabezas), (500, 0, esp.tope_por_corral));
    }

    #[test]
    fn el_cultivo_pide_el_nivel_alcanzado_por_alguna_plaza_de_la_faccion_y_no_el_de_la_madre() {
        let r = Reglas::cargar();
        // La madre es de nivel 1 (la de la prueba): lo que cuenta es el nivel que la Facción dice que alcanzó alguna plaza.
        let marca = |nivel_en_faccion: u32, cultivo: Cultivo| {
            let mut a = Asentamiento::fundar(&r, 0, &[], 3);
            a.iniciar_aldea(&r, 1, Punto::new(5_000, 0), UNO, cultivo, nivel_en_faccion, &carro(), &mut vec![])
        };
        let pide = |c: Cultivo| r.pueblos.aldea.cultivo(c).nivel_madre;
        assert_eq!((pide(Cultivo::Vid), pide(Cultivo::Oliva), pide(Cultivo::Cebada), pide(Cultivo::Sesamo)), (3, 4, 3, 4), "los niveles son los del bloque");
        assert_eq!(marca(2, Cultivo::Vid), Err(ErrorPueblo::CultivoBloqueado));
        assert_eq!(marca(3, Cultivo::Vid), Ok(()), "una plaza de nivel 3 en la Facción basta, aunque la madre sea de nivel 1");
        assert_eq!(marca(3, Cultivo::Oliva), Err(ErrorPueblo::CultivoBloqueado));
        assert_eq!(marca(4, Cultivo::Oliva), Ok(()));
        assert_eq!(marca(1, Cultivo::Trigo), Ok(()), "el trigo, desde el nivel 1");
    }

    #[test]
    fn la_cebada_se_marca_desde_el_nivel_3_de_la_faccion_y_el_sesamo_desde_el_4() {
        let r = Reglas::cargar();
        let marca = |nivel_en_faccion: u32, cultivo: Cultivo| Asentamiento::fundar(&r, 0, &[], 3).iniciar_aldea(&r, 1, Punto::new(5_000, 0), UNO, cultivo, nivel_en_faccion, &carro(), &mut vec![]);
        assert_eq!([2, 3, 5].map(|n| marca(n, Cultivo::Cebada)), [Err(ErrorPueblo::CultivoBloqueado), Ok(()), Ok(())]);
        assert_eq!([3, 4, 5].map(|n| marca(n, Cultivo::Sesamo)), [Err(ErrorPueblo::CultivoBloqueado), Ok(()), Ok(())]);
    }

    #[test]
    fn la_madre_sigue_necesitando_su_propio_cupo_aunque_la_faccion_desbloquee_el_cultivo() {
        let r = Reglas::cargar();
        let mut a = Asentamiento::fundar(&r, 0, &[], 3);
        let mut ev = vec![];
        a.iniciar_aldea(&r, 1, Punto::new(5_000, 0), UNO, Cultivo::Vid, 5, &carro(), &mut ev).unwrap();
        a.iniciar_aldea(&r, 2, Punto::new(9_000, 0), UNO, Cultivo::Vid, 5, &carro(), &mut ev).unwrap();
        assert_eq!(a.iniciar_aldea(&r, 3, Punto::new(0, 9_000), UNO, Cultivo::Vid, 5, &carro(), &mut ev), Err(ErrorPueblo::SinCupo), "el cupo es el del nivel de la madre");
    }

    #[test]
    fn las_granjas_de_una_aldea_de_vid_dan_uva_y_no_tiene_corrales_ni_rebano() {
        let r = Reglas::cargar();
        let mut a = Asentamiento::fundar(&r, 0, &[], 3);
        a.nivel = 3;
        a.medidor.nivel_actual = 3;
        let mut ev = vec![];
        a.iniciar_aldea(&r, 1, Punto::new(5_000, 0), 500_000, Cultivo::Vid, 3, &carro(), &mut ev).unwrap();
        a.entregar_a_pueblo(0, &r, 1, &[(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)], &mut ev).unwrap();
        a.completar_pueblos(240 * MS_POR_MINUTO, &r, &mut ev);
        assert!(a.pueblo(1).unwrap().activo() && a.pueblo(1).unwrap().rebano.is_none(), "sin corrales no nace rebaño");
        assert_eq!(a.trabajadores_de_pueblos(&r), 8_000, "2 granjas, 4 cada una, y ningún corral");
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 40, 0, a.trabajadores_de_pueblos(&r));
        a.extraer_pueblos(&r, &mano, &ctx(), &mut Mundo::default(), &mut ev);
        let p = a.pueblo(1).unwrap();
        assert_eq!(p.recurso(&r), Recurso::Uva);
        assert_eq!((p.almacen.cantidad(Recurso::Uva), p.almacen.cantidad(Recurso::Trigo)), (2_000, 0), "la misma fórmula que el trigo con la producción de la vid (2 × 2 × 0,5), en uva");
        assert_eq!((p.almacen.cantidad(Recurso::Piel), p.almacen.disponible(Recurso::Leche)), (0, 0));
    }

    #[test]
    fn la_aldea_sube_de_nivel_con_otra_obra_de_mapa_sin_dejar_de_producir() {
        let r = Reglas::cargar();
        let mut a = con_aldea(&r, Cultivo::Trigo);
        let mut ev = vec![];
        assert_eq!(a.mejorar_pueblo(&r, 1, &mut ev), Err(ErrorPueblo::NoEstaActivo));
        a.entregar_a_pueblo(0, &r, 1, &[(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)], &mut ev).unwrap();
        assert_eq!(a.pueblo(1).unwrap().estado, EstadoPueblo::EnObra { completa_en: 30 * MS_POR_MINUTO }, "30 min la del nivel 1");
        a.completar_pueblos(30 * MS_POR_MINUTO, &r, &mut ev);
        assert!(a.pueblo(1).unwrap().activo());
        ev.clear();
        a.mejorar_pueblo(&r, 1, &mut ev).unwrap();
        assert_eq!(ev, vec![Evento::AldeaMejoraMarcada { id: 1, nivel: 2 }]);
        assert_eq!(a.mejorar_pueblo(&r, 1, &mut ev), Err(ErrorPueblo::MejoraEnCurso));
        assert_eq!(a.pueblo(1).unwrap().falta(), vec![(Recurso::Madera, 180_000), (Recurso::Piedra, 60_000)]);
        assert!(a.pueblo(1).unwrap().activo(), "sigue activa mientras espera los materiales");
        let t = 1_000 * MS_POR_MINUTO;
        a.entregar_a_pueblo(t, &r, 1, &[(Recurso::Madera, 180_000), (Recurso::Piedra, 60_000)], &mut ev).unwrap();
        assert_eq!(a.pueblo(1).unwrap().mejora, Some(EstadoPueblo::EnObra { completa_en: t + 60 * MS_POR_MINUTO }));
        assert_eq!(Asentamiento::costo_de_obra(&r, a.pueblo(1).unwrap(), &carro()), vec![(Recurso::Madera, 180_000), (Recurso::Piedra, 60_000)], "la del nivel 2");
        a.completar_pueblos(t + 59 * MS_POR_MINUTO, &r, &mut ev);
        assert_eq!(a.pueblo(1).unwrap().nivel, 1);
        a.completar_pueblos(t + 60 * MS_POR_MINUTO, &r, &mut ev);
        let p = a.pueblo(1).unwrap();
        assert_eq!((p.nivel, p.mejora.clone()), (2, None));
        assert!(ev.contains(&Evento::AldeaSubio { id: 1, nivel: 2 }));
        assert_eq!(a.trabajadores_de_pueblos(&r), 16_000, "4 granjas y ningún corral (la de trigo no tiene, 2026-11-11)");
        a.pueblos[0].nivel = 3;
        assert_eq!(a.mejorar_pueblo(&r, 1, &mut ev), Err(ErrorPueblo::NivelMaximo));
    }

    #[test]
    fn el_extractor_sube_hasta_el_nivel_3_atado_al_de_la_madre_y_saca_10_20_y_30() {
        let r = Reglas::cargar();
        let mut m = madre(&r);
        marcar(&mut m, &r, 2, Tipo::MinaEstano).unwrap();
        let mut ev = vec![];
        assert_eq!(m.mejorar_pueblo(&r, 2, &mut ev), Err(ErrorPueblo::NoEstaActivo));
        m.pueblos[0].estado = EstadoPueblo::Activo;
        let saca = |m: &mut Asentamiento| {
            let mano = mano_de_obra(&r.catalogo, &m.edificios, 200, 0, m.trabajadores_de_pueblos(&r));
            let antes = m.pueblo(2).unwrap().almacen.cantidad(Recurso::Estano);
            m.extraer_pueblos(&r, &mano, &ctx(), &mut Mundo::default(), &mut vec![]);
            m.pueblo(2).unwrap().almacen.cantidad(Recurso::Estano) - antes
        };
        assert_eq!((saca(&mut m), m.trabajadores_de_pueblos(&r)), (10_000, 8_000), "nivel 1: 10 por minuto, 8 trabajadores");
        // La madre está en el nivel 1: el nivel 2 pide una madre de nivel 2.
        m.nivel = 1;
        m.medidor.nivel_actual = 1;
        assert_eq!(m.mejorar_pueblo(&r, 2, &mut ev), Err(ErrorPueblo::NivelInsuficiente));
        m.nivel = 2;
        m.medidor.nivel_actual = 2;
        ev.clear();
        m.mejorar_pueblo(&r, 2, &mut ev).unwrap();
        assert_eq!(ev, vec![Evento::ExtractorMejoraMarcada { id: 2, nivel: 2 }]);
        assert_eq!(m.pueblo(2).unwrap().falta(), vec![(Recurso::Madera, 180_000), (Recurso::Piedra, 60_000)]);
        assert_eq!(saca(&mut m), 10_000, "mientras espera los materiales sigue con su nivel");
        let t = 1_000 * MS_POR_MINUTO;
        m.entregar_a_pueblo(t, &r, 2, &[(Recurso::Madera, 180_000), (Recurso::Piedra, 60_000)], &mut ev).unwrap();
        assert_eq!(m.pueblo(2).unwrap().mejora, Some(EstadoPueblo::EnObra { completa_en: t + 60 * MS_POR_MINUTO }), "1 h, no los 20 min de la obra de la mina");
        m.completar_pueblos(t + 60 * MS_POR_MINUTO, &r, &mut ev);
        assert!(ev.contains(&Evento::ExtractorSubio { id: 2, nivel: 2 }));
        assert_eq!((saca(&mut m), m.trabajadores_de_pueblos(&r)), (20_000, 16_000), "nivel 2: 20 por minuto, 16 trabajadores");
        assert_eq!(m.mejorar_pueblo(&r, 2, &mut ev), Err(ErrorPueblo::NivelInsuficiente), "el nivel 3 pide una madre de nivel 3");
        m.nivel = 3;
        m.medidor.nivel_actual = 3;
        m.mejorar_pueblo(&r, 2, &mut ev).unwrap();
        assert_eq!(m.pueblo(2).unwrap().falta(), vec![(Recurso::Madera, 360_000), (Recurso::Piedra, 120_000)]);
        m.entregar_a_pueblo(t, &r, 2, &[(Recurso::Madera, 360_000), (Recurso::Piedra, 120_000)], &mut ev).unwrap();
        m.completar_pueblos(t + 180 * MS_POR_MINUTO, &r, &mut ev);
        assert_eq!((saca(&mut m), m.trabajadores_de_pueblos(&r)), (30_000, 24_000), "nivel 3: 30 por minuto, 24 trabajadores");
        assert_eq!(r.pueblos.cupo_de_guarnicion(m.pueblo(2).unwrap().nivel), 60, "la guarnición de jugadores crece como en la aldea");
        m.nivel = 5;
        m.medidor.nivel_actual = 5;
        assert_eq!(m.mejorar_pueblo(&r, 2, &mut ev), Err(ErrorPueblo::NivelMaximo));
    }
    #[test]
    fn la_aldea_ganadera_nace_con_su_pie_de_cria_y_el_saqueo_se_lleva_la_mitad_de_las_cabezas() {
        let r = Reglas::cargar();
        let mut a = con_aldea(&r, Cultivo::Ganado);
        let mut ev = vec![];
        a.entregar_a_pueblo(0, &r, 1, &[(Recurso::Madera, 100_000), (Recurso::Oro, 12_000)], &mut ev).unwrap();
        assert!(a.pueblo(1).unwrap().rebano.is_none(), "en obra aún no hay rebaño");
        a.completar_pueblos(240 * MS_POR_MINUTO, &r, &mut ev);
        assert_eq!(a.pueblo(1).unwrap().rebano, Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 }), "20 por corral, 1 corral");
        // Caben 6 cabezas en los carros: quiere 10 (la mitad de 20) y se lleva 6, con su carne y su piel.
        assert_eq!(a.saquear_rebano(&r, 1, |_| 6), (6, vec![(Recurso::Carne, 360_000), (Recurso::Piel, 360_000), (Recurso::PielDeToro, 12_000)]), "60 de carne, 60 de piel y 2 de piel de toro por cabeza");
        assert_eq!(a.pueblo(1).unwrap().rebano.as_ref().unwrap().cabezas, 14_000);
        assert_eq!(a.saquear_rebano(&r, 1, |_| 100).0, 7, "la mitad de 14");
        assert_eq!(a.saquear_rebano(&r, 99, |_| 100), (0, vec![]), "sin rebaño no hay nada que llevarse");
    }

    #[test]
    fn la_ganadera_que_sube_de_nivel_trae_el_pie_de_sus_corrales_nuevos_y_sin_pie_no_promete_piel() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        let mut g = con_aldea(&r, Cultivo::Ganado);
        g.pueblos[0].estado = EstadoPueblo::Activo;
        g.pueblos[0].rebano = Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 });
        g.pueblos[0].mejora = Some(EstadoPueblo::EnObra { completa_en: 0 });
        g.completar_pueblos(1, &r, &mut vec![]);
        assert_eq!((g.pueblos[0].nivel, g.pueblos[0].rebano.as_ref().unwrap().cabezas), (2, 40_000), "nivel 2: 2 corrales, 20 de pie cada uno");
        let mano = mano_de_obra(&r.catalogo, &g.edificios, 40, 0, g.trabajadores_de_pueblos(&r));
        let tiene_piel = |g: &Asentamiento| g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec).iter().any(|&(x, _)| x == Recurso::Piel);
        assert!(tiene_piel(&g), "con el pie completo, lo que crece se sacrifica");
        g.pueblos[0].rebano.as_mut().unwrap().cabezas = 23_000;
        assert!(!tiene_piel(&g), "23 de 40: lo que crece se queda en el rebaño");
    }

    #[test]
    fn el_factor_de_orden_baja_al_extractor_y_no_a_la_aldea_de_comida() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        let a = con_pueblo_activo(&r);
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants, UNO, 800_000, &sin_tec), vec![(Recurso::Cobre, 8_000), (Recurso::CobreArsenical, 266)]);
        let mut g = con_aldea(&r, Cultivo::Trigo);
        g.pueblos[0].estado = EstadoPueblo::Activo;
        let mano = mano_de_obra(&r.catalogo, &g.edificios, 40, 0, g.trabajadores_de_pueblos(&r));
        let p = &g.pueblos[0];
        assert_eq!(p.produccion(&r, mano.pesants, UNO, 800_000, &sin_tec), p.produccion(&r, mano.pesants, UNO, UNO, &sin_tec));
    }

    #[test]
    fn la_resistencia_baja_a_la_mitad_al_extractor_sobre_el_orden_y_no_toca_a_la_aldea() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        let resistencia = Some(Incidente::Resistencia { desde: 0 });
        let mut a = con_pueblo_activo(&r);
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
        a.pueblos[0].incidente = resistencia;
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec), vec![(Recurso::Cobre, 5_000), (Recurso::CobreArsenical, 166)]);
        assert_eq!(a.pueblos[0].produccion(&r, mano.pesants, UNO, 900_000, &sin_tec), vec![(Recurso::Cobre, 4_500), (Recurso::CobreArsenical, 150)], "100 base, Insurgencia −10 %, resistencia −50 % = 45");
        let mut g = con_aldea(&r, Cultivo::Ganado);
        g.pueblos[0].estado = EstadoPueblo::Activo;
        g.pueblos[0].rebano = Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 });
        let mano = mano_de_obra(&r.catalogo, &g.edificios, 40, 0, g.trabajadores_de_pueblos(&r));
        let sana = g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec);
        g.pueblos[0].incidente = resistencia;
        assert!(!sana.is_empty());
        assert_eq!(g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec), sana, "la aldea rinde igual");
    }

    #[test]
    fn un_pueblo_ocupado_no_produce_nada_ni_cria_y_al_liberarlo_vuelve() {
        let r = Reglas::cargar();
        let sin_tec = |_: Recurso| UNO;
        let ocupado = Some(Incidente::Ocupacion { desde: 0, gravedad: 1, nivel_plaza: 2 });
        let (mut w, mut ev) = (Mundo::default(), vec![]);
        let mut a = con_pueblo_activo(&r);
        let mano = mano_de_obra(&r.catalogo, &a.edificios, 20, 0, a.trabajadores_de_pueblos(&r));
        a.pueblos[0].incidente = ocupado;
        assert!(a.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec).is_empty());
        let antes = a.pueblos[0].almacen.cantidad(Recurso::Cobre);
        a.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert_eq!(a.pueblos[0].almacen.cantidad(Recurso::Cobre), antes, "el extractor ocupado no extrae");
        // La aldea ganadera ocupada ni da leche ni cría: el rebaño se queda como estaba.
        let mut g = con_aldea(&r, Cultivo::Ganado);
        g.pueblos[0].estado = EstadoPueblo::Activo;
        g.pueblos[0].rebano = Some(Rebano { especie: "vacuno".into(), cabezas: 20_000 });
        let mano = mano_de_obra(&r.catalogo, &g.edificios, 40, 0, g.trabajadores_de_pueblos(&r));
        g.pueblos[0].incidente = ocupado;
        assert!(g.pueblos[0].produccion(&r, mano.pesants, UNO, UNO, &sin_tec).is_empty());
        g.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert_eq!((g.pueblos[0].almacen.disponible(Recurso::Leche), g.pueblos[0].rebano.as_ref().unwrap().cabezas), (0, 20_000));
        g.pueblos[0].incidente = None;
        g.extraer_pueblos(&r, &mano, &ctx(), &mut w, &mut ev);
        assert!(g.pueblos[0].almacen.disponible(Recurso::Leche) > 0 && g.pueblos[0].rebano.as_ref().unwrap().cabezas > 20_000, "liberada, vuelve a dar leche y a criar");
    }
}

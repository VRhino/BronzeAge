//! Orden público de una plaza, fase 1: el medidor y sus efectos (`Docs/Mechanics/Orden_Publico.md`). Cada plaza guarda su orden **efectivo**, de −100 a +100 en
//! milésimas, que cada minuto se acerca a un **objetivo** (la base más los factores, con el máximo que deja el estado alimentario) sin pasarlo. Del tramo del
//! efectivo salen dos factores: el de la producción de lo que no es comida y el demográfico, que multiplica la tasa de crecimiento. Todo en enteros.

use crate::asentamiento::{Asentamiento, Exterior, Tomada};
use crate::datos::{mil, num, por, ppm, Reglas, UNO};
use crate::poblacion::{EstadoAlimentario, Poblacion};
use crate::recurso::Recurso;
use crate::politicas::Politicas;
use base::{Instante, Mil, MS_POR_MINUTO};
use serde_json::Value;

/// Un tramo de la cesta (`ORDEN_PUBLICO.cesta`): los bienes que se añaden al alcanzar `nivel` y lo que resta cada uno si falta (negativo).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TramoCesta {
    pub nivel: u32,
    pub bienes: Vec<Recurso>,
    pub puntos: Mil,
}

/// Los extremos de la escala (±100 puntos), en milésimas.
const ESCALA: Mil = 100_000;

/// El id del factor de los campamentos de descontento vivos.
const CAMPAMENTOS: &str = "campamentos";
/// Los ids de los factores de las resistencias y de las ocupaciones de la plaza (incidentes, como los campamentos).
const RESISTENCIAS: &str = "resistencias";
const OCUPACIONES: &str = "ocupaciones";

/// Un estado del medidor (`ORDEN_PUBLICO.estados`): empieza en `desde` y sus dos factores (ppm).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TramoOrden {
    pub id: String,
    pub desde: Mil,
    pub factor_produccion: i64,
    pub factor_demografico: i64,
}

/// Un tramo de los campamentos de descontento (`ORDEN_PUBLICO.descontento.tramos`): desde qué efectivo vale, cada cuántos minutos aparece uno y cuántos vivos admite la plaza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TramoDescontento {
    pub desde: Mil,
    pub intervalo_minutos: i64,
    pub tope: u32,
}

/// Dónde se pone un campamento de descontento (`ORDEN_PUBLICO.descontento.ubicacion`), en milésimas de unidad de mapa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UbicacionDescontento {
    pub distancia_plaza: Mil,
    pub camino_min: Mil,
    pub camino_max: Mil,
    pub intentos: u32,
    pub corona: Mil,
}

/// `ORDEN_PUBLICO`: puntos en milésimas y factores en ppm.
#[derive(Clone, Debug)]
pub struct ReglasOrden {
    pub inicial: Mil,
    pub base: Mil,
    /// Lo máximo que baja y que sube el efectivo por minuto.
    pub deterioro_por_minuto: Mil,
    pub recuperacion_por_minuto: Mil,
    /// De mejor a peor.
    pub estados: Vec<TramoOrden>,
    /// Por [`EstadoAlimentario`], en su orden.
    pub hambre: [Mil; 5],
    pub maximo_alimentario: [Mil; 5],
    /// Los puntos de cada política que puntúa, por id.
    pub politicas: Vec<(String, Mil)>,
    pub mantenimiento_degradado: Mil,
    pub ocupacion_tras_conquista: Mil,
    pub bonanza_cumplida: Mil,
    pub aeda_residente: Mil,
    pub aedas_maximo: Mil,
    pub abundancia_sostenida: Mil,
    pub abundancia_minutos: u32,
    pub guarnicion_maximo: Mil,
    /// G requerido por nivel de plaza (el primero es el nivel 1), en milésimas de Liderazgo; 0 = sin bonus.
    pub guarnicion_requerida: Vec<Mil>,
    /// La cesta por nivel de plaza (§9.1 de Equilibrio_Arranque_Progresion): cada nivel suma sus bienes a los de los anteriores.
    pub cesta: Vec<TramoCesta>,
    /// Entre qué extremos queda el efectivo de una plaza conquistada.
    pub conquista_minimo: Mil,
    pub conquista_maximo: Mil,
    /// Los campamentos de bandidos que recibe una plaza al fundarse dentro de su zona: cuántos, de qué nivel y a qué fracción (ppm) del radio de la zona.
    pub fundacionales_cantidad: i64,
    pub fundacionales_nivel: u8,
    pub fundacionales_radio: i64,
    /// De mejor a peor efectivo; el último cubre todo lo que queda.
    pub descontento: Vec<TramoDescontento>,
    /// Mínimo y máximo del nivel del campamento de descontento por nivel de plaza (el primero es el nivel 1).
    pub descontento_niveles: Vec<(u8, u8)>,
    pub dispersion_minutos: i64,
    pub reintento_minutos: i64,
    /// Puntos de cada campamento de descontento vivo y lo máximo que restan (negativos).
    pub campamento_puntos: Mil,
    pub campamentos_maximo: Mil,
    pub ubicacion: UbicacionDescontento,
    /// El saqueo de caravanas (§8): cuánto tarda en actuar un fundacional, cuánto dura la protección de una caravana saqueada y cuánto roba cada campamento y cada cuánto.
    pub saqueo: ReglasSaqueo,
    /// Lo que rinde un extractor en resistencia (ppm, sobre lo ya modificado por el orden) y lo que resta al objetivo cada resistencia y cada ocupación (§9 y §10).
    pub resistencia_factor_extractor: i64,
    pub resistencia_puntos: Mil,
    pub ocupacion_puntos: Mil,
    /// El poder fijo de los rebeldes en un intento de ocupación (§10), por gravedad (el primero es la 1).
    pub rebeldes: ReglasRebeldes,
    /// Cuándo aparecen y se van las resistencias y las ocupaciones (§9 y §10).
    pub cadencias: Cadencias,
    pub levantamiento: ReglasLevantamiento,
    pub tomada: ReglasTomada,
    pub fiestas: ReglasFiestas,
}

/// Un tramo de las resistencias civiles (`ORDEN_PUBLICO.cadencias.resistencias.tramos`): desde qué efectivo vale y cuántas admite la plaza a la vez.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TramoResistencia {
    pub desde: Mil,
    pub tope: u32,
}

/// `ORDEN_PUBLICO.cadencias`: los plazos de las resistencias y las ocupaciones (ms) y sus topes.
#[derive(Clone, Debug)]
pub struct Cadencias {
    /// De mejor a peor efectivo; el último cubre todo lo que queda.
    pub resistencias: Vec<TramoResistencia>,
    /// Lo que tarda una resistencia nueva y lo que tarda en retirarse la que sobra.
    pub resistencia_intervalo: Instante,
    pub resistencia_retirada: Instante,
    /// Por debajo de este efectivo hay ocupaciones: tras `ocupacion_espera` seguidos intentan la primera y luego una cada `ocupacion_intervalo`, hasta `ocupacion_tope`. Con este efectivo o más
    /// se libera una cada `ocupacion_liberacion`.
    pub ocupacion_bajo_de: Mil,
    pub ocupacion_espera: Instante,
    pub ocupacion_intervalo: Instante,
    pub ocupacion_tope: u32,
    pub ocupacion_liberacion: Instante,
    /// Los límites de la gravedad de una ocupación (baja, media, alta, colapso): ver [`Cadencias::gravedad`].
    pub gravedad_limites: [Mil; 4],
}

impl Cadencias {
    /// Cuántas resistencias admite una plaza con ese efectivo: las del primer tramo (de mejor a peor) cuyo `desde` no pasa del efectivo.
    pub fn tope_de_resistencias(&self, efectivo: Mil) -> u32 {
        self.resistencias.iter().find(|t| efectivo >= t.desde).expect("el último tramo de resistencias cubre todo el rango").tope
    }

    /// La gravedad de una ocupación con ese efectivo: 1 baja (−80 < orden < −70), 2 media (−90 < orden ≤ −80), 3 alta (−100 < orden ≤ −90), 4 colapso (orden = −100).
    pub fn gravedad(&self, efectivo: Mil) -> u8 {
        1 + self.gravedad_limites[1..].iter().filter(|&&limite| efectivo <= limite).count() as u8
    }
}

/// El poder de los rebeldes por tipo de estructura y gravedad (`ORDEN_PUBLICO.rebeldes.poder`), en milésimas.
#[derive(Clone, Debug)]
pub struct ReglasRebeldes {
    pub pueblo_o_aldea: Vec<Mil>,
    pub atalaya: Vec<Mil>,
    /// El de una plaza, por cada nivel suyo (`poderDePlazaPorNivel`): en el levantamiento y en la retoma (§11).
    pub plaza_por_nivel: Mil,
}

/// `ORDEN_PUBLICO.levantamiento` (§11): plazos en ms, puntos en milésimas.
#[derive(Clone, Copy, Debug)]
pub struct ReglasLevantamiento {
    /// Lo que el efectivo ha de llevar seguido en el fondo de la escala para convocarlo, y con cuántos campamentos de descontento.
    pub colapso: Instante,
    pub campamentos: u32,
    /// Lo que va de la convocatoria a la batalla.
    pub aviso: Instante,
    /// Se cancela antes de la batalla con este efectivo o más, o con menos campamentos de descontento que estos.
    pub cancela_desde: Mil,
    pub cancela_con_menos_de: u32,
    /// Sin convocatorias nuevas tras defenderlo o retomar la plaza.
    pub calma: Instante,
}

/// `ORDEN_PUBLICO.tomada` (§11.4): plazos en ms, puntos en milésimas.
#[derive(Clone, Copy, Debug)]
pub struct ReglasTomada {
    /// Cada cuánto pierde un nivel operativo.
    pub deterioro: Instante,
    /// El suelo de la mortalidad: estos habitantes o esta fracción (ppm) de los que tenía al quedar tomada, lo que sea menos.
    pub suelo_habitantes: i64,
    pub suelo_fraccion: i64,
    /// Al retomarla: el efectivo en que queda, y lo que suma al objetivo y cuánto dura.
    pub orden_al_retomar: Mil,
    pub retoma_puntos: Mil,
    pub retoma: Instante,
}

/// Una fiesta de la plaza (Equilibrio_Arranque_Progresion §11): el orden de `ORDEN_PUBLICO.fiestas.tipos`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fiesta {
    Banquete,
    Festival,
    Juegos,
}

impl Fiesta {
    pub const TODAS: [Self; 3] = [Self::Banquete, Self::Festival, Self::Juegos];

    /// El `id` que tiene en `ORDEN_PUBLICO.fiestas.tipos`.
    pub fn nombre(self) -> &'static str {
        ["banquete", "festival", "juegos"][self as usize]
    }
}

/// Lo que pide y da una fiesta (`ORDEN_PUBLICO.fiestas.tipos`).
#[derive(Clone, Debug)]
pub struct TipoFiesta {
    /// El nivel operativo de plaza desde el que se celebra.
    pub plaza: u32,
    /// Lo que suma al objetivo de orden mientras dura (factor `fiesta`).
    pub puntos: Mil,
    /// Lo que se cobra de una vez por habitante, de todas las clases (milésimas de unidad).
    pub coste_por_habitante: Vec<(Recurso, Mil)>,
}

/// `ORDEN_PUBLICO.fiestas`: plazos en ms.
#[derive(Clone, Debug)]
pub struct ReglasFiestas {
    pub duracion: Instante,
    /// Lo que se espera, desde que acaba una, para celebrar otra.
    pub descanso: Instante,
    /// En el orden de [`Fiesta::TODAS`].
    pub tipos: Vec<TipoFiesta>,
}

/// Por qué no se celebra una fiesta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorFiesta {
    NivelInsuficiente,
    /// Ya hay una en curso: una a la vez.
    EnCurso,
    EnDescanso,
    SinBienes,
}

/// Cuánto roba un campamento (ppm de la carga) y cuánto espera entre un saqueo y el siguiente (ms).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Robo {
    pub porcentaje: i64,
    pub intervalo: Instante,
}

#[derive(Clone, Debug)]
pub struct ReglasSaqueo {
    /// Lo que un fundacional espera, desde que se funda su plaza, para empezar a saquear.
    pub fundacional_inactivo: Instante,
    /// Lo que una caravana saqueada queda a salvo de todos los campamentos.
    pub proteccion: Instante,
    /// De los exteriores, por nivel de campamento (el primero es el nivel 1).
    pub exteriores: Vec<Robo>,
    /// De los interiores de descontento, de más suave a más duro: cada fila vale mientras el efectivo de la plaza esté por debajo de su primer valor (milésimas).
    pub interiores: Vec<(Mil, Robo)>,
}

/// Una fila de `ORDEN_PUBLICO.saqueo`: `porcentaje` (fracción) e `intervaloMinutos`.
fn robo(f: &Value) -> Robo {
    Robo { porcentaje: ppm(num(f, "porcentaje")), intervalo: num(f, "intervaloMinutos") as Instante * MS_POR_MINUTO }
}

/// Una fila de `ORDEN_PUBLICO.rebeldes.poder`: el poder por gravedad de 1 a 4.
fn poder_rebelde(b: &Value, tipo: &str) -> Vec<Mil> {
    b["rebeldes"]["poder"][tipo].as_array().unwrap_or_else(|| panic!("ORDEN_PUBLICO.rebeldes.poder.{tipo}")).iter().map(|x| mil(x.as_f64().expect("poder rebelde"))).collect()
}

impl ReglasOrden {
    pub fn de(b: &Value) -> Self {
        let puntos = |ruta: &str| mil(num(b, ruta));
        let estados = b["estados"]
            .as_array()
            .expect("ORDEN_PUBLICO.estados")
            .iter()
            .map(|e| TramoOrden {
                id: e["id"].as_str().expect("id del estado de orden").to_string(),
                desde: mil(num(e, "desde")),
                factor_produccion: ppm(num(e, "factorProduccion")),
                factor_demografico: ppm(num(e, "factorDemografico")),
            })
            .collect();
        ReglasOrden {
            inicial: puntos("inicial"),
            base: puntos("base"),
            deterioro_por_minuto: puntos("deterioroPorMinuto"),
            recuperacion_por_minuto: puntos("recuperacionPorMinuto"),
            estados,
            hambre: EstadoAlimentario::TODOS.map(|e| puntos(&format!("hambre.{}", e.nombre()))),
            maximo_alimentario: EstadoAlimentario::TODOS.map(|e| puntos(&format!("maximoAlimentario.{}", e.nombre()))),
            politicas: b["politicas"].as_object().expect("ORDEN_PUBLICO.politicas").keys().map(|id| (id.clone(), puntos(&format!("politicas.{id}")))).collect(),
            mantenimiento_degradado: puntos("mantenimientoDegradado"),
            ocupacion_tras_conquista: puntos("ocupacionTrasConquista"),
            bonanza_cumplida: puntos("bonanzaCumplida"),
            aeda_residente: puntos("aedaResidente"),
            aedas_maximo: puntos("aedasMaximo"),
            abundancia_sostenida: puntos("abundanciaSostenida"),
            abundancia_minutos: num(b, "abundanciaMinutos") as u32,
            guarnicion_maximo: puntos("guarnicionMaximo"),
            guarnicion_requerida: b["guarnicionRequerida"].as_array().expect("ORDEN_PUBLICO.guarnicionRequerida").iter().map(|x| mil(x.as_f64().expect("guarnicionRequerida"))).collect(),
            cesta: b["cesta"]
                .as_array()
                .expect("ORDEN_PUBLICO.cesta")
                .iter()
                .map(|t| TramoCesta {
                    nivel: num(t, "nivel") as u32,
                    bienes: t["bienes"].as_array().expect("bienes de la cesta").iter().map(|n| n.as_str().and_then(Recurso::desde_nombre).expect("bien de la cesta")).collect(),
                    puntos: mil(num(t, "puntos")),
                })
                .collect(),
            conquista_minimo: puntos("conquista.minimo"),
            conquista_maximo: puntos("conquista.maximo"),
            fundacionales_cantidad: num(b, "fundacionales.cantidad") as i64,
            fundacionales_nivel: num(b, "fundacionales.nivel") as u8,
            fundacionales_radio: ppm(num(b, "fundacionales.radio")),
            descontento: b["descontento"]["tramos"]
                .as_array()
                .expect("ORDEN_PUBLICO.descontento.tramos")
                .iter()
                .map(|t| TramoDescontento { desde: mil(num(t, "desde")), intervalo_minutos: num(t, "intervaloMinutos") as i64, tope: num(t, "tope") as u32 })
                .collect(),
            descontento_niveles: b["descontento"]["nivelesPorNivelDePlaza"]
                .as_array()
                .expect("ORDEN_PUBLICO.descontento.nivelesPorNivelDePlaza")
                .iter()
                .map(|n| (n[0].as_u64().expect("nivel mínimo") as u8, n[1].as_u64().expect("nivel máximo") as u8))
                .collect(),
            dispersion_minutos: num(b, "descontento.dispersionMinutos") as i64,
            reintento_minutos: num(b, "descontento.reintentoMinutos") as i64,
            campamento_puntos: puntos("descontento.puntosPorCampamento"),
            campamentos_maximo: puntos("descontento.puntosMaximo"),
            ubicacion: UbicacionDescontento {
                distancia_plaza: puntos("descontento.ubicacion.distanciaPlaza"),
                camino_min: puntos("descontento.ubicacion.caminoMin"),
                camino_max: puntos("descontento.ubicacion.caminoMax"),
                intentos: num(b, "descontento.ubicacion.intentos") as u32,
                corona: puntos("descontento.ubicacion.corona"),
            },
            saqueo: ReglasSaqueo {
                fundacional_inactivo: num(b, "saqueo.fundacionalInactivoHoras") as Instante * 60 * MS_POR_MINUTO,
                proteccion: num(b, "saqueo.proteccionMinutos") as Instante * MS_POR_MINUTO,
                exteriores: b["saqueo"]["exteriores"].as_array().expect("ORDEN_PUBLICO.saqueo.exteriores").iter().map(robo).collect(),
                interiores: b["saqueo"]["interiores"].as_array().expect("ORDEN_PUBLICO.saqueo.interiores").iter().map(|f| (mil(num(f, "bajoDe")), robo(f))).collect(),
            },
            resistencia_factor_extractor: ppm(num(b, "incidentes.resistenciaFactorExtractor")),
            resistencia_puntos: puntos("incidentes.resistenciaPuntos"),
            ocupacion_puntos: puntos("incidentes.ocupacionPuntos"),
            rebeldes: ReglasRebeldes { pueblo_o_aldea: poder_rebelde(b, "puebloOAldea"), atalaya: poder_rebelde(b, "atalaya"), plaza_por_nivel: puntos("rebeldes.poderDePlazaPorNivel") },
            levantamiento: ReglasLevantamiento {
                colapso: num(b, "levantamiento.colapsoMinutos") as Instante * MS_POR_MINUTO,
                campamentos: num(b, "levantamiento.campamentos") as u32,
                aviso: num(b, "levantamiento.avisoMinutos") as Instante * MS_POR_MINUTO,
                cancela_desde: puntos("levantamiento.cancelaDesde"),
                cancela_con_menos_de: num(b, "levantamiento.cancelaConMenosDe") as u32,
                calma: num(b, "levantamiento.calmaMinutos") as Instante * MS_POR_MINUTO,
            },
            tomada: ReglasTomada {
                deterioro: num(b, "tomada.deterioroMinutos") as Instante * MS_POR_MINUTO,
                suelo_habitantes: num(b, "tomada.sueloHabitantes") as i64,
                suelo_fraccion: ppm(num(b, "tomada.sueloFraccion")),
                orden_al_retomar: puntos("tomada.ordenAlRetomar"),
                retoma_puntos: puntos("tomada.retomaPuntos"),
                retoma: num(b, "tomada.retomaMinutos") as Instante * MS_POR_MINUTO,
            },
            fiestas: ReglasFiestas {
                duracion: num(b, "fiestas.duracionMinutos") as Instante * MS_POR_MINUTO,
                descanso: num(b, "fiestas.descansoMinutos") as Instante * MS_POR_MINUTO,
                tipos: Fiesta::TODAS
                    .map(|f| {
                        let t = b["fiestas"]["tipos"].as_array().expect("ORDEN_PUBLICO.fiestas.tipos").iter().find(|t| t["id"] == f.nombre()).unwrap_or_else(|| panic!("ORDEN_PUBLICO.fiestas.tipos: falta {}", f.nombre()));
                        let coste = t["costePorHabitante"].as_object().expect("costePorHabitante").iter();
                        TipoFiesta {
                            plaza: num(t, "plaza") as u32,
                            puntos: mil(num(t, "puntos")),
                            coste_por_habitante: coste.map(|(r, n)| (Recurso::desde_nombre(r).unwrap_or_else(|| panic!("recurso de fiesta desconocido: {r}")), mil(n.as_f64().expect("coste de fiesta")))).collect(),
                        }
                    })
                    .to_vec(),
            },
            cadencias: Cadencias {
                resistencias: b["cadencias"]["resistencias"]["tramos"]
                    .as_array()
                    .expect("ORDEN_PUBLICO.cadencias.resistencias.tramos")
                    .iter()
                    .map(|t| TramoResistencia { desde: mil(num(t, "desde")), tope: num(t, "tope") as u32 })
                    .collect(),
                resistencia_intervalo: num(b, "cadencias.resistencias.intervaloMinutos") as Instante * MS_POR_MINUTO,
                resistencia_retirada: num(b, "cadencias.resistencias.retiradaMinutos") as Instante * MS_POR_MINUTO,
                ocupacion_bajo_de: puntos("cadencias.ocupaciones.bajoDe"),
                ocupacion_espera: num(b, "cadencias.ocupaciones.esperaMinutos") as Instante * MS_POR_MINUTO,
                ocupacion_intervalo: num(b, "cadencias.ocupaciones.intervaloMinutos") as Instante * MS_POR_MINUTO,
                ocupacion_tope: num(b, "cadencias.ocupaciones.tope") as u32,
                ocupacion_liberacion: num(b, "cadencias.ocupaciones.liberacionMinutos") as Instante * MS_POR_MINUTO,
                gravedad_limites: b["cadencias"]["ocupaciones"]["gravedad"]
                    .as_array()
                    .expect("ORDEN_PUBLICO.cadencias.ocupaciones.gravedad")
                    .iter()
                    .map(|x| mil(x.as_f64().expect("límite de gravedad")))
                    .collect::<Vec<_>>()
                    .try_into()
                    .expect("cuatro límites de gravedad"),
            },
        }
    }

    /// El estado de un efectivo: el primero de la lista (de mejor a peor) cuyo `desde` no pasa del efectivo, comparando en milésimas.
    pub fn estado(&self, efectivo: Mil) -> &TramoOrden {
        self.estados.iter().find(|e| efectivo >= e.desde).expect("el último estado de orden cubre todo el rango")
    }

    /// El tramo de los campamentos de descontento de un efectivo: el primero (de mejor a peor) cuyo `desde` no pasa del efectivo.
    pub fn tramo_descontento(&self, efectivo: Mil) -> &TramoDescontento {
        self.descontento.iter().find(|t| efectivo >= t.desde).expect("el último tramo de descontento cubre todo el rango")
    }

    /// El mínimo y el máximo del nivel de un campamento de descontento de una plaza de ese nivel; fuera de la tabla, los del último nivel.
    pub fn niveles_de_descontento(&self, nivel_de_plaza: u32) -> (u8, u8) {
        self.descontento_niveles[(nivel_de_plaza.max(1) as usize).min(self.descontento_niveles.len()) - 1]
    }

    /// El poder de los rebeldes frente a una atalaya o un pueblo o aldea con esa gravedad (1 a 4).
    pub fn poder_rebelde(&self, atalaya: bool, gravedad: u8) -> Mil {
        let tabla = if atalaya { &self.rebeldes.atalaya } else { &self.rebeldes.pueblo_o_aldea };
        tabla[(gravedad.max(1) as usize).min(tabla.len()) - 1]
    }

    /// El G requerido (milésimas de Liderazgo) para una plaza de ese nivel; fuera de la tabla, el del último nivel.
    pub fn guarnicion_requerida(&self, nivel: u32) -> Mil {
        self.guarnicion_requerida[(nivel.max(1) as usize).min(self.guarnicion_requerida.len()) - 1]
    }

    /// Los bienes de la cesta de una plaza de ese nivel, con lo que resta cada uno si falta.
    fn cesta_hasta(&self, nivel: u32) -> impl Iterator<Item = (Recurso, Mil)> + '_ {
        self.cesta.iter().filter(move |t| t.nivel <= nivel).flat_map(|t| t.bienes.iter().map(move |&b| (b, t.puntos)))
    }

    /// Lo que resta la cesta que falta a una plaza de ese nivel (nivel alcanzado): de cada bien, sus puntos por la parte sin cubrir de lo que comió el último minuto.
    pub fn castigo_de_cesta(&self, nivel: u32, poblacion: &Poblacion) -> Mil {
        self.cesta_hasta(nivel).map(|(bien, puntos)| por(puntos, UNO - poblacion.cobertura_de(bien))).sum()
    }

    /// ¿Come entera la cesta de ese nivel (sin castigo) la población el último minuto?
    pub fn cesta_entera(&self, nivel: u32, poblacion: &Poblacion) -> bool {
        self.cesta_hasta(nivel).all(|(bien, _)| poblacion.cobertura_de(bien) >= UNO)
    }

    /// El objetivo de orden de una plaza en la situación `s`: `clamp(base + Σ factores, −100, +100)` y después, como mucho, el máximo del estado alimentario. Solo se
    /// listan los factores que no valen 0.
    pub fn calcular(&self, s: &Situacion) -> Calculo {
        let requerida = self.guarnicion_requerida(s.nivel);
        // Se multiplica antes de dividir, y el cociente se redondea al más cercano.
        let guarnicion = if requerida > 0 { (self.guarnicion_maximo * s.guarnicion.clamp(0, requerida) + requerida / 2) / requerida } else { 0 };
        let si = |cumple: bool, puntos: Mil| if cumple { puntos } else { 0 };
        let politicas = self.politicas.iter().map(|(id, puntos)| (format!("politica:{id}"), si(s.politicas.activas().iter().any(|a| &a.id == id), *puntos)));
        let factores: Vec<(String, Mil)> = [("hambre".to_string(), self.hambre[s.alimentario as usize])]
            .into_iter()
            .chain(politicas)
            .chain([
                ("mantenimiento".to_string(), si(s.degradada, self.mantenimiento_degradado)),
                ("conquista".to_string(), si(s.conquista, self.ocupacion_tras_conquista)),
                ("retoma".to_string(), si(s.retoma, self.tomada.retoma_puntos)),
                ("bonanza".to_string(), si(s.bonanza, self.bonanza_cumplida)),
                ("fiesta".to_string(), s.fiesta),
                ("aedas".to_string(), (Mil::from(s.aedas) * self.aeda_residente).min(self.aedas_maximo)),
                ("guarnicion".to_string(), guarnicion),
                ("cesta".to_string(), s.cesta),
                ("abundancia".to_string(), si(s.minutos_bien >= self.abundancia_minutos, self.abundancia_sostenida)),
                (CAMPAMENTOS.to_string(), (Mil::from(s.campamentos) * self.campamento_puntos).max(self.campamentos_maximo)),
                (RESISTENCIAS.to_string(), Mil::from(s.resistencias) * self.resistencia_puntos),
                (OCUPACIONES.to_string(), Mil::from(s.ocupaciones) * self.ocupacion_puntos),
            ])
            .filter(|&(_, puntos)| puntos != 0)
            .collect();
        let suma = self.base + factores.iter().map(|f| f.1).sum::<Mil>();
        let maximo = self.maximo_alimentario[s.alimentario as usize];
        // Lo que valdría el objetivo sin los incidentes (los campamentos de descontento, las resistencias y las ocupaciones): el orden estructural del diseño, con el mismo máximo alimentario.
        let incidentes: Mil = factores.iter().filter(|f| [CAMPAMENTOS, RESISTENCIAS, OCUPACIONES].contains(&f.0.as_str())).map(|f| f.1).sum();
        let estructural = suma.clamp(-ESCALA, ESCALA);
        Calculo { objetivo: estructural.min(maximo), estructural, sin_incidentes: (suma - incidentes).clamp(-ESCALA, ESCALA).min(maximo), factores, guarnicion: s.guarnicion, requerida }
    }
}

/// Lo que mira el cálculo del objetivo de una plaza.
pub struct Situacion<'a> {
    /// El estado alimentario del minuto anterior.
    pub alimentario: EstadoAlimentario,
    pub politicas: &'a Politicas,
    /// El nivel operativo está por debajo del nivel de la plaza.
    pub degradada: bool,
    /// Ocupación tras una conquista.
    pub conquista: bool,
    /// Recién retomada a los rebeldes (§11.4): dura `retomaMinutos` desde la retoma.
    pub retoma: bool,
    /// Política alimentaria Bonanza cumplida.
    pub bonanza: bool,
    /// Lo que suma la fiesta en curso, si la hay (factor `fiesta`).
    pub fiesta: Mil,
    pub aedas: u32,
    /// G: la guarnición, en milésimas de Liderazgo.
    pub guarnicion: Mil,
    /// Nivel de la plaza.
    pub nivel: u32,
    /// Lo que resta la cesta que falta ([`ReglasOrden::castigo_de_cesta`]; 0 o negativo).
    pub cesta: Mil,
    /// Minutos seguidos en estado alimentario `bien`.
    pub minutos_bien: u32,
    /// Campamentos de bandidos de descontento vivos de la plaza (factor `campamentos`).
    pub campamentos: u32,
    /// Pueblos de la plaza en resistencia (factor `resistencias`) y pueblos y avanzadas ocupados (factor `ocupaciones`).
    pub resistencias: u32,
    pub ocupaciones: u32,
}

/// El último cálculo del objetivo, para que la proyección lo enseñe sin recalcular.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calculo {
    /// `estructural` con el máximo del estado alimentario.
    pub objetivo: Mil,
    /// Base más factores, acotado a la escala y sin el máximo alimentario. Se guardan los dos porque el máximo depende del estado
    /// alimentario del momento del cálculo.
    pub estructural: Mil,
    /// Lo que valdría `objetivo` sin los factores de incidentes (los campamentos de descontento, las resistencias y las ocupaciones).
    pub sin_incidentes: Mil,
    /// Los factores que no valen 0, con su id (`hambre`, `politica:<id>`, `mantenimiento`, `conquista`, `retoma`, `bonanza`, `fiesta`, `aedas`, `guarnicion`, `cesta`, `abundancia`, `campamentos`, `resistencias`, `ocupaciones`) y sus puntos.
    pub factores: Vec<(String, Mil)>,
    /// G de la guarnición y el G requerido por el nivel de la plaza (milésimas de Liderazgo).
    pub guarnicion: Mil,
    pub requerida: Mil,
}

/// Un incidente de orden público sobre un pueblo o una atalaya de la plaza (Orden_Publico §8). Nace y se va con el orden de su plaza madre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Incidente {
    /// Resistencia civil (§9), en un extractor o una aldea; nunca en una avanzada.
    Resistencia { desde: Instante },
    /// Ocupación rebelde (§10). La gravedad (1 baja, 2 media, 3 alta, 4 colapso) y el nivel de la plaza quedan fijados al ocupar.
    Ocupacion { desde: Instante, gravedad: u8, nivel_plaza: u32 },
}

/// El orden público de una plaza.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Orden {
    /// Milésimas, de −100.000 a +100.000.
    pub efectivo: Mil,
    /// Minutos seguidos en estado alimentario `bien`, hasta `abundanciaMinutos`: se pierde al salir de `bien`.
    pub minutos_bien: u32,
    pub calculo: Calculo,
}

impl Orden {
    /// El de una plaza recién fundada: su efectivo inicial, con el cálculo de una plaza sin nada que sumar ni restar.
    pub fn nuevo(r: &ReglasOrden) -> Self {
        Orden { efectivo: r.inicial, minutos_bien: 0, calculo: Calculo { objetivo: r.base, estructural: r.base, sin_incidentes: r.base, ..Default::default() } }
    }
}

impl Asentamiento {
    /// El estado de orden de la plaza (su tramo, con id y factores).
    pub fn estado_orden<'r>(&self, r: &'r Reglas) -> &'r TramoOrden {
        r.orden.estado(self.orden.efectivo)
    }

    /// Una conquista deja el efectivo de la plaza entre `conquista.minimo` y `conquista.maximo`.
    pub fn limitar_orden_por_conquista(&mut self, r: &Reglas) {
        self.orden.efectivo = self.orden.efectivo.clamp(r.orden.conquista_minimo, r.orden.conquista_maximo);
    }

    /// Los rebeldes ganan el levantamiento (§11.4): la plaza queda tomada, con el efectivo en el fondo de la escala, y se fijan el suelo de su mortalidad y el nivel cuyo cupo conserva.
    pub fn quedar_tomada(&mut self, r: &Reglas, t: Instante) {
        let suelo_poblacion = r.orden.tomada.suelo_habitantes.min(por(self.poblacion.total(), r.orden.tomada.suelo_fraccion));
        self.tomada = Some(Tomada { desde: t, suelo_poblacion, nivel_reservado: self.nivel_actual() });
        self.orden.efectivo = -ESCALA;
    }

    /// La Facción retoma la plaza (§11.4): deja de estar tomada, el efectivo pasa a `ordenAlRetomar` y el objetivo gana `retomaPuntos` durante `retomaMinutos`.
    pub fn retomar(&mut self, r: &Reglas, t: Instante) {
        self.tomada = None;
        self.orden.efectivo = r.orden.tomada.orden_al_retomar;
        self.retomada_hasta = Some(t + r.orden.tomada.retoma);
    }

    /// La fiesta en curso y cuándo acaba, si la hay.
    pub fn fiesta_en_curso(&self, r: &Reglas, t: Instante) -> Option<(Fiesta, Instante)> {
        let (fiesta, desde) = self.ultima_fiesta?;
        let hasta = desde + r.orden.fiestas.duracion;
        (t < hasta).then_some((fiesta, hasta))
    }

    /// Hasta cuándo no se puede celebrar otra fiesta (la que está en curso, y el descanso que deja), si todavía no se puede.
    pub fn fiesta_descanso_hasta(&self, r: &Reglas, t: Instante) -> Option<Instante> {
        let (_, desde) = self.ultima_fiesta?;
        let hasta = desde + r.orden.fiestas.duracion + r.orden.fiestas.descanso;
        (t < hasta).then_some(hasta)
    }

    /// El Gobernador o el Tesorero celebra una fiesta (§11): cobra de una vez su coste por habitante, de todas las clases, y su factor `fiesta` suma al objetivo de orden `duracion`.
    pub fn celebrar_fiesta(&mut self, r: &Reglas, t: Instante, fiesta: Fiesta) -> Result<(), ErrorFiesta> {
        let tipo = &r.orden.fiestas.tipos[fiesta as usize];
        if self.nivel_actual() < tipo.plaza {
            return Err(ErrorFiesta::NivelInsuficiente);
        }
        if self.fiesta_en_curso(r, t).is_some() {
            return Err(ErrorFiesta::EnCurso);
        }
        if self.fiesta_descanso_hasta(r, t).is_some() {
            return Err(ErrorFiesta::EnDescanso);
        }
        let habitantes = self.poblacion.total();
        let costo: Vec<_> = tipo.coste_por_habitante.iter().map(|&(rec, n)| (rec, n * habitantes)).collect();
        if !self.almacen.pagar(&costo) {
            return Err(ErrorFiesta::SinBienes);
        }
        self.ultima_fiesta = Some((fiesta, t));
        Ok(())
    }

    /// El orden de un minuto, antes del resto del paso (con el estado alimentario del minuto anterior): recalcula el objetivo y acerca el efectivo, que baja como mucho
    /// `deterioroPorMinuto` y sube como mucho `recuperacionPorMinuto`, sin pasarlo.
    pub(crate) fn avanzar_orden(&mut self, t: Instante, r: &Reglas, x: &Exterior) {
        let (ro, a) = (&r.orden, &r.poblacion.alimentaria);
        let alimentario = self.poblacion.estado(a);
        self.orden.minutos_bien = if alimentario == EstadoAlimentario::Bien { (self.orden.minutos_bien + 1).min(ro.abundancia_minutos) } else { 0 };
        let calculo = ro.calcular(&Situacion {
            alimentario,
            politicas: &self.politicas,
            degradada: self.nivel_actual() < self.nivel,
            conquista: x.ocupacion_conquista,
            retoma: self.retomada_hasta.is_some_and(|h| t < h),
            bonanza: self.poblacion.bonanza_cumplida(a, self.politica_alimentaria),
            fiesta: self.fiesta_en_curso(r, t).map_or(0, |(f, _)| ro.fiestas.tipos[f as usize].puntos),
            aedas: x.aedas_residentes,
            guarnicion: x.valor_guarnicion,
            nivel: self.nivel,
            cesta: ro.castigo_de_cesta(self.nivel, &self.poblacion),
            minutos_bien: self.orden.minutos_bien,
            campamentos: x.campamentos,
            resistencias: self.pueblos.iter().filter(|p| matches!(p.incidente, Some(Incidente::Resistencia { .. }))).count() as u32,
            ocupaciones: (self.pueblos.iter().filter(|p| p.ocupado()).count() + self.avanzadas.iter().filter(|v| v.ocupada()).count()) as u32,
        });
        let efectivo = self.orden.efectivo;
        self.orden.efectivo = if calculo.objetivo < efectivo { (efectivo - ro.deterioro_por_minuto).max(calculo.objetivo) } else { (efectivo + ro.recuperacion_por_minuto).min(calculo.objetivo) };
        self.orden.calculo = calculo;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::UNO;
    use crate::politicas::{Activa, Cargo};
    use crate::recurso::Recurso;
    use crate::produccion::Fuentes;

    use EstadoAlimentario::{Bien, Grave, Hambruna, Leve, Moderada};

    fn activas(ids: &[&str]) -> Politicas {
        Politicas::desde_activas(ids.iter().map(|id| Activa { id: id.to_string(), cargo: Cargo::Gobernador, expira_en: i64::MAX }).collect())
    }

    /// Una plaza de nivel 1, bien alimentada y sin nada que sumar: la recién fundada.
    fn base<'a>(p: &'a Politicas) -> Situacion<'a> {
        Situacion { alimentario: Bien, politicas: p, degradada: false, conquista: false, retoma: false, bonanza: false, fiesta: 0, aedas: 0, guarnicion: 0, nivel: 1, cesta: 0, minutos_bien: 0, campamentos: 0, resistencias: 0, ocupaciones: 0 }
    }

    fn objetivo(s: &Situacion) -> Mil {
        Reglas::cargar().orden.calcular(s).objetivo
    }

    #[test]
    fn las_reglas_cargan_en_milesimas_y_ppm() {
        let r = Reglas::cargar().orden;
        assert_eq!((r.inicial, r.base, r.deterioro_por_minuto, r.recuperacion_por_minuto), (30_000, 30_000, 100, 50));
        assert_eq!((r.hambre, r.maximo_alimentario), ([0, -10_000, -25_000, -45_000, -70_000], [100_000, 60_000, 20_000, -20_000, -50_000]));
        assert_eq!(r.guarnicion_requerida, vec![0, 45_000, 90_000, 180_000, 270_000]);
        assert_eq!((r.estados[0].factor_produccion, r.estados[0].factor_demografico, r.estados[7].desde), (1_100_000, 1_150_000, -100_000));
        assert_eq!((r.conquista_minimo, r.conquista_maximo, r.abundancia_minutos), (-40_000, 30_000, 1440));
    }

    #[test]
    fn la_tabla_del_diseno_3_4_sale_de_la_formula() {
        let (ninguna, fiscal, mayores, ambas) = (activas(&[]), activas(&["presion_fiscal"]), activas(&["plazas_mayores"]), activas(&["presion_fiscal", "plazas_mayores"]));
        let sana = Situacion { minutos_bien: 1440, ..base(&ninguna) };
        let completa = Situacion { nivel: 2, guarnicion: 45_000, ..sana };
        let casos: Vec<(&str, Mil, Mil)> = vec![
            ("recién fundada", objetivo(&base(&ninguna)), 30_000),
            ("sana 24 h", objetivo(&sana), 40_000),
            ("sana 24 h con guarnición completa", objetivo(&completa), 70_000),
            ("con Bonanza y Plazas Mayores", objetivo(&Situacion { bonanza: true, politicas: &mayores, ..completa }), 90_000),
            ("todo a favor", objetivo(&Situacion { bonanza: true, politicas: &mayores, aedas: 3, ..completa }), 100_000),
            ("Austeridad (hambre leve)", objetivo(&Situacion { alimentario: Leve, ..base(&ninguna) }), 20_000),
            ("leve, todo a favor: tope +60", objetivo(&Situacion { alimentario: Leve, bonanza: true, politicas: &mayores, aedas: 3, ..completa }), 60_000),
            ("Racionamiento (moderada)", objetivo(&Situacion { alimentario: Moderada, ..base(&ninguna) }), 5_000),
            ("moderada, todo a favor: tope +20", objetivo(&Situacion { alimentario: Moderada, bonanza: true, politicas: &mayores, aedas: 3, ..completa }), 20_000),
            ("moderada y Presión Fiscal", objetivo(&Situacion { alimentario: Moderada, ..base(&fiscal) }), -15_000),
            ("grave (tope −20)", objetivo(&Situacion { alimentario: Grave, ..base(&ninguna) }), -20_000),
            ("hambruna (tope −50)", objetivo(&Situacion { alimentario: Hambruna, ..base(&ninguna) }), -50_000),
            ("hambruna y Presión Fiscal", objetivo(&Situacion { alimentario: Hambruna, ..base(&fiscal) }), -60_000),
            ("hambruna, Presión Fiscal y Plazas Mayores", objetivo(&Situacion { alimentario: Hambruna, ..base(&ambas) }), -50_000),
        ];
        for (nombre, sale, debe) in casos {
            assert_eq!(sale, debe, "{nombre}");
        }
    }

    #[test]
    fn el_desglose_lista_solo_los_factores_distintos_de_cero_con_su_id() {
        let p = activas(&["presion_fiscal", "plazas_mayores"]);
        let c = Reglas::cargar().orden.calcular(&Situacion { alimentario: Leve, degradada: true, conquista: true, aedas: 2, ..base(&p) });
        let ids: Vec<(&str, Mil)> = c.factores.iter().map(|(i, n)| (i.as_str(), *n)).collect();
        assert_eq!(ids, [("hambre", -10_000), ("politica:plazas_mayores", 10_000), ("politica:presion_fiscal", -20_000), ("mantenimiento", -25_000), ("conquista", -30_000), ("aedas", 10_000)]);
        assert_eq!((c.estructural, c.objetivo), (-35_000, -35_000));
        // El estructural es el de antes del máximo alimentario.
        let c = Reglas::cargar().orden.calcular(&Situacion { alimentario: Moderada, ..base(&p) });
        assert_eq!((c.estructural, c.objetivo), (-5_000, -5_000));
        let c = Reglas::cargar().orden.calcular(&Situacion { alimentario: Hambruna, ..base(&activas(&[])) });
        assert_eq!((c.estructural, c.objetivo), (-40_000, -50_000));
        assert!(Reglas::cargar().orden.calcular(&base(&activas(&[]))).factores.is_empty());
    }

    #[test]
    fn las_aedas_topan_y_la_abundancia_pide_sus_minutos_exactos() {
        let p = activas(&[]);
        assert_eq!([0, 1, 3, 4, 9].map(|n| objetivo(&Situacion { aedas: n, ..base(&p) })), [30_000, 35_000, 45_000, 45_000, 45_000]);
        assert_eq!([1439, 1440].map(|m| objetivo(&Situacion { minutos_bien: m, ..base(&p) })), [30_000, 40_000]);
    }

    #[test]
    fn la_guarnicion_parcial_da_la_parte_proporcional_sin_redondear_antes_y_el_nivel_1_no_tiene_bonus() {
        let p = activas(&[]);
        let g = |nivel, guarnicion| Reglas::cargar().orden.calcular(&Situacion { nivel, guarnicion, ..base(&p) });
        assert_eq!(g(2, 22_500).objetivo, 45_000, "la mitad de 45");
        assert_eq!(g(2, 1_000).objetivo, 30_000 + 667, "30 × 1/45 = 0,667");
        assert_eq!(g(3, 200_000).objetivo, 60_000, "el exceso no suma");
        assert_eq!(g(5, 135_000).objetivo, 45_000);
        assert_eq!(g(1, 500_000).objetivo, 30_000, "nivel 1: sin bonus");
        let c = g(4, 90_000);
        assert_eq!((c.guarnicion, c.requerida, c.objetivo), (90_000, 180_000, 45_000));
    }

    #[test]
    fn los_estados_cambian_en_su_umbral_exacto_en_milesimas() {
        let r = Reglas::cargar().orden;
        let casos = [
            (100_000, "prosperidad"), (80_000, "prosperidad"), (79_999, "estabilidad"), (50_000, "estabilidad"), (49_999, "normalidad"), (20_000, "normalidad"),
            (19_999, "tension"), (-10_000, "tension"), (-10_001, "descontento"), (-40_000, "descontento"), (-40_001, "insurgencia"), (-70_000, "insurgencia"),
            (-70_001, "rebelion"), (-99_999, "rebelion"), (-100_000, "colapso"),
        ];
        for (efectivo, id) in casos {
            assert_eq!(r.estado(efectivo).id, id, "{efectivo}");
        }
        let (r1, r2) = (r.estado(-70_001), r.estado(-100_000));
        assert_eq!((r1.factor_produccion, r1.factor_demografico, r2.factor_demografico), (800_000, 500_000, 500_000));
    }

    #[test]
    fn los_tramos_de_descontento_cambian_en_su_umbral_exacto_y_el_nivel_sale_de_la_tabla() {
        let r = Reglas::cargar().orden;
        let tramo = |e| {
            let t = r.tramo_descontento(e);
            (t.intervalo_minutos, t.tope)
        };
        let casos = [(100_000, (0, 0)), (-10_000, (0, 0)), (-10_001, (240, 1)), (-25_000, (240, 1)), (-25_001, (120, 2)), (-40_000, (120, 2)), (-40_001, (60, 4)), (-70_000, (60, 4)), (-70_001, (30, 6)), (-100_000, (30, 6))];
        for (efectivo, debe) in casos {
            assert_eq!(tramo(efectivo), debe, "{efectivo}");
        }
        assert_eq!([0, 1, 2, 3, 4, 5, 9].map(|n| r.niveles_de_descontento(n)), [(1, 1), (1, 1), (1, 2), (2, 2), (2, 3), (3, 3), (3, 3)]);
        assert_eq!((r.dispersion_minutos, r.reintento_minutos, r.ubicacion.distancia_plaza, r.ubicacion.intentos), (120, 30, 12_000, 20));
    }

    #[test]
    fn cada_campamento_de_descontento_resta_5_hasta_30_y_el_objetivo_sin_incidentes_no_los_cuenta() {
        let r = Reglas::cargar().orden;
        let p = activas(&[]);
        let con = |campamentos, alimentario| r.calcular(&Situacion { campamentos, alimentario, ..base(&p) });
        assert!(con(0, Bien).factores.is_empty());
        let casos = [(1, -5_000), (3, -15_000), (6, -30_000), (7, -30_000), (40, -30_000)];
        for (n, puntos) in casos {
            let c = con(n, Bien);
            assert_eq!(c.factores, vec![("campamentos".to_string(), puntos)], "{n} campamentos");
            assert_eq!((c.objetivo, c.estructural, c.sin_incidentes), (30_000 + puntos, 30_000 + puntos, 30_000));
        }
        // El máximo alimentario también limita el objetivo sin incidentes: con hambruna (−70 y tope −50) es −50, y con los campamentos sigue en −70.
        let c = con(6, Hambruna);
        assert_eq!((c.objetivo, c.estructural, c.sin_incidentes), (-70_000, -70_000, -50_000));
        // Ambos se acotan a la escala: con todo en contra, −145 y −115 quedan en −100.
        let con_todo = r.calcular(&Situacion { campamentos: 6, alimentario: Hambruna, politicas: &activas(&["presion_fiscal"]), degradada: true, conquista: true, ..base(&p) });
        assert_eq!((con_todo.estructural, con_todo.sin_incidentes), (-100_000, -100_000));
    }

    #[test]
    fn cada_resistencia_resta_5_y_cada_ocupacion_10_al_objetivo_y_no_cuentan_en_el_orden_sin_incidentes() {
        let r = Reglas::cargar().orden;
        let p = activas(&[]);
        let con = |resistencias, ocupaciones, alimentario| r.calcular(&Situacion { resistencias, ocupaciones, alimentario, ..base(&p) });
        assert!(con(0, 0, Bien).factores.is_empty());
        let c = con(2, 0, Bien);
        assert_eq!((c.factores, c.objetivo, c.estructural, c.sin_incidentes), (vec![("resistencias".to_string(), -10_000)], 20_000, 20_000, 30_000));
        let c = con(0, 3, Bien);
        assert_eq!((c.factores, c.objetivo, c.estructural, c.sin_incidentes), (vec![("ocupaciones".to_string(), -30_000)], 0, 0, 30_000));
        // Con los campamentos, todos son incidentes: con hambruna (−70, tope −50), la suma es −65 y el orden sin incidentes, el tope.
        let c = r.calcular(&Situacion { campamentos: 2, resistencias: 1, ocupaciones: 1, alimentario: Hambruna, ..base(&p) });
        assert_eq!((c.objetivo, c.estructural, c.sin_incidentes), (-65_000, -65_000, -50_000));
    }

    #[test]
    fn la_plaza_cuenta_sus_resistencias_y_sus_ocupaciones_de_pueblos_y_atalayas() {
        use crate::catalogo::Tipo;
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        a.nivel = 2;
        a.medidor.nivel_actual = 2;
        a.poblacion.cesta = vec![(Recurso::Carne, 1_000, UNO)];
        for id in 1..=3 {
            a.iniciar_pueblo(&r, &|_| true, id, Tipo::MinaCobre, id as u32, &vec![], &mut vec![]).unwrap();
        }
        a.iniciar_avanzada(&r, 4, base::Punto::new(4_000, 0), &mut vec![]).unwrap();
        let x = exterior(&r, &mut mundo, &mut sitios);
        a.avanzar_orden(0, &r, &x);
        assert!(a.orden.calculo.factores.is_empty());
        a.pueblos[0].incidente = Some(Incidente::Resistencia { desde: 0 });
        a.pueblos[1].incidente = Some(Incidente::Ocupacion { desde: 0, gravedad: 1, nivel_plaza: 2 });
        a.avanzadas[0].incidente = Some(Incidente::Ocupacion { desde: 0, gravedad: 1, nivel_plaza: 2 });
        a.avanzar_orden(0, &r, &x);
        let c = &a.orden.calculo;
        assert_eq!(c.factores, vec![("resistencias".to_string(), -5_000), ("ocupaciones".to_string(), -20_000)]);
        assert_eq!((c.objetivo, c.sin_incidentes), (5_000, 30_000));
    }

    struct SinMundo;
    impl Fuentes for SinMundo {
        fn densidad_parcela(&self, _: u32) -> i64 {
            0
        }
        fn extraer(&mut self, _: u32, _: Mil) -> Mil {
            0
        }
    }

    fn exterior<'a>(r: &'a Reglas, f: &'a mut SinMundo, s: &'a mut crate::asentamiento::SitiosLibres) -> Exterior<'a> {
        Exterior {
            reglas: r,
            fuentes: f,
            sitios: s,
            fertilidad: UNO,
            tiene_tecnologia: &|_| false,
            factor_tecnologia: &|_| UNO,
            nivel_faccion: 1,
            maravilla_desbloqueada: false,
            estatuas_permitidas: 0,
            es_capital: true,
            faccion_tiene_gran_fundicion: false,
            ciudadanos: 1,
            distancia_capital: 0,
            comida_guarnicion: vec![],
            nutrido: Default::default(),
            felicidad_extra: UNO,
            nobleza_extra: UNO,
            recaudacion_extra: UNO,
            ocupacion_conquista: false,
            aedas_residentes: 0,
            valor_guarnicion: 0,
            campamentos: 0,
            cupo_para_recuperar: true,
            importado_24h: &|_| 0,
        }
    }

    fn plaza(r: &Reglas) -> Asentamiento {
        Asentamiento::fundar(r, 0, &[], r.viviendas_iniciales)
    }

    #[test]
    fn una_plaza_recien_fundada_empieza_en_30_normalidad() {
        let r = Reglas::cargar();
        let a = plaza(&r);
        assert_eq!((a.orden.efectivo, a.estado_orden(&r).id.as_str(), a.orden.calculo.objetivo), (30_000, "normalidad", 30_000));
    }

    #[test]
    fn el_efectivo_baja_6_puntos_por_hora_sube_3_y_no_pasa_el_objetivo() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        // Hambruna: objetivo −50; en 60 minutos baja 6 puntos.
        a.poblacion.historial = vec![(0, 1_000); 15];
        let x = exterior(&r, &mut mundo, &mut sitios);
        for _ in 0..60 {
            a.avanzar_orden(0, &r, &x);
        }
        assert_eq!((a.orden.efectivo, a.orden.calculo.objetivo, a.orden.minutos_bien), (24_000, -50_000, 0));
        // Sin sobrepasarlo por abajo.
        a.orden.efectivo = -49_950;
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.efectivo, -50_000);
        // Recupera comida: sube 3 puntos por hora hacia +30.
        a.poblacion.historial.clear();
        a.avanzar_orden(0, &r, &x);
        assert_eq!((a.orden.efectivo, a.orden.minutos_bien), (-49_950, 1));
        for _ in 0..59 {
            a.avanzar_orden(0, &r, &x);
        }
        assert_eq!(a.orden.efectivo, -47_000);
        // Sin sobrepasarlo por arriba.
        a.orden.efectivo = 29_970;
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.efectivo, 30_000);
        a.orden.efectivo = 30_050;
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.efectivo, 30_000, "por encima del objetivo baja hasta él y no más");
    }

    #[test]
    fn la_abundancia_se_alcanza_a_1440_minutos_en_bien_y_se_pierde_al_salir() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let (mut a, x) = (plaza(&r), exterior(&r, &mut mundo, &mut sitios));
        for _ in 0..1439 {
            a.avanzar_orden(0, &r, &x);
        }
        assert_eq!(a.orden.calculo.objetivo, 30_000);
        a.avanzar_orden(0, &r, &x);
        assert_eq!((a.orden.minutos_bien, a.orden.calculo.objetivo), (1440, 40_000));
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.minutos_bien, 1440, "se queda en el tope");
        a.poblacion.historial = vec![(900, 1_000); 15];
        a.avanzar_orden(0, &r, &x);
        assert_eq!((a.orden.minutos_bien, a.orden.calculo.objetivo), (0, 20_000), "cobertura del 90 %: leve");
    }

    #[test]
    fn la_cesta_que_falta_resta_por_el_nivel_alcanzado_con_cobertura_entera_parcial_o_nula() {
        use Recurso::*;
        let o = Reglas::cargar().orden;
        let cesta = |bienes: &[Recurso], cobertura| Poblacion { cesta: bienes.iter().map(|&b| (b, 1_000, cobertura)).collect(), ..Poblacion::nueva(&Reglas::cargar().poblacion) };
        let todo = [Carne, Pan, Queso, Vino, Cerveza, Aceite, AceiteSesamo];
        // Sin nada que comer: el máximo de cada nivel (§9.1); el nivel 1 no cuenta ningún bien.
        assert_eq!([1, 2, 3, 4, 5].map(|n| o.castigo_de_cesta(n, &cesta(&[], 0))), [0, -10_000, -25_000, -45_000, -75_000]);
        // Entera: nada. Parcial: la parte que falta (60 % de la carne = −4). El castigo lo fija el nivel, no lo que se come de más.
        assert_eq!([2, 5].map(|n| o.castigo_de_cesta(n, &cesta(&todo, UNO))), [0, 0]);
        assert_eq!(o.castigo_de_cesta(2, &cesta(&[Carne], 600_000)), -4_000);
        assert_eq!(o.castigo_de_cesta(3, &cesta(&[Carne, Queso], UNO)), -7_500, "solo falta el pan");
        assert_eq!(o.castigo_de_cesta(3, &cesta(&[Vino], UNO)), -25_000, "lo que no es de su nivel no compensa");
    }

    #[test]
    fn el_factor_cesta_entra_en_el_objetivo_con_su_id() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        let x = exterior(&r, &mut mundo, &mut sitios);
        a.nivel = 2;
        a.medidor.nivel_actual = 2;
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.calculo.factores, [("cesta".to_string(), -10_000)], "sin carne: −10");
        a.poblacion.cesta = vec![(Recurso::Carne, 1_000, UNO)];
        a.avanzar_orden(0, &r, &x);
        assert!(a.orden.calculo.factores.is_empty());
    }

    #[test]
    fn el_exterior_trae_conquista_aedas_y_guarnicion_al_objetivo_y_el_mantenimiento_degradado_resta() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        let mut x = exterior(&r, &mut mundo, &mut sitios);
        x.ocupacion_conquista = true;
        x.aedas_residentes = 1;
        a.nivel = 2;
        a.poblacion.cesta = vec![(Recurso::Carne, 1_000, UNO)];
        x.valor_guarnicion = 45_000;
        a.avanzar_orden(0, &r, &x);
        // 30 − 30 (conquista) + 5 (Aeda) + 30 (guarnición) − 25 (nivel operativo 1 bajo el nivel 2).
        assert_eq!(a.orden.calculo.objetivo, 10_000);
        assert_eq!(a.orden.calculo.factores.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["mantenimiento", "conquista", "aedas", "guarnicion"]);
    }

    #[test]
    fn bonanza_cumplida_puntua_y_bonanza_sin_cobertura_no() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let (mut a, x) = (plaza(&r), exterior(&r, &mut mundo, &mut sitios));
        a.politica_alimentaria = crate::poblacion::PoliticaAlimentaria::Bonanza;
        a.poblacion.historial = vec![(1_100, 1_000); 15];
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.calculo.factores, vec![("bonanza".to_string(), 10_000)]);
        a.poblacion.historial = vec![(1_000, 1_000); 15];
        a.avanzar_orden(0, &r, &x);
        assert!(a.orden.calculo.factores.is_empty(), "con cobertura del 100 % no se cumple el 110 %");
    }

    #[test]
    fn la_conquista_deja_el_efectivo_entre_su_minimo_y_su_maximo() {
        let r = Reglas::cargar();
        let mut a = plaza(&r);
        let tras = |a: &mut Asentamiento, e| {
            a.orden.efectivo = e;
            a.limitar_orden_por_conquista(&r);
            a.orden.efectivo
        };
        assert_eq!([tras(&mut a, 90_000), tras(&mut a, 10_000), tras(&mut a, -10_000), tras(&mut a, -90_000)], [30_000, 10_000, -10_000, -40_000]);
    }

    #[test]
    fn el_estado_de_orden_de_la_plaza_llega_a_su_factor_de_produccion_y_al_entorno_de_la_poblacion() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let (mut a, mut b) = (plaza(&r), plaza(&r));
        a.orden.efectivo = -80_000;
        let (e, ref_) = (a.estado_orden(&r), b.estado_orden(&r));
        assert_eq!((e.id.as_str(), e.factor_produccion, ref_.factor_produccion), ("rebelion", 800_000, UNO));
        let n = (a.entorno_poblacion(&r, &exterior(&r, &mut mundo, &mut sitios)).orden, b.entorno_poblacion(&r, &exterior(&r, &mut mundo, &mut sitios)).orden);
        assert_eq!(n, (500_000, UNO), "el factor demográfico llega al entorno de la población");
        b.orden.efectivo = 85_000;
        assert_eq!(b.entorno_poblacion(&r, &exterior(&r, &mut mundo, &mut sitios)).orden, 1_150_000);
    }

    #[test]
    fn en_tomada_el_objetivo_gana_el_factor_retoma_mientras_dura_y_despues_caduca() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        a.retomada_hasta = Some(1_000);
        let x = exterior(&r, &mut mundo, &mut sitios);
        a.avanzar_orden(999, &r, &x);
        assert_eq!(a.orden.calculo.factores, vec![("retoma".to_string(), 20_000)]);
        assert_eq!(a.orden.calculo.objetivo, 50_000);
        a.avanzar_orden(1_000, &r, &x);
        assert!(a.orden.calculo.factores.is_empty(), "al cumplirse el plazo ya no suma");
    }

    #[test]
    fn la_plaza_tomada_solo_come_y_se_deteriora_y_no_produce_ni_crece_ni_recauda_ni_cobra_mantenimiento_ni_cambia_el_orden() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        a.nivel = 3;
        a.medidor.nivel_actual = 3;
        a.poblacion.pesants = 500;
        a.poblacion.historial = vec![(1_000, 1_000); 15];
        a.almacen.ampliar_todos(1_000_000);
        a.almacen.poner(Recurso::Trigo, 500_000);
        a.quedar_tomada(&r, 0);
        let (oro, madera, valor, orden, pesants, trigo) = (a.almacen.cantidad(Recurso::Oro), a.almacen.cantidad(Recurso::Madera), a.medidor.valor, a.orden.clone(), a.poblacion.pesants, a.almacen.cantidad(Recurso::Trigo));
        let mut x = exterior(&r, &mut mundo, &mut sitios);
        for k in 1..=60 {
            a.avanzar_minuto(k * MS_POR_MINUTO, &mut x);
        }
        assert_eq!((a.almacen.cantidad(Recurso::Oro), a.almacen.cantidad(Recurso::Madera), a.medidor.valor, a.orden.clone(), a.poblacion.pesants), (oro, madera, valor, orden, pesants), "ni recauda, ni produce, ni cobra, ni crece, ni cambia el orden");
        assert!(a.almacen.cantidad(Recurso::Trigo) < trigo, "la población sigue comiendo");
        assert_eq!(a.ultimo_minuto, 60 * MS_POR_MINUTO);
    }

    #[test]
    fn en_una_plaza_tomada_nada_se_acaba_hasta_que_la_retoman() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        a.ascenso = Some(crate::asentamiento::Ascenso { nivel_objetivo: 2, iniciado_en: 0, completa_en: MS_POR_MINUTO });
        a.quedar_tomada(&r, 0);
        let mut x = exterior(&r, &mut mundo, &mut sitios);
        assert!(a.cumplir_fines(2 * MS_POR_MINUTO, &mut x).is_empty() && a.ascenso.is_some() && a.nivel == 1, "tomada, el ascenso vencido espera");
        a.retomar(&r, 3 * MS_POR_MINUTO);
        assert!(!a.cumplir_fines(3 * MS_POR_MINUTO, &mut x).is_empty() && a.ascenso.is_none() && a.nivel == 2, "retomada, se acaba");
    }

    #[test]
    fn la_plaza_tomada_pierde_un_nivel_operativo_cada_24_horas_hasta_el_1_y_sin_ruinas() {
        let r = Reglas::cargar();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let mut a = plaza(&r);
        a.nivel = 3;
        a.medidor.nivel_actual = 3;
        a.quedar_tomada(&r, 0);
        let dia = r.orden.tomada.deterioro;
        let mut x = exterior(&r, &mut mundo, &mut sitios);
        let mut niveles = vec![];
        for k in 1..=(3 * dia / MS_POR_MINUTO) {
            let t = k * MS_POR_MINUTO;
            let ev = a.avanzar_minuto(t, &mut x);
            assert!(!ev.iter().any(|e| matches!(e, crate::asentamiento::Evento::Ruinas { .. })) && !a.destruido, "nunca ruinas");
            if t == dia - MS_POR_MINUTO || t == dia || t == 2 * dia || t == 3 * dia {
                niveles.push(a.nivel_actual());
            }
        }
        assert_eq!(niveles, vec![3, 2, 1, 1], "antes de las 24 h, a las 24, a las 48 y a las 72");
        assert_eq!(a.nivel, 3, "el nivel alcanzado no se toca");
    }

    /// Una plaza de ese nivel operativo con 100 pesants y 20 artesanos (120 habitantes) y 500 de cada bien de las fiestas.
    fn plaza_de_fiestas(r: &Reglas, nivel: u32) -> Asentamiento {
        let mut a = plaza(r);
        (a.nivel, a.medidor.nivel_actual) = (nivel, nivel);
        (a.poblacion.pesants, a.poblacion.artesanos, a.poblacion.nobleza) = (100, 20, 0);
        for rec in [Recurso::Oro, Recurso::Carne, Recurso::Pan, Recurso::Vino, Recurso::Cerveza, Recurso::Aceite, Recurso::AceiteSesamo] {
            a.almacen.poner(rec, 500_000);
        }
        a
    }

    #[test]
    fn cada_fiesta_se_celebra_desde_su_nivel_de_plaza() {
        use Fiesta::*;
        let r = Reglas::cargar();
        let tipos = &r.orden.fiestas.tipos;
        assert_eq!([Banquete, Festival, Juegos].map(|f| (tipos[f as usize].plaza, tipos[f as usize].puntos)), [(1, 10_000), (3, 20_000), (4, 30_000)]);
        for (nivel, permitidas) in [(1, [true, false, false]), (2, [true, false, false]), (3, [true, true, false]), (4, [true, true, true]), (5, [true, true, true])] {
            for (f, permitida) in [Banquete, Festival, Juegos].into_iter().zip(permitidas) {
                let mut a = plaza_de_fiestas(&r, nivel);
                let antes = a.almacen.clone();
                let hecho = a.celebrar_fiesta(&r, 0, f);
                assert_eq!(hecho, if permitida { Ok(()) } else { Err(ErrorFiesta::NivelInsuficiente) }, "{} en la plaza {nivel}", f.nombre());
                assert!(permitida == (a.almacen != antes) && permitida == a.ultima_fiesta.is_some(), "rechazada no cobra ni apunta nada");
            }
        }
    }

    #[test]
    fn la_fiesta_cobra_de_una_vez_su_coste_por_habitante_de_todas_las_clases() {
        let r = Reglas::cargar();
        let mut a = plaza_de_fiestas(&r, 4);
        a.celebrar_fiesta(&r, 0, Fiesta::Juegos).unwrap();
        // 120 habitantes: 1 de oro, 0,05 de carne y de pan, 0,02 de vino y de cerveza y 0,01 de cada aceite por cabeza.
        let pagado = [Recurso::Oro, Recurso::Carne, Recurso::Pan, Recurso::Vino, Recurso::Cerveza, Recurso::Aceite, Recurso::AceiteSesamo].map(|rec| 500_000 - a.almacen.cantidad(rec));
        assert_eq!(pagado, [120_000, 6_000, 6_000, 3_000, 3_000, 2_000, 2_000], "hacia arriba a unidades: 2,4 son 3 y 1,2 son 2");
        let mut b = plaza_de_fiestas(&r, 1);
        b.celebrar_fiesta(&r, 0, Fiesta::Banquete).unwrap();
        assert_eq!([Recurso::Oro, Recurso::Carne, Recurso::Pan, Recurso::Vino].map(|rec| 500_000 - b.almacen.cantidad(rec)), [30_000, 6_000, 6_000, 0], "el banquete no pide vino");
    }

    #[test]
    fn sin_todo_el_coste_la_fiesta_se_rechaza_y_no_cobra_nada() {
        let r = Reglas::cargar();
        let mut a = plaza_de_fiestas(&r, 3);
        a.almacen.poner(Recurso::Cerveza, 2_000);
        let antes = a.clone();
        assert_eq!(a.celebrar_fiesta(&r, 0, Fiesta::Festival), Err(ErrorFiesta::SinBienes), "el festival pide 2,4 de cerveza: 3 unidades");
        assert_eq!(a, antes);
        assert_eq!(a.celebrar_fiesta(&r, 0, Fiesta::Banquete), Ok(()), "el banquete no pide cerveza");
    }

    #[test]
    fn una_fiesta_a_la_vez_dura_24_horas_y_deja_48_de_descanso() {
        let r = Reglas::cargar();
        let mut a = plaza_de_fiestas(&r, 4);
        let (t, hora) = (5 * MS_POR_MINUTO, 60 * MS_POR_MINUTO);
        a.celebrar_fiesta(&r, t, Fiesta::Banquete).unwrap();
        assert_eq!((a.fiesta_en_curso(&r, t), a.fiesta_descanso_hasta(&r, t)), (Some((Fiesta::Banquete, t + 24 * hora)), Some(t + 72 * hora)));
        assert_eq!(a.celebrar_fiesta(&r, t + 24 * hora - 1, Fiesta::Juegos), Err(ErrorFiesta::EnCurso), "una a la vez, sea cual sea");
        assert_eq!((a.fiesta_en_curso(&r, t + 24 * hora), a.fiesta_descanso_hasta(&r, t + 24 * hora)), (None, Some(t + 72 * hora)), "acabó y descansa");
        assert_eq!(a.celebrar_fiesta(&r, t + 24 * hora, Fiesta::Banquete), Err(ErrorFiesta::EnDescanso));
        assert_eq!(a.celebrar_fiesta(&r, t + 72 * hora - 1, Fiesta::Juegos), Err(ErrorFiesta::EnDescanso));
        assert_eq!((a.fiesta_en_curso(&r, t + 72 * hora), a.fiesta_descanso_hasta(&r, t + 72 * hora)), (None, None));
        assert_eq!(a.celebrar_fiesta(&r, t + 72 * hora, Fiesta::Juegos), Ok(()), "pasado el descanso, otra");
        assert_eq!(a.ultima_fiesta, Some((Fiesta::Juegos, t + 72 * hora)));
    }

    #[test]
    fn la_fiesta_es_un_factor_mas_del_orden_mientras_dura_y_el_orden_sube_a_su_ritmo() {
        // Sin los castigos de la cesta (la plaza de prueba no come carne), para ver solo la fiesta.
        let mut r = Reglas::cargar();
        r.orden.cesta.clear();
        let (mut mundo, mut sitios) = (SinMundo, crate::asentamiento::SitiosLibres);
        let (mut a, x) = (plaza_de_fiestas(&r, 4), exterior(&r, &mut mundo, &mut sitios));
        let dia = 24 * 60 * MS_POR_MINUTO;
        a.avanzar_orden(0, &r, &x);
        assert!(a.orden.calculo.factores.is_empty());
        a.celebrar_fiesta(&r, 0, Fiesta::Juegos).unwrap();
        a.avanzar_orden(0, &r, &x);
        assert_eq!(a.orden.calculo.factores, vec![("fiesta".to_string(), 30_000)]);
        assert_eq!((a.orden.calculo.objetivo, a.orden.efectivo), (60_000, 30_050), "el objetivo sube 30 puntos y el efectivo, a 3 por hora");
        a.avanzar_orden(dia - 1, &r, &x);
        assert_eq!(a.orden.calculo.factores.len(), 1, "hasta el último instante");
        a.avanzar_orden(dia, &r, &x);
        assert!(a.orden.calculo.factores.is_empty(), "a las 24 h ya no cuenta");
    }
}

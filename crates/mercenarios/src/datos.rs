//! Las cifras de los contratos. Fuente única: los bloques `MERCENARIOS_CONTRATO`, `TRABAJOS_MERCENARIOS`, `MEDALLAS_MERCENARIOS`, `MANDO_SEQUITO` y `LEALTAD_SEQUITO` de
//! `Docs/Mechanics/Mercenarios_Por_Contrato.md`, incrustados en el binario. El oro y las distancias pasan a milésimas; las horas, a milisegundos de mundo; los porcentajes
//! se quedan en enteros. Un id que no casa con su enum, o rangos y plazos fuera de orden, hacen fallar la carga.

use crate::tipos::{ClaseObjetivo, Medalla, TipoOrden, Trabajo};
use asentamiento::datos::{bloque_de, mil, texto_de_parametros_de};
use base::{Instante, Mil, MS_POR_MINUTO};
use militar::catalogo::Tropa;
use serde_json::Value;
use std::collections::BTreeMap;

pub const DOC: &str = include_str!("../../../Docs/Mechanics/Mercenarios_Por_Contrato.md");

const MS_POR_HORA: Instante = 60 * MS_POR_MINUTO;

/// Los bloques de parámetros del documento, para la identidad de las reglas.
pub fn texto_de_parametros() -> String {
    texto_de_parametros_de(DOC)
}

/// Un plazo de contrato temporal (§5): sus días, su tarifa sobre el valor del mercenario y el renombre de terminarlo sin despido (§8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plazo {
    pub dias: u8,
    pub tarifa_pct: u32,
    pub renombre: u32,
}

/// Un rango (§8.3), en orden: el índice + 1 es su número.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rango {
    /// Su id (`a_sueldo`, `lanza`...), el que lleva el contrato 05.
    pub id: String,
    /// Renombre con el que se alcanza.
    pub renombre: u32,
    /// Escalón máximo de su licencia, la que limita el premio de rango (0: sin licencia).
    pub escalon: u8,
    /// Multiplicador de su tarifa.
    pub tarifa_pct: u32,
}

/// El renombre de cumplir un `atacar`, por clase de objetivo (§8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenombreAtaque {
    pub bandidos_por_nivel: u32,
    pub ejercito: u32,
    pub caravana: u32,
    pub pueblo: u32,
    pub avanzada: u32,
    pub plaza: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReglasRenombre {
    pub atacar: RenombreAtaque,
    pub defensa_ganada: u32,
    pub escolta_llegada: u32,
    /// Por grado nuevo de una medalla: bronce, plata y oro.
    pub grado_medalla: [u32; 3],
}

/// La XP de Mando de cada actividad (§8.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct XpMando {
    pub batalla: u32,
    pub victoria_batalla: u32,
    pub asedio: u32,
    pub victoria_asedio: u32,
    pub defensa: u32,
    pub escolta: u32,
    pub bandidos: u32,
    pub victoria_bandidos: u32,
}

/// La carrera de Mando del comandante (§8.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasMando {
    /// (nivel desde el que rige, plazas del Séquito), en orden creciente: el primero es el nivel 1 y el último, el tope.
    pub plazas: Vec<(u8, u8)>,
    /// Lo que cuesta pasar del nivel 1 al 2.
    pub coste_base: u32,
    /// Lo que sube ese coste por cada nivel más.
    pub coste_por_nivel: u32,
    pub xp: XpMando,
}

/// La lealtad de cada pareja de comandante y mercenario (§8.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasLealtad {
    /// Cuánto antes del vencimiento del contrato personal se avisa al comandante (ms), de más a menos.
    pub avisos: Vec<Instante>,
    pub tope: u8,
    pub dia_de_servicio: u8,
    pub victoria: u8,
    pub victorias_por_dia: u8,
    pub renovacion: u8,
    pub renovaciones_por_dia: u8,
    pub despido_anticipado: u8,
    /// Lo que se queda retenido un mercenario al vencer su contrato personal, de la lealtad mínima a la máxima (ms): `retencionHoras.minima` y `retencionHoras.maxima`.
    pub retencion: (Instante, Instante),
    /// (lealtad desde la que rige, descuento en %), en orden creciente: el primero es la lealtad 0.
    pub tramos: Vec<(u8, u8)>,
}

/// Cuántos mercenarios del motor nacen y cómo se llaman (`aparicion`, diseño «mercenarios al motor» paso 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasAparicion {
    /// Ofrecidos que ha de tener cada campamento: si baja, nace uno hasta volver a él.
    pub minimo: u32,
    /// Ofrecidos que admite un campamento: si pasa, se retira el menos apto.
    pub maximo: u32,
    /// Los que nacen de más en el campamento donde nace cada jugador humano.
    pub por_humano: u32,
    /// Cada cuánto reintenta volver a su campamento el mercenario cuyo viaje se frustró (ms).
    pub reintento_vuelta: Instante,
    /// De donde salen los nombres de quien nace.
    pub nombres: Vec<String>,
}

/// Una orden que admite un trabajo después de la inicial (§6.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admite {
    Guardar,
    /// `guardar` del objetivo del contrato.
    GuardarObjetivo,
    IrA,
    Atacar,
    /// `atacar` de lo que esté a ≤ `radioDefensa` del objetivo del contrato (de una plaza, el núcleo lo mide desde el borde de su zona: 2026-11-23).
    AtacarEnRadio,
    Unirse,
}

impl Admite {
    fn desde_id(s: &str) -> Option<Self> {
        Some(match s {
            "guardar" => Admite::Guardar,
            "guardar_objetivo" => Admite::GuardarObjetivo,
            "ir_a" => Admite::IrA,
            "atacar" => Admite::Atacar,
            "atacar_en_radio" => Admite::AtacarEnRadio,
            "unirse" => Admite::Unirse,
            _ => return None,
        })
    }
}

/// Una fila de `TRABAJOS_MERCENARIOS` (§4, §6.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilaTrabajo {
    pub trabajo: Trabajo,
    pub objetivos: Vec<ClaseObjetivo>,
    pub inicial: TipoOrden,
    pub admite: Vec<Admite>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datos {
    /// En orden de días creciente.
    pub plazos: Vec<Plazo>,
    pub permanente_pct: u32,
    /// Los días del plazo cuya tarifa se paga una vez al juramentar (`juramento.dias`: no es un plazo de la tabla, no se contrata ni se prorroga) y su porcentaje del valor del mercenario (`juramento.tarifaPct`).
    pub juramento_dias: u8,
    pub juramento_pct: u32,
    /// Las monedas que paga el comandante por cada soldado que repone a una escuadra propia de un mercenario de su Séquito, por escalón de la tropa, del 1 al 5 (`reposicion.monedasPorSoldado`, §3.6).
    pub reposicion_por_soldado: [u32; 5],
    /// La parte de la tarifa que se cobra en oro (`factorOroPct`, tanda 69: un cuarto).
    pub factor_oro_pct: u32,
    /// Cuántas monedas del héroe vale un oro, para la tarifa en monedas (`monedasPorOro`, tanda 69).
    pub monedas_por_oro: u32,
    /// Oro por nivel del héroe en el valor del mercenario (milésimas).
    pub oro_por_nivel: Mil,
    /// Unidades de mapa en milésimas.
    pub radio_defensa: Mil,
    /// Plazo de `ir_a` y `atacar` (ms).
    pub plazo_orden: Instante,
    /// Cada cuánto reintenta cumplir su orden el mercenario del motor cuando un paso no se pudo dar o su objetivo se mueve (ms).
    pub reintento_conducta: Instante,
    /// Tras un despido, hasta cuándo no se recontrata en la misma Facción (ms).
    pub espera_recontrato: Instante,
    /// Cuánto tiempo se puede valorar un contrato acabado (ms).
    pub valoracion: Instante,
    /// Cuánto dura una propuesta de cesión sin contestar (ms).
    pub plazo_cesion: Instante,
    pub renombre: ReglasRenombre,
    pub buena_pct: u32,
    pub mala_pct: u32,
    /// En orden de renombre creciente, el primero con 0.
    pub rangos: Vec<Rango>,
    pub leva_propia: Vec<Tropa>,
    /// El nivel del héroe desde el que su equipo propio puede ser del tier II, III, IV y V (`equipoPropio.nivelesDeTier`): por debajo del primero, tier I.
    pub niveles_de_tier: Vec<u32>,
    /// Cuánto tarda en decidirse la pieza que se elige al completar un contrato: pasado el plazo se pone sola la del peor hueco (`equipoPropio.eleccionHoras`, ms).
    pub eleccion_pieza: Instante,
    /// Cuántas piezas, de huecos distintos, se ofrecen al elegir (`equipoPropio.eleccionPiezas`).
    pub eleccion_piezas: usize,
    /// Cómo se reparten solos los puntos de atributo de un mercenario, por id de la clase de su arma: el peso de cada atributo, en el orden fuerza, destreza, armadura, vitalidad (`repartoAtributos`).
    pub reparto_atributos: BTreeMap<String, [u32; 4]>,
    pub aparicion: ReglasAparicion,
    /// Cada cuánto reintenta seguir a su comandante el mercenario «Contigo» que no pudo (`contigo.reintentoMinutos`, ms).
    pub reintento_contigo: Instante,
    /// Una fila por trabajo, en el orden de [`Trabajo::TODOS`].
    pub trabajos: Vec<FilaTrabajo>,
    /// Umbrales de bronce, plata y oro, en el orden de [`Medalla::TODAS`].
    pub medallas: Vec<[u32; 3]>,
    pub mando: ReglasMando,
    pub lealtad: ReglasLealtad,
}

fn campo<'a>(v: &'a Value, ruta: &str) -> Result<&'a Value, String> {
    ruta.split('.').try_fold(v, |v, k| v.get(k)).ok_or_else(|| format!("falta «{ruta}»"))
}

fn entero(v: &Value, ruta: &str) -> Result<u32, String> {
    campo(v, ruta)?.as_u64().and_then(|x| u32::try_from(x).ok()).ok_or_else(|| format!("«{ruta}» no es un entero"))
}

fn texto<'a>(v: &'a Value, ruta: &str) -> Result<&'a str, String> {
    campo(v, ruta)?.as_str().ok_or_else(|| format!("«{ruta}» no es un texto"))
}

fn lista<'a>(v: &'a Value, ruta: &str) -> Result<&'a Vec<Value>, String> {
    campo(v, ruta)?.as_array().ok_or_else(|| format!("«{ruta}» no es una lista"))
}

fn cifras<const N: usize>(v: &Value, ruta: &str) -> Result<[u32; N], String> {
    let l = lista(v, ruta)?;
    let n: Vec<u32> = l.iter().map(|x| x.as_u64().and_then(|x| u32::try_from(x).ok()).ok_or_else(|| format!("«{ruta}» lleva algo que no es un entero"))).collect::<Result<_, _>>()?;
    n.try_into().map_err(|_| format!("«{ruta}» no tiene {N} cifras"))
}

fn creciente(n: &[u32]) -> bool {
    n.windows(2).all(|w| w[0] < w[1])
}

impl Datos {
    /// Las cifras del documento incrustado. Un documento mal formado es un fallo de compilación de las reglas: entra en pánico.
    pub fn cargar() -> Self {
        Self::desde(DOC).unwrap_or_else(|e| panic!("parámetros de mercenarios: {e}"))
    }

    pub fn desde(doc: &str) -> Result<Self, String> {
        let c = bloque_de(doc, "MERCENARIOS_CONTRATO")?;
        let plazos = lista(&c, "plazos")?
            .iter()
            .map(|p| Ok(Plazo { dias: u8::try_from(entero(p, "dias")?).map_err(|_| "plazo de más de 255 días")?, tarifa_pct: entero(p, "tarifaPct")?, renombre: entero(p, "renombre")? }))
            .collect::<Result<Vec<_>, String>>()?;
        if plazos.is_empty() || !creciente(&plazos.iter().map(|p| u32::from(p.dias)).collect::<Vec<_>>()) {
            return Err("los plazos han de ir en orden de días creciente".into());
        }
        let rangos = lista(&c, "rangos")?
            .iter()
            .map(|r| {
                let escalon = u8::try_from(entero(r, "escalon")?).map_err(|_| "escalón fuera de rango")?;
                Ok(Rango { id: texto(r, "id")?.to_owned(), renombre: entero(r, "renombre")?, escalon, tarifa_pct: entero(r, "tarifaPct")? })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if rangos.first().is_none_or(|r| r.renombre != 0) || !creciente(&rangos.iter().map(|r| r.renombre).collect::<Vec<_>>()) {
            return Err("los rangos han de ir en orden de renombre creciente, el primero con 0".into());
        }
        let leva_propia = lista(&c, "levaPropia")?
            .iter()
            .map(|t| t.as_str().and_then(Tropa::desde_nombre).ok_or_else(|| format!("levaPropia: «{t}» no es una tropa")))
            .collect::<Result<Vec<_>, String>>()?;
        let niveles_de_tier = lista(&c, "equipoPropio.nivelesDeTier")?
            .iter()
            .map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| "equipoPropio.nivelesDeTier lleva algo que no es un entero".to_owned()))
            .collect::<Result<Vec<_>, String>>()?;
        if !creciente(&niveles_de_tier) {
            return Err("equipoPropio.nivelesDeTier ha de ir en orden creciente".into());
        }
        let ataque = |k: &str| entero(&c, &format!("renombre.atacar.{k}"));
        let renombre = ReglasRenombre {
            atacar: RenombreAtaque {
                bandidos_por_nivel: ataque("bandidosPorNivel")?,
                ejercito: ataque("ejercito")?,
                caravana: ataque("caravana")?,
                pueblo: ataque("pueblo")?,
                avanzada: ataque("avanzada")?,
                plaza: ataque("plaza")?,
            },
            defensa_ganada: entero(&c, "renombre.defensaGanada")?,
            escolta_llegada: entero(&c, "renombre.escoltaLlegada")?,
            grado_medalla: cifras(&c, "renombre.gradoMedalla")?,
        };
        let juramento_dias = entero(&c, "juramento.dias")?;
        if plazos.iter().any(|p| u32::from(p.dias) == juramento_dias) {
            return Err("el plazo del juramento no puede ser uno de los de la tabla".into());
        }
        let horas = |k: &str| entero(&c, k).map(|h| Instante::from(h) * MS_POR_HORA);
        Ok(Datos {
            plazos,
            permanente_pct: entero(&c, "permanentePct")?,
            juramento_dias: u8::try_from(juramento_dias).map_err(|_| "juramento de más de 255 días")?,
            juramento_pct: entero(&c, "juramento.tarifaPct")?,
            reposicion_por_soldado: cifras(&c, "reposicion.monedasPorSoldado")?,
            factor_oro_pct: entero(&c, "factorOroPct")?,
            monedas_por_oro: entero(&c, "monedasPorOro")?,
            oro_por_nivel: mil(f64::from(entero(&c, "oroPorNivelHeroe")?)),
            radio_defensa: mil(f64::from(entero(&c, "radioDefensa")?)),
            plazo_orden: horas("plazoOrdenHoras")?,
            reintento_conducta: Instante::from(entero(&c, "reintentoConductaMinutos")?) * MS_POR_MINUTO,
            espera_recontrato: horas("esperaRecontratoHoras")?,
            valoracion: horas("valoracionHoras")?,
            plazo_cesion: horas("plazoCesionHoras")?,
            renombre,
            buena_pct: entero(&c, "valoracion.buenaPct")?,
            mala_pct: entero(&c, "valoracion.malaPct")?,
            rangos,
            leva_propia,
            niveles_de_tier,
            eleccion_pieza: horas("equipoPropio.eleccionHoras")?,
            eleccion_piezas: entero(&c, "equipoPropio.eleccionPiezas")? as usize,
            reparto_atributos: reparto_atributos(&c)?,
            aparicion: aparicion(&c)?,
            reintento_contigo: Instante::from(entero(&c, "contigo.reintentoMinutos")?) * MS_POR_MINUTO,
            trabajos: trabajos(&bloque_de(doc, "TRABAJOS_MERCENARIOS")?)?,
            medallas: medallas(&bloque_de(doc, "MEDALLAS_MERCENARIOS")?)?,
            mando: mando(&bloque_de(doc, "MANDO_SEQUITO")?)?,
            lealtad: lealtad(&bloque_de(doc, "LEALTAD_SEQUITO")?)?,
        })
    }

    /// La fila de un trabajo.
    pub fn trabajo(&self, t: Trabajo) -> &FilaTrabajo {
        &self.trabajos[t as usize]
    }

    /// El plazo temporal de esos días, si existe.
    pub fn plazo(&self, dias: u8) -> Option<&Plazo> {
        self.plazos.iter().find(|p| p.dias == dias)
    }

    /// El tier más alto que su equipo propio puede tener a ese nivel del héroe (Mercenarios_Por_Contrato §3.7): I por debajo del primer umbral de `equipoPropio.nivelesDeTier`, y uno más por cada umbral alcanzado.
    pub fn tier_de_nivel(&self, nivel: u32) -> u8 {
        1 + u8::try_from(self.niveles_de_tier.iter().filter(|&&n| nivel >= n).count()).expect("pocos umbrales")
    }

    /// Los umbrales de bronce, plata y oro de una medalla.
    pub fn umbrales(&self, m: Medalla) -> [u32; 3] {
        self.medallas[m as usize]
    }
}

/// El reparto de atributos por clase: cada una pesa algún atributo (si no, no habría a dónde mandar un punto).
fn reparto_atributos(c: &Value) -> Result<BTreeMap<String, [u32; 4]>, String> {
    let clases = campo(c, "repartoAtributos")?.as_object().ok_or("«repartoAtributos» no es un objeto")?;
    clases
        .iter()
        .map(|(clase, v)| {
            let peso = |k: &str| entero(v, k);
            let pesos = [peso("fuerza")?, peso("destreza")?, peso("armadura")?, peso("vitalidad")?];
            if pesos.iter().all(|&p| p == 0) {
                return Err(format!("repartoAtributos.{clase}: algún atributo ha de pesar"));
            }
            Ok((clase.clone(), pesos))
        })
        .collect()
}

/// La aparición: el máximo no baja del mínimo ni es cero, y hay con qué nombrar a quien nace.
fn aparicion(c: &Value) -> Result<ReglasAparicion, String> {
    let nombres = lista(c, "aparicion.nombres")?.iter().map(|n| n.as_str().map(str::to_owned).ok_or("aparicion.nombres: un nombre no es un texto")).collect::<Result<Vec<_>, _>>()?;
    let (minimo, maximo) = (entero(c, "aparicion.minimoPorCampamento")?, entero(c, "aparicion.maximoPorCampamento")?);
    if nombres.is_empty() || maximo == 0 || minimo > maximo {
        return Err("aparicion: hace falta algún nombre y un máximo que no baje del mínimo".into());
    }
    Ok(ReglasAparicion { minimo, maximo, por_humano: entero(c, "aparicion.porJugadorHumano")?, reintento_vuelta: Instante::from(entero(c, "aparicion.reintentoVueltaMinutos")?) * MS_POR_MINUTO, nombres })
}

/// Una fila por trabajo, en el orden del enum: un id desconocido, uno repetido o uno que falta hacen fallar la carga.
fn trabajos(v: &Value) -> Result<Vec<FilaTrabajo>, String> {
    let filas = v.as_array().ok_or("TRABAJOS_MERCENARIOS no es una lista")?;
    Trabajo::TODOS
        .iter()
        .map(|&t| {
            let mut de_t = filas.iter().filter(|f| f.get("id").and_then(Value::as_str) == Some(t.id()));
            let f = de_t.next().ok_or_else(|| format!("falta el trabajo «{}»", t.id()))?;
            if de_t.next().is_some() {
                return Err(format!("el trabajo «{}» está dos veces", t.id()));
            }
            let objetivos = lista(f, "objetivos")?
                .iter()
                .map(|o| o.as_str().and_then(ClaseObjetivo::desde_id).ok_or_else(|| format!("{}: «{o}» no es una clase de objetivo", t.id())))
                .collect::<Result<_, String>>()?;
            let inicial = TipoOrden::desde_id(texto(f, "inicial")?).ok_or_else(|| format!("{}: orden inicial desconocida", t.id()))?;
            let admite = lista(f, "admite")?
                .iter()
                .map(|a| a.as_str().and_then(Admite::desde_id).ok_or_else(|| format!("{}: «{a}» no es una orden admitida", t.id())))
                .collect::<Result<_, String>>()?;
            Ok(FilaTrabajo { trabajo: t, objetivos, inicial, admite })
        })
        .collect::<Result<Vec<_>, String>>()
        .and_then(|v| match filas.iter().filter_map(|f| f.get("id").and_then(Value::as_str)).find(|id| Trabajo::TODOS.iter().all(|t| t.id() != *id)) {
            Some(id) => Err(format!("«{id}» no es un trabajo")),
            None => Ok(v),
        })
}

/// El Mando: los niveles que abren plaza han de empezar en el 1 y crecer, y las plazas, crecer también.
fn mando(v: &Value) -> Result<ReglasMando, String> {
    let plazas = lista(v, "plazas")?
        .iter()
        .map(|p| Ok((u8::try_from(entero(p, "nivel")?).map_err(|_| "nivel de Mando fuera de rango")?, u8::try_from(entero(p, "plazas")?).map_err(|_| "plazas de Séquito fuera de rango")?)))
        .collect::<Result<Vec<_>, String>>()?;
    if plazas.first().is_none_or(|p| p.0 != 1 || p.1 == 0) || !creciente(&plazas.iter().map(|p| u32::from(p.0)).collect::<Vec<_>>()) || !creciente(&plazas.iter().map(|p| u32::from(p.1)).collect::<Vec<_>>()) {
        return Err("las plazas del Mando han de empezar en el nivel 1 con alguna plaza y crecer con el nivel".into());
    }
    let xp = |k: &str| entero(v, &format!("xp.{k}"));
    Ok(ReglasMando {
        plazas,
        coste_base: entero(v, "costeBase")?,
        coste_por_nivel: entero(v, "costePorNivel")?,
        xp: XpMando {
            batalla: xp("batalla")?,
            victoria_batalla: xp("victoriaBatalla")?,
            asedio: xp("asedio")?,
            victoria_asedio: xp("victoriaAsedio")?,
            defensa: xp("defensa")?,
            escolta: xp("escolta")?,
            bandidos: xp("bandidos")?,
            victoria_bandidos: xp("victoriaBandidos")?,
        },
    })
}

/// La lealtad: los avisos de más a menos horas y los tramos desde la lealtad 0, crecientes y sin pasar del tope; un descuento nunca pasa del 100 %.
fn lealtad(v: &Value) -> Result<ReglasLealtad, String> {
    let byte = |k: &str| u8::try_from(entero(v, k)?).map_err(|_| format!("«{k}» pasa de 255"));
    let avisos = lista(v, "avisosHoras")?
        .iter()
        .map(|h| h.as_u64().filter(|&h| h > 0).map(|h| h as Instante * MS_POR_HORA).ok_or("avisosHoras: una cifra no es un entero positivo"))
        .collect::<Result<Vec<_>, _>>()?;
    if avisos.windows(2).any(|w| w[0] <= w[1]) {
        return Err("los avisos han de ir de más a menos horas".into());
    }
    let tope = byte("tope")?;
    let tramos = lista(v, "tramos")?
        .iter()
        .map(|t| Ok((u8::try_from(entero(t, "desde")?).map_err(|_| "tramo de lealtad fuera de rango")?, u8::try_from(entero(t, "descuentoPct")?).map_err(|_| "descuento fuera de rango")?)))
        .collect::<Result<Vec<_>, String>>()?;
    if tramos.first().is_none_or(|t| t.0 != 0) || !creciente(&tramos.iter().map(|t| u32::from(t.0)).collect::<Vec<_>>()) || tramos.last().is_some_and(|t| t.0 > tope) || tramos.iter().any(|t| t.1 > 100) {
        return Err("los tramos de lealtad han de empezar en 0, crecer sin pasar del tope y descontar como mucho el 100 %".into());
    }
    let (minima, maxima) = (entero(v, "retencionHoras.minima")?, entero(v, "retencionHoras.maxima")?);
    if minima > maxima || tope == 0 {
        return Err("la retención ha de ir de la mínima a la máxima, y la lealtad ha de tener tope".into());
    }
    Ok(ReglasLealtad {
        avisos,
        tope,
        dia_de_servicio: byte("diaDeServicio")?,
        victoria: byte("victoria")?,
        victorias_por_dia: byte("victoriasPorDia")?,
        renovacion: byte("renovacion")?,
        renovaciones_por_dia: byte("renovacionesPorDia")?,
        despido_anticipado: byte("despidoAnticipado")?,
        retencion: (Instante::from(minima) * MS_POR_HORA, Instante::from(maxima) * MS_POR_HORA),
        tramos,
    })
}

/// Los umbrales de cada medalla, en el orden del enum, crecientes; las mismas reglas de ids que los trabajos.
fn medallas(v: &Value) -> Result<Vec<[u32; 3]>, String> {
    let filas = v.as_array().ok_or("MEDALLAS_MERCENARIOS no es una lista")?;
    if let Some(id) = filas.iter().filter_map(|f| f.get("id").and_then(Value::as_str)).find(|id| Medalla::TODAS.iter().all(|m| m.id() != *id)) {
        return Err(format!("«{id}» no es una medalla"));
    }
    Medalla::TODAS
        .iter()
        .map(|&m| {
            let mut de_m = filas.iter().filter(|f| f.get("id").and_then(Value::as_str) == Some(m.id()));
            let f = de_m.next().ok_or_else(|| format!("falta la medalla «{}»", m.id()))?;
            if de_m.next().is_some() {
                return Err(format!("la medalla «{}» está dos veces", m.id()));
            }
            let u = cifras(f, "umbrales")?;
            if !creciente(&u) || u[0] == 0 {
                return Err(format!("los umbrales de «{}» han de ser positivos y crecientes", m.id()));
            }
            Ok(u)
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_tres_bloques_del_documento_se_leen_con_sus_cifras() {
        let d = Datos::cargar();
        assert_eq!(d.plazos.iter().map(|p| p.dias).collect::<Vec<_>>(), [1, 3, 7]);
        assert_eq!(d.plazo(3).map(|p| (p.tarifa_pct, p.renombre)), Some((35, 25)));
        assert_eq!(d.plazo(2), None);
        assert_eq!(d.permanente_pct, 500);
        assert_eq!(d.reposicion_por_soldado, [3, 7, 12, 20, 30]);
        assert_eq!((d.factor_oro_pct, d.monedas_por_oro), (25, 100), "un cuarto del oro, o 100 monedas por oro (tanda 69)");
        assert_eq!(d.oro_por_nivel, 20_000);
        assert_eq!(d.radio_defensa, 20_000);
        assert_eq!(d.plazo_orden, 24 * MS_POR_HORA);
        assert_eq!(d.reintento_conducta, 10 * MS_POR_MINUTO);
        assert_eq!(d.plazo_cesion, 48 * MS_POR_HORA);
        assert_eq!(d.rangos.len(), 5);
        assert_eq!((d.rangos[2].id.as_str(), d.rangos[2].renombre, d.rangos[2].escalon, d.rangos[2].tarifa_pct), ("capitan", 300, 3, 150));
        assert_eq!(d.leva_propia, [Tropa::MiliciaLanceros, Tropa::Granjeros, Tropa::Mineros, Tropa::Lenadores]);
        assert_eq!(d.niveles_de_tier, [10, 20, 30, 40], "tier II desde el 10, III desde el 20, IV desde el 30 y V desde el 40");
        assert_eq!([1, 9, 10, 19, 20, 30, 39, 40, 99].map(|n| d.tier_de_nivel(n)), [1, 1, 2, 2, 3, 4, 4, 5, 5]);
        let a = &d.aparicion;
        assert_eq!((a.minimo, a.maximo, a.por_humano, a.reintento_vuelta), (3, 100, 1, 30 * MS_POR_MINUTO));
        assert!(a.nombres.len() > 3);
        assert_eq!(d.reintento_contigo, 10 * MS_POR_MINUTO);
        assert_eq!(d.renombre.atacar.plaza, 30);
        assert_eq!(d.renombre.grado_medalla, [10, 30, 80]);
        assert_eq!(d.umbrales(Medalla::Leal), [7, 30, 90]);
        let defender = d.trabajo(Trabajo::Defender);
        assert_eq!(defender.objetivos, [ClaseObjetivo::Plaza, ClaseObjetivo::Pueblo, ClaseObjetivo::Avanzada]);
        assert_eq!((defender.inicial, defender.admite.clone()), (TipoOrden::Guardar, vec![Admite::GuardarObjetivo, Admite::IrA, Admite::AtacarEnRadio]));
        assert_eq!(d.trabajo(Trabajo::Permanente).objetivos, [ClaseObjetivo::Faccion]);
        let personal = d.trabajo(Trabajo::ServicioPersonal);
        assert_eq!((personal.objetivos.clone(), personal.inicial, personal.admite.clone()), (vec![ClaseObjetivo::Heroe], TipoOrden::Unirse, vec![Admite::Guardar, Admite::IrA, Admite::Unirse]), "sin atacar");
        assert!(Trabajo::TODOS.iter().all(|&t| d.trabajo(t).trabajo == t));
    }

    /// El documento con una línea cambiada.
    fn con(de: &str, a: &str) -> String {
        assert!(DOC.contains(de), "el documento contiene «{de}»");
        DOC.replacen(de, a, 1)
    }

    #[test]
    fn un_id_que_no_casa_con_su_enum_hace_fallar_la_carga() {
        assert!(Datos::desde(&con("\"id\": \"escoltar\"", "\"id\": \"escoltar_lejos\"")).unwrap_err().contains("escoltar"));
        assert!(Datos::desde(&con("\"id\": \"leal\"", "\"id\": \"fiel\"")).unwrap_err().contains("fiel"));
        assert!(Datos::desde(&con("\"objetivos\": [\"caravana\"]", "\"objetivos\": [\"carro\"]")).unwrap_err().contains("carro"));
        assert!(Datos::desde(&con("\"guardar_objetivo\", \"ir_a\"]", "\"guardar_objetivo\", \"volar\"]")).unwrap_err().contains("volar"));
        assert!(Datos::desde(&con("\"lenadores\"]", "\"talladores\"]")).unwrap_err().contains("talladores"));
    }

    #[test]
    fn rangos_plazos_y_umbrales_han_de_ir_en_orden_creciente() {
        assert!(Datos::desde(&con("\"renombre\": 300", "\"renombre\": 50")).is_err());
        assert!(Datos::desde(&con("\"id\": \"a_sueldo\", \"renombre\": 0", "\"id\": \"a_sueldo\", \"renombre\": 5")).is_err());
        assert!(Datos::desde(&con("{ \"dias\": 3,", "{ \"dias\": 1,")).is_err());
        assert!(Datos::desde(&con("[7, 30, 90]", "[7, 3, 90]")).is_err());
    }

    #[test]
    fn la_aparicion_pide_nombres_y_un_maximo_que_no_baje_del_minimo() {
        assert!(Datos::desde(&con("\"maximoPorCampamento\": 100", "\"maximoPorCampamento\": 2")).is_err());
        assert!(Datos::desde(&con("\"nombres\": [\"Arkan\",", "\"nombres\": [],\"x\": [\"Arkan\",")).is_err());
    }
}

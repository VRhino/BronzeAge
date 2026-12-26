use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::codec_batallas;
use crate::codec_cercos;
use crate::codec_ciudad;
use crate::codec_columna;
use crate::codec_combate;
use crate::codec_comercio;
use crate::codec_economia;
use crate::codec_militar;
use crate::codec_politica;
use crate::codec_tecnologia;
use crate::economia::StockNodo;
use crate::memoria::{self, Memoria};
use crate::estado_batallas::EstadoBatallas;
use crate::estado_cercos::EstadoCercos;
use crate::estado_combate::EstadoCombate;
use crate::estado_comercio::EstadoComercio;
use crate::estado_fundacion::{self, EstadoFundacion};
use crate::estado_militar::{EstadoMilitar, Relacion, Trato};
use politica::puerta::Puerta;
use politica::Cargos;
use politica::relaciones::TipoRelacion;
use crate::proyeccion::ambito::Ambito;
use crate::urbanismo::{Urbanismo, Urbe};
use base::{Instante, Mil, Plan, Punto, Rng};
use cola::{Clave, Cola, Evento, Generaciones};
use militar::columna::Columna;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, OnceLock};

pub const PRIO_SALIDA: u8 = 1;
pub const PRIO_BATALLA: u8 = 1;
pub const PRIO_BANDIDOS: u8 = 7;
pub const PRIO_UMBRAL: u8 = 3;
pub const PRIO_COMERCIO: u8 = 6;
pub const PRIO_LLEGADA: u8 = 8;
pub const PRIO_REPUTACION: u8 = 9;
pub const PRIO_FIN_DE_OBRAS: u8 = 1;
pub const PRIO_ASENTAMIENTO: u8 = 2;

pub const PRIO_TITULOS: u8 = 10;

pub fn entidad_titulos() -> u64 {
    17 * crate::estado_comercio::ETIQUETA
}

pub(crate) fn adopta(r: &tecnologia::Reglas, adoptadas: tecnologia::Conjunto, id: &str) -> bool {
    adoptadas.iter().any(|t| r.def(t).id == id)
}

pub const PRIO_PRECIOS: u8 = 10;

pub fn entidad_precios() -> u64 {
    22 * crate::estado_comercio::ETIQUETA
}

pub const DIA: Instante = 24 * 60 * 60 * 1_000;

pub const PRIO_ENCARGO: u8 = 10;

pub fn entidad_encargo(id: u64) -> u64 {
    (44 * crate::estado_comercio::ETIQUETA) | id
}

pub fn entidad_encargo_automatico(plaza: u64) -> u64 {
    (45 * crate::estado_comercio::ETIQUETA) | plaza
}

pub fn entidad_participacion() -> u64 {
    46 * crate::estado_comercio::ETIQUETA
}

pub const PRIO_ERA: u8 = 10;

pub fn entidad_era() -> u64 {
    18 * crate::estado_comercio::ETIQUETA
}

pub const PRIO_TECNOLOGIA: u8 = 10;

pub fn entidad_tecnologia(t: tecnologia::TecId) -> u64 {
    (19 * crate::estado_comercio::ETIQUETA) | u64::from(t)
}

pub const PRIO_AEDAS: u8 = 10;

pub fn entidad_aeda(n: u32) -> u64 {
    (20 * crate::estado_comercio::ETIQUETA) | u64::from(n)
}

pub const PRIO_RESIDENTES: u8 = 10;

pub fn entidad_residentes(plaza: u64) -> u64 {
    (21 * crate::estado_comercio::ETIQUETA) | plaza
}

pub const PRIO_CONTRATO: u8 = 9;

pub fn entidad_contrato(mercenario: u64) -> u64 {
    (24 * crate::estado_comercio::ETIQUETA) | mercenario
}

macro_rules! formato {
    () => {
        "BAN103"
    };
}

pub const FORMATO: &str = formato!();
const MAGIA: &[u8] = FORMATO.as_bytes();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub viveres_bajos_pct: u32,
    pub limite_idempotencia: usize,
    pub batallas_en_unity: bool,
    pub territorio: ReglasTerritorio,
    pub economia: ReglasEconomia,
}

fn limite_idempotencia_del_documento() -> usize {
    static LIMITE: OnceLock<usize> = OnceLock::new();
    *LIMITE.get_or_init(|| {
        let infra = asentamiento::datos::bloque_de(include_str!("../../../Docs/Mechanics/Reloj_Y_Eventos.md"), "INFRA").unwrap_or_else(|e| panic!("{e}"));
        infra["limiteIdempotenciaPorCuenta"].as_u64().expect("INFRA.limiteIdempotenciaPorCuenta") as usize
    })
}

impl Default for Reglas {
    fn default() -> Self {
        Self { viveres_bajos_pct: 25, limite_idempotencia: limite_idempotencia_del_documento(), batallas_en_unity: false, territorio: ReglasTerritorio::default(), economia: ReglasEconomia::default() }
    }
}

// shortcut: solo las partidas de los núcleos 0.145.0 y 0.146.0 sobreviven al cambio de las formaciones y al de los sigilos, quitarlo al subir `MAGIA`.
const HUELLAS_ANTERIORES: [&str; 2] = ["04bad5956abeb685e5434f53580bc3cd3e0cd9a364557319e3f8499944d9c7c6", "4e2f0ca38b074656447fe9153a92f766e215a8344a7444e210fdfc37c9675b22"];

#[derive(Clone, Debug)]
pub struct ReglasEconomia {
    pub datos: Arc<asentamiento::Reglas>,
    pub urbanismo: Arc<Urbanismo>,
    pub comercio: Arc<comercio::Reglas>,
    pub militar: Arc<militar::Reglas>,
    pub combate: Arc<combate::Reglas>,
    pub politica: Arc<politica::Reglas>,
    pub tecnologia: Arc<tecnologia::Reglas>,
    pub misiones: Arc<crate::misiones::Reglas>,
    pub participacion: Arc<crate::participacion::Reglas>,
    pub grupos: Arc<crate::grupos::Reglas>,
    pub encargos: Arc<crate::estado_encargos::Reglas>,
    pub contratos: Arc<mercenarios::Datos>,
    pub social: Arc<crate::social::Reglas>,
    huella: String,
}

impl ReglasEconomia {
    pub fn cargar() -> Self {
        let bloques = asentamiento::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::urbanismo::DOC_TRAZADO)
            + &comercio::datos::texto_de_parametros()
            + &militar::datos::texto_de_parametros()
            + &combate::datos::texto_de_parametros()
            + &politica::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::misiones::DOC_MISIONES)
            + &asentamiento::datos::texto_de_parametros_de(crate::participacion::DOC_PARTICIPACION)
            + &mercenarios::datos::texto_de_parametros()
            + &asentamiento::datos::texto_de_parametros_de(crate::grupos::DOC_GRUPOS)
            + &asentamiento::datos::texto_de_parametros_de(crate::social::DOC_SOCIAL);
        let huella = crate::hex(&Sha256::digest(bloques).into());
        let datos = asentamiento::Reglas::cargar();
        let urbanismo = Arc::new(Urbanismo::cargar(&datos));
        let militar = militar::Reglas::cargar();
        let misiones = crate::misiones::Reglas::cargar(&militar);
        Self { datos: Arc::new(datos), urbanismo, comercio: Arc::new(comercio::Reglas::cargar()), militar: Arc::new(militar), combate: Arc::new(combate::Reglas::cargar()), politica: Arc::new(politica::Reglas::cargar()), tecnologia: Arc::new(tecnologia::Reglas::cargar()), misiones: Arc::new(misiones), participacion: Arc::new(crate::participacion::Reglas::cargar()), grupos: Arc::new(crate::grupos::Reglas::cargar()), encargos: Arc::new(crate::estado_encargos::Reglas::cargar()), contratos: Arc::new(mercenarios::Datos::cargar()), social: Arc::new(crate::social::Reglas::cargar()), huella }
    }
    pub fn huella(&self) -> &str {
        &self.huella
    }
}

impl Default for ReglasEconomia {
    fn default() -> Self {
        static REGLAS: OnceLock<ReglasEconomia> = OnceLock::new();
        REGLAS.get_or_init(ReglasEconomia::cargar).clone()
    }
}

impl PartialEq for ReglasEconomia {
    fn eq(&self, o: &Self) -> bool {
        self.huella == o.huella
    }
}
impl Eq for ReglasEconomia {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasTerritorio {
    pub radio_inicial: Mil,
    pub techos: Vec<Mil>,
    pub crecimiento_por_edificio: Mil,
    pub separacion_plazas: Mil,
    pub exclusion_campamento: Mil,
    pub distancia_nodo: Mil,
    pub exponente_coste: u32,
    pub friccion_bosque_centesimas: u32,
    pub friccion_rio_centesimas: u32,
    pub nucleo_ciudad: Mil,
    pub sitio: Mil,
    pub empuje_pueblo: Mil,
    pub empuje_aldea: Mil,
    pub empuje_avanzada: [Mil; 3],
    pub bolsa_maxima: u32,
    pub separacion_ajena: Mil,
}

impl Default for ReglasTerritorio {
    fn default() -> Self {
        let (zona, fundacion) = (asentamiento::datos::bloque("ZONA_INFLUENCIA"), asentamiento::datos::bloque("FUNDACION"));
        let mercenarios = militar::datos::bloque(militar::datos::CAMPAMENTOS, "MERCENARIOS");
        let num = |v: &serde_json::Value, k: &str| v[k].as_f64().unwrap_or_else(|| panic!("falta el número «{k}»"));
        let u = |v: &serde_json::Value, k: &str| asentamiento::datos::mil(num(v, k));
        let mut techos: Vec<(u32, Mil)> = zona["radioMaximoPorNivel"]
            .as_object()
            .expect("radioMaximoPorNivel")
            .iter()
            .map(|(n, r)| (n.parse().expect("nivel"), asentamiento::datos::mil(r.as_f64().expect("radio"))))
            .collect();
        techos.sort();
        assert!(techos.iter().enumerate().all(|(i, &(n, _))| n == i as u32 + 1), "radioMaximoPorNivel va del nivel 1 en adelante, sin huecos");
        let entero = |v: &serde_json::Value, k: &str| u32::try_from(v[k].as_u64().unwrap_or_else(|| panic!("falta el entero «{k}»"))).expect("cabe en u32");
        let centesimas = |k: &str| u32::try_from(u(&zona["terreno"], k) / 10).expect("cabe en u32");
        let empuje = |k: &str| u(&zona["empuje"], k);
        Self {
            radio_inicial: u(&zona, "radioInicial"),
            techos: techos.into_iter().map(|(_, r)| r).collect(),
            crecimiento_por_edificio: u(&zona, "crecimientoPorEdificioCompletado"),
            separacion_plazas: u(&fundacion, "separacionPlazas"),
            exclusion_campamento: u(&mercenarios, "radioExclusionFundar"),
            distancia_nodo: u(&fundacion, "distanciaMinimaANodo"),
            exponente_coste: entero(&zona["terreno"], "exponenteCoste"),
            friccion_bosque_centesimas: centesimas("bosque"),
            friccion_rio_centesimas: centesimas("rio"),
            nucleo_ciudad: u(&zona, "nucleoCiudad"),
            sitio: u(&zona, "sitio"),
            empuje_pueblo: empuje("pueblo"),
            empuje_aldea: empuje("aldea"),
            empuje_avanzada: [empuje("atalaya"), empuje("fuerte"), empuje("ciudadela")],
            bolsa_maxima: entero(&zona, "bolsaMaxima"),
            separacion_ajena: u(&zona, "separacionAjena"),
        }
    }
}

impl ReglasTerritorio {
    pub fn techo(&self, nivel: u32) -> Mil {
        let i = (nivel.max(1) as usize).min(self.techos.len().max(1)) - 1;
        self.techos.get(i).copied().unwrap_or(self.radio_inicial)
    }
}

pub const SIN_BANDERA: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ejercito {
    pub id: u64,
    pub columna: Columna,
    pub posicion: Punto,
    pub plan: Plan,
    pub velocidad_fija: Option<Mil>,
    pub caravanas_adjuntas: Vec<u64>,
    pub persiguiendo: Option<u64>,
    pub en_batalla: bool,
    pub plan_en_pausa: Option<PlanEnPausa>,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEnPausa {
    pub desde: Instante,
    pub velocidad: Mil,
    pub plan: Plan,
}

impl Ejercito {
    pub fn marchando(&self) -> bool {
        !self.plan.vertices.is_empty()
    }
    pub fn posicion_en(&self, t: Instante) -> Punto {
        self.plan.posicion_en(t).unwrap_or(self.posicion)
    }
    pub fn bandera(&self) -> u32 {
        self.columna.faccion.unwrap_or(SIN_BANDERA)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asentamiento {
    pub id: u64,
    pub faccion: u32,
    pub posicion: Punto,
    pub fundado_en: Instante,
    pub radio: Mil,
    pub parcelas: BTreeSet<u32>,
    pub version: u64,
    pub economia: asentamiento::asentamiento::Asentamiento,
    pub urbe: Urbe,
    pub protegida_hasta: Option<Instante>,
    pub conquistada_hasta: Option<Instante>,
    pub ocupada_hasta: Option<Instante>,
    pub puerta: Puerta,
    pub cargos: Cargos,
    pub nombre: String,
    pub capital_de: Option<u32>,
    pub de_la_faccion_desde: Instante,
    pub resto_tributo: i64,
    pub permite_reabastecer_aliados: bool,
    pub almacen_cerrado_a_ciudadanos: bool,
    pub reclutamiento_cerrado_a_ciudadanos: bool,
    pub fundadores: Vec<u64>,
    pub forja: Forja,
    pub estilo: tecnologia::estilo::Estilo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forja {
    pub aliados: AperturaForja,
    pub neutrales: AperturaForja,
    pub enemigos: AperturaForja,
    pub fondo: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AperturaForja {
    pub abierta: bool,
    pub recargo_pct: u32,
}

impl Forja {
    pub fn de_partida(r: &objetos::datos::ReglasForja) -> Self {
        let cerrada = AperturaForja { abierta: false, recargo_pct: r.recargo_inicial_pct };
        Forja { aliados: cerrada, neutrales: cerrada, enemigos: cerrada, fondo: 0 }
    }

    pub(crate) fn de(&self, g: politica::Grupo) -> AperturaForja {
        match g {
            politica::Grupo::Aliados => self.aliados,
            politica::Grupo::Neutrales => self.neutrales,
            politica::Grupo::Enemigos => self.enemigos,
            politica::Grupo::Aedas => unreachable!("la forja no tiene apertura para los Aedas: no son el grupo de un héroe ni se configuran"),
        }
    }

    pub(crate) fn de_mut(&mut self, g: politica::Grupo) -> &mut AperturaForja {
        match g {
            politica::Grupo::Aliados => &mut self.aliados,
            politica::Grupo::Neutrales => &mut self.neutrales,
            politica::Grupo::Enemigos => &mut self.enemigos,
            politica::Grupo::Aedas => unreachable!("la forja no tiene apertura para los Aedas: no son el grupo de un héroe ni se configuran"),
        }
    }
}

impl Asentamiento {
    pub fn nivel(&self) -> u32 {
        self.economia.nivel
    }
    pub fn nivel_actual(&self) -> u32 {
        self.economia.nivel_actual()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carga {
    Llegada,
    Umbral(Mil),
    Minuto,
    FinDeObras,
    Externa { generador: u16, tipo: u16, a: u64, b: u64 },
    Comercio { suceso: SucesoComercio, aplazos: u8 },
    Reputacion(CitaReputacion),
    SalidaDelMundo,
    Militar(SucesoMilitar),
    Encuentro { otra: u64, otra_generacion: u32 },
    Combate(SucesoCombate),
    Batalla(SucesoBatalla),
    Fundacion(SucesoFundacion),
    Titulos,
    Precios,
    Encargo,
    EncargoAutomatico,
    Participacion,
    Era,
    Tecnologia(SucesoTecnologia),
    Aeda,
    Residentes,
    Contrato(SucesoContrato),
    Medalla,
    Relevo,
    Abandono,
    Ruina,
    Revision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoContrato {
    Vence,
    VenceOrden,
    Leal,
    VenceCesion,
    Aviso,
    Volver,
    Conducta,
    Seguir,
    VenceEleccion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoTecnologia {
    Conocimiento,
    Campamento,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoFundacion {
    Caduca,
    Llega,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoBatalla {
    FinConvocatoria,
    Vence,
    Retira,
}

impl SucesoBatalla {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        w.u8(match self {
            SucesoBatalla::FinConvocatoria => 0,
            SucesoBatalla::Vence => 1,
            SucesoBatalla::Retira => 2,
        });
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoBatalla::FinConvocatoria,
            1 => SucesoBatalla::Vence,
            2 => SucesoBatalla::Retira,
            _ => return Err(ErrorFormato("suceso de batalla desconocido")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoCombate {
    BandidosDeLaPlaza,
    BandidosDelAnillo,
    FinProteccion,
    FinOcupacion,
    ReponeGuarnicion,
    FinInvulnerabilidad,
    ReponeAvanzada,
    FinObraAvanzada,
    DescontentoAparece,
    DescontentoDispersa,
    ResistenciaToca,
    OcupacionToca,
    LiberacionToca,
    FinDeSaqueo,
}

impl SucesoCombate {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        w.u8(match self {
            SucesoCombate::BandidosDeLaPlaza => 0,
            SucesoCombate::BandidosDelAnillo => 1,
            SucesoCombate::FinProteccion => 2,
            SucesoCombate::FinOcupacion => 3,
            SucesoCombate::ReponeGuarnicion => 4,
            SucesoCombate::FinInvulnerabilidad => 5,
            SucesoCombate::ReponeAvanzada => 6,
            SucesoCombate::FinObraAvanzada => 7,
            SucesoCombate::DescontentoAparece => 8,
            SucesoCombate::DescontentoDispersa => 9,
            SucesoCombate::ResistenciaToca => 10,
            SucesoCombate::OcupacionToca => 11,
            SucesoCombate::LiberacionToca => 12,
            SucesoCombate::FinDeSaqueo => 13,
        });
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoCombate::BandidosDeLaPlaza,
            1 => SucesoCombate::BandidosDelAnillo,
            2 => SucesoCombate::FinProteccion,
            3 => SucesoCombate::FinOcupacion,
            4 => SucesoCombate::ReponeGuarnicion,
            5 => SucesoCombate::FinInvulnerabilidad,
            6 => SucesoCombate::ReponeAvanzada,
            7 => SucesoCombate::FinObraAvanzada,
            8 => SucesoCombate::DescontentoAparece,
            9 => SucesoCombate::DescontentoDispersa,
            10 => SucesoCombate::ResistenciaToca,
            11 => SucesoCombate::OcupacionToca,
            12 => SucesoCombate::LiberacionToca,
            13 => SucesoCombate::FinDeSaqueo,
            _ => return Err(ErrorFormato("suceso de combate desconocido")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoMilitar {
    Desercion,
    CaducaFormacion,
    CaducaPeticion { columna: u64 },
    CaducaPeticionDeConvocatoria { convocatoria: u64 },
    CaducaLlamada,
    PresaFueraDeVista { presa: u64, presa_generacion: u32 },
    VenceMudanza,
}

impl SucesoMilitar {
    pub(crate) fn escribir(self, w: &mut Escritor) {
        match self {
            SucesoMilitar::Desercion => w.u8(0),
            SucesoMilitar::CaducaFormacion => w.u8(1),
            SucesoMilitar::CaducaPeticion { columna } => {
                w.u8(2);
                w.u64(columna);
            }
            SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria } => {
                w.u8(3);
                w.u64(convocatoria);
            }
            SucesoMilitar::PresaFueraDeVista { presa, presa_generacion } => {
                w.u8(4);
                w.u64(presa);
                w.u32(presa_generacion);
            }
            SucesoMilitar::CaducaLlamada => w.u8(5),
            SucesoMilitar::VenceMudanza => w.u8(6),
        }
    }
    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        Ok(match r.u8()? {
            0 => SucesoMilitar::Desercion,
            1 => SucesoMilitar::CaducaFormacion,
            2 => SucesoMilitar::CaducaPeticion { columna: r.u64()? },
            3 => SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria: r.u64()? },
            4 => SucesoMilitar::PresaFueraDeVista { presa: r.u64()?, presa_generacion: r.u32()? },
            5 => SucesoMilitar::CaducaLlamada,
            6 => SucesoMilitar::VenceMudanza,
            _ => return Err(ErrorFormato("suceso militar desconocido")),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CitaReputacion {
    CruceDeCero,
    SalidaDelUmbral,
}

impl CitaReputacion {
    pub(crate) fn a_u8(self) -> u8 {
        match self {
            CitaReputacion::CruceDeCero => 0,
            CitaReputacion::SalidaDelUmbral => 1,
        }
    }
    pub(crate) fn de_u8(i: u8) -> Option<Self> {
        match i {
            0 => Some(CitaReputacion::CruceDeCero),
            1 => Some(CitaReputacion::SalidaDelUmbral),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SucesoComercio {
    FinPreparacion,
    CaducaOrden,
    LlegadaCaravana,
    PeajeCaravana,
    ReponeMercenarios,
    FinPasoEncargo,
    PulsoEncargo,
    SalidaDeLaPlaza,
    EntradaEnPlaza,
}

impl SucesoComercio {
    pub fn rango(self) -> u8 {
        match self {
            SucesoComercio::LlegadaCaravana | SucesoComercio::PeajeCaravana | SucesoComercio::EntradaEnPlaza => 0,
            SucesoComercio::FinPreparacion | SucesoComercio::FinPasoEncargo | SucesoComercio::SalidaDeLaPlaza => 1,
            SucesoComercio::CaducaOrden => 2,
            SucesoComercio::ReponeMercenarios | SucesoComercio::PulsoEncargo => 3,
        }
    }
    pub(crate) fn a_u8(self) -> u8 {
        match self {
            SucesoComercio::FinPreparacion => 0,
            SucesoComercio::CaducaOrden => 2,
            SucesoComercio::LlegadaCaravana => 3,
            SucesoComercio::PeajeCaravana => 4,
            SucesoComercio::ReponeMercenarios => 6,
            SucesoComercio::FinPasoEncargo => 7,
            SucesoComercio::PulsoEncargo => 8,
            SucesoComercio::SalidaDeLaPlaza => 9,
            SucesoComercio::EntradaEnPlaza => 10,
        }
    }
    pub(crate) fn de_u8(i: u8) -> Option<Self> {
        match i {
            0 => Some(SucesoComercio::FinPreparacion),
            2 => Some(SucesoComercio::CaducaOrden),
            3 => Some(SucesoComercio::LlegadaCaravana),
            4 => Some(SucesoComercio::PeajeCaravana),
            6 => Some(SucesoComercio::ReponeMercenarios),
            7 => Some(SucesoComercio::FinPasoEncargo),
            8 => Some(SucesoComercio::PulsoEncargo),
            9 => Some(SucesoComercio::SalidaDeLaPlaza),
            10 => Some(SucesoComercio::EntradaEnPlaza),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dato {
    Numero(i64),
    Texto(String),
    Lista(Vec<Dato>),
}

const NOMBRAN_HEROE: [&str; 2] = ["heroe", "lider"];
const NOMBRA_COLUMNA: &str = "ejercito";
const NOMBRAN_FACCION: [&str; 6] = ["faccion", "faccionA", "faccionB", "faccionAtacante", "faccionDefensora", "faccionAnterior"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventoNucleo {
    pub codigo: Cow<'static, str>,
    pub en: Instante,
    pub ejercitos: Vec<u64>,
    pub asentamientos: Vec<u64>,
    pub punto: Option<Punto>,
    pub datos: Vec<(&'static str, i64)>,
    pub valores: Vec<(&'static str, Dato)>,
    pub heroes: Vec<u64>,
    pub facciones: Vec<u32>,
    pub publico: bool,
}

impl EventoNucleo {
    pub fn nuevo(codigo: impl Into<Cow<'static, str>>, en: Instante, datos: Vec<(&'static str, i64)>) -> Self {
        EventoNucleo { codigo: codigo.into(), en, datos, ..Default::default() }
    }

    pub fn dato(&self, clave: &str) -> Option<i64> {
        self.datos.iter().find(|(k, _)| *k == clave).map(|&(_, v)| v)
    }

    pub(crate) fn completar(&mut self, e: &Estado, arruinadas: &[(u64, u32)]) {
        let columna = self.dato(NOMBRA_COLUMNA).map(|c| c as u64);
        let participantes = self.ejercitos.iter().chain(&columna).filter_map(|id| e.ejercitos.get(id)).flat_map(|x| x.columna.participantes.iter().map(|p| p.heroe));
        let nombrados = self.datos.iter().filter(|(k, _)| NOMBRAN_HEROE.contains(k)).map(|&(_, v)| v as u64);
        let heroes: Vec<u64> = participantes.chain(nombrados).filter(|h| e.militar.heroes.contains_key(h)).collect();
        self.heroes.extend(heroes);
        self.heroes.sort_unstable();
        self.heroes.dedup();
        let duena = |p: &u64| e.asentamientos.get(p).map(|a| a.faccion).or_else(|| arruinadas.iter().find(|(x, _)| x == p).map(|&(_, f)| f));
        let duenas = self.asentamientos.iter().filter_map(duena);
        let nombradas = self.datos.iter().filter(|(k, _)| NOMBRAN_FACCION.contains(k)).filter_map(|&(_, v)| u32::try_from(v).ok());
        let facciones: Vec<u32> = duenas.chain(nombradas).filter(|&f| f != SIN_BANDERA).collect();
        self.facciones.extend(facciones);
        self.facciones.sort_unstable();
        self.facciones.dedup();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clase {
    Ejercito,
    Asentamiento,
    Interior,
    Faccion,
    Heroe,
    Escuadra,
    Caravana,
    OrdenMercado,
    Pueblo,
    Avanzada,
    Campamento,
    Bandidos,
    Convocatoria,
    Batalla,
    Relacion,
    Titulo,
    Propuesta,
    Residente,
    Tecnologia,
    Grupo,
    Cerco,
}

impl Clase {
    pub const TODAS: [Clase; 21] = [
        Clase::Ejercito,
        Clase::Asentamiento,
        Clase::Interior,
        Clase::Faccion,
        Clase::Heroe,
        Clase::Escuadra,
        Clase::Caravana,
        Clase::OrdenMercado,
        Clase::Pueblo,
        Clase::Avanzada,
        Clase::Campamento,
        Clase::Bandidos,
        Clase::Convocatoria,
        Clase::Batalla,
        Clase::Relacion,
        Clase::Titulo,
        Clase::Propuesta,
        Clase::Residente,
        Clase::Tecnologia,
        Clase::Grupo,
        Clase::Cerco,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tocados([Vec<u64>; 21]);

impl Tocados {
    pub fn marcar(&mut self, clase: Clase, id: u64) {
        self.0[clase as usize].push(id);
    }
    pub fn de(&self, clase: Clase) -> &[u64] {
        &self.0[clase as usize]
    }
    pub fn esta_vacio(&self) -> bool {
        self.0.iter().all(Vec::is_empty)
    }
    pub(crate) fn cerrar(&mut self) {
        for ids in &mut self.0 {
            ids.sort_unstable();
            ids.dedup();
        }
    }
    pub fn contiene(&self, clase: Clase, id: u64) -> bool {
        self.de(clase).contains(&id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pertenencia {
    pub clase: Clase,
    pub id: u64,
    pub ahora: Vec<Ambito>,
    pub quitan: Vec<Ambito>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CambioVersion {
    pub version: u64,
    pub en: Instante,
    pub tocados: Tocados,
    pub pertenencias: Vec<Pertenencia>,
    pub eventos: Vec<EventoNucleo>,
}

#[derive(Clone)]
pub struct Estado {
    pub reglas: Reglas,
    pub mundo_hash: String,
    pub semilla: u64,
    pub(crate) id_partida: String,
    pub(crate) hash_relieve: String,
    pub version: u64,
    pub ahora: Instante,
    pub factor_milesimas: u32,
    pub pausado: bool,
    pub rng: Rng,
    pub siguiente_id: u64,
    pub ejercitos: BTreeMap<u64, Ejercito>,
    pub asentamientos: BTreeMap<u64, Asentamiento>,
    pub parcelas_ocupadas: BTreeMap<u32, u64>,
    pub nodos_reclamados: BTreeMap<u32, u64>,
    pub yacimientos: BTreeMap<u32, StockNodo>,
    pub contactos: BTreeSet<(u64, u64)>,
    pub comercio: EstadoComercio,
    pub militar: EstadoMilitar,
    pub tecnologia: tecnologia::EstadoTecnologia,
    pub era_en: Option<Instante>,
    pub aedas: Vec<tecnologia::itinerantes::AedaItinerante>,
    pub residentes: tecnologia::Residentes,
    pub residentes_citas: BTreeMap<u64, Instante>,
    pub combate: EstadoCombate,
    pub cercos: EstadoCercos,
    pub(crate) niveles_cantados: BTreeSet<i64>,
    pub desfase_local: i64,
    pub batallas: EstadoBatallas,
    pub memoria: Memoria,
    pub politica: politica::Politica,
    pub fundacion: EstadoFundacion,
    pub titulos_en: Option<Instante>,
    pub precios: Option<comercio::precio::TablaPrecios>,
    pub precios_en: Option<Instante>,
    pub precios_rearmar: bool,
    pub misiones: crate::misiones::EstadoMisiones,
    pub participacion: crate::participacion::EstadoParticipacion,
    pub actividad: crate::participacion::Actividad,
    pub encargos: crate::estado_encargos::EstadoEncargos,
    pub contratos: mercenarios::EstadoContratos,
    pub social: crate::social::EstadoSocial,
    pub contactos_vision: BTreeSet<(u32, u32)>,
    pub grupos: crate::grupos::EstadoGrupos,
    pub ausencia: crate::estado_ausencia::EstadoAusencia,
    pub generaciones: Generaciones,
    pub cola: Cola<Carga>,
    vistos: BTreeMap<String, VecDeque<Recordada>>,
}

impl Estado {
    pub fn nuevo(reglas: Reglas, mundo_hash: String, semilla: u64, ahora: Instante) -> Self {
        let mut comercio = EstadoComercio::default();
        comercio.mercenarios.mercado = comercio::mercenarios::MercadoMercenario::nuevo(&reglas.economia.comercio.mercenarios, ahora);
        let tecnologia = tecnologia::EstadoTecnologia::nuevo(&reglas.economia.tecnologia, ahora);
        let misiones = crate::misiones::EstadoMisiones { catalogo: reglas.economia.misiones.clone(), ..Default::default() };
        Self {
            reglas,
            id_partida: format!("{mundo_hash}:{semilla}"),
            semilla,
            hash_relieve: String::new(),
            mundo_hash,
            version: 0,
            ahora,
            factor_milesimas: 1000,
            pausado: false,
            rng: Rng::derivado(semilla, "nucleo"),
            siguiente_id: 1,
            ejercitos: BTreeMap::new(),
            asentamientos: BTreeMap::new(),
            parcelas_ocupadas: BTreeMap::new(),
            nodos_reclamados: BTreeMap::new(),
            yacimientos: BTreeMap::new(),
            contactos: BTreeSet::new(),
            comercio,
            militar: EstadoMilitar::default(),
            tecnologia,
            era_en: None,
            aedas: Vec::new(),
            residentes: tecnologia::Residentes::default(),
            residentes_citas: BTreeMap::new(),
            combate: EstadoCombate::default(),
            cercos: EstadoCercos::default(),
            niveles_cantados: BTreeSet::new(),
            desfase_local: 0,
            batallas: EstadoBatallas::default(),
            memoria: Memoria::default(),
            politica: politica::Politica::default(),
            fundacion: EstadoFundacion::default(),
            titulos_en: None,
            precios: None,
            precios_en: None,
            precios_rearmar: false,
            misiones,
            participacion: Default::default(),
            actividad: Default::default(),
            encargos: Default::default(),
            contratos: Default::default(),
            social: Default::default(),
            contactos_vision: BTreeSet::new(),
            grupos: Default::default(),
            ausencia: Default::default(),
            generaciones: Generaciones::nuevas(),
            cola: Cola::nueva(),
            vistos: BTreeMap::new(),
        }
    }

    pub fn tiene_tecnologia(&self, faccion: u32, tecnologia: &str) -> bool {
        let r = &self.reglas.economia.tecnologia;
        adopta(r, self.tecnologia.de(r, faccion).adoptadas, tecnologia)
    }

    pub fn ejercito_de_heroe(&self, heroe: u64) -> Option<u64> {
        self.militar.heroes.get(&heroe)?.columna
    }

    pub fn columna_de_llamada(&self, caravana: u64) -> Option<u64> {
        let k = self.comercio.caravana(caravana).filter(|k| k.estado == comercio::caravana::EstadoCaravana::Adjunta)?;
        self.ejercitos.iter().find(|(_, e)| e.caravanas_adjuntas.contains(&k.id) && !e.en_batalla).map(|(&id, _)| id)
    }

    pub fn relacion(&self, a: u32, b: u32) -> Option<Relacion> {
        self.politica.relaciones.activa_entre(a, b).map(|r| match r.tipo {
            TipoRelacion::Alianza => Relacion::Alianza,
            TipoRelacion::Vasallaje => Relacion::Vasallaje,
            TipoRelacion::Guerra => Relacion::Guerra,
        })
    }

    pub fn comercian(&self, a: u32, b: u32) -> bool {
        self.politica.relaciones.comercian(a, b)
    }

    pub fn trato(&self, plaza: u32, visitante: Option<u32>) -> Trato {
        match visitante {
            Some(f) if f == plaza => Trato::Propia,
            Some(f) => match self.relacion(f, plaza) {
                Some(Relacion::Alianza | Relacion::Vasallaje) => Trato::Aliada,
                Some(Relacion::Guerra) => Trato::Enemiga,
                None => Trato::Neutral,
            },
            None => Trato::Neutral,
        }
    }

    pub fn defiende_a(&self, plaza: u32, visitante: Option<u32>) -> bool {
        matches!(self.trato(plaza, visitante), Trato::Propia | Trato::Aliada)
    }

    pub fn aliadas(&self, a: Option<u32>, b: Option<u32>) -> bool {
        a.zip(b).is_some_and(|(a, b)| self.relacion(a, b) == Some(Relacion::Alianza))
    }

    pub fn visto(&self, actor: &str, peticion_id: &str) -> Option<u64> {
        self.vistos.get(actor)?.iter().find(|p| p.id == peticion_id).map(|p| p.version)
    }

    pub(crate) fn duplicada(&self, actor: &str, id: &str) -> Option<crate::comando::Respuesta> {
        let p = self.vistos.get(actor)?.iter().find(|p| p.id == id)?;
        let mut r = crate::comando::Respuesta::duplicada(p.version);
        r.tipo_creadas = p.tipo;
        r.creadas.clone_from(&p.creadas);
        Some(r)
    }

    pub(crate) fn recordar(&mut self, actor: &str, id: &str, version: u64, tipo: Option<crate::comando::TipoCreado>, creadas: Vec<u64>) {
        let suyas = self.vistos.entry(actor.to_owned()).or_default();
        suyas.push_back(Recordada { id: id.into(), version, tipo, creadas });
        while suyas.len() > self.reglas.limite_idempotencia {
            suyas.pop_front();
        }
    }

    pub(crate) fn cabecera(&self, w: &mut Escritor) {
        w.0.extend_from_slice(MAGIA);
        w.texto(&self.mundo_hash);
        let r = &self.reglas;
        w.u32(r.viveres_bajos_pct);
        w.u64(r.limite_idempotencia as u64);
        w.bool(r.batallas_en_unity);
        let t = &r.territorio;
        w.i64(t.radio_inicial);
        w.u32(t.techos.len() as u32);
        t.techos.iter().for_each(|&x| w.i64(x));
        w.i64(t.crecimiento_por_edificio);
        w.i64(t.separacion_plazas);
        w.i64(t.exclusion_campamento);
        w.i64(t.distancia_nodo);
        [t.exponente_coste, t.friccion_bosque_centesimas, t.friccion_rio_centesimas, t.bolsa_maxima].into_iter().for_each(|x| w.u32(x));
        [t.nucleo_ciudad, t.sitio, t.empuje_pueblo, t.empuje_aldea, t.separacion_ajena].into_iter().chain(t.empuje_avanzada).for_each(|x| w.i64(x));
        w.texto(r.economia.huella());
        w.u64(self.semilla);
        w.texto(&self.id_partida);
        w.texto(&self.hash_relieve);
    }

    pub fn serializar(&self) -> Vec<u8> {
        let mut w = Escritor::default();
        self.cabecera(&mut w);
        w.u64(self.version);
        w.i64(self.ahora);
        w.u32(self.factor_milesimas);
        w.bool(self.pausado);
        w.u64(self.rng.estado());
        w.u64(self.siguiente_id);

        w.u64(self.ejercitos.len() as u64);
        for e in self.ejercitos.values() {
            codec_columna::escribir(&mut w, e);
        }

        w.u64(self.asentamientos.len() as u64);
        for a in self.asentamientos.values() {
            w.u64(a.id);
            w.u32(a.faccion);
            w.punto(a.posicion);
            w.i64(a.fundado_en);
            w.i64(a.radio);
            w.u32(a.parcelas.len() as u32);
            a.parcelas.iter().for_each(|&p| w.u32(p));
            w.u64(a.version);
            codec_economia::escribir(&mut w, &a.economia);
            codec_ciudad::escribir(&mut w, a.urbe.ciudad());
            w.opt_i64(a.protegida_hasta);
            w.opt_i64(a.conquistada_hasta);
            w.opt_i64(a.ocupada_hasta);
            w.opt_u64(a.puerta.cerrada_a.map(|g| u64::from(g.bits())));
            w.u64(a.puerta.vetados.len() as u64);
            a.puerta.vetados.iter().for_each(|&h| w.u64(h));
            politica::CARGOS.iter().for_each(|&c| w.opt_u64(a.cargos.titular(c)));
            w.texto(&a.nombre);
            w.opt_u64(a.capital_de.map(u64::from));
            w.i64(a.de_la_faccion_desde);
            w.i64(a.resto_tributo);
            w.bool(a.permite_reabastecer_aliados);
            w.bool(a.almacen_cerrado_a_ciudadanos);
            w.bool(a.reclutamiento_cerrado_a_ciudadanos);
            w.u64(a.fundadores.len() as u64);
            a.fundadores.iter().for_each(|&h| w.u64(h));
            let Forja { aliados, neutrales, enemigos, fondo } = &a.forja;
            for g in [aliados, neutrales, enemigos] {
                w.bool(g.abierta);
                w.u32(g.recargo_pct);
            }
            w.i64(*fondo);
            w.u8(a.estilo.era);
            w.u8(a.estilo.grado);
        }
        w.u64(self.yacimientos.len() as u64);
        for (&nodo, st) in &self.yacimientos {
            w.u32(nodo);
            w.i64(st.stock);
            w.opt_i64(st.vacio_desde);
        }
        w.u64(self.contactos.len() as u64);
        for &(a, b) in &self.contactos {
            w.u64(a);
            w.u64(b);
        }
        codec_comercio::escribir(&mut w, &self.comercio);
        codec_militar::escribir(&mut w, &self.militar);
        codec_combate::escribir(&mut w, &self.combate);
        codec_cercos::escribir(&mut w, &self.cercos);
        w.u64(self.niveles_cantados.len() as u64);
        self.niveles_cantados.iter().for_each(|&n| w.i64(n));
        w.i64(self.desfase_local);
        codec_batallas::escribir(&mut w, &self.batallas);
        memoria::escribir(&mut w, &self.memoria);
        codec_politica::escribir(&mut w, &self.politica);
        estado_fundacion::escribir(&mut w, &self.fundacion);
        w.opt_i64(self.titulos_en);
        codec_tecnologia::escribir(&mut w, &self.tecnologia);
        w.opt_i64(self.era_en);
        codec_tecnologia::escribir_aedas(&mut w, &self.aedas);
        codec_tecnologia::escribir_residentes(&mut w, &self.residentes, &self.residentes_citas);
        w.opt_i64(self.precios_en);
        w.u8(u8::from(self.precios_rearmar));
        match &self.precios {
            None => w.u8(0),
            Some(tabla) => {
                w.u8(1);
                let filas: Vec<_> = tabla.iter().collect();
                w.u64(filas.len() as u64);
                for (r, p) in filas {
                    w.u8(codec_economia::recurso_a_u8(r));
                    w.i64(p);
                }
            }
        }
        let forzadas: Vec<u64> = self.ejercitos.values().filter(|e| e.columna.forzada).map(|e| e.id).collect();
        w.u64(forzadas.len() as u64);
        for id in forzadas {
            w.u64(id);
        }
        crate::misiones::escribir(&mut w, &self.misiones);
        crate::participacion::escribir(&mut w, &self.participacion);
        crate::participacion::escribir_actividad(&mut w, &self.actividad);
        crate::codec_encargos::escribir(&mut w, &self.encargos);
        crate::codec_contratos::escribir(&mut w, &self.contratos);
        w.u64(self.contactos_vision.len() as u64);
        for &(a, b) in &self.contactos_vision {
            w.u32(a);
            w.u32(b);
        }
        crate::grupos::escribir(&mut w, &self.grupos);
        self.ausencia.escribir(&mut w);
        crate::social::escribir(&mut w, &self.social);

        let gens = self.generaciones.volcar();
        w.u64(gens.len() as u64);
        for (id, g) in gens {
            w.u64(id);
            w.u32(g);
        }

        let eventos: Vec<_> = self.cola.volcar().into_iter().filter(|e| self.generaciones.es_vigente(e.clave)).collect();
        w.u64(self.cola.siguiente_secuencia());
        w.u64(eventos.len() as u64);
        for e in &eventos {
            w.i64(e.instante);
            w.u8(e.prioridad);
            w.u64(e.secuencia);
            w.u64(e.clave.entidad);
            w.u32(e.clave.generacion);
            match &e.carga {
                Carga::Llegada => w.u8(0),
                Carga::Umbral(v) => {
                    w.u8(1);
                    w.i64(*v);
                }
                Carga::Minuto => w.u8(3),
                Carga::FinDeObras => w.u8(11),
                Carga::Comercio { suceso, aplazos } => {
                    w.u8(4);
                    w.u8(suceso.a_u8());
                    w.u8(*aplazos);
                }
                Carga::Reputacion(c) => {
                    w.u8(5);
                    w.u8(c.a_u8());
                }
                Carga::SalidaDelMundo => w.u8(6),
                Carga::Militar(s) => {
                    w.u8(7);
                    s.escribir(&mut w);
                }
                Carga::Encuentro { otra, otra_generacion } => {
                    w.u8(8);
                    w.u64(*otra);
                    w.u32(*otra_generacion);
                }
                Carga::Combate(s) => {
                    w.u8(9);
                    s.escribir(&mut w);
                }
                Carga::Batalla(s) => {
                    w.u8(10);
                    s.escribir(&mut w);
                }
                Carga::Fundacion(s) => w.u8(match s {
                    SucesoFundacion::Caduca => 13,
                    SucesoFundacion::Llega => 14,
                }),
                Carga::Titulos => w.u8(15),
                Carga::Precios => w.u8(23),
                Carga::Encargo => w.u8(24),
                Carga::EncargoAutomatico => w.u8(44),
                Carga::Participacion => w.u8(46),
                Carga::Era => w.u8(16),
                Carga::Tecnologia(SucesoTecnologia::Conocimiento) => w.u8(17),
                Carga::Tecnologia(SucesoTecnologia::Campamento) => w.u8(18),
                Carga::Aeda => w.u8(19),
                Carga::Residentes => w.u8(22),
                Carga::Medalla => w.u8(43),
                Carga::Relevo => w.u8(50),
                Carga::Abandono => w.u8(51),
                Carga::Ruina => w.u8(52),
                Carga::Revision => w.u8(53),
                Carga::Contrato(c) => {
                    w.u8(25);
                    w.u8(match c {
                        SucesoContrato::Vence => 0,
                        SucesoContrato::VenceOrden => 1,
                        SucesoContrato::Leal => 2,
                        SucesoContrato::VenceCesion => 3,
                        SucesoContrato::Aviso => 4,
                        SucesoContrato::Volver => 5,
                        SucesoContrato::Conducta => 6,
                        SucesoContrato::Seguir => 7,
                        SucesoContrato::VenceEleccion => 8,
                    });
                }
                Carga::Externa { generador, tipo, a, b } => {
                    w.u8(2);
                    w.u16(*generador);
                    w.u16(*tipo);
                    w.u64(*a);
                    w.u64(*b);
                }
            }
        }

        w.u64(self.vistos.len() as u64);
        for (actor, suyas) in &self.vistos {
            w.texto(actor);
            w.u64(suyas.len() as u64);
            for p in suyas { p.escribir(&mut w); }
        }
        w.0
    }

    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.serializar()).into()
    }

    fn leer_cabecera(r: &mut Lector<'_>, reglas: &Reglas, mundo_hash: &str, inicio: Instante) -> Result<Self, ErrorFormato> {
        let magia = r.tomar(MAGIA.len())?;
        if magia != MAGIA {
            return Err(ErrorFormato(if magia.starts_with(b"BAN") { concat!("foto de un formato que no es el vigente (", formato!(), "): ya no se admite, se requiere partida nueva") } else { "no es un estado del núcleo" }));
        }
        if r.texto()? != mundo_hash {
            return Err(ErrorFormato("la partida es de otro mundo (hash del artefacto distinto)"));
        }
        let guardadas = Reglas {
            viveres_bajos_pct: r.u32()?,
            limite_idempotencia: r.u64()? as usize,
            batallas_en_unity: r.bool()?,
            territorio: {
                let radio_inicial = r.i64()?;
                let mut techos = Vec::new();
                for _ in 0..r.u32()? {
                    techos.push(r.i64()?);
                }
                let (crecimiento_por_edificio, separacion_plazas, exclusion_campamento, distancia_nodo) = (r.i64()?, r.i64()?, r.i64()?, r.i64()?);
                let (exponente_coste, friccion_bosque_centesimas, friccion_rio_centesimas, bolsa_maxima) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
                let (nucleo_ciudad, sitio, empuje_pueblo, empuje_aldea, separacion_ajena) = (r.i64()?, r.i64()?, r.i64()?, r.i64()?, r.i64()?);
                let empuje_avanzada = [r.i64()?, r.i64()?, r.i64()?];
                ReglasTerritorio { radio_inicial, techos, crecimiento_por_edificio, separacion_plazas, exclusion_campamento, distancia_nodo, exponente_coste, friccion_bosque_centesimas, friccion_rio_centesimas, nucleo_ciudad, sitio, empuje_pueblo, empuje_aldea, empuje_avanzada, bolsa_maxima, separacion_ajena }
            },
            economia: {
                let huella = r.texto()?;
                if huella != reglas.economia.huella() && !HUELLAS_ANTERIORES.contains(&huella.as_str()) {
                    return Err(ErrorFormato("las reglas de economía de la partida no son las del documento incrustado (huella distinta)"));
                }
                reglas.economia.clone()
            },
        };
        if guardadas.batallas_en_unity != reglas.batallas_en_unity {
            return Err(ErrorFormato(if guardadas.batallas_en_unity {
                "la partida se creó con las batallas en Unity y se arranca con números (BRONZEAGE_BATALLAS_EN_UNITY): es una regla de la partida, no se cambia"
            } else {
                "la partida se creó con las batallas con números y se arranca en Unity (BRONZEAGE_BATALLAS_EN_UNITY): es una regla de la partida, no se cambia"
            }));
        }
        if &guardadas != reglas {
            return Err(ErrorFormato("las reglas de la partida no coinciden con las pedidas"));
        }
        let mut s = Estado::nuevo(guardadas, mundo_hash.to_owned(), r.u64()?, inicio);
        s.id_partida = r.texto()?;
        s.hash_relieve = r.texto()?;
        Ok(s)
    }

    pub(crate) fn desde_inicio(bytes: &[u8], reglas: &Reglas, mundo_hash: &str, inicio: Instante) -> Result<Self, ErrorFormato> {
        if !bytes.starts_with(MAGIA) {
            return Err(ErrorFormato(concat!("registro sin cabecera ", formato!(), ": se requiere partida nueva")));
        }
        let mut r = Lector::nuevo(bytes);
        let s = Self::leer_cabecera(&mut r, reglas, mundo_hash, inicio)?;
        if r.i64()? != inicio {
            return Err(ErrorFormato("instante inicial distinto"));
        }
        r.fin()?;
        Ok(s)
    }

    pub fn deserializar(bytes: &[u8], reglas: &Reglas, mundo_hash: &str) -> Result<Estado, ErrorFormato> {
        let mut r = Lector::nuevo(bytes);
        let mut s = Self::leer_cabecera(&mut r, reglas, mundo_hash, 0)?;
        s.version = r.u64()?;
        s.ahora = r.i64()?;
        s.factor_milesimas = r.u32()?;
        s.pausado = r.bool()?;
        s.rng = Rng::nuevo(r.u64()?);
        s.siguiente_id = r.u64()?;

        for _ in 0..r.cuenta()? {
            let e = codec_columna::leer(&mut r)?;
            s.ejercitos.insert(e.id, e);
        }

        for _ in 0..r.cuenta()? {
            let (id, faccion, posicion, fundado_en) = (r.u64()?, r.u32()?, r.punto()?, r.i64()?);
            let radio = r.i64()?;
            let mut parcelas = BTreeSet::new();
            for _ in 0..r.u32()? {
                let p = r.u32()?;
                s.parcelas_ocupadas.insert(p, id);
                parcelas.insert(p);
            }
            let version = r.u64()?;
            let economia = codec_economia::leer(&mut r)?;
            let urbe = Urbe::desde_ciudad(codec_ciudad::leer(&mut r, asentamiento::recintos::proyeccion(&economia.recintos))?);
            let (protegida_hasta, conquistada_hasta, ocupada_hasta) = (r.opt_i64()?, r.opt_i64()?, r.opt_i64()?);
            let cerrada_a = r.opt_corto::<u8>()?.map(politica::Grupos::desde_bits);
            let mut vetados = BTreeSet::new();
            for _ in 0..r.cuenta()? {
                vetados.insert(r.u64()?);
            }
            let puerta = Puerta { cerrada_a, vetados };
            let mut cargos = Cargos::default();
            for c in politica::CARGOS {
                cargos.fijar(c, r.opt_u64()?);
            }
            let (nombre, capital_de, de_la_faccion_desde) = (r.texto()?, r.opt_corto::<u32>()?, r.i64()?);
            let (resto_tributo, permite_reabastecer_aliados) = (r.i64()?, r.bool()?);
            let (almacen_cerrado_a_ciudadanos, reclutamiento_cerrado_a_ciudadanos) = (r.bool()?, r.bool()?);
            let fundadores = (0..r.cuenta()?).map(|_| r.u64()).collect::<Result<Vec<_>, _>>()?;
            let mut apertura = || -> Result<AperturaForja, ErrorFormato> { Ok(AperturaForja { abierta: r.bool()?, recargo_pct: r.u32()? }) };
            let (aliados, neutrales, enemigos) = (apertura()?, apertura()?, apertura()?);
            let forja = Forja { aliados, neutrales, enemigos, fondo: r.i64()? };
            let estilo = tecnologia::estilo::Estilo { era: r.u8()?, grado: r.u8()? };
            if !estilo.valido(&reglas.economia.tecnologia) {
                return Err(ErrorFormato("estilo de época de una plaza imposible"));
            }
            for n in economia.pueblos.iter().filter_map(|p| p.nodo()) {
                s.nodos_reclamados.insert(n, id);
            }
            s.asentamientos.insert(id, Asentamiento { id, faccion, posicion, fundado_en, radio, parcelas, version, economia, urbe, protegida_hasta, conquistada_hasta, ocupada_hasta, puerta, cargos, nombre, capital_de, de_la_faccion_desde, resto_tributo, permite_reabastecer_aliados, almacen_cerrado_a_ciudadanos, reclutamiento_cerrado_a_ciudadanos, fundadores, forja, estilo });
        }
        for _ in 0..r.cuenta()? {
            let nodo = r.u32()?;
            s.yacimientos.insert(nodo, StockNodo { stock: r.i64()?, vacio_desde: r.opt_i64()? });
        }
        for _ in 0..r.cuenta()? {
            s.contactos.insert((r.u64()?, r.u64()?));
        }
        s.comercio = codec_comercio::leer(&mut r, &s.reglas.economia.comercio)?;
        s.militar = codec_militar::leer(&mut r)?;
        s.combate = codec_combate::leer(&mut r)?;
        // shortcut: solo la partida del núcleo 0.145.0 trae bandidos de nivel 3 en los anillos, quitarlo con `HUELLAS_ANTERIORES`.
        let maximo = s.reglas.economia.combate.bandidos.anillo_nivel_maximo;
        s.combate.bandidos.values_mut().filter(|b| matches!(b.origen, crate::OrigenBandidos::Anillo(_)) && b.nivel > maximo).for_each(|b| b.nivel = 1);
        s.cercos = codec_cercos::leer(&mut r)?;
        for _ in 0..r.cuenta()? {
            s.niveles_cantados.insert(r.i64()?);
        }
        s.desfase_local = r.i64()?;
        s.batallas = codec_batallas::leer(&mut r)?;
        s.memoria = memoria::leer(&mut r)?;
        s.politica = codec_politica::leer(&mut r)?;
        s.fundacion = estado_fundacion::leer(&mut r)?;
        s.titulos_en = r.opt_i64()?;
        s.tecnologia = codec_tecnologia::leer(&mut r)?;
        s.era_en = r.opt_i64()?;
        s.aedas = codec_tecnologia::leer_aedas(&mut r)?;
        (s.residentes, s.residentes_citas) = codec_tecnologia::leer_residentes(&mut r)?;
        s.precios_en = r.opt_i64()?;
        s.precios_rearmar = r.u8()? != 0;
        s.precios = match r.u8()? {
            0 => None,
            1 => {
                let mut filas = std::collections::BTreeMap::new();
                for _ in 0..r.cuenta()? {
                    filas.insert(codec_economia::recurso_de_u8(r.u8()?)?, r.i64()?);
                }
                Some(comercio::precio::TablaPrecios::desde(filas))
            }
            _ => return Err(ErrorFormato("tabla de precios mal formada")),
        };
        for _ in 0..r.cuenta()? {
            let id = r.u64()?;
            s.ejercitos.get_mut(&id).ok_or(ErrorFormato("marcha forzada de una columna que no está"))?.columna.forzada = true;
        }
        s.misiones = crate::misiones::leer(&mut r, &s.reglas.economia.militar)?;
        s.participacion = crate::participacion::leer(&mut r)?;
        s.actividad = crate::participacion::leer_actividad(&mut r)?;
        s.encargos = crate::codec_encargos::leer(&mut r)?;
        s.contratos = crate::codec_contratos::leer(&mut r)?;
        for _ in 0..r.cuenta()? {
            s.contactos_vision.insert((r.u32()?, r.u32()?));
        }
        s.grupos = crate::grupos::leer(&mut r)?;
        s.ausencia = crate::estado_ausencia::EstadoAusencia::leer(&mut r)?;
        s.social = crate::social::leer(&mut r)?;

        let mut gens = Vec::new();
        for _ in 0..r.cuenta()? {
            gens.push((r.u64()?, r.u32()?));
        }
        s.generaciones = Generaciones::restaurar(gens);

        let siguiente_secuencia = r.u64()?;
        let mut eventos = Vec::new();
        for _ in 0..r.cuenta()? {
            let (instante, prioridad, secuencia) = (r.i64()?, r.u8()?, r.u64()?);
            let clave = Clave { entidad: r.u64()?, generacion: r.u32()? };
            let carga = match r.u8()? {
                0 => Carga::Llegada,
                1 => Carga::Umbral(r.i64()?),
                3 => Carga::Minuto,
                11 => Carga::FinDeObras,
                4 => Carga::Comercio { suceso: SucesoComercio::de_u8(r.u8()?).ok_or(ErrorFormato("suceso de comercio desconocido"))?, aplazos: r.u8()? },
                5 => Carga::Reputacion(CitaReputacion::de_u8(r.u8()?).ok_or(ErrorFormato("cita de reputación desconocida"))?),
                6 => Carga::SalidaDelMundo,
                7 => Carga::Militar(SucesoMilitar::leer(&mut r)?),
                8 => Carga::Encuentro { otra: r.u64()?, otra_generacion: r.u32()? },
                9 => Carga::Combate(SucesoCombate::leer(&mut r)?),
                10 => Carga::Batalla(SucesoBatalla::leer(&mut r)?),
                13 => Carga::Fundacion(SucesoFundacion::Caduca),
                14 => Carga::Fundacion(SucesoFundacion::Llega),
                15 => Carga::Titulos,
                23 => Carga::Precios,
                24 => Carga::Encargo,
                44 => Carga::EncargoAutomatico,
                46 => Carga::Participacion,
                16 => Carga::Era,
                17 => Carga::Tecnologia(SucesoTecnologia::Conocimiento),
                18 => Carga::Tecnologia(SucesoTecnologia::Campamento),
                19 => Carga::Aeda,
                22 => Carga::Residentes,
                43 => Carga::Medalla,
                50 => Carga::Relevo,
                51 => Carga::Abandono,
                52 => Carga::Ruina,
                53 => Carga::Revision,
                25 => Carga::Contrato(match r.u8()? {
                    0 => SucesoContrato::Vence,
                    1 => SucesoContrato::VenceOrden,
                    2 => SucesoContrato::Leal,
                    3 => SucesoContrato::VenceCesion,
                    4 => SucesoContrato::Aviso,
                    5 => SucesoContrato::Volver,
                    6 => SucesoContrato::Conducta,
                    7 => SucesoContrato::Seguir,
                    8 => SucesoContrato::VenceEleccion,
                    _ => return Err(ErrorFormato("plazo de contrato desconocido")),
                }),
                2 => Carga::Externa { generador: r.u16()?, tipo: r.u16()?, a: r.u64()?, b: r.u64()? },
                _ => return Err(ErrorFormato("tipo de carga desconocido")),
            };
            eventos.push(Evento { instante, prioridad, secuencia, clave, carga });
        }
        s.cola = Cola::restaurar(eventos, siguiente_secuencia);

        for _ in 0..r.cuenta()? {
            let actor = r.texto()?;
            for _ in 0..r.cuenta()? {
                let p = Recordada::leer(&mut r)?;
                s.recordar(&actor, &p.id, p.version, p.tipo, p.creadas);
            }
        }
        r.fin()?;
        Ok(s)
    }
}

#[derive(Clone)]
struct Recordada {
    id: String,
    version: u64,
    tipo: Option<crate::comando::TipoCreado>,
    creadas: Vec<u64>,
}

impl Recordada {
    fn escribir(&self, w: &mut Escritor) {
        use crate::comando::TipoCreado::*;
        w.texto(&self.id);
        w.u64(self.version);
        match self.tipo {
            None => w.u8(0),
            Some(Ejercito) => w.u8(1),
            Some(Asentamiento) => w.u8(2),
            Some(Heroe) => w.u8(3),
            Some(Escuadra) => w.u8(4),
            Some(Caravana) => w.u8(5),
            Some(Convocatoria) => w.u8(6),
            Some(CampamentoBandidos) => w.u8(7),
            Some(OrdenMercado) => w.u8(9),
            Some(Pueblo) => w.u8(10),
            Some(Avanzada) => w.u8(11),
            Some(Loadout) => w.u8(12),
            Some(Parcela) => w.u8(13),
            Some(Edificio { plaza }) => { w.u8(14); w.u64(plaza); }
            Some(Recinto { plaza }) => { w.u8(15); w.u64(plaza); }
            Some(Incorporacion { batalla }) => { w.u8(16); w.u64(batalla); }
            Some(Mirada) => w.u8(17),
            Some(Faccion) => w.u8(18),
            Some(Propuesta) => w.u8(19),
            Some(Aeda) => w.u8(20),
            Some(Cerco) => w.u8(21),
            Some(Encargo) => w.u8(22),
        }
        if self.tipo.is_some() {
            w.lista_u64(&self.creadas);
        }
    }

    fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        use crate::comando::TipoCreado::*;
        let (id, version) = (r.texto()?, r.u64()?);
        let tipo = match r.u8()? {
            0 => None,
            1 => Some(Ejercito),
            2 => Some(Asentamiento),
            3 => Some(Heroe),
            4 => Some(Escuadra),
            5 => Some(Caravana),
            6 => Some(Convocatoria),
            7 => Some(CampamentoBandidos),
            9 => Some(OrdenMercado),
            10 => Some(Pueblo),
            11 => Some(Avanzada),
            12 => Some(Loadout),
            13 => Some(Parcela),
            14 => Some(Edificio { plaza: r.u64()? }),
            15 => Some(Recinto { plaza: r.u64()? }),
            16 => Some(Incorporacion { batalla: r.u64()? }),
            17 => Some(Mirada),
            18 => Some(Faccion),
            19 => Some(Propuesta),
            20 => Some(Aeda),
            21 => Some(Cerco),
            22 => Some(Encargo),
            _ => return Err(ErrorFormato("tipo de creación desconocido")),
        };
        let creadas = if tipo.is_some() { r.lista_u64()? } else { Vec::new() };
        Ok(Self { id, version, tipo, creadas })
    }
}

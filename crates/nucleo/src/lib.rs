pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[macro_use]
mod pruebas;
mod codec;
mod codec_batallas;
mod codec_cercos;
mod codec_ciudad;
mod codec_combate;
mod codec_columna;
mod codec_comercio;
mod codec_contratos;
mod codec_economia;
mod codec_encargos;
mod codec_militar;
mod codec_politica;
mod codec_tecnologia;
mod comando;
mod estado;
mod estado_ausencia;
mod estado_batallas;
mod estado_cercos;
mod estado_combate;
mod estado_comercio;
mod estado_fundacion;
mod estado_militar;
pub mod misiones;
pub mod participacion;
pub mod grupos;
pub mod recompensas;
pub mod estado_encargos;
pub mod social;
mod generadores;
pub mod memoria;
mod nucleo;
pub mod economia;
pub mod espacial;
pub mod proyeccion;
pub mod sesiones;
pub mod urbanismo;

pub use codec::ErrorFormato;
pub use comando::{rechazos, AccionReloj, Autoriza, Comando, Detalle, FinDeAsalto, LadoDelFondo, ObjetivoAtaque, PagarCon, Peticion, Resultado, Respuesta, TipoCreado, ACTOR_SERVIDOR_DE_BATALLA};
pub use estado::{FORMATO, entidad_aeda, entidad_contrato, entidad_era, entidad_residentes, entidad_tecnologia, entidad_precios, entidad_titulos, PRIO_AEDAS, PRIO_CONTRATO, PRIO_ERA, PRIO_PRECIOS, PRIO_RESIDENTES, PRIO_TECNOLOGIA, PRIO_TITULOS, SucesoContrato, SucesoTecnologia, Asentamiento, Forja, Carga, CambioVersion, CitaReputacion, Clase, Dato, Pertenencia, Tocados, Ejercito, Estado, EventoNucleo, PlanEnPausa, Reglas, ReglasEconomia, ReglasTerritorio, SucesoBatalla, SucesoComercio, SucesoCombate, SucesoFundacion, SucesoMilitar, SIN_BANDERA, PRIO_ASENTAMIENTO, PRIO_BANDIDOS, PRIO_BATALLA, PRIO_COMERCIO, PRIO_FIN_DE_OBRAS, PRIO_LLEGADA, PRIO_REPUTACION, PRIO_SALIDA, PRIO_UMBRAL};
pub use estado_batallas::{entidad_batalla, EstadoBatallas};
pub use estado_cercos::{entidad_cerco, es_entidad_cerco, Brecha, Cerco, Cita, Descanso, Eleccion, EstadoCercos, HoraDeAsalto, PlazaCercada};
pub use estado_combate::{entidad_avanzada, entidad_bandidos, entidad_conquista, entidad_descontento, entidad_guarnicion, entidad_incidentes, es_entidad_avanzada, es_entidad_bandidos, CampamentoBandidos, EstadoCombate, GuarnicionDeAvanzada, GuarnicionDePueblo, OrigenBandidos, PlazosDeDescontento, PlazosDeIncidentes, PlazosDeLevantamiento};
pub use estado_fundacion::{entidad_fundacion, CaravanaFundacion, EstadoFundacion, Origen as OrigenFundacion, Situacion as SituacionFundacion};
pub use estado_comercio::{entidad_caravana, entidad_orden, entidad_reputacion, CaravanaPerdida, CausaPerdida, EstadoComercio, VIDA_PERDIDA};
pub use estado_militar::{entidad_formacion, entidad_peticion_de_convocatoria, entidad_peticion_de_union, Aspecto, EstadoMilitar, HeroeNucleo, Relacion, Trato};
pub use generadores::{Cx, GeneradorDeEventos};
pub use nucleo::{Alijo, Ajustes, Arranque, ErrorPresupuesto, InformeViabilidad, Miembro, Metricas, MotivoRuina, Nucleo, Presupuesto, RecintoEnPie, TokenDeJugador, HISTORICO_DE_BATALLAS};

pub fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

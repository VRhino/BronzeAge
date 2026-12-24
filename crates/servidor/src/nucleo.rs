use std::{
    future::Future,
    io,
    path::PathBuf,
    sync::{atomic::AtomicU64, Arc, RwLock},
    time::{Duration, Instant as Pared},
};

use base::{Instante, RelojMundo};
use contrato::v1::{
    AmigosConectados, Aviso, Bienvenida, ChatRechazado, Cronica, Delta, Dicho, ErrorSesion, FichaDeHeroe, Foto, Hola, MensajeDeServidorDeBatalla, MensajeParaServidorDeBatalla, Orden,
    CambiarVista, FronteraPrevista, PedirCronica, PedirFrontera, Reloj, ResultadoOrden, Revocado, TipoCliente,
};
use tokio::sync::{mpsc, oneshot, watch};

pub type SesionId = u64;

pub mod codigos {
    pub const TOKEN_INVALIDO: &str = "token_invalido";
    pub const VERSION_PROTOCOLO: &str = "version_protocolo";
    pub const DEMASIADAS_ORDENES: &str = "demasiadas_ordenes";
    pub const ROL_NO_PERMITIDO: &str = "rol_no_permitido";
    pub const INTERNO: &str = "interno";
    pub const HOLA_ESPERADO: &str = "hola_esperado";
    pub const HOLA_REPETIDO: &str = "hola_repetido";
    pub const MENSAJE_INVALIDO: &str = "mensaje_invalido";
}

#[derive(Clone, Debug)]
pub struct Identidad {
    pub cliente_id: String,
    pub roles: Vec<TipoCliente>,
    pub rol: RolTecnico,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RolTecnico {
    #[default]
    Jugador,
    AdministradorPartida,
    Moderador,
    AdministradorGlobal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAcceso {
    Invalido,
    NoDisponible,
}

pub trait Autenticador: Send + Sync + 'static {
    fn autenticar(&self, token: &str) -> impl Future<Output = Result<Identidad, ErrorAcceso>> + Send;

    fn revocacion(&self, _token: &str) -> Option<watch::Receiver<bool>> {
        None
    }
}

#[derive(Debug)]
pub enum ComandoSesion {
    Conecta {
        sesion: SesionId,
        identidad: Identidad,
        hola: Hola,
        difusion: mpsc::Sender<Difusion>,
        respuesta: oneshot::Sender<Result<Bienvenida, ErrorSesion>>,
    },
    Orden { sesion: SesionId, orden: Orden },
    Vista { sesion: SesionId, vista: CambiarVista },
    Batalla { sesion: SesionId, mensaje: MensajeDeServidorDeBatalla },
    Cronica { sesion: SesionId, pedir: PedirCronica },
    Frontera { sesion: SesionId, pedir: PedirFrontera },
    Desconecta { sesion: SesionId, fin: FinDeSesion },
    Admin(PeticionAdmin),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinDeSesion {
    Cierre,
    Reemplazada(SesionId),
    Apagado,
}

#[derive(Debug)]
pub enum PeticionAdmin {
    Estado { respuesta: oneshot::Sender<EstadoNucleo> },
    Respaldo { destino: PathBuf, continuar: oneshot::Receiver<()>, respuesta: oneshot::Sender<io::Result<EstadoNucleo>> },
    CatalogoMisiones { respuesta: oneshot::Sender<String> },
    MisionesUnicas { respuesta: oneshot::Sender<String> },
    Carga { activo: Option<bool>, detalle: Option<bool>, respuesta: oneshot::Sender<String> },
}

#[derive(Debug, Default)]
pub struct MetricasRed {
    pub mensajes: AtomicU64,
    pub bytes_crudos: AtomicU64,
    pub bytes_enviados: AtomicU64,
    pub escrituras_lentas: AtomicU64,
    pub tramas_recibidas: AtomicU64,
    pub bytes_recibidos: AtomicU64,
    pub trafico: crate::Trafico,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstadoNucleo {
    pub version: u64,
    pub instante: Instante,
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Difusion {
    Foto(Foto),
    Delta(Delta),
    Resultado(ResultadoOrden),
    Revocado(Revocado),
    Aviso(Aviso),
    Batalla(MensajeParaServidorDeBatalla),
    Cronica(Cronica),
    Cerrar(ErrorSesion),
    Dicho(Dicho),
    ChatRechazado(ChatRechazado),
    Ficha(FichaDeHeroe),
    Amigos(AmigosConectados),
    Frontera(FronteraPrevista),
}

#[derive(Clone, Debug)]
pub struct Config {
    pub max_ordenes_pendientes: u32,
    pub ordenes_por_s: f64,
    pub rafaga_ordenes: f64,
    pub timeout_hola: Duration,
    pub timeout_escritura: Duration,
    pub latido_ws: Duration,
    pub timeout_inactividad: Duration,
    pub capacidad_difusion: usize,
    pub max_trama_cliente: usize,
    pub umbral_compresion: usize,
    pub nivel_zstd: i32,
    pub url_artefacto: Option<String>,
    pub datos_de_juego: Option<(String, String)>,
    pub relieve: Option<(String, String)>,
    pub nombres: crate::NombresHeroes,
    pub red: Arc<MetricasRed>,
    pub origenes: Vec<String>,
    pub ips_admin: Vec<std::net::IpAddr>,
    pub intervalo_vista: Duration,
    pub intervalo_frontera: Duration,
    pub centralita: Option<crate::Centralita>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_ordenes_pendientes: 64,
            ordenes_por_s: 2.0,
            rafaga_ordenes: f64::INFINITY,
            timeout_hola: Duration::from_secs(5),
            timeout_escritura: Duration::from_secs(10),
            latido_ws: Duration::from_secs(10),
            timeout_inactividad: Duration::from_secs(30),
            capacidad_difusion: 1024,
            max_trama_cliente: 1 << 20,
            umbral_compresion: 256,
            nivel_zstd: 3,
            url_artefacto: None,
            datos_de_juego: None,
            relieve: None,
            nombres: crate::NombresHeroes::default(),
            red: Arc::default(),
            origenes: Vec::new(),
            ips_admin: Vec::new(),
            intervalo_vista: Duration::from_millis(250),
            intervalo_frontera: Duration::from_millis(250),
            centralita: None,
        }
    }
}

#[derive(Clone)]
pub struct RelojCompartido {
    reloj: Arc<RwLock<RelojMundo>>,
    origen: Pared,
}

impl RelojCompartido {
    pub fn nuevo(mundo: Instante) -> Self {
        Self { reloj: Arc::new(RwLock::new(RelojMundo::nuevo(0, mundo))), origen: Pared::now() }
    }
    pub fn pared_ms(&self) -> i64 {
        self.origen.elapsed().as_millis() as i64
    }
    pub fn mundo_ahora(&self) -> Instante {
        self.con(|r, pared| r.mundo_en(pared))
    }
    pub fn con<R>(&self, f: impl FnOnce(&mut RelojMundo, i64) -> R) -> R {
        let pared = self.pared_ms();
        let mut g = self.reloj.write().unwrap_or_else(|e| e.into_inner());
        f(&mut g, pared)
    }
    pub fn reloj(&self) -> Reloj {
        self.con(|r, pared| Reloj {
            mundo_ms: r.mundo_en(pared),
            factor_milesimas: r.factor_milesimas(),
            pausado: r.pausado(),
            servidor_ms: pared,
        })
    }
}

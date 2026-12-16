//! El ciclo de una batalla de Unity dentro del núcleo (Batalla_Unity_Ciclo, Reloj_Y_Eventos §6, fase 4E). **Unity decide todo lo de dentro de la partida**;
//! BronzeAge solo la abre, congela el ticket, custodia los tokens, bloquea lo que combate, valida el resultado entero y aplica las consecuencias. La máquina de
//! estados es pura y vive en `combate::{ciclo, resultado, union}`; aquí está lo que toca el mundo: sacar los bandos del estado, reservar las escuadras, apartar
//! las columnas y las caravanas, programar los plazos y volcar el resultado.
//!
//! # Cuándo se abre
//! La abre `atacar` (no hay otra orden) siempre que el proceso tiene servidores de batalla ([`Reglas::batallas_en_unity`](crate::estado::Reglas)): **toda** batalla va a Unity, también
//! bot contra bot (decisión del autor, cuarta ronda, 2026-10-22), y Unity la resuelve como pueda; sin servidores se resuelve con números, salvo el asedio, que abre la misma
//! batalla con su convocatoria de 30 s y, al acabar, se resuelve con números con todas las columnas que se unieron (M8, 2026-10-24). Se abre después de las mismas validaciones del
//! combate con números y, si procede, de declarar la guerra. Una plaza o un pueblo que ya están en una batalla no se atacan otra vez.
//!
//! # Quién defiende y quién ataca (2026-10-22, tercera ronda)
//! Al abrirse entra de oficio solo la guarnición (la de serie, la de jugadores y los mineros); **nadie más está en el ticket**, ni los residentes. Quien está **dentro** del
//! asedio, del pueblo o de la avanzada y es de la Facción dueña, aliado o vasallo puede unirse a la defensa con `UnirseABatalla`, con las escuadras que lleva encima (el loadout activo si
//! reside en su plaza, las de su columna si no), durante la convocatoria o después; quien no se une no combate. Desde **fuera**, a ≤ `radioEncuentro`, se une al ataque la Facción
//! atacante y los neutrales y enemigos del dueño, no sus amigos; que el elemento está en asedio lo dice [`Nucleo::batalla_sobre`].
//!
//! # Lo que bloquea
//! Mientras una batalla está activa (`convocando`, `asignada` o `en_curso` y dentro de plazo) sus columnas y caravanas quedan **apartadas** (no se mueven, no
//! comen, no son perseguidas ni atacadas, `apartar_columna`), sus escuadras con dueño llevan el candado `reserva_batalla`, y **ninguna orden** (salvo las de §5.1)
//! puede tocar a sus héroes, a la plaza asediada, al pueblo o campamento atacado, ni a nada que esté apartado: `Comando::implicados` dice qué toca cada orden y
//! [`Nucleo::rechazo_por_batalla`] la rechaza con `batalla.bloqueado`. La administración no lleva candado (sus órdenes son andamiaje de escenarios). **Quien está dentro del lugar disputado y no se ha unido a la defensa
//! solo puede salir** (cuarta ronda): las órdenes de salir del lugar al mapa (`Comando::es_salida_de_lugar`) no chocan con el lugar ni con estar dentro, y sí con combatir (quien se
//! unió a la defensa no sale hasta que acaba).
//!
//! # Los plazos
//! Tres citas de prioridad 1 (`Carga::Batalla`), todas de la entidad de la batalla: el fin de la convocatoria de un asedio (`FinConvocatoria`), el vencimiento del
//! estado en que está (`Vence`, a `expira_en`: pasa a `fallida` sin que nadie pierda nada) y la retirada de la cerrada (`Retira`, a `conservarCerradasMinutos`).
//! Cada cambio de estado sube la generación de la entidad y reprograma lo que siga haciendo falta, así que a una batalla le quedan en la cola, como mucho, dos.
//! Como `Vence` es de prioridad 1 y toda orden se aplica con los eventos hasta su instante ya procesados, una batalla vencida está siempre cerrada antes de que
//! nada pueda mirarla: no hace falta soltar a mano los candados de las vencidas (`sinCandadosVencidos` del TypeScript).
//!
//! # Los mensajes del servidor de batalla
//! `RegistrarAsignacion`, `ConfirmarInicio`, `RegistrarTokens`, `RegistrarSalida` y `AplicarResultado` son órdenes del núcleo con el actor `batalla-servidor:<id>`.
//! Repetir una ya aplicada no cambia nada (`SinCambios`: ni versión, ni hecho, ni id). Aplicar el resultado es una sola mutación: se valida entero (el checklist
//! de §8.5) antes de tocar nada.

use super::combates::{de_su_columna, loadout_en_el_campamento};
use super::contratos::puerta::Desenlace;
use super::*;
use super::botin_de_objetos::Fuente;
use crate::comando::Implicados;
use crate::estado::{Dato, SucesoBatalla, PRIO_BATALLA, PRIO_SALIDA, SIN_BANDERA};
use crate::estado_batallas::entidad_batalla;
use crate::estado_militar::Relacion;
use ::mercenarios::Objetivo;
use combate::botin::{repartir_botin, CarroDeColumna};
use combate::caravana::Modalidad;
use combate::ciclo::{bloqueos_de, uuid_de_batalla, Asignacion, BandoDeTicket, Batalla, Bloqueo, Bloqueos, CaravanaEnBatalla, ClaseCaravana, Contexto, EdificioCongelado, Efecto, EscuadraEnBatalla, ErrorBatalla, EstructuraOcupable, Participante, PlazaCongelada, RecintoCongelado, SalidaBatalla, Ticket, Token};
use combate::resolucion::Lado;
use combate::resultado::Resultado as ResultadoDeBatalla;
use combate::seleccion::{orden_de_entrada, Candidato};
use combate::union::{lado_para_unirse, Donde, ErrorUnion, Reparto};
use militar::columna::TipoColumna;
use militar::escuadra::{Contenedor, Escuadra};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use militar::{sumar, Carga as Mercancia};

/// Cómo estaba un héroe del resultado antes de aplicarlo (para su hecho de cierre).
struct AntesDelCierre {
    heroe: u64,
    lado: Lado,
    monedas: i64,
    experiencia: i64,
    herido_hasta: Option<Instante>,
    columna: Option<u64>,
    carro: Mercancia,
    escuadras: Vec<(u64, (i64, i64))>,
}

/// El id de una escuadra que aún no lo tiene (carreteros, bandidos): al abrir la batalla recibe uno de la partida.
const SIN_ID: u64 = 0;

/// El «héroe» que inicia una batalla que nadie ha pedido (los bandidos que acosan a una caravana): los ids de la partida empiezan en 1, así que no es de nadie y nadie la cancela.
const SIN_HEROE: u64 = 0;

/// Qué se cuenta de una batalla (Batalla_Unity_Ciclo §10). Contra un campamento de bandidos el prefijo es `evento_pve.` en lugar de `batalla.`.
#[derive(Clone, Copy)]
enum Hecho {
    Abierta,
    Refuerzos,
    Asignada,
    EnCurso,
    Salida,
    Revisada,
    Aplicada,
    Cancelada,
    Fallida,
    /// No está en la lista de §10: acaba la convocatoria de un asedio y el ticket ya puede publicarse (es la cita que el contrato necesita).
    ConvocatoriaCerrada,
}

impl Hecho {
    fn codigo(self, pve: bool) -> &'static str {
        match (self, pve) {
            (Hecho::Abierta, false) => "batalla.abierta",
            (Hecho::Abierta, true) => "evento_pve.abierta",
            (Hecho::Refuerzos, false) => "batalla.refuerzos",
            (Hecho::Refuerzos, true) => "evento_pve.refuerzos",
            (Hecho::Asignada, false) => "batalla.asignada",
            (Hecho::Asignada, true) => "evento_pve.asignada",
            (Hecho::EnCurso, false) => "batalla.en_curso",
            (Hecho::EnCurso, true) => "evento_pve.en_curso",
            (Hecho::Salida, false) => "batalla.salida",
            (Hecho::Salida, true) => "evento_pve.salida",
            (Hecho::Revisada, false) => "batalla.revisada",
            (Hecho::Revisada, true) => "evento_pve.revisada",
            (Hecho::Aplicada, false) => "batalla.aplicada",
            (Hecho::Aplicada, true) => "evento_pve.aplicada",
            (Hecho::Cancelada, false) => "batalla.cancelada",
            (Hecho::Cancelada, true) => "evento_pve.cancelada",
            (Hecho::Fallida, false) => "batalla.fallida",
            (Hecho::Fallida, true) => "evento_pve.fallida",
            (Hecho::ConvocatoriaCerrada, _) => "batalla.convocatoria_cerrada",
        }
    }
}

/// Qué es la batalla, como número de un hecho (`contexto`): 0 asedio, 1 campo abierto, 2 caravana, 3 campamento de bandidos, 4 saqueo de pueblo, 5 avanzada, 6 saqueo de caravana, 7 intento de ocupación, 8 lucha contra rebeldes (`recuperacion` los distingue), 9 levantamiento, 10 retoma de una plaza tomada.
fn numero_de_contexto(c: &Contexto) -> i64 {
    match c {
        Contexto::Asedio { .. } => 0,
        Contexto::CampoAbierto { .. } => 1,
        Contexto::Caravana { .. } => 2,
        Contexto::CampamentoBandidos { .. } => 3,
        Contexto::SaqueoPueblo { .. } => 4,
        Contexto::Avanzada { .. } => 5,
        Contexto::SaqueoCaravana { .. } => 6,
        Contexto::IntentoOcupacion { .. } => 7,
        Contexto::ContraRebeldes { .. } => 8,
        Contexto::Levantamiento { .. } => 9,
        Contexto::Retoma { .. } => 10,
    }
}

/// Contra qué se juega, como datos del hecho de apertura (con las claves que el payload traduce a ids del contrato): la plaza del asedio, el pueblo, la avanzada (y su etapa), el
/// campamento de bandidos, si son solitarios en campo abierto, la modalidad de una batalla de caravana (0 disputa, 1 aguante; las caravanas van en `caravanasIds`) y, en un intento de
/// ocupación, el pueblo o la avanzada, su `tipo` (0 extractor, 1 aldea, 2 atalaya), `nivel`, `nivelPlaza` y `gravedad`.
fn objetivo_de_contexto(c: &Contexto) -> Vec<(&'static str, i64)> {
    match c {
        Contexto::Asedio { asentamiento } => vec![("plaza", i64::from(*asentamiento))],
        Contexto::CampoAbierto { solitarios, .. } => vec![("solitarios", i64::from(*solitarios))],
        Contexto::Caravana { modalidad, .. } => vec![("modalidad", i64::from(*modalidad == Modalidad::Aguante))],
        Contexto::CampamentoBandidos { campamento, .. } => vec![("campamento", i64::from(*campamento))],
        Contexto::SaqueoPueblo { pueblo, .. } => vec![("pueblo", *pueblo as i64)],
        Contexto::Avanzada { avanzada, etapa, .. } => vec![("avanzada", *avanzada as i64), ("etapa", etapa.indice() as i64)],
        Contexto::SaqueoCaravana { campamento, nivel, modalidad, .. } => vec![("campamento", i64::from(*campamento)), ("nivel", i64::from(*nivel)), ("modalidad", i64::from(*modalidad == Modalidad::Aguante))],
        Contexto::IntentoOcupacion { estructura, nivel, nivel_plaza, gravedad, .. } => objetivo_de_ocupable(*estructura, *nivel, *nivel_plaza, *gravedad),
        Contexto::ContraRebeldes { estructura, nivel, nivel_plaza, gravedad, recuperacion, .. } => {
            let mut d = objetivo_de_ocupable(*estructura, *nivel, *nivel_plaza, *gravedad);
            d.push(("recuperacion", i64::from(*recuperacion)));
            d
        }
        Contexto::Levantamiento { asentamiento, nivel_plaza, gravedad, .. } => vec![("plaza", i64::from(*asentamiento)), ("nivelPlaza", i64::from(*nivel_plaza)), ("gravedad", i64::from(*gravedad))],
        Contexto::Retoma { asentamiento, nivel_plaza, .. } => vec![("plaza", i64::from(*asentamiento)), ("nivelPlaza", i64::from(*nivel_plaza))],
    }
}

/// El pueblo o la avanzada ocupables, su `tipo` (0 extractor, 1 aldea, 2 atalaya), `nivel`, `nivelPlaza` y `gravedad`: lo que cuentan los hechos de apertura de una batalla sobre ellos.
fn objetivo_de_ocupable(estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8) -> Vec<(&'static str, i64)> {
    let (lugar, id, tipo) = match estructura {
        EstructuraOcupable::Extractor(x) => ("pueblo", x, 0),
        EstructuraOcupable::Aldea(x) => ("pueblo", x, 1),
        EstructuraOcupable::Atalaya(x) => ("avanzada", x, 2),
    };
    vec![(lugar, id as i64), ("tipo", tipo), ("nivel", i64::from(nivel)), ("nivelPlaza", i64::from(nivel_plaza)), ("gravedad", i64::from(gravedad))]
}

/// Una batalla de poder fijo por un lado (los bandidos de un saqueo, los rebeldes de un intento de ocupación, los rebeldes que defienden una estructura ocupada): sin héroes ni escuadras de ese lado, y si se agota el
/// tiempo gana el defensor.
fn es_de_ataque_fijo(c: &Contexto) -> bool {
    matches!(c, Contexto::SaqueoCaravana { .. } | Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. })
}

/// Una batalla que paga solo experiencia (héroes, tropas y Facción) y cuenta para las misiones de batallas: ni monedas, ni botín de objetos, ni chatarra, ni prestigio, ni puntos de participación. El intento de ocupación;
/// la lucha contra los rebeldes de una estructura ocupada («Recuperar» o el ataque de un enemigo); el levantamiento popular; y la retoma de una plaza tomada.
pub(super) fn paga_solo_experiencia(c: &Contexto) -> bool {
    matches!(c, Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. })
}

/// Lo que hace falta para abrir una batalla: qué se disputa, los dos bandos y lo que se queda quieto (`Apertura` del TypeScript).
pub(super) struct Apertura {
    contexto: Contexto,
    punto: Punto,
    iniciada_por: u64,
    pub(super) atacante: BandoDeTicket,
    defensor: BandoDeTicket,
    bloqueo: Bloqueo,
    /// Solo un asedio: la plaza como está al abrir.
    plaza: Option<PlazaCongelada>,
}

/// Lo que ve quien pide su token (`GET /jugador/partidas/:g/batallas/:id/asignacion`, §8.7). BronzeAge nunca verifica el token: solo lo custodia y controla
/// quién lo lee.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenDeJugador {
    /// La batalla no está activa (404).
    NoExiste,
    /// El héroe no combate en ella (403).
    NoCombate,
    /// Todavía no hay asignación o token para él (404).
    SinToken,
    Token { instancia: combate::ciclo::Instancia, token: String, expira_en: i64 },
}

fn rechazo_de_batalla(e: ErrorBatalla, v: u64) -> Respuesta {
    use rechazos::*;
    let (codigo, mensaje) = match e {
        ErrorBatalla::NoActiva => (BATALLA_NO_EXISTE, "la batalla no existe o ya no está activa".to_string()),
        ErrorBatalla::YaAsignada => (BATALLA_YA_ASIGNADA, "otro servidor ya tiene esta batalla".into()),
        ErrorBatalla::EnConvocatoria => (BATALLA_EN_CONVOCATORIA, "un asedio en convocatoria no se publica ni se asigna".into()),
        ErrorBatalla::RevisionVieja => (BATALLA_REVISION_VIEJA, "la revisión del ticket no es la vigente".into()),
        ErrorBatalla::EstadoInvalido => (BATALLA_ESTADO_INVALIDO, "el estado de la batalla no admite esta operación".into()),
        ErrorBatalla::ServidorAjeno => (BATALLA_SERVIDOR_AJENO, "no es el servidor de la asignación activa".into()),
        ErrorBatalla::TokenInvalido(h) => (BATALLA_TOKEN_INVALIDO, format!("el héroe {h} no es un humano de esta batalla: no lleva token")),
        ErrorBatalla::NoCombate(h) => (BATALLA_NO_COMBATE, format!("el héroe {h} no combate en esta batalla")),
        ErrorBatalla::LadoLleno => (BATALLA_LADO_LLENO, "ese bando está lleno".into()),
        ErrorBatalla::YaSalio(h) => (BATALLA_YA_SALIO, format!("el héroe {h} ya salió de esta batalla y no vuelve a entrar")),
        ErrorBatalla::YaCombate(h) => (BATALLA_YA_COMBATE, format!("el héroe {h} ya combate en esta batalla")),
        ErrorBatalla::NoPuedeCancelar => (BATALLA_NO_PUEDE_CANCELAR, "solo quien la inició puede cancelarla, y antes de que empiece la partida".into()),
        ErrorBatalla::YaEmpezada => (BATALLA_YA_EMPEZADA, "la partida ya empezó: se sale desde la batalla".into()),
        ErrorBatalla::SalidaInvalida => (BATALLA_SALIDA_INVALIDA, "la salida trae una escuadra que no es del héroe, repetida o que no cierra sobre lo autorizado".into()),
        ErrorBatalla::SalidaIncompleta => (BATALLA_SALIDA_INCOMPLETA, "la salida no nombra todas las escuadras autorizadas del héroe".into()),
        ErrorBatalla::Resultado(e) => (BATALLA_RESULTADO_INVALIDO, format!("resultado inválido: {e:?}")),
        ErrorBatalla::OtroResultado => (BATALLA_OTRO_RESULTADO, "la batalla ya se aplicó con otro resultado".into()),
    };
    Respuesta::rechazo(codigo, mensaje, v)
}

fn rechazo_de_union(e: ErrorUnion, v: u64) -> Respuesta {
    use rechazos::*;
    let (codigo, mensaje) = match e {
        ErrorUnion::NadieDeFuera => (BATALLA_NADIE_DE_FUERA, "en una batalla campal entre ejércitos no entra nadie de fuera".to_string()),
        ErrorUnion::SoloColumnasPersonales => (BATALLA_SOLO_PERSONALES, "una persecución solo admite columnas personales".into()),
        ErrorUnion::LadoObligatorio => (BATALLA_LADO_OBLIGATORIO, "en una persecución hay que elegir bando".into()),
        ErrorUnion::NadieAyudaALosBandidos => (BATALLA_NADIE_AYUDA_A_BANDIDOS, "nadie ayuda a los bandidos".into()),
        ErrorUnion::SinFaccion => (BATALLA_SIN_FACCION, "hace falta Facción para unirse a esta batalla".into()),
        ErrorUnion::NoCombateAqui => (BATALLA_NO_COMBATE_AQUI, "tu Facción no combate aquí".into()),
        ErrorUnion::LadoDistinto(l) => (BATALLA_LADO_DISTINTO, format!("a ti te toca el bando {l:?}")),
        ErrorUnion::HayQueEstarDentro => (BATALLA_INVALIDA, "para defender hay que estar dentro (haber entrado): a la puerta, en el mapa, solo se ataca".into()),
        ErrorUnion::HayQueEstarFuera => (BATALLA_INVALIDA, "para atacar hay que estar fuera, en el mapa: desde dentro de un lugar no se ataca".into()),
    };
    Respuesta::rechazo(codigo, mensaje, v)
}

fn sin_cambios(v: u64) -> Respuesta {
    Respuesta::sin_cambios(v)
}

/// Dónde está quien quiere unirse a una batalla respecto de lo que se disputa: en el mapa con su columna, dentro de la plaza, el pueblo o la avanzada que se disputa, o dentro de
/// cualquier otro lugar (Entrar con todo, 2026-10-22).
fn donde_esta(ubicacion: Ubicacion, contexto: &Contexto) -> Donde {
    match (ubicacion, contexto) {
        (Ubicacion::Columna(_), _) => Donde::Fuera,
        (Ubicacion::Asentamiento(a), Contexto::Asedio { asentamiento } | Contexto::Levantamiento { asentamiento, .. }) if a == *asentamiento => Donde::Dentro,
        (Ubicacion::Pueblo(x), Contexto::SaqueoPueblo { pueblo, .. }) if x == *pueblo => Donde::Dentro,
        (Ubicacion::Avanzada(x), Contexto::Avanzada { avanzada, .. }) if x == *avanzada => Donde::Dentro,
        (Ubicacion::Pueblo(x), Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Extractor(p) | EstructuraOcupable::Aldea(p), .. }) if x == *p => Donde::Dentro,
        (Ubicacion::Avanzada(x), Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Atalaya(a), .. }) if x == *a => Donde::Dentro,
        _ => Donde::EnOtroLugar,
    }
}

/// Una escuadra como entra en el ticket: con su nivel, su experiencia y su moral de `t`, el instante de abrir, y su formación (las familias las
/// pone `Nucleo::con_formaciones`).
fn escuadra_en_batalla(s: &Escuadra, t: Instante) -> EscuadraEnBatalla {
    EscuadraEnBatalla { id: s.id, tropa: s.tropa, dueno: Some(s.heroe), efectivos: s.cantidad, nivel: s.nivel, experiencia: s.experiencia, moral: s.moral_en(t), formacion: s.formacion, formaciones: 1 }
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// Una batalla por id, abierta o cerrada reciente.
    pub fn batalla(&self, id: u64) -> Option<&Batalla> {
        self.estado.batallas.batallas.get(&id)
    }

    /// Todas las batallas que conserva el estado, por id.
    pub fn batallas(&self) -> impl Iterator<Item = &Batalla> {
        self.estado.batallas.batallas.values()
    }

    /// Las batallas activas ahora (`convocando`, `asignada` o `en_curso` y dentro de plazo).
    pub fn batallas_activas(&self) -> impl Iterator<Item = &Batalla> {
        let t = self.estado.ahora;
        self.batallas().filter(move |b| b.activa(t))
    }

    /// Lo que lista `GET /batallas/pendientes`: las `convocando`, activas y fuera de convocatoria. Idempotente y sin efectos.
    pub fn batallas_pendientes(&self) -> Vec<u64> {
        let t = self.estado.ahora;
        self.batallas().filter(|b| b.pendiente_de_asignar(t)).map(|b| b.id).collect()
    }

    /// `GET /batallas/:id/ticket`: el ticket vigente, recuperable mientras la batalla siga en el estado (también una cerrada, durante la retención). Mientras
    /// dura la convocatoria de un asedio no se publica (`None`).
    pub fn ticket_publicado(&self, id: u64) -> Option<&Ticket> {
        self.batalla(id).filter(|b| !b.en_convocatoria(self.estado.ahora)).map(|b| &b.ticket)
    }

    /// `GET /batallas/:id/incorporaciones`: las incorporaciones vigentes, en orden de secuencia (sin las de quien salió).
    pub fn incorporaciones_vigentes(&self, id: u64) -> Vec<&combate::ciclo::Incorporacion> {
        self.batalla(id).map(|b| b.incorporaciones.iter().filter(|i| !b.salio(i.participante.heroe)).collect()).unwrap_or_default()
    }

    /// Lo que se bloquea ahora por las batallas activas (`bloqueosDe`).
    pub fn bloqueos(&self) -> Bloqueos {
        bloqueos_de(self.batallas(), self.estado.ahora)
    }

    /// La batalla activa que disputa una plaza, un pueblo o una avanzada (`Ubicacion::Asentamiento`, `Pueblo` o `Avanzada`), si la hay: es lo que el mapa enseña como «en asedio», para
    /// que desde fuera se vea y los neutrales y enemigos del dueño puedan unirse al ataque (`UnirseABatalla`). Su proyección al contrato es de la fase 4H.
    pub fn batalla_sobre(&self, lugar: Ubicacion) -> Option<&Batalla> {
        self.batallas_activas().find(|b| donde_esta(lugar, &b.ticket.contexto) == Donde::Dentro)
    }

    /// ¿Combate el héroe en alguna batalla activa? (Quien combate no sale del mundo hasta que acaba.)
    pub fn heroe_en_batalla(&self, heroe: u64) -> bool {
        self.batallas_activas().any(|b| b.heroes_que_combaten().any(|h| h == heroe))
    }

    /// ¿Tiene `heroe` alguna escuadra reservada para una batalla (la guarnición de una avanzada atacada, la escolta de una caravana en batalla), aunque él no combata?
    pub(super) fn tropa_en_batalla(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.escuadras.iter().any(|e| e.reserva_batalla.is_some()))
    }

    /// El `battleId` del contrato de una batalla: un UUID determinista del id de la partida ([`Nucleo::id_de_partida`]) y del id de la batalla.
    pub fn uuid_de_batalla(&self, id: u64) -> String {
        uuid_de_batalla(&self.id_de_partida(), id)
    }

    /// El `gameId` del contrato de batalla: el que fijó quien sirve la partida (paridad P4: el servicio lo guarda en `<datos>/partida.id`) o, sin él, el hash del mundo y la semilla
    /// (que no distinguen dos partidas con el mismo mundo y la misma semilla).
    pub fn id_de_partida(&self) -> String {
        self.id_partida.clone().unwrap_or_else(|| format!("{}:{}", self.mundo_hash, self.semilla))
    }

    /// Fija el `gameId` de la partida (antes de servirla: cambia el `battleId` de las batallas).
    pub fn fijar_id_de_partida(&mut self, id: impl Into<String>) {
        self.id_partida = Some(id.into());
    }

    /// Inversa de [`Nucleo::uuid_de_batalla`]: el id de la partida de un `battleId`, si es de esta partida.
    pub fn id_de_batalla(&self, uuid: &str) -> Option<u64> {
        let hex = uuid.rsplit('-').take(2).collect::<Vec<_>>();
        let id = u64::from_str_radix(&format!("{}{}", hex.get(1)?, hex.first()?), 16).ok()?;
        (self.uuid_de_batalla(id) == uuid).then_some(id)
    }

    /// El token del propio jugador (§8.7). `NoExiste` si la batalla no está activa, `NoCombate` si el héroe no combate en ella, `SinToken` mientras no haya
    /// asignación o token para él.
    pub fn token_de_jugador(&self, heroe: u64, batalla: u64) -> TokenDeJugador {
        let Some(b) = self.batalla(batalla).filter(|b| b.activa(self.estado.ahora)) else { return TokenDeJugador::NoExiste };
        if b.participante(heroe).is_none() {
            return TokenDeJugador::NoCombate;
        }
        match b.asignacion.as_ref().and_then(|a| a.tokens.iter().find(|t| t.heroe == heroe).map(|t| (a, t))) {
            Some((a, t)) => TokenDeJugador::Token { instancia: a.instancia.clone(), token: t.token.clone(), expira_en: t.expira_en },
            None => TokenDeJugador::SinToken,
        }
    }

    /// Las batallas que salieron del estado al cumplir su retención (§3.3), en un núcleo sin persistencia (con ella van al histórico, [`HISTORICO_DE_BATALLAS`]). Se vacía al
    /// leer; no es estado: lo no recogido al cerrar el proceso se pierde.
    pub fn tomar_batallas_retiradas(&mut self) -> Vec<Batalla> {
        std::mem::take(&mut self.retiradas)
    }

    // ───────────────────────────── El candado de las órdenes ─────────────────────────────

    /// `tocaLoBloqueado` (§5): ¿choca la orden con algo que está en una batalla activa? Un héroe que combate no hace nada más, ni quien está dentro de una plaza
    /// asediada, salvo para salir (cuarta ronda); nadie apunta a una columna, caravana, plaza, pueblo o campamento bloqueados. Marchar hacia una plaza asediada sí se puede. La administración y
    /// las órdenes de §5.1 no lo llevan. Una orden rechazada no deja rastro.
    pub(super) fn rechazo_por_batalla(&self, t: Instante, p: &Peticion) -> Option<Respuesta> {
        if p.admin || !p.comando.lleva_candado() || self.batallas_activas().next().is_none() {
            return None;
        }
        let bloqueos = bloqueos_de(self.batallas(), t);
        let Implicados { heroes, ejercitos, caravanas, mut asentamientos, mut pueblos, mut avanzadas, campamentos } = p.comando.implicados();
        // Quien está dentro del lugar disputado y no se ha unido a la defensa solo puede salir (cuarta ronda): la orden de salir no toca el lugar ni cuenta el estar dentro; solo la detiene
        // combatir (quien se unió a la defensa no sale hasta que acaba).
        // Aceptar o rechazar un trueque toca las dos plazas del acuerdo, y cancelar una orden de mercado, la suya: como al proponerlo o colocarla (decisión del
        // autor del 2026-11-29, hallazgo 51).
        let comercio = &self.estado.comercio;
        match &p.comando {
            Comando::AceptarTrueque { acuerdo } | Comando::RechazarTrueque { acuerdo } | Comando::RetirarTrueque { acuerdo } => {
                asentamientos.extend(comercio.posicion_acuerdo(*acuerdo).map(|i| &comercio.acuerdos[i]).into_iter().flat_map(|a| [a.a as u64, a.b as u64]));
            }
            Comando::CancelarOrdenMercado { orden } => asentamientos.extend(comercio.libro.buscar(*orden).map(|o| o.asentamiento as u64)),
            _ => {}
        }
        let salida = p.comando.es_salida_de_lugar();
        if salida {
            (asentamientos, pueblos, avanzadas) = Default::default();
        }
        // Un héroe dentro de la plaza asediada, del pueblo saqueado o de la avanzada atacada tampoco da otras órdenes.
        let heroe_bloqueado = |id: u64| {
            let dentro = self.heroe(id).map(|h| h.heroe.presencia.ubicacion);
            let plaza = match dentro {
                Some(Ubicacion::Asentamiento(a)) => Some(a),
                _ => None,
            };
            bloqueos.heroes.contains(&id)
                || (!salida
                    && (bloqueos.heroe_bloqueado(id, plaza) || matches!(dentro, Some(Ubicacion::Pueblo(x)) if bloqueos.pueblos.contains(&x)) || matches!(dentro, Some(Ubicacion::Avanzada(x)) if bloqueos.avanzadas.contains(&x))))
        };
        let actor = self.heroe_de_cuenta(&p.actor).map(|h| h.heroe.id);
        let choca = actor.into_iter().chain(heroes).any(heroe_bloqueado)
            || asentamientos.iter().any(|a| bloqueos.asentamientos.contains(&(*a as u32)))
            || ejercitos.iter().any(|e| bloqueos.ejercitos.contains(e))
            || caravanas.iter().any(|c| bloqueos.caravanas.contains(c))
            || pueblos.iter().any(|x| bloqueos.pueblos.contains(x))
            || avanzadas.iter().any(|x| bloqueos.avanzadas.contains(x))
            || campamentos.iter().any(|c| bloqueos.campamentos.contains(&(*c as u32)));
        choca.then(|| Respuesta::rechazo(rechazos::BATALLA_BLOQUEADO, "lo que tocas está en una batalla: ni se mueve ni recibe órdenes hasta que acabe", self.estado.version))
    }

    // ───────────────────────────── Abrir ─────────────────────────────

    /// Los héroes sanos de una columna con las escuadras suyas que lleva en ella y que tienen efectivos (Doc 5.15.1, 5.16.4).
    fn heroes_de_columna(&self, columna: u64, t: Instante) -> Vec<Participante> {
        let e = &self.estado.ejercitos[&columna];
        e.columna
            .participantes
            .iter()
            .filter_map(|p| self.heroe(p.heroe))
            .filter(|h| !h.heroe.esta_herido(t))
            .map(|h| {
                let suyas = h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Ejercito(columna) && s.con_soldados());
                self.participante(h, suyas.map(|s| escuadra_en_batalla(s, t)).collect())
            })
            .collect()
    }

    fn participante(&self, h: &HeroeNucleo, escuadras: Vec<EscuadraEnBatalla>) -> Participante {
        let escuadras = escuadras.into_iter().map(|e| self.con_formaciones(e)).collect();
        Participante { heroe: h.heroe.id, faccion: h.faccion, controlador: h.heroe.controlador, escuadras }
    }

    /// Las familias de formación que permite la tecnología de una Facción; sin Facción, las que no piden tecnología (Heroe_Y_Tropa §10.4).
    pub(crate) fn formaciones_de_faccion(&self, faccion: Option<u32>) -> u32 {
        self.estado.reglas.economia.militar.formaciones.mascara(|tec| faccion.is_some_and(|f| self.estado.tiene_tecnologia(f, tec)))
    }

    /// Una escuadra del ticket con las familias que le permite la Facción de su dueño en este instante (sin dueño, las que no piden tecnología) y su
    /// elegida, o la de reposo si ya no está permitida.
    fn con_formaciones(&self, e: EscuadraEnBatalla) -> EscuadraEnBatalla {
        let faccion = e.dueno.and_then(|h| self.estado.militar.heroes.get(&h)).and_then(|h| h.faccion);
        let formaciones = self.formaciones_de_faccion(faccion);
        e.con_formaciones(formaciones)
    }

    fn bando_de_columna(&self, columna: u64, t: Instante) -> BandoDeTicket {
        BandoDeTicket::nuevo(self.estado.ejercitos[&columna].columna.faccion, self.heroes_de_columna(columna, t), vec![])
    }

    /// Las caravanas que lleva una columna, del lado `lado` de la batalla: las comerciales adjuntas (con sus carros) y la de fundación (un carro).
    fn caravanas_de_columna(&self, columna: u64, lado: Lado) -> Vec<CaravanaEnBatalla> {
        let comerciales = self.estado.ejercitos[&columna].caravanas_adjuntas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| CaravanaEnBatalla { id: k.id, carros: k.carros.len(), lado, clase: ClaseCaravana::Comercial });
        let fundacion = self.estado.fundacion.de_columna(columna).map(|id| CaravanaEnBatalla { id, carros: 1, lado, clase: ClaseCaravana::Fundacion });
        comerciales.chain(fundacion).collect()
    }

    /// Una batalla campal (entre ejércitos) o una persecución (entre columnas personales). Si alguno de los dos ejércitos lleva una caravana de fundación es una batalla de caravana con
    /// todas las caravanas de los dos bandos, cada una del lado de su ejército (DISENO_CARAVANAS 9.5); aguante si el punto es zona del dueño del atacado o de un aliado suyo, disputa si no.
    pub(super) fn apertura_de_columna(&self, t: Instante, heroe: u64, id: u64, x: u64) -> Apertura {
        let punto = self.estado.ejercitos[&x].posicion_en(t);
        let solitarios = self.estado.ejercitos[&id].columna.tipo == TipoColumna::Personal;
        let caravanas = [self.caravanas_de_columna(id, Lado::Atacante), self.caravanas_de_columna(x, Lado::Defensor)].concat();
        let (contexto, bloqueadas) = if caravanas.iter().any(|k| k.clase == ClaseCaravana::Fundacion) {
            let modalidad = combate::caravana::modalidad_de(self.zona_en(punto, self.estado.ejercitos[&x].columna.faccion));
            let ids = caravanas.iter().map(|k| k.id).collect();
            (Contexto::Caravana { caravanas, punto, modalidad }, ids)
        } else {
            (Contexto::CampoAbierto { punto, solitarios }, vec![])
        };
        Apertura {
            contexto,
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: self.bando_de_columna(x, t),
            bloqueo: Bloqueo { ejercitos: vec![id, x], caravanas: bloqueadas, ..Default::default() },
            plaza: None,
        }
    }

    /// Contra una caravana defiende su escolta cedida y, sin escolta, sus carreteros, que no son de nadie (Doc 3.10, 5.15.4).
    pub(super) fn apertura_de_caravana(&self, t: Instante, heroe: u64, id: u64, x: u64, punto: Punto, modalidad: Modalidad) -> Apertura {
        let k = self.estado.comercio.caravana(x).expect("existe");
        let escolta: Vec<EscuadraEnBatalla> = k.escolta.iter().filter_map(|c| self.escuadra(c.id).map(|(_, s)| s)).filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t)).collect();
        // Los mercenarios que van en ella defienden con su columna entera: sus héroes con su tropa y su columna en el bloqueo.
        let columnas_mercenarias = self.columnas_de_la_escolta(x);
        let mercenarios: Vec<Participante> = columnas_mercenarias.iter().flat_map(|&c| self.heroes_de_columna(c, t)).collect();
        let sin_heroe = if escolta.is_empty() && mercenarios.is_empty() {
            let (tropa, efectivos) = self.estado.reglas.economia.combate.batalla.carreteros;
            vec![EscuadraEnBatalla::sin_dueno(SIN_ID, tropa, efectivos)]
        } else {
            escolta
        };
        let faccion = self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion);
        Apertura {
            contexto: Contexto::Caravana { caravanas: vec![CaravanaEnBatalla { id: x, carros: k.carros.len(), lado: Lado::Defensor, clase: ClaseCaravana::Comercial }], punto, modalidad },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(faccion, mercenarios, sin_heroe),
            bloqueo: Bloqueo { ejercitos: std::iter::once(id).chain(columnas_mercenarias).collect(), caravanas: vec![x], ..Default::default() },
            plaza: None,
        }
    }

    /// La Caravana de Fundación que vuelve sola (decisión del autor del 2026-10-24): una batalla de caravana como la de una comercial, con un solo carro —la caravana entera,
    /// `car-N:0`, con lo que costó— y los carreteros de defensa (no lleva escolta). Lo que pierde si gana el atacante lo decide `Nucleo::caer_fundacion`.
    pub(super) fn apertura_de_fundacion(&self, t: Instante, heroe: u64, id: u64, x: u64, punto: Punto, modalidad: Modalidad) -> Apertura {
        let (tropa, efectivos) = self.estado.reglas.economia.combate.batalla.carreteros;
        Apertura {
            contexto: Contexto::Caravana { caravanas: vec![CaravanaEnBatalla { id: x, carros: 1, lado: Lado::Defensor, clase: ClaseCaravana::Fundacion }], punto, modalidad },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(self.estado.fundacion.caravanas[&x].faccion, vec![], vec![EscuadraEnBatalla::sin_dueno(SIN_ID, tropa, efectivos)]),
            bloqueo: Bloqueo { ejercitos: vec![id], caravanas: vec![x], ..Default::default() },
            plaza: None,
        }
    }

    /// Contra un campamento de bandidos el bando defensor va vacío: el ticket solo dice que es un campamento y de qué nivel (`ContextoCampamentoBandidos.nivel`,
    /// en la proyección), y lo que hay dentro —sus escuadras, sus banderas y dónde forman— lo pone Conquest con la plantilla de ese nivel (autor, 2026-12-03).
    pub(super) fn apertura_de_campamento(&self, t: Instante, heroe: u64, id: u64, x: u64) -> Apertura {
        let c = &self.estado.combate.bandidos[&x];
        Apertura {
            contexto: Contexto::CampamentoBandidos { campamento: x as u32, punto: c.posicion },
            punto: c.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo: Bloqueo { ejercitos: vec![id], campamento: Some(x as u32), ..Default::default() },
            plaza: None,
        }
    }

    /// ¿Se jugó ya (y se conserva) en Unity el acoso de este campamento a esta columna? Al volver al espacio tras la batalla la columna sigue en el radio del campamento y, por el
    /// redondeo de su posición, puede contar como una entrada nueva: sin esto los bandidos la acosarían otra vez, y otra, cada vez que acabara una batalla.
    pub(super) fn acoso_ya_jugado(&self, campamento: u64, columna: u64) -> bool {
        self.batallas().any(|b| b.iniciada_por == SIN_HEROE && b.bloqueo.campamento == Some(campamento as u32) && b.bloqueo.ejercitos.contains(&columna))
    }

    /// El saqueo del campamento `campamento` a `caravanas` (las que son presa) y a la Caravana de Fundación `fundacion` de la columna, si es presa, en `punto`, donde se paran (Orden_Publico §7.6): una batalla de
    /// contexto `SaqueoCaravana` con convocatoria, en la que atacan los bandidos (sin escuadras: su composición es del servidor de batallas, que recibe el nivel) y defienden la escolta de la caravana suelta (la tropa
    /// cedida y los mercenarios con la orden de guardarla, no la guarnición de la plaza) o la columna que las lleva adjuntas, más quien se una. Se juega como una batalla de caravana (decisión del autor del
    /// 2026-12-13): todos sus carros están en juego, la de fundación con su único carro, y el resultado dice de quién es cada uno. Nadie inicia la batalla (`SIN_HEROE`): ningún jugador puede cancelarla. La modalidad
    /// es la de la zona donde está.
    pub(super) fn apertura_de_saqueo(&self, t: Instante, campamento: u64, columna: Option<u64>, caravanas: &[u64], fundacion: Option<u64>, punto: Punto) -> Apertura {
        let (defensor, ejercitos) = match columna {
            Some(c) => (self.bando_de_columna(c, t), vec![c]),
            None => {
                let k = self.estado.comercio.caravana(caravanas[0]).expect("es presa");
                let cedida = k.escolta.iter().filter_map(|c| self.escuadra(c.id).map(|(_, s)| s)).filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t)).collect();
                let columnas: Vec<u64> = self.columnas_de_la_escolta(k.id).into_iter().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| !e.en_batalla)).collect();
                let mercenarios = columnas.iter().flat_map(|&c| self.heroes_de_columna(c, t)).collect();
                (BandoDeTicket::nuevo(self.estado.asentamientos.get(&(k.origen as u64)).map(|a| a.faccion), mercenarios, cedida), columnas)
            }
        };
        let comerciales = caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| CaravanaEnBatalla { id: k.id, carros: k.carros.len(), lado: Lado::Defensor, clase: ClaseCaravana::Comercial });
        let en_juego = comerciales.chain(fundacion.map(|x| CaravanaEnBatalla { id: x, carros: 1, lado: Lado::Defensor, clase: ClaseCaravana::Fundacion })).collect();
        let modalidad = combate::caravana::modalidad_de(self.zona_en(punto, defensor.faccion));
        Apertura {
            contexto: Contexto::SaqueoCaravana { campamento: campamento as u32, nivel: self.estado.combate.bandidos[&campamento].nivel, caravanas: en_juego, punto, modalidad },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor,
            bloqueo: Bloqueo { ejercitos, caravanas: caravanas.iter().copied().chain(fundacion).collect(), campamento: Some(campamento as u32), ..Default::default() },
            plaza: None,
        }
    }

    /// El intento de ocupación de `estructura`, de una plaza de la Facción `faccion` (Orden_Publico §8.3, decisión 11): una batalla de contexto `IntentoOcupacion` con convocatoria, en la que atacan los rebeldes
    /// (sin escuadras: su composición es del servidor de batallas, que recibe la gravedad) y defienden de oficio la guarnición de serie (sin dueño) y la de jugadores, sin su héroe; los héroes de dentro y los de
    /// la Facción y sus aliadas se unen ellos (`UnirseABatalla`). Nadie inicia la batalla (`SIN_HEROE`): ningún jugador puede cancelarla. La estructura queda reservada hasta el final.
    pub(super) fn apertura_de_intento(&self, t: Instante, estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8, faccion: u32, punto: Punto) -> Apertura {
        let (serie, jugadores, bloqueo) = match estructura {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => {
                let serie = self.estado.combate.guarniciones.get(&x).map(|g| &g.escuadra).into_iter().collect::<Vec<_>>();
                (serie, self.guarnicion_de_jugadores_de_pueblo(x), Bloqueo { pueblo: Some(x), ..Default::default() })
            }
            EstructuraOcupable::Atalaya(x) => (self.guarnicion_de_serie_de_avanzada(x).iter().collect(), self.guarnicion_de_jugadores_de_avanzada(x), Bloqueo { avanzada: Some(x), ..Default::default() }),
        };
        let serie = serie.into_iter().filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        let jugadores = jugadores.into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        Apertura {
            contexto: Contexto::IntentoOcupacion { estructura, nivel, nivel_plaza, gravedad, punto },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], serie.chain(jugadores).collect()),
            bloqueo,
            plaza: None,
        }
    }

    /// El levantamiento de la plaza `plaza` (Orden_Publico §9.3): una batalla de contexto `Levantamiento` con convocatoria, en la que atacan los rebeldes (sin escuadras: su composición es del servidor de batallas) y
    /// defiende de oficio la guarnición de la plaza; los héroes de dentro, de la Facción y sus aliadas, se unen ellos. Nadie la inicia (`SIN_HEROE`) y la plaza queda reservada hasta el final.
    pub(super) fn apertura_de_levantamiento(&self, t: Instante, plaza: u64, nivel_plaza: u32, gravedad: u8, campamentos: Vec<u8>, faccion: u32, punto: Punto) -> Apertura {
        let guarnicion = self.escuadras_de_guarnicion(plaza).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        Apertura {
            contexto: Contexto::Levantamiento { asentamiento: plaza as u32, nivel_plaza, gravedad, campamentos, punto },
            punto,
            iniciada_por: SIN_HEROE,
            atacante: BandoDeTicket::nuevo(None, vec![], vec![]),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], guarnicion.collect()),
            bloqueo: Bloqueo { asentamiento: Some(plaza as u32), ..Default::default() },
            plaza: Some(self.plaza_congelada(plaza)),
        }
    }

    /// La lucha de los héroes de la columna `columna` contra los rebeldes de `estructura` (Orden_Publico §8.4): la abre `heroe` con «Recuperar» (`recuperacion`: convocatoria de 30 s) o por atacar un enemigo de la dueña la
    /// estructura ocupada. Defienden los rebeldes, sin escuadras ni héroes (los compone el servidor de batalla con la `gravedad`); nadie de la dueña los defiende. La estructura queda reservada hasta el final.
    pub(super) fn apertura_contra_rebeldes(&self, t: Instante, heroe: u64, columna: u64, estructura: EstructuraOcupable, nivel: u32, nivel_plaza: u32, gravedad: u8, punto: Punto, recuperacion: bool) -> Apertura {
        let bloqueo = match estructura {
            EstructuraOcupable::Extractor(x) | EstructuraOcupable::Aldea(x) => Bloqueo { ejercitos: vec![columna], pueblo: Some(x), ..Default::default() },
            EstructuraOcupable::Atalaya(x) => Bloqueo { ejercitos: vec![columna], avanzada: Some(x), ..Default::default() },
        };
        Apertura {
            contexto: Contexto::ContraRebeldes { estructura, nivel, nivel_plaza, gravedad, punto, recuperacion },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(columna, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo,
            plaza: None,
        }
    }

    /// La retoma de la plaza tomada `plaza` por el ejército `columna` de `heroe` (Orden_Publico §10.5): defienden los rebeldes, sin escuadras ni héroes (los compone el servidor de batalla con el nivel fijado al quedar
    /// tomada, tras las murallas de la plaza, que viaja congelada); quien la lanza la cancela durante la convocatoria. La plaza queda reservada hasta el final.
    pub(super) fn apertura_de_retoma(&self, t: Instante, heroe: u64, columna: u64, plaza: u64, nivel_plaza: u32, punto: Punto) -> Apertura {
        Apertura {
            contexto: Contexto::Retoma { asentamiento: plaza as u32, nivel_plaza, punto },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(columna, t),
            defensor: BandoDeTicket::nuevo(None, vec![], vec![]),
            bloqueo: Bloqueo { ejercitos: vec![columna], asentamiento: Some(plaza as u32), ..Default::default() },
            plaza: Some(self.plaza_congelada(plaza)),
        }
    }

    /// En un asedio defiende de oficio solo la guarnición sin héroe (Doc 5.15.1, 5.15.3). Los residentes y los amigos que están **dentro** (la Facción dueña, aliados, vasallos) no
    /// entran de oficio: se unen ellos con `UnirseABatalla`, durante la convocatoria o después (2026-10-22, tercera ronda). Sin nadie más, se juega igual.
    pub(super) fn apertura_de_asedio(&self, t: Instante, heroe: u64, id: u64, plaza: u64) -> Apertura {
        let a = &self.estado.asentamientos[&plaza];
        let guarnicion = self.escuadras_de_guarnicion(plaza).into_iter().filter(|s| s.con_soldados());
        Apertura {
            contexto: Contexto::Asedio { asentamiento: plaza as u32 },
            punto: a.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(a.faccion), vec![], guarnicion.map(|s| escuadra_en_batalla(s, t)).collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], asentamiento: Some(plaza as u32), ..Default::default() },
            plaza: Some(self.plaza_congelada(plaza)),
        }
    }

    /// El mapa de un asedio (`SettlementBattleSnapshot`, Batalla_Unity_Ciclo §3.3): los edificios internos de la plaza y los recintos con solo las celdas en pie, tal como están al abrir. La
    /// posición de cada edificio es el centro de su huella en milésimas de unidad local, y su huella, en celdas con la rotación ya aplicada.
    fn plaza_congelada(&self, plaza: u64) -> PlazaCongelada {
        let a = &self.estado.asentamientos[&plaza];
        let celda = trazado::CELDA_UL;
        let edificios = self.vista_ciudad(plaza).into_iter().flat_map(|v| v.piezas).filter_map(|p| {
            let e = a.economia.edificio(p.id)?;
            Some(EdificioCongelado { id: p.id, tipo: p.tipo.nombre().to_owned(), centro: p.centro, ancho: (p.rect.ancho / celda) as u32, alto: (p.rect.alto / celda) as u32, nivel_interno: e.nivel_interno, estado: e.estado, danado: e.danado })
        });
        let recintos = self.recintos_en_pie(plaza).into_iter().map(|r| RecintoCongelado { id: r.id, nivel: r.nivel, celdas: r.celdas });
        PlazaCongelada { layout_version: trazado::LAYOUT_VERSION, unidades_por_celda: celda as u32, edificios: edificios.collect(), recintos: recintos.collect() }
    }

    /// Quien se une a defender desde dentro, con lo que lleva encima: el residente en su plaza, las escuadras de su loadout activo que tiene en el campamento; el resto (un visitante,
    /// o un residente dentro de un pueblo o una avanzada), las de la columna con la que entró. Su liderazgo ya dice cuántas lleva.
    fn defensor_de_dentro(&self, t: Instante, h: &HeroeNucleo, dentro: Ubicacion) -> Participante {
        let en_su_plaza = matches!(dentro, Ubicacion::Asentamiento(a) if h.heroe.residencia == Some(Residencia::Asentamiento(a)));
        let escuadras = if en_su_plaza { loadout_en_el_campamento(h) } else { de_su_columna(h) };
        self.participante(h, escuadras.into_iter().map(|s| escuadra_en_batalla(s, t)).collect())
    }

    /// El saqueo de un pueblo: defienden de oficio la guarnición de serie de mineros (sin dueño) y la Facción de la plaza madre; los de dentro se unen ellos (`UnirseABatalla`). Su
    /// escuadra ya existe (nace al primer ataque); si está a 0 esperando su reposición y nadie se une, el pueblo no tiene defensores.
    pub(super) fn apertura_de_pueblo(&self, t: Instante, heroe: u64, id: u64, pueblo: u64, madre: u64, punto: Punto) -> Apertura {
        let g = &self.estado.combate.guarniciones[&pueblo].escuadra;
        let mineros = Some(g).filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        // La guarnición de jugadores (Economia_Construccion §14.0.1): escuadras de ciudadanos de la Facción, sin su héroe (la maneja la IA).
        let jugadores = self.guarnicion_de_jugadores_de_pueblo(pueblo).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        let faccion = self.estado.asentamientos[&madre].faccion;
        Apertura {
            contexto: Contexto::SaqueoPueblo { pueblo, punto },
            punto,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], mineros.into_iter().chain(jugadores).collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], pueblo: Some(pueblo), ..Default::default() },
            plaza: None,
        }
    }

    /// El ataque a una avanzada se juega como un asedio, sin convocatoria: defienden de oficio la guarnición de serie (sin dueño), la de jugadores (escuadras de los héroes residentes
    /// de la madre, sin su héroe: la maneja la IA) y la Facción de la plaza madre; los de dentro se unen ellos (`UnirseABatalla`). La guarnición de serie ya existe (nace al primer
    /// ataque).
    pub(super) fn apertura_de_avanzada(&self, t: Instante, heroe: u64, id: u64, avanzada: u64, madre: u64) -> Apertura {
        let (_, v) = self.avanzada(avanzada).expect("existe");
        let serie = self.guarnicion_de_serie_de_avanzada(avanzada).iter().filter(|s| s.con_soldados()).map(|s| EscuadraEnBatalla { dueno: None, ..escuadra_en_batalla(s, t) });
        let jugadores = self.guarnicion_de_jugadores_de_avanzada(avanzada).into_iter().filter(|s| s.con_soldados()).map(|s| escuadra_en_batalla(s, t));
        let faccion = self.estado.asentamientos[&madre].faccion;
        Apertura {
            contexto: Contexto::Avanzada { avanzada, etapa: v.etapa, punto: v.posicion },
            punto: v.posicion,
            iniciada_por: heroe,
            atacante: self.bando_de_columna(id, t),
            defensor: BandoDeTicket::nuevo(Some(faccion), vec![], serie.chain(jugadores).collect()),
            bloqueo: Bloqueo { ejercitos: vec![id], avanzada: Some(avanzada), ..Default::default() },
            plaza: None,
        }
    }

    /// Abre la batalla en `convocando` con el ticket congelado: reserva las escuadras con dueño, aparta las columnas y caravanas, programa sus plazos y la
    /// cuenta. Devuelve su id. La orden que la abre ya comprobó todo y declaró la guerra, si hacía falta.
    pub(super) fn abrir_batalla(&mut self, t: Instante, mut ap: Apertura) -> u64 {
        let cr = self.estado.reglas.economia.combate.clone();
        let id = self.nuevo_id();
        // Lo que no es de nadie (carreteros, bandidos) no está en ningún héroe, pero el resultado tiene que cubrirlo: lleva un id de la partida.
        for e in ap.atacante.sin_heroe.iter_mut().chain(ap.defensor.sin_heroe.iter_mut()).filter(|e| e.id == SIN_ID) {
            e.id = self.nuevo_id();
        }
        // Las escuadras sin héroe (guarnición, escolta, bandidos, carreteros) con las familias de formación de su dueño; las de los participantes ya
        // las llevan (`participante`).
        for bando in [&mut ap.atacante, &mut ap.defensor] {
            let sin_heroe = std::mem::take(&mut bando.sin_heroe);
            bando.sin_heroe = sin_heroe.into_iter().map(|e| self.con_formaciones(e)).collect();
        }
        // Un bando con humanos va al ticket en el orden de entrada (Combate §3.1), el que vale al abrir: Unity no recorta y su cola coge los primeros. Sin humanos, como venía.
        for bando in [&mut ap.atacante, &mut ap.defensor] {
            if bando.participantes.iter().any(|p| p.controlador == Controlador::Humano) {
                let candidato = |p: &Participante| {
                    let h = &self.heroe(p.heroe)?.heroe;
                    let suyas: Vec<&Escuadra> = h.escuadras.iter().filter(|s| p.escuadras.iter().any(|e| e.id == s.id)).collect();
                    Some(Candidato::de(&cr, h, &suyas, self.puesto_en_sequito(h.id)))
                };
                let orden = orden_de_entrada(&bando.participantes.iter().filter_map(candidato).collect::<Vec<_>>());
                bando.participantes.sort_by_key(|p| orden.iter().position(|&h| h == p.heroe));
            }
        }
        let ticket = Ticket { plaza: ap.plaza, ..Ticket::nuevo(&cr, ap.contexto, ap.atacante, ap.defensor) };
        let mut b = Batalla::abrir(&cr, id, ap.iniciada_por, ap.punto, ticket, ap.bloqueo, t);
        // Nada del ticket está ya en otra batalla: quien llama lo comprueba con los candados (revisión del 2026-11-29, hallazgo 108: si no, la segunda batalla pisaría el candado de
        // la primera y su resultado reviviría a los caídos de la otra).
        debug_assert!(b.escuadras_con_candado().iter().all(|&s| self.escuadra(s).is_none_or(|(_, x)| x.reserva_batalla.is_none())), "una escuadra del ticket ya está en otra batalla");
        debug_assert!(b.bloqueo.ejercitos.iter().all(|c| self.estado.ejercitos.get(c).is_none_or(|e| !e.en_batalla)), "una columna del ticket ya está en otra batalla");
        // Antes de apartar las columnas, que pierden su plan.
        b.procedencias = self.procedencias_de(t, &b);
        self.reservar(&b.escuadras_con_candado(), Some(id));
        for c in &b.bloqueo.ejercitos {
            self.apartar_columna(t, *c);
        }
        for k in &b.bloqueo.caravanas {
            self.apartar_caravana(t, *k);
        }
        self.estado.batallas.batallas.insert(id, b);
        self.tr.tocar(Clase::Batalla, id);
        self.tocar_lo_disputado(id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, Hecho::Abierta, None);
        self.batalla_abierta(id);
        id
    }

    /// El ejército atacado, solo en una batalla de ejército contra ejército: la campal o la persecución, y la de caravana donde un ejército lleva la de fundación (sin ella, la de caravana es
    /// una caravana sola, cuyo `ejercitos[1..]` son sus columnas mercenarias, o un campamento de bandidos). Es el segundo del bloqueo.
    fn ejercito_atacado(b: &Batalla) -> Option<u64> {
        let hay_dos = match &b.ticket.contexto {
            Contexto::CampoAbierto { .. } => true,
            Contexto::Caravana { caravanas, .. } => b.bloqueo.campamento.is_none() && caravanas.iter().any(|k| k.clase == ClaseCaravana::Fundacion),
            _ => false,
        };
        b.bloqueo.ejercitos.get(1).copied().filter(|_| hay_dos)
    }

    /// De dónde llegaba cada bando (atacante, defensor) al abrir, para el recorte del lugar (entrada 78). Campo abierto, caravana y el atacante de un campamento de bandidos; lo que no se mueve
    /// sobre un plan (un campamento de bandidos, una caravana parada) no tiene procedencia.
    fn procedencias_de(&self, t: Instante, b: &Batalla) -> [Option<Punto>; 2] {
        let columna = |id: Option<&u64>| id.and_then(|id| self.estado.ejercitos.get(id)).and_then(|e| super::lugar::procedencia_en(&e.plan, t));
        let caravana = |id: Option<&u64>| {
            let id = *id?;
            match self.estado.comercio.caravana(id) {
                Some(k) if k.estado == comercio::caravana::EstadoCaravana::Adjunta => self.estado.ejercitos.values().find(|e| e.caravanas_adjuntas.contains(&id)).and_then(|e| super::lugar::procedencia_en(&e.plan, t)),
                Some(k) => k.plan.as_ref().and_then(|p| super::lugar::procedencia_en(p, t)),
                None => match &self.estado.fundacion.caravanas.get(&id)?.situacion {
                    crate::estado_fundacion::Situacion::Retornando(p) => super::lugar::procedencia_en(p, t),
                    _ => None,
                },
            }
        };
        let ej = &b.bloqueo.ejercitos;
        match &b.ticket.contexto {
            Contexto::CampoAbierto { .. } => [columna(ej.first()), columna(ej.get(1))],
            // Contra un campamento: el atacante llega por su plan; el campamento no se mueve (va en el centro del campo, en Conquest).
            Contexto::CampamentoBandidos { .. } => [columna(ej.first()), None],
            // El saqueo: atacan los bandidos de un campamento y defiende la caravana, suelta o con la columna que la lleva.
            Contexto::SaqueoCaravana { .. } => [None, match b.bloqueo.ejercitos.first().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| e.caravanas_adjuntas.iter().any(|k| b.bloqueo.caravanas.contains(k)) || self.estado.fundacion.de_columna(e.id).is_some())) {
                Some(c) => columna(Some(c)),
                None => caravana(b.bloqueo.caravanas.first()),
            }],
            // La procedencia del defensor: la del ejército atacado si lo hay, o la de la primera caravana defensora.
            Contexto::Caravana { caravanas, .. } => {
                let defensora = caravanas.iter().find(|k| k.lado == Lado::Defensor).map(|k| k.id);
                [columna(ej.first()), match Self::ejercito_atacado(b) { Some(e) => columna(Some(&e)), None => caravana(defensora.as_ref()) }]
            }
            _ => [None, None],
        }
    }

    /// La orden de atacar abre la batalla en lugar de resolver el combate: declara la guerra, si hacía falta y todo lo demás ya valía, y la abre.
    pub(super) fn abrir_batalla_de_ataque(&mut self, t: Instante, ap: Apertura, guerra: Option<(u32, u32)>) {
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        self.abrir_batalla(t, ap);
    }

    // ───────────────────────────── Ayudas ─────────────────────────────

    /// Pone (`Some`) o quita (`None`) el candado `reservaBatalla` a las escuadras de los héroes indicadas.
    fn reservar(&mut self, escuadras: &[u64], batalla: Option<u64>) {
        for h in self.estado.militar.heroes.values_mut() {
            if h.heroe.escuadras.iter().any(|s| escuadras.contains(&s.id)) {
                self.tr.tocar(Clase::Heroe, h.heroe.id);
            }
            for s in h.heroe.escuadras.iter_mut().filter(|s| escuadras.contains(&s.id)) {
                s.reserva_batalla = batalla;
            }
        }
    }

    fn escuadra_mut(&mut self, id: u64) -> Option<&mut Escuadra> {
        let h = self.estado.militar.heroes.values_mut().find(|h| h.heroe.escuadras.iter().any(|e| e.id == id))?;
        self.tr.tocar(Clase::Heroe, h.heroe.id);
        h.heroe.escuadra_mut(id)
    }

    /// Reprograma los plazos de la batalla con una generación nueva: el fin de la convocatoria (si aún no pasó), el vencimiento de su estado y, cerrada, su
    /// retirada.
    fn programar_batalla(&mut self, id: u64) {
        let t = self.estado.ahora;
        let Some(b) = self.estado.batallas.batallas.get(&id) else { return };
        let (cerrada, expira_en, convocatoria, retirada) = (b.cerrada(), b.expira_en, b.convocatoria_hasta, b.cerrada_en.unwrap_or(t) + self.estado.reglas.economia.combate.batalla.conservar_cerradas);
        let entidad = entidad_batalla(id);
        self.estado.generaciones.subir(entidad);
        let clave = self.estado.generaciones.clave(entidad);
        if cerrada {
            self.estado.cola.programar(retirada, PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::Retira));
            self.tocar_lo_disputado(id);
            return;
        }
        if let Some(h) = convocatoria.filter(|&h| h > t) {
            self.estado.cola.programar(h, PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::FinConvocatoria));
        }
        self.estado.cola.programar(expira_en.max(t), PRIO_BATALLA, clave, Carga::Batalla(SucesoBatalla::Vence));
    }

    /// Marca lo que la batalla disputa (la plaza asediada, el pueblo saqueado o la avanzada atacada): su `batalla_id` cambia al abrirse la batalla y al cerrarse.
    fn tocar_lo_disputado(&mut self, id: u64) {
        let Some(b) = self.estado.batallas.batallas.get(&id) else { return };
        let (plaza, pueblo, avanzada) = (b.bloqueo.asentamiento, b.bloqueo.pueblo, b.bloqueo.avanzada);
        if let Some(plaza) = plaza {
            self.tr.tocar(Clase::Asentamiento, u64::from(plaza));
        }
        if let Some(pueblo) = pueblo {
            self.tr.tocar(Clase::Pueblo, pueblo);
        }
        if let Some(avanzada) = avanzada {
            self.tr.tocar(Clase::Avanzada, avanzada);
        }
    }

    /// Cuenta la batalla: lo oyen las columnas que combaten y las plazas implicadas (la asediada, la madre del pueblo y el origen de cada caravana).
    fn hecho_de_batalla(&mut self, t: Instante, id: u64, hecho: Hecho, ganador: Option<Lado>) {
        let b = &self.estado.batallas.batallas[&id];
        let pve = matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. } | Contexto::SaqueoCaravana { .. });
        let mut plazas: Vec<u64> = b.bloqueo.asentamiento.map(u64::from).into_iter().collect();
        plazas.extend(b.bloqueo.caravanas.iter().filter_map(|&k| self.estado.comercio.caravana(k)).map(|k| k.origen as u64));
        plazas.extend(b.bloqueo.caravanas.iter().filter_map(|k| self.estado.fundacion.caravanas.get(k)).filter_map(|k| if let crate::estado_fundacion::Origen::Plaza(a) = k.origen { Some(a) } else { None }));
        plazas.extend(b.bloqueo.pueblo.and_then(|p| self.pueblo(p)).map(|(madre, _)| madre));
        plazas.extend(b.bloqueo.avanzada.and_then(|a| self.avanzada(a)).and_then(|(madre, _)| madre));
        plazas.retain(|p| self.estado.asentamientos.contains_key(p));
        plazas.sort_unstable();
        plazas.dedup();
        let bandera = |f: Option<u32>| f.unwrap_or(SIN_BANDERA) as i64;
        let heroes = |l: Lado| b.heroes_que_combaten().filter(|&h| b.lado_de(h) == Some(l)).count() as i64;
        let mut datos = vec![
            ("batalla", id as i64),
            ("contexto", numero_de_contexto(&b.ticket.contexto)),
            ("faccionAtacante", bandera(b.ticket.atacante.faccion)),
            ("faccionDefensora", bandera(b.ticket.defensor.faccion)),
            ("heroesAtacante", heroes(Lado::Atacante)),
            ("heroesDefensor", heroes(Lado::Defensor)),
            ("capacidad", b.ticket.atacante.capacidad as i64),
        ];
        if let Some(l) = ganador {
            datos.push(("ganaElAtacante", (l == Lado::Atacante) as i64));
        }
        let mut valores = Vec::new();
        if let Hecho::Abierta = hecho {
            // Lo que el tipado `BatallaAbierta` dice, en el propio hecho: así se tipa igual aunque la batalla ya no esté en el estado cuando se proyecte (una reanudación tardía).
            datos.extend(objetivo_de_contexto(&b.ticket.contexto));
            if b.iniciada_por != SIN_HEROE {
                datos.push(("iniciador", b.iniciada_por as i64));
            }
            datos.extend(b.convocatoria_hasta.map(|h| ("convocatoriaHasta", h)));
            if let Contexto::Caravana { caravanas, .. } | Contexto::SaqueoCaravana { caravanas, .. } = &b.ticket.contexto {
                valores.push(("caravanasIds", Dato::Lista(caravanas.iter().map(|k| Dato::Texto(ids::caravana(k.id))).collect())));
                valores.push(("caravanasLados", Dato::Lista(caravanas.iter().map(|k| Dato::Numero((k.lado == Lado::Defensor) as i64)).collect())));
                // La clase (1 = de fundación) va en el hecho: tras la batalla la de fundación ya no existe y el estado de hoy no la distinguiría.
                valores.push(("caravanasClases", Dato::Lista(caravanas.iter().map(|k| Dato::Numero((k.clase == ClaseCaravana::Fundacion) as i64)).collect())));
            }
            if let Contexto::Levantamiento { campamentos, .. } = &b.ticket.contexto {
                valores.push(("campamentos", Dato::Lista(campamentos.iter().map(|&n| Dato::Numero(i64::from(n))).collect())));
            }
        }
        let ejercitos = b.bloqueo.ejercitos.iter().copied().filter(|e| self.estado.ejercitos.contains_key(e)).collect();
        // Lo oye quien combate o combatió en ella aunque no tenga plaza ni siga en una columna del bloqueo (el cursor del TypeScript, §14; paridad P4).
        // También quien tiene escuadras cedidas en ella (guarnición, escolta): oye el informe de la batalla entera como quien combatió.
        let cedidos = b.ticket.atacante.sin_heroe.iter().chain(&b.ticket.defensor.sin_heroe).filter_map(|e| e.dueno);
        let mut heroes: Vec<u64> = b.heroes_que_combaten().chain(b.salidas.iter().map(|s| s.heroe)).chain(cedidos).filter(|&h| h != SIN_HEROE).collect();
        heroes.sort_unstable();
        heroes.dedup();
        let codigo = hecho.codigo(pve);
        self.tr.emitir(&self.estado, EventoNucleo { codigo: Cow::Borrowed(codigo), en: t, ejercitos, asentamientos: plazas, punto: Some(b.punto), datos, valores, heroes, ..Default::default() });
    }

    /// Lo que ataca el bando atacante de `b` (Mercenarios_Por_Contrato §6.3): la plaza asediada, cada columna que defiende en campo abierto, las caravanas en juego, el campamento de
    /// bandidos, el pueblo o la avanzada.
    fn objetivos_atacados(&self, b: &Batalla) -> Vec<Objetivo> {
        match &b.ticket.contexto {
            Contexto::Asedio { asentamiento } => vec![Objetivo::Plaza(u64::from(*asentamiento))],
            Contexto::CampoAbierto { .. } => self.atacados_en_campo(&self.columnas_del_bando(b, Lado::Defensor)),
            // Con dos ejércitos, el ejército defensor y solo las caravanas del defensor.
            Contexto::Caravana { caravanas, .. } => {
                let ejercito = Self::ejercito_atacado(b).map(Objetivo::Ejercito);
                ejercito.into_iter().chain(caravanas.iter().filter(|k| k.lado == Lado::Defensor).map(|k| Objetivo::Caravana(k.id))).collect()
            }
            Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().map(|k| Objetivo::Caravana(k.id)).collect(),
            Contexto::CampamentoBandidos { campamento, .. } => vec![Objetivo::Bandidos(u64::from(*campamento))],
            Contexto::SaqueoPueblo { pueblo, .. } => vec![Objetivo::Pueblo(*pueblo)],
            Contexto::Avanzada { avanzada, .. } => vec![Objetivo::Avanzada(*avanzada)],
            // Los rebeldes no son nadie a quien atacar en una orden de mercenarios.
            Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. } => vec![],
        }
    }

    /// En campo abierto se ataca cada columna que defiende y las caravanas que lleva adjuntas (decisión del autor del 2026-11-29: quien las guarda, las defiende).
    pub(super) fn atacados_en_campo(&self, columnas: &[u64]) -> Vec<Objetivo> {
        let adjuntas = columnas.iter().flat_map(|c| self.estado.ejercitos[c].caravanas_adjuntas.iter().map(|&k| Objetivo::Caravana(k)));
        columnas.iter().map(|&c| Objetivo::Ejercito(c)).chain(adjuntas).collect()
    }

    /// Las columnas de un bando que siguen en la batalla, en el orden del bloqueo: la primera es la que abrió o recibió el combate.
    fn columnas_del_bando(&self, b: &Batalla, lado: Lado) -> Vec<u64> {
        b.bloqueo.ejercitos.iter().copied().filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| e.columna.participantes.iter().any(|p| b.lado_de(p.heroe) == Some(lado)))).collect()
    }

    /// El reparto por rondas del botín entre las columnas, hasta donde quepa en cada carro. Devuelve lo que se cargó (lo que no cabe en ninguna se pierde).
    pub(super) fn repartir_en_columnas(&mut self, columnas: &[u64], botin: &Mercancia) -> Mercancia {
        if columnas.is_empty() || botin.is_empty() {
            return Mercancia::new();
        }
        let mut carros: Vec<CarroDeColumna> = columnas.iter().map(|&c| CarroDeColumna { carga: self.estado.ejercitos[&c].columna.carga.clone(), capacidad: self.capacidad_de_carga(c).unwrap_or(0) }).collect();
        let perdido = repartir_botin(&mut carros, botin);
        for (&c, carro) in columnas.iter().zip(carros) {
            self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga = carro.carga;
            self.tr.tocar(Clase::Ejercito, c);
        }
        let mut cogido = Mercancia::new();
        for (&r, &n) in botin {
            sumar(&mut cogido, r, n - perdido.get(&r).copied().unwrap_or(0));
        }
        cogido.retain(|_, n| *n > 0);
        cogido
    }

    /// La batalla se cierra sin resultado (cancelada o fallida): se sueltan los candados y vuelve al mundo lo que estaba apartado. Reprograma los plazos
    /// (queda la retirada) y la cuenta.
    fn cerrar_batalla(&mut self, t: Instante, id: u64, liberar: &[u64], hecho: Hecho) {
        self.reservar(liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, hecho, None);
    }

    /// Lo que la batalla tenía apartado vuelve al espacio y quien pidió salir del mundo mientras combatía lo reintenta ya.
    fn devolver_al_mundo(&mut self, t: Instante, id: u64) {
        let b = &self.estado.batallas.batallas[&id];
        let (columnas, caravanas) = (b.bloqueo.ejercitos.clone(), b.bloqueo.caravanas.clone());
        let heroes: Vec<u64> = b.ticket.atacante.participantes.iter().chain(&b.ticket.defensor.participantes).chain(b.incorporaciones.iter().map(|i| &i.participante)).map(|p| p.heroe).collect();
        for c in columnas {
            self.reponer_columna(t, c);
        }
        for k in caravanas {
            self.reponer_caravana(t, k);
        }
        // Los que combatían dentro de una plaza no tienen columna que lo haga por ellos.
        for h in heroes {
            let pendiente = self.heroe(h).is_some_and(|x| x.heroe.presencia.desconecta_en.is_some() && !x.heroe.presencia.fuera && !matches!(x.heroe.presencia.ubicacion, Ubicacion::Columna(_)));
            if pendiente && !self.heroe_en_batalla(h) {
                let clave = self.estado.generaciones.clave(h);
                self.estado.cola.programar(t, PRIO_SALIDA, clave, Carga::SalidaDelMundo);
            }
        }
    }

    // ───────────────────────────── Los plazos ─────────────────────────────

    /// Vence un plazo de una batalla (la clave de la cola ya garantiza que no cambió de estado desde que se programó).
    pub(super) fn suceso_de_batalla(&mut self, id: u64, suceso: SucesoBatalla, t: Instante) {
        match suceso {
            SucesoBatalla::FinConvocatoria if self.estado.batallas.batallas.get(&id).is_some_and(|b| es_de_ataque_fijo(&b.ticket.contexto)) => self.fin_de_la_convocatoria_de_ataque_fijo(t, id),
            SucesoBatalla::FinConvocatoria if !self.estado.reglas.batallas_en_unity => self.asedio_con_numeros(t, id),
            SucesoBatalla::FinConvocatoria => {
                if self.estado.batallas.batallas.get(&id).is_some_and(|b| b.activa(t)) {
                    self.hecho_de_batalla(t, id, Hecho::ConvocatoriaCerrada, None);
                }
            }
            // Un saqueo o un intento de ocupación que agota su tiempo lo gana el defensor, haya o no resultado de Unity (Orden_Publico §7.6 y §8.3).
            SucesoBatalla::Vence if self.estado.batallas.batallas.get(&id).is_some_and(|b| es_de_ataque_fijo(&b.ticket.contexto)) => {
                let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.agotar_el_tiempo(t)) else { return };
                self.cerrar_ataque_fijo_sin_resultado(t, id, &liberar, false);
            }
            SucesoBatalla::Vence => {
                let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.vencer(t)) else { return };
                self.tr.tocar(Clase::Batalla, id);
                self.cerrar_batalla(t, id, &liberar, Hecho::Fallida);
            }
            SucesoBatalla::Retira => {
                let cr = self.estado.reglas.economia.combate.clone();
                if self.estado.batallas.batallas.get(&id).is_some_and(|b| b.retirable(&cr, t)) {
                    let b = self.estado.batallas.batallas.remove(&id).expect("existe");
                    self.tr.tocar(Clase::Batalla, id);
                    // Sin esto la retirada cambiaría el estado sin dejar versión. Lo oyen las Facciones de los dos bandos, que la tenían.
                    let facciones = [b.ticket.atacante.faccion, b.ticket.defensor.faccion].into_iter().flatten().collect();
                    self.archivar_batalla(b);
                    self.tr.emitir(&self.estado, EventoNucleo { facciones, ..EventoNucleo::nuevo("batalla.retirada", t, vec![("batalla", id as i64)]) });
                }
            }
        }
    }

    /// Sin servidores de batalla, el asedio acaba su convocatoria y se resuelve con números con todas las columnas que se unieron al ataque (calibración del sistema 4, M8): la
    /// batalla queda `aplicada` sin resultado de Unity, suelta sus candados y devuelve al mundo lo apartado, y el combate es el de siempre ([`Nucleo::resolver_asedio_con_numeros`]).
    fn asedio_con_numeros(&mut self, t: Instante, id: u64) {
        let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.resolver_con_numeros(t)) else { return };
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas[&id].clone();
        let Contexto::Asedio { asentamiento } = b.ticket.contexto else { unreachable!("solo un asedio tiene convocatoria") };
        let atacantes = self.columnas_del_bando(&b, Lado::Atacante);
        self.reservar(&liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        let cae = self.resolver_asedio_con_numeros(t, u64::from(asentamiento), &atacantes);
        self.hecho_de_batalla(t, id, Hecho::Aplicada, Some(if cae { Lado::Atacante } else { Lado::Defensor }));
    }

    /// Acaba la convocatoria de un saqueo o de un intento de ocupación (Orden_Publico §7.6, §8.3 y §7.3): con servidores de batalla y algún héroe con quien jugarlo (los que se unieron, los de la columna que lleva
    /// las caravanas o los mercenarios de su escolta: el ticket los lleva) la batalla sigue en Unity; si no, no se abre partida y se resuelve ya con números (la escolta contra el campamento, o el robo directo
    /// si nadie defiende; la guarnición contra los rebeldes).
    fn fin_de_la_convocatoria_de_ataque_fijo(&mut self, t: Instante, id: u64) {
        let Some(b) = self.estado.batallas.batallas.get(&id).filter(|b| b.activa(t)) else { return };
        // Hay con quién jugarla en Unity si tiene héroes el lado de carne y hueso: el defensor de un saqueo o un intento, el atacante contra los rebeldes.
        let con_heroes = if matches!(b.ticket.contexto, Contexto::ContraRebeldes { .. } | Contexto::Retoma { .. }) { &b.ticket.atacante } else { &b.ticket.defensor };
        if self.estado.reglas.batallas_en_unity && !con_heroes.participantes.is_empty() {
            self.hecho_de_batalla(t, id, Hecho::ConvocatoriaCerrada, None);
            return;
        }
        let Some(liberar) = self.estado.batallas.batallas.get_mut(&id).and_then(|b| b.resolver_con_numeros(t)) else { return };
        self.cerrar_ataque_fijo_sin_resultado(t, id, &liberar, true);
    }

    /// Un saqueo o un intento de ocupación que se cierra sin resultado de Unity: `aplicada` y sin sus candados. Con `numeros` lo resuelven los números ([`Nucleo::saqueo_con_numeros`] decide con la escolta y los que
    /// se unieron; [`Nucleo::intento_con_numeros`], con la guarnición); si no, se agotó el tiempo y gana el defensor. Vuelve al mundo lo apartado antes de aplicar las consecuencias.
    fn cerrar_ataque_fijo_sin_resultado(&mut self, t: Instante, id: u64, liberar: &[u64], numeros: bool) {
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas[&id].clone();
        self.reservar(liberar, None);
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        let gana_el_atacante = match (&b.ticket.contexto, numeros) {
            (Contexto::IntentoOcupacion { .. }, true) => self.intento_con_numeros(t, &b),
            (Contexto::IntentoOcupacion { .. }, false) => {
                self.cerrar_intento(t, &b, false);
                false
            }
            (Contexto::Levantamiento { .. }, true) => self.levantamiento_con_numeros(t, &b),
            (Contexto::Levantamiento { .. }, false) => {
                self.cerrar_levantamiento(t, &b, false);
                false
            }
            (Contexto::ContraRebeldes { .. }, true) => self.contra_rebeldes_con_numeros(t, &b),
            (Contexto::ContraRebeldes { .. }, false) => {
                self.cerrar_contra_rebeldes(t, &b, false);
                false
            }
            (Contexto::Retoma { .. }, true) => self.retoma_con_numeros(t, &b),
            (Contexto::Retoma { .. }, false) => {
                self.cerrar_retoma(t, &b, false);
                false
            }
            (_, true) => self.saqueo_con_numeros(t, &b),
            (_, false) => {
                self.saqueo_de_batalla(t, &b, false, None);
                false
            }
        };
        self.hecho_de_batalla(t, id, Hecho::Aplicada, Some(if gana_el_atacante { Lado::Atacante } else { Lado::Defensor }));
    }

    // ───────────────────────────── Las órdenes ─────────────────────────────

    /// Las órdenes del ciclo: unirse y cancelar (de un jugador) y los cinco mensajes del servidor de batalla.
    pub(super) fn ejecutar_batallas(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        match &p.comando {
            Comando::FijarControlador { heroe, controlador } => self.fijar_controlador(*heroe, *controlador),
            Comando::UnirseABatalla { heroe, batalla, lado, escuadras } => self.unirse_a_batalla(t, p, *heroe, *batalla, *lado, escuadras),
            Comando::CancelarBatalla { heroe, batalla } => self.cancelar_batalla(t, p, *heroe, *batalla),
            Comando::BajarseDeBatalla { heroe, batalla } => self.bajarse_de_batalla(t, p, *heroe, *batalla),
            Comando::ElegirEscuadrasDeBatalla { heroe, batalla, escuadras } => self.elegir_escuadras_de_batalla(t, p, *heroe, *batalla, escuadras),
            Comando::RegistrarAsignacion { batalla, asignacion } => {
                let servidor = self.servidor_de(p)?;
                let a = Asignacion { servidor, ..asignacion.clone() };
                let cr = self.estado.reglas.economia.combate.clone();
                let b = self.batalla_mut(*batalla)?;
                match b.registrar_asignacion(&cr, t, a).map_err(|e| rechazo_de_batalla(e, v))? {
                    Efecto::SinCambios => Err(sin_cambios(v)),
                    Efecto::Aplicado(()) => {
                        self.programar_batalla(*batalla);
                        self.hecho_de_batalla(t, *batalla, Hecho::Asignada, None);
                        Ok(vec![])
                    }
                }
            }
            Comando::ConfirmarInicio { batalla, intento, revision } => {
                let servidor = self.servidor_de(p)?;
                let cr = self.estado.reglas.economia.combate.clone();
                let b = self.batalla_mut(*batalla)?;
                match b.confirmar_inicio(&cr, t, intento, &servidor, *revision).map_err(|e| rechazo_de_batalla(e, v))? {
                    Efecto::SinCambios => Err(sin_cambios(v)),
                    Efecto::Aplicado(()) => {
                        self.programar_batalla(*batalla);
                        self.hecho_de_batalla(t, *batalla, Hecho::EnCurso, None);
                        Ok(vec![])
                    }
                }
            }
            Comando::RegistrarTokens { batalla, intento, tokens } => {
                let servidor = self.servidor_de(p)?;
                let b = self.batalla_mut(*batalla)?;
                let antes = ordenados(b.asignacion.as_ref().map(|a| a.tokens.clone()));
                b.registrar_tokens(t, intento, &servidor, tokens.clone()).map_err(|e| rechazo_de_batalla(e, v))?;
                // Sin evento: que alguien tenga ya su token no es noticia para nadie más. Repetir los mismos no cambia nada.
                if ordenados(b.asignacion.as_ref().map(|a| a.tokens.clone())) == antes {
                    return Err(sin_cambios(v));
                }
                Ok(vec![])
            }
            Comando::RegistrarSalida { batalla, salida } => {
                let servidor = self.servidor_de(p)?;
                self.registrar_salida(t, *batalla, &servidor, salida.clone())
            }
            Comando::AplicarResultado { batalla, resultado } => {
                let servidor = self.servidor_de(p)?;
                self.aplicar_resultado(t, *batalla, &servidor, resultado.clone())
            }
            otra => unreachable!("no es una orden de batalla: {otra:?}"),
        }
    }

    /// Quién manda el mensaje: el servidor de batalla cuya credencial lleva el actor (`batalla-servidor:<id>`), nunca la cuenta de un jugador.
    fn servidor_de(&self, p: &Peticion) -> Result<String, Respuesta> {
        p.actor.strip_prefix(crate::comando::ACTOR_SERVIDOR_DE_BATALLA).filter(|s| !s.is_empty()).map(str::to_owned).ok_or_else(|| {
            Respuesta::rechazo(rechazos::BATALLA_SIN_CREDENCIAL, "los mensajes del servidor de batalla llevan la credencial del servidor, no la de un jugador", self.estado.version)
        })
    }

    /// Una batalla **activa**; si no existe, está cerrada o su plazo venció, `batalla.no_existe` (404).
    fn batalla_mut(&mut self, id: u64) -> Result<&mut Batalla, Respuesta> {
        let (v, t) = (self.estado.version, self.estado.ahora);
        self.tr.tocar(Clase::Batalla, id);
        self.estado.batallas.batallas.get_mut(&id).filter(|b| b.activa(t)).ok_or_else(|| Respuesta::rechazo(rechazos::BATALLA_NO_EXISTE, format!("batalla-{id}"), v))
    }

    fn fijar_controlador(&mut self, heroe: u64, controlador: Controlador) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let h = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        if h.heroe.controlador == controlador {
            return Err(sin_cambios(v));
        }
        self.heroe_mut(heroe).heroe.controlador = controlador;
        // Un bot no tiene Séquito (Mercenarios_Por_Contrato §3.4): el personal de quien deja de ser jugador acaba como si venciera, sin espera ni penalización, y el cedido vuelve al pool.
        if controlador == Controlador::Bot {
            for mercenario in self.sequito_de(heroe) {
                if self.es_personal(mercenario) {
                    self.terminar_contrato(self.estado.ahora, mercenario, ::mercenarios::Fin::Plazo);
                } else {
                    self.devolver_al_pool(self.estado.ahora, mercenario);
                }
            }
        }
        // Si es el Rey, cambia si su Facción es de bots (`es_bot` de la Facción).
        if let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
        Ok(vec![])
    }

    /// `unirseABatalla` (§7). Se defiende un asedio, un pueblo o una avanzada desde **dentro** (quien ha entrado y es de la Facción dueña, aliado o vasallo: residentes incluidos, que ya no
    /// entran de oficio) con lo que lleva encima, y se ataca desde **fuera**, en el mapa, con la columna entera, a ≤ `radioEncuentro` de la batalla: allí se admite a la Facción atacante y
    /// a los neutrales y enemigos del dueño, no a sus amigos (2026-10-22, tercera ronda). Quien está dentro de otro lugar no se une a ninguno de los dos bandos.
    ///
    /// `elegidas` (2026-11-16): con qué escuadras entra quien defiende desde dentro ([`Nucleo::escuadras_elegidas`]); vacía, con lo de siempre. Desde fuera entra la columna entera y elegir
    /// se rechaza (`batalla.sin_elegir_escuadras`).
    fn unirse_a_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64, pedido: Option<Lado>, elegidas: &[u64]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let b = self.batalla_mut(id)?.clone();
        let (lado, donde, columna) = self.elegibilidad(t, heroe, &b, pedido)?;
        self.exigir_sin_companero_enfrente(&b, heroe, lado)?;
        let hn = self.heroe(heroe).expect("autorizado");
        let entran = match donde {
            Donde::Dentro if elegidas.is_empty() => vec![self.defensor_de_dentro(t, hn, hn.heroe.presencia.ubicacion)],
            Donde::Dentro => {
                let escuadras = self.escuadras_elegidas(hn, elegidas, None)?;
                vec![self.participante(hn, escuadras.into_iter().map(|s| escuadra_en_batalla(s, t)).collect())]
            }
            _ => {
                let entran = self.heroes_de_columna(columna.expect("comprobado"), t);
                // Fuera de su base las elegidas son las disponibles (Víctor, 2026-11-16): si manda la lista, tiene que ser todo lo suyo que va en la columna.
                if !elegidas.is_empty() {
                    let suyas: std::collections::BTreeSet<u64> = entran.iter().filter(|p| p.heroe == heroe).flat_map(|p| p.escuadras.iter().map(|e| e.id)).collect();
                    if elegidas.iter().copied().collect::<std::collections::BTreeSet<u64>>() != suyas || elegidas.len() != suyas.len() {
                        return Err(Respuesta::rechazo(rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS, "fuera de tu base entras con todas las escuadras que llevas", v));
                    }
                }
                entran
            }
        };
        let reservadas: Vec<u64> = entran.iter().flat_map(|p| p.escuadras.iter().map(|e| e.id)).collect();
        let secuencias = self.batalla_mut(id)?.unirse(t, lado, entran, columna).map_err(|e| rechazo_de_batalla(e, v))?;
        self.reservar(&reservadas, Some(id));
        if let Some(c) = columna {
            self.apartar_columna(t, c);
        }
        self.hecho_de_batalla(t, id, Hecho::Refuerzos, None);
        Ok(secuencias.into_iter().map(u64::from).collect())
    }

    /// Las escuadras elegidas con las que entra a defender desde dentro (2026-11-16), comprobadas una a una como al salir de la plaza: suyas, sin repetir, con soldados, sin candado de
    /// batalla y fuera de la guarnición. En su base (el residente en su plaza) las disponibles son las de su **campamento** y elige un subconjunto que, con lo que lleva fuera (columna,
    /// escolta), cabe en su Liderazgo; fuera de ella (un visitante, o un residente dentro de un pueblo o una avanzada) las disponibles son las de **su columna** y entran todas. No toca el
    /// loadout.
    fn escuadras_elegidas<'a>(&self, hn: &'a HeroeNucleo, elegidas: &[u64], esta: Option<u64>) -> Result<Vec<&'a Escuadra>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let en_su_plaza = matches!(hn.heroe.presencia.ubicacion, Ubicacion::Asentamiento(a) if hn.heroe.residencia == Some(Residencia::Asentamiento(a)));
        let mut vistas: Vec<&Escuadra> = Vec::new();
        for &id in elegidas {
            let e = hn.heroe.escuadra(id).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {id} no es tuya")))?;
            if vistas.iter().any(|x| x.id == id) {
                return Err(rechazo(rechazos::ESCUADRA_REPETIDA, format!("la escuadra {id} se repite")));
            }
            if en_su_plaza && e.contenedor != Contenedor::Campamento {
                return Err(rechazo(rechazos::ESCUADRA_FUERA_DEL_CAMPAMENTO, format!("la escuadra {id} no está en tu campamento")));
            }
            if !en_su_plaza && !matches!(e.contenedor, Contenedor::Ejercito(_)) {
                return Err(rechazo(rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA, format!("la escuadra {id} no va en la columna con la que entraste")));
            }
            if !e.con_soldados() {
                return Err(rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {id} está aniquilada")));
            }
            if e.en_guarnicion {
                return Err(rechazo(rechazos::ESCUADRA_EN_LA_GUARNICION, format!("la escuadra {id} está en la guarnición")));
            }
            if e.reserva_batalla.is_some() && e.reserva_batalla != esta {
                return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {id} está reservada para una batalla")));
            }
            vistas.push(e);
        }
        // Fuera de su base (de visita, o dentro de un pueblo o una avanzada) las disponibles son las que trajo y entran todas (Víctor, 2026-11-16).
        if !en_su_plaza && vistas.len() != de_su_columna(hn).len() {
            return Err(rechazo(rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS, "fuera de tu base entras con todas las escuadras que llevas".into()));
        }
        if en_su_plaza {
            let mr = &self.estado.reglas.economia.militar;
            // En su plaza elige entre toda su tropa; solo cuentan las que entran (Víctor, 2026-11-18).
            if !militar::liderazgo::puede_llevar(mr, hn.heroe.liderazgo_base, vistas.iter().copied()) {
                return Err(rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe".into()));
            }
        }
        Ok(vistas)
    }

    /// `elegirEscuadrasDeBatalla` (2026-11-16): quien ya combate en la batalla (el residente que defiende su plaza, que entra de oficio con su loadout) cambia sus escuadras por las
    /// elegidas en la preparación antes de que empiece la partida, con las reglas de `escuadras_elegidas` (las suyas que ya llevan el candado de esta batalla valen). Solo esta batalla:
    /// el loadout no cambia. Las que dejan de combatir se sueltan y las nuevas reciben el candado; con el ticket ya publicado o asignado sube la revisión (`batalla.revisada`).
    fn elegir_escuadras_de_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64, elegidas: &[u64]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        {
            let b = self.batalla_mut(id)?;
            let previo = if !b.activa(t) {
                Some(ErrorBatalla::NoActiva)
            } else if b.salio(heroe) {
                Some(ErrorBatalla::YaSalio(heroe))
            } else if b.participante(heroe).is_none() {
                Some(ErrorBatalla::NoCombate(heroe))
            } else if b.estado == combate::ciclo::EstadoBatalla::EnCurso {
                Some(ErrorBatalla::YaEmpezada)
            } else {
                None
            };
            if let Some(e) = previo {
                return Err(rechazo_de_batalla(e, v));
            }
        }
        if elegidas.is_empty() {
            return Err(Respuesta::rechazo(rechazos::BATALLA_INVALIDA, "hay que elegir al menos una escuadra", v));
        }
        let hn = self.heroe(heroe).expect("autorizado");
        let nuevas: Vec<EscuadraEnBatalla> = self.escuadras_elegidas(hn, elegidas, Some(id))?.into_iter().map(|s| escuadra_en_batalla(s, t)).collect();
        let reservar: Vec<u64> = nuevas.iter().map(|e| e.id).collect();
        let cr = self.estado.reglas.economia.combate.clone();
        let (liberar, reabierta) = match self.batalla_mut(id)?.cambiar_escuadras(&cr, t, heroe, nuevas).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(x) => x,
        };
        self.reservar(&liberar, None);
        self.reservar(&reservar, Some(id));
        self.tr.tocar(Clase::Batalla, id);
        if reabierta {
            self.programar_batalla(id);
            self.hecho_de_batalla(t, id, Hecho::Revisada, None);
        }
        Ok(vec![])
    }

    /// `bajarseDeBatalla` (2026-11-16): el héroe sale de la batalla antes de que empiece la partida, sin perder nada (`Batalla::bajarse`). Sus escuadras se sueltan y su columna deja
    /// de estar quieta si no queda nadie más de ella en la batalla; la batalla sigue para los demás (con el ticket ya publicado o asignado, con la revisión subida y otra vez sin
    /// asignar) y solo se cancela si no queda ningún humano o el atacante se queda sin héroes.
    fn bajarse_de_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        // La columna atacada en campo abierto está obligada a pelear: no se baja (decisión del autor del 2026-11-29). En una campal no entra nadie de fuera, así que el
        // bando defensor es la columna atacada.
        if let Some(b) = self.batalla(id) {
            // En una batalla de caravana también: quien lleva una caravana suya en ella, o el ejército inicial atacado en una de ejército contra ejército.
            let columna = self.estado.ejercito_de_heroe(heroe);
            let con_caravana = columna.is_some_and(|c| self.caravanas_de_columna(c, Lado::Defensor).iter().any(|k| b.bloqueo.caravanas.contains(&k.id)));
            let atacado_inicial = columna.is_some() && Self::ejercito_atacado(b) == columna;
            let obligado = match b.ticket.contexto {
                Contexto::CampoAbierto { .. } => b.lado_de(heroe) == Some(Lado::Defensor),
                Contexto::Caravana { .. } => con_caravana || atacado_inicial,
                _ => false,
            };
            if obligado {
                return Err(Respuesta::rechazo(rechazos::BATALLA_OBLIGADA_A_PELEAR, "la columna atacada está obligada a pelear: no se baja", v));
            }
        }
        let cr = self.estado.reglas.economia.combate.clone();
        let aplicada = self.batalla_mut(id)?.bajarse(&cr, t, heroe).map_err(|e| rechazo_de_batalla(e, v))?;
        self.tras_la_salida(t, id, heroe, aplicada);
        Ok(vec![])
    }

    /// Las condiciones de §7 para que `heroe` se una a `b`, en su orden: sano, sin estar ya en una batalla, a su alcance (con su columna si está fuera; dentro de lo que se disputa no hace falta
    /// ni columna ni distancia), con su columna libre y con un bando que le toque. Devuelve el bando, dónde está respecto de lo que se disputa y su columna. No toca nada, así que también sirve para
    /// saber qué podría hacer ([`Nucleo::lado_para_unirse`]).
    pub(super) fn elegibilidad(&self, t: Instante, heroe: u64, b: &Batalla, pedido: Option<Lado>) -> Result<(Lado, Donde, Option<u64>), Respuesta> {
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, m: &str| Respuesta::rechazo(codigo, m, v);
        let hn = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        if self.heroe_herido(heroe) {
            return Err(rechazo(rechazos::BATALLA_INVALIDA, "estás herido: no puedes entrar en batalla"));
        }
        let bloqueos = self.bloqueos();
        if bloqueos.heroes.contains(&heroe) {
            return Err(rechazo(rechazos::BATALLA_YA_COMBATE, "ya estás en una batalla"));
        }
        let donde = donde_esta(hn.heroe.presencia.ubicacion, &b.ticket.contexto);
        let columna = self.estado.ejercito_de_heroe(heroe);
        // Quien está fuera llega con su columna y a su alcance; quien está dentro está donde se disputa y no necesita ni columna ni distancia.
        if donde != Donde::Dentro {
            let Some(c) = columna else { return Err(rechazo(rechazos::BATALLA_SIN_COLUMNA, "hay que llegar con tu columna")) };
            let radio = self.estado.reglas.economia.militar.logistica.radio_encuentro;
            // Desde el borde de lo que hay en el punto de la batalla (la plaza asediada, el pueblo, la avanzada), 2026-11-23.
            if Self::desde_el_borde(b.punto, self.radio_en(b.punto), self.estado.ejercitos[&c].posicion_en(t)) > radio {
                return Err(rechazo(rechazos::BATALLA_LEJOS, &format!("hay que estar a {radio} o menos de la batalla")));
            }
        }
        if columna.is_some_and(|c| bloqueos.ejercitos.contains(&c)) {
            return Err(rechazo(rechazos::BATALLA_YA_COMBATE, "tu columna ya está en una batalla"));
        }
        if matches!(b.ticket.contexto, Contexto::Caravana { .. }) {
            let lado = self.lado_en_caravana(b, hn.faccion, columna, donde, pedido)?;
            return Ok((lado, donde, columna));
        }
        let aliadas = |a: u32, b: u32| matches!(self.estado.relacion(a, b), Some(Relacion::Alianza | Relacion::Vasallaje));
        let personal = columna.is_some_and(|c| self.estado.ejercitos[&c].columna.tipo == TipoColumna::Personal);
        let amigas = |a: u32, b: u32| self.son_amigas(a, b);
        let rey_admite_otras = b.ticket.atacante.faccion.and_then(|a| self.faccion(a)).is_some_and(|f| f.admite_otras_en_ataques);
        let reparto = Reparto { contexto: b.ticket.contexto.clone(), atacante: b.ticket.atacante.faccion, defensor: b.ticket.defensor.faccion, aliadas_en_batalla: &aliadas, amigas: &amigas, rey_admite_otras, donde };
        let lado = lado_para_unirse(&reparto, hn.faccion, personal, pedido).map_err(|e| rechazo_de_union(e, v))?;
        Ok((lado, donde, columna))
    }

    /// Facciones amigas: la misma, aliadas, vasallas, la señora y las otras vasallas de la misma señora.
    fn son_amigas(&self, f: u32, o: u32) -> bool {
        let rs = &self.estado.politica.relaciones;
        f == o || matches!(self.estado.relacion(f, o), Some(Relacion::Alianza | Relacion::Vasallaje)) || rs.senora_de(f).is_some_and(|s| rs.senora_de(o) == Some(s))
    }

    /// El bando al que se une `faccion` en una batalla de caravana (DISENO_CARAVANAS §4, 9.6): solo las facciones amigas de la del bando (la misma, sus aliadas, sus vasallas, su
    /// señora y las otras vasallas de su señora), nunca con caravanas ni sin Facción, y a los bandidos no se une nadie. La Facción del bando es la que el ticket trae.
    fn lado_en_caravana(&self, b: &Batalla, faccion: Option<u32>, columna: Option<u64>, donde: Donde, pedido: Option<Lado>) -> Result<Lado, Respuesta> {
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, m: &str| Respuesta::rechazo(codigo, m, v);
        let Some(f) = faccion else { return Err(rechazo(rechazos::BATALLA_SIN_FACCION, "hace falta Facción para unirse a esta batalla")) };
        if columna.is_some_and(|c| !self.estado.ejercitos[&c].caravanas_adjuntas.is_empty() || self.estado.fundacion.de_columna(c).is_some()) {
            return Err(rechazo(rechazos::BATALLA_LLEVA_CARAVANAS, "no puedes unirte a una batalla de caravana llevando caravanas"));
        }
        if donde != Donde::Fuera {
            return Err(rechazo_de_union(ErrorUnion::HayQueEstarFuera, v));
        }
        let bandidos = b.bloqueo.campamento.is_some();
        if bandidos && pedido == Some(Lado::Atacante) {
            return Err(rechazo_de_union(ErrorUnion::NadieAyudaALosBandidos, v));
        }
        let amiga = |otra: Option<u32>| otra.is_some_and(|o| self.son_amigas(f, o));
        let (en_ataque, en_defensa) = (!bandidos && amiga(b.ticket.atacante.faccion), amiga(b.ticket.defensor.faccion));
        let lado = match (en_ataque, en_defensa, pedido) {
            (false, false, _) => return Err(rechazo_de_union(ErrorUnion::NoCombateAqui, v)),
            (true, true, Some(p)) => p,
            (true, true, None) => return Err(rechazo_de_union(ErrorUnion::LadoObligatorio, v)),
            (true, false, _) => Lado::Atacante,
            (false, true, _) => Lado::Defensor,
        };
        match pedido {
            Some(p) if p != lado => Err(rechazo_de_union(ErrorUnion::LadoDistinto(lado), v)),
            _ => Ok(lado),
        }
    }

    /// El bando al que `heroe` podría unirse ahora a la batalla `id` (`Batalla.lado_para_unirse`): el de las mismas condiciones que `UnirseABatalla`, sin elegir bando. `None` si no puede: la batalla no
    /// está activa, ya combate (en ella o en otra), salió de ella, no llega o no es de ninguno. No mira si el bando está lleno (`capacidadMaxima`): lo rechaza la
    /// orden al intentarlo (Batalla_Unity_Ciclo §7).
    pub fn lado_para_unirse(&self, heroe: u64, id: u64) -> Option<Lado> {
        let t = self.estado.ahora;
        let b = self.batalla(id).filter(|b| b.activa(t) && !b.salio(heroe))?;
        self.elegibilidad(t, heroe, b, None).ok().map(|(lado, _, _)| lado)
    }

    /// `cancelarBatalla`: quien la inició se echa atrás antes de que empiece la partida; nadie pierde nada.
    fn cancelar_batalla(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let liberar = self.batalla_mut(id)?.cancelar(t, heroe).map_err(|e| rechazo_de_batalla(e, v))?;
        self.cerrar_batalla(t, id, &liberar, Hecho::Cancelada);
        Ok(vec![])
    }

    /// `registrarSalida` (§8.4, CQ-011): un héroe sale de la batalla. Antes de empezar (`no_conectado`) sin castigo y se reabre la convocatoria o se cancela; con la
    /// partida en curso se aplican las bajas de sus escuadras y, si lo dan por derrotado, queda herido.
    fn registrar_salida(&mut self, t: Instante, id: u64, servidor: &str, s: SalidaBatalla) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let cr = self.estado.reglas.economia.combate.clone();
        let heroe = s.heroe;
        let aplicada = match self.batalla_mut(id)?.registrar_salida(&cr, t, servidor, s).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(a) => a,
        };
        self.tras_la_salida(t, id, heroe, aplicada);
        Ok(vec![])
    }

    /// Lo que cambia en el mundo al salir `heroe` de la batalla `id` (la del servidor de batalla y la del propio héroe al bajarse): las bajas de sus escuadras, los candados, la herida,
    /// la cancelación o su columna, que deja de estar quieta si no queda nadie más de ella en la batalla; y lo cuenta.
    fn tras_la_salida(&mut self, t: Instante, id: u64, heroe: u64, aplicada: combate::ciclo::SalidaAplicada) {
        // Las bajas de sus escuadras (la columna vuelve a anotar lo que come y a qué velocidad marcha cuando acabe la batalla).
        for &(escuadra, supervivientes) in &aplicada.bajas {
            if let Some(e) = self.escuadra_mut(escuadra) {
                e.cantidad = supervivientes;
            }
        }
        self.reservar(&aplicada.liberar, None);
        if aplicada.herido {
            self.herir_heroes(&[heroe], t);
        }
        if aplicada.cancelada {
            self.cerrar_batalla(t, id, &[], Hecho::Cancelada);
            return;
        }
        // Su columna deja de estar quieta si no queda nadie más de ella en la batalla.
        if let Some(columna) = self.estado.ejercito_de_heroe(heroe) {
            self.tr.tocar(Clase::Batalla, id);
            let b = self.estado.batallas.batallas.get_mut(&id).expect("existe");
            let sigue = self.estado.ejercitos.get(&columna).is_some_and(|e| e.columna.participantes.iter().any(|p| b.lado_de(p.heroe).is_some()));
            if !sigue && b.bloqueo.ejercitos.contains(&columna) {
                b.bloqueo.ejercitos.retain(|&c| c != columna);
                self.reponer_columna(t, columna);
            }
        }
        if aplicada.reabierta {
            self.programar_batalla(id);
        }
        self.hecho_de_batalla(t, id, if aplicada.reabierta { Hecho::Revisada } else { Hecho::Salida }, None);
    }

    // ───────────────────────────── El resultado ─────────────────────────────

    /// `aplicarResultado` (§8.5, §8.6, §9): el checklist entero o nada y, en una sola mutación, las consecuencias. Repetir el mismo resultado sobre una
    /// `aplicada` responde bien sin cambiar nada; otro distinto se rechaza.
    fn aplicar_resultado(&mut self, t: Instante, id: u64, servidor: &str, res: ResultadoDeBatalla) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.tr.tocar(Clase::Batalla, id);
        let b = self.estado.batallas.batallas.get_mut(&id).ok_or_else(|| Respuesta::rechazo(rechazos::BATALLA_NO_EXISTE, format!("batalla-{id}"), v))?;
        let efectos = match b.aplicar_resultado(t, servidor, res.clone()).map_err(|e| rechazo_de_batalla(e, v))? {
            Efecto::SinCambios => return Err(sin_cambios(v)),
            Efecto::Aplicado(e) => e,
        };
        let b = self.estado.batallas.batallas[&id].clone();
        let mr = self.estado.reglas.economia.militar.clone();
        // Cómo estaba cada héroe del resultado antes de aplicarlo, para su hecho de cierre (2026-11-16).
        let antes: Vec<AntesDelCierre> = res.por_heroe.iter().filter_map(|x| self.antes_del_cierre(&b, x.heroe)).collect();
        let desde_evento = self.tr.eventos.len();

        // 1-2. Lo que Unity dice de cada uno: los supervivientes de cada escuadra (las de los héroes, las de la guarnición de serie de un pueblo o una avanzada), y los candados
        // fuera. La experiencia y el botín los pone el motor (D6 y D7): 4 o 2 de experiencia según gane su bando, a cada escuadra que entró y a cada héroe que participó, y a cada
        // héroe que participó la tabla `unity` de BOTIN_OBJETOS (lo de `soloSiGana`, si gana su bando). Las monedas, con MONEDAS, más abajo. Contra bandidos (su campamento o su
        // emboscada a una columna) no hay tabla `unity`: el botín es el de bandidos de su nivel al caer, como con números (decisión del autor del 2026-11-12).
        let xp = |victoria: Option<bool>| victoria.map_or(0, |v| if v { mr.militar.experiencia_unity_victoria } else { mr.militar.experiencia_unity_derrota });
        let saqueo = matches!(b.ticket.contexto, Contexto::SaqueoCaravana { .. });
        let contra_bandidos = saqueo || matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. });
        let solo_xp = paga_solo_experiencia(&b.ticket.contexto);
        let participo = |h: u64| res.por_heroe.iter().any(|x| x.heroe == h && x.participo);
        // Los de su bando que combatieron: de ellos cuenta el bono de grupo (`GRUPO.bonoExperienciaPorCompanero`), con el grupo de ahora.
        let del_bando = |n: &Nucleo, h: u64| -> Vec<u64> { b.lado_de(h).map(|l| n.participantes_del_lado(&b, l).iter().map(|q| q.heroe).filter(|&q| participo(q)).collect()).unwrap_or_default() };
        for e in &efectos.escuadras {
            let ganada = xp(e.victoria);
            if let Some(mut s) = self.escuadra(e.escuadra).map(|(_, s)| s.clone()) {
                let (antes, xp_antes) = (s.cantidad, s.experiencia);
                s.cantidad = e.cantidad;
                let con_grupo = self.con_bono_de_grupo(ganada, s.heroe, &del_bando(self, s.heroe));
                self.experiencia_de_escuadra(t, &mut s, con_grupo);
                // Una salida anticipada (`victoria` ausente) no es haber combatido hasta el final: no avisa.
                if let Some(gana) = e.victoria {
                    self.avisar_cedida_que_combate(t, &s, gana, antes - s.cantidad, s.experiencia - xp_antes, id);
                }
                self.volcar_escuadras(std::slice::from_ref(&s));
            } else if let Some((&pueblo, g)) = self.estado.combate.guarniciones.iter().find(|(_, g)| g.escuadra.id == e.escuadra) {
                // La guarnición de serie de un pueblo no es de ningún héroe: queda por debajo de su número, empieza su reposición gratis.
                let mut mineros = g.escuadra.clone();
                mineros.cantidad = e.cantidad;
                self.experiencia_de_escuadra(t, &mut mineros, ganada);
                self.guardar_guarnicion(pueblo, mineros, t);
            } else if let Some((&avanzada, g)) = self.estado.combate.avanzadas.iter().find(|(_, g)| g.escuadras.iter().any(|s| s.id == e.escuadra)) {
                // Lo mismo con la guarnición de serie de una avanzada.
                let mut escuadras = g.escuadras.clone();
                let s = escuadras.iter_mut().find(|s| s.id == e.escuadra).expect("está");
                s.cantidad = e.cantidad;
                self.experiencia_de_escuadra(t, s, ganada);
                self.guardar_guarnicion_de_avanzada(avanzada, escuadras, t);
            }
        }
        for e in &efectos.heroes {
            self.experiencia_de_heroe(t, e.heroe, self.con_bono_de_grupo(xp(e.victoria), e.heroe, &del_bando(self, e.heroe)));
            if let Some(gana) = e.victoria.filter(|_| !contra_bandidos && !solo_xp) {
                self.botin_de_objetos(t, e.heroe, Fuente::Unity { gana });
            }
        }
        self.reservar(&efectos.soltar, None);
        // 1. Heridos: quien pierde contra los rebeldes (un intento de ocupación, la lucha por una estructura ocupada, un levantamiento, una retoma) paga con sus bajas y puede repetir enseguida (Orden_Publico §8, §9 y §10).
        if !paga_solo_experiencia(&b.ticket.contexto) {
            self.herir_heroes(&efectos.heridos, t);
        }
        // 4-5. Consecuencias según el contexto y chatarra de los caídos.
        // Defender al vasallo (§5.9), antes de las consecuencias (una conquista cambiaría la señora de la vasalla): los héroes del bando defensor que participaron.
        let defendieron: Vec<u64> = self.participantes_del_lado(&b, Lado::Defensor).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        if !solo_xp {
            self.defensa_de_vasallo(t, b.ticket.defensor.faccion, &defendieron, res.ganador == Lado::Defensor && !res.empate);
        }
        // Los logros de la batalla (D10), con la plaza de un asedio tal como estaba antes de su conquista (que daña la muralla); nunca desde `batalla.aplicada` (D18).
        let logros = self.contadores_de_batalla(&b, &res);
        // El hecho de épica de la batalla (6E), con las Facciones del ticket y por su id: se canta una vez aunque toque varias plazas.
        let contexto = match b.ticket.contexto {
            Contexto::CampoAbierto { .. } => tecnologia::epicas::ContextoUnity::CampoAbierto,
            Contexto::Asedio { asentamiento } => tecnologia::epicas::ContextoUnity::Asedio(asentamiento),
            _ => tecnologia::epicas::ContextoUnity::Otro,
        };
        if !res.empate {
            self.hecho_epico(tecnologia::epicas::Hecho::de_unity(id, contexto, b.ticket.atacante.faccion, b.ticket.defensor.faccion, Some(res.ganador == Lado::Atacante)));
        }
        // La participación (Participacion §2), con lo defendido mirado antes de las consecuencias (una caravana puede desaparecer, un pueblo cambiar de manos con su madre): la defensa al bando
        // defensor de una plaza, un pueblo o una caravana, y la batalla ganada a los del bando ganador que participaron. El saqueo de los bandidos (sin héroes atacantes) no es una batalla: solo defensa.
        let defendidas: Vec<u64> = match &b.ticket.contexto {
            Contexto::Asedio { asentamiento } => vec![u64::from(*asentamiento)],
            Contexto::SaqueoPueblo { pueblo, .. } => self.pueblo(*pueblo).map(|(madre, _)| madre).into_iter().collect(),
            Contexto::Caravana { caravanas, .. } => caravanas.iter().filter(|k| k.lado == Lado::Defensor).filter_map(|k| self.estado.comercio.caravana(k.id)).map(|k| u64::from(k.origen)).collect(),
            Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().filter_map(|k| self.estado.comercio.caravana(k.id)).map(|k| u64::from(k.origen)).collect(),
            _ => vec![],
        };
        let atacados = self.objetivos_atacados(&b);
        // El nivel de unos bandidos, antes de que la victoria los destruya: da el renombre de atacarlos (Mercenarios_Por_Contrato §8.2).
        let nivel_bandidos = match b.ticket.contexto {
            Contexto::CampamentoBandidos { campamento, .. } => self.estado.combate.bandidos.get(&u64::from(campamento)).map(|c| c.nivel),
            _ => None,
        };
        let ganadores: Vec<u64> = if saqueo || res.empate { vec![] } else { self.participantes_del_lado(&b, res.ganador).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect() };
        self.consecuencias_de_batalla(t, &b, &res, &efectos.carros);
        if !solo_xp {
            self.participacion_de_batalla(t, &defendidas, &defendieron, &ganadores);
        }
        // El ataque de una vez de los mercenarios (Mercenarios_Por_Contrato §6.3): lo cumplen los atacantes que participaron, gane quien gane; su renombre, quien ganó.
        let atacantes: Vec<u64> = self.participantes_del_lado(&b, Lado::Atacante).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        // Contra una caravana la defiende también su escolta cedida, que entra sin héroe: sus dueños cuentan como defensores para el renombre, como con números (decisión del autor del 2026-11-29).
        let mut defensores = defendieron.clone();
        if matches!(b.ticket.contexto, Contexto::Caravana { .. } | Contexto::SaqueoCaravana { .. }) {
            defensores.extend(b.ticket.defensor.sin_heroe.iter().filter_map(|e| e.dueno));
            defensores.sort_unstable();
            defensores.dedup();
        }
        self.tras_batalla(t, &Desenlace { atacados: &atacados, atacantes: &atacantes, defensores: &defensores, gana_atacante: res.ganador == Lado::Atacante && !res.empate, nivel_bandidos });
        self.contar(t, logros);
        // Las misiones (Misiones §3): cada héroe que participó libró una batalla; los atacantes que la ganan a un campamento lo destruyen; un asedio se resiste o se conquista.
        let heroes: Vec<u64> = [Lado::Atacante, Lado::Defensor].into_iter().flat_map(|l| self.participantes_del_lado(&b, l)).map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
        self.avance_de_heroes(t, &heroes, "batallas", 1);
        match b.ticket.contexto {
            Contexto::CampamentoBandidos { .. } if res.ganador == Lado::Atacante => {
                // Cuenta para todos los que van en el ejército, no solo para los que llevó el ticket (decisión del autor, 2026-10-31): también el herido o el que va sin tropa.
                let mut atacantes: Vec<u64> = self.participantes_del_lado(&b, Lado::Atacante).iter().map(|q| q.heroe).collect();
                for c in &b.bloqueo.ejercitos {
                    for h in self.estado.ejercitos.get(c).map(Self::participantes_de).unwrap_or_default() {
                        if !b.salio(h) && !atacantes.contains(&h) {
                            atacantes.push(h);
                        }
                    }
                }
                self.avance_de_heroes(t, &atacantes, "bandidos", 1);
                if let Some(f) = b.ticket.atacante.faccion {
                    self.avance(t, Dueno::Faccion(f), "bandidos", 1);
                }
            }
            Contexto::Asedio { asentamiento } => {
                let plaza = asentamiento as u64;
                match b.ticket.atacante.faccion {
                    Some(f) if res.ganador == Lado::Atacante && self.estado.asentamientos.get(&plaza).is_some_and(|a| a.faccion == f) => {
                        self.avance(t, Dueno::Faccion(f), "conquistas", 1);
                        self.mirar_misiones(t, Dueno::Faccion(f));
                        self.misiones_con_plaza_de_faccion(t, f);
                    }
                    _ if res.ganador == Lado::Defensor => self.avance(t, Dueno::Asentamiento(plaza), "asedios", 1),
                    _ => {}
                }
            }
            _ => {}
        }
        // La experiencia de Facción: por cada héroe que participó, a la Facción con la que entró (la del ticket), sin filtro de dignidad (5C). Contra un campamento de bandidos, solo la
        // de bandidos al destruirlo (5C-4, decisión del autor del 2026-10-24): el mismo premio con Unity que con números.
        let mut por_faccion = std::collections::BTreeMap::new();
        if !matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. }) {
            for p in [Lado::Atacante, Lado::Defensor].into_iter().flat_map(|l| self.participantes_del_lado(&b, l)) {
                if let Some(f) = p.faccion.filter(|_| participo(p.heroe)) {
                    *por_faccion.entry(f).or_insert(0u32) += 1;
                }
            }
        }
        self.experiencia_de_batalla(t, por_faccion);
        if !res.empate && !matches!(b.ticket.contexto, Contexto::CampamentoBandidos { .. }) && !solo_xp {
            let del_lado = |n: &Nucleo, lado: Lado| -> Vec<(u64, u32)> { n.participantes_del_lado(&b, lado).iter().filter(|p| participo(p.heroe)).filter_map(|p| Some((p.heroe, p.faccion?))).collect() };
            let (ganadores, perdedores) = (del_lado(self, res.ganador), del_lado(self, res.ganador.otro()));
            self.monedas_de_combate(t, &ganadores, &perdedores);
            self.prestigio_por_victoria(t, &ganadores, &perdedores);
        }
        // Vuelve al mundo lo que estaba apartado (las columnas retoman su plan con la velocidad que les dejan las bajas) y se programa la retirada.
        self.devolver_al_mundo(t, id);
        self.programar_batalla(id);
        self.hecho_de_batalla(t, id, Hecho::Aplicada, (!res.empate).then_some(res.ganador));
        for a in antes {
            self.hecho_de_cierre(t, &b, &res, a, desde_evento);
        }
        Ok(vec![])
    }

    /// Lo que hace falta de `heroe` antes de aplicar el resultado para contarle después lo que le cambió: sus monedas, su experiencia, si estaba herido, su columna y su carro, y la
    /// cantidad y la experiencia de cada escuadra con la que combate. `None` si ya no existe o no combate.
    fn antes_del_cierre(&self, b: &Batalla, heroe: u64) -> Option<AntesDelCierre> {
        let (h, p) = (self.heroe(heroe)?, b.participante(heroe)?);
        let columna = self.estado.ejercito_de_heroe(heroe);
        let escuadras = p.escuadras.iter().map(|e| (e.id, h.heroe.escuadra(e.id).map_or((0, 0), |s| (s.cantidad, s.experiencia)))).collect();
        Some(AntesDelCierre {
            heroe,
            lado: b.lado_de(heroe)?,
            monedas: h.heroe.monedas,
            experiencia: h.heroe.experiencia,
            herido_hasta: h.heroe.herido_hasta,
            columna,
            carro: columna.and_then(|c| self.estado.ejercitos.get(&c)).map(|e| e.columna.carga.clone()).unwrap_or_default(),
            escuadras,
        })
    }

    /// El hecho de cierre de la batalla para un héroe del resultado (`heroe.cierre_batalla`, 2026-11-16), privado suyo: lo que le cambió al aplicarse, medido en la misma mutación (así el
    /// informe no tiene que comparar fotos de antes y de después, que pueden cambiar por otra causa a la vez). Datos: `batalla`, `heroe`, `columna` (la suya al empezar el cierre, si iba en
    /// una; en un ejército, el carro es de todos), `ganaSuBando` y `herido` (0 o 1), `monedas` y `experiencia` ganadas (la del héroe en milésimas de punto). Valores: `botin` y
    /// `perdidoDelCarro` (lo que entró en el carro de su columna y lo que salió de él, `[recurso, cantidad]` en milésimas), `objetos` y `objetosPerdidos` (lo de los `heroe.botin` de este
    /// cierre: lo que le llegó a la mochila o al almacén y lo que no cupo, `[objeto, cantidad]`) y `escuadras` (`[escuadraId, supervivientes, muertos, experiencia ganada en milésimas]`).
    fn hecho_de_cierre(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, a: AntesDelCierre, desde_evento: usize) {
        let Some(h) = self.heroe(a.heroe).map(|h| h.heroe.clone()) else { return };
        let carro_despues = self.estado.ejercito_de_heroe(a.heroe).and_then(|c| self.estado.ejercitos.get(&c)).map(|e| e.columna.carga.clone()).unwrap_or_default();
        let (mut botin, mut perdido) = (Vec::new(), Vec::new());
        let recursos: std::collections::BTreeSet<_> = a.carro.keys().chain(carro_despues.keys()).copied().collect();
        for r in recursos {
            let d = carro_despues.get(&r).copied().unwrap_or(0) - a.carro.get(&r).copied().unwrap_or(0);
            let linea = |n: i64| Dato::Lista(vec![Dato::Texto(r.nombre().into()), Dato::Numero(n)]);
            match d.signum() {
                1 => botin.push(linea(d)),
                -1 => perdido.push(linea(-d)),
                _ => {}
            }
        }
        let (mut objetos, mut objetos_perdidos) = (Vec::new(), Vec::new());
        for ev in self.tr.eventos[desde_evento..].iter().filter(|e| e.codigo == "heroe.botin" && e.heroes == [a.heroe]) {
            for (clave, v) in &ev.valores {
                match (*clave, v) {
                    ("mochila" | "almacen", Dato::Lista(l)) => objetos.extend(l.iter().cloned()),
                    ("perdido", Dato::Lista(l)) => objetos_perdidos.extend(l.iter().cloned()),
                    _ => {}
                }
            }
        }
        let muertos = |e: u64| res.por_escuadra.iter().find(|x| x.escuadra == e).map_or(0, |x| x.muertos);
        let escuadras = a
            .escuadras
            .iter()
            .map(|&(e, (_, xp_antes))| {
                let (cantidad, xp) = h.escuadra(e).map_or((0, xp_antes), |s| (s.cantidad, s.experiencia));
                Dato::Lista(vec![Dato::Texto(ids::escuadra(e)), Dato::Numero(cantidad), Dato::Numero(muertos(e)), Dato::Numero((xp - xp_antes).max(0))])
            })
            .collect();
        let herido = h.herido_hasta != a.herido_hasta && h.esta_herido(t);
        let mut datos = vec![
            ("batalla", b.id as i64),
            ("heroe", a.heroe as i64),
            ("ganaSuBando", (!res.empate && res.ganador == a.lado) as i64),
            ("herido", herido as i64),
            ("monedas", (h.monedas - a.monedas).max(0)),
            ("experiencia", (h.experiencia - a.experiencia).max(0)),
        ];
        datos.extend(a.columna.map(|c| ("columna", c as i64)));
        let valores = vec![
            ("botin", Dato::Lista(botin)),
            ("perdidoDelCarro", Dato::Lista(perdido)),
            ("objetos", Dato::Lista(objetos)),
            ("objetosPerdidos", Dato::Lista(objetos_perdidos)),
            ("escuadras", Dato::Lista(escuadras)),
        ];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![a.heroe], valores, ..EventoNucleo::nuevo("heroe.cierre_batalla", t, datos) });
    }

    /// Lo que una batalla de Unity suma a los logros del servidor (`contadoresDeBatalla` del TypeScript; Tecnologia_Aedas §2.1): lo mismo que un combate con números. La de una avanzada o
    /// un saqueo de pueblo (contextos que el TypeScript no tenía) cuenta como batalla librada y nada más de entonces. Los de las Eras IV y V (Tecnologia_Aedas §2.1), en todas: el resumen con
    /// los héroes que participaron y las escuadras del ticket con los soldados que Unity dice que quedan; y la persecución, si una columna ataca a otra (campo abierto) o a una caravana
    /// (no el acoso de unos bandidos, que no son una columna).
    fn contadores_de_batalla(&self, b: &Batalla, res: &ResultadoDeBatalla) -> tecnologia::contador::Delta {
        use tecnologia::contador::{batalla_unity, combate_resuelto, de_batalla, persecucion, ContextoBatalla, ResumenBatalla};
        let lados = [Lado::Atacante, Lado::Defensor];
        let escuadras = lados.iter().flat_map(|&l| self.participantes_del_lado(b, l).into_iter().flat_map(|p| p.escuadras.iter()).chain(&b.ticket.bando(l).sin_heroe).map(|e| e.tropa).collect::<Vec<_>>());
        let hoplitas = super::logros::con_hoplitas(escuadras);
        let contexto = match b.ticket.contexto {
            Contexto::CampoAbierto { .. } => Some(ContextoBatalla::CampoAbierto),
            Contexto::Caravana { .. } | Contexto::SaqueoCaravana { .. } => Some(ContextoBatalla::Caravana),
            Contexto::CampamentoBandidos { .. } => Some(ContextoBatalla::CampamentoBandidos),
            Contexto::Asedio { asentamiento } => Some(ContextoBatalla::Asedio {
                muralla_completa: self.estado.asentamientos.get(&u64::from(asentamiento)).is_some_and(|a| asentamiento::recintos::muralla_completa(&a.economia.recintos)),
                con_heroe_defensor: !self.participantes_del_lado(b, Lado::Defensor).is_empty(),
            }),
            Contexto::Avanzada { .. } | Contexto::SaqueoPueblo { .. } | Contexto::IntentoOcupacion { .. } | Contexto::ContraRebeldes { .. } | Contexto::Levantamiento { .. } | Contexto::Retoma { .. } => None,
        };
        let mut d = match contexto {
            Some(c) => batalla_unity(c, res.ganador == Lado::Atacante && !res.empate, hoplitas),
            None => combate_resuelto(hoplitas),
        };
        let participo = |h: u64| res.por_heroe.iter().any(|x| x.heroe == h && x.participo);
        let quedan = |e: u64| res.por_escuadra.iter().find(|x| x.escuadra == e).map_or(0, |x| x.supervivientes_al_cierre);
        let heroes = |l: Lado| self.participantes_del_lado(b, l).into_iter().map(|p| p.heroe).filter(|&h| participo(h)).collect::<Vec<u64>>();
        let bando = |l: Lado| {
            let escuadras = self.participantes_del_lado(b, l).into_iter().flat_map(|p| p.escuadras.iter()).chain(&b.ticket.bando(l).sin_heroe);
            self.bando_de_batalla(&heroes(l), escuadras.map(|e| (e.tropa, e.efectivos, quedan(e.id))))
        };
        let resumen = ResumenBatalla {
            atacante: bando(Lado::Atacante),
            defensor: bando(Lado::Defensor),
            con_rey: self.con_rey(lados.iter().flat_map(|&l| heroes(l))),
            gana_el_atacante: res.ganador == Lado::Atacante,
            campo_abierto: matches!(b.ticket.contexto, Contexto::CampoAbierto { .. }),
        };
        // shortcut: en un empate no se suman los contadores de batalla de las Eras IV y V (dependen de quién gana); cuando se quiera, partir `de_batalla` en lo que no depende del ganador.
        if !res.empate {
            d.sumar(&de_batalla(&resumen));
        }
        let columna_ataca = matches!(b.ticket.contexto, Contexto::CampoAbierto { .. } | Contexto::Caravana { .. }) && !self.participantes_del_lado(b, Lado::Atacante).is_empty();
        if columna_ataca {
            d.sumar(&persecucion(&resumen.atacante));
        }
        d
    }

    /// Lo que decide BronzeAge según dónde se combatió (§9, pasos 4 y 5). **Sin** la reputación por defender a un vasallo (5D) ni los contadores de logros (6B, `contadores_de_batalla`); la
    /// experiencia de Facción la da `aplicar_resultado` (5C), y la de bandidos, la captura del campamento.
    fn consecuencias_de_batalla(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, carros: &[(u64, usize, Lado)]) {
        let (ganador, perdedor) = (res.ganador, res.ganador.otro());
        // La plaza madre ya es del atacante (la conquistó otra batalla mientras esta duraba): su pueblo o su avanzada ya son suyos y no se saquean ni caen
        // (revisión del 2026-11-29; el asedio ya lo miraba).
        let ya_es_suya = |madre: Option<u64>| madre.and_then(|m| self.estado.asentamientos.get(&m)).is_some_and(|a| b.ticket.atacante.faccion == Some(a.faccion));
        let avanzada_suya = matches!(b.ticket.contexto, Contexto::Avanzada { avanzada, .. } if ya_es_suya(self.avanzada(avanzada).and_then(|(m, _)| m)));
        let pueblo_suyo = matches!(b.ticket.contexto, Contexto::SaqueoPueblo { pueblo, .. } if ya_es_suya(self.pueblo(pueblo).map(|(m, _)| m)));
        match &b.ticket.contexto {
            // Un asedio ganado por el atacante es una conquista: la plaza pasa a su Facción con el saqueo de siempre (sin Facción, no se conquista nada). Unity no
            // reporta daño: lo pone el saqueo. Ganado por el defensor, nada más (no hay pérdida de carro en un asedio).
            &Contexto::Asedio { asentamiento } => {
                let plaza = asentamiento as u64;
                // El oro se saquea con la conquista o con solo la bandera del Tesoro (Combate §8.1), antes de que la conquista dañe el Tesoro; un asedio perdido sin la bandera no se lleva nada.
                let enemiga = b.ticket.atacante.faccion.filter(|&f| self.estado.asentamientos.get(&plaza).is_some_and(|a| a.faccion != f));
                if enemiga.is_some() && (ganador == Lado::Atacante || res.bandera_del_tesoro()) {
                    let atacantes: Vec<u64> = self.participantes_del_lado(b, Lado::Atacante).iter().map(|q| q.heroe).filter(|&h| res.por_heroe.iter().any(|x| x.heroe == h && x.participo)).collect();
                    self.saquear_oro(t, plaza, &atacantes);
                }
                if let Some(f) = b.ticket.atacante.faccion.filter(|_| ganador == Lado::Atacante) {
                    if self.estado.asentamientos.get(&plaza).is_some_and(|a| a.faccion != f) {
                        let lucharon: Vec<(u64, Vec<u64>)> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| (p.heroe, p.escuadras.iter().map(|e| e.id).collect())).collect();
                        let atacantes = self.columnas_del_bando(b, Lado::Atacante);
                        let robado = self.conquistar_plaza(t, plaza, f, atacantes.first().copied().unwrap_or(0), &lucharon);
                        // La mitad del carro de todos los que defendieron y perdieron es del vencedor, repartida entre sus columnas hasta donde quepa.
                        self.repartir_en_columnas(&atacantes, &robado);
                    }
                }
            }
            // Una avanzada atacada y ganada por el atacante cae como con números: se lleva el almacén que le quepa y queda destruida o en ruinas. Si ya no existe (su madre
            // cayó en ruinas durante la batalla) no queda nada que aplicar.
            &Contexto::Avanzada { avanzada, .. } if ganador == Lado::Atacante && !avanzada_suya => {
                if matches!(self.avanzada(avanzada), Some((Some(_), _))) {
                    self.castigo_a_los_defensores(b);
                }
                let atacantes = self.columnas_del_bando(b, Lado::Atacante);
                self.cae_avanzada(t, avanzada, &atacantes);
            }
            Contexto::Avanzada { .. } => {}
            Contexto::Caravana { .. } => self.consecuencias_de_caravana(t, b, res, carros),
            // Mundo abierto: el bando que pierde entrega la mitad de su carro, que se reparte entre las columnas del que gana, lo que quepa (contra un
            // campamento esa mitad no se la lleva nadie). En campo abierto, además, cada caravana adjunta del perdedor pierde la mitad de sus carros con su carga, como con números.
            Contexto::CampoAbierto { .. } | Contexto::CampamentoBandidos { .. } => {
                let campal = matches!(b.ticket.contexto, Contexto::CampoAbierto { .. });
                let mut robado = Mercancia::new();
                for c in self.columnas_del_bando(b, perdedor) {
                    for (r, n) in self.perder_la_mitad_del_carro(c) {
                        sumar(&mut robado, r, n);
                    }
                    if campal {
                        self.adjuntas_de_la_derrotada(t, c).iter().for_each(|(&r, &n)| sumar(&mut robado, r, n));
                    }
                }
                let ganadoras = self.columnas_del_bando(b, ganador);
                self.repartir_en_columnas(&ganadoras, &robado);
                if ganador == Lado::Atacante {
                    self.captura_de_batalla(t, b);
                }
            }
            &Contexto::SaqueoPueblo { pueblo, .. } if ganador == Lado::Atacante && !pueblo_suyo => {
                if let Some((madre, _)) = self.pueblo(pueblo) {
                    let cr = self.estado.reglas.economia.combate.clone();
                    let columnas = self.columnas_del_bando(b, Lado::Atacante);
                    let mut carros: Vec<CarroDeColumna> = columnas.iter().map(|&c| CarroDeColumna { carga: self.estado.ejercitos[&c].columna.carga.clone(), capacidad: self.capacidad_de_carga(c).unwrap_or(0) }).collect();
                    let almacen = &mut self.estado.asentamientos.get_mut(&madre).expect("existe").economia.pueblos.iter_mut().find(|p| p.id == pueblo).expect("existe").almacen;
                    combate::pueblo::saquear(&cr, almacen, &mut carros);
                    self.saquear_rebano(madre, pueblo, &mut carros);
                    for (&c, carro) in columnas.iter().zip(carros) {
                        self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga = carro.carga;
                        self.tr.tocar(Clase::Ejercito, c);
                    }
                    self.tr.tocar(Clase::Asentamiento, madre);
                    self.castigo_a_los_defensores(b);
                }
            }
            Contexto::SaqueoPueblo { .. } => {}
            // El saqueo de una caravana se juega como una batalla de caravana (autor, 2026-12-13): los carros son de quien dice el resultado, sin el porcentaje de los números, y el campamento y el botín lo viven igual.
            Contexto::SaqueoCaravana { .. } => {
                self.consecuencias_de_caravana(t, b, res, carros);
                self.saqueo_de_batalla(t, b, ganador == Lado::Atacante, Some((res, carros)));
            }
            // El intento de ocupación: si ganan los rebeldes, la estructura queda ocupada. Las bajas ya las puso el cierre de Unity.
            Contexto::IntentoOcupacion { .. } => self.cerrar_intento(t, b, ganador == Lado::Atacante),
            // La lucha contra los rebeldes: si vencen los atacantes, la estructura vuelve a su dueña. Las bajas ya las puso el cierre de Unity.
            Contexto::ContraRebeldes { .. } => self.cerrar_contra_rebeldes(t, b, ganador == Lado::Atacante),
            // El levantamiento: si ganan los rebeldes, la plaza queda tomada; si no, 48 h de calma. Las bajas ya las puso el cierre de Unity.
            Contexto::Levantamiento { .. } => self.cerrar_levantamiento(t, b, ganador == Lado::Atacante),
            // La retoma: si vencen los atacantes, la plaza deja de estar tomada. Las bajas ya las puso el cierre de Unity.
            Contexto::Retoma { .. } => self.cerrar_retoma(t, b, ganador == Lado::Atacante),
        }
        // Sin ganador (empate) no hay quien se quede con la chatarra.
        if !res.empate && !paga_solo_experiencia(&b.ticket.contexto) {
            self.recoger_chatarra(b, res);
        }
    }

    /// Una batalla de caravana acaba (DISENO_CARAVANAS §6, §7 y §11). La carga va dentro de los carros: el bando que pierde no entrega la mitad de la de su ejército, solo cambian de manos los
    /// carros, cada uno con lo suyo, y disputa o aguante no cambian nada (sin el 70 % ni carro salvado). Cada carro va al bando que dice `objetivos` (el que no se nombra se queda con su dueño); lo de
    /// un bando va a su ejército inicial (o al siguiente) como una caravana nueva con todos sus carros: los comerciales robados y el carro de la de fundación, con sus materiales, cuya caravana deja de existir.
    /// Sin ejército que los reciba, véase [`Nucleo::enganchar_robadas`]. Los bandidos destruyen lo que se llevan. La escolta cedida solo cae a 0 si su bando pierde de verdad.
    fn consecuencias_de_caravana(&mut self, t: Instante, b: &Batalla, res: &ResultadoDeBatalla, carros: &[(u64, usize, Lado)]) {
        let (Contexto::Caravana { caravanas, punto, .. } | Contexto::SaqueoCaravana { caravanas, punto, .. }) = &b.ticket.contexto else { return };
        // Lo que se lleva cada bando: sus carros y la carga que llevan.
        let mut botin: Vec<(Lado, Vec<comercio::caravana::Carro>, Mercancia)> = vec![];
        for k in caravanas {
            let gana = |i: usize| carros.iter().find(|&&(c, j, _)| c == k.id && j == i).map_or(k.lado, |&(_, _, l)| l);
            let perdidos: Vec<usize> = (0..k.carros).filter(|&i| gana(i) != k.lado).collect();
            if perdidos.is_empty() {
                continue;
            }
            let quien = k.lado.otro();
            let (robados, carga) = if k.clase == ClaseCaravana::Fundacion || self.estado.fundacion.caravanas.contains_key(&k.id) {
                // El carro de la de fundación no tiene tipo ni animal propios: pasa a ser uno básico con buey, para que la caravana nueva se pueda mover.
                let materiales = self.destruir_fundacion_perdida(t, k.id);
                (vec![comercio::caravana::Carro { tipo: comercio::caravana::TipoCarro::Basico, animal: Some(comercio::caravana::Animal::Buey) }], materiales)
            } else {
                let Some((antes, escolta)) = self.estado.comercio.caravana(k.id).map(|c| (c.carros.clone(), c.escolta.iter().map(|e| e.id).collect::<Vec<_>>())) else { continue };
                // La escolta cae (Doc 5.15.5, queda a 0 y `caer_caravana` la devuelve al campamento de su héroe) solo si su bando pierde de verdad: no por perder un carro en un empate o una victoria.
                // En un saqueo no: la escolta paga las bajas que diga el resultado, como en el de los números (Orden_Publico §7.3).
                let cae = !res.empate && res.ganador != k.lado && matches!(b.ticket.contexto, Contexto::Caravana { .. });
                if cae {
                    for id in escolta {
                        if let Some(s) = self.escuadra_mut(id) {
                            s.cantidad = 0;
                        }
                    }
                }
                let perdidos: Vec<usize> = perdidos.into_iter().filter(|&i| i < antes.len()).collect();
                let robados: Vec<_> = perdidos.iter().map(|&i| antes[i].clone()).collect();
                let p = self.caer_caravana(t, k.id, Modalidad::Disputa, Some(&perdidos), cae);
                (robados, p.carga_perdida)
            };
            match botin.iter_mut().find(|(l, ..)| *l == quien) {
                Some((_, cs, m)) => {
                    cs.extend(robados);
                    carga.into_iter().for_each(|(r, n)| sumar(m, r, n));
                }
                None => botin.push((quien, robados, carga)),
            }
        }
        for (lado, carros, carga) in botin {
            self.enganchar_robadas(t, b, lado, *punto, carros, carga);
        }
    }

    /// El ejército que inició la batalla por `lado` o, si ya no está, el siguiente de ese bando. Los bandidos y las caravanas solas no tienen ninguno.
    fn ejercito_inicial(&self, b: &Batalla, lado: Lado) -> Option<u64> {
        self.columnas_del_bando(b, lado).into_iter().find(|c| self.estado.ejercitos[c].columna.tipo == TipoColumna::Ejercito)
    }

    /// Los carros robados, con lo que llevan, son una caravana nueva del bando `lado`: enganchada a su ejército inicial (o al siguiente) con el origen en la plaza de su Facción más cercana a la batalla (11.8).
    /// Sin ejército (se fue y no queda otro, o es una caravana sola) queda parada en esa plaza, que está en la Facción del bando. Los bandidos (sin Facción) lo destruyen.
    /// shortcut: sin plazas de la Facción, lo robado se destruye (el origen de una caravana comercial es una plaza y sus lectores la dan por existente); mejorarlo cuando un campamento de mercenarios pueda ser origen de una caravana.
    fn enganchar_robadas(&mut self, t: Instante, b: &Batalla, lado: Lado, punto: Punto, carros: Vec<comercio::caravana::Carro>, carga: Mercancia) {
        let ejercito = self.ejercito_inicial(b, lado);
        let (aqui, faccion) = match ejercito {
            Some(c) => (self.estado.ejercitos[&c].posicion_en(t), self.estado.ejercitos[&c].columna.faccion),
            None => (punto, b.ticket.bando(lado).faccion),
        };
        let Some((origen, plaza)) = self.estado.asentamientos.iter().filter(|(_, a)| faccion.is_some() && Some(a.faccion) == faccion).min_by_key(|&(&id, a)| (a.posicion.dist2(punto), id)).map(|(&id, a)| (id, a.posicion)) else { return };
        let id = self.estado.comercio.siguiente_caravana;
        self.estado.comercio.siguiente_caravana += 1;
        let mut k = comercio::caravana::Caravana::nueva(id, super::mercado::id32(origen), if ejercito.is_some() { aqui } else { plaza });
        (k.carros, k.contenido) = (carros, carga);
        if ejercito.is_some() {
            k.adjuntar().expect("nace disponible");
        }
        self.estado.comercio.flota.push(k);
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, origen);
        let Some(ejercito) = ejercito else { return };
        let e = self.estado.ejercitos.get_mut(&ejercito).expect("existe");
        e.caravanas_adjuntas.push(id);
        e.caravanas_adjuntas.sort_unstable();
        e.version = self.estado.version;
        // La columna sigue apartada por la batalla: su marcha se reescala sola en `reponer_columna`.
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.evento("ejercito.caravana_adjuntada", t, ejercito, None, vec![("caravana", id as i64), ("robada", 1)]);
    }

    /// Un saqueo de caravana decidido en su batalla, con el resultado de Unity o sin él (se agotó el tiempo): aplica sus consecuencias con las bajas de la defensa y los héroes que lucharon en ella
    /// (con resultado, los que participaron; sin él, todos los del ticket). Con resultado, sus carros ya cambiaron de manos ([`Nucleo::consecuencias_de_caravana`]).
    fn saqueo_de_batalla(&mut self, t: Instante, b: &Batalla, gana_el_bandido: bool, con: Option<(&ResultadoDeBatalla, &[(u64, usize, Lado)])>) {
        let res = con.map(|(r, _)| r);
        let participo = |h: u64| res.is_none_or(|r| r.por_heroe.iter().any(|x| x.heroe == h && x.participo));
        let defensores: Vec<u64> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| p.heroe).filter(|&h| participo(h)).collect();
        let de_la_defensa = |e: u64| b.ticket.defensor.sin_heroe.iter().any(|x| x.id == e) || self.participantes_del_lado(b, Lado::Defensor).iter().any(|p| p.escuadras.iter().any(|x| x.id == e));
        let bajas = res.map_or(0, |r| r.por_escuadra.iter().filter(|e| de_la_defensa(e.escuadra)).map(|e| e.muertos).sum());
        self.cerrar_saqueo_de_batalla(t, b, gana_el_bandido, defensores, bajas, con.map(|(_, c)| c));
    }

    /// Los defensores de un pueblo o de una avanzada han perdido sin que haya conquista: todos los que defendieron, residentes o visitantes amigos, pierden la mitad de su carro, que se
    /// reparte entre las columnas atacantes hasta donde quepa (Entrar con todo, 2026-10-22, tercera ronda).
    fn castigo_a_los_defensores(&mut self, b: &Batalla) {
        let defensores: Vec<u64> = self.participantes_del_lado(b, Lado::Defensor).iter().map(|p| p.heroe).collect();
        let robado = self.pierden_la_mitad_del_carro(&defensores);
        let atacantes = self.columnas_del_bando(b, Lado::Atacante);
        self.repartir_en_columnas(&atacantes, &robado);
    }

    /// El atacante gana contra un campamento de bandidos: desaparece y paga su botín (las caravanas, en `consecuencias_de_caravana`).
    fn captura_de_batalla(&mut self, t: Instante, b: &Batalla) {
        let atacantes = self.columnas_del_bando(b, Lado::Atacante);
        match &b.ticket.contexto {
            &Contexto::CampamentoBandidos { campamento, .. } => {
                let campamento = u64::from(campamento);
                let Some((nivel, origen)) = self.estado.combate.bandidos.get(&campamento).map(|c| (c.nivel, c.origen)) else { return };
                let heroes: Vec<u64> = self.participantes_del_lado(b, Lado::Atacante).iter().map(|p| p.heroe).collect();
                let (recursos, _) = self.botin_de_los_heroes(heroes, origen, nivel, t);
                self.repartir_en_columnas(&atacantes, &recursos);
                self.destruir_bandidos(campamento, t);
                self.experiencia_de_bandidos(t, b.ticket.atacante.faccion);
            }
            _ => {}
        }
    }

    /// Los participantes de un bando que no han salido (los del ticket y las incorporaciones).
    fn participantes_del_lado<'a>(&self, b: &'a Batalla, lado: Lado) -> Vec<&'a Participante> {
        let t = &b.ticket;
        t.bando(lado).participantes.iter().chain(b.incorporaciones.iter().filter(|i| i.lado == lado).map(|i| &i.participante)).filter(|p| !b.salio(p.heroe)).collect()
    }

    /// La chatarra de las bajas (Doc 4.2.1): el equipo de **todos** los caídos, de los dos bandos, se lo queda quien gana, a los carros de sus columnas (lo que
    /// quepa); si defiende una plaza y gana, a su almacén. Sin columna que la lleve (caravana o campamento vencedores) se pierde.
    fn recoger_chatarra(&mut self, b: &Batalla, res: &ResultadoDeBatalla) {
        let cr = self.estado.reglas.economia.combate.clone();
        let mut chatarra = Mercancia::new();
        for e in &res.por_escuadra {
            let Some(s) = b.escuadras_de().find(|s| s.id == e.escuadra) else { continue };
            for (r, n) in cr.chatarra.de_muertos(s.tropa, e.muertos) {
                sumar(&mut chatarra, r, n);
            }
        }
        // La chatarra se suma exacta y queda en unidades enteras, hacia abajo (C3b): la fracción no la coge nadie.
        chatarra.values_mut().for_each(|n| *n = base::entero(*n));
        chatarra.retain(|_, n| *n > 0);
        if chatarra.is_empty() {
            return;
        }
        // Si defiende una plaza o una avanzada y gana, la chatarra va al almacén de la plaza (la madre, en una avanzada).
        let plaza = match (&b.ticket.contexto, res.ganador) {
            (&Contexto::Asedio { asentamiento }, Lado::Defensor) => Some(asentamiento as u64),
            (&Contexto::Avanzada { avanzada, .. }, Lado::Defensor) => self.avanzada(avanzada).and_then(|(madre, _)| madre),
            _ => None,
        };
        if let Some(plaza) = plaza {
            if let Some(a) = self.estado.asentamientos.get_mut(&plaza) {
                chatarra.iter().for_each(|(&r, &n)| {
                    a.economia.almacen.agregar(r, n);
                });
                self.tr.tocar(Clase::Asentamiento, plaza);
            }
            return;
        }
        let ganadoras = self.columnas_del_bando(b, res.ganador);
        self.repartir_en_columnas(&ganadoras, &chatarra);
    }
}

/// Los tokens de una asignación en un orden que no depende de cuándo llegó cada uno (para saber si un mensaje cambió algo).
fn ordenados(tokens: Option<Vec<Token>>) -> Vec<Token> {
    let mut v = tokens.unwrap_or_default();
    v.sort_by_key(|t| t.heroe);
    v
}

/// El histórico de batallas de la partida (§3.3), en la carpeta del núcleo persistente: un JSON por línea, `{ gameId, archivadaMs, batalla }`.
pub const HISTORICO_DE_BATALLAS: &str = "batallas.jsonl";

fn lado_json(l: Lado) -> &'static str {
    match l {
        Lado::Atacante => "atacante",
        Lado::Defensor => "defensor",
    }
}

impl Nucleo {
    /// Una batalla retirada: con persistencia se anexa al histórico (paridad P4, `<gameId>.batallas.jsonl` del TypeScript); sin ella se guarda para `tomar_batallas_retiradas`. La repetición
    /// del registro al recuperar puede anexar otra vez la misma: quien lo lee descarta las repetidas por `batalla.id`, como el TypeScript.
    fn archivar_batalla(&mut self, b: Batalla) {
        let Some(dir) = self.persist.as_ref().map(|p| p.dir.clone()) else {
            self.retiradas.push(b);
            return;
        };
        let linea = format!("{}\n", self.historico_de_batalla(&b));
        let anexar = || -> std::io::Result<()> {
            use std::io::Write;
            std::fs::OpenOptions::new().create(true).append(true).open(dir.join(HISTORICO_DE_BATALLAS))?.write_all(linea.as_bytes())
        };
        if let Err(e) = anexar() {
            eprintln!("nucleo: no se pudo anexar la batalla {} al histórico ({e})", b.id);
        }
    }

    /// La línea del histórico: la batalla entera, legible (ids del contrato, instantes de mundo en ms).
    pub fn historico_de_batalla(&self, b: &Batalla) -> serde_json::Value {
        use serde_json::json;
        let escuadras = |v: &[combate::ciclo::EscuadraEnBatalla]| v.iter().map(|s| json!({ "id": s.id, "tropa": format!("{:?}", s.tropa), "efectivos": s.efectivos, "dueno": s.dueno, "nivel": s.nivel })).collect::<Vec<_>>();
        let participante = |p: &combate::ciclo::Participante| json!({ "heroe": p.heroe, "faccion": p.faccion, "controlador": format!("{:?}", p.controlador), "escuadras": escuadras(&p.escuadras) });
        let bando = |x: &combate::ciclo::BandoDeTicket| json!({ "faccion": x.faccion, "capacidad": x.capacidad, "participantes": x.participantes.iter().map(participante).collect::<Vec<_>>(), "sinHeroe": escuadras(&x.sin_heroe) });
        let resultado = b.resultado.as_ref().map(|r| {
            json!({
                "resultadoId": r.resultado_id, "revision": r.revision, "intento": r.intento, "inicio": r.inicio, "fin": r.fin, "ganador": lado_json(r.ganador), "razon": format!("{:?}", r.razon),
                "objetivos": r.objetivos.iter().map(|(o, l)| json!({ "objetivo": o, "lado": l.map(lado_json) })).collect::<Vec<_>>(),
                "porEscuadra": r.por_escuadra.iter().map(|s| json!({ "escuadra": s.escuadra, "desplegados": s.desplegados, "supervivientes": s.supervivientes_al_cierre, "muertos": s.muertos })).collect::<Vec<_>>(),
                "porHeroe": r.por_heroe.iter().map(|h| json!({ "heroe": h.heroe, "participo": h.participo, "sobrevivio": h.sobrevivio_al_cierre, "derrotado": h.derrotado })).collect::<Vec<_>>(),
                "versionServidor": r.version_servidor, "carrosPerdidos": r.carros_perdidos, "empate": r.empate,
            })
        });
        let contexto: serde_json::Map<String, serde_json::Value> = objetivo_de_contexto(&b.ticket.contexto).into_iter().map(|(k, v)| (k.to_string(), json!(v))).chain([("tipo".to_string(), json!(numero_de_contexto(&b.ticket.contexto)))]).collect();
        json!({
            "gameId": self.id_de_partida(),
            "archivadaMs": acceso_ahora_ms(),
            "batalla": {
                "id": b.id, "battleId": self.uuid_de_batalla(b.id), "estado": format!("{:?}", b.estado), "iniciadaPor": b.iniciada_por, "punto": { "x": b.punto.x, "y": b.punto.y },
                "contexto": contexto, "revision": b.ticket.revision, "duracionMaxima": b.ticket.duracion_maxima,
                "atacante": bando(&b.ticket.atacante), "defensor": bando(&b.ticket.defensor),
                "incorporaciones": b.incorporaciones.iter().map(|i| json!({ "secuencia": i.secuencia, "lado": lado_json(i.lado), "participante": participante(&i.participante) })).collect::<Vec<_>>(),
                "salidas": b.salidas.iter().map(|s| json!({ "heroe": s.heroe, "motivo": format!("{:?}", s.motivo), "derrotado": s.derrotado, "en": s.en })).collect::<Vec<_>>(),
                "expiraEn": b.expira_en, "convocatoriaHasta": b.convocatoria_hasta, "iniciadaEn": b.iniciada_en, "aplicadaEn": b.aplicada_en, "cerradaEn": b.cerrada_en,
                "asignacion": b.asignacion.as_ref().map(|a| json!({ "intento": a.intento, "instancia": { "host": a.instancia.host, "puerto": a.instancia.puerto, "protocolo": a.instancia.protocolo } })),
                "resultado": resultado,
            }
        })
    }
}

/// El reloj de pared (ms desde 1970): solo para fechar el archivo, nunca entra en el estado.
fn acceso_ahora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

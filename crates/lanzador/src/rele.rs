//! El relé (2026-12-14, coste en AWS): el proceso de batalla que arranca el lanzador por cada batalla cuando las juega el servidor de batallas del navegador
//! (`BronzeAgeClient/servidor-batalla`) en vez de Conquest. Es el `rele.ts` de ese servidor pasado a Rust: el de Node pesaba unos 40 MB por batalla, este, unos pocos. Lo lleva
//! `bronzeage-lanzador rele` (el que arranca el lanzador con `LANZADOR_PROCESO=rele`).
//!
//! 1. Lee del socket del lanzador el ticket y la asignación y manda el inicio.
//! 2. Sin ningún humano, la resuelve con números en el acto ([`con_numeros`]).
//! 3. Con humanos, se la pasa al servidor de batallas (`BATALLAS`/rele/<battleId>, con `SECRETO_RELE` en `x-secreto-rele`): el ticket y la asignación en Protobuf y base64, y los
//!    datos de juego que pide al motor (`GET /v1/datos`, en `LANZADOR_MOTOR`); le reenvía las incorporaciones y los tokens, y devuelve al lanzador las salidas y el resultado.
//! 4. Cuando el motor acusa el resultado, sale.
//! 5. Si pierde el servidor de batallas a mitad, reintenta 5 veces cada 3 s; si el servidor ya no la tiene (cierra con 4004) o fallan todos, saca a cada héroe sin castigo
//!    (libres en el acto, con sus escuadras enteras) y sale sin resultado: el motor la da por fallida al vencer su plazo. Si no hay servidor de batallas desde el principio, con números.

use std::{collections::VecDeque, time::Duration};

use contrato::v1::{self as pb, mensaje_de_servidor_de_batalla as de_srv, mensaje_para_proceso_de_batalla as al_proceso, MensajeDeServidorDeBatalla, MensajeParaProcesoDeBatalla};
use data_encoding::BASE64;
use futures_util::{Sink, SinkExt, StreamExt};
use prost::Message as _;
use serde_json::{json, Value};
use tokio::{io::BufReader, net::TcpStream};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, protocol::frame::coding::CloseCode, Message};

use crate::{marco, SCHEMA_VERSION};

const REINTENTOS: u32 = 5;
const ENTRE_REINTENTOS: Duration = Duration::from_secs(3);
/// Con este código cierra el servidor de batallas la de una batalla que ya no tiene (se reinició).
const PERDIDA: u16 = 4004;

fn arg(nombre: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == nombre).and_then(|i| a.get(i + 1)).cloned()
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Lo que el servidor de batallas necesita de los datos de juego del motor (`datosDe` de `batalla.ts`).
pub fn datos_de(v: &Value) -> Value {
    let d = &v["documentos"];
    let militar = &d["Combate"]["MILITAR"];
    json!({
        "tropas": d["Heroe_Y_Tropa"]["TROPAS_RECLUTABLES"],
        "varianza": militar["varianzaCombate"],
        "poderPorHeroe": militar["poderPorHeroe"],
        "porNivel": militar["bonusPoderPorNivelEscuadra"],
        "bandidos": d["Generacion_Del_Mundo"]["CAMPAMENTOS_BANDIDOS"]["niveles"],
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Lado {
    Atacante,
    Defensor,
}

impl Lado {
    fn de(l: i32) -> Lado {
        if l == pb::LadoId::Atacante as i32 { Lado::Atacante } else { Lado::Defensor }
    }
    fn id(self) -> pb::LadoId {
        match self {
            Lado::Atacante => pb::LadoId::Atacante,
            Lado::Defensor => pb::LadoId::Defensor,
        }
    }
}

fn bando(t: &pb::BattleTicket, l: Lado) -> Option<&pb::BattleSide> {
    match l {
        Lado::Atacante => t.atacante.as_ref(),
        Lado::Defensor => t.defensor.as_ref(),
    }
}

/// Los participantes: los del ticket y los que se unieron, con su lado.
fn participantes<'a>(t: &'a pb::BattleTicket, inc: &'a [pb::IncorporacionBatalla]) -> Vec<(Lado, &'a pb::BattleParticipantSnapshot)> {
    let del = |l| bando(t, l).into_iter().flat_map(|b| &b.participantes).map(move |p| (l, p));
    del(Lado::Atacante).chain(del(Lado::Defensor)).chain(inc.iter().filter_map(|i| Some((Lado::de(i.lado), i.participante.as_ref()?)))).collect()
}

/// Todas las escuadras, sin repetir y con su lado: las de los participantes, las sin héroe y las incorporadas.
fn escuadras<'a>(t: &'a pb::BattleTicket, inc: &'a [pb::IncorporacionBatalla]) -> Vec<(Lado, &'a pb::SquadSnapshot)> {
    let mut v: Vec<(Lado, &pb::SquadSnapshot)> = Vec::new();
    let mut poner = |l, e: &'a pb::SquadSnapshot| {
        if !v.iter().any(|(_, x)| x.squad_id == e.squad_id) {
            v.push((l, e));
        }
    };
    for l in [Lado::Atacante, Lado::Defensor] {
        if let Some(b) = bando(t, l) {
            b.participantes.iter().flat_map(|p| &p.escuadras).chain(&b.escuadras_sin_heroe).for_each(|e| poner(l, e));
        }
    }
    for i in inc {
        i.participante.iter().flat_map(|p| &p.escuadras).for_each(|e| poner(Lado::de(i.lado), e));
    }
    v
}

/// Los bandidos que pone el servidor con la plantilla de su nivel: los de un campamento atacado (defensor vacío) o los que saquean una caravana (atacante vacío).
fn bandidos(t: &pb::BattleTicket) -> Option<(Lado, u32)> {
    let vacio = |b: Option<&pb::BattleSide>| b.is_none_or(|b| b.participantes.is_empty() && b.escuadras_sin_heroe.is_empty());
    match t.contexto_estrategico.as_ref()?.tipo.as_ref()? {
        pb::contexto_estrategico::Tipo::CampamentoBandidos(c) if vacio(t.defensor.as_ref()) => Some((Lado::Defensor, c.nivel)),
        pb::contexto_estrategico::Tipo::SaqueoCaravana(c) if vacio(t.atacante.as_ref()) => Some((Lado::Atacante, c.nivel)),
        _ => None,
    }
}

/// Los carros de una batalla de caravana o del saqueo de una, en el orden del ticket (uno anterior al contrato 0.56 trae una sola caravana, la del defensor).
fn carros(t: &pb::BattleTicket) -> Vec<String> {
    let caravanas: Vec<&[pb::CarroEnBatalla]> = match t.contexto_estrategico.as_ref().and_then(|c| c.tipo.as_ref()) {
        Some(pb::contexto_estrategico::Tipo::Caravana(c)) if c.caravanas.is_empty() => vec![&c.carros],
        Some(pb::contexto_estrategico::Tipo::Caravana(c)) => c.caravanas.iter().map(|k| k.carros.as_slice()).collect(),
        Some(pb::contexto_estrategico::Tipo::SaqueoCaravana(c)) => c.caravanas.iter().map(|k| k.carros.as_slice()).collect(),
        _ => vec![],
    };
    caravanas.into_iter().flatten().map(|x| x.carro_id.clone()).collect()
}

/// El azar con semilla del servidor de batallas (`azarDe`, mulberry32 sobre el FNV del `battle_id`): la misma batalla sale igual con el relé de Node y con este.
fn azar(semilla: &str) -> impl FnMut() -> f64 {
    let mut h = semilla.encode_utf16().fold(2_166_136_261u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    move || {
        h = h.wrapping_add(0x6d2b_79f5);
        let mut t = (h ^ (h >> 15)).wrapping_mul(1 | h);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Una batalla sin ningún humano, con números (`resolverConNumeros`): el poder de cada bando, una tirada `poder × (1 ± varianza)` cada uno (el empate, para el defensor) y un 5 % de
/// bajas al ganador y un 25 % al perdedor, por escuadra. Dura 1 s. En una caravana cuenta como un exterminio: todos los carros, para el que gana. `None` si a los datos de juego les
/// falta alguna cifra que la batalla necesita.
pub fn con_numeros(t: &pb::BattleTicket, a: &pb::BattleServerAssignment, inc: &[pb::IncorporacionBatalla], datos: &Value, ahora: i64) -> Option<pb::BattleResult> {
    let (escuadras, participantes) = (escuadras(t, inc), participantes(t, inc));
    let poder_base = |tropa: &str| datos["tropas"].as_array()?.iter().find(|q| q["id"] == tropa)?["poderBase"].as_f64();
    let poder = |l: Lado| -> Option<f64> {
        let mut tropas = 0.0;
        for (_, e) in escuadras.iter().filter(|(x, _)| *x == l) {
            tropas += poder_base(&e.tropa_id)? * f64::from(e.efectivos_autorizados) * (1.0 + datos["porNivel"].as_f64()? * f64::from(e.nivel));
        }
        let heroes = datos["poderPorHeroe"].as_f64()? * participantes.iter().filter(|(x, _)| *x == l).count() as f64;
        let bandidos = match bandidos(t).filter(|(x, _)| *x == l) {
            Some((_, nivel)) => datos["bandidos"][nivel.to_string()]["poder"].as_f64()?,
            None => 0.0,
        };
        Some(tropas + heroes + bandidos)
    };
    let varianza = datos["varianza"].as_f64()?;
    let mut azar = azar(&t.battle_id);
    let mut tirada = |l| Some(poder(l)? * (1.0 + (azar() * 2.0 - 1.0) * varianza));
    let (pa, pd) = (tirada(Lado::Atacante)?, tirada(Lado::Defensor)?);
    let ganador = if pa > pd { Lado::Atacante } else { Lado::Defensor };
    let carros = carros(t);
    let razon = if ganador == Lado::Atacante || !carros.is_empty() { pb::RazonVictoria::Aniquilacion } else { pb::RazonVictoria::TiempoAgotado };
    Some(pb::BattleResult {
        schema_version: SCHEMA_VERSION,
        battle_id: t.battle_id.clone(),
        result_id: format!("res-{}-{}", t.battle_id, a.intento_asignacion_id),
        ticket_revision: t.ticket_revision,
        intento_asignacion_id: a.intento_asignacion_id.clone(),
        inicio_ms: ahora - 1000,
        fin_ms: ahora,
        ganador: ganador.id() as i32,
        empate: false,
        razon: razon as i32,
        objetivos: carros.into_iter().map(|c| pb::ObjetivoResultado { objetivo_id: c, capturado_por: Some(ganador.id() as i32) }).collect(),
        por_escuadra: escuadras
            .iter()
            .map(|(l, e)| {
                let muertos = (f64::from(e.efectivos_autorizados) * if *l == ganador { 0.05 } else { 0.25 }).round() as u32;
                pb::ResultadoEscuadra { squad_id: e.squad_id.clone(), desplegados: e.efectivos_autorizados, supervivientes_al_cierre: e.efectivos_autorizados - muertos, muertos }
            })
            .collect(),
        por_heroe: participantes.iter().map(|(l, p)| pb::ResultadoHeroe { heroe_id: p.heroe_id.clone(), participo: true, sobrevivio_al_cierre: true, derrotado: Some(*l != ganador) }).collect(),
        // como el `rele.ts` al que sustituye: la resuelve el montaje de batallas del navegador
        version_servidor: format!("bronzeage-client-batallas (relé del lanzador {})", env!("CARGO_PKG_VERSION")),
        carros_perdidos: vec![],
    })
}

const SIN_CIFRAS: &str = "a /v1/datos le faltan cifras de combate: sin resultado con números";

/// Cada héroe sale como desconectado, sin derrota y con sus escuadras enteras: el motor los suelta en el acto y la batalla queda «fallida» al vencer su plazo.
fn sin_castigo(t: &pb::BattleTicket, a: &pb::BattleServerAssignment, inc: &[pb::IncorporacionBatalla]) -> Vec<pb::SalidaBatalla> {
    participantes(t, inc)
        .into_iter()
        .map(|(_, p)| pb::SalidaBatalla {
            schema_version: SCHEMA_VERSION,
            battle_id: t.battle_id.clone(),
            ticket_revision: t.ticket_revision,
            intento_asignacion_id: a.intento_asignacion_id.clone(),
            heroe_id: p.heroe_id.clone(),
            motivo: pb::MotivoSalida::SalidaDesconexion as i32,
            derrotado: false,
            escuadras: p.escuadras.iter().map(|e| pb::ResultadoEscuadraSalida { squad_id: e.squad_id.clone(), supervivientes: e.efectivos_autorizados, muertos: 0 }).collect(),
        })
        .collect()
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn conectar(batallas: &str, secreto: &str, id: &str) -> Result<Ws, String> {
    let mut peticion = format!("{batallas}/rele/{id}").into_client_request().map_err(|e| e.to_string())?;
    peticion.headers_mut().insert("x-secreto-rele", secreto.parse().map_err(|_| "SECRETO_RELE no vale como cabecera".to_owned())?);
    let (ws, _) = tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(peticion)).await.map_err(|_| "no contesta".to_owned())?.map_err(|e| e.to_string())?;
    Ok(ws)
}

async fn vaciar<S: Sink<Message> + Unpin>(ws: &mut S, cola: &mut VecDeque<Value>) -> Result<(), S::Error> {
    while let Some(m) = cola.front() {
        ws.send(Message::text(m.to_string())).await?;
        cola.pop_front();
    }
    Ok(())
}

/// Juega la batalla de los argumentos del proceso y vuelve al acabar.
pub async fn correr() {
    let (Some(lanzador), Some(id)) = (arg("--lanzador"), arg("--batalla")) else {
        eprintln!("uso: bronzeage-lanzador rele --batalla <uuid> --lanzador <host:puerto> [--puerto <n>]");
        std::process::exit(2);
    };
    let var = |n: &str, d: &str| std::env::var(n).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_owned());
    let (motor, batallas, secreto) = (var("LANZADOR_MOTOR", "127.0.0.1:7878"), var("BATALLAS", "ws://127.0.0.1:8790"), var("SECRETO_RELE", ""));
    let log = |s: &str| println!("relé {id}: {s}");
    let tcp = TcpStream::connect(&lanzador).await.expect("conectar con el lanzador");
    let (lectura, mut escritura) = tcp.into_split();
    let mensajes = marco::mensajes::<MensajeParaProcesoDeBatalla, _>(BufReader::new(lectura));
    tokio::pin!(mensajes);
    let mandar = |c| MensajeDeServidorDeBatalla { envio_id: 0, cuerpo: Some(c) };
    let b64 = |m: &dyn Fn() -> Vec<u8>| BASE64.encode(&m());

    let mut ticket: Option<pb::BattleTicket> = None;
    let mut empezada: Option<(pb::BattleServerAssignment, Value)> = None;
    let mut incorporaciones: Vec<pb::IncorporacionBatalla> = Vec::new();
    let mut ws: Option<Ws> = None;
    // Lo que llega para el servidor de batallas mientras no está conectado.
    let mut cola = VecDeque::new();
    let (mut conectado, mut con_resultado, mut fallos) = (false, false, 0u32);
    let mut reintento: Option<tokio::time::Instant> = None;

    loop {
        // Conectar (o reconectar) con el servidor de batallas cuando toca.
        if let (Some(cuando), Some((a, datos))) = (reintento, empezada.as_ref()) {
            if tokio::time::Instant::now() >= cuando {
                reintento = None;
                let t = ticket.as_ref().unwrap();
                match conectar(&batallas, &secreto, &t.battle_id).await {
                    Ok(mut w) => {
                        let hola = json!({ "ticket": b64(&|| t.encode_to_vec()), "asignacion": b64(&|| a.encode_to_vec()), "datos": datos, "retomar": conectado });
                        let retomando = conectado;
                        if w.send(Message::text(hola.to_string())).await.is_ok() {
                            conectado = true;
                            if vaciar(&mut w, &mut cola).await.is_ok() {
                                log(&format!("{}en el servidor de batallas ({} humanos)", if retomando { "de vuelta " } else { "" }, a.tokens_participante.len()));
                                fallos = 0;
                                ws = Some(w);
                                continue;
                            }
                        }
                        fallos += 1;
                        if fallos > REINTENTOS {
                            log(&format!("{REINTENTOS} reintentos sin poder enviar al servidor de batallas"));
                            break;
                        }
                        log(&format!("servidor de batallas sin respuesta al enviar: reintento {fallos} de {REINTENTOS}"));
                        reintento = Some(tokio::time::Instant::now() + ENTRE_REINTENTOS);
                    }
                    Err(e) if !conectado => {
                        // Sin servidor de batallas desde el principio, con números: que la columna no se quede bloqueada hasta que el lanzador mate el proceso.
                        log(&format!("servidor de batallas: {e}; con números"));
                        let Some(r) = con_numeros(t, a, &incorporaciones, datos, ahora_ms()) else {
                            log(SIN_CIFRAS);
                            break;
                        };
                        con_resultado = true;
                        if marco::escribir(&mut escritura, &mandar(de_srv::Cuerpo::Resultado(r))).await.is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        fallos += 1;
                        if fallos > REINTENTOS {
                            log(&format!("{REINTENTOS} reintentos sin servidor de batallas ({e})"));
                            break;
                        }
                        log(&format!("servidor de batallas perdido: reintento {fallos} de {REINTENTOS}"));
                        reintento = Some(tokio::time::Instant::now() + ENTRE_REINTENTOS);
                    }
                }
            }
        }
        let espera = reintento.unwrap_or_else(|| tokio::time::Instant::now() + Duration::from_secs(3600));
        tokio::select! {
            m = mensajes.next() => {
                let Some(Ok(m)) = m else { return };
                let al_servidor = match m.cuerpo {
                    Some(al_proceso::Cuerpo::Ticket(t)) => {
                        incorporaciones.clear();
                        empezada = None;
                        cola.clear();
                        ws = None;
                        reintento = None;
                        conectado = false;
                        con_resultado = false;
                        fallos = 0;
                        ticket = Some(t);
                        None
                    }
                    Some(al_proceso::Cuerpo::Asignacion(a)) => {
                        let Some(t) = ticket.as_ref() else { continue };
                        let inicio = pb::InicioBatalla { schema_version: SCHEMA_VERSION, battle_id: t.battle_id.clone(), ticket_revision: t.ticket_revision, intento_asignacion_id: a.intento_asignacion_id.clone() };
                        if marco::escribir(&mut escritura, &mandar(de_srv::Cuerpo::Inicio(inicio))).await.is_err() {
                            return;
                        }
                        let datos = match crate::motor::get(&motor, "/v1/datos").await {
                            Ok((200, v)) => datos_de(&v),
                            otro => {
                                log(&format!("/v1/datos: {otro:?}"));
                                return;
                            }
                        };
                        if a.tokens_participante.is_empty() {
                            let Some(r) = con_numeros(t, &a, &incorporaciones, &datos, ahora_ms()) else {
                                log(SIN_CIFRAS);
                                empezada = Some((a, datos));
                                break;
                            };
                            log(&format!("sin humanos: con números, gana el {}", if r.ganador == pb::LadoId::Atacante as i32 { "atacante" } else { "defensor" }));
                            con_resultado = true;
                            if marco::escribir(&mut escritura, &mandar(de_srv::Cuerpo::Resultado(r))).await.is_err() {
                                return;
                            }
                        } else {
                            reintento = Some(tokio::time::Instant::now());
                        }
                        empezada = Some((a, datos));
                        None
                    }
                    Some(al_proceso::Cuerpo::Incorporacion(i)) => {
                        let v = json!({ "incorporacion": BASE64.encode(&i.encode_to_vec()) });
                        incorporaciones.push(i);
                        Some(v)
                    }
                    Some(al_proceso::Cuerpo::Tokens(x)) => Some(json!({ "tokens": BASE64.encode(&x.encode_to_vec()) })),
                    Some(al_proceso::Cuerpo::Acuse(a)) => {
                        log(&format!("acuse de {}: {}", a.mensaje, a.resultado));
                        if a.mensaje == "resultado" {
                            break;
                        }
                        None
                    }
                    _ => None,
                };
                if let Some(v) = al_servidor {
                    cola.push_back(v);
                    if let Some(w) = ws.as_mut() {
                        if vaciar(w, &mut cola).await.is_err() {
                            ws = None;
                            reintento = Some(tokio::time::Instant::now() + ENTRE_REINTENTOS);
                        }
                    }
                }
            }
            m = async { ws.as_mut().unwrap().next().await }, if ws.is_some() => {
                match m {
                    Some(Ok(Message::Text(texto))) => {
                        let v: Value = serde_json::from_str(&texto).unwrap_or_default();
                        let cuerpo = if let Some(s) = v["salida"].as_str() {
                            log("salida al lanzador");
                            BASE64.decode(s.as_bytes()).ok().and_then(|b| pb::SalidaBatalla::decode(b.as_slice()).ok()).map(de_srv::Cuerpo::Salida)
                        } else if let Some(r) = v["resultado"].as_str() {
                            log("resultado al lanzador");
                            con_resultado = true;
                            BASE64.decode(r.as_bytes()).ok().and_then(|b| pb::BattleResult::decode(b.as_slice()).ok()).map(de_srv::Cuerpo::Resultado)
                        } else {
                            None
                        };
                        if let Some(c) = cuerpo {
                            if marco::escribir(&mut escritura, &mandar(c)).await.is_err() {
                                return;
                            }
                        }
                    }
                    Some(Ok(Message::Close(marco_cierre))) => {
                        ws = None;
                        if con_resultado {
                            continue;
                        }
                        if marco_cierre.is_some_and(|f| f.code == CloseCode::from(PERDIDA)) {
                            log("el servidor de batallas ya no la tiene");
                            break;
                        }
                        reintento = Some(tokio::time::Instant::now());
                    }
                    Some(Ok(_)) => {}
                    None | Some(Err(_)) => {
                        ws = None;
                        if !con_resultado {
                            reintento = Some(tokio::time::Instant::now());
                        }
                    }
                }
            }
            _ = tokio::time::sleep_until(espera), if reintento.is_some() => {}
        }
    }
    // Salir sin resultado: la batalla se perdió.
    if !con_resultado {
        if let (Some(t), Some((a, _))) = (ticket.as_ref(), empezada.as_ref()) {
            let salidas = sin_castigo(t, a, &incorporaciones);
            log(&format!("batalla perdida: {} héroes fuera sin castigo; sin resultado, el motor la da por fallida", salidas.len()));
            for s in salidas {
                let _ = marco::escribir(&mut escritura, &mandar(de_srv::Cuerpo::Salida(s))).await;
            }
        }
    }
    if let Some(mut w) = ws {
        let _ = w.close(None).await;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El azar es el de `azarDe` de `reglas.ts`: los mismos números para la misma semilla (sacados con Node).
    #[test]
    fn el_azar_es_el_del_servidor_de_batallas() {
        let mut a = azar("b-1");
        let v: Vec<f64> = (0..3).map(|_| a()).collect();
        assert_eq!(v, AZAR_B1);
    }

    const AZAR_B1: [f64; 3] = [0.6986001709010452, 0.15835142321884632, 0.4441902635153383];

    fn escuadra(id: &str, n: u32) -> pb::SquadSnapshot {
        pb::SquadSnapshot { squad_id: id.into(), tropa_id: "lanceros".into(), efectivos_autorizados: n, ..Default::default() }
    }

    /// Con números gana quien tiene mucho más poder, con el 5 % de bajas para él y el 25 % para el otro, y en una caravana se lleva todos los carros.
    #[test]
    fn con_numeros_gana_el_fuerte_con_sus_bajas_y_los_carros() {
        let lado = |h: &str, e| pb::BattleSide { participantes: vec![pb::BattleParticipantSnapshot { heroe_id: h.into(), escuadras: vec![e], ..Default::default() }], ..Default::default() };
        let caravana = pb::ContextoCaravana { caravanas: vec![pb::CaravanaEnJuego { carros: vec![pb::CarroEnBatalla { carro_id: "car-1:0".into(), ..Default::default() }], lado: pb::LadoId::Defensor as i32, ..Default::default() }], ..Default::default() };
        let t = pb::BattleTicket {
            battle_id: "b-1".into(),
            atacante: Some(lado("h-1", escuadra("s-1", 100))),
            defensor: Some(lado("h-2", escuadra("s-2", 20))),
            contexto_estrategico: Some(pb::ContextoEstrategico { tipo: Some(pb::contexto_estrategico::Tipo::Caravana(caravana)) }),
            ..Default::default()
        };
        let a = pb::BattleServerAssignment { intento_asignacion_id: "i-1".into(), ..Default::default() };
        let datos = json!({ "tropas": [{ "id": "lanceros", "poderBase": 10 }], "varianza": 0.2, "poderPorHeroe": 50, "porNivel": 0.1, "bandidos": {} });
        let r = con_numeros(&t, &a, &[], &datos, 5_000).unwrap();
        assert_eq!((r.ganador, r.razon, r.inicio_ms, r.fin_ms), (pb::LadoId::Atacante as i32, pb::RazonVictoria::Aniquilacion as i32, 4_000, 5_000));
        let bajas: Vec<(u32, u32)> = r.por_escuadra.iter().map(|e| (e.supervivientes_al_cierre, e.muertos)).collect();
        assert_eq!(bajas, [(95, 5), (15, 5)]);
        assert_eq!(r.objetivos, [pb::ObjetivoResultado { objetivo_id: "car-1:0".into(), capturado_por: Some(pb::LadoId::Atacante as i32) }]);
        assert_eq!(r.por_heroe.iter().map(|h| h.derrotado).collect::<Vec<_>>(), [Some(false), Some(true)]);
    }

    #[tokio::test]
    async fn lan_04_corte_tras_el_primer_envio_conserva_el_resto_en_orden() {
        let mut cola = VecDeque::from([json!(1), json!(2), json!(3)]);
        let ws = futures_util::sink::unfold(0, |n, _: Message| async move { if n == 0 { Ok(1) } else { Err(()) } });
        tokio::pin!(ws);
        assert!(vaciar(&mut ws, &mut cola).await.is_err());
        assert_eq!(cola, [json!(2), json!(3)]);
        use tokio_tungstenite::{tungstenite::protocol::Role, WebSocketStream};
        let (cliente, servidor) = tokio::io::duplex(128);
        let mut cerrado = WebSocketStream::from_raw_socket(cliente, Role::Client, None).await;
        drop(servidor);
        assert!(vaciar(&mut cerrado, &mut cola).await.is_err());
        assert_eq!(cola, [json!(2), json!(3)]);
        let (cliente, servidor) = tokio::io::duplex(128);
        let mut nuevo = WebSocketStream::from_raw_socket(cliente, Role::Client, None).await;
        let mut receptor = WebSocketStream::from_raw_socket(servidor, Role::Server, None).await;
        vaciar(&mut nuevo, &mut cola).await.unwrap();
        drop(nuevo);
        for texto in ["2", "3"] {
            assert_eq!(receptor.next().await.unwrap().unwrap(), Message::text(texto));
        }
        assert!(cola.is_empty());
    }

    #[test]
    fn lan_08_sin_cifras_de_combate_no_hay_resultado() {
        let lado = |id: &str, n| pb::BattleSide {
            participantes: vec![pb::BattleParticipantSnapshot { heroe_id: id.into(), escuadras: vec![escuadra(id, n)], ..Default::default() }],
            ..Default::default()
        };
        let t = pb::BattleTicket { battle_id: "b".into(), atacante: Some(lado("a", 100)), defensor: Some(lado("d", 20)), ..Default::default() };
        let datos = json!({ "tropas": [{ "id": "lanceros", "poderBase": 10 }], "varianza": 0.2, "poderPorHeroe": 50, "porNivel": 0.1, "bandidos": {} });
        let resolver = |datos: &Value| con_numeros(&t, &Default::default(), &[], datos, 5000);
        assert_eq!(resolver(&datos).unwrap().ganador, pb::LadoId::Atacante as i32);
        assert!(resolver(&json!({})).is_none());
        for falta in ["varianza", "poderPorHeroe", "porNivel"] {
            let mut sin = datos.clone();
            sin.as_object_mut().unwrap().remove(falta);
            assert!(resolver(&sin).is_none(), "sin {falta}");
        }
        let mut otra = datos.clone();
        otra["tropas"][0]["id"] = json!("honderos");
        assert!(resolver(&otra).is_none());
    }
}

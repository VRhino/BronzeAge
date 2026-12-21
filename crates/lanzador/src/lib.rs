pub mod marco;
pub mod mentira;
pub mod motor;
pub mod rele;

use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    future::Future,
    path::PathBuf,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use contrato::v1::{
    self as pb, mensaje_de_servidor_de_batalla as de_srv, mensaje_para_proceso_de_batalla as al_proceso, mensaje_para_servidor_de_batalla as para, MensajeDeServidorDeBatalla,
    MensajeParaProcesoDeBatalla, Resultado,
};
use tokio::{
    io::BufReader,
    net::TcpListener,
    sync::{mpsc, oneshot},
};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct Config {
    pub motor: String,
    pub nick: String,
    pub clave: String,
    pub codigo: Option<String>,
    pub host_publico: String,
    pub puertos: Vec<u16>,
    pub proceso: PathBuf,
    pub argumentos: Vec<String>,
    pub espera_proceso: Duration,
    pub duracion_token: Duration,
    pub espera_reconexion: Duration,
    pub margen_proceso: Duration,
}

impl Config {
    pub fn nueva(motor: &str, nick: &str, clave: &str, proceso: impl Into<PathBuf>) -> Self {
        Config {
            motor: motor.into(),
            nick: nick.into(),
            clave: clave.into(),
            codigo: None,
            host_publico: "127.0.0.1".into(),
            puertos: (7777..=7786).collect(),
            proceso: proceso.into(),
            argumentos: Vec::new(),
            espera_proceso: Duration::from_secs(120),
            duracion_token: Duration::from_secs(2 * 3600),
            espera_reconexion: Duration::from_secs(5),
            margen_proceso: Duration::from_secs(15 * 60),
        }
    }
}

pub fn puertos(texto: &str) -> Result<Vec<u16>, String> {
    let mut v = Vec::new();
    for parte in texto.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let numero = |s: &str| s.trim().parse::<u16>().map_err(|_| format!("«{s}» no es un puerto"));
        match parte.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (numero(a)?, numero(b)?);
                if a > b {
                    return Err(format!("«{parte}»: el primero es mayor"));
                }
                v.extend(a..=b);
            }
            None => v.push(numero(parte)?),
        }
    }
    v.sort_unstable();
    v.dedup();
    if v.is_empty() {
        return Err("sin puertos".into());
    }
    Ok(v)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Informe {
    Conectado,
    Desconectado(String),
    Reclama { batalla: String, revision: u32, puerto: u16, humanos: Vec<String> },
    SinPuerto { batalla: String },
    Asignada { batalla: String, revision: u32 },
    Rechazada { batalla: String, mensaje: String, codigo: String },
    ProcesoArrancado { batalla: String },
    ProcesoConectado { batalla: String },
    Reenvia { batalla: String, mensaje: String },
    Acuse { batalla: String, mensaje: String, resultado: Resultado, codigo: Option<String> },
    Descartado { batalla: String, mensaje: String },
    Terminada { batalla: String, con_resultado: bool, motivo: String },
}

#[derive(Debug)]
pub enum Evento {
    MotorConectado(mpsc::Sender<MensajeDeServidorDeBatalla>),
    MotorCaido(String),
    Motor(Box<para::Cuerpo>),
    Proceso { batalla: String, que: DelProceso },
}

#[derive(Debug)]
pub enum DelProceso {
    Arrancado,
    Conectado(mpsc::UnboundedSender<MensajeParaProcesoDeBatalla>),
    Mensaje(Box<MensajeDeServidorDeBatalla>),
    Terminado(String),
}

fn ahora_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn azar(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::getrandom(&mut b).expect("el sistema da bytes al azar");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn nombre(c: &de_srv::Cuerpo) -> &'static str {
    match c {
        de_srv::Cuerpo::Asignacion(_) => "asignacion",
        de_srv::Cuerpo::Inicio(_) => "inicio",
        de_srv::Cuerpo::Salida(_) => "salida",
        de_srv::Cuerpo::Resultado(_) => "resultado",
        de_srv::Cuerpo::Tokens(_) => "tokens",
    }
}

fn humanos(t: &pb::BattleTicket) -> Vec<String> {
    [&t.atacante, &t.defensor].into_iter().flatten().flat_map(|b| &b.participantes).filter(|p| !p.es_bot).map(|p| p.heroe_id.clone()).collect()
}

struct Batalla {
    ticket: pb::BattleTicket,
    asignacion: pb::BattleServerAssignment,
    puerto: u16,
    aceptada: bool,
    arrancado: bool,
    proceso: Option<mpsc::UnboundedSender<MensajeParaProcesoDeBatalla>>,
    secuencias: BTreeSet<u32>,
    cola: VecDeque<MensajeParaProcesoDeBatalla>,
    matar: Option<oneshot::Sender<()>>,
    incorporaciones: Vec<pb::IncorporacionBatalla>,
    sin_acuse: Vec<MensajeDeServidorDeBatalla>,
    con_resultado: bool,
}

impl Batalla {
    fn al_proceso(&mut self, c: al_proceso::Cuerpo) {
        self.cola.push_back(MensajeParaProcesoDeBatalla { cuerpo: Some(c) });
        self.vaciar();
    }

    fn vaciar(&mut self) {
        let Some(tx) = &self.proceso else { return };
        while let Some(m) = self.cola.pop_front() {
            if let Err(e) = tx.send(m) {
                self.cola.push_front(e.0);
                self.proceso = None;
                break;
            }
        }
    }
}

struct Lanzador {
    config: Config,
    eventos: mpsc::UnboundedSender<Evento>,
    informes: Option<mpsc::UnboundedSender<Informe>>,
    motor: Option<mpsc::Sender<MensajeDeServidorDeBatalla>>,
    batallas: BTreeMap<String, Batalla>,
    esperando: VecDeque<(pb::BattleTicket, Vec<pb::IncorporacionBatalla>)>,
    ultimo_envio: u64,
    pendientes: VecDeque<MensajeDeServidorDeBatalla>,
    huerfanos: Vec<MensajeDeServidorDeBatalla>,
}

impl Lanzador {
    fn informar(&self, i: Informe) {
        if let Some(tx) = &self.informes {
            let _ = tx.send(i);
        }
    }

    fn al_motor(&mut self, m: MensajeDeServidorDeBatalla) {
        let Some(tx) = &self.motor else { return };
        if !self.pendientes.is_empty() {
            self.pendientes.push_back(m);
        } else if let Err(mpsc::error::TrySendError::Full(m)) = tx.try_send(m) {
            self.pendientes.push_back(m);
        }
    }

    async fn reenviar(&mut self) {
        while !self.pendientes.is_empty() {
            let Ok(permiso) = self.motor.as_ref().unwrap().reserve().await else {
                self.pendientes.clear();
                return;
            };
            permiso.send(self.pendientes.pop_front().unwrap());
        }
    }

    fn registrar(&mut self, id: &str, mut m: MensajeDeServidorDeBatalla) {
        self.ultimo_envio += 1;
        m.envio_id = self.ultimo_envio;
        self.batallas.get_mut(id).unwrap().sin_acuse.push(m.clone());
        self.al_motor(m);
    }

    fn token(&self, heroe: &str) -> pb::TokenParticipante {
        pb::TokenParticipante { heroe_id: heroe.to_owned(), token: azar(32), expira_en_ms: ahora_ms() + self.config.duracion_token.as_millis() as i64 }
    }

    fn puerto_libre(&self) -> Option<u16> {
        self.config.puertos.iter().copied().find(|p| !self.batallas.values().any(|b| b.puerto == *p))
    }

    fn asignacion(&self, ticket: &pb::BattleTicket, puerto: u16) -> pb::BattleServerAssignment {
        pb::BattleServerAssignment {
            schema_version: SCHEMA_VERSION,
            battle_id: ticket.battle_id.clone(),
            ticket_revision: ticket.ticket_revision,
            intento_asignacion_id: format!("lz-{}", azar(8)),
            instancia: Some(pb::InstanciaDeBatalla { host: self.config.host_publico.clone(), puerto: u32::from(puerto), protocolo: "udp".into() }),
            tokens_participante: humanos(ticket).iter().map(|h| self.token(h)).collect(),
            servidor_id: String::new(),
        }
    }

    fn reclamar(&mut self, id: &str) {
        let Some(b) = self.batallas.get(id) else { return };
        let m = MensajeDeServidorDeBatalla { envio_id: 0, cuerpo: Some(de_srv::Cuerpo::Asignacion(b.asignacion.clone())) };
        self.informar(Informe::Reclama {
            batalla: id.to_owned(),
            revision: b.asignacion.ticket_revision,
            puerto: b.puerto,
            humanos: b.asignacion.tokens_participante.iter().map(|t| t.heroe_id.clone()).collect(),
        });
        self.registrar(id, m);
    }

    fn ticket(&mut self, t: pb::BattleTicket) {
        let id = t.battle_id.clone();
        match self.batallas.get(&id) {
            Some(b) if t.ticket_revision <= b.ticket.ticket_revision => {}
            Some(b) => {
                let asignacion = self.asignacion(&t, b.puerto);
                let b = self.batallas.get_mut(&id).unwrap();
                b.sin_acuse.clear();
                self.pendientes.retain(|m| m.cuerpo.as_ref().is_none_or(|c| batalla_de(c) != id));
                b.cola.clear();
                b.incorporaciones.clear();
                b.secuencias.clear();
                (b.ticket, b.asignacion, b.aceptada) = (t, asignacion, false);
                self.reclamar(&id);
            }
            None => {
                let Some(puerto) = self.puerto_libre() else {
                    if let Some((actual, refuerzos)) = self.esperando.iter_mut().find(|(e, _)| e.battle_id == id) {
                        if t.ticket_revision > actual.ticket_revision {
                            *actual = t;
                            refuerzos.clear();
                        }
                        return;
                    }
                    self.esperando.push_back((t, Vec::new()));
                    self.informar(Informe::SinPuerto { batalla: id });
                    return;
                };
                let asignacion = self.asignacion(&t, puerto);
                let b = Batalla {
                    ticket: t,
                    asignacion,
                    puerto,
                    aceptada: false,
                    arrancado: false,
                    proceso: None,
                    secuencias: BTreeSet::new(),
                    cola: VecDeque::new(),
                    matar: None,
                    incorporaciones: Vec::new(),
                    sin_acuse: Vec::new(),
                    con_resultado: false,
                };
                self.batallas.insert(id.clone(), b);
                self.reclamar(&id);
            }
        }
    }

    fn incorporar(&mut self, id: &str, i: pb::IncorporacionBatalla) {
        let humano = i.participante.as_ref().filter(|p| !p.es_bot).map(|p| self.token(&p.heroe_id));
        let Some(b) = self.batallas.get_mut(id) else { return };
        b.al_proceso(al_proceso::Cuerpo::Incorporacion(i));
        if let Some(token) = humano {
            let tokens = pb::TokensBatalla { schema_version: SCHEMA_VERSION, battle_id: id.to_owned(), intento_asignacion_id: b.asignacion.intento_asignacion_id.clone(), tokens_participante: vec![token] };
            b.al_proceso(al_proceso::Cuerpo::Tokens(tokens.clone()));
            let m = MensajeDeServidorDeBatalla { envio_id: 0, cuerpo: Some(de_srv::Cuerpo::Tokens(tokens)) };
            self.registrar(id, m);
            self.informar(Informe::Reenvia { batalla: id.to_owned(), mensaje: "tokens".into() });
        }
    }

    fn arrancar(&mut self, id: &str) {
        let Some(b) = self.batallas.get_mut(id) else { return };
        b.arrancado = true;
        let (matar, muerte) = oneshot::channel();
        b.matar = Some(matar);
        let duracion = Duration::from_secs(b.ticket.reglas.as_ref().map_or(0, |r| u64::from(r.duracion_maxima_segundos)));
        let (config, eventos, id, puerto) = (self.config.clone(), self.eventos.clone(), id.to_owned(), b.puerto);
        let tope = duracion + config.margen_proceso;
        tokio::spawn(proceso(config, id, puerto, tope, eventos, muerte));
    }

    fn siguiente_esperando(&mut self) {
        if !self.esperando.is_empty() && self.puerto_libre().is_some() {
            let (t, refuerzos) = self.esperando.pop_front().unwrap();
            self.ticket(t);
            for i in refuerzos { self.del_motor(para::Cuerpo::Incorporacion(i)); }
        }
    }

    fn acuse(&mut self, a: pb::AcuseBatalla) {
        let id = a.battle_id.clone();
        let resultado = Resultado::try_from(a.resultado).unwrap_or(Resultado::OrdenRechazada);
        let bien = matches!(resultado, Resultado::OrdenAceptada | Resultado::OrdenSinCambios | Resultado::OrdenDuplicada);
        let codigo = a.rechazo.as_ref().map(|r| r.codigo.clone());
        let es = |m: &MensajeDeServidorDeBatalla| m.envio_id == a.envio_id && m.cuerpo.as_ref().is_some_and(|c| nombre(c) == a.mensaje && batalla_de(c) == id);
        let Some(i) = self.batallas.get(&id).and_then(|b| b.sin_acuse.iter().position(es)) else {
            if let Some(i) = self.huerfanos.iter().position(es) {
                self.huerfanos.remove(i);
                self.informar(Informe::Acuse { batalla: id, mensaje: a.mensaje, resultado, codigo });
            }
            return;
        };
        self.batallas.get_mut(&id).unwrap().sin_acuse.remove(i);
        self.informar(Informe::Acuse { batalla: id.clone(), mensaje: a.mensaje.clone(), resultado, codigo: codigo.clone() });
        match a.mensaje.as_str() {
            "asignacion" if bien => {
                let b = self.batallas.get_mut(&id).unwrap();
                if b.aceptada {
                    return;
                }
                b.aceptada = true;
                let (ticket, asignacion, revision) = (b.ticket.clone(), b.asignacion.clone(), b.ticket.ticket_revision);
                b.al_proceso(al_proceso::Cuerpo::Ticket(ticket));
                b.al_proceso(al_proceso::Cuerpo::Asignacion(asignacion));
                let (arrancado, pendientes) = (b.arrancado, std::mem::take(&mut b.incorporaciones));
                self.informar(Informe::Asignada { batalla: id.clone(), revision });
                for i in pendientes {
                    self.incorporar(&id, i);
                }
                if !arrancado {
                    self.arrancar(&id);
                }
            }
            "asignacion" => {
                let b = self.batallas.remove(&id).unwrap();
                if let Some(m) = b.matar {
                    let _ = m.send(());
                }
                self.informar(Informe::Rechazada { batalla: id, mensaje: a.mensaje, codigo: codigo.unwrap_or_default() });
                self.siguiente_esperando();
            }
            "tokens" => {}
            _ => {
                let b = self.batallas.get_mut(&id).unwrap();
                if a.mensaje == "resultado" && bien {
                    b.con_resultado = true;
                }
                b.al_proceso(al_proceso::Cuerpo::Acuse(a));
            }
        }
    }

    fn del_motor(&mut self, c: para::Cuerpo) {
        match c {
            para::Cuerpo::Ticket(t) => self.ticket(t),
            para::Cuerpo::Incorporacion(i) => {
                let id = i.battle_id.clone();
                match self.batallas.get_mut(&id) {
                    Some(b) => {
                        if b.ticket.ticket_revision != i.ticket_revision || !b.secuencias.insert(i.secuencia) { return; }
                        if b.aceptada { self.incorporar(&id, i); } else { b.incorporaciones.push(i); }
                    }
                    None => {
                        if let Some((_, cola)) = self.esperando.iter_mut().find(|(t, _)| t.battle_id == id && t.ticket_revision == i.ticket_revision) {
                            if !cola.iter().any(|r| r.secuencia == i.secuencia) { cola.push(i); }
                        }
                    }
                }
            }
            para::Cuerpo::Acuse(a) => self.acuse(a),
            para::Cuerpo::Tokens(_) => {}
        }
    }

    fn del_proceso(&mut self, id: String, que: DelProceso) {
        match que {
            DelProceso::Arrancado => self.informar(Informe::ProcesoArrancado { batalla: id }),
            DelProceso::Conectado(tx) => {
                let Some(b) = self.batallas.get_mut(&id) else { return };
                b.proceso = Some(tx);
                b.vaciar();
                if b.proceso.is_none() { return; }
                self.informar(Informe::ProcesoConectado { batalla: id });
            }
            DelProceso::Mensaje(m) => {
                let mut m = *m;
                let Some(c) = m.cuerpo.as_mut() else { return };
                let mensaje = nombre(c).to_owned();
                if matches!(c, de_srv::Cuerpo::Asignacion(_) | de_srv::Cuerpo::Tokens(_)) || !self.batallas.contains_key(&id) {
                    self.informar(Informe::Descartado { batalla: id, mensaje });
                    return;
                }
                let b = &self.batallas[&id];
                let (intento, revision) = (b.asignacion.intento_asignacion_id.clone(), b.ticket.ticket_revision);
                match c {
                    de_srv::Cuerpo::Inicio(x) => completar(&mut x.schema_version, &mut x.battle_id, Some((&mut x.intento_asignacion_id, &mut x.ticket_revision)), &id, &intento, revision),
                    de_srv::Cuerpo::Salida(x) => completar(&mut x.schema_version, &mut x.battle_id, Some((&mut x.intento_asignacion_id, &mut x.ticket_revision)), &id, &intento, revision),
                    de_srv::Cuerpo::Resultado(x) => completar(&mut x.schema_version, &mut x.battle_id, Some((&mut x.intento_asignacion_id, &mut x.ticket_revision)), &id, &intento, revision),
                    _ => {}
                }
                self.registrar(&id, m);
                self.informar(Informe::Reenvia { batalla: id, mensaje });
            }
            DelProceso::Terminado(motivo) => {
                let Some(b) = self.batallas.remove(&id) else { return };
                self.huerfanos.extend(b.sin_acuse.into_iter().filter(|m| matches!(m.cuerpo, Some(de_srv::Cuerpo::Inicio(_) | de_srv::Cuerpo::Salida(_) | de_srv::Cuerpo::Resultado(_)))));
                self.informar(Informe::Terminada { batalla: id, con_resultado: b.con_resultado, motivo });
                self.siguiente_esperando();
            }
        }
    }

    fn evento(&mut self, e: Evento) {
        match e {
            Evento::MotorConectado(tx) => {
                self.pendientes.clear();
                self.motor = Some(tx);
                self.informar(Informe::Conectado);
                let pendientes: Vec<_> = self.huerfanos.iter().cloned().chain(self.batallas.values().flat_map(|b| b.sin_acuse.clone())).collect();
                for m in pendientes {
                    self.al_motor(m);
                }
            }
            Evento::MotorCaido(motivo) => {
                self.motor = None;
                self.pendientes.clear();
                self.informar(Informe::Desconectado(motivo));
            }
            Evento::Motor(c) => self.del_motor(*c),
            Evento::Proceso { batalla, que } => self.del_proceso(batalla, que),
        }
    }
}

fn batalla_de(c: &de_srv::Cuerpo) -> &str {
    match c {
        de_srv::Cuerpo::Asignacion(x) => &x.battle_id,
        de_srv::Cuerpo::Inicio(x) => &x.battle_id,
        de_srv::Cuerpo::Salida(x) => &x.battle_id,
        de_srv::Cuerpo::Resultado(x) => &x.battle_id,
        de_srv::Cuerpo::Tokens(x) => &x.battle_id,
    }
}

fn completar(esquema: &mut u32, batalla: &mut String, intento: Option<(&mut String, &mut u32)>, id: &str, vigente: &str, revision: u32) {
    if *esquema == 0 {
        *esquema = SCHEMA_VERSION;
    }
    if batalla.is_empty() {
        *batalla = id.to_owned();
    }
    if let Some((i, r)) = intento {
        if i.is_empty() {
            *i = vigente.to_owned();
            *r = revision;
        }
    }
}

async fn proceso(config: Config, id: String, puerto: u16, tope: Duration, eventos: mpsc::UnboundedSender<Evento>, mut muerte: oneshot::Receiver<()>) {
    let avisar = |que| {
        let _ = eventos.send(Evento::Proceso { batalla: id.clone(), que });
    };
    let socket = match TcpListener::bind("127.0.0.1:0").await {
        Ok(s) => s,
        Err(e) => return avisar(DelProceso::Terminado(format!("sin socket local: {e}"))),
    };
    let local = socket.local_addr().map(|a| a.to_string()).unwrap_or_default();
    let mut orden = tokio::process::Command::new(&config.proceso);
    orden.args(&config.argumentos).args(["--batalla", &id, "--lanzador", &local, "--puerto", &puerto.to_string()]).stdin(Stdio::null()).kill_on_drop(true);
    let mut hijo = match orden.spawn() {
        Ok(h) => h,
        Err(e) => return avisar(DelProceso::Terminado(format!("no arranca {}: {e}", config.proceso.display()))),
    };
    avisar(DelProceso::Arrancado);
    let conexion = tokio::select! {
        c = tokio::time::timeout(config.espera_proceso, socket.accept()) => c,
        s = hijo.wait() => return avisar(DelProceso::Terminado(format!("salió sin conectarse ({})", s.map(|s| s.to_string()).unwrap_or_default()))),
        _ = &mut muerte => return avisar(DelProceso::Terminado("parado por el lanzador".into())),
    };
    let tcp = match conexion {
        Ok(Ok((tcp, _))) => tcp,
        Ok(Err(e)) => return avisar(DelProceso::Terminado(format!("socket local: {e}"))),
        Err(_) => return avisar(DelProceso::Terminado(format!("no se conectó en {} s", config.espera_proceso.as_secs()))),
    };
    drop(socket);
    let (lectura, mut escritura) = tcp.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<MensajeParaProcesoDeBatalla>();
    avisar(DelProceso::Conectado(tx));
    let escritor = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if marco::escribir(&mut escritura, &m).await.is_err() {
                break;
            }
        }
    });
    let mut lectura = BufReader::new(lectura);
    let fin = tokio::time::sleep(tope);
    tokio::pin!(fin);
    let motivo = loop {
        tokio::select! {
            _ = &mut fin => break format!("pasó su tiempo ({} s)", tope.as_secs()),
            m = marco::leer::<MensajeDeServidorDeBatalla, _>(&mut lectura) => match m {
                Ok(Some(m)) => avisar(DelProceso::Mensaje(Box::new(m))),
                Ok(None) => break "cerró su socket".to_owned(),
                Err(e) => break format!("mensaje mal formado: {e}"),
            },
            _ = &mut muerte => break "parado por el lanzador".to_owned(),
        }
    };
    escritor.abort();
    let salida = match tokio::time::timeout(Duration::from_secs(10), hijo.wait()).await {
        Ok(s) => s.map(|s| s.to_string()).unwrap_or_default(),
        Err(_) => {
            let _ = hijo.kill().await;
            "matado".into()
        }
    };
    avisar(DelProceso::Terminado(format!("{motivo}; {salida}")));
}

pub async fn correr(config: Config, informes: Option<mpsc::UnboundedSender<Informe>>, parar: impl Future<Output = ()>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let sesion = tokio::spawn(motor::mantener(config.motor.clone(), config.nick.clone(), config.clave.clone(), config.codigo.clone(), config.espera_reconexion, tx.clone()));
    let mut l = Lanzador { config, eventos: tx, informes, motor: None, batallas: BTreeMap::new(), esperando: VecDeque::new(), ultimo_envio: 0, pendientes: VecDeque::new(), huerfanos: Vec::new() };
    tokio::pin!(parar);
    loop {
        tokio::select! {
            Some(e) = rx.recv() => l.evento(e),
            _ = l.reenviar(), if !l.pendientes.is_empty() => {},
            _ = &mut parar => break,
        }
    }
    sesion.abort();
    for b in l.batallas.into_values() {
        if let Some(m) = b.matar {
            let _ = m.send(());
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_puertos_se_leen_por_rangos_y_sueltos() {
        assert_eq!(puertos("7777-7779, 7790,7778").unwrap(), vec![7777, 7778, 7779, 7790]);
        assert!(puertos("").is_err());
        assert!(puertos("7779-7777").is_err());
        assert!(puertos("siete").is_err());
        assert!(puertos("70000").is_err());
    }

    #[test]
    fn los_humanos_del_ticket_son_los_participantes_que_no_son_bot() {
        let p = |h: &str, bot| pb::BattleParticipantSnapshot { heroe_id: h.into(), es_bot: bot, ..Default::default() };
        let t = pb::BattleTicket {
            atacante: Some(pb::BattleSide { participantes: vec![p("heroe-1", false), p("heroe-2", true)], ..Default::default() }),
            defensor: Some(pb::BattleSide { participantes: vec![p("heroe-3", false)], ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(humanos(&t), vec!["heroe-1", "heroe-3"]);
        assert_eq!(azar(32).len(), 64);
        assert_ne!(azar(8), azar(8));
    }

    fn lanzador(puertos: Vec<u16>) -> (Lanzador, mpsc::Receiver<MensajeDeServidorDeBatalla>, mpsc::UnboundedReceiver<Informe>) {
        let mut config = Config::nueva("127.0.0.1:1", "l", "c", "/no/existe/servidor-de-batalla");
        config.puertos = puertos;
        let (motor, rx_motor) = mpsc::channel(64);
        let (informes, rx_informes) = mpsc::unbounded_channel();
        let (eventos, _) = mpsc::unbounded_channel();
        let l = Lanzador { config, eventos, informes: Some(informes), motor: Some(motor), batallas: BTreeMap::new(), esperando: VecDeque::new(), ultimo_envio: 0, pendientes: VecDeque::new(), huerfanos: Vec::new() };
        (l, rx_motor, rx_informes)
    }

    fn ticket(id: &str, revision: u32) -> pb::BattleTicket {
        pb::BattleTicket { battle_id: id.into(), ticket_revision: revision, ..Default::default() }
    }

    fn acuse(envio_id: u64, id: &str, mensaje: &str, resultado: Resultado) -> pb::AcuseBatalla {
        pb::AcuseBatalla { envio_id, battle_id: id.into(), mensaje: mensaje.into(), resultado: resultado as i32, ..Default::default() }
    }

    fn informes(rx: &mut mpsc::UnboundedReceiver<Informe>) -> Vec<Informe> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    #[test]
    fn un_ticket_sin_puerto_espera_y_se_reclama_al_quedar_uno_libre() {
        let (mut l, _m, mut rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("b", 0));
        assert!(informes(&mut rx).contains(&Informe::SinPuerto { batalla: "b".into() }));
        l.del_proceso("a".into(), DelProceso::Terminado("salió".into()));
        assert!(informes(&mut rx).iter().any(|i| matches!(i, Informe::Reclama { batalla, puerto: 7777, .. } if batalla == "b")), "b toma el puerto de a");
        assert!(l.esperando.is_empty());
    }

    #[tokio::test]
    async fn el_acuse_de_una_asignacion_vieja_no_suelta_la_nueva() {
        let (mut l, _m, mut rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("a", 1));
        l.acuse(acuse(1, "a", "asignacion", Resultado::OrdenRechazada));
        assert!(l.batallas.contains_key("a"), "el rechazo era de la revisión 0");
        assert!(!informes(&mut rx).iter().any(|i| matches!(i, Informe::Rechazada { .. })));
        l.acuse(acuse(2, "a", "asignacion", Resultado::OrdenAceptada));
        assert!(l.batallas["a"].aceptada, "la 1 sí la acepta");
        assert!(informes(&mut rx).contains(&Informe::Asignada { batalla: "a".into(), revision: 1 }));
    }

    #[test]
    fn el_resultado_sin_acuse_de_un_proceso_terminado_se_repite_al_volver_a_entrar() {
        let (mut l, mut m, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        let resultado = pb::BattleResult { battle_id: "a".into(), ..Default::default() };
        l.registrar("a", MensajeDeServidorDeBatalla { envio_id: 0, cuerpo: Some(de_srv::Cuerpo::Resultado(resultado)) });
        l.evento(Evento::MotorCaido("corte".into()));
        l.del_proceso("a".into(), DelProceso::Terminado("salió".into()));
        while m.try_recv().is_ok() {}
        let (motor, mut nuevo) = mpsc::channel(64);
        l.evento(Evento::MotorConectado(motor));
        let repetidos: Vec<_> = std::iter::from_fn(|| nuevo.try_recv().ok()).filter_map(|x| x.cuerpo).map(|c| nombre(&c)).collect();
        assert_eq!(repetidos, vec!["resultado"]);
        l.acuse(acuse(2, "a", "resultado", Resultado::OrdenAceptada));
        assert!(l.huerfanos.is_empty(), "con su acuse deja de repetirse");
    }

    #[tokio::test]
    async fn lan_01_reintenta_al_recuperar_capacidad() {
        let (mut l, _, _rx) = lanzador(vec![7777, 7778]);
        let (tx, mut motor) = mpsc::channel(1);
        l.motor = Some(tx);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("b", 0));
        let id = |m: MensajeDeServidorDeBatalla| batalla_de(m.cuerpo.as_ref().unwrap()).to_owned();
        assert_eq!(id(motor.try_recv().unwrap()), "a");
        tokio::time::timeout(Duration::from_secs(1), l.reenviar()).await.unwrap();
        assert_eq!(id(motor.try_recv().unwrap()), "b");
        assert_eq!(l.batallas["b"].sin_acuse.len(), 1);
        let (tx, mut nuevo) = mpsc::channel(2);
        l.evento(Evento::MotorConectado(tx));
        assert_eq!(id(nuevo.try_recv().unwrap()), "a");
        assert_eq!(id(nuevo.try_recv().unwrap()), "b");
    }

    fn refuerzo() -> para::Cuerpo {
        para::Cuerpo::Incorporacion(pb::IncorporacionBatalla {
            battle_id: "b".into(),
            secuencia: 1,
            participante: Some(pb::BattleParticipantSnapshot { heroe_id: "h".into(), es_bot: true, ..Default::default() }),
            ..Default::default()
        })
    }

    #[test]
    fn lan_02_conserva_el_refuerzo_sin_puerto() {
        let (mut l, _m, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("b", 0));
        l.del_motor(refuerzo());
        l.ticket(ticket("b", 0));
        l.del_motor(refuerzo());
        l.del_proceso("a".into(), DelProceso::Terminado("fin".into()));
        assert_eq!(l.batallas["b"].incorporaciones.len(), 1);
        l.del_motor(refuerzo());
        assert_eq!(l.batallas["b"].incorporaciones.len(), 1);
    }

    #[test]
    fn lan_03_entrega_una_vez_por_secuencia_y_revision() {
        let (mut l, _m, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("b", 0));
        l.batallas.get_mut("b").unwrap().aceptada = true;
        l.del_motor(refuerzo());
        l.del_motor(refuerzo());
        assert_eq!(l.batallas["b"].cola.len(), 1);
        l.ticket(ticket("b", 1));
        l.del_motor(refuerzo());
        assert!(l.batallas["b"].incorporaciones.is_empty());
        let para::Cuerpo::Incorporacion(mut i) = refuerzo() else { unreachable!() };
        i.ticket_revision = 1;
        l.del_motor(para::Cuerpo::Incorporacion(i));
        assert_eq!(l.batallas["b"].incorporaciones.len(), 1);
    }

    #[test]
    fn lan_04_un_receptor_cerrado_conserva_la_cola_local() {
        let (mut l, _m, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("b", 0));
        l.batallas.get_mut("b").unwrap().aceptada = true;
        l.del_motor(refuerzo());
        assert_eq!(l.batallas["b"].cola.len(), 1);
        let (tx, rx) = mpsc::unbounded_channel();
        drop(rx);
        l.del_proceso("b".into(), DelProceso::Conectado(tx));
        assert_eq!(l.batallas["b"].cola.len(), 1);
        let (tx, mut rx) = mpsc::unbounded_channel();
        l.del_proceso("b".into(), DelProceso::Conectado(tx));
        assert!(matches!(rx.try_recv().unwrap().cuerpo, Some(al_proceso::Cuerpo::Incorporacion(_))));
        assert!(l.batallas["b"].cola.is_empty());
    }

    #[tokio::test]
    async fn lan_05_conserva_el_prefijo_entre_eventos() {
        use tokio::io::AsyncWriteExt;
        use prost::Message;
        use futures_util::StreamExt;
        let (mut tx, rx) = tokio::io::duplex(128);
        let mensajes = marco::mensajes::<pb::BattleTicket, _>(rx);
        tokio::pin!(mensajes);
        let bytes = ticket("b", 1).encode_length_delimited_to_vec();
        tx.write_all(&bytes[..1]).await.unwrap();
        tokio::select! {
            biased;
            _ = mensajes.next() => panic!("faltaba el cuerpo"),
            _ = std::future::ready(()) => {}
        }
        tx.write_all(&bytes[1..]).await.unwrap();
        marco::escribir(&mut tx, &ticket("c", 2)).await.unwrap();
        drop(tx);
        assert_eq!(mensajes.next().await.unwrap().unwrap(), ticket("b", 1));
        assert_eq!(mensajes.next().await.unwrap().unwrap(), ticket("c", 2));
    }

    #[tokio::test]
    async fn lan_06_el_acuse_nuevo_puede_llegar_primero() {
        let (mut l, mut motor, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("a", 1));
        let viejo = motor.try_recv().unwrap();
        let nuevo = motor.try_recv().unwrap();
        l.acuse(acuse(nuevo.envio_id, "a", "asignacion", Resultado::OrdenAceptada));
        l.acuse(acuse(viejo.envio_id, "a", "asignacion", Resultado::OrdenRechazada));
        assert!(l.batallas["a"].aceptada);
        assert!(l.batallas["a"].sin_acuse.is_empty());
    }

    #[test]
    fn lan_06_un_acuse_duplicado_no_consume_la_revision_siguiente() {
        let (mut l, _m, _rx) = lanzador(vec![7777]);
        l.ticket(ticket("a", 0));
        l.ticket(ticket("a", 1));
        let rechazo = acuse(1, "a", "asignacion", Resultado::OrdenRechazada);
        l.acuse(rechazo.clone());
        assert_eq!(l.batallas["a"].sin_acuse.len(), 1);
        l.acuse(rechazo);
        assert_eq!(l.batallas["a"].sin_acuse.len(), 1);
    }
    #[test]
    fn repetir_un_ticket_en_espera_conserva_su_turno_y_la_revision_mas_reciente() {
        for repetida in [1, 2, 3] {
            let (mut l, _m, _rx) = lanzador(vec![7777]);
            l.ticket(ticket("a", 0));
            l.ticket(ticket("b", 2));
            l.ticket(ticket("c", 1));
            l.ticket(ticket("b", repetida));
            l.del_proceso("a".into(), DelProceso::Terminado("fin".into()));
            assert_eq!(l.batallas["b"].ticket.ticket_revision, repetida.max(2), "repetida {repetida}");
            assert!(!l.batallas.contains_key("c"));
            assert_eq!(l.esperando, [(ticket("c", 1), vec![])]);
        }
    }

}

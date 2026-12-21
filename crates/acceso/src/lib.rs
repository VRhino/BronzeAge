use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    future::Future,
    io::{self, BufRead, BufReader, Write},
    net::IpAddr,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use argon2::{
    password_hash::{
        rand_core::{OsRng, RngCore},
        PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
    },
    Algorithm, Argon2, Params, Version,
};
use contrato::v1::TipoCliente;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use servidor::{Autenticador, ErrorAcceso, Http, Identidad, PeticionHttp, RespuestaHttp, RolTecnico};
use sha2::{Digest, Sha256};
use tokio::sync::{watch, OwnedSemaphorePermit, Semaphore};

const PROYECCIONES: &str = include_str!("../../../Docs/Mechanics/Proyecciones_Y_Autorizacion.md");

fn bloque(doc: &str, nombre: &str) -> Value {
    let marca = format!("<!-- parametros:{nombre} -->");
    let ini = doc.find(&marca).unwrap_or_else(|| panic!("no hay bloque «{nombre}»")) + marca.len();
    let resto = &doc[ini..];
    let fin = resto.find("<!-- /parametros -->").unwrap_or_else(|| panic!("el bloque «{nombre}» no se cierra"));
    let cuerpo = resto[..fin].trim().strip_prefix("```json").and_then(|c| c.strip_suffix("```")).expect("bloque json");
    serde_json::from_str(cuerpo).expect("bloque json válido")
}

pub fn duracion_sesion_ms() -> i64 {
    bloque(PROYECCIONES, "ACCESO")["duracionSesionMs"].as_i64().expect("ACCESO.duracionSesionMs")
}

#[derive(Clone, Copy, Debug)]
pub struct Coste {
    pub memoria_kib: u32,
    pub pasadas: u32,
}

impl Coste {
    pub const PRODUCCION: Coste = Coste { memoria_kib: Params::DEFAULT_M_COST, pasadas: Params::DEFAULT_T_COST };
    pub const PRUEBAS: Coste = Coste { memoria_kib: 8, pasadas: 1 };
}

#[derive(Clone, Debug)]
pub struct Config {
    pub codigo_registro: Option<String>,
    pub codigo_registro_bots: Option<String>,
    pub codigo_registro_servidores: Option<String>,
    pub origenes: Vec<String>,
    pub ips_admin: Vec<std::net::IpAddr>,
    pub duracion_sesion_ms: i64,
    pub coste: Coste,
    pub argon_a_la_vez: usize,
    pub argon_espera: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            codigo_registro: None,
            codigo_registro_bots: None,
            codigo_registro_servidores: None,
            origenes: Vec::new(),
            ips_admin: Vec::new(),
            duracion_sesion_ms: duracion_sesion_ms(),
            coste: Coste::PRODUCCION,
            argon_a_la_vez: std::thread::available_parallelism().map_or(1, usize::from),
            argon_espera: Duration::from_secs(2),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorRegistro {
    Invalido(&'static str),
    CodigoIncorrecto,
    NickRepetido,
    Disco,
    Ocupado,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorAdmin {
    NoExiste,
    EsBot,
    EsServidor,
    UltimoAdministrador,
    Disco,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorLogin {
    Credenciales,
    Disco,
    Interno,
    Ocupado,
    Frenado,
}

pub const FALLOS_ANTES_DEL_FRENO: u32 = 5;
pub const FRENO_MS: i64 = 60_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cuenta {
    pub id: String,
    pub nick: String,
    clave: String,
    pub bot: bool,
    #[serde(default)]
    pub admin: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub servidor: bool,
    pub creada_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SesionGuardada {
    token_sha256: String,
    cuenta: String,
    expira_ms: i64,
}

#[derive(Clone, Debug)]
pub struct Sesion {
    pub token: String,
    pub cuenta: Cuenta,
    pub expira_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clase {
    Humana,
    Admin,
    Bot,
    Servidor,
}

struct Ficheros {
    cuentas: File,
    sesiones: File,
}

#[derive(Default)]
struct Estado {
    cuentas: HashMap<String, Cuenta>,
    por_nick: HashMap<String, String>,
    sesiones: HashMap<String, SesionGuardada>,
    siguiente: u64,
    ficheros: Option<Ficheros>,
    codigo_registro: Option<String>,
    codigo_admin: Option<String>,
}

impl Estado {
    fn insertar(&mut self, c: Cuenta) {
        if let Some(n) = c.id.strip_prefix("u-").and_then(|n| n.parse::<u64>().ok()) {
            self.siguiente = self.siguiente.max(n);
        }
        self.por_nick.insert(c.nick.clone(), c.id.clone());
        self.cuentas.insert(c.id.clone(), c);
    }

    fn administradores(&self) -> impl Iterator<Item = &Cuenta> {
        self.cuentas.values().filter(|c| c.admin && !c.bot && !c.servidor)
    }

    fn preparar_codigo_admin(&mut self) {
        let sin_admin = self.administradores().next().is_none();
        self.codigo_admin = sin_admin.then(generar_codigo_admin);
    }
}

struct Interior {
    config: Config,
    dir: Option<PathBuf>,
    estado: Mutex<Estado>,
    argon: Arc<Semaphore>,
    // shortcut: frena por nick y no una avalancha repartida entre muchos nicks, un tope por IP cuando se sepa la IP real del cliente.
    fallos: Mutex<Fallos>,
    revocaciones: Mutex<HashMap<String, watch::Sender<bool>>>,
}

type Fallos = HashMap<(Option<IpAddr>, String), (u32, i64)>;

#[derive(Clone)]
pub struct Acceso {
    interior: Arc<Interior>,
}

pub fn ahora_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn sha256(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn normalizar(nick: &str) -> String {
    nick.trim().to_lowercase()
}

fn validar(nick: &str, clave: &str) -> Result<(), ErrorRegistro> {
    let n = nick.chars().count();
    if !(3..=32).contains(&n) || !nick.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c)) {
        return Err(ErrorRegistro::Invalido("el nick tiene de 3 a 32 caracteres: letras, cifras, «_», «-» y «.»"));
    }
    if !(8..=128).contains(&clave.chars().count()) {
        return Err(ErrorRegistro::Invalido("la clave tiene de 8 a 128 caracteres"));
    }
    Ok(())
}

fn generar_codigo_admin() -> String {
    const ALFABETO: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let grupos: Vec<String> = bytes.chunks(4).map(|g| g.iter().map(|b| ALFABETO[(b & 31) as usize] as char).collect()).collect();
    grupos.join("-")
}

fn iguales(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |dif, (x, y)| dif | (x ^ y)) == 0
}

fn leer_lineas<T: for<'de> Deserialize<'de>>(f: &Path) -> io::Result<(Vec<T>, Option<u64>)> {
    let error = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", f.display()));
    let archivo = match File::open(f) {
        Ok(a) => a,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), None)),
        Err(e) => return Err(error(e)),
    };
    let mut lector = BufReader::new(archivo);
    let mut filas = Vec::new();
    let mut linea = Vec::new();
    let mut inicio = 0;
    loop {
        linea.clear();
        let n = lector.read_until(b'\n', &mut linea).map_err(error)?;
        if n == 0 {
            return Ok((filas, None));
        }
        if linea.last() != Some(&b'\n') {
            return Ok((filas, Some(inicio)));
        }
        let invalido = || io::Error::new(io::ErrorKind::InvalidData, format!("{}: registro inválido en el byte {inicio}", f.display()));
        let texto = std::str::from_utf8(&linea).map_err(|_| invalido())?;
        if !texto.trim().is_empty() {
            filas.push(serde_json::from_str(texto).map_err(|_| invalido())?);
        }
        inicio += n as u64;
    }
}

fn anadir<T: Serialize>(f: &mut File, v: &T) -> io::Result<()> {
    let mut linea = serde_json::to_vec(v)?;
    linea.push(b'\n');
    f.write_all(&linea)?;
    f.sync_data()
}

impl Acceso {
    pub fn en_memoria(config: Config) -> Self {
        let mut estado = Estado { codigo_registro: config.codigo_registro.clone(), ..Estado::default() };
        estado.preparar_codigo_admin();
        let argon = Arc::new(Semaphore::new(config.argon_a_la_vez.max(1)));
        Self { interior: Arc::new(Interior { config, dir: None, estado: Mutex::new(estado), argon, fallos: Mutex::default(), revocaciones: Mutex::default() }) }
    }

    pub fn abrir(dir: &Path, config: Config) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let (fc, fs_) = (dir.join("cuentas.jsonl"), dir.join("sesiones.jsonl"));
        let (cuentas, corte) = leer_lineas::<Cuenta>(&fc)?;
        let (sesiones, cola_sesion) = leer_lineas::<SesionGuardada>(&fs_)?;
        if cuentas.is_empty() && (!sesiones.is_empty() || cola_sesion.is_some()) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{}: hay sesiones pero no hay cuentas", fc.display())));
        }
        if let Some(largo) = corte {
            OpenOptions::new().write(true).open(&fc)?.set_len(largo)?;
        }
        let mut e = Estado { codigo_registro: config.codigo_registro.clone(), ..Estado::default() };
        for c in cuentas {
            e.insertar(c);
        }
        e.preparar_codigo_admin();
        let ahora = ahora_ms();
        for s in sesiones {
            if s.expira_ms > ahora && e.cuentas.contains_key(&s.cuenta) {
                e.sesiones.insert(s.token_sha256.clone(), s);
            } else {
                e.sesiones.remove(&s.token_sha256);
            }
        }
        let temporal = dir.join("sesiones.jsonl.nuevo");
        {
            let mut t = File::create(&temporal)?;
            for s in e.sesiones.values() {
                let mut linea = serde_json::to_vec(s)?;
                linea.push(b'\n');
                t.write_all(&linea)?;
            }
            t.sync_all()?;
        }
        fs::rename(&temporal, &fs_)?;
        let abrir = |f: &Path| OpenOptions::new().create(true).append(true).open(f);
        e.ficheros = Some(Ficheros { cuentas: abrir(&fc)?, sesiones: abrir(&fs_)? });
        let argon = Arc::new(Semaphore::new(config.argon_a_la_vez.max(1)));
        Ok(Self { interior: Arc::new(Interior { config, dir: Some(dir.to_owned()), estado: Mutex::new(e), argon, fallos: Mutex::default(), revocaciones: Mutex::default() }) })
    }

    fn estado(&self) -> std::sync::MutexGuard<'_, Estado> {
        self.interior.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn argon(&self) -> Argon2<'static> {
        let c = self.interior.config.coste;
        Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(c.memoria_kib, c.pasadas, 1, None).expect("coste de Argon2 válido"))
    }

    async fn turno_argon(&self) -> Option<OwnedSemaphorePermit> {
        tokio::time::timeout(self.interior.config.argon_espera, self.interior.argon.clone().acquire_owned()).await.ok()?.ok()
    }

    pub fn config(&self) -> &Config {
        &self.interior.config
    }

    pub fn cuenta(&self, id: &str) -> Option<Cuenta> {
        self.estado().cuentas.get(id).cloned()
    }

    pub fn cuentas(&self) -> usize {
        self.estado().cuentas.len()
    }

    pub fn bots(&self) -> usize {
        self.estado().cuentas.values().filter(|c| c.bot).count()
    }

    pub fn servidores(&self) -> usize {
        self.estado().cuentas.values().filter(|c| c.servidor).count()
    }

    pub fn codigo_registro(&self) -> Option<String> {
        self.estado().codigo_registro.clone()
    }

    pub fn cambiar_codigo_registro(&self, codigo: Option<String>) {
        self.estado().codigo_registro = codigo.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty());
    }

    pub fn administrador(&self, token: &str, ahora: i64) -> Option<Cuenta> {
        let (c, _) = self.sesion(token, ahora)?;
        (c.admin && !c.bot && !c.servidor).then_some(c)
    }

    pub fn administradores(&self) -> Vec<String> {
        let mut nicks: Vec<String> = self.estado().administradores().map(|c| c.nick.clone()).collect();
        nicks.sort();
        nicks
    }

    pub fn codigo_admin(&self) -> Option<String> {
        self.estado().codigo_admin.clone()
    }

    pub fn fijar_admin(&self, nick: &str, admin: bool) -> Result<Cuenta, ErrorAdmin> {
        let mut e = self.estado();
        let mut c = e.por_nick.get(&normalizar(nick)).and_then(|id| e.cuentas.get(id)).cloned().ok_or(ErrorAdmin::NoExiste)?;
        if c.bot {
            return Err(ErrorAdmin::EsBot);
        }
        if c.servidor {
            return Err(ErrorAdmin::EsServidor);
        }
        if c.admin == admin {
            return Ok(c);
        }
        if !admin && e.administradores().count() == 1 {
            return Err(ErrorAdmin::UltimoAdministrador);
        }
        c.admin = admin;
        if let Some(f) = e.ficheros.as_mut() {
            anadir(&mut f.cuentas, &c).map_err(|_| ErrorAdmin::Disco)?;
        }
        e.insertar(c.clone());
        if admin {
            e.codigo_admin = None;
        }
        Ok(c)
    }

    fn clase_del_alta(&self, e: &Estado, codigo: Option<&str>) -> Result<Clase, ErrorRegistro> {
        let coincide = |vigente: Option<&str>| matches!((vigente, codigo), (Some(v), Some(c)) if iguales(v, c));
        if coincide(self.interior.config.codigo_registro_bots.as_deref()) {
            return Ok(Clase::Bot);
        }
        if coincide(self.interior.config.codigo_registro_servidores.as_deref()) {
            return Ok(Clase::Servidor);
        }
        if coincide(e.codigo_admin.as_deref()) {
            return Ok(Clase::Admin);
        }
        if e.codigo_registro.is_some() && !coincide(e.codigo_registro.as_deref()) {
            return Err(ErrorRegistro::CodigoIncorrecto);
        }
        Ok(Clase::Humana)
    }

    pub fn respaldar(&self, destino: &Path) -> io::Result<()> {
        let Some(dir) = &self.interior.dir else { return Ok(()) };
        let _e = self.estado();
        fs::create_dir_all(destino)?;
        for f in ["cuentas.jsonl", "sesiones.jsonl"] {
            if dir.join(f).exists() {
                fs::copy(dir.join(f), destino.join(f))?;
            }
        }
        Ok(())
    }

    pub async fn registrar(&self, nick: &str, clave: &str, codigo: Option<&str>) -> Result<Cuenta, ErrorRegistro> {
        let nick = normalizar(nick);
        validar(&nick, clave)?;
        {
            let e = self.estado();
            self.clase_del_alta(&e, codigo)?;
            if e.por_nick.contains_key(&nick) {
                return Err(ErrorRegistro::NickRepetido);
            }
        }
        let turno = self.turno_argon().await.ok_or(ErrorRegistro::Ocupado)?;
        let (argon, clave) = (self.argon(), clave.to_owned());
        let hash = tokio::task::spawn_blocking(move || {
            let _turno = turno;
            let sal = SaltString::generate(&mut OsRng);
            argon.hash_password(clave.as_bytes(), &sal).map(|h| h.to_string())
        })
        .await
        .map_err(|_| ErrorRegistro::Disco)?
        .map_err(|_| ErrorRegistro::Disco)?;
        let mut e = self.estado();
        let clase = self.clase_del_alta(&e, codigo)?;
        if e.por_nick.contains_key(&nick) {
            return Err(ErrorRegistro::NickRepetido);
        }
        let (bot, admin, servidor) = (clase == Clase::Bot, clase == Clase::Admin, clase == Clase::Servidor);
        let c = Cuenta { id: format!("u-{}", e.siguiente + 1), nick, clave: hash, bot, admin, servidor, creada_ms: ahora_ms() };
        if let Some(f) = e.ficheros.as_mut() {
            anadir(&mut f.cuentas, &c).map_err(|_| ErrorRegistro::Disco)?;
        }
        e.insertar(c.clone());
        if admin {
            e.codigo_admin = None;
        }
        Ok(c)
    }

    pub async fn entrar(&self, nick: &str, clave: &str) -> Result<Sesion, ErrorLogin> {
        self.entrar_en(nick, clave, ahora_ms()).await
    }

    pub async fn entrar_desde(&self, ip: Option<IpAddr>, nick: &str, clave: &str, ahora: i64) -> Result<Sesion, ErrorLogin> {
        let clave_freno = (ip, normalizar(nick));
        {
            let mut fallos = self.interior.fallos.lock().unwrap_or_else(|e| e.into_inner());
            if fallos.len() >= 4096 {
                fallos.retain(|_, &mut (_, ultimo)| ahora - ultimo < FRENO_MS);
            }
            let f = fallos.entry(clave_freno.clone()).or_insert((0, ahora));
            let racha = if ahora - f.1 < FRENO_MS { f.0 } else { 0 };
            if racha >= FALLOS_ANTES_DEL_FRENO {
                return Err(ErrorLogin::Frenado);
            }
            *f = (racha + 1, ahora);
        }
        let r = self.entrar_en(nick, clave, ahora).await;
        let mut fallos = self.interior.fallos.lock().unwrap_or_else(|e| e.into_inner());
        match &r {
            Ok(_) => drop(fallos.remove(&clave_freno)),
            Err(ErrorLogin::Credenciales) => {}
            Err(_) => {
                if let Some(f) = fallos.get_mut(&clave_freno) {
                    f.0 = f.0.saturating_sub(1);
                }
            }
        }
        r
    }

    pub async fn entrar_en(&self, nick: &str, clave: &str, ahora: i64) -> Result<Sesion, ErrorLogin> {
        let cuenta = {
            let e = self.estado();
            e.por_nick.get(&normalizar(nick)).and_then(|id| e.cuentas.get(id)).cloned()
        };
        let Some(cuenta) = cuenta else { return Err(ErrorLogin::Credenciales) };
        let turno = self.turno_argon().await.ok_or(ErrorLogin::Ocupado)?;
        let (argon, clave, hash) = (self.argon(), clave.to_owned(), cuenta.clave.clone());
        let comprobada = tokio::task::spawn_blocking(move || {
            let _turno = turno;
            match argon.verify_password(clave.as_bytes(), &PasswordHash::new(&hash)?) {
                Err(argon2::password_hash::Error::Password) => Ok(false),
                r => r.map(|()| true),
            }
        })
        .await;
        match comprobada {
            Ok(Ok(true)) => {}
            Ok(Ok(false)) => return Err(ErrorLogin::Credenciales),
            _ => return Err(ErrorLogin::Interno),
        }
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let s = SesionGuardada { token_sha256: sha256(&token), cuenta: cuenta.id.clone(), expira_ms: ahora + self.interior.config.duracion_sesion_ms };
        let mut e = self.estado();
        if let Some(f) = e.ficheros.as_mut() {
            anadir(&mut f.sesiones, &s).map_err(|_| ErrorLogin::Disco)?;
        }
        let expira_ms = s.expira_ms;
        e.sesiones.insert(s.token_sha256.clone(), s);
        Ok(Sesion { token, cuenta, expira_ms })
    }

    pub fn cerrar_sesion(&self, token: &str) -> Result<bool, ErrorLogin> {
        let hash = sha256(token);
        let mut e = self.estado();
        let Some(cuenta) = e.sesiones.get(&hash).filter(|s| s.expira_ms > ahora_ms()).map(|s| s.cuenta.clone()) else { return Ok(false) };
        if let Some(f) = e.ficheros.as_mut() {
            anadir(&mut f.sesiones, &SesionGuardada { token_sha256: hash.clone(), cuenta, expira_ms: 0 }).map_err(|_| ErrorLogin::Disco)?;
        }
        e.sesiones.remove(&hash);
        drop(e);
        if let Some(tx) = self.interior.revocaciones.lock().unwrap_or_else(|e| e.into_inner()).remove(&hash) {
            tx.send_replace(true);
        }
        Ok(true)
    }

    pub fn sesion(&self, token: &str, ahora: i64) -> Option<(Cuenta, i64)> {
        let e = self.estado();
        let s = e.sesiones.get(&sha256(token)).filter(|s| s.expira_ms > ahora)?;
        Some((e.cuentas.get(&s.cuenta)?.clone(), s.expira_ms))
    }

    pub fn identidad(&self, token: &str, ahora: i64) -> Result<Identidad, ErrorAcceso> {
        let (c, _) = self.sesion(token, ahora).ok_or(ErrorAcceso::Invalido)?;
        let (roles, rol) = if c.bot {
            (vec![TipoCliente::ClienteBot], RolTecnico::Jugador)
        } else if c.servidor {
            (vec![TipoCliente::ClienteServidorBatalla], RolTecnico::Jugador)
        } else if c.admin {
            (vec![TipoCliente::ClienteUnity, TipoCliente::ClienteAdminWeb], RolTecnico::AdministradorGlobal)
        } else {
            (vec![TipoCliente::ClienteUnity], RolTecnico::Jugador)
        };
        Ok(Identidad { cliente_id: c.id, roles, rol })
    }
}

impl Autenticador for Acceso {
    async fn autenticar(&self, token: &str) -> Result<Identidad, ErrorAcceso> {
        self.identidad(token, ahora_ms())
    }

    fn revocacion(&self, token: &str) -> Option<watch::Receiver<bool>> {
        let hash = sha256(token);
        let rx = {
            let mut r = self.interior.revocaciones.lock().unwrap_or_else(|e| e.into_inner());
            r.retain(|_, tx| tx.receiver_count() > 0);
            r.entry(hash.clone()).or_insert_with(|| watch::channel(false).0).subscribe()
        };
        if !self.estado().sesiones.contains_key(&hash) {
            return Some(watch::channel(true).1);
        }
        Some(rx)
    }
}

pub fn error(estado: u16, codigo: &str, mensaje: &str) -> RespuestaHttp {
    RespuestaHttp::json(estado, json!({ "error": codigo, "mensaje": mensaje }).to_string())
}

fn ocupado() -> RespuestaHttp {
    error(503, "ocupado", "el servidor está ocupado; reinténtalo en unos segundos")
}

fn texto<'a>(v: &'a Value, campo: &str) -> Option<&'a str> {
    v.get(campo).and_then(Value::as_str)
}

pub fn token_de(p: &PeticionHttp) -> Option<&str> {
    let v = p.cabecera("authorization")?;
    let (esquema, token) = v.split_once(' ')?;
    (esquema.eq_ignore_ascii_case("sesion") || esquema.eq_ignore_ascii_case("bearer")).then_some(token.trim())
}

impl Acceso {
    async fn atender_http(&self, p: PeticionHttp) -> RespuestaHttp {
        let cuerpo = || serde_json::from_slice::<Value>(&p.cuerpo).ok();
        match (p.metodo.as_str(), p.ruta.as_str()) {
            ("POST", "/v1/registro") => {
                let Some(v) = cuerpo() else { return error(400, "datos_invalidos", "el cuerpo es un JSON con nick y clave") };
                let (Some(nick), Some(clave)) = (texto(&v, "nick"), texto(&v, "clave")) else {
                    return error(400, "datos_invalidos", "faltan nick o clave");
                };
                match self.registrar(nick, clave, texto(&v, "codigo")).await {
                    Ok(c) => RespuestaHttp::json(201, json!({ "cuenta_id": c.id, "nick": c.nick, "bot": c.bot, "admin": c.admin, "servidor": c.servidor }).to_string()),
                    Err(ErrorRegistro::Invalido(m)) => error(400, "datos_invalidos", m),
                    Err(ErrorRegistro::CodigoIncorrecto) => error(403, "codigo_incorrecto", "el código de registro no coincide"),
                    Err(ErrorRegistro::NickRepetido) => error(409, "nick_repetido", "ese nick ya existe"),
                    Err(ErrorRegistro::Disco) => error(500, "interno", "no se pudo guardar la cuenta"),
                    Err(ErrorRegistro::Ocupado) => ocupado(),
                }
            }
            ("POST", "/v1/sesiones") => {
                let Some(v) = cuerpo() else { return error(400, "datos_invalidos", "el cuerpo es un JSON con nick y clave") };
                let (Some(nick), Some(clave)) = (texto(&v, "nick"), texto(&v, "clave")) else {
                    return error(400, "datos_invalidos", "faltan nick o clave");
                };
                match self.entrar_desde(p.ip, nick, clave, ahora_ms()).await {
                    Ok(s) => RespuestaHttp::json(
                        200,
                        json!({ "token": s.token, "cuenta_id": s.cuenta.id, "nick": s.cuenta.nick, "bot": s.cuenta.bot, "admin": s.cuenta.admin, "servidor": s.cuenta.servidor, "expira_ms": s.expira_ms }).to_string(),
                    ),
                    Err(ErrorLogin::Credenciales) => error(401, "credenciales_invalidas", "nick o clave incorrectos"),
                    Err(ErrorLogin::Disco) => error(500, "interno", "no se pudo guardar la sesión"),
                    Err(ErrorLogin::Interno) => error(500, "interno", "no se pudo comprobar la cuenta"),
                    Err(ErrorLogin::Ocupado) => ocupado(),
                    Err(ErrorLogin::Frenado) => error(429, "demasiados_intentos", "demasiadas claves incorrectas seguidas; espera un minuto"),
                }
            }
            ("GET", "/v1/sesiones/actual") => match token_de(&p).and_then(|t| self.sesion(t, ahora_ms())) {
                Some((c, expira_ms)) => RespuestaHttp::json(200, json!({ "cuenta_id": c.id, "nick": c.nick, "bot": c.bot, "admin": c.admin, "servidor": c.servidor, "expira_ms": expira_ms }).to_string()),
                None => error(401, "token_invalido", "sin sesión o caducada"),
            },
            ("DELETE", "/v1/sesiones/actual") => match token_de(&p).map(|t| self.cerrar_sesion(t)) {
                Some(Ok(true)) => RespuestaHttp::texto(204, ""),
                Some(Ok(false)) | None => error(401, "token_invalido", "sin sesión o caducada"),
                Some(Err(_)) => error(500, "interno", "no se pudo guardar el cierre de sesión"),
            },
            (_, "/v1/registro" | "/v1/sesiones" | "/v1/sesiones/actual") => error(405, "metodo_no_permitido", "método no permitido"),
            _ => error(404, "no_encontrado", "ruta desconocida"),
        }
    }
}

impl Http for Acceso {
    fn atender(&self, p: PeticionHttp) -> Pin<Box<dyn Future<Output = RespuestaHttp> + Send + '_>> {
        Box::pin(self.atender_http(p))
    }
}

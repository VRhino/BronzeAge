//! El servidor WebSocket: acepta conexiones, hace el handshake y mueve mensajes entre el cliente y el núcleo.
//! Una tarea por sesión (`sesion`) que es la única que numera y escribe en el socket.
//! Freno de la vista: como mucho un `CambiarVista` cada `Config::intervalo_vista` pasa al núcleo; los que llegan antes se fusionan y sale el último al cumplirse el plazo (el resto de mensajes no espera).

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use contrato::v1::{
    mensaje_de_cliente as mc, mensaje_de_servidor as ms, Bienvenida, ErrorSesion, MensajeDeCliente, MensajeDeServidor,
    Pong, Aviso, CambiarVista, TipoCliente,
};
use futures_util::{stream::SplitSink, stream::SplitStream, SinkExt, StreamExt};
use prost::Message as _;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, watch, Notify},
    task::{JoinHandle, JoinSet},
    time::{sleep_until, timeout, Instant},
};
use tokio_tungstenite::{
    accept_async_with_config,
    tungstenite::{protocol::WebSocketConfig, Message},
    WebSocketStream,
};

use crate::http::{self, Http, Inicio, Rebobinado, SinHttp};
use crate::nucleo::{
    codigos, Autenticador, ComandoSesion, Config, Difusion, ErrorAcceso, FinDeSesion, RelojCompartido, SesionId,
};

/// `Hola.version_protocolo` que habla este servidor.
pub const VERSION_PROTOCOLO: u32 = 1;
const FIRMA_ZSTD: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
/// Máximo de mensajes del núcleo que se agrupan en un solo vaciado del socket.
const LOTE: usize = 64;

/// Servidor en marcha. Al soltarlo (o con [`Servidor::detener`]) deja de aceptar y las sesiones cierran con `servidor.reiniciando`.
pub struct Servidor {
    pub direccion: SocketAddr,
    parar: watch::Sender<bool>,
    tarea: JoinHandle<()>,
}

impl Servidor {
    /// Para de aceptar, avisa a las sesiones y espera (hasta 5 s) a que terminen.
    pub async fn detener(self) {
        let _ = self.parar.send(true);
        let _ = self.tarea.await;
    }
}

/// Arranca el servidor sobre `listener`. `nucleo` es el canal de comandos del núcleo; `reloj` el reloj de mundo que se sirve en `Pong`. Sin HTTP más que `GET /salud`.
pub async fn servir<A: Autenticador>(
    listener: TcpListener,
    nucleo: mpsc::Sender<ComandoSesion>,
    autenticador: A,
    reloj: RelojCompartido,
    config: Config,
) -> Servidor {
    servir_con_http(listener, nucleo, autenticador, Arc::new(SinHttp), reloj, config).await
}

/// Como [`servir`], con `http` atendiendo las peticiones HTTP del mismo puerto (el servicio de acceso, 7B).
pub async fn servir_con_http<A: Autenticador>(
    listener: TcpListener,
    nucleo: mpsc::Sender<ComandoSesion>,
    autenticador: A,
    http: Arc<dyn Http>,
    reloj: RelojCompartido,
    config: Config,
) -> Servidor {
    let direccion = listener.local_addr().expect("dirección local");
    let (parar, parada) = watch::channel(false);
    let ctx = Arc::new(Ctx {
        nucleo,
        autenticador,
        http,
        reloj,
        config,
        mundo: Default::default(),
        registro: Mutex::new(HashMap::new()),
        siguiente_id: AtomicU64::new(1),
        parada,
    });
    let tarea = tokio::spawn(aceptar(listener, ctx));
    Servidor { direccion, parar, tarea }
}

struct Ctx<A> {
    nucleo: mpsc::Sender<ComandoSesion>,
    autenticador: A,
    http: Arc<dyn Http>,
    reloj: RelojCompartido,
    config: Config,
    /// Sesión viva por `cliente_id`.
    mundo: std::sync::OnceLock<String>,
    registro: Mutex<HashMap<String, Viva>>,
    siguiente_id: AtomicU64,
    parada: watch::Receiver<bool>,
}

struct Viva {
    id: SesionId,
    rol: TipoCliente,
    expulsar: Arc<Notify>,
    fin: watch::Receiver<bool>,
}

async fn aceptar<A: Autenticador>(listener: TcpListener, ctx: Arc<Ctx<A>>) {
    let mut sesiones = JoinSet::new();
    let mut parada = ctx.parada.clone();
    loop {
        tokio::select! {
            _ = parada.changed() => break,
            r = listener.accept() => {
                while sesiones.try_join_next().is_some() {}
                if let Ok((tcp, _)) = r {
                    let _ = tcp.set_nodelay(true);
                    sesiones.spawn(sesion(ctx.clone(), tcp));
                }
            }
        }
    }
    let _ = timeout(Duration::from_secs(5), async { while sesiones.join_next().await.is_some() {} }).await;
}

// ───────────────────────────── Códec ─────────────────────────────

fn error(codigo: &str, mensaje: &str, fatal: bool) -> ErrorSesion {
    ErrorSesion { codigo: codigo.into(), mensaje: mensaje.into(), fatal }
}

/// Decodifica una trama del cliente (descomprimiendo si lleva la firma zstd).
fn decodificar(bytes: &[u8], max: usize) -> Option<MensajeDeCliente> {
    if bytes.starts_with(&FIRMA_ZSTD) {
        let plano = zstd::bulk::decompress(bytes, max).ok()?;
        MensajeDeCliente::decode(plano.as_slice()).ok()
    } else if bytes.len() <= max {
        MensajeDeCliente::decode(bytes).ok()
    } else {
        None
    }
}

#[allow(clippy::large_enum_variant)]
enum Entrada {
    Mensaje(MensajeDeCliente),
    Cierre,
    Invalido,
}

struct Receptor {
    stream: SplitStream<WebSocketStream<Rebobinado>>,
    max: usize,
    red: Arc<crate::MetricasRed>,
    /// La IP del otro extremo.
    ip: Option<IpAddr>,
    /// Cuándo llegó lo último del cliente (una trama, un ping o un pong del WebSocket).
    ultimo: Instant,
}

impl Receptor {
    /// Siguiente mensaje del cliente. Cancel-safe: solo espera en `stream.next()`.
    async fn siguiente(&mut self) -> Entrada {
        loop {
            let m = self.stream.next().await;
            self.ultimo = Instant::now();
            match m {
                None | Some(Err(_)) | Some(Ok(Message::Close(_))) => return Entrada::Cierre,
                Some(Ok(Message::Binary(b))) => {
                    self.red.tramas_recibidas.fetch_add(1, Ordering::Relaxed);
                    self.red.bytes_recibidos.fetch_add(b.len() as u64, Ordering::Relaxed);
                    return decodificar(&b, self.max).map_or(Entrada::Invalido, Entrada::Mensaje)
                }
                Some(Ok(Message::Text(_))) => return Entrada::Invalido,
                Some(Ok(_)) => {} // ping/pong del WebSocket: tungstenite contesta solo
            }
        }
    }
}

struct Emisor {
    sink: SplitSink<WebSocketStream<Rebobinado>, Message>,
    red: Arc<crate::MetricasRed>,
    secuencia: u64,
    comprimir: bool,
    escritura: Duration,
    umbral: usize,
    nivel: i32,
    nombres: crate::NombresHeroes,
    /// Los héroes cuyo nombre ya mandó esta conexión.
    nombres_dados: std::collections::HashSet<u64>,
    /// La cuenta, desde su `Bienvenida` (para el modo tráfico).
    cuenta: Option<String>,
}

impl Emisor {
    /// Numera y encola un mensaje. Es el único punto donde nace una `secuencia`.
    async fn encolar(&mut self, cuerpo: ms::Cuerpo) -> bool {
        self.secuencia += 1;
        let m = MensajeDeServidor { secuencia: self.secuencia, cuerpo: Some(cuerpo), ..Default::default() };
        let mut bytes = m.encode_to_vec();
        let sin_nombres = bytes.len() as u64;
        self.nombres.anadir(&mut bytes, &mut self.nombres_dados);
        let crudos = bytes.len() as u64;
        if self.comprimir && bytes.len() >= self.umbral {
            if let Ok(c) = zstd::bulk::compress(&bytes, self.nivel) {
                if c.len() < bytes.len() {
                    bytes = c;
                }
            }
        }
        self.red.mensajes.fetch_add(1, Ordering::Relaxed);
        self.red.bytes_crudos.fetch_add(crudos, Ordering::Relaxed);
        self.red.bytes_enviados.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        if self.red.trafico.activo() {
            self.red.trafico.contar(self.cuenta.as_deref(), &crate::desglose(&m), crudos - sin_nombres, crudos, bytes.len() as u64);
        }
        let r = timeout(self.escritura, self.sink.feed(Message::Binary(bytes.into()))).await;
        self.a_tiempo(r)
    }
    async fn vaciar(&mut self) -> bool {
        let r = timeout(self.escritura, self.sink.flush()).await;
        self.a_tiempo(r)
    }
    /// ¿Acabó bien la escritura? La que no acabó a tiempo cuenta como cliente lento.
    fn a_tiempo<E>(&self, r: Result<Result<(), E>, tokio::time::error::Elapsed>) -> bool {
        if r.is_err() {
            self.red.escrituras_lentas.fetch_add(1, Ordering::Relaxed);
        }
        matches!(r, Ok(Ok(())))
    }
    async fn enviar(&mut self, cuerpo: ms::Cuerpo) -> bool {
        self.encolar(cuerpo).await && self.vaciar().await
    }
    async fn error(&mut self, e: ErrorSesion) -> bool {
        self.enviar(ms::Cuerpo::Error(e)).await
    }
    async fn cerrar(&mut self) {
        let _ = timeout(self.escritura, self.sink.close()).await;
    }
    /// Un ping del WebSocket: el cliente lo contesta solo y su pong cuenta como señal de vida.
    async fn ping(&mut self) -> bool {
        let r = timeout(self.escritura, self.sink.send(Message::Ping(Vec::new().into()))).await;
        self.a_tiempo(r)
    }
}

// ───────────────────────────── Sesión ─────────────────────────────

/// Lo que hay que deshacer al terminar la sesión, pase lo que pase.
#[derive(Default)]
struct Limpieza {
    cliente_id: Option<String>,
    conectada: bool,
}

struct Abierta {
    difusion: mpsc::Receiver<Difusion>,
    rol: TipoCliente,
    revocada: Option<watch::Receiver<bool>>,
}

async fn sesion<A: Autenticador>(ctx: Arc<Ctx<A>>, tcp: TcpStream) {
    let cfg = WebSocketConfig::default()
        .max_message_size(Some(ctx.config.max_trama_cliente))
        .max_frame_size(Some(ctx.config.max_trama_cliente));
    let (flujo, ip) = match timeout(ctx.config.timeout_hola, http::leer_inicio(tcp, &ctx.config.origenes)).await {
        Ok(Inicio::WebSocket(f, ip)) => (f, ip),
        Ok(Inicio::Http(tcp, p)) => return http::contestar(tcp, p, ctx.http.as_ref(), ctx.config.timeout_escritura).await,
        Ok(Inicio::Rechazada(tcp)) => return http::rechazar(tcp).await,
        Ok(Inicio::Nada) | Err(_) => return,
    };
    let Ok(Ok(ws)) = timeout(ctx.config.timeout_hola, accept_async_with_config(flujo, Some(cfg))).await else {
        return;
    };
    let (sink, stream) = ws.split();
    let mut em = Emisor {
        sink,
        red: ctx.config.red.clone(),
        secuencia: 0,
        comprimir: false,
        escritura: ctx.config.timeout_escritura,
        umbral: ctx.config.umbral_compresion,
        nivel: ctx.config.nivel_zstd,
        nombres: ctx.config.nombres.clone(),
        nombres_dados: Default::default(),
        cuenta: None,
    };
    let mut rx = Receptor { stream, max: ctx.config.max_trama_cliente, red: ctx.config.red.clone(), ip, ultimo: Instant::now() };
    let id = ctx.siguiente_id.fetch_add(1, Ordering::Relaxed);
    let (fin_tx, fin_rx) = watch::channel(false);
    let expulsar = Arc::new(Notify::new());
    let mut limpieza = Limpieza::default();

    if let Some(abierta) = handshake(&ctx, &mut em, &mut rx, id, &expulsar, fin_rx, &mut limpieza).await {
        bucle(&ctx, &mut em, &mut rx, id, &expulsar, abierta).await;
    }

    em.cerrar().await;
    if let Some(c) = &em.cuenta {
        ctx.config.red.trafico.desconecta(c);
    }
    if limpieza.conectada {
        if let Some(c) = &ctx.config.centralita { c.baja(id); }
    }
    if let Some(c) = limpieza.cliente_id {
        // Reservar antes de consultar el registro para no ceder la presencia a un relevo ya cerrado.
        let permiso = ctx.nucleo.reserve().await;
        let mut reg = ctx.registro.lock().unwrap_or_else(|e| e.into_inner());
        let fin = if *ctx.parada.borrow() {
            FinDeSesion::Apagado
        } else if let Some(v) = reg.get(&c).filter(|v| v.id != id && v.rol == TipoCliente::ClienteUnity) {
            FinDeSesion::Reemplazada(v.id)
        } else {
            FinDeSesion::Cierre
        };
        if let Ok(p) = permiso { p.send(ComandoSesion::Desconecta { sesion: id, fin }); }
        if reg.get(&c).is_some_and(|v| v.id == id) { reg.remove(&c); }
    }
    fin_tx.send_replace(true);
}

/// Hola → autenticación → registro único → `Conecta` → `Bienvenida`. Los fallos se comunican al cliente aquí.
async fn handshake<A: Autenticador>(
    ctx: &Ctx<A>,
    em: &mut Emisor,
    rx: &mut Receptor,
    id: SesionId,
    expulsar: &Arc<Notify>,
    fin: watch::Receiver<bool>,
    limpieza: &mut Limpieza,
) -> Option<Abierta> {
    let hola = match timeout(ctx.config.timeout_hola, rx.siguiente()).await {
        Ok(Entrada::Mensaje(MensajeDeCliente { cuerpo: Some(mc::Cuerpo::Hola(h)) })) => h,
        Ok(Entrada::Mensaje(_)) => {
            em.error(error(codigos::HOLA_ESPERADO, "el primer mensaje debe ser Hola", true)).await;
            return None;
        }
        Ok(Entrada::Invalido) => {
            em.error(error(codigos::MENSAJE_INVALIDO, "trama no decodificable", true)).await;
            return None;
        }
        Ok(Entrada::Cierre) | Err(_) => return None,
    };

    if hola.version_protocolo != VERSION_PROTOCOLO {
        let msg = format!("protocolo {} no soportado; este servidor habla {VERSION_PROTOCOLO}", hola.version_protocolo);
        em.error(error(codigos::VERSION_PROTOCOLO, &msg, true)).await;
        return None;
    }
    let identidad = match ctx.autenticador.autenticar(&hola.token).await {
        Ok(i) => i,
        Err(ErrorAcceso::Invalido) => {
            em.error(error(codigos::TOKEN_INVALIDO, "token inválido o caducado", true)).await;
            return None;
        }
        Err(ErrorAcceso::NoDisponible) => {
            em.error(error(codigos::INTERNO, "servicio de acceso no disponible", true)).await;
            return None;
        }
    };
    let revocada = ctx.autenticador.revocacion(&hola.token);
    let rol = hola.cliente();
    let cuenta = identidad.cliente_id.clone();
    if rol == TipoCliente::NoEspecificado || !identidad.roles.contains(&rol) {
        em.error(error(codigos::ROL_NO_PERMITIDO, "el token no permite este tipo de cliente", true)).await;
        return None;
    }

    if rol == TipoCliente::ClienteAdminWeb && !rx.ip.is_some_and(|ip| http::ip_de_administracion(ip, &ctx.config.ips_admin)) {
        em.error(error(codigos::ROL_NO_PERMITIDO, "la administración solo se atiende desde la máquina del servidor o una IP de administración", true)).await;
        return None;
    }

    // Una sola sesión por cliente: la nueva sustituye a la vieja y espera a que esta termine (el núcleo verá Desconecta antes que Conecta).
    // El mundo es fijo durante la vida del servidor. Validar antes de expulsar al titular.
    if hola.mundo_hash_conocido.as_ref().zip(ctx.mundo.get()).is_some_and(|(h, actual)| h != actual) {
        em.error(error("mundo_distinto", "el hash del mundo cambió", true)).await;
        return None;
    }
    let viejo = {
        let mut reg = ctx.registro.lock().unwrap_or_else(|e| e.into_inner());
        reg.insert(identidad.cliente_id.clone(), Viva { id, rol, expulsar: expulsar.clone(), fin })
    };
    limpieza.cliente_id = Some(identidad.cliente_id.clone());
    if let Some(v) = viejo {
        v.expulsar.notify_one();
        let mut fin = v.fin;
        if !matches!(timeout(ctx.config.timeout_hola, fin.wait_for(|f| *f)).await, Ok(Ok(_))) {
            em.error(error(codigos::INTERNO, "no se confirmó la baja anterior", true)).await;
            return None;
        }
    }

    let zstd = hola.compresiones.iter().any(|c| c == "zstd");
    let (difusion_tx, difusion_rx) = mpsc::channel(ctx.config.capacidad_difusion);
    let (respuesta, esperar) = tokio::sync::oneshot::channel();
    limpieza.conectada = true;
    // Antes del `Conecta`: el núcleo puede mandar la ficha en cuanto lo atiende.
    if let Some(c) = &ctx.config.centralita {
        c.alta(id, rol, difusion_tx.downgrade());
    }
    let cmd = ComandoSesion::Conecta { sesion: id, identidad, hola, difusion: difusion_tx, respuesta };
    if ctx.nucleo.send_timeout(cmd, ctx.config.timeout_hola).await.is_err() {
        em.error(error(codigos::INTERNO, "núcleo no disponible", true)).await;
        return None;
    }
    let recibida = tokio::select! {
        _ = expulsar.notified() => return None,
        r = timeout(ctx.config.timeout_hola, esperar) => r,
    };
    let mut bienvenida: Bienvenida = match recibida {
        Ok(Ok(Ok(b))) => b,
        Ok(Ok(Err(e))) => {
            em.error(ErrorSesion { fatal: true, ..e }).await;
            return None;
        }
        _ => {
            em.error(error(codigos::INTERNO, "el núcleo no respondió", true)).await;
            return None;
        }
    };
    if let Some(m) = &bienvenida.mundo {
        let _ = ctx.mundo.set(m.hash.clone());
    }
    bienvenida.maximo_ordenes_pendientes = ctx.config.max_ordenes_pendientes;
    if let (Some(m), Some(base)) = (bienvenida.mundo.as_mut(), ctx.config.url_artefacto.as_deref()) {
        if m.url_artefacto.is_empty() && !m.hash.is_empty() {
            m.url_artefacto = format!("{base}{}", m.hash);
        }
    }
    if let (Some(m), Some((version, url))) = (bienvenida.mundo.as_mut(), ctx.config.datos_de_juego.as_ref()) {
        if m.version_datos_de_juego.is_empty() {
            (m.version_datos_de_juego, m.url_datos_de_juego) = (version.clone(), url.clone());
        }
    }
    if let (Some(m), Some((hash, url))) = (bienvenida.mundo.as_mut(), ctx.config.relieve.as_ref()) {
        if m.hash_relieve.is_empty() {
            (m.hash_relieve, m.url_relieve) = (hash.clone(), url.clone());
        }
    }
    ctx.config.red.trafico.conecta(&cuenta, rol, bienvenida.heroe_id.clone());
    em.cuenta = Some(cuenta);
    if !em.enviar(ms::Cuerpo::Bienvenida(bienvenida)).await {
        return None;
    }
    em.comprimir = zstd; // la Bienvenida va siempre sin comprimir
    Some(Abierta { difusion: difusion_rx, rol, revocada })
}

async fn bucle<A: Autenticador>(
    ctx: &Ctx<A>,
    em: &mut Emisor,
    rx: &mut Receptor,
    id: SesionId,
    expulsar: &Notify,
    mut abierta: Abierta,
) {
    let mut parada = ctx.parada.clone();
    let mut pendientes: u32 = 0;
    let mut cronicas: Vec<(String, Instant)> = Vec::new();
    let mut cubo = Cubo::nuevo(&ctx.config, abierta.rol);
    // El chat tiene su propio ritmo en la centralita, por héroe; este, por sesión y antes de la cola, solo impide llenar la cola de la centralita: lo que pase de él se tira sin contestar.
    let mut cubo_chat = Cubo::con(CHAT_RAFAGA_SESION, CHAT_POR_S_SESION);
    // Freno de la vista: `vista_libre` es el instante desde el que puede pasar otra al núcleo; una que llega antes se guarda en `vista_pendiente` (pisando la anterior) y sale al cumplirse el plazo.
    let mut vista_libre = Instant::now();
    let mut vista_pendiente: Option<CambiarVista> = None;
    let mut latido = tokio::time::interval_at(Instant::now() + ctx.config.latido_ws, ctx.config.latido_ws);
    loop {
        tokio::select! {
            _ = async { sleep_until(cronicas[0].1).await }, if !cronicas.is_empty() => {
                em.error(error(codigos::INTERNO, "la crónica no llegó a tiempo", true)).await;
                return;
            }
            _ = latido.tick() => {
                // Sin noticias del cliente en `timeout_inactividad`: conexión muerta. Se cierra como una caída (`Cierre`), y el núcleo lo trata así.
                if rx.ultimo.elapsed() >= ctx.config.timeout_inactividad || !em.ping().await {
                    return;
                }
            }
            _ = sleep_until(vista_libre), if vista_pendiente.is_some() => {
                let Some(vista) = vista_pendiente.take() else { continue };
                vista_libre = Instant::now() + ctx.config.intervalo_vista;
                if ctx.nucleo.send_timeout(ComandoSesion::Vista { sesion: id, vista }, ctx.config.timeout_hola).await.is_err() {
                    em.error(error(codigos::INTERNO, "núcleo no disponible", true)).await;
                    return;
                }
            }
            _ = parada.changed() => {
                aviso(em, "servidor.reiniciando", "el servidor se detiene").await;
                return;
            }
            _ = expulsar.notified() => {
                aviso(em, "sesion.reemplazada", "otra sesión del mismo cliente ha tomado el relevo").await;
                return;
            }
            cerrada = async { abierta.revocada.as_mut().unwrap().wait_for(|r| *r).await.is_ok() }, if abierta.revocada.is_some() => {
                if cerrada {
                    em.error(error(codigos::TOKEN_INVALIDO, "la sesión se cerró", true)).await;
                    return;
                }
                abierta.revocada = None;
            }
            d = abierta.difusion.recv() => {
                // Reenvío en el orden de llegada (causalidad), agrupando lo que ya esté listo en un solo vaciado.
                let Some(mut d) = d else {
                    em.error(error(codigos::INTERNO, "el núcleo cerró la sesión", true)).await;
                    return;
                };
                let mut n = 0;
                loop {
                    let (cuerpo, fatal) = match d {
                        Difusion::Foto(x) => (ms::Cuerpo::Foto(x), false),
                        Difusion::Delta(x) => (ms::Cuerpo::Delta(x), false),
                        Difusion::Resultado(x) => {
                            pendientes = pendientes.saturating_sub(1);
                            (ms::Cuerpo::Resultado(x), false)
                        }
                        Difusion::Revocado(x) => (ms::Cuerpo::Revocado(x), false),
                        Difusion::Aviso(x) => (ms::Cuerpo::Aviso(x), false),
                        Difusion::Batalla(x) => (ms::Cuerpo::Batalla(x), false),
                        Difusion::Cronica(x) => {
                            if let Some(i) = cronicas.iter().position(|(id, _)| id == &x.peticion_id) {
                                cronicas.remove(i);
                                pendientes = pendientes.saturating_sub(1);
                            }
                            (ms::Cuerpo::Cronica(x), false)
                        }
                        Difusion::Dicho(x) => (ms::Cuerpo::Dicho(x), false),
                        Difusion::ChatRechazado(x) => (ms::Cuerpo::ChatRechazado(x), false),
                        Difusion::Ficha(x) => (ms::Cuerpo::Ficha(x), false),
                        Difusion::Amigos(x) => (ms::Cuerpo::AmigosConectados(x), false),
                        Difusion::Cerrar(e) => {
                            let f = e.fatal;
                            (ms::Cuerpo::Error(e), f)
                        }
                    };
                    if !em.encolar(cuerpo).await {
                        return;
                    }
                    if fatal {
                        em.vaciar().await;
                        return;
                    }
                    n += 1;
                    if n >= LOTE {
                        break;
                    }
                    match abierta.difusion.try_recv() {
                        Ok(x) => d = x,
                        Err(_) => break,
                    }
                }
                if !em.vaciar().await {
                    return;
                }
            }
            e = rx.siguiente() => {
                let m = match e {
                    Entrada::Mensaje(m) => m,
                    Entrada::Cierre => return,
                    Entrada::Invalido => {
                        em.error(error(codigos::MENSAJE_INVALIDO, "trama no decodificable", true)).await;
                        return;
                    }
                };
                let cmd = match m.cuerpo {
                    Some(mc::Cuerpo::Ping(p)) => {
                        let pong = Pong {
                            cliente_envio_ms: p.cliente_envio_ms,
                            servidor_recibio_ms: ctx.reloj.pared_ms(),
                            reloj: Some(ctx.reloj.reloj()),
                        };
                        if !em.enviar(ms::Cuerpo::Pong(pong)).await {
                            return;
                        }
                        continue;
                    }
                    Some(mc::Cuerpo::Orden(orden)) => {
                        let Ok(admitida) = admitir(em, &mut pendientes, &mut cubo, ctx.config.max_ordenes_pendientes, &orden.peticion_id).await else { return };
                        if !admitida {
                            continue;
                        }
                        ComandoSesion::Orden { sesion: id, orden }
                    }
                    Some(mc::Cuerpo::PedirCronica(pedir)) => {
                        let Ok(admitida) = admitir(em, &mut pendientes, &mut cubo, ctx.config.max_ordenes_pendientes, &pedir.peticion_id).await else { return };
                        if !admitida {
                            continue;
                        }
                        cronicas.push((pedir.peticion_id.clone(), Instant::now() + ctx.config.timeout_escritura));
                        ComandoSesion::Cronica { sesion: id, pedir }
                    }
                    // Sin rectángulo solo vale la pausa (con el mapa cerrado).
                    Some(mc::Cuerpo::Vista(v)) if v.rectangulo.is_none() && !v.pausa => continue,
                    Some(mc::Cuerpo::Vista(vista)) if vista_pendiente.is_none() && Instant::now() >= vista_libre => {
                        vista_libre = Instant::now() + ctx.config.intervalo_vista;
                        ComandoSesion::Vista { sesion: id, vista }
                    }
                    Some(mc::Cuerpo::Vista(vista)) => {
                        vista_pendiente = Some(vista);
                        continue;
                    }
                    // El chat no es una orden: va a la centralita (si hay) sin gastar el tope de órdenes ni pasar por el núcleo.
                    Some(mc::Cuerpo::Hablar(hablar)) => {
                        if let Some(c) = ctx.config.centralita.as_ref().filter(|_| cubo_chat.gastar()) {
                            c.hablar(id, hablar);
                        }
                        continue;
                    }
                    Some(mc::Cuerpo::PedirFicha(pedir)) => {
                        if let Some(c) = ctx.config.centralita.as_ref().filter(|_| cubo_chat.gastar()) {
                            c.pedir_ficha(id, pedir.heroe_id);
                        }
                        continue;
                    }
                    Some(mc::Cuerpo::Hola(_)) => {
                        // Reanudar es reconectar: un segundo Hola no se pasa al núcleo (contrato 05 §7).
                        if !em.error(error(codigos::HOLA_REPETIDO, "Hola solo puede ser el primer mensaje; para reanudar, reconecta", false)).await {
                            return;
                        }
                        continue;
                    }
                    Some(mc::Cuerpo::Batalla(mensaje)) => {
                        if abierta.rol != TipoCliente::ClienteServidorBatalla {
                            if !em.error(error(codigos::ROL_NO_PERMITIDO, "solo un servidor de batalla envía mensajes de batalla", false)).await {
                                return;
                            }
                            continue;
                        }
                        ComandoSesion::Batalla { sesion: id, mensaje }
                    }
                    None => {
                        em.error(error(codigos::MENSAJE_INVALIDO, "mensaje vacío", true)).await;
                        return;
                    }
                };
                if ctx.nucleo.send_timeout(cmd, ctx.config.timeout_hola).await.is_err() {
                    em.error(error(codigos::INTERNO, "núcleo no disponible", true)).await;
                    return;
                }
            }
        }
    }
}

/// El ritmo de órdenes de una sesión ([`Config::ordenes_por_s`]): fichas que se rellenan con el tiempo hasta la ráfaga; cada orden gasta una.
pub(crate) struct Cubo {
    fichas: f64,
    rafaga: f64,
    por_s: f64,
    desde: Instant,
}

/// Lo que una sesión puede mandar a la centralita (`Hablar` y `PedirFicha`), muy por encima del ritmo del chat: es un tope de la cola, no una regla.
const CHAT_RAFAGA_SESION: f64 = 20.0;
const CHAT_POR_S_SESION: f64 = 10.0;

impl Cubo {
    fn nuevo(config: &Config, rol: TipoCliente) -> Cubo {
        let rafaga = if rol == TipoCliente::ClienteAdminWeb { f64::INFINITY } else { config.rafaga_ordenes };
        Cubo::con(rafaga, config.ordenes_por_s)
    }

    pub(crate) fn con(rafaga: f64, por_s: f64) -> Cubo {
        Cubo { fichas: rafaga, rafaga, por_s, desde: Instant::now() }
    }

    pub(crate) fn gastar(&mut self) -> bool {
        let ahora = Instant::now();
        self.fichas = (self.fichas + ahora.duration_since(self.desde).as_secs_f64() * self.por_s).min(self.rafaga);
        self.desde = ahora;
        if self.fichas < 1.0 {
            return false;
        }
        self.fichas -= 1.0;
        true
    }
}

/// Una orden (o un `PedirCronica`) más, si cabe en el límite de pendientes y en el ritmo: `Ok(false)` si no cabe (ya se contestó `demasiadas_ordenes`), `Err` si el socket falló.
async fn admitir(em: &mut Emisor, pendientes: &mut u32, cubo: &mut Cubo, maximo: u32, peticion_id: &str) -> Result<bool, ()> {
    let msg = if *pendientes >= maximo {
        format!("más de {maximo} órdenes pendientes; la orden {peticion_id} no se ejecuta")
    } else if !cubo.gastar() {
        format!("más de {} órdenes por segundo; la orden {peticion_id} no se ejecuta", cubo.por_s)
    } else {
        *pendientes += 1;
        return Ok(true);
    };
    if em.error(error(codigos::DEMASIADAS_ORDENES, &msg, false)).await { Ok(false) } else { Err(()) }
}

async fn aviso(em: &mut Emisor, codigo: &str, mensaje: &str) {
    let a = Aviso { codigo: codigo.into(), mensaje: mensaje.into(), reloj: None };
    em.enviar(ms::Cuerpo::Aviso(a)).await;
}

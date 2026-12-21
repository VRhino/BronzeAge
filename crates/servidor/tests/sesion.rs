//! Pruebas de integración: servidor real + núcleo falso + cliente `tokio-tungstenite` en el mismo proceso.

use std::{collections::HashSet, future::Future, net::SocketAddr, pin::Pin, sync::Arc, time::Duration};

use contrato::v1::{
    mensaje_de_cliente as mc, mensaje_de_servidor as ms, AmbitoTipo, CambiarVista, DecisionReanudacion, Punto,
    Rectangulo, Resultado, TipoCliente,
};
use servidor::{
    prueba::{hola, AutenticadorDePrueba, ClientePrueba, NucleoFalso},
    servir, servir_con_http, Config, Http, PeticionHttp, RelojCompartido, RespuestaHttp, Servidor,
};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpStream};
use tokio_tungstenite::{connect_async, tungstenite::client::IntoClientRequest};

async fn arrancar(config: Config) -> (Servidor, NucleoFalso) {
    let reloj = RelojCompartido::nuevo(1_000_000);
    let nucleo = NucleoFalso::arrancar(reloj.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    (servir(listener, nucleo.comandos.clone(), AutenticadorDePrueba, reloj, config).await, nucleo)
}

async fn esperar_sesiones(nucleo: &NucleoFalso, n: usize) {
    for _ in 0..200 {
        if nucleo.sesiones_activas() == n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("sesiones activas: {} (se esperaban {n})", nucleo.sesiones_activas());
}

/// Envía `h` (que debe fallar), y comprueba el `ErrorSesion` fatal y el cierre posterior.
async fn debe_fallar(srv: &Servidor, primero: mc::Cuerpo, codigo: &str) {
    let mut c = ClientePrueba::conectar(srv.direccion).await;
    c.enviar(primero).await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba ErrorSesion") };
    assert_eq!((e.codigo.as_str(), e.fatal), (codigo, true));
    assert!(c.recibir().await.is_none(), "tras un error fatal el servidor cierra");
}

#[tokio::test]
async fn handshake_feliz() {
    let (srv, _) = arrancar(Config::default()).await;
    let (mut c, b) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    assert!(!b.sesion_id.is_empty());
    assert_eq!(b.heroe_id.as_deref(), Some("ana"));
    assert_eq!(b.maximo_ordenes_pendientes, Config::default().max_ordenes_pendientes);
    assert_eq!(b.ambitos[0].decision, DecisionReanudacion::ReanudaConFoto as i32);
    assert!(b.reloj.unwrap().mundo_ms >= 1_000_000);
    // La Bienvenida fue secuencia 1 (lo comprueba el cliente); la Foto, 2.
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Foto(f)) if f.entidades.len() == 1));
}

/// Una IP de esta máquina que no es de bucle local, si la hay (la que da `UdpSocket` al "conectar" con una dirección externa; no se envía nada).
fn ip_no_local() -> Option<std::net::IpAddr> {
    let u = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    u.connect("192.0.2.1:9").ok()?;
    Some(u.local_addr().ok()?.ip()).filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
}

#[tokio::test]
async fn la_administracion_web_desde_esta_maquina_o_una_ip_de_la_lista() {
    let (srv, _) = arrancar(Config::default()).await;
    ClientePrueba::entrar(srv.direccion, hola("ok:admin", TipoCliente::ClienteAdminWeb)).await;
    let Some(ip) = ip_no_local() else { return };
    for (lista, entra) in [(vec![], false), (vec![ip], true)] {
        let reloj = RelojCompartido::nuevo(1_000_000);
        let nucleo = NucleoFalso::arrancar(reloj.clone());
        let Ok(listener) = tokio::net::TcpListener::bind((ip, 0)).await else { return };
        let srv = servir(listener, nucleo.comandos.clone(), AutenticadorDePrueba, reloj, Config { ips_admin: lista, ..Config::default() }).await;
        if entra {
            ClientePrueba::entrar(srv.direccion, hola("ok:admin", TipoCliente::ClienteAdminWeb)).await;
        } else {
            debe_fallar(&srv, mc::Cuerpo::Hola(hola("ok:admin", TipoCliente::ClienteAdminWeb)), "rol_no_permitido").await;
            // Un jugador sí entra desde esa IP.
            ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
        }
    }
}

#[tokio::test]
async fn versiones_de_protocolo_erroneas() {
    let (srv, _) = arrancar(Config::default()).await;
    for v in [0, 2] {
        let mut h = hola("ok:ana", TipoCliente::ClienteUnity);
        h.version_protocolo = v;
        debe_fallar(&srv, mc::Cuerpo::Hola(h), "version_protocolo").await;
    }
}

#[tokio::test]
async fn token_invalido_rol_y_acceso_caido() {
    let (srv, _) = arrancar(Config::default()).await;
    debe_fallar(&srv, mc::Cuerpo::Hola(hola("falso", TipoCliente::ClienteUnity)), "token_invalido").await;
    debe_fallar(&srv, mc::Cuerpo::Hola(hola("bot:b1", TipoCliente::ClienteUnity)), "rol_no_permitido").await;
    debe_fallar(&srv, mc::Cuerpo::Hola(hola("ok:ana", TipoCliente::NoEspecificado)), "rol_no_permitido").await;
    debe_fallar(&srv, mc::Cuerpo::Hola(hola("caido", TipoCliente::ClienteUnity)), "interno").await;
}

#[tokio::test]
async fn el_primer_mensaje_debe_ser_hola() {
    let (srv, _) = arrancar(Config::default()).await;
    debe_fallar(&srv, mc::Cuerpo::Ping(contrato::v1::Ping { cliente_envio_ms: 1 }), "hola_esperado").await;
}

#[tokio::test]
async fn el_nucleo_puede_rechazar_la_entrada() {
    let (srv, _) = arrancar(Config::default()).await;
    let mut h = hola("ok:ana", TipoCliente::ClienteUnity);
    h.partida_id = "inexistente".into();
    debe_fallar(&srv, mc::Cuerpo::Hola(h), "partida_no_disponible").await;
}

#[tokio::test]
async fn ping_pong_con_reloj() {
    let (srv, _) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteBot)).await;
    c.esperar().await; // Foto
    c.ping(777).await;
    let Some(ms::Cuerpo::Pong(p)) = c.esperar().await.cuerpo else { panic!("se esperaba Pong") };
    let r = p.reloj.unwrap();
    assert_eq!(p.cliente_envio_ms, 777);
    assert!(r.mundo_ms >= 1_000_000 && r.factor_milesimas == 1000 && !r.pausado);
    assert!(p.servidor_recibio_ms <= r.servidor_ms);
}

#[tokio::test]
async fn orden_con_respuesta_causal() {
    let (srv, _) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    c.orden("o1").await;
    let Some(ms::Cuerpo::Delta(d)) = c.esperar().await.cuerpo else { panic!("la Delta va antes del resultado") };
    let Some(ms::Cuerpo::Resultado(r)) = c.esperar().await.cuerpo else { panic!("se esperaba el resultado") };
    assert_eq!((r.peticion_id.as_str(), r.resultado), ("o1", Resultado::OrdenAceptada as i32));
    assert_eq!((d.desde, d.hasta, r.version_tras), (0, 1, 1));

    c.orden("o1").await; // idempotencia (la decide el núcleo; el servidor solo la transporta)
    let Some(ms::Cuerpo::Resultado(r)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(r.resultado, Resultado::OrdenDuplicada as i32);

    c.orden("rechaza1").await;
    let Some(ms::Cuerpo::Resultado(r)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(r.rechazo.unwrap().codigo, "no_autorizado");
}

#[tokio::test]
async fn el_modo_trafico_apagado_no_cuenta_y_encendido_desglosa_por_mensaje_ambito_y_cuenta() {
    let config = Config::default();
    let red = config.red.clone();
    let (srv, _) = arrancar(config).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    c.orden("o1").await;
    c.esperar().await;
    c.esperar().await;
    // Apagado: no se cuenta nada, pero sí se sabe quién está conectado.
    let l = red.trafico.leer();
    assert_eq!((l.activo, l.acumulado.total.mensajes, l.jugadores["ana"].sesiones, l.jugadores["ana"].heroe_id.as_deref()), (false, 0, 1, Some("ana")));
    red.trafico.fijar(true);
    c.orden("o2").await;
    c.esperar().await;
    c.esperar().await;
    let l = red.trafico.leer();
    let a = &l.acumulado;
    assert_eq!((a.total.mensajes, a.por_mensaje["Delta"].mensajes, a.por_mensaje["ResultadoOrden"].mensajes), (2, 1, 1));
    assert_eq!(a.por_ambito[&("HEROE", "delta")].mensajes, 1);
    let ana = &l.jugadores["ana"];
    assert_eq!((ana.rol, ana.total.mensajes, ana.total.crudo, ana.por_ambito["HEROE"].mensajes, ana.por_ambito["otros"].mensajes), ("humano", 2, a.total.crudo, 1, 1));
    c.cerrar().await;
    for _ in 0..200 {
        if red.trafico.leer().jugadores["ana"].sesiones == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("la cuenta sigue conectada tras cerrar");
}

#[tokio::test]
async fn secuencias_sin_huecos_y_causalidad_con_trafico_mezclado() {
    let (srv, nucleo) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for i in 0..30 {
        c.orden(&format!("o{i}")).await;
        c.ping(i).await;
        nucleo.difundir_delta();
    }
    // 30 × (Delta + Resultado + Pong + Delta difundida); `recibir` falla si hay un hueco de secuencia.
    let mut deltas_vistas = HashSet::new();
    for _ in 0..120 {
        match c.esperar().await.cuerpo {
            Some(ms::Cuerpo::Delta(d)) => {
                deltas_vistas.insert(d.hasta);
            }
            Some(ms::Cuerpo::Resultado(r)) => {
                assert!(deltas_vistas.contains(&r.version_tras), "el resultado llegó antes que su Delta");
            }
            Some(ms::Cuerpo::Pong(_)) => {}
            otro => panic!("inesperado: {otro:?}"),
        }
    }
}

#[tokio::test]
async fn reanudacion_sin_novedad_con_deltas_y_con_foto() {
    let (srv, nucleo) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for i in 0..3 {
        c.orden(&format!("o{i}")).await;
        c.esperar().await;
        c.esperar().await;
    }
    c.cerrar().await;

    let reanudar = |v: u64| {
        let mut h = hola("ok:ana", TipoCliente::ClienteUnity);
        h.versiones_conocidas.insert("HEROE:ana".into(), v);
        h
    };
    // Al día: sin novedad y sin Foto (lo siguiente que llega es el Pong).
    let (mut c, b) = ClientePrueba::entrar(srv.direccion, reanudar(3)).await;
    assert_eq!(b.ambitos[0].decision, DecisionReanudacion::ReanudaSinNovedad as i32);
    c.ping(1).await;
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(_))));
    c.cerrar().await;

    // Dos versiones de retraso: el tramo de deltas.
    nucleo.difundir_delta();
    nucleo.difundir_delta();
    let (mut c, b) = ClientePrueba::entrar(srv.direccion, reanudar(3)).await;
    assert_eq!(b.ambitos[0].decision, DecisionReanudacion::ReanudaConDeltas as i32);
    assert_eq!(b.ambitos[0].version_actual, 5);
    let Some(ms::Cuerpo::Delta(d)) = c.esperar().await.cuerpo else { panic!("se esperaba la Delta de reanudación") };
    assert_eq!((d.desde, d.hasta), (3, 5));

    // Reanudar es reconectar: un segundo Hola en la misma sesión es un error no fatal y la sesión sigue viva.
    c.enviar(mc::Cuerpo::Hola(reanudar(0))).await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba hola_repetido") };
    assert_eq!((e.codigo.as_str(), e.fatal), ("hola_repetido", false));
    c.enviar(mc::Cuerpo::Ping(contrato::v1::Ping { cliente_envio_ms: 7 })).await;
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(p)) if p.cliente_envio_ms == 7));
    c.cerrar().await;

    // Demasiado viejo: foto.
    for _ in 0..10 {
        nucleo.difundir_delta();
    }
    let (mut c, b) = ClientePrueba::entrar(srv.direccion, reanudar(3)).await;
    assert_eq!(b.ambitos[0].decision, DecisionReanudacion::ReanudaConFoto as i32);
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Foto(f)) if f.version == 15));
}

#[tokio::test]
async fn compresion_zstd_negociada() {
    let (srv, _) = arrancar(Config { umbral_compresion: 64, ..Config::default() }).await;
    let larga = "a".repeat(4000);

    let mut h = hola("ok:ana", TipoCliente::ClienteUnity);
    h.compresiones = vec!["gzip".into(), "zstd".into()];
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, h).await;
    assert_eq!(c.tramas_zstd, 0, "la Bienvenida nunca va comprimida");
    c.esperar().await;
    c.orden(&larga).await; // el cliente también manda comprimido
    c.esperar().await; // Delta
    let Some(ms::Cuerpo::Resultado(r)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(r.peticion_id, larga);
    assert!(c.tramas_zstd >= 1, "el resultado largo debía llegar comprimido");

    // Sin oferta de zstd, nada se comprime aunque sea grande.
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:beto", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    c.orden(&"b".repeat(4000)).await; // otra petición: la repetida sería un duplicado sin Delta
    c.esperar().await;
    c.esperar().await;
    assert_eq!(c.tramas_zstd, 0);
}

#[tokio::test]
async fn desconexion_limpia() {
    let (srv, nucleo) = arrancar(Config::default()).await;
    let (c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    esperar_sesiones(&nucleo, 1).await;
    c.cerrar().await;
    esperar_sesiones(&nucleo, 0).await;
}

/// Revisión del 2026-11-29 (hallazgo 6): un cliente que deja de dar señales (aquí, que no lee y por tanto no contesta los pings) pierde la sesión como
/// en una caída; uno que lee sigue dentro aunque no mande nada, porque contesta solo los pings del WebSocket.
#[tokio::test]
async fn una_conexion_muda_se_cierra_y_una_viva_sigue() {
    let config = Config { latido_ws: Duration::from_millis(50), timeout_inactividad: Duration::from_millis(300), ..Config::default() };
    let (srv, nucleo) = arrancar(config).await;
    let (mut viva, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (muda, _) = ClientePrueba::entrar(srv.direccion, hola("ok:beto", TipoCliente::ClienteUnity)).await;
    esperar_sesiones(&nucleo, 2).await;
    // La viva lee (y así contesta los pings) durante el doble del plazo; la muda no lee nada.
    let _ = tokio::time::timeout(Duration::from_millis(600), async {
        while viva.recibir().await.is_some() {}
    })
    .await;
    esperar_sesiones(&nucleo, 1).await;
    viva.ping(1).await;
    assert!(matches!(viva.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(_))), "la que leía sigue abierta");
    drop(muda);
}

#[tokio::test]
async fn una_sola_sesion_por_cliente() {
    let (srv, nucleo) = arrancar(Config::default()).await;
    let (mut a, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut b, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    assert!(matches!(a.esperar().await.cuerpo, Some(ms::Cuerpo::Foto(_))));
    let Some(ms::Cuerpo::Aviso(av)) = a.esperar().await.cuerpo else { panic!("se esperaba el aviso") };
    assert_eq!(av.codigo, "sesion.reemplazada");
    assert!(a.recibir().await.is_none());
    esperar_sesiones(&nucleo, 1).await;
    b.esperar().await;
    b.orden("o1").await;
    b.esperar().await;
    assert!(matches!(b.esperar().await.cuerpo, Some(ms::Cuerpo::Resultado(_))));
    // Otro cliente distinto no molesta.
    let (_c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:beto", TipoCliente::ClienteUnity)).await;
    esperar_sesiones(&nucleo, 2).await;
}

#[tokio::test]
async fn limite_de_ordenes_pendientes() {
    let (srv, nucleo) = arrancar(Config { max_ordenes_pendientes: 3, ..Config::default() }).await;
    let (mut c, b) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    assert_eq!(b.maximo_ordenes_pendientes, 3);
    c.esperar().await;
    for i in 0..4 {
        c.orden(&format!("lenta{i}")).await; // el núcleo falso no las contesta
    }
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba ErrorSesion") };
    assert_eq!((e.codigo.as_str(), e.fatal), ("demasiadas_ordenes", false));
    c.ping(5).await; // la sesión sigue viva
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(_))));
    assert_eq!(nucleo.ordenes_recibidas(), 3, "la cuarta no llegó al núcleo");

    // Con respuesta, el hueco se libera: muchas órdenes seguidas con el límite al mínimo.
    let (srv2, _) = arrancar(Config { max_ordenes_pendientes: 1, ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv2.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for i in 0..10 {
        c.orden(&format!("o{i}")).await;
        c.esperar().await;
        assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Resultado(_))));
    }
}

/// El ritmo de órdenes: pasada la ráfaga, la siguiente se rechaza con `demasiadas_ordenes` sin cerrar la sesión y no llega al núcleo.
#[tokio::test]
async fn ritmo_de_ordenes() {
    let (srv, nucleo) = arrancar(Config { ordenes_por_s: 0.0, rafaga_ordenes: 3.0, ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for i in 0..3 {
        c.orden(&format!("o{i}")).await;
        c.esperar().await;
        assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Resultado(_))));
    }
    c.orden("o3").await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba ErrorSesion") };
    assert_eq!((e.codigo.as_str(), e.fatal), ("demasiadas_ordenes", false));
    assert_eq!(nucleo.ordenes_recibidas(), 3, "la cuarta no llegó al núcleo");
}

/// `PedirCronica` llega al núcleo y su `Cronica` vuelve con el mismo `peticion_id`; ocupa un hueco de pendientes como una orden.
#[tokio::test]
async fn la_cronica_se_pide_y_cuenta_como_pendiente() {
    let pedir = |id: &str| mc::Cuerpo::PedirCronica(contrato::v1::PedirCronica { peticion_id: id.into(), ..Default::default() });
    let (srv, _) = arrancar(Config { max_ordenes_pendientes: 1, ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for i in 0..3 {
        c.enviar(pedir(&format!("c{i}"))).await;
        let Some(ms::Cuerpo::Cronica(r)) = c.esperar().await.cuerpo else { panic!("se esperaba Cronica") };
        assert_eq!(r.peticion_id, format!("c{i}"), "la respuesta libera el hueco");
    }
    c.orden("lenta").await;
    c.enviar(pedir("c9")).await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba ErrorSesion") };
    assert_eq!((e.codigo.as_str(), e.fatal), ("demasiadas_ordenes", false));
}

#[tokio::test]
async fn vista_y_batalla() {
    let (srv, _) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    let rect = Rectangulo { min: Some(Punto::default()), max: Some(Punto { x: 10, y: 10 }) };
    c.enviar(mc::Cuerpo::Vista(CambiarVista { rectangulo: Some(rect), ..Default::default() })).await;
    let Some(ms::Cuerpo::Foto(f)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(f.ambito.unwrap().tipo, AmbitoTipo::AmbitoVista as i32);

    // Un cliente normal no puede mandar mensajes de servidor de batalla.
    c.enviar(mc::Cuerpo::Batalla(Default::default())).await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!((e.codigo.as_str(), e.fatal), ("rol_no_permitido", false));
    // Y un mensaje vacío es fatal.
    c.enviar_vacio().await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!((e.codigo.as_str(), e.fatal), ("mensaje_invalido", true));
    assert!(c.recibir().await.is_none());
}

#[tokio::test]
async fn la_parada_avisa_y_cierra() {
    let (srv, _) = arrancar(Config::default()).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    let parada = tokio::spawn(srv.detener());
    let Some(ms::Cuerpo::Aviso(a)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(a.codigo, "servidor.reiniciando");
    assert!(c.recibir().await.is_none());
    parada.await.unwrap();
}

#[tokio::test]
async fn rendimiento_con_200_sesiones() {
    let m = servidor::prueba::medir_rendimiento(200, 50).await;
    println!("{m:?} → {:.0} mensajes/s", m.mensajes_por_s());
    assert_eq!(m.mensajes, 200 * 50 * 2);
}

/// `GET /salud` con el `Origin` dado (si lo hay); devuelve la respuesta entera, cabeceras incluidas.
async fn salud(dir: SocketAddr, origen: Option<&str>) -> String {
    let origen = origen.map(|o| format!("Origin: {o}\r\n")).unwrap_or_default();
    let mut tcp = TcpStream::connect(dir).await.unwrap();
    tcp.write_all(format!("GET /salud HTTP/1.1\r\nHost: {dir}\r\n{origen}\r\n").as_bytes()).await.unwrap();
    let mut respuesta = String::new();
    tcp.read_to_string(&mut respuesta).await.unwrap();
    respuesta
}

#[tokio::test]
async fn http_de_un_origen_ajeno_se_rechaza_sin_cors() {
    let (srv, _) = arrancar(Config::default()).await;
    let r = salud(srv.direccion, Some("https://evil.example")).await;
    assert!(r.starts_with("HTTP/1.1 403"), "{r}");
    assert!(r.contains("origen_no_permitido"));
    assert!(!r.to_ascii_lowercase().contains("access-control"), "{r}");
}

#[tokio::test]
async fn http_devuelve_el_origen_permitido_y_sin_origen_no_hay_cors() {
    let (srv, _) = arrancar(Config::default()).await;
    let r = salud(srv.direccion, Some("http://localhost:5174")).await;
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("Access-Control-Allow-Origin: http://localhost:5174\r\n") && r.contains("Vary: Origin\r\n"), "{r}");

    let r = salud(srv.direccion, None).await;
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(!r.to_ascii_lowercase().contains("access-control"), "{r}");
}

#[tokio::test]
async fn los_origenes_extra_de_la_configuracion_valen() {
    let (srv, _) = arrancar(Config { origenes: vec!["juego.example".into()], ..Config::default() }).await;
    assert!(salud(srv.direccion, Some("https://juego.example")).await.starts_with("HTTP/1.1 200"));
    assert!(salud(srv.direccion, Some("https://otro.example")).await.starts_with("HTTP/1.1 403"));
}

#[tokio::test]
async fn el_websocket_exige_origen_permitido() {
    let (srv, _) = arrancar(Config::default()).await;
    let desde = |origen: &str| {
        let mut peticion = format!("ws://{}", srv.direccion).into_client_request().unwrap();
        peticion.headers_mut().insert("Origin", origen.parse().unwrap());
        connect_async(peticion)
    };
    assert!(desde("https://evil.example").await.is_err(), "el handshake desde un origen ajeno no debe abrirse");
    assert!(desde("http://localhost:5174").await.is_ok());
}

fn rect(n: i64) -> Rectangulo {
    Rectangulo { min: Some(Punto::default()), max: Some(Punto { x: n, y: n }) }
}

#[tokio::test]
async fn una_rafaga_de_vistas_se_fusiona_y_llega_la_ultima() {
    let (srv, nucleo) = arrancar(Config { intervalo_vista: Duration::from_millis(200), ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for n in 1..=20 {
        c.enviar(mc::Cuerpo::Vista(CambiarVista { rectangulo: Some(rect(n)), ..Default::default() })).await;
    }
    // La primera pasa al momento y la última, al cumplirse el plazo, sin que el cliente mande nada más.
    for _ in 0..2 {
        let Some(ms::Cuerpo::Foto(f)) = c.esperar().await.cuerpo else { panic!("se esperaba la Foto de VISTA") };
        assert_eq!(f.ambito.unwrap().tipo, AmbitoTipo::AmbitoVista as i32);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let vistas = nucleo.vistas();
    assert!((2..=3).contains(&vistas.len()), "{} vistas llegaron al núcleo", vistas.len());
    assert_eq!(vistas.last(), Some(&rect(20)));
}

#[tokio::test]
async fn dos_vistas_separadas_por_mas_del_intervalo_llegan_las_dos() {
    let (srv, nucleo) = arrancar(Config { intervalo_vista: Duration::from_millis(100), ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    c.enviar(mc::Cuerpo::Vista(CambiarVista { rectangulo: Some(rect(1)), ..Default::default() })).await;
    let Some(ms::Cuerpo::Foto(_)) = c.esperar().await.cuerpo else { panic!() };
    tokio::time::sleep(Duration::from_millis(250)).await;
    c.enviar(mc::Cuerpo::Vista(CambiarVista { rectangulo: Some(rect(2)), ..Default::default() })).await;
    let Some(ms::Cuerpo::Foto(_)) = c.esperar().await.cuerpo else { panic!() };
    assert_eq!(nucleo.vistas(), vec![rect(1), rect(2)]);
}

#[tokio::test]
async fn una_orden_tras_una_rafaga_de_vistas_no_espera_al_intervalo() {
    let (srv, _) = arrancar(Config { intervalo_vista: Duration::from_secs(3), ..Config::default() }).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola("ok:ana", TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    for n in 1..=5 {
        c.enviar(mc::Cuerpo::Vista(CambiarVista { rectangulo: Some(rect(n)), ..Default::default() })).await;
    }
    let t = std::time::Instant::now();
    c.orden("o1").await;
    loop {
        if let Some(ms::Cuerpo::Resultado(r)) = c.esperar().await.cuerpo {
            assert_eq!(r.peticion_id, "o1");
            break;
        }
    }
    assert!(t.elapsed() < Duration::from_secs(1), "la orden esperó {:?}", t.elapsed());
}

/// Un HTTP que contesta siempre con el mismo cuerpo grande y compartido.
struct CuerpoGrande(Arc<Vec<u8>>);

impl Http for CuerpoGrande {
    fn atender(&self, _: PeticionHttp) -> Pin<Box<dyn Future<Output = RespuestaHttp> + Send + '_>> {
        let r = RespuestaHttp { estado: 200, tipo: "application/octet-stream", cuerpo: Arc::clone(&self.0) };
        Box::pin(async move { r })
    }
}

#[tokio::test]
async fn un_cliente_http_que_no_lee_pierde_la_conexion_por_el_tiempo_de_escritura() {
    let grande = Arc::new(vec![0u8; 8 << 20]);
    let reloj = RelojCompartido::nuevo(1_000_000);
    let nucleo = NucleoFalso::arrancar(reloj.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let config = Config { timeout_escritura: Duration::from_millis(200), ..Config::default() };
    let srv = servir_con_http(listener, nucleo.comandos.clone(), AutenticadorDePrueba, Arc::new(CuerpoGrande(grande.clone())), reloj, config).await;
    let mut tcp = TcpStream::connect(srv.direccion).await.unwrap();
    tcp.write_all(b"GET /x HTTP/1.1\r\nHost: x\r\n\r\n").await.unwrap();
    // No lee nada: los búferes del socket se llenan mucho antes de los 8 MiB y el servidor tiene que soltar la conexión (aquí solo la mira, tras pasar el tiempo, hasta ver el cierre).
    tokio::time::sleep(Duration::from_millis(800)).await;
    let mut buf = vec![0u8; 1 << 20];
    let mut leido = 0usize;
    let cierre = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match tcp.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => leido += n,
            }
        }
    })
    .await;
    assert!(cierre.is_ok(), "el servidor tenía que cerrar la conexión del cliente que no lee");
    assert!(leido < grande.len(), "no se pudo entregar el cuerpo entero: {leido} bytes");
    assert_eq!(Arc::strong_count(&grande), 1 + 1, "el servidor soltó su referencia al cuerpo (solo quedan la prueba y el Http)");
}

async fn sesion_con_cola(config: Config) -> (Servidor, ClientePrueba, tokio::sync::mpsc::Receiver<servidor::ComandoSesion>, tokio::sync::mpsc::Sender<servidor::Difusion>) {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let srv = servir(listener, tx, AutenticadorDePrueba, RelojCompartido::nuevo(0), config).await;
    let mut c = ClientePrueba::conectar(srv.direccion).await;
    c.enviar(mc::Cuerpo::Hola(hola("ok:ana", TipoCliente::ClienteUnity))).await;
    let Some(servidor::ComandoSesion::Conecta { respuesta, difusion, .. }) = rx.recv().await else { panic!() };
    respuesta.send(Ok(Default::default())).unwrap();
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Bienvenida(_))));
    (srv, c, rx, difusion)
}

#[tokio::test]
async fn srv_01_si_el_emisor_pierde_la_cronica_el_hueco_sigue_ocupado() {
    let cfg = Config { max_ordenes_pendientes: 1, capacidad_difusion: 1, ..Config::default() };
    let (srv, mut c, mut rx, tx) = sesion_con_cola(cfg).await;
    c.enviar(mc::Cuerpo::PedirCronica(contrato::v1::PedirCronica { peticion_id: "c".into(), ..Default::default() })).await;
    assert!(matches!(rx.recv().await, Some(servidor::ComandoSesion::Cronica { .. })));
    // Simular el intento de entrega de la página mientras el canal está lleno.
    let reserva = tx.reserve().await.unwrap();
    assert!(matches!(tx.try_send(servidor::Difusion::Cronica(Default::default())), Err(tokio::sync::mpsc::error::TrySendError::Full(_))));
    drop(reserva);
    for id in ["primera", "segunda"] {
        c.ping(1).await;
        assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(_))));
        c.orden(id).await;
        assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Error(e)) if !e.fatal && e.codigo == "demasiadas_ordenes"));
    }
    // Control causal: solo entregar la página pendiente libera el cupo.
    tx.send(servidor::Difusion::Cronica(contrato::v1::Cronica { peticion_id: "c".into(), ..Default::default() })).await.unwrap();
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Cronica(_))));
    c.orden("tercera").await;
    let recibida = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap();
    assert!(matches!(recibida, Some(servidor::ComandoSesion::Orden { orden, .. }) if orden.peticion_id == "tercera"));
    drop(rx);
    srv.detener().await;
}

#[tokio::test]
async fn srv_03_la_cola_llena_del_nucleo_no_debe_bloquear_el_ping() {
    let (srv, mut c, rx, _tx) = sesion_con_cola(Config { timeout_hola: Duration::from_millis(250), ..Config::default() }).await;
    c.orden("primera").await;
    c.orden("segunda").await;
    c.ping(77).await;
    let respuesta = tokio::time::timeout(Duration::from_secs(1), c.recibir()).await;
    assert_eq!(rx.len(), 1);
    drop(rx);
    srv.detener().await;
    assert!(respuesta.is_ok(), "sin respuesta al ping ni cierre durante un segundo");
}

#[tokio::test]
async fn srv_04_el_relevo_no_adelanta_la_desconexion_aunque_la_bienvenida_tarde() {
    use servidor::ComandoSesion;
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let cfg = Config { timeout_hola: Duration::from_secs(12), ..Config::default() };
    let srv = servir(listener, tx, AutenticadorDePrueba, RelojCompartido::nuevo(0), cfg).await;
    let mut primera = ClientePrueba::conectar(srv.direccion).await;
    let saludo = || mc::Cuerpo::Hola(hola("ok:ana", TipoCliente::ClienteUnity));
    primera.enviar(saludo()).await;
    let Some(ComandoSesion::Conecta { sesion: id, respuesta, difusion, .. }) = rx.recv().await else { panic!() };
    let mut segunda = ClientePrueba::conectar(srv.direccion).await;
    segunda.enviar(saludo()).await;
    // Sin resolver la primera bienvenida, la baja tiene que preceder al segundo saludo.
    let siguiente = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap();
    let Some(ComandoSesion::Desconecta { sesion, fin: servidor::FinDeSesion::Reemplazada(nueva) }) = siguiente else { panic!("faltó la baja") };
    assert_eq!(sesion, id);
    assert!(matches!(tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap(), Some(ComandoSesion::Conecta { sesion, .. }) if sesion == nueva));
    drop(respuesta);
    drop(difusion);
    drop(rx);
    drop(primera);
    drop(segunda);
    srv.detener().await;
}

#[tokio::test]
async fn srv_01_sin_respuesta_de_cronica_se_cierra_la_sesion() {
    let cfg = Config { timeout_escritura: Duration::from_millis(300), ..Config::default() };
    let (srv, mut c, mut rx, _tx) = sesion_con_cola(cfg).await;
    c.enviar(mc::Cuerpo::PedirCronica(contrato::v1::PedirCronica { peticion_id: "c".into(), ..Default::default() })).await;
    assert!(matches!(rx.recv().await, Some(servidor::ComandoSesion::Cronica { .. })));
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Error(e)) if e.fatal));
    assert!(c.recibir().await.is_none());
    drop(rx);
    srv.detener().await;
}

#[tokio::test]
async fn srv_08_un_texto_libre_no_es_una_referencia_al_heroe() {
    let cfg = Config::default();
    cfg.nombres.poner(42, "Dora");
    let (srv, mut c, rx, tx) = sesion_con_cola(cfg).await;
    let aviso = contrato::v1::Aviso { mensaje: "Texto de ejemplo heroe-42.".into(), ..Default::default() };
    tx.send(servidor::Difusion::Aviso(aviso)).await.unwrap();
    let m = c.esperar().await;
    assert!(matches!(m.cuerpo, Some(ms::Cuerpo::Aviso(_))));
    drop(rx);
    srv.detener().await;
    assert!(m.nombres_heroes.is_empty(), "{:?}", m.nombres_heroes);
}

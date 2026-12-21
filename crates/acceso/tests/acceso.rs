//! El servicio de acceso (7B) por el puerto real: HTTP para el alta y el login, el WebSocket del contrato 05 con el token, y lo que sobrevive a un reinicio.

use std::{net::SocketAddr, time::Duration};

use acceso::{ahora_ms, Acceso, Config, Coste, ErrorAdmin, ErrorLogin, ErrorRegistro};
use contrato::v1::{mensaje_de_cliente as mc, mensaje_de_servidor as ms, TipoCliente};
use serde_json::{json, Value};
use servidor::{
    prueba::{hola, ClientePrueba, NucleoFalso},
    servir_con_http, Autenticador, ErrorAcceso, RelojCompartido, RolTecnico, Servidor,
};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn config() -> Config {
    Config {
        codigo_registro: Some("humanos".into()),
        codigo_registro_bots: Some("bots".into()),
        codigo_registro_servidores: Some("servidores".into()),
        coste: Coste::PRUEBAS,
        ..Config::default()
    }
}

async fn arrancar(acceso: Acceso) -> (Servidor, NucleoFalso) {
    let reloj = RelojCompartido::nuevo(0);
    let nucleo = NucleoFalso::arrancar(reloj.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let srv = servir_con_http(listener, nucleo.comandos.clone(), acceso.clone(), Arc::new(acceso), reloj, Default::default()).await;
    (srv, nucleo)
}

/// Una petición HTTP/1.1 a mano; devuelve el estado y el cuerpo.
async fn http(dir: SocketAddr, metodo: &str, ruta: &str, cabeceras: &[(&str, &str)], cuerpo: &str) -> (u16, String) {
    let mut tcp = tokio::net::TcpStream::connect(dir).await.unwrap();
    let mut p = format!("{metodo} {ruta} HTTP/1.1\r\nHost: prueba\r\nContent-Length: {}\r\n", cuerpo.len());
    for (k, v) in cabeceras {
        p.push_str(&format!("{k}: {v}\r\n"));
    }
    p.push_str("\r\n");
    p.push_str(cuerpo);
    tcp.write_all(p.as_bytes()).await.unwrap();
    let mut r = String::new();
    tcp.read_to_string(&mut r).await.unwrap();
    let (cabecera, cuerpo) = r.split_once("\r\n\r\n").expect("respuesta con cabecera");
    let estado = cabecera.split(' ').nth(1).unwrap().parse().unwrap();
    (estado, cuerpo.to_owned())
}

async fn post(dir: SocketAddr, ruta: &str, v: Value) -> (u16, Value) {
    let (e, c) = http(dir, "POST", ruta, &[("Content-Type", "application/json")], &v.to_string()).await;
    (e, serde_json::from_str(&c).unwrap_or(Value::Null))
}

async fn registrar_y_entrar(dir: SocketAddr, nick: &str, codigo: &str) -> Value {
    let (e, r) = post(dir, "/v1/registro", json!({ "nick": nick, "clave": "una clave larga", "codigo": codigo })).await;
    assert_eq!(e, 201, "{r}");
    let (e, s) = post(dir, "/v1/sesiones", json!({ "nick": nick, "clave": "una clave larga" })).await;
    assert_eq!(e, 200, "{s}");
    s
}

/// Abre una sesión del contrato 05 y devuelve el código de error de sesión, si lo hubo.
async fn abrir(dir: SocketAddr, token: &str, tipo: TipoCliente) -> Result<(), String> {
    let mut c = ClientePrueba::conectar(dir).await;
    c.enviar(mc::Cuerpo::Hola(hola(token, tipo))).await;
    let r = match c.esperar().await.cuerpo {
        Some(ms::Cuerpo::Bienvenida(_)) => Ok(()),
        Some(ms::Cuerpo::Error(e)) => Err(e.codigo),
        o => panic!("llegó {o:?}"),
    };
    c.cerrar().await;
    r
}

#[tokio::test]
async fn alta_login_y_sesion_por_el_mismo_puerto() {
    let acceso = Acceso::en_memoria(config());
    let codigo_admin = acceso.codigo_admin().expect("sin administradores hay código");
    let (srv, _n) = arrancar(acceso).await;
    let dir = srv.direccion;
    assert_eq!(http(dir, "GET", "/salud", &[], "").await, (200, "ok".into()));
    assert_eq!(http(dir, "OPTIONS", "/v1/registro", &[], "").await.0, 204);

    // Un bot: rol de jugador, solo `CLIENTE_BOT`.
    let s = registrar_y_entrar(dir, "  Bot-001 ", "bots").await;
    assert_eq!((s["nick"].as_str(), s["bot"].as_bool(), s["cuenta_id"].as_str()), (Some("bot-001"), Some(true), Some("u-1")));
    let token = s["token"].as_str().unwrap();
    assert_eq!(token.len(), 64);
    abrir(dir, token, TipoCliente::ClienteBot).await.unwrap();
    assert_eq!(abrir(dir, token, TipoCliente::ClienteAdminWeb).await, Err("rol_no_permitido".into()));
    assert_eq!(abrir(dir, token, TipoCliente::ClienteUnity).await, Err("rol_no_permitido".into()));
    assert_eq!(abrir(dir, "no-es-un-token", TipoCliente::ClienteBot).await, Err("token_invalido".into()));

    // Un humano con el código de invitación, y el administrador global (con el código de un solo uso).
    let h = registrar_y_entrar(dir, "ana", "humanos").await;
    assert_eq!(h["bot"], json!(false));
    abrir(dir, h["token"].as_str().unwrap(), TipoCliente::ClienteUnity).await.unwrap();
    assert_eq!(abrir(dir, h["token"].as_str().unwrap(), TipoCliente::ClienteBot).await, Err("rol_no_permitido".into()));
    let a = registrar_y_entrar(dir, "VÍCTOR", &codigo_admin).await;
    abrir(dir, a["token"].as_str().unwrap(), TipoCliente::ClienteAdminWeb).await.unwrap();

    // La sesión actual por cabecera.
    let (e, c) = http(dir, "GET", "/v1/sesiones/actual", &[("Authorization", &format!("sesion {token}"))], "").await;
    assert_eq!(e, 200);
    assert_eq!(serde_json::from_str::<Value>(&c).unwrap()["cuenta_id"], json!("u-1"));
    assert_eq!(http(dir, "GET", "/v1/sesiones/actual", &[("Authorization", "sesion nada")], "").await.0, 401);

    // Los errores del alta y del login.
    let mal = |nick: &str, clave: &str, codigo: &str| json!({ "nick": nick, "clave": clave, "codigo": codigo });
    assert_eq!(post(dir, "/v1/registro", mal("ana", "otra clave larga", "humanos")).await.0, 409);
    assert_eq!(post(dir, "/v1/registro", mal("luis", "otra clave larga", "otro")).await.0, 403);
    assert_eq!(post(dir, "/v1/registro", mal("luis", "corta", "humanos")).await.0, 400);
    assert_eq!(post(dir, "/v1/registro", mal("l", "otra clave larga", "humanos")).await.0, 400);
    assert_eq!(post(dir, "/v1/registro", mal("l uis", "otra clave larga", "humanos")).await.0, 400);
    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "luis" })).await.0, 400);
    assert_eq!(http(dir, "POST", "/v1/registro", &[], "no es json").await.0, 400);
    let (e, r) = post(dir, "/v1/sesiones", json!({ "nick": "ana", "clave": "no es la clave" })).await;
    assert_eq!((e, r["error"].as_str()), (401, Some("credenciales_invalidas")));
    assert_eq!(post(dir, "/v1/sesiones", json!({ "nick": "nadie", "clave": "una clave larga" })).await.0, 401);
    assert_eq!(http(dir, "GET", "/v1/registro", &[], "").await.0, 405);
    assert_eq!(http(dir, "PUT", "/v1/sesiones/actual", &[], "").await.0, 405);
    assert_eq!(http(dir, "GET", "/v1/otra", &[], "").await.0, 404);
    srv.detener().await;
}

#[tokio::test]
async fn sin_codigo_de_bots_no_hay_bots_y_sin_codigo_humano_el_registro_esta_abierto() {
    let a = Acceso::en_memoria(Config { coste: Coste::PRUEBAS, ..Config::default() });
    let c = a.registrar("cualquiera", "una clave larga", Some("bots")).await.unwrap();
    assert!(!c.bot);
    assert!(!a.registrar("otro", "una clave larga", None).await.unwrap().bot);
    let a = Acceso::en_memoria(Config { codigo_registro: Some("x".into()), coste: Coste::PRUEBAS, ..Config::default() });
    assert_eq!(a.registrar("otro", "una clave larga", None).await.unwrap_err(), ErrorRegistro::CodigoIncorrecto);
}

#[tokio::test]
async fn el_token_caduca_y_cada_login_da_uno_nuevo() {
    let a = Acceso::en_memoria(config());
    a.registrar("bot-1", "una clave larga", Some("bots")).await.unwrap();
    let dura = a.config().duracion_sesion_ms;
    assert_eq!(dura, 43_200_000, "ACCESO.duracionSesionMs de Proyecciones §2.1");
    let s1 = a.entrar_en("bot-1", "una clave larga", 1_000).await.unwrap();
    let s2 = a.entrar_en("BOT-1", "una clave larga", 2_000).await.unwrap();
    assert_ne!(s1.token, s2.token);
    assert_eq!(s1.expira_ms, 1_000 + dura);
    let i = a.identidad(&s1.token, 1_000 + dura - 1).unwrap();
    assert_eq!((i.cliente_id.as_str(), i.roles.as_slice(), i.rol), ("u-1", &[TipoCliente::ClienteBot][..], RolTecnico::Jugador));
    assert_eq!(a.identidad(&s1.token, 1_000 + dura).unwrap_err(), ErrorAcceso::Invalido);
    assert!(a.identidad(&s2.token, 1_000 + dura).is_ok());
    assert_eq!(a.entrar_en("bot-1", "otra", 0).await.unwrap_err(), ErrorLogin::Credenciales);
}

#[tokio::test]
async fn cuentas_y_tokens_sobreviven_a_un_reinicio() {
    let dir = tempfile::tempdir().unwrap();
    let token = {
        let a = Acceso::abrir(dir.path(), config()).unwrap();
        a.registrar("bot-1", "una clave larga", Some("bots")).await.unwrap();
        a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
        // Uno caducado (se descarta al abrir) y uno vigente.
        a.entrar_en("ana", "una clave larga", 0).await.unwrap();
        a.entrar("bot-1", "una clave larga").await.unwrap().token
    };
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    assert_eq!(a.cuentas(), 2);
    let i = a.autenticar(&token).await.unwrap();
    assert_eq!(i.cliente_id, "u-1");
    let sesiones = std::fs::read_to_string(dir.path().join("sesiones.jsonl")).unwrap();
    assert_eq!(sesiones.lines().count(), 1, "la caducada se quitó al abrir");
    assert!(!sesiones.contains(&token), "solo se guarda el hash del token");
    assert_eq!(a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap_err(), ErrorRegistro::NickRepetido);
    // El id sigue la numeración y la clave se comprueba contra el hash guardado.
    assert_eq!(a.registrar("luis", "una clave larga", Some("humanos")).await.unwrap().id, "u-3");
    assert!(a.entrar("ana", "una clave larga").await.is_ok());

    // Una última línea cortada (el proceso murió escribiendo) no impide abrir.
    drop(a);
    let mut f = std::fs::OpenOptions::new().append(true).open(dir.path().join("cuentas.jsonl")).unwrap();
    std::io::Write::write_all(&mut f, b"{\"id\":\"u-4\",\"ni").unwrap();
    drop(f);
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    assert_eq!(a.cuentas(), 3);
    assert_eq!(a.registrar("eva", "una clave larga", Some("humanos")).await.unwrap().id, "u-4");
    drop(a);
    assert_eq!(Acceso::abrir(dir.path(), config()).unwrap().cuentas(), 4, "la línea nueva no se pegó a la cortada");
}

#[tokio::test]
async fn el_codigo_de_administrador_hace_admin_una_sola_vez() {
    let a = Acceso::en_memoria(config());
    let codigo = a.codigo_admin().unwrap();
    assert_eq!(codigo.len(), 19, "{codigo}");
    // El de bots manda: un bot nunca es administrador y no gasta el código.
    assert!(!a.registrar("bot-1", "una clave larga", Some("bots")).await.unwrap().admin);
    assert_eq!(a.codigo_admin(), Some(codigo.clone()));
    // Dos altas a la vez con el código: solo una es administradora; la otra no cumple el código de invitación.
    let (x, y) = tokio::join!(a.registrar("ana", "una clave larga", Some(&codigo)), a.registrar("luis", "una clave larga", Some(&codigo)));
    assert_eq!([&x, &y].iter().filter(|r| r.as_ref().is_ok_and(|c| c.admin)).count(), 1, "{x:?} {y:?}");
    assert!([&x, &y].iter().any(|r| matches!(r, Err(ErrorRegistro::CodigoIncorrecto))), "{x:?} {y:?}");
    assert_eq!(a.codigo_admin(), None);
    assert_eq!(a.registrar("eva", "una clave larga", Some(&codigo)).await.unwrap_err(), ErrorRegistro::CodigoIncorrecto);
    assert!(!a.registrar("eva", "una clave larga", Some("humanos")).await.unwrap().admin);
    let admin = a.administradores();
    assert_eq!(admin.len(), 1);
    let token = a.entrar(&admin[0], "una clave larga").await.unwrap().token;
    assert!(a.administrador(&token, ahora_ms()).is_some());
}

#[tokio::test]
async fn la_marca_de_administrador_se_da_se_quita_y_sobrevive_a_un_reinicio() {
    let dir = tempfile::tempdir().unwrap();
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    let codigo = a.codigo_admin().unwrap();
    a.registrar("ana", "una clave larga", Some(&codigo)).await.unwrap();
    a.registrar("luis", "una clave larga", Some("humanos")).await.unwrap();
    a.registrar("bot-1", "una clave larga", Some("bots")).await.unwrap();
    assert_eq!(a.fijar_admin("nadie", true).unwrap_err(), ErrorAdmin::NoExiste);
    assert_eq!(a.fijar_admin("bot-1", true).unwrap_err(), ErrorAdmin::EsBot);
    assert_eq!(a.fijar_admin("ANA", false).unwrap_err(), ErrorAdmin::UltimoAdministrador);
    assert!(a.fijar_admin("ana", true).unwrap().admin);
    let lineas = || std::fs::read_to_string(dir.path().join("cuentas.jsonl")).unwrap().lines().count();
    assert_eq!(lineas(), 3, "sin cambios no se escribe");
    assert!(a.fijar_admin(" Luis ", true).unwrap().admin);
    assert!(!a.fijar_admin("ana", false).unwrap().admin);
    assert_eq!((lineas(), a.administradores(), a.cuentas()), (5, vec!["luis".to_owned()], 3));
    drop(a);

    // Con un administrador, el reinicio no genera código; la última línea de cada cuenta manda y la numeración sigue.
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    assert_eq!((a.codigo_admin(), a.administradores(), a.cuentas()), (None, vec!["luis".to_owned()], 3));
    assert_eq!(a.registrar("eva", "una clave larga", Some("humanos")).await.unwrap().id, "u-4");
    let token = a.entrar("luis", "una clave larga").await.unwrap().token;
    assert_eq!(a.identidad(&token, ahora_ms()).unwrap().rol, RolTecnico::AdministradorGlobal);
    let token = a.entrar("ana", "una clave larga").await.unwrap().token;
    assert_eq!(a.identidad(&token, ahora_ms()).unwrap().rol, RolTecnico::Jugador);

    // Una carpeta sin ningún administrador genera otro código.
    let vacia = tempfile::tempdir().unwrap();
    let b = Acceso::abrir(vacia.path(), config()).unwrap();
    b.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
    drop(b);
    assert!(Acceso::abrir(vacia.path(), config()).unwrap().codigo_admin().is_some());
}

#[tokio::test]
async fn con_un_solo_turno_de_argon_el_segundo_login_a_la_vez_recibe_ocupado_y_el_turno_se_suelta() {
    // Un hash que dure bastante más que la resolución del reloj de Windows (~15 ms): con el perfil `suite` (opt-level 1) uno de 8 MiB acababa antes de que venciera
    // la espera y el segundo login cogía el turno. Con espera cero, quien no lo tiene libre al pedirlo recibe `Ocupado`.
    let caro = Coste { memoria_kib: 65_536, pasadas: 3 };
    let a = Acceso::en_memoria(Config { coste: caro, argon_a_la_vez: 1, argon_espera: Duration::ZERO, ..Config::default() });
    a.registrar("ana", "una clave larga", None).await.unwrap();
    let (x, y) = tokio::join!(a.entrar("ana", "una clave larga"), a.entrar("ana", "una clave larga"));
    assert!(x.is_ok(), "{x:?}");
    assert_eq!(y.unwrap_err(), ErrorLogin::Ocupado);
    // El permiso se soltó: un tercero entra, y el alta también pasa por el mismo tope.
    assert!(a.entrar("ana", "una clave larga").await.is_ok());
    let (r, l) = tokio::join!(a.registrar("luis", "una clave larga", None), a.entrar("ana", "una clave larga"));
    assert_eq!((r.is_ok(), l.unwrap_err()), (true, ErrorLogin::Ocupado));
    // Lo que se rechaza solo no gasta turno: un nick que no existe o repetido contesta aunque el turno esté tomado.
    let (_, inexistente, repetido) = tokio::join!(a.entrar("ana", "una clave larga"), a.entrar("nadie", "una clave larga"), a.registrar("ana", "una clave larga", None));
    assert_eq!((inexistente.unwrap_err(), repetido.unwrap_err()), (ErrorLogin::Credenciales, ErrorRegistro::NickRepetido));
}

#[tokio::test]
async fn cerrar_sesion_anula_solo_ese_token_y_sobrevive_a_un_reinicio() {
    let dir = tempfile::tempdir().unwrap();
    let (cerrado, otro) = {
        let a = Acceso::abrir(dir.path(), config()).unwrap();
        a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
        let cerrado = a.entrar("ana", "una clave larga").await.unwrap().token;
        let otro = a.entrar("ana", "una clave larga").await.unwrap().token;
        assert_eq!(a.cerrar_sesion(&cerrado), Ok(true));
        assert_eq!(a.identidad(&cerrado, ahora_ms()).unwrap_err(), ErrorAcceso::Invalido);
        assert_eq!(a.cerrar_sesion(&cerrado), Ok(false), "ya no hay sesión");
        assert_eq!(a.cerrar_sesion("no-es-un-token"), Ok(false));
        assert!(a.identidad(&otro, ahora_ms()).is_ok());
        (cerrado, otro)
    };
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    assert_eq!(a.identidad(&cerrado, ahora_ms()).unwrap_err(), ErrorAcceso::Invalido, "no resucita al reabrir");
    assert!(a.identidad(&otro, ahora_ms()).is_ok());
    assert_eq!(std::fs::read_to_string(dir.path().join("sesiones.jsonl")).unwrap().lines().count(), 1, "la anulada se quitó al abrir");
}

#[tokio::test]
async fn delete_sesiones_actual_anula_el_token_por_http() {
    let (srv, _n) = arrancar(Acceso::en_memoria(config())).await;
    let dir = srv.direccion;
    let s = registrar_y_entrar(dir, "bot-1", "bots").await;
    let otro = post(dir, "/v1/sesiones", json!({ "nick": "bot-1", "clave": "una clave larga" })).await.1;
    let (token, otro) = (s["token"].as_str().unwrap(), otro["token"].as_str().unwrap());
    let auth = |t: &str| format!("sesion {t}");
    assert_eq!(http(dir, "DELETE", "/v1/sesiones/actual", &[], "").await.0, 401);
    assert_eq!(http(dir, "DELETE", "/v1/sesiones/actual", &[("Authorization", "sesion nada")], "").await.0, 401);
    assert_eq!(http(dir, "DELETE", "/v1/sesiones/actual", &[("Authorization", &auth(token))], "").await, (204, String::new()));
    assert_eq!(http(dir, "GET", "/v1/sesiones/actual", &[("Authorization", &auth(token))], "").await.0, 401);
    assert_eq!(http(dir, "DELETE", "/v1/sesiones/actual", &[("Authorization", &auth(token))], "").await.0, 401);
    assert_eq!(abrir(dir, token, TipoCliente::ClienteBot).await, Err("token_invalido".into()));
    assert_eq!(http(dir, "GET", "/v1/sesiones/actual", &[("Authorization", &auth(otro))], "").await.0, 200);
    abrir(dir, otro, TipoCliente::ClienteBot).await.unwrap();
    srv.detener().await;
}

#[tokio::test]
async fn la_cuenta_de_servidor_de_batalla_solo_abre_esa_sesion_nunca_es_admin_y_sobrevive_a_un_reinicio() {
    let dir = tempfile::tempdir().unwrap();
    {
        let acceso = Acceso::abrir(dir.path(), config()).unwrap();
        let (srv, _n) = arrancar(acceso.clone()).await;
        let d = srv.direccion;
        // Con el código de servidores, la cuenta es de servidor de batalla: entra con nick y clave como cualquiera y su token solo abre `CLIENTE_SERVIDOR_BATALLA`.
        let s = registrar_y_entrar(d, "lanzador-1", "servidores").await;
        assert_eq!((s["servidor"].as_bool(), s["bot"].as_bool(), s["admin"].as_bool()), (Some(true), Some(false), Some(false)));
        let token = s["token"].as_str().unwrap();
        abrir(d, token, TipoCliente::ClienteServidorBatalla).await.unwrap();
        for otro in [TipoCliente::ClienteUnity, TipoCliente::ClienteBot, TipoCliente::ClienteAdminWeb] {
            assert_eq!(abrir(d, token, otro).await, Err("rol_no_permitido".into()), "{otro:?}");
        }
        let i = acceso.identidad(token, ahora_ms()).unwrap();
        assert_eq!((i.cliente_id.as_str(), i.roles.as_slice(), i.rol), ("u-1", &[TipoCliente::ClienteServidorBatalla][..], RolTecnico::Jugador));
        let (e, c) = http(d, "GET", "/v1/sesiones/actual", &[("Authorization", &format!("sesion {token}"))], "").await;
        assert_eq!((e, serde_json::from_str::<Value>(&c).unwrap()["servidor"].as_bool()), (200, Some(true)));
        // Una humana sigue sin poder abrir la sesión de un servidor de batalla.
        let h = registrar_y_entrar(d, "ana", "humanos").await;
        assert_eq!(h["servidor"], json!(false));
        assert_eq!(abrir(d, h["token"].as_str().unwrap(), TipoCliente::ClienteServidorBatalla).await, Err("rol_no_permitido".into()));
        // Nunca es administrador, ni con la marca ni con el código de un solo uso.
        assert_eq!(acceso.fijar_admin("lanzador-1", true).unwrap_err(), ErrorAdmin::EsServidor);
        assert!(acceso.administrador(token, ahora_ms()).is_none());
        assert_eq!((acceso.servidores(), acceso.bots(), acceso.cuentas()), (1, 0, 2));
        srv.detener().await;
    }
    // La marca va en `cuentas.jsonl`.
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    assert!(a.cuenta("u-1").unwrap().servidor && !a.cuenta("u-2").unwrap().servidor);
    let s = a.entrar("lanzador-1", "una clave larga").await.unwrap();
    assert_eq!(a.identidad(&s.token, ahora_ms()).unwrap().roles, vec![TipoCliente::ClienteServidorBatalla]);
    let lineas = std::fs::read_to_string(dir.path().join("cuentas.jsonl")).unwrap();
    assert!(lineas.lines().nth(1).is_some_and(|l| !l.contains("servidor")), "una cuenta que no es de servidor no lleva el campo");
}

#[tokio::test]
async fn sin_codigo_de_servidores_no_hay_cuentas_de_servidor_de_batalla() {
    let a = Acceso::en_memoria(Config { coste: Coste::PRUEBAS, ..Config::default() });
    let c = a.registrar("lanzador", "una clave larga", Some("servidores")).await.unwrap();
    assert!(!c.servidor && !c.bot);
    let s = a.entrar("lanzador", "una clave larga").await.unwrap();
    assert_eq!(a.identidad(&s.token, ahora_ms()).unwrap().roles, vec![TipoCliente::ClienteUnity]);
    // Con los dos códigos iguales manda el de bots.
    let a = Acceso::en_memoria(Config { codigo_registro_bots: Some("x".into()), codigo_registro_servidores: Some("x".into()), coste: Coste::PRUEBAS, ..Config::default() });
    let c = a.registrar("quien", "una clave larga", Some("x")).await.unwrap();
    assert!(c.bot && !c.servidor);
}

/// Revisión del 2026-11-29 (hallazgo 14): tras cinco claves malas seguidas para un nick desde una IP, las siguientes se frenan un minuto sin probar la
/// clave (ni la buena); desde otra IP no, y pasado el minuto vuelve a entrar.
#[tokio::test]
async fn las_claves_malas_seguidas_frenan_el_login_un_minuto() {
    let a = Acceso::en_memoria(Config { coste: Coste::PRUEBAS, ..Config::default() });
    a.registrar("ana", "una clave larga", None).await.unwrap();
    let (ip, otra) = (Some("10.0.0.1".parse().unwrap()), Some("10.0.0.2".parse().unwrap()));
    let t = 1_000_000;
    for _ in 0..acceso::FALLOS_ANTES_DEL_FRENO {
        assert!(matches!(a.entrar_desde(ip, "ana", "mala mala mala", t).await, Err(ErrorLogin::Credenciales)));
    }
    assert!(matches!(a.entrar_desde(ip, "ana", "una clave larga", t).await, Err(ErrorLogin::Frenado)), "frenado aunque acierte");
    assert!(a.entrar_desde(otra, "ana", "una clave larga", t).await.is_ok(), "otra IP no");
    assert!(a.entrar_desde(ip, "ana", "una clave larga", t + acceso::FRENO_MS).await.is_ok(), "pasado el minuto entra");
    assert!(matches!(a.entrar_desde(ip, "ana", "mala mala mala", t + acceso::FRENO_MS).await, Err(ErrorLogin::Credenciales)), "acertar borra la racha");
}

#[cfg(any(windows, target_os = "linux"))]
mod comun;

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn acc_01_un_archivo_ilegible_no_se_confunde_con_un_primer_arranque() {
    use std::fs;
    for archivo in ["sesiones.jsonl", "cuentas.jsonl"] {
        let dir = tempfile::tempdir().unwrap();
        let a = Acceso::abrir(dir.path(), config()).unwrap();
        a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
        let token = a.entrar("ana", "una clave larga").await.unwrap().token;
        drop(a);
        let cuentas = dir.path().join("cuentas.jsonl");
        let sesiones = dir.path().join("sesiones.jsonl");
        let antes = (fs::read(&cuentas).unwrap(), fs::read(&sesiones).unwrap());
        let ruta = dir.path().join(archivo);
        let liberar = comun::impedir_lectura(&ruta);
        let fallo = Acceso::abrir(dir.path(), config()).err();
        liberar();
        assert!(fs::read(cuentas).unwrap() == antes.0);
        assert!(fs::read(sesiones).unwrap() == antes.1);
        assert!(fallo.expect("lectura denegada").to_string().contains(archivo));
        let recuperado = Acceso::abrir(dir.path(), config()).unwrap();
        assert!(recuperado.sesion(&token, ahora_ms()).is_some());
    }
}

#[test]
fn acc_01_una_linea_completa_invalida_detiene_la_compactacion() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("sesiones.jsonl");
    let datos = b"{invalido}\n";
    std::fs::write(&f, datos).unwrap();
    assert!(matches!(Acceso::abrir(dir.path(), config()), Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
    assert_eq!(std::fs::read(f).unwrap(), datos);
}

#[test]
fn acc_01_validar_ambos_antes_de_recortar_una_cola() {
    for (uno, otro) in [("cuentas", "sesiones"), ("sesiones", "cuentas")] {
        let dir = tempfile::tempdir().unwrap();
        let cola = dir.path().join(format!("{uno}.jsonl"));
        let invalido = dir.path().join(format!("{otro}.jsonl"));
        std::fs::write(&cola, b"{corte").unwrap();
        std::fs::write(&invalido, b"{invalido}\n").unwrap();
        assert!(Acceso::abrir(dir.path(), config()).is_err());
        assert_eq!(std::fs::read(cola).unwrap(), b"{corte");
        assert_eq!(std::fs::read(invalido).unwrap(), b"{invalido}\n");
    }
}

#[tokio::test]
async fn acc_01_sesiones_sin_cuentas_no_son_un_alta_nueva() {
    let dir = tempfile::tempdir().unwrap();
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
    let token = a.entrar("ana", "una clave larga").await.unwrap().token;
    drop(a);
    let cuentas = dir.path().join("cuentas.jsonl");
    let sesiones = dir.path().join("sesiones.jsonl");
    let original = std::fs::read(&cuentas).unwrap();
    let antes = std::fs::read(&sesiones).unwrap();
    std::fs::remove_file(&cuentas).unwrap();
    let fallo = Acceso::abrir(dir.path(), config()).err().expect("faltan cuentas");
    assert!(fallo.to_string().contains("cuentas.jsonl"));
    assert!(!cuentas.exists());
    assert!(std::fs::read(sesiones).unwrap() == antes);
    std::fs::write(&cuentas, b"").unwrap();
    assert!(Acceso::abrir(dir.path(), config()).is_err());
    assert!(std::fs::read(dir.path().join("sesiones.jsonl")).unwrap() == antes);
    std::fs::write(&cuentas, original).unwrap();
    assert!(Acceso::abrir(dir.path(), config()).unwrap().sesion(&token, ahora_ms()).is_some());
}

#[tokio::test]
async fn acc_04_una_racha_vencida_empieza_de_nuevo() {
    let a = Acceso::en_memoria(config());
    a.registrar("ana", "una clave larga", Some("humanos")).await.unwrap();
    let t = 1_000_000;
    for _ in 0..acceso::FALLOS_ANTES_DEL_FRENO {
        assert!(matches!(a.entrar_desde(None, "ana", "mala mala mala", t).await, Err(ErrorLogin::Credenciales)));
    }
    let t = t + acceso::FRENO_MS;
    for _ in 0..acceso::FALLOS_ANTES_DEL_FRENO {
        assert!(matches!(a.entrar_desde(None, "ana", "mala mala mala", t).await, Err(ErrorLogin::Credenciales)));
    }
    assert!(matches!(a.entrar_desde(None, "ana", "mala mala mala", t).await, Err(ErrorLogin::Frenado)));
}

#[tokio::test]
async fn acc_06_un_registro_danado_no_cuenta_como_clave_mala() {
    let dir = tempfile::tempdir().unwrap();
    let fila = json!({"id":"u-1","nick":"ana","clave":"registro incompleto","bot":false,"creada_ms":1});
    std::fs::write(dir.path().join("cuentas.jsonl"), format!("{fila}\n")).unwrap();
    let a = Acceso::abrir(dir.path(), config()).unwrap();
    for _ in 0..=acceso::FALLOS_ANTES_DEL_FRENO {
        assert_eq!(a.entrar_desde(None, "ana", "una clave larga", 0).await.unwrap_err(), ErrorLogin::Interno);
    }
}

#[tokio::test]
async fn acc_07_cerrar_un_token_corta_sus_conexiones_y_no_las_de_otro() {
    let a = Acceso::en_memoria(config());
    let (srv, n) = arrancar(a.clone()).await;
    let token = registrar_y_entrar(srv.direccion, "ana", "humanos").await["token"].as_str().unwrap().to_owned();
    let (_, otra) = post(srv.direccion, "/v1/sesiones", json!({ "nick": "ana", "clave": "una clave larga" })).await;
    let (mut c, _) = ClientePrueba::entrar(srv.direccion, hola(&token, TipoCliente::ClienteUnity)).await;
    c.esperar().await;
    assert!(a.cerrar_sesion(otra["token"].as_str().unwrap()).unwrap());
    c.ping(77).await;
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(p)) if p.cliente_envio_ms == 77));
    assert!(a.cerrar_sesion(&token).unwrap());
    assert!(matches!(c.esperar().await.cuerpo, Some(ms::Cuerpo::Error(e)) if e.codigo == "token_invalido" && e.fatal));
    c.orden("tras-cierre").await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(n.ordenes_recibidas(), 0);
    srv.detener().await;
}

fn ms(mut t: Vec<Duration>) -> String {
    t.sort();
    let p = |q: usize| t[(t.len() - 1) * q / 100].as_secs_f64() * 1000.0;
    format!("p50 {:.3} ms, p99 {:.3} ms, máx {:.3} ms (n={})", p(50), p(99), p(100), t.len())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "mide: ACC-02, el bloqueo del estado mientras escribe y copia en disco"]
async fn mide_acc_02_el_bloqueo_durante_la_e_s() {
    use std::{sync::atomic::{AtomicBool, Ordering}, time::Instant};
    let dir = tempfile::tempdir().unwrap();
    let a = Acceso::abrir(dir.path(), Config { coste: Coste::PRUEBAS, ..Config::default() }).unwrap();
    let (mut altas, mut logins, mut cierres, mut tokens) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..2000 {
        let t = Instant::now();
        a.registrar(&format!("heroe-{i}"), "una clave larga", None).await.unwrap();
        altas.push(t.elapsed());
    }
    let parar = Arc::new(AtomicBool::new(false));
    let (b, fin) = (a.clone(), parar.clone());
    let lector = std::thread::spawn(move || {
        let mut t = Vec::new();
        while !fin.load(Ordering::Relaxed) {
            let inicio = Instant::now();
            let _ = b.sesion("nada", 0);
            t.push(inicio.elapsed());
            std::thread::sleep(Duration::from_micros(200));
        }
        t
    });
    for i in 0..2000 {
        let t = Instant::now();
        tokens.push(a.entrar(&format!("heroe-{i}"), "una clave larga").await.unwrap().token);
        logins.push(t.elapsed());
    }
    parar.store(true, Ordering::Relaxed);
    let lecturas = lector.join().unwrap();
    for token in tokens.iter().take(500) {
        let t = Instant::now();
        a.cerrar_sesion(token).unwrap();
        cierres.push(t.elapsed());
    }
    let destino = tempfile::tempdir().unwrap();
    let copias = (0..20).map(|_| {
        let t = Instant::now();
        a.respaldar(destino.path()).unwrap();
        t.elapsed()
    }).collect();
    println!("alta: {}\nlogin: {}\nsesion() con logins a la vez: {}\ncierre: {}\nrespaldar: {}", ms(altas), ms(logins), ms(lecturas), ms(cierres), ms(copias));
}

#[test]
#[ignore = "mide: ACC-03, lo que ocupan las sesiones caducadas hasta reiniciar"]
fn mide_acc_03_retencion_de_sesiones() {
    use std::{io::Write, time::Instant};
    const N: usize = 120_000;
    let rss = || std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse::<i64>().ok()).unwrap_or(0);
    for (caso, expira_ms) in [("vigentes", i64::MAX), ("caducadas", 1)] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cuentas.jsonl"), format!("{}\n", json!({"id":"u-1","nick":"ana","clave":"x","bot":false,"creada_ms":1}))).unwrap();
        let sesiones = dir.path().join("sesiones.jsonl");
        let mut f = std::io::BufWriter::new(std::fs::File::create(&sesiones).unwrap());
        for i in 0..N {
            writeln!(f, "{}", json!({"token_sha256": format!("{i:064x}"), "cuenta": "u-1", "expira_ms": expira_ms})).unwrap();
        }
        drop(f);
        let bytes = std::fs::metadata(&sesiones).unwrap().len();
        let (antes, t) = (rss(), Instant::now());
        let a = Acceso::abrir(dir.path(), config()).unwrap();
        println!("{N} {caso}: fichero {bytes} B, abrir {:?}, RSS +{} KiB", t.elapsed(), rss() - antes);
        drop(a);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dt_28_una_rafaga_de_claves_malas_no_se_salta_el_tope() {
    let a = Acceso::en_memoria(Config { coste: Coste::PRUEBAS, argon_a_la_vez: 50, argon_espera: Duration::from_secs(30), ..Config::default() });
    a.registrar("ana", "una clave larga", None).await.unwrap();
    let ip = Some("10.0.0.1".parse().unwrap());
    let tareas: Vec<_> = (0..50)
        .map(|_| {
            let a = a.clone();
            tokio::spawn(async move { a.entrar_desde(ip, "ana", "mala mala mala", 1_000_000).await })
        })
        .collect();
    let mut verificadas = 0;
    for t in tareas {
        if matches!(t.await.unwrap(), Err(ErrorLogin::Credenciales)) {
            verificadas += 1;
        }
    }
    assert!(verificadas <= acceso::FALLOS_ANTES_DEL_FRENO, "{verificadas} verificaciones de Argon2");
}

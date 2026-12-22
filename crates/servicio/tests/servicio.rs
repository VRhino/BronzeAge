use std::{net::SocketAddr, path::Path, sync::Arc};

use contrato::almacen::Almacen;
use contrato::v1::{self as pb, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden::Cuerpo as O, AristaGrafo, GrafoNavegacion, NodoGrafo, TipoCliente, TipoEntidad};
use nucleo::{Ajustes, Arranque, Reglas};
use serde_json::{json, Value};
use servidor::prueba::{hola, ClienteDeEjemplo, ClientePrueba};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn acceso() -> acceso::Config {
    acceso::Config { codigo_registro_bots: Some("bots".into()), coste: acceso::Coste::PRUEBAS, ..acceso::Config::default() }
}

fn libre() -> SocketAddr {
    "127.0.0.1:0".parse().unwrap()
}

fn arranque_sintetico() -> Arranque {
    let mut g = GrafoNavegacion { espaciado_min: 8_000, ..Default::default() };
    for (i, (x, y)) in [(4_000, 4_000), (12_000, 4_000), (4_000, 12_000), (12_000, 12_000)].into_iter().enumerate() {
        g.nodos.push(NodoGrafo { id: i as u32, posicion: Some(pb::Punto { x, y }) });
    }
    for (a, b) in [(0, 1), (0, 2), (1, 3), (2, 3)] {
        g.aristas.push(AristaGrafo { a, b, coste_milesimas: 1000, vado: false });
    }
    Arranque {
        reglas: Reglas::default(),
        ajustes: Ajustes::default(),
        semilla: 42,
        inicio: 0,
        rutas: Arc::new(rutas::Rutas::desde_grafo(&g)),
        mundo_hash: "hash-de-prueba".into(),
        mundo: None,
    }
}

async fn post(dir: SocketAddr, ruta: &str, v: Value) -> (u16, Value) {
    let mut tcp = tokio::net::TcpStream::connect(dir).await.unwrap();
    let cuerpo = v.to_string();
    let p = format!("POST {ruta} HTTP/1.1\r\nHost: prueba\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{cuerpo}", cuerpo.len());
    tcp.write_all(p.as_bytes()).await.unwrap();
    let mut r = String::new();
    tcp.read_to_string(&mut r).await.unwrap();
    let (cabecera, cuerpo) = r.split_once("\r\n\r\n").unwrap();
    (cabecera.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(cuerpo).unwrap_or(Value::Null))
}

async fn get(dir: SocketAddr, ruta: &str) -> (u16, Vec<u8>) {
    let mut tcp = tokio::net::TcpStream::connect(dir).await.unwrap();
    tcp.write_all(format!("GET {ruta} HTTP/1.1\r\nHost: prueba\r\n\r\n").as_bytes()).await.unwrap();
    let mut r = Vec::new();
    tcp.read_to_end(&mut r).await.unwrap();
    let fin = r.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let cabecera = String::from_utf8_lossy(&r[..fin]).into_owned();
    (cabecera.split(' ').nth(1).unwrap().parse().unwrap(), r[fin + 4..].to_vec())
}

async fn token_de_bot(dir: SocketAddr, nick: &str, alta: bool) -> String {
    let datos = json!({ "nick": nick, "clave": "clave de bot", "codigo": "bots" });
    if alta {
        let (e, r) = post(dir, "/v1/registro", datos.clone()).await;
        assert_eq!((e, r["bot"].as_bool()), (201, Some(true)), "{r}");
    }
    let (e, s) = post(dir, "/v1/sesiones", datos).await;
    assert_eq!(e, 200, "{s}");
    s["token"].as_str().unwrap().to_owned()
}

async fn bienvenida(dir: SocketAddr, token: &str) -> pb::Bienvenida {
    let mut c = ClientePrueba::conectar(dir).await;
    c.enviar(mc::Cuerpo::Hola(hola(token, TipoCliente::ClienteBot))).await;
    let Some(ms::Cuerpo::Bienvenida(b)) = c.esperar().await.cuerpo else { panic!("se esperaba la Bienvenida") };
    c.cerrar().await;
    b
}

#[tokio::test(flavor = "multi_thread")]
async fn un_bot_entra_por_el_acceso_real_y_sigue_tras_un_reinicio() {
    let datos = tempfile::tempdir().unwrap();
    let (s, i) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    assert!(!i.recuperado);
    let dir = s.direccion;
    let token = token_de_bot(dir, "bot-1", true).await;
    let b = bienvenida(dir, &token).await;
    assert!(b.heroe_id.is_none(), "una cuenta nueva aún no tiene héroe");
    let info = b.mundo.expect("InfoMundo");
    assert_eq!(info.url_datos_de_juego, format!("/v1/datos/{}", info.version_datos_de_juego));
    let (estado, cuerpo) = get(dir, &info.url_datos_de_juego).await;
    assert_eq!(estado, 200);
    assert_eq!(get(dir, "/v1/datos").await, (200, cuerpo.clone()));
    assert_eq!(get(dir, "/v1/datos/otra").await.0, 404);
    let v: Value = serde_json::from_slice(&cuerpo).unwrap();
    assert!(v["documentos"]["Fundacion_Y_Refundacion"]["CARAVANA_COOLDOWN"].is_object(), "los bloques de Mechanics, por documento");
    assert!(v["documentos"]["Economia_Construccion"]["FUNDACION"].is_object());
    assert!(v["documentos"]["Proyecciones_Y_Autorizacion"]["ACCESO"]["duracionSesionMs"].is_number());
    assert_eq!(v["reglas"]["territorio"]["separacion_plazas"], json!(60_000), "FUNDACION.separacionPlazas: 60 u desde el 2026-11-23");
    assert_eq!(v["huella_reglas"].as_str().map(str::len), Some(64));
    let r = Reglas::default();
    for (clave, coste) in [("costo_caravana_fundacion", r.costo_caravana_fundacion()), ("costo_refundacion", r.costo_refundacion())] {
        let esperado: serde_json::Map<String, Value> = coste.iter().map(|(x, &n)| (x.nombre().to_owned(), json!(n))).collect();
        assert_eq!(v["derivados"][clave], Value::Object(esperado), "{clave}");
    }
    assert_eq!(v["derivados"]["costo_caravana_fundacion"]["madera"], json!(290_000));
    assert_eq!(v["derivados"]["costo_refundacion"]["madera"], json!(116_000));
    let mut c = ClientePrueba::conectar(dir).await;
    c.enviar(mc::Cuerpo::Hola(hola("ok:bot-1", TipoCliente::ClienteBot))).await;
    let Some(ms::Cuerpo::Error(e)) = c.esperar().await.cuerpo else { panic!("se esperaba el error") };
    assert_eq!(e.codigo, "token_invalido");
    let n = s.parar().await.unwrap();
    let version = n.version();
    let id = std::fs::read_to_string(datos.path().join(servicio::FICHERO_ID_PARTIDA)).unwrap();
    assert!(id.starts_with("p-"), "{id}");
    assert_eq!(n.id_de_partida(), id);

    let (s, i) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    assert!(i.recuperado && i.version == version && i.cuentas == 1, "{i:?}");
    bienvenida(s.direccion, &token).await;
    assert_eq!(s.parar().await.unwrap().id_de_partida(), id, "el mismo id tras el reinicio");

    std::fs::remove_file(datos.path().join(servicio::FICHERO_ID_PARTIDA)).unwrap();
    let (s, _) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    assert_eq!(s.parar().await.unwrap().id_de_partida(), id);
    assert_eq!(std::fs::read_to_string(datos.path().join(servicio::FICHERO_ID_PARTIDA)).unwrap(), id);
}

fn mundo_real() -> Option<std::path::PathBuf> {
    let generador = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
    let f = generador.join(format!("salida/mundo/mundo-{}.bin", mundo::hash_acordado(&generador)?));
    f.is_file().then_some(f)
}

#[tokio::test(flavor = "multi_thread")]
async fn con_el_mundo_real_el_bot_crea_su_heroe_y_lo_conserva() {
    let Some(f) = mundo_real() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let datos = tempfile::tempdir().unwrap();
    let a = servicio::arranque_de(&f, 42).unwrap();
    let bytes = a.bytes.clone();
    let relieve = servicio::relieve_junto_a(&f, &a.arranque).expect("el paquete de relieve que hay al lado vale");
    let (s, _) = servicio::arrancar(a.arranque, Some(a.bytes.clone()), relieve.clone(), datos.path(), libre(), acceso()).await.unwrap();
    let token = token_de_bot(s.direccion, "bot-1", true).await;
    let mut bot = ClienteDeEjemplo::entrar(s.direccion, hola(&token, TipoCliente::ClienteBot), Almacen::default()).await;
    let info = bot.bienvenida.mundo.clone().expect("InfoMundo");
    assert_eq!(info.url_artefacto, format!("/v1/mundo/{}", info.hash));
    let (estado, cuerpo) = get(s.direccion, &info.url_artefacto).await;
    assert_eq!((estado, cuerpo.len()), (200, bytes.len()));
    assert!(cuerpo == *bytes, "el artefacto servido es el del disco");
    assert_eq!(get(s.direccion, "/v1/mundo/otro-hash").await.0, 404);
    match &relieve {
        Some(r) => {
            assert_eq!((info.url_relieve.clone(), info.hash_relieve.clone()), (format!("/v1/mundo/{}/relieve", info.hash), r.hash().to_owned()));
            let (estado, cuerpo) = get(s.direccion, &info.url_relieve).await;
            assert!(estado == 200 && cuerpo == r.bytes(), "el relieve servido es el del disco");
        }
        None => assert!(info.url_relieve.is_empty() && info.hash_relieve.is_empty(), "sin paquete no se anuncia"),
    }
    assert_eq!(get(s.direccion, "/v1/mundo/otro-hash/relieve").await.0, 404);
    let camp = bot.bienvenida.campamentos_para_elegir.first().expect("un campamento para nacer").campamento_id.clone();
    let r = bot.aceptada(O::CrearHeroe(pb::OrdenCrearHeroe { display_name: "Bot 1".into(), campamento_id: camp, class_definition_id: "dagas".into(), ..Default::default() })).await;
    let heroe = r.creadas.iter().find(|c| c.entidad == TipoEntidad::Heroe as i32).expect("nació un héroe").id.clone();
    bot.sesion.cerrar().await;
    s.parar().await.unwrap();

    let a = servicio::arranque_de(&f, 42).unwrap();
    if relieve.is_some() {
        assert!(servicio::arrancar(a.arranque, Some(a.bytes), None, datos.path(), libre(), acceso()).await.is_err());
    }
    let (cuentas, apartadas) = (datos.path().join("acceso"), datos.path().join("acceso-aparte"));
    std::fs::rename(&cuentas, &apartadas).unwrap();
    let a = servicio::arranque_de(&f, 42).unwrap();
    let error = servicio::arrancar(a.arranque, Some(a.bytes), relieve.clone(), datos.path(), libre(), acceso()).await.err().expect("con héroes y sin cuentas no arranca");
    assert!(error.to_string().contains("no hay cuentas"), "{error}");
    std::fs::remove_dir_all(&cuentas).unwrap();
    std::fs::rename(&apartadas, &cuentas).unwrap();
    let a = servicio::arranque_de(&f, 42).unwrap();
    let relieve = servicio::relieve_junto_a(&f, &a.arranque).unwrap();
    let (s, i) = servicio::arrancar(a.arranque, Some(a.bytes), relieve, datos.path(), libre(), acceso()).await.unwrap();
    assert!(i.recuperado);
    let token = token_de_bot(s.direccion, "bot-1", false).await;
    assert_eq!(bienvenida(s.direccion, &token).await.heroe_id.as_deref(), Some(heroe.as_str()));
    s.parar().await.unwrap();
}

#[test]
fn los_datos_de_juego_llevan_todos_los_documentos_con_bloques() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Docs/Mechanics");
    let mut con_bloques: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "md"))
        .filter(|e| std::fs::read_to_string(e.path()).unwrap().contains("<!-- parametros:"))
        .map(|e| e.path().file_stem().unwrap().to_string_lossy().into_owned())
        .filter(|n| n != "README")
        .collect();
    con_bloques.sort();
    let d = servicio::datos::datos_de_juego(&Reglas::default());
    let v: Value = serde_json::from_slice(&d.json).unwrap();
    let incluidos: Vec<String> = v["documentos"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(incluidos, con_bloques, "un documento de Mechanics con bloques nuevo va en servicio::datos::DOCUMENTOS");
    for nombre in &con_bloques {
        let doc = std::fs::read_to_string(dir.join(format!("{nombre}.md"))).unwrap();
        assert_eq!(v["documentos"][nombre].as_object().unwrap().len(), doc.matches("<!-- parametros:").count(), "{nombre}: dos bloques con el mismo nombre");
    }
    assert_eq!(d.version, servicio::datos::datos_de_juego(&Reglas::default()).version, "la versión es estable");
}

async fn pedir(dir: SocketAddr, metodo: &str, ruta: &str, token: Option<&str>, cuerpo: Option<Value>) -> (u16, Value) {
    let mut tcp = tokio::net::TcpStream::connect(dir).await.unwrap();
    let cuerpo = cuerpo.map(|v| v.to_string()).unwrap_or_default();
    let auth = token.map(|t| format!("Authorization: sesion {t}\r\n")).unwrap_or_default();
    let p = format!("{metodo} {ruta} HTTP/1.1\r\nHost: prueba\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{cuerpo}", cuerpo.len());
    tcp.write_all(p.as_bytes()).await.unwrap();
    let mut r = String::new();
    tcp.read_to_string(&mut r).await.unwrap();
    let (cabecera, cuerpo) = r.split_once("\r\n\r\n").unwrap();
    (cabecera.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(cuerpo).unwrap_or(Value::Null))
}

async fn marca(dir: SocketAddr, nick: &str, admin: bool, token: &str) -> (u16, Value) {
    pedir(dir, "PUT", "/v1/admin/administradores", Some(token), Some(json!({ "nick": nick, "admin": admin }))).await
}

#[tokio::test(flavor = "multi_thread")]
async fn un_administrador_cambia_el_codigo_y_respalda_la_partida() {
    let datos = tempfile::tempdir().unwrap();
    let (s, i) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    let dir = s.direccion;
    let codigo = i.codigo_admin.expect("sin administradores hay código");
    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "jefa", "clave": "clave larga", "codigo": codigo })).await.0, 201);
    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "pepe", "clave": "clave larga", "codigo": codigo })).await.0, 201, "gastado: queda un humano normal");
    let token = |nick: &'static str| async move { post(dir, "/v1/sesiones", json!({ "nick": nick, "clave": "clave larga" })).await.1["token"].as_str().unwrap().to_owned() };
    let (jefa, pepe) = (token("jefa").await, token("pepe").await);
    token_de_bot(dir, "bot-1", true).await;

    assert_eq!(pedir(dir, "GET", "/v1/admin/partida", None, None).await.0, 401);
    assert_eq!(pedir(dir, "GET", "/v1/admin/partida", Some("otro"), None).await.0, 401);
    assert_eq!(pedir(dir, "GET", "/v1/admin/partida", Some(&pepe), None).await.0, 403);
    let (e, v) = pedir(dir, "GET", "/v1/admin/partida", Some(&jefa), None).await;
    assert_eq!(e, 200, "{v}");
    assert_eq!((v["mundo_hash"].as_str(), v["semilla"].as_u64(), v["cuentas"].as_u64(), v["bots"].as_u64()), (Some("hash-de-prueba"), Some(42), Some(3), Some(1)));
    assert!(v["version"].is_u64() && v["instante"].is_i64() && v["codigo_registro"].is_null(), "{v}");
    assert_eq!(v["id"].as_str().map(|s| s.starts_with("p-")), Some(true), "{v}");

    let mut tcp = tokio::net::TcpStream::connect(dir).await.unwrap();
    tcp.write_all(b"OPTIONS /v1/admin/registro/codigo HTTP/1.1\r\nHost: prueba\r\nOrigin: http://localhost:5173\r\nAccess-Control-Request-Method: PUT\r\n\r\n").await.unwrap();
    let mut r = String::new();
    tcp.read_to_string(&mut r).await.unwrap();
    assert!(r.starts_with("HTTP/1.1 204") && r.contains("Access-Control-Allow-Methods: GET, POST, PUT, DELETE, OPTIONS"), "{r}");

    let (e, v) = pedir(dir, "PUT", "/v1/admin/registro/codigo", Some(&jefa), Some(json!({ "codigo": " amigos " }))).await;
    assert_eq!((e, v["codigo"].as_str()), (200, Some("amigos")));
    assert_eq!(pedir(dir, "GET", "/v1/admin/registro/codigo", Some(&jefa), None).await.1["codigo"], json!("amigos"));
    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "ana", "clave": "clave larga" })).await.0, 403);
    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "ana", "clave": "clave larga", "codigo": "amigos" })).await.0, 201);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/registro/codigo", Some(&jefa), Some(json!({ "otro": 1 }))).await.0, 400);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/registro/codigo", Some(&jefa), Some(json!({ "codigo": null }))).await.1["codigo"], Value::Null);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/registro/codigo", Some(&pepe), Some(json!({ "codigo": null }))).await.0, 403);

    assert_eq!(pedir(dir, "GET", "/v1/admin/administradores", Some(&jefa), None).await.1, json!({ "administradores": ["jefa"] }));
    assert_eq!(marca(dir, "pepe", true, &pepe).await.0, 403);
    assert_eq!(marca(dir, "pepe", true, &jefa).await, (200, json!({ "nick": "pepe", "admin": true })));
    assert_eq!(pedir(dir, "GET", "/v1/admin/administradores", Some(&pepe), None).await.1, json!({ "administradores": ["jefa", "pepe"] }), "el token que ya tenía pasa a valer como de administrador");
    assert_eq!(marca(dir, "PEPE", false, &jefa).await, (200, json!({ "nick": "pepe", "admin": false })));
    assert_eq!(marca(dir, "pepe", false, &jefa).await.0, 200, "sin cambios, igual contesta");
    let (e, v) = marca(dir, "jefa", false, &jefa).await;
    assert_eq!((e, v["error"].as_str()), (409, Some("ultimo_administrador")));
    assert_eq!(marca(dir, "bot-1", true, &jefa).await.1["error"], json!("es_bot"));
    assert_eq!(marca(dir, "nadie", true, &jefa).await.1["error"], json!("no_encontrado"));
    assert_eq!(pedir(dir, "DELETE", "/v1/admin/administradores", Some(&jefa), None).await.0, 405);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/administradores", Some(&jefa), Some(json!({ "nick": "pepe" }))).await.0, 400);
    assert_eq!(pedir(dir, "GET", "/v1/admin/administradores", Some(&pepe), None).await.0, 403);

    let (e, r) = pedir(dir, "POST", "/v1/admin/respaldos", Some(&jefa), None).await;
    assert_eq!(e, 201, "{r}");
    let id = r["id"].as_str().unwrap().to_owned();
    let copia = datos.path().join("respaldos").join(&id);
    assert!(copia.join("mundo").is_dir() && copia.join("acceso/cuentas.jsonl").is_file() && r["bytes"].as_u64() > Some(0), "{r}");
    let (_, l) = pedir(dir, "GET", "/v1/admin/respaldos", Some(&jefa), None).await;
    assert_eq!(l["respaldos"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(l["respaldos"][0]["id"], json!(id));
    assert!(!copia.join("mundo").join(persistencia::CERROJO).exists());
    assert_eq!(pedir(dir, "DELETE", "/v1/admin/respaldos", Some(&jefa), None).await.0, 405);
    assert_eq!(pedir(dir, "GET", "/v1/admin/nada", Some(&jefa), None).await.0, 404);

    let (e, c) = pedir(dir, "GET", "/v1/admin/misiones/catalogo", Some(&jefa), None).await;
    assert_eq!(e, 200, "{c}");
    assert_eq!(c, nucleo::recurrentes::Catalogo::default().a_json());
    assert_eq!(pedir(dir, "GET", "/v1/admin/misiones/catalogo", Some(&pepe), None).await.0, 403);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/misiones/catalogo", Some(&jefa), None).await.0, 405);

    let (e, c) = pedir(dir, "GET", "/v1/admin/misiones/unicas", Some(&jefa), None).await;
    assert_eq!(e, 200, "{c}");
    assert_eq!(c, nucleo::misiones::Reglas::default().a_json());
    assert_eq!(pedir(dir, "GET", "/v1/admin/misiones/unicas", Some(&pepe), None).await.0, 403);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/misiones/unicas", Some(&jefa), None).await.0, 405);

    let (e, c) = pedir(dir, "GET", "/v1/admin/carga", Some(&jefa), None).await;
    assert_eq!(e, 200, "{c}");
    assert_eq!((c["activo"].clone(), c["detalle"].clone(), c["cada_s"].clone(), c["ultima"].clone()), (json!(true), json!(false), json!(10), Value::Null));
    let (e, c) = pedir(dir, "POST", "/v1/admin/carga", Some(&jefa), Some(json!({ "detalle": true }))).await;
    assert_eq!((e, c["activo"].clone(), c["detalle"].clone()), (200, json!(true), json!(true)));
    let (e, c) = pedir(dir, "POST", "/v1/admin/carga", Some(&jefa), Some(json!({ "activo": false, "detalle": false }))).await;
    assert_eq!((e, c["activo"].clone(), c["detalle"].clone()), (200, json!(false), json!(false)));
    assert_eq!(pedir(dir, "POST", "/v1/admin/carga", Some(&jefa), Some(json!({ "detalle": "si" }))).await.0, 400);
    assert_eq!(pedir(dir, "GET", "/v1/admin/carga", Some(&pepe), None).await.0, 403);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/carga", Some(&jefa), None).await.0, 405);

    let (e, c) = pedir(dir, "GET", "/v1/admin/trafico", Some(&jefa), None).await;
    assert_eq!((e, c["activo"].clone(), c["desde_ms"].clone()), (200, json!(false), json!(0)), "{c}");
    let (e, c) = pedir(dir, "POST", "/v1/admin/trafico", Some(&jefa), Some(json!({ "activo": true }))).await;
    assert_eq!((e, c["activo"].clone()), (200, json!(true)), "{c}");
    assert!(c["desde_ms"].as_i64().unwrap() > 0 && c["total"]["mensajes"].is_u64() && c["jugadores"].is_array() && c["extras"][0]["parte"] == "nombres", "{c}");
    assert_eq!(pedir(dir, "POST", "/v1/admin/trafico", Some(&jefa), Some(json!({ "activo": "si" }))).await.0, 400);
    assert_eq!(pedir(dir, "GET", "/v1/admin/trafico", Some(&pepe), None).await.0, 403);
    assert_eq!(pedir(dir, "PUT", "/v1/admin/trafico", Some(&jefa), None).await.0, 405);

    assert_eq!(post(dir, "/v1/registro", json!({ "nick": "tardio", "clave": "clave larga" })).await.0, 201);
    s.parar().await.unwrap();
    for sub in ["mundo", "acceso"] {
        std::fs::remove_dir_all(datos.path().join(sub)).unwrap();
        copiar(&copia.join(sub), &datos.path().join(sub));
    }
    let (s, i) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    assert!(i.recuperado && i.cuentas == 4 && i.codigo_admin.is_none(), "{i:?}");
    assert!(i.version >= r["version"].as_u64().unwrap(), "{i:?} {r}");
    s.parar().await.unwrap();
}

fn copiar(de: &Path, a: &Path) {
    std::fs::create_dir_all(a).unwrap();
    for e in std::fs::read_dir(de).unwrap().flatten() {
        if e.path().is_dir() {
            copiar(&e.path(), &a.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), a.join(e.file_name())).unwrap();
        }
    }
}

fn partida_per_01(dir: &Path, hueco: bool) -> (Arranque, persistencia::Config, [u8; 32]) {
    let preparar = || {
        let mut a = arranque_sintetico();
        a.ajustes.latido_ms = 0;
        a.ajustes.foto_cada = 0;
        a
    };
    let config = persistencia::Config { max_segmento: 1, sincronia: persistencia::Sincronia::Nunca, fotos_conservadas: 3 };
    let mut n = nucleo::Nucleo::con_persistencia(preparar(), dir, config).unwrap();
    for sec in 2..=121 {
        n.avanzar_hasta(sec - 1);
        if sec == 100 || sec == 120 {
            n.foto_ahora();
            n.esperar_fotos();
            assert!(dir.join(format!("foto-{sec:020}.zst")).is_file());
        }
    }
    let hash = n.hash_estado();
    drop(n);
    assert!(dir.join(format!("registro-{:020}.log", 121)).is_file());
    if hueco {
        for sec in 101..=120 {
            std::fs::remove_file(dir.join(format!("registro-{sec:020}.log"))).unwrap();
        }
    }
    std::fs::write(dir.join(format!("foto-{:020}.zst", 120)), b"foto incompleta").unwrap();
    (preparar(), config, hash)
}

fn orden_per_01() -> nucleo::Peticion {
    nucleo::Peticion::nueva("admin", "control-per-01", nucleo::Comando::Reloj(nucleo::AccionReloj::FijarFactor(60_000))).de_admin()
}

#[test]
fn per_01_con_registro_completo_se_recupera_el_mismo_estado() {
    let dir = tempfile::tempdir().unwrap();
    let (a, cfg, hash) = partida_per_01(dir.path(), false);
    let mut n = nucleo::Nucleo::con_persistencia(a, dir.path(), cfg).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.ahora(), 120);
    assert_eq!(n.hash_estado(), hash);
    assert!(n.aplicar_en(120, orden_per_01()).aceptada());
    assert!(n.avisos_de_recuperacion().iter().any(|a| matches!(a, persistencia::Aviso::FotoCorrupta { .. })));
}

#[test]
fn per_01_el_nucleo_no_admite_ordenes_con_un_hueco() {
    let dir = tempfile::tempdir().unwrap();
    let (a, cfg, _) = partida_per_01(dir.path(), true);
    let antes = archivos_mundo(dir.path());
    {
        let mut n = nucleo::Nucleo::con_persistencia(a, dir.path(), cfg).unwrap();
        assert!(n.solo_consulta());
        let hash = n.hash_estado();
        let ahora = n.ahora();
        let orden = n.aplicar_en(ahora, orden_per_01());
        assert!(!orden.aceptada(), "orden aceptada en t={ahora} con avisos {:?}", n.avisos_de_recuperacion());
        n.avanzar_hasta(ahora + 100);
        let lote = n.marchas_en_lote(ahora + 200, vec![orden_per_01(), orden_per_01()]);
        assert_eq!(lote.len(), 2);
        assert!(lote.iter().all(|r| !r.aceptada()));
        n.foto_ahora();
        n.apagar().unwrap();
        assert_eq!(n.ahora(), ahora);
        assert_eq!(n.hash_estado(), hash);
    }
    assert!(antes == archivos_mundo(dir.path()));
}

fn archivos_mundo(dir: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file() && !p.ends_with(persistencia::CERROJO))
        .map(|p| (p.clone(), std::fs::read(p).unwrap())).collect()
}

async fn consultar_y_ordenar(hueco: bool) {
    let datos = tempfile::tempdir().unwrap();
    let mundo = datos.path().join("mundo");
    let (a, _, _) = partida_per_01(&mundo, hueco);
    let cronica = mundo.join("cronica");
    std::fs::create_dir_all(&cronica).unwrap();
    let cola = cronica.join("registro-00000000000000000001.log");
    if hueco {
        std::fs::write(&cola, b"preservar").unwrap();
    }
    let antes = archivos_mundo(&mundo);
    let (s, i) = servicio::arrancar(a, None, None, datos.path(), libre(), acceso()).await.unwrap();
    let dir = s.direccion;
    let codigo = i.codigo_admin.unwrap();
    assert_eq!(post(dir, "/v1/registro", json!({"nick":"jefa","clave":"clave larga","codigo":codigo})).await.0, 201);
    let token = post(dir, "/v1/sesiones", json!({"nick":"jefa","clave":"clave larga"})).await.1["token"].as_str().unwrap().to_owned();
    let (estado, partida) = pedir(dir, "GET", "/v1/admin/partida", Some(&token), None).await;
    assert_eq!((estado, &partida["solo_consulta"]), (200, &json!(hueco)));
    let mut cliente = ClienteDeEjemplo::entrar(dir, hola(&token, TipoCliente::ClienteAdminWeb), Almacen::default()).await;
    let r = cliente.ordenar(O::ControlarReloj(pb::OrdenControlarReloj {
        accion: "fijar_factor".into(), factor_milesimas: Some(60_000), ..Default::default()
    })).await;
    cliente.sesion.cerrar().await;
    let n = s.parar().await.unwrap();
    let aceptada = r.resultado == pb::Resultado::OrdenAceptada as i32;
    let cambios = antes != archivos_mundo(&mundo);
    if hueco {
        assert_eq!(std::fs::read(cola).unwrap(), b"preservar");
        assert!(!datos.path().join(servicio::FICHERO_ID_PARTIDA).exists());
    }
    assert_eq!(i.ahora, if hueco { 99 } else { 120 });
    assert!(aceptada != hueco && (!hueco || !cambios),
        "t={}, aceptada={aceptada}, cambios={cambios}, avisos={:?}", i.ahora, n.avisos_de_recuperacion());
}

#[tokio::test(flavor = "multi_thread")]
async fn per_01_servicio_solo_consulta_si_falta_historial() {
    consultar_y_ordenar(true).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn per_01_servicio_normal_si_el_historial_esta_completo() {
    consultar_y_ordenar(false).await;
}

#[test]
fn per_02_sin_estado_recuperable_no_se_inventa_una_partida() {
    let dir = tempfile::tempdir().unwrap();
    let foto = dir.path().join("foto-00000000000000000120.zst");
    std::fs::write(&foto, b"corte").unwrap();
    let antes = archivos_mundo(dir.path());
    let apertura = nucleo::Nucleo::con_persistencia(arranque_sintetico(), dir.path(), Default::default());
    assert!(matches!(apertura, Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
    assert!(antes == archivos_mundo(dir.path()));
}

#[tokio::test(flavor = "multi_thread")]
async fn per_03_el_servicio_no_abre_acceso_si_el_registro_esta_danado() {
    let datos = tempfile::tempdir().unwrap();
    let mundo = datos.path().join("mundo");
    std::fs::create_dir(&mundo).unwrap();
    std::fs::write(mundo.join("registro-00000000000000000001.log"), b"corte").unwrap();
    let antes = archivos_mundo(&mundo);
    let apertura = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await;
    assert!(matches!(apertura, Err(e) if e.kind() == std::io::ErrorKind::InvalidData));
    assert!(!datos.path().join("acceso").exists());
    assert!(antes == archivos_mundo(&mundo));
}

#[cfg(any(windows, target_os = "linux"))]
#[path = "../../acceso/tests/comun/mod.rs"]
mod permisos;

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acc_01_el_servicio_no_arranca_ni_reemplaza_sesiones_si_no_puede_leerlas() {
    let datos = tempfile::tempdir().unwrap();
    let iniciar = || servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso());
    let (s, _) = iniciar().await.unwrap();
    let token = token_de_bot(s.direccion, "bot-1", true).await;
    drop(s.parar().await.unwrap());
    let acceso = datos.path().join("acceso");
    for archivo in ["sesiones.jsonl", "cuentas.jsonl"] {
        let antes = archivos_mundo(&acceso);
        let ruta = acceso.join(archivo);
        let liberar = permisos::impedir_lectura(&ruta);
        let arranque = iniciar().await;
        liberar();
        let Err(error) = arranque else { panic!("servicio iniciado sin leer {archivo}") };
        assert!(error.to_string().contains(archivo));
        assert!(antes == archivos_mundo(&acceso));
        let (s, _) = iniciar().await.unwrap();
        bienvenida(s.direccion, &token).await;
        s.parar().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn svc_01_09_restaurar_recupera_cuentas_y_conserva_la_identidad() {
    let datos = tempfile::tempdir().unwrap();
    let (s, i) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    let dir = s.direccion;
    let cred = json!({"nick":"jefa", "clave":"clave larga", "codigo":i.codigo_admin.unwrap()});
    assert_eq!(post(dir, "/v1/registro", cred).await.0, 201);
    let (_, sesion) = post(dir, "/v1/sesiones", json!({"nick":"jefa","clave":"clave larga"})).await;
    let token = Some(sesion["token"].as_str().unwrap());
    let ruta = "/v1/admin/respaldos";
    let (estado, r) = pedir(dir, "POST", ruta, token, None).await;
    assert_eq!(estado, 201);
    let base = datos.path().join("respaldos");
    let copia = base.join(r["id"].as_str().unwrap());
    assert!(copia.join("partida.id").exists());
    assert_eq!(r["batallas_en_unity"], false);
    let roto = base.join("roto");
    std::fs::create_dir(&roto).unwrap();
    std::fs::write(roto.join("respaldo.json"), "{").unwrap();
    let (estado, lista) = pedir(dir, "GET", ruta, token, None).await;
    assert_eq!(estado, 200);
    assert_eq!(lista["respaldos"], json!([r, { "id": "roto", "danado": true }]));
    let original = s.parar().await.unwrap().id_de_partida();
    assert_eq!(r["id_partida"], original);
    assert_eq!(r["hash_relieve"], serde_json::Value::Null);
    assert_eq!(std::fs::read_to_string(copia.join("partida.id")).unwrap(), original);

    let destino = tempfile::tempdir().unwrap();
    copiar(&copia, destino.path());
    let (otro, informe) = servicio::arrancar(arranque_sintetico(), None, None, destino.path(), libre(), acceso()).await.unwrap();
    assert!(informe.recuperado);
    assert_eq!(informe.cuentas, 1);
    assert_eq!(pedir(otro.direccion, "GET", "/v1/admin/partida", token, None).await.0, 200);
    let restaurada = otro.parar().await.unwrap().id_de_partida();
    assert_eq!(original, restaurada);
}

#[tokio::test(flavor = "multi_thread")]
async fn sin_los_datos_del_mundo_solo_hay_otra_partida_si_se_quita_su_identidad() {
    let datos = tempfile::tempdir().unwrap();
    let iniciar = || servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso());
    let (s, _) = iniciar().await.unwrap();
    token_de_bot(s.direccion, "bot-1", true).await;
    drop(s.parar().await.unwrap());
    let (mundo, aparte) = (datos.path().join("mundo"), datos.path().join("aparte"));
    std::fs::rename(&mundo, &aparte).unwrap();
    for _ in 0..2 {
        let error = iniciar().await.err().expect("sin mundo no arranca");
        assert!(error.to_string().contains("faltan los datos del mundo"), "{error}");
        assert!(!mundo.exists());
    }
    std::fs::rename(&aparte, &mundo).unwrap();
    let (s, i) = iniciar().await.unwrap();
    assert!(i.recuperado && i.cuentas == 1);
    s.parar().await.unwrap();

    std::fs::remove_dir_all(&mundo).unwrap();
    std::fs::remove_file(datos.path().join(servicio::FICHERO_ID_PARTIDA)).unwrap();
    let (s, i) = iniciar().await.unwrap();
    assert!(!i.recuperado && i.cuentas == 1);
    s.parar().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn svc_02_parar_falla_si_no_puede_compactar() {
    let datos = tempfile::tempdir().unwrap();
    let (s, _) = servicio::arrancar(arranque_sintetico(), None, None, datos.path(), libre(), acceso()).await.unwrap();
    let obstaculo = datos.path().join("mundo/registro-00000000000000000000.log");
    std::fs::create_dir(&obstaculo).unwrap();
    assert!(s.parar().await.is_err());
}

#[test]
fn svc_04_el_relieve_ilegible_impide_arrancar() {
    let Some(f) = mundo_real() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let a = servicio::arranque_de(&f, 42).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("mundo.bin");
    let relieve = dir.path().join(format!("relieve-{}.bin", a.arranque.mundo.as_ref().unwrap().hash()));
    assert!(servicio::relieve_junto_a(&ruta, &a.arranque).unwrap().is_none());
    std::fs::create_dir(&relieve).unwrap();
    assert!(std::fs::read(&relieve).is_err());
    assert!(servicio::relieve_junto_a(&ruta, &a.arranque).is_err());
    std::fs::remove_dir(&relieve).unwrap();
    std::fs::write(relieve, b"invalido").unwrap();
    assert!(servicio::relieve_junto_a(&ruta, &a.arranque).is_err());
}

#[test]
fn svc_02_el_binario_falla_si_registra_error_de_apagado() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let Some(f) = mundo_real() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let datos = tempfile::tempdir().unwrap();
    let mut hijo = Command::new(env!("CARGO_BIN_EXE_bronzeage-servidor"))
        .env("BRONZEAGE_DATOS", datos.path())
        .env("BRONZEAGE_MUNDO", f)
        .env("BRONZEAGE_DIRECCION", "127.0.0.1:0")
        .env("BRONZEAGE_BATALLAS_EN_UNITY", "0")
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())
        .spawn().unwrap();
    let inicio = Instant::now();
    let mut enviado = false;
    while hijo.try_wait().unwrap().is_none() {
        if inicio.elapsed() > Duration::from_secs(180) {
            hijo.kill().ok();
            hijo.wait().ok();
            panic!("el proceso no termino a tiempo");
        }
        if !enviado && datos.path().join("partida.id").exists() {
            std::fs::create_dir(datos.path().join("mundo/registro-00000000000000000000.log")).unwrap();
            std::io::Write::write_all(&mut hijo.stdin.take().unwrap(), b"parar\n").unwrap();
            enviado = true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let salida = hijo.wait_with_output().unwrap();
    assert!(enviado && !salida.status.success());
    assert!(String::from_utf8_lossy(&salida.stderr).contains("error al apagar"));
}

#[test]
fn svc_05_los_datos_exportan_distancia_nodo_y_cambian_de_version() {
    let mut reglas = Reglas::default();
    let antes = servicio::datos::datos_de_juego(&reglas);
    reglas.territorio.distancia_nodo += 1;
    let despues = servicio::datos::datos_de_juego(&reglas);
    let v: Value = serde_json::from_slice(&despues.json).unwrap();
    assert_eq!(v["reglas"]["territorio"]["distancia_nodo"], json!(reglas.territorio.distancia_nodo));
    assert_ne!(antes.version, despues.version);
}

#[test]
fn svc_06_una_carpeta_con_varios_mundos_exige_el_fichero() {
    let d = tempfile::tempdir().unwrap();
    let (a, b) = (d.path().join("mundo-a.bin"), d.path().join("mundo-b.bin"));
    assert_eq!(servicio::buscar_mundo(d.path()).unwrap_err().kind(), std::io::ErrorKind::NotFound);
    std::fs::write(&a, []).unwrap();
    assert_eq!(servicio::buscar_mundo(d.path()).unwrap(), a);
    std::fs::write(&b, []).unwrap();
    assert_eq!(servicio::buscar_mundo(d.path()).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(servicio::buscar_mundo(&b).unwrap(), b);
}

#[tokio::test(flavor = "multi_thread")]
async fn reenviar_una_orden_confirmada_contesta_duplicada_aunque_el_heroe_ya_no_vaya_en_columna() {
    let Some(f) = mundo_real() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let datos = tempfile::tempdir().unwrap();
    let a = servicio::arranque_de(&f, 42).unwrap();
    let relieve = servicio::relieve_junto_a(&f, &a.arranque).unwrap();
    let (s, _) = servicio::arrancar(a.arranque, Some(a.bytes), relieve, datos.path(), libre(), acceso()).await.unwrap();
    let token = token_de_bot(s.direccion, "bot-1", true).await;
    let mut bot = ClienteDeEjemplo::entrar(s.direccion, hola(&token, TipoCliente::ClienteBot), Almacen::default()).await;
    let camps = bot.bienvenida.campamentos_para_elegir.clone();
    let camp = camps[0].campamento_id.clone();
    let r = bot.aceptada(O::CrearHeroe(pb::OrdenCrearHeroe { display_name: "Bot 1".into(), campamento_id: camp.clone(), class_definition_id: "dagas".into(), ..Default::default() })).await;
    let heroe = r.creadas.iter().find(|c| c.entidad == TipoEntidad::Heroe as i32).unwrap().id.clone();
    bot.aceptada(O::SalirDelCampamento(pb::OrdenSalirDelCampamento { campamento_id: camp.clone(), heroe_id: heroe.clone(), ..Default::default() })).await;
    let marcha = |p: Option<pb::Punto>| O::MarcharA(pb::OrdenMarcharA { heroe_id: heroe.clone(), objetivo: Some(pb::orden_marchar_a::Objetivo { tipo: Some(pb::orden_marchar_a::objetivo::Tipo::Punto(p.unwrap())) }) });
    let primera = marcha(camps[1].posicion);
    let id = format!("{}-{}", bot.bienvenida.sesion_id, 3);
    bot.aceptada(primera.clone()).await;
    bot.aceptada(marcha(camps[0].posicion)).await;
    bot.aceptada(O::EntrarEnCampamento(pb::OrdenEntrarEnCampamento { campamento_id: camp, heroe_id: heroe.clone() })).await;
    bot.sesion.enviar(mc::Cuerpo::Orden(pb::Orden { peticion_id: id, cuerpo: Some(primera), ..Default::default() })).await;
    let r = loop {
        if let Some(ms::Cuerpo::Resultado(r)) = bot.sesion.esperar().await.cuerpo {
            break r;
        }
    };
    assert_eq!(r.resultado, pb::Resultado::OrdenDuplicada as i32, "{r:?}");
    s.parar().await.unwrap();
}

mod comun;

use base::Punto;
use comun::sesion::*;
use comun::*;
use contrato::v1::{
    self as pb, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden, orden_marchar_a, DecisionReanudacion, Orden,
    OrdenControlarReloj, OrdenMarcharA, TipoCliente,
};
use nucleo::Nucleo;
use servidor::{
    prueba::{hola, ClientePrueba},
    ComandoSesion, Difusion,
};
use tokio::sync::{mpsc, oneshot};

async fn arrancar() -> Servicio {
    let mut n = nucleo(30, 30);
    n.crear_ejercito(0, "ana", 1, c(1, 1), 4_000, 350_000).unwrap();
    n.crear_ejercito(0, "beto", 2, c(10, 10), 4_000, 350_000).unwrap();
    arrancar_con(n).await
}

fn marchar_a_cuerpo(heroe: &str, p: Punto) -> orden::Cuerpo {
    orden::Cuerpo::MarcharA(OrdenMarcharA {
        heroe_id: heroe.into(),
        objetivo: Some(orden_marchar_a::Objetivo { tipo: Some(orden_marchar_a::objetivo::Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }),
    })
}

fn marchar_a(peticion: &str, heroe: &str, p: Punto) -> mc::Cuerpo {
    orden_de(peticion, marchar_a_cuerpo(heroe, p))
}

fn reloj_orden(peticion: &str, accion: &str, factor: Option<i64>) -> mc::Cuerpo {
    mc::Cuerpo::Orden(Orden {
        peticion_id: peticion.into(),
        cuerpo: Some(orden::Cuerpo::ControlarReloj(OrdenControlarReloj { accion: accion.into(), factor_milesimas: factor, hasta_ms: None })),
        ..Default::default()
    })
}

#[tokio::test]
async fn conectar_ordenar_marcha_y_ver_llegar() {
    let w = arrancar().await;
    let (mut ana, b, mensajes) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    assert_eq!((b.heroe_id.as_deref(), b.faccion_id.as_deref()), (Some("heroe-2"), Some("f-1")));
    assert_eq!(b.mundo.unwrap().hash, "hash-de-prueba");
    let ambitos: Vec<_> = b.ambitos.iter().map(|a| (a.ambito.as_ref().unwrap().id.as_str(), a.decision)).collect();
    assert_eq!(ambitos, [("heroe-2", DecisionReanudacion::ReanudaConFoto as i32), ("f-1", DecisionReanudacion::ReanudaConFoto as i32)]);
    let ms::Cuerpo::Foto(f) = &mensajes[0] else { panic!("se esperaba la Foto del héroe") };
    assert_eq!((f.entidades.len(), f.ambito.as_ref().unwrap().id.as_str()), (3, "heroe-2"), "solo lo suyo: su columna y su héroe, y lo público de la tecnología (6G)");
    assert!(matches!(f.entidades[1].cuerpo, Some(pb::entidad::Cuerpo::Heroe(_))));
    assert!(matches!(f.entidades[2].cuerpo, Some(pb::entidad::Cuerpo::EstadoTecnologia(_))));
    let e = ejercito(&f.entidades[0]);
    assert_eq!((e.id.as_str(), e.estado, e.plan.is_none()), ("ej-1", pb::EstadoColumna::ColumnaEstacionada as i32, true));

    let (mut beto, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    let (mut admin, f_admin) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let heroes = f_admin.entidades.iter().filter(|e| matches!(e.cuerpo, Some(pb::entidad::Cuerpo::Heroe(_)))).count();
    assert_eq!((f_admin.ambito.unwrap().tipo, columnas(&f_admin.entidades).len(), heroes), (pb::AmbitoTipo::AmbitoAdmin as i32, 2, 2), "la administración lo ve todo");

    admin.enviar(reloj_orden("r1", "fijar_factor", Some(600_000))).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    for c in [&mut admin, &mut ana, &mut beto] {
        match c.esperar().await.cuerpo {
            Some(ms::Cuerpo::Aviso(a)) => assert_eq!((a.codigo.as_str(), a.reloj.unwrap().factor_milesimas), ("reloj.cambiado", 600_000)),
            o => panic!("se esperaba el Aviso, llegó {o:?}"),
        }
    }
    ana.enviar(reloj_orden("r2", "pausar", None)).await;
    let r = resultado(&mut ana).await;
    assert_eq!((r.resultado, r.rechazo.unwrap().codigo.as_str()), (pb::Resultado::OrdenRechazada as i32, "no_autorizado"));
    ana.enviar(marchar_a("m0", "heroe-4", c(5, 5))).await;
    assert_eq!(resultado(&mut ana).await.rechazo.unwrap().codigo, "no_autorizado");

    ana.enviar(marchar_a("m1", "heroe-2", c(9, 1))).await;
    let d = delta(&mut ana).await;
    let r = resultado(&mut ana).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(d.desde, f.version, "la delta continúa donde acaba la foto");
    assert!(d.hasta <= r.version_tras);
    let e = ejercito(d.cambios[0].datos.as_ref().unwrap());
    assert_eq!(e.estado, pb::EstadoColumna::ColumnaMarchando as i32);
    let plan = e.plan.as_ref().unwrap();
    assert!(plan.vertices.len() >= 2);
    assert_eq!(plan.vertices.last().unwrap().p.as_ref().map(|p| (p.x, p.y)), Some((c(9, 1).x, c(9, 1).y)));

    ana.enviar(marchar_a("m1", "heroe-2", c(1, 9))).await;
    let (mut dup, mut d2) = (None, None);
    while dup.is_none() || d2.is_none() {
        match ana.esperar().await.cuerpo {
            Some(ms::Cuerpo::Resultado(x)) => dup = Some(x),
            Some(ms::Cuerpo::Delta(x)) => d2 = Some(x),
            o => panic!("llegó {o:?}"),
        }
    }
    let (dup, d2) = (dup.unwrap(), d2.unwrap());
    assert_eq!((dup.resultado, dup.version_tras), (pb::Resultado::OrdenDuplicada as i32, r.version_tras));
    assert_eq!(d2.desde, d.hasta);
    let e = ejercito(d2.cambios[0].datos.as_ref().unwrap());
    assert_eq!((e.estado, e.plan.is_none()), (pb::EstadoColumna::ColumnaEstacionada as i32, true));
    assert_eq!(e.posicion.as_ref().map(|p| (p.x, p.y)), Some((c(9, 1).x, c(9, 1).y)));
    assert_eq!(d2.eventos.len(), 1);
    assert_eq!(d2.eventos[0].codigo, "ejercito.llega");
    assert_eq!(d2.eventos[0].heroes_ids, ["heroe-2"]);

    silencio(&mut beto).await;
    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].posicion, c(9, 1));
}

#[tokio::test]
async fn reanudacion_sin_novedad_con_deltas_y_con_foto() {
    let w = arrancar().await;
    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (ana, f) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    ana.cerrar().await;
    let conoce = |v: u64| {
        let mut h = hola("ok:ana", TipoCliente::ClienteUnity);
        h.versiones_conocidas.extend([("HEROE:heroe-2".to_owned(), v), ("FACCION:f-1".to_owned(), v)]);
        h
    };
    let decisiones = |b: &pb::Bienvenida| b.ambitos.iter().map(|a| a.decision).collect::<Vec<_>>();

    let (mut beto, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    beto.enviar(marchar_a("b1", "heroe-4", c(12, 10))).await;
    delta(&mut beto).await;
    assert!(resultado(&mut beto).await.version_tras > f.version);
    let (mut ana, b, mensajes) = w.conectar(conoce(f.version)).await;
    assert_eq!(decisiones(&b), [DecisionReanudacion::ReanudaSinNovedad as i32; 2]);
    assert!(mensajes.is_empty());
    silencio(&mut ana).await;
    ana.cerrar().await;

    let (_, r) = dar(&mut admin, "a1", marchar_a_cuerpo("heroe-2", c(3, 1))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_, b, mensajes) = w.conectar(conoce(f.version)).await;
    assert_eq!(b.ambitos[0].decision, DecisionReanudacion::ReanudaConDeltas as i32);
    let ms::Cuerpo::Delta(d) = &mensajes[0] else { panic!("se esperaba la Delta del héroe") };
    assert_eq!((d.desde, d.hasta, d.cambios.len()), (f.version, b.ambitos[0].version_actual, 2));
    assert_eq!(d.cambios[1].entidad, pb::TipoEntidad::EstadoTecnologia as i32);

    let (_, b, mensajes) = w.conectar(conoce(999_999)).await;
    assert_eq!(decisiones(&b), [DecisionReanudacion::ReanudaConFoto as i32; 2]);
    assert!(mensajes.iter().all(|m| matches!(m, ms::Cuerpo::Foto(_))));
    w.parar().await;
}

#[tokio::test]
async fn el_cliente_lento_se_descarta_sin_bloquear_el_mundo() {
    let w = arrancar().await;
    let (dtx, mut drx) = mpsc::channel(2);
    let (rtx, rrx) = oneshot::channel();
    let h = hola("ok:ana", TipoCliente::ClienteUnity);
    let identidad = servidor::Identidad { cliente_id: "ana".into(), roles: vec![TipoCliente::ClienteUnity], rol: servidor::RolTecnico::Jugador };
    w.tx.send(ComandoSesion::Conecta { sesion: 777, identidad, hola: h, difusion: dtx, respuesta: rtx }).await.unwrap();
    rrx.await.unwrap().expect("bienvenida");

    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    for (peticion, destino) in [("a1", c(3, 1)), ("a2", c(5, 1))] {
        let (_, r) = dar(&mut admin, peticion, marchar_a_cuerpo("heroe-2", destino)).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    }

    assert!(matches!(drx.recv().await, Some(Difusion::Foto(_))) && matches!(drx.recv().await, Some(Difusion::Foto(_))), "lo que ya estaba en el canal se entrega");
    assert!(drx.recv().await.is_none(), "después, el canal se cierra: la sesión se descartó");
    w.parar().await;
}

#[tokio::test]
async fn lo_que_el_contrato_no_puede_traducir_se_rechaza_con_un_codigo_estable() {
    let w = arrancar().await;
    let (mut ana, _) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    let (deltas, r) = dar(&mut ana, "x", orden::Cuerpo::EmpezarEpica(pb::OrdenEmpezarEpica::default())).await;
    assert_eq!((deltas.len(), rechazo(&r)), (0, "heroe.desconocido"));
    ana.enviar(mc::Cuerpo::Orden(Orden { peticion_id: "v".into(), ..Default::default() })).await;
    assert_eq!(resultado(&mut ana).await.rechazo.unwrap().codigo, "orden.no_soportada");
    ana.enviar(marchar_a("y", "nadie", c(1, 1))).await;
    assert_eq!(resultado(&mut ana).await.rechazo.unwrap().codigo, "heroe.desconocido");
    let (_, r) = dar(&mut ana, "z", orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: "herir_heroe".into(), parametros: None })).await;
    assert_eq!(rechazo(&r), "no_autorizado");
    w.parar().await;
}

fn de_batalla(cuerpo: pb::mensaje_de_servidor_de_batalla::Cuerpo) -> mc::Cuerpo {
    mc::Cuerpo::Batalla(pb::MensajeDeServidorDeBatalla { envio_id: 0, cuerpo: Some(cuerpo) })
}

async fn para_el_servidor(c: &mut ClientePrueba) -> pb::mensaje_para_servidor_de_batalla::Cuerpo {
    match c.esperar().await.cuerpo {
        Some(ms::Cuerpo::Batalla(m)) => m.cuerpo.expect("un mensaje de batalla con cuerpo"),
        o => panic!("se esperaba un mensaje de batalla, llegó {o:?}"),
    }
}

async fn acuse(c: &mut ClientePrueba) -> pb::AcuseBatalla {
    match para_el_servidor(c).await {
        pb::mensaje_para_servidor_de_batalla::Cuerpo::Acuse(a) => a,
        o => panic!("se esperaba un acuse, llegó {o:?}"),
    }
}

async fn rechazo_del_acuse(c: &mut ClientePrueba) -> String {
    let a = acuse(c).await;
    assert_eq!(a.resultado, pb::Resultado::OrdenRechazada as i32, "{a:?}");
    a.rechazo.expect("un rechazo trae su código").codigo
}

fn batalla_pendiente() -> (Nucleo, u64, u64) {
    use militar::catalogo::Tropa;
    use nucleo::{Comando, ObjetivoAtaque, Peticion, Relacion};
    let mut n = nucleo_con_batallas();
    let (ana, beto) = (n.crear_ejercito(0, "ana", 1, c(10, 10), 4_000, 350_000).unwrap(), n.crear_ejercito(0, "beto", 2, base::Punto::new(c(10, 10).x + 1_000, c(10, 10).y), 4_000, 350_000).unwrap());
    let (h_ana, h_beto) = (n.ejercito(ana).unwrap().columna.lider, n.ejercito(beto).unwrap().columna.lider);
    for (h, t) in [(h_ana, Tropa::EspadachinesBronce), (h_beto, Tropa::MiliciaLanceros)] {
        let cantidad = militar::Reglas::cargar().tropas.tropa(t).unidades;
        assert!(n.aplicar_en(0, Peticion::nueva("admin", &format!("d{h}"), Comando::DarEscuadra { heroe: h, tropa: t, cantidad }).de_admin()).aceptada());
    }
    assert!(n.aplicar_en(0, Peticion::nueva("admin", "h", Comando::FijarControlador { heroe: h_ana, controlador: militar::heroe::Controlador::Humano }).de_admin()).aceptada());
    assert!(n.aplicar_en(0, Peticion::nueva("admin", "g", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) }).de_admin()).aceptada());
    assert!(n.aplicar_en(10 * 60_000, Peticion::nueva("ana", "a", Comando::Atacar { heroe: h_ana, objetivo: ObjetivoAtaque::Ejercito(beto), declara_guerra: false })).aceptada());
    (n, h_ana, h_beto)
}

#[tokio::test]
async fn dt_22_al_conectar_antes_del_primer_pulso_el_ticket_llega_una_vez_por_sesion() {
    use nucleo::{AccionReloj, Comando, Peticion};
    use pb::mensaje_para_servidor_de_batalla::Cuerpo;
    let (mut n, _, _) = batalla_pendiente();
    let pausa = Peticion::nueva("admin", "pausa", Comando::Reloj(AccionReloj::Pausar)).de_admin();
    assert!(n.aplicar_en(n.ahora(), pausa).aceptada());
    let w = arrancar_con(n).await;
    for _ in 0..2 {
        let (mut svc, _) = ClientePrueba::entrar(w.srv.direccion, hola("svc:srv", TipoCliente::ClienteServidorBatalla)).await;
        let Cuerpo::Ticket(t) = para_el_servidor(&mut svc).await else { panic!("falta el ticket") };
        svc.enviar(de_batalla(pb::mensaje_de_servidor_de_batalla::Cuerpo::Inicio(pb::InicioBatalla {
            schema_version: 1, battle_id: t.battle_id, ticket_revision: t.ticket_revision, intento_asignacion_id: "sin-asignar".into(),
        }))).await;
        assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.servidor_ajeno");
        svc.cerrar().await;
    }
    w.parar().await;
}

#[tokio::test]
async fn los_mensajes_del_servidor_de_batalla_llegan_por_su_sesion_y_el_nucleo_los_aplica_con_idempotencia() {
    use pb::mensaje_de_servidor_de_batalla::Cuerpo;
    let (n, h_ana, h_beto) = batalla_pendiente();
    let id = n.batallas().next().expect("se abrió").id;
    let uuid = n.uuid_de_batalla(id);
    let escuadras: Vec<u64> = n.batalla(id).unwrap().escuadras_de().map(|e| e.id).collect();
    let w = arrancar_con(n).await;
    let (mut svc, b) = ClientePrueba::entrar(w.srv.direccion, hola("svc:srv", TipoCliente::ClienteServidorBatalla)).await;
    assert!(b.ambitos.is_empty() && b.heroe_id.is_none());
    let pb::mensaje_para_servidor_de_batalla::Cuerpo::Ticket(t) = para_el_servidor(&mut svc).await else { panic!("se esperaba el ticket") };
    assert_eq!((t.battle_id.as_str(), t.ticket_revision), (uuid.as_str(), 0));
    let crear = orden::Cuerpo::CrearHeroe(pb::OrdenCrearHeroe { display_name: "Juez".into(), campamento_id: "camp-0".into(), class_definition_id: "espada_escudo_mediano".into(), genero: String::new(), avatar: None });
    svc.enviar(orden_de("o-svc", crear)).await;
    let r = resultado(&mut svc).await;
    assert_eq!((r.resultado, r.rechazo.unwrap().codigo.as_str()), (pb::Resultado::OrdenRechazada as i32, "no_autorizado"));
    let inicio = |revision| de_batalla(Cuerpo::Inicio(pb::InicioBatalla { schema_version: 1, battle_id: uuid.clone(), ticket_revision: revision, intento_asignacion_id: "a1".into() }));
    let asignacion = de_batalla(Cuerpo::Asignacion(pb::BattleServerAssignment {
        schema_version: 1,
        battle_id: uuid.clone(),
        ticket_revision: 0,
        intento_asignacion_id: "a1".into(),
        instancia: Some(pb::InstanciaDeBatalla { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() }),
        tokens_participante: vec![pb::TokenParticipante { heroe_id: format!("heroe-{h_ana}"), token: "t".into(), expira_en_ms: 99 }],
        ..Default::default()
    }));
    svc.enviar(inicio(0)).await;
    assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.servidor_ajeno");
    svc.enviar(de_batalla(Cuerpo::Inicio(pb::InicioBatalla { schema_version: 1, battle_id: "00000000-0000-0000-0000-000000000000".into(), ticket_revision: 0, intento_asignacion_id: "a1".into() }))).await;
    assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.no_existe");
    svc.enviar(de_batalla(Cuerpo::Inicio(pb::InicioBatalla { schema_version: 2, battle_id: uuid.clone(), ticket_revision: 0, intento_asignacion_id: "a1".into() }))).await;
    assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.invalida");
    svc.enviar(asignacion.clone()).await;
    svc.enviar(asignacion).await;
    svc.enviar(inicio(0)).await;
    svc.enviar(inicio(0)).await;
    for esperado in [pb::Resultado::OrdenAceptada, pb::Resultado::OrdenDuplicada, pb::Resultado::OrdenAceptada, pb::Resultado::OrdenDuplicada] {
        assert_eq!(acuse(&mut svc).await.resultado, esperado as i32, "asignación y inicio se aplican y repetirlos es un duplicado");
    }
    let resultado = pb::BattleResult {
        schema_version: 1,
        battle_id: uuid.clone(),
        result_id: "res-1".into(),
        ticket_revision: 0,
        intento_asignacion_id: "a1".into(),
        inicio_ms: 1_000,
        fin_ms: 61_000,
        ganador: pb::LadoId::Atacante as i32,
        razon: pb::RazonVictoria::ObjetivosCapturados as i32,
        objetivos: vec![pb::ObjetivoResultado { objetivo_id: "bandera".into(), capturado_por: Some(pb::LadoId::Atacante as i32) }],
        por_escuadra: escuadras.iter().map(|e| pb::ResultadoEscuadra { squad_id: format!("esc-{e}"), desplegados: 5, supervivientes_al_cierre: 5, muertos: 0 }).collect(),
        por_heroe: [h_ana, h_beto].iter().map(|h| pb::ResultadoHeroe { heroe_id: format!("heroe-{h}"), participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    };
    let mut mal = resultado.clone();
    mal.por_escuadra[0].squad_id = "cualquiera".into();
    svc.enviar(de_batalla(Cuerpo::Resultado(mal))).await;
    assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.invalida");
    svc.enviar(de_batalla(Cuerpo::Resultado(resultado.clone()))).await;
    assert_eq!(rechazo_del_acuse(&mut svc).await, "batalla.resultado_invalido");
    silencio(&mut svc).await;
    let n = w.parar().await;
    let b = n.batalla(id).unwrap();
    assert_eq!((b.estado, b.asignacion.as_ref().unwrap().servidor.as_str()), (combate::ciclo::EstadoBatalla::EnCurso, "srv"), "el servidor es el de la sesión");
    assert!(b.iniciada_en.is_some() && b.resultado.is_none());
    assert_eq!((n.metricas().ordenes_aceptadas, n.metricas().ordenes_duplicadas), (7 + 2, 2), "las siete preparatorias y los dos mensajes que cambiaron algo; los repetidos son duplicados");
}

fn nucleo_con_batallas() -> Nucleo {
    let mut a = arranque(reticula(30, 30));
    a.reglas.batallas_en_unity = true;
    Nucleo::nuevo(a)
}

#[tokio::test]
async fn srv_01_la_cronica_con_cola_llena_debe_llegar_o_cerrar_la_sesion() {
    let w = arrancar().await;
    let (tx, mut rx) = mpsc::channel(2);
    let (respuesta, bienvenida) = oneshot::channel();
    let identidad = servidor::Identidad { cliente_id: "ana".into(), roles: vec![TipoCliente::ClienteUnity], rol: servidor::RolTecnico::Jugador };
    w.tx.send(ComandoSesion::Conecta { sesion: 777, identidad, hola: hola("ok:ana", TipoCliente::ClienteUnity), difusion: tx, respuesta }).await.unwrap();
    bienvenida.await.unwrap().unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while rx.len() < 2 { tokio::task::yield_now().await; }
    }).await.unwrap();
    let pedir = pb::PedirCronica { peticion_id: "pagina".into(), ..Default::default() };
    w.tx.send(ComandoSesion::Cronica { sesion: 777, pedir }).await.unwrap();
    let (respuesta, barrera) = oneshot::channel();
    w.tx.send(ComandoSesion::Admin(servidor::PeticionAdmin::Estado { respuesta })).await.unwrap();
    barrera.await.unwrap();
    for _ in 0..2 {
        assert!(matches!(rx.recv().await, Some(Difusion::Foto(_))));
    }
    let salida = tokio::time::timeout(std::time::Duration::from_secs(1), rx.recv()).await;
    w.parar().await;
    assert!(matches!(salida, Ok(None) | Ok(Some(Difusion::Cronica(_))) | Ok(Some(Difusion::Cerrar(_)))), "canal abierto sin respuesta: {salida:?}");
}

#[tokio::test]
async fn entre_dos_fronteras_previstas_hay_un_minimo_y_la_pendiente_nueva_sustituye_a_la_anterior() {
    let w = arrancar().await;
    let (mut ana, _) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    let [x20, x30, x40] = [0, 10, 20].map(|d| c(1, 1).x + d);
    let pedir = |x: i64| mc::Cuerpo::PedirFrontera(pb::PedirFrontera { asentamiento_id: String::new(), punto: Some(pb::Punto { x, y: c(1, 1).y }), etapa: 0 });
    async fn prevista(c: &mut ClientePrueba) -> i64 {
        loop {
            if let Some(ms::Cuerpo::FronteraPrevista(f)) = c.esperar().await.cuerpo {
                assert!(!f.zona.is_empty());
                return f.punto.expect("el punto pedido").x;
            }
        }
    }
    ana.enviar(pedir(x20)).await;
    assert_eq!(prevista(&mut ana).await, x20);
    let mut antes = std::time::Instant::now();
    ana.enviar(pedir(x30)).await;
    ana.enviar(pedir(x40)).await;
    let mut llegadas = vec![];
    while llegadas.last() != Some(&x40) {
        llegadas.push(prevista(&mut ana).await);
        assert!(antes.elapsed() >= std::time::Duration::from_millis(200), "no antes del mínimo");
        antes = std::time::Instant::now();
    }
    assert!(llegadas == [x40] || llegadas == [x30, x40], "la de 30.000 se sustituyó o, si el mínimo ya había pasado al llegar, se contestó sola: {llegadas:?}");
    silencio(&mut ana).await;
    w.parar().await;
}

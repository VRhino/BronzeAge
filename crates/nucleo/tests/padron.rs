//! El padrón del chat (Grupos_Y_Chat §6): el núcleo manda a la centralita la ficha de cada sesión de jugador de Unity y la mantiene al día. De extremo a extremo, con el servidor real
//! (WebSocket), el actor del núcleo y la centralita: quién oye a quién por región, plaza, Facción y grupo, el bloqueado que no llega, los amigos conectados y la región de quien anda por
//! el mapa. Sobre el artefacto de mundo real; las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::{campamento, fundar, sitio_rico};
use contrato::v1::{self as pb, mensaje_de_cliente as mc_, mensaje_de_servidor as ms, orden, CanalChat, TipoCliente};
use militar::columna::Politica;
use militar::heroe::Controlador;
use nucleo::proyeccion::ids;
use nucleo::{sesiones, Comando, Nucleo};
use prost_types::{value::Kind, Struct, Value};
use servidor::prueba::{hola, AutenticadorDePrueba, ClientePrueba};
use servidor::{servir, Centralita, Config, LimitesChat, RelojCompartido, Servidor};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

// Los campamentos del mundo acordado y su región: 3 y 9 en la 8, el 0 en la 4 y el 1 en la 3.
const REGION_8: [u32; 2] = [3, 9];
const REGION_4: u32 = 0;
const REGION_3: u32 = 1;

/// Un héroe humano de la cuenta (en minúsculas el nombre) que nace en el campamento `campamento`.
fn heroe(n: &mut Nucleo, nombre: &str, campamento: u32) -> u64 {
    let cuenta = nombre.to_lowercase();
    mc::ok(n, &cuenta.clone(), Comando::CrearHeroe { cuenta, campamento, controlador: Controlador::Humano, nombre: Some(nombre.into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
}

/// El héroe sale de su campamento con su columna, que queda a la puerta, en el mapa (dentro del campamento no tiene región, sino el canal de dentro).
fn fuera(n: &mut Nucleo, cuenta: &str, heroe: u64, campamento: u32) {
    mc::ok(n, cuenta, Comando::SalirDelCampamento { campamento, heroe, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
}

/// El servidor real con el actor del núcleo y la centralita del chat sin límites.
struct Banco {
    srv: Servidor,
    tx: mpsc::Sender<servidor::ComandoSesion>,
    actor: JoinHandle<std::io::Result<Nucleo>>,
    admin: J,
}

async fn arrancar(mut n: Nucleo) -> Banco {
    let reloj = RelojCompartido::nuevo(n.ahora());
    let (tx, rx) = mpsc::channel(1024);
    let nombres = servidor::NombresHeroes::default();
    n.conectar_nombres(nombres.clone());
    let centralita = Centralita::arrancar(LimitesChat::default());
    let actor = sesiones::lanzar_con_red(n, reloj.clone(), rx, None, Some(centralita.clone()));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let srv = servir(listener, tx.clone(), AutenticadorDePrueba, reloj, Config { nombres, centralita: Some(centralita), ..Config::default() }).await;
    let admin = J::entrar(&srv, "admin", TipoCliente::ClienteAdminWeb).await;
    Banco { srv, tx, actor, admin }
}

impl Banco {
    async fn jugador(&self, nombre: &str) -> J {
        J::entrar(&self.srv, &nombre.to_lowercase(), TipoCliente::ClienteUnity).await
    }

    /// Una orden de administración (los parámetros son textos).
    async fn admin(&mut self, id: &str, codigo: &str, parametros: &[(&str, &str)]) {
        let texto = |x: &str| Value { kind: Some(Kind::StringValue(x.into())) };
        let cuerpo = orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(Struct { fields: parametros.iter().map(|(k, v)| ((*k).to_owned(), texto(v))).collect() }) });
        let r = self.admin.orden(id, cuerpo).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{codigo}: {r:?}");
        // El padrón de los repartidores de los demás va con la tanda de pasos, aparte del resultado: se le da un momento.
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    async fn parar(self) {
        drop(self.admin);
        self.srv.detener().await;
        drop(self.tx);
        self.actor.await.unwrap().unwrap();
    }
}

/// Un cliente con lo que va oyendo del chat.
struct J {
    c: ClientePrueba,
    dichos: Vec<String>,
    rechazos: Vec<String>,
    amigos: Vec<(Vec<String>, Vec<String>)>,
    /// El grupo de la última invitación que le llegó en su `HEROE`.
    invitacion: Option<String>,
}

impl J {
    async fn entrar(srv: &Servidor, cuenta: &str, rol: TipoCliente) -> J {
        let (c, _) = ClientePrueba::entrar(srv.direccion, hola(&format!("ok:{cuenta}"), rol)).await;
        J { c, dichos: vec![], rechazos: vec![], amigos: vec![], invitacion: None }
    }

    fn guardar(&mut self, m: pb::MensajeDeServidor) -> Option<pb::ResultadoOrden> {
        match m.cuerpo {
            Some(ms::Cuerpo::Dicho(d)) => self.dichos.push(d.texto),
            Some(ms::Cuerpo::ChatRechazado(r)) => self.rechazos.push(r.codigo),
            Some(ms::Cuerpo::AmigosConectados(a)) => self.amigos.push((a.conectados, a.desconectados)),
            Some(ms::Cuerpo::Resultado(r)) => return Some(r),
            Some(ms::Cuerpo::Delta(d)) => {
                let heroes = d.cambios.iter().filter_map(|c| c.datos.as_ref()).filter_map(|e| if let Some(pb::entidad::Cuerpo::Heroe(h)) = &e.cuerpo { Some(h) } else { None });
                self.invitacion = heroes.flat_map(|h| h.invitaciones_grupo.iter()).map(|i| i.grupo_id.clone()).last().or(self.invitacion.take());
            }
            _ => {}
        }
        None
    }

    /// Lee lo que llegue en los próximos 300 ms.
    async fn recoger(&mut self) {
        while let Ok(Some(m)) = tokio::time::timeout(Duration::from_millis(300), self.c.recibir()).await {
            self.guardar(m);
        }
    }

    async fn orden(&mut self, id: &str, cuerpo: orden::Cuerpo) -> pb::ResultadoOrden {
        self.c.enviar(mc_::Cuerpo::Orden(pb::Orden { peticion_id: id.into(), cuerpo: Some(cuerpo), ..Default::default() })).await;
        loop {
            let m = self.c.esperar().await;
            if let Some(r) = self.guardar(m) {
                assert_eq!(r.peticion_id, id);
                return r;
            }
        }
    }

    async fn ok(&mut self, id: &str, cuerpo: orden::Cuerpo) {
        let r = self.orden(id, cuerpo).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{id}: {r:?}");
    }

    async fn hablar(&mut self, canal: CanalChat, texto: &str) {
        self.c.enviar(mc_::Cuerpo::Hablar(pb::Hablar { canal: canal as i32, destino_heroe_id: String::new(), texto: texto.into() })).await;
    }

    /// Lo que se ha oído hasta ahora (y lo olvida).
    async fn oye(&mut self) -> Vec<String> {
        self.recoger().await;
        std::mem::take(&mut self.dichos)
    }

    async fn rechazos(&mut self) -> Vec<String> {
        self.recoger().await;
        std::mem::take(&mut self.rechazos)
    }

    async fn amigos(&mut self) -> Vec<(Vec<String>, Vec<String>)> {
        self.recoger().await;
        std::mem::take(&mut self.amigos)
    }
}

// ───────────────────────────── Región y plaza ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dos_en_la_misma_region_se_oyen_y_uno_de_otra_no_y_dentro_de_una_plaza_se_oye_la_plaza() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    // Eva, Beto y Dani salen al mapa; Ana y Cris se quedan dentro de su campamento (sin región) hasta entrar en la plaza.
    let (ana, beto, eva) = (heroe(&mut n, "Ana", REGION_8[0]), heroe(&mut n, "Beto", REGION_8[1]), heroe(&mut n, "Eva", REGION_8[0]));
    let (cris, dani) = (heroe(&mut n, "Cris", REGION_4), heroe(&mut n, "Dani", REGION_3));
    for (cuenta, h, c) in [("eva", eva, REGION_8[0]), ("beto", beto, REGION_8[1]), ("dani", dani, REGION_3)] {
        fuera(&mut n, cuenta, h, c);
    }
    let sitio = sitio_rico(&n, &m.0, 2, 1);
    let plaza = fundar(&mut n, "fundador", 1, sitio);
    let mut b = arrancar(n).await;
    let (mut ana_c, mut beto_c, mut cris_c, mut dani_c) = (b.jugador("Ana").await, b.jugador("Beto").await, b.jugador("Cris").await, b.jugador("Dani").await);
    let mut eva_c = b.jugador("Eva").await;

    // La región: Eva y Beto (8) se oyen; Dani (3), no; ni Ana ni Cris, dentro de un campamento.
    eva_c.hablar(CanalChat::CanalRegion, "uno").await;
    assert_eq!(eva_c.oye().await, ["uno"]);
    assert_eq!(beto_c.oye().await, ["uno"]);
    assert_eq!((ana_c.oye().await, cris_c.oye().await, dani_c.oye().await), (vec![], vec![], vec![]));

    // Ana y Cris entran en la plaza: dejan de tener la región (Ana no puede hablar en ella) y tienen la plaza, que Beto (en el mapa) no oye.
    for (k, h) in [ana, cris].into_iter().enumerate() {
        b.admin(&format!("colocar{k}"), "colocar_heroe", &[("heroe_id", &ids::heroe(h)), ("ubicacion", &ids::asentamiento(plaza))]).await;
    }
    ana_c.hablar(CanalChat::CanalRegion, "dos").await;
    assert_eq!(ana_c.rechazos().await, ["chat.sin_canal"]);
    ana_c.hablar(CanalChat::CanalPlaza, "tres").await;
    assert_eq!(cris_c.oye().await, ["tres"]);
    assert_eq!((beto_c.oye().await, dani_c.oye().await, ana_c.oye().await), (vec![], vec![], vec!["tres".to_owned()]));
    // Y Beto sigue en su región, que no oye a quien está dentro.
    beto_c.hablar(CanalChat::CanalRegion, "cuatro").await;
    assert_eq!((beto_c.oye().await, ana_c.oye().await, cris_c.oye().await), (vec!["cuatro".to_owned()], vec![], vec![]));
    b.parar().await;
}

/// Dentro de un campamento de mercenarios (también un pueblo o una avanzada) se habla por el canal de dentro, que es de ese sitio, y no por la región (Víctor 2026-12-16).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dentro_de_un_campamento_se_oye_el_campamento_y_no_la_region() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (_eli, _fede) = (heroe(&mut n, "Eli", REGION_4), heroe(&mut n, "Fede", REGION_4));
    let gus = heroe(&mut n, "Gus", REGION_4);
    let _hugo = heroe(&mut n, "Hugo", REGION_8[0]);
    // Gus, a la puerta del mismo campamento: en el mapa, en su región
    fuera(&mut n, "gus", gus, REGION_4);
    let mut b = arrancar(n).await;
    let (mut eli_c, mut fede_c, mut gus_c, mut hugo_c) = (b.jugador("Eli").await, b.jugador("Fede").await, b.jugador("Gus").await, b.jugador("Hugo").await);

    eli_c.hablar(CanalChat::CanalPlaza, "dentro").await;
    assert_eq!((eli_c.oye().await, fede_c.oye().await), (vec!["dentro".to_owned()], vec!["dentro".to_owned()]));
    // ni quien está fuera, a la puerta, ni quien está dentro de otro campamento
    assert_eq!((gus_c.oye().await, hugo_c.oye().await), (vec![], vec![]));
    eli_c.hablar(CanalChat::CanalRegion, "fuera").await;
    assert_eq!(eli_c.rechazos().await, ["chat.sin_canal"]);
    gus_c.hablar(CanalChat::CanalRegion, "region").await;
    assert_eq!((eli_c.oye().await, fede_c.oye().await, gus_c.oye().await), (vec![], vec![], vec!["region".to_owned()]));
    b.parar().await;
}

// ───────────────────────────── La región de quien anda ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn la_region_de_una_columna_que_anda_se_pone_al_dia_sin_tocar_al_heroe() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (ana, beto) = (heroe(&mut n, "Ana", REGION_8[0]), heroe(&mut n, "Beto", REGION_8[1]));
    let cris = heroe(&mut n, "Cris", REGION_4);
    for (cuenta, h, c) in [("ana", ana, REGION_8[0]), ("beto", beto, REGION_8[1]), ("cris", cris, REGION_4)] {
        fuera(&mut n, cuenta, h, c);
    }
    let columna = n.heroe(ana).and_then(|h| h.columna).expect("sale con su columna");
    let destino = campamento(&m.0, REGION_4 as usize);
    mc::ok(&mut n, "ana", Comando::MarcharA { ejercito: columna, destino });
    let (t0, fin) = (n.ahora(), n.ejercito(columna).and_then(|e| e.plan.fin()).expect("la columna marcha"));
    let mut b = arrancar(n).await;
    let (mut ana_c, mut beto_c, mut cris_c) = (b.jugador("Ana").await, b.jugador("Beto").await, b.jugador("Cris").await);

    ana_c.hablar(CanalChat::CanalRegion, "sale").await;
    assert_eq!((ana_c.oye().await, beto_c.oye().await, cris_c.oye().await), (vec!["sale".to_owned()], vec!["sale".to_owned()], vec![]));

    // El reloj corre hasta que llega (unos 3 s de pared). Ningún paso toca a Ana: solo el reloj mueve su columna.
    let factor = (fin - t0) / 3;
    b.admin.ok("factor", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(factor.max(1_000)), hasta_ms: None })).await;
    let mut llego = false;
    for k in 0..20 {
        cris_c.hablar(CanalChat::CanalRegion, &format!("ping{k}")).await;
        llego = !ana_c.oye().await.is_empty();
        if llego {
            break;
        }
    }
    assert!(llego, "Ana llegó a la región 4 y no la oye");
    assert_eq!(beto_c.oye().await.iter().filter(|t| t.starts_with("ping")).count(), 0, "Beto sigue en la 8");
    b.parar().await;
}

// ───────────────────────────── Facción, grupo y bloqueo ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn la_faccion_y_el_grupo_oyen_donde_esten_y_el_bloqueado_no_llega() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (ana_id, _beto, cris_id) = (heroe(&mut n, "Ana", REGION_8[0]), heroe(&mut n, "Beto", REGION_8[1]), heroe(&mut n, "Cris", REGION_4));
    let mut b = arrancar(n).await;
    let (mut ana, mut beto, mut cris) = (b.jugador("Ana").await, b.jugador("Beto").await, b.jugador("Cris").await);

    // Ana (región 8) y Cris (región 4) son de la misma Facción: se oyen por ella aunque no compartan región; Beto, sin Facción, no.
    for (k, h) in [ana_id, cris_id].into_iter().enumerate() {
        b.admin(&format!("faccion{k}"), "fijar_faccion_de_heroe", &[("heroe_id", &ids::heroe(h)), ("faccion_id", &ids::faccion(9))]).await;
    }
    ana.hablar(CanalChat::CanalFaccion, "faccion").await;
    assert_eq!((cris.oye().await, beto.oye().await), (vec!["faccion".to_owned()], vec![]));
    beto.hablar(CanalChat::CanalFaccion, "sin faccion").await;
    assert_eq!(beto.rechazos().await, ["chat.sin_canal"]);

    // Ana invita a Beto y él acepta: el grupo, que no es de región ni de Facción, solo lo oyen ellos dos.
    ana.ok("invita", orden::Cuerpo::InvitarAGrupo(pb::OrdenInvitarAGrupo { nombre: "Beto".into() })).await;
    beto.recoger().await;
    let grupo_id = beto.invitacion.clone().expect("la invitación llega a su HEROE");
    beto.ok("acepta", orden::Cuerpo::ResponderInvitacionGrupo(pb::OrdenResponderInvitacionGrupo { grupo_id, si: true })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    ana.hablar(CanalChat::CanalGrupo, "grupo").await;
    assert_eq!((beto.oye().await, cris.oye().await), (vec!["grupo".to_owned()], vec![]));
    cris.hablar(CanalChat::CanalGrupo, "sin grupo").await;
    assert_eq!(cris.rechazos().await, ["chat.sin_canal"]);
    let _ = ana.oye().await;

    // Cris bloquea a Ana: ya no le llega nada suyo, y ella no se entera; lo de los demás le sigue llegando.
    cris.ok("bloquea", orden::Cuerpo::Bloquear(pb::OrdenBloquear { nombre: "Ana".into() })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    ana.hablar(CanalChat::CanalFaccion, "bloqueada").await;
    assert_eq!((cris.oye().await, ana.oye().await, ana.rechazos().await), (vec![], vec!["bloqueada".to_owned()], vec![]));
    cris.hablar(CanalChat::CanalFaccion, "bloqueador").await;
    assert_eq!((ana.oye().await, cris.oye().await), (vec![], vec!["bloqueador".to_owned()]));
    b.parar().await;
}

// ───────────────────────────── Amigos ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn los_amigos_conectados_llegan_al_entrar_y_al_hacerse_amigos() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (ana, beto) = (heroe(&mut n, "Ana", REGION_8[0]), heroe(&mut n, "Beto", REGION_8[1]));
    let (cris, dani) = (heroe(&mut n, "Cris", REGION_4), heroe(&mut n, "Dani", REGION_3));
    mc::ok(&mut n, "ana", Comando::PedirAmistad { heroe: ana, nombre: "Beto".into() });
    mc::ok(&mut n, "beto", Comando::ResponderAmistad { heroe: beto, de: ana, si: true });
    let b = arrancar(n).await;

    // Beto entra primero y no tiene a nadie conectado; cuando entra Ana, cada uno ve al otro.
    let mut beto_c = b.jugador("Beto").await;
    assert_eq!(beto_c.amigos().await, [(vec![], vec![])]);
    let mut ana_c = b.jugador("Ana").await;
    assert_eq!(ana_c.amigos().await, [(vec![ids::heroe(beto)], vec![])]);
    assert_eq!(beto_c.amigos().await, [(vec![ids::heroe(ana)], vec![])]);

    // Cris y Dani se hacen amigos con los dos conectados: la lista nueva les llega sin reconectar.
    let (mut cris_c, mut dani_c) = (b.jugador("Cris").await, b.jugador("Dani").await);
    cris_c.ok("pide", orden::Cuerpo::PedirAmistad(pb::OrdenPedirAmistad { nombre: "Dani".into() })).await;
    dani_c.ok("acepta", orden::Cuerpo::ResponderAmistad(pb::OrdenResponderAmistad { heroe_id: ids::heroe(cris), si: true })).await;
    assert_eq!(cris_c.amigos().await, [(vec![], vec![]), (vec![ids::heroe(dani)], vec![])]);
    assert_eq!(dani_c.amigos().await, [(vec![], vec![]), (vec![ids::heroe(cris)], vec![])]);

    // Beto se va: Ana lo ve desconectado.
    drop(beto_c);
    assert_eq!(ana_c.amigos().await, [(vec![], vec![ids::heroe(beto)])]);
    b.parar().await;
}

// ───────────────────────────── Batalla ─────────────────────────────

/// Un asedio de F1 a la plaza de F2 con dos defensores humanos que se han unido (`Beto` y `Carla`, residentes y dentro), y `Dani`, que no combate. Devuelve el núcleo y los defensores.
fn asedio(m: &comun::real::M) -> (Nucleo, [u64; 2]) {
    use base::{Punto, MS_POR_MINUTO};
    use militar::catalogo::Tropa;
    use militar::heroe::Residencia;
    use militar::presencia::Ubicacion;
    const DIA: i64 = 24 * 60 * MS_POR_MINUTO;
    let mut n = mc::nucleo_con(m, |r| r.batallas_en_unity = true);
    let (pa, pb) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, 2));
    let (_, b) = (fundar(&mut n, "fundador_a", 1, pa), fundar(&mut n, "fundador_b", 2, pb));
    for plaza in [b] {
        mc::ok(&mut n, "admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        for r in asentamiento::recurso::TODOS {
            mc::ok(&mut n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 500_000 });
        }
    }
    n.avanzar_hasta(DIA + 30_000);
    n.avanzar_hasta(n.protegida_hasta(b).unwrap_or(0).max(n.ahora()));
    let cerca = (0..m.0.campamentos().len()).min_by_key(|&i| campamento(&m.0, i).dist2(pb)).unwrap() as u32;
    let defensor = |n: &mut Nucleo, nombre: &str| {
        let h = heroe(n, nombre, cerca);
        let cuenta = nombre.to_lowercase();
        mc::ok(n, "admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(2) });
        mc::ok(n, "admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(b as u32)) });
        mc::ok(n, "admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(b as u32) });
        let milicia = Tropa::MiliciaLanceros;
        let escuadra = mc::ok(n, "admin", Comando::DarEscuadra { heroe: h, tropa: milicia, cantidad: militar::Reglas::cargar().tropas.tropa(milicia).unidades }).creadas[0];
        let loadout = n.heroe(h).unwrap().heroe.loadouts[0].id;
        mc::ok(n, &cuenta, Comando::GuardarLoadout { heroe: h, loadout: Some(loadout), nombre: "Default".into(), escuadras: vec![escuadra], activo: Some(true) });
        h
    };
    let defensores = [defensor(&mut n, "Beto"), defensor(&mut n, "Carla")];
    let t = n.ahora();
    let ejercito = n.crear_ejercito(t, "atacante", 1, Punto::new(pb.x + 1_000, pb.y), 500, 350_000).unwrap();
    let lider = n.ejercito(ejercito).unwrap().columna.lider;
    for tropa in [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto] {
        mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: militar::Reglas::cargar().tropas.tropa(tropa).unidades });
    }
    mc::ok(&mut n, "atacante", Comando::Atacar { heroe: lider, objetivo: nucleo::ObjetivoAtaque::Asentamiento(b), declara_guerra: true });
    let batalla = n.batallas_activas().next().expect("el asedio abre una batalla").id;
    for h in defensores {
        let cuenta = n.estado().militar.nombres[&h].to_lowercase();
        mc::ok(&mut n, &cuenta, Comando::UnirseABatalla { heroe: h, batalla, lado: None, escuadras: vec![] });
    }
    (n, defensores)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quien_combate_oye_la_batalla_y_su_bando_y_deja_de_tener_region_y_plaza() {
    let m = con_mundo!();
    let (mut n, _) = asedio(m);
    let _ = heroe(&mut n, "Dani", REGION_3);
    let b = arrancar(n).await;
    let (mut beto, mut carla, mut dani) = (b.jugador("Beto").await, b.jugador("Carla").await, b.jugador("Dani").await);

    beto.hablar(CanalChat::CanalBatalla, "batalla").await;
    beto.hablar(CanalChat::CanalBando, "bando").await;
    assert_eq!(carla.oye().await, ["batalla", "bando"]);
    assert_eq!((beto.oye().await, dani.oye().await), (vec!["batalla".to_owned(), "bando".to_owned()], vec![]));
    // En batalla no hay región ni plaza (y el que no combate no tiene batalla).
    beto.hablar(CanalChat::CanalRegion, "region").await;
    beto.hablar(CanalChat::CanalPlaza, "plaza").await;
    dani.hablar(CanalChat::CanalBatalla, "batalla").await;
    assert_eq!((beto.rechazos().await, dani.rechazos().await), (vec!["chat.sin_canal".to_owned(); 2], vec!["chat.sin_canal".to_owned()]));
    b.parar().await;
}

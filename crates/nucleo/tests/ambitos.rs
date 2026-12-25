mod comun;

use asentamiento::Recurso::*;
use base::{Instante, Punto, MS_POR_MINUTO};
use comun::sesion::*;
use comun::*;
use contrato::v1::{self as pb, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden, DecisionReanudacion as D, TipoCliente};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::Mundo;
use nucleo::proyeccion::ids;
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Resultado};
use prost_types::{value::Kind, Struct, Value};
use rutas::Rutas;
use servidor::prueba::{hola, ClientePrueba};
use std::sync::Arc;

type M = (Arc<Mundo>, Arc<Rutas>);

fn mundo() -> Option<&'static M> {
    comun::real::mundo()
}

macro_rules! con_mundo {
    () => {
        match mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn sitio_rico(n: &Nucleo, m: &Mundo, faccion: u32) -> Punto {
    let p0 = m.campamentos()[0].posicion.unwrap();
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(Punto::new(p0.x, p0.y), r as i64, g);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento 0");
}

struct Aldea {
    n: Nucleo,
    plaza: u64,
    ana: u64,
    dora: u64,
    beto: u64,
    gus: u64,
    peticiones: u64,
}

impl Aldea {
    fn ok(&mut self, actor: &str, c: Comando) -> nucleo::Respuesta {
        self.peticiones += 1;
        let p = Peticion::nueva(actor, &format!("prep{}", self.peticiones), c);
        let t = self.n.ahora();
        let r = self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
        r
    }

    fn heroe(&mut self, cuenta: &str, faccion: u32, plaza: Option<u64>) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        if let Some(a) = plaza {
            self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(a as u32)) });
            self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(a as u32) });
            if comun::sin_gobernador_dentro(&self.n, a) {
                comun::gobierna(&mut self.n, a, h);
            }
        }
        h
    }
}

fn aldea(m: &M, ajustes: Ajustes, provisiones: bool) -> Aldea {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let n = Nucleo::nuevo(Arranque { reglas, ajustes, semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
    let mut x = Aldea { n, plaza: 0, ana: 0, dora: 0, beto: 0, gus: 0, peticiones: 0 };
    let sitio = sitio_rico(&x.n, &m.0, 1);
    let columna = x.n.crear_ejercito(0, "fundador", 1, sitio, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarCaravanaFundacion { ejercito: columna });
    x.plaza = x.ok("fundador", Comando::Fundar { ejercito: columna, calle: None }).creadas[0];
    comun::fundador_sale(&mut x.n, x.plaza);
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: x.plaza, pausada: true });
    for r in [Madera, Piedra, Oro, Trigo].into_iter().filter(|_| provisiones) {
        x.ok("admin", Comando::DarRecursos { asentamiento: x.plaza, recurso: r, cantidad: 300_000 });
    }
    let plaza = x.plaza;
    x.ana = x.heroe("ana", 1, Some(plaza));
    x.dora = x.heroe("dora", 1, Some(plaza));
    x.beto = x.heroe("beto", 1, None);
    x.gus = x.heroe("gus", 2, None);
    let ahora = x.n.ahora();
    x.n.avanzar_hasta((ahora / MS_POR_MINUTO + 1) * MS_POR_MINUTO + 1_000);
    x
}

fn ambito(a: &Option<pb::Ambito>) -> String {
    let a = a.as_ref().expect("un ámbito");
    format!("{}:{}", pb::AmbitoTipo::try_from(a.tipo).unwrap().as_str_name().trim_start_matches("AMBITO_"), a.id)
}

fn etiqueta(m: &ms::Cuerpo) -> String {
    match m {
        ms::Cuerpo::Foto(f) => format!("foto {}", ambito(&f.ambito)),
        ms::Cuerpo::Delta(d) => format!("delta {}", ambito(&d.ambito)),
        ms::Cuerpo::Revocado(r) => format!("revocado {}", ambito(&r.ambito)),
        ms::Cuerpo::Resultado(_) => "resultado".into(),
        ms::Cuerpo::Aviso(a) => format!("aviso {}", a.codigo),
        otro => format!("{otro:?}"),
    }
}

fn etiquetas(ms: &[ms::Cuerpo]) -> Vec<String> {
    ms.iter().map(etiqueta).collect()
}

async fn siguientes(c: &mut ClientePrueba, n: usize) -> Vec<ms::Cuerpo> {
    let mut v = Vec::new();
    for _ in 0..n {
        v.push(c.esperar().await.cuerpo.expect("un mensaje con cuerpo"));
    }
    v
}

async fn pendiente(c: &mut ClientePrueba) -> Vec<ms::Cuerpo> {
    let (previos, r) = dar_todo(c, "barrera", orden::Cuerpo::EstacionarEjercito(pb::OrdenEstacionarEjercito { ejercito_id: "ej-999999".into() })).await;
    assert_eq!(rechazo(&r), "ejercito.desconocido");
    previos
}

fn foto_de(m: &ms::Cuerpo) -> &pb::Foto {
    let ms::Cuerpo::Foto(f) = m else { panic!("se esperaba una Foto: {m:?}") };
    f
}

fn delta_de(m: &ms::Cuerpo) -> &pb::Delta {
    let ms::Cuerpo::Delta(d) = m else { panic!("se esperaba una Delta: {m:?}") };
    d
}

fn plazas(entidades: impl Iterator<Item = Option<pb::entidad::Cuerpo>>) -> Vec<String> {
    entidades.filter_map(|e| if let Some(pb::entidad::Cuerpo::Asentamiento(a)) = e { Some(a.id) } else { None }).collect()
}

fn plazas_de_foto(f: &pb::Foto) -> Vec<String> {
    plazas(f.entidades.iter().map(|e| e.cuerpo.clone()))
}

fn plazas_de_delta(d: &pb::Delta) -> Vec<String> {
    plazas(d.cambios.iter().filter_map(|c| c.datos.clone()).map(|e| e.cuerpo))
}

fn hola_con(cliente: &str, tipo: TipoCliente, conocidas: &[(&str, u64)]) -> pb::Hola {
    let mut h = hola(&format!("ok:{cliente}"), tipo);
    h.versiones_conocidas.extend(conocidas.iter().map(|(k, v)| ((*k).to_owned(), *v)));
    h
}

fn texto(x: &str) -> Value {
    Value { kind: Some(Kind::StringValue(x.into())) }
}

fn admin(codigo: &str, parametros: &[(&str, &str)]) -> orden::Cuerpo {
    orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(Struct { fields: parametros.iter().map(|(k, v)| ((*k).to_owned(), texto(v))).collect() }) })
}

fn colocar(heroe: u64, sitio: &str) -> orden::Cuerpo {
    admin("colocar_heroe", &[("heroe_id", &ids::heroe(heroe)), ("ubicacion", sitio)])
}

fn calibrar_reserva(plaza: u64, valor: i64) -> orden::Cuerpo {
    orden::Cuerpo::CalibrarReservaManual(pb::OrdenCalibrarReservaManual { asentamiento_id: ids::asentamiento(plaza), recurso: "trigo".into(), valor })
}

fn dar_madera(plaza: u64, cantidad: i64) -> orden::Cuerpo {
    let campos = [("asentamiento_id", texto(&ids::asentamiento(plaza))), ("recurso", texto("madera")), ("cantidad", Value { kind: Some(Kind::NumberValue(cantidad as f64)) })];
    orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: "dar_recursos".into(), parametros: Some(Struct { fields: campos.into_iter().map(|(k, v)| (k.to_owned(), v)).collect() }) })
}

#[tokio::test]
async fn cada_sesion_abre_los_ambitos_que_le_corresponden_y_ninguno_mas() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (plaza, as_, camp) = (x.plaza, ids::asentamiento(x.plaza), ids::campamento(0));
    let (h_ana, h_dora, h_beto, h_gus) = (ids::heroe(x.ana), ids::heroe(x.dora), ids::heroe(x.beto), ids::heroe(x.gus));
    let w = arrancar_con(x.n).await;

    let (_, b, mensajes) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!((b.heroe_id.as_deref(), b.faccion_id.as_deref()), (Some(h_ana.as_str()), Some("f-1")));
    assert_eq!(etiquetas(&mensajes), [format!("foto HEROE:{h_ana}"), "foto FACCION:f-1".into(), format!("foto ASENTAMIENTO:{as_}")]);
    assert!(b.ambitos.iter().all(|a| a.decision == D::ReanudaConFoto as i32));
    assert_eq!(plazas_de_foto(foto_de(&mensajes[2])), [as_.as_str()]);
    let (_, b, mensajes) = w.conectar(hola_con("dora", TipoCliente::ClienteBot, &[])).await;
    assert_eq!((b.heroe_id.as_deref(), etiquetas(&mensajes)), (Some(h_dora.as_str()), vec![format!("foto HEROE:{h_dora}"), "foto FACCION:f-1".into(), format!("foto ASENTAMIENTO:{as_}")]), "un bot, igual que un jugador");

    let (_, _, mensajes) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!(etiquetas(&mensajes), [format!("foto HEROE:{h_beto}"), "foto FACCION:f-1".into(), format!("foto CAMPAMENTO:{camp}")]);
    let (_, _, mensajes) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!(etiquetas(&mensajes), [format!("foto HEROE:{h_gus}"), "foto FACCION:f-2".into(), format!("foto CAMPAMENTO:{camp}")]);

    let (_, b, mensajes) = w.conectar(hola_con("admin", TipoCliente::ClienteAdminWeb, &[])).await;
    assert_eq!((b.heroe_id, etiquetas(&mensajes)), (None, vec!["foto ADMIN:".to_owned()]));
    assert!(plazas_de_foto(foto_de(&mensajes[0])).contains(&as_));
    let (_, b, mensajes) = w.conectar(hola("svc:srv", TipoCliente::ClienteServidorBatalla)).await;
    assert!(b.ambitos.is_empty() && mensajes.is_empty() && b.heroe_id.is_none());

    let (_, b, mensajes) = w.conectar(hola_con("nueva", TipoCliente::ClienteUnity, &[])).await;
    assert!(b.heroe_id.is_none() && b.faccion_id.is_none() && b.ambitos.is_empty() && mensajes.is_empty());
    let cero = b.campamentos_para_elegir.iter().find(|c| c.campamento_id == camp).expect("el campamento 0");
    assert_eq!((cero.residentes, cero.eligieron_como_inicial), (2, 4));
    assert_eq!(b.campamentos_para_elegir.len(), mundo().unwrap().0.campamentos().len());

    let ajenos = [(format!("ASENTAMIENTO:{as_}"), 1), ("ADMIN:".to_owned(), 1), ("FACCION:f-1".to_owned(), 1), (format!("HEROE:{h_ana}"), 1)];
    let conocidas: Vec<(&str, u64)> = ajenos.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let (_, b, mensajes) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &conocidas)).await;
    let abiertos: Vec<String> = b.ambitos.iter().map(|a| ambito(&a.ambito)).collect();
    assert_eq!(abiertos, [format!("HEROE:{h_gus}"), "FACCION:f-2".into(), format!("CAMPAMENTO:{camp}")]);
    assert!(b.ambitos.iter().all(|a| a.decision == D::ReanudaConFoto as i32) && mensajes.len() == 3);
    let n = w.parar().await;
    assert!(n.estado().asentamientos.contains_key(&plaza));
}

#[tokio::test]
async fn el_heroe_nuevo_abre_su_ambito_en_caliente_y_gana_la_faccion_cuando_se_la_dan() {
    let m = con_mundo!();
    let w = arrancar_con(aldea(m, Ajustes::default(), true).n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut nueva, b, _) = w.conectar(hola_con("nueva", TipoCliente::ClienteUnity, &[])).await;
    assert!(b.ambitos.is_empty());

    let crear = orden::Cuerpo::CrearHeroe(pb::OrdenCrearHeroe { display_name: "Nueva".into(), campamento_id: ids::campamento(0), class_definition_id: "espada_escudo_mediano".into(), genero: "femenino".into(), avatar: None });
    nueva.enviar(orden_de("c1", crear)).await;
    let (mut previos, mut nombres) = (Vec::new(), Vec::new());
    let r = loop {
        let m = nueva.esperar().await;
        nombres.push(m.nombres_heroes);
        match m.cuerpo.unwrap() {
            ms::Cuerpo::Resultado(r) => break r,
            c => previos.push(c),
        }
    };
    let heroe = r.creadas[0].id.clone();
    assert_eq!(nombres[0], [(heroe.clone(), "Nueva".to_owned())].into());
    assert!(nombres[1..].iter().all(|n| !n.contains_key(&heroe)), "{nombres:?}");
    assert_eq!(etiquetas(&previos), [format!("foto HEROE:{heroe}"), format!("foto CAMPAMENTO:{}", ids::campamento(0))]);
    assert!(
        matches!(
            foto_de(&previos[0]).entidades[..],
            [
                pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Heroe(_)) },
                pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Escuadron(_)) },
                pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Escuadron(_)) },
                pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::Escuadron(_)) },
                pb::Entidad { cuerpo: Some(pb::entidad::Cuerpo::EstadoTecnologia(_)) }
            ]
        ),
        "su ámbito es su héroe recién nacido, sin Facción, con sus tres levas, y lo público de la tecnología (6G)"
    );

    let (_, r) = dar(&mut nueva, "c2", admin("fijar_faccion_de_heroe", &[("heroe_id", &heroe), ("faccion_id", "f-1")])).await;
    assert_eq!(rechazo(&r), "no_autorizado");
    let (_, r) = dar(&mut admin_c, "c3", admin("fijar_faccion_de_heroe", &[("heroe_id", &heroe), ("faccion_id", "f-1")])).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (foto, delta) = (nueva.esperar().await, nueva.esperar().await);
    assert_eq!(etiquetas(&[foto.cuerpo.clone().unwrap(), delta.cuerpo.clone().unwrap()]), ["foto FACCION:f-1".to_owned(), format!("delta HEROE:{heroe}")]);
    assert!(foto.nombres_heroes.is_empty() && delta.nombres_heroes.is_empty());
    let resto = pendiente(&mut nueva).await;
    assert_eq!(etiquetas(&resto), [format!("delta CAMPAMENTO:{}", ids::campamento(0))], "el tablón de dentro cuenta a la Facción que ha ganado gente");

    w.parar().await;
}

#[tokio::test]
async fn al_perder_un_derecho_llega_revocado_y_al_ganar_otro_su_foto_con_las_ordenes_del_contrato_y_las_de_administracion() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (plaza, as_, camp, h_ana) = (x.plaza, ids::asentamiento(x.plaza), ids::campamento(0), ids::heroe(x.ana));
    let ana_id = x.ana;
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, _, mensajes) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!(mensajes.len(), 3);

    let (_, r) = dar(&mut admin_c, "a1", colocar(ana_id, &camp)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let recibidos = siguientes(&mut ana, 3).await;
    assert_eq!(etiquetas(&recibidos), [format!("revocado ASENTAMIENTO:{as_}"), format!("foto CAMPAMENTO:{camp}"), format!("delta HEROE:{h_ana}")], "el héroe cambió de sitio: su ficha viaja tras los derechos");
    let ms::Cuerpo::Revocado(rev) = &recibidos[0] else { unreachable!() };
    assert_eq!(rev.motivo, "sin_derecho");
    assert!(pendiente(&mut ana).await.is_empty());

    let (_, r) = dar(&mut admin_c, "a2", colocar(ana_id, &as_)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let recibidos = siguientes(&mut ana, 3).await;
    assert_eq!(etiquetas(&recibidos), [format!("revocado CAMPAMENTO:{camp}"), format!("foto ASENTAMIENTO:{as_}"), format!("delta HEROE:{h_ana}")]);
    assert_eq!(plazas_de_foto(foto_de(&recibidos[1])), [as_.as_str()]);

    let salir = orden::Cuerpo::SalirAlMundo(pb::OrdenSalirAlMundo { asentamiento_id: as_.clone(), heroe_id: h_ana.clone(), escuadron_ids: vec![], carga: None });
    let (previos, r) = dar_todo(&mut ana, "s1", salir).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(etiquetas(&previos), [format!("revocado ASENTAMIENTO:{as_}"), format!("delta HEROE:{h_ana}"), "delta FACCION:f-1".to_owned()], "la plaza, tocada porque su guarnición sale, viaja en resumen a su Facción");
    let entrar = orden::Cuerpo::EntrarEnAsentamiento(pb::OrdenEntrarEnAsentamiento { asentamiento_id: as_.clone(), heroe_id: h_ana.clone() });
    let (previos, r) = dar_todo(&mut ana, "s2", entrar).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert!(etiquetas(&previos).contains(&format!("foto ASENTAMIENTO:{as_}")), "{:?}", etiquetas(&previos));

    let (_, r) = dar(&mut admin_c, "a3", admin("fijar_faccion_de_heroe", &[("heroe_id", &h_ana), ("faccion_id", "f-2")])).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let recibidos = siguientes(&mut ana, 4).await;
    assert_eq!(etiquetas(&recibidos), ["revocado FACCION:f-1".to_owned(), format!("revocado ASENTAMIENTO:{as_}"), "foto FACCION:f-2".to_owned(), format!("delta HEROE:{h_ana}")]);
    assert!(pendiente(&mut ana).await.is_empty());
    let n = w.parar().await;
    assert_eq!(n.estado().asentamientos[&plaza].faccion, 1);
}

#[tokio::test]
async fn al_reconectar_cada_ambito_se_reanuda_sin_novedad_con_deltas_o_con_foto() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (plaza, as_, h_ana, ana_id) = (x.plaza, ids::asentamiento(x.plaza), ids::heroe(x.ana), x.ana);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (_ana, b, _) = w.conectar(hola_con("ana", TipoCliente::ClienteBot, &[])).await;
    let (k_heroe, k_faccion, k_plaza) = (format!("HEROE:{h_ana}"), "FACCION:f-1".to_owned(), format!("ASENTAMIENTO:{as_}"));
    let v = b.ambitos[0].version_actual;
    assert!(b.ambitos.iter().all(|a| a.version_actual == v));
    let vi = b.ambitos[2].version_interior_actual;
    assert!(b.ambitos[..2].iter().all(|a| a.version_interior_actual == 0), "solo ASENTAMIENTO lleva secuencia interior");
    let conoce = |v: u64| {
        let mut h = hola_con("ana", TipoCliente::ClienteBot, &[(&k_heroe, v), (&k_faccion, v), (&k_plaza, v)]);
        h.versiones_interiores_conocidas.insert(k_plaza.clone(), vi);
        h.versiones_interiores_conocidas.insert(format!("PROPIA:{as_}"), vi);
        h
    };
    let decisiones = |b: &pb::Bienvenida| b.ambitos.iter().map(|a| a.decision).collect::<Vec<_>>();

    let (mut ana, b, mensajes) = w.conectar(conoce(v)).await;
    assert_eq!(decisiones(&b), [D::ReanudaSinNovedad as i32; 3]);
    assert!(mensajes.is_empty());
    silencio(&mut ana).await;

    let (_, r) = dar(&mut admin_c, "r1", dar_madera(plaza, 1_000)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_, r) = dar(&mut admin_c, "r2", dar_madera(plaza, 2_000)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_ana, b, mensajes) = w.conectar(conoce(v)).await;
    assert_eq!(decisiones(&b), [D::ReanudaSinNovedad as i32, D::ReanudaConDeltas as i32, D::ReanudaConDeltas as i32]);
    assert_eq!(etiquetas(&mensajes), [format!("delta {k_faccion}"), format!("delta {k_plaza}")]);
    assert_eq!(plazas_de_delta(delta_de(&mensajes[0])), [as_.clone()]);
    let d = delta_de(&mensajes[1]);
    assert_eq!((ambito(&d.ambito), d.desde, d.hasta, plazas_de_delta(d)), (k_plaza.clone(), v, b.ambitos[2].version_actual, vec![as_.clone()]), "una sola delta de v a hoy, con la plaza una vez");
    assert!(d.hasta >= r.version_tras);

    let (_ana, b, mensajes) = w.conectar(conoce(999_999)).await;
    assert_eq!(decisiones(&b), [D::ReanudaConFoto as i32; 3]);
    assert!(mensajes.iter().all(|m| matches!(m, ms::Cuerpo::Foto(_))) && mensajes.len() == 3);

    let (_, r) = dar(&mut admin_c, "r3", colocar(ana_id, &ids::campamento(0))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_, r) = dar(&mut admin_c, "r4", colocar(ana_id, &as_)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_, b, mensajes) = w.conectar(conoce(v)).await;
    assert_eq!(decisiones(&b), [D::ReanudaConDeltas as i32; 3]);
    assert_eq!(etiquetas(&mensajes), [format!("delta {k_heroe}"), format!("delta {k_faccion}"), format!("delta {k_plaza}")]);
    w.parar().await;
}

#[tokio::test]
async fn el_socket_de_unity_lleva_la_presencia_de_su_heroe_y_cerrar_sesion_le_saca_ya() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (beto, dora) = (x.beto, x.dora);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let suyo = |d: &pb::Delta, codigo: &str| d.eventos.iter().find(|e| e.codigo == codigo).is_some_and(|e| e.heroes_ids.contains(&ids::heroe(beto)));
    let (c, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    c.cerrar().await;
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.se_desconecta").await, "heroe.se_desconecta"));
    let (mut c, f) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    let heroe = f.entidades.iter().find_map(|e| match &e.cuerpo {
        Some(pb::entidad::Cuerpo::Heroe(h)) => Some(h.clone()),
        _ => None,
    });
    assert_eq!(heroe.expect("su héroe").desconecta_en_ms, None, "volver a abrirlo cancela la caída");
    let (_, r) = dar(&mut c, "x1", orden::Cuerpo::CerrarSesion(pb::OrdenCerrarSesion { heroe_id: ids::heroe(beto) })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.sale_del_mundo").await, "heroe.sale_del_mundo"));
    c.cerrar().await;
    let (_c, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.vuelve_al_mundo").await, "heroe.vuelve_al_mundo"));
    let (_c2, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    let (b, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    b.cerrar().await;
    assert!(esperar_hecho(&mut admin_c, "heroe.se_desconecta").await.eventos.iter().any(|e| e.heroes_ids.contains(&ids::heroe(dora))), "el socket de un bot, como el de un jugador");
    let n = w.parar().await;
    let p = n.heroe(beto).unwrap().heroe.presencia;
    assert!(!p.fuera() && p.desconecta_en.is_none(), "ni la sesión sustituida ni apagar el servidor le desconectan");
    assert!(n.heroe(dora).unwrap().heroe.presencia.desconecta_en.is_some());
}

#[tokio::test]
async fn al_arrancar_sale_a_los_dos_y_medio_quien_estaba_dentro_y_no_vuelve() {
    let m = con_mundo!();
    let mut x = aldea(m, Ajustes::default(), true);
    let columnistas = ["eva", "fer", "gil"].map(|cuenta| {
        let h = x.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: Some(cuenta.into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        x.ok(cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
        h
    });
    let [eva, fer, gil] = columnistas;
    for (cuenta, h) in [("fer", fer), ("gil", gil)] {
        x.ok("eva", Comando::InvitarAGrupo { heroe: eva, nombre: cuenta.into() });
        let grupo = x.n.estado().grupos.invitaciones.iter().find(|i| i.para == h).expect("invitación").grupo;
        x.ok(cuenta, Comando::ResponderInvitacionGrupo { heroe: h, grupo, si: true });
    }
    let campo = x.n.crear_ejercito(x.n.ahora(), "campo", 2, sitio_rico(&x.n, &m.0, 2), 500, 100_000).unwrap();
    let de_campo = x.n.estado().ejercitos[&campo].columna.lider;
    let (ana, plaza, t0) = (x.ana, x.plaza, x.n.ahora());
    let columna = x.n.estado().ejercito_de_heroe(eva);

    let w = arrancar_con(x.n).await;
    let (_eva, _) = w.entrar("eva", TipoCliente::ClienteUnity).await;
    let (_gil, _) = w.entrar("gil", TipoCliente::ClienteBot).await;
    let mut n = w.parar().await;
    assert_eq!([eva, gil, de_campo].map(|h| n.heroe(h).unwrap().heroe.presencia.desconecta_en), [None; 3], "quien vuelve a tiempo y el héroe de campo no salen");
    let sale = n.heroe(fer).unwrap().heroe.presencia.desconecta_en.expect("fer no volvió: tiene salida pedida");
    assert!(sale >= t0 + 150_000);
    n.avanzar_hasta(sale - 1);
    assert!(!n.heroe(fer).unwrap().heroe.presencia.fuera());
    n.avanzar_hasta(sale);
    let p = n.heroe(fer).unwrap().heroe.presencia;
    assert_eq!((p.fuera_desde, n.ultima_conexion(fer)), (Some(sale), Some(sale)));
    assert!(!n.heroe(eva).unwrap().heroe.presencia.fuera());
    assert_eq!(n.estado().ejercito_de_heroe(eva), columna);
    assert_eq!(n.estado().grupos.de_heroe(eva).expect("conserva el grupo").miembros, vec![eva, gil]);

    let sale_ana = n.heroe(ana).unwrap().heroe.presencia.fuera_desde.expect("ana tampoco volvió");
    let relevos = nucleo::proyeccion::interior::asentamiento(&n, plaza).unwrap().relevos;
    let gobernador = relevos.iter().find(|r| r.cargo == "gobernador").expect("ana gobierna y está fuera");
    assert_eq!(gobernador.en_ms, sale_ana + 5 * 24 * 60 * MS_POR_MINUTO, "su reloj de relevo corre desde que sale");
}

#[tokio::test]
async fn el_socket_de_un_bot_lleva_la_presencia_como_el_de_un_jugador() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let dora = x.dora;
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let suyo = |d: &pb::Delta, codigo: &str| d.eventos.iter().find(|e| e.codigo == codigo).is_some_and(|e| e.heroes_ids.contains(&ids::heroe(dora)));
    let (mut c, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    let (_, r) = dar(&mut c, "x1", orden::Cuerpo::CerrarSesion(pb::OrdenCerrarSesion { heroe_id: ids::heroe(dora) })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.sale_del_mundo").await, "heroe.sale_del_mundo"));
    c.cerrar().await;
    let (c, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.vuelve_al_mundo").await, "heroe.vuelve_al_mundo"), "abrir la sesión le conecta");
    let (c2, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    c.cerrar().await;
    c2.cerrar().await;
    assert!(suyo(&esperar_hecho(&mut admin_c, "heroe.se_desconecta").await, "heroe.se_desconecta"), "al cerrarse la última, sale");
    let (_c3, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    let (_c4, _) = w.entrar("dora", TipoCliente::ClienteBot).await;
    let n = w.parar().await;
    let p = n.heroe(dora).unwrap().heroe.presencia;
    assert!(!p.fuera() && p.desconecta_en.is_none(), "volver cancela la salida y una sesión sustituida no desconecta");
}

#[tokio::test]
async fn sin_registro_que_alcance_la_version_del_cliente_la_reanudacion_es_con_foto() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes { retencion_cambios: 2, ..Ajustes::default() }, true);
    let (plaza, as_, h_ana) = (x.plaza, ids::asentamiento(x.plaza), ids::heroe(x.ana));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (_ana, b, _) = w.conectar(hola_con("ana", TipoCliente::ClienteBot, &[])).await;
    let v = b.ambitos[0].version_actual;
    let conoce = |v: u64| hola_con("ana", TipoCliente::ClienteBot, &[(&format!("HEROE:{h_ana}"), v), (&format!("ASENTAMIENTO:{as_}"), v)]);

    let (_, r) = dar(&mut admin_c, "r1", dar_madera(plaza, 1_000)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_ana, b, _) = w.conectar(conoce(v)).await;
    assert_eq!(b.ambitos.iter().map(|a| a.decision).collect::<Vec<_>>(), [D::ReanudaSinNovedad as i32, D::ReanudaConFoto as i32, D::ReanudaConDeltas as i32]);

    for (i, cantidad) in [2_000, 3_000, 4_000].into_iter().enumerate() {
        let (_, r) = dar(&mut admin_c, &format!("s{i}"), dar_madera(plaza, cantidad)).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    }
    let (_, b, mensajes) = w.conectar(conoce(v)).await;
    assert_eq!(b.ambitos.iter().map(|a| a.decision).collect::<Vec<_>>(), [D::ReanudaConFoto as i32; 3]);
    assert_eq!(mensajes.len(), 3);
    w.parar().await;
}

#[tokio::test]
async fn el_cambio_de_una_plaza_llega_a_todos_los_que_la_tienen_abierta_en_orden_y_a_nadie_mas() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (plaza, as_) = (x.plaza, ids::asentamiento(x.plaza));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, f_admin) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, _, _) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    let (mut dora, b_dora, _) = w.conectar(hola_con("dora", TipoCliente::ClienteBot, &[])).await;
    let (mut beto, _, _) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let (mut gus, _, _) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;

    let mut de_ana = Vec::new();
    for (i, valor) in [50_000, 60_000, 70_000].into_iter().enumerate() {
        let (previos, r) = dar_todo(&mut ana, &format!("o{i}"), calibrar_reserva(plaza, valor)).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
        let deltas: Vec<&pb::Delta> = previos.iter().filter_map(|m| if let ms::Cuerpo::Delta(d) = m { Some(d) } else { None }).filter(|d| ambito(&d.ambito) == format!("ASENTAMIENTO:{as_}")).collect();
        assert_eq!(deltas.len(), 1, "{:?}", etiquetas(&previos));
        assert_eq!((plazas_de_delta(deltas[0]), deltas[0].hasta <= r.version_tras), (vec![as_.clone()], true));
        de_ana.push((deltas[0].desde, deltas[0].hasta));
    }
    assert!(de_ana.windows(2).all(|p| p[0].1 == p[1].0), "cada delta empieza donde acabó la anterior: {de_ana:?}");

    let versiones_de = |previos: &[ms::Cuerpo], ambito_buscado: String| -> Vec<(u64, u64)> {
        previos.iter().filter_map(|m| if let ms::Cuerpo::Delta(d) = m { Some(d) } else { None }).filter(|d| ambito(&d.ambito) == ambito_buscado).map(|d| (d.desde, d.hasta)).collect()
    };
    let de_dora = versiones_de(&pendiente(&mut dora).await, format!("ASENTAMIENTO:{as_}"));
    let de_admin = versiones_de(&pendiente(&mut admin_c).await, "ADMIN:".into());
    for (quien, recibidas, inicio) in [("dora", de_dora, b_dora.ambitos[2].version_actual), ("admin", de_admin, f_admin.version)] {
        let hastas: Vec<u64> = recibidas.iter().map(|v| v.1).collect();
        assert!(de_ana.iter().all(|v| hastas.contains(&v.1)), "{quien} recibe las versiones de ana: {recibidas:?} frente a {de_ana:?}");
        assert_eq!(recibidas[0].0, inicio, "{quien} empieza donde acabó su foto");
        assert!(recibidas.windows(2).all(|p| p[0].1 == p[1].0), "{quien}: cadena rota {recibidas:?}");
    }

    assert!(etiquetas(&pendiente(&mut beto).await).iter().all(|e| e == "delta FACCION:f-1"));
    assert!(pendiente(&mut gus).await.is_empty());
    w.parar().await;
}

#[tokio::test]
async fn la_plaza_propia_en_faccion_llega_parcial_tras_la_primera_vez_y_sin_divergir() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let (plaza, as_, h_ana) = (x.plaza, ids::asentamiento(x.plaza), ids::heroe(x.ana));
    let w = arrancar_con(x.n).await;
    let (mut ana, _, _) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    let (mut beto, _, fotos) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let mut almacen = contrato::almacen::Almacen::default();
    almacen.aplicar_todo(&fotos);
    let mut de_la_plaza = Vec::new();
    for i in 0..3 {
        let salir = orden::Cuerpo::SalirAlMundo(pb::OrdenSalirAlMundo { asentamiento_id: as_.clone(), heroe_id: h_ana.clone(), escuadron_ids: vec![], carga: None });
        let entrar = orden::Cuerpo::EntrarEnAsentamiento(pb::OrdenEntrarEnAsentamiento { asentamiento_id: as_.clone(), heroe_id: h_ana.clone() });
        for (k, o) in [salir, entrar].into_iter().enumerate() {
            let (_, r) = dar_todo(&mut ana, &format!("o{i}{k}"), o).await;
            assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
        }
        for msj in pendiente(&mut beto).await {
            if let ms::Cuerpo::Delta(d) = &msj {
                de_la_plaza.extend(d.cambios.iter().filter(|c| c.id == as_).map(|c| (c.reemplaza, c.campos.clone())));
            }
            almacen.aplicar(&msj);
        }
    }
    assert!(!de_la_plaza.is_empty(), "{de_la_plaza:?}");
    for (reemplaza, campos) in &de_la_plaza {
        assert!(!reemplaza && !campos.iter().any(|c| c == "zona" || c == "base_por_nivel" || c == "edificios"), "tras la foto, solo lo que cambió: el contorno no vuelve a viajar: {campos:?}");
    }
    let plaza_de = |a: &contrato::almacen::Almacen| {
        let f = a.ambitos.iter().find(|(k, _)| k.starts_with("FACCION")).expect("su FACCION").1;
        f.entidades.values().find_map(|c| match c { pb::entidad::Cuerpo::Asentamiento(x) if x.id == as_ => Some(x.clone()), _ => None }).expect("la plaza")
    };
    let tiene = plaza_de(&almacen);
    let (_otra, _, fotos) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let mut nuevo = contrato::almacen::Almacen::default();
    nuevo.aplicar_todo(&fotos);
    let foto = pb::Asentamiento { version: tiene.version, ..plaza_de(&nuevo) };
    assert_eq!(tiene, foto);
    let n = w.parar().await;
    assert!(n.estado().asentamientos.contains_key(&plaza));
}

#[tokio::test]
async fn una_plaza_tocada_sin_cambio_visible_deja_a_quien_la_tiene_abierta_en_la_version_de_la_foto() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let as_ = ids::asentamiento(x.plaza);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _, fotos_admin) = w.conectar(hola_con("admin", TipoCliente::ClienteAdminWeb, &[])).await;
    let (mut dora, _, fotos_dora) = w.conectar(hola_con("dora", TipoCliente::ClienteBot, &[])).await;
    let mut de_admin = contrato::almacen::Almacen::default();
    de_admin.aplicar_todo(&fotos_admin);
    let mut de_dora = contrato::almacen::Almacen::default();
    de_dora.aplicar_todo(&fotos_dora);
    let campos = [("asentamiento_id", texto(&as_)), ("residente", Value { kind: Some(Kind::BoolValue(true)) })];
    let colocar_aeda = orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: "colocar_aeda".into(), parametros: Some(Struct { fields: campos.into_iter().map(|(k, v)| (k.to_owned(), v)).collect() }) });
    let (previos, r) = dar_todo(&mut admin_c, "a", colocar_aeda).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    de_admin.aplicar_todo(&previos);
    de_admin.aplicar_todo(&pendiente(&mut admin_c).await);
    de_dora.aplicar_todo(&pendiente(&mut dora).await);
    let version = |a: &contrato::almacen::Almacen, ambito: &str| {
        let v = a.ambitos.iter().find(|(k, _)| k.starts_with(ambito)).expect("el ambito").1;
        v.entidades.values().find_map(|c| match c { pb::entidad::Cuerpo::Asentamiento(x) if x.id == as_ => Some(x.version), _ => None }).expect("la plaza")
    };
    for (quien, cuenta, tipo, ambito, tiene) in [("dora", "dora", TipoCliente::ClienteBot, "ASENTAMIENTO", &de_dora), ("admin", "admin", TipoCliente::ClienteAdminWeb, "ADMIN", &de_admin)] {
        let (_c, _, fotos) = w.conectar(hola_con(cuenta, tipo, &[])).await;
        let mut nuevo = contrato::almacen::Almacen::default();
        nuevo.aplicar_todo(&fotos);
        assert_eq!(version(tiene, ambito), version(&nuevo, ambito), "{quien}");
    }
    w.parar().await;
}

#[tokio::test]
async fn la_base_por_nivel_no_la_recibe_admin_y_al_jugador_no_se_le_repite_si_no_cambia() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let as_ = ids::asentamiento(x.plaza);
    let siguiente = (x.n.ahora() / MS_POR_MINUTO + 1) * MS_POR_MINUTO;
    let w = arrancar_con(x.n).await;
    let plaza_en = |a: &contrato::almacen::Almacen, ambito: &str| {
        let f = a.ambitos.iter().find(|(k, _)| k.starts_with(ambito)).expect("el ambito").1;
        f.entidades.values().find_map(|c| match c { pb::entidad::Cuerpo::Asentamiento(x) if x.id == as_ => Some(x.clone()), _ => None }).expect("la plaza")
    };
    let mut quienes = Vec::new();
    for (cuenta, tipo, ambito) in [("admin", TipoCliente::ClienteAdminWeb, "ADMIN"), ("ana", TipoCliente::ClienteUnity, "ASENTAMIENTO"), ("beto", TipoCliente::ClienteUnity, "FACCION")] {
        let (c, _, fotos) = w.conectar(hola_con(cuenta, tipo, &[])).await;
        let mut almacen = contrato::almacen::Almacen::default();
        almacen.aplicar_todo(&fotos);
        assert_eq!(plaza_en(&almacen, ambito).base_por_nivel.is_empty(), cuenta == "admin", "la foto de {cuenta}");
        quienes.push((c, almacen, ambito));
    }
    let mut campos: Vec<Vec<String>> = vec![Vec::new(); quienes.len()];
    for (i, t) in [siguiente, siguiente + MS_POR_MINUTO].into_iter().enumerate() {
        let reloj = orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "avanzar_hasta".into(), factor_milesimas: None, hasta_ms: Some(t + 1_000) });
        let (mut de_admin, r) = dar_todo(&mut quienes[0].0, &format!("m{i}"), reloj).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
        for (k, (c, almacen, _)) in quienes.iter_mut().enumerate() {
            let mut llegados = std::mem::take(&mut de_admin);
            llegados.extend(pendiente(c).await);
            for msj in llegados {
                if let ms::Cuerpo::Delta(d) = &msj {
                    campos[k].extend(d.cambios.iter().filter(|c| c.id == as_).flat_map(|c| c.campos.clone()));
                }
                almacen.aplicar(&msj);
            }
        }
    }
    for ((_, almacen, ambito), campos) in quienes.iter().zip(&campos) {
        assert!(campos.iter().any(|c| c == "almacen"), "{ambito}: el minuto movió el almacén: {campos:?}");
        assert!(!campos.iter().any(|c| c == "base_por_nivel"), "{ambito}: {campos:?}");
        assert_eq!(plaza_en(almacen, ambito).base_por_nivel.is_empty(), *ambito == "ADMIN", "{ambito}");
    }
    w.parar().await;
}

fn rect(a: Punto, b: Punto) -> mc::Cuerpo {
    mc::Cuerpo::Vista(pb::CambiarVista { rectangulo: Some(pb::Rectangulo { min: Some(pb::Punto { x: a.x, y: a.y }), max: Some(pb::Punto { x: b.x, y: b.y }) }), ..Default::default() })
}

fn ids_de_columnas(f: &[pb::Entidad]) -> Vec<&str> {
    columnas(f).into_iter().map(|e| e.id.as_str()).collect()
}

fn marchar(heroe: &str, p: Punto) -> orden::Cuerpo {
    use pb::orden_marchar_a::{objetivo::Tipo, Objetivo};
    orden::Cuerpo::MarcharA(pb::OrdenMarcharA { heroe_id: heroe.into(), objetivo: Some(Objetivo { tipo: Some(Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }) })
}

#[tokio::test]
async fn cambiar_vista_abre_la_vista_de_la_faccion_con_lo_que_cae_en_el_rectangulo_y_la_reconcilia_al_cambiarlo() {
    let mut n = nucleo(30, 30);
    n.crear_ejercito(0, "ana", 1, c(2, 2), 4_000, 350_000).unwrap();
    n.crear_ejercito(0, "beto", 1, c(12, 2), 4_000, 350_000).unwrap();
    n.crear_ejercito(0, "gus", 2, c(2, 25), 4_000, 350_000).unwrap();
    let w = arrancar_con(n).await;
    let (mut ana, b, mensajes) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!(etiquetas(&mensajes), ["foto HEROE:heroe-2", "foto FACCION:f-1"], "la vista no se abre hasta que el cliente dice qué mira");
    assert_eq!(b.ambitos.len(), 2);
    let (mut beto, _, _) = w.conectar(hola_con("beto", TipoCliente::ClienteUnity, &[])).await;
    let (mut gus, _, _) = w.conectar(hola_con("gus", TipoCliente::ClienteUnity, &[])).await;

    ana.enviar(rect(c(1, 1), c(4, 4))).await;
    let ms::Cuerpo::Foto(f) = ana.esperar().await.cuerpo.unwrap() else { panic!("se esperaba la Foto de la vista") };
    assert_eq!((ambito(&f.ambito), ids_de_columnas(&f.entidades)), ("VISTA:f-1".to_owned(), vec!["ej-1"]));
    gus.enviar(rect(c(0, 0), c(29, 29))).await;
    let ms::Cuerpo::Foto(f) = gus.esperar().await.cuerpo.unwrap() else { panic!("se esperaba la Foto de la vista") };
    assert_eq!((ambito(&f.ambito), ids_de_columnas(&f.entidades)), ("VISTA:f-2".to_owned(), vec!["ej-5"]));

    let (_, r) = dar(&mut beto, "b1", marchar("heroe-4", c(13, 2))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert!(pendiente(&mut ana).await.is_empty(), "lo que cae fuera del rectángulo no llega a la vista");
    assert!(pendiente(&mut gus).await.is_empty(), "lo de otra Facción no llega a su vista");

    let (previos, r) = dar_todo(&mut ana, "a1", marchar("heroe-2", c(3, 3))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(etiquetas(&previos), ["delta HEROE:heroe-2", "delta VISTA:f-1"]);
    let cambios = &delta_de(&previos[1]).cambios;
    assert_eq!((cambios.len(), cambios[0].tipo, cambios[0].reemplaza), (1, pb::TipoCambio::CambioActualiza as i32, false));
    assert!(cambios[0].campos.iter().any(|c| c == "plan") && !cambios[0].campos.iter().any(|c| c == "faccion_id"), "{:?}", cambios[0].campos);
    assert!(pendiente(&mut gus).await.is_empty());

    ana.enviar(rect(c(11, 1), c(14, 4))).await;
    let ms::Cuerpo::Delta(d) = ana.esperar().await.cuerpo.unwrap() else { panic!("se esperaba la Delta de la vista") };
    let cambios: Vec<(&str, i32)> = d.cambios.iter().filter(|x| x.entidad == pb::TipoEntidad::Ejercito as i32).map(|x| (x.id.as_str(), x.tipo)).collect();
    assert_eq!((ambito(&d.ambito), cambios), ("VISTA:f-1".to_owned(), vec![("ej-3", pb::TipoCambio::CambioActualiza as i32), ("ej-1", pb::TipoCambio::CambioQuita as i32)]));
    ana.enviar(rect(c(11, 1), c(14, 4))).await;
    assert!(pendiente(&mut ana).await.is_empty(), "y no se revoca ni se repite nada");

    ana.enviar(rect(c(4, 4), c(1, 1))).await;
    assert_eq!(aviso(&mut ana).await.codigo, "vista.invalida");
    ana.enviar(mc::Cuerpo::Vista(pb::CambiarVista { rectangulo: Some(pb::Rectangulo { min: None, max: None }), ..Default::default() })).await;
    assert_eq!(aviso(&mut ana).await.codigo, "vista.invalida");
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    admin_c.enviar(rect(c(0, 0), c(29, 29))).await;
    assert_eq!(aviso(&mut admin_c).await.codigo, "vista.sin_derecho");
    let (mut nadie, _, _) = w.conectar(hola_con("nadie", TipoCliente::ClienteUnity, &[])).await;
    nadie.enviar(rect(c(0, 0), c(29, 29))).await;
    assert_eq!(aviso(&mut nadie).await.codigo, "vista.sin_derecho");
    w.parar().await;
}

#[tokio::test]
async fn con_grupo_la_vista_de_la_faccion_trae_la_columna_del_companero_de_otra_faccion_bajo_el_mismo_ambito() {
    let m = con_mundo!();
    let mut x = aldea(m, Ajustes::default(), true);
    let ana = x.ana;
    let gus = x.ok("rolo", Comando::CrearHeroe { cuenta: "rolo".into(), campamento: 0, controlador: Controlador::Humano, nombre: Some("Rolo".into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: gus, faccion: Some(2) });
    x.ok("rolo", Comando::SalirDelCampamento { campamento: 0, heroe: gus, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
    let todo = Punto::new(2_667_000, 2_000_000);
    let rect_todo = vision::Rect { min: Punto::new(0, 0), max: todo };
    let columnas_de = |n: &Nucleo, p| nucleo::proyeccion::vista::Mirada::de(n, p).contenido(Some(ana), rect_todo, &Default::default()).into_iter().filter(|v| v.clave.0 == pb::TipoEntidad::Ejercito as i32).count();
    assert_eq!(columnas_de(&x.n, nucleo::proyeccion::vista::Perspectiva::Faccion(1)), 0, "sin grupo, ana no ve la columna de gus");
    x.ok("ana", Comando::InvitarAGrupo { heroe: ana, nombre: "Rolo".into() });
    let grupo = x.n.estado().grupos.invitaciones[0].grupo;
    x.ok("rolo", Comando::ResponderInvitacionGrupo { heroe: gus, grupo, si: true });
    let w = arrancar_con(x.n).await;
    let (mut ana, _, _) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    ana.enviar(rect(Punto::new(0, 0), todo)).await;
    let ms::Cuerpo::Foto(f) = ana.esperar().await.cuerpo.unwrap() else { panic!("se esperaba la Foto de la vista") };
    assert_eq!((ambito(&f.ambito), columnas(&f.entidades).len()), ("VISTA:f-1".to_owned(), 1));
    w.parar().await;
}

fn instante_de_la_ruina(m: &M) -> Instante {
    let mut x = aldea(m, Ajustes { retencion_cambios: 100_000_000, ..Ajustes::default() }, false);
    let desde = x.n.version();
    let plaza = x.plaza;
    for dia in 1..=150 {
        x.n.avanzar_hasta(dia * 24 * 60 * MS_POR_MINUTO);
        if !x.n.estado().asentamientos.contains_key(&plaza) {
            return x.n.cambios_desde(desde).expect("el registro lo alcanza").flat_map(|c| c.eventos.iter()).find(|e| e.codigo == "asentamiento.ruinas").expect("el hecho de la ruina").en;
        }
    }
    panic!("la plaza no cae en ruinas en 150 días");
}

#[tokio::test]
async fn la_plaza_que_cae_en_ruinas_se_revoca_con_ya_no_existe_y_su_gente_sale_al_mapa() {
    let m = con_mundo!();
    let ruina = instante_de_la_ruina(m);
    let mut x = aldea(m, Ajustes::default(), false);
    x.n.avanzar_hasta(ruina - 60_000);
    let (as_, h_ana) = (ids::asentamiento(x.plaza), ids::heroe(x.ana));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, _, mensajes) = w.conectar(hola_con("ana", TipoCliente::ClienteUnity, &[])).await;
    assert_eq!(etiquetas(&mensajes)[2], format!("foto ASENTAMIENTO:{as_}"));
    let reloj = orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(200_000), hasta_ms: None });
    let (_, r) = dar(&mut admin_c, "t1", reloj).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);

    let mut vistos = Vec::new();
    let motivo = loop {
        match ana.esperar().await.cuerpo.expect("un mensaje") {
            ms::Cuerpo::Revocado(r) => break r.motivo,
            otro => vistos.push(etiqueta(&otro)),
        }
    };
    assert_eq!(motivo, "ya_no_existe", "antes: {vistos:?}");
    let siguiente = loop {
        let m = ana.esperar().await.cuerpo.expect("un mensaje");
        if !matches!(m, ms::Cuerpo::Aviso(_)) {
            break etiqueta(&m);
        }
    };
    assert_eq!(siguiente, format!("delta HEROE:{h_ana}"));
    w.parar().await;
}

#[tokio::test]
async fn srv_02_si_el_relevo_falla_no_queda_un_heroe_sin_socket_como_conectado() {
    let m = con_mundo!();
    let x = aldea(m, Ajustes::default(), true);
    let beto = x.beto;
    let w = arrancar_con(x.n).await;
    let (mut anterior, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    let mut nueva = ClientePrueba::conectar(w.srv.direccion).await;
    let mut h = hola("ok:beto", TipoCliente::ClienteUnity);
    h.mundo_hash_conocido = Some("otro-mundo".into());
    nueva.enviar(mc::Cuerpo::Hola(h)).await;
    assert!(matches!(nueva.esperar().await.cuerpo, Some(ms::Cuerpo::Error(e)) if e.codigo == "mundo_distinto" && e.fatal));
    assert!(nueva.recibir().await.is_none());
    let sigue_activa = tokio::time::timeout(std::time::Duration::from_secs(1), async {
        while anterior.recibir().await.is_some() {}
    }).await.is_err();
    if sigue_activa {
        anterior.ping(77).await;
        assert!(matches!(anterior.esperar().await.cuerpo, Some(ms::Cuerpo::Pong(_))));
    }
    let n = w.parar().await;
    let p = n.heroe(beto).unwrap().heroe.presencia;
    assert!(sigue_activa, "un mundo incompatible no puede expulsar al titular");
    assert!(!p.fuera() && p.desconecta_en.is_none());
}

#[tokio::test]
async fn quien_vuelve_recibe_lo_que_habria_oido_fuera_y_solo_los_ultimos_de_cada_codigo() {
    let m = con_mundo!();
    let mut x = aldea(m, Ajustes::default(), true);
    let (ana, beto, gus, plaza) = (x.ana, x.beto, x.gus, x.plaza);
    let renombrar = |x: &mut Aldea, nombre: String| x.ok("ana", Comando::RenombrarAsentamiento { heroe: ana, asentamiento: plaza, nombre }).version_tras;
    let de_nombre = |n: &Nucleo, h| n.avisos_de_su_ausencia(h).iter().filter(|a| a.codigo == "asentamiento.renombrado").map(|a| a.version).collect::<Vec<_>>();
    let sale = |x: &mut Aldea, cuenta: &str, heroe| x.ok(cuenta, Comando::Desconectarse { heroe });
    renombrar(&mut x, "Antes".into());
    sale(&mut x, "beto", beto);
    sale(&mut x, "gus", gus);
    let mut versiones: Vec<u64> = (0..12).map(|i| renombrar(&mut x, format!("Durante {i}"))).collect();
    let fuera = x.n.ahora() + 150_000;
    x.n.avanzar_hasta(fuera);
    assert!(x.n.heroe(beto).unwrap().heroe.presencia.fuera());
    versiones.push(renombrar(&mut x, "Al final".into()));
    let ultimas = versiones.split_off(3);
    assert_eq!(de_nombre(&x.n, beto), ultimas, "los diez últimos, también los de los minutos de la caída");
    assert!(de_nombre(&x.n, gus).is_empty(), "lo de una plaza ajena no es suyo");
    assert!(x.n.avisos_de_su_ausencia(ana).is_empty(), "quien está dentro ya lo oye");
    let foto = x.n.estado().serializar();
    assert_eq!(nucleo::Estado::deserializar(&foto, &x.n.estado().reglas, m.0.hash()).unwrap().ausencia, x.n.estado().ausencia);

    let w = arrancar_con(x.n).await;
    let (c, f) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    assert_eq!(ambito(&f.ambito), format!("HEROE:{}", ids::heroe(beto)));
    assert_eq!(f.eventos.iter().filter(|e| e.codigo == "asentamiento.renombrado").map(|e| e.version).collect::<Vec<_>>(), ultimas);
    assert!(f.eventos.is_sorted_by_key(|e| e.version));
    c.cerrar().await;
    x.n = w.parar().await;
    sale(&mut x, "beto", beto);
    assert_eq!(de_nombre(&x.n, beto), ultimas, "una caída corta no los pierde");
    let otra = renombrar(&mut x, "Otra ausencia".into());
    let fuera = x.n.ahora() + 150_000;
    x.n.avanzar_hasta(fuera);
    assert_eq!(de_nombre(&x.n, beto), [otra], "cada ausencia empieza de cero");
}

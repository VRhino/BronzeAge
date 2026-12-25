mod comun;

use base::{Instante, Mil, Punto, MS_POR_MINUTO};
use comun::sesion::*;
use contrato::v1::{self as pb, entidad::Cuerpo, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden, TipoCliente, TipoEntidad};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::Mundo;
use nucleo::proyeccion::ids;
use nucleo::proyeccion::vista::{self, Mirada, Perspectiva};
use nucleo::{AccionReloj, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Resultado};
use prost_types::{value::Kind, Struct, Value};
use rutas::Rutas;
use servidor::prueba::{hola, ClientePrueba};
use std::collections::BTreeMap;
use std::sync::Arc;
use vision::{Mascara, Rect};

const U: Mil = 1_000;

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

fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    comun::real::sitio_rico(n, m, i, faccion)
}

fn en_tierra(m: &Mundo, centro: Punto, dx: Mil, dy: Mil) -> Punto {
    let p = Punto::new(centro.x + dx, centro.y + dy);
    (0..100i64)
        .flat_map(|r| (0..8i64).map(move |k| (r, k)))
        .map(|(r, k)| {
            comun::real::hacia(p, r * 2_000, (k * 45) as i32)
        })
        .find(|q| m.transitable_en(q.x, q.y))
        .expect("hay tierra cerca")
}

struct Esc {
    n: Nucleo,
    plaza: u64,
    centro: Punto,
    radio: Mil,
    ana: u64,
    gus: u64,
    nora: u64,
    dora: u64,
    peticiones: u64,
}

impl Esc {
    fn ok(&mut self, actor: &str, c: Comando) -> nucleo::Respuesta {
        self.peticiones += 1;
        let p = Peticion::nueva(actor, &format!("prep{}", self.peticiones), c);
        let t = self.n.ahora();
        let r = self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
        r
    }
}

fn escenario(m: &M) -> Esc {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let cerco = &mut Arc::make_mut(&mut reglas.economia.combate).cerco;
    (cerco.prestigio_minimo, cerco.coste_por_nivel) = (0, vec![]);
    let n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
    let mut x = Esc { n, plaza: 0, centro: Punto::new(0, 0), radio: 0, ana: 0, gus: 0, nora: 0, dora: 0, peticiones: 0 };
    x.centro = sitio_rico(&x.n, &m.0, 0, 1);
    let col = x.n.crear_ejercito(0, "fundador", 1, x.centro, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
    x.plaza = x.ok("fundador", Comando::Fundar { ejercito: col, calle: None }).creadas[0];
    let plaza = x.plaza;
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
    for r in [asentamiento::Recurso::Madera, asentamiento::Recurso::Piedra, asentamiento::Recurso::Oro, asentamiento::Recurso::Trigo] {
        x.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 300_000 });
    }
    x.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 3 });
    for _ in 0..14 {
        x.ok("admin", Comando::AgrandarZona { asentamiento: plaza });
    }
    x.radio = x.n.estado().reglas.economia.militar.vision.ciudad;
    x.ana = x.ok("ana", Comando::CrearHeroe { cuenta: "ana".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    let ana = x.ana;
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    x.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    x.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    comun::gobierna(&mut x.n, plaza, ana);
    let (centro, radio) = (x.centro, x.radio);
    x.gus = x.n.crear_ejercito(x.n.ahora(), "gus", 2, en_tierra(&m.0, centro, -(radio + 12 * U), 0), 500, 100_000).unwrap();
    x.nora = x.n.crear_ejercito(x.n.ahora(), "nora", 3, en_tierra(&m.0, centro, 0, radio + 150 * U), 500, 100_000).unwrap();
    x.dora = x.ok("dora", Comando::CrearHeroe { cuenta: "dora".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    let t = x.n.ahora();
    x.n.avanzar_hasta((t / MS_POR_MINUTO + 1) * MS_POR_MINUTO + 1_000);
    x.ok("admin", Comando::Reloj(AccionReloj::Pausar));
    x
}

fn enviar_con_encargo(x: &mut Esc, caravana: u64, destino: u64) {
    use asentamiento::Recurso::{Cobre, Oro};
    use comercio::encargo::{LineaDejar, LineaRecoger, Modo, Parada};
    let reyes = [(1, x.ana), (2, 0)].map(|(faccion, nuevo)| {
        if let Some(rey) = x.n.faccion(faccion).and_then(|f| f.rey) {
            return (faccion, rey);
        }
        let heroe = if nuevo > 0 { nuevo } else { x.ok("beto", Comando::CrearHeroe { cuenta: "beto".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0] };
        x.ok("admin", Comando::FijarFaccionDeHeroe { heroe, faccion: Some(faccion) });
        x.ok("admin", Comando::AsignarRey { heroe, faccion, designado: heroe });
        (faccion, heroe)
    });
    let propuesta = x.ok("admin", Comando::ProponerAcuerdoComercial { heroe: reyes[0].1, a: 1, b: 2 }).creadas[0];
    x.ok("admin", Comando::ResponderRelacion { heroe: reyes[1].1, propuesta, aceptar: true });
    x.ok("admin", Comando::DarRecursos { asentamiento: destino, recurso: Oro, cantidad: 100_000 });
    x.ok("admin", Comando::ColocarOrdenMercado { asentamiento: destino, venta: false, recurso: Cobre, cantidad: 10_000, precio: None, a_cambio: false, duracion: None });
    let en_origen = Parada { recoger: vec![LineaRecoger { recurso: Cobre, cantidad: 10_000, precio_max: None }], ..Parada::default() };
    let en_destino = Parada { dejar: vec![LineaDejar { recurso: Cobre, tope: None, precio_min: Some(1) }], ..Parada::default() };
    x.ok("admin", Comando::EncargarCaravana { caravana, destino, modo: Modo::Envio, salir_en: None, en_origen, en_destino, mas: vec![] });
}

fn ambito(a: &Option<pb::Ambito>) -> String {
    let a = a.as_ref().expect("un ámbito");
    format!("{}:{}", pb::AmbitoTipo::try_from(a.tipo).unwrap().as_str_name().trim_start_matches("AMBITO_"), a.id)
}

fn texto(x: &str) -> Value {
    Value { kind: Some(Kind::StringValue(x.into())) }
}

fn admin(codigo: &str, parametros: &[(&str, &str)]) -> orden::Cuerpo {
    orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(Struct { fields: parametros.iter().map(|(k, v)| ((*k).to_owned(), texto(v))).collect() }) })
}

fn rect(a: Punto, b: Punto) -> mc::Cuerpo {
    mc::Cuerpo::Vista(pb::CambiarVista { rectangulo: Some(pb::Rectangulo { min: Some(pb::Punto { x: a.x, y: a.y }), max: Some(pb::Punto { x: b.x, y: b.y }) }), ..Default::default() })
}

fn todo() -> Rect {
    Rect { min: Punto::new(0, 0), max: Punto::new(2_667_000, 2_000_000) }
}

fn marchar(heroe: u64, p: Punto) -> orden::Cuerpo {
    use pb::orden_marchar_a::{objetivo::Tipo, Objetivo};
    orden::Cuerpo::MarcharA(pb::OrdenMarcharA { heroe_id: ids::heroe(heroe), objetivo: Some(Objetivo { tipo: Some(Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }) })
}

async fn pendiente(c: &mut ClientePrueba) -> Vec<ms::Cuerpo> {
    let (previos, r) = dar_todo(c, "barrera", orden::Cuerpo::EstacionarEjercito(pb::OrdenEstacionarEjercito { ejercito_id: "ej-999999".into() })).await;
    assert_eq!(rechazo(&r), "ejercito.desconocido");
    previos
}

#[derive(Default)]
struct Cliente {
    entidades: BTreeMap<(i32, String), Cuerpo>,
    niebla: Option<pb::NieblaProyectada>,
    version: u64,
}

impl Cliente {
    fn aplicar<'a>(&mut self, mensajes: &'a [ms::Cuerpo], buscado: &str) -> Vec<&'a pb::Delta> {
        let mut deltas = Vec::new();
        for m in mensajes {
            match m {
                ms::Cuerpo::Foto(f) if ambito(&f.ambito) == buscado => {
                    self.entidades = f.entidades.iter().filter_map(|e| e.cuerpo.clone()).map(|c| ((tipo_de(&c) as i32, id_de(&c)), c)).collect();
                    self.niebla = f.niebla.clone();
                    self.version = f.version;
                }
                ms::Cuerpo::Delta(d) if ambito(&d.ambito) == buscado => {
                    assert_eq!(d.desde, self.version, "cada delta empieza donde acabó la anterior");
                    for c in &d.cambios {
                        let clave = (c.entidad, c.id.clone());
                        if c.tipo == pb::TipoCambio::CambioQuita as i32 {
                            assert!(self.entidades.remove(&clave).is_some(), "QUITA de lo que el cliente no tenía: {clave:?}");
                        } else if c.reemplaza {
                            self.entidades.insert(clave, c.datos.clone().and_then(|e| e.cuerpo).expect("ACTUALIZA con datos"));
                        } else {
                            let (Some(destino), Some(parcial)) = (self.entidades.get_mut(&clave), c.datos.as_ref().and_then(|e| e.cuerpo.as_ref())) else {
                                panic!("un parcial va sobre lo que el cliente tiene: {clave:?}")
                            };
                            assert!(contrato::parcial::aplicar(destino, parcial, &c.campos), "de su clase: {clave:?}");
                        }
                    }
                    if let Some(x) = &d.niebla {
                        vista::aplicar_niebla(&mut self.niebla, x);
                    }
                    self.version = d.hasta;
                    deltas.push(d);
                }
                _ => {}
            }
        }
        deltas
    }

    fn get(&self, tipo: TipoEntidad, id: &str) -> Option<&Cuerpo> {
        self.entidades.get(&(tipo as i32, id.to_owned()))
    }
}

fn tipo_de(c: &Cuerpo) -> TipoEntidad {
    TipoEntidad::try_from(contrato::almacen::clave(c).0).unwrap()
}

fn id_de(c: &Cuerpo) -> String {
    contrato::almacen::clave(c).1
}

fn proyeccion(n: &Nucleo, p: Perspectiva, viewer: u64, r: Rect) -> (BTreeMap<(i32, String), Cuerpo>, Option<pb::NieblaProyectada>) {
    let m = Mirada::de(n, p);
    let mut entidades: BTreeMap<(i32, String), Cuerpo> = m.contenido(Some(viewer), r, &BTreeMap::new()).into_iter().filter_map(|x| x.cuerpo()).map(|c| (contrato::almacen::clave(&c), c)).collect();
    entidades.extend(nucleo::proyeccion::propios::directorio_facciones(n).into_iter().map(|f| ((TipoEntidad::FaccionDelDirectorio as i32, f.id.clone()), Cuerpo::FaccionDelDirectorio(f))));
    (sin_tramos(entidades), m.niebla().cloned())
}

fn sin_tramos(mut e: BTreeMap<(i32, String), Cuerpo>) -> BTreeMap<(i32, String), Cuerpo> {
    for c in e.values_mut() {
        contrato::parcial::sin_version(c);
        match c {
            Cuerpo::Ejercito(x) if x.lider_id.is_empty() => (x.plan, x.posicion) = (None, None),
            Cuerpo::Caravana(x) if x.contenido.is_none() => (x.plan, x.posicion) = (None, None),
            _ => {}
        }
    }
    e
}

impl Cliente {
    fn ahora(&self) -> (BTreeMap<(i32, String), Cuerpo>, Option<pb::NieblaProyectada>) {
        (sin_tramos(self.entidades.clone()), self.niebla.clone())
    }
}

fn mascara(f: &pb::NieblaProyectada, visibles: bool) -> Mascara {
    Mascara::desde_bytes(f.columnas as usize, f.filas as usize, i64::from(f.tamano_celda), if visibles { &f.visibles } else { &f.celdas })
}

async fn avanzar(admin_c: &mut ClientePrueba, n: &mut u64, t: Instante) {
    *n += 1;
    let (_, r) = dar_todo(admin_c, &format!("reloj{n}"), orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "avanzar_hasta".into(), factor_milesimas: None, hasta_ms: Some(t) })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
}

#[tokio::test]
async fn la_columna_ajena_entra_en_la_vista_redactada_con_un_tramo_que_se_renueva_sin_revelar_el_destino_y_sale_y_la_plaza_vista_queda_como_ficha() {
    let m = con_mundo!();
    let x = escenario(m);
    let (plaza, centro, radio, ana, gus_col, t0) = (x.plaza, x.centro, x.radio, x.ana, x.gus, x.n.ahora());
    let gus = x.n.ejercito(gus_col).unwrap().columna.lider;
    let as_ = ids::asentamiento(plaza);
    let ej = ids::ejercito(gus_col);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut gus_c, _, _) = w.conectar(hola("ok:gus", TipoCliente::ClienteUnity)).await;

    ana_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    assert!(de_ana.get(TipoEntidad::Asentamiento, &as_).is_some() && de_ana.get(TipoEntidad::ZonaFaccion, "f-1").is_some());
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej).is_none(), "la columna de F2 está fuera de la vista de F1");
    let niebla = de_ana.niebla.clone().expect("la foto de la vista trae la niebla");
    let celda = i64::from(niebla.tamano_celda);
    assert!(mascara(&niebla, false).explorado_en(centro) && mascara(&niebla, true).explorado_en(Punto::new(centro.x + radio - celda, centro.y)));
    assert!(!mascara(&niebla, true).explorado_en(Punto::new(centro.x - radio - 12 * U, centro.y)), "donde está gus no se ve");
    gus_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    let mut de_gus = Cliente::default();
    de_gus.aplicar(&[gus_c.esperar().await.cuerpo.unwrap()], "VISTA:f-2");
    assert!(de_gus.get(TipoEntidad::Ejercito, &ej).is_some(), "su columna, entera");
    assert!(de_gus.get(TipoEntidad::Asentamiento, &as_).is_none() && de_gus.get(TipoEntidad::FichaConocida, &as_).is_none(), "nunca vio la plaza de F1");

    let destino = en_tierra(&m.0, centro, radio + 40 * U, 0);
    let (previos, r) = dar_todo(&mut gus_c, "g1", marchar(gus, destino)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    de_gus.aplicar(&previos, "VISTA:f-2");
    let (mut t, mut pasos) = (t0, 0);
    let (mut entro, mut salio, mut tramos) = (None::<Instante>, None::<Instante>, Vec::<(Instante, Instante)>::new());
    let (mut gus_vio, mut gus_recuerda) = (false, false);
    while t < t0 + 10 * MS_POR_MINUTO && !(salio.is_some() && gus_recuerda) {
        t += 2_000;
        avanzar(&mut admin_c, &mut pasos, t).await;
        for d in de_ana.aplicar(&pendiente(&mut ana_c).await, "VISTA:f-1") {
            for c in d.cambios.iter().filter(|c| c.id == ej) {
                if c.tipo == pb::TipoCambio::CambioQuita as i32 {
                    salio.get_or_insert(t);
                    continue;
                }
                let Some(Cuerpo::Ejercito(av)) = c.datos.as_ref().and_then(|e| e.cuerpo.as_ref()) else { panic!() };
                entro.get_or_insert(t);
                assert!(av.escuadron_ids.is_empty() && av.suministro.is_none() && av.viveres.is_none() && av.lider_id.is_empty() && av.peticiones_de_union.is_empty(), "redactada: {av:?}");
                let plan = av.plan.as_ref().expect("una columna que anda trae su tramo");
                let (desde, hasta) = (plan.vertices[0].en_ms, plan.vertices.last().unwrap().en_ms);
                assert!(desde >= t - 2_000 && hasta <= t + vision::radios::HORIZONTE_MS, "el tramo empieza ahora y no pasa del horizonte: [{desde}, {hasta}] en {t}");
                assert!(plan.vertices.iter().all(|v| v.p.as_ref().unwrap().x < destino.x), "nunca el destino");
                tramos.push((desde, hasta));
            }
        }
        for d in de_gus.aplicar(&pendiente(&mut gus_c).await, "VISTA:f-2") {
            gus_vio |= d.cambios.iter().any(|c| c.id == as_ && c.entidad == TipoEntidad::Asentamiento as i32 && c.tipo == pb::TipoCambio::CambioActualiza as i32);
            gus_recuerda |= gus_vio && d.cambios.iter().any(|c| c.id == as_ && c.entidad == TipoEntidad::FichaConocida as i32);
        }
    }
    let (entro, salio) = (entro.expect("la columna entra en la vista de F1"), salio.expect("y sale"));
    assert!(entro < salio && tramos.len() >= 2, "anduvo por la vista el tiempo de renovar su tramo: {tramos:?}");
    for w in tramos.windows(2) {
        assert!(w[1].0 >= w[0].1 - vision::radios::RENOVAR_MS && w[1].0 <= w[0].1, "cada tramo se renueva cuando al anterior le quedan menos de 10 s: {tramos:?}");
    }
    assert!(gus_vio && gus_recuerda, "gus vio la plaza de F1 al cruzarla y, al dejarla atrás, la recuerda como ficha");
    let Some(Cuerpo::FichaConocida(f)) = de_gus.get(TipoEntidad::FichaConocida, &as_) else { panic!() };
    assert!(de_gus.get(TipoEntidad::Asentamiento, &as_).is_none(), "nunca las dos a la vez");
    assert_eq!((f.faccion_id.as_str(), f.tipo), ("f-1", TipoEntidad::Asentamiento as i32));
    let explorado = mascara(de_gus.niebla.as_ref().unwrap(), false);
    assert!(explorado.explorado_en(centro), "lo que anduvo queda explorado en la niebla de gus");

    pendiente(&mut ana_c).await;
    pendiente(&mut gus_c).await;
    let n = w.parar().await;
    let rect_todo = todo();
    assert_eq!(de_ana.ahora(), proyeccion(&n, Perspectiva::Faccion(1), ana, rect_todo), "ana: foto + deltas = proyección");
    assert_eq!(de_gus.ahora(), proyeccion(&n, Perspectiva::Faccion(2), gus, rect_todo), "gus: foto + deltas = proyección");
}

#[tokio::test]
async fn con_el_reloj_en_marcha_el_muestreo_renueva_el_tramo_ajeno_sin_ninguna_orden() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (centro, radio, gus_col) = (x.centro, x.radio, x.gus);
    let destino = en_tierra(&m.0, centro, radio + 40 * U, 0);
    x.ok("gus", Comando::MarcharA { ejercito: gus_col, destino });
    let plan = &x.n.ejercito(gus_col).unwrap().plan;
    let entra = (plan.inicio().unwrap()..=plan.fin().unwrap())
        .step_by(1_000)
        .find(|&t| plan.posicion_en(t).is_some_and(|p| (p.x - centro.x).abs() < radio - 3 * U))
        .expect("cruza la zona");
    x.n.avanzar_hasta(entra);
    let ej = ids::ejercito(gus_col);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    ana_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    let Some(Cuerpo::Ejercito(av)) = de_ana.get(TipoEntidad::Ejercito, &ej).cloned() else { panic!("la columna de gus está a la vista") };
    let primero = av.plan.unwrap().vertices.last().unwrap().en_ms;

    let (_, r) = dar_todo(&mut admin_c, "factor", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(20_000), hasta_ms: None })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (_, r) = dar_todo(&mut admin_c, "marcha", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "reanudar".into(), factor_milesimas: None, hasta_ms: None })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let renovado = loop {
        let m = ana_c.esperar().await.cuerpo.expect("un mensaje");
        let deltas = de_ana.aplicar(std::slice::from_ref(&m), "VISTA:f-1");
        let nuevo = deltas.iter().flat_map(|d| &d.cambios).filter(|c| c.id == ej).find_map(|c| match c.datos.as_ref().and_then(|e| e.cuerpo.as_ref()) {
            Some(Cuerpo::Ejercito(x)) => x.plan.as_ref().map(|p| (p.vertices[0].en_ms, p.vertices.last().unwrap().en_ms)),
            _ => None,
        });
        if let Some(t) = nuevo {
            break t;
        }
    };
    assert!(renovado.1 > primero && renovado.0 >= primero - vision::radios::RENOVAR_MS - 250 && renovado.0 <= primero, "el tramo nuevo sale cuando al viejo le quedan menos de 10 s (± un muestreo): {renovado:?} tras {primero}");
    assert!(renovado.1 - renovado.0 <= vision::radios::HORIZONTE_MS);
    w.parar().await;
}

async fn vaciar(c: &mut ClientePrueba, ms: u64) {
    while tokio::time::timeout(std::time::Duration::from_millis(ms), c.recibir()).await.is_ok() {}
}

#[tokio::test]
async fn tras_una_orden_solo_la_vista_de_quien_la_da_se_pone_al_dia_y_las_demas_en_el_muestreo() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (centro, radio, gus_col) = (x.centro, x.radio, x.gus);
    let gus = x.n.ejercito(gus_col).unwrap().columna.lider;
    let dentro = en_tierra(&m.0, centro, -radio + 5 * U, 0);
    x.ok("gus", Comando::MarcharA { ejercito: gus_col, destino: dentro });
    let llega = x.n.ejercito(gus_col).unwrap().plan.fin().unwrap();
    x.n.avanzar_hasta(llega);
    let ej = ids::ejercito(gus_col);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut gus_c, _, _) = w.conectar(hola("ok:gus", TipoCliente::ClienteUnity)).await;
    let todo = rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000));
    for c in [&mut ana_c, &mut gus_c] {
        c.enviar(todo.clone()).await;
        c.esperar().await;
    }
    for (id, accion, factor) in [("lento", "fijar_factor", Some(1)), ("marcha", "reanudar", None)] {
        let (_, r) = dar_todo(&mut admin_c, id, orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: accion.into(), factor_milesimas: factor, hasta_ms: None })).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    }
    vaciar(&mut ana_c, 300).await;
    vaciar(&mut gus_c, 300).await;
    let (previos, r) = dar_todo(&mut gus_c, "g1", marchar(gus, en_tierra(&m.0, centro, radio + 40 * U, 0))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let es_la_columna = |d: &pb::Delta| d.cambios.iter().any(|c| c.id == ej);
    assert!(previos.iter().any(|m| matches!(m, ms::Cuerpo::Delta(d) if ambito(&d.ambito) == "VISTA:f-2" && es_la_columna(d))), "la vista de quien da la orden, al momento");
    silencio(&mut ana_c).await;
    let (_, r) = dar_todo(&mut admin_c, "normal", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(1_000), hasta_ms: None })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    loop {
        match ana_c.esperar().await.cuerpo {
            Some(ms::Cuerpo::Delta(d)) if ambito(&d.ambito) == "VISTA:f-1" && es_la_columna(&d) => break,
            Some(_) => {}
            None => panic!("sin mensaje"),
        }
    }
    w.parar().await;
}

#[tokio::test]
async fn lo_que_el_mundo_hace_solo_llega_a_las_vistas_en_el_muestreo_siguiente() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (centro, radio, gus_col) = (x.centro, x.radio, x.gus);
    let llega = (5..15)
        .find_map(|k| {
            x.ok("gus", Comando::MarcharA { ejercito: gus_col, destino: en_tierra(&m.0, centro, -radio + k * U, 0) });
            let llega = x.n.ejercito(gus_col).unwrap().plan.fin().unwrap();
            ((llega - 2).div_euclid(250) == (llega + 1).div_euclid(250)).then_some(llega)
        })
        .expect("un destino al que no se llega junto a un muestreo");
    x.n.avanzar_hasta(llega - 2);
    let ej = ids::ejercito(gus_col);
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    ana_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    ana_c.esperar().await;
    for (id, accion, factor) in [("lento", "fijar_factor", Some(1)), ("marcha", "reanudar", None)] {
        let (_, r) = dar_todo(&mut admin_c, id, orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: accion.into(), factor_milesimas: factor, hasta_ms: None })).await;
        assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    }
    vaciar(&mut ana_c, 300).await;
    let es_la_columna = |d: &pb::Delta| d.cambios.iter().any(|c| c.id == ej);
    loop {
        match admin_c.esperar().await.cuerpo {
            Some(ms::Cuerpo::Delta(d)) if ambito(&d.ambito) == "ADMIN:" && es_la_columna(&d) => break,
            Some(_) => {}
            None => panic!("sin mensaje"),
        }
    }
    silencio(&mut ana_c).await;
    let (_, r) = dar_todo(&mut admin_c, "normal", orden::Cuerpo::ControlarReloj(pb::OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(1_000), hasta_ms: None })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    loop {
        match ana_c.esperar().await.cuerpo {
            Some(ms::Cuerpo::Delta(d)) if ambito(&d.ambito) == "VISTA:f-1" && es_la_columna(&d) => break,
            Some(_) => {}
            None => panic!("sin mensaje"),
        }
    }
    w.parar().await;
}

#[tokio::test]
async fn la_vision_de_los_aliados_aparece_y_desaparece_con_la_relacion_y_solo_llega_lo_del_rectangulo() {
    let m = con_mundo!();
    let x = escenario(m);
    let (ana, nora_col, gus_col, x_plaza) = (x.ana, x.nora, x.gus, x.plaza);
    let nora_pos = x.n.ejercito(nora_col).unwrap().posicion;
    let (ej_nora, ej_gus) = (ids::ejercito(nora_col), ids::ejercito(gus_col));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let alrededor = (Punto::new(nora_pos.x - 50 * U, nora_pos.y - 50 * U), Punto::new(nora_pos.x + 50 * U, nora_pos.y + 50 * U));
    ana_c.enviar(rect(alrededor.0, alrededor.1)).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej_nora).is_none());
    let antes = de_ana.niebla.clone().unwrap();

    let mirada = orden::Cuerpo::ComprarMirada(pb::OrdenComprarMirada { origen: Some(pb::orden_comprar_mirada::Origen { tipo: "asentamiento".into(), id: ids::asentamiento(x_plaza) }), centro: Some(pb::Punto { x: nora_pos.x, y: nora_pos.y }) });
    let (_, r) = dar_todo(&mut ana_c, "mirada", mirada).await;
    assert_eq!(rechazo(&r), "intel.sin_taberna");

    let (previos, r) = dar_todo(&mut admin_c, "alianza", admin("fijar_relacion", &[("faccion_a_id", "f-1"), ("faccion_b_id", "f-3"), ("relacion", "alianza")])).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{previos:?}");
    de_ana.aplicar(&pendiente(&mut ana_c).await, "VISTA:f-1");
    let Some(Cuerpo::Ejercito(av)) = de_ana.get(TipoEntidad::Ejercito, &ej_nora) else { panic!("la columna aliada se ve") };
    assert!(av.escuadron_ids.is_empty(), "redactada: es ajena");
    let ahora = de_ana.niebla.clone().unwrap();
    assert_eq!(ahora.celdas, antes.celdas, "lo que ven los aliados no se explora");
    assert!(mascara(&ahora, true).explorado_en(nora_pos) && !mascara(&antes, true).explorado_en(nora_pos), "pero se ve");
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej_gus).is_none(), "gus cae fuera del rectángulo de ana");

    let (_, r) = dar_todo(&mut admin_c, "ruptura", admin("fijar_relacion", &[("faccion_a_id", "f-1"), ("faccion_b_id", "f-3")])).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let llegado = pendiente(&mut ana_c).await;
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.iter().flat_map(|d| &d.cambios).any(|c| c.id == ej_nora && c.tipo == pb::TipoCambio::CambioQuita as i32));
    assert_eq!(de_ana.niebla.as_ref().unwrap().visibles, antes.visibles);
    pendiente(&mut ana_c).await;
    let n = w.parar().await;
    assert_eq!(de_ana.ahora(), proyeccion(&n, Perspectiva::Faccion(1), ana, Rect { min: alrededor.0, max: alrededor.1 }));
}

#[tokio::test]
async fn sin_faccion_la_vista_es_la_del_heroe_con_su_niebla_personal_y_al_reconectar_no_se_reanuda_se_vuelve_a_pedir() {
    let m = con_mundo!();
    let x = escenario(m);
    let dora = x.dora;
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut dora_c, b, _) = w.conectar(hola("ok:dora", TipoCliente::ClienteUnity)).await;
    assert!(b.faccion_id.is_none(), "dora no tiene Facción");
    let (mut t, mut pasos) = (b.reloj.unwrap().mundo_ms, 0);
    dora_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    let mut de_dora = Cliente::default();
    let vista_dora = format!("VISTA:{}", ids::heroe(dora));
    let m0 = dora_c.esperar().await.cuerpo.unwrap();
    de_dora.aplicar(std::slice::from_ref(&m0), &vista_dora);
    assert_eq!(de_dora.version, if let ms::Cuerpo::Foto(f) = &m0 { f.version } else { panic!("se esperaba la foto de {vista_dora}: {m0:?}") });
    assert!(de_dora.get(TipoEntidad::CampamentoMercenarios, &ids::campamento(0)).is_some(), "ve el campamento donde está");
    assert!(mascara(de_dora.niebla.as_ref().unwrap(), false).contar() == 0, "sin bandera no hay memoria de Facción y aún no ha andado");

    let (previos, r) = dar_todo(&mut dora_c, "salir", orden::Cuerpo::SalirDelCampamento(pb::OrdenSalirDelCampamento { campamento_id: ids::campamento(0), heroe_id: ids::heroe(dora), ..Default::default() })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    assert!(de_dora.aplicar(&previos, &vista_dora).into_iter().flat_map(|d| &d.cambios).all(|c| c.id != ids::campamento(0)), "el campamento no vuelve a su vista");
    let Some(Cuerpo::CampamentoMercenarios(k)) = de_dora.get(TipoEntidad::CampamentoMercenarios, &ids::campamento(0)) else { panic!("lo sigue teniendo") };
    assert!(k.posicion.is_some() && k.mercado.is_none() && k.tablon.is_empty() && k.planta.is_empty(), "desde fuera, solo lo que se pinta: {k:?}");
    let col = r.creadas.first().map(|c| c.id.clone()).expect("su columna");
    let puerta = m.0.campamentos()[0].posicion.unwrap();
    let (previos, r) = dar_todo(&mut dora_c, "andar", marchar(dora, en_tierra(&m.0, Punto::new(puerta.x, puerta.y), 30 * U, 0))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    de_dora.aplicar(&previos, &vista_dora);
    for _ in 0..30 {
        t += 2_000;
        avanzar(&mut admin_c, &mut pasos, t).await;
    }
    de_dora.aplicar(&pendiente(&mut dora_c).await, &vista_dora);
    assert!(de_dora.get(TipoEntidad::Ejercito, &col).is_some(), "su columna, entera, en su vista");

    drop(dora_c);
    let mut h = hola("ok:dora", TipoCliente::ClienteUnity);
    h.versiones_conocidas.insert(vista_dora.clone(), de_dora.version);
    let (mut dora_c, b, _) = w.conectar(h).await;
    assert!(b.ambitos.iter().all(|a| ambito(&a.ambito) != vista_dora), "la vista no viaja en la bienvenida");
    dora_c.enviar(rect(Punto::new(0, 0), Punto::new(2_667_000, 2_000_000))).await;
    let mut otra = Cliente::default();
    otra.aplicar(&[dora_c.esperar().await.cuerpo.unwrap()], &vista_dora);
    assert_eq!(otra.ahora(), de_dora.ahora(), "la foto nueva es lo que acumuló");
    pendiente(&mut dora_c).await;
    let n = w.parar().await;
    assert_eq!(otra.ahora(), proyeccion(&n, Perspectiva::Heroe(dora), dora, todo()));
    assert!(n.estado().memoria.personal.contains_key(&dora) || n.estado().memoria.vigias.values().any(|v| v.desde > 0), "lo que explora es suyo (grabado o pendiente de su columna)");
}

#[tokio::test]
async fn el_mismo_rectangulo_no_manda_nada_y_otro_se_reconcilia_con_una_delta_que_deja_lo_mismo_que_una_foto() {
    let m = con_mundo!();
    let x = escenario(m);
    let (centro, radio, ana, plaza) = (x.centro, x.radio, x.ana, x.plaza);
    let la_plaza = ids::asentamiento(plaza);
    let w = arrancar_con(x.n).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let fuera = (Punto::new(centro.x - radio - 40 * U, centro.y - 10 * U), Punto::new(centro.x - radio - 5 * U, centro.y + 10 * U));
    let zona = (Punto::new(centro.x - radio, centro.y - radio), Punto::new(centro.x + radio, centro.y + radio));
    ana_c.enviar(rect(fuera.0, fuera.1)).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    assert!(de_ana.version > 0 && de_ana.get(TipoEntidad::Asentamiento, &la_plaza).is_none());

    ana_c.enviar(rect(fuera.0, fuera.1)).await;
    silencio(&mut ana_c).await;

    let corrido = (Punto::new(fuera.0.x - U, fuera.0.y), Punto::new(fuera.1.x - U, fuera.1.y));
    ana_c.enviar(rect(corrido.0, corrido.1)).await;
    let llegado = [ana_c.esperar().await.cuerpo.unwrap()];
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.len() == 1 && deltas[0].cambios.is_empty() && deltas[0].niebla.is_none(), "{llegado:?}");

    ana_c.enviar(rect(zona.0, zona.1)).await;
    let mut llegado = vec![ana_c.esperar().await.cuerpo.unwrap()];
    llegado.extend(pendiente(&mut ana_c).await);
    assert!(!llegado.iter().any(|c| matches!(c, ms::Cuerpo::Foto(_))), "sin foto: {llegado:?}");
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert_eq!(deltas.len(), 1);
    assert!(de_ana.get(TipoEntidad::Asentamiento, &la_plaza).is_some(), "la plaza entra");

    ana_c.enviar(rect(fuera.0, fuera.1)).await;
    let llegado = [ana_c.esperar().await.cuerpo.unwrap()];
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.iter().flat_map(|d| &d.cambios).any(|c| c.id == la_plaza && c.tipo == pb::TipoCambio::CambioQuita as i32), "la plaza sale");

    let n = w.parar().await;
    assert_eq!(de_ana.ahora(), proyeccion(&n, Perspectiva::Faccion(1), ana, Rect { min: fuera.0, max: fuera.1 }));
}

#[tokio::test]
async fn en_pausa_no_llega_lo_del_mapa_ni_la_niebla_y_al_volver_una_delta_con_su_peticion_lo_pone_al_dia() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (centro, radio, ana, gus_col, t0) = (x.centro, x.radio, x.ana, x.gus, x.n.ahora());
    let gus = x.n.ejercito(gus_col).unwrap().columna.lider;
    let lejos = (0..m.0.campamentos().len()).max_by_key(|&i| { let p = m.0.campamentos()[i].posicion.unwrap(); (p.x - centro.x).abs() + (p.y - centro.y).abs() }).unwrap();
    x.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Mercenarios(lejos as u32) });
    let ej = ids::ejercito(gus_col);
    let puerta = m.0.campamentos()[lejos].posicion.map(|p| Punto::new(p.x, p.y)).unwrap();
    let (cerca, fuera) = (en_tierra(&m.0, puerta, 90 * U, 0), en_tierra(&m.0, puerta, 130 * U, 0));
    assert!((cerca.x - puerta.x).abs() < 100 * U && (cerca.y - puerta.y).abs() < 100 * U && (fuera.x - puerta.x).abs() > 100 * U, "{puerta:?} {cerca:?} {fuera:?}");
    let leo_col = x.n.crear_ejercito(0, "leo", 1, cerca, 500, 100_000).unwrap();
    let (leo, ej_leo) = (x.n.ejercito(leo_col).unwrap().columna.lider, ids::ejercito(leo_col));
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut gus_c, _, _) = w.conectar(hola("ok:gus", TipoCliente::ClienteUnity)).await;
    let zona = (Punto::new(centro.x - radio - 20 * U, centro.y - radio), Punto::new(centro.x + radio, centro.y + radio));
    ana_c.enviar(rect(zona.0, zona.1)).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej).is_none(), "gus está fuera de todo ojo de F1");
    let niebla = de_ana.niebla.clone();

    ana_c.enviar(mc::Cuerpo::Vista(pb::CambiarVista { pausa: true, ..Default::default() })).await;
    silencio(&mut ana_c).await;
    let (_, r) = dar_todo(&mut gus_c, "g1", marchar(gus, en_tierra(&m.0, centro, -radio / 2, 0))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let (mut t, mut pasos) = (t0, 0);
    while t < t0 + 3 * MS_POR_MINUTO {
        t += 10_000;
        avanzar(&mut admin_c, &mut pasos, t).await;
    }
    let llegado = pendiente(&mut ana_c).await;
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.iter().flat_map(|d| &d.cambios).all(|c| c.id != ej), "la columna de gus no le llega en pausa");
    assert!(deltas.iter().all(|d| d.niebla.is_none()), "ni la niebla");
    assert_eq!(de_ana.niebla, niebla);
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej_leo).is_some(), "la columna de leo está a su lado");
    let (mut leo_c, _, _) = w.conectar(hola("ok:leo", TipoCliente::ClienteUnity)).await;
    let (_, r) = dar_todo(&mut leo_c, "l1", marchar(leo, fuera)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    let mut quitas = Vec::new();
    while quitas.is_empty() && t < t0 + 60 * MS_POR_MINUTO {
        t += 10_000;
        avanzar(&mut admin_c, &mut pasos, t).await;
        let llegado = pendiente(&mut ana_c).await;
        let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
        quitas.extend(deltas.iter().flat_map(|d| &d.cambios).filter(|c| c.tipo == pb::TipoCambio::CambioQuita as i32).map(|c| c.id.clone()));
    }
    assert_eq!(quitas, [ids::heroe(leo), ej_leo], "sale la columna de leo con su héroe y nada más");

    ana_c.enviar(mc::Cuerpo::Vista(pb::CambiarVista { rectangulo: Some(pb::Rectangulo { min: Some(pb::Punto { x: zona.0.x, y: zona.0.y }), max: Some(pb::Punto { x: zona.1.x, y: zona.1.y }) }), pausa: false, peticion: 7 })).await;
    let llegado = [ana_c.esperar().await.cuerpo.unwrap()];
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.len() == 1 && deltas[0].peticion_vista == 7, "{llegado:?}");
    assert!(de_ana.get(TipoEntidad::Ejercito, &ej).is_some(), "la columna de gus, al volver");
    ana_c.enviar(mc::Cuerpo::Vista(pb::CambiarVista { rectangulo: Some(pb::Rectangulo { min: Some(pb::Punto { x: zona.0.x, y: zona.0.y }), max: Some(pb::Punto { x: zona.1.x, y: zona.1.y }) }), pausa: false, peticion: 8 })).await;
    let llegado = [ana_c.esperar().await.cuerpo.unwrap()];
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    assert!(deltas.len() == 1 && deltas[0].peticion_vista == 8 && deltas[0].cambios.is_empty(), "{llegado:?}");
    pendiente(&mut ana_c).await;
    let n = w.parar().await;
    assert_eq!(de_ana.ahora(), proyeccion(&n, Perspectiva::Faccion(1), ana, Rect { min: zona.0, max: zona.1 }));
}

#[test]
#[ignore = "medición"]
fn coste_de_la_vista_con_300_columnas_y_30_facciones() {
    let m = con_mundo!();
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let mut n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
    let mut rng = base::Rng::nuevo(11);
    let campamentos: Vec<Punto> = m.0.campamentos().iter().map(|c| c.posicion.map(|p| Punto::new(p.x, p.y)).unwrap()).collect();
    for i in 0..campamentos.len() {
        let f = i as u32 + 1;
        let sitio = sitio_rico(&n, &m.0, i, f);
        let col = n.crear_ejercito(0, &format!("c{}", f - 1), f, sitio, 500, 100_000).unwrap();
        assert!(n.aplicar_en(0, Peticion::nueva("admin", &format!("fc{i}"), Comando::DarCaravanaFundacion { ejercito: col }).de_admin()).aceptada());
        assert!(n.aplicar_en(0, Peticion::nueva(&format!("c{}", f - 1), &format!("f{i}"), Comando::Fundar { ejercito: col, calle: None })).aceptada());
    }
    let mut cols = Vec::new();
    for i in 0..300u32 {
        let c = campamentos[i as usize % campamentos.len()];
        let p = loop {
            let p = Punto::new(c.x + rng.por_debajo(300_000) as i64 - 150_000, c.y + rng.por_debajo(300_000) as i64 - 150_000);
            if m.0.transitable_en(p.x, p.y) {
                break p;
            }
        };
        cols.push((n.crear_ejercito(0, &format!("c{}", i % 30), i % 30 + 1, p, 500, 100_000).unwrap(), c, format!("c{}", i % 30)));
    }
    for (k, (col, c, cuenta)) in cols.iter().enumerate() {
        let d = Punto::new(c.x + rng.por_debajo(300_000) as i64 - 150_000, c.y + rng.por_debajo(300_000) as i64 - 150_000);
        n.aplicar_en(0, Peticion::nueva(cuenta, &format!("o{k}"), Comando::MarcharA { ejercito: *col, destino: d }));
    }
    n.avanzar_hasta(30 * MS_POR_MINUTO);
    let rect = todo();
    let medir = |veces: u32, f: &dyn Fn()| {
        let i0 = std::time::Instant::now();
        for _ in 0..veces {
            f();
        }
        i0.elapsed().as_secs_f64() * 1e6 / f64::from(veces)
    };
    let de = medir(20, &|| drop(Mirada::de(&n, Perspectiva::Faccion(1))));
    let mirada = Mirada::de(&n, Perspectiva::Faccion(1));
    let vacio = BTreeMap::new();
    let sellos = medir(50, &|| drop(mirada.contenido(None, rect, &vacio)));
    let todo_ = medir(20, &|| drop(mirada.contenido(None, rect, &vacio).iter().filter_map(|x| x.cuerpo()).collect::<Vec<_>>()));
    let cuantas = mirada.contenido(None, rect, &vacio).len();
    let ronda = medir(3, &|| (1..=30).for_each(|f| drop(Mirada::de(&n, Perspectiva::Faccion(f)).contenido(None, rect, &vacio))));
    println!("Mirada::de (una Facción): {de:.0} µs; contenido con sellos: {sellos:.0} µs ({cuantas} entidades); con cuerpos: {todo_:.0} µs; una ronda de 30 perspectivas: {:.1} ms", ronda / 1000.0);
    let de_todas = medir(20, &|| drop(vista::DeTodas::de(&n)));
    let comun = Arc::new(vista::DeTodas::de(&n));
    let con = medir(20, &|| drop(Mirada::con(&n, Perspectiva::Faccion(1), comun.clone())));
    println!("lo de todas las perspectivas: {de_todas:.0} µs; Mirada::con (una Facción, con lo de todas hecho): {con:.0} µs");
}

#[tokio::test]
async fn el_directorio_lleva_todas_las_facciones_a_quien_tiene_faccion_y_solo_vuelve_a_viajar_la_que_cambia() {
    let m = con_mundo!();
    let x = escenario(m);
    let (centro, radio, dora) = (x.centro, x.radio, x.dora);
    let todas: Vec<String> = x.n.estado().politica.facciones.iter().map(|f| ids::faccion(f.id)).collect();
    assert!(todas.len() >= 3, "{todas:?}");
    let ciudadanos_f1 = x.n.estado().politica.facciones.get(1).unwrap().ciudadanos.len() as u32;
    let w = arrancar_con(x.n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana_c, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    ana_c.enviar(rect(Punto::new(centro.x - radio, centro.y - radio), Punto::new(centro.x + radio, centro.y + radio))).await;
    let mut de_ana = Cliente::default();
    de_ana.aplicar(&[ana_c.esperar().await.cuerpo.unwrap()], "VISTA:f-1");
    let del_directorio = |c: &Cliente| -> Vec<pb::FaccionDelDirectorio> { c.entidades.values().filter_map(|x| if let Cuerpo::FaccionDelDirectorio(f) = x { Some(f.clone()) } else { None }).collect() };
    let d = del_directorio(&de_ana);
    assert_eq!(d.iter().map(|f| f.id.clone()).collect::<Vec<_>>(), todas, "todas, también la propia y las que no nombra lo que ve");
    assert!(de_ana.get(TipoEntidad::Faccion, "f-3").is_none(), "la forma pública completa sigue siendo solo de las que nombra lo que ve");
    assert_eq!((d[0].ciudadanos, d[0].derrotada, d[0].sigilo.is_some()), (ciudadanos_f1, false, true));
    let (mut dora_c, _, _) = w.conectar(hola("ok:dora", TipoCliente::ClienteUnity)).await;
    let solicitud = orden::Cuerpo::SolicitarIngreso(pb::OrdenSolicitarIngreso { faccion_id: "f-2".into() });
    assert_eq!(directorio_tras(&mut dora_c, "d1", solicitud, &mut ana_c, &mut de_ana).await, Vec::<String>::new());
    let mut nivel = admin("fijar_nivel_faccion", &[("faccion_id", "f-2")]);
    if let orden::Cuerpo::Administracion(o) = &mut nivel {
        o.parametros.as_mut().unwrap().fields.insert("nivel".into(), prost_types::Value { kind: Some(prost_types::value::Kind::NumberValue(3.0)) });
    }
    assert_eq!(directorio_tras(&mut admin_c, "d2", nivel, &mut ana_c, &mut de_ana).await, ["f-2"]);
    assert_eq!(del_directorio(&de_ana).iter().find(|f| f.id == "f-2").unwrap().nivel, 3);
    let nueva = admin("fijar_faccion_de_heroe", &[("heroe_id", &ids::heroe(dora)), ("faccion_id", "f-9")]);
    assert_eq!(directorio_tras(&mut admin_c, "d3", nueva, &mut ana_c, &mut de_ana).await, ["f-9"]);
    assert!(del_directorio(&de_ana).iter().any(|f| f.id == "f-9" && f.ciudadanos == 1));
    w.parar().await;
}

async fn directorio_tras(quien: &mut ClientePrueba, peticion: &str, orden: orden::Cuerpo, ana_c: &mut ClientePrueba, de_ana: &mut Cliente) -> Vec<String> {
    let (_, r) = dar_todo(quien, peticion, orden).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let llegado = pendiente(ana_c).await;
    let deltas = de_ana.aplicar(&llegado, "VISTA:f-1");
    deltas.iter().flat_map(|d| &d.cambios).filter(|c| c.entidad == TipoEntidad::FaccionDelDirectorio as i32).map(|c| c.id.clone()).collect()
}

#[test]
fn quien_esta_dentro_de_una_plaza_ajena_ve_su_trazado_y_sus_ordenes_de_mercado_abiertas_y_desde_fuera_no() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let plaza = x.plaza;
    x.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: asentamiento::catalogo::Tipo::Mercado });
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: false });
    let t = x.n.ahora() + 9 * 60 * MS_POR_MINUTO;
    x.n.avanzar_hasta(t);
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
    let orden = x.ok("ana", Comando::ColocarOrdenMercado { asentamiento: plaza, venta: true, recurso: asentamiento::Recurso::Madera, cantidad: 10_000, precio: None, a_cambio: false, duracion: None }).creadas[0];
    let eva = x.ok("eva", Comando::CrearHeroe { cuenta: "eva".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: eva, faccion: Some(2) });
    let (id_plaza, id_orden) = (ids::asentamiento(plaza), ids::orden_de_mercado(orden));
    let mira = |n: &Nucleo, quien: u64, f: u32| {
        let m = Mirada::de(n, Perspectiva::Faccion(f));
        m.contenido(Some(quien), todo(), &BTreeMap::new()).into_iter().filter_map(|v| v.cuerpo()).map(|c| (contrato::almacen::clave(&c), c)).collect::<BTreeMap<_, _>>()
    };
    let plaza_de = |e: &BTreeMap<(i32, String), Cuerpo>| match e.get(&(TipoEntidad::Asentamiento as i32, id_plaza.clone())) {
        Some(Cuerpo::Asentamiento(a)) => Some(a.clone()),
        _ => None,
    };
    let tiene_orden = |e: &BTreeMap<(i32, String), Cuerpo>| e.contains_key(&(TipoEntidad::OrdenMercado as i32, id_orden.clone()));

    let fuera = mira(&x.n, eva, 2);
    assert!(plaza_de(&fuera).is_none_or(|a| a.trazado.is_none()));
    assert!(!tiene_orden(&fuera));

    let puerta = x.n.estado().asentamientos[&plaza].posicion;
    let t = x.n.ahora();
    let columna = x.n.crear_ejercito(t, "eva", 2, base::Punto::new(puerta.x + 1_000, puerta.y), 500, 100_000).unwrap();
    x.ok("admin", Comando::DarSuministro { ejercito: columna, recurso: asentamiento::Recurso::Oro, cantidad: 100_000 });
    x.ok("eva", Comando::ComerciarEnPlaza { ejercito: columna, orden, cantidad: 5_000 });
    let propia = nucleo::proyeccion::propios::orden_de_mercado(&x.n, x.n.libro_ordenes().orden(orden).unwrap());
    assert!(propia.comision_ajena > 0 && propia.comision_propia == 0, "{propia:?}");

    x.ok("admin", Comando::ColocarHeroe { heroe: eva, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let dentro = mira(&x.n, eva, 2);
    let a = plaza_de(&dentro).expect("la plaza donde está");
    let interior = nucleo::proyeccion::interior::asentamiento(&x.n, plaza).unwrap();
    assert!(a.trazado.is_some());
    assert_eq!(a.trazado, interior.trazado);
    assert!(!a.edificios.is_empty());
    assert!(a.almacen.is_empty() && a.poblacion.is_none() && a.cargos.is_none() && a.presentes_ids.is_empty(), "ni almacén, ni población, ni cargos, ni quién está: {a:?}");
    let Some(Cuerpo::OrdenMercado(o)) = dentro.get(&(TipoEntidad::OrdenMercado as i32, id_orden.clone())) else { panic!("la orden abierta") };
    assert_eq!((o.asentamiento_id.as_str(), o.estado, o.apartado, o.comision_ajena), (id_plaza.as_str(), pb::EstadoOrden::OrdenActiva as i32, 0, 0), "lo apartado y la comisión son de quien ve las órdenes propias");

    x.ok("ana", Comando::CancelarOrdenMercado { orden });
    assert!(!tiene_orden(&mira(&x.n, eva, 2)));
    x.ok("admin", Comando::ColocarHeroe { heroe: eva, ubicacion: Ubicacion::Mercenarios(0) });
    assert!(plaza_de(&mira(&x.n, eva, 2)).is_none_or(|a| a.trazado.is_none()));
}

#[test]
fn quien_esta_dentro_de_un_pueblo_ve_su_planta_sea_de_su_faccion_o_ajeno_y_al_salir_no() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let plaza = x.plaza;
    let pueblo = comun::levantar_cantera(&mut x.n, "fundador", plaza).expect("hay piedra en la zona");
    let mut t = x.n.ahora();
    while !x.n.pueblo(pueblo).is_some_and(|(_, p)| p.activo()) {
        t += 60 * MS_POR_MINUTO;
        assert!(t < 30 * 24 * 60 * MS_POR_MINUTO, "el pueblo debería estar en pie");
        x.n.avanzar_hasta(t);
    }
    x.ok("admin", comun::acceso(plaza, true, true, false));
    let sitio = x.n.posicion_de_pueblo(pueblo).unwrap();
    let t = x.n.ahora();
    let col_pia = x.n.crear_ejercito(t, "pia", 1, Punto::new(sitio.x + U, sitio.y), 500, 100_000).unwrap();
    let col_eva = x.n.crear_ejercito(t, "eva", 2, Punto::new(sitio.x, sitio.y + U), 500, 100_000).unwrap();
    let (pia, eva) = (x.n.estado().ejercitos[&col_pia].columna.lider, x.n.estado().ejercitos[&col_eva].columna.lider);
    let id_pueblo = ids::pueblo(pueblo);
    let mira = |n: &Nucleo, quien: u64, f: u32| {
        let m = Mirada::de(n, Perspectiva::Faccion(f));
        m.contenido(Some(quien), todo(), &BTreeMap::new()).into_iter().filter_map(|v| Some((v.sello, v.cuerpo()?))).map(|(sello, c)| (contrato::almacen::clave(&c), (sello, c))).collect::<BTreeMap<_, _>>()
    };
    let pueblo_de = |e: &BTreeMap<(i32, String), (vista::Sello, Cuerpo)>| match e.get(&(TipoEntidad::Pueblo as i32, id_pueblo.clone())) {
        Some((s, Cuerpo::Pueblo(p))) => Some((*s, p.clone())),
        _ => None,
    };
    let sin_planta = |p: &pb::Pueblo| p.planta.is_empty() && p.trazado.is_none() && p.nivel_madre.is_none();

    let (sello_fuera, fuera) = pueblo_de(&mira(&x.n, pia, 1)).expect("su pueblo, que se ve");
    assert!(sin_planta(&fuera) && fuera.almacen_local.is_some());

    x.ok("pia", Comando::EntrarEnPueblo { pueblo, heroe: pia });
    let (sello_dentro, p) = pueblo_de(&mira(&x.n, pia, 1)).expect("el pueblo donde está");
    assert_ne!(sello_dentro, sello_fuera, "la copia con planta llega al entrar");
    let vista_planta = x.n.planta_de_pueblo(pueblo).unwrap();
    assert!(!p.planta.is_empty() && p.planta.len() == vista_planta.piezas.len());
    assert!(p.planta.iter().all(|e| e.id.starts_with(&format!("{id_pueblo}-")) && e.ancho > 0 && e.alto > 0 && e.posicion.is_some()), "{:?}", p.planta);
    assert!(p.planta.iter().any(|e| e.tipo == "cantera"), "el ancla es la cantera: {:?}", p.planta.iter().map(|e| &e.tipo).collect::<Vec<_>>());
    let tr = p.trazado.clone().expect("el trazado de la planta");
    assert_eq!((tr.radio_ul, tr.calles.len()), (vista_planta.radio_ul, vista_planta.calles.len()));
    assert_eq!(p.nivel_madre, Some(3));
    assert!(p.almacen_local.is_some(), "de su Facción, entero");

    x.ok("eva", Comando::EntrarEnPueblo { pueblo, heroe: eva });
    let (_, q) = pueblo_de(&mira(&x.n, eva, 2)).expect("el pueblo ajeno donde está");
    assert_eq!((&q.planta, &q.trazado, q.nivel_madre), (&p.planta, &p.trazado, p.nivel_madre));
    assert!(q.almacen_local.is_none() && q.carro_acarreo_id.is_none() && q.guarnicion_escuadron_id.is_none(), "{q:?}");

    x.ok("pia", Comando::SalirDePueblo { pueblo, heroe: pia });
    let (sello, despues) = pueblo_de(&mira(&x.n, pia, 1)).expect("su pueblo");
    assert!(sin_planta(&despues));
    assert_eq!(sello.1, 0);
    x.ok("eva", Comando::SalirDePueblo { pueblo, heroe: eva });
    assert!(pueblo_de(&mira(&x.n, eva, 2)).is_none_or(|(_, p)| sin_planta(&p)));
}

#[test]
fn quien_esta_dentro_de_una_plaza_ajena_ve_su_muralla_y_sus_obras_pero_no_su_cola() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let plaza = x.plaza;
    for r in [asentamiento::Recurso::Madera, asentamiento::Recurso::Piedra, asentamiento::Recurso::Oro] {
        x.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 5_000_000 });
    }
    x.ok("ana", Comando::ComprometerRecinto { asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, nivel: 1 });
    x.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: asentamiento::catalogo::Tipo::Mercado });
    x.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: asentamiento::catalogo::Tipo::Taberna });
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: false });
    let t = x.n.ahora() + 2 * MS_POR_MINUTO;
    x.n.avanzar_hasta(t);
    let eva = x.ok("eva", Comando::CrearHeroe { cuenta: "eva".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: eva, faccion: Some(2) });
    x.ok("admin", Comando::ColocarHeroe { heroe: eva, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let mirada = Mirada::de(&x.n, Perspectiva::Faccion(2));
    let v = mirada.contenido(Some(eva), todo(), &BTreeMap::new());
    let a = v
        .iter()
        .find(|e| e.clave == (TipoEntidad::Asentamiento as i32, plaza))
        .and_then(|e| match e.cuerpo() {
            Some(Cuerpo::Asentamiento(a)) => Some(a),
            _ => None,
        })
        .expect("la plaza donde está");
    let interior = nucleo::proyeccion::interior::asentamiento(&x.n, plaza).unwrap();
    let estado = |e: pb::EstadoEdificio| e as i32;
    assert!(interior.edificios.iter().any(|b| b.estado == estado(pb::EstadoEdificio::EdificioEnConstruccion)), "hay una obra en curso: {:?}", interior.edificios);
    assert!(interior.edificios.iter().any(|b| b.estado == estado(pb::EstadoEdificio::EdificioEnCola)), "y algo en la cola: {:?}", interior.edificios);
    let visibles: Vec<pb::Edificio> = interior
        .edificios
        .iter()
        .filter(|b| b.estado != estado(pb::EstadoEdificio::EdificioEnCola) || b.danado)
        .map(|b| pb::Edificio { fuente_id: None, prioridad: None, pausado_por_almacen_lleno: false, ..b.clone() })
        .collect();
    assert_eq!(a.edificios, visibles);
    assert!(!interior.recintos.is_empty());
    assert_eq!(a.recintos, interior.recintos.iter().map(|r| pb::Recinto { siguiente_celda_en_ms: None, ..r.clone() }).collect::<Vec<_>>());
    assert!(a.almacen.is_empty() && a.poblacion.is_none() && a.cargos.is_none() && a.presentes_ids.is_empty() && a.decisiones.is_empty() && a.decisiones_elegibles.is_empty() && !a.via_rapida);
}

fn mira_todo(n: &Nucleo, p: Perspectiva, quien: u64) -> BTreeMap<(i32, String), Cuerpo> {
    Mirada::de(n, p).contenido(Some(quien), todo(), &BTreeMap::new()).into_iter().filter_map(|v| v.cuerpo()).map(|c| (contrato::almacen::clave(&c), c)).collect()
}

#[test]
fn la_columna_ajena_que_entro_en_un_lugar_no_sale_en_la_vista() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (plaza, centro, ana) = (x.plaza, x.centro, x.ana);
    let col = x.n.crear_ejercito(x.n.ahora(), "zoe", 2, Punto::new(centro.x + 2_000, centro.y), 500, 100_000).unwrap();
    let zoe = x.n.ejercito(col).unwrap().columna.lider;
    let clave = (TipoEntidad::Ejercito as i32, ids::ejercito(col));
    assert!(mira_todo(&x.n, Perspectiva::Faccion(1), ana).contains_key(&clave), "en el mapa, junto a la plaza, se ve");
    x.ok("admin", comun::acceso(plaza, true, true, true));
    x.ok("zoe", Comando::Guarnecer { asentamiento: plaza, heroe: zoe });
    assert!(!x.n.en_el_mapa(col), "dentro, con su columna");
    let vista = mira_todo(&x.n, Perspectiva::Faccion(1), ana);
    assert!(!vista.contains_key(&clave), "dentro de la plaza, no (su héroe, de visita en la plaza de F1, sí lo ve F1 por su plaza)");
}

#[test]
fn la_vista_del_campamento_no_dice_quien_esta_dentro() {
    let m = con_mundo!();
    let x = escenario(m);
    let dora = x.dora;
    let vista = mira_todo(&x.n, Perspectiva::Heroe(dora), dora);
    let Some(Cuerpo::CampamentoMercenarios(c)) = vista.get(&(TipoEntidad::CampamentoMercenarios as i32, ids::campamento(0))) else { panic!("ve el campamento donde está") };
    assert!(c.presentes_ids.is_empty() && c.residentes_ids.is_empty(), "{c:?}");
}

#[test]
fn la_caravana_ajena_que_vuelve_de_tu_plaza_no_se_ve_a_traves_de_la_niebla() {
    use asentamiento::Recurso::{Cobre, Madera};
    use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
    let m = con_mundo!();
    let mut x = escenario(m);
    let (plaza, ana) = (x.plaza, x.ana);
    let sitio = sitio_rico(&x.n, &m.0, 3, 2);
    let col = x.n.crear_ejercito(x.n.ahora(), "bea", 2, sitio, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
    let suya = x.ok("bea", Comando::Fundar { ejercito: col, calle: None }).creadas[0];
    for p in [plaza, suya] {
        x.ok("admin", Comando::DarRecursos { asentamiento: p, recurso: Madera, cantidad: 350_000 });
        x.ok("admin", Comando::AnadirEdificio { asentamiento: p, tipo: asentamiento::catalogo::Tipo::Mercado });
        x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: p, pausada: false });
    }
    let t = x.n.ahora() + 9 * 60 * MS_POR_MINUTO;
    x.n.avanzar_hasta(t);
    let k = x.ok("admin", Comando::CrearCaravana { asentamiento: suya }).creadas[0];
    x.ok("admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
    x.ok("admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
    x.ok("admin", Comando::TerminarCaravana { caravana: k });
    x.ok("admin", Comando::DarRecursos { asentamiento: suya, recurso: Cobre, cantidad: 100_000 });
    enviar_con_encargo(&mut x, k, plaza);
    for _ in 0..(3 * 24 * 6) {
        if x.n.caravana(k).is_some_and(|c| c.estado == EstadoCaravana::Retornando) {
            break;
        }
        let t = x.n.ahora() + 10 * MS_POR_MINUTO;
        x.n.avanzar_hasta(t);
    }
    let plan = x.n.caravana(k).and_then(|c| c.plan.clone()).expect("vuelve a casa");
    assert_eq!(x.n.caravana(k).unwrap().destino, Some(plaza as u32), "de vuelta, `destino` es la plaza de la que viene");
    x.n.avanzar_hasta((plan.inicio().unwrap() + plan.fin().unwrap()) / 2);
    assert_eq!(x.n.caravana(k).unwrap().estado, EstadoCaravana::Retornando);
    assert!(!mira_todo(&x.n, Perspectiva::Faccion(1), ana).contains_key(&(TipoEntidad::Caravana as i32, ids::caravana(k))), "a medio camino de casa, F1 ya no la ve");
}

#[test]
fn al_mover_el_rectangulo_la_red_de_caminos_se_vuelve_a_mandar() {
    use asentamiento::Recurso::{Cobre, Madera};
    use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
    let m = con_mundo!();
    let mut x = escenario(m);
    let (plaza, ana) = (x.plaza, x.ana);
    let sitio = sitio_rico(&x.n, &m.0, 3, 2);
    let col = x.n.crear_ejercito(x.n.ahora(), "bea", 2, sitio, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
    let suya = x.ok("bea", Comando::Fundar { ejercito: col, calle: None }).creadas[0];
    for p in [plaza, suya] {
        x.ok("admin", Comando::DarRecursos { asentamiento: p, recurso: Madera, cantidad: 350_000 });
        x.ok("admin", Comando::AnadirEdificio { asentamiento: p, tipo: asentamiento::catalogo::Tipo::Mercado });
        x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: p, pausada: false });
    }
    let t = x.n.ahora() + 9 * 60 * MS_POR_MINUTO;
    x.n.avanzar_hasta(t);
    let k = x.ok("admin", Comando::CrearCaravana { asentamiento: suya }).creadas[0];
    x.ok("admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
    x.ok("admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
    x.ok("admin", Comando::TerminarCaravana { caravana: k });
    x.ok("admin", Comando::DarRecursos { asentamiento: suya, recurso: Cobre, cantidad: 100_000 });
    enviar_con_encargo(&mut x, k, plaza);
    for _ in 0..(3 * 24 * 6) {
        if x.n.caravana(k).is_some_and(|c| c.estado == EstadoCaravana::Retornando) {
            break;
        }
        let t = x.n.ahora() + 10 * MS_POR_MINUTO;
        x.n.avanzar_hasta(t);
    }

    let mirada = Mirada::de(&x.n, Perspectiva::Faccion(1));
    let c = x.n.estado().asentamientos[&plaza].posicion;
    let mut vistas = BTreeMap::new();
    for min_x in (c.x - 60_000..c.x + 60_000).step_by(1_000) {
        for lado in [6_000, 12_000, 24_000] {
            let min = Punto::new(min_x, c.y - lado / 2);
            let r = Rect { min, max: Punto::new(min.x + lado, min.y + lado) };
            let Some(v) = mirada.contenido(Some(ana), r, &BTreeMap::new()).into_iter().find(|v| v.clave.0 == TipoEntidad::RedCaminos as i32) else { continue };
            let sello = format!("{:?}", v.sello);
            let cuerpo = v.cuerpo().expect("la red");
            assert_eq!(vistas.entry(sello).or_insert_with(|| cuerpo.clone()), &cuerpo, "{r:?}: mismo sello con otras aristas");
        }
    }
    assert!(vistas.len() > 1, "hay red a la vista");
}

#[test]
fn las_decisiones_viajan_a_quien_la_inspecciona_y_a_quien_la_cerca() {
    let m = con_mundo!();
    let mut x = escenario(m);
    let (plaza, centro) = (x.plaza, x.centro);
    let (n, _dir) = comun::mercenarios::retocado(m, &x.n, |s| s.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None);
    x.n = n;
    x.ok("admin", Comando::ElegirDecision { asentamiento: plaza, decision: "compacta".into() });
    let ejercito = x.n.crear_ejercito(x.n.ahora(), "yago", 2, Punto::new(centro.x + 2_000, centro.y), 500, 100_000).unwrap();
    let zoe = x.n.ejercito(ejercito).unwrap().columna.lider;
    let decisiones = |n: &Nucleo| {
        let vista = mira_todo(n, Perspectiva::Faccion(2), zoe);
        let Some(Cuerpo::Asentamiento(a)) = vista.get(&(TipoEntidad::Asentamiento as i32, ids::asentamiento(plaza))).cloned() else { panic!("ve la plaza") };
        assert!(a.decisiones_elegibles.is_empty() && !a.via_rapida);
        a.decisiones.into_iter().map(|d| d.id).collect::<Vec<_>>()
    };
    assert!(decisiones(&x.n).is_empty(), "mirarla no enseña lo que decidió");
    x.ok("yago", Comando::Inspeccionar { heroe: zoe, objetivo: militar::inspeccion::Objetivo::Asentamiento(plaza) });
    let informe = nucleo::proyeccion::propios::informe_de_inspeccion(&x.n, zoe, x.n.informes_de_inspeccion(zoe)[0]);
    let Some(pb::informe_inspeccion::Contenido::Plaza(p)) = informe.contenido else { panic!("la defensa de una plaza") };
    assert_eq!(p.decisiones.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["compacta"]);
    let milicia = militar::catalogo::Tropa::MiliciaLanceros;
    x.ok("admin", Comando::DarEscuadra { heroe: zoe, tropa: milicia, cantidad: x.n.estado().reglas.economia.militar.tropas.tropa(milicia).unidades });
    let otra = (0..96u32)
        .find_map(|k| {
            let p = comun::real::hacia(centro, x.radio + i64::from(40 + 10 * (k / 8)) * U, (k % 8 * 45) as i32);
            let col = x.n.crear_ejercito(x.n.ahora(), &format!("otro{k}"), 3, p, 500, 100_000).ok()?;
            x.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
            x.peticiones += 1;
            let pide = Peticion::nueva(&format!("otro{k}"), &format!("otra{k}"), Comando::Fundar { ejercito: col, calle: None });
            x.n.aplicar_en(x.n.ahora(), pide).creadas.first().copied()
        })
        .expect("cabe una segunda plaza cerca");
    comun::cerco::coronar(&mut x.n, zoe);
    let cerco = x.ok("yago", Comando::PlantarCerco { heroe: zoe, asentamiento: plaza, declara_guerra: true }).creadas[0];
    assert_eq!(decisiones(&x.n), ["compacta"], "quien la cerca las ve");
    let en_vista = |n: &Nucleo, id: u64| mira_todo(n, Perspectiva::Faccion(2), zoe).remove(&(TipoEntidad::Asentamiento as i32, ids::asentamiento(id)));
    let Some(Cuerpo::Asentamiento(cercada)) = en_vista(&x.n, plaza) else { panic!("ve la cercada") };
    assert_eq!(pb::Asentamiento { decisiones: vec![], ..cercada }, vista::plaza_avistada(&x.n, plaza), "solo el exterior, más las decisiones");
    assert!(en_vista(&x.n, otra).is_none(), "cercar una no enseña la de al lado");
    x.ok("yago", Comando::LevantarCerco { heroe: zoe, cerco });
    assert!(decisiones_si_la_ve(en_vista(&x.n, plaza)).is_empty(), "levantado el cerco, se acaba");
}

fn decisiones_si_la_ve(c: Option<Cuerpo>) -> Vec<pb::DecisionDeCiudad> {
    match c {
        Some(Cuerpo::Asentamiento(a)) => a.decisiones,
        _ => vec![],
    }
}

//! Las misiones únicas editables desde el admin (`fijar_misiones_unicas`): el catálogo vive en la partida, se cambia entero sin quitar ni cambiar de dueño ninguna, lo cumplido y lo reclamado
//! siguen por id, lo nuevo se activa, el catálogo viaja en la foto y los textos propios llegan al cliente. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;
use base::UNIDAD;
use comun::real::{self, sitio_rico, M};
use contrato::v1 as pb;
use militar::catalogo::Tropa;
use militar::heroe::Controlador;
use nucleo::misiones::{Dueno, Reglas as Unicas};
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Respuesta, Resultado};
use serde_json::{json, Value};

macro_rules! con_mundo {
    () => {
        match real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

struct X {
    n: Nucleo,
    cuenta: u64,
}

impl X {
    fn nuevo(m: &M) -> X {
        let n = Nucleo::nuevo(Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
        X { n, cuenta: 0 }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let t = self.n.ahora();
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn rechazo(&mut self, actor: &str, c: Comando) -> &'static str {
        match self.ord(actor, c).resultado {
            Resultado::Rechazada { codigo, .. } => codigo,
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        }
    }
    fn fijar(&mut self, actor: &str, v: &Value) -> Respuesta {
        self.ord(actor, Comando::FijarMisionesUnicas { catalogo: v.to_string() })
    }
    fn vigente(&self) -> Value {
        self.n.estado().misiones.catalogo.a_json()
    }
    fn cumplidas(&self, d: Dueno) -> Vec<String> {
        let r = &self.n.estado().misiones.catalogo;
        self.n.misiones_de(d).map(|x| x.cumplidas.iter().map(|&i| r.misiones[i as usize].id.clone()).collect()).unwrap_or_default()
    }
    fn oro_personal(&self, h: u64) -> i64 {
        self.n.heroe(h).unwrap().almacen_personal.get(&asentamiento::Recurso::Oro).copied().unwrap_or(0)
    }
    /// Un héroe de «ana» que ha salido del campamento: H1 cumplida.
    fn heroe_que_salio(&mut self) -> u64 {
        let h = self.ok("ana", Comando::CrearHeroe { cuenta: "ana".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        let escuadras = vec![self.n.heroe(h).unwrap().heroe.escuadra_de(Tropa::Granjeros).expect("nace con sus levas").id];
        self.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras, carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
        assert_eq!(self.cumplidas(Dueno::Heroe(h)), ["H1"]);
        h
    }
}

fn reclamar(heroe: u64, dueno: Dueno, mision: &str) -> Comando {
    Comando::ReclamarRecompensa { heroe, dueno, mision: mision.into() }
}

#[test]
fn fijar_cambia_la_recompensa_que_cobra_quien_reclama_despues_y_conserva_lo_cumplido() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe_que_salio();
    let d = Dueno::Heroe(h);
    let mut v = x.vigente();
    // H1 pasa a dar 77 de oro; y una nueva al principio de la lista (los índices del catálogo se mueven: lo cumplido va por id), con texto propio.
    v["heroe"][0]["recompensas"] = json!([{ "tipo": "oro", "cantidad": 77 }]);
    v["heroe"].as_array_mut().unwrap().insert(0, json!({ "id": "HN", "condiciones": { "alijos": 1 }, "recompensas": [{ "tipo": "oro", "cantidad": 5 }], "titulo": "Nueva", "texto": "Haz algo" }));
    assert_eq!(x.rechazo("ana", Comando::FijarMisionesUnicas { catalogo: v.to_string() }), rechazos::NO_AUTORIZADO);
    assert!(x.fijar("admin", &v).aceptada());
    assert_eq!(x.fijar("admin", &v).resultado, Resultado::SinCambios, "el mismo catálogo no cambia nada");
    // El endpoint devuelve lo fijado (la forma de la orden).
    assert_eq!(Unicas::desde(&x.vigente(), &x.n.estado().reglas.economia.militar).unwrap(), *x.n.estado().misiones.catalogo);
    assert_eq!(x.vigente()["heroe"][0]["id"], "HN");
    assert_eq!(x.vigente()["heroe"][1]["recompensas"], json!([{ "tipo": "oro", "cantidad": 77 }]));
    // Lo cumplido sigue cumplido y la reclama con la recompensa nueva.
    assert_eq!(x.cumplidas(d), ["H1"]);
    let antes = x.oro_personal(h);
    x.ok("ana", reclamar(h, d, "H1"));
    assert_eq!(x.oro_personal(h), antes + 77 * UNIDAD);
    assert_eq!(x.rechazo("ana", reclamar(h, d, "H1")), rechazos::MISION_YA_RECLAMADA);
    // La nueva está activa desde ya (sin previa) y lleva el texto propio al cliente; H3 (previa H1 cumplida) también.
    let vistas = nucleo::proyeccion::propios::misiones(&x.n, d);
    let hn = vistas.iter().find(|v| v.id == "HN").expect("HN activa");
    assert_eq!((hn.estado, hn.titulo.as_deref(), hn.texto.as_deref()), (pb::EstadoMision::MisionActiva as i32, Some("Nueva"), Some("Haz algo")));
    assert!(vistas.iter().all(|v| v.id == "HN" || (v.titulo.is_none() && v.texto.is_none())), "las del bloque no llevan textos");
    assert_eq!(x.rechazo("ana", reclamar(h, d, "HN")), rechazos::MISION_NO_CUMPLIDA);
    // La foto conserva el catálogo y lo cumplido y lo reclamado.
    let bytes = x.n.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &x.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.misiones, x.n.estado().misiones);
    assert_eq!(vuelta.misiones.catalogo.a_json(), v);
}

#[test]
fn un_catalogo_al_que_falta_un_id_o_que_cambia_un_dueno_o_no_vale_se_rechaza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let v = x.vigente();
    let quita = |lista: &str, id: &str| {
        let mut v = v.clone();
        v[lista].as_array_mut().unwrap().retain(|m| m["id"] != id);
        v
    };
    rechaza(&mut x, &quita("heroe", "H13"), rechazos::MISION_UNICAS_FALTA);
    // H13 (sin previa) pasa de héroe a plaza: cambia de dueño.
    let mut cambia = quita("heroe", "H13");
    cambia["asentamiento"].as_array_mut().unwrap().push(json!({ "id": "H13", "condiciones": { "pueblos": 1 }, "participacion": 1 }));
    rechaza(&mut x, &cambia, rechazos::MISION_UNICAS_CAMBIA_DE_DUENO);
    // Una nueva con el id de una recurrente, sin recompensa en una de héroe, con una previa que no existe o mal formada.
    let mut choca = v.clone();
    choca["faccion"].as_array_mut().unwrap().push(json!({ "id": "FG1", "condiciones": { "escuadrones": 1 }, "xp": 1 }));
    let recurrente = x.n.recurrentes().catalogo.misiones[0].id.clone();
    choca["faccion"][12]["id"] = json!(recurrente);
    rechaza(&mut x, &choca, rechazos::MISION_UNICAS_INVALIDAS);
    let mut sin_recompensa = v.clone();
    sin_recompensa["heroe"].as_array_mut().unwrap().push(json!({ "id": "HX", "condiciones": { "alijos": 1 } }));
    rechaza(&mut x, &sin_recompensa, rechazos::MISION_UNICAS_INVALIDAS);
    let mut previa = v.clone();
    previa["heroe"].as_array_mut().unwrap().push(json!({ "id": "HX", "previa": "nadie", "condiciones": { "alijos": 1 }, "recompensas": [{ "tipo": "oro", "cantidad": 1 }] }));
    rechaza(&mut x, &previa, rechazos::MISION_UNICAS_INVALIDAS);
    assert_eq!(x.rechazo("admin", Comando::FijarMisionesUnicas { catalogo: "{".into() }), rechazos::MISION_UNICAS_INVALIDAS);
    assert_eq!(x.vigente(), v, "ninguna rechazada cambió nada");
}

fn rechaza(x: &mut X, v: &Value, codigo: &str) -> Resultado {
    match x.fijar("admin", v).resultado {
        r @ Resultado::Rechazada { codigo: c, .. } if c == codigo => r,
        otro => panic!("se esperaba {codigo}: {otro:?}"),
    }
}

#[test]
fn una_mision_nueva_de_plaza_cuyo_contador_de_estado_ya_se_cumple_se_cumple_al_fijar() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let p = sitio_rico(&x.n, &m.0, 0, 1);
    let a = real::fundar(&mut x.n, "ana", 1, p);
    let mut v = x.vigente();
    v["asentamiento"].as_array_mut().unwrap().push(json!({ "id": "A99", "condiciones": { "nivel": 1 }, "participacion": 3 }));
    x.ok("admin", Comando::FijarMisionesUnicas { catalogo: v.to_string() });
    assert!(x.cumplidas(Dueno::Asentamiento(a)).contains(&"A99".to_owned()), "la plaza ya tiene nivel 1");
}

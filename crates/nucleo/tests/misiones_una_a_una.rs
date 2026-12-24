mod comun;
use asentamiento::catalogo::Tipo;
use asentamiento::edificio::Edificios;
use asentamiento::pueblos::Cultivo;
use asentamiento::Recurso;
use base::{Punto, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{self, campamento, pisable, sitio_rico, M};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::misiones::Dueno;
use nucleo::{Ajustes, Arranque, Comando, Nucleo, ObjetivoAtaque, Peticion, Reglas, Respuesta};
use std::sync::Arc;
use tecnologia::datos::{Capitulo, DefinicionEpica, HechoEpico, Logro};
use tecnologia::Contador;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;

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

fn reglas(guiada: bool) -> Reglas {
    let mut r = Reglas::default();
    for x in &mut Arc::make_mut(&mut r.economia.misiones).misiones {
        if !guiada {
            (x.previa, x.capitulo, x.rama) = (None, 0, None);
        }
    }
    let b = &mut Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let d = Arc::make_mut(&mut r.economia.datos);
    d.capacidad_inicial = 100_000_000;
    d.poblacion.min_ciudadanos_nobleza = 1;
    let t = Arc::make_mut(&mut r.economia.tecnologia);
    let c = t.buscar("canteria").unwrap();
    t.catalogo[c as usize].logro = Some(Logro::fijo(Contador::PlazasEnNivel2, 1));
    t.catalogo[c as usize].epica = Some(DefinicionEpica {
        nombre: "Canto de la piedra".into(),
        capitulos: vec![Capitulo { hecho: HechoEpico::Obra, cantidad: 1, edificio: Some(Tipo::Almacen) }, Capitulo { hecho: HechoEpico::Obra, cantidad: 1, edificio: None }],
    });
    t.indexar();
    comun::con_liderazgo_de_tope(r)
}

struct X {
    n: Nucleo,
    cuenta: u64,
}

impl X {
    fn nuevo(m: &M) -> X {
        X::con(m, false)
    }
    fn con(m: &M, guiada: bool) -> X {
        let n = Nucleo::nuevo(Arranque { reglas: reglas(guiada), ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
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
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn hasta(&mut self, paso: i64, veces: u32, listo: impl Fn(&X) -> bool) -> bool {
        for _ in 0..veces {
            if listo(self) {
                return true;
            }
            self.avanzar(paso);
        }
        listo(self)
    }
    fn cumplida(&self, d: Dueno, id: &str) -> bool {
        let r = &self.n.estado().reglas.economia.misiones;
        self.n.misiones_de(d).is_some_and(|x| x.cumplidas.iter().any(|&i| r.misiones[i as usize].id == id))
    }
    fn cumple(&mut self, d: Dueno, id: &str, hecho: impl FnOnce(&mut X)) {
        assert!(!self.cumplida(d, id), "{id} ya estaba cumplida antes de su hecho");
        hecho(self);
        assert!(self.cumplida(d, id), "{id} no se cumple con su hecho: {:?}", self.n.misiones_de(d));
    }
    fn heroe(&mut self, cuenta: &str, campamento: u32) -> u64 {
        self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
    }
    fn columna(&mut self, cuenta: &str, faccion: u32, p: Punto, viveres: i64) -> (u64, u64) {
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, cuenta, faccion, p, 500, viveres).unwrap();
        (col, self.n.ejercito(col).unwrap().columna.lider)
    }
    fn plaza(&mut self, m: &M, cuenta: &str, faccion: u32, i: usize) -> u64 {
        let p = sitio_rico(&self.n, &m.0, i, faccion);
        real::fundar(&mut self.n, cuenta, faccion, p)
    }
    fn heroe_en(&mut self, cuenta: &str, plaza: u64) -> u64 {
        let h = self.heroe(cuenta, 0);
        let f = self.n.estado().asentamientos[&plaza].faccion;
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(f) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }
    fn llenar(&mut self, plaza: u64) {
        for r in asentamiento::recurso::TODOS {
            let _ = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso: r, cantidad: 20_000_000 });
        }
    }
    fn plaza_quieta(&mut self, m: &M, nivel: u32) -> u64 {
        let a = self.plaza(m, "ana", 1, 0);
        self.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
        if nivel > 1 {
            self.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel });
        }
        self.llenar(a);
        a
    }
    fn levantar(&mut self, plaza: u64, tipo: Tipo) {
        self.llenar(plaza);
        self.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo });
        let listo = self.hasta(HORA, 24 * 6, |x| x.n.economia(plaza).is_some_and(|e| e.edificios.activos(tipo) > 0));
        assert!(listo, "{tipo:?} no se levantó a tiempo");
    }
    fn rey(&self, cuenta: &str) -> u64 {
        self.n.heroes().find(|h| h.cuenta == cuenta).unwrap().heroe.id
    }
    fn posicion(&self, plaza: u64) -> Punto {
        self.n.estado().asentamientos[&plaza].posicion
    }
}

#[test]
fn h1_salir_al_mundo() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    x.cumple(Dueno::Heroe(h), "H1", |x| {
        x.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    });
}

#[test]
fn h3_llegar_al_final_del_camino() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    let col = x.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let c0 = campamento(&m.0, 0);
    let marcha = (1..40).flat_map(|k| (0..8).map(move |g| (k, g))).any(|(k, g)| {
        let destino = comun::real::hacia(c0, k * 5_000, g * 45);
        x.ord("ana", Comando::MarcharA { ejercito: col, destino }).aceptada()
    });
    assert!(marcha, "hay algún destino por tierra cerca del campamento");
    let fin = x.n.ejercito(col).unwrap().plan.fin().unwrap();
    x.cumple(Dueno::Heroe(h), "H3", |x| x.n.avanzar_hasta(fin));
}

#[test]
fn h4_repostar_en_una_plaza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    x.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Recurso::Trigo, cantidad: 1_000_000 });
    let (_, h) = x.columna("ana", 1, x.posicion(a), 5_000);
    x.cumple(Dueno::Heroe(h), "H4", |x| {
        x.ok("ana", Comando::Repostar { heroe: h, asentamiento: a });
    });
}

#[test]
fn h5_entrar_en_una_faccion() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    x.cumple(Dueno::Heroe(h), "H5", |x| {
        x.ok("ana", Comando::CrearFaccion { heroe: h, nombre: "Micenas".into(), sigilo: None });
    });
    let b = x.heroe("beto", 0);
    let f = x.n.heroe(h).unwrap().faccion.unwrap();
    x.cumple(Dueno::Heroe(b), "H5", |x| {
        x.ok("beto", Comando::SolicitarIngreso { heroe: b, faccion: f });
        x.ok("ana", Comando::ResponderSolicitud { heroe: h, faccion: f, solicitante: b, aceptar: true });
    });
}

#[test]
fn h6_reclutar_una_escuadra_nueva() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    x.avanzar(24 * HORA);
    let h = x.heroe_en("ana", a);
    x.cumple(Dueno::Heroe(h), "H6", |x| {
        x.ok("ana", Comando::ReclutarTropa { asentamiento: a, heroe: h, tropa: Tropa::MiliciaLanceros });
    });
}

#[test]
fn h7_reclutar_un_ejercito_de_verdad() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    x.ok("admin", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["hostigamiento_tribal".into(), "cria_caballar".into(), "escudos_ligeros".into()] });
    for t in [Tipo::GaleriaDeTiro, Tipo::Caballerizas, Tipo::Barracon] {
        x.levantar(a, t);
    }
    x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: false });
    for _ in 0..6 {
        x.avanzar(24 * HORA);
        x.llenar(a);
    }
    let h = x.heroe_en("ana", a);
    x.cumple(Dueno::Heroe(h), "H7", |x| {
        for tropa in [Tropa::MiliciaLanceros, Tropa::LancerosMimbre, Tropa::Honderos, Tropa::ExploradoresCaballo] {
            let r = x.ord("ana", Comando::ReclutarTropa { asentamiento: a, heroe: h, tropa });
            assert!(r.aceptada(), "{tropa:?}: {r:?} con {:?}", x.n.economia(a).unwrap().poblacion);
        }
    });
}

#[test]
fn h8_unirse_a_un_ejercito() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    x.plaza(m, "ana", 1, 0);
    let (a, b) = (x.heroe("ana", 0), x.heroe("beto", 0));
    for h in [a, b] {
        x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
    }
    let ej = x.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: a, escuadras: vec![], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    x.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: b, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    x.cumple(Dueno::Heroe(b), "H8", |x| {
        x.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    });
}

fn bandidos_y_arqueros(x: &mut X, m: &M, cuenta: &str, faccion: u32, donde: Punto) -> (u64, u64) {
    let (b, cerca) = (0..12)
        .find_map(|j| {
            let cerca = pisable(&m.0, donde, 1_000 + j * 12_000, 0);
            let r = x.ord("admin", Comando::ColocarBandidos { posicion: cerca, nivel: 1 });
            r.aceptada().then(|| (r.creadas[0], cerca))
        })
        .expect("hay sitio para los bandidos");
    let (_, h) = x.columna(cuenta, faccion, pisable(&m.0, cerca, -1_000, 0), 350_000);
    let unidades = militar::Reglas::cargar().tropas.tropa(Tropa::ArquerosCompuesto).unidades;
    x.ok("admin", Comando::DarEscuadra { heroe: h, tropa: Tropa::ArquerosCompuesto, cantidad: unidades });
    (b, h)
}

fn descampado(m: &M, k: i64) -> Punto {
    pisable(&m.0, campamento(&m.0, 0), 40_000 + k * 8_000, 30_000)
}

#[test]
fn h9_combatir_en_una_batalla() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (b, h) = bandidos_y_arqueros(&mut x, m, "ana", 1, descampado(m, 0));
    x.cumple(Dueno::Heroe(h), "H9", |x| {
        x.ok("ana", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
    });
}

#[test]
fn h10_destruir_un_campamento_de_bandidos() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (b, h) = bandidos_y_arqueros(&mut x, m, "ana", 1, descampado(m, 0));
    x.cumple(Dueno::Heroe(h), "H10", |x| {
        x.ok("ana", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
        assert!(x.n.campamento_de_bandidos(b).is_none(), "el campamento cae");
    });
}

#[test]
fn h11_abrir_un_alijo() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let puerta = campamento(&m.0, 0);
    let (alijo, sitio) = m.0.alijos().iter().enumerate().map(|(i, a)| (i as u32, Punto::new(a.posicion.unwrap().x, a.posicion.unwrap().y))).min_by_key(|(_, p)| p.dist2(puerta)).expect("hay alijos");
    let (_, h) = x.columna("ana", 1, sitio, 100_000);
    x.cumple(Dueno::Heroe(h), "H11", |x| {
        x.ok("ana", Comando::AbrirAlijo { heroe: h, alijo });
    });
}

#[test]
fn alijos_y_bandidos_cuentan_para_todo_el_ejercito() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let puerta = campamento(&m.0, 0);
    let (alijo, sitio) = m.0.alijos().iter().enumerate().map(|(i, a)| (i as u32, Punto::new(a.posicion.unwrap().x, a.posicion.unwrap().y))).min_by_key(|(_, p)| p.dist2(puerta)).expect("hay alijos");
    let (col, ana) = x.columna("ana", 1, sitio, 100_000);
    let beto = x.heroe("beto", 0);
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: beto, faccion: Some(1) });
    x.ok("admin", Comando::ColocarHeroe { heroe: beto, ubicacion: Ubicacion::Columna(col) });
    x.cumple(Dueno::Heroe(beto), "H11", |x| {
        x.ok("ana", Comando::AbrirAlijo { heroe: ana, alijo });
    });

    let (b, ana) = bandidos_y_arqueros(&mut x, m, "ana", 1, descampado(m, 1));
    let col = x.n.estado().ejercito_de_heroe(ana).unwrap();
    let beto = x.heroe("carla", 0);
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: beto, faccion: Some(1) });
    x.ok("admin", Comando::ColocarHeroe { heroe: beto, ubicacion: Ubicacion::Columna(col) });
    x.cumple(Dueno::Heroe(beto), "H10", |x| {
        x.ok("ana", Comando::Atacar { heroe: ana, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
        assert!(x.n.campamento_de_bandidos(b).is_none(), "el campamento cae");
    });
}

#[test]
fn h12_entregar_materiales_a_una_obra() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let punto = x.n.sitio_de_aldea(a, Cultivo::Trigo).expect("hay sitio de aldea");
    let pueblo = x.ok("admin", Comando::MarcarAldea { asentamiento: a, punto, cultivo: Cultivo::Trigo }).creadas[0];
    let sitio = x.n.posicion_de_pueblo(pueblo).unwrap();
    let (col, h) = x.columna("beto", 1, sitio, 100_000);
    for (recurso, cantidad) in x.n.pueblo(pueblo).unwrap().1.falta() {
        x.ok("admin", Comando::DarSuministro { ejercito: col, recurso, cantidad });
    }
    x.cumple(Dueno::Heroe(h), "H12", |x| {
        x.ok("admin", Comando::EntregarMateriales { ejercito: col, pueblo });
    });
}

#[test]
fn h13_repartir_los_puntos_de_atributo() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    let r = x.ord("ana", Comando::RepartirPuntos { heroe: h, fuerza: 1, destreza: 0, armadura: 0, vitalidad: 0 });
    assert!(matches!(&r.resultado, nucleo::Resultado::Rechazada { codigo, .. } if *codigo == "heroe.puntos_insuficientes"), "{r:?}");
    assert!(!x.cumplida(Dueno::Heroe(h), "H13"));
}

#[test]
fn c1_ganar_a_unos_bandidos() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (b, h) = bandidos_y_arqueros(&mut x, m, "ana", 1, descampado(m, 0));
    x.cumple(Dueno::Heroe(h), "C1", |x| {
        x.ok("ana", Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
    });
    assert!(!x.cumplida(Dueno::Heroe(h), "C2") && !x.cumplida(Dueno::Heroe(h), "T1"), "sin mercenario no cuenta");
}

#[test]
fn c2_y_t1_ganar_a_unos_bandidos_con_un_mercenario_contratado() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let rey = mc::firmante(&mut x.n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let mercenario = *x.n.estado().contratos.ofertas.keys().next().expect("hay un mercenario ofrecido");
    let r = mc::contratar(&mut x.n, rey, mercenario, mercenarios::Trabajo::ServicioPersonal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    let col = x.n.estado().ejercito_de_heroe(rey).expect("va en su columna");
    let (b, cerca) = (0..12)
        .find_map(|j| {
            let cerca = pisable(&m.0, campamento(&m.0, 0), 40_000 + j * 12_000, 30_000);
            let r = x.ord("admin", Comando::ColocarBandidos { posicion: cerca, nivel: 1 });
            r.aceptada().then(|| (r.creadas[0], cerca))
        })
        .expect("hay sitio para los bandidos");
    x.ok("rey", Comando::MarcharA { ejercito: col, destino: pisable(&m.0, cerca, -1_000, 0) });
    let fin = x.n.ejercito(col).unwrap().plan.fin().expect("marcha");
    x.n.avanzar_hasta(fin);
    let unidades = militar::Reglas::cargar().tropas.tropa(Tropa::ArquerosCompuesto).unidades;
    x.ok("admin", Comando::DarEscuadra { heroe: rey, tropa: Tropa::ArquerosCompuesto, cantidad: unidades });
    x.cumple(Dueno::Heroe(rey), "C2", |x| {
        x.ok("rey", Comando::Atacar { heroe: rey, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
    });
    assert!(x.cumplida(Dueno::Heroe(rey), "T1"));
}

#[test]
fn c3u_llegar_a_la_ciudad_de_su_faccion() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let (_, h) = x.columna("beto", 1, x.posicion(a), 5_000);
    x.cumple(Dueno::Heroe(h), "C3U", |x| {
        x.ok("beto", Comando::Guarnecer { asentamiento: a, heroe: h });
    });
}

#[test]
fn c3f_y_t3_reunir_y_comprar_la_caravana_de_fundacion() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    x.ok("ana", Comando::CrearFaccion { heroe: h, nombre: "Micenas".into(), sigilo: None });
    for (recurso, cantidad) in x.n.costo_refundacion() {
        x.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso, cantidad });
    }
    let costo: Vec<_> = x.n.costo_refundacion().into_iter().collect();
    x.cumple(Dueno::Heroe(h), "T3", |x| {
        x.ok("ana", Comando::AportarARefundacion { heroe: h, recurso: costo[0].0, cantidad: costo[0].1, lado: nucleo::LadoDelFondo::Almacen });
    });
    for &(recurso, cantidad) in &costo[1..] {
        x.ok("ana", Comando::AportarARefundacion { heroe: h, recurso, cantidad, lado: nucleo::LadoDelFondo::Almacen });
    }
    x.cumple(Dueno::Heroe(h), "C3F", |x| {
        x.ok("ana", Comando::ComprarCaravanaDeRefundacion { heroe: h });
    });
}

fn llevando(x: &mut X, cuenta: &str, h: u64, recurso: Recurso, cantidad: i64) {
    x.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso, cantidad });
    x.ok(cuenta, Comando::SacarDelAlmacenPersonal { heroe: h, recurso, cantidad });
}

#[test]
fn c4u_dejar_trigo_en_el_almacen_de_su_ciudad() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let h = x.heroe_en("beto", a);
    llevando(&mut x, "beto", h, Recurso::Trigo, 5_000);
    x.cumple(Dueno::Heroe(h), "C4U", |x| {
        x.ok("beto", Comando::DejarEnPlaza { heroe: h, asentamiento: a, recurso: Recurso::Trigo, cantidad: 5_000 });
    });
}

#[test]
fn c4f_fundar_con_aldea_cantera_y_trazado() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let p = real::sitio_con_cantera(&x.n, &m.0, 0, 1);
    let a = real::fundar(&mut x.n, "ana", 1, p);
    let h = x.rey("ana");
    let d = Dueno::Heroe(h);
    for _ in 0..3 {
        x.ok("admin", Comando::AgrandarZona { asentamiento: a });
    }
    comun::levantar_aldea(&mut x.n, "ana", a).expect("hay sitio para la aldea");
    comun::levantar_cantera(&mut x.n, "ana", a).expect("hay cantera");
    assert!(x.hasta(HORA, 24 * 10, |x| x.n.economia(a).unwrap().pueblos.iter().any(|p| p.tipo == Tipo::Cantera && p.activo()) && x.n.economia(a).unwrap().aldeas_activas() > 0), "acaban las obras");
    x.cumple(d, "C4F", |x| {
        x.ok("ana", Comando::ElegirDecision { asentamiento: a, decision: "compacta".into() });
    });
}

#[test]
fn c5u_cobrar_un_encargo_del_tablon() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let gob = x.rey("ana");
    x.ok("admin", Comando::DarFondoMonedas { asentamiento: a, cantidad: 10_000 });
    let h = x.heroe_en("beto", a);
    let k = colgar(&mut x, a, gob, 100);
    x.ok("beto", Comando::AceptarEncargo { heroe: h, encargo: k });
    llevando(&mut x, "beto", h, Recurso::Piedra, 5_000);
    x.ok("beto", Comando::DejarEnPlaza { heroe: h, asentamiento: a, recurso: Recurso::Piedra, cantidad: 5_000 });
    x.cumple(Dueno::Heroe(h), "C5U", |x| {
        x.ok("beto", Comando::CobrarEncargo { heroe: h, encargo: k });
    });
}

fn colgar(x: &mut X, a: u64, gob: u64, monedas: i64) -> u64 {
    let objetivo = nucleo::estado_encargos::ObjetivoEncargo::Material { recurso: Recurso::Piedra, sitio: nucleo::memoria::Sitio::Plaza(a) };
    let paga = nucleo::estado_encargos::Paga { monedas, ..Default::default() };
    x.ok("ana", Comando::ColgarEncargo { heroe: gob, dueno: nucleo::estado_encargos::DuenoEncargo::Ciudad(a), objetivo, cantidad: 5_000, puestos: 1, plazo: 24 * HORA, paga, texto: String::new() }).creadas[0]
}

#[test]
fn c5f_cumplir_un_encargo_propio_para_su_ciudad() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let gob = x.rey("ana");
    if x.n.heroe(gob).unwrap().columna.is_some() {
        x.ok("admin", Comando::Guarnecer { asentamiento: a, heroe: gob });
    }
    let k = colgar(&mut x, a, gob, 0);
    x.ok("ana", Comando::AceptarEncargo { heroe: gob, encargo: k });
    llevando(&mut x, "ana", gob, Recurso::Piedra, 5_000);
    x.cumple(Dueno::Heroe(gob), "C5F", |x| {
        x.ok("ana", Comando::DejarEnPlaza { heroe: gob, asentamiento: a, recurso: Recurso::Piedra, cantidad: 5_000 });
    });
}

#[test]
fn c6_inspeccionar_la_columna_de_otro() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let donde = descampado(m, 0);
    let (_, h) = x.columna("ana", 1, donde, 5_000);
    let (otra, _) = x.columna("beto", 2, donde, 5_000);
    x.cumple(Dueno::Heroe(h), "C6", |x| {
        x.ok("ana", Comando::Inspeccionar { heroe: h, objetivo: militar::inspeccion::Objetivo::Ejercito(otra) });
    });
}

#[test]
fn t2_visitar_una_ciudad_con_la_puerta_abierta() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let h = x.heroe("zed", 0);
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(2) });
    let col = x.ok("zed", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    x.ok("zed", Comando::MarcharA { ejercito: col, destino: x.posicion(a) });
    let fin = x.n.ejercito(col).unwrap().plan.fin().expect("marcha");
    x.n.avanzar_hasta(fin);
    let gob = x.rey("ana");
    let solo_enemigos = politica::Grupos::de([politica::Grupo::Enemigos]);
    x.ok("ana", Comando::FijarPuerta { heroe: gob, asentamiento: a, cerrada_a: solo_enemigos });
    x.ok("ana", Comando::FijarPuertaDeFaccion { heroe: gob, faccion: 1, puerta: politica::Admision::Abierta });
    x.cumple(Dueno::Heroe(h), "T2", |x| {
        x.ok("zed", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: h });
    });
}

#[test]
fn a1_fundar_una_aldea_agricola() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A1", |x| {
        comun::levantar_aldea(&mut x.n, "ana", a).expect("hay sitio de aldea");
        assert!(x.hasta(MIN, 24 * 60, |x| x.cumplida(d, "A1")), "la aldea acaba su obra");
    });
}

#[test]
fn a2_a3_un_mercado_y_un_barracon_activos() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A2", |x| x.levantar(a, Tipo::Mercado));
    x.cumple(d, "A3", |x| x.levantar(a, Tipo::Barracon));
}

#[test]
fn a4_subir_la_plaza_a_nivel_2_pidiendolo() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A4", |x| {
        for hora in 1..=12 * 24 {
            x.avanzar(HORA);
            if hora == 2 {
                comun::levantar_cantera(&mut x.n, "ana", a).expect("hay una cantera en el panel");
            }
            if hora == 24 {
                comun::levantar_aldea(&mut x.n, "ana", a).expect("hay sitio fértil para la aldea");
            }
            let _ = x.ord("admin", Comando::DarRecursos { asentamiento: a, recurso: asentamiento::Recurso::Carne, cantidad: 300_000 });
            let _ = x.ord("admin", Comando::SolicitarAscenso { asentamiento: a });
            if x.cumplida(d, "A4") {
                break;
            }
        }
        assert_eq!(x.n.economia(a).unwrap().nivel, 2);
    });
}

#[test]
fn a9_subir_la_plaza_a_nivel_3() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    x.cumple(Dueno::Asentamiento(a), "A9", |x| {
        x.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 3 });
    });
}

#[test]
fn a5_completar_un_pueblo() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    for _ in 0..9 {
        x.ok("admin", Comando::AgrandarZona { asentamiento: a });
    }
    let mapa = nucleo::economia::Mapa::de(&m.0);
    let nodos: Vec<u32> = (0..mapa.nodos.len() as u32).filter(|&i| x.n.en_zona(a, mapa.nodos[i as usize].pos)).collect();
    let pueblo = nodos
        .into_iter()
        .find_map(|nodo| {
            let r = x.ord("admin", Comando::MarcarPueblo { asentamiento: a, nodo });
            r.aceptada().then(|| r.creadas[0])
        })
        .expect("hay un nodo en la zona donde marcar un pueblo");
    let sitio = x.n.posicion_de_pueblo(pueblo).unwrap();
    let (col, _) = x.columna("ana", 1, sitio, 100_000);
    for (recurso, cantidad) in x.n.pueblo(pueblo).unwrap().1.falta() {
        x.ok("admin", Comando::DarSuministro { ejercito: col, recurso, cantidad });
    }
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A5", |x| {
        x.ok("admin", Comando::EntregarMateriales { ejercito: col, pueblo });
        assert!(x.hasta(MIN, 24 * 60, |x| x.cumplida(d, "A5")), "el pueblo acaba su obra");
    });
}

#[test]
fn a6_tener_artesanos() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A6", |x| {
        x.levantar(a, Tipo::Carpinteria);
        assert!(x.hasta(HORA, 48, |x| x.cumplida(d, "A6")), "llegan los primeros artesanos: {:?}", x.n.economia(a).unwrap().poblacion);
    });
}

#[test]
fn a7_completar_un_recinto_de_la_muralla() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A7", |x| {
        x.ok("admin", Comando::ComprometerRecinto { asentamiento: a, cargo: asentamiento::Cargo::MaestroObras, nivel: 1 });
        assert!(x.hasta(HORA, 48, |x| x.cumplida(d, "A7")), "la empalizada se cierra");
    });
}

#[test]
fn a8_completar_una_avanzada() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 2);
    for _ in 0..9 {
        x.ok("admin", Comando::AgrandarZona { asentamiento: a });
    }
    let sitio = real::en_tierra(&m.0, x.posicion(a), 16_000, 0);
    let (col, h) = x.columna("ana", 1, sitio, 100_000);
    comun::coloca_avanzadas(&mut x.n, a, h);
    let av = x.ok("admin", Comando::ColocarAvanzada { asentamiento: a, heroe: h, posicion: sitio }).creadas[0];
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A8", |x| {
        for _ in 0..40 {
            let falta = x.n.avanzada(av).unwrap().1.obra.as_ref().map(|o| o.falta()).unwrap_or_default();
            if falta.is_empty() {
                break;
            }
            for (recurso, cantidad) in falta {
                let _ = x.ord("admin", Comando::DarSuministro { ejercito: col, recurso, cantidad });
            }
            x.ok("ana", Comando::EntregarMaterialesAAvanzada { ejercito: col, avanzada: av });
        }
        assert!(x.hasta(HORA, 48, |x| x.cumplida(d, "A8")), "la avanzada acaba su obra");
    });
}

#[test]
fn a10_tener_nobles() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 3);
    x.levantar(a, Tipo::Almacen);
    let d = Dueno::Asentamiento(a);
    x.cumple(d, "A10", |x| {
        x.levantar(a, Tipo::Palacio);
        assert!(x.hasta(MIN, 120, |x| x.cumplida(d, "A10")), "nace la nobleza");
    });
}

fn dos_plazas(x: &mut X, m: &M) -> (u64, u64) {
    let a = x.plaza(m, "ana", 1, 0);
    let b = x.plaza(m, "beto", 2, 3);
    for p in [a, b] {
        x.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: p, pausada: true });
        x.llenar(p);
    }
    (a, b)
}

fn asediar(x: &mut X, m: &M, b: u64, ataque: &[Tropa], defensa: &[Tropa]) {
    let h = x.heroe("beto", 3);
    x.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(2) });
    x.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(b as u32)) });
    x.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(b as u32) });
    let unidades = |t: Tropa| militar::Reglas::cargar().tropas.tropa(t).unidades;
    if !defensa.is_empty() {
        let ids: Vec<u64> = defensa.iter().map(|&t| x.ok("admin", Comando::DarEscuadra { heroe: h, tropa: t, cantidad: unidades(t) }).creadas[0]).collect();
        let loadout = x.n.heroe(h).unwrap().heroe.loadouts[0].id;
        x.ok("admin", Comando::GuardarLoadout { heroe: h, loadout: Some(loadout), nombre: "Default".into(), escuadras: ids, activo: Some(true) });
    }
    let pb = x.posicion(b);
    let (_, ana) = x.columna("ana", 1, Punto::new(pb.x + 1_000, pb.y), 350_000);
    for &t in ataque {
        x.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: t, cantidad: unidades(t) });
    }
    let _ = m;
    comun::cerco::coronar(&mut x.n, ana);
    comun::cerco::conquistar(&mut x.n, "ana", ana, b);
}

#[test]
fn a11_resistir_un_asedio() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (_, b) = dos_plazas(&mut x, m);
    x.avanzar(25 * HORA);
    let d = Dueno::Asentamiento(b);
    x.cumple(d, "A11", |x| {
        asediar(x, m, b, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
        assert_eq!(x.n.estado().asentamientos[&b].faccion, 2, "la plaza resiste");
    });
}

#[test]
fn f1_la_primera_plaza_es_la_capital() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let h = x.heroe("ana", 0);
    x.ok("ana", Comando::CrearFaccion { heroe: h, nombre: "Micenas".into(), sigilo: None });
    let f = x.n.heroe(h).unwrap().faccion.unwrap();
    x.cumple(Dueno::Faccion(f), "F1", |x| {
        let p = sitio_rico(&x.n, &m.0, 0, f);
        real::fundar(&mut x.n, "ana", f, p);
    });
}

#[test]
fn f2_nombrar_un_embajador() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let p = sitio_rico(&x.n, &m.0, 0, 1);
    let (a, _) = real::fundar_sin_gobernador(&mut x.n, "ana", 1, p);
    let rey = x.rey("ana");
    let bea = x.heroe_en("bea", a);
    x.cumple(Dueno::Faccion(1), "F2", |x| {
        x.ok("ana", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: bea });
    });
}

#[test]
fn f3_f4_fundar_dos_y_cinco_plazas() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let d = Dueno::Faccion(1);
    let fundar = |x: &mut X, i: usize, cuenta: &str| {
        let p = sitio_rico(&x.n, &m.0, i, 1);
        real::fundar(&mut x.n, cuenta, 1, p);
    };
    fundar(&mut x, 0, "ana");
    x.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 10 });
    x.cumple(d, "F3", |x| fundar(x, 1, "ana2"));
    for (i, cuenta) in [(2, "ana3"), (3, "ana4")] {
        fundar(&mut x, i, cuenta);
    }
    x.cumple(d, "F4", |x| fundar(x, 4, "ana5"));
}

#[test]
fn f5_adoptar_una_tecnologia() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let p = real::sitio_con_cantera(&x.n, &m.0, 0, 1);
    let a = real::fundar(&mut x.n, "ana", 1, p);
    let rey = x.rey("ana");
    x.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 2 });
    comun::levantar_cantera(&mut x.n, "ana", a).expect("hay una cantera en el panel");
    let canteria = x.n.estado().reglas.economia.tecnologia.buscar("canteria").unwrap();
    let aparecida = |x: &X| x.n.tecnologia().de(&x.n.estado().reglas.economia.tecnologia, 1).aparecidas.contiene(canteria);
    assert!(x.hasta(HORA, 24 * 5, aparecida), "aparece la cantería");
    if x.n.heroe(rey).unwrap().columna.is_some() {
        x.ok("ana", Comando::Guarnecer { asentamiento: a, heroe: rey });
    }
    x.llenar(a);
    x.cumple(Dueno::Faccion(1), "F5", |x| {
        x.ok("ana", Comando::AdoptarTecnologia { heroe: rey, faccion: 1, tecnologia: canteria });
    });
}

#[test]
fn f6_tomar_la_primera_decision_de_una_ciudad() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza(m, "ana", 1, 0);
    x.cumple(Dueno::Faccion(1), "F6", |x| {
        x.ok("admin", Comando::ElegirDecision { asentamiento: a, decision: "compacta".into() });
    });
}

fn trato(x: &mut X, plaza: u64) {
    x.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Cobre, cantidad: 10_000 });
    let orden = x.ok("admin", Comando::ColocarOrdenMercado { asentamiento: plaza, venta: true, recurso: Recurso::Cobre, cantidad: 10_000, precio: Some(5_000_000), a_cambio: false, duracion: None }).creadas[0];
    let puerta = x.n.estado().asentamientos[&plaza].posicion;
    let columna = x.n.crear_ejercito(x.n.ahora(), "ana", 1, puerta, 500, 100_000).unwrap();
    x.ok("admin", Comando::DarSuministro { ejercito: columna, recurso: Recurso::Oro, cantidad: 100_000 });
    x.ok("admin", Comando::ComerciarEnPlaza { ejercito: columna, orden, cantidad: 10_000 });
}

#[test]
fn f7_f8_cumplir_uno_y_cinco_tratos_con_otra_faccion() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (_, b) = dos_plazas(&mut x, m);
    x.levantar(b, Tipo::Mercado);
    let d = Dueno::Faccion(1);
    x.cumple(d, "F7", |x| trato(x, b));
    assert!(x.cumplida(Dueno::Faccion(2), "F7"), "cuenta para las dos");
    for _ in 0..3 {
        trato(&mut x, b);
    }
    x.cumple(d, "F8", |x| trato(x, b));
}

#[test]
fn f9_aceptar_una_alianza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    dos_plazas(&mut x, m);
    let (ra, rb) = (x.rey("ana"), x.rey("beto"));
    x.cumple(Dueno::Faccion(1), "F9", |x| {
        let p = x.ok("ana", Comando::ProponerRelacion { heroe: ra, a: 1, b: 2, vasallaje: false, tributo: None }).creadas[0];
        x.ok("beto", Comando::ResponderRelacion { heroe: rb, propuesta: p, aceptar: true });
    });
    assert!(x.cumplida(Dueno::Faccion(2), "F9"), "cuenta para las dos");
}

#[test]
fn f10_destruir_cinco_campamentos_de_bandidos() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    x.plaza(m, "ana", 1, 0);
    let d = Dueno::Faccion(1);
    let destruir = |x: &mut X, k: i64| {
        let (b, h) = bandidos_y_arqueros(x, m, &format!("h{k}"), 1, descampado(m, k));
        x.ok(&format!("h{k}"), Comando::Atacar { heroe: h, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
        assert!(x.n.campamento_de_bandidos(b).is_none());
    };
    for k in 0..4 {
        destruir(&mut x, k);
    }
    x.cumple(d, "F10", |x| destruir(x, 4));
}

#[test]
fn f11_conquistar_una_plaza() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let (_, b) = dos_plazas(&mut x, m);
    x.avanzar(25 * HORA);
    x.cumple(Dueno::Faccion(1), "F11", |x| {
        asediar(x, m, b, &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto], &[]);
        assert_eq!(x.n.estado().asentamientos[&b].faccion, 1, "la plaza cae");
    });
}

#[test]
fn f12_empezar_una_epica() {
    let m = con_mundo!();
    let mut x = X::nuevo(m);
    let a = x.plaza_quieta(m, 3);
    let rey = x.rey("ana");
    x.levantar(a, Tipo::Almacen);
    x.levantar(a, Tipo::Palacio);
    if x.n.heroe(rey).unwrap().columna.is_some() {
        x.ok("admin", Comando::Guarnecer { asentamiento: a, heroe: rey });
    }
    assert!(x.hasta(HORA, 24 * 3, |x| !x.n.residentes().aedas.is_empty()), "llega el primer Aeda");
    let canteria = x.n.estado().reglas.economia.tecnologia.buscar("canteria").unwrap();
    x.cumple(Dueno::Faccion(1), "F12", |x| {
        x.ok("ana", Comando::EmpezarEpica { heroe: rey, asentamiento: a, aeda: 1, tecnologia: canteria });
    });
}

const PROBADAS: &[&str] = &[
    "H1", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10", "H11", "H12", "H13", "C1", "C2", "C3U", "C3F", "C4U", "C4F", "C5U", "C5F", "C6", "T1", "T2", "T3", "A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10", "A11", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8",
    "F9", "F10", "F11", "F12",
];

#[test]
fn cada_mision_del_catalogo_tiene_su_prueba() {
    let ids: Vec<String> = nucleo::misiones::Reglas::default().misiones.into_iter().map(|m| m.id).collect();
    assert_eq!(ids, PROBADAS);
}

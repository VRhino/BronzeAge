mod comun;

use asentamiento::Recurso::{self, *};
use asentamiento::edificio::{Edificio, Estado};
use asentamiento::{Cargo, Tipo};
use base::{Punto, MS_POR_MINUTO, UNIDAD};
use comercio::caravana::{Animal, TipoCarro};
use comun::mercenarios as mc;
use comun::real::{mundo, sitio_rico, M};
use mercenarios::Trabajo;
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::OrigenBandidos;
use nucleo::estado_encargos::{DuenoEncargo, ObjetivoEncargo, Paga};
use nucleo::memoria::Sitio;
use nucleo::proyeccion::{ids, interior, propios};
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Relacion, Respuesta, Resultado};

const HORA: i64 = 60 * MS_POR_MINUTO;
const DIA: i64 = 24 * HORA;
const PIEDRA_EN_MANO: i64 = 400 * UNIDAD;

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

struct Esc {
    n: Nucleo,
    cuenta: u64,
    a: u64,
    gob: u64,
    dirs: Vec<tempfile::TempDir>,
}

impl Esc {
    fn nuevo(m: &M) -> Self {
        let reglas = comun::sin_bandidos_que_aparecen(Reglas::default());
        let n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
        let mut e = Esc { n, cuenta: 0, a: 0, gob: 0, dirs: vec![] };
        (e.a, e.gob) = e.fundar(m, "gob", 1);
        e.ok("admin", Comando::DarFondoMonedas { asentamiento: e.a, cantidad: 10_000 });
        e
    }

    fn fundar(&mut self, m: &M, cuenta: &str, faccion: u32) -> (u64, u64) {
        let p: Punto = sitio_rico(&self.n, &m.0, 0, faccion);
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, cuenta, faccion, p, 500, 100_000).unwrap();
        self.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
        let lider = self.n.ejercito(col).unwrap().columna.lider;
        let plaza = self.ok(cuenta, Comando::Fundar { ejercito: col, calle: None }).creadas[0];
        self.ok("admin", Comando::AsignarCargoLocal { heroe: lider, asentamiento: plaza, cargo: Cargo::Gobernador, designado: lider });
        self.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        (plaza, lider)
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

    fn cuenta_de(&self, heroe: u64) -> String {
        self.n.heroe(heroe).unwrap().cuenta.clone()
    }

    fn manda(&mut self, heroe: u64, c: Comando) -> Respuesta {
        let cuenta = self.cuenta_de(heroe);
        self.ok(&cuenta, c)
    }

    fn no(&mut self, heroe: u64, c: Comando) -> &'static str {
        let cuenta = self.cuenta_de(heroe);
        match self.ord(&cuenta, c).resultado {
            Resultado::Rechazada { codigo, .. } => codigo,
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        }
    }

    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }

    fn vecino(&mut self, cuenta: &str) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(self.a as u32)) });
        self.colocar(h, self.a);
        h
    }

    fn colocar(&mut self, heroe: u64, plaza: u64) {
        self.ok("admin", Comando::ColocarHeroe { heroe, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    }

    fn cargo(&mut self, cargo: Cargo, heroe: u64) {
        self.ok("admin", Comando::AsignarCargoLocal { heroe: self.gob, asentamiento: self.a, cargo, designado: heroe });
    }

    fn colgar(&mut self, heroe: u64, c: Cuelga) -> u64 {
        let orden = c.de(heroe);
        self.manda(heroe, orden).creadas[0]
    }

    fn aceptar(&mut self, heroe: u64, encargo: u64) {
        self.manda(heroe, Comando::AceptarEncargo { heroe, encargo });
    }

    fn salir(&mut self, heroe: u64, plaza: u64, carga: Vec<(Recurso, i64)>) -> u64 {
        let escuadras = vec![self.levas(heroe)];
        let orden = Comando::SalirAlMundo { asentamiento: plaza, heroe, escuadras, carga };
        self.manda(heroe, orden).creadas[0]
    }

    fn edificar(&mut self, m: &M, tipo: Tipo) {
        let a = self.a;
        let (n, dir) = mc::retocado(m, &self.n, |s| {
            let eco = &mut s.asentamientos.get_mut(&a).unwrap().economia;
            eco.edificios.push(Edificio::nuevo(eco.siguiente_edificio, tipo, Estado::Activo));
            eco.siguiente_edificio += 1;
        });
        self.n = n;
        self.dirs.push(dir);
    }

    fn levas(&self, heroe: u64) -> u64 {
        self.n.heroe(heroe).unwrap().heroe.escuadra_de(Tropa::Granjeros).expect("nace con sus levas").id
    }

    fn guarnecer(&mut self, heroe: u64) {
        let escuadra = self.levas(heroe);
        self.manda(heroe, Comando::AsignarGuarnicion { heroe, escuadra });
    }

    fn llevar(&mut self, heroe: u64, columna: u64, plaza: u64) {
        let destino = self.n.estado().asentamientos[&plaza].posicion;
        self.manda(heroe, Comando::MarcharA { ejercito: columna, destino });
        let fin = self.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        self.n.avanzar_hasta(fin);
    }

    fn dar_carga(&mut self, heroe: u64, recurso: Recurso, cantidad: i64) {
        self.ok("admin", Comando::DarAlmacenPersonal { heroe, recurso, cantidad });
        self.manda(heroe, Comando::SacarDelAlmacenPersonal { heroe, recurso, cantidad });
    }

    fn dejar_en_plaza(&mut self, heroe: u64, plaza: u64, recurso: Recurso, cantidad: i64) {
        self.manda(heroe, Comando::DejarEnPlaza { heroe, asentamiento: plaza, recurso, cantidad });
    }

    fn avance(&self, encargo: u64, heroe: u64) -> i64 {
        self.n.estado().encargos.encargos[&encargo].aceptaciones[&heroe].avance
    }

    fn cumplido(&self, encargo: u64, heroe: u64) -> bool {
        self.n.estado().encargos.encargos.get(&encargo).is_some_and(|e| e.aceptaciones[&heroe].cumplida)
    }

    fn abierto(&self, encargo: u64) -> bool {
        self.n.estado().encargos.encargos.get(&encargo).is_some_and(|e| !e.cerrado)
    }

    fn fondo(&self, plaza: u64) -> i64 {
        self.n.estado().asentamientos[&plaza].forja.fondo
    }

    fn monedas(&self, heroe: u64) -> i64 {
        self.n.heroe(heroe).unwrap().heroe.monedas
    }

    fn almacen(&self, plaza: u64, r: Recurso) -> i64 {
        self.n.economia(plaza).unwrap().almacen.cantidad(r)
    }

    fn participacion(&self, plaza: u64, h: u64) -> u64 {
        self.n.participacion_en(plaza).and_then(|p| p.get(&h)).copied().unwrap_or(0)
    }

    fn experiencia(&self) -> i64 {
        self.n.estado().politica.facciones.get(1).unwrap().experiencia
    }

    fn tablon(&self) -> contrato::v1::TablonDeEncargos {
        interior::asentamiento(&self.n, self.a).unwrap().encargos.expect("la plaza lleva su tablón")
    }
}

#[derive(Clone)]
struct Cuelga {
    dueno: DuenoEncargo,
    objetivo: ObjetivoEncargo,
    cantidad: i64,
    puestos: u32,
    plazo: i64,
    paga: Paga,
    texto: String,
}

impl Cuelga {
    fn de(self, heroe: u64) -> Comando {
        let Cuelga { dueno, objetivo, cantidad, puestos, plazo, paga, texto } = self;
        Comando::ColgarEncargo { heroe, dueno, objetivo, cantidad, puestos, plazo, paga, texto }
    }
}

fn en(plaza: u64, objetivo: ObjetivoEncargo, cantidad: i64, puestos: u32) -> Cuelga {
    Cuelga { dueno: DuenoEncargo::Ciudad(plaza), objetivo, cantidad, puestos, plazo: DIA, paga: Paga::default(), texto: String::new() }
}

fn piedra(plaza: u64) -> ObjetivoEncargo {
    ObjetivoEncargo::Material { recurso: Piedra, sitio: Sitio::Plaza(plaza) }
}

fn guardia(plaza: u64) -> ObjetivoEncargo {
    ObjetivoEncargo::Guarnicion { sitio: Sitio::Plaza(plaza) }
}

fn paga(monedas: i64, medallas_heroe: u32) -> Paga {
    Paga { monedas, medallas_heroe, ..Default::default() }
}

#[test]
fn colgar_aparta_la_paga_de_todos_los_puestos_y_retirar_la_devuelve() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let caro = Cuelga { paga: paga(4_000, 0), ..en(a, piedra(a), 100 * UNIDAD, 3) };
    assert_eq!(e.no(gob, caro.de(gob)), rechazos::ENCARGO_SIN_FONDOS, "12.000 con 10.000 en el fondo");
    let k = e.colgar(gob, Cuelga { paga: paga(100, 0), ..en(a, piedra(a), 100 * UNIDAD, 3) });
    assert_eq!(e.fondo(a), 9_700);
    assert_eq!(e.no(ana, Comando::RetirarEncargo { heroe: ana, encargo: k }), rechazos::ENCARGO_SIN_CARGO);
    e.aceptar(ana, k);
    assert_eq!(e.no(gob, Comando::RetirarEncargo { heroe: gob, encargo: k }), rechazos::ENCARGO_CON_ACEPTADOS);
    e.manda(ana, Comando::DejarEncargo { heroe: ana, encargo: k });
    e.manda(gob, Comando::RetirarEncargo { heroe: gob, encargo: k });
    assert_eq!(e.fondo(a), 10_000);
    assert!(!e.abierto(k));
}

#[test]
fn cada_tipo_de_encargo_lo_cuelga_su_cargo_y_el_gobernador_cualquiera() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, tes, gen, ana) = (e.a, e.gob, e.vecino("tes"), e.vecino("gen"), e.vecino("ana"));
    e.cargo(Cargo::Tesorero, tes);
    e.cargo(Cargo::General, gen);
    e.edificar(m, Tipo::Barracon);
    let material = en(a, piedra(a), UNIDAD, 1);
    let vigilar = en(a, guardia(a), 60, 1);
    assert_eq!(e.no(ana, material.clone().de(ana)), rechazos::ENCARGO_SIN_CARGO);
    assert_eq!(e.no(tes, vigilar.clone().de(tes)), rechazos::ENCARGO_SIN_CARGO);
    assert_eq!(e.no(gen, material.clone().de(gen)), rechazos::ENCARGO_SIN_CARGO);
    let de_tes = e.colgar(tes, material.clone());
    let de_gen = e.colgar(gen, vigilar.clone());
    let de_gob = e.colgar(gob, vigilar);
    let cargos: Vec<Option<String>> = e.tablon().encargos.into_iter().map(|x| x.cargo).collect();
    assert_eq!(cargos, [Some("tesorero".into()), Some("general".into()), Some("gobernador".into())], "{de_tes} {de_gen} {de_gob}");
}

#[test]
fn las_cifras_y_el_texto_fuera_de_rango_se_rechazan() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let bueno = en(a, piedra(a), 100 * UNIDAD, 3);
    let malos = [
        Cuelga { plazo: 7 * DIA + 1, ..bueno.clone() },
        Cuelga { plazo: 0, ..bueno.clone() },
        Cuelga { cantidad: 999, ..bueno.clone() },
        Cuelga { puestos: 0, ..bueno.clone() },
        Cuelga { paga: paga(-1, 0), ..bueno.clone() },
        Cuelga { paga: paga(0, 6), ..bueno.clone() },
        en(a, guardia(a), 25 * 60, 1),
    ];
    for (i, malo) in malos.into_iter().enumerate() {
        assert_eq!(e.no(gob, malo.de(gob)), rechazos::ENCARGO_CIFRAS_INVALIDAS, "caso {i}");
    }
    assert_eq!(e.no(gob, Cuelga { texto: "x".repeat(121), ..bueno.clone() }.de(gob)), rechazos::ENCARGO_TEXTO_LARGO);
    let ajeno = en(a, ObjetivoEncargo::Porte { recurso: Piedra, destino: 999_999, origen: None }, UNIDAD, 1);
    assert_eq!(e.no(gob, ajeno.de(gob)), rechazos::ENCARGO_OBJETIVO_INVALIDO);
    e.colgar(gob, Cuelga { plazo: 7 * DIA, texto: "x".repeat(120), ..bueno });
}

#[test]
fn el_tablon_de_la_ciudad_tiene_siete_huecos_y_catorce_con_la_sala_del_consejo() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    for _ in 0..7 {
        e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    }
    assert_eq!(e.no(gob, en(a, piedra(a), UNIDAD, 1).de(gob)), rechazos::ENCARGO_TOPE_ABIERTOS);
    assert_eq!(e.tablon().abiertos_maximo, 7);
    e.edificar(m, Tipo::SalaConsejo);
    e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    assert_eq!(e.tablon().abiertos_maximo, 14);
}

#[test]
fn el_tablon_de_la_faccion_lo_cuelgan_el_rey_y_el_embajador_y_paga_solo_monedas() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, ana) = (e.a, e.vecino("ana"));
    let rey = e.n.faccion(1).unwrap().rey.expect("quien funda reina");
    let de_faccion = |paga| Cuelga { dueno: DuenoEncargo::Faccion(1), paga, ..en(a, piedra(a), UNIDAD, 2) };
    assert_eq!(e.no(ana, de_faccion(paga(10, 0)).de(ana)), rechazos::ENCARGO_SIN_CARGO);
    assert_eq!(e.no(rey, de_faccion(paga(10, 1)).de(rey)), rechazos::ENCARGO_SIN_CUPO);
    let k = e.colgar(rey, de_faccion(paga(10, 0)));
    assert_eq!(e.fondo(a), 9_980, "de la capital");
    let f = propios::faccion(&e.n, 1).encargos.expect("la Facción lleva su tablón");
    assert_eq!((f.abiertos_maximo, f.encargos.len(), f.cupo, f.borradores.len()), (14, 1, None, 0));
    e.aceptar(ana, k);
    let tenia = e.monedas(ana);
    e.dar_carga(ana, Piedra, UNIDAD);
    e.dejar_en_plaza(ana, a, Piedra, UNIDAD);
    e.manda(ana, Comando::CobrarEncargo { heroe: ana, encargo: k });
    assert_eq!(e.monedas(ana) - tenia, 10);
}

#[test]
fn el_ejemplo_tres_personas_entregan_su_piedra_y_cada_una_cobra_lo_suyo() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let tres = [e.vecino("ana"), e.vecino("bea"), e.vecino("cai")];
    let k = e.colgar(gob, Cuelga { paga: paga(100, 2), ..en(a, piedra(a), 100 * UNIDAD, 3) });
    for h in tres {
        e.aceptar(h, k);
    }
    let dora = e.vecino("dora");
    assert_eq!(e.no(dora, Comando::AceptarEncargo { heroe: dora, encargo: k }), rechazos::ENCARGO_SIN_PUESTOS);
    assert_eq!(e.no(tres[0], Comando::CobrarEncargo { heroe: tres[0], encargo: k }), rechazos::ENCARGO_NADA_QUE_COBRAR, "aceptar y cobrar sin hacer nada");
    let (piedra_antes, xp_antes) = (e.almacen(a, Piedra), e.experiencia());
    let medallas = |e: &Esc, h: u64| {
        let heroe = &e.n.heroe(h).unwrap().heroe;
        [&heroe.mochila, &heroe.almacen_objetos].iter().flat_map(|i| i.casillas.values()).filter(|c| c.pieza.objeto == "medalla_heroe_muy_pequena").map(|c| c.cantidad).sum::<u32>()
    };
    for h in tres {
        let (tenia, bolsa) = (medallas(&e, h), e.monedas(h));
        e.dar_carga(h, Piedra, 100 * UNIDAD);
        e.dejar_en_plaza(h, a, Piedra, 100 * UNIDAD);
        assert!(e.cumplido(k, h));
        assert_eq!((e.participacion(a, h), medallas(&e, h) - tenia), (10, 1), "participación y la medalla del primer encargo del día");
        e.manda(h, Comando::CobrarEncargo { heroe: h, encargo: k });
        assert_eq!((e.monedas(h) - bolsa, medallas(&e, h) - tenia), (100, 3));
        if h != tres[2] {
            assert_eq!(e.no(h, Comando::CobrarEncargo { heroe: h, encargo: k }), rechazos::ENCARGO_NADA_QUE_COBRAR, "no se cobra dos veces");
        }
    }
    assert_eq!(e.almacen(a, Piedra) - piedra_antes, 300 * UNIDAD);
    assert_eq!(e.experiencia() - xp_antes, 2 * UNIDAD, "dos por encargo, no por persona");
    assert_eq!(e.fondo(a), 9_700);
    assert_eq!(e.no(tres[0], Comando::CobrarEncargo { heroe: tres[0], encargo: k }), rechazos::ENCARGO_DESCONOCIDO, "cumplido por todos y cobrado, ya no está");
}

#[test]
fn solo_cuenta_lo_que_se_entrega_con_el_encargo_aceptado() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let k = e.colgar(gob, en(a, piedra(a), 100 * UNIDAD, 1));
    e.dar_carga(ana, Piedra, PIEDRA_EN_MANO);
    e.dejar_en_plaza(ana, a, Piedra, 60 * UNIDAD);
    e.aceptar(ana, k);
    assert_eq!((e.avance(k, ana), e.participacion(a, ana)), (0, 0), "lo de antes de aceptar no cuenta");
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 100 * UNIDAD });
    e.manda(ana, Comando::SacarDelAlmacenPersonal { heroe: ana, recurso: Madera, cantidad: 100 * UNIDAD });
    e.dejar_en_plaza(ana, a, Madera, 100 * UNIDAD);
    assert_eq!((e.avance(k, ana), e.participacion(a, ana)), (0, 0), "dejar lo que nadie pidió no suma nada");
    e.dejar_en_plaza(ana, a, Piedra, 40 * UNIDAD);
    assert_eq!(e.avance(k, ana), 40 * UNIDAD);
}

#[test]
fn lo_que_se_saca_del_almacen_y_vuelve_no_cuenta() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Piedra, cantidad: 100 * UNIDAD });
    let k = e.colgar(gob, en(a, piedra(a), 100 * UNIDAD, 1));
    e.aceptar(ana, k);
    e.manda(ana, Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Piedra, cantidad: 100 * UNIDAD });
    let sacado = propios::heroe(&e.n, e.n.heroe(ana).unwrap()).sacado_de_ciudades;
    assert_eq!(sacado.iter().map(|s| (s.ciudad_id.clone(), s.cantidad)).collect::<Vec<_>>(), [(ids::asentamiento(a), 100 * UNIDAD)], "quien decide lo ve");
    e.dejar_en_plaza(ana, a, Piedra, 100 * UNIDAD);
    assert_eq!(e.avance(k, ana), 0);
    assert!(propios::heroe(&e.n, e.n.heroe(ana).unwrap()).sacado_de_ciudades.is_empty(), "devuelto, la deuda se salda");
    e.dar_carga(ana, Piedra, 100 * UNIDAD);
    e.dejar_en_plaza(ana, a, Piedra, 100 * UNIDAD);
    assert!(e.cumplido(k, ana), "la piedra de fuera sí cuenta");
}

#[test]
fn cada_unidad_cuenta_para_un_solo_encargo_el_que_antes_vence() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let tarde = e.colgar(gob, Cuelga { plazo: 3 * DIA, ..en(a, piedra(a), 100 * UNIDAD, 1) });
    let pronto = e.colgar(gob, en(a, piedra(a), 100 * UNIDAD, 1));
    e.aceptar(ana, tarde);
    e.aceptar(ana, pronto);
    e.dar_carga(ana, Piedra, PIEDRA_EN_MANO);
    e.dejar_en_plaza(ana, a, Piedra, 130 * UNIDAD);
    assert!(e.cumplido(pronto, ana));
    assert_eq!(e.avance(tarde, ana), 30 * UNIDAD);
}

#[test]
fn hoy_no_se_cobran_mas_de_cinco_medallas_de_heroe_del_tablon_y_manana_si() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let dos = [3, 3].map(|n| e.colgar(gob, Cuelga { plazo: 3 * DIA, paga: paga(0, n), ..en(a, piedra(a), 10 * UNIDAD, 1) }));
    e.dar_carga(ana, Piedra, 100 * UNIDAD);
    for k in dos {
        e.aceptar(ana, k);
    }
    e.dejar_en_plaza(ana, a, Piedra, 20 * UNIDAD);
    e.manda(ana, Comando::CobrarEncargo { heroe: ana, encargo: dos[0] });
    assert_eq!(propios::heroe(&e.n, e.n.heroe(ana).unwrap()).medallas_de_encargos_hoy, 3);
    assert_eq!(e.no(ana, Comando::CobrarEncargo { heroe: ana, encargo: dos[1] }), rechazos::ENCARGO_TOPE_MEDALLAS);
    e.avanzar(DIA);
    assert_eq!(propios::heroe(&e.n, e.n.heroe(ana).unwrap()).medallas_de_encargos_hoy, 0);
    e.manda(ana, Comando::CobrarEncargo { heroe: ana, encargo: dos[1] });
}

#[test]
fn el_cupo_del_dia_es_del_nivel_de_la_ciudad_y_vuelve_al_retirar_el_mismo_dia() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    assert_eq!(e.tablon().cupo.unwrap().medallas_heroe, 10, "nivel 1");
    let k = e.colgar(gob, Cuelga { paga: paga(0, 5), ..en(a, piedra(a), UNIDAD, 2) });
    assert_eq!(e.tablon().cupo.unwrap().medallas_heroe, 0);
    let otro = Cuelga { paga: paga(0, 1), ..en(a, piedra(a), UNIDAD, 1) };
    assert_eq!(e.no(gob, otro.clone().de(gob)), rechazos::ENCARGO_SIN_CUPO);
    e.manda(gob, Comando::RetirarEncargo { heroe: gob, encargo: k });
    assert_eq!(e.tablon().cupo.unwrap().medallas_heroe, 10);
    e.colgar(gob, Cuelga { paga: paga(0, 5), ..en(a, piedra(a), UNIDAD, 2) });
    let planos_3 = Cuelga { paga: Paga { planos_3: 1, ..Default::default() }, ..en(a, piedra(a), UNIDAD, 1) };
    assert_eq!(e.no(gob, planos_3.de(gob)), rechazos::ENCARGO_SIN_CUPO);
    e.avanzar(DIA);
    assert_eq!(e.tablon().cupo.unwrap().medallas_heroe, 10, "mañana hay otro");
    e.colgar(gob, otro);
}

#[test]
fn el_gobernador_premia_el_encargo_de_otro_cargo_con_cargo_al_cupo() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, tes) = (e.a, e.gob, e.vecino("tes"));
    e.cargo(Cargo::Tesorero, tes);
    let k = e.colgar(tes, en(a, piedra(a), UNIDAD, 2));
    let premio = |heroe, encargo, premio| Comando::PremiarEncargo { heroe, encargo, premio };
    assert_eq!(e.no(tes, premio(tes, k, paga(0, 1))), rechazos::ENCARGO_SIN_CARGO);
    assert_eq!(e.no(gob, premio(gob, k, paga(1, 1))), rechazos::ENCARGO_CIFRAS_INVALIDAS, "el premio no toca el fondo");
    assert_eq!(e.no(gob, premio(gob, k, paga(0, 6))), rechazos::ENCARGO_CIFRAS_INVALIDAS);
    e.manda(gob, premio(gob, k, paga(0, 2)));
    let t = e.tablon();
    assert_eq!((t.encargos[0].paga.unwrap().medallas_heroe, t.cupo.unwrap().medallas_heroe), (2, 6), "2 a cada uno de los 2 puestos");
    let propio = e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    assert_eq!(e.no(gob, premio(gob, propio, paga(0, 1))), rechazos::ENCARGO_SIN_CARGO);
}

#[test]
fn al_vencer_vuelve_lo_no_cumplido_y_lo_cumplido_se_cobra_siete_dias_mas() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let (n, dir) = mc::retocado(m, &e.n, |s| s.asentamientos.get_mut(&a).unwrap().economia.sin_cobro_hasta = 30 * DIA);
    e.n = n;
    e.dirs.push(dir);
    let [ana, bea, cai] = [e.vecino("ana"), e.vecino("bea"), e.vecino("cai")];
    let k = e.colgar(gob, Cuelga { paga: paga(100, 0), ..en(a, piedra(a), 10 * UNIDAD, 4) });
    for h in [ana, bea, cai] {
        e.aceptar(h, k);
        e.dar_carga(h, Piedra, 10 * UNIDAD);
        e.dejar_en_plaza(h, a, Piedra, 10 * UNIDAD);
    }
    e.manda(ana, Comando::CobrarEncargo { heroe: ana, encargo: k });
    assert_eq!(e.fondo(a), 9_600);
    e.avanzar(DIA);
    assert_eq!(e.fondo(a), 9_700, "solo el puesto libre");
    assert!(!e.abierto(k));
    let visto = e.tablon().encargos.into_iter().find(|x| x.id == ids::encargo(k)).expect("sigue para cobrar");
    assert_eq!((visto.cerrado, visto.hasta_ms), (true, e.n.ahora() + 7 * DIA), "hasta cuándo se cobra");
    e.avanzar(7 * DIA - MS_POR_MINUTO);
    e.manda(bea, Comando::CobrarEncargo { heroe: bea, encargo: k });
    e.avanzar(MS_POR_MINUTO);
    assert_eq!(e.fondo(a), 9_800, "vuelve lo de quien no cobró");
    assert_eq!(e.no(cai, Comando::CobrarEncargo { heroe: cai, encargo: k }), rechazos::ENCARGO_DESCONOCIDO);
}

#[test]
fn solo_el_gobernador_promete_medallas_y_planos() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, obras) = (e.a, e.gob, e.vecino("obras"));
    e.cargo(Cargo::MaestroObras, obras);
    for premio in [paga(0, 1), Paga { medallas_unidad: 1, ..Default::default() }, Paga { planos_2: 1, ..Default::default() }] {
        let c = Cuelga { paga: premio, ..en(a, piedra(a), UNIDAD, 1) };
        assert_eq!(e.no(obras, c.de(obras)), rechazos::ENCARGO_SIN_CUPO);
    }
    let k = e.colgar(obras, Cuelga { paga: paga(100, 0), ..en(a, piedra(a), UNIDAD, 1) });
    e.manda(gob, Comando::PremiarEncargo { heroe: gob, encargo: k, premio: paga(0, 2) });
    let puesta = e.tablon().encargos[0].paga.unwrap();
    assert_eq!((puesta.monedas, puesta.medallas_heroe), (100, 2));
    e.manda(gob, Comando::RetirarEncargo { heroe: gob, encargo: k });
    assert_eq!(e.tablon().cupo.unwrap().medallas_heroe, 10, "lo premiado también vuelve");
}

#[test]
fn retirar_al_dia_siguiente_devuelve_los_planos_de_la_semana_y_no_las_medallas() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let k = e.colgar(gob, Cuelga { plazo: 3 * DIA, paga: Paga { medallas_heroe: 2, planos_2: 1, ..Default::default() }, ..en(a, piedra(a), UNIDAD, 1) });
    e.avanzar(DIA);
    e.colgar(gob, Cuelga { paga: paga(0, 3), ..en(a, piedra(a), UNIDAD, 1) });
    e.manda(gob, Comando::RetirarEncargo { heroe: gob, encargo: k });
    let cupo = e.tablon().cupo.unwrap();
    assert_eq!((cupo.medallas_heroe, cupo.planos_2), (7, 2));
}

#[test]
fn con_la_mochila_llena_no_se_cobra_nada() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let k = e.colgar(gob, Cuelga { paga: paga(100, 1), ..en(a, piedra(a), UNIDAD, 1) });
    e.aceptar(ana, k);
    e.dar_carga(ana, Piedra, UNIDAD);
    e.dejar_en_plaza(ana, a, Piedra, UNIDAD);
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        let h = &mut s.militar.heroes.get_mut(&ana).unwrap().heroe;
        (h.mochila.casillas, h.mochila.capacidad) = (Default::default(), 0);
        (h.almacen_objetos.casillas, h.almacen_objetos.capacidad) = (Default::default(), 0);
    });
    e.n = n;
    e.dirs.push(dir);
    let (bolsa, fondo) = (e.monedas(ana), e.fondo(a));
    assert_eq!(e.no(ana, Comando::CobrarEncargo { heroe: ana, encargo: k }), rechazos::MOCHILA_LLENA);
    assert_eq!((e.monedas(ana), e.fondo(a), e.n.estado().encargos.encargos[&k].aceptaciones[&ana].cobrada), (bolsa, fondo, false));
    assert_eq!(propios::heroe(&e.n, e.n.heroe(ana).unwrap()).medallas_de_encargos_hoy, 0);
}

#[test]
fn un_objetivo_que_la_faccion_no_conoce_se_rechaza_como_uno_que_no_existe() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let (b, _) = e.fundar(m, "rival", 2);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let p = e.n.estado().asentamientos[&a].posicion;
    let lejos = Punto::new(p.x + 400_000, p.y + 400_000);
    let oculto = e.ok("admin", Comando::ColocarBandidos { posicion: lejos, nivel: 1 }).creadas[0];
    let t = e.n.ahora();
    let columna = e.n.crear_ejercito(t, "lejano", 2, Punto::new(p.x - 400_000, p.y - 400_000), 500, 100_000).unwrap();
    let plaza = |x| ObjetivoEncargo::Ataque { objetivo: nucleo::ObjetivoAtaque::Asentamiento(x) };
    let ejercito = |x| ObjetivoEncargo::Ataque { objetivo: nucleo::ObjetivoAtaque::Ejercito(x) };
    let limpieza = |campamento| ObjetivoEncargo::Limpieza { campamento };
    let cuenta = e.cuenta_de(gob);
    let resultado = |e: &mut Esc, o| e.ord(&cuenta, en(a, o, 1, 1).de(gob)).resultado;
    for (existe, no_existe) in [(limpieza(oculto), limpieza(999_999)), (ejercito(columna), ejercito(999_999)), (plaza(b), plaza(999_999))] {
        let de_lo_oculto = resultado(&mut e, existe);
        assert!(matches!(de_lo_oculto, Resultado::Rechazada { codigo, .. } if codigo == rechazos::ENCARGO_OBJETIVO_INVALIDO), "{existe:?}: {de_lo_oculto:?}");
        assert_eq!(de_lo_oculto, resultado(&mut e, no_existe), "{existe:?}");
    }

    let cerca = e.ok("admin", Comando::ColocarBandidos { posicion: Punto::new(p.x + 20_000, p.y), nivel: 1 }).creadas[0];
    e.colgar(gob, en(a, limpieza(cerca), 1, 1));

    let (n, dir) = mc::retocado(m, &e.n, |s| s.combate.bandidos.get_mut(&oculto).unwrap().origen = OrigenBandidos::Descontento(a));
    e.n = n;
    e.dirs.push(dir);
    e.colgar(gob, en(a, limpieza(oculto), 1, 1));

    let suya = e.n.estado().asentamientos[&b].posicion;
    let t = e.n.ahora();
    let ojeador = e.n.crear_ejercito(t, "ojeador", 1, Punto::new(suya.x + 3_000, suya.y), 500, 100_000).unwrap();
    let lider = e.n.ejercito(ojeador).unwrap().columna.lider;
    e.ok("admin", Comando::DarSuministro { ejercito: ojeador, recurso: Trigo, cantidad: 100 * UNIDAD });
    e.llevar(lider, ojeador, a);
    e.colgar(gob, en(a, plaza(b), 1, 1));
}

#[test]
fn si_el_objetivo_desaparece_el_encargo_se_cierra_y_lo_cumplido_se_cobra() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana, bea) = (e.a, e.gob, e.vecino("ana"), e.vecino("bea"));
    let (b, _) = e.fundar(m, "rival", 2);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let suya = e.n.estado().asentamientos[&b].posicion;
    let t = e.n.ahora();
    e.n.crear_ejercito(t, "ojeador", 1, Punto::new(suya.x + 3_000, suya.y), 500, 100_000).unwrap();
    let ataque = ObjetivoEncargo::Ataque { objetivo: nucleo::ObjetivoAtaque::Asentamiento(b) };
    let k = e.colgar(gob, Cuelga { paga: paga(100, 0), ..en(a, ataque, 1, 2) });
    e.aceptar(ana, k);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: None });
    assert!(!e.abierto(k));
    assert_eq!(e.fondo(a), 10_000);
    assert_eq!(e.no(bea, Comando::AceptarEncargo { heroe: bea, encargo: k }), rechazos::ENCARGO_DESCONOCIDO);
}

#[test]
fn la_guarnicion_pide_tiempo_seguido_y_solo_corre_para_un_encargo_a_la_vez() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.edificar(m, Tipo::Barracon);
    let uno = e.colgar(gob, en(a, guardia(a), 60, 1));
    let dos = e.colgar(gob, Cuelga { plazo: 2 * DIA, ..en(a, guardia(a), 60, 1) });
    e.aceptar(ana, uno);
    e.aceptar(ana, dos);
    e.avanzar(2 * HORA);
    assert!(!e.cumplido(uno, ana), "sin escuadra en guardia no corre");
    e.guarnecer(ana);
    e.avanzar(30 * MS_POR_MINUTO);
    let escuadra = e.levas(ana);
    e.manda(ana, Comando::RetirarGuarnicion { heroe: ana, escuadra });
    e.guarnecer(ana);
    e.avanzar(59 * MS_POR_MINUTO);
    assert!(!e.cumplido(uno, ana), "salir pone el reloj a cero");
    e.avanzar(MS_POR_MINUTO);
    assert!(e.cumplido(uno, ana));
    assert!(!e.cumplido(dos, ana), "la misma hora no vale dos veces");
    e.avanzar(HORA);
    assert!(e.cumplido(dos, ana));
}

#[test]
fn el_porte_con_origen_es_de_miembros_y_solo_cuenta_lo_que_salio_de_ese_almacen() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let (c, _) = e.fundar(m, "otro", 1);
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Piedra, cantidad: 100 * UNIDAD });
    let porte = ObjetivoEncargo::Porte { recurso: Piedra, destino: c, origen: Some(a) };
    let k = e.colgar(gob, en(a, porte, 100 * UNIDAD, 2));
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    let rita = e.ok("rita", Comando::CrearHeroe { cuenta: "rita".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.manda(rita, Comando::SolicitarIngreso { heroe: rita, faccion: 1 });
    e.manda(rey, Comando::ResponderSolicitud { heroe: rey, faccion: 1, solicitante: rita, aceptar: true });
    e.ok("admin", Comando::FijarResidencia { heroe: rita, residencia: Some(Residencia::Asentamiento(a as u32)) });
    assert_eq!(e.no(rita, Comando::AceptarEncargo { heroe: rita, encargo: k }), rechazos::ENCARGO_PIDE_MIEMBRO);
    e.aceptar(ana, k);
    let columna = e.salir(ana, a, vec![]);
    e.ok("admin", Comando::DarSuministro { ejercito: columna, recurso: Piedra, cantidad: 50 * UNIDAD });
    e.llevar(ana, columna, c);
    e.dejar_en_plaza(ana, c, Piedra, 50 * UNIDAD);
    assert_eq!(e.avance(k, ana), 0, "esa piedra no salió del origen");
    e.llevar(ana, columna, a);
    e.manda(ana, Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Piedra, cantidad: 100 * UNIDAD });
    e.llevar(ana, columna, c);
    e.dejar_en_plaza(ana, c, Piedra, 100 * UNIDAD);
    assert!(e.cumplido(k, ana));
}

#[test]
fn a_las_24_horas_sin_ninguno_la_ciudad_cuelga_sola_lo_que_le_falta() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let a = e.a;
    e.ok("admin", Comando::CalibrarReserva { asentamiento: a, recurso: Piedra, valor: 900 * UNIDAD });
    let falta = 900 * UNIDAD - e.almacen(a, Piedra);
    let borradores = e.tablon().borradores;
    assert_eq!(borradores[0].objetivo.as_ref().map(|o| (o.tipo.as_str(), o.recurso.as_deref())), Some(("porte", Some("piedra"))));
    assert_eq!((borradores[0].puestos, borradores[0].cantidad * 3 >= falta), (3, true));
    assert!(borradores.len() <= 5);
    e.avanzar(DIA - MS_POR_MINUTO);
    assert!(e.tablon().encargos.is_empty());
    e.avanzar(MS_POR_MINUTO);
    let t = e.tablon();
    assert_eq!(t.encargos.len(), 1);
    assert_eq!((t.encargos[0].autor_id.clone(), t.encargos[0].paga.unwrap(), t.encargos[0].objetivo.as_ref().unwrap().tipo.as_str()), (None, Default::default(), "porte"));
    assert!(t.borradores.iter().all(|b| Some(&b.objetivo) != Some(&t.encargos[0].objetivo)), "lo ya colgado no se vuelve a proponer");
}

#[test]
fn una_ciudad_a_la_que_no_le_falta_nada_cuelga_una_guardia() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    e.edificar(m, Tipo::Barracon);
    assert!(e.tablon().borradores.is_empty(), "{:?}", e.tablon().borradores);
    e.avanzar(DIA);
    let t = e.tablon();
    assert_eq!(t.encargos.iter().map(|x| (x.objetivo.as_ref().unwrap().tipo.as_str(), x.cantidad)).collect::<Vec<_>>(), [("guarnicion", 240)]);
}

#[test]
fn una_ciudad_sin_sitio_para_guarnicion_no_cuelga_guardias_y_lo_vuelve_a_mirar_a_las_24_horas() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let pasar = |e: &mut Esc, horas| {
        for _ in 0..horas {
            for recurso in asentamiento::recurso::TODOS {
                e.ord("admin", Comando::DarRecursos { asentamiento: a, recurso, cantidad: 2_000 * UNIDAD });
            }
            e.avanzar(HORA);
        }
    };
    assert_eq!(e.n.cupo_de_guarnicion(a), Some(0));
    assert_eq!(e.no(gob, en(a, guardia(a), 60, 1).de(gob)), rechazos::ENCARGO_OBJETIVO_INVALIDO);
    pasar(&mut e, 24);
    assert!(e.tablon().encargos.is_empty());
    e.edificar(m, Tipo::Barracon);
    pasar(&mut e, 23);
    e.avanzar(HORA - MS_POR_MINUTO);
    assert!(e.tablon().encargos.is_empty());
    e.avanzar(MS_POR_MINUTO);
    assert_eq!(e.tablon().encargos.len(), 1);
}

#[test]
fn un_mercenario_con_marca_no_acepta_encargos() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    let k = e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    let firmante = mc::firmante(&mut e.n, "firm", 1, 0, mc::ORO, Controlador::Humano);
    mc::con_cargo(&mut e.n, "gob", gob, a, Cargo::Gobernador, firmante);
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-1", 0);
    let r = mc::contratar(&mut e.n, firmante, bot, Trabajo::Temporal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    e.ok("admin", Comando::FijarResidencia { heroe: bot, residencia: Some(Residencia::Asentamiento(a as u32)) });
    let r = e.ord("admin", Comando::AceptarEncargo { heroe: bot, encargo: k });
    assert!(matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo == rechazos::ENCARGO_NO_ELEGIBLE), "{r:?}");
}

#[test]
fn los_encargos_sobreviven_a_la_foto() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Piedra, cantidad: 100 * UNIDAD });
    let k = e.colgar(gob, Cuelga { paga: paga(1, 1), texto: "muralla".into(), ..en(a, piedra(a), 100 * UNIDAD, 2) });
    e.edificar(m, Tipo::Barracon);
    let vigilar = e.colgar(gob, en(a, guardia(a), 60, 1));
    e.aceptar(ana, k);
    e.aceptar(ana, vigilar);
    e.manda(ana, Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Piedra, cantidad: 10 * UNIDAD });
    e.guarnecer(ana);
    let bytes = e.n.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &e.n.estado().reglas, m.0.hash()).unwrap();
    assert_eq!(vuelta.encargos, e.n.estado().encargos);
    assert_eq!(vuelta.serializar(), bytes);
}

#[test]
fn lo_cargado_en_la_caravana_y_devuelto_a_su_plaza_no_cuenta_y_salda_la_deuda() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    e.edificar(m, Tipo::Mercado);
    for recurso in [Piedra, Madera, Cobre] {
        e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso, cantidad: 300 * UNIDAD });
    }
    let caravana = e.manda(gob, Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.manda(gob, Comando::AnadirCarro { caravana, tipo: TipoCarro::Basico });
    e.manda(gob, Comando::AnadirAnimal { caravana, carro: 0, animal: Animal::Buey });
    e.manda(gob, Comando::TerminarCaravana { caravana });
    let escuadras = vec![e.levas(ana)];
    let ejercito = e.manda(ana, Comando::MovilizarEjercito { asentamiento: a, heroe: ana, escuadras, carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    e.ok("admin", Comando::AdjuntarCaravana { caravana, ejercito });
    let k = e.colgar(gob, en(a, piedra(a), 100 * UNIDAD, 1));
    e.aceptar(ana, k);
    e.manda(ana, Comando::CargarCaravana { ejercito, caravana, asentamiento: a, recurso: Piedra, cantidad: 40 * UNIDAD });
    assert_eq!(e.n.estado().encargos.sacado[&(ana, a, Piedra)].0, 40 * UNIDAD);
    e.manda(ana, Comando::DescargarCaravana { ejercito, caravana, asentamiento: a, recurso: Piedra, cantidad: 40 * UNIDAD });
    assert_eq!(e.avance(k, ana), 0);
    assert!(e.n.estado().encargos.sacado.is_empty());
}

#[test]
fn si_no_falta_nada_y_conoce_un_campamento_de_bandidos_cuelga_su_limpieza() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let posicion = e.n.estado().asentamientos[&e.a].posicion;
    let campamento = e.ok("admin", Comando::ColocarBandidos { posicion: Punto::new(posicion.x + 20_000, posicion.y), nivel: 1 }).creadas[0];
    e.avanzar(DIA);
    let t = e.tablon();
    assert_eq!(t.encargos.iter().map(|x| x.objetivo.clone().unwrap()).map(|o| (o.tipo, o.objetivo_id)).collect::<Vec<_>>(), [("limpieza".to_owned(), ids::bandidos(campamento))]);
}

#[test]
fn lo_comprado_en_el_mercado_de_la_ciudad_y_devuelto_a_su_almacen_no_cuenta() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.edificar(m, Tipo::Mercado);
    e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Piedra, cantidad: 300 * UNIDAD });
    let venta = Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Piedra, cantidad: 40 * UNIDAD, precio: Some(1_000), a_cambio: false, duracion: None };
    let orden = e.manda(gob, venta).creadas[0];
    let escuadras = vec![e.levas(ana)];
    let ejercito = e.manda(ana, Comando::MovilizarEjercito { asentamiento: a, heroe: ana, escuadras, carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    e.ok("admin", Comando::DarSuministro { ejercito, recurso: Oro, cantidad: 100 * UNIDAD });
    let k = e.colgar(gob, en(a, piedra(a), 40 * UNIDAD, 1));
    e.aceptar(ana, k);
    e.manda(ana, Comando::ComerciarEnPlaza { ejercito, orden, cantidad: 40 * UNIDAD });
    e.dejar_en_plaza(ana, a, Piedra, 40 * UNIDAD);
    assert_eq!(e.avance(k, ana), 0);
}

#[test]
fn las_24_horas_se_cuentan_desde_que_se_quedo_sin_ninguno() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob) = (e.a, e.gob);
    e.edificar(m, Tipo::Barracon);
    e.avanzar(HORA);
    let k = e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    e.manda(gob, Comando::RetirarEncargo { heroe: gob, encargo: k });
    e.avanzar(24 * HORA - MS_POR_MINUTO);
    assert!(e.tablon().encargos.is_empty(), "la cita de antes no vale");
    e.avanzar(MS_POR_MINUTO);
    assert_eq!(e.tablon().encargos.len(), 1);
}

#[test]
fn un_dia_de_guardias_de_un_minuto_da_cincuenta_de_participacion_y_catorce_de_experiencia() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.edificar(m, Tipo::Barracon);
    e.guarnecer(ana);
    let (desde, antes) = (e.experiencia(), e.participacion(a, ana));
    let mut cumplidos = 0;
    while e.n.ahora() < DIA - MS_POR_MINUTO {
        let k = e.colgar(gob, Cuelga { plazo: MS_POR_MINUTO, ..en(a, guardia(a), 1, 1) });
        e.aceptar(ana, k);
        e.avanzar(MS_POR_MINUTO);
        assert!(!e.abierto(k), "cumplido y cerrado");
        cumplidos += 1;
    }
    assert!(cumplidos > 1_000, "{cumplidos}");
    assert_eq!((e.participacion(a, ana) - antes, e.experiencia() - desde), (50, 14 * UNIDAD));
    let lleva = |e: &Esc| propios::heroe(&e.n, e.n.heroe(ana).unwrap()).encargos_con_participacion_hoy;
    assert_eq!(lleva(&e), 5);
    e.avanzar(2 * MS_POR_MINUTO);
    assert_eq!(lleva(&e), 0);
    let k = e.colgar(gob, Cuelga { plazo: MS_POR_MINUTO, ..en(a, guardia(a), 1, 1) });
    let (desde, antes) = (e.experiencia(), e.participacion(a, ana));
    e.aceptar(ana, k);
    e.avanzar(MS_POR_MINUTO);
    assert_eq!((e.participacion(a, ana) - antes, e.experiencia() - desde, lleva(&e)), (10, 2 * UNIDAD, 1), "mañana vuelve a contar");
}

fn vista_de(e: &Esc, quien: u64) -> Option<contrato::v1::TablonDeEncargos> {
    use nucleo::proyeccion::propios::{proyectar, Espectador};
    match proyectar(&e.n, Espectador::Heroe(Some(quien)), nucleo::Clase::Asentamiento, e.a).existen.into_iter().next() {
        Some((_, _, contrato::v1::entidad::Cuerpo::Asentamiento(x))) => x.encargos,
        _ => panic!("la plaza se proyecta"),
    }
}

#[test]
fn un_miembro_fuera_de_la_ciudad_ve_su_tablon_sin_borradores_y_un_ajeno_nada() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.ok("admin", Comando::CalibrarReserva { asentamiento: a, recurso: Piedra, valor: 900 * UNIDAD });
    let k = e.colgar(gob, en(a, piedra(a), 100 * UNIDAD, 1));
    e.aceptar(ana, k);
    let forastero = e.ok("eva", Comando::CrearHeroe { cuenta: "eva".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: forastero, faccion: Some(2) });
    assert!(!e.tablon().borradores.is_empty());
    let columna = e.salir(ana, a, vec![]);
    let fuera = vista_de(&e, ana).expect("su ciudad, desde fuera");
    assert!(fuera.borradores.is_empty(), "{:?}", fuera.borradores);
    assert_eq!((fuera.encargos.len(), fuera.encargos[0].aceptaciones[0].avance), (1, 0));
    e.ok("admin", Comando::DarSuministro { ejercito: columna, recurso: Piedra, cantidad: 40 * UNIDAD });
    e.dejar_en_plaza(ana, a, Piedra, 40 * UNIDAD);
    assert_eq!(vista_de(&e, ana).unwrap().encargos[0].aceptaciones[0].avance, 40 * UNIDAD);
    assert_eq!(vista_de(&e, forastero), None);
}

#[test]
fn el_tablon_dice_su_fondo_y_desde_fuera_solo_cambia_cuando_se_toca_el_tablon() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    let _ = e.colgar(gob, Cuelga { paga: paga(100, 0), ..en(a, piedra(a), 100 * UNIDAD, 2) });
    assert_eq!((e.tablon().fondo, vista_de(&e, ana).unwrap().fondo), (9_800, 9_800));
    e.ok("admin", Comando::DarFondoMonedas { asentamiento: a, cantidad: 5 });
    assert_eq!((e.tablon().fondo, vista_de(&e, ana).unwrap().fondo), (9_805, 9_800), "forjar no reenvía el tablón a toda la Facción");
    let de_faccion = |e: &Esc| propios::faccion(&e.n, 1).encargos.unwrap().fondo;
    assert_eq!(de_faccion(&e), 9_800, "el de la capital");
    let _ = e.colgar(rey, Cuelga { dueno: DuenoEncargo::Faccion(1), paga: paga(10, 0), ..en(a, piedra(a), 100 * UNIDAD, 1) });
    assert_eq!((vista_de(&e, ana).unwrap().fondo, de_faccion(&e)), (9_795, 9_795));
}

#[test]
fn un_encargo_completo_se_cierra_y_deja_hueco() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    let k = e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    for _ in 0..6 {
        e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
    }
    e.aceptar(ana, k);
    e.dar_carga(ana, Piedra, UNIDAD);
    e.dejar_en_plaza(ana, a, Piedra, UNIDAD);
    e.manda(ana, Comando::CobrarEncargo { heroe: ana, encargo: k });
    e.colgar(gob, en(a, piedra(a), UNIDAD, 1));
}

#[test]
fn lo_descargado_de_la_caravana_en_casa_salda_lo_sacado() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.edificar(m, Tipo::Mercado);
    for recurso in [Piedra, Madera, Cobre] {
        e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso, cantidad: 300 * UNIDAD });
    }
    let caravana = e.manda(gob, Comando::CrearCaravana { asentamiento: a }).creadas[0];
    e.manda(gob, Comando::AnadirCarro { caravana, tipo: TipoCarro::Basico });
    e.manda(gob, Comando::AnadirAnimal { caravana, carro: 0, animal: Animal::Buey });
    e.manda(gob, Comando::TerminarCaravana { caravana });
    e.manda(ana, Comando::CargarDePlaza { heroe: ana, asentamiento: a, recurso: Piedra, cantidad: 40 * UNIDAD });
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        s.comercio.flota.last_mut().unwrap().contenido.insert(Piedra, 40 * UNIDAD);
    });
    e.n = n;
    e.dirs.push(dir);
    e.manda(ana, Comando::MoverCargaAparcada { caravana, recurso: Piedra, cantidad: 40 * UNIDAD, cargar: false });
    assert!(e.n.estado().encargos.sacado.is_empty());
}

#[test]
fn lo_sacado_que_se_vende_en_el_mercado_de_la_ciudad_se_salda() {
    let m = con_mundo!();
    let mut e = Esc::nuevo(m);
    let (a, gob, ana) = (e.a, e.gob, e.vecino("ana"));
    e.edificar(m, Tipo::Mercado);
    for recurso in [Piedra, Oro] {
        e.ok("admin", Comando::DarRecursos { asentamiento: a, recurso, cantidad: 300 * UNIDAD });
    }
    let compra = Comando::ColocarOrdenMercado { asentamiento: a, venta: false, recurso: Piedra, cantidad: 40 * UNIDAD, precio: Some(1_000), a_cambio: false, duracion: None };
    let orden = e.manda(gob, compra).creadas[0];
    let escuadras = vec![e.levas(ana)];
    let ejercito = e.manda(ana, Comando::MovilizarEjercito { asentamiento: a, heroe: ana, escuadras, carga: vec![(Piedra, 40 * UNIDAD)], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    assert_eq!(e.n.estado().encargos.sacado[&(ana, a, Piedra)].0, 40 * UNIDAD);
    e.manda(ana, Comando::ComerciarEnPlaza { ejercito, orden, cantidad: 40 * UNIDAD });
    assert!(e.n.estado().encargos.sacado.is_empty());
}

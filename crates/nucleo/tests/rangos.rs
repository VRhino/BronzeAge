mod comun;

use asentamiento::Recurso::{Madera, Trigo};
use base::{Instante, MS_POR_MINUTO};
use comun::real::{fundar, sitio_rico, M};
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::proyeccion::propios;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Respuesta, Resultado};
use politica::faccion::Rango;
use politica::Admision;

const DIA: Instante = 24 * 60 * MS_POR_MINUTO;

struct E {
    n: Nucleo,
    cuenta: u64,
    plaza: u64,
    rey: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let arranque = Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 5, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) };
        let mut n = Nucleo::nuevo(arranque);
        let p = sitio_rico(&n, &m.0, 0, 1);
        let plaza = fundar(&mut n, "rey", 1, p);
        let rey = n.faccion(1).unwrap().rey.unwrap();
        E { n, cuenta: 0, plaza, rey }
    }
    fn otra_plaza(&mut self, m: &M) -> (u64, u64) {
        self.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 5 });
        let p = sitio_rico(&self.n, &m.0, 1, 1);
        let plaza = fundar(&mut self.n, "gober", 1, p);
        (plaza, self.n.estado().asentamientos[&plaza].cargos.titular(asentamiento::Cargo::Gobernador).unwrap())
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
    fn no(&mut self, actor: &str, c: Comando) -> &'static str {
        match self.ord(actor, c).resultado {
            Resultado::Rechazada { codigo, .. } => codigo,
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        }
    }
    fn heroe(&mut self, cuenta: &str) -> u64 {
        self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
    }
    fn puerta(&mut self, puerta: Admision) {
        self.ok("rey", Comando::FijarPuertaDeFaccion { heroe: self.rey, faccion: 1, puerta });
    }
    fn recluta(&mut self, cuenta: &str, plaza: u64) -> u64 {
        let h = self.heroe(cuenta);
        self.ok(cuenta, Comando::SolicitarIngreso { heroe: h, faccion: 1 });
        self.ok("rey", Comando::ResponderSolicitud { heroe: self.rey, faccion: 1, solicitante: h, aceptar: true });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }
    fn rango(&self, h: u64) -> Option<Rango> {
        self.n.faccion(1).unwrap().rango(h)
    }
}

#[test]
fn con_la_puerta_abierta_un_jugador_nuevo_entra_de_recluta_y_se_muda_sin_que_nadie_conteste() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    e.puerta(Admision::Abierta);
    let bea = e.heroe("bea");
    e.ok("bea", Comando::SolicitarIngreso { heroe: bea, faccion: 1 });
    assert_eq!((e.rango(bea), e.n.faccion(1).unwrap().solicitudes.len()), (Some(Rango::Recluta), 0));
    e.ok("bea", Comando::CambiarResidencia { heroe: bea, asentamiento: e.plaza });
}

#[test]
fn la_puerta_con_permiso_espera_la_cerrada_no_admite_solicitudes_y_solo_el_rey_la_cambia() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    assert_eq!(e.n.faccion(1).unwrap().admision, Admision::ConPermiso, "una Facción nueva empieza con permiso");
    let bea = e.heroe("bea");
    let cambiar = |puerta| Comando::FijarPuertaDeFaccion { heroe: bea, faccion: 1, puerta };
    assert_eq!(e.no("bea", cambiar(Admision::Abierta)), rechazos::NO_AUTORIZADO);
    e.puerta(Admision::Cerrada);
    assert_eq!(e.no("bea", Comando::SolicitarIngreso { heroe: bea, faccion: 1 }), rechazos::FACCION_PUERTA_CERRADA);
    e.puerta(Admision::ConPermiso);
    e.ok("bea", Comando::SolicitarIngreso { heroe: bea, faccion: 1 });
    assert_eq!((e.rango(bea), e.n.faccion(1).unwrap().solicitudes.clone()), (None, vec![bea]));
    let f = propios::faccion_publica(&e.n, 1);
    assert_eq!(f.puerta, "con_permiso");

    let rey = e.rey;
    let frase = |texto: &str| Comando::FijarBuscaDeFaccion { heroe: rey, faccion: 1, texto: texto.into() };
    assert_eq!(e.no("rey", frase(&"x".repeat(121))), rechazos::FACCION_BUSCA_LARGA);
    assert_eq!(e.no("rey", frase("a\nb")), rechazos::FACCION_BUSCA_CONTROL);
    e.ok("rey", frase(&"ñ".repeat(120)));
    e.ok("rey", frase("gente de armas"));
    assert_eq!(propios::faccion_publica(&e.n, 1).busca, "gente de armas");
    assert_eq!(propios::directorio_facciones(&e.n)[0].puerta, "con_permiso");
}

#[test]
fn un_recluta_repone_viveres_y_no_saca_madera_y_ascendido_si() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    let plaza = e.plaza;
    let bea = e.recluta("bea", plaza);
    e.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Madera, cantidad: 500_000 });
    let salir = |carga| Comando::SalirAlMundo { asentamiento: plaza, heroe: bea, escuadras: vec![], carga };
    assert_eq!(e.no("bea", salir(vec![(Madera, 1_000)])), rechazos::FACCION_RECLUTA);
    e.ok("bea", salir(vec![]));
    let t = e.n.ahora() + 3 * DIA;
    e.n.avanzar_hasta(t);
    e.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Trigo, cantidad: 500_000 });
    e.ok("bea", Comando::Repostar { heroe: bea, asentamiento: plaza });
    let cargar = Comando::CargarDePlaza { heroe: bea, asentamiento: plaza, recurso: Madera, cantidad: 1_000 };
    assert_eq!(e.no("bea", cargar.clone()), rechazos::FACCION_RECLUTA);
    assert_eq!(e.no("bea", Comando::LanzarCaravanaFundacion { heroe: bea, asentamiento: plaza }), rechazos::FACCION_RECLUTA);
    e.ok("rey", Comando::AscenderRecluta { heroe: e.rey, faccion: 1, recluta: bea });
    assert_eq!(e.rango(bea), Some(Rango::Miembro));
    e.ok("bea", cargar);
}

#[test]
fn a_los_treinta_dias_sin_que_nadie_le_ascienda_sigue_de_recluta() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    let bea = e.recluta("bea", e.plaza);
    let t = e.n.ahora() + 30 * DIA;
    e.n.avanzar_hasta(t);
    assert_eq!(e.rango(bea), Some(Rango::Recluta));
}

#[test]
fn un_gobernador_asciende_a_uno_de_su_ciudad_y_no_a_uno_de_otra_y_responde_solicitudes() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    let (b, gober) = e.otra_plaza(m);
    let (ana, bea) = (e.recluta("ana", e.plaza), e.recluta("bea", b));
    let ascender = |recluta| Comando::AscenderRecluta { heroe: gober, faccion: 1, recluta };
    assert_eq!(e.no("gober", ascender(ana)), rechazos::NO_AUTORIZADO);
    e.ok("gober", ascender(bea));
    assert_eq!((e.rango(ana), e.rango(bea)), (Some(Rango::Recluta), Some(Rango::Miembro)));
    assert_eq!(e.ord("gober", ascender(bea)).resultado, Resultado::SinCambios);

    let cai = e.heroe("cai");
    e.ok("cai", Comando::SolicitarIngreso { heroe: cai, faccion: 1 });
    let responder = |heroe| Comando::ResponderSolicitud { heroe, faccion: 1, solicitante: cai, aceptar: true };
    assert_eq!(e.no("bea", responder(bea)), rechazos::NO_AUTORIZADO, "un Miembro sin cargo no responde");
    e.ok("gober", responder(gober));
    assert_eq!(e.rango(cai), Some(Rango::Recluta));
}

#[test]
fn echar_el_rey_a_cualquiera_menos_a_si_mismo_y_embajador_y_gobernador_solo_a_reclutas() {
    let Some(m) = comun::real::mundo() else { return eprintln!("sin artefacto de mundo real: se omite") };
    let mut e = E::nuevo(m);
    let (b, gober) = e.otra_plaza(m);
    let (ana, bea, cai) = (e.recluta("ana", e.plaza), e.recluta("bea", b), e.recluta("cai", b));
    let rey = e.rey;
    e.ok("rey", Comando::AscenderRecluta { heroe: rey, faccion: 1, recluta: cai });
    let echar = |heroe, expulsado| Comando::ExpulsarDeFaccion { heroe, faccion: 1, expulsado };
    assert_eq!(e.no("rey", echar(rey, rey)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("gober", echar(gober, ana)), rechazos::NO_AUTORIZADO, "no reside en su ciudad");
    assert_eq!(e.no("gober", echar(gober, cai)), rechazos::NO_AUTORIZADO, "ya no es Recluta");
    assert_eq!(e.no("ana", echar(ana, bea)), rechazos::NO_AUTORIZADO);
    e.ok("gober", echar(gober, bea));
    assert_eq!(e.n.heroe(bea).unwrap().faccion, None);
    assert!(matches!(e.n.heroe(bea).unwrap().heroe.residencia, Some(Residencia::Campamento(_))), "como quien se va");
    assert_eq!(e.no("bea", Comando::SolicitarIngreso { heroe: bea, faccion: 1 }), rechazos::FACCION_COOLDOWN_INGRESO);
    assert!(e.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).any(|x| x.codigo == "faccion.expulsado" && x.dato("heroe") == Some(bea as i64)));

    e.ok("rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: cai });
    assert_eq!(e.no("cai", echar(cai, gober)), rechazos::NO_AUTORIZADO, "el Embajador no echa a un Miembro");
    e.ok("cai", echar(cai, ana));
    e.ok("rey", echar(rey, cai));
    assert_eq!(e.n.faccion(1).unwrap().embajador, None);
}

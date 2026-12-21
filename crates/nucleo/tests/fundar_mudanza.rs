//! Fundar con aviso de mudanza (Fundacion_Y_Refundacion §5.6; Víctor, 2026-12-11): si algún fundador reside en una plaza, la fundación queda pendiente 60 s sobre la columna, parada, mientras
//! cada uno de ellos dice si se muda a la plaza nueva; se funda cuando todos han contestado o al vencer el plazo, y quien no contesta no se muda. Quien se muda lo hace aunque estuviera dentro
//! del enfriamiento de residencia y abre uno nuevo; quien no, conserva su residencia y sus cargos y sigue siendo fundador (solo un título). La plaza nace sin Gobernador. Sobre el artefacto de
//! mundo real; se omiten si no está.

mod comun;

use asentamiento::Cargo;
use base::{Punto, MS_POR_MINUTO};
use comun::real::{fundable_cerca, fundar, sitio_rico, M};
use contrato::v1 as pb;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Dato, Estado, Nucleo, Peticion, Reglas, Respuesta, Resultado};

const SEG: i64 = 1_000;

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

fn arranque(m: &M) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 5, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

/// La plaza vieja de F1 (`vieja`), donde residen «ana» (Tesorera, con enfriamiento de residencia vigente) y «cai» (sin cargo), y «bea», que reside en el campamento 0. `sitio` es donde se
/// funda la nueva, con F1 en nivel 2 para que el cap lo permita. «gus» es el héroe de campo que lidera la columna (sin residencia).
struct E {
    n: Nucleo,
    cuenta: u64,
    vieja: u64,
    sitio: Punto,
    ana: u64,
    cai: u64,
    bea: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = Nucleo::nuevo(arranque(m));
        let p = sitio_rico(&n, &m.0, 0, 1);
        let vieja = fundar(&mut n, "rey", 1, p);
        let sitio = fundable_cerca(&n, p, 70_000, 0, 1);
        let mut e = E { n, cuenta: 0, vieja, sitio, ana: 0, cai: 0, bea: 0 };
        e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
        e.bea = e.heroe("bea");
        // Ana llega a la plaza por su orden: así abre el enfriamiento de residencia.
        e.ana = e.heroe("ana");
        e.ok("ana", Comando::CambiarResidencia { heroe: e.ana, asentamiento: vieja });
        e.cai = e.heroe("cai");
        e.ok("admin", Comando::FijarResidencia { heroe: e.cai, residencia: Some(Residencia::Asentamiento(vieja as u32)) });
        for h in [e.ana, e.cai] {
            e.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(vieja as u32) });
        }
        let ana = e.ana;
        e.ok("admin", Comando::AsignarCargoLocal { heroe: ana, asentamiento: vieja, cargo: Cargo::Tesorero, designado: ana });
        e.avanzar(10 * SEG);
        e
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
        let antes = self.n.estado().version;
        let r = self.ord(actor, c);
        assert_eq!(self.n.estado().version, antes, "un rechazo no versiona");
        codigo(&r)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn heroe(&mut self, cuenta: &str) -> u64 {
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        h
    }
    /// La columna de «gus» en el sitio, con la Caravana de Fundación y `miembros` a bordo; devuelve la columna y su Líder.
    fn columna(&mut self, miembros: &[u64]) -> (u64, u64) {
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, "gus", 1, self.sitio, 500, 100_000).unwrap();
        for &h in miembros {
            self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Columna(col) });
        }
        self.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
        (col, self.n.ejercito(col).unwrap().columna.lider)
    }
    fn residencia(&self, h: u64) -> Option<Residencia> {
        self.n.heroe(h).unwrap().heroe.residencia
    }
    fn enfriamiento(&self, h: u64) -> Option<i64> {
        self.n.heroe(h).unwrap().residencia_cambiada_en
    }
    fn plaza_nueva(&self) -> Option<u64> {
        self.n.estado().asentamientos.keys().copied().find(|&a| a != self.vieja)
    }
    fn hechos(&self, codigo: &str) -> Vec<nucleo::EventoNucleo> {
        self.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }
    fn tesorero(&self) -> Option<u64> {
        self.n.estado().asentamientos[&self.vieja].cargos.titular(Cargo::Tesorero)
    }
}

#[test]
fn con_todos_en_campamento_o_sin_residencia_funda_al_instante_y_se_mudan_con_enfriamiento_nuevo() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (col, gus) = e.columna(&[e.bea]);
    let t = e.n.ahora();
    let plaza = e.ok("gus", Comando::Fundar { ejercito: col }).creadas[0];
    assert!(e.n.estado().fundacion.pendientes.is_empty(), "nadie reside en una plaza: no hay aviso");
    let a = &e.n.estado().asentamientos[&plaza];
    assert_eq!(a.fundadores, vec![gus, e.bea], "el Líder primero");
    for h in [gus, e.bea] {
        assert_eq!(e.residencia(h), Some(Residencia::Asentamiento(plaza as u32)), "se mudan sin preguntar");
        assert_eq!(e.enfriamiento(h), Some(t), "y la mudanza abre su enfriamiento");
    }
    assert_eq!(a.cargos.titular(Cargo::Gobernador), None, "la plaza nace sin Gobernador");
    assert!(e.hechos("cargo.local_asignado").iter().all(|h| h.asentamientos != vec![plaza]), "ni hecho de Gobernador de oficio");
}

#[test]
fn quien_de_plaza_dice_si_se_muda_pierde_sus_cargos_y_abre_un_enfriamiento_nuevo_aunque_tuviera_uno_vigente() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let ana = e.ana;
    let antes = e.enfriamiento(ana).expect("llegó a su plaza por orden suya");
    assert_eq!(e.tesorero(), Some(ana));
    let (col, gus) = e.columna(&[ana]);
    let t = e.n.ahora();
    assert!(t > antes && t - antes < 3 * 24 * 60 * MS_POR_MINUTO, "sigue dentro del enfriamiento");
    // La fundación queda pendiente: sin plaza, con la columna parada y la caravana enganchada.
    let r = e.ok("gus", Comando::Fundar { ejercito: col });
    assert!(r.creadas.is_empty() && e.plaza_nueva().is_none());
    assert_eq!(e.n.estado().fundacion.pendientes.keys().copied().collect::<Vec<_>>(), vec![col]);
    assert!(e.n.estado().fundacion.de_columna(col).is_some(), "no se gasta nada aún");
    // La proyección: la pregunta de Ana y lo pendiente que ve el Líder.
    let hana = nucleo::proyeccion::propios::heroe(&e.n, e.n.heroe(ana).unwrap());
    let q = hana.mudanza_al_fundar.expect("a Ana se le pregunta");
    assert_eq!((q.ejercito_id.as_str(), q.vence_en_ms, q.ya_contestado), (format!("ej-{col}").as_str(), t + 60 * SEG, None));
    assert_eq!(q.punto, Some(pb::Punto { x: e.sitio.x, y: e.sitio.y }));
    assert_eq!(nucleo::proyeccion::propios::ejercito(&e.n, e.n.ejercito(col).unwrap()).fundacion_pendiente_hasta_ms, Some(t + 60 * SEG));
    assert!(nucleo::proyeccion::propios::heroe(&e.n, e.n.heroe(gus).unwrap()).mudanza_al_fundar.is_none(), "a gus no se le pregunta: no reside en una plaza");
    // Ana dice que sí: como era la única, se funda en ese instante.
    e.avanzar(5 * SEG);
    let t = e.n.ahora();
    e.ok("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: true });
    let plaza = e.plaza_nueva().expect("fundada");
    assert!(e.n.estado().fundacion.pendientes.is_empty() && e.n.estado().fundacion.de_columna(col).is_none(), "se gastó la caravana");
    assert_eq!(e.n.estado().asentamientos[&plaza].fundado_en, t);
    assert_eq!(e.residencia(ana), Some(Residencia::Asentamiento(plaza as u32)));
    assert_eq!(e.tesorero(), None, "pierde sus cargos en la plaza vieja");
    assert_eq!(e.enfriamiento(ana), Some(t), "y la mudanza arranca un enfriamiento nuevo");
    assert_eq!(e.n.estado().asentamientos[&plaza].fundadores, vec![gus, ana]);
    assert!(nucleo::proyeccion::propios::heroe(&e.n, e.n.heroe(ana).unwrap()).mudanza_al_fundar.is_none(), "ya no hay pregunta");
}

#[test]
fn quien_dice_no_sigue_en_su_plaza_con_sus_cargos_y_es_fundador() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let ana = e.ana;
    let (col, gus) = e.columna(&[ana]);
    let antes = e.enfriamiento(ana);
    e.ok("gus", Comando::Fundar { ejercito: col });
    e.ok("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: false });
    let plaza = e.plaza_nueva().expect("con todos contestados se funda");
    assert_eq!(e.residencia(ana), Some(Residencia::Asentamiento(e.vieja as u32)), "conserva su residencia");
    assert_eq!((e.tesorero(), e.enfriamiento(ana)), (Some(ana), antes), "y sus cargos, sin enfriamiento nuevo");
    assert_eq!(e.n.estado().asentamientos[&plaza].fundadores, vec![gus, ana], "fundador es solo un título");
    assert_eq!(e.residencia(gus), Some(Residencia::Asentamiento(plaza as u32)), "el de campo sí se muda");
    // Entra como visitante: la plaza deja entrar a los ciudadanos de su Facción.
    assert_eq!(e.n.heroe(ana).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(plaza as u32));
}

#[test]
fn quien_no_contesta_no_se_muda_y_se_funda_a_los_60_s_con_la_columna_parada_hasta_entonces() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (ana, cai) = (e.ana, e.cai);
    let (col, gus) = e.columna(&[ana, cai]);
    let t = e.n.ahora();
    e.ok("gus", Comando::Fundar { ejercito: col });
    // Cai contesta que sí; Ana calla.
    e.avanzar(20 * SEG);
    e.ok("cai", Comando::ResponderMudanzaAlFundar { heroe: cai, mudarse: true });
    assert!(e.plaza_nueva().is_none(), "falta Ana");
    assert_eq!(nucleo::proyeccion::propios::heroe(&e.n, e.n.heroe(cai).unwrap()).mudanza_al_fundar.unwrap().ya_contestado, Some(true));
    // La columna está parada: ni marcha ni vuelve a fundar ni deja entrar a nadie, sin rastro.
    let lejos = Punto::new(e.sitio.x + 5_000, e.sitio.y);
    assert_eq!(e.no("gus", Comando::MarcharA { ejercito: col, destino: lejos }), rechazos::FUNDACION_EN_MUDANZA);
    assert_eq!(e.no("gus", Comando::Fundar { ejercito: col }), rechazos::FUNDACION_EN_MUDANZA);
    let vieja = e.vieja;
    assert_eq!(e.no("ana", Comando::EntrarEnAsentamiento { asentamiento: vieja, heroe: ana }), rechazos::FUNDACION_EN_MUDANZA);
    assert_eq!(e.no("ana", Comando::SepararseDelEjercito { heroe: ana }), rechazos::FUNDACION_EN_MUDANZA);
    assert!(!e.n.ejercito(col).unwrap().marchando());
    // Parada no es intocable: atacarla o perseguirla desde fuera no topa con el candado de la mudanza (lo que diga la orden es cosa suya).
    let bea = e.bea;
    for c in [Comando::Atacar { heroe: bea, objetivo: nucleo::ObjetivoAtaque::Ejercito(col), declara_guerra: false }, Comando::Perseguir { heroe: bea, objetivo: militar::inspeccion::Objetivo::Ejercito(col) }] {
        let r = e.ord("bea", c);
        assert!(!matches!(&r.resultado, Resultado::Rechazada { codigo, .. } if *codigo == rechazos::FUNDACION_EN_MUDANZA), "{:?}", r.resultado);
    }
    // A 59 s sigue pendiente; a los 60, se funda con lo contestado.
    e.n.avanzar_hasta(t + 59 * SEG);
    assert!(e.plaza_nueva().is_none());
    e.n.avanzar_hasta(t + 60 * SEG);
    let plaza = e.plaza_nueva().expect("a los 60 s se funda");
    assert_eq!(e.n.estado().asentamientos[&plaza].fundado_en, t + 60 * SEG);
    assert_eq!(e.residencia(ana), Some(Residencia::Asentamiento(e.vieja as u32)), "quien no contesta, no se muda");
    assert_eq!(e.tesorero(), Some(ana));
    assert_eq!(e.residencia(cai), Some(Residencia::Asentamiento(plaza as u32)));
    assert_eq!(e.n.estado().asentamientos[&plaza].fundadores, vec![gus, ana, cai]);
}

#[test]
fn si_todos_contestan_antes_se_funda_en_ese_instante_y_el_plazo_ya_no_hace_nada() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (ana, cai) = (e.ana, e.cai);
    let (col, _) = e.columna(&[ana, cai]);
    let t = e.n.ahora();
    e.ok("gus", Comando::Fundar { ejercito: col });
    e.avanzar(10 * SEG);
    e.ok("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: false });
    assert!(e.plaza_nueva().is_none(), "falta Cai");
    assert_eq!(e.ord("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: false }).resultado, Resultado::SinCambios, "lo mismo otra vez no cambia nada");
    e.avanzar(10 * SEG);
    e.ok("cai", Comando::ResponderMudanzaAlFundar { heroe: cai, mudarse: true });
    let plaza = e.plaza_nueva().expect("con la última respuesta se funda");
    assert_eq!(e.n.estado().asentamientos[&plaza].fundado_en, t + 20 * SEG);
    e.n.avanzar_hasta(t + 70 * SEG);
    assert_eq!(e.n.estado().asentamientos.len(), 2, "el plazo ya no funda otra");
}

#[test]
fn el_lider_cancela_y_no_se_funda_ni_se_gasta_la_caravana() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let ana = e.ana;
    let (col, gus) = e.columna(&[ana]);
    assert_eq!(e.no("gus", Comando::CancelarFundacionPendiente { heroe: gus }), rechazos::FUNDACION_SIN_PENDIENTE, "sin nada pendiente");
    e.ok("gus", Comando::Fundar { ejercito: col });
    assert_eq!(e.no("ana", Comando::CancelarFundacionPendiente { heroe: ana }), rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder cancela");
    // Nadie contesta ni cancela por otro: la orden es de la cuenta del héroe.
    assert_eq!(e.no("ana", Comando::CancelarFundacionPendiente { heroe: gus }), rechazos::NO_AUTORIZADO);
    assert_eq!(e.no("gus", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: true }), rechazos::NO_AUTORIZADO);
    e.ok("gus", Comando::CancelarFundacionPendiente { heroe: gus });
    assert!(e.n.estado().fundacion.pendientes.is_empty() && e.n.estado().fundacion.de_columna(col).is_some(), "la caravana sigue enganchada");
    assert_eq!(e.hechos("fundacion.cancelada").len(), 1);
    // El plazo viejo ya no funda; contestar tampoco.
    e.avanzar(61 * SEG);
    assert!(e.plaza_nueva().is_none());
    assert_eq!(e.no("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: true }), rechazos::FUNDACION_SIN_PENDIENTE);
    // La columna vuelve a poder moverse y fundar.
    e.ok("gus", Comando::Fundar { ejercito: col });
    e.ok("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: true });
    assert!(e.plaza_nueva().is_some());
}

#[test]
fn si_al_llegar_el_momento_ya_no_se_puede_fundar_no_se_funda_y_un_hecho_dice_por_que() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let ana = e.ana;
    let (col, _) = e.columna(&[ana]);
    e.ok("gus", Comando::Fundar { ejercito: col });
    // Mientras tanto la Facción baja de nivel y su cap ya no deja otra plaza.
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 1 });
    e.ok("ana", Comando::ResponderMudanzaAlFundar { heroe: ana, mudarse: true });
    assert!(e.plaza_nueva().is_none() && e.n.estado().fundacion.pendientes.is_empty());
    assert!(e.n.estado().fundacion.de_columna(col).is_some(), "no se gasta nada");
    let hechos = e.hechos("fundacion.no_fundada");
    assert_eq!(hechos.len(), 1);
    assert_eq!(hechos[0].valores, vec![("motivo", Dato::Texto(rechazos::CAP_ALCANZADO.into()))]);
    assert_eq!(e.residencia(ana), Some(Residencia::Asentamiento(e.vieja as u32)), "y nadie se muda");
}

#[test]
fn lo_pendiente_va_en_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let ana = e.ana;
    let (col, _) = e.columna(&[ana]);
    e.ok("gus", Comando::Fundar { ejercito: col });
    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let s = Estado::deserializar(&bytes, &Reglas::default(), &m.0.hash().to_string()).unwrap();
    assert_eq!(s.fundacion.pendientes, e.n.estado().fundacion.pendientes);
    assert_eq!(s.hash(), e.n.hash_estado());
    let mut otro = Estado::deserializar(&bytes, &Reglas::default(), &m.0.hash().to_string()).unwrap();
    otro.fundacion.pendientes.get_mut(&col).unwrap().preguntas.insert(ana, Some(true));
    assert_ne!(otro.hash(), s.hash(), "la respuesta mueve el hash");
}

//! El equipo y el loadout del mercenario elegidos por su comandante (entrada 82; Mercenarios_Por_Contrato §3.7): prestarle piezas, juntos en un
//! lugar y sin tropa en batalla; elegir su loadout; lo fijado que el mercenario no cambia; soltarlo; la devolución de lo prestado a la mochila del comandante (o a su consigna) al soltarlo, acabar el contrato o volver al pool; y lo que ven el
//! comandante y el mercenario. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use base::MS_POR_MINUTO;
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::{Fijado, Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::escuadra::Escuadra;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::{rechazos, Clase, Comando, Dato, EventoNucleo, Nucleo, PagarCon};
use objetos::datos::Hueco;
use objetos::{Inventario, Pieza};
use std::sync::Arc;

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

/// El comandante «cmd» (sin Facción), su mercenario personal «bot» (de la cuenta «bot») y los dos dentro del campamento 0.
struct E {
    n: Nucleo,
    cmd: u64,
    bot: u64,
    _dir: tempfile::TempDir,
}

impl E {
    /// Con `del_bot` en la mochila del mercenario (para probar lo que él hace por su cuenta) y `del_cmd` en la del comandante, de la casilla 0 en adelante.
    fn nuevo(m: &M, del_bot: &[&str], del_cmd: &[&str]) -> Self {
        Self::con_reglas(m, del_bot, del_cmd, |_| {})
    }

    fn con_reglas(m: &M, del_bot: &[&str], del_cmd: &[&str], ajustar: impl FnOnce(&mut nucleo::Reglas)) -> Self {
        let mut n = mc::nucleo_con(m, ajustar);
        let cmd = mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano);
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: cmd, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
        let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
        let r = mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None);
        assert!(r.aceptada(), "{r:?}");
        let (n, _dir) = mc::retocado(m, &n, |s| {
            let cat = s.reglas.economia.militar.objetos.clone();
            for (h, piezas) in [(bot, del_bot), (cmd, del_cmd)] {
                let mochila = &mut s.militar.heroes.get_mut(&h).unwrap().heroe.mochila;
                piezas.iter().for_each(|p| mochila.meter(&cat, Pieza::del_catalogo(p), 1).unwrap());
            }
        });
        E { n, cmd, bot, _dir }
    }

    /// Cambia el estado por la foto retocada.
    fn retocar(&mut self, m: &M, f: impl FnOnce(&mut nucleo::Estado)) {
        let (n, dir) = mc::retocado(m, &self.n, f);
        (self.n, self._dir) = (n, dir);
    }

    fn equipar(&mut self, casilla: u32) -> nucleo::Respuesta {
        let c = Comando::EquiparAMercenario { heroe: self.cmd, mercenario: self.bot, casilla };
        mc::dar(&mut self.n, "cmd", c)
    }

    fn equipar_rechazado(&mut self, casilla: u32) -> &'static str {
        mc::rechazo(&mut self.n, "cmd", Comando::EquiparAMercenario { heroe: self.cmd, mercenario: self.bot, casilla })
    }

    fn soltar(&mut self, hueco: Hueco) -> nucleo::Respuesta {
        mc::dar(&mut self.n, "cmd", Comando::SoltarEquipoDeMercenario { heroe: self.cmd, mercenario: self.bot, hueco })
    }

    fn fijar_loadout(&mut self, escuadras: &[u64]) -> nucleo::Respuesta {
        mc::dar(&mut self.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: self.cmd, mercenario: self.bot, escuadras: escuadras.to_vec() })
    }

    /// Lo que lleva puesto `h` en `hueco`.
    fn lleva(&self, h: u64, hueco: Hueco) -> Option<String> {
        self.n.heroe(h).unwrap().heroe.equipo.pieza_en(hueco).map(|p| p.objeto.clone())
    }

    fn mochila(&self, h: u64) -> Vec<String> {
        self.n.heroe(h).unwrap().heroe.mochila.casillas.values().map(|c| c.pieza.objeto.clone()).collect()
    }

    fn consigna(&self, h: u64) -> Vec<String> {
        self.n.heroe(h).unwrap().heroe.consigna.iter().map(|p| p.objeto.clone()).collect()
    }

    fn fijado(&self) -> Fijado {
        self.n.estado().contratos.fijado.get(&self.bot).cloned().unwrap_or_default()
    }

    /// Una escuadra de lanceros del mercenario.
    fn escuadra_del_bot(&mut self) -> u64 {
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: self.bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0]
    }
}

fn texto(h: &EventoNucleo, clave: &str) -> String {
    h.valores.iter().find_map(|(k, v)| match v {
        Dato::Texto(t) if *k == clave => Some(t.clone()),
        _ => None,
    }).unwrap_or_default()
}

fn su_heroe(n: &Nucleo, id: u64) -> pb::Heroe {
    match propios::proyectar(n, Espectador::Heroe(Some(id)), Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

// ───────────────────────────── 1. Objetos ─────────────────────────────

/// El arma con la que empieza el mercenario.
fn su_arma(e: &E) -> String {
    e.lleva(e.bot, Hueco::Arma).unwrap()
}

#[test]
fn el_comandante_presta_una_pieza_de_su_mochila_y_fija_el_hueco() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["torso_pesada_cobre"]);
    let r = e.equipar(0);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.lleva(e.bot, Hueco::Torso).as_deref(), Some("torso_pesada_cobre"));
    assert_eq!((e.mochila(e.cmd), e.mochila(e.bot)), (vec![], vec![]), "la pieza sale de su mochila y la del mercenario no recibe nada");
    assert_eq!(e.fijado(), Fijado { prestadas: [(Hueco::Torso, Some(Pieza::del_catalogo("torso_media_inicio")))].into(), ..Fijado::default() }, "la suya queda aparte");
    let h = &mc::hechos(&e.n, "mercenarios.fijado")[0];
    assert_eq!((texto(h, "que"), h.dato("fijado"), h.dato("mercenario")), ("torso".into(), Some(1), Some(e.bot as i64)));
    assert_eq!(mc::hechos(&e.n, "heroe.equipo_cambiado").len(), 1);
}

#[test]
fn sustituir_una_prestada_por_otra_devuelve_la_primera_a_la_mochila_del_comandante() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["casco_pesada_cobre", "casco_media_cobre"]);
    assert!(e.equipar(0).aceptada());
    assert_eq!(e.lleva(e.bot, Hueco::Casco).as_deref(), Some("casco_pesada_cobre"));
    assert_eq!((e.mochila(e.cmd), e.fijado().prestadas[&Hueco::Casco].clone()), (vec!["casco_media_cobre".to_owned()], None), "el hueco estaba vacío");
    assert!(e.equipar(1).aceptada());
    assert_eq!(e.lleva(e.bot, Hueco::Casco).as_deref(), Some("casco_media_cobre"));
    assert_eq!((e.mochila(e.bot), e.mochila(e.cmd)), (vec![], vec!["casco_pesada_cobre".to_owned()]));
    let d = &mc::hechos(&e.n, "mercenarios.prestamo_devuelto")[0];
    assert_eq!((texto(d, "hueco"), texto(d, "destino")), ("casco".into(), "mochila".into()));
}

#[test]
fn el_arma_prestada_de_la_misma_clase_guarda_la_del_mercenario_hasta_soltarla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &["dagas_cobre"], &["espada_escudo_mediano_cobre", "espada_escudo_mediano_hierro_temprano"]);
    let propia = su_arma(&e);
    assert!(e.equipar(0).aceptada());
    assert_eq!(e.lleva(e.bot, Hueco::Arma).as_deref(), Some("espada_escudo_mediano_cobre"));
    assert_eq!(e.fijado(), Fijado { prestadas: [(Hueco::Arma, Some(Pieza::del_catalogo(&propia)))].into(), loadout: None });
    assert_eq!(e.mochila(e.bot), vec!["dagas_cobre"], "su mochila no recibe su arma: queda aparte");
    // Otra arma prestada sobre la primera: la primera vuelve al comandante y la suya sigue aparte.
    assert!(e.equipar(1).aceptada());
    assert_eq!((e.mochila(e.cmd), e.fijado().prestadas[&Hueco::Arma].clone()), (vec!["espada_escudo_mediano_cobre".to_owned()], Some(Pieza::del_catalogo(&propia))));
    // El mercenario no la cambia por otra.
    let bot = e.bot;
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::EquiparObjeto { heroe: bot, casilla: 0 }), rechazos::MERCENARIO_FIJADO);
    // Soltarla devuelve la prestada al comandante y su arma a la mano.
    assert!(e.soltar(Hueco::Arma).aceptada());
    assert_eq!((e.lleva(bot, Hueco::Arma), e.fijado()), (Some(propia), Fijado::default()));
    assert!(e.mochila(e.cmd).contains(&"espada_escudo_mediano_hierro_temprano".to_owned()));
    let d = mc::hechos(&e.n, "mercenarios.prestamo_devuelto").pop().unwrap();
    assert_eq!((texto(&d, "hueco"), texto(&d, "destino")), ("arma".into(), "mochila".into()));
}

#[test]
fn un_arma_de_otra_clase_que_sacaria_armaduras_se_rechaza_y_sin_ellas_se_presta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["lanza_escudo_redondo_cobre"]);
    // Las armaduras medias que lleva no las admite la lanza y no hay mochila donde ponerlas.
    assert_eq!(e.equipar_rechazado(0), rechazos::EQUIPO_INCOMPATIBLE);
    assert_eq!((e.mochila(e.cmd), e.fijado()), (vec!["lanza_escudo_redondo_cobre".to_owned()], Fijado::default()), "no cambia nada");
    let bot = e.bot;
    e.retocar(m, |s| {
        let eq = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        (eq.torso, eq.guantes, eq.pantalones, eq.botas) = (None, None, None, None);
    });
    let propia = su_arma(&e);
    assert!(e.equipar(0).aceptada());
    let mr = e.n.estado().reglas.economia.militar.clone();
    assert_eq!(e.n.heroe(bot).unwrap().heroe.clase(&mr), "lanza_escudo_redondo");
    assert!(e.soltar(Hueco::Arma).aceptada());
    assert_eq!((e.lleva(bot, Hueco::Arma), e.mochila(e.cmd)), (Some(propia), vec!["lanza_escudo_redondo_cobre".to_owned()]));
}

#[test]
fn soltar_el_arma_prestada_que_sacaria_una_armadura_prestada_se_rechaza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["casco_ligera_cobre", "dagas_cobre"]);
    let bot = e.bot;
    // Sin armaduras en el mercenario, para que las dagas (que solo admiten la ligera) se presten.
    e.retocar(m, |s| {
        let eq = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        (eq.torso, eq.guantes, eq.pantalones, eq.botas) = (None, None, None, None);
    });
    assert!(e.equipar(1).aceptada(), "las dagas, prestadas");
    assert!(e.equipar(0).aceptada(), "el casco ligero, prestado: las dagas lo admiten");
    // Su arma no admite la ligera: devolverla sacaría el casco prestado.
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::SoltarEquipoDeMercenario { heroe: e.cmd, mercenario: bot, hueco: Hueco::Arma }), rechazos::MERCENARIO_FIJADO);
    assert_eq!(e.lleva(bot, Hueco::Arma).as_deref(), Some("dagas_cobre"), "no cambia nada");
    assert!(e.soltar(Hueco::Casco).aceptada());
    assert!(e.soltar(Hueco::Arma).aceptada());
    assert_eq!((e.lleva(bot, Hueco::Casco), e.mochila(e.cmd).len()), (None, 2));
}

#[test]
fn al_acabar_el_contrato_el_mercenario_recupera_su_arma_y_el_comandante_la_suya() {
    let m = con_mundo!();
    for como in 0..3 {
        let mut e = E::nuevo(m, &[], &["espada_escudo_mediano_cobre"]);
        let propia = su_arma(&e);
        assert!(e.equipar(0).aceptada());
        let cmd = e.cmd;
        match como {
            0 => assert!(mc::dar(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: e.bot }).aceptada()),
            1 => e.n.avanzar_hasta(e.n.ahora() + 73 * 60 * MS_POR_MINUTO),
            _ => drop(mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: cmd, controlador: Controlador::Bot })),
        }
        assert!(mc::contrato(&e.n, e.bot).is_none());
        assert_eq!((e.lleva(e.bot, Hueco::Arma), e.mochila(e.cmd), e.n.estado().contratos.fijado.is_empty()), (Some(propia), vec!["espada_escudo_mediano_cobre".to_owned()], true));
    }
}

#[test]
fn las_validaciones_son_las_de_equiparse_uno_mismo() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["crisol", "casco_ligera_cobre"]);
    assert_eq!(e.equipar_rechazado(0), rechazos::EQUIPO_NO_EQUIPABLE);
    assert_eq!(e.equipar_rechazado(1), rechazos::EQUIPO_INCOMPATIBLE, "la espada no admite la ligera");
    assert_eq!(e.equipar_rechazado(7), rechazos::INVENTARIO_CASILLA_VACIA);
}

#[test]
fn solo_el_comandante_y_juntos_en_un_lugar_sin_tropa_en_batalla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["torso_pesada_cobre"]);
    // Otro jugador no es su comandante.
    let otro = mc::heroe_en(&mut e.n, "otro", 0, Controlador::Humano);
    let c = Comando::EquiparAMercenario { heroe: otro, mercenario: e.bot, casilla: 0 };
    assert_eq!(mc::rechazo(&mut e.n, "otro", c), rechazos::MERCENARIO_SIN_CONTRATO);
    // Los dos en lugares distintos.
    let bot = e.bot;
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Asentamiento(5));
    assert_eq!(e.equipar_rechazado(0), rechazos::MERCENARIO_NO_JUNTOS);
    // Uno en una columna: no es un lugar donde equiparse.
    let cmd = e.cmd;
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Mercenarios(0));
    e.retocar(m, |s| s.militar.heroes.get_mut(&cmd).unwrap().heroe.presencia.ubicacion = Ubicacion::Columna(99));
    assert_eq!(e.equipar_rechazado(0), rechazos::EQUIPO_FUERA_DE_LUGAR);
    e.retocar(m, |s| s.militar.heroes.get_mut(&cmd).unwrap().heroe.presencia.ubicacion = Ubicacion::Mercenarios(0));
    // Con una escuadra del mercenario reservada para una batalla.
    e.retocar(m, |s| {
        let mr = s.reglas.economia.militar.clone();
        let mut esc = Escuadra::nueva(&mr, 9_999_999, bot, Tropa::MiliciaLanceros, 10, None, 0);
        esc.reserva_batalla = Some(1);
        s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.push(esc);
    });
    assert_eq!(e.equipar_rechazado(0), rechazos::EQUIPO_EN_BATALLA);
    assert_eq!(e.fijado(), Fijado::default(), "ningún rechazo fija nada");
}

#[test]
fn la_tarifa_cuenta_el_equipo_propio_del_mercenario_y_no_lo_prestado() {
    let m = con_mundo!();
    let coste_de_prorrogar = |prestar: bool| {
        let mut e = E::nuevo(m, &[], &["montura_nisea"]);
        let cmd = e.cmd;
        mc::ok(&mut e.n, "admin", Comando::DarMonedas { heroe: cmd, cantidad: 100_000 });
        if prestar {
            assert!(e.equipar(0).aceptada());
        }
        let antes = e.n.heroe(cmd).unwrap().heroe.monedas;
        mc::ok(&mut e.n, "cmd", Comando::ProrrogarContrato { heroe: cmd, mercenario: e.bot, plazo: 1, pagar_con: Some(PagarCon::Monedas) });
        antes - e.n.heroe(cmd).unwrap().heroe.monedas
    };
    let (sin_prestar, prestada) = (coste_de_prorrogar(false), coste_de_prorrogar(true));
    assert!(sin_prestar > 0);
    assert_eq!(prestada, sin_prestar, "la montura de 21 de oro prestada no sube la tarifa: cuenta la suya, apartada");
}

// ───────────────────────────── 2. Tropas ─────────────────────────────

#[test]
fn el_comandante_elige_el_loadout_entre_las_escuadras_del_mercenario_y_lo_fija() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &[]);
    let (esc, ajena) = (e.escuadra_del_bot(), mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: e.cmd, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0]);
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: e.bot, escuadras: vec![ajena] }), rechazos::ESCUADRA_AJENA, "no se prestan escuadras");
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: e.bot, escuadras: vec![esc, esc] }), rechazos::ESCUADRA_REPETIDA);
    assert!(e.fijar_loadout(&[esc]).aceptada());
    let h = &e.n.heroe(e.bot).unwrap().heroe;
    let fijado = e.fijado().loadout.expect("fijado");
    let l = h.loadouts.iter().find(|l| l.id == fijado).expect("el loadout existe");
    assert_eq!((l.escuadras.clone(), l.activo, h.loadouts.iter().filter(|l| l.activo).count()), (vec![esc], true, 1), "es el activo");
    mc::sin_cambios(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: e.bot, escuadras: vec![esc] });
    // Reescribirlo conserva su id.
    assert!(e.fijar_loadout(&[]).aceptada());
    assert_eq!((e.fijado().loadout, e.n.heroe(e.bot).unwrap().heroe.loadouts.len()), (Some(fijado), 2));
}

#[test]
fn fijar_el_loadout_pide_lo_mismo_que_equipar_y_soltarlo_no_pide_sitio() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &[]);
    let (esc, bot) = (e.escuadra_del_bot(), e.bot);
    assert!(e.fijar_loadout(&[esc]).aceptada());
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Asentamiento(5));
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: bot, escuadras: vec![] }), rechazos::MERCENARIO_NO_JUNTOS);
    assert!(mc::dar(&mut e.n, "cmd", Comando::SoltarLoadoutDeMercenario { heroe: e.cmd, mercenario: bot }).aceptada());
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Mercenarios(0));
    e.retocar(m, |s| {
        let mr = s.reglas.economia.militar.clone();
        let mut esc = Escuadra::nueva(&mr, 9_999_998, bot, Tropa::MiliciaLanceros, 10, None, 0);
        esc.reserva_batalla = Some(1);
        s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.push(esc);
    });
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: bot, escuadras: vec![esc] }), rechazos::EQUIPO_EN_BATALLA);
}

#[test]
fn el_loadout_va_dentro_del_liderazgo_del_mercenario() {
    let m = con_mundo!();
    let mut e = E::con_reglas(m, &[], &[], |r| Arc::make_mut(&mut r.economia.militar).liderazgo.base = 1);
    let esc = e.escuadra_del_bot();
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::FijarLoadoutDeMercenario { heroe: e.cmd, mercenario: e.bot, escuadras: vec![esc] }), rechazos::LIDERAZGO_SUPERADO);
    assert_eq!(e.fijado(), Fijado::default());
}

// ───────────────────────────── 3. Bloqueo y suelta ─────────────────────────────

#[test]
fn lo_fijado_no_lo_cambia_el_mercenario_y_lo_demas_lo_sigue_eligiendo() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &["dagas_cobre", "montura_estepa"], &["casco_pesada_cobre", "torso_pesada_cobre"]);
    let esc = e.escuadra_del_bot();
    assert!(e.equipar(0).aceptada(), "casco prestado");
    assert!(e.equipar(1).aceptada(), "torso prestado");
    assert!(e.fijar_loadout(&[esc]).aceptada());
    let (bot, fijo) = (e.bot, e.fijado().loadout.unwrap());
    // Quitar o cambiar un hueco fijado, o sacarlo con un arma que no admite su peso.
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::DesequiparObjeto { heroe: bot, hueco: Hueco::Casco }), rechazos::MERCENARIO_FIJADO);
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::DesequiparObjeto { heroe: bot, hueco: Hueco::Torso }), rechazos::MERCENARIO_FIJADO);
    let casilla_de = |e: &E, o: &str| e.n.heroe(bot).unwrap().heroe.mochila.casillas.iter().find(|(_, c)| c.pieza.objeto == o).map(|(&n, _)| n).unwrap();
    let dagas = casilla_de(&e, "dagas_cobre");
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::EquiparObjeto { heroe: bot, casilla: dagas }), rechazos::MERCENARIO_FIJADO);
    // El loadout fijado: ni reescribirlo, ni borrarlo, ni activar otro.
    let guardar = |loadout, activo| Comando::GuardarLoadout { heroe: bot, loadout, nombre: "mio".into(), escuadras: vec![], activo };
    assert_eq!(mc::rechazo(&mut e.n, "admin", guardar(Some(fijo), None)), rechazos::MERCENARIO_FIJADO);
    assert_eq!(mc::rechazo(&mut e.n, "admin", guardar(None, Some(true))), rechazos::MERCENARIO_FIJADO);
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::BorrarLoadout { heroe: bot, loadout: fijo }), rechazos::MERCENARIO_FIJADO);
    // Lo que no fijó, lo elige como hoy: la montura y un loadout nuevo sin activar.
    let montura = casilla_de(&e, "montura_estepa");
    mc::ok(&mut e.n, "admin", Comando::EquiparObjeto { heroe: bot, casilla: montura });
    mc::ok(&mut e.n, "admin", Comando::DesequiparObjeto { heroe: bot, hueco: Hueco::Montura });
    mc::ok(&mut e.n, "admin", guardar(None, None));
    assert_eq!(e.lleva(bot, Hueco::Casco).as_deref(), Some("casco_pesada_cobre"), "lo prestado sigue puesto");
}

#[test]
fn soltar_devuelve_la_eleccion_al_mercenario_y_lo_prestado_al_comandante() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["casco_pesada_cobre", "torso_pesada_cobre"]);
    let esc = e.escuadra_del_bot();
    assert!(e.equipar(0).aceptada());
    assert!(e.equipar(1).aceptada());
    assert!(e.fijar_loadout(&[esc]).aceptada());
    let (bot, cmd) = (e.bot, e.cmd);
    // Soltar lo que no está fijado no cambia nada.
    mc::sin_cambios(&mut e.n, "cmd", Comando::SoltarEquipoDeMercenario { heroe: cmd, mercenario: bot, hueco: Hueco::Botas });
    // Un hueco con su pieza propia apartada: vuelve la suya, la prestada a la mochila del comandante, y el mercenario ya lo cambia.
    assert!(e.soltar(Hueco::Torso).aceptada());
    assert_eq!((e.lleva(bot, Hueco::Torso).as_deref(), e.mochila(cmd)), (Some("torso_media_inicio"), vec!["torso_pesada_cobre".to_owned()]));
    mc::ok(&mut e.n, "admin", Comando::DesequiparObjeto { heroe: bot, hueco: Hueco::Torso });
    // Uno vacío de antes: queda vacío.
    assert!(e.soltar(Hueco::Casco).aceptada());
    assert_eq!((e.lleva(bot, Hueco::Casco), e.mochila(cmd).len()), (None, 2));
    // El loadout: suelta y el mercenario lo borra.
    let fijo = e.fijado().loadout.unwrap();
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::BorrarLoadout { heroe: bot, loadout: fijo }), rechazos::MERCENARIO_FIJADO);
    assert!(mc::dar(&mut e.n, "cmd", Comando::SoltarLoadoutDeMercenario { heroe: cmd, mercenario: bot }).aceptada());
    mc::sin_cambios(&mut e.n, "cmd", Comando::SoltarLoadoutDeMercenario { heroe: cmd, mercenario: bot });
    mc::ok(&mut e.n, "admin", Comando::BorrarLoadout { heroe: bot, loadout: fijo });
    assert_eq!(e.fijado(), Fijado::default());
    assert!(e.n.estado().contratos.fijado.is_empty(), "sin nada fijado no queda entrada");
}

// ───────────────────────────── 4. Devolución ─────────────────────────────

/// Un mercenario con un casco (hueco vacío) y un torso (con el suyo apartado) prestados.
fn con_prestamo(m: &M) -> E {
    let mut e = E::nuevo(m, &[], &["casco_pesada_cobre", "torso_pesada_cobre"]);
    assert!(e.equipar(0).aceptada());
    assert!(e.equipar(1).aceptada());
    e
}

fn devuelto_a_la_mochila(e: &E) {
    assert_eq!((e.lleva(e.bot, Hueco::Casco), e.n.estado().contratos.fijado.is_empty()), (None, true));
    assert_eq!(e.lleva(e.bot, Hueco::Torso).as_deref(), Some("torso_media_inicio"), "se pone de nuevo el suyo");
    let mut mochila = e.mochila(e.cmd);
    mochila.sort();
    assert_eq!((mochila, e.consigna(e.cmd), e.mochila(e.bot)), (vec!["casco_pesada_cobre".to_owned(), "torso_pesada_cobre".to_owned()], vec![], vec![]));
}

#[test]
fn al_despedirlo_y_al_vencer_el_contrato_lo_prestado_vuelve_a_la_mochila_del_comandante() {
    let m = con_mundo!();
    let mut e = con_prestamo(m);
    let cmd = e.cmd;
    assert!(mc::dar(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: e.bot }).aceptada());
    assert!(mc::contrato(&e.n, e.bot).is_none());
    devuelto_a_la_mochila(&e);
    let mut e = con_prestamo(m);
    e.n.avanzar_hasta(e.n.ahora() + 73 * 60 * MS_POR_MINUTO);
    assert!(mc::contrato(&e.n, e.bot).is_none(), "venció el plazo de un día y acabó la retención");
    devuelto_a_la_mochila(&e);
}

#[test]
fn si_el_comandante_deja_de_ser_jugador_acaba_el_contrato_y_se_devuelve() {
    let m = con_mundo!();
    let mut e = con_prestamo(m);
    mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: e.cmd, controlador: Controlador::Bot });
    assert!(mc::contrato(&e.n, e.bot).is_none());
    devuelto_a_la_mochila(&e);
}

#[test]
fn con_la_mochila_llena_lo_prestado_va_a_la_consigna_y_se_recoge_cuando_hay_sitio() {
    let m = con_mundo!();
    let mut e = con_prestamo(m);
    let cmd = e.cmd;
    e.retocar(m, |s| s.militar.heroes.get_mut(&cmd).unwrap().heroe.mochila = Inventario::vacio(0));
    assert!(mc::dar(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: e.bot }).aceptada());
    assert_eq!((e.mochila(cmd), e.consigna(cmd)), (vec![], vec!["casco_pesada_cobre".to_owned(), "torso_pesada_cobre".to_owned()]), "nunca se pierde");
    assert_eq!(e.lleva(e.bot, Hueco::Torso).as_deref(), Some("torso_media_inicio"));
    let destinos: Vec<_> = mc::hechos(&e.n, "mercenarios.prestamo_devuelto").iter().map(|d| texto(d, "destino")).collect();
    assert_eq!(destinos, ["consigna", "consigna"]);
    // La ve en su héroe.
    let vista = su_heroe(&e.n, cmd).consigna;
    assert_eq!(vista.iter().map(|i| (i.item_definition_id.as_str(), i.casilla_inventario)).collect::<Vec<_>>(), [("casco_pesada_cobre", 0), ("torso_pesada_cobre", 1)]);
    // Sin sitio, no la recoge; con una casilla que no existe, tampoco.
    let recoger = |casilla| Comando::RecogerDeLaConsigna { heroe: cmd, casilla };
    assert_eq!(mc::rechazo(&mut e.n, "cmd", recoger(0)), rechazos::MOCHILA_LLENA);
    assert_eq!(mc::rechazo(&mut e.n, "cmd", recoger(5)), rechazos::CONSIGNA_SIN_PIEZA);
    assert_eq!(e.consigna(cmd).len(), 2);
    e.retocar(m, |s| s.militar.heroes.get_mut(&cmd).unwrap().heroe.mochila = Inventario::vacio(72));
    mc::ok(&mut e.n, "cmd", recoger(0));
    assert_eq!((e.mochila(cmd), e.consigna(cmd)), (vec!["casco_pesada_cobre".to_owned()], vec!["torso_pesada_cobre".to_owned()]));
    // Otro jugador no recoge la de otro.
    let otro = mc::heroe_en(&mut e.n, "otro", 0, Controlador::Humano);
    assert_eq!(mc::rechazo(&mut e.n, "otro", Comando::RecogerDeLaConsigna { heroe: cmd, casilla: 0 }), rechazos::NO_AUTORIZADO);
    assert_ne!(otro, cmd);
}

#[test]
fn el_cedido_que_vuelve_al_pool_devuelve_lo_prestado_y_deja_de_tener_nada_fijado() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let sitio = sitio_rico(&n, &m.0, 3, 1);
    let plaza = fundar(&mut n, "fundador", 1, sitio);
    mc::residir_en(&mut n, rey, plaza);
    let perm = mc::mercenario_ofrecido(&mut n, "perm", 0);
    assert!(mc::contratar(&mut n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza)).aceptada());
    let cmd = mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
    mc::ok(&mut n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: perm, a: cmd });
    mc::ok(&mut n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true });
    // Poner juntos al comandante y al cedido en una plaza exige un montaje largo: se parte de un casco y un arma prestados ya puestos.
    let (mut n, _dir) = mc::retocado(m, &n, |s| {
        let h = &mut s.militar.heroes.get_mut(&perm).unwrap().heroe;
        h.equipo.casco = Some(Pieza::del_catalogo("casco_pesada_cobre"));
        h.equipo.arma = Pieza::del_catalogo("dagas_cobre");
        s.contratos.fijado.insert(perm, Fijado { prestadas: [(Hueco::Casco, None), (Hueco::Arma, Some(Pieza::del_catalogo("espada_escudo_mediano_cobre")))].into(), loadout: None });
    });
    mc::ok(&mut n, "cmd", Comando::AcabarCesion { heroe: cmd, mercenario: perm });
    let c = mc::contrato(&n, perm).expect("sigue siendo un permanente de la Facción");
    assert_eq!(c.cedido_a, None);
    assert!(n.estado().contratos.fijado.is_empty());
    let h = &n.heroe(perm).unwrap().heroe;
    assert!(h.equipo.casco.is_none());
    assert_eq!(h.equipo.arma, Pieza::del_catalogo("espada_escudo_mediano_cobre"), "recupera su arma");
    let mochila: Vec<_> = n.heroe(cmd).unwrap().heroe.mochila.casillas.values().map(|c| c.pieza.objeto.clone()).collect();
    assert_eq!(mochila, ["casco_pesada_cobre", "dagas_cobre"], "primero la armadura y al final el arma");
}

// ───────────────────────────── 5. Lo que se ve y la foto ─────────────────────────────

#[test]
fn el_comandante_ve_lo_que_lleva_lo_fijado_y_el_mercenario_lo_que_tiene_fijado() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["casco_pesada_cobre", "torso_pesada_cobre"]);
    let esc = e.escuadra_del_bot();
    assert!(e.equipar(0).aceptada());
    assert!(e.equipar(1).aceptada());
    assert!(e.fijar_loadout(&[esc]).aceptada());
    let id = nucleo::proyeccion::ids::loadout(e.fijado().loadout.unwrap());
    let del_comandante = &su_heroe(&e.n, e.cmd).sequito[0];
    let eq = del_comandante.equipamiento.as_ref().expect("lo que lleva puesto");
    assert_eq!((eq.torso.as_ref().unwrap().item_definition_id.as_str(), eq.casco.as_ref().unwrap().item_definition_id.as_str()), ("torso_pesada_cobre", "casco_pesada_cobre"));
    let fijados = |c: &pb::Contrato| c.equipo_fijado.iter().map(|f| f.hueco.clone()).collect::<Vec<_>>();
    assert_eq!((fijados(del_comandante), del_comandante.loadout_fijado_id.clone()), (vec!["casco".to_owned(), "torso".to_owned()], Some(id.clone())));
    let del_mercenario = su_heroe(&e.n, e.bot).contrato.expect("su contrato");
    assert_eq!((fijados(&del_mercenario), del_mercenario.loadout_fijado_id, del_mercenario.equipamiento), (vec!["casco".to_owned(), "torso".to_owned()], Some(id), None));
    // Si el mercenario cambia lo que no tiene fijado, el comandante lo ve.
    let bot = e.bot;
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.mochila.meter(&s.reglas.economia.militar.objetos.clone(), Pieza::del_catalogo("montura_estepa"), 1).unwrap());
    let casilla = e.n.heroe(bot).unwrap().heroe.mochila.casillas.iter().find(|(_, c)| c.pieza.objeto == "montura_estepa").map(|(&n, _)| n).unwrap();
    mc::ok(&mut e.n, "admin", Comando::EquiparObjeto { heroe: bot, casilla });
    let eq = su_heroe(&e.n, e.cmd).sequito[0].equipamiento.clone().unwrap();
    assert_eq!(eq.montura.unwrap().item_definition_id, "montura_estepa");
}

#[test]
fn lo_fijado_sobrevive_a_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, &[], &["casco_pesada_cobre", "torso_pesada_cobre", "espada_escudo_mediano_cobre"]);
    assert!(e.equipar(0).aceptada());
    assert!(e.equipar(1).aceptada());
    let esc = e.escuadra_del_bot();
    assert!(e.fijar_loadout(&[esc]).aceptada());
    assert!(e.equipar(2).aceptada(), "un arma prestada, con la suya aparte");
    let cmd = e.cmd;
    e.retocar(m, |s| s.militar.heroes.get_mut(&cmd).unwrap().heroe.consigna.push(Pieza::del_catalogo("botas_media_cobre")));
    let antes = e.fijado();
    assert_eq!((antes.prestadas.len(), antes.prestadas[&Hueco::Arma].is_some()), (3, true));
    let (n, _dir) = mc::retocado(m, &e.n, |_| {});
    assert_eq!((n.estado().contratos.fijado.get(&e.bot).cloned(), n.estado().hash()), (Some(antes), e.n.estado().hash()));
    assert_eq!(n.heroe(cmd).unwrap().heroe.consigna, vec![Pieza::del_catalogo("botas_media_cobre")], "la consigna también");
}

use super::super::super::*;
use crate::{Ajustes, Arranque, Comando, Peticion, Reglas};
use ::mercenarios::Trabajo;
use militar::heroe::{experiencia_para_nivel, experiencia_para_subir, Controlador};
use mundo::{Mundo, OpcionesValidacion};
use objetos::datos::Hueco;
use objetos::Pieza;
use persistencia::{Config, Foto, Sincronia};
use rutas::Rutas;
use std::sync::Arc;

type M = (Arc<Mundo>, Arc<Rutas>);

const ORO: Mil = 500_000;

fn mundo() -> Option<M> {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
    let hash = mundo::hash_acordado(&raiz).expect("generador/mundo-acordado.json");
    let bin = std::fs::read(raiz.join(format!("salida/mundo/mundo-{hash}.bin"))).ok()?;
    let m = Mundo::cargar(&bin, &OpcionesValidacion::default()).expect("artefacto válido");
    let r = Arc::new(Rutas::desde_mundo(&m));
    Some((Arc::new(m), r))
}

fn arranque(m: &M, reglas: Reglas) -> Arranque {
    Arranque { reglas, ajustes: Ajustes::default(), semilla: 9, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn nucleo(m: &M) -> Nucleo {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let l = &mut Arc::make_mut(&mut reglas.economia.militar).liderazgo;
    l.base = l.tope;
    let c = Arc::make_mut(&mut reglas.economia.contratos);
    (c.aparicion.minimo, c.aparicion.por_humano) = (0, 1);
    c.leva_propia.clear();
    Nucleo::nuevo(arranque(m, reglas))
}

fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut Estado)) -> (Nucleo, tempfile::TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    persistencia::Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(arranque(m, reglas), dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

fn ok(n: &mut Nucleo, actor: &str, c: Comando) -> Vec<u64> {
    let p = Peticion::nueva(actor, &format!("o{}", n.version()), c);
    let t = n.ahora();
    let r = n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
    assert!(r.aceptada(), "{r:?}");
    r.creadas
}

fn heroe_en(n: &mut Nucleo, cuenta: &str) -> u64 {
    ok(n, cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() })[0]
}

fn hechos<'a>(n: &'a Nucleo, codigo: &'a str) -> impl Iterator<Item = &'a EventoNucleo> {
    let desde = (0..=n.version()).find(|&v| n.cambios_desde(v).is_some()).expect("el registro de cambios llega a la versión de ahora");
    assert!(n.version() - desde < Ajustes::default().retencion_cambios as u64, "el registro de cambios ya recortó versiones: se contaría de menos");
    n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(move |e| e.codigo == codigo)
}

fn contrato(n: &Nucleo, mercenario: u64) -> Option<::mercenarios::Contrato> {
    n.estado().contratos.contratos.get(&mercenario).cloned()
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

struct E {
    n: Nucleo,
    cmd: u64,
    bot: u64,
    _dir: tempfile::TempDir,
}

impl E {
    fn nuevo(m: &M, nivel: u32, era: u8, plazo: u8, retocar: impl FnOnce(&mut Estado, u64)) -> Self {
        let mut n = nucleo(m);
        let cmd = heroe_en(&mut n, "cmd");
        ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: cmd, recurso: asentamiento::Recurso::Oro, cantidad: ORO });
        let antes: Vec<u64> = n.estado().contratos.ofertas.keys().copied().collect();
        heroe_en(&mut n, "bot");
        let bot = n.estado().contratos.ofertas.keys().copied().find(|h| !antes.contains(h)).expect("al llegar un humano nace un mercenario");
        ok(&mut n, "cmd", Comando::ContratarMercenario { heroe: cmd, mercenario: bot, trabajo: Trabajo::ServicioPersonal, plazo: Some(plazo), residencia: None, pagar_con: None });
        n.avanzar_hasta(n.ahora());
        if n.estado().ejercito_de_heroe(bot).is_some() {
            ok(&mut n, "admin", Comando::EntrarEnCampamento { campamento: 0, heroe: bot });
        }
        let (n, _dir) = retocado(m, &n, |s| {
            let mr = s.reglas.economia.militar.clone();
            let h = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe;
            (h.nivel, h.experiencia) = (nivel, experiencia_para_nivel(&mr, nivel));
            s.tecnologia.era = era - 1;
            retocar(s, bot);
        });
        E { n, cmd, bot, _dir }
    }

    fn medio_nivel(&mut self) {
        let nivel = self.n.heroe(self.bot).unwrap().heroe.nivel;
        let ganada = experiencia_para_subir(&self.n.estado().reglas.economia.militar, nivel) / 2;
        let t = self.n.ahora();
        self.n.experiencia_de_heroe(t, self.bot, ganada);
        self.n.cerrar_version(t, true);
    }

    fn lleva(&self, hueco: Hueco) -> Option<Pieza> {
        self.n.heroe(self.bot).unwrap().heroe.equipo.pieza_en(hueco).cloned()
    }

    fn forjadas(&self) -> Vec<(Hueco, String)> {
        Hueco::TODOS.into_iter().filter_map(|h| self.lleva(h).filter(|p| p.forjada.is_some()).map(|p| (h, p.objeto))).collect()
    }

    fn cambios_de_equipo(&self) -> usize {
        hechos(&self.n, "heroe.equipo_cambiado").filter(|h| h.dato("heroe") == Some(self.bot as i64)).count()
    }
}

#[test]
fn al_subir_de_nivel_recibe_una_pieza_forjada_del_tier_de_su_nivel_para_su_peor_hueco() {
    let m = &con_mundo!();
    let mut e = E::nuevo(m, 9, 5, 7, |_, _| {});
    let antes = e.lleva(Hueco::Arma);
    e.medio_nivel();
    assert_eq!((e.forjadas(), e.cambios_de_equipo()), (vec![], 0), "medio nivel no sube");
    e.medio_nivel();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 10);
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())]);
    assert!(e.lleva(Hueco::Casco).unwrap().forjada.is_some_and(|f| f.id > 0));
    assert_eq!((e.lleva(Hueco::Arma), e.cambios_de_equipo()), (antes, 1));
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 11);
    assert_eq!(e.forjadas(), vec![(Hueco::Arma, "espada_escudo_mediano_cobre".to_owned()), (Hueco::Casco, "casco_media_cobre".to_owned())]);
    assert_eq!(e.cambios_de_equipo(), 2);
}

#[test]
fn con_el_nivel_por_debajo_del_diez_o_la_era_por_debajo_no_hay_nada_mejor_que_forjar() {
    let m = &con_mundo!();
    let mut e = E::nuevo(m, 1, 5, 7, |_, _| {});
    let antes = e.n.heroe(e.bot).unwrap().heroe.equipo.clone();
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 2);
    assert_eq!((e.n.heroe(e.bot).unwrap().heroe.equipo.clone(), e.cambios_de_equipo()), (antes, 0), "el tier I no se forja");
    let mut e = E::nuevo(m, 39, 1, 7, |_, _| {});
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "Era I");
    let mut e = E::nuevo(m, 39, 5, 7, |_, _| {});
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_bronce_laminado".to_owned())], "Era V");
}

#[test]
fn solo_se_la_pone_si_es_mejor_y_la_montura_mejora_sin_forjarse() {
    let m = &con_mundo!();
    let mut e = E::nuevo(m, 9, 5, 7, |s, bot| {
        let e = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        let p = Pieza::del_catalogo;
        (e.arma, e.casco, e.torso) = (p("espada_escudo_mediano_acero"), Some(p("casco_media_bronce_laminado")), Some(p("torso_media_bronce_laminado")));
        (e.guantes, e.pantalones, e.botas, e.montura) = (Some(p("guantes_media_bronce_laminado")), Some(p("pantalones_media_bronce_laminado")), Some(p("botas_media_bronce_laminado")), Some(p("montura_nisea")));
    });
    let antes = e.n.heroe(e.bot).unwrap().heroe.equipo.clone();
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!((e.n.heroe(e.bot).unwrap().heroe.equipo.clone(), e.cambios_de_equipo()), (antes, 0));
    let mut e = E::nuevo(m, 9, 5, 7, |s, bot| {
        let e = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        let p = Pieza::del_catalogo;
        (e.arma, e.casco, e.torso) = (p("espada_escudo_mediano_cobre"), Some(p("casco_media_cobre")), Some(p("torso_media_cobre")));
        (e.guantes, e.pantalones, e.botas) = (Some(p("guantes_media_cobre")), Some(p("pantalones_media_cobre")), Some(p("botas_media_cobre")));
    });
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!((e.lleva(Hueco::Montura), e.forjadas()), (Some(Pieza::del_catalogo("montura_estepa")), vec![]));
}

#[test]
fn al_completar_el_contrato_por_plazo_recibe_una_pieza_de_igual_modo_un_dia_que_siete_y_el_despido_no_cuenta() {
    let m = &con_mundo!();
    for plazo in [1, 7] {
        let mut e = E::nuevo(m, 10, 5, plazo, |_, _| {});
        let vence = contrato(&e.n, e.bot).unwrap().vence.unwrap();
        e.n.avanzar_hasta(vence - 1);
        assert_eq!(e.forjadas(), vec![], "aún no ha completado el contrato");
        e.n.avanzar_hasta(vence);
        assert_eq!(e.forjadas(), vec![], "retenido: aún no ha completado el contrato");
        let acaba = contrato(&e.n, e.bot).unwrap().retenido_hasta.expect("retenido");
        e.n.avanzar_hasta(acaba);
        assert!(contrato(&e.n, e.bot).is_none());
        assert_eq!(e.forjadas(), vec![], "la pieza espera a que quien manda elija");
        e.n.avanzar_hasta(acaba + 72 * 3_600_000);
        assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "una pieza, sean 1 o 7 días ({plazo})");
    }
    let mut e = E::nuevo(m, 10, 5, 7, |_, _| {});
    ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: e.cmd, mercenario: e.bot });
    assert!(contrato(&e.n, e.bot).is_none());
    assert_eq!((e.forjadas(), e.cambios_de_equipo()), (vec![], 0), "el despido no es completar");
}

#[test]
fn lo_prestado_no_cuenta_como_suyo_la_pieza_nueva_va_a_lo_apartado_y_vuelve_con_el_fin_del_prestamo() {
    let m = &con_mundo!();
    let mut e = E::nuevo(m, 9, 5, 7, |s, _| {
        let cat = s.reglas.economia.militar.objetos.clone();
        let cmd = *s.militar.heroes_de_cuenta("cmd").first().unwrap();
        s.militar.heroes.get_mut(&cmd).unwrap().heroe.mochila.meter(&cat, Pieza::del_catalogo("casco_media_recluta"), 1).unwrap();
    });
    ok(&mut e.n, "cmd", Comando::EquiparAMercenario { heroe: e.cmd, mercenario: e.bot, casilla: 1 });
    e.medio_nivel();
    e.medio_nivel();
    assert_eq!((e.lleva(Hueco::Casco).unwrap().objeto, e.forjadas()), ("casco_media_recluta".to_owned(), vec![]), "lo prestado sigue puesto");
    ok(&mut e.n, "cmd", Comando::SoltarEquipoDeMercenario { heroe: e.cmd, mercenario: e.bot, hueco: Hueco::Casco });
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "al soltar se pone la propia, la nueva");
    assert_eq!(e.n.heroe(e.cmd).unwrap().heroe.mochila.casillas.values().map(|c| c.pieza.objeto.as_str()).collect::<Vec<_>>(), ["vale_contrato_7d", "casco_media_recluta"]);
}

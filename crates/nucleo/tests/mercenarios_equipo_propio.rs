//! El equipo propio por trabajo (2026-12-03; Mercenarios_Por_Contrato §3.7): al subir de nivel y al completar un contrato, el mercenario recibe una pieza forjada para su peor hueco (tier: el menor entre
//! el que abre su nivel y el que abre la Era), solo si es mejor; la montura mejora sin forjarse; lo prestado por el comandante no cuenta como suyo. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::M;
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::{experiencia_para_nivel, Controlador};
use nucleo::{Comando, Nucleo};
use objetos::datos::Hueco;
use objetos::Pieza;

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

/// «cmd» (comandante) y «bot» (su mercenario personal a 1 día), los dos en el campamento 0, con el bot en el nivel `nivel` justo en su umbral, `medallas` medallas grandes del héroe en su
/// mochila y la Era de orden `era`.
struct E {
    n: Nucleo,
    cmd: u64,
    bot: u64,
    _dir: tempfile::TempDir,
}

impl E {
    fn nuevo(m: &M, nivel: u32, medallas: u32, era: u8, plazo: u8, retocar: impl FnOnce(&mut nucleo::Estado, u64)) -> Self {
        let mut n = mc::nucleo(m);
        let cmd = mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano);
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: cmd, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
        let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
        let r = mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(plazo), None);
        assert!(r.aceptada(), "{r:?}");
        let (n, _dir) = mc::retocado(m, &n, |s| {
            let (cat, mr) = (s.reglas.economia.militar.objetos.clone(), s.reglas.economia.militar.clone());
            let h = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe;
            (h.nivel, h.experiencia) = (nivel, experiencia_para_nivel(&mr, nivel));
            if medallas > 0 {
                h.mochila.meter(&cat, Pieza::del_catalogo("medalla_heroe_grande"), medallas).unwrap();
            }
            s.tecnologia.era = era - 1;
            retocar(s, bot);
        });
        E { n, cmd, bot, _dir }
    }

    /// Usa una medalla grande (la mitad de la experiencia que pide el nivel).
    fn medalla(&mut self) {
        mc::ok(&mut self.n, "admin", Comando::UsarObjeto { heroe: self.bot, casilla: 0, escuadra: None });
    }

    fn lleva(&self, hueco: Hueco) -> Option<Pieza> {
        self.n.heroe(self.bot).unwrap().heroe.equipo.pieza_en(hueco).cloned()
    }

    /// Las piezas forjadas que lleva, por hueco.
    fn forjadas(&self) -> Vec<(Hueco, String)> {
        Hueco::TODOS.into_iter().filter_map(|h| self.lleva(h).filter(|p| p.forjada.is_some()).map(|p| (h, p.objeto))).collect()
    }

    fn cambios_de_equipo(&self) -> usize {
        mc::hechos(&self.n, "heroe.equipo_cambiado").iter().filter(|h| h.dato("heroe") == Some(self.bot as i64)).count()
    }
}

#[test]
fn al_subir_de_nivel_recibe_una_pieza_forjada_del_tier_de_su_nivel_para_su_peor_hueco() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 9, 4, 5, 7, |_, _| {});
    let antes = e.lleva(Hueco::Arma);
    e.medalla();
    assert_eq!((e.forjadas(), e.cambios_de_equipo()), (vec![], 0), "media medalla no sube de nivel");
    e.medalla();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 10);
    // El casco vacío es el peor hueco; a nivel 10 el tier es el II (de los dos metales, el cobre) y su peso, el de su juego (medio).
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())]);
    assert!(e.lleva(Hueco::Casco).unwrap().forjada.is_some_and(|f| f.id > 0));
    assert_eq!((e.lleva(Hueco::Arma), e.cambios_de_equipo()), (antes, 1));
    // El siguiente nivel, el siguiente peor: los de tier I, el primero del orden (el arma, de su clase).
    e.medalla();
    e.medalla();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 11);
    assert_eq!(e.forjadas(), vec![(Hueco::Arma, "espada_escudo_mediano_cobre".to_owned()), (Hueco::Casco, "casco_media_cobre".to_owned())]);
    assert_eq!(e.cambios_de_equipo(), 2);
}

#[test]
fn con_el_nivel_por_debajo_del_diez_o_la_era_por_debajo_no_hay_nada_mejor_que_forjar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 1, 2, 5, 7, |_, _| {});
    let antes = e.n.heroe(e.bot).unwrap().heroe.equipo.clone();
    e.medalla();
    e.medalla();
    assert_eq!(e.n.heroe(e.bot).unwrap().heroe.nivel, 2);
    assert_eq!((e.n.heroe(e.bot).unwrap().heroe.equipo.clone(), e.cambios_de_equipo()), (antes, 0), "el tier I no se forja");
    // El tier lo topa la Era: nivel 40 en la Era I solo abre el II; en la V, el V.
    let mut e = E::nuevo(m, 39, 2, 1, 7, |_, _| {});
    e.medalla();
    e.medalla();
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "Era I");
    let mut e = E::nuevo(m, 39, 2, 5, 7, |_, _| {});
    e.medalla();
    e.medalla();
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_bronce_laminado".to_owned())], "Era V");
}

#[test]
fn solo_se_la_pone_si_es_mejor_y_la_montura_mejora_sin_forjarse() {
    let m = con_mundo!();
    // Todo de tier V (de catálogo): lo que toque a nivel 10 es peor y no cambia nada.
    let mut e = E::nuevo(m, 9, 2, 5, 7, |s, bot| {
        let e = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        let p = Pieza::del_catalogo;
        (e.arma, e.casco, e.torso) = (p("espada_escudo_mediano_acero"), Some(p("casco_media_bronce_laminado")), Some(p("torso_media_bronce_laminado")));
        (e.guantes, e.pantalones, e.botas, e.montura) = (Some(p("guantes_media_bronce_laminado")), Some(p("pantalones_media_bronce_laminado")), Some(p("botas_media_bronce_laminado")), Some(p("montura_nisea")));
    });
    let antes = e.n.heroe(e.bot).unwrap().heroe.equipo.clone();
    e.medalla();
    e.medalla();
    assert_eq!((e.n.heroe(e.bot).unwrap().heroe.equipo.clone(), e.cambios_de_equipo()), (antes, 0));
    // Todo de tier II salvo la montura de tiro: la montura es el peor hueco y pasa a la de catálogo del tier II, sin forjar.
    let mut e = E::nuevo(m, 9, 2, 5, 7, |s, bot| {
        let e = &mut s.militar.heroes.get_mut(&bot).unwrap().heroe.equipo;
        let p = Pieza::del_catalogo;
        (e.arma, e.casco, e.torso) = (p("espada_escudo_mediano_cobre"), Some(p("casco_media_cobre")), Some(p("torso_media_cobre")));
        (e.guantes, e.pantalones, e.botas) = (Some(p("guantes_media_cobre")), Some(p("pantalones_media_cobre")), Some(p("botas_media_cobre")));
    });
    e.medalla();
    e.medalla();
    assert_eq!((e.lleva(Hueco::Montura), e.forjadas()), (Some(Pieza::del_catalogo("montura_estepa")), vec![]));
}

#[test]
fn al_completar_el_contrato_por_plazo_recibe_una_pieza_de_igual_modo_un_dia_que_siete_y_el_despido_no_cuenta() {
    let m = con_mundo!();
    for plazo in [1, 7] {
        let mut e = E::nuevo(m, 10, 0, 5, plazo, |_, _| {});
        let vence = mc::contrato(&e.n, e.bot).unwrap().vence.unwrap();
        e.n.avanzar_hasta(vence - 1);
        assert_eq!(e.forjadas(), vec![], "aún no ha completado el contrato");
        e.n.avanzar_hasta(vence);
        assert_eq!(e.forjadas(), vec![], "retenido: aún no ha completado el contrato");
        let acaba = mc::contrato(&e.n, e.bot).unwrap().retenido_hasta.expect("retenido");
        e.n.avanzar_hasta(acaba);
        assert!(mc::contrato(&e.n, e.bot).is_none());
        // Quien manda tiene 72 h para elegir una de tres (`mercenarios_decide.rs`); sin elegir, se pone la del peor hueco.
        assert_eq!(e.forjadas(), vec![], "la pieza espera a que quien manda elija");
        e.n.avanzar_hasta(acaba + 72 * 3_600_000);
        assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "una pieza, sean 1 o 7 días ({plazo})");
    }
    let mut e = E::nuevo(m, 10, 0, 5, 7, |_, _| {});
    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: e.cmd, mercenario: e.bot });
    assert!(mc::contrato(&e.n, e.bot).is_none());
    assert_eq!((e.forjadas(), e.cambios_de_equipo()), (vec![], 0), "el despido no es completar");
}

#[test]
fn lo_prestado_no_cuenta_como_suyo_la_pieza_nueva_va_a_lo_apartado_y_vuelve_con_el_fin_del_prestamo() {
    let m = con_mundo!();
    // El comandante presta un casco de catálogo; el casco propio del bot (ninguno) es el peor hueco: la pieza forjada se aparta y el casco prestado sigue puesto.
    let mut e = E::nuevo(m, 9, 2, 5, 7, |s, _| {
        let cat = s.reglas.economia.militar.objetos.clone();
        let cmd = *s.militar.heroes_de_cuenta("cmd").first().unwrap();
        s.militar.heroes.get_mut(&cmd).unwrap().heroe.mochila.meter(&cat, Pieza::del_catalogo("casco_media_recluta"), 1).unwrap();
    });
    mc::ok(&mut e.n, "cmd", Comando::EquiparAMercenario { heroe: e.cmd, mercenario: e.bot, casilla: 1 });
    e.medalla();
    e.medalla();
    assert_eq!((e.lleva(Hueco::Casco).unwrap().objeto, e.forjadas()), ("casco_media_recluta".to_owned(), vec![]), "lo prestado sigue puesto");
    mc::ok(&mut e.n, "cmd", Comando::SoltarEquipoDeMercenario { heroe: e.cmd, mercenario: e.bot, hueco: Hueco::Casco });
    assert_eq!(e.forjadas(), vec![(Hueco::Casco, "casco_media_cobre".to_owned())], "al soltar se pone la propia, la nueva");
    assert_eq!(e.n.heroe(e.cmd).unwrap().heroe.mochila.casillas.values().map(|c| c.pieza.objeto.as_str()).collect::<Vec<_>>(), ["vale_contrato_7d", "casco_media_recluta"]);
}

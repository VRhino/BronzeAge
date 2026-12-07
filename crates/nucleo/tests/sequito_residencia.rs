//! El Séquito reside con su comandante (petición del playtest 2026-12-07 §2; Mercenarios_Por_Contrato §3.4): al firmar el contrato personal el mercenario pasa a residir donde reside su
//! comandante, sin enfriamiento; cada mudanza del comandante lo muda en el mismo instante; el cedido no se muda; al acabar el contrato vuelve a su campamento base; y residir en la plaza no lo
//! hace residente a efectos de cargos, guarnición ni nobleza. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use asentamiento::Cargo;
use base::{Punto, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::proyeccion::{ids, interior};
use nucleo::{rechazos, Comando, Nucleo, ObjetivoAtaque};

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

/// La Facción 1 con su Rey «rey» (a la puerta del campamento 0 con oro, residente del campamento 0), su plaza, y un ciudadano «cmd»; la Facción 2, con su plaza.
struct E {
    n: Nucleo,
    rey: u64,
    cmd: u64,
    plaza: u64,
    _dir: Option<tempfile::TempDir>,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        fundar(&mut n, "gus", 2, sb);
        let cmd = mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
        E { n, rey, cmd, plaza, _dir: None }
    }

    /// Un mercenario del tablón del campamento 0.
    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// `quien` contrata a `bot` para su Séquito.
    fn contratar(&mut self, quien: u64, bot: u64) {
        let r = mc::contratar(&mut self.n, quien, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(quien), Some(7), None);
        assert!(r.aceptada(), "{r:?}");
    }

    fn reside(&self, h: u64) -> Option<Residencia> {
        self.n.heroe(h).unwrap().heroe.residencia
    }

    fn cuenta(&self, h: u64) -> String {
        self.n.heroe(h).unwrap().cuenta.clone()
    }

    /// Quita el enfriamiento de residencia de `h`, que ningún comando quita (pasa por la foto, como un reinicio).
    fn sin_enfriamiento(&mut self, m: &M, h: u64) {
        let (n, dir) = mc::retocado(m, &self.n, |s| s.militar.heroes.get_mut(&h).unwrap().residencia_cambiada_en = None);
        (self.n, self._dir) = (n, Some(dir));
    }
}

fn camp(c: u32) -> Option<Residencia> {
    Some(Residencia::Campamento(c))
}

fn plaza_de(p: u64) -> Option<Residencia> {
    Some(Residencia::Asentamiento(p as u32))
}

// ───────────────────────────── La firma ─────────────────────────────

#[test]
fn al_firmar_reside_donde_su_comandante_sin_enfriamiento() {
    let m = con_mundo!();
    // Un comandante que reside en un campamento: el mercenario, en ese campamento (que no es el del tablón).
    let mut e = E::nuevo(m);
    let (cmd, bot) = (e.cmd, e.bot("bot-1"));
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: cmd, residencia: camp(1) });
    e.contratar(cmd, bot);
    assert_eq!(e.reside(bot), camp(1));
    assert_eq!(mc::contrato(&e.n, bot).unwrap().campamento_base, 0, "su campamento base sigue siendo el del tablón");

    // Un comandante que reside en una plaza: el mercenario, en la plaza.
    let (rey, plaza) = (e.rey, e.plaza);
    let otro = e.bot("bot-2");
    mc::residir_en(&mut e.n, rey, plaza);
    e.contratar(rey, otro);
    assert_eq!(e.reside(otro), plaza_de(plaza));
    assert_eq!(e.n.heroe(otro).unwrap().residencia_cambiada_en, None, "sin enfriamiento");
}

// ───────────────────────────── Las mudanzas del comandante ─────────────────────────────

#[test]
fn cada_mudanza_del_comandante_muda_a_su_sequito_en_el_mismo_instante() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, plaza) = (e.cmd, e.plaza);
    let bot = e.bot("bot-1");
    e.contratar(cmd, bot);
    assert_eq!(e.reside(bot), camp(0));
    let cuenta = e.cuenta(cmd);

    let ordenes = [
        ("cambiar_residencia", Comando::CambiarResidencia { heroe: cmd, asentamiento: plaza }, plaza_de(plaza)),
        ("residir_en_campamento", Comando::ResidirEnCampamento { heroe: cmd, campamento: 1 }, camp(1)),
        ("cambiar_residencia", Comando::CambiarResidencia { heroe: cmd, asentamiento: plaza }, plaza_de(plaza)),
        ("dejar_residencia", Comando::DejarResidencia { heroe: cmd }, None),
        ("fijar_residencia", Comando::FijarResidencia { heroe: cmd, residencia: plaza_de(plaza) }, plaza_de(plaza)),
    ];
    for (nombre, orden, esperada) in ordenes {
        e.sin_enfriamiento(m, cmd);
        let actor = if nombre == "fijar_residencia" { "admin" } else { cuenta.as_str() };
        mc::ok(&mut e.n, actor, orden);
        // `dejar_residencia` lo manda al campamento más cercano a la plaza: el que sea, los dos juntos.
        let donde = e.reside(cmd);
        assert!(esperada.is_none() && matches!(donde, Some(Residencia::Campamento(_))) || donde == esperada, "{nombre}: {donde:?}");
        assert_eq!(e.reside(bot), donde, "{nombre}: el Séquito reside donde su comandante");
    }
}

#[test]
fn la_plaza_conquistada_desaloja_al_comandante_y_a_su_sequito_juntos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    // Una segunda plaza de la Facción 1 donde ir tras perder la primera.
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let sitio = sitio_rico(&e.n, &m.0, 1, 1);
    let otra = fundar(&mut e.n, "fundador2", 1, sitio);
    mc::residir_en(&mut e.n, rey, plaza);
    let bot = e.bot("bot-1");
    e.contratar(rey, bot);
    assert_eq!(e.reside(bot), plaza_de(plaza));

    e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
    let pos = e.n.estado().asentamientos[&plaza].posicion;
    let t = e.n.ahora();
    let atacante = e.n.crear_ejercito(t, "otro", 2, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    for tropa in [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto] {
        let completa = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: completa });
    }
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    let convocatoria = e.n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max().expect("un asedio convoca");
    e.n.avanzar_hasta(convocatoria);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2, "la plaza cambió de dueño");

    let donde = e.reside(rey);
    assert_ne!(donde, plaza_de(plaza), "el comandante ya no reside en ella");
    assert_eq!(e.reside(bot), donde, "el Séquito, con él");
    assert_eq!(donde, plaza_de(otra), "en la plaza que le queda a su Facción");
}

// ───────────────────────────── El cedido y el fin del contrato ─────────────────────────────

#[test]
fn el_cedido_no_se_muda_con_su_comandante_y_al_acabar_el_contrato_vuelve_a_su_campamento_base() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, plaza) = (e.rey, e.cmd, e.plaza);
    mc::residir_en(&mut e.n, rey, plaza);
    // Un permanente del Rey, residente de la plaza, cedido al Séquito de `cmd`; y un personal de `cmd`.
    // Con Mando para dos plazas en el Séquito.
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        s.contratos.mando.insert(cmd, 2_000);
    });
    (e.n, e._dir) = (n, Some(dir));
    let (perm, personal) = (e.bot("bot-1"), e.bot("bot-2"));
    let r = mc::contratar(&mut e.n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    assert!(mc::dar(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: perm, a: cmd }).aceptada());
    assert!(mc::dar(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true }).aceptada());
    e.contratar(cmd, personal);
    assert_eq!(mc::contrato(&e.n, perm).unwrap().cedido_a, Some(cmd));
    assert_eq!((e.reside(perm), e.reside(personal)), (plaza_de(plaza), camp(0)));

    // `cmd` se muda a un campamento: el personal, con él; el cedido, no.
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: cmd, residencia: camp(1) });
    assert_eq!((e.reside(personal), e.reside(perm)), (camp(1), plaza_de(plaza)));

    // Al acabar el contrato, cada uno a su campamento base: el personal, que residía en el de su comandante, y el cedido, que no sale de la plaza de su contrato hasta que acaba.
    assert!(mc::dar(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: personal }).aceptada());
    assert_eq!(e.reside(personal), camp(0), "vuelve a su campamento base");
    assert!(mc::contrato(&e.n, personal).is_none());
    assert!(mc::dar(&mut e.n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario: perm }).aceptada());
    assert_eq!(e.reside(perm), camp(0), "el cedido, también a su campamento base");
}

// ───────────────────────────── Residir no es ser residente ─────────────────────────────

#[test]
fn residir_en_la_plaza_no_lo_hace_residente_para_cargos_guarnicion_ni_nobleza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    mc::residir_en(&mut e.n, rey, plaza);
    let bot = e.bot("bot-1");
    e.contratar(rey, bot);
    assert_eq!(e.reside(bot), plaza_de(plaza));

    // Cargos: ni el Gobernador se le designa, aunque resida (lo frena ya la marca `sequito`; la residencia no lo cambia).
    let gobernador = e.n.estado().asentamientos[&plaza].cargos.titular(Cargo::Gobernador);
    let codigo = mc::rechazo(&mut e.n, "rey", Comando::AsignarCargoLocal { heroe: rey, asentamiento: plaza, cargo: Cargo::Gobernador, designado: bot });
    assert_eq!(codigo, rechazos::MERCENARIO_MARCADO);
    assert_eq!(e.n.estado().asentamientos[&plaza].cargos.titular(Cargo::Gobernador), gobernador);

    // La plaza no lo cuenta entre sus casas compradas (ni entre los residentes de la nobleza), pero sí al Rey.
    let casas = interior::asentamiento(&e.n, plaza).unwrap().casas_compradas;
    assert!(casas.contains(&ids::heroe(rey)) && !casas.contains(&ids::heroe(bot)), "{casas:?}");

    // Guarnición: su escuadra de campamento marcada de guarnición no come ni defiende de oficio; la del Rey, sí.
    let lanceros = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 5 }).creadas[0];
    let del_rey = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: rey, tropa: Tropa::MiliciaLanceros, cantidad: 5 }).creadas[0];
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        for (h, id) in [(bot, lanceros), (rey, del_rey)] {
            let s = s.militar.heroes.get_mut(&h).unwrap().heroe.escuadra_mut(id).unwrap();
            (s.contenedor, s.en_guarnicion) = (Contenedor::Campamento, true);
        }
    });
    (e.n, e._dir) = (n, Some(dir));
    assert_eq!(e.n.soldados_de_guarnicion(plaza), 5, "y solo ella come");
}

// ───────────────────────────── Dentro de su residencia ─────────────────────────────

#[test]
fn entrar_con_el_comandante_en_su_residencia_es_entrar_en_la_del_mercenario_y_su_tropa_va_al_campamento() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    mc::residir_en(&mut e.n, rey, plaza);
    let bot = e.bot("bot-1");
    e.contratar(rey, bot);
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 5 });
    // Marchan juntos (el mercenario va «Contigo» en la columna del Rey) a la plaza y entran.
    let destino = e.n.estado().asentamientos[&plaza].posicion;
    let columna = e.n.estado().ejercito_de_heroe(rey).expect("va en su columna");
    mc::ok(&mut e.n, "rey", Comando::MarcharA { ejercito: columna, destino });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    mc::ok(&mut e.n, "rey", Comando::Guarnecer { asentamiento: plaza, heroe: rey });
    e.n.avanzar_hasta(e.n.ahora() + MS_POR_MINUTO);
    let donde = |e: &E, h: u64| e.n.heroe(h).unwrap().heroe.presencia.ubicacion;
    assert_eq!((donde(&e, rey), donde(&e, bot)), (Ubicacion::Asentamiento(plaza as u32), Ubicacion::Asentamiento(plaza as u32)));
    let propias: Vec<_> = e.n.heroe(bot).unwrap().heroe.escuadras.iter().filter(|s| s.cantidad > 0).map(|s| s.contenedor).collect();
    assert!(!propias.is_empty() && propias.iter().all(|c| *c == Contenedor::Campamento), "su tropa, en el campamento de su residencia: {propias:?}");
}

#[test]
fn la_reposicion_pagada_cuenta_tambien_su_tropa_de_campamento() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    mc::residir_en(&mut e.n, rey, plaza);
    let bot = e.bot("bot-1");
    e.contratar(rey, bot);
    // Marchan juntos a la plaza donde residen los dos y entran.
    let destino = e.n.estado().asentamientos[&plaza].posicion;
    let columna = e.n.estado().ejercito_de_heroe(rey).expect("va en su columna");
    mc::ok(&mut e.n, "rey", Comando::MarcharA { ejercito: columna, destino });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    mc::ok(&mut e.n, "rey", Comando::Guarnecer { asentamiento: plaza, heroe: rey });
    e.n.avanzar_hasta(e.n.ahora() + MS_POR_MINUTO);
    // Una escuadra suya con un solo soldado, en el campamento de la plaza; el Rey con monedas.
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 1 }).creadas[0];
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        s.militar.heroes.get_mut(&rey).unwrap().heroe.monedas = 1_000;
        s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadra_mut(escuadra).unwrap().contenedor = Contenedor::Campamento;
    });
    (e.n, e._dir) = (n, Some(dir));
    let monedas = e.n.heroe(rey).unwrap().heroe.monedas;
    let r = mc::dar(&mut e.n, "rey", Comando::ReponerMercenario { heroe: rey, mercenario: bot, escuadra: Some(escuadra) });
    assert!(r.aceptada(), "{r:?}");
    assert!(e.n.heroe(rey).unwrap().heroe.monedas < monedas, "se cobró");
    let completa = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    assert_eq!(e.n.heroe(bot).unwrap().heroe.escuadra(escuadra).unwrap().cantidad, completa);
}

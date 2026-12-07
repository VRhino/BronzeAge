//! Contratos de plaza o personales (Mercenarios_Por_Contrato §2, decisión del autor del 2026-12-03): un contrato es de una plaza o de un Séquito. Lo que firman el Rey o el Embajador cuelga de
//! la plaza donde residen (sin ella, `mercenarios.sin_plaza`); el cargo local firma por la suya; el permanente, por la plaza donde reside. Ordenan a un contrato de plaza los cargos de esa
//! plaza, el Rey y el Embajador; despiden y prorrogan solo esos. `mudar` lo cuelga de la plaza de destino y la plaza lo enseña en su vista. Que la plaza caiga lo cubre `mercenarios_fin`.
//! Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use asentamiento::Cargo;
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Ambito, Objetivo, TipoOrden, Trabajo};
use asentamiento::Recurso;
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::proyeccion::{ids, interior};
use nucleo::{rechazos, Comando, Nucleo};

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

/// La Facción 1 (humana) con su Rey «rey», que reside en su plaza y espera con 500 de oro en el carro de su columna a la puerta del campamento 0; su plaza, fundada por «fundador» (su
/// Gobernador de oficio), y una segunda plaza de la misma Facción, fundada por «fundador-2». Los mercenarios y los demás cargos los pone cada prueba.
struct E {
    n: Nucleo,
    rey: u64,
    fundador: u64,
    plaza: u64,
    otra: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        mc::ok(&mut n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
        let sitio = sitio_rico(&n, &m.0, 1, 1);
        let otra = fundar(&mut n, "fundador-2", 1, sitio);
        let fundador = n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey)).expect("el fundador es ciudadano");
        E { n, rey, fundador, plaza, otra }
    }

    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// Un ciudadano de la Facción 1 con 500 de oro en el carro a la puerta del campamento 0, sin cargo.
    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un residente de `plaza` con `cargo`, que le da el Rey (Gobernador) o el Gobernador de oficio de la primera plaza (los demás).
    fn con_cargo(&mut self, cuenta: &str, plaza: u64, cargo: Cargo) -> u64 {
        let h = self.ciudadano(cuenta);
        if cargo == Cargo::Gobernador {
            let rey = self.rey;
            mc::con_cargo(&mut self.n, "rey", rey, plaza, cargo, h);
        } else {
            let (fundador, gobernador) = if plaza == self.plaza { (self.fundador, "fundador") } else { panic!("solo los cargos de la primera plaza") };
            mc::con_cargo(&mut self.n, gobernador, fundador, plaza, cargo, h);
        }
        h
    }

    fn ambito(&self, mercenario: u64) -> Ambito {
        mc::contrato(&self.n, mercenario).expect("tiene contrato").ambito
    }

    fn defender(&mut self, firmante: u64, mercenario: u64, plaza: u64) -> nucleo::Respuesta {
        mc::contratar(&mut self.n, firmante, mercenario, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None)
    }

    fn codigo(&mut self, cuenta: &str, c: Comando) -> &'static str {
        mc::rechazo(&mut self.n, cuenta, c)
    }
}

/// Ir al campamento `c`.
fn ir_a(heroe: u64, mercenario: u64, m: &M, c: usize) -> Comando {
    Comando::OrdenarMercenario { heroe, mercenarios: vec![mercenario], tipo: TipoOrden::IrA, objetivo: Objetivo::Punto(comun::real::campamento(&m.0, c)) }
}

#[test]
fn el_rey_y_el_embajador_firman_por_la_plaza_donde_residen_y_sin_ella_se_rechaza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, otra) = (e.rey, e.plaza, e.otra);
    let (a, b, c, d) = (e.bot("bot-a"), e.bot("bot-b"), e.bot("bot-c"), e.bot("bot-d"));
    let embajador = e.ciudadano("emb");
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: embajador });

    // El Rey reside en la primera plaza: el contrato es de ella.
    assert!(e.defender(rey, a, plaza).aceptada());
    assert_eq!(e.ambito(a), Ambito::Plaza(plaza));
    // Si se muda a la otra, lo que firma ya cuelga de la otra, aunque el objetivo sea la primera.
    mc::residir_en(&mut e.n, rey, otra);
    assert!(e.defender(rey, b, plaza).aceptada());
    assert_eq!(e.ambito(b), Ambito::Plaza(otra));
    // Sin plaza donde residir (en un campamento), ni el Rey ni el Embajador firman.
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: rey, residencia: Some(Residencia::Campamento(0)) });
    assert_eq!(mc::contratar_rechazado(&mut e.n, rey, c, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None), rechazos::MERCENARIOS_SIN_PLAZA);
    assert_eq!(mc::contratar_rechazado(&mut e.n, embajador, c, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None), rechazos::MERCENARIOS_SIN_PLAZA);
    // El Embajador, residiendo en una plaza de su Facción, firma por ella.
    mc::residir_en(&mut e.n, embajador, plaza);
    assert!(e.defender(embajador, c, otra).aceptada());
    assert_eq!(e.ambito(c), Ambito::Plaza(plaza));
    // Un cargo local firma por la suya, resida donde resida.
    let general = e.con_cargo("gen", plaza, Cargo::General);
    assert!(e.defender(general, d, plaza).aceptada());
    assert_eq!(e.ambito(d), Ambito::Plaza(plaza));
}

#[test]
fn el_permanente_cuelga_de_la_plaza_donde_reside_y_mudarlo_lo_cuelga_de_la_de_destino() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, otra) = (e.rey, e.plaza, e.otra);
    let bot = e.bot("bot-a");
    let r = mc::contratar(&mut e.n, rey, bot, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.ambito(bot), Ambito::Plaza(plaza));
    let en = |e: &E, p: u64| interior::asentamiento(&e.n, p).expect("la plaza existe").contratos.iter().map(|c| c.mercenario_id.clone()).collect::<Vec<_>>();
    assert_eq!((en(&e, plaza), en(&e, otra)), (vec![ids::heroe(bot)], vec![]), "la plaza enseña sus contratos");

    mc::ok(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza: otra });
    assert_eq!(e.ambito(bot), Ambito::Plaza(otra));
    assert_eq!(e.n.heroe(bot).unwrap().heroe.residencia, Some(Residencia::Asentamiento(otra as u32)));
    assert_eq!((en(&e, plaza), en(&e, otra)), (vec![], vec![ids::heroe(bot)]), "y al mudarlo lo enseña la de destino");
}

#[test]
fn ordenan_a_un_contrato_de_plaza_sus_cargos_el_rey_y_el_embajador_y_despiden_y_prorrogan_solo_esos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, otra) = (e.rey, e.plaza, e.otra);
    let general = e.con_cargo("gen", plaza, Cargo::General);
    let gob_de_otra = e.con_cargo("gob-otra", otra, Cargo::Gobernador);
    let sin_cargo = e.ciudadano("ana");
    let embajador = e.ciudadano("emb");
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: embajador });
    let bot = e.bot("bot-a");
    // Lo firma el Rey, que reside en la primera plaza: el contrato es de ella.
    assert!(e.defender(rey, bot, plaza).aceptada());
    let prorrogar = |heroe| Comando::ProrrogarContrato { heroe, mercenario: bot, plazo: 1, pagar_con: None };
    let despedir = |heroe| Comando::DespedirMercenario { heroe, mercenario: bot };

    // Quien no es de su plaza (ni Rey ni Embajador ni cargo suyo) no ordena, ni despide ni prorroga.
    for (cuenta, quien) in [("gob-otra", gob_de_otra), ("ana", sin_cargo)] {
        assert_eq!(e.codigo(cuenta, ir_a(quien, bot, m, 0)), rechazos::MERCENARIO_SIN_ALCANCE, "ordenar");
        assert_eq!(e.codigo(cuenta, prorrogar(quien)), rechazos::MERCENARIO_SIN_ALCANCE, "prorrogar");
        assert_eq!(e.codigo(cuenta, despedir(quien)), rechazos::MERCENARIO_SIN_ALCANCE, "despedir");
    }
    // Su General y el Embajador (aunque reside fuera de ella) ordenan; el General prorroga y el Embajador despide.
    mc::ok(&mut e.n, "gen", ir_a(general, bot, m, 0));
    mc::ok(&mut e.n, "emb", ir_a(embajador, bot, m, 1));
    mc::ok(&mut e.n, "gen", Comando::ProrrogarContrato { heroe: general, mercenario: bot, plazo: 1, pagar_con: None });
    mc::ok(&mut e.n, "emb", despedir(embajador));
    assert!(mc::contrato(&e.n, bot).is_none(), "despedido");
}

/// Playtest del 2026-12-07: el permanente que va en un ejército y entra donde reside no se queda su parte del carro común (no tiene almacén ni carro propio donde dejarla): va al almacén
/// de la plaza de su contrato.
#[test]
fn al_desarmar_la_parte_del_carro_del_permanente_va_al_almacen_de_su_plaza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let bot = e.bot("bot-a");
    let r = mc::contratar(&mut e.n, rey, bot, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    let dentro = Ubicacion::Asentamiento(plaza as u32);
    mc::ok(&mut e.n, "rey", Comando::EntrarEnCampamento { campamento: 0, heroe: rey });
    mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: rey, ubicacion: dentro });
    let esc = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: rey, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    mc::ok(&mut e.n, "rey", Comando::MovilizarEjercito { asentamiento: plaza, heroe: rey, escuadras: vec![esc], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    let ej = e.n.estado().ejercito_de_heroe(rey).expect("su columna");
    // ColocarHeroe no mueve su posición en el mapa: la columna sale donde estaba; la lleva a la puerta.
    let destino = e.n.estado().asentamientos[&plaza].posicion;
    mc::ok(&mut e.n, "rey", Comando::MarcharA { ejercito: ej, destino });
    let llegada = e.n.ejercito(ej).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: dentro });
    let suya = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::UnirseAEjercito { asentamiento: plaza, heroe: bot, ejercito: ej, escuadras: vec![suya], carga: vec![] });
    mc::ok(&mut e.n, "admin", Comando::DarSuministro { ejercito: ej, recurso: Recurso::Cobre, cantidad: 600_000 });
    let cobre = |n: &Nucleo| n.estado().asentamientos[&plaza].economia.almacen.cantidad(Recurso::Cobre);
    let antes = cobre(&e.n);
    let llevaba = e.n.ejercito(ej).unwrap().columna.carga[&Recurso::Cobre];
    mc::ok(&mut e.n, "rey", Comando::Guarnecer { asentamiento: plaza, heroe: rey });
    assert_eq!(e.n.heroe(bot).unwrap().heroe.presencia.ubicacion, dentro, "entró en su residencia");
    let hn = e.n.heroe(bot).unwrap();
    let suyo: i64 = hn.carro.values().sum::<i64>() + hn.columna.map_or(0, |c| e.n.ejercito(c).unwrap().columna.carga.values().sum());
    assert_eq!(suyo, 0, "el permanente no se queda nada");
    let hr = e.n.heroe(rey).unwrap();
    let del_rey = hr.carro.get(&Recurso::Cobre).copied().unwrap_or(0) + hr.columna.map_or(0, |c| e.n.ejercito(c).unwrap().columna.carga.get(&Recurso::Cobre).copied().unwrap_or(0));
    let al_almacen = cobre(&e.n) - antes;
    assert!(al_almacen > 0 && al_almacen + del_rey == llevaba, "su parte, al almacén de su plaza, sin perder nada: {al_almacen} + {del_rey}");
}

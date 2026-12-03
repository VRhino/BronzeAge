//! Los premios de tropa del mercenario (Mercenarios_Por_Contrato §8.3, diseño «mercenarios al motor» §6): uno por cada rango y uno por cada grado nuevo de medalla, acumulables; los gasta solo quien manda al
//! mercenario (su comandante, o quien firmó su contrato de plaza) con `elegir_premio_de_tropa`, entre las tropas que se entrenan hoy en su plaza y hasta el escalón del rango; sin contrato se acumulan.
//! Ningún comando da todavía renombre: el rango se pone con `mc::retocado`, que pasa el estado por la foto. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se
//! omiten si no está.

mod comun;

use asentamiento::Cargo;
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::{Medalla, Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{ids, interior};
use nucleo::{rechazos, Clase, Comando, Nucleo};
use tempfile::TempDir;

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

/// Las escuadras del héroe como `(tropa, soldados)`, en orden de creación.
fn escuadras(n: &Nucleo, heroe: u64) -> Vec<(Tropa, i64)> {
    n.heroe(heroe).unwrap().heroe.escuadras.iter().map(|e| (e.tropa, e.cantidad)).collect()
}

/// Los soldados de una escuadra completa de `tropa`.
fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

fn premios(n: &Nucleo, mercenario: u64) -> u8 {
    n.estado().contratos.fichas[&mercenario].premios
}

/// La Facción 1 (humana) con su Rey «rey», que reside en su plaza y espera con 500 de oro en el carro de su columna a la puerta del campamento 0; su plaza, fundada por «fundador» (su Gobernador de
/// oficio). Los comandantes y los mercenarios los pone cada prueba.
struct E {
    n: Nucleo,
    rey: u64,
    fundador: u64,
    plaza: u64,
    /// Los directorios de las fotos de [`E::con_rango`], que han de vivir lo que viva la prueba.
    _dirs: Vec<TempDir>,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::con(m, |_| {})
    }

    /// Con las reglas que `ajustar` cambie.
    fn con(m: &M, ajustar: impl FnOnce(&mut nucleo::Reglas)) -> Self {
        let mut n = mc::nucleo_con(m, ajustar);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let fundador = n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey)).expect("el fundador es ciudadano");
        E { n, rey, fundador, plaza, _dirs: vec![] }
    }

    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// Un ciudadano de la Facción 1 con 500 de oro en el carro a la puerta del campamento 0, sin cargo.
    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un comandante con un mercenario de Séquito a un día, que ya reside en la plaza: (comandante, mercenario).
    fn con_sequito(&mut self, cuenta: &str) -> (u64, u64) {
        let (cmd, bot) = (self.ciudadano(cuenta), self.bot(&format!("bot-{cuenta}")));
        let r = mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None);
        assert!(r.aceptada(), "{r:?}");
        let plaza = self.plaza;
        mc::residir_en(&mut self.n, cmd, plaza);
        (cmd, bot)
    }

    /// Sube a `mercenario` hasta el rango `rango` ganando justo el renombre que pide: un premio por cada rango desde el 2.
    fn con_rango(&mut self, m: &M, mercenario: u64, rango: u8) {
        let (n, dir) = mc::retocado(m, &self.n, |e| {
            let d = e.reglas.economia.contratos.clone();
            e.contratos.fichas.get_mut(&mercenario).unwrap().sumar_renombre(&d, d.rangos[usize::from(rango) - 1].renombre);
        });
        self.n = n;
        self._dirs.push(dir);
    }

    fn elegir(&mut self, cuenta: &str, heroe: u64, mercenario: u64, tropa: Tropa) -> nucleo::Respuesta {
        mc::dar(&mut self.n, cuenta, Comando::ElegirPremioDeTropa { heroe, mercenario, tropa })
    }

    fn rechazo(&mut self, cuenta: &str, heroe: u64, mercenario: u64, tropa: Tropa) -> &'static str {
        mc::rechazo(&mut self.n, cuenta, Comando::ElegirPremioDeTropa { heroe, mercenario, tropa })
    }
}

fn heroe_de(n: &Nucleo, espectador: Espectador, id: u64) -> pb::Heroe {
    match propios::proyectar(n, espectador, Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

// ───────────────────────────── Cuántos premios gana ─────────────────────────────

#[test]
fn un_premio_por_rango_y_otro_por_cada_grado_nuevo_de_medalla_y_se_acumulan_en_la_ficha() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 3);
    assert_eq!(premios(&e.n, bot), 2, "los rangos 2 y 3");
    let d = e.n.estado().reglas.economia.contratos.clone();
    let [bronce, plata, _] = d.umbrales(Medalla::Muralla);
    let (n, _dir) = mc::retocado(m, &e.n, |s| {
        let f = s.contratos.fichas.get_mut(&bot).unwrap();
        assert_eq!(f.contar(&d, Medalla::Muralla, bronce), Some(1));
        assert_eq!(f.contar(&d, Medalla::Muralla, plata - bronce), Some(2));
        assert_eq!(f.contar(&d, Medalla::Leal, 1), None, "sin cruzar un umbral no hay grado ni premio");
    });
    assert_eq!(premios(&n, bot), 4, "dos de rango y dos grados de medalla, acumulados");
    // Lo ve quien manda en su Séquito, con la cuenta de la ficha del propio mercenario.
    let sequito = heroe_de(&n, Espectador::Heroe(Some(cmd)), cmd).sequito;
    assert_eq!(sequito[0].premios, 4);
    assert_eq!(heroe_de(&n, Espectador::Heroe(Some(bot)), bot).ficha_mercenario.unwrap().premios, 4);
}

// ───────────────────────────── El contrato personal ─────────────────────────────

#[test]
fn el_comandante_gasta_un_premio_en_una_tropa_de_su_plaza_y_el_mercenario_recibe_una_escuadra_completa_y_suya() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    assert_eq!(premios(&e.n, bot), 1);

    let r = e.elegir("cmd", cmd, bot, Tropa::MiliciaLanceros);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros))]);
    let s = &e.n.heroe(bot).unwrap().heroe.escuadras[0];
    assert_eq!(r.creadas, vec![s.id], "la orden devuelve la escuadra nueva");
    assert_eq!(s.prestada, None, "es suya");
    assert_eq!(premios(&e.n, bot), 0);
    let hecho = &mc::hechos(&e.n, "mercenarios.premio_reclamado")[0];
    assert_eq!((hecho.dato("heroe"), hecho.dato("manda"), hecho.dato("plaza"), hecho.dato("nueva")), (Some(bot as i64), Some(cmd as i64), Some(e.plaza as i64), Some(1)));
    assert_eq!((hecho.heroes.clone(), hecho.facciones.clone()), (vec![cmd.min(bot), cmd.max(bot)], vec![]), "lo oyen el mercenario y quien manda");
    // Ya no le quedan.
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_PREMIO);
}

#[test]
fn con_la_escuadra_ya_en_su_poder_el_premio_se_la_completa_y_con_ella_completa_no_se_gasta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
    e.con_rango(m, bot, 3);
    let id = e.n.heroe(bot).unwrap().heroe.escuadras[0].id;

    let r = e.elegir("cmd", cmd, bot, Tropa::MiliciaLanceros);
    assert!(r.aceptada() && r.creadas.is_empty(), "{r:?}");
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros))]);
    assert_eq!((e.n.heroe(bot).unwrap().heroe.escuadras[0].id, premios(&e.n, bot)), (id, 1));
    assert_eq!(mc::hechos(&e.n, "mercenarios.premio_reclamado")[0].dato("nueva"), Some(0));
    // Una completa no gana nada con el premio: se rechaza y el premio queda.
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::MERCENARIOS_AL_TOPE);
    assert_eq!(premios(&e.n, bot), 1);
}

#[test]
fn una_escuadra_en_batalla_no_recibe_el_premio_y_este_no_se_gasta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
    e.con_rango(m, bot, 2);
    let (n, _dir) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras[0].reserva_batalla = Some(1));
    e.n = n;
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::ESCUADRA_EN_BATALLA);
    assert_eq!(premios(&e.n, bot), 1);
}

#[test]
fn solo_se_eligen_tropas_que_se_entrenan_hoy_en_la_plaza_de_quien_manda_y_hasta_el_escalon_del_rango() {
    let m = con_mundo!();
    // El rango 2 llega al escalón 1: los lanceros de milicia (escalón 2) quedan por encima aunque la plaza los entrene.
    let mut e = E::con(m, |r| std::sync::Arc::make_mut(&mut r.economia.contratos).rangos[1].escalon = 1);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    // Una tropa de otro edificio que la plaza recién fundada no tiene, y otra del suyo por encima del rango.
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::LancerosMimbre), rechazos::MERCENARIO_FUERA_DE_LICENCIA);
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::MERCENARIO_FUERA_DE_LICENCIA);
    assert_eq!(premios(&e.n, bot), 1);
    // La vista de quien manda dice cuáles puede elegir.
    let elegibles = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tropas_de_premio.clone();
    assert!(elegibles.contains(&Tropa::Granjeros.nombre().to_owned()) && !elegibles.contains(&Tropa::MiliciaLanceros.nombre().to_owned()), "{elegibles:?}");
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
}

#[test]
fn sin_plaza_donde_resida_quien_manda_no_se_gasta_y_el_premio_espera() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: cmd, residencia: Some(Residencia::Campamento(0)) });
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIOS_SIN_PLAZA);
    assert_eq!(premios(&e.n, bot), 1);
    assert!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tropas_de_premio.is_empty());
    // Al volver a residir en una plaza, se gasta.
    let plaza = e.plaza;
    mc::residir_en(&mut e.n, cmd, plaza);
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
}

#[test]
fn el_mercenario_ni_otro_ciudadano_gastan_el_premio_y_sin_contrato_se_acumulan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    let otro = e.ciudadano("otro");
    e.con_rango(m, bot, 2);
    // El propio mercenario, con su cuenta, no manda.
    assert_eq!(e.rechazo("bot-cmd", bot, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    // Ni un ciudadano que no es su comandante; ni el comandante con la cuenta de otro.
    assert_eq!(e.rechazo("otro", otro, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.rechazo("otro", cmd, bot, Tropa::Granjeros), rechazos::NO_AUTORIZADO);
    assert_eq!(premios(&e.n, bot), 1);

    // Acaba el contrato (despido): sin contrato no se gasta, y el premio sigue ahí.
    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
    assert!(mc::contrato(&e.n, bot).is_none());
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(e.rechazo("bot-cmd", bot, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(premios(&e.n, bot), 1);
}

// ───────────────────────────── El contrato de plaza ─────────────────────────────

#[test]
fn en_un_contrato_de_plaza_el_premio_lo_gasta_quien_firmo_y_se_entrena_en_la_plaza_del_contrato() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza) = (e.rey, e.fundador, e.plaza);
    let (a, b) = (e.bot("bot-a"), e.bot("bot-b"));
    // El Gobernador de la plaza firma el de `a`, y el Rey el de `b`.
    let gobernador = e.ciudadano("gob");
    mc::con_cargo(&mut e.n, "rey", rey, plaza, Cargo::Gobernador, gobernador);
    assert!(mc::contratar(&mut e.n, gobernador, a, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    assert!(mc::contratar(&mut e.n, rey, b, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    e.con_rango(m, a, 2);
    e.con_rango(m, b, 2);

    // El Rey y el cargo del fundador gestionan el contrato de `a` (despiden, prorrogan) pero no lo firmaron: no gastan su premio. Tampoco el mercenario.
    assert_eq!(e.rechazo("rey", rey, a, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.rechazo("fundador", fundador, a, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.rechazo("bot-a", a, a, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(premios(&e.n, a), 1);
    // Quien firmó, sí; y el premio se entrena en la plaza del contrato.
    let vista = interior::asentamiento(&e.n, plaza).expect("la plaza existe").contratos;
    let de_a = vista.iter().find(|c| c.mercenario_id == ids::heroe(a)).expect("la plaza lo enseña");
    assert_eq!(de_a.premios, 1);
    assert!(de_a.tropas_de_premio.contains(&Tropa::Granjeros.nombre().to_owned()), "{:?}", de_a.tropas_de_premio);
    assert!(e.elegir("gob", gobernador, a, Tropa::Granjeros).aceptada());
    assert_eq!(escuadras(&e.n, a), vec![(Tropa::Granjeros, completa(Tropa::Granjeros))]);
    assert_eq!(premios(&e.n, a), 0);
    // Y el Rey, el de `b`, que firmó él.
    assert!(e.elegir("rey", rey, b, Tropa::Mineros).aceptada());
    assert_eq!(escuadras(&e.n, b), vec![(Tropa::Mineros, completa(Tropa::Mineros))]);
    let hecho = &mc::hechos(&e.n, "mercenarios.premio_reclamado")[1];
    assert_eq!((hecho.dato("manda"), hecho.dato("plaza")), (Some(rey as i64), Some(plaza as i64)));
}

#[test]
fn el_cedido_lo_gasta_su_comandante_en_la_plaza_donde_reside() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let cmd = e.ciudadano("cmd");
    let bot = e.bot("bot-p");
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    assert!(mc::contratar(&mut e.n, rey, bot, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza)).aceptada());
    mc::ok(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: bot, a: cmd });
    mc::ok(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: bot, acepta: true });
    e.con_rango(m, bot, 2);
    mc::residir_en(&mut e.n, cmd, plaza);

    // Lo firmó el Rey, pero lo manda el comandante a quien se cedió.
    assert_eq!(e.rechazo("rey", rey, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::Granjeros, completa(Tropa::Granjeros))]);
}

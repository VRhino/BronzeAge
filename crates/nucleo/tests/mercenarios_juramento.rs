//! Juramentar un contrato personal (Mercenarios_Por_Contrato §3.5, diseño «mercenarios al motor» §6): lealtad 100 y la tarifa de 30 días pagada una vez; desde entonces el contrato no vence nunca (sin
//! plazo, avisos, renovación ni retención) y solo acaba por despido. Un cedido no se juramenta. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::lealtad::Lealtad;
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::Controlador;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::{rechazos, Clase, Comando, Nucleo, PagarCon};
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

const HORA: Instante = 60 * MS_POR_MINUTO;
const DIA: Instante = 24 * HORA;

/// La Facción 1 con su Rey y su plaza, y un comandante «cmd» con 100 000 monedas y un Séquito de un día con un bot, de lealtad 100.
struct E {
    n: Nucleo,
    rey: u64,
    cmd: u64,
    bot: u64,
    _dirs: Vec<TempDir>,
}

impl E {
    fn nuevo(m: &M, lealtad: u8) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let cmd = mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
        let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
        assert!(mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None).aceptada());
        let mut e = E { n, rey, cmd, bot, _dirs: vec![] };
        e.retocar(m, |s, cmd, bot| {
            s.militar.heroes.get_mut(&cmd).unwrap().heroe.monedas = 100_000;
            s.contratos.lealtad.insert((cmd, bot), Lealtad { valor: lealtad, ..Lealtad::default() });
        });
        e
    }

    fn retocar(&mut self, m: &M, f: impl FnOnce(&mut nucleo::Estado, u64, u64)) {
        let (cmd, bot) = (self.cmd, self.bot);
        let (n, dir) = mc::retocado(m, &self.n, |s| f(s, cmd, bot));
        self.n = n;
        self._dirs.push(dir);
    }

    fn monedas(&self) -> i64 {
        self.n.heroe(self.cmd).unwrap().heroe.monedas
    }

    fn juramentar(&mut self) -> nucleo::Respuesta {
        mc::dar(&mut self.n, "cmd", Comando::Juramentar { heroe: self.cmd, mercenario: self.bot, pagar_con: Some(PagarCon::Monedas) })
    }

    fn contrato(&self) -> Option<mercenarios::Contrato> {
        mc::contrato(&self.n, self.bot)
    }
}

fn heroe_de(n: &Nucleo, espectador: Espectador, id: u64) -> pb::Heroe {
    match propios::proyectar(n, espectador, Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn exige_lealtad_al_tope_y_paga_una_vez_la_tarifa_de_30_dias() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 99);
    let cmd = e.cmd;
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: e.bot, pagar_con: None }), rechazos::MERCENARIO_SIN_LEALTAD);
    assert!(!e.contrato().unwrap().juramentado);

    // Con lealtad 100: lo que cobra es la tarifa de 30 días con el descuento de la lealtad, más que una prórroga de 7 días y no más de lo que sube el porcentaje (200 % frente a 70 %).
    let mut e = E::nuevo(m, 100);
    let antes = e.monedas();
    mc::ok(&mut e.n, "cmd", Comando::ProrrogarContrato { heroe: e.cmd, mercenario: e.bot, plazo: 7, pagar_con: Some(PagarCon::Monedas) });
    let siete = antes - e.monedas();
    let antes = e.monedas();
    assert!(e.juramentar().aceptada());
    let treinta = antes - e.monedas();
    let por_oro = i64::from(e.n.estado().reglas.economia.contratos.monedas_por_oro);
    assert!(treinta >= 2 * siete && treinta <= 3 * siete + 2 * por_oro, "30 días ({treinta}) frente a 7 días ({siete})");

    let c = e.contrato().unwrap();
    assert!(c.juramentado && c.vence.is_none() && c.retenido_hasta.is_none());
    let hecho = &mc::hechos(&e.n, "mercenarios.juramentado")[0];
    assert_eq!((hecho.dato("mercenario"), hecho.dato("comandante"), hecho.dato("monedas")), (Some(e.bot as i64), Some(e.cmd as i64), Some(treinta)));
    assert!(hecho.heroes.contains(&e.bot) && hecho.heroes.contains(&e.cmd) && hecho.facciones.is_empty());
    // Una vez: repetirlo no cobra ni cambia nada.
    let cmd = e.cmd;
    mc::sin_cambios(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: e.bot, pagar_con: Some(PagarCon::Monedas) });
    assert_eq!(antes - e.monedas(), treinta);
}

#[test]
fn si_no_hay_monedas_para_la_tarifa_no_se_juramenta_y_no_se_cobra() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    e.retocar(m, |s, cmd, _| s.militar.heroes.get_mut(&cmd).unwrap().heroe.monedas = 1);
    let cmd = e.cmd;
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: e.bot, pagar_con: Some(PagarCon::Monedas) }), rechazos::HEROE_SIN_MONEDAS);
    assert!(!e.contrato().unwrap().juramentado);
}

#[test]
fn el_juramentado_no_vence_ni_se_avisa_ni_se_retiene_ni_se_renueva() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    let vence = e.contrato().unwrap().vence.unwrap();
    mc::ok(&mut e.n, "cmd", Comando::ConfigurarRenovacion { heroe: e.cmd, mercenario: e.bot, plazo: Some(1) });
    assert!(e.juramentar().aceptada());
    assert!(e.n.estado().contratos.renovacion_auto.is_empty(), "la renovación automática se apaga");
    let monedas = e.monedas();
    // Pasa el vencimiento de siempre, la retención más larga y una semana: sigue, sin cobrar nada y sin hechos de vencimiento.
    e.n.avanzar_hasta(vence + 3 * DIA + 7 * DIA);
    let c = e.contrato().expect("no vence nunca");
    assert!(c.juramentado && c.retenido_hasta.is_none() && c.vence.is_none());
    assert_eq!(e.monedas(), monedas);
    assert!(mc::hechos(&e.n, "mercenarios.aviso_vencimiento").is_empty() && mc::hechos(&e.n, "mercenarios.retenido").is_empty() && mc::hechos(&e.n, "mercenarios.terminado").is_empty());
    assert_eq!(e.n.sequito_de(e.cmd), vec![e.bot], "ocupa su plaza");
    // Ni se prorroga ni se le enciende la renovación.
    let (cmd, bot) = (e.cmd, e.bot);
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::ProrrogarContrato { heroe: cmd, mercenario: bot, plazo: 1, pagar_con: Some(PagarCon::Monedas) }), rechazos::MERCENARIO_TIPO_DE_CONTRATO);
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo: Some(1) }), rechazos::MERCENARIO_TIPO_DE_CONTRATO);
}

#[test]
fn estando_retenido_tambien_se_juramenta_y_la_retencion_se_acaba() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    let vence = e.contrato().unwrap().vence.unwrap();
    e.n.avanzar_hasta(vence + HORA);
    assert!(e.contrato().unwrap().retenido_hasta.is_some());
    assert!(e.juramentar().aceptada());
    let retenido = vence + 48 * HORA;
    e.n.avanzar_hasta(retenido + HORA);
    assert!(e.contrato().expect("la cita de la retención no lo acaba").juramentado);
}

#[test]
fn la_lealtad_puede_bajar_despues_sin_romper_el_juramento_y_solo_el_despido_lo_acaba() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    assert!(e.juramentar().aceptada());
    e.retocar(m, |s, cmd, bot| s.contratos.lealtad.get_mut(&(cmd, bot)).unwrap().valor = 0);
    e.n.avanzar_hasta(e.n.ahora() + 30 * DIA);
    assert!(e.contrato().expect("sigue").juramentado, "la lealtad bajó y el juramento sigue");
    let (cmd, bot) = (e.cmd, e.bot);
    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
    assert!(e.contrato().is_none() && e.n.sequito_de(cmd).is_empty());
}

#[test]
fn quien_no_es_su_comandante_ni_tiene_contrato_no_juramenta_y_un_cedido_tampoco() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    let (rey, cmd, bot) = (e.rey, e.cmd, e.bot);
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::Juramentar { heroe: rey, mercenario: bot, pagar_con: None }), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::Juramentar { heroe: cmd, mercenario: bot, pagar_con: None }), rechazos::NO_AUTORIZADO);
    let libre = mc::mercenario_ofrecido(&mut e.n, "bot-libre", 0);
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: libre, pagar_con: None }), rechazos::MERCENARIO_SIN_CONTRATO);

    // Un permanente de la Facción cedido al comandante: es suyo para mandarlo, pero no para juramentarlo.
    let plaza = e.n.estado().asentamientos.keys().next().copied().expect("hay plaza");
    let perm = mc::mercenario_ofrecido(&mut e.n, "bot-perm", 0);
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    assert!(mc::contratar(&mut e.n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza)).aceptada());
    e.retocar(m, |s, cmd, _| {
        let mando = &mut s.contratos.mando;
        mando.insert(cmd, 100_000);
    });
    mc::ok(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: perm, a: cmd });
    mc::ok(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true });
    e.retocar(m, |s, cmd, _| {
        s.contratos.lealtad.insert((cmd, perm), Lealtad { valor: 100, ..Lealtad::default() });
    });
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: perm, pagar_con: None }), rechazos::MERCENARIO_TIPO_DE_CONTRATO);
}

#[test]
fn el_juramento_sobrevive_a_la_foto_y_lo_ve_el_comandante_sin_vencimiento() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100);
    assert!(e.juramentar().aceptada());
    e.retocar(m, |_, _, _| {});
    let c = e.contrato().expect("sigue tras la foto");
    assert!(c.juramentado && c.vence.is_none());
    let visto = &heroe_de(&e.n, Espectador::Heroe(Some(e.cmd)), e.cmd).sequito[0];
    assert!(visto.juramentado && visto.vence_en_ms.is_none() && visto.retenido_hasta_ms.is_none());
}

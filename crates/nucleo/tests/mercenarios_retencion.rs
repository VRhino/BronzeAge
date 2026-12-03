//! La retención del contrato personal (Mercenarios_Por_Contrato §3.5, diseño «mercenarios al motor» §6): al vencer sin renovación, el mercenario se queda junto a su comandante de 6 h (lealtad 0) a 48 h
//! (lealtad 100), lineal; sigue en el Séquito y el comandante puede renovarlo; pasado el tiempo, acaba por plazo. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas
//! se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::lealtad::Lealtad;
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::Controlador;
use nucleo::{Comando, Nucleo, PagarCon};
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

/// La Facción 1 con su plaza y un comandante «cmd» con monedas, que lleva un Séquito de un día con un bot.
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    cmd: u64,
    bot: u64,
    _dirs: Vec<TempDir>,
}

impl E {
    /// Con la lealtad de la pareja en `lealtad` y las monedas que le quedan al comandante.
    fn nuevo(m: &M, lealtad: u8, monedas: i64) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let cmd = mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
        let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
        assert!(mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None).aceptada());
        let (n, dir) = mc::retocado(m, &n, |e| {
            e.militar.heroes.get_mut(&cmd).unwrap().heroe.monedas = monedas;
            e.contratos.lealtad.insert((cmd, bot), Lealtad { valor: lealtad, ..Lealtad::default() });
        });
        E { n, rey, plaza, cmd, bot, _dirs: vec![dir] }
    }

    fn vence(&self) -> Instante {
        mc::contrato(&self.n, self.bot).unwrap().vence.unwrap()
    }

    fn retenido_hasta(&self) -> Option<Instante> {
        mc::contrato(&self.n, self.bot).and_then(|c| c.retenido_hasta)
    }
}

#[test]
fn al_vencer_sin_renovacion_se_queda_retenido_de_6_h_a_48_h_segun_la_lealtad_de_la_pareja() {
    let m = con_mundo!();
    for (lealtad, horas) in [(0u8, 6), (50, 27), (100, 48)] {
        let mut e = E::nuevo(m, lealtad, 0);
        let vence = e.vence();
        e.n.avanzar_hasta(vence - 1);
        assert_eq!(e.retenido_hasta(), None, "antes de vencer no hay retención");
        e.n.avanzar_hasta(vence);
        assert_eq!(e.retenido_hasta(), Some(vence + horas * HORA), "lealtad {lealtad}");
        let c = mc::contrato(&e.n, e.bot).expect("sigue con contrato");
        assert_eq!(c.vence, Some(vence), "el vencimiento no se mueve");
        // Sigue en el Séquito, ocupando su plaza y con su marca.
        assert_eq!(e.n.sequito_de(e.cmd), vec![e.bot]);
        let hecho = &mc::hechos(&e.n, "mercenarios.retenido")[0];
        assert_eq!((hecho.dato("mercenario"), hecho.dato("comandante"), hecho.dato("hasta")), (Some(e.bot as i64), Some(e.cmd as i64), Some(vence + horas * HORA)));
        assert!(hecho.heroes.contains(&e.bot) && hecho.heroes.contains(&e.cmd) && hecho.facciones.is_empty());
        // Un instante antes de que se acabe, sigue; al acabarse, acaba por plazo y cuenta como completado.
        e.n.avanzar_hasta(vence + horas * HORA - 1);
        assert!(mc::contrato(&e.n, e.bot).is_some());
        e.n.avanzar_hasta(vence + horas * HORA);
        assert!(mc::contrato(&e.n, e.bot).is_none() && e.n.sequito_de(e.cmd).is_empty());
        let fin = &mc::hechos(&e.n, "mercenarios.terminado")[0];
        assert_eq!(fin.valores.iter().find(|(k, _)| *k == "motivo").map(|(_, v)| format!("{v:?}")), Some("Texto(\"plazo\")".to_owned()));
        assert_eq!(e.n.estado().contratos.fichas[&e.bot].historial.terminados, 1, "cuenta como completado");
    }
}

#[test]
fn renovarlo_durante_la_retencion_lo_mantiene_con_un_plazo_nuevo_desde_hoy_y_la_cita_vieja_no_lo_acaba() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 0, 100_000);
    let vence = e.vence();
    e.n.avanzar_hasta(vence + 2 * HORA);
    let vieja = e.retenido_hasta().expect("retenido");
    mc::ok(&mut e.n, "cmd", Comando::ProrrogarContrato { heroe: e.cmd, mercenario: e.bot, plazo: 1, pagar_con: Some(PagarCon::Monedas) });
    let c = mc::contrato(&e.n, e.bot).unwrap();
    assert_eq!((c.retenido_hasta, c.vence), (None, Some(vence + 2 * HORA + 24 * HORA)), "el plazo nuevo cuenta desde la renovación");
    // Pasa la hora a la que habría acabado la retención: sigue.
    e.n.avanzar_hasta(vieja + HORA);
    assert!(mc::contrato(&e.n, e.bot).is_some());
    // Y al volver a vencer se retiene otra vez.
    let nuevo = e.vence();
    e.n.avanzar_hasta(nuevo);
    assert!(e.retenido_hasta().is_some());
}

#[test]
fn la_renovacion_automatica_se_intenta_antes_y_sin_fondos_empieza_la_retencion() {
    let m = con_mundo!();
    // Con fondos se renueva sola y no hay retención.
    let mut e = E::nuevo(m, 0, 100_000);
    mc::ok(&mut e.n, "cmd", Comando::ConfigurarRenovacion { heroe: e.cmd, mercenario: e.bot, plazo: Some(1) });
    let vence = e.vence();
    e.n.avanzar_hasta(vence);
    assert_eq!((e.retenido_hasta(), e.vence()), (None, vence + 24 * HORA));
    // Sin monedas no puede: vence y empieza la retención.
    let mut e = E::nuevo(m, 0, 0);
    mc::ok(&mut e.n, "cmd", Comando::ConfigurarRenovacion { heroe: e.cmd, mercenario: e.bot, plazo: Some(1) });
    let vence = e.vence();
    e.n.avanzar_hasta(vence);
    assert_eq!(e.retenido_hasta(), Some(vence + 6 * HORA));
}

#[test]
fn un_contrato_de_plaza_acaba_al_vencer_sin_retencion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, 100, 0);
    let (rey, plaza) = (e.rey, e.plaza);
    let otro = mc::mercenario_ofrecido(&mut e.n, "bot-2", 0);
    assert!(mc::contratar(&mut e.n, rey, otro, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    let vence = mc::contrato(&e.n, otro).unwrap().vence.unwrap();
    e.n.avanzar_hasta(vence);
    assert!(mc::contrato(&e.n, otro).is_none(), "solo el contrato personal se retiene");
}

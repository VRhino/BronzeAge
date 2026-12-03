//! El vale de contrato de 7 días (Objetos_Del_Heroe §3.5, Mercenarios_Por_Contrato §5.1): todo héroe humano nace con uno en la mochila, que paga entera la firma de un contrato
//! de 7 días; la misión H19 (contratar a un mercenario) da otro. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::heroe::Controlador;
use nucleo::{rechazos, Comando, Nucleo, PagarCon};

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

/// El contrato de la defensa de la plaza `plaza`, pagado con el vale.
fn con_vale(plaza: u64, heroe: u64, mercenario: u64, plazo: u8) -> Comando {
    Comando::ContratarMercenario { heroe, mercenario, trabajo: Trabajo::Defender, objetivo: Objetivo::Plaza(plaza), plazo: Some(plazo), residencia: None, pagar_con: Some(PagarCon::Vale) }
}

struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        E { n, rey, plaza }
    }

    /// Cuántos vales de contrato de 7 días lleva `heroe` en la mochila.
    fn vales(&self, heroe: u64) -> u32 {
        self.n.heroe(heroe).unwrap().heroe.mochila.casillas.values().filter(|c| c.pieza.objeto == "vale_contrato_7d").map(|c| c.cantidad).sum()
    }


    fn h19_cumplida(&self, heroe: u64) -> bool {
        let r = &self.n.estado().reglas.economia.misiones;
        self.n.misiones_de(nucleo::misiones::Dueno::Heroe(heroe)).is_some_and(|x| x.cumplidas.iter().any(|&i| r.misiones[i as usize].id == "H19"))
    }
}

#[test]
fn el_heroe_humano_nace_con_un_vale_y_el_bot_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    assert_eq!(e.vales(e.rey), 1);
    let bot = mc::heroe_en(&mut e.n, "bot-1", 0, Controlador::Bot);
    assert_eq!(e.vales(bot), 0);
}

#[test]
fn el_vale_paga_la_firma_de_7_dias_sin_tocar_el_carro_y_cumple_la_mision() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-1", 0);
    let (rey, carro) = (e.rey, mc::oro_del_carro(&e.n, e.rey));
    assert!(!e.h19_cumplida(rey));
    mc::ok(&mut e.n, "rey", con_vale(e.plaza, rey, bot, 7));
    assert_eq!((e.vales(rey), mc::oro_del_carro(&e.n, rey)), (0, carro), "el vale se gasta y el carro no se toca");
    assert!(mc::contrato(&e.n, bot).is_some());
    assert_eq!(mc::hechos(&e.n, "mercenarios.contratado")[0].dato("oro"), Some(0));
    // H19 se cumple y su premio es otro vale, que se reclama como cualquier misión.
    assert!(e.h19_cumplida(rey));
    mc::ok(&mut e.n, "rey", Comando::ReclamarRecompensa { heroe: rey, dueno: nucleo::misiones::Dueno::Heroe(rey), mision: "H19".into() });
    assert_eq!(e.vales(rey), 1);
}

#[test]
fn sin_vale_o_con_otro_plazo_se_rechaza_sin_rastro() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (b1, b2) = (mc::mercenario_ofrecido(&mut e.n, "bot-1", 0), mc::mercenario_ofrecido(&mut e.n, "bot-2", 0));
    let rey = e.rey;
    assert_eq!(mc::rechazo(&mut e.n, "rey", con_vale(e.plaza, rey, b1, 3)), rechazos::MERCENARIO_SIN_VALE, "es un vale de 7 días");
    mc::ok(&mut e.n, "rey", con_vale(e.plaza, rey, b1, 7));
    assert_eq!(mc::rechazo(&mut e.n, "rey", con_vale(e.plaza, rey, b2, 7)), rechazos::MERCENARIO_SIN_VALE, "ya lo gastó");
    assert!(e.n.heroe(b2).unwrap().faccion.is_none());
}

#[test]
fn el_vale_no_paga_una_prorroga() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-1", 0);
    let rey = e.rey;
    mc::ok(&mut e.n, "rey", con_vale(e.plaza, rey, bot, 7));
    mc::ok(&mut e.n, "rey", Comando::ReclamarRecompensa { heroe: rey, dueno: nucleo::misiones::Dueno::Heroe(rey), mision: "H19".into() });
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::ProrrogarContrato { heroe: rey, mercenario: bot, plazo: 7, pagar_con: Some(PagarCon::Vale) }), rechazos::ORDEN_FORMA_INVALIDA);
    assert_eq!(e.vales(rey), 1);
}

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{campamento, pisable};
use militar::columna::Politica;
use militar::heroe::Controlador;
use nucleo::{Comando, Nucleo};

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

fn consumo_de(n: &mut Nucleo, heroe: u64, espera: Instante) -> i64 {
    n.avanzar_hasta(n.ahora() + espera);
    let columna = n.estado().ejercito_de_heroe(heroe).expect("va en una columna");
    n.consumo_de_columna(columna).expect("la columna existe")
}

#[test]
fn un_mercenario_sin_contrato_no_consume_viveres_y_con_contrato_si() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (bot, cmd) = (mc::mercenario_ofrecido(&mut n, "bot-1", 0), mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano));
    let humano = mc::heroe_en(&mut n, "otro", 0, Controlador::Humano);
    mc::ok(&mut n, "admin", Comando::DarMonedas { heroe: cmd, cantidad: 10_000 });
    mc::ok(&mut n, "cmd", Comando::ContratarMercenario { heroe: cmd, mercenario: bot, trabajo: mercenarios::Trabajo::ServicioPersonal, plazo: Some(1), residencia: None, pagar_con: Some(nucleo::PagarCon::Monedas) });
    mc::ok(&mut n, "cmd", Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });

    assert!(consumo_de(&mut n, bot, MS_POR_MINUTO) > 0, "con contrato come");
    mc::ok(&mut n, "otro", Comando::SalirDelCampamento { campamento: 0, heroe: humano, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    assert!(consumo_de(&mut n, humano, MS_POR_MINUTO) > 0, "un héroe cualquiera también");

    mc::ok(&mut n, "admin", Comando::SepararseDelEjercito { heroe: bot });
    let columna = n.estado().ejercito_de_heroe(bot).expect("sale en su columna");
    mc::ok(&mut n, "admin", Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, campamento(&m.0, 0), 30_000, 0) });
    let llegada = n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    n.avanzar_hasta(llegada);

    mc::ok(&mut n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
    assert_eq!(consumo_de(&mut n, bot, 0), 0, "sin contrato, su columna no come");
}

//! Un mercenario no tiene economía propia (2026-12-03; Mercenarios_Por_Contrato §3.6, §5.1 y §8.3). Aquí, lo que no es de un fichero concreto: que solo, sin contrato, no consume víveres.
//! Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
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

/// El héroe sale del campamento 0 en una columna personal y devuelve cuánto trigo come esa columna por minuto.
fn consumo_al_salir(n: &mut Nucleo, cuenta: &str, heroe: u64) -> i64 {
    mc::ok(n, cuenta, Comando::SalirDelCampamento { campamento: 0, heroe, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    let columna = n.estado().ejercito_de_heroe(heroe).expect("sale en una columna");
    n.consumo_de_columna(columna).expect("la columna existe")
}

#[test]
fn un_mercenario_sin_contrato_no_consume_viveres_y_con_contrato_si() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (libre, contratado, cmd) = (mc::mercenario_ofrecido(&mut n, "bot-1", 0), mc::mercenario_ofrecido(&mut n, "bot-2", 0), mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano));
    let humano = mc::heroe_en(&mut n, "otro", 0, Controlador::Humano);
    mc::ok(&mut n, "admin", Comando::DarMonedas { heroe: cmd, cantidad: 10_000 });
    mc::ok(&mut n, "cmd", Comando::ContratarMercenario { heroe: cmd, mercenario: contratado, trabajo: mercenarios::Trabajo::ServicioPersonal, objetivo: mercenarios::Objetivo::Heroe(cmd), plazo: Some(1), residencia: None, pagar_con: Some(nucleo::PagarCon::Monedas) });

    assert_eq!(consumo_al_salir(&mut n, "bot-1", libre), 0, "sin contrato, su columna no come");
    assert!(consumo_al_salir(&mut n, "otro", humano) > 0, "un héroe cualquiera sí");
    assert!(consumo_al_salir(&mut n, "bot-2", contratado) > 0, "con contrato, también");
}

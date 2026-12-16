//! Las cuentas que se borran solas (Economia_Construccion §9.2b y Comercio_Caravanas §3.3): el flujo neto entre dos Facciones para un bien (lo que solo
//! devuelve lo que la otra mandó no acuña ni cuenta para Camino Real) y lo importado por una plaza de un bien de la cesta. Cada una es un
//! número con una ventana fija: nace con la primera anotación y vale 0 pasada su vida, sin reloj propio ni tarea que lo borre (se rehace al
//! tocarlo).

use base::{Instante, Mil};

// shortcut: la ventana es fija desde la primera anotación, no deslizante: una anotación tardía caduca con las primeras; si pide más fineza, una lista de (instante, cantidad).
/// Un número con ventana fija.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cuenta {
    /// Cuándo se anotó por primera vez desde que se borró (quien la crea la pone en el instante de su primera anotación).
    pub desde: Instante,
    pub valor: Mil,
}

impl Cuenta {
    /// Lo que vale en `t`: 0 si ya pasó su `vida`.
    pub fn en(&self, t: Instante, vida: Instante) -> Mil {
        if t >= self.desde + vida {
            0
        } else {
            self.valor
        }
    }

    /// Borra la cuenta si caducó y suma `n`.
    pub fn sumar(&mut self, t: Instante, vida: Instante, n: Mil) {
        if t >= self.desde + vida {
            *self = Cuenta { desde: t, valor: 0 };
        }
        self.valor += n;
    }

    /// El flujo neto: `n` de la Facción menor a la mayor (`de_menor`) o al revés, y cuánto de `n` **acuña**: lo que no devuelve lo que fluyó antes en sentido contrario.
    /// El valor es lo neto que ha ido de la menor a la mayor (negativo, al revés). Con A→B 1.000, B→A 800 devuelve todo (0 acuña, quedan 200 de A a B) y B→A 1.200 devuelve 1.000
    /// y acuña 200.
    pub fn fluir(&mut self, t: Instante, vida: Instante, de_menor: bool, n: Mil) -> Mil {
        let signo = if de_menor { 1 } else { -1 };
        self.sumar(t, vida, 0);
        let devuelve = (-self.valor * signo).clamp(0, n);
        self.valor += signo * n;
        n - devuelve
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const VIDA: Instante = 7_000;

    #[test]
    fn la_cuenta_se_borra_sola_a_su_vida() {
        let mut c = Cuenta { desde: 10, valor: 0 };
        c.sumar(10, VIDA, 500);
        assert_eq!((c.en(10, VIDA), c.en(VIDA + 9, VIDA), c.en(VIDA + 10, VIDA)), (500, 500, 0));
        // Tocarla caducada la rehace desde cero con el instante nuevo.
        c.sumar(VIDA + 10, VIDA, 30);
        assert_eq!((c.desde, c.valor), (VIDA + 10, 30));
    }

    #[test]
    fn el_ejemplo_del_diseno_del_flujo_neto() {
        // A (1) manda 1.000 a B (2): acuña entero.
        let mut c = Cuenta { desde: 1, valor: 0 };
        assert_eq!(c.fluir(1, VIDA, true, 1_000), 1_000);
        // B le devuelve 800 esa semana: ninguno acuña; si luego manda 300, 200 devuelven lo que quedaba y 100 acuñan.
        assert_eq!(c.fluir(2, VIDA, false, 800), 0);
        assert_eq!(c.fluir(3, VIDA, false, 300), 100);
        // Otra pareja idéntica, de una vez: 1.200 de vuelta acuñan 200.
        let mut c = Cuenta { desde: 1, valor: 0 };
        c.fluir(1, VIDA, true, 1_000);
        assert_eq!(c.fluir(2, VIDA, false, 1_200), 200);
        // Pasada la semana, la cuenta se borra y lo de vuelta acuña entero; A a B de nuevo también.
        let mut c = Cuenta { desde: 1, valor: 0 };
        c.fluir(1, VIDA, true, 1_000);
        assert_eq!(c.fluir(VIDA + 1, VIDA, false, 800), 800);
        assert_eq!(c.fluir(VIDA + 2, VIDA, true, 500), 0, "ahora le devuelve a B lo que B mandó");
    }
}

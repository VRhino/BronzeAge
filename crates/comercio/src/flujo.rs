use base::{Instante, Mil};

// shortcut: la ventana es fija desde la primera anotación y no deslizante, una lista de (instante y cantidad) si pide más fineza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cuenta {
    pub desde: Instante,
    pub valor: Mil,
}

impl Cuenta {
    pub fn en(&self, t: Instante, vida: Instante) -> Mil {
        if t >= self.desde + vida {
            0
        } else {
            self.valor
        }
    }

    pub fn sumar(&mut self, t: Instante, vida: Instante, n: Mil) {
        if t >= self.desde + vida {
            *self = Cuenta { desde: t, valor: 0 };
        }
        self.valor += n;
    }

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
        c.sumar(VIDA + 10, VIDA, 30);
        assert_eq!((c.desde, c.valor), (VIDA + 10, 30));
    }

    #[test]
    fn el_ejemplo_del_diseno_del_flujo_neto() {
        let mut c = Cuenta { desde: 1, valor: 0 };
        assert_eq!(c.fluir(1, VIDA, true, 1_000), 1_000);
        assert_eq!(c.fluir(2, VIDA, false, 800), 0);
        assert_eq!(c.fluir(3, VIDA, false, 300), 100);
        let mut c = Cuenta { desde: 1, valor: 0 };
        c.fluir(1, VIDA, true, 1_000);
        assert_eq!(c.fluir(2, VIDA, false, 1_200), 200);
        let mut c = Cuenta { desde: 1, valor: 0 };
        c.fluir(1, VIDA, true, 1_000);
        assert_eq!(c.fluir(VIDA + 1, VIDA, false, 800), 800);
        assert_eq!(c.fluir(VIDA + 2, VIDA, true, 500), 0, "ahora le devuelve a B lo que B mandó");
    }
}

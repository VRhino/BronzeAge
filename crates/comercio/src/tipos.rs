use asentamiento::Recurso;
use base::Mil;
use std::collections::BTreeMap;

pub use asentamiento::recurso::sumar;

pub type AsentamientoId = u32;
pub type FaccionId = u32;
pub type CaravanaId = u64;
pub type AcuerdoId = u64;
pub type OrdenId = u64;
pub type EscuadraId = u64;
pub type HeroeId = u64;

pub type Carga = BTreeMap<Recurso, Mil>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lado {
    A,
    B,
}

impl Lado {
    pub fn otro(self) -> Lado {
        match self {
            Lado::A => Lado::B,
            Lado::B => Lado::A,
        }
    }
}

pub fn total(carga: &Carga) -> Mil {
    carga.values().fold(0, |s: Mil, &n| s.saturating_add(n))
}

pub fn de(carga: &Carga, r: Recurso) -> Mil {
    carga.get(&r).copied().unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_total_de_una_carga_enorme_satura_y_no_desborda() {
        let c: Carga = [(Recurso::Madera, Mil::MAX), (Recurso::Piedra, Mil::MAX)].into_iter().collect();
        assert_eq!(total(&c), Mil::MAX);
    }

    #[test]
    fn la_carga_suma_y_ordena() {
        let mut c = Carga::new();
        sumar(&mut c, Recurso::Piedra, 3_000);
        sumar(&mut c, Recurso::Madera, 2_000);
        sumar(&mut c, Recurso::Madera, 1_000);
        sumar(&mut c, Recurso::Oro, 0);
        assert_eq!(total(&c), 6_000);
        assert_eq!(de(&c, Recurso::Madera), 3_000);
        assert_eq!(de(&c, Recurso::Oro), 0);
        assert_eq!(c.keys().next(), Some(&Recurso::Madera), "orden determinista del enum");
        assert_eq!(Lado::A.otro(), Lado::B);
    }
}

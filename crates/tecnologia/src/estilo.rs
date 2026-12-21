use crate::datos::Reglas;
use crate::Conjunto;

pub const GRADO_MAXIMO: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Estilo {
    pub era: u8,
    pub grado: u8,
}

impl Estilo {
    pub const BASE: Estilo = Estilo { era: 1, grado: GRADO_MAXIMO };

    pub fn valido(self, r: &Reglas) -> bool {
        let eras = r.eras.iter().map(|e| e.orden).max().unwrap_or(1) as u8;
        (1..=eras).contains(&self.era) && (1..=GRADO_MAXIMO).contains(&self.grado) && (self.era > 1 || self.grado == GRADO_MAXIMO)
    }
}

pub fn estilo_de(r: &Reglas, adoptadas: Conjunto) -> Estilo {
    let Some(era) = adoptadas.iter().map(|t| r.orden_era(t)).max() else { return Estilo::BASE };
    if era <= 1 {
        return Estilo::BASE;
    }
    let de_esa = adoptadas.iter().filter(|&t| r.orden_era(t) == era).count();
    Estilo { era: era as u8, grado: de_esa.min(usize::from(GRADO_MAXIMO)) as u8 }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::TecId;

    fn de_la_era(r: &Reglas, orden: u32) -> Vec<TecId> {
        (0..r.catalogo.len() as TecId).filter(|&t| r.orden_era(t) == orden && !r.def(t).de_arranque).collect()
    }

    fn con(base: Conjunto, ts: &[TecId]) -> Conjunto {
        let mut c = base;
        ts.iter().for_each(|&t| c.poner(t));
        c
    }

    #[test]
    fn solo_con_las_de_arranque_es_la_era_i_entera() {
        let r = Reglas::default();
        assert_eq!(estilo_de(&r, r.de_arranque), Estilo::BASE);
        assert_eq!(estilo_de(&r, Conjunto::VACIO), Estilo::BASE);
        assert_eq!(estilo_de(&r, con(r.de_arranque, &de_la_era(&r, 1))), Estilo::BASE);
    }

    #[test]
    fn el_grado_cuenta_las_adoptadas_de_la_era_mas_alta_hasta_tres() {
        let r = Reglas::default();
        let ii = de_la_era(&r, 2);
        assert!(ii.len() >= 4, "la Era II tiene al menos cuatro tecnologías");
        for k in 1..=4 {
            assert_eq!(estilo_de(&r, con(r.de_arranque, &ii[..k])), Estilo { era: 2, grado: k.min(3) as u8 }, "{k} de la Era II");
        }
    }

    #[test]
    fn manda_la_era_mas_alta_aunque_falten_las_de_en_medio() {
        let r = Reglas::default();
        let (ii, iii) = (de_la_era(&r, 2), de_la_era(&r, 3));
        let c = con(r.de_arranque, &[ii[0], ii[1], ii[2], iii[0]]);
        assert_eq!(estilo_de(&r, c), Estilo { era: 3, grado: 1 });
        assert_eq!(estilo_de(&r, con(r.de_arranque, &[iii[0]])), Estilo { era: 3, grado: 1 });
    }

    #[test]
    fn se_compara_por_la_era_y_luego_por_el_grado() {
        assert!(Estilo { era: 3, grado: 1 } > Estilo { era: 2, grado: 3 });
        assert!(Estilo { era: 2, grado: 2 } > Estilo { era: 2, grado: 1 });
        assert!(Estilo { era: 2, grado: 1 } > Estilo::BASE);
        let r = Reglas::default();
        assert!(Estilo::BASE.valido(&r) && Estilo { era: 5, grado: 1 }.valido(&r));
        assert!(!Estilo { era: 1, grado: 1 }.valido(&r) && !Estilo { era: 2, grado: 0 }.valido(&r) && !Estilo { era: 6, grado: 1 }.valido(&r));
    }
}

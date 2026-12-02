//! El Mando del comandante (Mercenarios_Por_Contrato §8.4): su nivel y las plazas del Séquito que abre, a partir de su XP, y la XP de cada actividad. Reglas puras sobre
//! [`ReglasMando`](crate::datos::ReglasMando).

use crate::datos::ReglasMando;

/// De qué clase es una batalla para la XP de Mando (§8.4): contra otra Facción, un asedio (contra una plaza) o contra bandidos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseBatalla {
    Facciones,
    Asedio,
    Bandidos,
}

impl ReglasMando {
    /// El nivel más alto de Mando.
    pub fn tope(&self) -> u8 {
        self.plazas.last().map_or(1, |p| p.0)
    }

    /// La XP acumulada con la que se llega al `nivel` (el 1 es la de partida): `n` pasos de `costeBase + costePorNivel × (k − 1)`.
    pub fn xp_para_llegar(&self, nivel: u8) -> u32 {
        let pasos = u32::from(nivel.clamp(1, self.tope())) - 1;
        pasos * self.coste_base + self.coste_por_nivel * (pasos * pasos.saturating_sub(1) / 2)
    }

    /// El nivel de Mando con esa XP, sin pasar del tope. Nunca baja porque la XP no baja.
    pub fn nivel(&self, xp: u32) -> u8 {
        (1..=self.tope()).take_while(|&n| self.xp_para_llegar(n) <= xp).last().unwrap_or(1)
    }

    /// Las plazas del Séquito que abre ese nivel de Mando.
    pub fn plazas_de(&self, nivel: u8) -> usize {
        self.plazas.iter().take_while(|p| p.0 <= nivel).last().map_or(0, |p| usize::from(p.1))
    }

    /// La XP de una batalla de esa clase, con la de la victoria de su bando si la ganó. La derrota conserva la base.
    pub fn xp_de_batalla(&self, clase: ClaseBatalla, victoria: bool) -> u32 {
        let x = &self.xp;
        let (base, extra) = match clase {
            ClaseBatalla::Facciones => (x.batalla, x.victoria_batalla),
            ClaseBatalla::Asedio => (x.asedio, x.victoria_asedio),
            ClaseBatalla::Bandidos => (x.bandidos, x.victoria_bandidos),
        };
        base + if victoria { extra } else { 0 }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Datos;

    #[test]
    fn llegar_a_un_nivel_cuesta_diez_por_n_menos_uno_por_n_mas_ocho_y_cada_paso_cien_mas_veinte_por_nivel() {
        let m = Datos::cargar().mando;
        assert_eq!([1, 2, 3, 10, 25, 50].map(|n| m.xp_para_llegar(n)), [0, 100, 220, 1_620, 7_920, 28_420]);
        for n in 1..=m.tope() {
            let n = u32::from(n);
            assert_eq!(m.xp_para_llegar(n as u8), 10 * (n - 1) * (n + 8), "nivel {n}");
        }
        for n in 1..m.tope() {
            assert_eq!(m.xp_para_llegar(n + 1) - m.xp_para_llegar(n), 100 + 20 * (u32::from(n) - 1), "del {n} al siguiente");
        }
    }

    #[test]
    fn el_nivel_sale_de_la_xp_y_no_pasa_del_cincuenta() {
        let m = Datos::cargar().mando;
        assert_eq!(m.tope(), 50);
        // Justo antes y justo en cada umbral que abre plaza, y los de en medio.
        for (xp, nivel) in [(0, 1), (99, 1), (100, 2), (1_619, 9), (1_620, 10), (7_919, 24), (7_920, 25), (28_419, 49), (28_420, 50), (1_000_000, 50)] {
            assert_eq!(m.nivel(xp), nivel, "con {xp} XP");
        }
    }

    #[test]
    fn las_plazas_son_una_hasta_el_nivel_nueve_dos_desde_el_diez_tres_desde_el_veinticinco_y_cuatro_en_el_cincuenta() {
        let m = Datos::cargar().mando;
        for (nivel, plazas) in [(1, 1), (9, 1), (10, 2), (24, 2), (25, 3), (49, 3), (50, 4)] {
            assert_eq!(m.plazas_de(nivel), plazas, "nivel {nivel}");
        }
    }

    #[test]
    fn la_xp_de_cada_clase_de_batalla_suma_la_victoria_solo_si_gana_y_asedio_y_batalla_no_se_suman() {
        let m = Datos::cargar().mando;
        let tabla = [(ClaseBatalla::Facciones, 100, 150), (ClaseBatalla::Asedio, 200, 300), (ClaseBatalla::Bandidos, 25, 35)];
        for (clase, derrota, victoria) in tabla {
            assert_eq!((m.xp_de_batalla(clase, false), m.xp_de_batalla(clase, true)), (derrota, victoria), "{clase:?}");
        }
        assert_eq!((m.xp.defensa, m.xp.escolta), (100, 75));
    }

    #[test]
    fn unas_plazas_que_no_empiezan_en_el_nivel_uno_o_no_crecen_hacen_fallar_la_carga() {
        let con = |de: &str, a: &str| crate::datos::DOC.replacen(de, a, 1);
        assert!(Datos::desde(&con("{ \"nivel\": 1, \"plazas\": 1 }", "{ \"nivel\": 2, \"plazas\": 1 }")).is_err());
        assert!(Datos::desde(&con("{ \"nivel\": 10, \"plazas\": 2 }", "{ \"nivel\": 10, \"plazas\": 1 }")).is_err());
        assert!(Datos::desde(&con("{ \"nivel\": 25, \"plazas\": 3 }", "{ \"nivel\": 5, \"plazas\": 3 }")).is_err());
    }
}

//! La lealtad de cada pareja de comandante y mercenario (Mercenarios_Por_Contrato §8.5): lo que la sube y baja, sus topes diarios y el descuento que da en el contrato personal. Reglas puras
//! sobre [`ReglasLealtad`](crate::datos::ReglasLealtad); el núcleo decide cuándo ocurre cada cosa.

use crate::datos::ReglasLealtad;
use base::{Instante, Mil, UNIDAD};

/// Lo que suma lealtad (§8.5). El despido, que la resta, es [`Lealtad::perder_por_despido`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suma {
    /// Un día en que la pareja ganó XP de Mando.
    DiaDeServicio,
    /// Una victoria conjunta.
    Victoria,
    /// Una renovación del contrato personal.
    Renovacion,
}

/// La lealtad de una pareja y lo que ganó en el día `dia` (el número de día del mundo), para los topes diarios. Nace en 0 y no baja por inactividad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lealtad {
    pub valor: u8,
    pub dia: i64,
    /// Hoy ya contó el día de servicio.
    pub servicio: bool,
    pub victorias: u8,
    pub renovaciones: u8,
}

impl Lealtad {
    /// Suma lo que da `que` el día `dia`, si no se ha pasado ya de su tope diario, sin pasar de la lealtad máxima. Devuelve lo sumado.
    pub fn sumar(&mut self, r: &ReglasLealtad, dia: i64, que: Suma) -> u8 {
        if self.dia != dia {
            *self = Lealtad { valor: self.valor, dia, ..Lealtad::default() };
        }
        let (hoy, tope, cuanto) = match que {
            Suma::DiaDeServicio => (u8::from(self.servicio), 1, r.dia_de_servicio),
            Suma::Victoria => (self.victorias, r.victorias_por_dia, r.victoria),
            Suma::Renovacion => (self.renovaciones, r.renovaciones_por_dia, r.renovacion),
        };
        if hoy >= tope {
            return 0;
        }
        match que {
            Suma::DiaDeServicio => self.servicio = true,
            Suma::Victoria => self.victorias += 1,
            Suma::Renovacion => self.renovaciones += 1,
        }
        let antes = self.valor;
        self.valor = self.valor.saturating_add(cuanto).min(r.tope);
        self.valor - antes
    }

    /// Resta lo que cuesta despedir antes de tiempo un contrato personal, sin bajar de 0.
    pub fn perder_por_despido(&mut self, r: &ReglasLealtad) {
        self.valor = self.valor.saturating_sub(r.despido_anticipado);
    }
}

impl ReglasLealtad {
    /// El descuento en % del contrato personal con esa lealtad: el del último tramo que ya alcanzó.
    pub fn descuento_pct(&self, valor: u8) -> u32 {
        self.tramos.iter().take_while(|t| t.0 <= valor).last().map_or(0, |t| u32::from(t.1))
    }

    /// Cuánto se queda retenido un mercenario al vencer su contrato personal con esa lealtad: de la mínima (lealtad 0) a la máxima (el tope), lineal y en enteros.
    pub fn retencion(&self, valor: u8) -> Instante {
        let (minima, maxima) = self.retencion;
        minima + (maxima - minima) * Instante::from(valor.min(self.tope)) / Instante::from(self.tope)
    }
}

/// Lo que queda de `oro`, la tarifa en oro entero de un contrato, con el descuento de `pct` %: siempre en oro entero, hacia arriba (como la tarifa).
pub fn con_descuento(oro: Mil, pct: u32) -> Mil {
    let divisor = 100 * UNIDAD;
    (oro * Mil::from(100 - pct.min(100)) + divisor - 1) / divisor * UNIDAD
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Datos;

    const DIA: i64 = 20_000;

    #[test]
    fn la_retencion_va_de_la_minima_a_la_maxima_en_lineal_y_en_enteros() {
        let r = Datos::cargar().lealtad;
        const H: i64 = 3_600_000;
        assert_eq!((r.retencion(0), r.retencion(r.tope)), (6 * H, 48 * H), "de 6 h con la lealtad mínima a 48 h con la máxima");
        assert_eq!(r.retencion(50), 27 * H, "a mitad de camino, la mitad");
        assert_eq!(r.retencion(1), 6 * H + 42 * H / 100, "un punto de lealtad, un centésimo del tramo");
        assert!((0..r.tope).all(|v| r.retencion(v) < r.retencion(v + 1)), "crece con la lealtad");
        assert_eq!(r.retencion(u8::MAX), 48 * H, "no pasa del tope");
    }

    #[test]
    fn los_tramos_dan_el_descuento_de_la_tabla_en_cada_borde() {
        let r = Datos::cargar().lealtad;
        let tabla = [(0, 0), (24, 0), (25, 5), (49, 5), (50, 10), (74, 10), (75, 15), (99, 15), (100, 20)];
        for (lealtad, descuento) in tabla {
            assert_eq!(r.descuento_pct(lealtad), descuento, "lealtad {lealtad}");
        }
    }

    #[test]
    fn el_descuento_se_redondea_a_oro_entero_hacia_arriba_y_el_cero_no_cambia_nada() {
        assert_eq!(con_descuento(10 * UNIDAD, 0), 10 * UNIDAD);
        assert_eq!(con_descuento(10 * UNIDAD, 20), 8 * UNIDAD);
        // 7 de oro con un 5 %: 6,65 se cobra como 7.
        assert_eq!(con_descuento(7 * UNIDAD, 5), 7 * UNIDAD);
        assert_eq!(con_descuento(100 * UNIDAD, 15), 85 * UNIDAD);
    }

    #[test]
    fn el_dia_de_servicio_suma_uno_una_vez_al_dia_y_otra_vez_al_cambiar_de_dia() {
        let r = Datos::cargar().lealtad;
        let mut l = Lealtad::default();
        assert_eq!((l.sumar(&r, DIA, Suma::DiaDeServicio), l.sumar(&r, DIA, Suma::DiaDeServicio)), (1, 0));
        assert_eq!((l.sumar(&r, DIA + 1, Suma::DiaDeServicio), l.valor), (1, 2));
    }

    #[test]
    fn la_victoria_suma_dos_hasta_tres_al_dia_y_la_renovacion_dos_una_al_dia() {
        let r = Datos::cargar().lealtad;
        let mut l = Lealtad::default();
        let victorias: Vec<u8> = (0..5).map(|_| l.sumar(&r, DIA, Suma::Victoria)).collect();
        assert_eq!((victorias, l.valor), (vec![2, 2, 2, 0, 0], 6));
        let renovaciones: Vec<u8> = (0..2).map(|_| l.sumar(&r, DIA, Suma::Renovacion)).collect();
        assert_eq!((renovaciones, l.valor), (vec![2, 0], 8));
        // Al día siguiente vuelven a contar, y lo ganado se conserva.
        assert_eq!((l.sumar(&r, DIA + 1, Suma::Victoria), l.sumar(&r, DIA + 1, Suma::Renovacion), l.valor), (2, 2, 12));
    }

    #[test]
    fn la_lealtad_no_pasa_del_tope_y_el_despido_resta_diez_sin_bajar_de_cero() {
        let r = Datos::cargar().lealtad;
        let mut l = Lealtad { valor: 99, ..Lealtad::default() };
        assert_eq!((l.sumar(&r, DIA, Suma::Victoria), l.valor), (1, 100));
        assert_eq!((l.sumar(&r, DIA, Suma::Victoria), l.valor), (0, 100));
        l.perder_por_despido(&r);
        assert_eq!(l.valor, 90);
        let mut poca = Lealtad { valor: 4, ..Lealtad::default() };
        poca.perder_por_despido(&r);
        assert_eq!(poca.valor, 0);
    }

    #[test]
    fn los_avisos_son_a_las_24_y_a_la_1_hora_y_unos_tramos_mal_puestos_hacen_fallar_la_carga() {
        let r = Datos::cargar().lealtad;
        assert_eq!(r.avisos, [24 * 3_600_000, 3_600_000]);
        let con = |de: &str, a: &str| crate::datos::DOC.replacen(de, a, 1);
        assert!(Datos::desde(&con("{ \"desde\": 0, \"descuentoPct\": 0 }", "{ \"desde\": 1, \"descuentoPct\": 0 }")).is_err());
        assert!(Datos::desde(&con("{ \"desde\": 100, \"descuentoPct\": 20 }", "{ \"desde\": 100, \"descuentoPct\": 120 }")).is_err());
        assert!(Datos::desde(&con("\"avisosHoras\": [24, 1]", "\"avisosHoras\": [1, 24]")).is_err());
    }
}

pub const UNIDAD: i64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pago {
    pub pagadas: i64,
    pub recibidas: i64,
    pub resto: i64,
}

pub fn pago(cantidad_por_minuto: i64, plazas: u32, resto: i64, stock: i64, hueco: i64) -> Pago {
    if plazas == 0 || cantidad_por_minuto <= 0 {
        return Pago { pagadas: 0, recibidas: 0, resto };
    }
    let debido = (resto as i128 + cantidad_por_minuto as i128 * 1_000 / plazas as i128).min(i64::MAX as i128) as i64;
    let pagadas = (debido / UNIDAD).min(stock.max(0));
    Pago { pagadas, recibidas: pagadas.min(hueco.max(0)), resto: debido % UNIDAD }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_tributo_enorme_no_desborda() {
        let p = pago(10_000_000_000_000_000, 1, 0, 100, 1_000);
        assert_eq!((p.pagadas, p.recibidas), (100, 100));
        assert!((0..UNIDAD).contains(&p.resto));
    }

    #[test]
    fn pagan_todas_las_plazas_a_partes_iguales() {
        assert_eq!(pago(10_000, 2, 0, 100, 1_000), Pago { pagadas: 5, recibidas: 5, resto: 0 });
        assert_eq!(pago(10_000, 1, 0, 100, 1_000).pagadas, 10);
    }

    #[test]
    fn cada_plaza_paga_hasta_su_parte_con_lo_que_tenga_y_la_que_no_tiene_no_paga() {
        assert_eq!(pago(10_000, 2, 0, 2, 1_000).pagadas, 2);
        assert_eq!(pago(10_000, 2, 0, 0, 1_000).pagadas, 0);
    }

    #[test]
    fn la_fraccion_se_acumula_en_el_resto_oculto() {
        let mut resto = 0;
        let mut pagado = vec![];
        for _ in 0..6 {
            let p = pago(1_000, 3, resto, 100, 100);
            pagado.push(p.pagadas);
            resto = p.resto;
        }
        assert_eq!(pagado, vec![0, 0, 0, 1, 0, 0], "333.333 × 3 = 999.999: la división hacia abajo se nota al tercer minuto");
        assert!(resto < UNIDAD);
        let (a, b) = (pago(2_500, 1, 0, 100, 100), pago(2_500, 1, 500_000, 100, 100));
        assert_eq!((a.pagadas, a.resto, b.pagadas, b.resto), (2, 500_000, 3, 0));
    }

    #[test]
    fn lo_que_no_cabe_en_la_capital_se_paga_igual_y_se_pierde() {
        assert_eq!(pago(10_000, 1, 0, 100, 4), Pago { pagadas: 10, recibidas: 4, resto: 0 });
        assert_eq!(pago(10_000, 1, 0, 100, 0), Pago { pagadas: 10, recibidas: 0, resto: 0 });
    }

    #[test]
    fn sin_plazas_o_sin_pacto_no_hay_pago() {
        assert_eq!(pago(10_000, 0, 7, 100, 100), Pago { pagadas: 0, recibidas: 0, resto: 7 });
        assert_eq!(pago(0, 2, 7, 100, 100), Pago { pagadas: 0, recibidas: 0, resto: 7 });
    }
}

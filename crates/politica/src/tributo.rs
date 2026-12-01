//! El tributo del vasallaje (Diplomacia_Facciones §5.6) con la decisión **Q3** del autor (2026-10-24): se paga **en el paso de minuto de cada plaza
//! vasalla**, sin eventos nuevos, y en **enteros con resto oculto** (decisión C3b): lo pactado (`cantidad_por_minuto`, milésimas) se reparte a partes iguales
//! entre las plazas de la vasalla; cada una acumula su parte en un resto oculto y paga las **unidades enteras** que le tocan, sin pasar de su stock. Lo que no
//! puede pagar en ese minuto se pierde (no es deuda); el resto oculto solo guarda la fracción. **Lo que no cabe en el almacén de la capital de la señora se
//! paga igual y se pierde** (5A-2, 2026-10-24, como el TypeScript).

/// Una unidad en el resto oculto (millonésimas de unidad).
pub const UNIDAD: i64 = 1_000_000;

/// Lo que paga una plaza vasalla en un paso de minuto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pago {
    /// Unidades enteras que salen de la vasalla (hecho `diplomacia.tributo_pagado` si es > 0).
    pub pagadas: i64,
    /// Las que entran en la capital de la señora (`pagadas` topadas por su hueco; el resto se pierde).
    pub recibidas: i64,
    /// El resto oculto de la plaza tras el pago (`0 ≤ resto < UNIDAD`).
    pub resto: i64,
}

/// El tributo de una plaza vasalla en un minuto. `plazas` son las de la vasalla (todas pagan), `resto` el que guarda la plaza, `stock` las unidades del recurso
/// en su almacén y `hueco` las que caben en el de la capital de la señora. Sin capital (el núcleo no llama), sin plazas o con un pacto ≤ 0, no paga nada.
pub fn pago(cantidad_por_minuto: i64, plazas: u32, resto: i64, stock: i64, hueco: i64) -> Pago {
    if plazas == 0 || cantidad_por_minuto <= 0 {
        return Pago { pagadas: 0, recibidas: 0, resto };
    }
    // Milésimas × 1000 = millonésimas; la división entre plazas redondea hacia abajo (nunca se crea de más).
    // En i128 (revisión del 2026-11-29, hallazgo 30): un pacto enorme desbordaba aquí; lo que se paga lo topa el almacén y cabe de sobra en un i64.
    let debido = (resto as i128 + cantidad_por_minuto as i128 * 1_000 / plazas as i128).min(i64::MAX as i128) as i64;
    let pagadas = (debido / UNIDAD).min(stock.max(0));
    Pago { pagadas, recibidas: pagadas.min(hueco.max(0)), resto: debido % UNIDAD }
}

#[cfg(test)]
mod pruebas {
    //! Casos de `typescript-final:src/engine/__tests__/{diplomaciaDecisiones,eventosDominioDiplomacia}.test.ts` (el tributo), ya en enteros.
    use super::*;

    /// Hallazgo 30: un tributo enorme no desborda; se paga lo que haya y el resto no sale negativo.
    #[test]
    fn un_tributo_enorme_no_desborda() {
        let p = pago(10_000_000_000_000_000, 1, 0, 100, 1_000);
        assert_eq!((p.pagadas, p.recibidas), (100, 100));
        assert!((0..UNIDAD).contains(&p.resto));
    }

    #[test]
    fn pagan_todas_las_plazas_a_partes_iguales() {
        // 10 de madera por minuto entre dos plazas con 100: cada una paga 5.
        assert_eq!(pago(10_000, 2, 0, 100, 1_000), Pago { pagadas: 5, recibidas: 5, resto: 0 });
        // Una sola plaza: paga las 10.
        assert_eq!(pago(10_000, 1, 0, 100, 1_000).pagadas, 10);
    }

    #[test]
    fn cada_plaza_paga_hasta_su_parte_con_lo_que_tenga_y_la_que_no_tiene_no_paga() {
        assert_eq!(pago(10_000, 2, 0, 2, 1_000).pagadas, 2);
        assert_eq!(pago(10_000, 2, 0, 0, 1_000).pagadas, 0);
    }

    #[test]
    fn la_fraccion_se_acumula_en_el_resto_oculto() {
        // 1 unidad por minuto entre 3 plazas: cada una debe 0,333… y paga 1 cada tres minutos.
        let mut resto = 0;
        let mut pagado = vec![];
        for _ in 0..6 {
            let p = pago(1_000, 3, resto, 100, 100);
            pagado.push(p.pagadas);
            resto = p.resto;
        }
        assert_eq!(pagado, vec![0, 0, 0, 1, 0, 0], "333.333 × 3 = 999.999: la división hacia abajo se nota al tercer minuto");
        assert!(resto < UNIDAD);
        // 2,5 por minuto en una plaza: 2, 3, 2, 3…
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

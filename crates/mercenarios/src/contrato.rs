//! La firma de un contrato (diseño §3 y §5): quién puede firmar qué trabajo, la tarifa y la orden inicial.

use crate::datos::Datos;
use crate::tipos::{Ambito, Contrato, Objetivo, Orden, Puesto, TipoOrden, Trabajo};
use base::{Instante, Mil, MS_POR_MINUTO, UNIDAD};
use std::cmp::Reverse;

/// Por qué una firma no vale (§3, §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorFirma {
    /// El plazo no es uno de la tabla, o no es el que lleva ese trabajo.
    PlazoInvalido,
    /// Ninguno de los cargos de quien firma puede firmar ese trabajo.
    SinAlcance,
    /// Firma el Rey o el Embajador y no reside en una plaza de su Facción: el contrato no tendría de qué plaza colgar.
    SinPlaza,
}

/// El renombre de terminar sin despido un contrato de este `trabajo` y este `plazo` (§8.2), si el plazo es el que le toca: el temporal lleva uno de la tabla y el permanente
/// ninguno (§5), que no gana renombre por plazo.
pub fn renombre_del_plazo(d: &Datos, trabajo: Trabajo, plazo: Option<u8>) -> Result<u32, ErrorFirma> {
    match (trabajo, plazo) {
        (Trabajo::Permanente, None) => Ok(0),
        (Trabajo::Permanente, Some(_)) | (_, None) => Err(ErrorFirma::PlazoInvalido),
        (_, Some(dias)) => d.plazo(dias).map(|p| p.renombre).ok_or(ErrorFirma::PlazoInvalido),
    }
}

/// El puesto de más rango de `puestos` que puede firmar este trabajo (§3); con el mismo rango, el General antes que el Gobernador y, si no, el primero de la lista. El Rey y el Embajador firman el temporal y el permanente; un cargo local, solo el temporal
/// (el personal lo firma el comandante, sin cargos: no pasa por aquí).
pub fn puesto_para_firmar(trabajo: Trabajo, puestos: &[Puesto]) -> Result<Puesto, ErrorFirma> {
    let puede = |p: &Puesto| matches!(p, Puesto::Rey | Puesto::Embajador) || trabajo == Trabajo::Temporal;
    puestos.iter().copied().filter(puede).min_by_key(|p| Reverse(p.prioridad())).ok_or(ErrorFirma::SinAlcance)
}

/// De quién es el contrato que firma ese puesto (§5): de la plaza del cargo local; si lo firma el Rey o el Embajador, de la plaza donde reside quien firma (`residencia`, solo si es de su
/// Facción).
pub fn ambito_de(puesto: Puesto, residencia: Option<u64>) -> Result<Ambito, ErrorFirma> {
    match puesto {
        Puesto::Rey | Puesto::Embajador => residencia.map(Ambito::Plaza).ok_or(ErrorFirma::SinPlaza),
        Puesto::General(p) | Puesto::Gobernador(p) | Puesto::MaestroCaravanas(p) => Ok(Ambito::Plaza(p)),
    }
}

/// ¿Puede alguno de estos `puestos` despedir o prorrogar el contrato `c`? (§6.2, §7) El Rey y el Embajador, el de cualquier contrato de su Facción; un cargo local, solo los de su plaza.
pub fn gestiona(puestos: &[Puesto], c: &Contrato) -> bool {
    gestiona_ambito(puestos, c.ambito)
}

/// Lo mismo que [`gestiona`] para un contrato que ya no existe y solo deja su ámbito.
pub fn gestiona_ambito(puestos: &[Puesto], ambito: Ambito) -> bool {
    puestos.iter().any(|p| match *p {
        Puesto::Rey | Puesto::Embajador => true,
        Puesto::General(plaza) | Puesto::Gobernador(plaza) | Puesto::MaestroCaravanas(plaza) => ambito == Ambito::Plaza(plaza),
    })
}

/// Lo que cuesta un contrato (duda 1 del plan, §5): ⌈(oroPorNivelHeroe × nivel + valor_propio) × pct del plazo (o `permanentePct`) × tarifaPct del rango × factorOroPct⌉, en oro entero.
/// `plazo` son los días de un temporal, los del juramento (`juramentoDias`) o `None` en el permanente; `valor_propio` es lo que costaría hoy reclutar su tropa propia completa más lo que vale su equipo propio, en milésimas de oro; `rango`, el de su
/// ficha (1 a 5, §8.3).
pub fn tarifa(d: &Datos, plazo: Option<u8>, nivel: u32, valor_propio: Mil, rango: u8) -> Result<Mil, ErrorFirma> {
    let pct_del_plazo = match plazo {
        Some(dias) if dias == d.juramento_dias => d.juramento_pct,
        Some(dias) => d.plazo(dias).ok_or(ErrorFirma::PlazoInvalido)?.tarifa_pct,
        None => d.permanente_pct,
    };
    let valor = d.oro_por_nivel * Mil::from(nivel) + valor_propio;
    let pct_del_rango = d.rangos[usize::from(rango) - 1].tarifa_pct;
    // Los tres porcentajes son centésimas, y el oro se cobra en unidades enteras, hacia arriba.
    let divisor = 100 * 100 * 100 * UNIDAD;
    Ok((valor * Mil::from(pct_del_plazo) * Mil::from(pct_del_rango) * Mil::from(d.factor_oro_pct) + divisor - 1) / divisor * UNIDAD)
}

/// La misma tarifa en monedas del héroe: el oro de [`tarifa`], ya reducido, a `monedasPorOro` monedas cada uno.
pub fn tarifa_en_monedas(d: &Datos, oro: Mil) -> i64 {
    oro / UNIDAD * i64::from(d.monedas_por_oro)
}

/// Lo que cuesta, en monedas del comandante, reponer `faltan` soldados a una escuadra propia de una tropa de ese `escalon` (1 a 5) de un mercenario de su Séquito (§3.6): `reposicion.monedasPorSoldado` de
/// su escalón por cada uno, sin descuento.
pub fn precio_reponer(d: &Datos, escalon: u8, faltan: i64) -> i64 {
    faltan * i64::from(d.reposicion_por_soldado[usize::from(escalon) - 1])
}

/// La duración de un plazo de `dias` días de mundo, en milisegundos.
pub fn duracion(dias: u8) -> Instante {
    Instante::from(dias) * 24 * 60 * MS_POR_MINUTO
}

/// La orden inicial del contrato `c` (§6.3, §6.4): la que dice su fila de `TRABAJOS_MERCENARIOS` sobre su objetivo, dada por quien lo firmó en `t`, sin puesto: no tiene rango. El de plaza no tiene ninguna
/// (queda disponible); la del cedido es la de un personal, `unirse` a su comandante (Mercenarios_Por_Contrato §6.7).
pub fn orden_inicial(d: &Datos, c: &Contrato, t: Instante) -> Option<Orden> {
    let (tipo, objetivo) = match c.cedido_a {
        Some(comandante) => (TipoOrden::Unirse, Objetivo::Heroe(comandante)),
        None => (d.trabajo(c.trabajo).inicial?, c.objetivo),
    };
    Some(Orden { tipo, objetivo, dada_por: c.firmado_por, puesto: None, dada_en: t, vence: None, unido: false })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tipos::{ClaseObjetivo, Contratante};

    fn datos() -> Datos {
        Datos::cargar()
    }

    /// Los ejemplos del diseño (Reposición pagada del Séquito §3), con la escuadra vacía: granjeros, milicia de lanceros, espartiatas, hequetai.
    #[test]
    fn reponer_cuesta_lo_de_su_escalon_por_cada_soldado_que_falta() {
        let d = datos();
        assert_eq!([precio_reponer(&d, 1, 30), precio_reponer(&d, 2, 25), precio_reponer(&d, 4, 16), precio_reponer(&d, 5, 18)], [90, 175, 320, 540]);
        assert_eq!(precio_reponer(&d, 3, 0), 0);
    }

    #[test]
    fn el_rey_y_el_embajador_firman_todos_los_trabajos_y_un_cargo_local_solo_el_temporal() {
        for puesto in [Puesto::Rey, Puesto::Embajador] {
            for trabajo in [Trabajo::Temporal, Trabajo::Permanente] {
                assert_eq!(puesto_para_firmar(trabajo, &[puesto]), Ok(puesto), "{puesto:?} {trabajo:?}");
            }
        }
        for puesto in [Puesto::Gobernador(4), Puesto::General(4), Puesto::MaestroCaravanas(4)] {
            assert_eq!(puesto_para_firmar(Trabajo::Temporal, &[puesto]), Ok(puesto), "{puesto:?} temporal");
            assert_eq!(puesto_para_firmar(Trabajo::Permanente, &[puesto]), Err(ErrorFirma::SinAlcance), "{puesto:?} permanente");
        }
    }

    #[test]
    fn firma_el_puesto_de_mas_rango_y_con_igual_rango_el_general_y_luego_el_primero() {
        let temporal = |puestos: &[Puesto]| puesto_para_firmar(Trabajo::Temporal, puestos);
        assert_eq!(temporal(&[Puesto::Gobernador(4), Puesto::Rey]), Ok(Puesto::Rey));
        assert_eq!(temporal(&[Puesto::MaestroCaravanas(4), Puesto::General(4)]), Ok(Puesto::General(4)));
        assert_eq!(temporal(&[Puesto::General(4), Puesto::Gobernador(4)]), Ok(Puesto::General(4)));
        assert_eq!(temporal(&[Puesto::Gobernador(4), Puesto::General(4)]), Ok(Puesto::General(4)));
        assert_eq!(temporal(&[Puesto::General(5), Puesto::General(4)]), Ok(Puesto::General(5)));
        assert_eq!(puesto_para_firmar(Trabajo::Permanente, &[Puesto::General(4), Puesto::Embajador]), Ok(Puesto::Embajador));
        assert_eq!(temporal(&[]), Err(ErrorFirma::SinAlcance), "sin cargos no se firma");
    }

    #[test]
    fn el_temporal_lleva_uno_de_los_plazos_de_la_tabla_y_el_permanente_ninguno() {
        let d = datos();
        assert_eq!(renombre_del_plazo(&d, Trabajo::Temporal, Some(1)), Ok(10));
        assert_eq!(renombre_del_plazo(&d, Trabajo::Temporal, Some(3)), Ok(25));
        assert_eq!(renombre_del_plazo(&d, Trabajo::Temporal, Some(7)), Ok(50));
        assert_eq!(renombre_del_plazo(&d, Trabajo::Temporal, Some(2)), Err(ErrorFirma::PlazoInvalido), "dos días no es un plazo");
        assert_eq!(renombre_del_plazo(&d, Trabajo::Temporal, None), Err(ErrorFirma::PlazoInvalido), "un temporal sin plazo");
        assert_eq!(renombre_del_plazo(&d, Trabajo::Permanente, Some(7)), Err(ErrorFirma::PlazoInvalido), "un permanente con plazo");
        assert_eq!(renombre_del_plazo(&d, Trabajo::Permanente, None), Ok(0));
    }

    #[test]
    fn la_tarifa_es_valor_por_plazo_por_rango_por_un_cuarto_redondeada_hacia_arriba_a_oro_entero() {
        let d = datos();
        // Con `factorOroPct` = 25 (un cuarto). Nivel 1 sin tropa, 3 días, rango 1: 20 × 35 % × 25 % = 1,75 → 2.
        assert_eq!(tarifa(&d, Some(3), 1, 0, 1), Ok(2_000));
        // Nivel 3 con 14,5 de oro de tropa: 74,5 × 15 % × 120 % × 25 % = 3,35 → 4.
        assert_eq!(tarifa(&d, Some(1), 3, 14_500, 2), Ok(4_000));
        // El permanente, ×5: 74,5 × 500 % × 25 % = 93,125 → 94.
        assert_eq!(tarifa(&d, None, 3, 14_500, 1), Ok(94_000));
        // Un nivel 10 señor de la guerra (×2,2) a 7 días: 200 × 70 % × 220 % × 25 % = 77 exactos (no se redondea de más).
        assert_eq!(tarifa(&d, Some(7), 10, 0, 5), Ok(77_000));
        // Una fracción de milésima de oro de más sube una unidad entera.
        assert_eq!(tarifa(&d, Some(3), 1, 1_000, 1), Ok(2_000));
        assert_eq!(tarifa(&d, Some(3), 1, 4_000, 1), Ok(3_000));
        assert_eq!(tarifa(&d, Some(2), 1, 0, 1), Err(ErrorFirma::PlazoInvalido));
        // El juramento, con el porcentaje de sus 30 días: 20 × 200 % × 25 % = 10.
        assert_eq!((d.juramento_dias, d.juramento_pct), (30, 200));
        assert_eq!(tarifa(&d, Some(d.juramento_dias), 1, 0, 1), Ok(10_000));
        assert!(d.plazo(d.juramento_dias).is_none(), "no es un plazo que se contrate");
    }

    #[test]
    fn la_tarifa_en_monedas_es_la_de_oro_ya_reducida_por_monedas_por_oro() {
        let d = datos();
        // 2 de oro × 100 monedas por oro (`monedasPorOro`).
        assert_eq!(tarifa_en_monedas(&d, tarifa(&d, Some(3), 1, 0, 1).unwrap()), 200);
        assert_eq!(tarifa_en_monedas(&d, 77_000), 7_700);
    }

    #[test]
    fn el_contrato_es_de_la_plaza_del_cargo_local_o_de_la_de_residencia_del_rey_y_del_embajador() {
        assert_eq!(ambito_de(Puesto::Rey, Some(3)), Ok(Ambito::Plaza(3)));
        assert_eq!(ambito_de(Puesto::Embajador, Some(3)), Ok(Ambito::Plaza(3)));
        assert_eq!(ambito_de(Puesto::Rey, None), Err(ErrorFirma::SinPlaza), "el Rey sin plaza donde residir no firma");
        assert_eq!(ambito_de(Puesto::Embajador, None), Err(ErrorFirma::SinPlaza));
        // El cargo local firma por su plaza, resida donde resida.
        assert_eq!(ambito_de(Puesto::General(4), Some(9)), Ok(Ambito::Plaza(4)));
        assert_eq!(ambito_de(Puesto::Gobernador(5), None), Ok(Ambito::Plaza(5)));
        assert_eq!(ambito_de(Puesto::MaestroCaravanas(6), None), Ok(Ambito::Plaza(6)));
    }

    #[test]
    fn despide_y_prorroga_el_rey_el_embajador_y_los_cargos_de_la_plaza_del_contrato_y_nadie_mas() {
        let c = contrato(Trabajo::Permanente, Objetivo::Faccion(1));
        assert!(gestiona(&[Puesto::Rey], &c));
        assert!(gestiona(&[Puesto::Embajador], &c));
        for puesto in [Puesto::General(4), Puesto::Gobernador(4), Puesto::MaestroCaravanas(4)] {
            assert!(gestiona(&[puesto], &c), "{puesto:?}: es de su plaza, sea cual sea el trabajo");
        }
        for puesto in [Puesto::General(5), Puesto::Gobernador(5), Puesto::MaestroCaravanas(5)] {
            assert!(!gestiona(&[puesto], &c), "{puesto:?}: el contrato es de otra plaza");
        }
        assert!(!gestiona(&[], &c), "sin cargos");
        assert!(gestiona(&[Puesto::General(5), Puesto::Embajador], &c), "basta uno");
    }

    #[test]
    fn un_plazo_de_dias_dura_dias_de_mundo() {
        assert_eq!(duracion(1), 86_400_000);
        assert_eq!(duracion(7), 7 * 86_400_000);
    }

    fn contrato(trabajo: Trabajo, objetivo: Objetivo) -> Contrato {
        Contrato {
            mercenario: 9,
            contratante: Contratante::Faccion(1),
            ambito: Ambito::Plaza(4),
            trabajo,
            objetivo,
            plazo: Some(3),
            firmado_por: 2,
            puesto_firma: Some(Puesto::Gobernador(4)),
            firmado_en: 100,
            vence: None,
            campamento_base: 0,
            orden: None,
            fin_aplazado: None,
            renombre: 0,
            cedido_a: None,
            devolucion_aplazada: false,
            retenido_hasta: None,
            juramentado: false,
        }
    }

    #[test]
    fn solo_el_servicio_personal_tiene_orden_inicial_y_la_da_quien_firmo_sin_rango() {
        let d = datos();
        let t = 5_000;
        let inicial = |trabajo, objetivo| orden_inicial(&d, &contrato(trabajo, objetivo), t);
        assert_eq!(inicial(Trabajo::Temporal, Objetivo::Faccion(1)), None, "el temporal de plaza entra disponible");
        assert_eq!(inicial(Trabajo::Permanente, Objetivo::Faccion(1)), None, "el permanente también");
        let contigo = Orden { tipo: TipoOrden::Unirse, objetivo: Objetivo::Heroe(2), dada_por: 2, puesto: None, dada_en: t, vence: None, unido: false };
        assert_eq!(inicial(Trabajo::ServicioPersonal, Objetivo::Heroe(2)), Some(contigo), "acompañar a su comandante, sin haber estado dentro todavía");
    }

    #[test]
    fn el_servicio_personal_es_temporal_y_nunca_permanente() {
        let d = datos();
        assert_eq!(renombre_del_plazo(&d, Trabajo::ServicioPersonal, Some(7)), Ok(d.plazo(7).expect("existe").renombre));
        assert_eq!(renombre_del_plazo(&d, Trabajo::ServicioPersonal, None), Err(ErrorFirma::PlazoInvalido), "no hay permanente personal");
        assert_eq!(d.trabajo(Trabajo::ServicioPersonal).objetivos, [ClaseObjetivo::Heroe]);
    }

    #[test]
    fn el_cedido_empieza_acompanando_a_su_comandante_y_al_volver_al_pool_queda_sin_orden() {
        let d = datos();
        let mut c = contrato(Trabajo::Permanente, Objetivo::Faccion(1));
        c.cedido_a = Some(7);
        let orden = orden_inicial(&d, &c, 5_000).expect("el cedido va con su comandante");
        assert_eq!((orden.tipo, orden.objetivo, orden.vence, orden.puesto), (TipoOrden::Unirse, Objetivo::Heroe(7), None, None));
        c.cedido_a = None;
        assert_eq!(orden_inicial(&d, &c, 5_000), None);
    }
}

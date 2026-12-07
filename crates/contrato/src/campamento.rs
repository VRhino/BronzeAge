//! El cambio parcial de un `CampamentoMercenarios` (2026-12-07, recorte de tráfico): el campamento visto desde dentro (`CAMPAMENTO`) viaja con **máscara de campos**, como la plaza
//! ([`crate::plaza`]): solo lo que cambió. Antes viajaba entero (unos 27 KB, casi todo el tablón) en cada compra, recluta o cambio de precio. En la `VISTA`, a quien ya lo tiene, [`sin_planta`]:
//! todo menos la planta, que no cambia nunca.

use crate::v1 as pb;

cambio_parcial!(CampamentoMercenarios, siempre: [version], campos: [
    posicion,
    origen,
    edificios,
    residentes_ids,
    eligieron_como_inicial,
    bandidos_en_ms,
    poblacion,
    mercado,
    fondos,
    creado_en_ms,
    repone_en_ms,
    contadores_mercado,
    presentes_ids,
    prestamos_ids,
    tropas_ofrecidas,
    cupo_diario,
    planta,
    trazado,
    empalizada,
    empalizada_puerta,
    precios_mercado,
    reclutables,
    tablon,
]);

/// La planta del campamento: presentación pura, siempre la misma para el mismo campamento (`CampamentoMercenarios.planta`).
const PLANTA: [&str; 4] = ["planta", "trazado", "empalizada", "empalizada_puerta"];

/// El campamento `ahora` para un cliente que ya lo tiene en su `VISTA`: la máscara de todos los campos salvo la planta, y el campamento sin ella.
pub fn sin_planta(ahora: pb::CampamentoMercenarios) -> (Vec<String>, pb::CampamentoMercenarios) {
    let campos = todos_los_campos().into_iter().filter(|c| !PLANTA.contains(&c.as_str())).collect();
    (campos, pb::CampamentoMercenarios { planta: Vec::new(), trazado: None, empalizada: Vec::new(), empalizada_puerta: Vec::new(), ..ahora })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn campamento() -> pb::CampamentoMercenarios {
        pb::CampamentoMercenarios {
            id: "camp-0".into(),
            version: 7,
            mercado: Some(pb::Cantidades { por_id: [("trigo".to_owned(), 5_000)].into() }),
            planta: vec![pb::Edificio { id: "camp-0-0".into(), ..Default::default() }],
            tablon: vec![pb::OfertaMercenario::default(); 3],
            ..Default::default()
        }
    }

    #[test]
    fn la_mascara_lleva_solo_lo_que_cambio_y_aplicada_deja_el_de_ahora() {
        let antes = campamento();
        let ahora = pb::CampamentoMercenarios { version: 8, mercado: Some(pb::Cantidades { por_id: [("trigo".to_owned(), 4_000)].into() }), ..antes.clone() };
        let (campos, datos) = mascara(&antes, &ahora).expect("cambió el mercado");
        assert_eq!(campos, ["version", "mercado"]);
        assert!(datos.tablon.is_empty() && datos.planta.is_empty(), "ni el tablón ni la planta viajan");
        let mut cliente = antes.clone();
        aplicar(&mut cliente, &datos, &campos);
        assert_eq!(cliente, ahora);
        assert!(mascara(&ahora, &pb::CampamentoMercenarios { version: 9, ..ahora.clone() }).is_none(), "la versión sola no es un cambio");
    }

    #[test]
    fn sin_planta_aplicado_sobre_el_que_tiene_deja_el_de_ahora() {
        let antes = campamento();
        let ahora = pb::CampamentoMercenarios { version: 8, eligieron_como_inicial: 3, ..antes.clone() };
        let (campos, datos) = sin_planta(ahora.clone());
        assert!(datos.planta.is_empty());
        let mut cliente = antes;
        aplicar(&mut cliente, &datos, &campos);
        assert_eq!(cliente, ahora);
    }
}

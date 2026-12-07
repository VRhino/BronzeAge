//! El cambio parcial de un `CampamentoMercenarios` (2026-12-07, recorte de tráfico): el campamento visto desde dentro (`CAMPAMENTO`) viaja con **máscara de campos**, como la plaza
//! ([`crate::plaza`]): solo lo que cambió. Antes viajaba entero (unos 27 KB, casi todo el tablón) en cada compra, recluta o cambio de precio. En la `VISTA` va
//! con la máscara genérica de [`crate::parcial`].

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
}

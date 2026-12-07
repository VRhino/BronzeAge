//! El cambio parcial de un `CampamentoMercenarios` (2026-12-07, recorte de tráfico): el campamento visto desde dentro (`CAMPAMENTO`) viaja con **máscara de campos**, como la plaza
//! ([`crate::plaza`]): solo lo que cambió. Antes viajaba entero (unos 27 KB, casi todo el tablón) en cada compra, recluta o cambio de precio.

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

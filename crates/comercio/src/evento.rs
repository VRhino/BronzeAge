use crate::encargo::Modo;
use crate::tipos::{AsentamientoId, CaravanaId, Carga, HeroeId, OrdenId};
use asentamiento::Recurso;
use base::{Instante, Mil};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotivoEncargo {
    Cumplido,
    Cancelado,
    DestinoPerdido,
    Detenido,
    Destruida,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evento {
    CaravanaConstruida { caravana: CaravanaId },
    CaravanaCarroAgregado { caravana: CaravanaId },
    CaravanaCarroMovido { caravana: CaravanaId },
    CaravanaPreparando { caravana: CaravanaId },
    CaravanaCancelada { caravana: CaravanaId },
    CaravanaEscoltaCedida { caravana: CaravanaId },
    CaravanaEscoltaRetirada { caravana: CaravanaId },
    CargaCaravanaAparcada { caravana: CaravanaId },
    CaravanaEnviadaAlOrigen { caravana: CaravanaId },
    CaravanaAnimalComprado { caravana: CaravanaId },
    CaravanaSale { caravana: CaravanaId },
    PeajePaso { caravana: CaravanaId, ciudad: AsentamientoId, oro: Mil, cobrado: Carga },
    CaravanaLlega { caravana: CaravanaId, destino: AsentamientoId, comision: Mil, recargo: Mil },
    CaravanaPerdida { caravana: CaravanaId },
    CaravanaVuelve { caravana: CaravanaId },
    EncargoDado { caravana: CaravanaId, destino: AsentamientoId, modo: Modo },
    CaravanaEspera { caravana: CaravanaId, plaza: AsentamientoId, falta: Carga },
    CaravanaCarga { caravana: CaravanaId, plaza: AsentamientoId, tomado: Carga, carros: u32, fin_paso: Instante },
    CaravanaDescarga { caravana: CaravanaId, plaza: AsentamientoId, entra: Carga, tirado: Mil, a_bordo: Mil, carros: u32, fin_paso: Instante },
    EncargoTerminado { caravana: CaravanaId, motivo: MotivoEncargo, volcado: Mil, perdido: Mil },
    OrdenColocada { orden: OrdenId },
    OrdenExpirada { orden: OrdenId },
    ComercioEnPlaza { orden: OrdenId, cantidad: Mil, entre_facciones: bool },
    MercenariosComprado { campamento: u32, heroe: HeroeId, recurso: Recurso, cantidad: Mil },
    MercenariosRepostado { campamento: u32, heroe: HeroeId, cantidad: Mil },
}

impl Evento {
    pub fn codigo(&self) -> &'static str {
        match self {
            Evento::CaravanaConstruida { .. } => "comercio.caravana_construida",
            Evento::CaravanaCarroAgregado { .. } => "comercio.caravana_carro_agregado",
            Evento::CaravanaCarroMovido { .. } => "comercio.caravana_carro_movido",
            Evento::CaravanaPreparando { .. } => "comercio.caravana_preparando",
            Evento::CaravanaCancelada { .. } => "comercio.caravana_cancelada",
            Evento::CaravanaEscoltaCedida { .. } => "comercio.caravana_escolta_cedida",
            Evento::CaravanaEscoltaRetirada { .. } => "comercio.caravana_escolta_retirada",
            Evento::CargaCaravanaAparcada { .. } => "comercio.carga_caravana_aparcada",
            Evento::CaravanaEnviadaAlOrigen { .. } => "comercio.caravana_enviada_al_origen",
            Evento::CaravanaAnimalComprado { .. } => "comercio.caravana_animal_comprado",
            Evento::CaravanaSale { .. } => "comercio.caravana_sale",
            Evento::PeajePaso { .. } => "comercio.peaje_paso",
            Evento::CaravanaLlega { .. } => "comercio.caravana_llega",
            Evento::CaravanaPerdida { .. } => "comercio.caravana_perdida",
            Evento::CaravanaVuelve { .. } => "comercio.caravana_vuelve",
            Evento::EncargoDado { .. } => "comercio.encargo_dado",
            Evento::CaravanaEspera { .. } => "comercio.caravana_espera",
            Evento::CaravanaCarga { .. } => "comercio.caravana_carga",
            Evento::CaravanaDescarga { .. } => "comercio.caravana_descarga",
            Evento::EncargoTerminado { .. } => "comercio.encargo_terminado",
            Evento::OrdenColocada { .. } => "mercado.orden_colocada",
            Evento::OrdenExpirada { .. } => "mercado.orden_expirada",
            Evento::ComercioEnPlaza { .. } => "mercado.comercio_en_plaza",
            Evento::MercenariosComprado { .. } => "mercenarios.comprado",
            Evento::MercenariosRepostado { .. } => "mercenarios.repostado",
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::COMERCIO;
    use std::collections::BTreeSet;

    fn todos() -> Vec<Evento> {
        let c = Carga::new();
        vec![
            Evento::CaravanaConstruida { caravana: 1 },
            Evento::CaravanaCarroAgregado { caravana: 1 },
            Evento::CaravanaCarroMovido { caravana: 1 },
            Evento::CaravanaPreparando { caravana: 1 },
            Evento::CaravanaCancelada { caravana: 1 },
            Evento::CaravanaEscoltaCedida { caravana: 1 },
            Evento::CaravanaEscoltaRetirada { caravana: 1 },
            Evento::CargaCaravanaAparcada { caravana: 1 },
            Evento::CaravanaEnviadaAlOrigen { caravana: 1 },
            Evento::CaravanaAnimalComprado { caravana: 1 },
            Evento::CaravanaSale { caravana: 1 },
            Evento::PeajePaso { caravana: 1, ciudad: 2, oro: 1, cobrado: c.clone() },
            Evento::CaravanaLlega { caravana: 1, destino: 2, comision: 0, recargo: 0 },
            Evento::CaravanaPerdida { caravana: 1 },
            Evento::CaravanaVuelve { caravana: 1 },
            Evento::EncargoDado { caravana: 1, destino: 2, modo: Modo::Ruta },
            Evento::CaravanaEspera { caravana: 1, plaza: 2, falta: c.clone() },
            Evento::CaravanaCarga { caravana: 1, plaza: 2, tomado: c.clone(), carros: 1, fin_paso: 0 },
            Evento::CaravanaDescarga { caravana: 1, plaza: 2, entra: c.clone(), tirado: 0, a_bordo: 0, carros: 1, fin_paso: 0 },
            Evento::EncargoTerminado { caravana: 1, motivo: MotivoEncargo::Cumplido, volcado: 0, perdido: 0 },
            Evento::OrdenColocada { orden: 1 },
            Evento::OrdenExpirada { orden: 1 },
            Evento::ComercioEnPlaza { orden: 1, cantidad: 1, entre_facciones: false },
            Evento::MercenariosComprado { campamento: 1, heroe: 1, recurso: Recurso::Cobre, cantidad: 1 },
            Evento::MercenariosRepostado { campamento: 1, heroe: 1, cantidad: 1 },
        ]
    }

    #[test]
    fn cada_evento_sale_con_su_codigo_y_sin_repetirse() {
        let codigos: Vec<_> = todos().iter().map(Evento::codigo).collect();
        assert_eq!(codigos.len(), 25);
        assert_eq!(codigos.iter().collect::<BTreeSet<_>>().len(), 25, "ningún código se repite");
        assert!(codigos.iter().all(|c| c.starts_with("comercio.") || c.starts_with("mercado.") || c.starts_with("mercenarios.")));
    }

    #[test]
    fn los_codigos_estan_escritos_en_el_documento() {
        for c in todos().iter().map(Evento::codigo) {
            let palabra = c.rsplit(['_', '.']).next().unwrap();
            assert!(COMERCIO.contains(palabra), "«{c}» no aparece en Comercio_Caravanas.md");
        }
    }
}

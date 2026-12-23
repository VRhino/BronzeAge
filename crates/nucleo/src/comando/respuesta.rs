use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detalle {
    Guerra { objetivo: u32, arrastre: Vec<u32> },
    Faltan { recursos: Vec<(Recurso, Mil)> },
    DisponibleEn { instante: Instante },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resultado {
    Aceptada,
    Rechazada { codigo: &'static str, mensaje: String, detalle: Option<Detalle> },
    SinCambios,
    Duplicada,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoCreado {
    Ejercito,
    Asentamiento,
    Heroe,
    Escuadra,
    Caravana,
    Convocatoria,
    CampamentoBandidos,
    Acuerdo,
    OrdenMercado,
    Pueblo,
    Avanzada,
    Cerco,
    Loadout,
    Parcela,
    Edificio { plaza: u64 },
    Recinto { plaza: u64 },
    Incorporacion { batalla: u64 },
    Mirada,
    Faccion,
    Propuesta,
    Aeda,
}

impl TipoCreado {
    pub(crate) fn tocadas(self, ids: &[u64]) -> Vec<(Clase, u64)> {
        let de = |c: Clase| ids.iter().map(|&i| (c, i)).collect();
        match self {
            TipoCreado::Ejercito => de(Clase::Ejercito),
            TipoCreado::Asentamiento => de(Clase::Asentamiento),
            TipoCreado::Heroe => de(Clase::Heroe),
            TipoCreado::Escuadra => de(Clase::Escuadra),
            TipoCreado::Caravana => de(Clase::Caravana),
            TipoCreado::Convocatoria => de(Clase::Convocatoria),
            TipoCreado::CampamentoBandidos => de(Clase::Bandidos),
            TipoCreado::Acuerdo => de(Clase::Acuerdo),
            TipoCreado::OrdenMercado => de(Clase::OrdenMercado),
            TipoCreado::Pueblo => de(Clase::Pueblo),
            TipoCreado::Avanzada => de(Clase::Avanzada),
            TipoCreado::Cerco => de(Clase::Cerco),
            TipoCreado::Faccion => de(Clase::Faccion),

            TipoCreado::Incorporacion { batalla } => vec![(Clase::Batalla, batalla)],
            TipoCreado::Edificio { plaza } | TipoCreado::Recinto { plaza } => vec![(Clase::Asentamiento, plaza)],
            TipoCreado::Loadout | TipoCreado::Parcela | TipoCreado::Mirada | TipoCreado::Propuesta | TipoCreado::Aeda => vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Respuesta {
    pub resultado: Resultado,
    pub version_tras: u64,
    pub creadas: Vec<u64>,
    pub tipo_creadas: Option<TipoCreado>,
}

impl Respuesta {
    pub(crate) fn rechazo(codigo: &'static str, mensaje: impl Into<String>, version: u64) -> Self {
        Self::rechazo_con(codigo, mensaje, version, None)
    }
    pub(crate) fn rechazo_con(codigo: &'static str, mensaje: impl Into<String>, version: u64, detalle: Option<Detalle>) -> Self {
        Self { resultado: Resultado::Rechazada { codigo, mensaje: mensaje.into(), detalle }, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn sin_cambios(version: u64) -> Self {
        Self { resultado: Resultado::SinCambios, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn duplicada(version: u64) -> Self {
        Self { resultado: Resultado::Duplicada, version_tras: version, creadas: vec![], tipo_creadas: None }
    }
    pub(crate) fn aceptada_con(version: u64, creadas: Vec<u64>, tipo: Option<TipoCreado>) -> Self {
        let tipo_creadas = tipo.filter(|_| !creadas.is_empty());
        Self { resultado: Resultado::Aceptada, version_tras: version, creadas, tipo_creadas }
    }
    pub fn aceptada(&self) -> bool {
        self.resultado == Resultado::Aceptada
    }
}

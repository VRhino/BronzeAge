use crate::lealtad::Lealtad;
use base::Instante;
use objetos::datos::Hueco;
use objetos::Pieza;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trabajo {
    Temporal,
    Permanente,
    ServicioPersonal,
}

impl Trabajo {
    pub const TODOS: [Trabajo; 3] = [Trabajo::Temporal, Trabajo::Permanente, Trabajo::ServicioPersonal];

    pub fn id(self) -> &'static str {
        match self {
            Trabajo::Temporal => "temporal",
            Trabajo::Permanente => "permanente",
            Trabajo::ServicioPersonal => "servicio_personal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objetivo {
    Plaza(u64),
    Pueblo(u64),
    Avanzada(u64),
    Caravana(u64),
    Bandidos(u64),
    Ejercito(u64),
    Convocatoria(u64),
    Faccion(u32),
    Heroe(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseObjetivo {
    Plaza,
    Pueblo,
    Avanzada,
    Caravana,
    Bandidos,
    Ejercito,
    Convocatoria,
    Faccion,
    Heroe,
}

impl ClaseObjetivo {
    pub fn desde_id(s: &str) -> Option<Self> {
        Some(match s {
            "plaza" => ClaseObjetivo::Plaza,
            "pueblo" => ClaseObjetivo::Pueblo,
            "avanzada" => ClaseObjetivo::Avanzada,
            "caravana" => ClaseObjetivo::Caravana,
            "bandidos" => ClaseObjetivo::Bandidos,
            "ejercito" => ClaseObjetivo::Ejercito,
            "convocatoria" => ClaseObjetivo::Convocatoria,
            "faccion" => ClaseObjetivo::Faccion,
            "heroe" => ClaseObjetivo::Heroe,
            _ => return None,
        })
    }
}

impl Objetivo {
    pub fn clase(&self) -> ClaseObjetivo {
        match self {
            Objetivo::Plaza(_) => ClaseObjetivo::Plaza,
            Objetivo::Pueblo(_) => ClaseObjetivo::Pueblo,
            Objetivo::Avanzada(_) => ClaseObjetivo::Avanzada,
            Objetivo::Caravana(_) => ClaseObjetivo::Caravana,
            Objetivo::Bandidos(_) => ClaseObjetivo::Bandidos,
            Objetivo::Ejercito(_) => ClaseObjetivo::Ejercito,
            Objetivo::Convocatoria(_) => ClaseObjetivo::Convocatoria,
            Objetivo::Faccion(_) => ClaseObjetivo::Faccion,
            Objetivo::Heroe(_) => ClaseObjetivo::Heroe,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoOrden {
    Guardar,
    Atacar,
    Unirse,
}

impl TipoOrden {
    pub fn desde_id(s: &str) -> Option<Self> {
        Some(match s {
            "guardar" => TipoOrden::Guardar,
            "atacar" => TipoOrden::Atacar,
            "unirse" => TipoOrden::Unirse,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puesto {
    Rey,
    Embajador,
    General(u64),
    Gobernador(u64),
    MaestroCaravanas(u64),
}

impl Puesto {
    pub fn rango(self) -> u8 {
        match self {
            Puesto::Rey => 4,
            Puesto::Embajador => 3,
            Puesto::General(_) | Puesto::Gobernador(_) => 2,
            Puesto::MaestroCaravanas(_) => 1,
        }
    }

    pub fn prioridad(self) -> (u8, bool) {
        (self.rango(), matches!(self, Puesto::General(_)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orden {
    pub tipo: TipoOrden,
    pub objetivo: Objetivo,
    pub dada_por: u64,
    pub puesto: Option<Puesto>,
    pub dada_en: Instante,
    pub vence: Option<Instante>,
    pub unido: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambito {
    Plaza(u64),
    Personal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    Plazo,
    Despido,
    PlazaPerdida,
    SinCiudadanos,
    FaccionPerdida,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Contratante {
    Faccion(u32),
    Heroe(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contrato {
    pub mercenario: u64,
    pub contratante: Contratante,
    pub ambito: Ambito,
    pub trabajo: Trabajo,
    pub objetivo: Objetivo,
    pub plazo: Option<u8>,
    pub firmado_por: u64,
    pub puesto_firma: Option<Puesto>,
    pub firmado_en: Instante,
    pub vence: Option<Instante>,
    pub campamento_base: u32,
    pub orden: Option<Orden>,
    pub fin_aplazado: Option<Fin>,
    pub renombre: u32,
    pub cedido_a: Option<u64>,
    pub devolucion_aplazada: bool,
    pub retenido_hasta: Option<Instante>,
    pub juramentado: bool,
}

impl Contrato {
    pub fn faccion(&self) -> Option<u32> {
        match self.contratante {
            Contratante::Faccion(f) => Some(f),
            Contratante::Heroe(_) => None,
        }
    }

    pub fn comandante(&self) -> Option<u64> {
        match self.contratante {
            Contratante::Heroe(h) => Some(h),
            Contratante::Faccion(_) => self.cedido_a,
        }
    }

    pub fn es_personal(&self) -> bool {
        matches!(self.contratante, Contratante::Heroe(_))
    }

    pub fn lo_paga(&self, heroe: u64, faccion: Option<u32>) -> bool {
        match self.contratante {
            Contratante::Faccion(f) => faccion == Some(f),
            Contratante::Heroe(h) => h == heroe,
        }
    }

    pub fn disponible_en(&self) -> Option<u64> {
        match self.ambito {
            Ambito::Plaza(p) if self.orden.is_none() && self.cedido_a.is_none() && self.fin_aplazado.is_none() => Some(p),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medalla {
    PalabraCumplida,
    CazadorDeBandidos,
    Muralla,
    BuenCamino,
    Campana,
    BienValorado,
    Leal,
}

impl Medalla {
    pub const TODAS: [Medalla; 7] = [Medalla::PalabraCumplida, Medalla::CazadorDeBandidos, Medalla::Muralla, Medalla::BuenCamino, Medalla::Campana, Medalla::BienValorado, Medalla::Leal];

    pub fn id(self) -> &'static str {
        match self {
            Medalla::PalabraCumplida => "palabra_cumplida",
            Medalla::CazadorDeBandidos => "cazador_de_bandidos",
            Medalla::Muralla => "muralla",
            Medalla::BuenCamino => "buen_camino",
            Medalla::Campana => "campana",
            Medalla::BienValorado => "bien_valorado",
            Medalla::Leal => "leal",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Historial {
    pub firmados: u32,
    pub terminados: u32,
    pub despidos: u32,
    pub buenas: u32,
    pub malas: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ficha {
    pub renombre: u32,
    pub rango: u8,
    pub premios: u8,
    pub contadores: BTreeMap<Medalla, u32>,
    pub grados: BTreeMap<Medalla, u8>,
    pub historial: Historial,
    pub leva_recibida: bool,
}

impl Ficha {
    pub fn nueva() -> Self {
        Ficha { rango: 1, ..Ficha::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oferta {
    pub campamento: u32,
    pub desde: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cesion {
    pub a: u64,
    pub por: u64,
    pub hasta: Instante,
    pub aceptada: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fijado {
    pub prestadas: BTreeMap<Hueco, Option<Pieza>>,
    pub loadout: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contigo {
    pub anadido: bool,
    pub previa: Option<Orden>,
    pub cita: Option<Instante>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eleccion {
    pub decide: u64,
    pub plaza: Option<u64>,
    pub candidatas: Vec<(Hueco, Pieza)>,
    pub vence: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terminado {
    pub firmado_por: u64,
    pub renombre: u32,
    pub palabra: bool,
    pub valorable_hasta: Instante,
    pub valorado: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Situacion {
    pub duena: Option<u32>,
    pub plaza: Option<u64>,
    pub cabeza: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoContratos {
    pub ofertas: BTreeMap<u64, Oferta>,
    pub contratos: BTreeMap<u64, Contrato>,
    pub fichas: BTreeMap<u64, Ficha>,
    pub esperas: BTreeMap<(u64, Contratante), Instante>,
    pub terminados: BTreeMap<(u64, Contratante), Terminado>,
    pub cesiones: BTreeMap<u64, Cesion>,
    pub mando: BTreeMap<u64, u32>,
    pub prioridad_sequito: BTreeMap<u64, Vec<u64>>,
    pub lealtad: BTreeMap<(u64, u64), Lealtad>,
    pub renovacion_auto: BTreeMap<u64, u8>,
    pub fijado: BTreeMap<u64, Fijado>,
    pub contigo: BTreeMap<u64, Contigo>,
    pub elecciones: BTreeMap<u64, Eleccion>,
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    #[ignore = "mide: la poda diferida de las esperas de recontrato"]
    fn mide_podar_las_esperas() {
        let mut estado = EstadoContratos { esperas: (0..20_000).map(|m| ((m, Contratante::Faccion(1)), 1_000)).collect(), ..Default::default() };
        let t = std::time::Instant::now();
        for ahora in 0..100 {
            estado.esperas.retain(|_, hasta| *hasta > std::hint::black_box(ahora));
        }
        println!("podar 20000 esperas sin vencidas: {:?}; {} bytes por entrada", t.elapsed() / 100, std::mem::size_of::<((u64, Contratante), Instante)>());
    }
}

//! Los tipos de los contratos de mercenarios (diseño §4 a §9): el contrato y su orden, la ficha de progresión, las ofertas del tablón y lo que el núcleo averigua del
//! mundo para validar una firma u orden ([`Situacion`]). Los guarda el núcleo tal cual en [`EstadoContratos`].

use crate::lealtad::Lealtad;
use base::Instante;
use objetos::datos::Hueco;
use objetos::Pieza;
use std::collections::BTreeMap;

/// Los trabajos de la tabla `TRABAJOS_MERCENARIOS` (§4). Un id de la tabla que no es uno de estos hace fallar la carga.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trabajo {
    /// El de plaza con plazo (1, 3 o 7 días): su objetivo es la Facción y entra sin orden (Mercenarios_Por_Contrato §4, 2026-12-12).
    Temporal,
    /// El que reside en una plaza y no tiene plazo: su objetivo es la Facción y entra sin orden.
    Permanente,
    /// El contrato personal de un héroe jugador, que entra en su Séquito (Mercenarios_Por_Contrato §3.4): su objetivo es el propio comandante.
    ServicioPersonal,
}

impl Trabajo {
    pub const TODOS: [Trabajo; 3] = [Trabajo::Temporal, Trabajo::Permanente, Trabajo::ServicioPersonal];

    /// El id de la tabla de datos.
    pub fn id(self) -> &'static str {
        match self {
            Trabajo::Temporal => "temporal",
            Trabajo::Permanente => "permanente",
            Trabajo::ServicioPersonal => "servicio_personal",
        }
    }
}

/// A qué apunta un contrato o una orden. `Caravana` cubre también el carro de acarreo de un pueblo, un encargo y una ruta: en el motor todo eso es una caravana (decisión 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objetivo {
    Plaza(u64),
    Pueblo(u64),
    Avanzada(u64),
    Caravana(u64),
    /// Un campamento de bandidos.
    Bandidos(u64),
    Ejercito(u64),
    Convocatoria(u64),
    Faccion(u32),
    /// Un héroe: el comandante de un servicio personal y lo que acompaña quien le sirve (`unirse` a su columna).
    Heroe(u64),
}

/// La clase de un [`Objetivo`], como la nombra la tabla de trabajos.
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
    /// El nombre de la tabla de datos.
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

/// Las tres órdenes de mando (§6.1; sin `ir_a` desde el 2026-12-12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipoOrden {
    Guardar,
    Atacar,
    Unirse,
}

impl TipoOrden {
    /// El nombre de la tabla de datos (la orden inicial de cada trabajo).
    pub fn desde_id(s: &str) -> Option<Self> {
        Some(match s {
            "guardar" => TipoOrden::Guardar,
            "atacar" => TipoOrden::Atacar,
            "unirse" => TipoOrden::Unirse,
            _ => return None,
        })
    }
}

/// El cargo con el que se firma o se ordena (§3, §6.5). Las variantes locales llevan su plaza. Quien firma u ordena no lo elige: el motor toma el de más rango que lo permita (decisión 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puesto {
    Rey,
    Embajador,
    General(u64),
    Gobernador(u64),
    MaestroCaravanas(u64),
}

impl Puesto {
    /// El rango entre órdenes (§6.5, decisión B): Rey 4, Embajador 3, General y Gobernador 2, Maestro de Caravanas 1.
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

/// Una orden de mando con su ciclo (§6.3): quién la dio, con qué puesto, cuándo y hasta cuándo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Orden {
    pub tipo: TipoOrden,
    pub objetivo: Objetivo,
    pub dada_por: u64,
    /// El cargo con el que se dio. `None` es la orden inicial del contrato, que no tiene rango: la sustituye cualquier cargo que alcance al mercenario (`dada_por` sigue siendo quien firmó). También
    /// van sin cargo las del comandante a su Séquito, que no tienen rango: solo él las da.
    pub puesto: Option<Puesto>,
    pub dada_en: Instante,
    /// `atacar`: caduca al llegar este instante (`plazoOrdenHoras`).
    pub vence: Option<Instante>,
    /// `unirse`: ya estuvo dentro de ese ejército o convocatoria; si sale, caduca.
    pub unido: bool,
}

/// De quién es un contrato (§5): de una plaza (de la del cargo local que lo firmó o, si lo firmó el Rey o el Embajador, de aquella donde reside quien firma; la del permanente, donde
/// reside) o, si es el servicio personal de un Séquito, de su comandante.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ambito {
    Plaza(u64),
    Personal,
}

/// Por qué acabó un contrato (§7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    Plazo,
    Despido,
    /// La plaza que lo firmó cayó o cambió de dueño.
    PlazaPerdida,
    /// No queda en la Facción ningún ciudadano sin marca.
    SinCiudadanos,
    /// El mercenario ya no es ciudadano de esa Facción, o la Facción ya no existe.
    FaccionPerdida,
}

/// Quién paga un contrato y quién le manda: una Facción, con sus cargos, o el héroe jugador que lo contrató para sí y lo lleva en su Séquito (Mercenarios_Por_Contrato §3.4). La espera de recontrato y la
/// valoración son de cada contratante.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Contratante {
    Faccion(u32),
    Heroe(u64),
}

/// Un contrato vigente. Hay uno como mucho por mercenario y su clave es el id del héroe (decisión 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contrato {
    pub mercenario: u64,
    pub contratante: Contratante,
    /// El contrato personal es `Personal`: no es de ninguna plaza.
    pub ambito: Ambito,
    pub trabajo: Trabajo,
    pub objetivo: Objetivo,
    /// Días de mundo; `None` en el permanente.
    pub plazo: Option<u8>,
    pub firmado_por: u64,
    /// El cargo con el que se firmó; `None` en el contrato personal, que firma el héroe sin cargo.
    pub puesto_firma: Option<Puesto>,
    pub firmado_en: Instante,
    /// Fin del plazo del temporal (se alarga al prorrogar); `None` en el permanente.
    pub vence: Option<Instante>,
    /// El campamento donde se firmó: adonde vuelve el permanente al acabar.
    pub campamento_base: u32,
    /// La orden vigente; `None`: el de plaza está disponible (§6.3).
    pub orden: Option<Orden>,
    /// El fin que espera a que acabe su batalla (§7, decisión C).
    pub fin_aplazado: Option<Fin>,
    /// Renombre ganado con este contrato y aún sin apuntar (el del temporal se apunta al acabar).
    pub renombre: u32,
    /// El comandante a cuyo Séquito está cedido este permanente de la Facción (Mercenarios_Por_Contrato §6.7): el contrato sigue siendo de la Facción, pero solo le ordena él.
    pub cedido_a: Option<u64>,
    /// La cesión acaba (revocada, devuelta o su comandante dejó la Facción) y espera a que acabe la batalla del cedido.
    pub devolucion_aplazada: bool,
    /// Venció el plazo del contrato personal y el mercenario sigue en el Séquito, retenido, hasta este instante: su comandante aún puede renovarlo (Mercenarios_Por_Contrato §3.5).
    pub retenido_hasta: Option<Instante>,
    /// El comandante lo juramentó (Mercenarios_Por_Contrato §3.5): el contrato personal no vence nunca (`vence` ausente, sin avisos, renovación ni retención) y solo acaba por despido o por lo que le pasa al mundo.
    pub juramentado: bool,
}

impl Contrato {
    /// La Facción que lo paga, si es de una Facción.
    pub fn faccion(&self) -> Option<u32> {
        match self.contratante {
            Contratante::Faccion(f) => Some(f),
            Contratante::Heroe(_) => None,
        }
    }

    /// Su comandante, si el mercenario va en un Séquito: el que lo paga, si es personal, o aquel a quien la Facción lo cedió.
    pub fn comandante(&self) -> Option<u64> {
        match self.contratante {
            Contratante::Heroe(h) => Some(h),
            Contratante::Faccion(_) => self.cedido_a,
        }
    }

    /// ¿Lo paga su comandante (un Séquito personal) y no una Facción? El cedido no: sigue siendo un permanente de la Facción.
    pub fn es_personal(&self) -> bool {
        matches!(self.contratante, Contratante::Heroe(_))
    }

    /// ¿Lo paga `heroe`, que es de la Facción `faccion` si tiene una? Un contrato de Facción lo paga cualquiera de ella (sus cargos); uno personal, solo su comandante.
    pub fn lo_paga(&self, heroe: u64, faccion: Option<u32>) -> bool {
        match self.contratante {
            Contratante::Faccion(f) => faccion == Some(f),
            Contratante::Heroe(h) => h == heroe,
        }
    }

    /// La plaza del pool donde está disponible: la de un contrato de plaza, no cedido, sin orden y sin el fin aplazado por una batalla (Mercenarios_Por_Contrato §6.3). `None` si no está disponible.
    pub fn disponible_en(&self) -> Option<u64> {
        match self.ambito {
            Ambito::Plaza(p) if self.orden.is_none() && self.cedido_a.is_none() && self.fin_aplazado.is_none() => Some(p),
            _ => None,
        }
    }
}

/// Las medallas (§9).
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

    /// El id de la tabla de datos.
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

/// Lo que se cuenta de los contratos de un mercenario, sin nombres (§10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Historial {
    pub firmados: u32,
    pub terminados: u32,
    pub despidos: u32,
    pub buenas: u32,
    pub malas: u32,
}

/// La progresión de un mercenario (§8, §9). Nace la primera vez que se ofrece y no se borra nunca.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ficha {
    pub renombre: u32,
    /// El rango más alto alcanzado (1 a 5); no baja aunque baje el renombre.
    pub rango: u8,
    /// Premios de tropa sin gastar: uno por rango alcanzado y uno por grado nuevo de medalla, acumulables.
    pub premios: u8,
    pub contadores: BTreeMap<Medalla, u32>,
    /// 1 bronce, 2 plata, 3 oro; nunca baja.
    pub grados: BTreeMap<Medalla, u8>,
    pub historial: Historial,
    /// Ya recibió la leva propia del rango 1.
    pub leva_recibida: bool,
}

impl Ficha {
    /// La ficha con la que nace: rango 1, sin renombre.
    pub fn nueva() -> Self {
        Ficha { rango: 1, ..Ficha::default() }
    }
}

/// Un mercenario ofrecido en el tablón de un campamento (§3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oferta {
    pub campamento: u32,
    pub desde: Instante,
}

/// Una propuesta de cesión de un permanente del pool a un ciudadano (Mercenarios_Por_Contrato §6.7). Dura hasta `hasta`; aceptada con el mercenario en batalla, reserva la plaza del comandante y se cumple al acabar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cesion {
    /// A quién se propone ceder: el futuro comandante.
    pub a: u64,
    /// Quién la propuso: el Rey o el Embajador de entonces.
    pub por: u64,
    pub hasta: Instante,
    /// Ya la aceptó `a`: la plaza está reservada y no caduca.
    pub aceptada: bool,
}

/// Lo que el comandante tiene fijado del equipo y del loadout de un mercenario de su Séquito: el mercenario no lo cambia hasta que el comandante lo suelte o acabe el contrato.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fijado {
    /// Los huecos con una pieza prestada del comandante (Mercenarios_Por_Contrato §3.7), cada uno con la pieza propia del mercenario que estaba ahí (`None`: el hueco estaba vacío): guardada aparte,
    /// sin mochila donde perderse, y puesta de nuevo al acabar el préstamo.
    pub prestadas: BTreeMap<Hueco, Option<Pieza>>,
    /// El loadout (el id de uno de los del mercenario) que el comandante eligió: el activo mientras esté fijado.
    pub loadout: Option<u64>,
}

/// Lo que el motor recuerda de un mercenario del Séquito con la orden «Contigo» (`unirse` a su comandante): si su comandante lo añadió al ejército que prepara y con qué orden estaba antes, y el instante de su
/// cita pendiente para reintentar seguirle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contigo {
    /// Su comandante lo añadió al ejército en preparación: al quitarlo vuelve a `previa`.
    pub anadido: bool,
    /// La orden que tenía cuando lo añadieron (`None`: ninguna); solo vale con `anadido`.
    pub previa: Option<Orden>,
    /// El instante de su única cita de seguimiento pendiente (`SucesoContrato::Seguir`): una cita con otro instante es vieja y se ignora.
    pub cita: Option<Instante>,
}

/// La pieza a elegir al completar un contrato (Mercenarios_Por_Contrato §3.7): una de las `candidatas`, de huecos distintos y del peor al mejor, la elige quien manda hasta `vence`; si no, se pone la primera, la del peor hueco.
/// Sobrevive al contrato, que ya acabó, por eso guarda quién decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eleccion {
    /// Quien manda al acabar el contrato: su comandante o, en un contrato de plaza, quien lo firmó.
    pub decide: u64,
    /// La plaza del contrato, si decide quien lo firmó: ha de seguir teniendo cargo sobre ella (`gestiona_ambito`) para elegir.
    pub plaza: Option<u64>,
    pub candidatas: Vec<(Hueco, Pieza)>,
    pub vence: Instante,
}

/// Un contrato acabado que aún se puede valorar (§8.2, duda 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terminado {
    pub firmado_por: u64,
    /// Lo que se apuntó al acabar (0 con despido, y en el permanente, que apunta al ganarlo).
    pub renombre: u32,
    /// Ese contrato contó Palabra cumplida (acabó por su plazo): una mala valoración se la quita.
    pub palabra: bool,
    pub valorable_hasta: Instante,
    pub valorado: bool,
}

/// Lo que el núcleo averigua del objetivo de una firma u orden para que las reglas puras decidan (el crate no ve el mundo).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Situacion {
    /// La Facción dueña; `None` en bandidos.
    pub duena: Option<u32>,
    /// La plaza de la que cuelga: la plaza misma, la madre de un pueblo o una avanzada, el origen de una caravana.
    pub plaza: Option<u64>,
    /// Convocatoria o ejército: quien la convocó o lo lidera.
    pub cabeza: Option<u64>,
}

/// Todo el estado de los contratos que guarda el núcleo. `esperas` y `terminados` se podan de lo vencido al insertar, no al leer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoContratos {
    /// Por héroe.
    pub ofertas: BTreeMap<u64, Oferta>,
    /// Por mercenario.
    pub contratos: BTreeMap<u64, Contrato>,
    /// Por héroe; nace al primer ofrecimiento.
    pub fichas: BTreeMap<u64, Ficha>,
    /// (mercenario, contratante) → hasta cuándo no se le puede recontratar tras un despido.
    pub esperas: BTreeMap<(u64, Contratante), Instante>,
    /// (mercenario, contratante) → el último contrato acabado, mientras se puede valorar.
    pub terminados: BTreeMap<(u64, Contratante), Terminado>,
    /// Por mercenario: su propuesta de cesión abierta, como mucho una.
    pub cesiones: BTreeMap<u64, Cesion>,
    /// Por comandante: su XP de Mando (§8.4), desde la primera que gana. Nunca baja.
    pub mando: BTreeMap<u64, u32>,
    /// Por comandante: el orden en que fijó los mercenarios de su Séquito (Mercenarios_Por_Contrato §3.4). Sin él, o para los que no nombra, van por id.
    pub prioridad_sequito: BTreeMap<u64, Vec<u64>>,
    /// Por (comandante, mercenario): su lealtad (§8.5). Se conserva al acabar el contrato y no baja por inactividad.
    pub lealtad: BTreeMap<(u64, u64), Lealtad>,
    /// Por mercenario con contrato personal: los días del plazo con que se renueva solo al vencer (§3.5). Apagada, sin entrada.
    pub renovacion_auto: BTreeMap<u64, u8>,
    /// Por mercenario: lo que su comandante tiene fijado de su equipo y su loadout (Mercenarios_Por_Contrato §3.7). Sin entrada, nada.
    pub fijado: BTreeMap<u64, Fijado>,
    /// Por mercenario del Séquito con la orden «Contigo»: lo que el motor recuerda para que siga a su comandante. Sin entrada, nada.
    pub contigo: BTreeMap<u64, Contigo>,
    /// Por mercenario: la pieza que quien manda está eligiendo tras completar un contrato. Sin entrada, nada.
    pub elecciones: BTreeMap<u64, Eleccion>,
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    #[ignore = "mide: la poda diferida de las esperas de recontrato"]
    fn mide_podar_las_esperas() {
        let mut estado = EstadoContratos::default();
        estado.esperas = (0..20_000).map(|m| ((m, Contratante::Faccion(1)), 1_000)).collect();
        let t = std::time::Instant::now();
        for ahora in 0..100 {
            estado.esperas.retain(|_, hasta| *hasta > std::hint::black_box(ahora));
        }
        println!("podar 20000 esperas sin vencidas: {:?}; {} bytes por entrada", t.elapsed() / 100, std::mem::size_of::<((u64, Contratante), Instante)>());
    }
}

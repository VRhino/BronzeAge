//! El comercio estático dentro del núcleo (Comercio_Caravanas §4, §8, §12): trueques, órdenes del mercado de una plaza, mostrador y
//! reputación entre Facciones, con sus plazos como eventos de la cola. Las reglas puras viven en el crate `comercio`; aquí están el estado,
//! el reloj, la autorización provisional y el traslado de los sucesos a eventos y versiones del núcleo. La flota de caravanas y los cierres
//! por ruina o conquista están en [`flota`](super::flota); su viaje y el reparto, en [`viaje`](super::viaje); el mercado de los
//! campamentos de mercenarios, en [`mercenarios`](super::mercenarios).
//!
//! # Los plazos
//! Un trueque, una orden y el fin de preparación de una caravana son eventos `Carga::Comercio` de prioridad 6, ligados a la generación de
//! su entidad (clave con etiqueta, `estado_comercio`): contestar, cancelar o cerrar la entidad sube la generación y el evento viejo se
//! descarta al salir. Dentro del mismo instante el orden es llegadas, fin de preparación, caducidades y reparto (`SucesoComercio::rango`):
//! un evento de rango `r` se reprograma `r` veces en ese instante, de modo que sale detrás de los de rango menor que ya estaban en la cola.
//!
//! # La reputación
//! Es un ritmo por Facción (`comercio::reputacion`). Tras cada cambio se recalcula su cita (prioridad 9): el cruce del 0 por debajo (se
//! reancla) o la salida del umbral bajo `umbralBajoParaComision`, que deja de pagar el recargo de la comisión.
//!
//! # La tabla de precios
//! El precio de referencia de cada recurso (§3.1) sale del stock de todas las plazas del mundo. No se suma en cada orden, entrega o compra: se lee de una
//! tabla (`Estado::precios`) que se rehace en un plazo **global** de la cola (`Carga::Precios`, entidad `entidad_precios`, prioridad 10) a un minuto de que
//! se arme. Se arma como el de los títulos, cuando pasa algo en el mundo y no hay otro pendiente, y la primera vez calcula ya la tabla; si pasó algo mientras estaba pendiente, al
//! vencer se rearma solo (cada minuto mientras el mundo se mueva, ninguno con el mundo quieto). Un precio va así hasta
//! un minuto por detrás del stock (decisión del autor del 2026-10-27: el coste no depende de cuántos lo miren).
//!
//! # Política de versión
//! Una orden aceptada cierra versión (como el resto). Los plazos cierran versión porque emiten hechos (`trueque_expirado`,
//! `orden_expirada`...); una reputación que sube o baja sola no.

use super::*;
use crate::estado::{entidad_precios, Asentamiento, CitaReputacion, SucesoComercio, PRIO_COMERCIO, PRIO_PRECIOS, PRIO_REPUTACION};
use base::MS_POR_MINUTO;
use std::borrow::Cow;
use crate::estado_comercio::{entidad_orden, entidad_reputacion, entidad_trueque, id_de_entidad, EstadoComercio};
use asentamiento::catalogo::Tipo;
use asentamiento::Recurso;
use cola::Clave;
use comercio::encargo::Modo;
use comercio::entrega::{entregar, DatosEntrega, ResultadoEntrega};
use comercio::evento::{Evento as EventoComercio, MotivoEncargo};
use comercio::flota::{cupos, Cupos, FactoresPolitica};
use comercio::flujo::Cuenta;
use comercio::mostrador::{comerciar, Carro, ContextoMostrador, ErrorMostrador, Trato};
use comercio::orden_mercado::{ErrorOrden, EstadoOrden, OrdenMercado, TipoOrden};
use comercio::precio::{acunado_externo, ContextoComision, TablaPrecios};
use comercio::reputacion::Suceso;
use comercio::trueque::{podar, AcuerdoTrueque, ErrorTrueque, Vencimiento};
use comercio::{total, Carga as Mercancia, Lado};

/// Los ids de plaza del crate `comercio` son `u32`; los del núcleo, `u64` de un contador que no llega a ese tope.
pub(super) fn id32(id: u64) -> u32 {
    id as u32
}

/// El nivel interno del Mercado activo de la plaza (`edificiosPorTipoYEstado(…, 'mercado')[0]`), si lo hay.
pub(super) fn nivel_mercado(a: &Asentamiento) -> Option<u8> {
    a.economia.edificios.iter().find(|e| e.tipo == Tipo::Mercado && e.activo()).map(|e| e.nivel_interno)
}

/// Lo que puede tener apartado la plaza para sus órdenes de mercado de cada sentido (milésimas): lo que da su Mercado activo, 0 sin él. Son dos espacios
/// espejo, cada uno de este tamaño: el de mercancía (ventas) y el de oro (compras).
fn espacio_de_comercio(a: &Asentamiento, catalogo: &asentamiento::catalogo::Catalogo) -> Mil {
    nivel_mercado(a).and_then(|n| catalogo.tipo(Tipo::Mercado).nivel(n)).map_or(0, |n| n.espacio_comercio)
}

fn rechazo_de_trueque(e: ErrorTrueque) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorTrueque::MismoAsentamiento => (TRUEQUE_MISMO_ASENTAMIENTO, "un trueque necesita dos asentamientos distintos"),
        ErrorTrueque::LadoVacio => (TRUEQUE_LADO_VACIO, "cada lado del trueque necesita al menos una línea"),
        ErrorTrueque::CantidadNoPositiva => (TRUEQUE_CANTIDAD_NO_POSITIVA, "las cantidades del trueque deben ser mayores que cero"),
        ErrorTrueque::CantidadExcesiva => (TRUEQUE_CANTIDAD_EXCESIVA, "ninguna línea del trueque puede pasar de 50.000: lo más que lleva de una vez la flota de una plaza"),
        ErrorTrueque::RecursoRepetido => (TRUEQUE_RECURSO_REPETIDO, "un lado del trueque no puede repetir recurso"),
        ErrorTrueque::NoAutorizado => (NO_AUTORIZADO, "el comercio de la plaza es de su Tesorero o su Gobernador, residente y dentro"),
        ErrorTrueque::NoEstaPropuesto => (TRUEQUE_NO_ESTA_PROPUESTO, "el trueque ya no está pendiente de respuesta"),
        ErrorTrueque::PropuestaVencida => (TRUEQUE_PROPUESTA_VENCIDA, "el plazo para contestar ya venció"),
    }
}

fn rechazo_de_orden(e: ErrorOrden) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorOrden::NoAutorizado => (NO_AUTORIZADO, "el Mercado de la plaza es de su Tesorero o su Gobernador, residente y dentro o con su columna a la puerta"),
        ErrorOrden::SinMercado => (MERCADO_SIN_MERCADO, "la plaza no tiene un Mercado activo"),
        ErrorOrden::CantidadNoPositiva => (ORDEN_CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero"),
        ErrorOrden::CantidadExcesiva => (ORDEN_CANTIDAD_EXCESIVA, "la cantidad no puede pasar de 50.000: lo más que lleva de una vez la flota de una plaza"),
        ErrorOrden::SinStock => (ORDEN_SIN_STOCK, "el almacén no tiene esa cantidad para vender"),
        ErrorOrden::SinOro => (ORDEN_SIN_ORO, "el almacén no tiene el oro que cuesta la compra"),
        ErrorOrden::RecursoOro => (ORDEN_RECURSO_ORO, "el oro no se comercia en el mercado"),
        ErrorOrden::PrecioNoPositivo => (ORDEN_PRECIO_NO_POSITIVO, "el precio debe ser mayor que cero"),
        ErrorOrden::SinEspacio => (ORDEN_SIN_ESPACIO, "lo que aparta la orden no cabe en el espacio de comercio del Mercado"),
        ErrorOrden::Repetida => (ORDEN_REPETIDA, "la plaza ya tiene una orden activa de ese recurso y sentido: cancélala para poner otra"),
    }
}

fn rechazo_de_mostrador(e: ErrorMostrador) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorMostrador::NoEsLider => (MOSTRADOR_NO_ES_LIDER, "solo el Líder de la columna comercia en el mostrador"),
        ErrorMostrador::OrdenAjena => (MOSTRADOR_ORDEN_AJENA, "la orden no es de esa plaza"),
        ErrorMostrador::OrdenNoActiva => (ORDEN_NO_ACTIVA, "la orden ya no está activa"),
        ErrorMostrador::OrdenCaducada => (MOSTRADOR_ORDEN_CADUCADA, "la orden ya caducó"),
        ErrorMostrador::FueraDeLaPuerta => (MOSTRADOR_FUERA_DE_LA_PUERTA, "la columna no está en la puerta de la plaza"),
        ErrorMostrador::SinMercado => (MERCADO_SIN_MERCADO, "la plaza no tiene un Mercado activo"),
        ErrorMostrador::CantidadNoPositiva => (MOSTRADOR_CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero"),
        ErrorMostrador::PrecioNoPositivo => (MOSTRADOR_PRECIO_NO_POSITIVO, "la comisión se come el precio: la orden no se liquida"),
        ErrorMostrador::NadaQueServir => (MOSTRADOR_NADA_QUE_SERVIR, "no se puede servir nada: faltan existencias, oro o sitio"),
    }
}

/// Los `datos` de un hecho de comercio (enteros, como el resto de eventos del núcleo).
fn datos_de(ev: &EventoComercio) -> Vec<(&'static str, i64)> {
    use EventoComercio::*;
    match ev {
        TruequePropuesto { acuerdo } | TruequeAceptado { acuerdo } | TruequeRechazado { acuerdo } | TruequeRetirado { acuerdo } | TruequeExpirado { acuerdo } => vec![("acuerdo", *acuerdo as i64)],
        TruequeCumplido { acuerdo, entre_facciones, intercambiado } => {
            let mut d = vec![("acuerdo", *acuerdo as i64), ("entreFacciones", *entre_facciones as i64)];
            d.extend(intercambiado.iter().map(|(r, n)| (r.nombre(), *n)));
            d
        }
        TruequeCancelado { acuerdo, socia } => vec![("acuerdo", *acuerdo as i64), ("socia", *socia as i64)],
        CaravanaConstruida { caravana }
        | CaravanaCarroAgregado { caravana }
        | CaravanaCarroMovido { caravana }
        | CaravanaPreparando { caravana }
        | CaravanaCancelada { caravana }
        | CaravanaEscoltaCedida { caravana }
        | CaravanaEscoltaRetirada { caravana }
        | CargaCaravanaAparcada { caravana }
        | CaravanaEnviadaAlOrigen { caravana }
        | CaravanaAnimalComprado { caravana }
        | CaravanaSale { caravana }
        | CaravanaPerdida { caravana }
        | CaravanaVuelve { caravana } => vec![("caravana", *caravana as i64)],
        CaravanaReserva { caravana, reservada } => vec![("caravana", *caravana as i64), ("reservada", *reservada as i64)],
        PeajePaso { caravana, ciudad, oro, cobrado } => {
            let mut d = vec![("caravana", *caravana as i64), ("ciudad", *ciudad as i64), ("oroPagado", *oro)];
            d.extend(cobrado.iter().map(|(r, n)| (r.nombre(), *n)));
            d
        }
        EncargoDado { caravana, destino, modo } => vec![("caravana", *caravana as i64), ("destino", *destino as i64), ("modo", match modo {
            Modo::Ruta => 0,
            Modo::Envio => 1,
        })],
        CaravanaEspera { caravana, plaza, falta } => {
            let mut d = vec![("caravana", *caravana as i64), ("plaza", *plaza as i64)];
            d.extend(falta.iter().map(|(r, n)| (r.nombre(), *n)));
            d
        }
        CaravanaCarga { caravana, plaza, tomado, carros, fin_paso } => {
            let mut d = vec![("caravana", *caravana as i64), ("plaza", *plaza as i64)];
            d.extend(tomado.iter().map(|(r, n)| (r.nombre(), *n)));
            d.extend([("carros", *carros as i64), ("finPaso", *fin_paso)]);
            d
        }
        CaravanaDescarga { caravana, plaza, entra, tirado, a_bordo, carros, fin_paso } => {
            let mut d = vec![("caravana", *caravana as i64), ("plaza", *plaza as i64)];
            d.extend(entra.iter().map(|(r, n)| (r.nombre(), *n)));
            d.extend([("tirado", *tirado), ("aBordo", *a_bordo), ("carros", *carros as i64), ("finPaso", *fin_paso)]);
            d
        }
        EncargoTerminado { caravana, motivo, volcado, perdido } => vec![
            ("caravana", *caravana as i64),
            ("motivo", match motivo {
                MotivoEncargo::Cumplido => 0,
                MotivoEncargo::Cancelado => 1,
                MotivoEncargo::DestinoPerdido => 2,
                MotivoEncargo::Destruida => 3,
                MotivoEncargo::Detenido => 4,
            }),
            ("volcado", *volcado),
            ("perdido", *perdido),
        ],
        CaravanaLlega { caravana, destino, comision, recargo } => vec![("caravana", *caravana as i64), ("destino", *destino as i64), ("comision", *comision), ("recargo", *recargo)],
        EntregaEscoltada { acuerdo, caravana } => vec![("acuerdo", *acuerdo as i64), ("caravana", *caravana as i64)],
        OrdenColocada { orden } | OrdenExpirada { orden } => vec![("orden", *orden as i64)],
        ComercioEnPlaza { orden, cantidad, entre_facciones } => vec![("orden", *orden as i64), ("cantidad", *cantidad), ("entreFacciones", *entre_facciones as i64)],
        MercenariosComprado { campamento, heroe, recurso, cantidad } => vec![("campamento", *campamento as i64), ("heroe", *heroe as i64), ("recurso", crate::codec_economia::recurso_a_u8(*recurso) as i64), ("cantidad", *cantidad)],
        MercenariosRepostado { campamento, heroe, cantidad } => vec![("campamento", *campamento as i64), ("heroe", *heroe as i64), ("cantidad", *cantidad)],
    }
}

impl Nucleo {
    /// Lo que se puede estar del **borde** de una plaza, un pueblo, una avanzada o un campamento para estar a su puerta (`MOVIMIENTO.radioPuerta`: 1 desde el
    /// 2026-11-23, medido desde el contorno; antes 2 desde el centro; Movimiento_Ejercitos §14). Ver [`Nucleo::a_la_puerta`].
    pub(super) fn radio_puerta(&self) -> Mil {
        self.estado.reglas.economia.militar.movimiento.radio_puerta
    }

    // ───────────────────────────── Consultas ─────────────────────────────

    /// Un trueque por id (también los terminados que aún no se podaron).
    pub fn acuerdo(&self, id: u64) -> Option<&AcuerdoTrueque> {
        self.estado.comercio.acuerdo(id)
    }

    /// Los trueques en los que participa la plaza, en orden de id.
    pub fn acuerdos_de(&self, plaza: u64) -> Vec<&AcuerdoTrueque> {
        self.estado.comercio.acuerdos.iter().filter(|a| a.a as u64 == plaza || a.b as u64 == plaza).collect()
    }

    /// El libro de órdenes de mercado de todas las plazas: las en pie y el historial de las cerradas.
    pub fn libro_ordenes(&self) -> &comercio::orden_mercado::LibroOrdenes {
        &self.estado.comercio.libro
    }

    /// El escaparate de una plaza: las órdenes que se pueden tomar ahora. Solo lo ve quien está en su puerta: `presente` lo comprueba quien
    /// llama (la proyección de cada jugador, con su columna), y sin él la lista sale vacía.
    pub fn escaparate(&self, plaza: u64, presente: bool) -> Vec<&OrdenMercado> {
        if !presente {
            return Vec::new();
        }
        self.estado.comercio.libro.escaparate(id32(plaza), self.estado.ahora)
    }

    /// La reputación de una Facción ahora (ppm de punto: 1 punto = 1.000.000; de −100 a +100 puntos; 0 si no consta). Es un número por Facción, no
    /// una relación entre dos (Comercio_Caravanas §15).
    pub fn reputacion(&self, faccion: u32) -> i64 {
        self.estado.comercio.reputacion_en(faccion, self.estado.ahora)
    }

    /// El carro (`suministro`) de una columna.
    pub fn suministro(&self, ejercito: u64) -> Mercancia {
        self.estado.ejercitos.get(&ejercito).map(|e| e.columna.carga.clone()).unwrap_or_default()
    }

    /// Los cupos de la flota de la plaza (Mercado activo y políticas): `None` si la plaza no existe.
    pub fn cupos_de_flota(&self, plaza: u64) -> Option<Cupos> {
        self.estado.asentamientos.get(&plaza).map(|a| self.cupos_de(a))
    }

    /// Los espacios de comercio de la plaza `id` (la ficha del cliente): `(mercancía usada, oro usado, total de cada uno)`, en milésimas. Usado es lo que tienen apartado
    /// sus ventas o sus compras activas; total, lo que da su Mercado a cada espacio.
    pub(crate) fn espacio_de_comercio_de(&self, id: u64) -> (Mil, Mil, Mil) {
        let libro = &self.estado.comercio.libro;
        (libro.apartado_de(id32(id), TipoOrden::Venta), libro.apartado_de(id32(id), TipoOrden::Compra), espacio_de_comercio(&self.estado.asentamientos[&id], &self.estado.reglas.economia.datos.catalogo))
    }

    // ───────────────────────────── Ayudas ─────────────────────────────

    pub(super) fn plaza_o_rechazo(&self, id: u64) -> Result<&Asentamiento, Respuesta> {
        self.estado.asentamientos.get(&id).ok_or_else(|| Respuesta::rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(id), self.estado.version))
    }

    pub(super) fn factores_de(&self, a: &Asentamiento) -> FactoresPolitica {
        FactoresPolitica::de(&a.economia.politicas, &self.estado.reglas.economia.datos.politicas)
    }

    pub(super) fn cupos_de(&self, a: &Asentamiento) -> Cupos {
        let e = &self.estado.reglas.economia;
        let albergue = a.economia.edificios.iter().find(|e| e.tipo == Tipo::AlbergueCaravanas && e.activo()).map(|e| e.nivel_interno);
        cupos(&e.datos.catalogo, &e.comercio.flota, nivel_mercado(a), albergue, &self.factores_de(a))
    }

    /// Emite un hecho de comercio con el código del documento (§12) y sus datos; `extra` añade cifras que la variante no lleva.
    pub(super) fn emitir_comercio(&mut self, t: Instante, ev: EventoComercio, plazas: Vec<u64>, extra: &[(&'static str, i64)]) {
        let mut datos = datos_de(&ev);
        datos.extend_from_slice(extra);
        self.emitir_propio(t, ev.codigo(), plazas, datos);
    }

    /// Un hecho del núcleo que el documento de comercio no nombra (reputación, experiencia, administración...).
    pub(super) fn emitir_propio(&mut self, t: Instante, codigo: &'static str, plazas: Vec<u64>, datos: Vec<(&'static str, i64)>) {
        self.emitir_nombrando(t, codigo, plazas, vec![], datos);
    }

    /// Como [`Nucleo::emitir_propio`], nombrando además a `heroes`: los de una columna que acaba de desarmarse para entrar en un lugar ya no la tienen, y sin esto no lo oirían.
    pub(super) fn emitir_nombrando(&mut self, t: Instante, codigo: &'static str, plazas: Vec<u64>, heroes: Vec<u64>, datos: Vec<(&'static str, i64)>) {
        let punto = plazas.first().and_then(|p| self.estado.asentamientos.get(p)).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: plazas, punto, heroes, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    /// Programa un plazo de comercio con la generación vigente de su entidad.
    pub(super) fn programar_comercio(&mut self, en: Instante, entidad: u64, suceso: SucesoComercio) {
        let clave = self.estado.generaciones.clave(entidad);
        self.estado.cola.programar(en, PRIO_COMERCIO, clave, Carga::Comercio { suceso, aplazos: 0 });
    }

    /// Invalida los plazos programados de una entidad de comercio.
    pub(super) fn invalidar_comercio(&mut self, entidad: u64) {
        self.estado.generaciones.subir(entidad);
    }

    /// Los ids de todas las órdenes del libro, en pie o en el historial.
    pub(super) fn ordenes_del_libro(&self) -> std::collections::BTreeSet<u64> {
        let libro = &self.estado.comercio.libro;
        libro.ordenes.iter().chain(&libro.historial).map(|o| o.id).collect()
    }

    /// Anota en el registro de cambios las órdenes dadas y las que estaban en el libro (`antes`) y ya no están (podadas del historial).
    fn anotar_ordenes_cambiadas(&mut self, antes: &std::collections::BTreeSet<u64>, cambiadas: &[u64]) {
        let ahora = self.ordenes_del_libro();
        self.tr.tocar_todos(Clase::OrdenMercado, antes.difference(&ahora).copied().chain(cambiadas.iter().copied()));
    }

    /// `podarAcuerdosTerminados` (§4.7): se hace al tocar los trueques, no en cada paso (no hay tick).
    // Regla (el autor, 2026-10-27): la poda es perezosa (al proponer, vencer o cerrar un trueque); solo cambia cuánto se conservan los terminados en memoria.
    fn podar_trueques(&mut self, t: Instante) {
        let cr = self.estado.reglas.economia.comercio.clone();
        let EstadoComercio { acuerdos, flota, .. } = &mut self.estado.comercio;
        let antes: Vec<u64> = acuerdos.iter().map(|a| a.id).collect();
        podar(acuerdos, &cr, t, |id| flota.iter().any(|c| c.origen_acuerdo.is_some_and(|(a, _)| a == id)));
        let podados: Vec<u64> = antes.into_iter().filter(|&id| acuerdos.binary_search_by_key(&id, |a| a.id).is_err()).collect();
        self.tr.tocar_todos(Clase::Acuerdo, podados);
    }

    // ───────────────────────────── Reputación ─────────────────────────────

    /// Aplica un suceso de reputación a una Facción, reprograma su cita y emite el hecho (y el aviso si entra en el umbral bajo).
    pub(super) fn aplicar_reputacion(&mut self, t: Instante, faccion: u32, suceso: Suceso) {
        let cr = self.estado.reglas.economia.comercio.clone();
        let rep = self.estado.comercio.reputacion.entry(faccion).or_insert_with(|| comercio::reputacion::Reputacion::nueva(t));
        let antes = rep.valor_en(t);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        rep.aplicar(&cr.reputacion, t, suceso);
        let despues = rep.valor_en(t);
        let umbral = cr.reputacion.umbral_bajo_para_comision;
        self.emitir_propio(t, "reputacion.cambio", vec![], vec![("faccion", faccion as i64), ("delta", despues - antes), ("valor", despues)]);
        if antes > umbral && despues <= umbral {
            self.emitir_propio(t, "reputacion.umbral_bajo", vec![], vec![("faccion", faccion as i64), ("entra", 1), ("valor", despues)]);
        }
        self.programar_reputacion(faccion, t);
    }

    /// Recalcula la cita de la reputación de una Facción desde `t`: la anterior se invalida y se programa la próxima, si hay. Solo hay umbral bajo (−40): se
    /// anuncian el cruce del 0 y la entrada y salida del −40 (Comercio_Caravanas §15).
    pub(super) fn programar_reputacion(&mut self, faccion: u32, t: Instante) {
        // La llegada lenta de los Aedas residentes depende de la reputación (6E): las plazas de la Facción que esperan miran otra vez su cita.
        self.reputacion_de_residentes(faccion, t);
        let entidad = entidad_reputacion(faccion);
        self.estado.generaciones.subir(entidad);
        let umbral = self.estado.reglas.economia.comercio.reputacion.umbral_bajo_para_comision;
        let Some(rep) = self.estado.comercio.reputacion.get(&faccion) else { return };
        let cero = rep.proximo_cambio(t).map(|c| (c, CitaReputacion::CruceDeCero));
        let salida = if rep.esta_bajo(umbral, t) { rep.cruce_de(umbral + 1, t).map(|c| (c, CitaReputacion::SalidaDelUmbral)) } else { None };
        let proxima = match (cero, salida) {
            (Some(a), Some(b)) => Some(if b.0 <= a.0 { b } else { a }),
            (a, b) => a.or(b),
        };
        if let Some((en, cita)) = proxima {
            let clave = self.estado.generaciones.clave(entidad);
            self.estado.cola.programar(en, PRIO_REPUTACION, clave, Carga::Reputacion(cita));
        }
    }

    /// Vence la cita de la reputación de una Facción (la entidad del evento).
    pub(super) fn cita_de_reputacion(&mut self, entidad: u64, cita: CitaReputacion, t: Instante) {
        let faccion = id_de_entidad(entidad) as u32;
        let cr = self.estado.reglas.economia.comercio.clone();
        let Some(rep) = self.estado.comercio.reputacion.get_mut(&faccion) else { return };
        let valor = rep.valor_en(t);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        rep.reanclar(&cr.reputacion, t);
        if cita == CitaReputacion::SalidaDelUmbral {
            self.emitir_propio(t, "reputacion.umbral_bajo", vec![], vec![("faccion", faccion as i64), ("entra", 0), ("valor", valor)]);
        }
        self.programar_reputacion(faccion, t);
    }

    // ───────────────────────────── Plazos ─────────────────────────────

    /// Vence un plazo de comercio. Antes de actuar deja pasar a los eventos del mismo instante de rango menor (ver el módulo).
    pub(super) fn comercio_vence(&mut self, clave: Clave, suceso: SucesoComercio, aplazos: u8, t: Instante) {
        if aplazos < suceso.rango() {
            self.estado.cola.programar(t, PRIO_COMERCIO, clave, Carga::Comercio { suceso, aplazos: aplazos + 1 });
            return;
        }
        let id = id_de_entidad(clave.entidad);
        match suceso {
            SucesoComercio::CaducaTrueque => self.caduca_trueque(id, t),
            SucesoComercio::CaducaOrden => self.caduca_orden(id, t),
            SucesoComercio::FinPreparacion => self.salida_de_preparacion(id, t),
            SucesoComercio::LlegadaCaravana => self.llegada_de_caravana(id, t),
            SucesoComercio::PeajeCaravana => self.peaje_de_caravana(id, t),
            SucesoComercio::PulsoReparto => self.pulso_de_reparto(id, t),
            SucesoComercio::FinPasoEncargo => self.fin_de_paso_de_encargo(id, t),
            SucesoComercio::SalidaDeLaPlaza => self.salida_de_la_plaza(id, t),
            SucesoComercio::EntradaEnPlaza => self.entrada_en_plaza(id, t),
            SucesoComercio::PulsoEncargo => self.pulso_de_encargo(id, t),
            SucesoComercio::ReponeMercenarios => self.repone_mercenarios(t),
        }
    }

    /// Un trueque `propuesto` caduca sin penalizar; uno `activo` vence y cada lado que no cumplió baja la reputación de su Facción (solo
    /// entre Facciones distintas). Lo ya entregado no se devuelve.
    fn caduca_trueque(&mut self, id: u64, t: Instante) {
        let Some(i) = self.estado.comercio.posicion_acuerdo(id) else { return };
        let (a, b) = (self.estado.comercio.acuerdos[i].a as u64, self.estado.comercio.acuerdos[i].b as u64);
        let facciones = (self.estado.asentamientos.get(&a).map_or(0, |p| p.faccion), self.estado.asentamientos.get(&b).map_or(0, |p| p.faccion));
        let Some(vencimiento) = self.estado.comercio.acuerdos[i].vencer(t, facciones) else { return };
        self.tr.tocar(Clase::Acuerdo, id);
        self.emitir_comercio(t, EventoComercio::TruequeExpirado { acuerdo: id }, vec![a, b], &[("incumplido", matches!(vencimiento, Vencimiento::Incumplido { .. }) as i64)]);
        if let Vencimiento::Incumplido { reputacion } = vencimiento {
            for (faccion, suceso) in reputacion {
                self.aplicar_reputacion(t, faccion, suceso);
            }
        }
        self.podar_trueques(t);
    }

    /// Caducan las órdenes activas vencidas y las cerradas pasan al historial.
    fn caduca_orden(&mut self, _id: u64, t: Instante) {
        let cr = self.estado.reglas.economia.comercio.clone();
        let antes = self.ordenes_del_libro();
        let expiradas = self.estado.comercio.libro.caducar(&cr.mercado, t);
        self.anotar_ordenes_cambiadas(&antes, &expiradas);
        for orden in expiradas {
            let plaza = self.estado.comercio.libro.buscar(orden).map(|o| o.asentamiento as u64);
            let perdido = self.devolver_apartado(orden);
            self.emitir_comercio(t, EventoComercio::OrdenExpirada { orden }, plaza.into_iter().collect(), &[("perdido", perdido)]);
        }
    }

    /// Devuelve al almacén de su plaza lo que le quedaba apartado a la orden `id`, ya cerrada (cancelada, expirada o cumplida con sobrante); lo que no cabe se pierde. Devuelve lo perdido.
    pub(super) fn devolver_apartado(&mut self, id: u64) -> Mil {
        let Some((plaza, recurso, apartado)) = self.estado.comercio.libro.soltar_apartado(id) else { return 0 };
        let almacen = &mut self.estado.asentamientos.get_mut(&u64::from(plaza)).expect("existe").economia.almacen;
        let perdido = apartado - almacen.agregar(recurso, apartado);
        self.tr.tocar(Clase::Asentamiento, u64::from(plaza));
        perdido
    }

    /// Cierra como `Cancelada` la orden activa `id`: pasa al historial, su apartado vuelve al almacén y avisa con `mercado.orden_cancelada` (con lo `perdido` por no caber).
    pub(super) fn cancelar_orden(&mut self, t: Instante, id: u64) {
        let cr = self.estado.reglas.economia.comercio.clone();
        let antes = self.ordenes_del_libro();
        let libro = &mut self.estado.comercio.libro;
        let plaza = libro.orden(id).expect("está en pie").asentamiento as u64;
        libro.orden_mut(id).expect("está en pie").estado = EstadoOrden::Cancelada;
        libro.archivar_cerradas(&cr.mercado);
        self.anotar_ordenes_cambiadas(&antes, &[id]);
        self.invalidar_comercio(entidad_orden(id));
        let perdido = self.devolver_apartado(id);
        self.emitir_propio(t, "mercado.orden_cancelada", vec![plaza], vec![("orden", id as i64), ("perdido", perdido)]);
    }

    // ───────────────────────────── Órdenes ─────────────────────────────

    /// Las órdenes de trueque, mercado y mostrador, y el andamiaje de administración que las alimenta. `Ok(Some(n))` = cambió algo y creó `n`;
    /// `Ok(None)` = cambió algo; rechazos y «sin cambios» salen como `Err` sin haber tocado el estado.
    pub(super) fn ejecutar_mercado(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let cr = self.estado.reglas.economia.comercio.clone();
        let de_trueque = |e: ErrorTrueque| {
            let (c, m) = rechazo_de_trueque(e);
            rechazo(c, m.into())
        };
        match &p.comando {
            Comando::ProponerTrueque { a, b, lineas_a, lineas_b } => {
                self.plaza_o_rechazo(*a)?;
                self.plaza_o_rechazo(*b)?;
                self.rechazar_si_tomada(p, *a)?;
                self.rechazar_si_tomada(p, *b)?;
                let puede = self.autorizar_en_plaza(p, *a, None).is_ok();
                let id = self.estado.comercio.siguiente_acuerdo;
                let mut acuerdo = AcuerdoTrueque::proponer(&cr.trueque, id, id32(*a), id32(*b), lineas_a, lineas_b, t, puede).map_err(de_trueque)?;
                // el héroe de la sesión que lo propone: será el único que lo retire (el administrador no tiene héroe)
                acuerdo.propuesto_por = crate::proyeccion::audiencia::heroe_de_sesion(&self.estado, &p.actor);
                // Un tope de propuestas vivas por plaza: sin él, un cargo o un bot que se repite llena el mundo de trueques (hallazgo 67).
                let vivos = self.estado.comercio.acuerdos.iter().filter(|x| x.a == id32(*a) && x.estado == comercio::trueque::EstadoTrueque::Propuesto && t < x.expira_en).count();
                if vivos >= cr.trueque.max_propuestos_por_plaza {
                    return Err(rechazo(rechazos::TRUEQUE_DEMASIADOS, format!("la plaza ya tiene {vivos} trueques propuestos sin contestar")));
                }
                self.estado.comercio.siguiente_acuerdo += 1;
                let expira = acuerdo.expira_en;
                self.estado.comercio.acuerdos.push(acuerdo);
                self.programar_comercio(expira, entidad_trueque(id), SucesoComercio::CaducaTrueque);
                self.podar_trueques(t);
                self.emitir_comercio(t, EventoComercio::TruequePropuesto { acuerdo: id }, vec![*a, *b], &[]);
                Ok(Some(id))
            }
            Comando::AceptarTrueque { acuerdo } | Comando::RechazarTrueque { acuerdo } => {
                let aceptar = matches!(p.comando, Comando::AceptarTrueque { .. });
                let i = self.estado.comercio.posicion_acuerdo(*acuerdo).ok_or_else(|| rechazo(rechazos::TRUEQUE_DESCONOCIDO, format!("trueque-{acuerdo}")))?;
                let (a, b) = (self.estado.comercio.acuerdos[i].a as u64, self.estado.comercio.acuerdos[i].b as u64);
                self.plaza_o_rechazo(b)?;
                self.rechazar_si_tomada(p, b)?;
                let puede = self.autorizar_en_plaza(p, b, None).is_ok();
                let ac = &mut self.estado.comercio.acuerdos[i];
                if aceptar {
                    let vence = ac.aceptar(&cr.trueque, t, puede).map_err(de_trueque)?;
                    self.invalidar_comercio(entidad_trueque(*acuerdo));
                    self.programar_comercio(vence, entidad_trueque(*acuerdo), SucesoComercio::CaducaTrueque);
                    self.emitir_comercio(t, EventoComercio::TruequeAceptado { acuerdo: *acuerdo }, vec![a, b], &[]);
                    // El reparto se reevalúa al aceptar: cada plaza carga lo suyo con sus caravanas libres.
                    self.reparto_de_plaza(a, t);
                    self.reparto_de_plaza(b, t);
                } else {
                    ac.rechazar(t, puede).map_err(de_trueque)?;
                    self.invalidar_comercio(entidad_trueque(*acuerdo));
                    self.emitir_comercio(t, EventoComercio::TruequeRechazado { acuerdo: *acuerdo }, vec![a, b], &[]);
                }
                Ok(None)
            }
            Comando::RetirarTrueque { acuerdo } => {
                let i = self.estado.comercio.posicion_acuerdo(*acuerdo).ok_or_else(|| rechazo(rechazos::TRUEQUE_DESCONOCIDO, format!("trueque-{acuerdo}")))?;
                let (a, b) = (self.estado.comercio.acuerdos[i].a as u64, self.estado.comercio.acuerdos[i].b as u64);
                self.plaza_o_rechazo(a)?;
                // solo el héroe que lo propuso (Víctor, 2026-12-12), aunque ya no tenga el cargo
                let quien = self.estado.comercio.acuerdos[i].propuesto_por;
                let puede = p.admin || quien.is_some_and(|q| crate::proyeccion::audiencia::heroe_de_sesion(&self.estado, &p.actor) == Some(q));
                self.estado.comercio.acuerdos[i].retirar(t, puede).map_err(de_trueque)?;
                self.invalidar_comercio(entidad_trueque(*acuerdo));
                self.emitir_comercio(t, EventoComercio::TruequeRetirado { acuerdo: *acuerdo }, vec![a, b], &[]);
                Ok(None)
            }
            Comando::ColocarOrdenMercado { asentamiento, venta, recurso, cantidad, precio } => {
                self.rechazar_si_tomada(p, *asentamiento)?;
                let plaza = self.plaza_o_rechazo(*asentamiento)?;
                let tiene_mercado = nivel_mercado(plaza).is_some();
                let disponible = plaza.economia.almacen.cantidad(if *venta { *recurso } else { Recurso::Oro });
                let tipo = if *venta { TipoOrden::Venta } else { TipoOrden::Compra };
                let espacio_libre = espacio_de_comercio(plaza, &self.estado.reglas.economia.datos.catalogo) - self.estado.comercio.libro.apartado_de(id32(*asentamiento), tipo);
                let puede = self.autorizar_en_plaza(p, *asentamiento, None).is_ok();
                let referencia = if precio.is_none() { self.tabla_de_precios().precio(*recurso) } else { 0 };
                let id = self.estado.comercio.siguiente_orden;
                let orden = OrdenMercado::colocar(&cr.mercado, id, id32(*asentamiento), tipo, *recurso, *cantidad, *precio, referencia, t, puede, tiene_mercado, disponible, espacio_libre).map_err(|e| {
                    let (c, m) = rechazo_de_orden(e);
                    rechazo(c, m.into())
                })?;
                // Un tope de órdenes activas por plaza (hallazgo 67).
                let activas = self.estado.comercio.libro.ordenes.iter().filter(|o| o.asentamiento == id32(*asentamiento) && o.estado == EstadoOrden::Activa).count();
                if activas >= cr.mercado.max_activas_por_plaza {
                    return Err(rechazo(rechazos::ORDEN_DEMASIADAS, format!("la plaza ya tiene {activas} órdenes activas")));
                }
                let (expira, apartado, recurso_apartado) = (orden.expira_en, orden.apartado, orden.recurso_apartado());
                self.estado.comercio.libro.colocar(orden).map_err(|e| {
                    let (c, m) = rechazo_de_orden(e);
                    rechazo(c, m.into())
                })?;
                self.estado.comercio.siguiente_orden += 1;
                // Lo que aparta sale del almacén y solo sirve a su orden.
                self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia.almacen.quitar(recurso_apartado, apartado);
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.programar_comercio(expira, entidad_orden(id), SucesoComercio::CaducaOrden);
                self.emitir_comercio(t, EventoComercio::OrdenColocada { orden: id }, vec![*asentamiento], &[("precio", self.estado.comercio.libro.orden(id).map_or(0, |o| o.precio_unitario))]);
                Ok(Some(id))
            }
            Comando::CancelarOrdenMercado { orden } => {
                let Some(o) = self.estado.comercio.libro.buscar(*orden) else { return Err(rechazo(rechazos::ORDEN_DESCONOCIDA, ids::orden_de_mercado(*orden))) };
                if o.estado != EstadoOrden::Activa || self.estado.comercio.libro.orden(*orden).is_none() {
                    return Err(rechazo(rechazos::ORDEN_NO_ACTIVA, format!("{} ya no está activa", ids::orden_de_mercado(*orden))));
                }
                let plaza = o.asentamiento as u64;
                self.plaza_o_rechazo(plaza)?;
                self.autorizar_en_plaza(p, plaza, None)?;
                // Retirarla antes de plazo la deja `Cancelada` y avisa con su propio hecho (Comercio_Caravanas §8.2).
                self.cancelar_orden(t, *orden);
                Ok(None)
            }
            Comando::ComerciarEnPlaza { ejercito, orden, cantidad } => self.comerciar_en_plaza(t, p, *ejercito, *orden, *cantidad),
            Comando::DarRecursos { asentamiento, recurso, cantidad } => {
                self.plaza_o_rechazo(*asentamiento)?;
                if *cantidad <= 0 {
                    return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero".into()));
                }
                let entra = self.estado.asentamientos.get_mut(asentamiento).expect("existe").economia.almacen.agregar(*recurso, *cantidad);
                if entra == 0 {
                    return Err(sin_cambios());
                }
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                Ok(None)
            }
            Comando::DarSuministro { ejercito, recurso, cantidad } => {
                if !self.estado.ejercitos.contains_key(ejercito) {
                    return Err(rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(*ejercito)));
                }
                if *cantidad <= 0 {
                    return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero".into()));
                }
                let capacidad = self.capacidad_de_carga(*ejercito).unwrap_or(self.capacidad_carro());
                let carro = &mut self.estado.ejercitos.get_mut(ejercito).expect("existe").columna.carga;
                let n = base::entero((*cantidad).min((capacidad - total(carro)).max(0))); // unidades enteras (C3b)
                if n == 0 {
                    return Err(sin_cambios());
                }
                *carro.entry(*recurso).or_insert(0) += n;
                self.tr.tocar(Clase::Ejercito, *ejercito);
                Ok(None)
            }
            _ => unreachable!("solo se llama con órdenes de mercado"),
        }
    }

    /// `comerciarEnPlaza` (§8.3): el Líder de una columna a la puerta toma una orden. La plaza y el carro se mueven con los deltas del crate; el
    /// oro se conserva (la comisión se la queda la plaza).
    fn comerciar_en_plaza(&mut self, t: Instante, p: &Peticion, ejercito: u64, orden: u64, cantidad: Mil) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let cr = self.estado.reglas.economia.comercio.clone();
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
        // Dirige la columna su Líder; la administración manda en todas.
        let (es_lider, pos_columna, faccion_columna) = (self.manda_columna(p, e, true), e.posicion_en(t), e.bandera());
        let o = self.estado.comercio.libro.buscar(orden).ok_or_else(|| rechazo(rechazos::ORDEN_DESCONOCIDA, ids::orden_de_mercado(orden)))?;
        let (plaza_id, recurso) = (o.asentamiento as u64, o.recurso);
        let plaza = self.plaza_o_rechazo(plaza_id)?;
        let factor = self.factores_de(plaza).comision_externa;
        let ctx = ContextoMostrador {
            ahora: t,
            es_lider,
            en_puerta: self.en_la_puerta_de_plaza(plaza, pos_columna),
            mercado_activo: nivel_mercado(plaza).is_some(),
            misma_faccion: faccion_columna == plaza.faccion,
            factor_comision_externa: factor,
        };
        let antes = self.ordenes_del_libro();
        let capacidad = self.capacidad_de_carga(ejercito).unwrap_or(self.capacidad_carro());
        let Estado { comercio, asentamientos, ejercitos, .. } = &mut self.estado;
        let suministro = ejercitos.get(&ejercito).map(|e| e.columna.carga.clone()).unwrap_or_default();
        let carro = Carro { oro: comercio::de(&suministro, Recurso::Oro), oro_ocupa: true, recurso: comercio::de(&suministro, recurso), espacio: (capacidad - total(&suministro)).max(0) };
        let almacen = &mut asentamientos.get_mut(&plaza_id).expect("existe").economia.almacen;
        // Una orden ya cerrada vive en el historial: se comprueba sobre una copia, que `comerciar` rechaza sin tocar.
        let en_pie = comercio.libro.ordenes.iter().position(|o| o.id == orden);
        let mut copia;
        let o: &mut OrdenMercado = match en_pie {
            Some(i) => &mut comercio.libro.ordenes[i],
            None => {
                copia = comercio.libro.buscar(orden).cloned().expect("la encontró antes");
                &mut copia
            }
        };
        let s = comerciar(&cr, o, id32(plaza_id), almacen, &carro, cantidad, &ctx).map_err(|e| {
            let (c, m) = rechazo_de_mostrador(e);
            rechazo(c, m.into())
        })?;
        let sum = &mut ejercitos.get_mut(&ejercito).expect("existe").columna.carga;
        *sum.entry(Recurso::Oro).or_insert(0) += s.delta_carro_oro;
        *sum.entry(recurso).or_insert(0) += s.delta_carro_recurso;
        sum.retain(|_, n| *n > 0);
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.tras_servir(t, plaza_id, &antes, ("ejercito", ejercito), (faccion_columna, None), &[Trato { orden, servido: s }]);
        Ok(None)
    }

    /// Lo servido por recurso: la suma de la `cantidad` de cada trato, según el recurso de su orden.
    pub(super) fn por_recurso(&self, tratos: &[Trato]) -> Mercancia {
        let mut servido = Mercancia::new();
        for tr in tratos {
            if let Some(o) = self.estado.comercio.libro.buscar(tr.orden) {
                *servido.entry(o.recurso).or_insert(0) += tr.servido.cantidad;
            }
        }
        servido
    }

    /// Lo que pasa tras servir órdenes de la plaza `plaza_id` (§8.3) a `quien` (`(clave, id)` del hecho: `ejercito` del mostrador o `caravana` de un encargo), de la Facción `faccion`;
    /// `antes` son las órdenes del libro de antes de servir. Archiva las cumplidas y sube la generación de su entidad, anota las órdenes cambiadas, toca la plaza, registra lo comerciado
    /// entre Facciones para los mercenarios (§9.3) y emite `mercado.comercio_en_plaza` por orden servida. Entre Facciones, además, acuña (`acunar_orden_servida`). `desde` es la plaza de origen de la
    /// caravana que toma las órdenes (`None` en el mostrador en persona). `tratos` no está vacío.
    pub(super) fn tras_servir(&mut self, t: Instante, plaza_id: u64, antes: &std::collections::BTreeSet<u64>, quien: (&'static str, u64), (faccion, desde): (u32, Option<u64>), tratos: &[Trato]) {
        let servido = self.por_recurso(tratos);
        let cumplidas: Vec<u64> = tratos.iter().filter(|x| x.servido.cumplida).map(|x| x.orden).collect();
        if !cumplidas.is_empty() {
            let cr = self.estado.reglas.economia.comercio.clone();
            self.estado.comercio.libro.archivar_cerradas(&cr.mercado);
            for &orden in &cumplidas {
                self.estado.generaciones.subir(entidad_orden(orden));
            }
        }
        let ordenes: Vec<u64> = tratos.iter().map(|x| x.orden).collect();
        self.anotar_ordenes_cambiadas(antes, &ordenes);
        self.tr.tocar(Clase::Asentamiento, plaza_id);
        let duena = self.estado.asentamientos.get(&plaza_id).map(|p| p.faccion).filter(|&d| d != faccion);
        let entre_facciones = duena.is_some();
        self.registrar_comercio_de_mercenarios(entre_facciones, &servido);
        for x in tratos {
            // Una orden que se cumple suelta lo que le sobre del apartado (el redondeo del oro de una compra).
            let perdido = if x.servido.cumplida { self.devolver_apartado(x.orden) } else { 0 };
            // El prestigio del comercio con otra Facción, a la que toma y a la dueña de la plaza (tanda 69 §13), por la cantidad servida: `comercio` por cada
            // `comercioCadaUnidades` (decisión del autor del 2026-11-29; antes, una vez por toma, y partir una orden en tomas de una unidad lo multiplicaba).
            let pr = &self.estado.reglas.economia.politica.prestigio;
            let ganado = pr.comercio * (x.servido.cantidad / base::UNIDAD) / pr.comercio_cada_unidades;
            if let (Some(duena), true) = (duena, ganado > 0) {
                for f in [faccion, duena] {
                    self.dar_prestigio(t, f, ganado, super::prestigio::motivo::COMERCIO);
                }
            }
            let acunado = duena.map_or(0, |duena| self.acunar_orden_servida(t, plaza_id, desde, (faccion, duena), x));
            let s = x.servido;
            let hecho = EventoComercio::ComercioEnPlaza { orden: x.orden, cantidad: s.cantidad, entre_facciones };
            self.emitir_comercio(t, hecho, vec![plaza_id], &[(quien.0, quien.1 as i64), ("valor", s.valor), ("comision", s.comision), ("oroMovido", s.oro_movido), ("perdido", perdido), ("acunado", acunado)]);
        }
    }

    /// Una orden de la plaza `plaza_id`, de la Facción `duena`, servida a la Facción `toma` (distinta; Comercio_Caravanas §3.3): la mercancía pasa de la que vende a la que compra, y
    /// lo que no solo devuelve lo que la otra mandó acuña `tasaExterna` × su valor a precio de referencia × las políticas de la plaza que la recibe × el bonus por distancia de la caravana
    /// (`desde`: su plaza de origen; sin él, en el mostrador en persona, no hay bonus), en la capital de la Facción que la recibe. Si la recibe la plaza, suma a lo importado (§8.1). Devuelve lo
    /// que entró de verdad en la capital (topado por su hueco de oro), que sale en `mercado.comercio_en_plaza`.
    fn acunar_orden_servida(&mut self, t: Instante, plaza_id: u64, desde: Option<u64>, (toma, duena): (u32, u32), x: &Trato) -> Mil {
        let Some(o) = self.estado.comercio.libro.buscar(x.orden) else { return 0 };
        let (recurso, plaza_vende) = (o.recurso, o.tipo == TipoOrden::Venta);
        let llegado = Mercancia::from([(recurso, x.servido.cantidad)]);
        let (de, a) = if plaza_vende { (duena, toma) } else { (toma, duena) };
        let acunable = self.acunable_entre_facciones(t, de, a, &llegado);
        // Quien recibe: la plaza de la orden si compra; si vende, la plaza de origen de la caravana o, en persona, la capital de quien toma (la mercancía va en el carro de la columna).
        let receptora = if plaza_vende { desde.or_else(|| self.capital_de(toma)) } else { Some(plaza_id) };
        match (plaza_vende, desde) {
            (false, _) => self.anotar_importado(t, plaza_id, &llegado),
            // shortcut: lo que compra una caravana cuenta como importado de su plaza de origen aunque aún no haya llegado (ni lo descargue allí); si pesa, anotarlo al descargar en casa.
            (true, Some(origen)) => self.anotar_importado(t, origen, &llegado),
            (true, None) => {}
        }
        let Some(receptora) = receptora else { return 0 };
        let (Some(pr), Some(pp)) = (self.estado.asentamientos.get(&receptora), self.estado.asentamientos.get(&plaza_id)) else { return 0 };
        let distancia = desde.and_then(|o| self.estado.asentamientos.get(&o)).map(|po| po.posicion.dist(pp.posicion));
        let valor = self.tabla_de_precios().valor(&acunable);
        let acunado = acunado_externo(&self.estado.reglas.economia.comercio.comision, valor, self.factores_de(pr).comision_externa, distancia);
        let capital = self.plaza_de_oro(receptora);
        let Some(c) = self.estado.asentamientos.get_mut(&capital) else { return 0 };
        self.tr.tocar(Clase::Asentamiento, capital);
        c.economia.almacen.agregar(Recurso::Oro, acunado)
    }

    // ───────────────────────────── La tabla de precios ─────────────────────────────

    /// La tabla de precios de mercado vigente; sin ninguna aún (nada ha pasado en el mundo), la de ahora.
    pub fn tabla_de_precios(&self) -> Cow<'_, TablaPrecios> {
        match &self.estado.precios {
            Some(t) => Cow::Borrowed(t),
            None => Cow::Owned(self.calcular_precios()),
        }
    }

    fn calcular_precios(&self) -> TablaPrecios {
        TablaPrecios::de(&self.estado.reglas.economia.comercio.precio, self.estado.asentamientos.values().map(|a| &a.economia.almacen))
    }

    /// Arma el plazo de la tabla de precios si no hay uno pendiente (lo llama todo lo que pasa en el mundo salvo los plazos globales); la primera vez, la calcula ya. Con uno
    /// pendiente, apunta que algo pasó: al vencer se rearma solo, para que la tabla se rehaga cada minuto mientras el mundo se mueva y no cada dos (el paso de minuto de una plaza
    /// cae en el mismo instante que el plazo y va antes que él).
    pub(super) fn armar_precios(&mut self, t: Instante) {
        if self.estado.precios_en.is_some() {
            self.estado.precios_rearmar = true;
            return;
        }
        if self.estado.precios.is_none() {
            self.estado.precios = Some(self.calcular_precios());
        }
        self.programar_precios(t);
    }

    fn programar_precios(&mut self, t: Instante) {
        let en = t + MS_POR_MINUTO;
        let clave = self.estado.generaciones.clave(entidad_precios());
        self.estado.cola.programar(en, PRIO_PRECIOS, clave, Carga::Precios);
        self.estado.precios_en = Some(en);
    }

    /// Vence el plazo: la tabla se rehace con el stock de ahora. No sube la versión: lo que la enseña (el interior de un campamento) se pone al día en cada reparto.
    pub(super) fn recalcular_precios(&mut self, t: Instante) {
        self.estado.precios_en = None;
        self.estado.precios = Some(self.calcular_precios());
        if std::mem::take(&mut self.estado.precios_rearmar) {
            self.programar_precios(t);
        }
    }

    // ───────────────────────────── Entregas ─────────────────────────────

    /// La plaza cuyo almacén lleva el oro del comercio de la Facción de `plaza`: su capital efectiva (`Nucleo::capital_de`) o, si la Facción no tiene ninguna, la propia `plaza`.
    pub(super) fn plaza_de_oro(&self, plaza: u64) -> u64 {
        self.estado.asentamientos.get(&plaza).and_then(|a| self.capital_de(a.faccion)).unwrap_or(plaza)
    }

    /// Entrega `contenido` en el almacén de la plaza `destino` (§4.4, §3.3): cada recurso topado por su capacidad, la comisión **acuñada** en la capital de su Facción (solo entre Facciones, y
    /// solo por lo que cabe en el almacén y no devuelve lo que la otra mandó, [`Nucleo::acunable_entre_facciones`]) y, si procede, el recargo por mala reputación que sale del oro del almacén de `origen` (se
    /// conserva). Lo que llega de otra Facción suma a lo importado por el destino. Devuelve lo que ocurrió, o `None` si alguna de las dos plazas ya no existe. No abona nada a ningún trueque.
    pub(super) fn liquidar_entrega(&mut self, t: Instante, origen: u64, destino: u64, contenido: &Mercancia) -> Option<ResultadoEntrega> {
        let cr = self.estado.reglas.economia.comercio.clone();
        let (faccion_origen, faccion_destino) = (self.estado.asentamientos.get(&origen)?.faccion, self.estado.asentamientos.get(&destino)?.faccion);
        let entre_facciones = faccion_origen != faccion_destino;
        let acunable = if entre_facciones {
            let almacen = &self.estado.asentamientos.get(&destino)?.economia.almacen;
            let almacenado: Mercancia = contenido.iter().map(|(&r, &n)| (r, base::entero(n.max(0)).min(almacen.espacio(r)))).collect();
            self.acunable_entre_facciones(t, faccion_origen, faccion_destino, &almacenado)
        } else {
            Mercancia::new()
        };
        let (po, pd) = (self.estado.asentamientos.get(&origen)?, self.estado.asentamientos.get(&destino)?);
        let precios = self.tabla_de_precios().into_owned();
        let datos = DatosEntrega {
            comision: ContextoComision {
                misma_faccion: !entre_facciones,
                factor_comision_externa: self.factores_de(pd).comision_externa,
                distancia_recta: po.posicion.dist(pd.posicion),
            },
            reputacion_origen: self.estado.comercio.reputacion_en(po.faccion, t),
            oro_origen: po.economia.almacen.cantidad(Recurso::Oro),
            precios: &precios,
            acunable: &acunable,
        };
        // La comisión se acuña en la capital de la Facción del destino. Si es otra plaza, su almacén se saca un momento para tener los dos a la vez.
        let capital = self.plaza_de_oro(destino);
        let mut almacen_capital = if capital == destino { None } else { Some(self.estado.asentamientos.get(&capital)?.economia.almacen.clone()) };
        let res = entregar(&cr, contenido, &mut self.estado.asentamientos.get_mut(&destino)?.economia.almacen, almacen_capital.as_mut(), &datos);
        if let Some(almacen) = almacen_capital {
            self.estado.asentamientos.get_mut(&capital)?.economia.almacen = almacen;
        }
        if origen != destino {
            // El recargo sale del oro del origen: el crate lo suma al destino y aquí se resta, así el oro se conserva.
            self.estado.asentamientos.get_mut(&origen)?.economia.almacen.quitar(Recurso::Oro, res.recargo);
        }
        if entre_facciones {
            self.anotar_importado(t, destino, &res.ingresado);
        }
        self.tr.tocar_todos(Clase::Asentamiento, [origen, destino, capital]);
        Some(res)
    }

    /// Una mercancía pasa de la Facción `de` a la `a` (Comercio_Caravanas §3.3): apunta el flujo neto de la pareja y devuelve lo que **acuña**, que es también lo que cuenta para
    /// Camino Real (§9.3): lo que no solo devuelve lo que la otra mandó en la semana. El oro no cuenta. `de` y `a` son distintas.
    // shortcut: las cuentas caducadas se quedan en el estado hasta la siguiente entrega de su pareja y bien (acotado por parejas × bienes), y la ventana es fija desde la primera entrega; si pesa, podar al hacer la foto.
    fn acunable_entre_facciones(&mut self, t: Instante, de: u32, a: u32, carga: &Mercancia) -> Mercancia {
        let vida = self.estado.reglas.economia.comercio.comision.vida_flujo_neto;
        let mut acunable = Mercancia::new();
        for (&recurso, &n) in carga.iter().filter(|(&r, &n)| n > 0 && r != Recurso::Oro) {
            let cuenta = self.estado.comercio.flujo.entry((de.min(a), de.max(a), recurso)).or_insert(Cuenta { desde: t, valor: 0 });
            let acuna = cuenta.fluir(t, vida, de < a, n);
            if acuna > 0 {
                acunable.insert(recurso, acuna);
            }
        }
        self.contar_comercio_entre_facciones(t, total(&acunable));
        acunable
    }

    /// Lo que ha llegado a la plaza `plaza` de `recurso` desde otras Facciones en las últimas 24 h, en milésimas, mirado en `t`: el número de la cesta importada (§8.1; los aliados cuentan
    /// como importado). Solo lo llevan los bienes de la cesta; 0 para el resto.
    pub fn importado_24h(&self, plaza: u64, recurso: Recurso, t: Instante) -> Mil {
        self.estado.comercio.importado.get(&(plaza, recurso)).map_or(0, |c| c.en(t, self.estado.reglas.economia.comercio.comision.vida_cesta_importada))
    }

    /// Suma a lo importado por la plaza `plaza` lo que le ha llegado de otra Facción, de los bienes de la cesta (los que aportan saciedad, el trigo no).
    fn anotar_importado(&mut self, t: Instante, plaza: u64, llegado: &Mercancia) {
        let Estado { reglas, comercio, .. } = &mut self.estado;
        let vida = reglas.economia.comercio.comision.vida_cesta_importada;
        for (&recurso, &n) in llegado.iter().filter(|(_, &n)| n > 0) {
            if reglas.economia.datos.poblacion.bienes.iter().any(|b| b.recurso == recurso && b.aporte > 0) {
                comercio.importado.entry((plaza, recurso)).or_insert(Cuenta { desde: t, valor: 0 }).sumar(t, vida, n);
            }
        }
    }

    /// `aplicarEntregaATrueque` (§4.4): abona lo entregado al `lado` del trueque; si salda los dos lados lo cierra (`cumplido`), emite el
    /// hecho y reparte reputación y experiencia (solo entre Facciones distintas). Devuelve si lo cerró.
    pub(super) fn abonar_a_trueque(&mut self, t: Instante, acuerdo: u64, lado: Lado, carga: &Mercancia) -> bool {
        let Some(i) = self.estado.comercio.posicion_acuerdo(acuerdo) else { return false };
        let (a, b) = (self.estado.comercio.acuerdos[i].a as u64, self.estado.comercio.acuerdos[i].b as u64);
        let facciones = (self.estado.asentamientos.get(&a).map_or(0, |p| p.faccion), self.estado.asentamientos.get(&b).map_or(0, |p| p.faccion));
        let cierre = self.estado.comercio.acuerdos[i].abonar(lado, carga, facciones);
        self.tr.tocar(Clase::Acuerdo, acuerdo);
        let Some(cierre) = cierre else { return false };
        self.invalidar_comercio(entidad_trueque(acuerdo));
        self.registrar_comercio_de_mercenarios(cierre.entre_facciones, &cierre.intercambiado);
        let ev = EventoComercio::TruequeCumplido { acuerdo, entre_facciones: cierre.entre_facciones, intercambiado: cierre.intercambiado };
        self.emitir_comercio(t, ev, vec![a, b], &[("trasVencer", cierre.tras_vencer as i64)]);
        // Las misiones de trueque cuentan solo con otra Facción (Misiones §3).
        if cierre.entre_facciones {
            self.avance(t, Dueno::Faccion(facciones.0), "trueques", 1);
            self.avance(t, Dueno::Faccion(facciones.1), "trueques", 1);
            // El prestigio del comercio, a cada una de las dos (tanda 69 §13).
            for faccion in [facciones.0, facciones.1] {
                self.dar_prestigio(t, faccion, self.estado.reglas.economia.politica.prestigio.comercio, super::prestigio::motivo::COMERCIO);
            }
        }
        for (faccion, suceso) in cierre.reputacion {
            self.aplicar_reputacion(t, faccion, suceso);
        }
        for faccion in cierre.experiencia {
            self.dar_experiencia_por(t, faccion, politica::nivel::Hecho::TruequeCumplido, super::experiencia::motivo::TRUEQUE);
        }
        self.podar_trueques(t);
        true
    }
}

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

pub(super) fn id32(id: u64) -> u32 {
    id as u32
}

pub(super) fn nivel_mercado(a: &Asentamiento) -> Option<u8> {
    a.economia.edificios.iter().find(|e| e.tipo == Tipo::Mercado && e.activo()).map(|e| e.nivel_interno)
}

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
    pub(super) fn radio_puerta(&self) -> Mil {
        self.estado.reglas.economia.militar.movimiento.radio_puerta
    }

    pub fn acuerdo(&self, id: u64) -> Option<&AcuerdoTrueque> {
        self.estado.comercio.acuerdo(id)
    }

    pub fn acuerdos_de(&self, plaza: u64) -> Vec<&AcuerdoTrueque> {
        self.estado.comercio.acuerdos.iter().filter(|a| a.a as u64 == plaza || a.b as u64 == plaza).collect()
    }

    pub fn libro_ordenes(&self) -> &comercio::orden_mercado::LibroOrdenes {
        &self.estado.comercio.libro
    }

    pub fn escaparate(&self, plaza: u64, presente: bool) -> Vec<&OrdenMercado> {
        if !presente {
            return Vec::new();
        }
        self.estado.comercio.libro.escaparate(id32(plaza), self.estado.ahora)
    }

    pub fn reputacion(&self, faccion: u32) -> i64 {
        self.estado.comercio.reputacion_en(faccion, self.estado.ahora)
    }

    pub fn suministro(&self, ejercito: u64) -> Mercancia {
        self.estado.ejercitos.get(&ejercito).map(|e| e.columna.carga.clone()).unwrap_or_default()
    }

    pub fn cupos_de_flota(&self, plaza: u64) -> Option<Cupos> {
        self.estado.asentamientos.get(&plaza).map(|a| self.cupos_de(a))
    }

    pub(crate) fn espacio_de_comercio_de(&self, id: u64) -> (Mil, Mil, Mil) {
        let libro = &self.estado.comercio.libro;
        (libro.apartado_de(id32(id), TipoOrden::Venta), libro.apartado_de(id32(id), TipoOrden::Compra), espacio_de_comercio(&self.estado.asentamientos[&id], &self.estado.reglas.economia.datos.catalogo))
    }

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

    pub(super) fn emitir_comercio(&mut self, t: Instante, ev: EventoComercio, plazas: Vec<u64>, extra: &[(&'static str, i64)]) {
        let mut datos = datos_de(&ev);
        datos.extend_from_slice(extra);
        self.emitir_propio(t, ev.codigo(), plazas, datos);
    }

    pub(super) fn emitir_propio(&mut self, t: Instante, codigo: &'static str, plazas: Vec<u64>, datos: Vec<(&'static str, i64)>) {
        self.emitir_nombrando(t, codigo, plazas, vec![], datos);
    }

    pub(super) fn emitir_nombrando(&mut self, t: Instante, codigo: &'static str, plazas: Vec<u64>, heroes: Vec<u64>, datos: Vec<(&'static str, i64)>) {
        let punto = plazas.first().and_then(|p| self.estado.asentamientos.get(p)).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: plazas, punto, heroes, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    pub(super) fn programar_comercio(&mut self, en: Instante, entidad: u64, suceso: SucesoComercio) {
        let clave = self.estado.generaciones.clave(entidad);
        self.estado.cola.programar(en, PRIO_COMERCIO, clave, Carga::Comercio { suceso, aplazos: 0 });
    }

    pub(super) fn invalidar_comercio(&mut self, entidad: u64) {
        self.estado.generaciones.subir(entidad);
    }

    pub(super) fn ordenes_del_libro(&self) -> std::collections::BTreeSet<u64> {
        let libro = &self.estado.comercio.libro;
        libro.ordenes.iter().chain(&libro.historial).map(|o| o.id).collect()
    }

    fn anotar_ordenes_cambiadas(&mut self, antes: &std::collections::BTreeSet<u64>, cambiadas: &[u64]) {
        let ahora = self.ordenes_del_libro();
        self.tr.tocar_todos(Clase::OrdenMercado, antes.difference(&ahora).copied().chain(cambiadas.iter().copied()));
    }

    fn podar_trueques(&mut self, t: Instante) {
        let cr = self.estado.reglas.economia.comercio.clone();
        let EstadoComercio { acuerdos, flota, .. } = &mut self.estado.comercio;
        let antes: Vec<u64> = acuerdos.iter().map(|a| a.id).collect();
        podar(acuerdos, &cr, t, |id| flota.iter().any(|c| c.origen_acuerdo.is_some_and(|(a, _)| a == id)));
        let podados: Vec<u64> = antes.into_iter().filter(|&id| acuerdos.binary_search_by_key(&id, |a| a.id).is_err()).collect();
        self.tr.tocar_todos(Clase::Acuerdo, podados);
    }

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

    pub(super) fn programar_reputacion(&mut self, faccion: u32, t: Instante) {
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

    pub(super) fn devolver_apartado(&mut self, id: u64) -> Mil {
        let Some((plaza, recurso, apartado)) = self.estado.comercio.libro.soltar_apartado(id) else { return 0 };
        let almacen = &mut self.estado.asentamientos.get_mut(&u64::from(plaza)).expect("existe").economia.almacen;
        let perdido = apartado - almacen.agregar(recurso, apartado);
        self.tr.tocar(Clase::Asentamiento, u64::from(plaza));
        perdido
    }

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
                acuerdo.propuesto_por = crate::proyeccion::audiencia::heroe_de_sesion(&self.estado, &p.actor);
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
                let n = base::entero((*cantidad).min((capacidad - total(carro)).max(0)));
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

    fn comerciar_en_plaza(&mut self, t: Instante, p: &Peticion, ejercito: u64, orden: u64, cantidad: Mil) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let cr = self.estado.reglas.economia.comercio.clone();
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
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

    pub(super) fn por_recurso(&self, tratos: &[Trato]) -> Mercancia {
        let mut servido = Mercancia::new();
        for tr in tratos {
            if let Some(o) = self.estado.comercio.libro.buscar(tr.orden) {
                *servido.entry(o.recurso).or_insert(0) += tr.servido.cantidad;
            }
        }
        servido
    }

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
            let perdido = if x.servido.cumplida { self.devolver_apartado(x.orden) } else { 0 };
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

    fn acunar_orden_servida(&mut self, t: Instante, plaza_id: u64, desde: Option<u64>, (toma, duena): (u32, u32), x: &Trato) -> Mil {
        let Some(o) = self.estado.comercio.libro.buscar(x.orden) else { return 0 };
        let (recurso, plaza_vende) = (o.recurso, o.tipo == TipoOrden::Venta);
        let llegado = Mercancia::from([(recurso, x.servido.cantidad)]);
        let (de, a) = if plaza_vende { (duena, toma) } else { (toma, duena) };
        let acunable = self.acunable_entre_facciones(t, de, a, &llegado);
        let receptora = if plaza_vende { desde.or_else(|| self.capital_de(toma)) } else { Some(plaza_id) };
        match (plaza_vende, desde) {
            (false, _) => self.anotar_importado(t, plaza_id, &llegado),
            // shortcut: lo que compra una caravana cuenta como importado aunque aún no haya llegado, anotarlo al descargar en casa si pesa.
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

    pub fn tabla_de_precios(&self) -> Cow<'_, TablaPrecios> {
        match &self.estado.precios {
            Some(t) => Cow::Borrowed(t),
            None => Cow::Owned(self.calcular_precios()),
        }
    }

    fn calcular_precios(&self) -> TablaPrecios {
        TablaPrecios::de(&self.estado.reglas.economia.comercio.precio, self.estado.asentamientos.values().map(|a| &a.economia.almacen))
    }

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

    pub(super) fn recalcular_precios(&mut self, t: Instante) {
        self.estado.precios_en = None;
        self.estado.precios = Some(self.calcular_precios());
        if std::mem::take(&mut self.estado.precios_rearmar) {
            self.programar_precios(t);
        }
    }

    pub(super) fn plaza_de_oro(&self, plaza: u64) -> u64 {
        self.estado.asentamientos.get(&plaza).and_then(|a| self.capital_de(a.faccion)).unwrap_or(plaza)
    }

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
        let capital = self.plaza_de_oro(destino);
        let mut almacen_capital = if capital == destino { None } else { Some(self.estado.asentamientos.get(&capital)?.economia.almacen.clone()) };
        let res = entregar(&cr, contenido, &mut self.estado.asentamientos.get_mut(&destino)?.economia.almacen, almacen_capital.as_mut(), &datos);
        if let Some(almacen) = almacen_capital {
            self.estado.asentamientos.get_mut(&capital)?.economia.almacen = almacen;
        }
        if origen != destino {
            self.estado.asentamientos.get_mut(&origen)?.economia.almacen.quitar(Recurso::Oro, res.recargo);
        }
        if entre_facciones {
            self.anotar_importado(t, destino, &res.ingresado);
        }
        self.tr.tocar_todos(Clase::Asentamiento, [origen, destino, capital]);
        Some(res)
    }

    // shortcut: las cuentas caducadas se quedan en el estado hasta la siguiente entrega de su pareja y bien, podarlas al hacer la foto si pesa.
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

    pub fn importado_24h(&self, plaza: u64, recurso: Recurso, t: Instante) -> Mil {
        self.estado.comercio.importado.get(&(plaza, recurso)).map_or(0, |c| c.en(t, self.estado.reglas.economia.comercio.comision.vida_cesta_importada))
    }

    fn anotar_importado(&mut self, t: Instante, plaza: u64, llegado: &Mercancia) {
        let Estado { reglas, comercio, .. } = &mut self.estado;
        let vida = reglas.economia.comercio.comision.vida_cesta_importada;
        for (&recurso, &n) in llegado.iter().filter(|(_, &n)| n > 0) {
            if reglas.economia.datos.poblacion.bienes.iter().any(|b| b.recurso == recurso && b.aporte > 0) {
                comercio.importado.entry((plaza, recurso)).or_insert(Cuenta { desde: t, valor: 0 }).sumar(t, vida, n);
            }
        }
    }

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
        if cierre.entre_facciones {
            self.avance(t, Dueno::Faccion(facciones.0), "trueques", 1);
            self.avance(t, Dueno::Faccion(facciones.1), "trueques", 1);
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

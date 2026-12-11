//! Los encargos de caravana en el núcleo (Comercio_Caravanas §5.8): rutas y envíos automáticos entre una plaza propia y otra plaza.
//!
//! # Las órdenes
//! `EncargarCaravana`, `CambiarEncargo`, `CancelarEncargo` y `DetenerEncargo` (y `TomarOrdenADistancia`, que monta un envío y lo da por el mismo camino que `EncargarCaravana`) validan todo sobre una copia antes de tocar nada. Un encargo no guarda su ruta: se traza al salir de cada punta.
//!
//! # El ciclo
//! En cada punta la caravana llega, deja, recoge y sale. Cada paso con espera (la hora de salida de un envío, la descarga y la carga) es un
//! [`SucesoComercio::FinPasoEncargo`] de la caravana; la espera de existencias es un [`SucesoComercio::PulsoEncargo`] cada minuto, solo mientras falte algo. Todos van ligados a la
//! generación de la entidad de la caravana: salir, terminar o reprogramar los descarta. Las reglas de cuánto deja, cuánto recoge y cuántos carros cuentan son puras y viven en
//! `comercio::encargo`; aquí se leen, se aplican, se programan y se emiten.
//!
//! # El comercio en plaza ajena
//! Una parada en una plaza de otra Facción solo se da con acuerdo comercial (o alianza o vasallaje), Mercado activo y, para cada línea, una orden real que la sirva; comercia con las órdenes de esa plaza
//! (Comercio_Caravanas §5.8.8): la descarga es vender y la carga, comprar, con los mismos pasos y tiempos que en una plaza propia. Al llegar se vuelve a comprobar todo y, si algo falla, el encargo entero se
//! cancela, la caravana vuelve a su origen y su dueño recibe `comercio.encargo_cancelado`. Si es propia o ajena se mira al empezar cada paso y no se guarda.

use super::*;
use super::escolta_mercenaria::Sale;
use crate::estado::SucesoComercio;
use crate::Dato;
use crate::estado_comercio::entidad_caravana;
use crate::nucleo::flota::rechazo_de_caravana;
use crate::estado_comercio::EstadoComercio;
use crate::nucleo::mercado::{id32, nivel_mercado};
use asentamiento::Recurso;
use base::MS_POR_MINUTO;
use comercio::caravana::{Caravana, ErrorCaravana, TipoCaravana};
use comercio::encargo::{a_recoger, carros_del_paso, repartir_descarga, ContextoEncargo, Encargo, ErrorEncargo, Fase, LineaDejar, LineaRecoger, Modo, Parada, ParadaEn, Punta};
use comercio::evento::{Evento as EventoComercio, MotivoEncargo};
use comercio::mostrador::{comprar, vender, ContextoParada};
use comercio::orden_mercado::{EstadoOrden, TipoOrden};
use comercio::viaje::{longitud_ruta, peajes_de_paradas};
use comercio::{total, Carga as Mercancia};

/// El código y el mensaje de rechazo de un [`ErrorEncargo`] (Comercio_Caravanas §5.8.3): la hora de salida inválida es la misma de lanzar a mano.
fn rechazo_de_encargo(e: ErrorEncargo) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorEncargo::MismoOrigen => (ENCARGO_MISMO_ORIGEN, "el destino del encargo es el origen de la caravana"),
        ErrorEncargo::DemasiadasParadas => (ENCARGO_DEMASIADAS_PARADAS, "el circuito tiene más de cinco paradas, el origen incluido"),
        ErrorEncargo::ParadaRepetida => (ENCARGO_PARADA_REPETIDA, "la misma plaza en dos paradas seguidas del circuito, contando la vuelta al origen"),
        ErrorEncargo::DejaSinRecoger => (ENCARGO_DEJA_SIN_RECOGER, "una parada deja un recurso que ninguna parada del circuito recoge"),
        ErrorEncargo::SalidaInvalida => rechazo_de_caravana(ErrorCaravana::SalidaInvalida),
        ErrorEncargo::LineaInvalida => (ENCARGO_LINEA_INVALIDA, "una línea del encargo tiene menos de una unidad, repite un recurso, lleva precio en una plaza propia u oro en una ajena"),
        ErrorEncargo::FaltaPrecio => (ENCARGO_FALTA_PRECIO, "toda línea hacia una plaza ajena necesita un precio positivo"),
        ErrorEncargo::SuperaCapacidad => (ENCARGO_SUPERA_CAPACIDAD, "en algún tramo de la vuelta la caravana llevaría más de lo que cabe"),
    }
}

/// Por qué una parada en plaza ajena no se puede comerciar hoy (Comercio_Caravanas §5.8.8).
enum FalloAjeno {
    SinAcuerdo,
    SinMercado,
    SinOrden(Recurso),
}

/// La plaza de la parada en que está la caravana: su origen o la parada de fuera en que está.
fn plaza_de_parada(c: &Caravana) -> Option<u64> {
    let e = c.encargo.as_ref()?;
    Some(u64::from(if e.punta == Punta::Origen { c.origen } else { e.plaza_fuera() }))
}

/// Las paradas de una orden de encargo después del destino, con sus plazas en el formato del encargo.
fn paradas_en(mas: &[(u64, Parada)]) -> Vec<ParadaEn> {
    mas.iter().map(|(plaza, parada)| ParadaEn { plaza: id32(*plaza), parada: parada.clone() }).collect()
}

/// Quién oye un paso del encargo en `plaza` (Comercio_Caravanas §12): la plaza de la parada y, si es otra, el origen de la caravana, que así sabe lo que hace fuera.
fn oyentes_de_parada(c: &Caravana, plaza: u64) -> Vec<u64> {
    let origen = u64::from(c.origen);
    if plaza == origen { vec![plaza] } else { vec![plaza, origen] }
}

/// El rechazo de un [`ErrorCaravana`] sobre una copia de la caravana.
fn rechazo_en_caravana(e: ErrorCaravana, version: u64) -> Respuesta {
    let (codigo, mensaje) = rechazo_de_caravana(e);
    Respuesta::rechazo(codigo, mensaje, version)
}

impl Nucleo {
    /// Las órdenes de encargo (`EncargarCaravana`, `CambiarEncargo`, `CancelarEncargo`). `Ok(())` = cambió algo; rechazos y «sin cambios»
    /// salen como `Err` sin haber tocado el estado.
    pub(super) fn ejecutar_encargos(&mut self, t: Instante, p: &Peticion) -> Result<(), Respuesta> {
        match &p.comando {
            Comando::EncargarCaravana { caravana, destino, modo, salir_en, en_origen, en_destino, mas } => {
                self.encargar(t, p, *caravana, Encargo::nuevo(*modo, id32(*destino), *salir_en, en_origen.clone(), en_destino.clone()).con_mas(paradas_en(mas)))
            }
            Comando::CambiarEncargo { caravana, destino, salir_en, en_origen, en_destino, mas } => {
                self.cambiar_encargo(t, p, *caravana, *destino, *salir_en, [en_origen.clone(), en_destino.clone()], paradas_en(mas))
            }
            Comando::CancelarEncargo { caravana } => self.cancelar_encargo(t, p, *caravana),
            Comando::DetenerEncargo { caravana } => self.detener_encargo(t, p, *caravana),
            Comando::TomarOrdenADistancia { asentamiento, orden, cantidad } => self.tomar_orden_a_distancia(t, p, *asentamiento, *orden, *cantidad),
            _ => unreachable!("solo se llama con órdenes de encargo"),
        }
    }

    /// Comercio_Caravanas §5.8.2 y §5.8.3: valida `nuevo` como encargo de la caravana `i` (de la plaza `origen`) y lo compara con sus plazas, que existen.
    fn validar_encargo(&self, nuevo: &Encargo, i: usize, origen: u64, t: Instante) -> Result<(), Respuesta> {
        let faccion = self.estado.asentamientos[&origen].faccion;
        let propia = |p: u32| self.estado.asentamientos.get(&u64::from(p)).is_some_and(|a| a.faccion == faccion);
        let contexto = ContextoEncargo {
            origen: id32(origen),
            destino_propio: propia(nuevo.destino),
            mas_propias: nuevo.mas.iter().map(|p| propia(p.plaza)).collect(),
            capacidad: self.capacidad_de_caravana(&self.estado.comercio.flota[i]),
            ahora: t,
            max_programacion: self.estado.reglas.economia.comercio.flota.max_programacion,
        };
        nuevo.validar(&contexto).map_err(|e| {
            let (codigo, mensaje) = rechazo_de_encargo(e);
            Respuesta::rechazo(codigo, mensaje, self.estado.version)
        })?;
        let paradas = std::iter::once((u64::from(nuevo.destino), &nuevo.en_destino)).chain(nuevo.mas.iter().map(|p| (u64::from(p.plaza), &p.parada)));
        for (plaza, parada) in paradas.filter(|&(plaza, _)| !propia(plaza as u32)) {
            self.parada_ajena_vale(faccion, plaza, parada, t).map_err(|f| {
                let (codigo, mensaje) = match f {
                    FalloAjeno::SinAcuerdo => (rechazos::ENCARGO_SIN_ACUERDO, ids::asentamiento(plaza)),
                    FalloAjeno::SinMercado => (rechazos::MERCADO_SIN_MERCADO, ids::asentamiento(plaza)),
                    FalloAjeno::SinOrden(r) => (rechazos::ENCARGO_SIN_ORDEN, format!("{}: ninguna orden activa de {} sirve la línea", ids::asentamiento(plaza), r.nombre())),
                };
                Respuesta::rechazo(codigo, mensaje, self.estado.version)
            })?;
        }
        Ok(())
    }

    /// Comercio_Caravanas §5.8.8: la parada en la plaza ajena `plaza` se puede comerciar hoy si la Facción del origen comercia con la suya, la plaza tiene Mercado activo y cada línea de `dejar` (vender)
    /// tiene una orden de compra vigente de su recurso con precio ≥ `precio_min`, y cada una de `recoger` (comprar) una de venta con precio ≤ `precio_max`.
    fn parada_ajena_vale(&self, faccion: u32, plaza: u64, parada: &Parada, t: Instante) -> Result<(), FalloAjeno> {
        let a = &self.estado.asentamientos[&plaza];
        if !self.estado.comercian(faccion, a.faccion) {
            return Err(FalloAjeno::SinAcuerdo);
        }
        if nivel_mercado(a).is_none() {
            return Err(FalloAjeno::SinMercado);
        }
        let hay = |tipo, recurso, vale: &dyn Fn(i64) -> bool| self.estado.comercio.libro.ordenes.iter().any(|o| u64::from(o.asentamiento) == plaza && o.vigente(t) && o.tipo == tipo && o.recurso == recurso && vale(o.precio_unitario));
        let dejar = parada.dejar.iter().find(|l| !hay(TipoOrden::Compra, l.recurso, &|p| l.precio_min.is_some_and(|m| p >= m))).map(|l| l.recurso);
        let recoger = parada.recoger.iter().find(|l| !hay(TipoOrden::Venta, l.recurso, &|p| l.precio_max.is_some_and(|m| p <= m))).map(|l| l.recurso);
        dejar.or(recoger).map_or(Ok(()), |r| Err(FalloAjeno::SinOrden(r)))
    }

    /// Lo que impide comerciar en la parada de fuera en que está la caravana `c`, si es de una plaza ajena y ya no vale.
    fn fallo_de_parada_ajena(&self, c: &Caravana, t: Instante) -> Option<FalloAjeno> {
        let e = c.encargo.as_ref()?;
        let faccion = self.estado.asentamientos.get(&u64::from(c.origen))?.faccion;
        (self.destino_propio(c) == Some(false)).then(|| self.parada_ajena_vale(faccion, u64::from(e.plaza_fuera()), e.parada_fuera(), t).err()).flatten()
    }

    /// Una parada ajena que ya no vale al llegar (Comercio_Caravanas §5.8.8): avisa al dueño, cancela el encargo entero y la caravana vuelve a su origen sin estancia, donde `terminar` la deja `disponible`.
    fn cancelar_por_parada_ajena(&mut self, t: Instante, id: u64, fallo: FalloAjeno) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let c = &mut self.estado.comercio.flota[i];
        let origen = u64::from(c.origen);
        let e = c.encargo.as_mut().expect("llegó con encargo");
        (e.cancelado, e.llego_en) = (true, None);
        let plaza = u64::from(e.plaza_fuera());
        let (motivo, recurso) = match fallo {
            FalloAjeno::SinAcuerdo => ("sin_acuerdo", None),
            FalloAjeno::SinMercado => ("sin_mercado", None),
            FalloAjeno::SinOrden(r) => ("sin_orden", Some(r)),
        };
        let valores = [("motivo", Some(motivo)), ("recurso", recurso.map(Recurso::nombre))].into_iter().filter_map(|(k, v)| Some((k, Dato::Texto(v?.into())))).collect();
        let punto = self.estado.asentamientos.get(&origen).map(|a| a.posicion);
        let datos = vec![("caravana", id as i64), ("plaza", plaza as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![origen], punto, valores, ..EventoNucleo::nuevo("comercio.encargo_cancelado", t, datos) });
        self.salir(t, id);
    }

    /// `EncargarCaravana` (Comercio_Caravanas §5.8.3 y §5.8.4): la caravana comercial `disponible` queda `Esperando` en su origen con el encargo; con hora de salida espera a ella, y sin
    /// hora empieza ya a cargar.
    fn encargar(&mut self, t: Instante, p: &Peticion, caravana: u64, nuevo: Encargo) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let (i, origen) = self.caravana_de_orden(p, caravana)?;
        let destino = u64::from(nuevo.destino);
        self.plaza_o_rechazo(destino)?;
        for p in &nuevo.mas {
            self.plaza_o_rechazo(u64::from(p.plaza))?;
        }
        if self.estado.comercio.flota[i].encargo.is_some() {
            return Err(Respuesta::rechazo(rechazos::ENCARGO_YA_TIENE, "la caravana ya tiene un encargo: se cambia o se cancela", v));
        }
        self.validar_encargo(&nuevo, i, origen, t)?;
        let (modo, salir_en) = (nuevo.modo, nuevo.salir_en);
        let plazas = nuevo.plazas(id32(origen));
        let mut copia = self.estado.comercio.flota[i].clone();
        copia.dar_encargo(nuevo).map_err(|e| rechazo_en_caravana(e, v))?;
        if !self.circuito_por_tierra(&plazas, t) {
            return Err(rechazo_en_caravana(ErrorCaravana::SinRuta, v));
        }
        self.estado.comercio.flota[i] = copia;
        self.tr.tocar(Clase::Caravana, caravana);
        self.emitir_comercio(t, EventoComercio::EncargoDado { caravana, destino: id32(destino), modo }, vec![origen, destino], &[]);
        match salir_en {
            Some(hora) => self.programar_comercio(hora, entidad_caravana(caravana), SucesoComercio::FinPasoEncargo),
            None => self.cargar(t, caravana, false),
        }
        Ok(())
    }

    /// `CambiarEncargo` (Comercio_Caravanas §5.8.7): sustituye el destino y las paradas y conserva `vueltas`, `punta`, `fase`, `fin_paso` y `cancelado`, así que el paso en curso sigue
    /// y lo nuevo vale desde el siguiente. El destino solo cambia con la caravana `Esperando` en el origen; la hora de salida solo cuenta mientras el envío espera a ella.
    fn cambiar_encargo(&mut self, t: Instante, p: &Peticion, caravana: u64, destino: u64, salir_en: Option<Instante>, paradas: [Parada; 2], mas: Vec<ParadaEn>) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let [en_origen, en_destino] = paradas;
        let (i, origen) = self.caravana_de_orden(p, caravana)?;
        self.plaza_o_rechazo(destino)?;
        for p in &mas {
            self.plaza_o_rechazo(u64::from(p.plaza))?;
        }
        let c = &self.estado.comercio.flota[i];
        let Some(actual) = c.encargo.clone() else {
            return Err(Respuesta::rechazo(rechazos::ENCARGO_NO_TIENE, "la caravana no tiene encargo", v));
        };
        let en_origen_esperando = c.estado == EstadoCaravana::Esperando && actual.punta == Punta::Origen;
        // Las plazas del circuito solo cambian con la caravana esperando en su origen; las líneas, siempre (Comercio_Caravanas §5.8.11).
        let otras_plazas = id32(destino) != actual.destino || mas.iter().map(|p| p.plaza).ne(actual.mas.iter().map(|p| p.plaza));
        if otras_plazas && !en_origen_esperando {
            return Err(rechazo_en_caravana(ErrorCaravana::NoDisponible, v));
        }
        let espera_su_hora = en_origen_esperando && actual.vueltas == 0 && actual.fase == Fase::Espera && actual.salir_en.is_some_and(|hora| hora > t);
        let mut nuevo = Encargo { destino: id32(destino), salir_en: if espera_su_hora { salir_en } else { None }, en_origen, en_destino, mas, ..actual.clone() };
        self.validar_encargo(&nuevo, i, origen, t)?;
        if !espera_su_hora {
            nuevo.salir_en = actual.salir_en;
        }
        if nuevo == actual {
            return Err(Respuesta::sin_cambios(v));
        }
        if otras_plazas && !self.circuito_por_tierra(&nuevo.plazas(id32(origen)), t) {
            return Err(rechazo_en_caravana(ErrorCaravana::SinRuta, v));
        }
        let nueva_hora = nuevo.salir_en;
        let cambia_la_hora = nueva_hora != actual.salir_en;
        self.estado.comercio.flota[i].encargo = Some(nuevo);
        self.tr.tocar(Clase::Caravana, caravana);
        if espera_su_hora && cambia_la_hora {
            self.invalidar_comercio(entidad_caravana(caravana));
            match nueva_hora {
                Some(hora) => self.programar_comercio(hora, entidad_caravana(caravana), SucesoComercio::FinPasoEncargo),
                None => self.cargar(t, caravana, false),
            }
        }
        Ok(())
    }

    /// `CancelarEncargo` (Comercio_Caravanas §5.8.7): esperando en el origen termina ya; esperando en el destino sale ya de vuelta sin dejar ni recoger más; en ruta marca
    /// el encargo como cancelado y la caravana acaba el tramo, no comercia en el destino y termina al llegar al origen.
    fn cancelar_encargo(&mut self, t: Instante, p: &Peticion, caravana: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let (i, _) = self.caravana_de_orden(p, caravana)?;
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else {
            return Err(Respuesta::rechazo(rechazos::ENCARGO_NO_TIENE, "la caravana no tiene encargo", v));
        };
        if e.cancelado {
            return Err(Respuesta::sin_cambios(v));
        }
        let (esperando, punta) = (c.estado == EstadoCaravana::Esperando, e.punta);
        if esperando && punta == Punta::Origen {
            self.terminar(t, caravana, MotivoEncargo::Cancelado);
            return Ok(());
        }
        self.estado.comercio.flota[i].encargo.as_mut().expect("comprobado arriba").cancelado = true;
        self.tr.tocar(Clase::Caravana, caravana);
        if esperando {
            self.invalidar_comercio(entidad_caravana(caravana));
            self.salir(t, caravana);
        }
        Ok(())
    }

    /// `DetenerEncargo` (pedido del autor del 2026-11-04, «detener ruta»): esperando en el origen termina ya, como al cancelar; si no, marca la ruta como detenida y la caravana acaba la ida y
    /// vuelta en curso comerciando como siempre y termina al descargar en el origen ([`Nucleo::acabar_descarga`]). Un envío ya acaba solo al volver, y una ruta cancelada o ya detenida no
    /// cambia: «sin cambios».
    fn detener_encargo(&mut self, t: Instante, p: &Peticion, caravana: u64) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let (i, _) = self.caravana_de_orden(p, caravana)?;
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else {
            return Err(Respuesta::rechazo(rechazos::ENCARGO_NO_TIENE, "la caravana no tiene encargo", v));
        };
        if e.modo == Modo::Envio || e.cancelado || e.detener {
            return Err(Respuesta::sin_cambios(v));
        }
        if c.estado == EstadoCaravana::Esperando && e.punta == Punta::Origen {
            self.terminar(t, caravana, MotivoEncargo::Detenido);
            return Ok(());
        }
        self.estado.comercio.flota[i].encargo.as_mut().expect("comprobado arriba").detener = true;
        self.tr.tocar(Clase::Caravana, caravana);
        Ok(())
    }

    /// `TomarOrdenADistancia` (tanda 69 §7): desde el Mercado de la plaza `plaza`, toma `cantidad` (como mucho lo que le quede) de la orden de mercado `orden` de otra plaza, con acuerdo comercial (o alianza o vasallaje) con su Facción: no hace falta informe. Lanza
    /// un envío en la primera caravana libre de la plaza cuya capacidad llega, con una línea hecha con la orden y su precio como tope; la mercancía viaja y el oro no (el encargo en un mercado ajeno
    /// lo mueve la capital). La orden no se reserva: al llegar, la caravana comercia con lo que quede.
    fn tomar_orden_a_distancia(&mut self, t: Instante, p: &Peticion, plaza: u64, orden: u64, cantidad: Mil) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let a = self.plaza_o_rechazo(plaza)?;
        self.autorizar_en_plaza(p, plaza, None)?;
        if nivel_mercado(a).is_none() {
            return Err(rechazo(rechazos::MERCADO_SIN_MERCADO, "la plaza no tiene un Mercado activo".into()));
        }
        let faccion = a.faccion;
        let libro = &self.estado.comercio.libro;
        let o = libro.buscar(orden).ok_or_else(|| rechazo(rechazos::ORDEN_DESCONOCIDA, ids::orden_de_mercado(orden)))?;
        if o.estado != EstadoOrden::Activa || libro.orden(orden).is_none() {
            return Err(rechazo(rechazos::ORDEN_NO_ACTIVA, format!("{} ya no está activa", ids::orden_de_mercado(orden))));
        }
        if cantidad <= 0 {
            return Err(rechazo(rechazos::ORDEN_CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero".into()));
        }
        let (destino, recurso, precio, vende_la_otra) = (u64::from(o.asentamiento), o.recurso, o.precio_unitario, o.tipo == TipoOrden::Venta);
        // No se pide más de lo que le queda a la orden.
        let cantidad = cantidad.min(o.pendiente());
        if !self.estado.comercian(faccion, self.plaza_o_rechazo(destino)?.faccion) {
            return Err(rechazo(rechazos::ENCARGO_SIN_ACUERDO, ids::asentamiento(destino)));
        }
        let libres = self.estado.comercio.flota.iter().filter(|c| u64::from(c.origen) == plaza && c.tipo == TipoCaravana::Comercial && c.estado == EstadoCaravana::Disponible);
        let caravana = libres.filter(|c| self.capacidad_de_caravana(c) >= cantidad).map(|c| c.id).min();
        let caravana = caravana.ok_or_else(|| rechazo_en_caravana(ErrorCaravana::NoDisponible, v))?;
        // Si la otra plaza vende, la caravana le compra allí; si compra, lleva de su almacén lo que le vende.
        let (en_origen, en_destino) = if vende_la_otra {
            (Parada::default(), Parada { recoger: vec![LineaRecoger { recurso, cantidad, precio_max: Some(precio) }], ..Parada::default() })
        } else {
            (Parada { recoger: vec![LineaRecoger { recurso, cantidad, precio_max: None }], ..Parada::default() }, Parada { dejar: vec![LineaDejar { recurso, tope: Some(cantidad), precio_min: Some(precio) }], ..Parada::default() })
        };
        self.encargar(t, p, caravana, Encargo::nuevo(Modo::Envio, id32(destino), None, en_origen, en_destino))
    }

    // ───────────────────────────── El ciclo ─────────────────────────────

    /// Hay rutas por tierra entre cada par de paradas seguidas del circuito, contando el cierre (Comercio_Caravanas §5.8.11).
    fn circuito_por_tierra(&mut self, plazas: &[u32], t: Instante) -> bool {
        (0..plazas.len()).all(|i| self.trazar_ruta_comercial(u64::from(plazas[i]), u64::from(plazas[(i + 1) % plazas.len()]), t).is_some())
    }

    /// «La parada sigue vigente» (Comercio_Caravanas §5.8.4 y §5.8.11): la parada de fuera `k` existe y, en una ruta, es de la Facción del origen o ya
    /// era una parada de plaza ajena (tiene líneas y todas llevan precio). En un envío basta con que exista.
    fn parada_vigente(&self, c: &Caravana, k: usize) -> bool {
        let Some(e) = c.encargo.as_ref() else { return false };
        let Some((plaza, parada)) = e.fuera_en(k) else { return false };
        // Una parada propia no lleva precios (`encargo.linea_invalida`), así que una con líneas y todas con precio se dio como parada de plaza ajena.
        // Sin líneas no se sabe: cuenta como propia, y si la plaza ya no lo es, se salta (no tenía nada que hacer allí).
        let lineas = parada.recoger.len() + parada.dejar.len();
        let con_precios = lineas > 0 && parada.recoger.iter().all(|l| l.precio_max.is_some()) && parada.dejar.iter().all(|l| l.precio_min.is_some());
        self.es_propia(c, plaza).is_some_and(|propia| propia || e.modo == Modo::Envio || con_precios)
    }

    /// «El destino sigue vigente»: la parada de fuera en que está o hacia la que va.
    fn destino_vigente(&self, c: &Caravana) -> bool {
        c.encargo.as_ref().is_some_and(|e| self.parada_vigente(c, e.tramo as usize))
    }

    /// Si la plaza existe, si es de la Facción del origen de la caravana.
    fn es_propia(&self, c: &Caravana, plaza: u32) -> Option<bool> {
        let p = self.estado.asentamientos.get(&u64::from(plaza))?;
        Some(self.estado.asentamientos.get(&u64::from(c.origen)).is_some_and(|o| o.faccion == p.faccion))
    }

    /// Si la parada de fuera en que está existe, si es de la Facción del origen.
    fn destino_propio(&self, c: &Caravana) -> Option<bool> {
        self.es_propia(c, c.encargo.as_ref()?.plaza_fuera())
    }

    /// La parada a la que sale la caravana desde donde está ([`Encargo::siguiente`]), saltando las de fuera que ya no valen; cada salto emite
    /// `comercio.parada_saltada` (Comercio_Caravanas §5.8.11). Desde el origen, `None` si no queda ninguna parada válida: el encargo termina `destino_perdido`.
    fn siguiente_parada(&mut self, t: Instante, id: u64) -> Option<(Punta, u8)> {
        let c = self.estado.comercio.caravana(id)?;
        let e = c.encargo.as_ref()?;
        let (desde_origen, mut hacia) = (e.punta == Punta::Origen, e.siguiente());
        let mut saltadas = Vec::new();
        while hacia.0 == Punta::Destino && !self.parada_vigente(c, hacia.1 as usize) {
            saltadas.push(e.fuera_en(hacia.1 as usize).map_or(0, |(p, _)| p));
            hacia = if (hacia.1 as usize) < e.mas.len() { (Punta::Destino, hacia.1 + 1) } else { (Punta::Origen, 0) };
        }
        let origen = u64::from(c.origen);
        for plaza in saltadas {
            self.emitir_propio(t, "comercio.parada_saltada", vec![origen], vec![("caravana", id as i64), ("plaza", plaza as i64)]);
        }
        (!(desde_origen && hacia.0 == Punta::Origen)).then_some(hacia)
    }

    /// Paso 1 · Llegada (Comercio_Caravanas §5.8.4): la caravana acaba de quedar `Esperando` en una punta, con los peajes ya cobrados.
    pub(super) fn llegada_a_parada(&mut self, t: Instante, id: u64, punta: Punta) {
        self.retirar_plan(id);
        if let Some(e) = self.estado.comercio.posicion_caravana(id).and_then(|i| self.estado.comercio.flota[i].encargo.as_mut()) {
            e.llego_en = Some(t);
        }
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        let Some(e) = c.encargo.as_ref() else { return };
        let cancelado = e.cancelado;
        if punta == Punta::Origen {
            // Un destino perdido gana a un encargo cancelado (Comercio_Caravanas §5.8.7, «Fin del encargo»): no queda ninguna parada de fuera que valga.
            let vigente = (0..=e.mas.len()).any(|k| self.parada_vigente(c, k));
            if !vigente {
                self.terminar(t, id, MotivoEncargo::DestinoPerdido);
            } else if cancelado {
                self.terminar(t, id, MotivoEncargo::Cancelado);
            } else {
                self.descargar(t, id);
            }
        } else if cancelado {
            self.salir(t, id);
        } else if !self.destino_vigente(c) {
            // Una parada que ya no vale no tiene estancia: sigue a la siguiente en el acto.
            let plaza = e.plaza_fuera();
            if let Some(e) = self.estado.comercio.posicion_caravana(id).and_then(|i| self.estado.comercio.flota[i].encargo.as_mut()) {
                e.llego_en = None;
            }
            let origen = u64::from(self.estado.comercio.caravana(id).map_or(0, |c| c.origen));
            self.emitir_propio(t, "comercio.parada_saltada", vec![origen], vec![("caravana", id as i64), ("plaza", plaza as i64)]);
            self.salir(t, id);
        } else if let Some(fallo) = self.fallo_de_parada_ajena(c, t) {
            self.cancelar_por_parada_ajena(t, id, fallo);
        } else {
            self.descargar(t, id);
        }
    }

    /// Paso 2 · Descarga: en una plaza propia deja lo que dice la parada y tira o conserva el sobrante. Una ruta, y toda descarga en el origen, deja directo en el almacén; un envío en
    /// su destino la liquida como una entrega (comisión y recargo). En una plaza ajena vende a sus órdenes de compra ([`Nucleo::comerciar_caravana`]). Tarda `tiempoDescarga` por carro que mueve algo.
    fn descargar(&mut self, t: Instante, id: u64) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else { return };
        let (origen, en_origen) = (u64::from(c.origen), e.punta == Punta::Origen);
        let plaza = if en_origen { origen } else { u64::from(e.plaza_fuera()) };
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        if !en_origen && self.destino_propio(c) == Some(false) {
            return self.vender_en_ajena(t, id, i, plaza);
        }
        let parada = if en_origen { &e.en_origen } else { e.parada_fuera() };
        let reparto = repartir_descarga(&c.contenido, &parada.dejar, parada.desechar_sobrante, &a.economia.almacen);
        let carros = carros_del_paso(total(&reparto.entra) + total(&reparto.tirado), self.capacidad_de_caravana(c), c.carros_con_traccion().count());
        let liquida = e.modo == Modo::Envio && !en_origen;
        let comision = if liquida {
            self.liquidar_entrega(t, origen, plaza, &reparto.entra).map_or(0, |entrega| entrega.comision)
        } else {
            let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
            for (&r, &n) in &reparto.entra {
                almacen.agregar(r, n);
            }
            0
        };
        let c = &mut self.estado.comercio.flota[i];
        for (r, &n) in reparto.entra.iter().chain(&reparto.tirado) {
            *c.contenido.get_mut(r).expect("lo que deja lo lleva") -= n;
        }
        c.contenido.retain(|_, n| *n > 0);
        self.cerrar_descarga(t, id, reparto.entra, total(&reparto.tirado), carros, comision);
    }

    /// Comercio_Caravanas §5.8.8 · Descarga en una plaza ajena: sin Mercado activo la caravana sale ya con lo que lleva; con él, vende y tarda `tiempoDescarga` por carro de lo vendido. No tira nada.
    fn vender_en_ajena(&mut self, t: Instante, id: u64, i: usize, plaza: u64) {
        let Some(vendido) = self.comerciar_caravana(t, i, plaza, true) else { return self.salir(t, id) };
        let c = &self.estado.comercio.flota[i];
        let carros = carros_del_paso(total(&vendido), self.capacidad_de_caravana(c), c.carros_con_traccion().count());
        self.cerrar_descarga(t, id, vendido, 0, carros, 0);
    }

    /// Cierra el paso de descarga ya aplicado a la caravana: lo anota en su encargo, emite el hecho y espera lo que tarden sus `carros` o sigue ya.
    fn cerrar_descarga(&mut self, t: Instante, id: u64, entra: Mercancia, tirado: Mil, carros: u32, comision: Mil) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let Some(plaza) = plaza_de_parada(&self.estado.comercio.flota[i]) else { return };
        let fin_paso = (carros > 0).then(|| t + self.estado.reglas.economia.comercio.encargo.tiempo_descarga * i64::from(carros));
        let c = &mut self.estado.comercio.flota[i];
        let (a_bordo, oyentes) = (total(&c.contenido), oyentes_de_parada(c, plaza));
        let e = c.encargo.as_mut().expect("plaza_de_parada comprobó el encargo");
        (e.fase, e.fin_paso, e.inicio_paso) = (Fase::Descarga, fin_paso, fin_paso.map(|_| t));
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, plaza);
        let hecho = EventoComercio::CaravanaDescarga { caravana: id, plaza: id32(plaza), entra, tirado, a_bordo, carros, fin_paso: fin_paso.unwrap_or(0), comision };
        self.emitir_comercio(t, hecho, oyentes, &[]);
        match fin_paso {
            Some(fin) => self.programar_comercio(fin, entidad_caravana(id), SucesoComercio::FinPasoEncargo),
            None => self.acabar_descarga(t, id),
        }
    }

    /// Acaba la descarga: en el origen de un envío el encargo está cumplido, y en el de una ruta detenida termina (2026-11-04); en los demás casos sigue la carga.
    fn acabar_descarga(&mut self, t: Instante, id: u64) {
        let Some(e) = self.estado.comercio.caravana(id).and_then(|c| c.encargo.as_ref()) else { return };
        if e.modo == Modo::Envio && e.punta == Punta::Origen {
            self.terminar(t, id, MotivoEncargo::Cumplido);
        } else if e.detener && e.punta == Punta::Origen {
            self.terminar(t, id, MotivoEncargo::Detenido);
        } else {
            self.cargar(t, id, false);
        }
    }

    /// Paso 3 · Carga: en una plaza ajena compra a sus órdenes de venta (sin esperar existencias: lleva lo que haya). En una plaza propia toma del almacén lo que dice la parada. Con `esperar_existencias` y algo que falta espera con un pulso por minuto (el hecho sale al empezar la
    /// espera, `en_pulso` es que ya estaba esperando); si no, sube lo tomado y tarda `tiempoCarga` por carro que mueve algo. Antes de cargar en el origen, el destino debe seguir vigente.
    fn cargar(&mut self, t: Instante, id: u64, en_pulso: bool) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else { return };
        let en_origen = e.punta == Punta::Origen;
        if en_origen && !(0..=e.mas.len()).any(|k| self.parada_vigente(c, k)) {
            return self.terminar(t, id, MotivoEncargo::DestinoPerdido);
        }
        let plaza = if en_origen { u64::from(c.origen) } else { u64::from(e.plaza_fuera()) };
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return self.salir(t, id) };
        if !en_origen && self.destino_propio(c) == Some(false) {
            return self.comprar_en_ajena(t, id, i, plaza);
        }
        if e.llego_en.is_none() {
            // La primera carga en el origen, al darse el encargo o a su hora: aquí empieza la estancia.
            self.estado.comercio.flota[i].encargo.as_mut().expect("comprobado arriba").llego_en = Some(t);
        }
        let c = &self.estado.comercio.flota[i];
        let e = c.encargo.as_ref().expect("comprobado arriba");
        let parada = if en_origen { &e.en_origen } else { e.parada_fuera() };
        let capacidad = self.capacidad_de_caravana(c);
        let carros_con_animal = c.carros_con_traccion().count();
        let toma = match a_recoger(&c.contenido, &parada.recoger, parada.esperar_existencias, capacidad, &a.economia.almacen) {
            Ok(toma) => toma,
            Err(falta) => {
                let e = self.estado.comercio.flota[i].encargo.as_mut().expect("comprobado arriba");
                (e.fase, e.fin_paso, e.inicio_paso) = (Fase::Espera, None, None);
                self.tr.tocar(Clase::Caravana, id);
                self.programar_comercio(t + MS_POR_MINUTO, entidad_caravana(id), SucesoComercio::PulsoEncargo);
                if !en_pulso {
                    let oyentes = oyentes_de_parada(&self.estado.comercio.flota[i], plaza);
                    self.emitir_comercio(t, EventoComercio::CaravanaEspera { caravana: id, plaza: id32(plaza), falta }, oyentes, &[]);
                }
                return;
            }
        };
        let carros = carros_del_paso(total(&toma), capacidad, carros_con_animal);
        let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
        let c = &mut self.estado.comercio.flota[i];
        for (&r, &n) in &toma {
            *c.contenido.entry(r).or_insert(0) += almacen.quitar(r, n);
        }
        self.cerrar_carga(t, id, toma, carros);
    }

    /// Comercio_Caravanas §5.8.8 · Carga en una plaza ajena: sin Mercado activo la caravana sale sin comprar; con él, compra lo que haya y tarda
    /// `tiempoCarga` por carro de lo comprado.
    fn comprar_en_ajena(&mut self, t: Instante, id: u64, i: usize, plaza: u64) {
        let Some(comprado) = self.comerciar_caravana(t, i, plaza, false) else { return self.salir(t, id) };
        let c = &self.estado.comercio.flota[i];
        let carros = carros_del_paso(total(&comprado), self.capacidad_de_caravana(c), c.carros_con_traccion().count());
        self.cerrar_carga(t, id, comprado, carros);
    }

    /// Cierra el paso de carga ya aplicado a la caravana: sin carros que muevan algo sale ya; si no, lo anota en su encargo, emite el hecho y espera lo que tarden sus `carros`.
    fn cerrar_carga(&mut self, t: Instante, id: u64, tomado: Mercancia, carros: u32) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let Some(plaza) = plaza_de_parada(&self.estado.comercio.flota[i]) else { return };
        self.tr.tocar(Clase::Caravana, id);
        if carros == 0 {
            return self.salir(t, id);
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        let fin_paso = t + self.estado.reglas.economia.comercio.encargo.tiempo_carga * i64::from(carros);
        let e = self.estado.comercio.flota[i].encargo.as_mut().expect("plaza_de_parada comprobó el encargo");
        (e.fase, e.fin_paso, e.inicio_paso) = (Fase::Carga, Some(fin_paso), Some(t));
        let oyentes = oyentes_de_parada(&self.estado.comercio.flota[i], plaza);
        self.emitir_comercio(t, EventoComercio::CaravanaCarga { caravana: id, plaza: id32(plaza), tomado, carros, fin_paso }, oyentes, &[]);
        self.programar_comercio(fin_paso, entidad_caravana(id), SucesoComercio::FinPasoEncargo);
    }

    /// Comercio_Caravanas §5.8.8 · La caravana `i` comercia en la plaza ajena `plaza` con las órdenes de su mercado: vende con las líneas de `dejar` de la parada de destino o compra con las de
    /// `recoger` ([`vender`], [`comprar`]). `None` si la plaza no tiene Mercado activo o ya no existe ella o el origen: no se comercia. Si no, lo servido por recurso (vacío si nada casó).
    fn comerciar_caravana(&mut self, t: Instante, i: usize, plaza: u64, vende: bool) -> Option<Mercancia> {
        let c = &self.estado.comercio.flota[i];
        let parada = c.encargo.as_ref()?.parada_fuera().clone();
        let (id, capacidad) = (c.id, self.capacidad_de_caravana(c));
        let faccion = self.estado.asentamientos.get(&u64::from(c.origen))?.faccion;
        let pd = self.estado.asentamientos.get(&plaza)?;
        nivel_mercado(pd)?;
        let contexto = ContextoParada { plaza_id: id32(plaza), ahora: t, factor_comision_externa: self.factores_de(pd).comision_externa, capacidad };
        let cr = self.estado.reglas.economia.comercio.clone();
        let antes = self.ordenes_del_libro();
        // El oro de la compra sale de la capital de la Facción del origen y el de la venta entra en ella: la bolsa es lo que tiene, y al volver se guarda lo que quede, topado por su capacidad.
        let capital = self.plaza_de_oro(u64::from(self.estado.comercio.flota[i].origen));
        let mut bolsa = self.estado.asentamientos.get(&capital)?.economia.almacen.cantidad(Recurso::Oro);
        let oro_antes = bolsa;
        let oro_plaza_antes = pd.economia.almacen.cantidad(Recurso::Oro) as f64 / 1000.0;
        let Estado { comercio, asentamientos, .. } = &mut self.estado;
        let almacen = &mut asentamientos.get_mut(&plaza)?.economia.almacen;
        let EstadoComercio { flota, libro, .. } = comercio;
        let a_bordo = &mut flota[i].contenido;
        let tratos = if vende {
            vender(&cr, &parada.dejar, &mut libro.ordenes, almacen, a_bordo, &mut bolsa, &contexto)
        } else {
            comprar(&cr, &parada.recoger, &mut libro.ordenes, almacen, a_bordo, &mut bolsa, &contexto)
        };
        let reserva = &mut asentamientos.get_mut(&capital)?.economia.almacen;
        reserva.quitar(Recurso::Oro, oro_antes);
        reserva.agregar(Recurso::Oro, bolsa);
        self.tr.tocar(Clase::Asentamiento, capital);
        if log_comercio() {
            let oro = |p: u64| self.estado.asentamientos.get(&p).map_or(0, |a| a.economia.almacen.cantidad(Recurso::Oro)) as f64 / 1000.0;
            let lotes: Vec<String> = tratos.iter().map(|x| format!("orden {} · {} u · {} oro", x.orden, x.servido.cantidad as f64 / 1000.0, x.servido.oro_movido as f64 / 1000.0)).collect();
            eprintln!(
                "comercio: t={t} caravana {id} {} en as-{plaza}: capital as-{capital} oro {} -> {} · plaza as-{plaza} oro {oro_plaza_antes} -> {} · {}",
                if vende { "vende" } else { "compra" },
                oro_antes as f64 / 1000.0,
                oro(capital),
                oro(plaza),
                if lotes.is_empty() { "nada casó".to_string() } else { lotes.join("; ") }
            );
        }
        let servido = self.por_recurso(&tratos);
        if !tratos.is_empty() {
            self.tras_servir(t, plaza, &antes, ("caravana", id), faccion, &tratos);
        }
        Some(servido)
    }

    /// Paso 4 · Salida hacia la otra punta con ruta nueva. Del origen, si el destino ya no sigue vigente o no hay ruta, el encargo termina; del destino la vuelta usa siempre la Facción
    /// del origen y, sin ruta (no debería pasar: la ida existía), la caravana se pierde.
    fn salir(&mut self, t: Instante, id: u64) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let minimo = self.estado.reglas.economia.comercio.encargo.parada_minima;
        // Ninguna estancia en una plaza dura menos de `ENCARGO.paradaMinimaMinutos` (2026-11-23): si la descarga y la carga acabaron antes, espera ahí.
        if let Some(e) = self.estado.comercio.flota[i].encargo.as_mut() {
            if let Some(hasta) = e.llego_en.map(|l| l + minimo).filter(|&h| t < h) {
                (e.fase, e.fin_paso, e.inicio_paso) = (Fase::Carga, Some(hasta), Some(e.inicio_paso.unwrap_or(t)));
                self.tr.tocar(Clase::Caravana, id);
                self.programar_comercio(hasta, entidad_caravana(id), SucesoComercio::FinPasoEncargo);
                return;
            }
        }
        let de_ida = self.estado.comercio.flota[i].encargo.as_ref().is_some_and(|e| e.punta == Punta::Origen);
        let Some(mut hacia) = self.siguiente_parada(t, id) else {
            return self.terminar(t, id, MotivoEncargo::DestinoPerdido);
        };
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else { return };
        let origen = u64::from(c.origen);
        let (desde, aqui) = (if de_ida { origen } else { u64::from(e.plaza_fuera()) }, c.posicion);
        let plaza_de = |e: &Encargo, h: (Punta, u8)| if h.0 == Punta::Origen { origen } else { e.fuera_en(h.1 as usize).map_or(origen, |(p, _)| u64::from(p)) };
        let mut hasta = plaza_de(e, hacia);
        let faccion = self.estado.asentamientos.get(&origen).map(|o| o.faccion);
        let mut trazado = if de_ida {
            self.trazar_ruta_comercial(origen, hasta, t)
        } else {
            let pos = self.estado.asentamientos.get(&hasta).map(|a| a.posicion);
            pos.zip(faccion).and_then(|(pos, faccion)| self.trazar_ruta(desde, hasta, aqui, pos, faccion, t))
        };
        // De una parada de fuera a otra sin camino por tierra (no debería pasar: se comprobó al darlo), vuelve al origen.
        if trazado.is_none() && !de_ida && hacia.0 == Punta::Destino {
            (hacia, hasta) = ((Punta::Origen, 0), origen);
            let pos = self.estado.asentamientos.get(&origen).map(|a| a.posicion);
            trazado = pos.zip(faccion).and_then(|(pos, faccion)| self.trazar_ruta(desde, origen, aqui, pos, faccion, t));
        }
        let Some(z) = trazado else {
            if de_ida {
                self.terminar(t, id, MotivoEncargo::DestinoPerdido);
            } else {
                self.perder_caravana(t, id);
            }
            return;
        };
        let peajes = peajes_de_paradas(&z.paradas, longitud_ruta(&z.puntos));
        let plan = self.plan_de(&self.estado.comercio.flota[i], &z.puntos, &z.costes, t);
        if self.estado.comercio.flota[i].salir_de_parada(hacia, z.puntos.clone(), z.costes, peajes, plan.clone()).is_err() {
            return;
        }
        if let Some(e) = self.estado.comercio.flota[i].encargo.as_mut() {
            e.llego_en = None;
        }
        self.instalar_plan(id, plan);
        // La red de caminos guarda cada tramo como una ruta por el par de plazas sin orden, con la Facción del origen de la caravana (decisión del autor del 2026-11-29: antes, del
        // origen a la otra plaza, y en un circuito A → B → C → A el tramo B → C y el C → A se pisaban). El que toca el origen va del origen a la otra plaza, como las que se lanzan
        // a mano: la ida y la vuelta son la misma ruta.
        // shortcut: la ruta de un tramo entre dos paradas de fuera comparte clave con la que lance a mano la Facción de una de ellas a la otra y la sustituye; con la clave por Facción si llega a pesar.
        let otra = if hasta == origen { desde } else { hasta };
        self.emitir_comercio(t, EventoComercio::CaravanaSale { caravana: id }, vec![origen, otra], &[]);
        let (de, a) = if desde == origen || hasta == origen { (origen, otra) } else { (desde.min(hasta), desde.max(hasta)) };
        if let Some(f) = faccion {
            self.registrar_tramo_en_red(f, de, a, &z.puntos, t, &[id]);
        }
    }

    /// Paso 7 · Terminar: la caravana queda `Disponible` en el origen sin encargo; su carga se vuelca en el almacén del origen (lo que no cabe se pierde), la escolta vuelve al campamento
    /// y la caravana libre puede servir a un trueque.
    pub(super) fn terminar(&mut self, t: Instante, id: u64, motivo: MotivoEncargo) {
        self.invalidar_comercio(entidad_caravana(id));
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let origen = u64::from(self.estado.comercio.flota[i].origen);
        let Ok((carga, escolta)) = self.estado.comercio.flota[i].terminar_encargo() else { return };
        self.devolver_escolta(&escolta);
        self.sacar_mercenarios(t, id, Sale::EnLaPlaza);
        let volcado = self.estado.asentamientos.get_mut(&origen).map_or(0, |a| carga.iter().map(|(&r, &n)| a.economia.almacen.agregar(r, n)).sum::<Mil>());
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, origen);
        self.emitir_comercio(t, EventoComercio::EncargoTerminado { caravana: id, motivo, volcado, perdido: total(&carga) - volcado }, vec![origen], &[]);
        self.reparto_de_plaza(origen, t);
    }

    /// La caravana de la que se trata, si sigue `Esperando` con encargo: en qué fase está.
    fn fase_esperando(&self, id: u64) -> Option<Fase> {
        let c = self.estado.comercio.caravana(id)?;
        (c.estado == EstadoCaravana::Esperando).then_some(c.encargo.as_ref()?.fase)
    }

    /// Vence el fin del paso en curso: la hora de salida de un envío empieza la carga, la descarga acabada sigue con la carga (o termina el envío) y la carga acabada sale.
    pub(super) fn fin_de_paso_de_encargo(&mut self, id: u64, t: Instante) {
        match self.fase_esperando(id) {
            None => {}
            Some(Fase::Espera) => self.cargar(t, id, false),
            Some(Fase::Descarga) => self.acabar_descarga(t, id),
            Some(Fase::Carga) => self.salir(t, id),
        }
    }

    /// Vence el pulso de una caravana que espera existencias: repite la carga con la parada vigente.
    pub(super) fn pulso_de_encargo(&mut self, id: u64, t: Instante) {
        if self.fase_esperando(id) == Some(Fase::Espera) {
            self.cargar(t, id, true);
        }
    }
}

/// `BRONZEAGE_LOG_COMERCIO=1`: cada caravana que comercia en una plaza ajena escribe en la salida de errores el oro de la capital y de la plaza antes y después, y lo
/// que casó (Víctor, 2026-12-11, para comprobar los cobros en una partida). Se lee una vez.
/// shortcut: también escribe al rehacer la crónica al arrancar; si molesta, callarlo mientras se rehace.
fn log_comercio() -> bool {
    static SI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SI.get_or_init(|| std::env::var("BRONZEAGE_LOG_COMERCIO").is_ok_and(|v| v == "1"))
}

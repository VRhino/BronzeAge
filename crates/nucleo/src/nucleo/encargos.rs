use crate::estado_comercio::CausaPerdida;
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
use comercio::mostrador::{comprar, trocar, vender, ContextoParada};
use comercio::orden_mercado::{EstadoOrden, TipoOrden};
use comercio::viaje::{longitud_ruta, peajes_de_paradas};
use comercio::{de, sumar, total, Carga as Mercancia};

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

enum FalloAjeno {
    SinAcuerdo,
    SinMercado,
    SinOrden(Recurso),
}

fn plaza_de_parada(c: &Caravana) -> Option<u64> {
    let e = c.encargo.as_ref()?;
    Some(u64::from(if e.punta == Punta::Origen { c.origen } else { e.plaza_fuera() }))
}

fn paradas_en(mas: &[(u64, Parada)]) -> Vec<ParadaEn> {
    mas.iter().map(|(plaza, parada)| ParadaEn { plaza: id32(*plaza), parada: parada.clone() }).collect()
}

fn oyentes_de_parada(c: &Caravana, plaza: u64) -> Vec<u64> {
    let origen = u64::from(c.origen);
    if plaza == origen { vec![plaza] } else { vec![plaza, origen] }
}

fn rechazo_en_caravana(e: ErrorCaravana, version: u64) -> Respuesta {
    let (codigo, mensaje) = rechazo_de_caravana(e);
    Respuesta::rechazo(codigo, mensaje, version)
}

impl Nucleo {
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

    fn parada_ajena_vale(&self, faccion: u32, plaza: u64, parada: &Parada, t: Instante) -> Result<(), FalloAjeno> {
        let a = &self.estado.asentamientos[&plaza];
        if !self.estado.comercian(faccion, a.faccion) {
            return Err(FalloAjeno::SinAcuerdo);
        }
        if nivel_mercado(a).is_none() {
            return Err(FalloAjeno::SinMercado);
        }
        let hay = |tipo, recurso, vale: &dyn Fn(i64) -> bool| self.estado.comercio.libro.ordenes.iter().any(|o| u64::from(o.asentamiento) == plaza && o.vigente(t) && o.tipo == tipo && o.recurso == recurso && vale(o.precio_unitario));
        let paga = |l: &LineaDejar| self.estado.comercio.libro.ordenes.iter().any(|o| {
            u64::from(o.asentamiento) == plaza && o.vigente(t) && o.tipo == TipoOrden::Compra && o.recurso == l.recurso && l.precio_min.is_some_and(|m| o.precio_unitario >= m) && (!o.a_cambio || !parada.recoger.is_empty())
        });
        let dejar = parada.dejar.iter().find(|l| !paga(l)).map(|l| l.recurso);
        let recoger = parada.recoger.iter().find(|l| !hay(TipoOrden::Venta, l.recurso, &|p| l.precio_max.is_some_and(|m| p <= m))).map(|l| l.recurso);
        dejar.or(recoger).map_or(Ok(()), |r| Err(FalloAjeno::SinOrden(r)))
    }

    fn fallo_de_parada_ajena(&self, c: &Caravana, t: Instante) -> Option<FalloAjeno> {
        let e = c.encargo.as_ref()?;
        let faccion = self.estado.asentamientos.get(&u64::from(c.origen))?.faccion;
        (self.destino_propio(c) == Some(false)).then(|| self.parada_ajena_vale(faccion, u64::from(e.plaza_fuera()), e.parada_fuera(), t).err()).flatten()
    }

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
        let cantidad = cantidad.min(o.pendiente());
        if !self.estado.comercian(faccion, self.plaza_o_rechazo(destino)?.faccion) {
            return Err(rechazo(rechazos::ENCARGO_SIN_ACUERDO, ids::asentamiento(destino)));
        }
        let libres = self.estado.comercio.flota.iter().filter(|c| u64::from(c.origen) == plaza && c.tipo == TipoCaravana::Comercial && c.estado == EstadoCaravana::Disponible);
        let caravana = libres.filter(|c| self.capacidad_de_caravana(c) >= cantidad).map(|c| c.id).min();
        let caravana = caravana.ok_or_else(|| rechazo_en_caravana(ErrorCaravana::NoDisponible, v))?;
        let (en_origen, en_destino) = if vende_la_otra {
            (Parada::default(), Parada { recoger: vec![LineaRecoger { recurso, cantidad, precio_max: Some(precio) }], ..Parada::default() })
        } else {
            (Parada { recoger: vec![LineaRecoger { recurso, cantidad, precio_max: None }], ..Parada::default() }, Parada { dejar: vec![LineaDejar { recurso, tope: Some(cantidad), precio_min: Some(precio) }], ..Parada::default() })
        };
        self.encargar(t, p, caravana, Encargo::nuevo(Modo::Envio, id32(destino), None, en_origen, en_destino))
    }

    fn circuito_por_tierra(&mut self, plazas: &[u32], t: Instante) -> bool {
        (0..plazas.len()).all(|i| self.trazar_ruta_comercial(u64::from(plazas[i]), u64::from(plazas[(i + 1) % plazas.len()]), t).is_some())
    }

    fn parada_vigente(&self, c: &Caravana, k: usize) -> bool {
        let Some(e) = c.encargo.as_ref() else { return false };
        let Some((plaza, parada)) = e.fuera_en(k) else { return false };
        let lineas = parada.recoger.len() + parada.dejar.len();
        let con_precios = lineas > 0 && parada.recoger.iter().all(|l| l.precio_max.is_some()) && parada.dejar.iter().all(|l| l.precio_min.is_some());
        self.es_propia(c, plaza).is_some_and(|propia| propia || e.modo == Modo::Envio || con_precios)
    }

    fn destino_vigente(&self, c: &Caravana) -> bool {
        c.encargo.as_ref().is_some_and(|e| self.parada_vigente(c, e.tramo as usize))
    }

    fn es_propia(&self, c: &Caravana, plaza: u32) -> Option<bool> {
        let p = self.estado.asentamientos.get(&u64::from(plaza))?;
        Some(self.estado.asentamientos.get(&u64::from(c.origen)).is_some_and(|o| o.faccion == p.faccion))
    }

    fn destino_propio(&self, c: &Caravana) -> Option<bool> {
        self.es_propia(c, c.encargo.as_ref()?.plaza_fuera())
    }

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

    pub(super) fn llegada_a_parada(&mut self, t: Instante, id: u64, punta: Punta) {
        self.retirar_plan(id);
        if let Some(e) = self.estado.comercio.posicion_caravana(id).and_then(|i| self.estado.comercio.flota[i].encargo.as_mut()) {
            e.llego_en = Some(t);
        }
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        let Some(e) = c.encargo.as_ref() else { return };
        let cancelado = e.cancelado;
        if punta == Punta::Origen {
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
        if liquida {
            self.liquidar_entrega(t, origen, plaza, &reparto.entra);
        } else {
            let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
            for (&r, &n) in &reparto.entra {
                almacen.agregar(r, n);
            }
        }
        let c = &mut self.estado.comercio.flota[i];
        for (r, &n) in reparto.entra.iter().chain(&reparto.tirado) {
            *c.contenido.get_mut(r).expect("lo que deja lo lleva") -= n;
        }
        c.contenido.retain(|_, n| *n > 0);
        self.cerrar_descarga(t, id, reparto.entra, total(&reparto.tirado), carros);
    }

    fn vender_en_ajena(&mut self, t: Instante, id: u64, i: usize, plaza: u64) {
        let Some(vendido) = self.comerciar_caravana(t, i, plaza, true) else { return self.salir(t, id) };
        let c = &self.estado.comercio.flota[i];
        let carros = carros_del_paso(total(&vendido), self.capacidad_de_caravana(c), c.carros_con_traccion().count());
        self.cerrar_descarga(t, id, vendido, 0, carros);
    }

    fn cerrar_descarga(&mut self, t: Instante, id: u64, entra: Mercancia, tirado: Mil, carros: u32) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let Some(plaza) = plaza_de_parada(&self.estado.comercio.flota[i]) else { return };
        let fin_paso = (carros > 0).then(|| t + self.estado.reglas.economia.comercio.encargo.tiempo_descarga * i64::from(carros));
        let c = &mut self.estado.comercio.flota[i];
        let (a_bordo, oyentes) = (total(&c.contenido), oyentes_de_parada(c, plaza));
        let e = c.encargo.as_mut().expect("plaza_de_parada comprobó el encargo");
        (e.fase, e.fin_paso, e.inicio_paso) = (Fase::Descarga, fin_paso, fin_paso.map(|_| t));
        for (&r, &n) in &entra {
            sumar(&mut e.cuenta.hoy(t).entregado, r, n);
        }
        self.tr.tocar(Clase::Caravana, id);
        self.tr.tocar(Clase::Asentamiento, plaza);
        let hecho = EventoComercio::CaravanaDescarga { caravana: id, plaza: id32(plaza), entra, tirado, a_bordo, carros, fin_paso: fin_paso.unwrap_or(0) };
        self.emitir_comercio(t, hecho, oyentes, &[]);
        match fin_paso {
            Some(fin) => self.programar_comercio(fin, entidad_caravana(id), SucesoComercio::FinPasoEncargo),
            None => self.acabar_descarga(t, id),
        }
    }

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

    fn cargar(&mut self, t: Instante, id: u64, en_pulso: bool) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let c = &self.estado.comercio.flota[i];
        let Some(e) = c.encargo.as_ref() else { return };
        let en_origen = e.punta == Punta::Origen;
        if en_origen && !(0..=e.mas.len()).any(|k| self.parada_vigente(c, k)) {
            return self.terminar(t, id, MotivoEncargo::DestinoPerdido);
        }
        let plaza = if en_origen { u64::from(c.origen) } else { u64::from(e.plaza_fuera()) };
        if self.es_tomada(plaza) {
            return if en_origen { self.terminar(t, id, MotivoEncargo::Cancelado) } else { self.salir(t, id) };
        }
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return self.salir(t, id) };
        if !en_origen && self.destino_propio(c) == Some(false) {
            return self.comprar_en_ajena(t, id, i, plaza);
        }
        if e.llego_en.is_none() {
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

    fn comprar_en_ajena(&mut self, t: Instante, id: u64, i: usize, plaza: u64) {
        let Some(comprado) = self.comerciar_caravana(t, i, plaza, false) else { return self.salir(t, id) };
        let c = &self.estado.comercio.flota[i];
        let carros = carros_del_paso(total(&comprado), self.capacidad_de_caravana(c), c.carros_con_traccion().count());
        self.cerrar_carga(t, id, comprado, carros);
    }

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

    fn comerciar_caravana(&mut self, t: Instante, i: usize, plaza: u64, vende: bool) -> Option<Mercancia> {
        let c = &self.estado.comercio.flota[i];
        let encargo = c.encargo.as_ref()?;
        let (mut parada, trocado) = (encargo.parada_fuera().clone(), encargo.trocado.clone());
        let (id, capacidad) = (c.id, self.capacidad_de_caravana(c));
        let faccion = self.estado.asentamientos.get(&u64::from(c.origen))?.faccion;
        let pd = self.estado.asentamientos.get(&plaza)?;
        nivel_mercado(pd)?;
        let contexto = ContextoParada { plaza_id: id32(plaza), ahora: t, factor_comision_externa: self.factores_de(pd).comision_externa, capacidad };
        let cr = self.estado.reglas.economia.comercio.clone();
        let antes = self.ordenes_del_libro();
        let capital = self.plaza_de_oro(u64::from(self.estado.comercio.flota[i].origen));
        let mut bolsa = self.estado.asentamientos.get(&capital)?.economia.almacen.cantidad(Recurso::Oro);
        let oro_antes = bolsa;
        let Estado { comercio, asentamientos, .. } = &mut self.estado;
        let almacen = &mut asentamientos.get_mut(&plaza)?.economia.almacen;
        let EstadoComercio { flota, libro, .. } = comercio;
        let Caravana { contenido: a_bordo, encargo, .. } = &mut flota[i];
        let (tratos, mas) = if vende {
            let trueco = trocar(&cr, &parada.dejar, &parada.recoger, &mut libro.ordenes, almacen, a_bordo, &contexto);
            for l in &mut parada.dejar {
                l.tope = l.tope.map(|n| n - de(&trueco.dado, l.recurso));
            }
            let vendidos = vender(&cr, &parada.dejar, &mut libro.ordenes, almacen, a_bordo, &mut bolsa, &contexto);
            encargo.as_mut()?.trocado = trueco.traido;
            ([trueco.tratos, vendidos].concat(), Mercancia::new())
        } else {
            for l in &mut parada.recoger {
                l.cantidad -= de(&trocado, l.recurso);
            }
            (comprar(&cr, &parada.recoger, &mut libro.ordenes, almacen, a_bordo, &mut bolsa, &contexto), trocado)
        };
        if bolsa != oro_antes {
            let hoy = encargo.as_mut()?.cuenta.hoy(t);
            hoy.cobrado += (bolsa - oro_antes).max(0);
            hoy.pagado += (oro_antes - bolsa).max(0);
        }
        let reserva = &mut asentamientos.get_mut(&capital)?.economia.almacen;
        reserva.quitar(Recurso::Oro, oro_antes);
        reserva.agregar(Recurso::Oro, bolsa);
        self.tr.tocar(Clase::Asentamiento, capital);
        let tipo = if vende { TipoOrden::Compra } else { TipoOrden::Venta };
        let mut servido = self.por_recurso(&tratos, Some(tipo));
        for (r, n) in mas {
            sumar(&mut servido, r, n);
        }
        if !tratos.is_empty() {
            self.tras_servir(t, plaza, &antes, ("caravana", id), (faccion, Some(u64::from(self.estado.comercio.flota[i].origen))), &tratos);
        }
        Some(servido)
    }

    fn salir(&mut self, t: Instante, id: u64) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let minimo = self.estado.reglas.economia.comercio.encargo.parada_minima;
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
        if trazado.is_none() && !de_ida && hacia.0 == Punta::Destino {
            (hacia, hasta) = ((Punta::Origen, 0), origen);
            let pos = self.estado.asentamientos.get(&origen).map(|a| a.posicion);
            trazado = pos.zip(faccion).and_then(|(pos, faccion)| self.trazar_ruta(desde, origen, aqui, pos, faccion, t));
        }
        let Some(z) = trazado else {
            if de_ida {
                self.terminar(t, id, MotivoEncargo::DestinoPerdido);
            } else {
                self.perder_caravana(t, id, Some(CausaPerdida::SinCamino));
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
        // shortcut: la ruta entre dos paradas de fuera comparte clave con la que lance a mano la Facción de una de ellas, poner la Facción en la clave si llega a pesar.
        let otra = if hasta == origen { desde } else { hasta };
        self.emitir_comercio(t, EventoComercio::CaravanaSale { caravana: id }, vec![origen, otra], &[]);
        let (de, a) = if desde == origen || hasta == origen { (origen, otra) } else { (desde.min(hasta), desde.max(hasta)) };
        if let Some(f) = faccion {
            self.registrar_tramo_en_red(f, de, a, &z.puntos, t, &[id]);
        }
    }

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
    }

    fn fase_esperando(&self, id: u64) -> Option<Fase> {
        let c = self.estado.comercio.caravana(id)?;
        (c.estado == EstadoCaravana::Esperando).then_some(c.encargo.as_ref()?.fase)
    }

    pub(super) fn fin_de_paso_de_encargo(&mut self, id: u64, t: Instante) {
        match self.fase_esperando(id) {
            None => {}
            Some(Fase::Espera) => self.cargar(t, id, false),
            Some(Fase::Descarga) => self.acabar_descarga(t, id),
            Some(Fase::Carga) => self.salir(t, id),
        }
    }

    pub(super) fn pulso_de_encargo(&mut self, id: u64, t: Instante) {
        if self.fase_esperando(id) == Some(Fase::Espera) {
            self.cargar(t, id, true);
        }
    }
}

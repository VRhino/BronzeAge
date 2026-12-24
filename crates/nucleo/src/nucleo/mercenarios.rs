use super::*;
use crate::estado::SucesoComercio;
use crate::estado_comercio::entidad_mercenarios;
use crate::comando::PagarCon;
use asentamiento::datos::UNO;
use asentamiento::Recurso;
use comercio::evento::Evento as EventoComercio;
use comercio::mercenarios::{bienes_en_venta, comprar_residente, comprar_visitante, precio_unitario, ErrorMercenarios, StockCampamento};
use comercio::{de, total, Carga as Mercancia};
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::guarnicion;
use militar::heroe::Residencia;
use militar::mercenarios::{self as leva, Campamento, ErrorMercenarios as ErrorLeva, Pedido, Reclutas};
use militar::presencia::Ubicacion;
use militar::racion;

fn rechazo_de_mercenarios(e: ErrorMercenarios) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorMercenarios::CantidadInvalida => (MERCENARIOS_CANTIDAD_INVALIDA, "se compran unidades enteras (al menos una) y el oro no se vende"),
        ErrorMercenarios::SinPrecio => (MERCENARIOS_SIN_PRECIO, "ese bien no está en venta"),
        ErrorMercenarios::TrigoNoVaAlCarro => (MERCENARIOS_TRIGO_NO_VA_AL_CARRO, "el trigo no se compra para el carro: se reposta gratis a víveres"),
        ErrorMercenarios::SinStock => (MERCENARIOS_SIN_STOCK, "el campamento no tiene existencias de ese bien"),
        ErrorMercenarios::CupoAgotado => (MERCENARIOS_CUPO_AGOTADO, "se agotó el cupo diario de ese bien"),
        ErrorMercenarios::SinOro => (MERCENARIOS_SIN_ORO, "no hay oro bastante para una unidad"),
        ErrorMercenarios::SinSitio => (MERCENARIOS_SIN_SITIO, "no hay sitio para la compra"),
        ErrorMercenarios::VivereLlenos => (MERCENARIOS_VIVERES_LLENOS, "los víveres ya están llenos"),
    }
}

fn rechazo_de_leva(e: ErrorLeva) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorLeva::NoResides => (MERCENARIOS_NO_RESIDES, "solo se recluta en el campamento donde se reside".into()),
        ErrorLeva::Lejos => (CAMPAMENTO_FUERA_DE_LA_PUERTA, "hay que estar dentro del campamento o con la columna a su puerta".into()),
        ErrorLeva::NoDisponible => (MERCENARIOS_TROPA_NO_DISPONIBLE, "el campamento no ofrece esa tropa".into()),
        ErrorLeva::YaLaTienesFuera(c) => (MERCENARIOS_YA_LA_TIENES_FUERA, format!("ya tienes esa escuadra y no está aquí ({c:?}): solo se repone donde está")),
        ErrorLeva::AlTope => (MERCENARIOS_AL_TOPE, "la escuadra ya está completa".into()),
        ErrorLeva::SinReclutas { hacen_falta, hay } => (MERCENARIOS_SIN_RECLUTAS, format!("hacen falta {hacen_falta} reclutas y el campamento tiene {hay}")),
        ErrorLeva::SinOro => (MERCENARIOS_SIN_ORO, "no hay oro bastante".into()),
        ErrorLeva::Reservada => (RECLUTAMIENTO_RESERVADA, "la escuadra está reservada para una batalla".into()),
    }
}

impl Nucleo {
    pub fn stock_de_campamento(&self, campamento: u32) -> Option<StockCampamento> {
        let n = self.geografia.as_ref()?.mapa.campamentos.len();
        ((campamento as usize) < n).then(|| self.estado.comercio.mercenarios.stock.get(&campamento).cloned().unwrap_or_else(|| StockCampamento::nuevo(&self.estado.reglas.economia.comercio)))
    }

    pub fn mercenarios(&self) -> &crate::estado_comercio::EstadoMercenarios {
        &self.estado.comercio.mercenarios
    }

    pub fn reclutas_de_campamento(&self, campamento: u32) -> Option<Mil> {
        self.puerta_de_campamento(campamento)?;
        Some(self.reclutas_de(campamento).actual(&self.estado.reglas.economia.militar, self.tope_de_reclutas(campamento), self.estado.ahora))
    }

    pub fn tropas_del_campamento(&self, campamento: u32) -> Option<Vec<Tropa>> {
        let edificio = self.edificio_militar(campamento)?;
        Some(leva::tropas_del_campamento(&self.estado.reglas.economia.militar, &[edificio], &self.tecnologia_del_campamento()))
    }

    pub fn condiciones_de_recluta(&self, heroe: u64, t: Instante) -> (i64, bool) {
        self.condiciones_de_recluta_de(self.heroe(heroe).and_then(|h| h.faccion), t)
    }

    pub fn condiciones_de_recluta_de(&self, faccion: Option<u32>, t: Instante) -> (i64, bool) {
        let cr = &self.estado.reglas.economia.comercio;
        let factor = faccion.map_or(UNO, |f| if self.estado.comercio.reputacion_en(f, t) <= cr.reputacion.umbral_bajo_para_comision { cr.reputacion.factor_comision_por_reputacion_baja } else { UNO });
        (factor, faccion.is_some_and(|f| self.plazas_de(f).next().is_none()))
    }

    pub fn tropas_del_edificio_de_campamento(&self, campamento: u32) -> Option<Vec<(Tropa, bool)>> {
        let edificio = self.edificio_militar(campamento)?;
        let mr = &self.estado.reglas.economia.militar;
        let libre = self.tecnologia_del_campamento();
        Some(mr.tropas.iter().filter(|d| (d.escalon == leva::ESCALON_LEVA || d.edificio == edificio) && d.nivel_requerido <= mr.mercenarios.nivel_edificios).map(|d| (d.tropa, libre(&d.tecnologia))).collect())
    }

    pub fn puerta_de_campamento(&self, campamento: u32) -> Option<Punto> {
        self.geografia.as_ref()?.mapa.campamentos.get(campamento as usize).copied()
    }

    pub fn puertas_de_campamentos(&self) -> impl Iterator<Item = (u32, Punto)> + '_ {
        self.geografia.iter().flat_map(|g| (0u32..).zip(g.mapa.campamentos.iter().copied()))
    }

    pub fn campamentos_para_elegir(&self) -> Vec<(u32, Punto, u32, usize, u32)> {
        let Some(g) = self.geografia.as_ref() else { return Vec::new() };
        let residentes = |c: u32| self.heroes().filter(|h| !h.del_motor() && h.heroe.residencia == Some(Residencia::Campamento(c))).count();
        g.campamentos_del_artefacto().into_iter().zip(0u32..).map(|((puerta, origen), c)| (c, puerta, origen, residentes(c), self.eligieron_como_inicial(c))).collect()
    }

    pub fn planta_de_campamento(&self, campamento: u32) -> Option<std::sync::Arc<crate::urbanismo::PlantaCampamento>> {
        if let Some(p) = self.plantas.read().expect("nadie entra en pánico con el candado").get(&campamento) {
            return Some(p.clone());
        }
        let militar = self.edificio_militar(campamento)?;
        let viviendas = self.estado.reglas.economia.militar.mercenarios.viviendas;
        let p = std::sync::Arc::new(crate::urbanismo::planta_de_campamento(&self.estado.reglas.economia, self.semilla, campamento, militar, viviendas));
        Some(self.plantas.write().expect("nadie entra en pánico con el candado").entry(campamento).or_insert(p).clone())
    }

    pub fn eligieron_como_inicial(&self, campamento: u32) -> u32 {
        self.estado.militar.eligieron.get(&campamento).copied().unwrap_or(0)
    }

    pub fn origen_de_campamento(&self, campamento: u32) -> Option<u32> {
        self.geografia.as_ref()?.campamentos_del_artefacto().get(campamento as usize).map(|&(_, origen)| origen)
    }

    pub fn edificio_militar(&self, campamento: u32) -> Option<asentamiento::Tipo> {
        self.puerta_de_campamento(campamento)?;
        let lista = &self.estado.reglas.economia.militar.mercenarios.edificios_militares;
        Some(lista[campamento as usize % lista.len()])
    }

    pub fn tope_de_reclutas(&self, campamento: u32) -> Mil {
        let mr = &self.estado.reglas.economia.militar;
        let residentes = self.heroes().filter(|h| !h.del_motor() && h.heroe.residencia == Some(Residencia::Campamento(campamento))).count();
        militar::mercenarios::tope(mr, mr.mercenarios.viviendas, residentes)
    }

    pub fn reclutas_de(&self, campamento: u32) -> Reclutas {
        self.estado.militar.reclutas.get(&campamento).copied().unwrap_or_else(|| Reclutas::llenos(self.tope_de_reclutas(campamento), 0))
    }

    fn tecnologia_del_campamento(&self) -> impl Fn(&str) -> bool + '_ {
        let libres = self.tecnologias_de_los_campamentos();
        move |tecnologia| crate::estado::adopta(&self.estado.reglas.economia.tecnologia, libres, tecnologia)
    }

    pub(super) fn esta_en_el_campamento(&self, heroe: u64, campamento: u32, t: Instante) -> bool {
        let Some(puerta) = self.puerta_de_campamento(campamento) else { return false };
        match self.heroe(heroe).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Mercenarios(c)) => c == campamento,
            Some(Ubicacion::Columna(e)) => self.estado.ejercitos.get(&e).is_some_and(|e| self.a_la_puerta(puerta, self.radio_de_campamento(), e.posicion_en(t))),
            _ => false,
        }
    }

    pub(super) fn carro_en_campamento(&self, heroe: u64, campamento: u32) -> Result<(Option<u64>, Mil, bool), Respuesta> {
        if self.heroe(heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Mercenarios(campamento)) {
            let (columna, capacidad) = self.carro_dentro(heroe, Residencia::Campamento(campamento))?;
            return Ok((columna, capacidad, false));
        }
        let columna = self.columna_de(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "hace falta tu columna a la puerta del campamento", self.estado.version))?;
        self.paga_el_lider(heroe, columna)?;
        Ok((Some(columna), self.capacidad_de_carga(columna).unwrap_or(0), true))
    }

    pub(super) fn paga_el_lider(&self, heroe: u64, columna: u64) -> Result<(), Respuesta> {
        if !self.manda_en_la_columna(heroe, columna) {
            return Err(Respuesta::rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder de la columna paga con su carro", self.estado.version));
        }
        Ok(())
    }

    fn manda_en_la_columna(&self, heroe: u64, columna: u64) -> bool {
        let Some(lider) = self.estado.ejercitos.get(&columna).map(|e| e.columna.lider) else { return false };
        lider == heroe || self.heroe(lider).is_some_and(|l| l.sintetico || self.heroe(heroe).is_some_and(|h| h.cuenta == l.cuenta))
    }

    pub fn campamento_del_heroe(&self, heroe: u64) -> Option<u32> {
        if let Ubicacion::Mercenarios(c) = self.heroe(heroe)?.heroe.presencia.ubicacion {
            return Some(c);
        }
        self.campamento_junto_a(self.columna_del_heroe(heroe)?.posicion_en(self.estado.ahora))
    }

    pub fn campamento_a_la_puerta(&self, columna: u64) -> Option<u32> {
        let e = self.estado.ejercitos.get(&columna)?;
        if !e.plan.vertices.is_empty() {
            return None;
        }
        self.campamento_junto_a(e.posicion)
    }

    fn campamento_junto_a(&self, aqui: Punto) -> Option<u32> {
        let todos = 0..u32::try_from(self.geografia.as_ref()?.mapa.campamentos.len()).ok()?;
        let r = self.radio_de_campamento();
        todos.filter_map(|c| Some((Self::desde_el_borde(self.puerta_de_campamento(c)?, r, aqui), c))).filter(|&(d, _)| d <= self.radio_puerta()).min().map(|(_, c)| c)
    }

    pub(super) fn campamento_de_residencia(&self, heroe: u64) -> Option<u32> {
        match self.heroe(heroe)?.heroe.residencia {
            Some(Residencia::Campamento(c)) => Some(c),
            _ => None,
        }
    }

    pub(super) fn mudar_de_residencia(&mut self, heroe: u64, nueva: Option<Residencia>) {
        let t = self.estado.ahora;
        let antes = self.heroe(heroe).and_then(|h| h.heroe.residencia);
        for r in [antes, nueva].into_iter().flatten() {
            match r {
                Residencia::Campamento(c) => self.tr.tocar(Clase::Campamento, u64::from(c)),
                Residencia::Asentamiento(a) => self.tr.tocar(Clase::Asentamiento, u64::from(a)),
            }
        }
        self.tr.tocar(Clase::Heroe, heroe);
        self.quitar_oferta(t, heroe);
        if let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
        self.estado.militar.mudar(heroe, nueva);
        if let Some(Residencia::Asentamiento(a)) = antes.filter(|&r| Some(r) != nueva) {
            self.vaciar_cargos_de(heroe, u64::from(a));
        }
        for c in [antes, nueva].into_iter().flatten().filter_map(|r| if let Residencia::Campamento(c) = r { Some(c) } else { None }) {
            self.reprogramar_anillo(c, t);
        }
        let h = &mut self.estado.militar.heroes.get_mut(&heroe).expect("existe").heroe;
        guarnicion::soltar(h);
        h.escuadras.iter_mut().filter(|e| matches!(e.contenedor, Contenedor::Avanzada(_))).for_each(|e| e.contenedor = Contenedor::Campamento);
        for m in self.sequito_de(heroe) {
            if self.es_personal(m) && self.heroe(m).is_some_and(|h| h.heroe.residencia != nueva) {
                self.mudar_de_residencia(m, nueva);
            }
        }
    }

    pub(super) fn ejecutar_mercenarios(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let sin_cambios = || Respuesta::sin_cambios(v);
        let de_mercenarios = |e: ErrorMercenarios| {
            let (c, m) = rechazo_de_mercenarios(e);
            rechazo(c, m.into())
        };
        let de_leva = |e: ErrorLeva| {
            let (c, m) = rechazo_de_leva(e);
            rechazo(c, m)
        };
        let cr = self.estado.reglas.economia.comercio.clone();
        let mr = self.estado.reglas.economia.militar.clone();
        match &p.comando {
            Comando::ComprarEnCampamento { heroe, campamento, recurso, cantidad, pagar_con } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.puerta_de_campamento(*campamento).ok_or_else(|| rechazo(rechazos::CAMPAMENTO_DESCONOCIDO, ids::campamento(*campamento)))?;
                if !self.esta_en_el_campamento(*heroe, *campamento, t) {
                    return Err(rechazo(rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA, "el héroe no está en el campamento ni con la columna a su puerta".into()));
                }
                let referencia = self.tabla_de_precios().precio(*recurso);
                let precio = precio_unitario(&cr.mercenarios, *recurso, referencia);
                let stock = if bienes_en_venta(&cr).contains(recurso) { self.stock_de_campamento(*campamento).expect("el campamento existe").de(*recurso) } else { 0 };
                let residente = self.campamento_de_residencia(*heroe) == Some(*campamento);
                let carro = match pagar_con.unwrap_or(if residente { PagarCon::AlmacenPersonal } else { PagarCon::Carro }) {
                    PagarCon::AlmacenPersonal if !residente => {
                        return Err(rechazo(rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA, "el almacén personal está en el campamento donde se reside: aquí, con el carro".into()))
                    }
                    PagarCon::AlmacenPersonal => None,
                    PagarCon::Carro => Some(self.carro_en_campamento(*heroe, *campamento)?),
                    PagarCon::Monedas | PagarCon::AlmacenPlaza | PagarCon::FondoPlaza | PagarCon::Vale => return Err(rechazo(rechazos::ORDEN_FORMA_INVALIDA, "las monedas, el almacén, el fondo de la plaza y el vale solo pagan contratos de mercenario".into())),
                };
                let h = self.heroe(*heroe).expect("existe");
                let cupo = h.cupo.restante(&cr.mercenarios, *recurso, t);
                let compra = match carro {
                    None => comprar_residente(*recurso, precio, *cantidad, stock, cupo, de(&h.almacen_personal, Recurso::Oro), cr.mercenarios.capacidad_almacen_personal - total(&h.almacen_personal)),
                    Some((columna, capacidad, _)) => {
                        let carga = columna.map_or(&h.carro, |c| &self.estado.ejercitos[&c].columna.carga);
                        let libre = capacidad - total(carga);
                        if !residente {
                            comprar_visitante(*recurso, precio, *cantidad, stock, de(carga, Recurso::Oro), libre)
                        } else if *recurso == Recurso::Trigo {
                            Err(ErrorMercenarios::TrigoNoVaAlCarro)
                        } else {
                            comprar_residente(*recurso, precio, *cantidad, stock, cupo, de(carga, Recurso::Oro), libre)
                        }
                    }
                }
                .map_err(de_mercenarios)?;
                self.tr.tocar(Clase::Heroe, *heroe);
                if let Some((Some(columna), _, _)) = carro {
                    self.tr.tocar(Clase::Ejercito, columna);
                }
                let Estado { militar, ejercitos, .. } = &mut self.estado;
                let hn = militar.heroes.get_mut(heroe).expect("existe");
                let carga = match carro {
                    None => &mut hn.almacen_personal,
                    Some((None, _, _)) => &mut hn.carro,
                    Some((Some(columna), _, _)) => &mut ejercitos.get_mut(&columna).expect("existe").columna.carga,
                };
                *carga.entry(Recurso::Oro).or_insert(0) -= compra.oro_cobrado;
                *carga.entry(*recurso).or_insert(0) += compra.cantidad;
                carga.retain(|_, n| *n > 0);
                if residente && cr.mercenarios.cupo_diario.contains_key(recurso) {
                    self.heroe_mut(*heroe).cupo.anotar(*recurso, compra.cantidad, t);
                }
                let m = &mut self.estado.comercio.mercenarios;
                let mut s = m.stock.get(campamento).cloned().unwrap_or_else(|| StockCampamento::nuevo(&cr));
                *s.stock.entry(*recurso).or_insert(0) -= compra.cantidad;
                m.stock.insert(*campamento, s);
                let ev = EventoComercio::MercenariosComprado { campamento: *campamento, heroe: *heroe, recurso: *recurso, cantidad: compra.cantidad };
                self.emitir_comercio(t, ev, vec![], &[("oro", compra.oro_cobrado), ("residente", residente as i64)]);
                self.armar_reposicion(t);
                self.mirar_misiones(t, crate::misiones::Dueno::Heroe(*heroe));
                Ok(vec![])
            }
            Comando::RepostarEnCampamento { heroe, campamento } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.puerta_de_campamento(*campamento).ok_or_else(|| rechazo(rechazos::CAMPAMENTO_DESCONOCIDO, ids::campamento(*campamento)))?;
                if !self.esta_en_el_campamento(*heroe, *campamento, t) {
                    return Err(rechazo(rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA, "el héroe no está en el campamento ni con la columna a su puerta".into()));
                }
                let cap = self.militar_de(self.heroe(*heroe).and_then(|h| h.faccion)).logistica.capacidad_viveres;
                let falta = match self.columna_que_lleva(*heroe) {
                    Some(c) => {
                        let e = &self.estado.ejercitos[&c];
                        e.columna.viveres.maximo.unwrap_or(0) - e.columna.viveres.valor_en(t)
                    }
                    None => cap - self.heroe(*heroe).expect("existe").heroe.viveres,
                };
                if falta <= 0 {
                    return Err(de_mercenarios(ErrorMercenarios::VivereLlenos));
                }
                let datos = vec![("campamento", *campamento as i64), ("heroe", *heroe as i64), ("cantidad", falta)];
                self.avance(t, Dueno::Heroe(*heroe), "repostajes", 1);
                match self.columna_que_lleva(*heroe) {
                    Some(c) => {
                        let e = self.estado.ejercitos.get_mut(&c).expect("existe");
                        racion::llenar(&mut e.columna.viveres, t, falta);
                        self.reprogramar_columna(c, t);
                        self.evento("mercenarios.repostado", t, c, None, datos);
                    }
                    None => {
                        self.heroe_mut(*heroe).heroe.viveres = cap;
                        self.emitir_propio(t, "mercenarios.repostado", vec![], datos);
                    }
                }
                Ok(vec![])
            }
            Comando::FijarResidencia { heroe, residencia } => {
                self.autorizar_heroe(p, *heroe, true)?;
                match residencia {
                    Some(Residencia::Asentamiento(a)) => {
                        self.plaza_o_rechazo(*a as u64)?;
                    }
                    Some(Residencia::Campamento(c)) => {
                        self.puerta_de_campamento(*c).ok_or_else(|| rechazo(rechazos::CAMPAMENTO_DESCONOCIDO, ids::campamento(*c)))?;
                    }
                    None => {}
                }
                if self.heroe(*heroe).expect("existe").heroe.residencia == *residencia {
                    return Err(sin_cambios());
                }
                self.mudar_de_residencia(*heroe, *residencia);
                Ok(vec![])
            }
            Comando::DarAlmacenPersonal { heroe, recurso, cantidad } => {
                self.autorizar_heroe(p, *heroe, true)?;
                if *cantidad <= 0 {
                    return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "la cantidad debe ser mayor que cero".into()));
                }
                let h = self.heroe_mut(*heroe);
                if h.heroe.residencia.is_none() {
                    return Err(rechazo(rechazos::HEROE_SIN_RESIDENCIA, "el almacén personal vive donde se reside".into()));
                }
                let n = base::entero((*cantidad).min((cr.mercenarios.capacidad_almacen_personal - total(&h.almacen_personal)).max(0)));
                if n == 0 {
                    return Err(sin_cambios());
                }
                *h.almacen_personal.entry(*recurso).or_insert(0) += n;
                Ok(vec![])
            }
            Comando::ReclutarEnCampamento { heroe, tropa, pagar_con } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let campamento = self.campamento_de_residencia(*heroe).ok_or_else(|| de_leva(ErrorLeva::NoResides))?;
                let esta = self.esta_en_el_campamento(*heroe, campamento, t);
                let columna = self.columna_de(*heroe);
                let velocidad_antes = columna.and_then(|c| self.velocidad_de_ejercito(c)).unwrap_or(0);
                let lider_de = columna.filter(|c| self.estado.ejercitos.get(c).is_some_and(|e| e.columna.lider == *heroe));
                let (oro_disponible, de_la_columna) = match (pagar_con, columna) {
                    (PagarCon::AlmacenPersonal, _) => (de(&self.heroe(*heroe).expect("existe").almacen_personal, Recurso::Oro), None),
                    (PagarCon::Carro, Some(c)) if !self.manda_en_la_columna(*heroe, c) && !self.heroe(*heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Mercenarios(campamento)) => {
                        return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, format!("a la puerta, solo el Líder de la columna {} paga con su carro", ids::ejercito(c))));
                    }
                    (PagarCon::Carro, Some(c)) => (de(&self.estado.ejercitos[&c].columna.carga, Recurso::Oro), Some(c)),
                    (PagarCon::Carro, None) => return Err(rechazo(rechazos::HEROE_SIN_COLUMNA, "para pagar con el carro el héroe debe ir en una columna".into())),
                    (PagarCon::Monedas | PagarCon::AlmacenPlaza | PagarCon::FondoPlaza | PagarCon::Vale, _) => return Err(rechazo(rechazos::ORDEN_FORMA_INVALIDA, "las monedas, el almacén, el fondo de la plaza y el vale solo pagan contratos de mercenario".into())),
                };
                let (factor_reputacion, sin_asentamientos) = self.condiciones_de_recluta(*heroe, t);
                let ofrece = self.tropas_del_campamento(campamento).expect("el campamento existe");
                let mut reclutas = self.reclutas_de(campamento);
                let tope = self.tope_de_reclutas(campamento);
                let (puerta, radio) = (self.puerta_de_campamento(campamento).expect("existe"), self.radio_de_campamento());
                let Estado { militar, ejercitos, siguiente_id, .. } = &mut self.estado;
                let h = &mut militar.heroes.get_mut(heroe).expect("existe").heroe;
                let antes = h.escuadras.len();
                let distancia = |c: u64| ejercitos.get(&c).map(|e| Self::desde_el_borde(puerta, radio, e.posicion_en(t)));
                let hecho = leva::reclutar(
                    &mr,
                    Campamento { id: campamento, tope, reclutas: &mut reclutas, ofrece: &ofrece },
                    Pedido {
                        heroe: &mut *h,
                        tropa: *tropa,
                        reside: true,
                        esta_en_el_campamento: esta,
                        distancia_de_columna: &distancia,
                        oro_disponible,
                        factor_reputacion,
                        sin_asentamientos,
                        columna_del_lider: lider_de,
                    },
                    || {
                        *siguiente_id += 1;
                        *siguiente_id - 1
                    },
                    t,
                )
                .map_err(de_leva)?;
                let nueva = h.escuadras.len() > antes;
                let reclutado = tecnologia::contador::reclutamiento(tropa.nombre(), mr.tropas.tropa(*tropa).edificio, hecho.cantidad.max(0) as u64, nueva);
                let contenedor = h.escuadra(hecho.escuadra).map(|e| e.contenedor);
                if let (Some(c), Some(Contenedor::Ejercito(_))) = (hecho.se_une, contenedor) {
                    ejercitos.get_mut(&c).expect("existe").columna.escuadras.push(hecho.escuadra);
                }
                militar.reclutas.insert(campamento, reclutas);
                self.tr.tocar(Clase::Campamento, u64::from(campamento));
                let carga = match de_la_columna {
                    Some(c) => &mut ejercitos.get_mut(&c).expect("existe").columna.carga,
                    None => &mut militar.heroes.get_mut(heroe).expect("existe").almacen_personal,
                };
                *carga.entry(Recurso::Oro).or_insert(0) -= hecho.oro;
                carga.retain(|_, n| *n > 0);
                if let Some(c) = de_la_columna {
                    self.tr.tocar(Clase::Ejercito, c);
                }
                if let Some(Contenedor::Ejercito(c)) = contenedor {
                    self.sincronizar_hambre(c, t);
                    self.recomponer_columna(c, t, velocidad_antes);
                }
                self.emitir_propio(
                    t,
                    "mercenarios.reclutado",
                    vec![],
                    vec![("campamento", campamento as i64), ("heroe", *heroe as i64), ("tropa", crate::codec_militar::tropa_a_u8(*tropa) as i64), ("cantidad", hecho.cantidad), ("oro", hecho.oro), ("escuadra", hecho.escuadra as i64), ("nueva", nueva as i64)],
                );
                self.contar(t, reclutado);
                self.avance_de_reclutamiento(t, *heroe, mr.tropas.tropa(*tropa).edificio, hecho.cantidad.max(0) as u64, nueva);
                Ok(if nueva { vec![hecho.escuadra] } else { vec![] })
            }
            _ => unreachable!("solo se llama con órdenes de los campamentos"),
        }
    }

    pub(super) fn reprogramar_columna(&mut self, id: u64, t: Instante) {
        self.sincronizar_hambre(id, t);
        let g = self.estado.generaciones.subir(id);
        let e = self.estado.ejercitos.get_mut(&id).expect("existe");
        let marchando = e.marchando();
        if marchando {
            e.plan.generacion = g;
        }
        self.tr.tocar(Clase::Ejercito, id);
        self.programar_ejercito(id, t);
        if marchando {
            self.avisar_plan(id, true);
        }
        self.anunciar_columna(id, Motivo::Ritmo);
    }

    pub(super) fn tocar_todos_los_campamentos(&mut self) {
        let n = self.geografia.as_ref().map_or(0, |g| g.mapa.campamentos.len() as u64);
        self.tr.tocar_todos(Clase::Campamento, 0..n);
    }

    pub(super) fn registrar_comercio_de_mercenarios(&mut self, entre_facciones: bool, carga: &Mercancia) {
        if !entre_facciones || carga.is_empty() {
            return;
        }
        let rm = self.estado.reglas.economia.comercio.mercenarios.clone();
        self.estado.comercio.mercenarios.mercado.registrar_comercio(&rm, entre_facciones, carga);
        self.tocar_todos_los_campamentos();
        let t = self.estado.ahora;
        self.armar_reposicion(t);
    }

    fn hay_que_reponer(&self) -> bool {
        let m = &self.estado.comercio.mercenarios;
        let pilas = &self.estado.reglas.economia.comercio.mercenarios.pilas;
        !m.mercado.contadores.is_empty() || m.stock.values().any(|s| pilas.iter().any(|(&b, &tope)| s.de(b) < tope))
    }

    pub(super) fn armar_reposicion(&mut self, t: Instante) {
        if self.estado.comercio.mercenarios.pulso.is_some() || !self.hay_que_reponer() {
            return;
        }
        let cada = self.estado.reglas.economia.comercio.mercenarios.cada;
        let m = &mut self.estado.comercio.mercenarios;
        if m.mercado.repone_en < t {
            m.mercado.repone_en += (t - m.mercado.repone_en + cada - 1) / cada * cada;
        }
        let due = m.mercado.repone_en;
        m.pulso = Some(due);
        self.tocar_todos_los_campamentos();
        self.programar_comercio(due, entidad_mercenarios(), SucesoComercio::ReponeMercenarios);
    }

    pub(super) fn repone_mercenarios(&mut self, t: Instante) {
        self.estado.comercio.mercenarios.pulso = None;
        let cr = self.estado.reglas.economia.comercio.clone();
        let n = self.geografia.as_ref().map_or(0, |g| g.mapa.campamentos.len() as u32);
        let m = &mut self.estado.comercio.mercenarios;
        let mut campamentos: Vec<StockCampamento> = (0..n).map(|i| m.stock.get(&i).cloned().unwrap_or_else(|| StockCampamento::nuevo(&cr))).collect();
        if m.mercado.reponer(&cr, t, &mut campamentos) {
            let inicial = StockCampamento::nuevo(&cr);
            for (i, s) in campamentos.into_iter().enumerate() {
                if s == inicial {
                    m.stock.remove(&(i as u32));
                } else {
                    m.stock.insert(i as u32, s);
                }
            }
            self.tocar_todos_los_campamentos();
            self.tr.emitir(&self.estado, EventoNucleo { publico: true, ..EventoNucleo::nuevo("mercenarios.repuesto", t, vec![("campamentos", n as i64)]) });
        }
        self.armar_reposicion(t);
    }
}

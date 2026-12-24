use crate::estado_comercio::CausaPerdida;
use super::escolta_mercenaria::Sale;
use super::*;
use crate::estado::{Dato, SucesoComercio};
use crate::estado_comercio::entidad_caravana;
use crate::nucleo::flota::rechazo_de_caravana;
use crate::nucleo::mercado::id32;
use asentamiento::datos::UNO;
use asentamiento::Recurso;
use base::{Vertice, MS_POR_MINUTO};
use comercio::caravana::{candidatas_de_reparto, Caravana, EstadoCaravana, Llegada, PerdidaCarros, TipoCaravana};
use comercio::encargo::Punta;
use comercio::evento::Evento as EventoComercio;
use comercio::red_caminos::{Arista, RedCaminos};
use comercio::reparto::{asignar_origen, lados_pendientes, EntornoReparto, LadoPendiente};
use comercio::viaje::{longitud_ruta, peajes_de_paradas, CobroPeaje, Escala};
use comercio::{total, Lado};
use militar::{sumar, Carga as Mercancia};
use rutas::{a_plan_por_minuto, clave_arista, Atraccion, Camino};
use std::collections::{BTreeSet, HashMap};
use territorio::Disco;

const MAX_CAMINOS_EN_MEMORIA: usize = 4096;

pub(super) use crate::estado_comercio::Trazado;

fn extremo_de_ruta(plazas: &BTreeMap<u64, crate::estado::Asentamiento>, acarreo: &BTreeMap<u64, crate::estado_comercio::RutaAcarreo>, id: u32) -> bool {
    plazas.contains_key(&u64::from(id)) || acarreo.contains_key(&u64::from(id))
}

#[derive(Default)]
pub(super) struct CacheViaje {
    version_red: u64,
    epoca: u64,
    atraccion: Option<AtraccionMemo>,
    caminos: HashMap<(Punto, Punto, bool, u64), Option<Camino>>,
    inalcanzables: BTreeSet<(u64, u64)>,
}

struct AtraccionMemo {
    version: u64,
    valida_hasta: Instante,
    atraccion: Option<Arc<Atraccion>>,
}

impl Nucleo {
    pub(crate) fn columna_de_caravana(&self, c: &Caravana) -> Option<&Ejercito> {
        (c.estado == EstadoCaravana::Adjunta).then(|| self.estado.ejercitos.values().find(|e| e.caravanas_adjuntas.contains(&c.id))).flatten()
    }

    pub fn posicion_de_caravana(&self, id: u64, t: Instante) -> Option<Punto> {
        let c = self.estado.comercio.caravana(id)?;
        Some(match c.estado {
            EstadoCaravana::Adjunta => self.columna_de_caravana(c).map_or(c.posicion, |e| e.posicion_en(t)),
            EstadoCaravana::EnBatalla => c.posicion,
            _ => c.posicion_en(t),
        })
    }

    pub fn caravana_en_el_mapa(c: &Caravana, t: Instante) -> bool {
        matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) && c.plan.as_ref().and_then(|p| p.vertices.first()).is_none_or(|v| v.en <= t) && c.en_escala(t).is_none()
    }

    pub fn red_de_caminos(&self) -> &RedCaminos {
        &self.estado.comercio.red
    }

    pub fn pesos_de_red(&self) -> std::collections::BTreeMap<Arista, u32> {
        comercio::red_caminos::pesos(self.rutas_vigentes())
    }

    pub fn rutas_vigentes(&self) -> impl Iterator<Item = &comercio::red_caminos::RutaComercial> {
        let (r, ahora, plazas, acarreo) = (&self.estado.reglas.economia.comercio.red, self.estado.ahora, &self.estado.asentamientos, &self.estado.comercio.rutas_acarreo);
        self.estado.comercio.red.rutas().filter(move |x| x.vigente(r, ahora, &|id| extremo_de_ruta(plazas, acarreo, id)))
    }

    pub fn camino_compartido_abierto(&self) -> bool {
        let discos: Vec<Disco> = self.discos().into_iter().map(|(_, d)| d).collect();
        comercio::red_caminos::camino_compartido_abierto(self.rutas_vigentes(), &self.estado.reglas.economia.comercio.red, &|p| discos.iter().any(|d| territorio::en_zona(p, d, discos.iter())))
    }

    pub(super) fn militar_de(&self, faccion: Option<u32>) -> militar::Reglas {
        self.estado.reglas.economia.militar.de_faccion(|x| faccion.is_some_and(|f| self.estado.tiene_tecnologia(f, x)))
    }

    pub(crate) fn capacidad_carro(&self) -> Mil {
        self.estado.reglas.economia.militar.logistica.capacidad_carro
    }

    pub fn capacidad_de_carga(&self, ejercito: u64) -> Option<Mil> {
        let e = self.estado.ejercitos.get(&ejercito)?;
        let adjuntas: Mil = e.caravanas_adjuntas.iter().filter_map(|&c| self.estado.comercio.caravana(c)).map(|c| (self.capacidad_de_caravana(c) - c.carga_total()).max(0)).sum();
        Some(e.columna.capacidad_de_carga(&self.estado.reglas.economia.militar, adjuntas))
    }

    pub fn capacidad_de_caravana(&self, c: &Caravana) -> Mil {
        c.capacidad_efectiva(&self.estado.reglas.economia.comercio.flota, self.estado.asentamientos.get(&(c.origen as u64)).map_or(UNO, |a| self.factores_de(a).capacidad))
    }

    fn podar_red(&mut self, t: Instante) {
        let Estado { comercio, asentamientos, reglas, .. } = &mut self.estado;
        let crate::estado_comercio::EstadoComercio { red, rutas_acarreo, .. } = comercio;
        let existe = |id: u32| extremo_de_ruta(asentamientos, rutas_acarreo, id);
        if red.podar(&reglas.economia.comercio.red, t, &existe) {
            self.cache.version_red += 1;
        }
    }

    fn atraccion_de_red(&mut self, t: Instante) -> Option<Arc<Atraccion>> {
        if let Some(m) = &self.cache.atraccion {
            if m.version == self.cache.version_red && t < m.valida_hasta {
                return m.atraccion.clone();
            }
        }
        let (nav, caducidad) = (&self.estado.reglas.economia.comercio.navegacion, self.estado.reglas.economia.comercio.red.caducidad);
        let asentamientos = &self.estado.asentamientos;
        let mut pesos: HashMap<rutas::ClaveArista, u32> = HashMap::new();
        let mut valida_hasta = Instante::MAX;
        for r in self.estado.comercio.red.rutas() {
            let vence = r.ultimo_lanzamiento + caducidad;
            let acarreo = &self.estado.comercio.rutas_acarreo;
            if t >= vence || !extremo_de_ruta(asentamientos, acarreo, r.origen) || !extremo_de_ruta(asentamientos, acarreo, r.destino) {
                continue;
            }
            valida_hasta = valida_hasta.min(vence);
            for a in &r.aristas {
                *pesos.entry(*a).or_insert(0) += 1;
            }
        }
        let atraccion = (!pesos.is_empty()).then(|| Arc::new(Atraccion { pesos, por_peso: nav.atraccion_por_peso, minimo: nav.atraccion_min }));
        self.cache.epoca += 1;
        self.cache.atraccion = Some(AtraccionMemo { version: self.cache.version_red, valida_hasta, atraccion: atraccion.clone() });
        atraccion
    }

    fn camino(&mut self, origen: Punto, destino: Punto, atraccion: Option<&Arc<Atraccion>>) -> Option<Camino> {
        let clave = (origen, destino, atraccion.is_some(), if atraccion.is_some() { self.cache.epoca } else { 0 });
        if let Some(c) = self.cache.caminos.get(&clave) {
            return c.clone();
        }
        self.metricas.rutas_calculadas += 1;
        let opciones = Opciones { atraccion: atraccion.cloned(), ..Opciones::default() };
        let c = self.rutas.ruta_con(&mut self.escritorio, origen, destino, &opciones);
        if self.cache.caminos.len() >= MAX_CAMINOS_EN_MEMORIA {
            self.cache.caminos.clear();
        }
        self.cache.caminos.insert(clave, c.clone());
        c
    }

    pub(super) fn camino_por_la_red(&mut self, origen: Punto, destino: Punto, t: Instante) -> Option<Camino> {
        let atraccion = self.atraccion_de_red(t);
        self.camino(origen, destino, atraccion.as_ref())
    }

    pub(super) fn camino_sin_red(&mut self, origen: Punto, destino: Punto) -> Option<Camino> {
        self.camino(origen, destino, None)
    }

    pub(super) fn trazar_ruta_comercial(&mut self, origen: u64, destino: u64, t: Instante) -> Option<Trazado> {
        let (o, d) = (self.estado.asentamientos.get(&origen)?, self.estado.asentamientos.get(&destino)?);
        let (po, pd, faccion) = (o.posicion, d.posicion, o.faccion);
        self.trazar_ruta(origen, destino, po, pd, faccion, t)
    }

    pub(super) fn trazar_ruta(&mut self, origen: u64, destino: u64, po: Punto, pd: Punto, faccion: u32, t: Instante) -> Option<Trazado> {
        if self.cache.inalcanzables.contains(&(origen, destino)) {
            return None;
        }
        let atraccion = self.atraccion_de_red(t);
        let todos: Vec<(u64, Disco)> = self.discos();
        let mut pendientes: Vec<(u64, Disco)> = todos.iter().copied().filter(|&(id, d)| id != origen && id != destino && d.faccion != faccion).collect();
        let discos: Vec<Disco> = todos.iter().map(|&(_, d)| d).collect();
        let (mut puntos, mut costes, mut paradas, mut actual) = (vec![po], Vec::<i64>::new(), Vec::<(u32, Mil)>::new(), po);
        let extender = |puntos: &mut Vec<Punto>, costes: &mut Vec<i64>, c: &Camino| {
            puntos.extend_from_slice(&c.puntos[1..]);
            costes.extend_from_slice(&c.costes);
        };
        let mut primero = true;
        loop {
            let Some(tramo) = self.camino(actual, pd, atraccion.as_ref()) else {
                if primero {
                    self.cache.inalcanzables.insert((origen, destino));
                }
                return None;
            };
            primero = false;
            let zona = tramo.puntos.iter().skip(1).find_map(|&p| pendientes.iter().position(|(_, d)| territorio::en_zona(p, d, discos.iter())));
            let Some(zona) = zona else {
                extender(&mut puntos, &mut costes, &tramo);
                break;
            };
            let (ciudad, disco) = pendientes.remove(zona);
            let Some(hasta) = self.camino(actual, disco.centro, atraccion.as_ref()) else {
                extender(&mut puntos, &mut costes, &tramo);
                break;
            };
            extender(&mut puntos, &mut costes, &hasta);
            paradas.push((id32(ciudad), longitud_ruta(&puntos)));
            actual = disco.centro;
        }
        if puntos.len() < 2 {
            puntos.push(pd);
            costes.push(0);
        }
        Some(Trazado { puntos, costes, paradas })
    }

    pub(super) fn costes_efectivos(&self, puntos: &[Punto], costes: &[i64]) -> Vec<i64> {
        let factor = self.estado.reglas.economia.comercio.navegacion.factor_camino;
        let red = &self.estado.comercio.red;
        puntos.windows(2).zip(costes).map(|(w, &c)| if red.contiene(&clave_arista(w[0], w[1])) { c * factor / UNO } else { c }).collect()
    }

    pub(super) fn plan_de(&self, c: &Caravana, puntos: &[Punto], costes: &[i64], salida: Instante) -> Plan {
        let velocidad = self.velocidad_de_viaje(c);
        let costes = if c.tipo == TipoCaravana::Acarreo { costes.to_vec() } else { self.costes_efectivos(puntos, costes) };
        a_plan_por_minuto(puntos, &costes, self.rutas.espaciado(), salida, velocidad, 0)
    }

    pub(super) fn invalidar_red(&mut self) {
        self.cache.version_red += 1;
    }

    pub(super) fn registrar_ruta_en_red(&mut self, origen: u64, destino: u64, ruta: &[Punto], t: Instante, excepto: &[u64]) {
        let Some(faccion) = self.estado.asentamientos.get(&origen).map(|a| a.faccion) else { return };
        self.registrar_tramo_en_red(faccion, origen, destino, ruta, t, excepto);
    }

    pub(super) fn registrar_tramo_en_red(&mut self, faccion: u32, origen: u64, destino: u64, ruta: &[Punto], t: Instante, excepto: &[u64]) {
        self.podar_red(t);
        let cambio = self.estado.comercio.red.registrar_ruta(id32(origen), id32(destino), faccion, ruta, t);
        if cambio.pesos_cambiados {
            self.cache.version_red += 1;
            if self.estado.tecnologia.contador(tecnologia::Contador::CaminosCompartidos) == 0 && self.camino_compartido_abierto() {
                self.subir_record(t, tecnologia::Contador::CaminosCompartidos, 1);
            }
        }
        if !cambio.nuevas.is_empty() {
            self.rehacer_planes_por_camino(&cambio.nuevas.into_iter().collect(), t, excepto);
        }
    }

    fn rehacer_planes_por_camino(&mut self, nuevas: &BTreeSet<Arista>, t: Instante, excepto: &[u64]) {
        let factor = self.estado.reglas.economia.comercio.navegacion.factor_camino;
        let rehacer: Vec<(u64, Plan)> = self
            .estado
            .comercio
            .flota
            .iter()
            .filter(|c| matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) && c.tipo != TipoCaravana::Acarreo && !excepto.contains(&c.id))
            .filter_map(|c| Some((c.id, replanificar_con_camino(c.plan.as_ref()?, t, nuevas, factor)?)))
            .collect();
        for (id, plan) in rehacer {
            self.instalar_plan(id, plan);
        }
    }

    pub(super) fn instalar_plan(&mut self, id: u64, plan: Plan) {
        let entidad = entidad_caravana(id);
        let g = self.estado.generaciones.subir(entidad);
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let ahora = self.estado.ahora;
        let (mut plan, escalas) = self.con_escalas(&self.estado.comercio.flota[i], plan, ahora);
        plan.generacion = g;
        let c = &mut self.estado.comercio.flota[i];
        if let Some(v) = plan.vertices.first() {
            c.posicion = v.p;
        }
        c.plan = Some(plan.clone());
        c.escalas = escalas;
        let dentro = c.en_escala(ahora).is_some();
        self.tr.tocar(Clase::Caravana, id);
        self.programar_viaje(id);
        self.avisar_plan_entidad(entidad, (!dentro).then_some(plan));
    }

    fn programar_viaje(&mut self, id: u64) {
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        let ahora = self.estado.ahora;
        let entidad = entidad_caravana(id);
        if let Some(e) = c.en_escala(ahora) {
            let sale = e.sale;
            self.programar_comercio(sale, entidad, SucesoComercio::SalidaDeLaPlaza);
            return;
        }
        let (fin, peaje, escala) = (c.llegada_en(), c.proximo_peaje(), c.proxima_escala(ahora).map(|e| e.entra));
        if let Some(fin) = fin {
            self.programar_comercio(fin.max(ahora), entidad, SucesoComercio::LlegadaCaravana);
        }
        if let Some(p) = peaje {
            self.programar_comercio(p.max(ahora), entidad, SucesoComercio::PeajeCaravana);
        }
        if let Some(e) = escala {
            self.programar_comercio(e, entidad, SucesoComercio::EntradaEnPlaza);
        }
    }

    pub(super) fn con_escalas(&self, c: &Caravana, mut plan: Plan, t: Instante) -> (Plan, Vec<Escala>) {
        let (Some(ini), Some(fin)) = (plan.vertices.first().map(|v| v.p), plan.vertices.last().map(|v| v.p)) else { return (plan, Vec::new()) };
        if c.tipo != TipoCaravana::Comercial || plan.vertices.len() < 2 {
            return (plan, Vec::new());
        }
        let (mut x0, mut y0, mut x1, mut y1) = (ini.x, ini.y, ini.x, ini.y);
        for v in &plan.vertices {
            (x0, y0, x1, y1) = (x0.min(v.p.x), y0.min(v.p.y), x1.max(v.p.x), y1.max(v.p.y));
        }
        let fuera = |p: Punto, c: Punto, r: Mil| p.dist2(c) > ((r + HOLGURA_CONTORNO) as i128).pow(2);
        let discos: Vec<(u32, Punto, Mil)> = self
            .estado
            .asentamientos
            .iter()
            .map(|(&id, a)| (id32(id), a.posicion, self.radio_de_plaza(a)))
            .filter(|&(_, p, r)| p.x + r >= x0 && p.x - r <= x1 && p.y + r >= y0 && p.y - r <= y1 && fuera(ini, p, r) && fuera(fin, p, r))
            .collect();
        if discos.is_empty() {
            return (plan, Vec::new());
        }
        for &(_, centro, r) in &discos {
            contornos_de_escala(&mut plan.vertices, centro, r);
        }
        let mut orden: Vec<(usize, usize, u32)> = discos.iter().filter_map(|&(plaza, centro, r)| contornos_de_escala(&mut plan.vertices, centro, r).map(|(i, j)| (i, j, plaza))).collect();
        orden.sort_unstable();
        let estancia = self.estancia_en_plaza(c.carros_con_traccion().count());
        let vs = &mut plan.vertices;
        let mut escalas = Vec::new();
        for (i, j, plaza) in orden {
            let (entra, antes) = (vs[i].en, vs[j].en);
            let sale = entra + estancia;
            if antes <= t && sale <= t {
                continue;
            }
            let largo: i128 = vs[i..=j].windows(2).map(|w| w[0].p.dist(w[1].p) as i128).sum::<i128>().max(1);
            let mut acum: i128 = 0;
            for k in i + 1..=j {
                acum += vs[k - 1].p.dist(vs[k].p) as i128;
                vs[k].en = entra + (estancia as i128 * acum.min(largo) / largo) as Instante;
            }
            vs[j].en = sale;
            let corre = sale - antes;
            for v in vs.iter_mut().skip(j + 1) {
                v.en += corre;
            }
            escalas.push(Escala { plaza, entra, sale });
        }
        (plan, escalas)
    }

    pub(super) fn avisar_plan_entidad(&mut self, entidad: u64, plan: Option<Plan>) {
        self.anunciar_caravana(entidad, plan.clone());
        if self.generadores.is_empty() {
            return;
        }
        let mut gens = std::mem::take(&mut self.generadores);
        for (i, g) in gens.iter_mut().enumerate() {
            let mut cx = Cx { estado: &mut self.estado, tr: &mut self.tr, generador: i as u16, nodos: self.geografia.as_ref().map_or(&[], |g| &g.mapa.nodos) };
            match &plan {
                Some(p) => g.plan_cambiado(&mut cx, entidad, p),
                None => g.plan_retirado(&mut cx, entidad),
            }
        }
        self.generadores = gens;
    }

    pub(super) fn retirar_plan(&mut self, id: u64) {
        let entidad = entidad_caravana(id);
        self.estado.generaciones.subir(entidad);
        self.avisar_plan_entidad(entidad, None);
    }

    pub(super) fn plan_de_regreso(&mut self, id: u64, desde: Punto, t: Instante) -> Option<(Plan, Camino)> {
        let c = self.estado.comercio.caravana(id)?;
        let hasta = self.estado.asentamientos.get(&(c.origen as u64))?.posicion;
        let camino = self.camino_sin_red(desde, hasta)?;
        let c = self.estado.comercio.caravana(id)?;
        let plan = self.plan_de(c, &camino.puntos, &camino.costes, t);
        Some((plan, camino))
    }

    pub(super) fn salida_de_preparacion(&mut self, id: u64, t: Instante) {
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        if c.estado != EstadoCaravana::Preparando || c.prepara_hasta.is_none_or(|h| h > t) {
            return;
        }
        let (origen, destino) = (c.origen as u64, c.destino.map(u64::from));
        let plan = self.plan_de(c, &c.ruta, &c.costes, t);
        let i = self.estado.comercio.posicion_caravana(id).expect("existe");
        if self.estado.comercio.flota[i].salir(t, plan.clone()).is_err() {
            return;
        }
        self.instalar_plan(id, plan);
        self.tr.tocar(Clase::Asentamiento, origen);
        self.emitir_comercio(t, EventoComercio::CaravanaSale { caravana: id }, [Some(origen), destino].into_iter().flatten().collect(), &[]);
    }

    pub(super) fn cobrar_peajes(&mut self, id: u64, t: Instante) {
        let tasa = self.estado.reglas.economia.comercio.peaje;
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let origen = self.estado.comercio.flota[i].origen as u64;
        let pagadora = self.plaza_de_oro(origen);
        let mut oro = self.estado.asentamientos.get(&pagadora).map_or(0, |p| p.economia.almacen.cantidad(Recurso::Oro));
        let precios = self.tabla_de_precios().into_owned();
        let cobros = self.estado.comercio.flota[i].cobrar_peajes(t, tasa, &precios, &mut oro);
        self.tr.tocar(Clase::Caravana, id);
        self.aplicar_peajes(i, id, pagadora, cobros, t);
    }

    fn cobrar_peaje_al_entrar(&mut self, id: u64, ciudad: u32, t: Instante) {
        let tasa = self.estado.reglas.economia.comercio.peaje;
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        if !self.estado.comercio.flota[i].peajes.iter().any(|p| p.ciudad == ciudad) {
            return;
        }
        let pagadora = self.plaza_de_oro(self.estado.comercio.flota[i].origen as u64);
        let mut oro = self.estado.asentamientos.get(&pagadora).map_or(0, |p| p.economia.almacen.cantidad(Recurso::Oro));
        let precios = self.tabla_de_precios().into_owned();
        let cobros: Vec<CobroPeaje> = self.estado.comercio.flota[i].cobrar_peaje_de(ciudad, tasa, &precios, &mut oro).into_iter().collect();
        self.tr.tocar(Clase::Caravana, id);
        self.aplicar_peajes(i, id, pagadora, cobros, t);
    }

    fn aplicar_peajes(&mut self, i: usize, id: u64, pagadora: u64, cobros: Vec<CobroPeaje>, t: Instante) {
        for CobroPeaje { ciudad, oro, cobrado } in cobros {
            let ciudad_id = ciudad as u64;
            if !self.estado.asentamientos.contains_key(&ciudad_id) {
                for (r, n) in cobrado {
                    *self.estado.comercio.flota[i].contenido.entry(r).or_insert(0) += n;
                }
                continue;
            }
            let cobradora = self.plaza_de_oro(ciudad_id);
            if let Some(pagada) = self.estado.asentamientos.get_mut(&pagadora).map(|p| p.economia.almacen.quitar(Recurso::Oro, oro)) {
                self.estado.asentamientos.get_mut(&cobradora).expect("la capital de una plaza viva existe").economia.almacen.agregar(Recurso::Oro, pagada);
            }
            let plaza = self.estado.asentamientos.get_mut(&ciudad_id).expect("comprobada arriba");
            for (&r, &n) in &cobrado {
                plaza.economia.almacen.agregar(r, n);
            }
            self.tr.tocar_todos(Clase::Asentamiento, [pagadora, cobradora, ciudad_id]);
            let oyentes = BTreeSet::from([ciudad_id, pagadora, cobradora]).into_iter().collect();
            self.emitir_comercio(t, EventoComercio::PeajePaso { caravana: id, ciudad, oro, cobrado }, oyentes, &[]);
        }
    }

    pub(super) fn peaje_de_caravana(&mut self, id: u64, t: Instante) {
        self.cobrar_peajes(id, t);
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        if let Some(p) = c.proximo_peaje() {
            self.programar_comercio(p.max(t + 1), entidad_caravana(id), SucesoComercio::PeajeCaravana);
        }
    }

    pub(super) fn entrada_en_plaza(&mut self, id: u64, t: Instante) {
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        let Some(escala) = c.en_escala(t).copied() else { return };
        if !matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) {
            return;
        }
        let origen = c.origen as u64;
        self.cobrar_peaje_al_entrar(id, escala.plaza, t);
        let entidad = entidad_caravana(id);
        self.estado.generaciones.subir(entidad);
        self.avisar_plan_entidad(entidad, None);
        self.programar_viaje(id);
        self.tr.tocar(Clase::Caravana, id);
        let plaza = escala.plaza as u64;
        self.emitir_propio(t, "comercio.caravana_entra_en_plaza", vec![origen, plaza], vec![("caravana", id as i64), ("plaza", plaza as i64), ("sale", escala.sale)]);
    }

    pub(super) fn salida_de_la_plaza(&mut self, id: u64, t: Instante) {
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        let empieza = c.plan.as_ref().and_then(|p| p.vertices.first()).map(|v| v.en);
        if !matches!(c.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) || empieza.is_none_or(|e| e > t) || c.en_escala(t).is_some() {
            return;
        }
        let escala = c.escalas.iter().find(|e| e.sale == t).copied();
        let (origen, plan) = (c.origen as u64, c.plan.clone().expect("comprobado arriba"));
        self.instalar_plan(id, plan);
        if let Some(e) = escala {
            let plaza = e.plaza as u64;
            self.emitir_propio(t, "comercio.caravana_sale_de_plaza", vec![origen, plaza], vec![("caravana", id as i64), ("plaza", plaza as i64)]);
        }
    }

    pub(super) fn llegada_de_caravana(&mut self, id: u64, t: Instante) {
        let Some(c) = self.estado.comercio.caravana(id) else { return };
        if c.llegada_en().is_none_or(|f| f > t) {
            return;
        }
        let (acarreo, comercial) = (c.tipo == TipoCaravana::Acarreo, c.tipo == TipoCaravana::Comercial);
        self.cobrar_peajes(id, t);
        let i = self.estado.comercio.posicion_caravana(id).expect("existe");
        let origen = self.estado.comercio.flota[i].origen as u64;
        let Ok(llegada) = self.estado.comercio.flota[i].llegar(t) else { return };
        self.tr.tocar(Clase::Caravana, id);
        if matches!(llegada, Llegada::Entrega { .. } | Llegada::Acarreo { .. } | Llegada::Parada { punta: Punta::Destino }) {
            self.escolta_llega(t, id);
        }
        match llegada {
            Llegada::Entrega { destino, contenido, origen_acuerdo } => {
                if let Some(plan) = self.estado.comercio.flota[i].plan.clone() {
                    self.instalar_plan(id, plan);
                }
                let destino = destino as u64;
                let Some(entrega) = self.liquidar_entrega(t, origen, destino, &contenido) else {
                    self.perder_caravana(t, id, Some(CausaPerdida::SinPlaza));
                    return;
                };
                if let Some((acuerdo, lado)) = origen_acuerdo {
                    self.abonar_a_trueque(t, acuerdo, lado, &contenido);
                }
                let ev = EventoComercio::CaravanaLlega { caravana: id, destino: id32(destino), comision: entrega.comision, recargo: entrega.recargo };
                self.hecho_de_caravana(id, comercial, origen, total(&contenido));
                self.emitir_comercio(t, ev, vec![origen, destino], &[("carga", total(&contenido)), ("perdido", total(&entrega.perdido)), ("valor", entrega.valor)]);
                self.reparto_de_plaza(origen, t);
            }
            Llegada::Acarreo { destino, contenido } => {
                let estancia = self.estancia_en_plaza(self.estado.comercio.flota[i].carros_con_traccion().count());
                if let Some(plan) = self.estado.comercio.flota[i].plan.as_mut() {
                    plan.vertices.iter_mut().for_each(|v| v.en += estancia);
                }
                self.retirar_plan(id);
                self.programar_comercio(t + estancia, entidad_caravana(id), SucesoComercio::SalidaDeLaPlaza);
                self.acarreo_llega(t, id, destino as u64, &contenido);
            }
            Llegada::Casa { escolta, .. } if acarreo => {
                self.estado.comercio.flota[i].escolta = escolta;
                self.retirar_plan(id);
                self.acarreo_en_casa(t, origen, id);
            }
            Llegada::Casa { contenido, escolta } => {
                self.devolver_escolta(&escolta);
                self.sacar_mercenarios(t, id, Sale::EnLaPlaza);
                self.retirar_plan(id);
                let volcado = self.estado.asentamientos.get_mut(&origen).map_or(0, |a| contenido.iter().map(|(&r, &n)| a.economia.almacen.agregar(r, n)).sum::<Mil>());
                self.tr.tocar(Clase::Asentamiento, origen);
                self.emitir_propio(t, "comercio.caravana_en_casa", vec![origen], vec![("caravana", id as i64), ("volcado", volcado), ("perdido", total(&contenido) - volcado)]);
                self.reparto_de_plaza(origen, t);
            }
            Llegada::Perdida { escolta, .. } => {
                self.devolver_escolta(&escolta);
                self.perder_caravana(t, id, Some(CausaPerdida::SinPlaza));
            }
            Llegada::Parada { punta } => self.llegada_a_parada(t, id, punta),
        }
    }

    fn lados_pendientes_de(&self, origen: u64, t: Instante) -> Vec<LadoPendiente> {
        let asentamientos = &self.estado.asentamientos;
        let flota = &self.estado.comercio.flota;
        let distancia = |a: u32, b: u32| match (asentamientos.get(&(a as u64)), asentamientos.get(&(b as u64))) {
            (Some(x), Some(y)) => x.posicion.dist(y.posicion),
            _ => 0,
        };
        let existe = |id: u32| asentamientos.contains_key(&(id as u64));
        let con_cargamento: std::collections::BTreeSet<(u64, Lado)> = flota.iter().filter(|c| c.estado == EstadoCaravana::EnTransito).filter_map(|c| c.origen_acuerdo).collect();
        let en_ruta = |acuerdo: u64, lado: Lado| con_cargamento.contains(&(acuerdo, lado));
        let entorno = EntornoReparto { ahora: t, distancia: &distancia, existe: &existe, en_ruta: &en_ruta };
        lados_pendientes(&self.estado.reglas.economia.comercio.asignacion, &self.estado.comercio.acuerdos, &entorno).into_iter().filter(|p| p.origen as u64 == origen).collect()
    }

    pub(super) fn reparto_de_plaza(&mut self, origen: u64, t: Instante) {
        let Some(plaza) = self.estado.asentamientos.get(&origen) else { return };
        let cr = self.estado.reglas.economia.comercio.clone();
        let factores = self.factores_de(plaza);
        let mut almacen = plaza.economia.almacen.clone();
        let candidatas = candidatas_de_reparto(&self.estado.comercio.flota, &cr.flota, id32(origen), factores.capacidad);
        if candidatas.is_empty() {
            return;
        }
        let pendientes = self.lados_pendientes_de(origen, t);
        if pendientes.is_empty() {
            return;
        }
        let salidas = asignar_origen(id32(origen), &pendientes, &candidatas, &mut almacen, &mut |o, d| self.trazar_ruta_comercial(o as u64, d as u64, t));
        if !salidas.is_empty() {
            self.estado.asentamientos.get_mut(&origen).expect("existe").economia.almacen = almacen;
            self.tr.tocar(Clase::Asentamiento, origen);
            let lanzadas: Vec<u64> = salidas.iter().map(|s| s.caravana).collect();
            for s in salidas {
                let (id, destino, tz) = (s.caravana, s.destino as u64, s.trazado);
                let Some(i) = self.estado.comercio.posicion_caravana(id) else { continue };
                let plan = self.plan_de(&self.estado.comercio.flota[i], &tz.puntos, &tz.costes, t);
                let peajes = peajes_de_paradas(&tz.paradas, longitud_ruta(&tz.puntos));
                let c = &mut self.estado.comercio.flota[i];
                if c.salir_por_reparto(s.destino, s.carga, s.acuerdo, s.lado, tz.puntos.clone(), peajes, plan.clone()).is_err() {
                    continue;
                }
                c.costes = tz.costes.clone();
                self.instalar_plan(id, plan);
                self.emitir_comercio(t, EventoComercio::CaravanaSale { caravana: id }, vec![origen, destino], &[("acuerdo", s.acuerdo as i64), ("lado", (s.lado == Lado::B) as i64)]);
                self.registrar_ruta_en_red(origen, destino, &tz.puntos, t, &lanzadas);
            }
        }
        let quedan = candidatas_de_reparto(&self.estado.comercio.flota, &cr.flota, id32(origen), factores.capacidad);
        let sigue = !quedan.is_empty() && self.lados_pendientes_de(origen, t).iter().any(|p| !self.cache.inalcanzables.contains(&(origen, p.destino as u64)));
        if sigue {
            self.armar_pulso_de_reparto(origen, t);
        }
    }

    fn armar_pulso_de_reparto(&mut self, plaza: u64, t: Instante) {
        if self.estado.comercio.reparto.contains_key(&plaza) {
            return;
        }
        let en = t + MS_POR_MINUTO;
        self.estado.comercio.reparto.insert(plaza, en);
        self.programar_comercio(en, plaza, SucesoComercio::PulsoReparto);
    }

    pub(super) fn pulso_de_reparto(&mut self, plaza: u64, t: Instante) {
        self.estado.comercio.reparto.remove(&plaza);
        self.reparto_de_plaza(plaza, t);
    }

    pub fn caravana_entra_en_batalla(&mut self, t: Instante, id: u64) -> bool {
        let t = t.max(self.estado.ahora);
        self.procesar_hasta(t);
        let entra = self.apartar_caravana(t, id);
        self.cerrar_version(t, entra);
        entra
    }

    pub fn caravana_sale_de_batalla(&mut self, t: Instante, id: u64) -> bool {
        let t = t.max(self.estado.ahora);
        self.procesar_hasta(t);
        let sale = self.reponer_caravana(t, id);
        self.cerrar_version(t, sale);
        sale
    }

    pub(super) fn apartar_caravana(&mut self, t: Instante, id: u64) -> bool {
        if self.estado.fundacion.caravanas.contains_key(&id) {
            return self.apartar_fundacion(t, id);
        }
        let Some(posicion) = self.posicion_de_caravana(id, t) else { return false };
        let i = self.estado.comercio.posicion_caravana(id).expect("existe");
        let c = &mut self.estado.comercio.flota[i];
        if c.entrar_en_batalla().is_err() {
            return false;
        }
        c.pausada_desde = Some(t);
        c.posicion = posicion;
        let origen = c.origen as u64;
        self.tr.tocar(Clase::Caravana, id);
        self.retirar_plan(id);
        self.emitir_propio(t, "comercio.caravana_en_batalla", vec![origen], vec![("caravana", id as i64)]);
        true
    }

    pub(super) fn reponer_caravana(&mut self, t: Instante, id: u64) -> bool {
        if self.estado.fundacion.caravanas.contains_key(&id) {
            return self.reponer_fundacion(t, id);
        }
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return false };
        let c = &mut self.estado.comercio.flota[i];
        let Some(desde) = c.pausada_desde else { return false };
        let (aqui, origen) = (c.posicion, c.origen as u64);
        if c.salir_de_batalla().is_err() {
            return false;
        }
        c.pausada_desde = None;
        self.tr.tocar(Clase::Caravana, id);
        let proteccion = self.estado.reglas.economia.combate.ocupacion.proteccion;
        let destino = c.destino;
        let cayo = match (c.estado, destino) {
            (EstadoCaravana::EnTransito, Some(d)) if d != c.origen => {
                self.estado.asentamientos.get(&(d as u64)).is_none_or(|a| a.protegida_hasta.is_some_and(|h| h - proteccion >= desde))
            }
            _ => false,
        };
        if cayo {
            let d = destino.expect("va a algún sitio");
            let c = &mut self.estado.comercio.flota[i];
            (c.plan, c.posicion) = (None, aqui);
            if self.estado.asentamientos.contains_key(&origen) {
                self.regresar_caravana(t, id, d);
            } else {
                drop(self.perder_caravana(t, id, Some(CausaPerdida::SinPlaza)));
            }
            self.emitir_propio(t, "comercio.caravana_sale_de_batalla", vec![origen], vec![("caravana", id as i64)]);
            return true;
        }
        let c = &mut self.estado.comercio.flota[i];
        let plan = match (&c.plan, c.estado) {
            (Some(p), EstadoCaravana::EnTransito | EstadoCaravana::Retornando) => Some(pausar_plan(p, desde, t, aqui)),
            _ => None,
        };
        if let Some(plan) = plan {
            self.instalar_plan(id, plan);
        }
        self.emitir_propio(t, "comercio.caravana_sale_de_batalla", vec![origen], vec![("caravana", id as i64)]);
        true
    }

    pub fn aplicar_perdida_de_carros(&mut self, t: Instante, id: u64, perdidos: &[usize]) -> Option<PerdidaCarros> {
        let t = t.max(self.estado.ahora);
        self.procesar_hasta(t);
        let i = self.estado.comercio.posicion_caravana(id)?;
        let flota = self.estado.reglas.economia.comercio.flota.clone();
        let (origen, antes) = (self.estado.comercio.flota[i].origen as u64, self.velocidad_de_viaje(&self.estado.comercio.flota[i]));
        let perdida = self.estado.comercio.flota[i].aplicar_perdida_de_carros(&flota, perdidos).ok()?;
        self.tr.tocar(Clase::Caravana, id);
        if perdida.destruida {
            self.perder_caravana_con(t, id, Some(CausaPerdida::Batalla), Some((perdida.carros_perdidos as u32, perdida.carga_perdida.clone())));
        } else {
            self.reajustar_plan_en_pausa(id, antes);
            let datos = vec![("caravana", id as i64), ("carros", perdida.carros_perdidos as i64), ("carga", total(&perdida.carga_perdida))];
            let nombre = self.estado.comercio.flota[i].nombre.clone();
            let lider = self.estado.ejercitos.values().find(|e| e.caravanas_adjuntas.contains(&id)).map(|e| e.columna.lider);
            let punto = self.posicion_de_caravana(id, t);
            self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![origen], punto, heroes: lider.into_iter().collect(), valores: vec![("nombre", Dato::Texto(nombre))], ..EventoNucleo::nuevo("comercio.carros_perdidos", t, datos) });
        }
        self.cerrar_version(t, true);
        Some(perdida)
    }

    pub(super) fn reajustar_plan_en_pausa(&mut self, id: u64, antes: Mil) {
        let Some(i) = self.estado.comercio.posicion_caravana(id) else { return };
        let despues = self.velocidad_de_viaje(&self.estado.comercio.flota[i]);
        let c = &mut self.estado.comercio.flota[i];
        let (Some(desde), Some(plan)) = (c.pausada_desde, &c.plan) else { return };
        if antes == despues || antes <= 0 || despues <= 0 {
            return;
        }
        c.plan = Some(reescalar_plan(plan, desde, c.posicion, antes, despues));
        self.tr.tocar(Clase::Caravana, id);
    }

    pub(super) fn reescalar_marcha(&mut self, id: u64, t: Instante, antes: Mil, despues: Mil) -> bool {
        if antes == despues || antes <= 0 || despues <= 0 {
            return false;
        }
        let Some(e) = self.estado.ejercitos.get_mut(&id) else { return false };
        if !e.marchando() {
            return false;
        }
        let g = self.estado.generaciones.subir(id);
        let e = self.estado.ejercitos.get_mut(&id).expect("existe");
        let pos = e.posicion_en(t);
        let nuevos: Vec<Vertice> = e.plan.vertices.iter().map(|v| if v.en > t { Vertice { p: v.p, en: t + (v.en - t) * antes / despues } } else { *v }).collect();
        e.posicion = pos;
        e.plan = Plan { generacion: g, vertices: nuevos };
        self.tr.tocar(Clase::Ejercito, id);
        self.programar_ejercito(id, t);
        self.avisar_plan(id, true);
        self.anunciar_columna(id, Motivo::Plan);
        true
    }

    pub(super) fn adjuntar_caravana(&mut self, t: Instante, p: &Peticion, caravana: u64, ejercito: u64) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        if self.estado.fundacion.caravanas.contains_key(&caravana) {
            return self.adjuntar_fundacion(t, p, caravana, ejercito);
        }
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
        let i = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana)))?;
        if !self.manda_columna(p, e, false) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya".into()));
        }
        if !self.manda_columna(p, e, true) {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder engancha y aparca las caravanas".into()));
        }
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COLUMNA_PERSONAL_SIN_CARAVANAS, "solo un ejército lleva caravanas: quien quiere llevar una sale ya como ejército".into()));
        }
        self.comprobar_enganche(caravana, e.columna.faccion, (!p.admin).then(|| e.posicion_en(t)))?;
        let antes = self.velocidad_de_columna(e);
        self.estado.comercio.flota[i].adjuntar().map_err(|er| {
            let (c, m) = rechazo_de_caravana(er);
            rechazo(c, m.into())
        })?;
        let e = self.estado.ejercitos.get_mut(&ejercito).expect("existe");
        if let Err(k) = e.caravanas_adjuntas.binary_search(&caravana) {
            e.caravanas_adjuntas.insert(k, caravana);
        }
        e.version = v;
        let despues = self.velocidad_de_columna(&self.estado.ejercitos[&ejercito]);
        self.reescalar_marcha(ejercito, t, antes, despues);
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.evento("ejercito.caravana_adjuntada", t, ejercito, None, vec![("caravana", caravana as i64)]);
        Ok(None)
    }

    pub(super) fn comprobar_enganche(&self, caravana: u64, faccion: Option<u32>, columna: Option<Punto>) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let c = self.estado.comercio.caravana(caravana).ok_or_else(|| rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana)))?;
        if c.tipo != TipoCaravana::Comercial {
            return Err(rechazo(rechazos::CARAVANA_NO_ES_COMERCIAL, "solo se engancha la caravana comercial".into()));
        }
        if !matches!(c.estado, EstadoCaravana::Disponible | EstadoCaravana::Aparcada) {
            return Err(rechazo(rechazos::CARAVANA_ESTADO_INVALIDO, "solo se engancha una caravana disponible o aparcada".into()));
        }
        if !c.escolta_mercenarios.is_empty() {
            return Err(rechazo(rechazos::CARAVANA_CON_MERCENARIOS, "una caravana con mercenarios dentro no se engancha a un ejército: primero se quitan".into()));
        }
        let lugar = if c.estado == EstadoCaravana::Aparcada { c.anfitriona.map(u64::from) } else { Some(c.origen as u64) };
        let sitio = lugar.and_then(|l| self.estado.asentamientos.get(&l)).ok_or_else(|| rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, "la plaza de la caravana ya no existe".into()))?;
        if self.estado.asentamientos.get(&(c.origen as u64)).map(|o| o.faccion) != faccion {
            return Err(rechazo(rechazos::CARAVANA_FACCION_AJENA, "la caravana es de otra Facción".into()));
        }
        if columna.is_some_and(|x| !self.en_la_puerta_de_plaza(sitio, x)) {
            return Err(rechazo(rechazos::CARAVANA_FUERA_DE_LA_PUERTA, "la columna no está en la puerta de la plaza donde está la caravana".into()));
        }
        Ok(())
    }

    pub(super) fn dejar_caravana(&mut self, t: Instante, ejercito: u64, caravana: u64, plaza: u64, codigo: &'static str, extra: &[(&'static str, i64)]) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let i = self.estado.comercio.posicion_caravana(caravana).expect("la caravana existe");
        let en_casa = self.estado.comercio.flota[i].origen as u64 == plaza;
        let (antes, posicion) = (self.velocidad_de_columna(&self.estado.ejercitos[&ejercito]), self.estado.asentamientos[&plaza].posicion);
        let k = &mut self.estado.comercio.flota[i];
        if en_casa { k.volver_a_la_flota(posicion) } else { k.aparcar(id32(plaza), posicion) }.map_err(|er| {
            let (c, m) = rechazo_de_caravana(er);
            Respuesta::rechazo(c, String::from(m), v)
        })?;
        let e = self.estado.ejercitos.get_mut(&ejercito).expect("existe");
        e.caravanas_adjuntas.retain(|&c| c != caravana);
        e.version = v;
        let mut dejado = self.sacar_lo_que_no_cabe(ejercito);
        let mut volcado = 0;
        if en_casa {
            let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
            let k = &mut self.estado.comercio.flota[i];
            for lote in [&mut k.contenido, &mut dejado] {
                for (&r, n) in lote.iter_mut() {
                    let entra = almacen.agregar(r, *n);
                    (volcado, *n) = (volcado + entra, *n - entra);
                }
                lote.retain(|_, n| *n > 0);
            }
            self.tr.tocar(Clase::Asentamiento, plaza);
        }
        let libre = self.capacidad_de_caravana(&self.estado.comercio.flota[i]) - self.estado.comercio.flota[i].carga_total();
        militar::sacar_lo_que_sobra(&mut dejado, libre);
        let c = &mut self.estado.comercio.flota[i];
        for (&r, &n) in &dejado {
            *c.contenido.entry(r).or_insert(0) += n;
        }
        self.tr.tocar(Clase::Caravana, caravana);
        let despues = self.velocidad_de_columna(&self.estado.ejercitos[&ejercito]);
        self.reescalar_marcha(ejercito, t, antes, despues);
        self.tr.tocar(Clase::Ejercito, ejercito);
        let mut datos = vec![("caravana", caravana as i64), ("plaza", plaza as i64), ("dejado", total(&dejado))];
        if en_casa {
            datos.extend([("volcado", volcado), ("enCasa", 1)]);
        }
        datos.extend_from_slice(extra);
        self.evento(codigo, t, ejercito, None, datos);
        if en_casa {
            self.reparto_de_plaza(plaza, t);
        }
        Ok(())
    }

    pub(super) fn soltar_de_columnas(&mut self, caravana: u64) -> Mercancia {
        let afectadas: Vec<u64> = self.estado.ejercitos.iter().filter(|(_, e)| e.caravanas_adjuntas.contains(&caravana)).map(|(&id, _)| id).collect();
        let mut perdido = Mercancia::new();
        for id in afectadas {
            let ahora = self.estado.ahora;
            let antes = self.velocidad_de_columna(&self.estado.ejercitos[&id]);
            self.estado.ejercitos.get_mut(&id).expect("existe").caravanas_adjuntas.retain(|&c| c != caravana);
            for (r, n) in self.sacar_lo_que_no_cabe(id) {
                sumar(&mut perdido, r, n);
            }
            let despues = self.velocidad_de_columna(&self.estado.ejercitos[&id]);
            self.reescalar_marcha(id, ahora, antes, despues);
            self.tr.tocar(Clase::Ejercito, id);
        }
        perdido
    }

    pub(super) fn sacar_lo_que_no_cabe(&mut self, ejercito: u64) -> Mercancia {
        let Some(capacidad) = self.capacidad_de_carga(ejercito) else { return Mercancia::new() };
        let e = self.estado.ejercitos.get_mut(&ejercito).expect("existe");
        let fuera = militar::sacar_lo_que_sobra(&mut e.columna.carga, capacidad);
        if !fuera.is_empty() {
            self.tr.tocar(Clase::Ejercito, ejercito);
        }
        fuera
    }

}

const HOLGURA_CONTORNO: Mil = 4;

fn mas_cercano(a: Punto, b: Punto, c: Punto) -> (i64, i128) {
    let (dx, dy) = ((b.x - a.x) as i128, (b.y - a.y) as i128);
    let l2 = dx * dx + dy * dy;
    let f = if l2 == 0 { 0 } else { (((c.x - a.x) as i128 * dx + (c.y - a.y) as i128 * dy) * 1_000_000 / l2).clamp(0, 1_000_000) as i64 };
    (f, punto_del_tramo(a, b, f).dist2(c))
}

fn punto_del_tramo(a: Punto, b: Punto, f: i64) -> Punto {
    Punto::new(a.x + ((b.x - a.x) as i128 * f as i128 / 1_000_000) as i64, a.y + ((b.y - a.y) as i128 * f as i128 / 1_000_000) as i64)
}

fn corte_en_contorno(a: Vertice, b: Vertice, centro: Punto, radio: Mil, entrando: bool) -> Vertice {
    let dentro = |f: i64| punto_del_tramo(a.p, b.p, f).dist2(centro) <= (radio as i128).pow(2);
    let (medio, _) = mas_cercano(a.p, b.p, centro);
    let (mut fuera, mut hondo) = if entrando { (0, medio) } else { (1_000_000, medio) };
    while (fuera - hondo).abs() > 1 {
        let m = (fuera + hondo) / 2;
        if dentro(m) { hondo = m } else { fuera = m }
    }
    Vertice { p: punto_del_tramo(a.p, b.p, hondo), en: a.en + ((b.en - a.en) as i128 * hondo as i128 / 1_000_000) as Instante }
}

fn contornos_de_escala(vs: &mut Vec<Vertice>, centro: Punto, radio: Mil) -> Option<(usize, usize)> {
    let limite = ((radio - HOLGURA_CONTORNO).max(0) as i128).pow(2);
    let fuera = |p: Punto| p.dist2(centro) > ((radio + HOLGURA_CONTORNO) as i128).pow(2);
    let hondo = |vs: &[Vertice], k: usize| mas_cercano(vs[k].p, vs[k + 1].p, centro).1 < limite;
    let k = (0..vs.len().checked_sub(1)?).find(|&k| hondo(vs, k))?;
    let i = if fuera(vs[k].p) {
        let v = corte_en_contorno(vs[k], vs[k + 1], centro, radio, true);
        if v.p != vs[k + 1].p {
            vs.insert(k + 1, v);
        }
        k + 1
    } else {
        k
    };
    let m = (k..vs.len() - 1).rev().find(|&m| hondo(vs, m))?;
    let j = if fuera(vs[m + 1].p) {
        let v = corte_en_contorno(vs[m], vs[m + 1], centro, radio, false);
        if v.p == vs[m].p {
            m
        } else {
            vs.insert(m + 1, v);
            m + 1
        }
    } else {
        m + 1
    };
    (j > i).then_some((i, j))
}

fn replanificar_con_camino(plan: &Plan, t: Instante, nuevas: &BTreeSet<Arista>, factor: i64) -> Option<Plan> {
    let v = &plan.vertices;
    let k = v.partition_point(|x| x.en <= t);
    if k == 0 || k >= v.len() {
        return None;
    }
    if !(k - 1..v.len() - 1).any(|j| nuevas.contains(&clave_arista(v[j].p, v[j + 1].p))) {
        return None;
    }
    let aqui = plan.posicion_en(t)?;
    let mut nuevo: Vec<Vertice> = v[..k].to_vec();
    if nuevo.last().is_none_or(|u| u.en < t || u.p != aqui) {
        nuevo.push(Vertice { p: aqui, en: t });
    }
    let (mut en, mut antes) = (t, t);
    for j in k..v.len() {
        let viejo = v[j].en - antes;
        let dur = if nuevas.contains(&clave_arista(v[j - 1].p, v[j].p)) { viejo * factor / UNO } else { viejo };
        en += dur;
        antes = v[j].en;
        nuevo.push(Vertice { p: v[j].p, en });
    }
    Some(Plan::nuevo(0, nuevo))
}

pub(super) fn reescalar_plan(plan: &Plan, desde: Instante, aqui: Punto, antes: Mil, despues: Mil) -> Plan {
    let mut vertices: Vec<Vertice> = plan.vertices.iter().copied().filter(|v| v.en <= desde).collect();
    vertices.push(Vertice { p: aqui, en: desde });
    vertices.extend(plan.vertices.iter().filter(|v| v.en > desde).map(|v| Vertice { p: v.p, en: desde + (v.en - desde) * antes / despues }));
    vertices.dedup();
    Plan::nuevo(plan.generacion, vertices)
}

pub(super) fn pausar_plan(plan: &Plan, desde: Instante, hasta: Instante, aqui: Punto) -> Plan {
    let pausa = (hasta - desde).max(0);
    let mut vertices: Vec<Vertice> = plan.vertices.iter().copied().filter(|v| v.en <= desde).collect();
    vertices.push(Vertice { p: aqui, en: desde });
    vertices.push(Vertice { p: aqui, en: hasta });
    vertices.extend(plan.vertices.iter().filter(|v| v.en > desde).map(|v| Vertice { p: v.p, en: v.en + pausa }));
    vertices.dedup();
    Plan::nuevo(plan.generacion, vertices)
}

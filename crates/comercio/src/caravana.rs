use crate::datos::{DefAnimal, DefCarro, ReglasFlota};
use crate::encargo::{Encargo, Fase, Punta};
use crate::precio::TablaPrecios;
use crate::reparto::Candidata;
use crate::tipos::{total, AcuerdoId, AsentamientoId, CaravanaId, Carga, EscuadraId, HeroeId, Lado};
use crate::viaje::{instante_de_progreso, invertir_plan, invertir_ruta, progreso_en, CobroPeaje, Escala, Peaje};
use asentamiento::datos::{por, UNO};
use asentamiento::{Almacen, Recurso};
use base::{entero, entero_arriba, Instante, Mil, Plan, Punto};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TipoCaravana {
    Comercial,
    Construccion,
    Militar,
    Contrabando,
    Acarreo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TipoCarro {
    Basico,
    Reforzado,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Animal {
    Buey,
    Caballo,
    Camello,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carro {
    pub tipo: TipoCarro,
    pub animal: Option<Animal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EstadoCaravana {
    Disponible,
    EnTaller,
    Preparando,
    EnTransito,
    Retornando,
    Aparcada,
    Adjunta,
    EnBatalla,
    Esperando,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escuadra {
    pub id: EscuadraId,
    pub heroe: HeroeId,
    pub liderazgo: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCaravana {
    NoEsComercial,
    NoDisponible,
    NoEnTaller,
    SinCarroConAnimal,
    NoPreparando,
    NoAparcada,
    EstadoInvalido,
    SinMercado,
    EnCooldown,
    CupoDeCaravanas,
    CupoDeCarros,
    SinCarpinteria,
    SinRecursos,
    CarroInexistente,
    CarroLibreInexistente,
    CarroYaTieneAnimal,
    ConCarga,
    OrigenDistinto,
    SinCapacidad,
    CargaInvalida,
    SinStock,
    CupoDeEscolta,
    EscoltaInvalida,
    SinRuta,
    SalidaInvalida,
    NoHaLlegado,
    SinPlan,
    NadaQueMover,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Llegada {
    Entrega { destino: AsentamientoId, contenido: Carga, origen_acuerdo: Option<(AcuerdoId, Lado)> },
    Casa { contenido: Carga, escolta: Vec<Escuadra> },
    Parada { punta: Punta },
    Acarreo { destino: AsentamientoId, contenido: Carga },
    Perdida { contenido: Carga, escolta: Vec<Escuadra> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerdidaCarros {
    pub carros_perdidos: usize,
    pub carga_perdida: Carga,
    pub destruida: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caravana {
    pub id: CaravanaId,
    pub tipo: TipoCaravana,
    pub origen: AsentamientoId,
    pub destino: Option<AsentamientoId>,
    pub contenido: Carga,
    pub carros: Vec<Carro>,
    pub estado: EstadoCaravana,
    pub posicion: Punto,
    pub ruta: Vec<Punto>,
    pub costes: Vec<i64>,
    pub plan: Option<Plan>,
    pub peajes: Vec<Peaje>,
    pub escalas: Vec<Escala>,
    pub origen_acuerdo: Option<(AcuerdoId, Lado)>,
    pub prepara_hasta: Option<Instante>,
    pub escolta: Vec<Escuadra>,
    pub escolta_mercenarios: Vec<HeroeId>,
    pub reservada_manual: bool,
    pub anfitriona: Option<AsentamientoId>,
    pub antes_de_batalla: Option<EstadoCaravana>,
    pub pausada_desde: Option<Instante>,
    pub de_campamento: bool,
    pub encargo: Option<Encargo>,
    pub nombre: String,
    pub ultima_salida: Instante,
    pub protegida_hasta: Option<Instante>,
}

impl ReglasFlota {
    pub fn carro(&self, t: TipoCarro) -> &DefCarro {
        match t {
            TipoCarro::Basico => &self.basico,
            TipoCarro::Reforzado => &self.reforzado,
        }
    }
    pub fn animal(&self, a: Animal) -> &DefAnimal {
        match a {
            Animal::Buey => &self.buey,
            Animal::Caballo => &self.caballo,
            Animal::Camello => &self.camello,
        }
    }
}

pub fn transicion_valida(desde: EstadoCaravana, hasta: EstadoCaravana) -> bool {
    use EstadoCaravana::*;
    matches!(
        (desde, hasta),
        (Disponible, EnTaller | Preparando | EnTransito | Adjunta | Esperando)
            | (EnTaller, Disponible)
            | (Preparando, EnTransito | Disponible)
            | (EnTransito, Retornando | EnBatalla | Esperando)
            | (Retornando, Disponible | EnBatalla | Esperando)
            | (Esperando, EnTransito | Retornando | Disponible)
            | (Adjunta, Aparcada | Retornando | EnBatalla | Disponible)
            | (Aparcada, Adjunta | Disponible | Retornando)
            | (EnBatalla, EnTransito | Retornando | Adjunta)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextoCrear {
    pub mercado_activo: bool,
    pub ultima_creada: Option<Instante>,
    pub existentes: usize,
    pub cupo_caravanas: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContextoCarro {
    pub carpinteria_activa: bool,
    pub carros_en_uso: usize,
    pub cupo_carros: u32,
}

#[derive(Clone, Debug)]
pub struct Lanzamiento {
    pub destino: AsentamientoId,
    pub carga: Carga,
    pub escolta_nueva: Vec<Escuadra>,
    pub cupo_escolta: i64,
    pub salir_en: Option<Instante>,
    pub factor_capacidad: i64,
    pub ruta: Option<Vec<Punto>>,
    pub peajes: Vec<Peaje>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preparacion {
    pub estado: EstadoCaravana,
    pub sale_en: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CandidataEscolta {
    pub escuadra: Escuadra,
    pub es_del_heroe: bool,
    pub en_campamento: bool,
    pub en_guarnicion: bool,
    pub aniquilada: bool,
}

pub fn seleccionar_escolta(heroe_reside_en_origen: bool, candidatas: &[CandidataEscolta]) -> Result<Vec<Escuadra>, ErrorCaravana> {
    if !heroe_reside_en_origen || candidatas.is_empty() {
        return Err(ErrorCaravana::EscoltaInvalida);
    }
    let mut v: Vec<Escuadra> = Vec::new();
    for c in candidatas {
        if !c.es_del_heroe || !c.en_campamento || c.en_guarnicion || c.aniquilada || v.iter().any(|e| e.id == c.escuadra.id) {
            return Err(ErrorCaravana::EscoltaInvalida);
        }
        v.push(c.escuadra);
    }
    Ok(v)
}

pub fn liderazgo_comprometido(escuadras: &[Escuadra]) -> i64 {
    escuadras.iter().map(|e| e.liderazgo).sum()
}

pub fn puede_crear(r: &ReglasFlota, ultima_creada: Option<Instante>, ahora: Instante) -> bool {
    ultima_creada.is_none_or(|u| ahora - u >= r.cooldown_creacion)
}

impl Caravana {
    pub fn nueva(id: CaravanaId, origen: AsentamientoId, posicion: Punto) -> Self {
        Self {
            id,
            tipo: TipoCaravana::Comercial,
            origen,
            destino: None,
            contenido: Carga::new(),
            carros: Vec::new(),
            estado: EstadoCaravana::Disponible,
            posicion,
            ruta: Vec::new(),
            costes: Vec::new(),
            plan: None,
            peajes: Vec::new(),
            escalas: Vec::new(),
            origen_acuerdo: None,
            prepara_hasta: None,
            escolta: Vec::new(),
            escolta_mercenarios: Vec::new(),
            reservada_manual: false,
            anfitriona: None,
            antes_de_batalla: None,
            pausada_desde: None,
            de_campamento: false,
            encargo: None,
            nombre: String::new(),
            ultima_salida: 0,
            protegida_hasta: None,
        }
    }

    pub fn crear(r: &ReglasFlota, c: &ContextoCrear, ahora: Instante, id: CaravanaId, origen: AsentamientoId, posicion: Punto) -> Result<Self, ErrorCaravana> {
        if !c.mercado_activo {
            return Err(ErrorCaravana::SinMercado);
        }
        if !puede_crear(r, c.ultima_creada, ahora) {
            return Err(ErrorCaravana::EnCooldown);
        }
        if c.existentes >= c.cupo_caravanas as usize {
            return Err(ErrorCaravana::CupoDeCaravanas);
        }
        Ok(Self { estado: EstadoCaravana::EnTaller, ..Self::nueva(id, origen, posicion) })
    }

    pub fn carros_con_traccion(&self) -> impl Iterator<Item = (&Carro, Animal)> {
        self.carros.iter().filter_map(|c| c.animal.map(|a| (c, a)))
    }

    pub fn capacidad(&self, r: &ReglasFlota) -> Mil {
        match self.tipo {
            TipoCaravana::Militar => r.militar.capacidad,
            TipoCaravana::Construccion => r.construccion.capacidad,
            TipoCaravana::Contrabando => r.contrabando.capacidad,
            _ => self.carros_con_traccion().map(|(c, a)| por(r.carro(c.tipo).capacidad_base, r.animal(a).factor_carga)).sum(),
        }
    }

    pub fn capacidad_efectiva(&self, r: &ReglasFlota, factor_capacidad: i64) -> Mil {
        por(self.capacidad(r), factor_capacidad)
    }

    pub fn velocidad(&self, r: &ReglasFlota) -> Mil {
        match self.tipo {
            TipoCaravana::Militar => r.militar.velocidad,
            TipoCaravana::Construccion => r.construccion.velocidad,
            TipoCaravana::Contrabando => r.contrabando.velocidad,
            _ => self.carros_con_traccion().map(|(_, a)| r.animal(a).velocidad).min().unwrap_or(0),
        }
    }

    pub fn velocidad_efectiva(&self, r: &ReglasFlota, factor_velocidad: i64) -> Mil {
        if self.tipo == TipoCaravana::Comercial {
            por(self.velocidad(r), factor_velocidad)
        } else {
            self.velocidad(r)
        }
    }

    pub fn es_grande(&self, r: &ReglasFlota) -> bool {
        self.tipo == TipoCaravana::Comercial && self.carros_con_traccion().count() >= r.carros_caravana_grande
    }

    pub fn carga_total(&self) -> Mil {
        total(&self.contenido)
    }

    pub fn candidata_de_reparto(&self, r: &ReglasFlota, origen: AsentamientoId, factor_capacidad: i64) -> Option<Candidata> {
        let capacidad = self.capacidad_efectiva(r, factor_capacidad);
        (self.tipo == TipoCaravana::Comercial && self.estado == EstadoCaravana::Disponible && self.contenido.is_empty() && !self.reservada_manual && self.origen == origen && capacidad > 0)
            .then_some(Candidata { caravana: self.id, capacidad })
    }

    fn exigir_disponible_comercial(&self) -> Result<(), ErrorCaravana> {
        if self.tipo != TipoCaravana::Comercial {
            return Err(ErrorCaravana::NoEsComercial);
        }
        if self.estado != EstadoCaravana::Disponible {
            return Err(ErrorCaravana::NoDisponible);
        }
        Ok(())
    }

    fn exigir_en_taller(&self) -> Result<(), ErrorCaravana> {
        if self.tipo != TipoCaravana::Comercial {
            return Err(ErrorCaravana::NoEsComercial);
        }
        if self.estado != EstadoCaravana::EnTaller {
            return Err(ErrorCaravana::NoEnTaller);
        }
        Ok(())
    }

    pub fn quitar_carro(&mut self, indice: usize) -> Result<Carro, ErrorCaravana> {
        self.exigir_en_taller()?;
        if !self.contenido.is_empty() {
            return Err(ErrorCaravana::ConCarga);
        }
        if indice >= self.carros.len() {
            return Err(ErrorCaravana::CarroInexistente);
        }
        Ok(self.carros.remove(indice))
    }

    pub fn recibir_carro(&mut self, carro: Carro) -> Result<(), ErrorCaravana> {
        self.exigir_en_taller()?;
        self.carros.push(carro);
        Ok(())
    }

    pub fn exigir_descartable(&self) -> Result<(), ErrorCaravana> {
        self.exigir_en_taller()
    }

    pub fn terminar(&mut self) -> Result<(), ErrorCaravana> {
        self.exigir_en_taller()?;
        if self.carros_con_traccion().next().is_none() {
            return Err(ErrorCaravana::SinCarroConAnimal);
        }
        self.pasar(EstadoCaravana::Disponible)
    }

    pub fn llevar_al_taller(&mut self) -> Result<(), ErrorCaravana> {
        self.exigir_disponible_comercial()?;
        self.pasar(EstadoCaravana::EnTaller)
    }

    pub fn exigir_disponible_escoltable(&self) -> Result<(), ErrorCaravana> {
        if !matches!(self.tipo, TipoCaravana::Comercial | TipoCaravana::Acarreo) {
            return Err(ErrorCaravana::NoEsComercial);
        }
        let esperando_en_origen = self.estado == EstadoCaravana::Esperando && self.encargo.as_ref().is_some_and(|e| e.punta == Punta::Origen);
        let en_taller = self.estado == EstadoCaravana::EnTaller || (self.tipo == TipoCaravana::Acarreo && self.estado == EstadoCaravana::Disponible);
        if !en_taller && !esperando_en_origen {
            return Err(ErrorCaravana::NoDisponible);
        }
        Ok(())
    }

    pub fn agregar_carro(&mut self, r: &ReglasFlota, tipo: TipoCarro, c: &ContextoCarro, almacen: &mut Almacen) -> Result<(), ErrorCaravana> {
        self.exigir_en_taller()?;
        if c.carros_en_uso >= c.cupo_carros as usize {
            return Err(ErrorCaravana::CupoDeCarros);
        }
        let def = r.carro(tipo);
        if def.exige_carpinteria && !c.carpinteria_activa {
            return Err(ErrorCaravana::SinCarpinteria);
        }
        if !almacen.pagar(&def.costo) {
            return Err(ErrorCaravana::SinRecursos);
        }
        self.carros.push(Carro { tipo, animal: None });
        Ok(())
    }

    pub fn comprar_animal(&mut self, r: &ReglasFlota, indice: usize, animal: Animal, almacen: &mut Almacen) -> Result<(), ErrorCaravana> {
        self.exigir_en_taller()?;
        let carro = self.carros.get(indice).ok_or(ErrorCaravana::CarroInexistente)?;
        if carro.animal.is_some() {
            return Err(ErrorCaravana::CarroYaTieneAnimal);
        }
        if !almacen.pagar(&r.animal(animal).costo) {
            return Err(ErrorCaravana::SinRecursos);
        }
        self.carros[indice].animal = Some(animal);
        Ok(())
    }

    pub fn reservar(&mut self, reservada: bool) {
        self.reservada_manual = reservada;
    }

    pub fn asignar_escolta(&mut self, nuevas: Vec<Escuadra>, cupo: i64) -> Result<(), ErrorCaravana> {
        self.exigir_disponible_escoltable()?;
        if nuevas.is_empty() || nuevas.iter().enumerate().any(|(i, e)| nuevas[..i].iter().any(|x| x.id == e.id) || self.escolta.iter().any(|x| x.id == e.id)) {
            return Err(ErrorCaravana::EscoltaInvalida);
        }
        if liderazgo_comprometido(&self.escolta) + liderazgo_comprometido(&nuevas) > cupo {
            return Err(ErrorCaravana::CupoDeEscolta);
        }
        self.escolta.extend(nuevas);
        Ok(())
    }

    pub fn quitar_escolta(&mut self, heroe: HeroeId, ids: Option<&[EscuadraId]>) -> Result<Vec<Escuadra>, ErrorCaravana> {
        self.exigir_disponible_escoltable()?;
        if let Some(ids) = ids {
            if ids.iter().any(|i| !self.escolta.iter().any(|e| e.id == *i && e.heroe == heroe)) {
                return Err(ErrorCaravana::EscoltaInvalida);
            }
        }
        let (quitadas, quedan): (Vec<_>, Vec<_>) = std::mem::take(&mut self.escolta).into_iter().partition(|e| e.heroe == heroe && ids.is_none_or(|ids| ids.contains(&e.id)));
        self.escolta = quedan;
        Ok(quitadas)
    }

    pub fn preparar(&mut self, r: &ReglasFlota, p: Lanzamiento, almacen: &mut Almacen, ahora: Instante) -> Result<Preparacion, ErrorCaravana> {
        self.exigir_disponible_comercial()?;
        if !self.contenido.is_empty() {
            return Err(ErrorCaravana::ConCarga);
        }
        let capacidad = self.capacidad_efectiva(r, p.factor_capacidad);
        if capacidad <= 0 {
            return Err(ErrorCaravana::SinCapacidad);
        }
        let suma = total(&p.carga);
        if p.carga.values().any(|&n| n < 0) || suma <= 0 || suma > capacidad {
            return Err(ErrorCaravana::CargaInvalida);
        }
        if p.carga.iter().any(|(&rec, &n)| almacen.cantidad(rec) < n) {
            return Err(ErrorCaravana::SinStock);
        }
        let ya = liderazgo_comprometido(&self.escolta);
        if ya + liderazgo_comprometido(&p.escolta_nueva) > p.cupo_escolta {
            return Err(ErrorCaravana::CupoDeEscolta);
        }
        if p.escolta_nueva.iter().enumerate().any(|(i, e)| p.escolta_nueva[..i].iter().any(|x| x.id == e.id) || self.escolta.iter().any(|x| x.id == e.id)) {
            return Err(ErrorCaravana::EscoltaInvalida);
        }
        let Some(ruta) = p.ruta else { return Err(ErrorCaravana::SinRuta) };
        if let Some(s) = p.salir_en {
            if s <= ahora || s > ahora + r.max_programacion {
                return Err(ErrorCaravana::SalidaInvalida);
            }
        }
        let prep = (r.k_preparacion_por_carro * (self.carros.len() as i64 - 1).max(0)).max(r.preparacion_minima);
        let sale_en = (ahora + prep).max(p.salir_en.unwrap_or(0));
        let estado = if sale_en > ahora { EstadoCaravana::Preparando } else { EstadoCaravana::EnTransito };
        for (&rec, &n) in &p.carga {
            let n = almacen.quitar(rec, n);
            if n > 0 {
                self.contenido.insert(rec, n);
            }
        }
        self.destino = Some(p.destino);
        self.origen_acuerdo = None;
        self.posicion = ruta.first().copied().unwrap_or(self.posicion);
        self.ruta = ruta;
        self.peajes = p.peajes;
        self.plan = None;
        self.prepara_hasta = (estado == EstadoCaravana::Preparando).then_some(sale_en);
        self.escolta.extend(p.escolta_nueva);
        self.estado = estado;
        Ok(Preparacion { estado, sale_en })
    }

    pub fn cancelar(&mut self, almacen: &mut Almacen) -> Result<Vec<Escuadra>, ErrorCaravana> {
        if self.estado != EstadoCaravana::Preparando {
            return Err(ErrorCaravana::NoPreparando);
        }
        self.contenido.retain(|&rec, n| {
            *n -= almacen.agregar(rec, *n);
            *n > 0
        });
        self.limpiar_viaje();
        self.estado = EstadoCaravana::Disponible;
        Ok(std::mem::take(&mut self.escolta))
    }

    pub fn dar_encargo(&mut self, e: Encargo) -> Result<(), ErrorCaravana> {
        self.exigir_disponible_comercial()?;
        if self.carros_con_traccion().next().is_none() {
            return Err(ErrorCaravana::SinCapacidad);
        }
        self.pasar(EstadoCaravana::Esperando)?;
        self.encargo = Some(e);
        Ok(())
    }

    pub fn salir_de_parada(&mut self, hacia: (Punta, u8), ruta: Vec<Punto>, costes: Vec<i64>, peajes: Vec<Peaje>, plan: Plan) -> Result<(), ErrorCaravana> {
        if self.estado != EstadoCaravana::Esperando || self.encargo.is_none() {
            return Err(ErrorCaravana::EstadoInvalido);
        }
        let (punta, tramo) = hacia;
        self.pasar(if punta == Punta::Origen { EstadoCaravana::Retornando } else { EstadoCaravana::EnTransito })?;
        let e = self.encargo.as_mut().expect("comprobado arriba");
        let de_donde = e.plaza_fuera();
        (e.punta, e.tramo) = (punta, if punta == Punta::Origen { 0 } else { tramo });
        e.fase = Fase::Descarga;
        (e.fin_paso, e.inicio_paso) = (None, None);
        self.destino = Some(if punta == Punta::Origen { de_donde } else { e.plaza_fuera() });
        self.posicion = ruta.first().copied().unwrap_or(self.posicion);
        self.ruta = ruta;
        self.costes = costes;
        self.peajes = peajes;
        self.plan = Some(plan);
        Ok(())
    }

    pub fn terminar_encargo(&mut self) -> Result<(Carga, Vec<Escuadra>), ErrorCaravana> {
        if self.estado != EstadoCaravana::Esperando || !self.encargo.as_ref().is_some_and(|e| e.punta == Punta::Origen) {
            return Err(ErrorCaravana::EstadoInvalido);
        }
        self.pasar(EstadoCaravana::Disponible)?;
        self.encargo = None;
        self.limpiar_viaje();
        Ok((std::mem::take(&mut self.contenido), std::mem::take(&mut self.escolta)))
    }

    fn limpiar_viaje(&mut self) {
        self.destino = None;
        self.origen_acuerdo = None;
        self.prepara_hasta = None;
        self.ruta.clear();
        self.costes.clear();
        self.peajes.clear();
        self.escalas.clear();
        self.plan = None;
        self.anfitriona = None;
    }

    pub(crate) fn pasar(&mut self, a: EstadoCaravana) -> Result<(), ErrorCaravana> {
        if !transicion_valida(self.estado, a) {
            return Err(ErrorCaravana::EstadoInvalido);
        }
        self.estado = a;
        Ok(())
    }

    pub fn salir(&mut self, ahora: Instante, plan: Plan) -> Result<(), ErrorCaravana> {
        if self.estado != EstadoCaravana::Preparando {
            return Err(ErrorCaravana::NoPreparando);
        }
        if self.prepara_hasta.is_none_or(|t| ahora < t) {
            return Err(ErrorCaravana::NoHaLlegado);
        }
        self.pasar(EstadoCaravana::EnTransito)?;
        self.prepara_hasta = None;
        self.plan = Some(plan);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn salir_por_reparto(&mut self, destino: AsentamientoId, carga: Carga, acuerdo: AcuerdoId, lado: Lado, ruta: Vec<Punto>, peajes: Vec<Peaje>, plan: Plan) -> Result<(), ErrorCaravana> {
        self.exigir_disponible_comercial()?;
        if !self.contenido.is_empty() {
            return Err(ErrorCaravana::ConCarga);
        }
        self.pasar(EstadoCaravana::EnTransito)?;
        self.destino = Some(destino);
        self.contenido = carga;
        self.origen_acuerdo = Some((acuerdo, lado));
        self.posicion = ruta.first().copied().unwrap_or(self.posicion);
        self.ruta = ruta;
        self.peajes = peajes;
        self.plan = Some(plan);
        Ok(())
    }

    pub fn poner_plan(&mut self, plan: Plan) -> Result<(), ErrorCaravana> {
        if !matches!(self.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) {
            return Err(ErrorCaravana::EstadoInvalido);
        }
        self.plan = Some(plan);
        Ok(())
    }

    pub fn posicion_en(&self, t: Instante) -> Punto {
        self.plan.as_ref().and_then(|p| p.posicion_en(t)).unwrap_or(self.posicion)
    }

    pub fn llegada_en(&self) -> Option<Instante> {
        matches!(self.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando).then(|| self.plan.as_ref().and_then(Plan::fin)).flatten()
    }

    fn cruza_peajes(&self) -> bool {
        self.estado == EstadoCaravana::EnTransito || (self.estado == EstadoCaravana::Retornando && self.encargo.is_some())
    }

    pub fn proximo_peaje(&self) -> Option<Instante> {
        if !self.cruza_peajes() {
            return None;
        }
        let plan = self.plan.as_ref()?;
        self.peajes.first().and_then(|p| instante_de_progreso(plan, p.progreso))
    }

    pub fn en_escala(&self, t: Instante) -> Option<&Escala> {
        self.escalas.iter().find(|e| e.entra <= t && t < e.sale)
    }

    pub fn proxima_escala(&self, t: Instante) -> Option<&Escala> {
        self.escalas.iter().find(|e| e.entra > t)
    }

    pub fn cobrar_peaje_de(&mut self, ciudad: AsentamientoId, tasa: i64, precios: &TablaPrecios, oro: &mut Mil) -> Option<CobroPeaje> {
        if !self.cruza_peajes() {
            return None;
        }
        let i = self.peajes.iter().position(|p| p.ciudad == ciudad)?;
        self.peajes.remove(i);
        let cobro = self.cobrar_uno(ciudad, tasa, precios, oro);
        self.contenido.retain(|_, n| *n > 0);
        cobro
    }

    fn cobrar_uno(&mut self, ciudad: AsentamientoId, tasa: i64, precios: &TablaPrecios, oro: &mut Mil) -> Option<CobroPeaje> {
        let debido = entero_arriba(por(precios.valor(&self.contenido), tasa));
        let pagado = entero(debido.min(*oro).max(0));
        *oro -= pagado;
        let tasa_especie = if debido > 0 { (tasa as i128 * (debido - pagado) as i128 / debido as i128) as i64 } else { tasa };
        let cobrado = cobrar_en_especie(&mut self.contenido, tasa_especie);
        (pagado > 0 || !cobrado.is_empty()).then_some(CobroPeaje { ciudad, oro: pagado, cobrado })
    }

    pub fn cobrar_peajes(&mut self, ahora: Instante, tasa: i64, precios: &TablaPrecios, oro: &mut Mil) -> Vec<CobroPeaje> {
        if !self.cruza_peajes() {
            return Vec::new();
        }
        let Some(plan) = &self.plan else { return Vec::new() };
        let avance = progreso_en(plan, ahora);
        let (alcanzados, pendientes): (Vec<Peaje>, Vec<Peaje>) = self.peajes.iter().partition(|p| p.progreso <= avance);
        self.peajes = pendientes;
        let mut cobros = Vec::new();
        for pj in alcanzados {
            cobros.extend(self.cobrar_uno(pj.ciudad, tasa, precios, oro));
        }
        self.contenido.retain(|_, n| *n > 0);
        cobros
    }

    pub fn llegar(&mut self, ahora: Instante) -> Result<Llegada, ErrorCaravana> {
        if !matches!(self.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando) {
            return Err(ErrorCaravana::EstadoInvalido);
        }
        let plan = self.plan.as_ref().ok_or(ErrorCaravana::SinPlan)?;
        let fin = plan.fin().ok_or(ErrorCaravana::SinPlan)?;
        if ahora < fin {
            return Err(ErrorCaravana::NoHaLlegado);
        }
        let aqui = plan.vertices.last().map(|v| v.p).unwrap_or(self.posicion);
        if let Some(punta) = self.encargo.as_ref().map(|e| e.punta) {
            self.pasar(EstadoCaravana::Esperando)?;
            let e = self.encargo.as_mut().expect("comprobado arriba");
            if punta == Punta::Origen {
                e.vueltas += 1;
            }
            self.posicion = aqui;
            self.ruta.clear();
            self.costes.clear();
            self.peajes.clear();
            self.escalas.clear();
            self.plan = None;
            return Ok(Llegada::Parada { punta });
        }
        if self.estado == EstadoCaravana::Retornando {
            let contenido = std::mem::take(&mut self.contenido);
            let escolta = std::mem::take(&mut self.escolta);
            self.pasar(EstadoCaravana::Disponible)?;
            self.limpiar_viaje();
            self.posicion = aqui;
            return Ok(Llegada::Casa { contenido, escolta });
        }
        if !matches!(self.tipo, TipoCaravana::Comercial | TipoCaravana::Acarreo) {
            return Ok(Llegada::Perdida { contenido: std::mem::take(&mut self.contenido), escolta: std::mem::take(&mut self.escolta) });
        }
        let destino = self.destino.ok_or(ErrorCaravana::SinPlan)?;
        let vuelta = invertir_plan(plan, ahora, plan.generacion + 1);
        let contenido = std::mem::take(&mut self.contenido);
        let origen_acuerdo = self.origen_acuerdo.take();
        self.pasar(EstadoCaravana::Retornando)?;
        self.posicion = aqui;
        self.plan = Some(vuelta);
        self.ruta = invertir_ruta(&self.ruta);
        self.costes.reverse();
        self.peajes.clear();
        self.escalas.clear();
        Ok(if self.tipo == TipoCaravana::Acarreo { Llegada::Acarreo { destino, contenido } } else { Llegada::Entrega { destino, contenido, origen_acuerdo } })
    }

    pub fn desaparece(&self, origen_existe: bool, destino_existe: bool) -> bool {
        self.destino.is_some() && (!origen_existe || (!destino_existe && self.estado != EstadoCaravana::Retornando))
    }

    pub fn regresar_a_origen(&mut self, ruina: AsentamientoId, plan: Plan) -> Result<(), ErrorCaravana> {
        self.pasar(EstadoCaravana::Retornando)?;
        if let Some(e) = self.encargo.as_mut() {
            (e.punta, e.tramo, e.cancelado) = (Punta::Origen, 0, true);
        }
        self.destino = Some(ruina);
        self.origen_acuerdo = None;
        self.peajes.clear();
        self.escalas.clear();
        self.prepara_hasta = None;
        self.plan = Some(plan);
        Ok(())
    }

    pub fn adjuntar(&mut self) -> Result<(), ErrorCaravana> {
        self.pasar(EstadoCaravana::Adjunta)?;
        self.anfitriona = None;
        Ok(())
    }

    pub fn volver_a_la_flota(&mut self, posicion_origen: Punto) -> Result<(), ErrorCaravana> {
        self.pasar(EstadoCaravana::Disponible)?;
        self.limpiar_viaje();
        self.posicion = posicion_origen;
        Ok(())
    }

    pub fn aparcar(&mut self, anfitriona: AsentamientoId, posicion: Punto) -> Result<(), ErrorCaravana> {
        self.pasar(EstadoCaravana::Aparcada)?;
        self.anfitriona = Some(anfitriona);
        self.posicion = posicion;
        Ok(())
    }

    pub fn volver_por_su_cuenta(&mut self, plan: Plan) -> Result<(), ErrorCaravana> {
        self.pasar(EstadoCaravana::Retornando)?;
        self.plan = Some(plan);
        Ok(())
    }

    pub fn cargar_aparcada(&mut self, r: &ReglasFlota, factor_capacidad: i64, almacen: &mut Almacen, recurso: Recurso, pedido: Mil) -> Result<Mil, ErrorCaravana> {
        if self.estado != EstadoCaravana::Aparcada {
            return Err(ErrorCaravana::NoAparcada);
        }
        let n = entero(pedido.min(self.capacidad_efectiva(r, factor_capacidad) - self.carga_total()).min(almacen.cantidad(recurso)));
        if n <= 0 {
            return Err(ErrorCaravana::NadaQueMover);
        }
        almacen.quitar(recurso, n);
        *self.contenido.entry(recurso).or_insert(0) += n;
        Ok(n)
    }

    pub fn descargar_aparcada(&mut self, almacen: &mut Almacen, recurso: Recurso, pedido: Mil) -> Result<Mil, ErrorCaravana> {
        if self.estado != EstadoCaravana::Aparcada {
            return Err(ErrorCaravana::NoAparcada);
        }
        self.descargar_en(almacen, recurso, pedido)
    }

    pub fn en_casa(&self) -> bool {
        match self.estado {
            EstadoCaravana::Disponible => true,
            EstadoCaravana::Esperando => self.encargo.as_ref().is_some_and(|e| e.punta == Punta::Origen),
            _ => false,
        }
    }

    pub fn descargar_en_casa(&mut self, almacen: &mut Almacen, recurso: Recurso, pedido: Mil) -> Result<Mil, ErrorCaravana> {
        if !self.en_casa() {
            return Err(ErrorCaravana::NoAparcada);
        }
        self.descargar_en(almacen, recurso, pedido)
    }

    fn descargar_en(&mut self, almacen: &mut Almacen, recurso: Recurso, pedido: Mil) -> Result<Mil, ErrorCaravana> {
        let lleva = self.contenido.get(&recurso).copied().unwrap_or(0);
        let n = entero(pedido.min(lleva).min(almacen.espacio(recurso)));
        if n <= 0 {
            return Err(ErrorCaravana::NadaQueMover);
        }
        almacen.agregar(recurso, n);
        if n == lleva {
            self.contenido.remove(&recurso);
        } else {
            self.contenido.insert(recurso, lleva - n);
        }
        Ok(n)
    }

    pub fn puede_volver_al_instante(&self) -> bool {
        self.contenido.is_empty() && self.escolta.is_empty() && self.escolta_mercenarios.is_empty()
    }

    pub fn enviar_al_origen(&mut self, posicion_origen: Punto, plan: Option<Plan>) -> Result<(), ErrorCaravana> {
        if self.estado != EstadoCaravana::Aparcada {
            return Err(ErrorCaravana::NoAparcada);
        }
        if self.puede_volver_al_instante() {
            self.pasar(EstadoCaravana::Disponible)?;
            self.limpiar_viaje();
            self.posicion = posicion_origen;
            return Ok(());
        }
        let plan = plan.ok_or(ErrorCaravana::SinRuta)?;
        self.pasar(EstadoCaravana::Retornando)?;
        self.destino = self.anfitriona.take();
        self.peajes.clear();
        self.escalas.clear();
        self.plan = Some(plan);
        Ok(())
    }

    pub fn entrar_en_batalla(&mut self) -> Result<(), ErrorCaravana> {
        let antes = self.estado;
        self.pasar(EstadoCaravana::EnBatalla)?;
        self.antes_de_batalla = Some(antes);
        Ok(())
    }

    pub fn salir_de_batalla(&mut self) -> Result<(), ErrorCaravana> {
        let antes = self.antes_de_batalla.ok_or(ErrorCaravana::EstadoInvalido)?;
        self.pasar(antes)?;
        self.antes_de_batalla = None;
        Ok(())
    }

    pub fn aplicar_perdida_de_carros(&mut self, r: &ReglasFlota, perdidos: &[usize]) -> Result<PerdidaCarros, ErrorCaravana> {
        if perdidos.iter().enumerate().any(|(i, &p)| p >= self.carros.len() || perdidos[..i].contains(&p)) {
            return Err(ErrorCaravana::CarroInexistente);
        }
        let capacidad_de = |c: &Carro| c.animal.map_or(0, |a| por(r.carro(c.tipo).capacidad_base, r.animal(a).factor_carga));
        let cap_total: Mil = self.carros.iter().map(capacidad_de).sum();
        let cap_perdida: Mil = perdidos.iter().map(|&i| capacidad_de(&self.carros[i])).sum();
        let mut perdido = Carga::new();
        let mut indices: Vec<usize> = perdidos.to_vec();
        indices.sort_unstable_by(|a, b| b.cmp(a));
        for i in indices {
            self.carros.remove(i);
        }
        let destruida = self.carros.is_empty() || (self.tipo == TipoCaravana::Comercial && self.carros_con_traccion().next().is_none());
        if destruida {
            perdido = std::mem::take(&mut self.contenido);
        } else if cap_total > 0 {
            for (&rec, n) in self.contenido.iter_mut() {
                let l = porcion(*n, cap_perdida, cap_total);
                if l > 0 {
                    perdido.insert(rec, l);
                    *n -= l;
                }
            }
            self.contenido.retain(|_, n| *n > 0);
        }
        Ok(PerdidaCarros { carros_perdidos: perdidos.len(), carga_perdida: perdido, destruida })
    }

    pub fn carga_por_carro(&self, r: &ReglasFlota) -> Vec<Carga> {
        let capacidad_de = |c: &Carro| c.animal.map_or(0, |a| por(r.carro(c.tipo).capacidad_base, r.animal(a).factor_carga));
        let cap_total: Mil = self.carros.iter().map(capacidad_de).sum();
        self.carros
            .iter()
            .map(|c| {
                let cap = capacidad_de(c);
                self.contenido.iter().filter(|_| cap_total > 0).map(|(&rec, &n)| (rec, porcion(n, cap, cap_total))).filter(|&(_, l)| l > 0).collect()
            })
            .collect()
    }

    pub fn perder_fraccion_de_carga(&mut self, fraccion: i64) -> Carga {
        let mut perdido = Carga::new();
        for (&rec, n) in self.contenido.iter_mut() {
            let l = porcion(*n, fraccion.clamp(0, UNO), UNO);
            if l > 0 {
                perdido.insert(rec, l);
                *n -= l;
            }
        }
        self.contenido.retain(|_, n| *n > 0);
        perdido
    }

    pub fn liberar_escolta(&mut self) -> Vec<Escuadra> {
        std::mem::take(&mut self.escolta)
    }
}

pub fn carros_en_uso(caravanas: &[Caravana], origen: AsentamientoId) -> usize {
    caravanas.iter().filter(|c| c.tipo == TipoCaravana::Comercial && c.origen == origen && !c.de_campamento).map(|c| c.carros.len()).sum()
}

pub fn caravanas_comerciales_de(caravanas: &[Caravana], origen: AsentamientoId) -> usize {
    caravanas.iter().filter(|c| c.tipo == TipoCaravana::Comercial && c.origen == origen).count()
}

pub fn mover_carro(de: &mut Caravana, a: &mut Caravana, indice: usize) -> Result<(), ErrorCaravana> {
    de.exigir_en_taller()?;
    a.exigir_en_taller()?;
    if de.id == a.id || de.origen != a.origen {
        return Err(ErrorCaravana::OrigenDistinto);
    }
    if indice >= de.carros.len() {
        return Err(ErrorCaravana::CarroInexistente);
    }
    a.carros.push(de.carros.remove(indice));
    Ok(())
}

pub fn candidatas_de_reparto(caravanas: &[Caravana], r: &ReglasFlota, origen: AsentamientoId, factor_capacidad: i64) -> Vec<Candidata> {
    caravanas.iter().filter_map(|c| c.candidata_de_reparto(r, origen, factor_capacidad)).collect()
}

fn porcion(n: Mil, num: i64, den: i64) -> Mil {
    entero((n as i128 * num as i128 / den as i128) as Mil)
}

fn cobrar_en_especie(contenido: &mut Carga, tasa: i64) -> Carga {
    let mut cobrado = Carga::new();
    for (&rec, n) in contenido.iter_mut() {
        let c = porcion(*n, tasa, UNO);
        if c > 0 {
            cobrado.insert(rec, c);
            *n -= c;
        }
    }
    if cobrado.is_empty() && tasa > 0 && contenido.values().sum::<Mil>() >= 2 * base::UNIDAD {
        let mayor = contenido.iter().filter(|(_, &n)| n >= base::UNIDAD).max_by_key(|(&r, &n)| (n, std::cmp::Reverse(r))).map(|(&r, _)| r);
        if let Some(rec) = mayor {
            *contenido.get_mut(&rec).expect("está") -= base::UNIDAD;
            cobrado.insert(rec, base::UNIDAD);
        }
    }
    cobrado
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;
    use crate::encargo::{Modo, Parada};
    use crate::viaje::{peajes_de_paradas, plan_uniforme};
    use EstadoCaravana::*;

    const MIN: i64 = 60_000;

    fn r() -> ReglasFlota {
        Reglas::cargar().flota
    }

    fn precios() -> TablaPrecios {
        let reglas = Reglas::cargar();
        let mut a = Almacen::nuevo(10_000_000);
        for rec in reglas.precio.cotizados() {
            a.poner(rec, 500_000);
        }
        TablaPrecios::de(&reglas.precio, [&a])
    }

    fn almacen(items: &[(Recurso, Mil)]) -> Almacen {
        let mut a = Almacen::nuevo(10_000_000);
        for &(rec, n) in items {
            a.poner(rec, n);
        }
        a
    }

    fn con(carros: &[(TipoCarro, Option<Animal>)]) -> Caravana {
        let mut c = Caravana::nueva(1, 10, Punto::new(0, 0));
        c.carros = carros.iter().map(|&(tipo, animal)| Carro { tipo, animal }).collect();
        c
    }

    fn en_taller(carros: &[(TipoCarro, Option<Animal>)]) -> Caravana {
        Caravana { estado: EnTaller, ..con(carros) }
    }

    fn buey() -> Caravana {
        con(&[(TipoCarro::Basico, Some(Animal::Buey))])
    }

    fn ruta() -> Vec<Punto> {
        vec![Punto::new(0, 0), Punto::new(60_000, 0), Punto::new(60_000, 80_000)]
    }

    fn lanz(destino: u32, carga: &[(Recurso, Mil)]) -> Lanzamiento {
        Lanzamiento {
            destino,
            carga: carga.iter().copied().collect(),
            escolta_nueva: vec![],
            cupo_escolta: 100,
            salir_en: None,
            factor_capacidad: UNO,
            ruta: Some(ruta()),
            peajes: vec![],
        }
    }

    #[test]
    fn capacidad_y_velocidad_de_un_carro_basico_con_buey() {
        let r = r();
        let c = buey();
        assert_eq!(c.capacidad(&r), 500_000);
        assert_eq!(c.velocidad(&r), 24_000);
        assert_eq!(c.capacidad_efectiva(&r, 1_500_000), 750_000, "Carga Ampliada ×1,5");
        assert_eq!(c.velocidad_efectiva(&r, 1_500_000), 36_000, "Rutas Rápidas ×1,5");
    }

    #[test]
    fn la_capacidad_suma_por_carro_y_la_velocidad_es_la_del_animal_mas_lento() {
        let r = r();
        let c = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, Some(Animal::Caballo)), (TipoCarro::Basico, Some(Animal::Camello))]);
        assert_eq!(c.capacidad(&r), 500_000 + 400_000 + 375_000);
        assert_eq!(c.velocidad(&r), 24_000, "el buey frena al caballo (36) y al camello (28,5)");
        let rapida = con(&[(TipoCarro::Basico, Some(Animal::Caballo))]);
        assert_eq!((rapida.capacidad(&r), rapida.velocidad(&r)), (250_000, 36_000));
        let camello = con(&[(TipoCarro::Basico, Some(Animal::Camello))]);
        assert_eq!(camello.velocidad(&r), 28_500);
    }

    #[test]
    fn los_carros_sin_animal_no_cuentan() {
        let r = r();
        let c = con(&[(TipoCarro::Basico, None), (TipoCarro::Reforzado, None)]);
        assert_eq!((c.capacidad(&r), c.velocidad(&r)), (0, 0));
        let c = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, None)]);
        assert_eq!((c.capacidad(&r), c.velocidad(&r)), (500_000, 24_000), "el carro sin tracción no suma ni frena");
        assert_eq!(Caravana::nueva(1, 1, Punto::default()).capacidad(&r), 0, "el casco vacío no carga nada");
    }

    #[test]
    fn es_grande_con_tres_carros_con_animal() {
        let r = r();
        let tres = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 3]);
        assert!(tres.es_grande(&r));
        let dos_y_uno_sin = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Basico, None)]);
        assert!(!dos_y_uno_sin.es_grande(&r), "el que no tiene tracción no cuenta");
    }

    #[test]
    fn crear_exige_mercado_cooldown_y_cupo_en_ese_orden() {
        let r = r();
        let base = ContextoCrear { mercado_activo: true, ultima_creada: None, existentes: 0, cupo_caravanas: 2 };
        let crear = |c: ContextoCrear, t| Caravana::crear(&r, &c, t, 5, 10, Punto::new(1, 2));
        let mut sin = base;
        sin.mercado_activo = false;
        sin.ultima_creada = Some(0);
        sin.existentes = 9;
        assert_eq!(crear(sin, 1).unwrap_err(), ErrorCaravana::SinMercado);
        let mut cd = base;
        cd.ultima_creada = Some(100);
        cd.existentes = 9;
        assert_eq!(crear(cd, 100 + 10 * MIN - 1).unwrap_err(), ErrorCaravana::EnCooldown);
        let mut lleno = base;
        lleno.existentes = 2;
        assert_eq!(crear(lleno, 0).unwrap_err(), ErrorCaravana::CupoDeCaravanas);
        let c = crear(cd, 100 + 10 * MIN).unwrap_err();
        assert_eq!(c, ErrorCaravana::CupoDeCaravanas, "pasado el cooldown ya solo manda el cupo");
        let ok = crear(base, 0).unwrap();
        assert_eq!((ok.estado, ok.carros.len(), ok.posicion, ok.reservada_manual), (EnTaller, 0, Punto::new(1, 2), false));
        assert!(ok.contenido.is_empty(), "casco vacío y gratis");
    }

    #[test]
    fn el_cooldown_es_de_diez_minutos_y_sin_marca_previa_se_puede() {
        let r = r();
        assert!(puede_crear(&r, None, 0));
        assert!(!puede_crear(&r, Some(0), 10 * MIN - 1));
        assert!(puede_crear(&r, Some(0), 10 * MIN));
    }

    #[test]
    fn agregar_carro_valida_en_orden_y_cobra() {
        let r = r();
        let mut c = Caravana { estado: EnTaller, ..Caravana::nueva(1, 10, Punto::default()) };
        let ctx = ContextoCarro { carpinteria_activa: false, carros_en_uso: 0, cupo_carros: 3 };
        let mut alm = almacen(&[(Recurso::Madera, 100_000)]);
        c.agregar_carro(&r, TipoCarro::Basico, &ctx, &mut alm).unwrap();
        assert_eq!((c.carros.len(), alm.cantidad(Recurso::Madera)), (1, 80_000), "20 de madera");
        assert_eq!(c.carros[0].animal, None, "nace sin animal");
        assert_eq!(c.agregar_carro(&r, TipoCarro::Reforzado, &ctx, &mut alm), Err(ErrorCaravana::SinCarpinteria));
        let con_carp = ContextoCarro { carpinteria_activa: true, ..ctx };
        c.agregar_carro(&r, TipoCarro::Reforzado, &con_carp, &mut alm).unwrap();
        assert_eq!(alm.cantidad(Recurso::Madera), 40_000);
        let lleno = ContextoCarro { carros_en_uso: 3, ..con_carp };
        assert_eq!(c.agregar_carro(&r, TipoCarro::Basico, &lleno, &mut alm), Err(ErrorCaravana::CupoDeCarros));
        let mut pobre = almacen(&[(Recurso::Madera, 19_000)]);
        assert_eq!(c.agregar_carro(&r, TipoCarro::Basico, &ctx, &mut pobre), Err(ErrorCaravana::SinRecursos));
        assert_eq!(pobre.cantidad(Recurso::Madera), 19_000, "no cobra si falla");
        c.estado = Disponible;
        assert_eq!(c.agregar_carro(&r, TipoCarro::Basico, &ctx, &mut alm), Err(ErrorCaravana::NoEnTaller), "disponible: antes al taller");
        let mut militar = Caravana::nueva(2, 10, Punto::default());
        militar.tipo = TipoCaravana::Militar;
        assert_eq!(militar.agregar_carro(&r, TipoCarro::Basico, &ctx, &mut alm), Err(ErrorCaravana::NoEsComercial));
    }

    #[test]
    fn comprar_animal_paga_en_oro_y_solo_a_un_carro_libre() {
        let r = r();
        let mut c = en_taller(&[(TipoCarro::Basico, None)]);
        let mut alm = almacen(&[(Recurso::Oro, 100_000)]);
        assert_eq!(c.comprar_animal(&r, 5, Animal::Buey, &mut alm), Err(ErrorCaravana::CarroInexistente));
        c.comprar_animal(&r, 0, Animal::Caballo, &mut alm).unwrap();
        assert_eq!((c.carros[0].animal, alm.cantidad(Recurso::Oro)), (Some(Animal::Caballo), 40_000), "60 de oro");
        assert_eq!(c.comprar_animal(&r, 0, Animal::Buey, &mut alm), Err(ErrorCaravana::CarroYaTieneAnimal));
        let mut c2 = en_taller(&[(TipoCarro::Basico, None)]);
        assert_eq!(c2.comprar_animal(&r, 0, Animal::Caballo, &mut alm), Err(ErrorCaravana::SinRecursos), "quedan 40 y el caballo cuesta 60");
        c2.comprar_animal(&r, 0, Animal::Buey, &mut alm).unwrap();
        assert_eq!(alm.cantidad(Recurso::Oro), 28_000);
    }

    #[test]
    fn mover_carros_entre_caravanas_del_mismo_origen_en_taller() {
        let mut a = en_taller(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, None)]);
        let mut b = Caravana { id: 2, estado: EnTaller, ..Caravana::nueva(2, 10, Punto::default()) };
        mover_carro(&mut a, &mut b, 0).unwrap();
        assert_eq!((a.carros.len(), b.carros.len()), (1, 1));
        assert_eq!(b.carros[0].animal, Some(Animal::Buey), "el carro se lleva su animal");
        assert_eq!(mover_carro(&mut a, &mut b, 7), Err(ErrorCaravana::CarroInexistente));
        let mut otro = Caravana { id: 3, estado: EnTaller, ..Caravana::nueva(3, 99, Punto::default()) };
        assert_eq!(mover_carro(&mut a, &mut otro, 0), Err(ErrorCaravana::OrigenDistinto));
        b.estado = Disponible;
        assert_eq!(mover_carro(&mut a, &mut b, 0), Err(ErrorCaravana::NoEnTaller));
        let mut gemela = a.clone();
        assert_eq!(mover_carro(&mut a, &mut gemela, 0), Err(ErrorCaravana::OrigenDistinto), "distintas: mismo id no vale");
    }

    #[test]
    fn quitar_y_recibir_carros_exigen_taller_y_quitar_ademas_sin_carga() {
        let mut c = en_taller(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, None)]);
        assert_eq!(c.quitar_carro(7), Err(ErrorCaravana::CarroInexistente));
        c.contenido.insert(Recurso::Madera, 1_000);
        assert_eq!(c.quitar_carro(0), Err(ErrorCaravana::ConCarga));
        c.contenido.clear();
        assert_eq!(c.quitar_carro(0), Ok(Carro { tipo: TipoCarro::Basico, animal: Some(Animal::Buey) }), "con su animal");
        assert_eq!(c.quitar_carro(0).map(|k| k.tipo), Ok(TipoCarro::Reforzado));
        assert!(c.carros.is_empty(), "puede quedarse sin carros");
        let libre = Carro { tipo: TipoCarro::Basico, animal: None };
        c.recibir_carro(libre).unwrap();
        assert_eq!(c.carros, vec![libre]);
        c.estado = Disponible;
        assert_eq!((c.quitar_carro(0), c.recibir_carro(libre)), (Err(ErrorCaravana::NoEnTaller), Err(ErrorCaravana::NoEnTaller)));
    }

    #[test]
    fn solo_se_descarta_la_comercial_en_taller_con_lo_que_tenga() {
        let mut c = en_taller(&[]);
        assert_eq!(c.exigir_descartable(), Ok(()));
        c.estado = Disponible;
        assert_eq!(c.exigir_descartable(), Err(ErrorCaravana::NoEnTaller));
    }

    #[test]
    fn terminar_pide_un_carro_con_animal_y_al_taller_solo_va_la_disponible() {
        let mut c = en_taller(&[]);
        assert_eq!(c.terminar(), Err(ErrorCaravana::SinCarroConAnimal));
        c.carros.push(Carro { tipo: TipoCarro::Basico, animal: None });
        assert_eq!(c.terminar(), Err(ErrorCaravana::SinCarroConAnimal), "el carro sin animal no cuenta");
        c.carros[0].animal = Some(Animal::Buey);
        assert_eq!((c.terminar(), c.estado), (Ok(()), Disponible));
        assert_eq!(c.terminar(), Err(ErrorCaravana::NoEnTaller));
        assert_eq!((c.llevar_al_taller(), c.estado), (Ok(()), EnTaller));
        assert_eq!(c.llevar_al_taller(), Err(ErrorCaravana::NoDisponible));
        c.estado = Preparando;
        assert_eq!(c.llevar_al_taller(), Err(ErrorCaravana::NoDisponible));
    }

    #[test]
    fn los_cupos_cuentan_flota_y_carros_de_las_comerciales_de_ese_origen() {
        let mut v = vec![buey(), con(&[(TipoCarro::Basico, None), (TipoCarro::Basico, None)]), Caravana::nueva(3, 10, Punto::default()), Caravana::nueva(4, 77, Punto::default())];
        v[2].estado = EnTransito;
        v[3].carros = vec![Carro { tipo: TipoCarro::Basico, animal: None }];
        let mut campamento = buey();
        campamento.id = 9;
        campamento.de_campamento = true;
        v.push(campamento);
        let mut fundacion = buey();
        fundacion.id = 10;
        fundacion.tipo = TipoCaravana::Construccion;
        v.push(fundacion);
        assert_eq!(caravanas_comerciales_de(&v, 10), 4, "en cualquier estado, también la nacida en un campamento");
        assert_eq!(carros_en_uso(&v, 10), 3, "sin las nacidas en un campamento ni las no comerciales");
    }

    #[test]
    fn el_reparto_no_ve_las_reservadas_ni_las_sin_animal_ni_las_de_otro_origen() {
        let r = r();
        let mut a = buey();
        let sin_animal = Caravana { id: 2, ..con(&[(TipoCarro::Basico, None)]) };
        let mut reservada = Caravana { id: 3, ..buey() };
        reservada.reservar(true);
        let mut ocupada = Caravana { id: 4, ..buey() };
        ocupada.estado = EnTransito;
        let ajena = Caravana { id: 5, origen: 99, ..buey() };
        let buena = Caravana { id: 6, ..buey() };
        a.id = 1;
        let v = vec![a, sin_animal, reservada, ocupada, ajena, buena];
        let c = candidatas_de_reparto(&v, &r, 10, 1_500_000);
        assert_eq!(c.iter().map(|x| x.caravana).collect::<Vec<_>>(), vec![1, 6]);
        assert_eq!(c[0].capacidad, 750_000, "con la política del origen");
    }

    fn esc(id: u64, heroe: u64, lid: i64) -> Escuadra {
        Escuadra { id, heroe, liderazgo: lid }
    }

    #[test]
    fn la_escolta_respeta_el_cupo_de_liderazgo_de_la_caravana() {
        let mut c = Caravana { estado: EnTaller, ..buey() };
        c.asignar_escolta(vec![esc(1, 7, 45), esc(2, 7, 45)], 100).unwrap();
        assert_eq!(c.asignar_escolta(vec![esc(3, 8, 20)], 100), Err(ErrorCaravana::CupoDeEscolta), "90 + 20 > 100");
        c.asignar_escolta(vec![esc(3, 8, 10)], 100).unwrap();
        assert_eq!(c.asignar_escolta(vec![esc(3, 8, 1)], 300), Err(ErrorCaravana::EscoltaInvalida), "repetida");
        assert_eq!(c.asignar_escolta(vec![], 300), Err(ErrorCaravana::EscoltaInvalida));
        assert_eq!(liderazgo_comprometido(&c.escolta), 100);
    }

    #[test]
    fn cada_heroe_retira_solo_las_suyas() {
        let mut c = Caravana { estado: EnTaller, ..buey() };
        c.asignar_escolta(vec![esc(1, 7, 10), esc(2, 7, 10), esc(3, 8, 10)], 100).unwrap();
        assert_eq!(c.quitar_escolta(7, Some(&[3])), Err(ErrorCaravana::EscoltaInvalida), "la 3 es del héroe 8");
        let quitadas = c.quitar_escolta(7, Some(&[1])).unwrap();
        assert_eq!(quitadas, vec![esc(1, 7, 10)]);
        let resto = c.quitar_escolta(7, None).unwrap();
        assert_eq!(resto, vec![esc(2, 7, 10)], "por defecto, todas las suyas");
        assert_eq!(c.escolta, vec![esc(3, 8, 10)]);
        c.estado = Preparando;
        assert_eq!(c.quitar_escolta(8, None), Err(ErrorCaravana::NoDisponible), "solo con la caravana parada");
    }

    #[test]
    fn seleccionar_escolta_exige_residencia_y_escuadras_validas() {
        let ok = CandidataEscolta { escuadra: esc(1, 7, 10), es_del_heroe: true, en_campamento: true, en_guarnicion: false, aniquilada: false };
        assert_eq!(seleccionar_escolta(true, &[ok]).unwrap(), vec![esc(1, 7, 10)]);
        assert!(seleccionar_escolta(false, &[ok]).is_err(), "no reside en el origen");
        assert!(seleccionar_escolta(true, &[]).is_err());
        for malo in [
            CandidataEscolta { es_del_heroe: false, ..ok },
            CandidataEscolta { en_campamento: false, ..ok },
            CandidataEscolta { en_guarnicion: true, ..ok },
            CandidataEscolta { aniquilada: true, ..ok },
        ] {
            assert!(seleccionar_escolta(true, &[malo]).is_err());
        }
        assert!(seleccionar_escolta(true, &[ok, ok]).is_err(), "sin repetidos");
    }

    #[test]
    fn lanzar_una_caravana_de_un_carro_sale_a_los_dos_minutos_y_reserva_la_carga() {
        let r = r();
        assert_eq!(r.preparacion_minima, 2 * 60_000, "CARAVANA_PREPARACION.minimoMinutos es 2");
        let mut c = buey();
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let p = c.preparar(&r, lanz(20, &[(Recurso::Madera, 200_000)]), &mut alm, 1_000).unwrap();
        assert_eq!(p, Preparacion { estado: Preparando, sale_en: 121_000 });
        assert_eq!((c.estado, c.destino, c.prepara_hasta), (Preparando, Some(20), Some(121_000)));
        let mut d = buey();
        let p = d.preparar(&ReglasFlota { preparacion_minima: 0, ..r.clone() }, lanz(20, &[(Recurso::Madera, 50_000)]), &mut almacen(&[(Recurso::Madera, 50_000)]), 1_000).unwrap();
        assert_eq!(p, Preparacion { estado: EnTransito, sale_en: 1_000 });
        assert_eq!((alm.cantidad(Recurso::Madera), c.contenido[&Recurso::Madera]), (100_000, 200_000), "la carga se reserva ya");
        assert_eq!(c.ruta.len(), 3);
        assert!(c.plan.is_none(), "el núcleo le pone el plan desde `sale_en`");
        assert!(c.origen_acuerdo.is_none(), "el lanzamiento manual no se vincula a un trueque");
    }

    #[test]
    fn una_caravana_grande_se_prepara_dos_minutos_por_carro_menos_uno() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 4]);
        let mut alm = almacen(&[(Recurso::Piedra, 900_000)]);
        let p = c.preparar(&r, lanz(20, &[(Recurso::Piedra, 900_000)]), &mut alm, 5_000).unwrap();
        assert_eq!(p, Preparacion { estado: Preparando, sale_en: 5_000 + 6 * MIN }, "2 min × (4 − 1)");
        assert_eq!(c.prepara_hasta, Some(5_000 + 6 * MIN));
        let mut d = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Basico, None)]);
        let mut alm = almacen(&[(Recurso::Piedra, 900_000)]);
        assert_eq!(d.preparar(&r, lanz(20, &[(Recurso::Piedra, 10_000)]), &mut alm, 0).unwrap().sale_en, 2 * MIN);
    }

    #[test]
    fn la_salida_programada_manda_si_tarda_mas_que_la_preparacion() {
        let r = r();
        let mut c = buey();
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let mut p = lanz(20, &[(Recurso::Madera, 100_000)]);
        p.salir_en = Some(3 * MIN);
        let pr = c.preparar(&r, p, &mut alm, 0).unwrap();
        assert_eq!((pr.estado, pr.sale_en), (Preparando, 3 * MIN));
        let mut grande = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 4]);
        let mut p = lanz(20, &[(Recurso::Madera, 100_000)]);
        p.salir_en = Some(3 * MIN);
        assert_eq!(grande.preparar(&r, p, &mut alm, 0).unwrap().sale_en, 6 * MIN);
    }

    #[test]
    fn lanzar_rechaza_en_orden_sin_tocar_nada() {
        let r = r();
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let antes = alm.clone();
        let mut prueba = |mut c: Caravana, p: Lanzamiento| {
            let copia = c.clone();
            let e = c.preparar(&r, p, &mut alm, 100).unwrap_err();
            assert_eq!(c, copia, "una caravana rechazada no cambia");
            e
        };
        assert_eq!(prueba(Caravana { estado: EnTransito, ..buey() }, lanz(2, &[(Recurso::Madera, 1)])), ErrorCaravana::NoDisponible);
        assert_eq!(prueba(con(&[(TipoCarro::Basico, None)]), lanz(2, &[(Recurso::Madera, 1)])), ErrorCaravana::SinCapacidad);
        assert_eq!(prueba(buey(), lanz(2, &[])), ErrorCaravana::CargaInvalida);
        assert_eq!(prueba(buey(), lanz(2, &[(Recurso::Madera, 500_001)])), ErrorCaravana::CargaInvalida);
        assert_eq!(prueba(buey(), lanz(2, &[(Recurso::Madera, 300_001)])), ErrorCaravana::SinStock);
        let mut esc_mucha = lanz(2, &[(Recurso::Madera, 1)]);
        esc_mucha.escolta_nueva = vec![esc(1, 1, 101)];
        assert_eq!(prueba(buey(), esc_mucha), ErrorCaravana::CupoDeEscolta);
        let mut sin_ruta = lanz(2, &[(Recurso::Madera, 1)]);
        sin_ruta.ruta = None;
        assert_eq!(prueba(buey(), sin_ruta), ErrorCaravana::SinRuta);
        for s in [100, 50, 100 + 3 * 24 * 60 * MIN + 1] {
            let mut p = lanz(2, &[(Recurso::Madera, 1)]);
            p.salir_en = Some(s);
            assert_eq!(prueba(buey(), p), ErrorCaravana::SalidaInvalida, "salirEn {s}");
        }
        assert_eq!(alm, antes);
        let mut p = lanz(2, &[(Recurso::Madera, 1)]);
        p.salir_en = Some(100 + 3 * 24 * 60 * MIN);
        assert!(buey().preparar(&r, p, &mut alm, 100).is_ok());
    }

    #[test]
    fn carga_ampliada_deja_cargar_mas_de_la_capacidad_base() {
        let r = r();
        let mut alm = almacen(&[(Recurso::Madera, 900_000)]);
        let mut p = lanz(2, &[(Recurso::Madera, 750_000)]);
        assert_eq!(buey().preparar(&r, p.clone(), &mut alm, 0), Err(ErrorCaravana::CargaInvalida));
        p.factor_capacidad = 1_500_000;
        assert!(buey().preparar(&r, p, &mut alm, 0).is_ok());
    }

    #[test]
    fn el_destino_puede_ser_cualquiera_incluso_el_propio_origen() {
        let r = r();
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let mut c = buey();
        assert!(c.preparar(&r, lanz(10, &[(Recurso::Madera, 1_000)]), &mut alm, 0).is_ok(), "destino == origen: no se comprueba nada del destino");
    }

    #[test]
    fn la_escolta_nueva_se_suma_a_la_ya_cedida() {
        let r = r();
        let mut c = Caravana { estado: EnTaller, ..buey() };
        c.asignar_escolta(vec![esc(1, 7, 60)], 100).unwrap();
        c.terminar().unwrap();
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let mut p = lanz(2, &[(Recurso::Madera, 1_000)]);
        p.escolta_nueva = vec![esc(2, 7, 50)];
        assert_eq!(c.preparar(&r, p, &mut alm, 0), Err(ErrorCaravana::CupoDeEscolta), "60 + 50 > 100");
        let mut p = lanz(2, &[(Recurso::Madera, 1_000)]);
        p.escolta_nueva = vec![esc(2, 7, 40)];
        c.preparar(&r, p, &mut alm, 0).unwrap();
        assert_eq!(c.escolta.len(), 2);
    }

    #[test]
    fn cancelar_devuelve_la_carga_topada_y_la_escolta() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 2]);
        let mut alm = almacen(&[(Recurso::Madera, 300_000)]);
        let mut p = lanz(2, &[(Recurso::Madera, 200_000)]);
        p.escolta_nueva = vec![esc(1, 7, 30)];
        c.preparar(&r, p, &mut alm, 0).unwrap();
        assert_eq!(c.estado, Preparando);
        alm.poner(Recurso::Madera, 9_900_000);
        let escolta = c.cancelar(&mut alm).unwrap();
        assert_eq!(escolta, vec![esc(1, 7, 30)]);
        assert_eq!(alm.cantidad(Recurso::Madera), 10_000_000, "topado por la capacidad");
        assert_eq!((c.estado, c.destino, c.ruta.len(), c.contenido[&Recurso::Madera], c.escolta.is_empty(), c.prepara_hasta), (Disponible, None, 0, 100_000, true, None));
        assert_eq!(c.cancelar(&mut alm), Err(ErrorCaravana::NoPreparando));
    }

    fn en_marcha(r: &ReglasFlota, contenido: &[(Recurso, Mil)], peajes: Vec<Peaje>) -> Caravana {
        let mut c = buey();
        let mut alm = almacen(contenido);
        let mut p = lanz(20, contenido);
        p.peajes = peajes;
        c.preparar(&ReglasFlota { preparacion_minima: 0, ..r.clone() }, p, &mut alm, 0).unwrap();
        c.poner_plan(plan_uniforme(&ruta(), 0, c.velocidad(r), 1).unwrap()).unwrap();
        c
    }

    #[test]
    fn la_salida_diferida_pasa_a_en_transito_en_su_instante() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 3]);
        let mut alm = almacen(&[(Recurso::Madera, 100_000)]);
        c.preparar(&r, lanz(20, &[(Recurso::Madera, 100_000)]), &mut alm, 0).unwrap();
        let plan = plan_uniforme(&ruta(), 4 * MIN, 24_000, 1).unwrap();
        assert_eq!(c.salir(4 * MIN - 1, plan.clone()), Err(ErrorCaravana::NoHaLlegado));
        c.salir(4 * MIN, plan).unwrap();
        assert_eq!((c.estado, c.prepara_hasta), (EnTransito, None));
        assert_eq!(c.llegada_en(), Some(4 * MIN + 350_000), "140 unidades a 24 = 5,833 min");
    }

    #[test]
    fn llega_entrega_y_regresa_por_la_misma_ruta_invertida() {
        let r = r();
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], vec![]);
        let fin = c.llegada_en().unwrap();
        assert_eq!(c.llegar(fin - 1), Err(ErrorCaravana::NoHaLlegado));
        c.origen_acuerdo = Some((9, Lado::A));
        match c.llegar(fin).unwrap() {
            Llegada::Entrega { destino, contenido, origen_acuerdo } => {
                assert_eq!((destino, contenido[&Recurso::Madera], origen_acuerdo), (20, 200_000, Some((9, Lado::A))));
            }
            l => panic!("{l:?}"),
        }
        assert_eq!(c.estado, Retornando);
        assert!(c.contenido.is_empty() && c.origen_acuerdo.is_none(), "pierde las marcas del trueque al entregar");
        assert_eq!(c.posicion, Punto::new(60_000, 80_000), "en el destino");
        assert_eq!(c.destino, Some(20), "el destino ya entregado sigue siendo `destino`");
        assert_eq!(c.ruta[0], Punto::new(60_000, 80_000));
        let plan = c.plan.as_ref().unwrap();
        assert_eq!((plan.inicio(), plan.fin()), (Some(fin), Some(fin + fin)), "mismas duraciones en la vuelta");
        assert!(c.candidata_de_reparto(&r, 10, UNO).is_none());
        let vuelta = c.llegada_en().unwrap();
        match c.llegar(vuelta).unwrap() {
            Llegada::Casa { contenido, escolta } => assert!(contenido.is_empty() && escolta.is_empty()),
            l => panic!("{l:?}"),
        }
        assert_eq!((c.estado, c.destino, c.posicion, c.ruta.len()), (Disponible, None, Punto::new(0, 0), 0));
        assert!(c.candidata_de_reparto(&r, 10, UNO).is_some(), "vuelve a ser candidata al llegar a casa");
    }

    #[test]
    fn la_escolta_vuelve_al_campamento_al_terminar_el_regreso() {
        let r = r();
        let mut c = en_marcha(&r, &[(Recurso::Madera, 1_000)], vec![]);
        c.escolta = vec![esc(1, 7, 30)];
        let fin = c.llegada_en().unwrap();
        c.llegar(fin).unwrap();
        assert_eq!(c.escolta.len(), 1, "durante la vuelta sigue cedida");
        match c.llegar(c.llegada_en().unwrap()).unwrap() {
            Llegada::Casa { escolta, .. } => assert_eq!(escolta, vec![esc(1, 7, 30)]),
            l => panic!("{l:?}"),
        }
        assert!(c.escolta.is_empty());
    }

    #[test]
    fn una_caravana_no_comercial_que_llega_se_pierde_al_entregar() {
        let r = r();
        let mut c = en_marcha(&r, &[(Recurso::Madera, 1_000)], vec![]);
        c.tipo = TipoCaravana::Construccion;
        let fin = c.llegada_en().unwrap();
        assert!(matches!(c.llegar(fin).unwrap(), Llegada::Perdida { .. }));
    }

    #[test]
    fn peaje_del_dos_por_ciento_solo_a_la_ida_y_sobre_lo_que_queda() {
        let r = r();
        let tasa = Reglas::cargar().peaje;
        let pj = peajes_de_paradas(&[(7, 60_000), (8, 100_000)], 140_000);
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], pj);
        let t1 = c.proximo_peaje().unwrap();
        assert_eq!(c.cobrar_peajes(t1 - 1, tasa, &precios(), &mut 0), vec![], "aún no ha cruzado");
        let cobros = c.cobrar_peajes(t1, tasa, &precios(), &mut 0);
        assert_eq!(cobros.len(), 1);
        assert_eq!((cobros[0].ciudad, cobros[0].cobrado[&Recurso::Madera]), (7, 4_000), "2 % de 200");
        assert_eq!(c.contenido[&Recurso::Madera], 196_000);
        assert_eq!(c.peajes.len(), 1);
        let t2 = c.proximo_peaje().unwrap();
        let cobros = c.cobrar_peajes(t2, tasa, &precios(), &mut 0);
        assert_eq!(cobros[0].cobrado[&Recurso::Madera], 3_000, "el segundo peaje es el 2 % de lo que queda (3,92), en unidades enteras hacia abajo");
        assert_eq!(c.contenido[&Recurso::Madera], 193_000);
        assert!(c.peajes.is_empty() && c.proximo_peaje().is_none());
        c.llegar(c.llegada_en().unwrap()).unwrap();
        assert!(c.cobrar_peajes(c.llegada_en().unwrap(), tasa, &precios(), &mut 0).is_empty());
    }

    #[test]
    fn el_peaje_se_paga_en_oro_y_la_especie_cubre_solo_lo_que_la_bolsa_no_alcanza() {
        let r = r();
        let tasa = Reglas::cargar().peaje;
        let pj = || vec![Peaje { ciudad: 7, progreso: 100_000 }];
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], pj());
        let mut bolsa = 100_000;
        let cobros = c.cobrar_peajes(c.proximo_peaje().unwrap(), tasa, &precios(), &mut bolsa);
        assert_eq!(cobros, vec![CobroPeaje { ciudad: 7, oro: 4_000, cobrado: Carga::new() }]);
        assert_eq!((c.contenido[&Recurso::Madera], bolsa), (200_000, 96_000));
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], pj());
        let mut bolsa = 1_000;
        let cobros = c.cobrar_peajes(c.proximo_peaje().unwrap(), tasa, &precios(), &mut bolsa);
        assert_eq!(cobros, vec![CobroPeaje { ciudad: 7, oro: 1_000, cobrado: [(Recurso::Madera, 3_000)].into_iter().collect() }]);
        assert_eq!((c.contenido[&Recurso::Madera], bolsa), (197_000, 0));
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], pj());
        let cobros = c.cobrar_peajes(c.proximo_peaje().unwrap(), tasa, &precios(), &mut 0);
        assert_eq!(cobros, vec![CobroPeaje { ciudad: 7, oro: 0, cobrado: [(Recurso::Madera, 4_000)].into_iter().collect() }]);
    }

    #[test]
    fn la_bolsa_se_gasta_de_un_peaje_a_otro_del_mismo_instante() {
        let r = r();
        let tasa = Reglas::cargar().peaje;
        let mut c = en_marcha(&r, &[(Recurso::Madera, 200_000)], vec![Peaje { ciudad: 1, progreso: 100_000 }, Peaje { ciudad: 2, progreso: 100_000 }]);
        let mut bolsa = 5_000;
        let cobros = c.cobrar_peajes(c.proximo_peaje().unwrap(), tasa, &precios(), &mut bolsa);
        assert_eq!(cobros.iter().map(|x| (x.ciudad, x.oro)).collect::<Vec<_>>(), vec![(1, 4_000), (2, 1_000)]);
        assert_eq!(cobros[1].cobrado[&Recurso::Madera], 3_000);
        assert_eq!(bolsa, 0);
    }

    #[test]
    fn dos_peajes_alcanzados_a_la_vez_se_cobran_en_orden_y_la_carga_pequena_no_paga() {
        let r = r();
        let tasa = Reglas::cargar().peaje;
        let mut c = en_marcha(&r, &[(Recurso::Madera, 40_000)], vec![Peaje { ciudad: 1, progreso: 100_000 }, Peaje { ciudad: 2, progreso: 100_000 }]);
        let mut u = en_marcha(&r, &[(Recurso::Madera, 1_000)], vec![Peaje { ciudad: 1, progreso: 100_000 }]);
        assert!(u.cobrar_peajes(u.proximo_peaje().unwrap(), tasa, &precios(), &mut 0).is_empty());
        assert_eq!(u.contenido[&Recurso::Madera], 1_000);
        let t = c.proximo_peaje().unwrap();
        let cobros = c.cobrar_peajes(t, tasa, &precios(), &mut 0);
        assert_eq!(cobros.iter().map(|x| x.cobrado[&Recurso::Madera]).collect::<Vec<_>>(), vec![1_000, 1_000]);
        assert!(c.peajes.is_empty(), "se descartan los alcanzados");
        assert_eq!(c.contenido[&Recurso::Madera], 38_000);
        let mut d = en_marcha(&r, &[(Recurso::Piedra, 3_000), (Recurso::Madera, 3_000), (Recurso::Oro, 2_000)], vec![Peaje { ciudad: 1, progreso: 100_000 }]);
        let cobros = d.cobrar_peajes(d.proximo_peaje().unwrap(), tasa, &precios(), &mut 0);
        assert_eq!(cobros[0].cobrado, [(Recurso::Madera, 1_000)].into_iter().collect());
        let mut d = en_marcha(&r, &[(Recurso::Madera, 200_000)], vec![Peaje { ciudad: 1, progreso: 100_000 }, Peaje { ciudad: 2, progreso: 100_000 }]);
        let cobros = d.cobrar_peajes(t, tasa, &precios(), &mut 0);
        assert_eq!(cobros.iter().map(|c| c.ciudad).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(d.contenido[&Recurso::Madera], 200_000 - 4_000 - 3_000);
    }

    #[test]
    fn desaparece_solo_con_destino_y_origen_o_destino_inexistentes() {
        let r = r();
        let mut c = en_marcha(&r, &[(Recurso::Madera, 1_000)], vec![]);
        assert!(!c.desaparece(true, true));
        assert!(c.desaparece(false, true));
        assert!(c.desaparece(true, false));
        c.estado = Retornando;
        assert!(!c.desaparece(true, false), "retornando no necesita el destino");
        assert!(c.desaparece(false, true), "pero sí su origen");
        let libre = buey();
        assert!(!libre.desaparece(false, false), "sin destino se deja pasar");
    }

    fn aparcada() -> Caravana {
        let mut c = buey();
        c.adjuntar().unwrap();
        c.aparcar(33, Punto::new(5, 5)).unwrap();
        c
    }

    #[test]
    fn cargar_y_descargar_contra_el_almacen_de_la_anfitriona() {
        let r = r();
        let mut c = aparcada();
        assert_eq!((c.estado, c.anfitriona), (Aparcada, Some(33)));
        let mut alm = almacen(&[(Recurso::Madera, 800_000)]);
        assert_eq!(c.cargar_aparcada(&r, UNO, &mut alm, Recurso::Madera, 600_000), Ok(500_000), "tope: capacidad 500");
        assert_eq!(c.cargar_aparcada(&r, UNO, &mut alm, Recurso::Madera, 10), Err(ErrorCaravana::NadaQueMover), "ya está llena");
        assert_eq!(c.cargar_aparcada(&r, 1_500_000, &mut alm, Recurso::Madera, 600_000), Ok(250_000), "Carga Ampliada vale también aparcada");
        assert_eq!(alm.cantidad(Recurso::Madera), 50_000);
        alm.poner(Recurso::Madera, 9_900_000);
        assert_eq!(c.descargar_aparcada(&mut alm, Recurso::Madera, 750_000), Ok(100_000), "tope: el hueco del almacén");
        assert_eq!(c.contenido[&Recurso::Madera], 650_000);
        assert_eq!(c.descargar_aparcada(&mut alm, Recurso::Piedra, 10), Err(ErrorCaravana::NadaQueMover));
        let mut libre = buey();
        assert_eq!(libre.cargar_aparcada(&r, UNO, &mut alm, Recurso::Madera, 1), Err(ErrorCaravana::NoAparcada));
    }

    #[test]
    fn enviar_al_origen_vacia_es_instantaneo_y_con_carga_viaja() {
        let mut escoltada = aparcada();
        escoltada.escolta.push(esc(1, 7, 30));
        assert_eq!(escoltada.enviar_al_origen(Punto::new(0, 0), None), Err(ErrorCaravana::SinRuta));
        escoltada.escolta.clear();
        escoltada.escolta_mercenarios.push(7);
        let plan = plan_uniforme(&ruta(), 0, 24_000, 1).unwrap();
        escoltada.enviar_al_origen(Punto::new(0, 0), Some(plan)).unwrap();
        assert_eq!(escoltada.estado, Retornando);
        let mut vacia = aparcada();
        vacia.enviar_al_origen(Punto::new(0, 0), None).unwrap();
        assert_eq!((vacia.estado, vacia.posicion, vacia.anfitriona), (Disponible, Punto::new(0, 0), None));
        let mut con_carga = aparcada();
        con_carga.contenido.insert(Recurso::Piedra, 1_000);
        assert_eq!(con_carga.enviar_al_origen(Punto::new(0, 0), None), Err(ErrorCaravana::SinRuta));
        assert_eq!(con_carga.estado, Aparcada, "un error no cambia nada");
        let plan = plan_uniforme(&ruta(), 0, 24_000, 1).unwrap();
        con_carga.enviar_al_origen(Punto::new(0, 0), Some(plan)).unwrap();
        assert_eq!((con_carga.estado, con_carga.destino), (Retornando, Some(33)), "destino = la anfitriona");
        match con_carga.llegar(con_carga.llegada_en().unwrap()).unwrap() {
            Llegada::Casa { contenido, .. } => assert_eq!(contenido[&Recurso::Piedra], 1_000, "vuelca el contenido en el origen"),
            l => panic!("{l:?}"),
        }
    }

    #[test]
    fn entrar_y_salir_de_batalla_restaura_el_estado() {
        let r = r();
        let mut c = en_marcha(&r, &[(Recurso::Madera, 1_000)], vec![]);
        c.entrar_en_batalla().unwrap();
        assert_eq!((c.estado, c.antes_de_batalla), (EnBatalla, Some(EnTransito)));
        assert_eq!(c.entrar_en_batalla(), Err(ErrorCaravana::EstadoInvalido));
        c.salir_de_batalla().unwrap();
        assert_eq!((c.estado, c.antes_de_batalla), (EnTransito, None));
        let mut quieta = buey();
        assert_eq!(quieta.entrar_en_batalla(), Err(ErrorCaravana::EstadoInvalido), "una `preparando` o `disponible` está en su ciudad: no es interceptable");
    }

    #[test]
    fn perdida_de_carros_quita_carros_y_su_parte_de_la_carga() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, None)]);
        c.contenido.insert(Recurso::Madera, 1_000_000);
        let p = c.aplicar_perdida_de_carros(&r, &[1]).unwrap();
        assert_eq!((p.carros_perdidos, p.destruida, p.carga_perdida[&Recurso::Madera]), (1, false, 500_000));
        assert_eq!((c.carros.len(), c.contenido[&Recurso::Madera]), (2, 500_000));
        assert_eq!(c.aplicar_perdida_de_carros(&r, &[5]), Err(ErrorCaravana::CarroInexistente));
        let p = c.aplicar_perdida_de_carros(&r, &[0, 1]).unwrap();
        assert!(p.destruida, "sin carros la caravana se elimina");
        assert_eq!(p.carga_perdida[&Recurso::Madera], 500_000, "con toda su carga");
        assert!(c.contenido.is_empty());
    }

    #[test]
    fn sin_ningun_carro_con_animal_la_comercial_se_destruye() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, None), (TipoCarro::Basico, Some(Animal::Buey))]);
        c.contenido.insert(Recurso::Madera, 400_000);
        let p = c.aplicar_perdida_de_carros(&r, &[1]).unwrap();
        assert!(p.destruida, "le queda un carro, pero sin animal");
        assert_eq!(p.carga_perdida[&Recurso::Madera], 400_000);
        assert!(c.contenido.is_empty());
    }

    #[test]
    fn la_carga_por_carro_es_proporcional_a_su_capacidad_y_un_carro_sin_animal_no_lleva_nada() {
        let r = r();
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Basico, Some(Animal::Buey)), (TipoCarro::Reforzado, None)]);
        c.contenido.insert(Recurso::Madera, 1_000_000);
        let por_carro = c.carga_por_carro(&r);
        assert_eq!(por_carro.iter().map(|k| k.get(&Recurso::Madera).copied().unwrap_or(0)).collect::<Vec<_>>(), [500_000, 500_000, 0], "como en la pérdida de carros: dos iguales se reparten la carga, el que no tira nadie no lleva nada");
        assert!(con(&[]).carga_por_carro(&r).is_empty() && con(&[(TipoCarro::Basico, None)]).carga_por_carro(&r)[0].is_empty());
    }

    #[test]
    fn perder_una_fraccion_de_la_carga_recurso_a_recurso() {
        let mut c = buey();
        c.contenido.insert(Recurso::Madera, 1_000_000);
        c.contenido.insert(Recurso::Piedra, 3_000);
        let perdido = c.perder_fraccion_de_carga(700_000);
        assert_eq!((perdido[&Recurso::Madera], c.contenido[&Recurso::Madera]), (700_000, 300_000), "pierde el 70 %, se salva el 30 %");
        assert_eq!((perdido[&Recurso::Piedra], c.contenido[&Recurso::Piedra]), (2_000, 1_000), "hacia abajo y en unidades enteras: de 2,1 se pierden 2");
    }

    fn con_encargo() -> Caravana {
        let mut c = buey();
        c.dar_encargo(Encargo::nuevo(Modo::Ruta, 20, None, Parada::default(), Parada::default())).unwrap();
        c
    }

    fn plan_de(c: &Caravana, r: &ReglasFlota, desde: Instante) -> Plan {
        plan_uniforme(&ruta(), desde, c.velocidad(r), 1).unwrap()
    }

    fn sale(c: &mut Caravana, r: &ReglasFlota, peajes: Vec<Peaje>) {
        let plan = plan_de(c, r, 0);
        let hacia = c.encargo.as_ref().unwrap().siguiente();
        c.salir_de_parada(hacia, ruta(), vec![1, 2], peajes, plan).unwrap();
    }

    #[test]
    fn las_transiciones_del_encargo_son_validas_y_solo_esas() {
        for (d, h) in [(Disponible, Esperando), (Esperando, EnTransito), (Esperando, Retornando), (Esperando, Disponible), (EnTransito, Esperando), (Retornando, Esperando)] {
            assert!(transicion_valida(d, h), "{d:?} -> {h:?}");
        }
        for (d, h) in [(Preparando, Esperando), (Aparcada, Esperando), (Adjunta, Esperando), (EnBatalla, Esperando), (Esperando, Preparando), (Esperando, EnBatalla), (Esperando, Aparcada), (Esperando, Adjunta)] {
            assert!(!transicion_valida(d, h), "{d:?} -> {h:?}");
        }
    }

    #[test]
    fn dar_encargo_exige_comercial_disponible_y_con_animal_y_no_toca_nada_mas() {
        let e = || Encargo::nuevo(Modo::Ruta, 20, None, Parada::default(), Parada::default());
        let mut a = buey();
        a.tipo = TipoCaravana::Construccion;
        assert_eq!(a.dar_encargo(e()), Err(ErrorCaravana::NoEsComercial));
        let mut b = Caravana { estado: EnTransito, ..buey() };
        assert_eq!(b.dar_encargo(e()), Err(ErrorCaravana::NoDisponible));
        let mut c = con(&[(TipoCarro::Basico, None)]);
        assert_eq!(c.dar_encargo(e()), Err(ErrorCaravana::SinCapacidad));
        assert!(c.encargo.is_none() && c.estado == Disponible);
        let mut d = buey();
        d.contenido.insert(Recurso::Madera, 5_000);
        d.escolta.push(esc(1, 1, 10));
        d.dar_encargo(e()).unwrap();
        assert_eq!((d.estado, d.posicion, d.contenido.len(), d.escolta.len()), (Esperando, Punto::new(0, 0), 1, 1));
        assert_eq!(d.encargo, Some(e()));
    }

    #[test]
    fn salir_de_parada_exige_esperando_con_encargo() {
        let r = r();
        let plan = plan_de(&buey(), &r, 0);
        let mut sin_encargo = Caravana { estado: Esperando, ..buey() };
        assert_eq!(sin_encargo.salir_de_parada((Punta::Destino, 0), ruta(), vec![], vec![], plan.clone()), Err(ErrorCaravana::EstadoInvalido));
        let mut disponible = buey();
        assert_eq!(disponible.salir_de_parada((Punta::Destino, 0), ruta(), vec![], vec![], plan.clone()), Err(ErrorCaravana::EstadoInvalido));
        assert_eq!(disponible.estado, Disponible);
        let mut c = con_encargo();
        c.estado = EnTransito;
        assert_eq!(c.salir_de_parada((Punta::Destino, 0), ruta(), vec![], vec![], plan), Err(ErrorCaravana::EstadoInvalido));
    }

    #[test]
    fn el_encargo_va_del_origen_al_destino_y_vuelve_con_su_punta_fase_destino_y_vueltas() {
        let r = r();
        let mut c = con_encargo();
        c.contenido.insert(Recurso::Madera, 5_000);
        c.escolta.push(esc(1, 1, 10));
        c.encargo.as_mut().unwrap().fase = Fase::Carga;
        c.encargo.as_mut().unwrap().fin_paso = Some(99);
        assert_eq!((c.encargo.as_ref().unwrap().punta, c.destino), (Punta::Origen, None));
        sale(&mut c, &r, vec![Peaje { ciudad: 7, progreso: 1 }]);
        let e = c.encargo.as_ref().unwrap();
        assert_eq!((c.estado, e.punta, e.fase, e.fin_paso, c.destino, e.vueltas), (EnTransito, Punta::Destino, Fase::Descarga, None, Some(20), 0));
        assert_eq!((c.ruta.len(), c.costes.clone(), c.peajes.len(), c.plan.is_some()), (3, vec![1, 2], 1, true));
        let fin = c.llegada_en().unwrap();
        assert_eq!(c.llegar(fin), Ok(Llegada::Parada { punta: Punta::Destino }));
        let e = c.encargo.as_ref().unwrap();
        assert_eq!((c.estado, e.punta, e.vueltas, c.destino), (Esperando, Punta::Destino, 0, Some(20)));
        assert_eq!(c.posicion, Punto::new(60_000, 80_000));
        assert!(c.plan.is_none() && c.ruta.is_empty() && c.costes.is_empty() && c.peajes.is_empty());
        sale(&mut c, &r, vec![]);
        let e = c.encargo.as_ref().unwrap();
        assert_eq!((c.estado, e.punta, e.fase, e.fin_paso, c.destino), (Retornando, Punta::Origen, Fase::Descarga, None, Some(20)));
        let fin = c.llegada_en().unwrap();
        assert_eq!(c.llegar(fin), Ok(Llegada::Parada { punta: Punta::Origen }));
        let e = c.encargo.as_ref().unwrap();
        assert_eq!((c.estado, e.punta, e.vueltas, c.destino), (Esperando, Punta::Origen, 1, Some(20)));
        assert_eq!((c.contenido[&Recurso::Madera], c.escolta.len()), (5_000, 1));
    }

    #[test]
    fn terminar_encargo_solo_en_el_origen_y_devuelve_carga_y_escolta() {
        let r = r();
        let mut c = con_encargo();
        c.contenido.insert(Recurso::Madera, 5_000);
        c.escolta.push(esc(1, 1, 10));
        sale(&mut c, &r, vec![]);
        assert_eq!(c.terminar_encargo(), Err(ErrorCaravana::EstadoInvalido), "en viaje");
        c.llegar(c.llegada_en().unwrap()).unwrap();
        assert_eq!(c.terminar_encargo(), Err(ErrorCaravana::EstadoInvalido), "esperando en el destino");
        assert_eq!(c.estado, Esperando);
        sale(&mut c, &r, vec![]);
        let antes = c.clone();
        assert_eq!(c.terminar_encargo(), Err(ErrorCaravana::EstadoInvalido), "en el viaje de vuelta");
        assert_eq!((c.estado, c.contenido.clone(), c.escolta.clone(), c.destino, c.encargo.clone()), (antes.estado, antes.contenido, antes.escolta, antes.destino, antes.encargo));
        c.llegar(c.llegada_en().unwrap()).unwrap();
        let (carga, escolta) = c.terminar_encargo().unwrap();
        assert_eq!((carga[&Recurso::Madera], escolta.len()), (5_000, 1));
        assert_eq!((c.estado, c.encargo.is_none(), c.destino, c.contenido.is_empty(), c.escolta.is_empty()), (Disponible, true, None, true, true));
        assert_eq!(buey().terminar_encargo(), Err(ErrorCaravana::EstadoInvalido));
    }

    #[test]
    fn regresar_a_origen_con_encargo_pone_la_punta_en_el_origen_lo_cancela_y_al_llegar_da_la_parada_del_origen() {
        let r = r();
        let mut c = con_encargo();
        c.contenido.insert(Recurso::Madera, 5_000);
        sale(&mut c, &r, vec![]);
        assert_eq!(c.estado, EnTransito);
        let plan = plan_de(&c, &r, 0);
        c.regresar_a_origen(20, plan).unwrap();
        let e = c.encargo.as_ref().unwrap();
        assert_eq!((c.estado, e.punta, e.cancelado, c.destino), (Retornando, Punta::Origen, true, Some(20)));
        assert_eq!(c.contenido[&Recurso::Madera], 5_000, "con su carga");
        assert_eq!(c.llegar(c.llegada_en().unwrap()), Ok(Llegada::Parada { punta: Punta::Origen }));
        assert_eq!(c.estado, Esperando);
        assert!(c.terminar_encargo().is_ok(), "el encargo termina en el origen");
    }

    #[test]
    fn la_escolta_se_asigna_y_se_quita_esperando_en_el_origen_y_no_en_el_destino() {
        let r = r();
        let mut c = con_encargo();
        c.asignar_escolta(vec![esc(1, 7, 10)], 100).unwrap();
        assert_eq!(c.quitar_escolta(7, None).unwrap().len(), 1);
        c.asignar_escolta(vec![esc(2, 7, 10)], 100).unwrap();
        sale(&mut c, &r, vec![]);
        assert_eq!(c.asignar_escolta(vec![esc(3, 7, 10)], 100), Err(ErrorCaravana::NoDisponible), "en viaje");
        c.llegar(c.llegada_en().unwrap()).unwrap();
        assert_eq!(c.asignar_escolta(vec![esc(3, 7, 10)], 100), Err(ErrorCaravana::NoDisponible), "esperando en el destino");
        assert_eq!(c.quitar_escolta(7, None), Err(ErrorCaravana::NoDisponible));
        assert_eq!(c.escolta.len(), 1);
    }

    #[test]
    fn con_encargo_los_peajes_se_cobran_tambien_a_la_vuelta_y_sin_encargo_no() {
        let r = r();
        let tasa = Reglas::cargar().peaje;
        let mut c = con_encargo();
        c.contenido.insert(Recurso::Madera, 200_000);
        sale(&mut c, &r, vec![]);
        c.llegar(c.llegada_en().unwrap()).unwrap();
        sale(&mut c, &r, vec![Peaje { ciudad: 7, progreso: 100_000 }]);
        assert_eq!(c.estado, Retornando);
        let t = c.proximo_peaje().unwrap();
        let cobros = c.cobrar_peajes(t, tasa, &precios(), &mut 0);
        assert_eq!((cobros.len(), cobros[0].cobrado[&Recurso::Madera]), (1, 4_000));
        let mut s = en_marcha(&r, &[(Recurso::Madera, 200_000)], vec![]);
        s.llegar(s.llegada_en().unwrap()).unwrap();
        s.peajes = vec![Peaje { ciudad: 7, progreso: 100_000 }];
        assert_eq!(s.estado, Retornando);
        assert!(s.proximo_peaje().is_none() && s.cobrar_peajes(s.llegada_en().unwrap(), tasa, &precios(), &mut 0).is_empty());
    }

    #[test]
    fn la_tabla_de_transiciones_es_la_del_documento() {
        let todos = [Disponible, EnTaller, Preparando, EnTransito, Retornando, Aparcada, Adjunta, EnBatalla, Esperando];
        let validas: Vec<_> = todos.iter().flat_map(|&d| todos.iter().filter(move |&&h| transicion_valida(d, h)).map(move |&h| (d, h))).collect();
        assert_eq!(validas.len(), 27);
        assert!(transicion_valida(Adjunta, Disponible));
        for (d, h) in [(Disponible, EnTaller), (EnTaller, Disponible), (Disponible, Preparando), (Preparando, EnTransito), (EnTransito, Retornando), (Retornando, Disponible)] {
            assert!(transicion_valida(d, h));
        }
        assert!(!transicion_valida(EnTransito, Disponible));
        assert!(!transicion_valida(EnTransito, Aparcada));
        assert!(!transicion_valida(Preparando, Retornando));
        assert!(!transicion_valida(Disponible, EnBatalla));
        assert!(!transicion_valida(EnTaller, Preparando) && !transicion_valida(Preparando, EnTaller), "al taller solo desde disponible");
        for e in todos {
            assert!(!transicion_valida(e, e), "no hay transiciones a sí mismo");
        }
    }

    #[test]
    fn el_ejercito_deshecho_hace_volver_a_la_caravana_por_su_cuenta() {
        let mut c = buey();
        c.adjuntar().unwrap();
        c.volver_por_su_cuenta(plan_uniforme(&ruta(), 0, 24_000, 1).unwrap()).unwrap();
        assert_eq!(c.estado, Retornando);
        let mut d = buey();
        assert_eq!(d.volver_por_su_cuenta(plan_uniforme(&ruta(), 0, 24_000, 1).unwrap()), Err(ErrorCaravana::EstadoInvalido));
    }

    #[test]
    fn el_reparto_envia_con_marcas_y_ruta() {
        let r = r();
        let mut c = buey();
        let carga: Carga = [(Recurso::Madera, 100_000)].into_iter().collect();
        let plan = plan_uniforme(&ruta(), 0, c.velocidad(&r), 1).unwrap();
        c.salir_por_reparto(20, carga, 9, Lado::B, ruta(), vec![], plan).unwrap();
        assert_eq!((c.estado, c.destino, c.origen_acuerdo), (EnTransito, Some(20), Some((9, Lado::B))));
        let plan = plan_uniforme(&ruta(), 0, 1, 1).unwrap();
        assert_eq!(c.salir_por_reparto(20, Carga::new(), 9, Lado::B, ruta(), vec![], plan), Err(ErrorCaravana::NoDisponible));
    }

    #[test]
    #[ignore = "mide: el clon de una caravana y de un almacén"]
    fn mide_clonar_caravana_y_almacen() {
        let mut c = con(&[(TipoCarro::Basico, Some(Animal::Buey)); 18]);
        c.contenido = asentamiento::recurso::TODOS.iter().map(|&rec| (rec, 1_000)).collect();
        c.ruta = (0..2_000).map(|i| Punto::new(i * 1_000, 0)).collect();
        c.costes = vec![1; 1_999];
        let a = almacen(&[(Recurso::Madera, 1_000)]);
        let n = 100_000u32;
        let t = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(std::hint::black_box(&c).clone());
        }
        println!("clonar caravana de 18 carros, todos los recursos y 2000 puntos: {:?}", t.elapsed() / n);
        let t = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(std::hint::black_box(&a).clone());
        }
        println!("clonar almacén: {:?} ({} bytes)", t.elapsed() / n, std::mem::size_of::<Almacen>());
    }
}

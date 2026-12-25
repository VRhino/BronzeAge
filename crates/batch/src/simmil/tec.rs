use super::*;
use asentamiento::edificio::Edificios;
use contrato::v1 as pb;
use nucleo::{rechazos, Dato, PagarCon};
use politica::tipos::{Grupo, Grupos};
use tecnologia::contador::{self as cont, Contador, Delta};
use tecnologia::datos::Condicion;
use tecnologia::TecId;

pub const BUSCADORES: usize = 6;
pub const RADIO_ALIJOS: i64 = 200_000;
pub const ALIJOS_POR_SALIDA: u32 = 3;
pub const DESCANSO_BUSCADOR_H: i64 = 6;
pub const REINTENTO_PCT: u64 = 30;
pub const PUERTA_AEDAS_PCT: u64 = 3;
pub const PUERTA_AEDAS_H: i64 = 12;
pub const ABANDONO_POR_MIL: u64 = 1;
pub const OBRAS_CADA_H: i64 = 2;
pub const CARGA_DE_CARAVANA: i64 = 120_000;

pub const ATASCADA_DIAS: i64 = 4;

const DE_HECHOS: [Contador; 14] = [
    Contador::CaravanasDestruidasOCapturadas,
    Contador::BandidosCampamentosDestruidos,
    Contador::AnimalesComprados,
    Contador::BatallasLibradas,
    Contador::BatallasCampoAbierto,
    Contador::AsediosResistidosEnCombate,
    Contador::AsediosContraMurallaCompleta,
    Contador::ConquistasConMurallaCompleta,
    Contador::ReclutadosEscuadrones,
    Contador::ReclutadosArqueros,
    Contador::ReclutadosCaballeria,
    Contador::ReclutadosEscaramuzadores,
    Contador::ReclutadosArquerosCompuesto,
    Contador::ReclutadosJinetesAsirios,
];

#[derive(Clone, Copy, Debug)]
pub struct Ajustes {
    pub escala_logros: u64,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { escala_logros: 1 }
    }
}

pub fn escalar_logros(r: &mut tecnologia::Reglas, escala: u64) {
    for d in r.catalogo.iter_mut() {
        if let Some(l) = &mut d.logro {
            for p in std::iter::once(&mut l.parte).chain(l.ademas.as_mut()) {
                p.umbral = (p.umbral / escala).max(1);
            }
        }
    }
    r.indexar();
}

pub fn config() -> persistencia::Config {
    persistencia::Config { sincronia: persistencia::Sincronia::Nunca, ..persistencia::Config::default() }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ViolacionesTec {
    pub logro: u64,
    pub contador: u64,
    pub adoptadas: u64,
    pub era_cerrada: u64,
    pub era: u64,
    pub sin_logro: u64,
    pub epica: u64,
    pub doble: u64,
    pub itinerantes: u64,
    pub puerta: u64,
    pub alijo: u64,
    pub cronica: u64,
}

#[derive(Clone, Debug, Default)]
pub struct MedidasTec {
    pub adopciones: u64,
    pub aparecidas_por: [u64; 3],
    pub compras: u64,
    pub compras_oro: i64,
    pub compra_sin_oro: u64,
    pub revelaciones: u64,
    pub cantos: u64,
    pub residentes_llegan: u64,
    pub residentes_se_van: u64,
    pub epicas_empezadas: u64,
    pub epicas_abandonadas: u64,
    pub epicas_atascadas: u64,
    pub capitulos: u64,
    pub epicas_cumplidas: u64,
    pub epicas_perdidas: BTreeMap<String, u64>,
    pub puertas_cerradas: u64,
    pub aedas_expulsados: u64,
    pub obras_hito: u64,
    pub reyes_salen: u64,
    pub reyes_llegan: u64,
    pub obras_epica: u64,
    pub minas: u64,
    pub oro_andamiaje: i64,
    pub precio_recluta: Vec<i64>,
    pub alijos_abiertos: u64,
    pub alijos_oro: i64,
    pub alijos_cargado: i64,
    pub alijos_inalcanzables: u64,
    pub reintentos: u64,
    pub reclutas_campamento: u64,
    pub reclutados_campamento: u64,
    pub eras: Vec<(Instante, u32, bool)>,
    pub cronica: (usize, usize),
}

#[derive(Clone, Debug, Default)]
pub struct MuestraTec {
    pub dia: u32,
    pub era: u8,
    pub logros: usize,
    pub aparecidas: usize,
    pub adoptadas: usize,
    pub reveladas: usize,
    pub itinerantes: usize,
    pub residentes: usize,
    pub epicas: usize,
}

#[derive(Clone, Debug)]
pub struct Buscador {
    pub heroe: u64,
    pub cuenta: String,
    pub campamento: u32,
    destino: Option<u32>,
    en_salida: u32,
    saltados: BTreeSet<u32>,
    cita: u32,
}

#[derive(Clone, Debug)]
struct Previo {
    t: Instante,
    contadores: [u64; Contador::N],
    logros: Vec<Option<Instante>>,
    era: u8,
    era_desde: Instante,
    itinerantes: usize,
}

pub struct Tec {
    pub ajustes: Ajustes,
    pub v: ViolacionesTec,
    pub m: MedidasTec,
    pub muestras: Vec<MuestraTec>,
    pub buscadores: Vec<Buscador>,
    previo: Option<Previo>,
    esperado: [u64; Contador::N],
    esperado_antes: [u64; Contador::N],
    real_antes: [u64; Contador::N],
    era_hechos: u8,
    abiertos: BTreeSet<(u64, String)>,
    pub(super) emitida: Vec<pb::EventoDominio>,
    reabrir: BTreeMap<u64, Instante>,
    sin_sitio: BTreeMap<(u64, Tipo), Instante>,
    reyes: BTreeMap<u32, u64>,
    epicas_desde: BTreeMap<u32, Instante>,
    descartadas: BTreeSet<(u64, TecId)>,
}

impl Tec {
    pub fn nuevo(ajustes: Ajustes) -> Self {
        Tec {
            ajustes,
            v: ViolacionesTec::default(),
            m: MedidasTec::default(),
            muestras: Vec::new(),
            buscadores: Vec::new(),
            previo: None,
            esperado: [0; Contador::N],
            esperado_antes: [0; Contador::N],
            real_antes: [0; Contador::N],
            era_hechos: 0,
            abiertos: BTreeSet::new(),
            emitida: Vec::new(),
            reabrir: BTreeMap::new(),
            sin_sitio: BTreeMap::new(),
            reyes: BTreeMap::new(),
            epicas_desde: BTreeMap::new(),
            descartadas: BTreeSet::new(),
        }
    }
}

impl Sim<'_> {
    fn t_(&mut self) -> &mut Tec {
        self.tec.as_mut().expect("batch tecnológico")
    }

    pub(super) fn tec_arrancar(&mut self, t0: Instante) {
        self.tec_vigilar(t0);
        let total = self.geo.campamentos.len() as u32;
        let (con_oferta, sin_oferta): (Vec<u32>, Vec<u32>) = (0..total).partition(|&c| self.n.tropas_del_campamento(c).is_some_and(|v| !v.is_empty()));
        let orden: Vec<u32> = con_oferta.into_iter().chain(sin_oferta).collect();
        for k in 0..BUSCADORES {
            let campamento = orden.get(k % orden.len().max(1)).copied().unwrap_or(0);
            let cuenta = format!("buscador-{k}");
            let r = self.segura(t0, &cuenta, "CrearHeroe", Comando::CrearHeroe { cuenta: cuenta.clone(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() });
            let Some(&heroe) = r.creadas.first().filter(|_| r.aceptada()) else { continue };
            let mr = self.n.estado().reglas.economia.militar.clone();
            let suyas = self.n.heroe(heroe).map(|h| h.heroe.escuadras.clone()).unwrap_or_default();
            let precio = self.n.tropas_del_campamento(campamento).unwrap_or_default().into_iter().filter(|x| !suyas.iter().any(|e| e.tropa == *x)).map(|x| militar::mercenarios::precio(&mr, mr.tropas.tropa(x), mr.tropas.tropa(x).unidades, asentamiento::datos::UNO, false)).min();
            if let Some(precio) = precio {
                self.admin(t0, "DarAlmacenPersonal", Comando::DarAlmacenPersonal { heroe, recurso: Recurso::Oro, cantidad: 2 * precio });
                let m = &mut self.t_().m;
                m.oro_andamiaje += 2 * precio;
                m.precio_recluta.push(precio);
            }
            let x = self.t_();
            x.buscadores.push(Buscador { heroe, cuenta, campamento, destino: None, en_salida: 0, saltados: BTreeSet::new(), cita: 0 });
            let k = x.buscadores.len() - 1;
            self.programar(t0 + (k as i64 + 1) * 7 * MIN, Accion::Buscador { k, cita: 0 });
        }
    }

    pub(super) fn tec_plaza(&mut self, t: Instante, i: usize, p: u64) {
        let f = self.n.estado().asentamientos[&p].faccion;
        self.tec_puerta(t, i, p);
        self.tec_comprar(t, i, p, f);
        let obras = t % (OBRAS_CADA_H * HORA) < HORA;
        self.tec_epicas(t, i, p, f, obras);
        if obras && self.n.capital_de(f) == Some(p) {
            self.tec_obras(t, i, p, f);
        }
        if t % (6 * HORA) < HORA {
            self.tec_minas(t, i, p);
        }
    }

    fn tec_minas(&mut self, t: Instante, i: usize, p: u64) {
        if self.n.estado().asentamientos[&p].economia.nivel_actual() < 2 {
            return;
        }
        let r = self.n.estado().reglas.economia.tecnologia.clone();
        let e = self.n.tecnologia();
        let pendiente = |c: Contador| r.por_contador[c.indice()].iter().any(|&x| !e.logro_cumplido(x) && e.era_abierta(&r, x));
        let mina = self.n.candidatos_de_pueblo(p).into_iter().find(|&(_, tipo)| match tipo {
            Tipo::MinaCobre => pendiente(Contador::ExtraidoCobre),
            Tipo::MinaEstano => pendiente(Contador::ExtraidoEstano),
            Tipo::MinaHierro => pendiente(Contador::ExtraidoHierro),
            _ => false,
        });
        if let Some((nodo, _)) = mina {
            if self.suya(t, i, "MarcarMina", Comando::MarcarPueblo { asentamiento: p, nodo }).aceptada() {
                self.t_().m.minas += 1;
            }
        }
    }

    fn aedas_en(&self, p: u64) -> usize {
        self.n.aedas().iter().filter(|a| a.en == Some(p as u32)).count()
    }

    fn tec_puerta(&mut self, t: Instante, i: usize, p: u64) {
        let heroe = self.bots[i].heroe;
        let actual = self.n.puerta_cerrada_a(p).unwrap_or_default();
        if let Some(&hasta) = self.t_().reabrir.get(&p) {
            if t < hasta {
                return;
            }
            self.t_().reabrir.remove(&p);
            if actual.contiene(Grupo::Aedas) {
                let cerrada_a = Grupos::de(actual.iter().filter(|&g| g != Grupo::Aedas));
                self.esperada(t, i, "AbrirPuertaAedas", Comando::FijarPuerta { heroe, asentamiento: p, cerrada_a });
            }
            return;
        }
        let dentro = self.aedas_en(p) as u64;
        if dentro == 0 || actual.contiene(Grupo::Aedas) || self.rng.por_debajo(100) >= PUERTA_AEDAS_PCT {
            return;
        }
        let cerrada_a = Grupos::de(actual.iter().chain([Grupo::Aedas]));
        if self.esperada(t, i, "CerrarPuertaAedas", Comando::FijarPuerta { heroe, asentamiento: p, cerrada_a }).aceptada() {
            let quedan = self.aedas_en(p) as u64;
            let x = self.t_();
            x.m.puertas_cerradas += 1;
            x.m.aedas_expulsados += dentro.saturating_sub(quedan);
            x.reabrir.insert(p, t + PUERTA_AEDAS_H * HORA);
        }
    }

    fn tec_comprar(&mut self, t: Instante, i: usize, p: u64, f: u32) {
        if self.aedas_en(p) == 0 {
            return;
        }
        let r = self.n.estado().reglas.economia.tecnologia.clone();
        let reveladas = self.n.tecnologia().de(&r, f).reveladas;
        let almacen = &self.n.estado().asentamientos[&p].economia.almacen;
        let pagable = reveladas.iter().find(|&x| r.orden_era(x) <= r.aedas.orden_era_maximo_venta && almacen.tiene(&[(Recurso::Oro, tecnologia::adopcion::precio_de_venta(&r, x))]));
        let Some(x) = pagable else {
            if !reveladas.is_empty() {
                self.t_().m.compra_sin_oro += 1;
            }
            return;
        };
        let heroe = self.bots[i].heroe;
        if self.esperada(t, i, "ComprarTecnologiaAeda", Comando::ComprarTecnologiaAeda { heroe, asentamiento: p, tecnologia: x }).aceptada() {
            let e = self.n.tecnologia();
            let bien = e.logro_cumplido(x) && e.conocida_desde(&r, x).is_some_and(|d| d <= t);
            let tt = self.t_();
            tt.m.compras += 1;
            tt.v.sin_logro += (!bien) as u64;
        }
    }

    fn tec_epicas(&mut self, t: Instante, i: usize, p: u64, f: u32, obras: bool) {
        let heroe = self.bots[i].heroe;
        let r = self.n.estado().reglas.economia.tecnologia.clone();
        let capitulo = |e: &tecnologia::Epica| r.def(e.tec).epica.as_ref().and_then(|d| d.capitulos.get(e.capitulo as usize)).filter(|c| c.hecho == tecnologia::datos::HechoEpico::Obra).and_then(|c| c.edificio);
        let aedas: Vec<(u32, bool, Option<Tipo>)> = self.n.residentes().de_plaza(p as u32).iter().filter(|a| a.faccion == f).map(|a| (a.id, a.epica.is_some(), a.epica.as_ref().and_then(capitulo))).collect();
        for (aeda, canta, obra) in aedas {
            if canta {
                let ultimo = self.n.residentes().get(aeda).and_then(|a| a.epica.as_ref()).map(|e| (e.tec, e.ultimo_hecho_en));
                let desde = self.t_().epicas_desde.get(&aeda).copied().unwrap_or(t).max(ultimo.and_then(|u| u.1).unwrap_or(Instante::MIN));
                let atascada = t - desde > ATASCADA_DIAS * DIA;
                if (atascada || self.rng.por_debajo(1000) < ABANDONO_POR_MIL) && self.esperada(t, i, "AbandonarEpica", Comando::AbandonarEpica { heroe, asentamiento: p, aeda }).aceptada() {
                    let x = self.t_();
                    x.m.epicas_abandonadas += 1;
                    x.epicas_desde.remove(&aeda);
                    if let (true, Some((tec, _))) = (atascada, ultimo) {
                        x.descartadas.insert((p, tec));
                        x.m.epicas_atascadas += 1;
                    }
                } else if let Some(tipo) = obra.filter(|_| obras) {
                    self.obra_de_epica(t, i, p, tipo);
                }
                continue;
            }
            let descartadas = &self.tec.as_ref().expect("batch tecnológico").descartadas;
            let elegida = self.n.epicas_posibles(f).iter().filter(|&x| !descartadas.contains(&(p, x))).min_by_key(|&x| (self.dificultad(t, p, &r, x), x));
            let Some(x) = elegida else { continue };
            if self.esperada(t, i, "EmpezarEpica", Comando::EmpezarEpica { heroe, asentamiento: p, aeda, tecnologia: x }).aceptada() {
                let tt = self.t_();
                tt.m.epicas_empezadas += 1;
                tt.epicas_desde.insert(aeda, t);
            }
        }
    }

    fn dificultad(&self, t: Instante, p: u64, r: &tecnologia::Reglas, x: TecId) -> u32 {
        use tecnologia::datos::HechoEpico::*;
        let obra = |tipo: Option<Tipo>| tipo.is_some_and(|tipo| self.comando_de_obra(t, p, tipo, self.siguiente_nivel(p, tipo)).is_some());
        r.def(x).epica.as_ref().map_or(u32::MAX, |e| {
            e.capitulos
                .iter()
                .map(|c| {
                    c.cantidad
                        * match c.hecho {
                            Obra if obra(c.edificio) => 0,
                            Adopcion | Batalla | Caravana => 1,
                            Obra | Ascenso | Defensa | Conquista => 3,
                        }
                })
                .sum()
        })
    }

    fn siguiente_nivel(&self, p: u64, tipo: Tipo) -> u8 {
        self.n.estado().asentamientos[&p].economia.edificios.iter().filter(|x| x.tipo == tipo).map(|x| x.nivel_interno + 1).max().unwrap_or(1)
    }

    fn obra_de_epica(&mut self, t: Instante, i: usize, p: u64, tipo: Tipo) {
        let objetivo = self.siguiente_nivel(p, tipo);
        if self.obra(t, i, p, tipo, objetivo, "ObraDeEpica") {
            self.t_().m.obras_epica += 1;
        }
    }

    fn obra(&mut self, t: Instante, i: usize, p: u64, tipo: Tipo, objetivo: u8, etiqueta: &'static str) -> bool {
        let Some(c) = self.comando_de_obra(t, p, tipo, objetivo) else { return false };
        let r = self.suya(t, i, etiqueta, c);
        if matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo == rechazos::OBRA_SIN_SITIO) {
            self.t_().sin_sitio.insert((p, tipo), t + DIA);
        }
        r.aceptada()
    }

    fn comando_de_obra(&self, t: Instante, p: u64, tipo: Tipo, objetivo: u8) -> Option<Comando> {
        if self.tec.as_ref()?.sin_sitio.get(&(p, tipo)).is_some_and(|&hasta| t < hasta) {
            return None;
        }
        let a = &self.n.estado().asentamientos[&p];
        let (f, nivel_plaza) = (a.faccion, a.economia.nivel_actual());
        let def = self.n.estado().reglas.economia.datos.catalogo.tipo(tipo);
        let adoptada = |x: &Option<String>| x.as_deref().is_none_or(|x| self.n.tiene_tecnologia(f, x));
        let ya = a.economia.edificios.iter().filter(|x| x.tipo == tipo).max_by_key(|x| x.nivel_interno).map(|x| (x.id, x.nivel_interno, x.activo() && x.mejora.is_none()));
        match ya {
            Some((edificio, nivel, true)) if nivel < objetivo => match def.nivel(nivel + 1).filter(|_| nivel < def.max_nivel_interno()) {
                Some(n) if n.requisito_nivel_asentamiento <= nivel_plaza && adoptada(&n.tecnologia) => Some(Comando::MejorarEdificio { asentamiento: p, edificio }),
                _ => None,
            },
            Some(_) => None,
            None if def.nivel_construccion <= nivel_plaza && adoptada(&def.tecnologia) && objetivo <= def.max_nivel_interno() => Some(Comando::AnadirEdificio { asentamiento: p, tipo }),
            None => None,
        }
    }

    fn tec_obras(&mut self, t: Instante, i: usize, p: u64, f: u32) {
        let r = self.n.estado().reglas.economia.tecnologia.clone();
        let e = self.n.tecnologia();
        let propias = e.de(&r, f);
        let mut pedidos: Vec<(Tipo, u8, u32)> = Vec::new();
        for x in 0..r.catalogo.len() as TecId {
            if propias.aparecidas.contiene(x) || !e.era_abierta(&r, x) {
                continue;
            }
            for c in &r.def(x).hito {
                match *c {
                    Condicion::Edificio { tipo, nivel } => pedidos.push((tipo, nivel, 0)),
                    Condicion::CapitalEnNivel { con, .. } => pedidos.push((con, 1, 0)),
                    Condicion::EdificioEnPlazaDeNivel { tipo, nivel_interno, nivel_plaza } => pedidos.push((tipo, nivel_interno, u32::from(nivel_plaza))),
                    Condicion::Tecnologia(_)
                    | Condicion::RecursoEnCapital(_)
                    | Condicion::YacimientoEnTerritorio(_)
                    | Condicion::EscuadrasVivas(_)
                    | Condicion::HeroesEnFaccion(_)
                    | Condicion::PlazaEnNivel(_)
                    | Condicion::NivelFaccion(_)
                    | Condicion::ColumnasEnMarcha(_) => {}
                }
            }
        }
        let nivel_capital = self.n.estado().asentamientos[&p].nivel_actual();
        for (tipo, nivel, nivel_plaza) in pedidos {
            if nivel_capital < nivel_plaza || self.n.plazas_de(f).any(|a| a.nivel_actual() >= nivel_plaza && a.economia.edificios.hay_activo_con_nivel(tipo, nivel)) {
                continue;
            }
            if self.obra(t, i, p, tipo, nivel, "ObraDeHito") {
                self.t_().m.obras_hito += 1;
                return;
            }
        }
    }

    pub(super) fn tec_rey_a_la_capital(&mut self, t: Instante, f: u32, rey: u64, capital: u64) {
        if self.t_().reyes.contains_key(&f) || self.bots.iter().any(|b| b.heroe == rey) {
            return;
        }
        let Some(Ubicacion::Asentamiento(q)) = self.n.heroe(rey).map(|h| h.heroe.presencia.ubicacion) else { return };
        if self.faccion_de_plaza(u64::from(q)) != Some(f) {
            return;
        }
        let cuenta = self.n.heroe(rey).map(|h| h.cuenta.clone()).unwrap_or_default();
        let c = if self.n.heroe(rey).is_some_and(|h| h.heroe.residencia == Some(Residencia::Asentamiento(q))) {
            Comando::SalirAlMundo { asentamiento: u64::from(q), heroe: rey, escuadras: vec![], carga: vec![] }
        } else {
            Comando::SalirDeAsentamiento { asentamiento: u64::from(q), heroe: rey }
        };
        self.segura(t, &cuenta, "ReySaleHaciaLaCapital", c);
        let Some(c) = self.n.heroe(rey).and_then(|h| h.columna) else { return };
        let destino = self.n.estado().asentamientos[&capital].posicion;
        if !self.orden(t, &cuenta, "ReyMarchaALaCapital", Comando::MarcharA { ejercito: c, destino }).aceptada() {
            return;
        }
        let llega = self.n.ejercito(c).and_then(|e| e.plan.fin()).unwrap_or(t).max(t + 1);
        let x = self.t_();
        x.reyes.insert(f, rey);
        x.m.reyes_salen += 1;
        self.programar(llega, Accion::Rey { faccion: f });
    }

    pub(super) fn tec_rey_llega(&mut self, t: Instante, f: u32) {
        let Some(rey) = self.t_().reyes.remove(&f) else { return };
        let (Some(capital), Some(c)) = (self.n.capital_de(f), self.n.heroe(rey).and_then(|h| h.columna)) else { return };
        let Some(e) = self.n.ejercito(c) else { return };
        if let Some(fin) = e.plan.fin().filter(|&x| x > t) {
            self.t_().reyes.insert(f, rey);
            return self.programar(fin, Accion::Rey { faccion: f });
        }
        let destino = self.n.estado().asentamientos[&capital].posicion;
        let cuenta = self.n.heroe(rey).map(|h| h.cuenta.clone()).unwrap_or_default();
        let radio = self.n.estado().reglas.economia.militar.movimiento.radio_puerta + self.n.radio_de_plaza(&self.n.estado().asentamientos[&capital]);
        if e.posicion_en(t).dist(destino) > radio {
            if self.orden(t, &cuenta, "ReyMarchaALaCapital", Comando::MarcharA { ejercito: c, destino }).aceptada() {
                let llega = self.n.ejercito(c).and_then(|e| e.plan.fin()).unwrap_or(t).max(t + 1);
                self.t_().reyes.insert(f, rey);
                self.programar(llega, Accion::Rey { faccion: f });
            }
            return;
        }
        if self.orden(t, &cuenta, "ReyEntraEnLaCapital", Comando::EntrarEnAsentamiento { asentamiento: capital, heroe: rey }).aceptada() {
            self.t_().m.reyes_llegan += 1;
            self.adoptar(t, capital);
        }
    }

    fn cita_buscador(&mut self, t: Instante, k: usize) {
        let x = &mut self.t_().buscadores[k];
        x.cita += 1;
        let cita = x.cita;
        self.programar(t, Accion::Buscador { k, cita });
    }

    pub(super) fn tec_buscador(&mut self, t: Instante, k: usize, cita: u32) {
        if self.t_().buscadores[k].cita != cita {
            return;
        }
        let heroe = self.t_().buscadores[k].heroe;
        match self.n.heroe(heroe).map(|h| h.heroe.presencia.ubicacion) {
            Some(Ubicacion::Mercenarios(_)) => self.buscador_en_campamento(t, k),
            Some(Ubicacion::Columna(c)) => self.buscador_en_columna(t, k, c),
            _ => self.cita_buscador(t + HORA, k),
        }
    }

    fn alijo_cercano(&self, k: usize, desde: Punto) -> Option<u32> {
        let b = &self.tec.as_ref()?.buscadores[k];
        let abiertos = &self.n.heroe(b.heroe)?.alijos_abiertos;
        (0..self.n.alijos_del_artefacto())
            .filter(|i| !abiertos.contains(i) && !b.saltados.contains(i))
            .filter_map(|i| Some((self.n.alijo(i)?.posicion.dist(desde), i)))
            .filter(|&(d, _)| d <= RADIO_ALIJOS)
            .min()
            .map(|(_, i)| i)
    }

    fn buscador_en_campamento(&mut self, t: Instante, k: usize) {
        let b = self.t_().buscadores[k].clone();
        let heroe = b.heroe;
        if self.n.heroe(heroe).is_some_and(|h| !h.carro.is_empty()) {
            self.orden(t, &b.cuenta, "VaciarCarro", Comando::VaciarCarro { heroe });
        }
        if self.n.heroe(heroe).is_some_and(|h| h.almacen_personal.get(&Recurso::Oro).is_some_and(|&o| o > 0)) {
            for tropa in self.n.tropas_del_campamento(b.campamento).unwrap_or_default() {
                let r = self.orden(t, &b.cuenta, "ReclutarEnCampamento", Comando::ReclutarEnCampamento { heroe, tropa, pagar_con: PagarCon::AlmacenPersonal });
                if r.aceptada() {
                    self.t_().m.reclutas_campamento += 1;
                }
                if !matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo != rechazos::MERCENARIOS_SIN_ORO) {
                    break;
                }
            }
        }
        let Some(puerta) = self.n.puerta_de_campamento(b.campamento) else { return };
        let Some(alijo) = self.alijo_cercano(k, puerta) else { return self.cita_buscador(t + DIA, k) };
        let r = self.segura(t, &b.cuenta, "SalirDelCampamento", Comando::SalirDelCampamento { campamento: b.campamento, heroe, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return self.cita_buscador(t + DESCANSO_BUSCADOR_H * HORA, k) };
        self.t_().buscadores[k].en_salida = 0;
        self.buscador_ir(t, k, c, Some(alijo));
    }

    fn buscador_ir(&mut self, t: Instante, k: usize, c: u64, destino: Option<u32>) {
        let b = self.t_().buscadores[k].clone();
        let Some(punto) = (match destino {
            Some(a) => self.n.alijo(a).map(|x| x.posicion),
            None => self.n.puerta_de_campamento(b.campamento),
        }) else {
            return;
        };
        let r = self.orden(t, &b.cuenta, "MarcharA", Comando::MarcharA { ejercito: c, destino: punto });
        let llega = match r.resultado {
            Resultado::Aceptada => self.n.ejercito(c).and_then(|e| e.plan.fin()).unwrap_or(t),
            Resultado::SinCambios => t,
            _ => {
                return match destino {
                    Some(a) => {
                        self.t_().buscadores[k].saltados.insert(a);
                        self.t_().m.alijos_inalcanzables += 1;
                        self.buscador_ir(t, k, c, None)
                    }
                    None => self.cita_buscador(t + DIA, k),
                };
            }
        };
        self.t_().buscadores[k].destino = destino;
        self.cita_buscador(llega.max(t + 1), k);
    }

    fn buscador_en_columna(&mut self, t: Instante, k: usize, c: u64) {
        let b = self.t_().buscadores[k].clone();
        if let Some(fin) = self.n.ejercito(c).and_then(|e| e.plan.fin()).filter(|&f| f > t) {
            return self.cita_buscador(fin, k);
        }
        let aqui = self.n.ejercito(c).map_or_else(Punto::default, |e| e.posicion_en(t));
        let Some(a) = b.destino else {
            self.segura(t, &b.cuenta, "EntrarEnCampamento", Comando::EntrarEnCampamento { campamento: b.campamento, heroe: b.heroe });
            return self.cita_buscador(t + DESCANSO_BUSCADOR_H * HORA, k);
        };
        let radio = self.n.estado().reglas.economia.militar.movimiento.radio_puerta;
        if self.n.alijo(a).is_some_and(|x| x.posicion.dist(aqui) <= radio) {
            let r = self.segura(t, &b.cuenta, "AbrirAlijo", Comando::AbrirAlijo { heroe: b.heroe, alijo: a });
            if r.aceptada() && self.rng.por_debajo(100) < REINTENTO_PCT {
                let v = self.n.version();
                let r = self.orden(t, &b.cuenta, "AbrirAlijoOtraVez", Comando::AbrirAlijo { heroe: b.heroe, alijo: a });
                let bien = matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo == rechazos::ALIJO_YA_ABIERTO) && self.n.version() == v;
                let x = self.t_();
                x.m.reintentos += 1;
                x.v.alijo += (!bien) as u64;
            }
        } else {
            self.t_().buscadores[k].saltados.insert(a);
            self.t_().m.alijos_inalcanzables += 1;
        }
        let sigue = {
            let x = &mut self.t_().buscadores[k];
            x.en_salida += 1;
            x.en_salida < ALIJOS_POR_SALIDA
        };
        let otro = if sigue { self.alijo_cercano(k, aqui) } else { None };
        self.buscador_ir(t, k, c, otro);
    }

    pub(super) fn tec_vigilar(&mut self, t: Instante) {
        let (n, Some(tec)) = (&self.n, self.tec.as_mut()) else { return };
        let r = &n.estado().reglas.economia.tecnologia;
        let e = n.tecnologia();
        let v = &mut tec.v;
        if let Some(a) = &tec.previo {
            for c in Contador::TODOS {
                v.contador += (e.contador(c) < a.contadores[c.indice()]) as u64;
            }
            for (x, d) in r.catalogo.iter().enumerate() {
                if d.logro.is_none() {
                    continue;
                }
                let tec_id = x as tecnologia::TecId;
                let sin_cifra = r.por_plazas.contiene(tec_id) && e.ciudades[usize::from(d.era)].is_none();
                let cumple = !sin_cifra && e.partes_del_logro(r, tec_id).all(|(c, umbral)| e.contador(c) >= umbral);
                v.logro += match (a.logros[x], e.logros[x]) {
                    (Some(x0), Some(x1)) => x0 != x1,
                    (Some(_), None) => true,
                    (None, Some(en)) => en < a.t || en > t || !cumple,
                    (None, None) => cumple,
                } as u64;
            }
            if e.era != a.era {
                let era = &r.eras[a.era as usize];
                let bien = e.era == a.era + 1 && e.era_desde >= a.era_desde + era.minimo && e.era_desde <= a.era_desde + era.plazo && (a.t..=t).contains(&e.era_desde);
                v.era += (!bien) as u64;
            }
            v.itinerantes += (n.aedas().len() < a.itinerantes) as u64;
        }
        if (e.era as usize) + 1 < r.eras.len() {
            let era = &r.eras[e.era as usize];
            v.era += (t > e.era_desde + era.plazo) as u64;
            let mut ultimo = Some(e.era_desde);
            for (x, _) in r.catalogo.iter().enumerate().filter(|(_, d)| d.era == e.era && d.logro.is_some()) {
                ultimo = ultimo.zip(e.logros[x]).map(|(u, l)| u.max(l));
            }
            if let Some(u) = ultimo {
                v.era += (t > u.max(e.era_desde + era.minimo)) as u64;
            }
        }
        for tf in e.por_faccion.values() {
            v.adoptadas += (tf.adoptadas.iter().any(|x| !tf.aparecidas.contiene(x)) || tf.reveladas.iter().any(|x| tf.aparecidas.contiene(x))) as u64;
            for x in tf.aparecidas.iter().filter(|&x| !r.def(x).de_arranque) {
                v.sin_logro += (!e.logro_cumplido(x)) as u64;
                v.era_cerrada += (!e.era_abierta(r, x)) as u64;
            }
        }
        let pr = &n.estado().reglas.economia.politica;
        for a in n.aedas() {
            if let Some(p) = a.en {
                v.puerta += (!n.estado().asentamientos.get(&u64::from(p)).is_some_and(|x| x.puerta.admite_aedas(pr))) as u64;
            }
        }
        let mut cantadas = BTreeSet::new();
        for a in &n.residentes().aedas {
            if let Some(ep) = &a.epica {
                v.epica += (!cantadas.insert((a.faccion, ep.tec)) || e.de(r, a.faccion).aparecidas.contiene(ep.tec)) as u64;
            }
        }
        tec.previo = Some(Previo { t, contadores: e.contadores, logros: e.logros.clone(), era: e.era, era_desde: e.era_desde, itinerantes: n.aedas().len() });
    }

    pub(super) fn tec_hecho(&mut self, codigo: &str, t: Instante, datos: &[(&'static str, i64)], valores: &[(&'static str, Dato)]) {
        let (n, Some(x)) = (&self.n, self.tec.as_mut()) else { return };
        let dato = |k: &str| datos.iter().find(|(c, _)| *c == k).map(|&(_, v)| v);
        let texto = |k: &str| valores.iter().find_map(|(c, d)| match d {
            Dato::Texto(s) if *c == k => Some(s.clone()),
            _ => None,
        });
        let r = &n.estado().reglas.economia.tecnologia;
        let d = match codigo {
            "combate.resuelto" => Delta::uno(Contador::BatallasLibradas),
            "combate.encuentro" => Delta::uno(Contador::BatallasCampoAbierto),
            "combate.caravana_interceptada" | "bandidos.caravana_interceptada" => Delta::uno(Contador::CaravanasDestruidasOCapturadas),
            "combate.campamento_destruido" | "bandidos.campamento_vencido" => Delta::uno(Contador::BandidosCampamentosDestruidos),
            "combate.asedio_conquista" | "combate.asedio_resistido" => cont::asedio(codigo == "combate.asedio_conquista", dato("poderAtacante").is_some(), false, dato("murallaCompleta") == Some(1)),
            "comercio.caravana_animal_comprado" => Delta::uno(Contador::AnimalesComprados),
            "tropas.reclutadas" | "mercenarios.reclutado" => match dato("tropa").and_then(|i| TROPAS.get(i as usize)) {
                Some(&tropa) => {
                    let soldados = dato(if codigo == "tropas.reclutadas" { "reclutados" } else { "cantidad" }).unwrap_or(0).max(0) as u64;
                    if codigo == "mercenarios.reclutado" {
                        x.m.reclutados_campamento += soldados;
                    }
                    cont::reclutamiento(tropa.nombre(), n.estado().reglas.economia.militar.tropas.tropa(tropa).edificio, soldados, dato("nueva") == Some(1))
                }
                None => Delta::default(),
            },
            _ => Delta::default(),
        };
        for (c, k) in d.iter() {
            x.esperado[c.indice()] += k;
        }
        match codigo {
            "era.comienza" => {
                let orden = dato("orden").unwrap_or(0) as u32;
                if let Some(k) = r.eras.iter().position(|e| e.orden == orden) {
                    x.era_hechos = k as u8;
                }
                x.m.eras.push((t, orden, dato("porPlazo") == Some(1)));
            }
            "tecnologia.aparece" | "aedas.venta" | "aedas.epica_tecnologia" => {
                if let Some(tt) = texto("tecnologia").and_then(|s| r.buscar(&s)) {
                    x.m.aparecidas_por[match codigo {
                        "tecnologia.aparece" => 0,
                        "aedas.venta" => 1,
                        _ => 2,
                    }] += 1;
                    x.v.era_cerrada += (r.orden_era(tt) > r.eras[x.era_hechos as usize].orden) as u64;
                    x.v.sin_logro += (!n.tecnologia().logros[tt as usize].is_some_and(|en| en <= t)) as u64;
                }
                if codigo == "aedas.venta" {
                    x.m.compras_oro += dato("precio").unwrap_or(0);
                }
            }
            "alijo.abierto" => {
                let par = (dato("heroe").unwrap_or(0) as u64, texto("alijo").unwrap_or_default());
                x.v.alijo += (!x.abiertos.insert(par) || dato("cargado") > dato("cantidad")) as u64;
                x.m.alijos_abiertos += 1;
                if texto("recurso").as_deref() == Some("oro") {
                    x.m.alijos_oro += dato("cantidad").unwrap_or(0);
                }
                x.m.alijos_cargado += dato("cargado").unwrap_or(0);
            }
            "tecnologia.adoptada" => x.m.adopciones += 1,
            "aedas.revela" => x.m.revelaciones += 1,
            "aedas.canta_descubrimiento" => x.m.cantos += 1,
            "aedas.residente_llega" => x.m.residentes_llegan += 1,
            "aedas.residente_se_va" => x.m.residentes_se_van += 1,
            "aedas.epica_capitulo" => x.m.capitulos += 1,
            "aedas.epica_cumplida" => x.m.epicas_cumplidas += 1,
            "aedas.epica_abandonada" => *x.m.epicas_perdidas.entry(texto("motivo").unwrap_or_default()).or_insert(0) += 1,
            _ => {}
        }
    }

    pub(super) fn tec_observar(&mut self, t: Instante) {
        let (n, Some(x)) = (&self.n, self.tec.as_mut()) else { return };
        let e = n.tecnologia();
        for c in DE_HECHOS {
            let i = c.indice();
            x.v.doble += (e.contadores[i].wrapping_sub(x.real_antes[i]) != x.esperado[i].wrapping_sub(x.esperado_antes[i])) as u64;
        }
        let tramo = |c: Contador| e.contadores[c.indice()].wrapping_sub(x.real_antes[c.indice()]);
        x.v.doble += (tramo(Contador::BatallasConHoplitas) > tramo(Contador::BatallasLibradas)) as u64;
        x.v.doble += (tramo(Contador::AsediosResistidosConResidentes) > tramo(Contador::AsediosResistidosEnCombate)) as u64;
        (x.real_antes, x.esperado_antes) = (e.contadores, x.esperado);
        if t % DIA < OBSERVAR_MIN * MIN || t >= self.fin {
            let r = &n.estado().reglas.economia.tecnologia;
            let suma = |f: &dyn Fn(&tecnologia::TecnologiasFaccion) -> usize| n.facciones().map(|g| f(&e.de(r, g.id))).sum::<usize>();
            x.muestras.push(MuestraTec {
                dia: (t / DIA) as u32,
                era: e.era,
                logros: e.logros.iter().flatten().count(),
                aparecidas: suma(&|tf| tf.aparecidas.iter().filter(|&y| !r.def(y).de_arranque).count()),
                adoptadas: suma(&|tf| tf.adoptadas.iter().filter(|&y| !r.def(y).de_arranque).count()),
                reveladas: suma(&|tf| tf.reveladas.len()),
                itinerantes: n.aedas().len(),
                residentes: n.residentes().aedas.len(),
                epicas: n.residentes().aedas.iter().filter(|a| a.epica.is_some()).count(),
            });
        }
    }

    pub(super) fn tec_final(&mut self) {
        let mut guardada: Vec<pb::EventoDominio> = Vec::new();
        let mut desde = 0;
        loop {
            let (tx, rx) = std::sync::mpsc::channel();
            self.n.pedir_cronica(pb::PedirCronica { peticion_id: "batch".into(), desde_version: Some(desde), hasta_version: None, limite: 1_000 }, Box::new(move |c| drop(tx.send(c))));
            let Ok(p) = rx.recv() else { break };
            guardada.extend(p.entradas.iter().cloned());
            match p.entradas.last() {
                Some(u) if p.mas_recientes => desde = u.version + 1,
                _ => break,
            }
        }
        let x = self.t_();
        let distintas = guardada.iter().zip(&x.emitida).filter(|(a, b)| a != b).count() + guardada.len().abs_diff(x.emitida.len());
        x.v.cronica += distintas as u64;
        x.m.cronica = (x.emitida.len(), guardada.len());
    }

    pub(super) fn tec_ida_y_vuelta(&mut self) {
        let antes = self.n.hash_estado();
        let Some(dir) = self.dir_foto.clone() else { return };
        let apagado = self.n.apagar();
        self.n.foto_ahora();
        self.n.esperar_fotos();
        let rehecho = apagado.and_then(|()| Nucleo::con_persistencia(self.arranque(), &dir, config()));
        let Ok(n) = rehecho else {
            self.militares.foto += 1;
            return;
        };
        let despues = n.hash_estado();
        self.militares.foto += (antes != despues) as u64;
        self.foto = Some((antes, despues));
        self.visto = n.version();
        self.eventos_previos += self.n.metricas().eventos;
        self.n = n;
    }
}

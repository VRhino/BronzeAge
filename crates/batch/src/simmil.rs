use crate::auditmil::{self, Antes, ViolacionesCombate};
use crate::auditoria::{auditar_cola, auditar_contenedores, Violaciones};
use crate::comida;
use crate::geo::{Cargado, Geo};
use crate::sim::{ANILLO_CAMPAMENTO, ANILLO_PLAZA, VELOCIDAD, VIVERES};
use crate::simcom::{sitio, Cuenta};
use asentamiento::catalogo::Tipo;
use asentamiento::pueblos::Cultivo;
use asentamiento::recurso::N;
use asentamiento::{Cargo, Costo, Recurso};
use base::{Instante, Punto, Rng, MS_POR_MINUTO};
use comercio::caravana::{Animal, EstadoCaravana, TipoCaravana, TipoCarro};
use militar::catalogo::{Tropa, TROPAS};
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::Lugar;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::inspeccion::{Contenido, Objetivo};
use militar::presencia::Ubicacion;
use nucleo::{Ajustes, Arranque, Carga, Cerco, Comando, FinDeAsalto, Nucleo, ObjetivoAtaque, Peticion, Reglas, Relacion, Resultado, SucesoMilitar};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(crate) mod pol;
pub(crate) mod tec;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;
const DIA: i64 = 24 * HORA;

pub const PLAZAS_POR_FACCION: u32 = 3;
pub const NIVEL_FACCION: u32 = 8;
pub const TURNO_MIN: i64 = 15;
pub const OBSERVAR_MIN: i64 = 30;
pub const BELICOSA_PCT: u64 = 60;
pub const CONVOCA_PCT: u64 = 50;
pub const SE_UNE_PCT: u64 = 50;
pub const TEMERARIO_PCT: u64 = 25;
pub const VOLVER_VIVERES_PCT: i64 = 35;
pub const OBJETIVOS_POR_SALIDA: u32 = 3;
pub const RADIO_CAMPANA: i64 = 160_000;
pub const RADIO_EXPLORACION: i64 = 120_000;
pub const MARGEN_ASEDIO_PCT: i64 = 110;
pub const RADIO_BANDIDOS: i64 = 60_000;
pub const BANDIDOS_CADA_H: i64 = 12;
pub const INTENTOS_DE_RECLUTAR: usize = 3;
pub const ESCUADRAS_POR_PAPEL: [usize; 4] = [4, 4, 2, 1];
pub const PASO_ALCANCE: i64 = 2_000;
pub const DESCARTE_H: i64 = 6;
pub const SAQUEO_MINIMO: i64 = 50_000;
pub const DESCANSO_MIN: i64 = 90;
pub const CARAVANA_CADA_H: i64 = 4;
pub const TRIGO_DE_CAMPANA: i64 = 60_000;
pub const CARGA_DE_CARAVANA: i64 = 30_000;
pub const CORREDOR_CARAVANA: i64 = 20_000;
pub const TRIGO_DE_CERCO: i64 = 2_000_000;
pub const BRECHAS_DE_RESERVA: i64 = 2;
pub const VOLVER_AL_ASALTO_H: i64 = 12;
pub const MARGEN_DE_VIVERES_H: i64 = 24;
pub const VIAJE_MINIMO_H: i64 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rol {
    Guardian,
    Capitan,
    Cazador,
    Intendente,
}

impl Rol {
    pub fn nombre(self) -> &'static str {
        match self {
            Rol::Guardian => "guardián",
            Rol::Capitan => "capitán",
            Rol::Cazador => "cazador",
            Rol::Intendente => "intendente",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meta {
    Atacar(ObjetivoAtaque),
    Cercar(u64),
    Abastecer(u64),
    Reforzar(u64),
    Explorar,
    Pueblo(u64),
    Avanzada(u64),
    Aparcar { caravana: u64, plaza: u64 },
    Casa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tarea {
    Libre,
    Ir(Meta),
    Persiguiendo(Objetivo),
}

#[derive(Clone, Debug)]
pub struct Bot {
    pub heroe: u64,
    pub cuenta: String,
    pub faccion: u32,
    pub plaza: u64,
    pub rol: Rol,
    pub temerario: bool,
    tarea: Tarea,
    cita: u32,
    objetivos: u32,
    convocatoria: Option<(u64, Instante)>,
    batida: Option<u64>,
    proxima_salida: Instante,
    ultimo_temerario: Instante,
    ultimo_bandido: Instante,
    proxima_caravana: Instante,
    proximo_reclutamiento: Instante,
    adjunta: bool,
    descartadas: BTreeMap<u64, Instante>,
}

#[derive(Clone, Copy, Debug)]
enum Accion {
    Turno { bot: usize, cita: Option<u32> },
    Observar,
    Foto,
    AntesDelAsedio { cerco: u64 },
    FinDelAsedio { cerco: u64 },
    Elegir { bot: usize, columna: u64, plaza: u64, cerco: u64 },
    Diplomacia { faccion: u32 },
    Colonos,
    Refundar { tarea: usize },
    Buscador { k: usize, cita: u32 },
    Rey { faccion: u32 },
}

struct AsedioAbierto {
    bot: usize,
    plaza: u64,
    antes: Option<Antes>,
    recursos: auditmil::Asalto,
}

#[derive(Clone, Copy, Debug)]
pub struct Combate {
    pub tipo: &'static str,
    pub gana_atacante: bool,
    pub poder_a: i64,
    pub poder_d: i64,
    pub t: Instante,
}

pub const TIPOS: [&str; 8] = ["columna", "caravana", "campamento", "asedio", "pueblo", "avanzada", "cerco", "acoso"];

#[derive(Clone, Copy, Debug, Default)]
pub struct ViolacionesMilitares {
    pub experiencia: u64,
    pub hambre: u64,
    pub herido: u64,
    pub batalla: u64,
    pub reposicion: u64,
    pub ruina: u64,
    pub foto: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Medidas {
    pub combates: Vec<Combate>,
    pub bajas_por_tropa: BTreeMap<Tropa, i64>,
    pub desertores_por_tropa: BTreeMap<Tropa, i64>,
    pub desertores_columna: i64,
    pub desertores_guarnicion: i64,
    pub heridos: u64,
    pub ms_herido: i64,
    pub asaltos: Vec<(bool, bool, i64)>,
    pub asaltos_resistidos: [u64; 2],
    pub carros_perdidos_adjuntas: i64,
    pub saqueado_de_pueblos: i64,
    pub monedas_por_heroe: Vec<i64>,
    pub conquistas: Vec<(Instante, u64, u32, u32, bool)>,
    pub ruinas: Vec<(Instante, u64)>,
    pub murallas_danadas: BTreeMap<u64, (Instante, Option<Instante>)>,
    reponiendo: BTreeMap<u64, VecDeque<(Instante, i64)>>,
    pub reposiciones_pueblo: Vec<i64>,
    reponiendo_avanzada: BTreeMap<u64, VecDeque<(Instante, i64)>>,
    pub reposiciones_avanzada: Vec<i64>,
    pub gasto: BTreeMap<(&'static str, Recurso), i64>,
    pub trigo_a_viveres: i64,
    pub chatarra_generada: i64,
    pub cercos_descartados: u64,
    pub cercos_acabados: [u64; 8],
    pub ataques_solos: u64,
    pub unidos_a_caravanas: u64,
    pub batidas: u64,
    pub escoltas_de_carros: u64,
    pub acosos_por_defensa: [[u64; 2]; 3],
    pub persecuciones_sin_alcance: u64,
    pub reclutados_por_tropa: BTreeMap<Tropa, i64>,
    pub hechos: BTreeMap<String, u64>,
    pub adopcion_rey_fuera: u64,
    pub adopcion_rey_bot: u64,
    pub adopcion_sin_tarifa: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Muestra {
    pub dia: u32,
    pub soldados: i64,
    pub en_columna: i64,
    pub en_guarnicion: i64,
    pub columnas_en_el_mapa: usize,
    pub plazas: usize,
    pub facciones_vivas: usize,
    pub guerras: usize,
    pub heroes_exiliados: usize,
    pub bandidos: usize,
    pub nivel_heroe: [u32; 3],
    pub liderazgo_mediano: i64,
    pub escuadras_por_heroe: usize,
}

fn cuantiles<T: Copy + Ord + Default>(v: &mut [T]) -> [T; 3] {
    v.sort_unstable();
    match v.len() {
        0 => [T::default(); 3],
        n => [v[n / 2], v[n * 9 / 10], v[n - 1]],
    }
}

pub struct Corrida {
    pub nucleo: Nucleo,
    pub bots: Vec<Bot>,
    pub facciones: u32,
    pub belicosas: BTreeSet<u32>,
    pub plazas: Vec<u64>,
    pub ordenes: BTreeMap<&'static str, Cuenta>,
    pub medidas: Medidas,
    pub muestras: Vec<Muestra>,
    pub violaciones: Violaciones,
    pub combate: ViolacionesCombate,
    pub militares: ViolacionesMilitares,
    pub inesperadas: BTreeMap<(&'static str, &'static str), u64>,
    pub foto: Option<([u8; 32], [u8; 32])>,
    pub eventos: u64,
    pub pared: Duration,
    pub pol: Option<pol::Pol>,
    pub tec: Option<tec::Tec>,
}

struct Sim<'a> {
    n: Nucleo,
    c: &'a Cargado,
    geo: &'a Geo,
    semilla: u64,
    rng: Rng,
    fin: Instante,
    cola: BinaryHeap<Reverse<(Instante, bool, usize)>>,
    acciones: Vec<Accion>,
    bots: Vec<Bot>,
    de_plaza: BTreeMap<u64, Vec<usize>>,
    facciones: u32,
    belicosas: BTreeSet<u32>,
    visto: u64,
    ordenes: BTreeMap<&'static str, Cuenta>,
    medidas: Medidas,
    muestras: Vec<Muestra>,
    contador: u64,
    violaciones: Violaciones,
    combate: ViolacionesCombate,
    militares: ViolacionesMilitares,
    inesperadas: BTreeMap<(&'static str, &'static str), u64>,
    experiencia: BTreeMap<u64, (i64, u8)>,
    experiencia_heroe: BTreeMap<u64, i64>,
    foto: Option<([u8; 32], [u8; 32])>,
    dir_foto: Option<PathBuf>,
    eventos_previos: u64,
    asedios: BTreeMap<u64, AsedioAbierto>,
    pol: Option<pol::Pol>,
    tec: Option<tec::Tec>,
}

fn arranque(c: &Cargado, semilla: u64, sin_nobleza: bool, escala_logros: u64) -> Arranque {
    let mut reglas = Reglas::default();
    if sin_nobleza {
        std::sync::Arc::make_mut(&mut reglas.economia.datos).poblacion.min_ciudadanos_nobleza = u32::MAX;
    }
    if escala_logros > 1 {
        tec::escalar_logros(std::sync::Arc::make_mut(&mut reglas.economia.tecnologia), escala_logros);
    }
    Arranque {
        reglas,
        ajustes: Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() },
        semilla,
        inicio: 0,
        rutas: c.rutas.clone(),
        mundo_hash: c.mundo.hash().into(),
        mundo: Some(c.mundo.clone()),
    }
}

pub fn simular(c: &Cargado, geo: &Geo, plazas: u32, dias: u32, semilla: u64, foto: bool) -> Corrida {
    simular_con(c, geo, plazas, dias, semilla, foto, None, None)
}

pub fn simular_politica(c: &Cargado, geo: &Geo, plazas: u32, dias: u32, semilla: u64, foto: bool, ajustes: pol::Ajustes) -> Corrida {
    simular_con(c, geo, plazas, dias, semilla, foto, Some(ajustes), None)
}

pub fn simular_tecnologia(c: &Cargado, geo: &Geo, plazas: u32, dias: u32, semilla: u64, foto: bool, ajustes: tec::Ajustes) -> Corrida {
    simular_con(c, geo, plazas, dias, semilla, foto, Some(pol::Ajustes::default()), Some(ajustes))
}

#[allow(clippy::too_many_arguments)]
fn simular_con(c: &Cargado, geo: &Geo, plazas: u32, dias: u32, semilla: u64, foto: bool, politica: Option<pol::Ajustes>, tecnologia: Option<tec::Ajustes>) -> Corrida {
    let t0 = Instant::now();
    let sin_nobleza = politica.is_some_and(|a| !a.nobleza);
    let escala = tecnologia.map_or(1, |a| a.escala_logros);
    let (n, dir_foto) = match tecnologia {
        Some(_) => {
            let dir = dir_temporal("batch-tecnologia");
            (Nucleo::con_persistencia(arranque(c, semilla, sin_nobleza, escala), &dir, tec::config()).expect("núcleo persistente del batch tecnológico"), Some(dir))
        }
        None => (Nucleo::nuevo(arranque(c, semilla, sin_nobleza, escala)), None),
    };
    let mut s = Sim {
        n,
        c,
        geo,
        semilla,
        rng: Rng::derivado(semilla, if politica.is_some() { "batch-politica" } else { "batch-militar" }),
        fin: dias as i64 * DIA,
        cola: BinaryHeap::new(),
        acciones: Vec::new(),
        bots: Vec::new(),
        de_plaza: BTreeMap::new(),
        facciones: 0,
        belicosas: BTreeSet::new(),
        visto: 0,
        ordenes: BTreeMap::new(),
        medidas: Medidas::default(),
        muestras: Vec::new(),
        contador: 0,
        violaciones: Violaciones::default(),
        combate: ViolacionesCombate::default(),
        militares: ViolacionesMilitares::default(),
        inesperadas: BTreeMap::new(),
        experiencia: BTreeMap::new(),
        experiencia_heroe: BTreeMap::new(),
        foto: None,
        dir_foto,
        eventos_previos: 0,
        asedios: BTreeMap::new(),
        pol: politica.map(pol::Pol::nuevo),
        tec: tecnologia.map(tec::Tec::nuevo),
    };
    s.fundar_todas(plazas);
    s.arrancar(foto);
    s.correr();
    if let Some(dir) = s.dir_foto.take() {
        s.n.apagar().ok();
        std::fs::remove_dir_all(dir).ok();
    }
    let eventos = s.eventos_previos + s.n.metricas().eventos;
    Corrida {
        plazas: s.de_plaza.keys().copied().collect(),
        nucleo: s.n,
        bots: s.bots,
        facciones: s.facciones,
        belicosas: s.belicosas,
        ordenes: s.ordenes,
        medidas: s.medidas,
        muestras: s.muestras,
        violaciones: s.violaciones,
        combate: s.combate,
        militares: s.militares,
        inesperadas: s.inesperadas,
        foto: s.foto,
        eventos,
        pared: t0.elapsed(),
        pol: s.pol,
        tec: s.tec,
    }
}

fn dir_temporal(prefijo: &str) -> PathBuf {
    static K: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let k = K.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("{prefijo}-{}-{k}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    dir
}

fn jugador(f: u32) -> String {
    format!("f{f}")
}

impl Sim<'_> {
    fn programar(&mut self, t: Instante, a: Accion) {
        if t <= self.fin {
            self.acciones.push(a);
            self.cola.push(Reverse((t, !matches!(a, Accion::FinDelAsedio { .. }), self.acciones.len() - 1)));
        }
    }

    fn orden(&mut self, t: Instante, actor: &str, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        self.contador += 1;
        let p = Peticion::nueva(actor, &format!("m{}", self.contador), c);
        let p = if actor == "admin" { p.de_admin() } else { p };
        let r = self.n.aplicar_en(t, p);
        let cuenta = self.ordenes.entry(etiqueta).or_default();
        match &r.resultado {
            Resultado::Aceptada => cuenta.aceptadas += 1,
            Resultado::SinCambios => cuenta.sin_cambios += 1,
            Resultado::Rechazada { codigo, .. } => *cuenta.rechazos.entry(codigo).or_insert(0) += 1,
            Resultado::Duplicada => unreachable!("los ids de petición no se repiten"),
        }
        if self.tec.is_some() {
            self.tec_vigilar(t);
        }
        r
    }

    fn admin(&mut self, t: Instante, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        self.orden(t, "admin", etiqueta, c)
    }

    fn suya(&mut self, t: Instante, i: usize, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        let cuenta = self.bots[i].cuenta.clone();
        self.orden(t, &cuenta, etiqueta, c)
    }

    fn esperada(&mut self, t: Instante, i: usize, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        let cuenta = self.bots[i].cuenta.clone();
        self.segura(t, &cuenta, etiqueta, c)
    }

    fn segura(&mut self, t: Instante, cuenta: &str, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        let r = self.orden(t, cuenta, etiqueta, c);
        if let Resultado::Rechazada { codigo, .. } = &r.resultado {
            *self.inesperadas.entry((etiqueta, *codigo)).or_insert(0) += 1;
        }
        r
    }

    fn con_gasto(&mut self, t: Instante, i: usize, plaza: u64, etiqueta: &'static str, c: Comando) -> nucleo::Respuesta {
        let antes = self.almacen(plaza);
        let r = self.suya(t, i, etiqueta, c);
        if r.aceptada() {
            let despues = self.almacen(plaza);
            for (k, (&a, &d)) in antes.iter().zip(despues.iter()).enumerate() {
                if a > d {
                    *self.medidas.gasto.entry((etiqueta, asentamiento::recurso::TODOS[k])).or_insert(0) += a - d;
                }
            }
        }
        r
    }

    fn almacen(&self, plaza: u64) -> [i64; N] {
        self.n.estado().asentamientos.get(&plaza).map_or([0; N], |a| *a.economia.almacen.partes().0)
    }

    fn fundar_todas(&mut self, plazas: u32) {
        self.facciones = plazas.div_ceil(PLAZAS_POR_FACCION);
        let mut propias: Vec<Vec<u64>> = vec![Vec::new(); self.facciones as usize];
        if self.pol.is_some() {
            self.pol_crear_facciones();
        } else {
            for f in 1..=self.facciones {
                self.admin(0, "FijarNivelFaccion", Comando::FijarNivelFaccion { faccion: f, nivel: NIVEL_FACCION });
                if self.rng.por_debajo(100) < BELICOSA_PCT {
                    self.belicosas.insert(f);
                }
            }
        }
        let mut minuto = 0;
        for k in 0..plazas {
            let f = k % self.facciones + 1;
            let suyas = propias[f as usize - 1].clone();
            let sitio = if suyas.is_empty() {
                let centro = self.geo.campamentos[f as usize % self.geo.campamentos.len()];
                sitio(&self.n, &mut self.rng, f, centro, ANILLO_CAMPAMENTO)
            } else {
                let madre = suyas[self.rng.por_debajo(suyas.len() as u64) as usize];
                let centro = self.n.estado().asentamientos[&madre].posicion;
                sitio(&self.n, &mut self.rng, f, centro, ANILLO_PLAZA)
            };
            let Some(p) = sitio else { continue };
            minuto += 1;
            let t = minuto * MIN;
            self.n.avanzar_hasta(t);
            let Ok(columna) = self.n.crear_ejercito(t, &jugador(f), f, p, VELOCIDAD, VIVERES) else { continue };
            self.admin(t, "DarCaravanaFundacion", Comando::DarCaravanaFundacion { ejercito: columna });
            let r = self.orden(t, &jugador(f), "Fundar", Comando::Fundar { ejercito: columna, calle: None });
            let Some(&id) = r.creadas.first().filter(|_| r.aceptada()) else { continue };
            if self.pol.is_some() && suyas.is_empty() {
                self.pol_rey_en_su_plaza(t, f, id);
            }
            propias[f as usize - 1].push(id);
            self.nacen_heroes(t, f, k, id, p);
        }
        if self.pol.is_none() {
            self.aliar_parejas(minuto * MIN);
        }
    }

    fn aliar_parejas(&mut self, t: Instante) {
        let rey = |n: &Nucleo, f: u32| n.faccion(f).and_then(|x| x.rey).and_then(|h| n.heroe(h).map(|x| (h, x.cuenta.clone())));
        for f in (2..=self.facciones).step_by(2) {
            let (Some((ra, ca)), Some((rb, cb))) = (rey(&self.n, f - 1), rey(&self.n, f)) else { continue };
            let r = self.orden(t, &ca, "ProponerRelacion", Comando::ProponerRelacion { heroe: ra, a: f - 1, b: f, vasallaje: false, tributo: None });
            if let Some(&propuesta) = r.creadas.first().filter(|_| r.aceptada()) {
                self.orden(t, &cb, "ResponderRelacion", Comando::ResponderRelacion { heroe: rb, propuesta, aceptar: true });
            }
        }
    }

    fn nacen_heroes(&mut self, t: Instante, f: u32, k: u32, plaza: u64, p: Punto) {
        let campamento = self.geo.campamentos.iter().enumerate().min_by_key(|(_, c)| p.dist(**c)).map_or(0, |(i, _)| i as u32);
        let mut roles = vec![Rol::Guardian, Rol::Capitan, Rol::Cazador, Rol::Intendente];
        for j in (1..roles.len()).rev() {
            roles.swap(j, self.rng.por_debajo(j as u64 + 1) as usize);
        }
        for (j, rol) in roles.into_iter().enumerate() {
            let cuenta = format!("{}-p{k}-h{j}", jugador(f));
            let r = self.orden(t, &cuenta, "CrearHeroe", Comando::CrearHeroe { cuenta: cuenta.clone(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() });
            let Some(&heroe) = r.creadas.first().filter(|_| r.aceptada()) else { continue };
            if self.pol.is_some() {
                self.pol_ingresar(t, f, heroe, &cuenta, plaza);
            } else {
                self.admin(t, "FijarFaccionDeHeroe", Comando::FijarFaccionDeHeroe { heroe, faccion: Some(f) });
                self.admin(t, "FijarResidencia", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
                self.admin(t, "ColocarHeroe", Comando::ColocarHeroe { heroe, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
            }
            let temerario = rol == Rol::Cazador && self.rng.por_debajo(100) < TEMERARIO_PCT;
            self.bots.push(Bot {
                heroe,
                cuenta,
                faccion: f,
                plaza,
                rol,
                temerario,
                tarea: Tarea::Libre,
                cita: 0,
                objetivos: 0,
                convocatoria: None,
                batida: None,
                proxima_salida: 0,
                ultimo_temerario: -DIA,
                ultimo_bandido: -DIA,
                proxima_caravana: 0,
                proximo_reclutamiento: 0,
                adjunta: false,
                descartadas: BTreeMap::new(),
            });
            self.de_plaza.entry(plaza).or_default().push(self.bots.len() - 1);
        }
        if let Some(i) = self.bots.iter().rposition(|b| b.plaza == plaza && b.rol == Rol::Guardian) {
            self.nombrar_gobernador(t, i, plaza);
        }
        if self.pol.is_some() {
            self.pol_cargos_iniciales(t, plaza);
        }
    }

    fn arrancar(&mut self, foto: bool) {
        let t0 = self.n.ahora();
        for i in 0..self.bots.len() {
            self.programar(t0 + (i as i64 % TURNO_MIN + 1) * MIN, Accion::Turno { bot: i, cita: None });
        }
        self.programar(t0 + OBSERVAR_MIN * MIN, Accion::Observar);
        if self.pol.is_some() {
            self.pol_arrancar(t0);
        }
        if self.tec.is_some() {
            self.tec_arrancar(t0);
        }
        if foto {
            self.programar(self.fin / 2, Accion::Foto);
        }
    }

    fn correr(&mut self) {
        while let Some(Reverse((t, _, i))) = self.cola.pop() {
            self.n.avanzar_hasta(t);
            match self.acciones[i] {
                Accion::Turno { bot, cita } => {
                    if cita.is_none() {
                        self.programar(t + TURNO_MIN * MIN, Accion::Turno { bot, cita: None });
                    }
                    if cita.is_none_or(|c| c == self.bots[bot].cita) {
                        self.turno(t, bot);
                    }
                }
                Accion::Observar => self.observar(t),
                Accion::Foto => self.ida_y_vuelta(),
                Accion::AntesDelAsedio { cerco } => self.antes_del_asedio(cerco),
                Accion::FinDelAsedio { cerco } => self.fin_del_asedio(t, cerco),
                Accion::Elegir { bot, columna, plaza, cerco } => self.quedarsela(t, bot, columna, plaza, cerco),
                Accion::Diplomacia { faccion } => self.pol_diplomacia(t, faccion),
                Accion::Colonos => self.pol_colonos(t),
                Accion::Refundar { tarea } => self.pol_llega_a_refundar(t, tarea),
                Accion::Buscador { k, cita } => self.tec_buscador(t, k, cita),
                Accion::Rey { faccion } => self.tec_rey_llega(t, faccion),
            }
        }
        self.n.avanzar_hasta(self.fin);
        self.leer();
        self.muestrear(self.fin / DIA);
        self.comprobar(self.fin);
        if self.pol.is_some() {
            self.pol_observar(self.fin);
        }
        if self.tec.is_some() {
            self.tec_observar(self.fin);
            self.tec_final();
        }
    }

    fn ida_y_vuelta(&mut self) {
        self.leer();
        if self.tec.is_some() {
            return self.tec_ida_y_vuelta();
        }
        let antes = self.n.hash_estado();
        static FOTOS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let k = FOTOS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("batch-militar-{}-{k}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let rehecho = (|| -> std::io::Result<Nucleo> {
            let almacen = persistencia::Almacen::abrir(&dir, persistencia::Config::default())?;
            almacen.fotos().guardar(&persistencia::Foto::nueva(0, self.n.ahora(), self.n.estado().serializar()))?;
            drop(almacen);
            Nucleo::con_persistencia(self.arranque(), &dir, persistencia::Config::default())
        })();
        let Ok(n) = rehecho else {
            self.militares.foto += 1;
            std::fs::remove_dir_all(&dir).ok();
            return;
        };
        let despues = n.hash_estado();
        self.militares.foto += (antes != despues) as u64;
        self.foto = Some((antes, despues));
        self.visto = n.version();
        self.eventos_previos += self.n.metricas().eventos;
        self.n = n;
        self.dir_foto = Some(dir);
    }

    fn arranque(&self) -> Arranque {
        let sin_nobleza = self.pol.as_ref().is_some_and(|p| !p.ajustes.nobleza);
        arranque(self.c, self.semilla, sin_nobleza, self.tec.as_ref().map_or(1, |x| x.ajustes.escala_logros))
    }

    fn heroe(&self, i: usize) -> Option<&nucleo::HeroeNucleo> {
        self.n.heroe(self.bots[i].heroe)
    }

    fn casa(&self, i: usize) -> Option<u64> {
        match self.heroe(i)?.heroe.residencia {
            Some(Residencia::Asentamiento(p)) if self.n.estado().asentamientos.contains_key(&(p as u64)) => Some(p as u64),
            _ => None,
        }
    }

    fn faccion_bot(&self, i: usize) -> u32 {
        self.heroe(i).map_or(self.bots[i].faccion, |h| h.faccion.unwrap_or(0))
    }

    fn enemiga(&self, yo: u32, otra: u32) -> bool {
        let rel = self.n.relacion(yo, otra);
        if let Some(p) = &self.pol {
            return otra != yo && otra != 0 && yo != 0 && (rel == Some(Relacion::Guerra) || p.traiciona(yo, otra, self.n.ahora()));
        }
        otra != yo && otra != 0 && rel != Some(Relacion::Alianza) && (self.belicosas.contains(&yo) || rel == Some(Relacion::Guerra))
    }

    fn faccion_de_plaza(&self, p: u64) -> Option<u32> {
        self.n.estado().asentamientos.get(&p).map(|a| a.faccion)
    }

    fn del_campamento(&self, i: usize) -> Vec<u64> {
        let Some(h) = self.heroe(i) else { return vec![] };
        let mr = &self.n.estado().reglas.economia.militar;
        let mut libre = h.heroe.liderazgo_base;
        h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Campamento && !s.en_guarnicion && s.cantidad > 0).filter(|s| {
            let coste = militar::liderazgo::coste(mr, s.tropa);
            let cabe = coste <= libre;
            if cabe {
                libre -= coste;
            }
            cabe
        })
        .map(|s| s.id)
        .collect()
    }

    fn cercano<T: Copy>(desde: Punto, radio: i64, candidatos: impl Iterator<Item = (Punto, T)>) -> Option<(Punto, T)> {
        candidatos.filter(|(p, _)| desde.dist(*p) <= radio).min_by_key(|(p, _)| desde.dist(*p))
    }

    fn bandidos_cerca(&self, t: Instante, i: usize, poder: Option<i64>) -> Option<(Punto, ObjetivoAtaque)> {
        let n = &self.n;
        let casa = n.estado().asentamientos.get(&self.casa(i)?)?.posicion;
        (t >= self.bots[i].ultimo_bandido + BANDIDOS_CADA_H * HORA).then_some(())?;
        let cr = &n.estado().reglas.economia.combate;
        let a_su_alcance = |nivel: u8| poder.is_none_or(|p| combate::bandidos::nivel_de(cr, nivel).poder * MARGEN_ASEDIO_PCT / 100 <= p);
        let campamentos = n.campamentos_de_bandidos().filter(|b| !n.en_proteccion_de_campamento(b.posicion) && a_su_alcance(b.nivel));
        Self::cercano(casa, RADIO_BANDIDOS, campamentos.map(|b| (b.posicion, ObjetivoAtaque::Campamento(b.id))))
    }

    fn enemigo_cerca(&self, yo: u32, desde: Punto, clase: usize, descartadas: &BTreeMap<u64, Instante>) -> Option<(Punto, ObjetivoAtaque)> {
        let n = &self.n;
        let descartada = |p: u64| descartadas.get(&p).is_some_and(|&hasta| n.ahora() < hasta);
        let enemigas = n.estado().asentamientos.values().filter(|a| self.enemiga(yo, a.faccion) && !descartada(a.id));
        let lejos = |p: &Punto| !n.en_proteccion_de_campamento(*p);
        match clase {
            0 => Self::cercano(desde, RADIO_CAMPANA, enemigas.filter(|a| !n.plaza_protegida(a.id)).map(|a| (a.posicion, ObjetivoAtaque::Asentamiento(a.id))).filter(|(p, _)| lejos(p))),
            1 => {
                let botin = |p: &&asentamiento::pueblos::Pueblo| militar::total(&combate::pueblo::saqueable(&n.estado().reglas.economia.combate, &p.almacen)) >= SAQUEO_MINIMO;
                Self::cercano(desde, RADIO_CAMPANA, enemigas.flat_map(|a| a.economia.pueblos.iter().filter(|p| p.activo())).filter(botin).filter_map(|p| Some((n.posicion_de_pueblo(p.id)?, ObjetivoAtaque::Pueblo(p.id)))).filter(|(p, _)| lejos(p)))
            }
            _ => Self::cercano(desde, RADIO_CAMPANA, enemigas.flat_map(|a| a.economia.avanzadas.iter().filter(|x| x.operativa())).map(|x| (x.posicion, ObjetivoAtaque::Avanzada(x.id))).filter(|(p, _)| lejos(p))),
        }
    }

    fn presa_a_la_vista(&self, t: Instante, c: u64, yo: u32) -> Option<Objetivo> {
        let n = &self.n;
        let e = n.ejercito(c)?;
        let (aqui, vista) = (e.posicion_en(t), n.alcance_de_vista(c)?);
        let sano = |x: &nucleo::Ejercito| x.columna.participantes.iter().any(|p| n.heroe(p.heroe).is_some_and(|h| !h.heroe.esta_herido(t)));
        let columna = n
            .estado()
            .ejercitos
            .values()
            .filter(|x| x.id != c && x.columna.tipo == e.columna.tipo && n.en_el_mapa(x.id) && x.columna.faccion.is_some_and(|f| self.enemiga(yo, f)) && sano(x))
            .map(|x| (x.posicion_en(t), Objetivo::Ejercito(x.id)));
        let caravanas = n
            .estado()
            .comercio
            .flota
            .iter()
            .filter(|k| e.columna.tipo == TipoColumna::Personal && k.tipo == TipoCaravana::Comercial && matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando))
            .filter(|k| self.faccion_de_plaza(k.origen as u64).is_some_and(|f| self.enemiga(yo, f)))
            .filter_map(|k| Some((n.posicion_de_caravana(k.id, t)?, Objetivo::Caravana(k.id))));
        Self::cercano(aqui, vista, columna.chain(caravanas)).map(|(_, o)| o)
    }

    fn libre_en_el_carro(&self, i: usize) -> i64 {
        let Some(h) = self.heroe(i) else { return 0 };
        let columna = h.columna.and_then(|c| self.n.ejercito(c)).map_or(0, |e| militar::total(&e.columna.carga));
        (self.n.estado().reglas.economia.militar.logistica.capacidad_carro - militar::total(&h.carro) - columna).max(0)
    }

    fn companeros_libres(&self, t: Instante, i: usize, p: u64) -> Vec<usize> {
        let dentro = (Ubicacion::Asentamiento(p as u32), Some(Residencia::Asentamiento(p as u32)));
        let convocados: BTreeSet<u64> = self.n.convocatorias_del_lugar(Lugar::Asentamiento(p as u32)).iter().flat_map(|c| c.integrantes.iter().map(|x| x.heroe)).collect();
        let mut v: Vec<usize> = (0..self.bots.len())
            .filter(|&j| {
                let b = &self.bots[j];
                j != i && b.rol != Rol::Guardian && b.convocatoria.is_none() && t >= b.proxima_salida && !convocados.contains(&b.heroe) && !self.pol.as_ref().is_some_and(|x| x.ocupado(j, t))
            })
            .filter(|&j| self.heroe(j).is_some_and(|h| (h.heroe.presencia.ubicacion, h.heroe.residencia) == dentro && !h.heroe.esta_herido(t)))
            .collect();
        v.sort_by_key(|&j| match self.bots[j].rol {
            Rol::Cazador => 0,
            Rol::Capitan => 1,
            _ => 2,
        });
        v
    }

    fn poder_del_grupo(&self, miembros: impl Iterator<Item = usize>) -> i64 {
        let (mut escuadras, mut heroes) = (Vec::new(), 0);
        for j in miembros {
            let ids = self.del_campamento(j);
            escuadras.extend(self.heroe(j).into_iter().flat_map(|h| h.heroe.escuadras.iter().filter(|s| ids.contains(&s.id)).cloned()));
            heroes += 1;
        }
        combate::resolucion::poder_de_bando(&self.n.estado().reglas.economia.combate, &escuadras, heroes)
    }

    fn poder_de_escuadras(&self, j: usize, ids: &[u64]) -> i64 {
        let escuadras: Vec<militar::escuadra::Escuadra> = self.heroe(j).map(|h| h.heroe.escuadras.iter().filter(|s| ids.contains(&s.id)).cloned().collect()).unwrap_or_default();
        combate::resolucion::poder_de_bando(&self.n.estado().reglas.economia.combate, &escuadras, 0)
    }

    fn defensa_para_el_camino(&self, p: u64, hermana: u64) -> i64 {
        let a = |id: u64| self.n.estado().asentamientos[&id].posicion;
        self.defensa_entre(a(p), a(hermana))
    }

    fn defensa_entre(&self, a: Punto, b: Punto) -> i64 {
        let n = &self.n;
        let cr = &n.estado().reglas.economia.combate;
        let nivel = n.campamentos_de_bandidos().filter(|x| !n.en_proteccion_de_campamento(x.posicion) && distancia_a_segmento(x.posicion, a, b) <= CORREDOR_CARAVANA).map(|x| x.nivel).max();
        nivel.map_or(0, |k| combate::bandidos::nivel_de(cr, k).poder * (asentamiento::datos::UNO + cr.poder.varianza) / asentamiento::datos::UNO)
    }

    fn poder_de_columna(&self, c: u64) -> i64 {
        let cr = &self.n.estado().reglas.economia.combate;
        let escuadras: Vec<militar::escuadra::Escuadra> = self.n.escuadras_de_columna(c).into_iter().cloned().collect();
        let heroes = self.n.ejercito(c).map_or(0, |e| e.columna.participantes.len());
        combate::resolucion::poder_de_bando(cr, &escuadras, heroes)
    }

    fn turno(&mut self, t: Instante, i: usize) {
        if self.pol.as_ref().is_some_and(|p| p.ocupado(i, t)) {
            return;
        }
        let Some(h) = self.heroe(i) else { return };
        let (ubicacion, residencia) = (h.heroe.presencia.ubicacion, h.heroe.residencia);
        match ubicacion {
            Ubicacion::Asentamiento(p) if residencia == Some(Residencia::Asentamiento(p)) => self.en_casa(t, i, p as u64),
            Ubicacion::Asentamiento(p) => drop(self.suya(t, i, "SalirDeAsentamiento", Comando::SalirDeAsentamiento { asentamiento: p as u64, heroe: self.bots[i].heroe })),
            Ubicacion::Columna(c) => self.en_columna(t, i, c),
            Ubicacion::Pueblo(x) => drop(self.suya(t, i, "SalirDePueblo", Comando::SalirDePueblo { pueblo: x, heroe: self.bots[i].heroe })),
            Ubicacion::Avanzada(x) => drop(self.suya(t, i, "SalirDeAvanzada", Comando::SalirDeAvanzada { avanzada: x, heroe: self.bots[i].heroe })),
            Ubicacion::Mercenarios(k) if self.pol.is_some() && self.casa(i).is_some() => self.pol_salir_del_campamento(t, i, k),
            Ubicacion::Cerco(x) if self.n.cerco(x).is_some_and(|c| c.atacante == self.faccion_bot(i)) => {}
            Ubicacion::Cerco(x) => drop(self.suya(t, i, "SalirDeCerco", Comando::SalirDeCerco { cerco: x, heroe: self.bots[i].heroe })),
            Ubicacion::Mercenarios(_) | Ubicacion::Desconectado(_) | Ubicacion::Caravana(_) => {}
        }
    }

    fn en_casa(&mut self, t: Instante, i: usize, p: u64) {
        self.bots[i].tarea = Tarea::Libre;
        if t >= self.bots[i].proximo_reclutamiento {
            self.bots[i].proximo_reclutamiento = t + HORA;
            self.reclutar(t, i, p);
            let guardian = self.bots.iter().any(|b| b.rol == Rol::Guardian && self.n.heroe(b.heroe).is_some_and(|h| h.heroe.residencia == Some(Residencia::Asentamiento(p as u32))));
            if self.bots[i].rol == Rol::Guardian || !guardian {
                self.gobernar(t, i, p);
            }
        }
        self.loadout(t, i);
        let heroe = self.bots[i].heroe;
        let con_la_mia: Vec<u64> = self.n.flota_de(p).iter().filter(|k| k.estado == EstadoCaravana::Disponible && k.escolta.iter().any(|e| e.heroe == heroe)).map(|k| k.id).collect();
        for caravana in con_la_mia {
            self.suya(t, i, "LlevarCaravanaAlTaller", Comando::LlevarCaravanaAlTaller { caravana });
            self.suya(t, i, "QuitarEscolta", Comando::QuitarEscolta { caravana, heroe, escuadras: None });
            self.suya(t, i, "TerminarCaravana", Comando::TerminarCaravana { caravana });
        }
        let cabe = self.n.estado().reglas.economia.comercio.mercenarios.capacidad_almacen_personal;
        if self.heroe(i).is_some_and(|h| !h.carro.is_empty() && militar::total(&h.almacen_personal) < cabe) {
            let heroe = self.bots[i].heroe;
            self.suya(t, i, "VaciarCarro", Comando::VaciarCarro { heroe });
        }
        let (sano, libre) = (self.heroe(i).is_some_and(|h| !h.heroe.esta_herido(t)), t >= self.bots[i].proxima_salida);
        if let Some((conv, desde)) = self.bots[i].convocatoria {
            if t >= desde + 10 * MIN {
                self.partir(t, i, conv);
            }
            return;
        }
        if !sano || !libre || self.salir_contra_el_cerco(t, i, p) || self.asalto_cerca(t, p) || self.bots[i].rol != Rol::Guardian && self.abastecer(t, i, p) {
            return;
        }
        match self.bots[i].rol {
            Rol::Guardian => {}
            Rol::Capitan => self.lanzar_campana(t, i, p),
            Rol::Cazador => self.salir_a_cazar(t, i, p),
            Rol::Intendente => self.intendencia(t, i, p),
        }
        if self.bots[i].rol != Rol::Guardian && self.bots[i].rol != Rol::Capitan {
            self.unirse_a_convocatoria(t, i, p);
        }
    }

    fn reclutar(&mut self, t: Instante, i: usize, p: u64) {
        let Some(h) = self.heroe(i) else { return };
        let mr = &self.n.estado().reglas.economia.militar;
        let a = &self.n.estado().asentamientos[&p];
        let usado: i64 = h.heroe.escuadras.iter().map(|s| militar::liderazgo::coste(mr, s.tropa)).sum();
        let tope = ESCUADRAS_POR_PAPEL[self.bots[i].rol as usize];
        let requisito = self.n.estado().reglas.economia.datos.nivel.requisitos.get(&2).map_or(0, |q| q.poblacion);
        let poblacion: i64 = <[i64; 3]>::from(a.economia.poblacion.enteros()).iter().sum();
        let crece = a.economia.nivel_actual() < 2;
        let mut tropas: Vec<&militar::catalogo::DefTropa> = TROPAS.iter().map(|&x| mr.tropas.tropa(x)).collect();
        tropas.sort_by_key(|d| (Reverse(d.escalon), Reverse(d.poder_base), d.tropa as usize));
        let elegibles: Vec<Tropa> = tropas.into_iter().filter(|d| {
            let puede = self.n.tiene_tecnologia(a.faccion, &d.tecnologia) && militar::reclutamiento::edificio_basta(d, &a.economia.edificios);
            let sin_frenar = !crece || poblacion >= requisito + d.unidades;
            match h.heroe.escuadras.iter().find(|s| s.tropa == d.tropa) {
                Some(s) => puede && sin_frenar && s.contenedor == Contenedor::Campamento && s.cantidad < d.unidades,
                None => puede && (h.heroe.escuadras.is_empty() || sin_frenar && h.heroe.escuadras.len() < tope) && usado + militar::liderazgo::coste(mr, d.tropa) <= h.heroe.liderazgo_base,
            }
        })
        .map(|d| d.tropa)
        .collect();
        let heroe = self.bots[i].heroe;
        for tropa in elegibles.into_iter().take(INTENTOS_DE_RECLUTAR) {
            if self.con_gasto(t, i, p, "ReclutarTropa", Comando::ReclutarTropa { asentamiento: p, heroe, tropa }).aceptada() {
                break;
            }
        }
    }

    fn loadout(&mut self, t: Instante, i: usize) {
        let Some(h) = self.heroe(i) else { return };
        let Some(l) = h.heroe.loadouts.first() else { return };
        let (id, actual) = (l.id, l.escuadras.clone());
        let quiere = self.del_campamento(i);
        if actual != quiere || !l.activo {
            let heroe = self.bots[i].heroe;
            self.suya(t, i, "GuardarLoadout", Comando::GuardarLoadout { heroe, loadout: Some(id), nombre: "Default".into(), escuadras: quiere, activo: Some(true) });
        }
    }

    fn gobernar(&mut self, t: Instante, i: usize, p: u64) {
        if self.gobierna(t, i, p) {
            self.ordenes_de_plaza(t, i, p);
        }
        self.leva_a_la_guarnicion(t, i, p);
        self.adoptar(t, p);
    }

    fn adoptar(&mut self, t: Instante, p: u64) {
        let f = self.n.estado().asentamientos[&p].faccion;
        if self.n.capital_de(f) != Some(p) {
            return;
        }
        let r = self.n.estado().reglas.economia.tecnologia.clone();
        let propias = self.n.tecnologia().de(&r, f);
        let pendientes: Vec<tecnologia::TecId> = propias.aparecidas.iter().filter(|&x| !propias.adoptadas.contiene(x)).collect();
        if pendientes.is_empty() {
            return;
        }
        let Some((rey, cuenta)) = self.n.faccion(f).and_then(|x| x.rey).and_then(|h| self.n.heroe(h).map(|x| (h, x.cuenta.clone()))) else { return };
        if self.n.heroe(rey).map(|h| h.heroe.presencia.ubicacion) != Some(Ubicacion::Asentamiento(p as u32)) {
            self.medidas.adopcion_rey_fuera += 1;
            self.medidas.adopcion_rey_bot += self.bots.iter().any(|b| b.heroe == rey) as u64;
            if self.tec.is_some() {
                self.tec_rey_a_la_capital(t, f, rey, p);
            }
            return;
        }
        for x in pendientes {
            if self.n.estado().asentamientos[&p].economia.almacen.tiene(r.tarifa(x)) {
                self.segura(t, &cuenta, "AdoptarTecnologia", Comando::AdoptarTecnologia { heroe: rey, faccion: f, tecnologia: x });
            } else {
                self.medidas.adopcion_sin_tarifa += 1;
            }
        }
    }

    fn sitio_de_avanzada(&self, p: u64) -> Option<Punto> {
        let a = &self.n.estado().asentamientos[&p];
        let minima = self.n.estado().reglas.economia.datos.avanzadas.distancia_a_la_madre + 2_000;
        let r = (a.radio * 6 / 10).max(minima);
        (0..8).map(|k| hacia(a.posicion, r, k * 45))
            .find(|q| self.n.en_zona(p, *q) && self.c.mundo.transitable_en(q.x, q.y))
    }

    fn gobierna(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let heroe = self.bots[i].heroe;
        match self.n.estado().asentamientos[&p].cargos.titular(Cargo::Gobernador) {
            Some(g) => g == heroe,
            None => self.nombrar_gobernador(t, i, p),
        }
    }

    fn nombrar_gobernador(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let (heroe, faccion) = (self.bots[i].heroe, self.n.estado().asentamientos[&p].faccion);
        let Some((rey, cuenta)) = self.n.faccion(faccion).and_then(|x| x.rey).and_then(|h| self.n.heroe(h).map(|x| (h, x.cuenta.clone()))) else { return false };
        self.orden(t, &cuenta, "AsignarCargoLocal", Comando::AsignarCargoLocal { heroe: rey, asentamiento: p, cargo: Cargo::Gobernador, designado: heroe }).aceptada()
    }

    fn ordenes_de_plaza(&mut self, t: Instante, i: usize, p: u64) {
        let (nivel, madera, tiene, recintos, mercado_activo) = {
            let a = &self.n.estado().asentamientos[&p];
            let ed = &a.economia.edificios;
            let tiene: BTreeSet<Tipo> = ed.iter().map(|e| e.tipo).collect();
            (a.economia.nivel_actual(), a.economia.almacen.cantidad(Recurso::Madera), tiene, a.economia.recintos.len(), ed.iter().any(|e| e.tipo == Tipo::Mercado && e.activo()))
        };
        let (extractor, aldea, sube, taller, molino) = {
            let e = self.n.estado();
            let (eco, datos) = (&e.asentamientos[&p].economia, &e.reglas.economia.datos);
            let (extractor, aldea) = (eco.pueblos.iter().any(|x| !x.es_aldea()), eco.pueblos.iter().any(|x| x.es_aldea()));
            (extractor, aldea, comida::aldea_que_sube(eco, datos).map(|x| x.id), comida::taller_que_falta(eco, datos), comida::molino_sin_buey(eco))
        };
        for brecha in self.n.brechas_abiertas(p).into_iter().filter(|b| b.cierra_en.is_none()) {
            self.suya(t, i, "RepararBrecha", Comando::RepararBrecha { asentamiento: p, cargo: Cargo::Gobernador, brecha: brecha.id });
        }
        if t % (3 * HORA) < HORA {
            self.suya(t, i, "SolicitarAscenso", Comando::SolicitarAscenso { asentamiento: p });
        }
        for tipo in [Tipo::Mercado, Tipo::Barracon, Tipo::GaleriaDeTiro] {
            if !tiene.contains(&tipo) && madera >= 150_000 && (tipo == Tipo::Mercado || nivel >= 2 && t % (6 * HORA) < HORA) {
                self.suya(t, i, "AnadirEdificio", Comando::AnadirEdificio { asentamiento: p, tipo });
                break;
            }
        }
        if mercado_activo {
            self.flota(t, i, p);
        }
        let cantera = self.n.candidatos_de_pueblo(p).iter().find(|(_, tipo)| *tipo == Tipo::Cantera).map(|&(nodo, _)| nodo);
        if let Some(nodo) = cantera.filter(|_| !extractor) {
            self.suya(t, i, "MarcarPueblo", Comando::MarcarPueblo { asentamiento: p, nodo });
        }
        if !aldea {
            if let Some(punto) = self.n.sitio_de_aldea(p, Cultivo::Trigo) {
                self.suya(t, i, "MarcarAldea", Comando::MarcarAldea { asentamiento: p, punto, cultivo: Cultivo::Trigo });
            }
        }
        if let Some(pueblo) = sube {
            self.suya(t, i, "MejorarAldea", Comando::MejorarAldea { pueblo });
        }
        if nivel >= 2 && self.n.avanzadas_de(p).is_empty() {
            if let Some(posicion) = self.sitio_de_avanzada(p) {
                let heroe = self.bots[i].heroe;
                self.suya(t, i, "ColocarAvanzada", Comando::ColocarAvanzada { asentamiento: p, heroe, posicion });
            }
        }
        if let Some(tipo) = taller {
            self.suya(t, i, "AnadirEdificio(comida)", Comando::AnadirEdificio { asentamiento: p, tipo });
        }
        if let Some(edificio) = molino {
            self.suya(t, i, "AsignarBuey", Comando::AsignarBuey { asentamiento: p, edificio });
        }
        if nivel >= 2 && recintos == 0 {
            self.suya(t, i, "ComprometerRecinto", Comando::ComprometerRecinto { asentamiento: p, cargo: Cargo::Gobernador, nivel: 1 });
        }
        if self.pol.is_some() {
            self.pol_plaza(t, i, p);
        }
        if self.tec.is_some() {
            self.tec_plaza(t, i, p);
        }
    }

    fn leva_a_la_guarnicion(&mut self, t: Instante, i: usize, p: u64) {
        let heroe = self.bots[i].heroe;
        let mr = self.n.estado().reglas.economia.militar.clone();
        let mut libre = self.n.cupo_de_guarnicion(p).unwrap_or(0) - self.heroe(i).map_or(0, |h| h.heroe.escuadras.iter().filter(|s| s.en_guarnicion).map(|s| militar::liderazgo::coste(&mr, s.tropa)).sum());
        let leva: Vec<(u64, i64)> = self.heroe(i).map(|h| h.heroe.escuadras.iter().filter(|s| s.contenedor == Contenedor::Campamento && !s.en_guarnicion && s.cantidad > 0 && mr.tropas.tropa(s.tropa).escalon == 1).map(|s| (s.id, militar::liderazgo::coste(&mr, s.tropa))).collect()).unwrap_or_default();
        for (escuadra, coste) in leva {
            if coste > libre || !self.suya(t, i, "AsignarGuarnicion", Comando::AsignarGuarnicion { heroe, escuadra }).aceptada() {
                break;
            }
            libre -= coste;
        }
    }

    fn flota(&mut self, t: Instante, i: usize, p: u64) {
        let flota: Vec<(u64, usize, usize)> = self.n.flota_de(p).iter().filter(|c| c.tipo == TipoCaravana::Comercial).map(|c| (c.id, c.carros.len(), c.carros.iter().filter(|k| k.animal.is_some()).count())).collect();
        let Some(cupos) = self.n.cupos_de_flota(p) else { return };
        let mut carros_libres = (cupos.carros as usize).saturating_sub(flota.iter().map(|f| f.1).sum::<usize>());
        if flota.len() < 2.min(cupos.caravanas as usize) {
            self.suya(t, i, "CrearCaravana", Comando::CrearCaravana { asentamiento: p });
        }
        for (caravana, carros, con_animal) in flota {
            if carros < 2 && carros_libres > 0 && self.suya(t, i, "AnadirCarro", Comando::AnadirCarro { caravana, tipo: TipoCarro::Basico }).aceptada() {
                carros_libres -= 1;
            }
            for k in con_animal..carros {
                self.suya(t, i, "AnadirAnimal", Comando::AnadirAnimal { caravana, carro: k as u32, animal: Animal::Buey });
            }
            if self.n.caravana(caravana).is_some_and(|k| k.estado == EstadoCaravana::EnTaller && k.carros.len() >= 2 && k.carros.iter().all(|x| x.animal.is_some())) {
                self.suya(t, i, "TerminarCaravana", Comando::TerminarCaravana { caravana });
            }
        }
    }

    fn partir(&mut self, t: Instante, i: usize, conv: u64) {
        let heroe = self.bots[i].heroe;
        self.bots[i].convocatoria = None;
        let lugar = self.n.estado().militar.convocatorias.get(&conv).map(|c| c.lugar);
        let partir = Comando::PartirConvocatoria { heroe, caravana_fundacion: None, caravanas: vec![] };
        let r = match lugar {
            Some(militar::convocatoria::Lugar::Asentamiento(a)) => self.con_gasto(t, i, u64::from(a), "PartirConvocatoria", partir),
            _ => self.suya(t, i, "PartirConvocatoria", partir),
        };
        let batida = self.bots[i].batida.take();
        if let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) {
            let cr = &self.n.estado().reglas.economia.combate;
            let poder = self.poder_de_columna(c);
            let destino = batida.and_then(|x| self.n.campamento_de_bandidos(x)).filter(|b| combate::bandidos::nivel_de(cr, b.nivel).poder * MARGEN_ASEDIO_PCT / 100 <= poder).map(|b| (b.posicion, b.id));
            if let Some((punto, x)) = destino {
                (self.bots[i].objetivos, self.bots[i].tarea) = (OBJETIVOS_POR_SALIDA - 1, Tarea::Libre);
                self.medidas.batidas += 1;
                return self.ir(t, i, c, punto, Meta::Atacar(ObjetivoAtaque::Campamento(x)));
            }
            self.al_salir(t, i, c);
        } else if self.n.convocatoria(conv).is_some() {
            self.suya(t, i, "CancelarConvocatoria", Comando::CancelarConvocatoria { heroe });
        }
    }

    fn asalto_cerca(&self, t: Instante, p: u64) -> bool {
        self.n.cercos_de(p).any(|c| c.cita.is_some_and(|x| x.en - t <= VOLVER_AL_ASALTO_H * HORA))
    }

    fn salir_contra_el_cerco(&mut self, t: Instante, i: usize, p: u64) -> bool {
        if self.bots[i].rol == Rol::Guardian || self.n.asalto_inminente(p, t) {
            return false;
        }
        let cada = self.n.estado().reglas.economia.combate.cerco.salida_cada;
        let Some((x, destino)) = self.n.cercos_de(p).find(|c| c.batalla.is_none() && c.ultima_salida_ganada.is_none_or(|u| t >= u + cada)).map(|c| (c.id, c.posicion)) else { return false };
        let companeros = self.companeros_libres(t, i, p);
        if self.del_campamento(i).is_empty() || 100 * self.poder_del_grupo(std::iter::once(i).chain(companeros.iter().copied())) < MARGEN_ASEDIO_PCT * self.poder_del_campamento_de_cerco(x) {
            return false;
        }
        self.reunir(t, i, p, companeros, destino, Meta::Atacar(ObjetivoAtaque::Cerco(x)))
    }

    fn reforzar_un_cerco(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let f = self.faccion_bot(i);
        let casa = self.n.estado().asentamientos[&p].posicion;
        let cerco = self.n.estado().cercos.cercos.values().find(|c| c.atacante == f && c.batalla.is_none() && c.eleccion.is_none() && casa.dist(c.posicion) <= RADIO_CAMPANA).map(|c| (c.id, c.posicion));
        let Some((x, destino)) = cerco else { return false };
        if self.del_campamento(i).is_empty() {
            return false;
        }
        let companeros = self.companeros_libres(t, i, p);
        self.reunir(t, i, p, companeros, destino, Meta::Reforzar(x))
    }

    fn reunir(&mut self, t: Instante, i: usize, p: u64, companeros: Vec<usize>, destino: Punto, meta: Meta) -> bool {
        let (heroe, escuadras) = (self.bots[i].heroe, self.del_campamento(i));
        let carga = self.cabe(p, &[(Recurso::Trigo, TRIGO_DE_CAMPANA)], self.libre_en_el_carro(i));
        let r = self.con_gasto(t, i, p, "MovilizarEjercito", Comando::MovilizarEjercito { asentamiento: p, heroe, escuadras, carga, politica: Politica::Aceptar, caravana_fundacion: None });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return false };
        for j in companeros {
            let (otro, suyas) = (self.bots[j].heroe, self.del_campamento(j));
            if !suyas.is_empty() {
                self.con_gasto(t, j, p, "UnirseAEjercito", Comando::UnirseAEjercito { asentamiento: p, heroe: otro, ejercito: c, escuadras: suyas, carga: vec![] });
            }
        }
        self.bots[i].objetivos = OBJETIVOS_POR_SALIDA;
        self.ir(t, i, c, destino, meta);
        true
    }

    fn poder_del_campamento_de_cerco(&self, x: u64) -> i64 {
        let n = &self.n;
        let dentro: Vec<u64> = n.heroes().filter(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(x)).map(|h| h.heroe.id).collect();
        let columnas: BTreeSet<u64> = dentro.iter().filter_map(|&h| n.estado().ejercito_de_heroe(h)).collect();
        let escuadras: Vec<militar::escuadra::Escuadra> = n.guarnicion_de_jugadores_de_cerco(x).into_iter().chain(columnas.into_iter().flat_map(|c| n.escuadras_de_columna(c))).cloned().collect();
        combate::resolucion::poder_de_bando(&n.estado().reglas.economia.combate, &escuadras, dentro.len())
    }

    fn plaza_a_cercar(&self, t: Instante, i: usize, p: u64) -> Option<(u64, Punto, Costo)> {
        let n = &self.n;
        let e = n.estado();
        let r = &e.reglas.economia.combate.cerco;
        let f = self.faccion_bot(i);
        if n.faccion(f).is_none_or(|x| x.prestigio < r.prestigio_minimo) {
            return None;
        }
        let casa = e.asentamientos.get(&p)?;
        let candidatas = e.asentamientos.values().filter(|a| {
            self.enemiga(f, a.faccion)
                && !matches!(n.relacion(f, a.faccion), Some(Relacion::Alianza | Relacion::Vasallaje))
                && !n.plaza_protegida(a.id)
                && !n.en_proteccion_de_campamento(a.posicion)
                && !n.cercos_de(a.id).any(|c| c.atacante == f)
                && e.cercos.vetos.get(&(f, a.id)).is_none_or(|&hasta| t >= hasta)
                && self.bots[i].descartadas.get(&a.id).is_none_or(|&hasta| t >= hasta)
        });
        let (posicion, (id, nivel)) = Self::cercano(casa.posicion, RADIO_CAMPANA, candidatas.map(|a| (a.posicion, (a.id, i64::from(a.economia.nivel_actual())))))?;
        let coste: Costo = r.coste_por_nivel.iter().map(|&(rc, q)| (rc, q * nivel)).collect();
        coste.iter().all(|&(rc, q)| casa.economia.almacen.cantidad(rc) >= q).then_some((id, posicion, coste))
    }

    fn lo_que_lleva(&self, c: u64, recurso: Recurso) -> i64 {
        let Some(e) = self.n.ejercito(c) else { return 0 };
        let adjuntas: i64 = e.caravanas_adjuntas.iter().filter_map(|&k| self.n.caravana(k)).map(|k| k.contenido.get(&recurso).copied().unwrap_or(0)).sum();
        e.columna.carga.get(&recurso).copied().unwrap_or(0) + adjuntas
    }

    fn manda_cercos(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let (heroe, f) = (self.bots[i].heroe, self.faccion_bot(i));
        let rey = self.n.faccion(f).and_then(|x| x.rey);
        if rey == Some(heroe) || self.n.plazas_de(f).any(|a| a.cargos.es_titular(Cargo::General, heroe)) {
            return true;
        }
        let gobernador = self.n.estado().asentamientos[&p].cargos.titular(Cargo::Gobernador);
        let Some((gobernador, cuenta)) = gobernador.and_then(|h| self.n.heroe(h).map(|x| (h, x.cuenta.clone()))) else { return false };
        self.orden(t, &cuenta, "AsignarCargoLocal", Comando::AsignarCargoLocal { heroe: gobernador, asentamiento: p, cargo: Cargo::General, designado: heroe }).aceptada()
    }

    fn campana_de_cerco(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let Some((objetivo, destino, coste)) = self.plaza_a_cercar(t, i, p) else { return false };
        let caravana = self.n.flota_de(p).iter().find(|k| k.estado == EstadoCaravana::Disponible && k.carros.iter().any(|x| x.animal.is_some())).map(|k| k.id);
        let companeros = self.companeros_libres(t, i, p);
        let brecha = self.n.estado().reglas.economia.combate.cerco.brecha_madera * BRECHAS_DE_RESERVA;
        let hueco = self.libre_en_el_carro(i) + companeros.iter().map(|&j| self.libre_en_el_carro(j)).sum::<i64>() + caravana.and_then(|k| self.n.caravana(k)).map_or(0, |k| self.n.capacidad_de_caravana(k) - k.carga_total());
        if hueco < coste.iter().map(|x| x.1).sum::<i64>() || !self.manda_cercos(t, i, p) {
            return false;
        }
        let mut pedido = coste.clone();
        pedido.iter_mut().filter(|x| x.0 == Recurso::Madera).for_each(|x| x.1 += brecha);
        pedido.sort_by_key(|x| x.0 != Recurso::Oro);
        for (recurso, cantidad) in self.coste_de_ampliar(0) {
            match pedido.iter_mut().find(|x| x.0 == recurso) {
                Some(x) => x.1 += cantidad,
                None => pedido.push((recurso, cantidad)),
            }
        }
        pedido.push((Recurso::Trigo, TRIGO_DE_CERCO));
        let (heroe, escuadras) = (self.bots[i].heroe, self.del_campamento(i));
        let carga = self.cabe(p, &pedido, self.libre_en_el_carro(i));
        descontar(&mut pedido, &carga);
        let r = self.con_gasto(t, i, p, "MovilizarEjercito", Comando::MovilizarEjercito { asentamiento: p, heroe, escuadras, carga, politica: Politica::Aceptar, caravana_fundacion: None });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return false };
        for j in companeros {
            let (otro, suyas) = (self.bots[j].heroe, self.del_campamento(j));
            let carga = self.cabe(p, &pedido, self.libre_en_el_carro(j));
            if self.con_gasto(t, j, p, "UnirseAEjercito", Comando::UnirseAEjercito { asentamiento: p, heroe: otro, ejercito: c, escuadras: suyas, carga: carga.clone() }).aceptada() {
                descontar(&mut pedido, &carga);
            }
        }
        if let Some(caravana) = caravana {
            self.suya(t, i, "LlevarCaravanaAlTaller", Comando::LlevarCaravanaAlTaller { caravana });
            if self.n.caravana(caravana).is_some_and(|k| !k.escolta.is_empty()) {
                self.suya(t, i, "QuitarEscolta", Comando::QuitarEscolta { caravana, heroe, escuadras: None });
            }
            self.suya(t, i, "TerminarCaravana", Comando::TerminarCaravana { caravana });
            if self.suya(t, i, "AdjuntarCaravana", Comando::AdjuntarCaravana { caravana, ejercito: c }).aceptada() {
                for (recurso, cantidad) in self.cabe(p, &pedido, i64::MAX) {
                    let libre = self.n.caravana(caravana).map_or(0, |k| self.n.capacidad_de_caravana(k) - k.carga_total());
                    if libre > 0 {
                        self.suya(t, i, "CargarCaravana", Comando::CargarCaravana { ejercito: c, caravana, asentamiento: p, recurso, cantidad: cantidad.min(libre) });
                    }
                }
            }
        }
        self.bots[i].objetivos = OBJETIVOS_POR_SALIDA;
        if coste.iter().all(|&(rc, q)| self.lo_que_lleva(c, rc) >= q) {
            self.ir(t, i, c, destino, Meta::Cercar(objetivo));
        } else {
            self.volver(t, i, c);
        }
        true
    }

    fn plantar(&mut self, t: Instante, i: usize, c: u64, p: u64) {
        if !self.vale_la_pena_asediar(t, i, c, p) {
            self.medidas.cercos_descartados += 1;
            self.bots[i].descartadas.insert(p, t + DESCARTE_H * HORA);
            return self.volver(t, i, c);
        }
        let (heroe, yo) = (self.bots[i].heroe, self.faccion_bot(i));
        let Some(contra) = self.faccion_de_plaza(p) else { return self.volver(t, i, c) };
        let declara_guerra = self.n.relacion(yo, contra) != Some(Relacion::Guerra);
        let esperado = (declara_guerra && self.pol.is_some()).then(|| (yo, contra, self.n.estado().politica.relaciones.arrastre(yo, contra)));
        let version = self.n.version();
        let r = self.suya(t, i, "PlantarCerco", Comando::PlantarCerco { heroe, asentamiento: p, declara_guerra });
        let Some(&cerco) = r.creadas.first().filter(|_| r.aceptada()) else {
            self.bots[i].descartadas.insert(p, t + DESCARTE_H * HORA);
            return self.volver(t, i, c);
        };
        if let Some(e) = esperado {
            self.pol_tras_guerra_obligada(version, Some(e));
        }
        for recurso in [Recurso::Madera, Recurso::Piedra, Recurso::Trigo] {
            if recurso == Recurso::Trigo && self.puede_ampliar(cerco) {
                self.suya(t, i, "AmpliarAlmacenDeCerco", Comando::AmpliarAlmacenDeCerco { heroe, cerco });
            }
            let cantidad = self.lo_que_lleva(c, recurso);
            if cantidad > 0 {
                self.suya(t, i, "DepositarEnCerco", Comando::DepositarEnCerco { ejercito: c, cerco, recurso, cantidad });
            }
        }
    }

    fn coste_de_ampliar(&self, ampliaciones: u8) -> Vec<(Recurso, i64)> {
        self.n.estado().reglas.economia.combate.cerco.almacen_ampliaciones.get(usize::from(ampliaciones)).map(|a| a.coste.clone()).unwrap_or_default()
    }

    fn puede_ampliar(&self, cerco: u64) -> bool {
        let Some(c) = self.n.cerco(cerco) else { return false };
        let coste = self.coste_de_ampliar(c.ampliaciones);
        !coste.is_empty() && coste.iter().all(|(r, q)| c.almacen.get(r).is_some_and(|hay| hay >= q))
    }

    fn trigo_que_falta(&self, t: Instante, c: &Cerco) -> i64 {
        let hasta = c.cita.map_or(c.primera_hora.max(t), |x| x.en) + MARGEN_DE_VIVERES_H * HORA;
        let en_camino: i64 = self.bots.iter().filter(|b| b.tarea == Tarea::Ir(Meta::Abastecer(c.id))).filter_map(|b| self.n.estado().ejercito_de_heroe(b.heroe)).map(|x| self.lo_que_lleva(x, Recurso::Trigo)).sum();
        let tope = self.n.estado().reglas.economia.combate.cerco.tope_de_almacen(c.ampliaciones);
        (self.n.consumo_de_cerco(c) * ((hasta - t) / MIN)).min(tope) - c.almacen.get(&Recurso::Trigo).copied().unwrap_or(0) - en_camino
    }

    fn abastecer(&mut self, t: Instante, i: usize, p: u64) -> bool {
        let f = self.faccion_bot(i);
        let posicion = self.n.estado().asentamientos[&p].posicion;
        let hambriento = self
            .n
            .estado()
            .cercos
            .cercos
            .values()
            .filter(|c| c.atacante == f && c.batalla.is_none() && c.eleccion.is_none() && posicion.dist(c.posicion) <= RADIO_CAMPANA)
            .map(|c| (c.id, c.posicion, self.trigo_que_falta(t, c), self.n.consumo_de_cerco(c)))
            .find(|&(_, _, falta, consumo)| falta > consumo * (VIAJE_MINIMO_H * HORA / MIN))
            .map(|(cerco, destino, falta, _)| (cerco, destino, falta));
        let Some((cerco, destino, falta)) = hambriento else { return false };
        let heroe = self.bots[i].heroe;
        for (recurso, cantidad) in self.heroe(i).map(|h| h.carro.clone()).unwrap_or_default() {
            self.suya(t, i, "DejarEnPlaza", Comando::DejarEnPlaza { heroe, asentamiento: p, recurso, cantidad });
        }
        let carga = self.cabe(p, &[(Recurso::Trigo, falta)], self.libre_en_el_carro(i));
        if carga.is_empty() {
            return false;
        }
        let r = self.con_gasto(t, i, p, "SalirAlMundo", Comando::SalirAlMundo { asentamiento: p, heroe, escuadras: vec![], carga });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return false };
        self.ir(t, i, c, destino, Meta::Abastecer(cerco));
        true
    }

    fn lanzar_campana(&mut self, t: Instante, i: usize, p: u64) {
        let escuadras = self.del_campamento(i);
        if escuadras.is_empty() {
            return;
        }
        if self.reforzar_un_cerco(t, i, p) || self.campana_de_cerco(t, i, p) {
            return;
        }
        let heroe = self.bots[i].heroe;
        let carga: Vec<(Recurso, i64)> = Some((Recurso::Trigo, TRIGO_DE_CAMPANA.min(self.libre_en_el_carro(i)))).filter(|x| x.1 > 0).into_iter().collect();
        let companeros = self.companeros_libres(t, i, p);
        let grupo = self.poder_del_grupo(std::iter::once(i).chain(companeros.iter().copied()));
        if let Some((_, ObjetivoAtaque::Campamento(x))) = self.bandidos_cerca(t, i, Some(grupo)).filter(|_| !companeros.is_empty()) {
            let r = self.con_gasto(t, i, p, "ConvocarBatida", Comando::ConvocarEjercito { heroe, escuadras, carga, politica: Politica::Aceptar });
            if let Some(&conv) = r.creadas.first().filter(|_| r.aceptada()) {
                (self.bots[i].convocatoria, self.bots[i].batida, self.bots[i].ultimo_bandido) = (Some((conv, t)), Some(x), t);
                self.cita(t + 10 * MIN, i);
                for j in companeros {
                    let (otro, suyas) = (self.bots[j].heroe, self.del_campamento(j));
                    self.suya(t, j, "UnirseABatida", Comando::UnirseAConvocatoria { heroe: otro, convocatoria: conv, escuadras: suyas, carga: vec![] });
                }
            }
            return;
        }
        if self.rng.por_debajo(100) < CONVOCA_PCT {
            let r = self.con_gasto(t, i, p, "ConvocarEjercito", Comando::ConvocarEjercito { heroe, escuadras, carga, politica: Politica::Aceptar });
            if let Some(&conv) = r.creadas.first().filter(|_| r.aceptada()) {
                self.bots[i].convocatoria = Some((conv, t));
                self.cita(t + 10 * MIN, i);
            }
            return;
        }
        let r = self.con_gasto(t, i, p, "MovilizarEjercito", Comando::MovilizarEjercito { asentamiento: p, heroe, escuadras, carga, politica: Politica::Aceptar, caravana_fundacion: None });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return };
        for j in self.de_plaza.get(&self.bots[i].plaza).cloned().unwrap_or_default() {
            let libre = self.n.heroe(self.bots[j].heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(p as u32) && !h.heroe.esta_herido(t)) && self.bots[j].convocatoria.is_none();
            if j == i || !libre || !matches!(self.bots[j].rol, Rol::Cazador | Rol::Intendente) || self.rng.por_debajo(100) >= SE_UNE_PCT || t < self.bots[j].proxima_salida {
                continue;
            }
            let (otro, suyas) = (self.bots[j].heroe, self.del_campamento(j));
            if self.bots[j].rol == Rol::Intendente {
                self.con_gasto(t, j, p, "UnirseAEjercito", Comando::UnirseAEjercito { asentamiento: p, heroe: otro, ejercito: c, escuadras: suyas, carga: vec![] });
            } else if self.con_gasto(t, j, p, "SalirAlMundo", Comando::SalirAlMundo { asentamiento: p, heroe: otro, escuadras: suyas, carga: vec![] }).aceptada() {
                self.suya(t, j, "UnirseEnCampo", Comando::UnirseEnCampo { heroe: otro, ejercito: c });
            }
        }
        self.al_salir(t, i, c);
    }

    fn unirse_a_convocatoria(&mut self, t: Instante, i: usize, p: u64) {
        if !self.heroe(i).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(p as u32)) {
            return;
        }
        let f = self.faccion_bot(i);
        let Some(conv) = self.n.convocatorias_del_lugar(Lugar::Asentamiento(p as u32)).iter().find(|c| c.faccion == f && !c.integrantes.iter().any(|x| x.heroe == self.bots[i].heroe)).map(|c| c.id) else { return };
        if self.rng.por_debajo(100) < SE_UNE_PCT {
            let (heroe, escuadras) = (self.bots[i].heroe, self.del_campamento(i));
            self.suya(t, i, "UnirseAConvocatoria", Comando::UnirseAConvocatoria { heroe, convocatoria: conv, escuadras, carga: vec![] });
        }
    }

    fn salir_a_cazar(&mut self, t: Instante, i: usize, p: u64) {
        let heroe = self.bots[i].heroe;
        let solo = self.bots[i].temerario && t >= self.bots[i].ultimo_temerario + DIA;
        let escuadras = if solo { vec![] } else { self.del_campamento(i) };
        let r = self.con_gasto(t, i, p, "SalirAlMundo", Comando::SalirAlMundo { asentamiento: p, heroe, escuadras, carga: vec![] });
        let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return };
        if solo {
            self.bots[i].ultimo_temerario = t;
            if let Some((destino, obj)) = self.bandidos_cerca(t, i, None) {
                (self.bots[i].objetivos, self.bots[i].ultimo_bandido) = (OBJETIVOS_POR_SALIDA - 1, t);
                return self.ir(t, i, c, destino, Meta::Atacar(obj));
            }
        }
        self.al_salir(t, i, c);
    }

    fn intendencia(&mut self, t: Instante, i: usize, p: u64) {
        let heroe = self.bots[i].heroe;
        let posicion = self.n.estado().asentamientos[&p].posicion;
        let capacidad = self.libre_en_el_carro(i);
        self.escoltar_carros(t, i, p);
        let obra = self.n.pueblos_de(p).iter().find(|x| !x.falta().is_empty()).map(|x| (x.id, x.falta()));
        if let Some((pueblo, falta)) = obra {
            let carga = self.cabe(p, &falta, capacidad);
            if let Some(destino) = self.n.posicion_de_pueblo(pueblo).filter(|_| !carga.is_empty()) {
                let r = self.con_gasto(t, i, p, "SalirAlMundo", Comando::SalirAlMundo { asentamiento: p, heroe, escuadras: vec![], carga });
                if let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) {
                    return self.ir(t, i, c, destino, Meta::Pueblo(pueblo));
                }
            }
        }
        let espera = self.n.avanzadas_de(p).iter().find_map(|a| a.obra.as_ref().map(|o| (a.id, a.posicion, o.falta())).filter(|(_, _, f)| !f.is_empty()));
        if let Some((avanzada, sitio, falta)) = espera {
            let carga = self.cabe(p, &falta, capacidad);
            if !carga.is_empty() {
                let r = self.con_gasto(t, i, p, "SalirAlMundo", Comando::SalirAlMundo { asentamiento: p, heroe, escuadras: vec![], carga });
                if let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) {
                    return self.ir(t, i, c, sitio, Meta::Avanzada(avanzada));
                }
            }
        }
        if t < self.bots[i].proxima_caravana {
            return;
        }
        let f = self.faccion_bot(i);
        let Some(hermana) = self.n.plazas_de(f).filter(|a| a.id != p).min_by_key(|a| a.posicion.dist(posicion)).map(|a| a.id) else { return };
        let Some(caravana) = self.n.flota_de(p).iter().find(|k| k.estado == EstadoCaravana::Disponible && k.carros.iter().any(|x| x.animal.is_some())).map(|k| k.id) else { return };
        self.bots[i].proxima_caravana = t + CARAVANA_CADA_H * HORA;
        self.suya(t, i, "LlevarCaravanaAlTaller", Comando::LlevarCaravanaAlTaller { caravana });
        if self.n.caravana(caravana).is_some_and(|k| !k.escolta.is_empty()) {
            self.suya(t, i, "QuitarEscolta", Comando::QuitarEscolta { caravana, heroe, escuadras: None });
        }
        self.bots[i].adjunta = !self.bots[i].adjunta;
        let escuadras = self.del_campamento(i);
        let hace_falta = self.defensa_para_el_camino(p, hermana);
        if self.bots[i].adjunta && !escuadras.is_empty() {
            self.suya(t, i, "TerminarCaravana", Comando::TerminarCaravana { caravana });
            let r = self.con_gasto(t, i, p, "MovilizarEjercito", Comando::MovilizarEjercito { asentamiento: p, heroe, escuadras, carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
            let Some(&c) = r.creadas.first().filter(|_| r.aceptada()) else { return };
            self.suya(t, i, "AdjuntarCaravana", Comando::AdjuntarCaravana { caravana, ejercito: c });
            let cantidad = if self.tec.is_some() { tec::CARGA_DE_CARAVANA } else { CARGA_DE_CARAVANA };
            self.suya(t, i, "CargarCaravana", Comando::CargarCaravana { ejercito: c, caravana, asentamiento: p, recurso: Recurso::Trigo, cantidad });
            for j in self.companeros_libres(t, i, p) {
                if self.poder_de_columna(c) >= hace_falta {
                    break;
                }
                let (otro, suyas) = (self.bots[j].heroe, self.del_campamento(j));
                if !suyas.is_empty() && self.con_gasto(t, j, p, "UnirseAlConvoy", Comando::UnirseAEjercito { asentamiento: p, heroe: otro, ejercito: c, escuadras: suyas, carga: vec![] }).aceptada() {
                    self.medidas.unidos_a_caravanas += 1;
                }
            }
            let destino = self.n.estado().asentamientos[&hermana].posicion;
            return self.ir(t, i, c, destino, Meta::Aparcar { caravana, plaza: hermana });
        }
        let mut defensa = 0;
        let cedentes: Vec<(usize, Vec<u64>)> = std::iter::once((i, escuadras)).chain(self.companeros_libres(t, i, p).into_iter().map(|j| (j, self.del_campamento(j)))).collect();
        for (j, suyas) in cedentes {
            if suyas.is_empty() || (j != i && defensa >= hace_falta) {
                continue;
            }
            let poder = self.poder_de_escuadras(j, &suyas);
            let otro = self.bots[j].heroe;
            if self.suya(t, j, "AsignarEscolta", Comando::AsignarEscolta { caravana, heroe: otro, escuadras: suyas }).aceptada() {
                defensa += poder;
                self.medidas.unidos_a_caravanas += (j != i) as u64;
            }
        }
        self.suya(t, i, "TerminarCaravana", Comando::TerminarCaravana { caravana });
        self.suya(t, i, "PrepararCaravana", Comando::PrepararCaravana { caravana, destino: hermana, carga: vec![(Recurso::Trigo, if self.tec.is_some() { tec::CARGA_DE_CARAVANA } else { CARGA_DE_CARAVANA })], salir_en: None, escolta: None });
    }

    fn escoltar_carros(&mut self, t: Instante, i: usize, p: u64) {
        let base = self.n.estado().reglas.economia.combate.poder.defensa_base_caravana;
        let madre = self.n.estado().asentamientos[&p].posicion;
        let carros: Vec<(u64, i64, Vec<u64>)> = self
            .n
            .pueblos_de(p)
            .iter()
            .filter_map(|x| {
                let k = self.n.caravana(x.carro?).filter(|k| k.tipo == TipoCaravana::Acarreo && k.estado == EstadoCaravana::Disponible)?;
                Some((k.id, self.defensa_entre(madre, self.n.posicion_de_pueblo(x.id)?), k.escolta.iter().map(|e| e.heroe).collect()))
            })
            .collect();
        for (carro, hace_falta, duenos) in carros {
            if !duenos.is_empty() {
                if hace_falta <= base {
                    let en_casa = |j: usize| self.heroe(j).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(p as u32));
                    for j in (0..self.bots.len()).filter(|&j| duenos.contains(&self.bots[j].heroe) && en_casa(j)).collect::<Vec<_>>() {
                        let heroe = self.bots[j].heroe;
                        self.suya(t, j, "QuitarEscoltaDelCarro", Comando::QuitarEscolta { caravana: carro, heroe, escuadras: None });
                    }
                }
                continue;
            }
            if hace_falta <= base {
                continue;
            }
            let mut defensa = 0;
            let cedentes: Vec<(usize, Vec<u64>)> = std::iter::once(i).chain(self.companeros_libres(t, i, p)).map(|j| (j, self.del_campamento(j))).collect();
            for (j, suyas) in cedentes {
                if defensa >= hace_falta {
                    break;
                }
                if suyas.is_empty() {
                    continue;
                }
                let (poder, heroe) = (self.poder_de_escuadras(j, &suyas), self.bots[j].heroe);
                if self.suya(t, j, "EscoltarCarro", Comando::AsignarEscolta { caravana: carro, heroe, escuadras: suyas }).aceptada() {
                    defensa += poder;
                    self.medidas.escoltas_de_carros += 1;
                }
            }
        }
    }

    fn cabe(&self, p: u64, pedido: &[(Recurso, i64)], capacidad: i64) -> Vec<(Recurso, i64)> {
        let almacen = &self.n.estado().asentamientos[&p].economia.almacen;
        let mut libre = capacidad;
        pedido
            .iter()
            .filter_map(|&(r, q)| {
                let q = q.min(almacen.cantidad(r)).min(libre);
                libre -= q;
                (q > 0).then_some((r, q))
            })
            .collect()
    }

    fn al_salir(&mut self, t: Instante, i: usize, c: u64) {
        self.bots[i].objetivos = 0;
        self.bots[i].tarea = Tarea::Libre;
        self.elegir(t, i, c);
    }

    fn cita(&mut self, t: Instante, i: usize) {
        self.bots[i].cita += 1;
        let cita = self.bots[i].cita;
        self.programar(t, Accion::Turno { bot: i, cita: Some(cita) });
    }

    fn ir(&mut self, t: Instante, i: usize, c: u64, destino: Punto, meta: Meta) {
        let r = self.suya(t, i, "MarcharA", Comando::MarcharA { ejercito: c, destino });
        let llega = match r.resultado {
            Resultado::Aceptada => self.n.ejercito(c).and_then(|e| e.plan.fin()).unwrap_or(t),
            Resultado::SinCambios => t,
            _ if meta == Meta::Casa => return,
            _ => return self.volver(t, i, c),
        };
        self.bots[i].tarea = Tarea::Ir(meta);
        self.cita(llega.max(t + 1), i);
    }

    fn volver(&mut self, t: Instante, i: usize, c: u64) {
        let destino = match self.casa(i) {
            Some(p) => self.n.estado().asentamientos[&p].posicion,
            None => match self.heroe(i).and_then(|h| h.heroe.residencia) {
                Some(Residencia::Campamento(k)) => self.n.puerta_de_campamento(k).unwrap_or_default(),
                _ => return,
            },
        };
        self.ir(t, i, c, destino, Meta::Casa);
    }

    fn en_columna(&mut self, t: Instante, i: usize, c: u64) {
        let heroe = self.bots[i].heroe;
        let Some(e) = self.n.ejercito(c) else { return };
        if e.columna.lider != heroe || e.en_batalla || e.columna.es_formacion() {
            return;
        }
        if let Some(hasta) = self.heroe(i).and_then(|h| h.heroe.herido_hasta).filter(|&x| x > t) {
            return self.cita(hasta, i);
        }
        if self.bots[i].tarea != Tarea::Ir(Meta::Casa) && !matches!(self.bots[i].tarea, Tarea::Ir(Meta::Atacar(ObjetivoAtaque::Cerco(_)))) && self.casa(i).is_some_and(|p| self.asalto_cerca(t, p)) {
            return self.volver(t, i, c);
        }
        let (viveres, maximo) = (e.columna.viveres.valor_en(t), e.columna.viveres.maximo.unwrap_or(1).max(1));
        let trigo = e.columna.carga.get(&Recurso::Trigo).copied().unwrap_or(0);
        if 100 * viveres < VOLVER_VIVERES_PCT * maximo {
            if trigo > 0 {
                let cantidad = trigo.min(maximo - viveres);
                if self.suya(t, i, "PasarAViveres", Comando::PasarAViveres { heroe, cantidad }).aceptada() {
                    self.medidas.trigo_a_viveres += cantidad;
                }
            } else if self.bots[i].tarea != Tarea::Ir(Meta::Casa) {
                return self.volver(t, i, c);
            }
        }
        match self.bots[i].tarea {
            Tarea::Persiguiendo(presa) => self.seguir_persecucion(t, i, c, presa),
            Tarea::Ir(meta) => {
                if self.n.ejercito(c).is_some_and(|e| e.marchando() && e.plan.fin().is_some_and(|f| f > t)) {
                    let llega = self.n.ejercito(c).and_then(|e| e.plan.fin()).unwrap_or(t);
                    return self.cita(llega, i);
                }
                self.llegar(t, i, c, meta);
            }
            Tarea::Libre => self.elegir(t, i, c),
        }
    }

    fn elegir(&mut self, t: Instante, i: usize, c: u64) {
        let (rol, f) = (self.bots[i].rol, self.faccion_bot(i));
        if self.bots[i].objetivos >= OBJETIVOS_POR_SALIDA || self.casa(i).is_none() || matches!(rol, Rol::Intendente | Rol::Guardian) {
            return self.volver(t, i, c);
        }
        if let Some(presa) = self.presa_a_la_vista(t, c, f) {
            let heroe = self.bots[i].heroe;
            if self.suya(t, i, "Perseguir", Comando::Perseguir { heroe, objetivo: presa }).aceptada() {
                self.bots[i].tarea = Tarea::Persiguiendo(presa);
                return self.seguir_persecucion(t, i, c, presa);
            }
        }
        let aqui = self.n.ejercito(c).map_or_else(Punto::default, |e| e.posicion_en(t));
        let poder = Some(self.poder_de_columna(c));
        let objetivo = match rol {
            Rol::Capitan => {
                let primero = self.rng.por_debajo(3) as usize;
                (0..3).map(|k| 1 + (primero + k) % 3).find_map(|k| if k == 3 { self.bandidos_cerca(t, i, poder) } else { self.enemigo_cerca(f, aqui, k, &self.bots[i].descartadas) })
            }
            _ => self.bandidos_cerca(t, i, poder).filter(|_| !self.bots[i].temerario && self.rng.por_debajo(100) < 30),
        };
        if let Some((_, ObjetivoAtaque::Campamento(_))) = objetivo {
            self.bots[i].ultimo_bandido = t;
        }
        match objetivo {
            Some((destino, obj)) => self.ir(t, i, c, destino, Meta::Atacar(obj)),
            None if rol == Rol::Cazador => {
                let casa = self.n.estado().asentamientos[&self.casa(i).expect("comprobado")].posicion;
                let enemiga = self.enemigo_cerca(f, casa, 0, &BTreeMap::new()).map(|(p, _)| p).filter(|_| self.rng.por_debajo(100) < 50);
                let centro = enemiga.unwrap_or(casa);
                self.bots[i].objetivos += 1;
                for _ in 0..8 {
                    let g = self.rng.por_debajo(360) as i32;
                    let r = RADIO_EXPLORACION / 2 + self.rng.por_debajo(RADIO_EXPLORACION as u64 / 2) as i64;
                    let r = if enemiga.is_some() { r / 3 } else { r };
                    let destino = hacia(centro, r, g);
                    if self.c.mundo.transitable_en(destino.x, destino.y) {
                        return self.ir(t, i, c, destino, Meta::Explorar);
                    }
                }
                self.volver(t, i, c)
            }
            None => self.volver(t, i, c),
        }
    }

    fn donde_esta(&self, presa: Objetivo, t: Instante) -> Option<Punto> {
        match presa {
            Objetivo::Ejercito(x) => self.n.ejercito(x).filter(|_| self.n.en_el_mapa(x)).map(|e| e.posicion_en(t)),
            Objetivo::Caravana(x) => self.n.posicion_de_caravana(x, t),
            Objetivo::Asentamiento(_) => None,
        }
    }

    fn alcance(&self, t: Instante, c: u64, presa: Objetivo) -> Option<Instante> {
        let e = self.n.ejercito(c)?;
        let radio = self.n.estado().reglas.economia.militar.logistica.radio_encuentro;
        let fin = e.plan.fin().unwrap_or(t).max(t);
        (0..=(fin - t) / PASO_ALCANCE).map(|k| t + k * PASO_ALCANCE).find(|&s| self.donde_esta(presa, s).is_some_and(|d| d.dist(e.posicion_en(s)) <= radio))
    }

    fn seguir_persecucion(&mut self, t: Instante, i: usize, c: u64, presa: Objetivo) {
        let radio = self.n.estado().reglas.economia.militar.logistica.radio_encuentro;
        let aqui = self.n.ejercito(c).map_or_else(Punto::default, |e| e.posicion_en(t));
        if self.donde_esta(presa, t).is_some_and(|d| d.dist(aqui) <= radio) {
            self.bots[i].tarea = Tarea::Libre;
            self.bots[i].objetivos += 1;
            let obj = match presa {
                Objetivo::Ejercito(x) => ObjetivoAtaque::Ejercito(x),
                Objetivo::Caravana(x) => ObjetivoAtaque::Caravana(x),
                Objetivo::Asentamiento(x) => ObjetivoAtaque::Asentamiento(x),
            };
            self.atacar(t, i, c, obj);
            return self.cita(t + MIN, i);
        }
        let sigue = self.n.persiguiendo(c).is_some();
        match self.alcance(t + 1, c, presa) {
            Some(cuando) if sigue => self.cita(cuando, i),
            None if sigue => {
                let fin = self.n.ejercito(c).and_then(|e| e.plan.fin()).filter(|&f| f > t).unwrap_or(t + 2 * MIN);
                self.cita(fin, i)
            }
            _ => {
                self.bots[i].tarea = Tarea::Libre;
                self.bots[i].objetivos += 1;
                self.medidas.persecuciones_sin_alcance += 1;
                self.cita(t + MIN, i)
            }
        }
    }

    fn llegar(&mut self, t: Instante, i: usize, c: u64, meta: Meta) {
        let heroe = self.bots[i].heroe;
        self.bots[i].tarea = Tarea::Libre;
        match meta {
            Meta::Cercar(plaza) => self.plantar(t, i, c, plaza),
            Meta::Abastecer(cerco) => {
                let cantidad = self.lo_que_lleva(c, Recurso::Trigo);
                self.suya(t, i, "DepositarEnCerco", Comando::DepositarEnCerco { ejercito: c, cerco, recurso: Recurso::Trigo, cantidad });
                self.volver(t, i, c)
            }
            Meta::Reforzar(cerco) => {
                if !self.suya(t, i, "EntrarEnCerco", Comando::EntrarEnCerco { cerco, heroe }).aceptada() {
                    self.volver(t, i, c)
                }
            }
            Meta::Atacar(obj) => {
                self.atacar(t, i, c, obj);
                self.bots[i].objetivos += 1;
                self.cita(t + MIN, i);
            }
            Meta::Explorar => self.elegir(t, i, c),
            Meta::Pueblo(pueblo) => {
                self.suya(t, i, "EntregarMateriales", Comando::EntregarMateriales { ejercito: c, pueblo });
                self.volver(t, i, c)
            }
            Meta::Avanzada(avanzada) => {
                self.suya(t, i, "EntregarMaterialesAAvanzada", Comando::EntregarMaterialesAAvanzada { ejercito: c, avanzada });
                self.volver(t, i, c)
            }
            Meta::Aparcar { caravana, plaza } => {
                let f = self.faccion_bot(i);
                let suya = |id: u64| self.n.estado().asentamientos.get(&id).is_some_and(|a| a.faccion == f);
                let origen = self.n.caravana(caravana).map_or(0, |k| k.origen as u64);
                let de_los_suyos = suya(plaza) && suya(origen) && self.casa(i) != Some(plaza);
                let la_lleva = self.n.ejercito(c).is_some_and(|e| e.caravanas_adjuntas.contains(&caravana));
                let b = self.n.bloqueos();
                let sin_batalla = !b.asentamientos.contains(&(plaza as u32)) && !b.ejercitos.contains(&c) && !b.heroes.contains(&heroe);
                if de_los_suyos && la_lleva && sin_batalla && self.esperada(t, i, "GuarnecerHermana", Comando::Guarnecer { asentamiento: plaza, heroe }).aceptada() {
                    if self.esperada(t, i, "SoltarCaravana", Comando::SoltarCaravana { ejercito: c, caravana, heroe }).aceptada() {
                        let lleva: Vec<(Recurso, i64)> = self.n.caravana(caravana).map(|k| k.contenido.iter().map(|(&r, &q)| (r, q)).collect()).unwrap_or_default();
                        for (recurso, cantidad) in lleva {
                            self.suya(t, i, "DescargarEnLaHermana", Comando::MoverCargaAparcada { caravana, recurso, cantidad, cargar: false });
                        }
                        self.esperada(t, i, "EnviarCaravanaAlOrigen", Comando::EnviarCaravanaAlOrigen { caravana });
                    }
                    self.esperada(t, i, "SalirDeAsentamiento", Comando::SalirDeAsentamiento { asentamiento: plaza, heroe });
                }
                self.volver(t, i, c)
            }
            Meta::Casa => self.entrar(t, i, c),
        }
    }

    fn entrar(&mut self, t: Instante, i: usize, c: u64) {
        let heroe = self.bots[i].heroe;
        let ejercito = self.n.ejercito(c).is_some_and(|e| e.columna.tipo == TipoColumna::Ejercito);
        self.bots[i].proxima_salida = t + DESCANSO_MIN * MIN;
        let r = match (self.casa(i), self.heroe(i).and_then(|h| h.heroe.residencia)) {
            (Some(p), _) => {
                if self.n.ejercito(c).is_some_and(|e| 100 * e.columna.viveres.valor_en(t) < 50 * e.columna.viveres.maximo.unwrap_or(1)) {
                    self.con_gasto(t, i, p, "Repostar", Comando::Repostar { heroe, asentamiento: p });
                }
                if ejercito {
                    let adjuntas = self.n.ejercito(c).map_or_else(Vec::new, |e| e.caravanas_adjuntas.clone());
                    for caravana in adjuntas {
                        self.suya(t, i, "SoltarCaravana", Comando::SoltarCaravana { ejercito: c, caravana, heroe });
                    }
                    self.suya(t, i, "Guarnecer", Comando::Guarnecer { asentamiento: p, heroe })
                } else {
                    self.suya(t, i, "EntrarEnAsentamiento", Comando::EntrarEnAsentamiento { asentamiento: p, heroe })
                }
            }
            (None, Some(Residencia::Campamento(k))) => self.suya(t, i, "EntrarEnCampamento", Comando::EntrarEnCampamento { campamento: k, heroe }),
            _ => return,
        };
        if !r.aceptada() {
            self.cita(t + TURNO_MIN * MIN, i);
            self.bots[i].tarea = Tarea::Libre;
            self.bots[i].objetivos = OBJETIVOS_POR_SALIDA;
        }
    }

    fn vale_la_pena_asediar(&mut self, t: Instante, i: usize, c: u64, p: u64) -> bool {
        let heroe = self.bots[i].heroe;
        if !self.suya(t, i, "Inspeccionar", Comando::Inspeccionar { heroe, objetivo: Objetivo::Asentamiento(p) }).aceptada() {
            return true;
        }
        let Some(Contenido::Plaza { heroes, .. }) = self.n.informes_de_inspeccion(heroe).iter().find(|x| x.objetivo == Objetivo::Asentamiento(p)).map(|x| x.contenido.clone()) else { return true };
        let defensa = self.defensa_supuesta(t, p, &heroes);
        100 * (self.poder_de_columna(c) + self.poder_que_puede_venir(i, c, p)) >= MARGEN_ASEDIO_PCT * defensa
    }

    fn poder_que_puede_venir(&self, i: usize, c: u64, p: u64) -> i64 {
        let Some(puerta) = self.n.estado().asentamientos.get(&p).map(|a| a.posicion) else { return 0 };
        let yo = self.faccion_bot(i);
        let pueden = (0..self.bots.len()).filter(|&j| {
            let b = &self.bots[j];
            b.rol != Rol::Guardian && self.faccion_bot(j) == yo && self.n.estado().ejercito_de_heroe(b.heroe) != Some(c) && self.casa(j).is_some_and(|x| self.n.estado().asentamientos[&x].posicion.dist(puerta) <= RADIO_CAMPANA)
        });
        self.poder_del_grupo(pueden)
    }

    fn defensa_supuesta(&self, t: Instante, p: u64, dentro: &[u64]) -> i64 {
        let n = &self.n;
        let cr = &n.estado().reglas.economia.combate;
        let reside = Some(Residencia::Asentamiento(p as u32));
        let mut escuadras: Vec<militar::escuadra::Escuadra> = n.heroes().filter(|h| h.heroe.residencia == reside).flat_map(|h| h.heroe.escuadras.iter().filter(|s| s.en_guarnicion)).cloned().collect();
        let mut heroes = 0;
        for h in dentro.iter().filter_map(|&h| n.heroe(h)).filter(|h| !h.heroe.esta_herido(t)) {
            heroes += 1;
            let activas = h.heroe.escuadras_del_loadout_activo();
            let suyas = h.heroe.escuadras.iter().filter(|s| if h.heroe.residencia == reside { activas.contains(&s.id) && s.contenedor == Contenedor::Campamento && !s.en_guarnicion } else { matches!(s.contenedor, Contenedor::Ejercito(_)) });
            escuadras.extend(suyas.cloned());
        }
        let poder = combate::resolucion::poder_total(cr, &escuadras, true) + heroes * cr.poder.poder_por_heroe;
        (poder as i128 * cr.poder.ventaja_defensor as i128 / 1_000_000 * n.multiplicador_de_plaza(p) as i128 / 1_000_000) as i64
    }

    fn atacar(&mut self, t: Instante, i: usize, c: u64, obj: ObjetivoAtaque) {
        let heroe = self.bots[i].heroe;
        let (yo, contra) = (self.faccion_bot(i), self.faccion_de(obj));
        let neutral_sin_caravanas = matches!(obj, ObjetivoAtaque::Ejercito(x) if self.n.ejercito(x).is_some_and(|e| e.caravanas_adjuntas.is_empty()) && self.n.estado().fundacion.de_columna(x).is_none() && contra.is_some_and(|f| self.n.relacion(yo, f).is_none()));
        let declara_guerra = contra.is_some_and(|f| f != yo && self.n.relacion(yo, f) != Some(Relacion::Guerra));
        let antes = Antes::de(&self.n, c, obj);
        let solo = self.n.soldados_de_columna(c) == Some(0);
        let esperado = contra.filter(|_| declara_guerra && !neutral_sin_caravanas && self.pol.is_some()).map(|f| (yo, f, self.n.estado().politica.relaciones.arrastre(yo, f)));
        let version = self.n.version();
        let r = self.suya(t, i, "Atacar", Comando::Atacar { heroe, objetivo: obj, declara_guerra });
        if !r.aceptada() {
            return;
        }
        if let Some(e) = esperado {
            self.pol_tras_guerra_obligada(version, Some(e));
        }
        self.medidas.ataques_solos += (solo && matches!(obj, ObjetivoAtaque::Campamento(_))) as u64;
        let ef = auditmil::comparar(&self.n, &antes, t, &[c], obj);
        self.apuntar_combate(t, c, obj, &ef);
    }

    fn antes_del_asedio(&mut self, cerco: u64) {
        let Some(x) = self.n.cerco(cerco) else { return };
        let (plaza, lider) = (x.plaza, x.lider);
        let Some(bot) = self.bots.iter().position(|b| b.heroe == lider) else { return };
        let Some(recursos) = auditmil::Asalto::antes(&self.n, cerco) else { return };
        let antes = recursos.columnas().first().map(|&c| Antes::de(&self.n, c, ObjetivoAtaque::Asentamiento(plaza)));
        self.asedios.insert(cerco, AsedioAbierto { bot, plaza, antes, recursos });
    }

    fn fin_del_asedio(&mut self, t: Instante, cerco: u64) {
        let Some(AsedioAbierto { bot, plaza, antes, recursos }) = self.asedios.remove(&cerco) else { return };
        self.combate.conservacion += recursos.creado(&self.n, cerco);
        let Some(antes) = antes else { return };
        let columnas = recursos.columnas();
        let obj = ObjetivoAtaque::Asentamiento(plaza);
        let ef = auditmil::comparar(&self.n, &antes, t, columnas, obj);
        self.apuntar_combate(t, columnas[0], obj, &ef);
        self.programar(t, Accion::Elegir { bot, columna: columnas[0], plaza, cerco });
    }

    fn quedarsela(&mut self, t: Instante, i: usize, c: u64, p: u64, cerco: u64) {
        let Some((atacante, contra)) = self.n.cerco(cerco).filter(|x| x.eleccion.is_some()).map(|x| (x.atacante, x.defensor)) else { return };
        let Some((rey, cuenta)) = self.n.faccion(atacante).and_then(|x| x.rey).and_then(|h| self.n.heroe(h).map(|x| (h, x.cuenta.clone()))) else { return };
        let antes = Antes::de(&self.n, c, ObjetivoAtaque::Asentamiento(p));
        let habia = auditmil::recursos(&self.n);
        if !self.segura(t, &cuenta, "ElegirFinDeCerco", Comando::ElegirFinDeCerco { heroe: rey, cerco, fin: FinDeAsalto::Quedarsela, tributo: None }).aceptada() {
            return;
        }
        self.combate.conservacion += auditmil::recursos(&self.n).iter().zip(habia).filter(|(&hay, habia)| hay > *habia).count() as u64;
        let (bien, danada) = auditmil::conquista(&self.n, &antes, t, p, atacante);
        self.combate.cascada += (!bien) as u64;
        self.medidas.conquistas.push((t, p, contra, atacante, danada));
        if danada {
            self.medidas.murallas_danadas.insert(p, (t, None));
        }
        self.quedarse(t, i, c, p);
    }

    fn apuntar_combate(&mut self, t: Instante, c: u64, obj: ObjetivoAtaque, ef: &auditmil::Efecto) {
        self.combate.sumar(&ef.v);
        let m = &mut self.medidas;
        ef.bajas_por_tropa.iter().for_each(|(&tr, &q)| *m.bajas_por_tropa.entry(tr).or_insert(0) += q);
        m.heridos += ef.heridos;
        m.ms_herido += ef.heridos as i64 * self.n.estado().reglas.economia.militar.heroe.herido;
        let Some(h) = ef.combate() else { return };
        let tipo = match obj {
            ObjetivoAtaque::Ejercito(_) => "columna",
            ObjetivoAtaque::Caravana(_) => "caravana",
            ObjetivoAtaque::Campamento(_) => "campamento",
            ObjetivoAtaque::Asentamiento(_) => "asedio",
            ObjetivoAtaque::Pueblo(_) => "pueblo",
            ObjetivoAtaque::Avanzada(_) => "avanzada",
            ObjetivoAtaque::Cerco(_) => "cerco",
        };
        let gana = matches!(h.codigo.as_str(), "combate.caravana_interceptada" | "combate.campamento_destruido" | "combate.asedio_conquista" | "combate.pueblo_saqueado" | "combate.avanzada_destruida" | "combate.avanzada_en_ruinas" | "combate.avanzada_saqueada") || (h.codigo == "combate.resuelto" && h.dato("ganaElAtacante") == 1) || (h.codigo == "cerco.salida" && h.dato("gana") == 1);
        let defensa = [h.dato("poderDefensor"), h.dato("defensa"), h.dato("poderCampamento")].into_iter().max().unwrap_or(0);
        m.combates.push(Combate { tipo, gana_atacante: gana, poder_a: h.dato("poderAtacante"), poder_d: defensa, t });
        m.chatarra_generada += h.dato("chatarra");
        match h.codigo.as_str() {
            "combate.caravana_interceptada" => m.asaltos.push((h.dato("aguante") == 1, h.dato("destruida") == 1, h.dato("carros"))),
            "combate.caravana_resiste" => m.asaltos_resistidos[h.dato("aguante") as usize] += 1,
            "combate.campamento_destruido" => {
                let heroes = self.n.ejercito(c).map_or(1, |e| e.columna.participantes.len()).clamp(1, 5) as i64;
                m.monedas_por_heroe.extend(std::iter::repeat_n(h.dato("monedas") / heroes, heroes as usize));
            }
            "combate.pueblo_saqueado" => m.saqueado_de_pueblos += h.dato("saqueado"),
            _ => {}
        }
        m.carros_perdidos_adjuntas += ef.hechos.iter().filter(|x| x.codigo == "ejercito.caravanas_perdidas").map(|x| x.dato("carros")).sum::<i64>();
        let llena = match obj {
            ObjetivoAtaque::Pueblo(_) => self.n.estado().reglas.economia.combate.pueblos.mineros,
            ObjetivoAtaque::Avanzada(x) => soldados_de_serie_completa(&self.n, x).0,
            _ => 0,
        };
        match (obj, ef.serie) {
            (ObjetivoAtaque::Avanzada(x), (_, None)) => drop(m.reponiendo_avanzada.remove(&x)),
            (ObjetivoAtaque::Pueblo(x), (antes, Some((d, _)))) => apuntar_reposicion(m.reponiendo.entry(x).or_default(), antes, d, llena, t),
            (ObjetivoAtaque::Avanzada(x), (antes, Some((d, _)))) => apuntar_reposicion(m.reponiendo_avanzada.entry(x).or_default(), antes, d, llena, t),
            _ => {}
        }
    }

    fn quedarse(&mut self, t: Instante, i: usize, c: u64, p: u64) {
        let Some(casa) = self.casa(i) else { return };
        if self.n.estado().militar.residentes_de(casa).count() <= 2 {
            return;
        }
        let heroe = self.bots[i].heroe;
        let r = if self.pol.is_some() {
            self.suya(t, i, "CambiarResidencia", Comando::CambiarResidencia { heroe, asentamiento: p })
        } else {
            self.admin(t, "FijarResidencia", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(p as u32)) })
        };
        if r.aceptada() {
            self.volver(t, i, c);
        }
    }

    fn faccion_de(&self, obj: ObjetivoAtaque) -> Option<u32> {
        let n = &self.n;
        match obj {
            ObjetivoAtaque::Ejercito(x) => n.ejercito(x).and_then(|e| e.columna.faccion),
            ObjetivoAtaque::Caravana(x) => n.caravana(x).and_then(|k| self.faccion_de_plaza(k.origen as u64)),
            ObjetivoAtaque::Campamento(_) => None,
            ObjetivoAtaque::Cerco(x) => n.estado().cercos.cercos.get(&x).map(|c| c.atacante),
            ObjetivoAtaque::Asentamiento(p) => self.faccion_de_plaza(p),
            ObjetivoAtaque::Pueblo(x) => n.pueblo(x).and_then(|(madre, _)| self.faccion_de_plaza(madre)),
            ObjetivoAtaque::Avanzada(x) => n.avanzada(x).and_then(|(madre, _)| madre).and_then(|m| self.faccion_de_plaza(m)),
        }
    }

    fn observar(&mut self, t: Instante) {
        self.programar(t + OBSERVAR_MIN * MIN, Accion::Observar);
        self.leer();
        if t % DIA < OBSERVAR_MIN * MIN {
            self.muestrear(t / DIA);
        }
        self.comprobar(t);
        if self.pol.is_some() {
            self.pol_observar(t);
        }
        if self.tec.is_some() {
            self.tec_observar(t);
        }
    }

    fn leer(&mut self) {
        let Some(cambios) = self.n.cambios_desde(self.visto) else {
            self.violaciones.registro += self.n.version() - self.visto;
            self.visto = self.n.version();
            return;
        };
        let mut hechos = Vec::new();
        let mut cronica = Vec::new();
        let con_cronica = self.tec.is_some();
        for c in cambios {
            hechos.extend(c.eventos.iter().map(|e| (e.codigo.to_string(), e.en, e.ejercitos.clone(), e.asentamientos.clone(), e.datos.clone(), e.valores.clone())));
            if con_cronica {
                cronica.extend(c.eventos.iter().filter(|e| e.codigo == "cronica.entrada").map(|e| nucleo::proyeccion::eventos::evento_dominio(&self.n, e, c.version)));
            }
            self.visto = c.version;
        }
        if let Some(x) = &mut self.tec {
            x.emitida.append(&mut cronica);
        }
        for (codigo, t, ejercitos, plazas, datos, valores) in hechos {
            self.hecho(&codigo, t, &ejercitos, &plazas, &datos);
            if self.pol.is_some() {
                self.pol_hecho(&codigo, t, &plazas, &datos, &valores);
            }
            if self.tec.is_some() {
                self.tec_hecho(&codigo, t, &datos, &valores);
            }
        }
    }

    fn hecho(&mut self, codigo: &str, t: Instante, ejercitos: &[u64], plazas: &[u64], datos: &[(&'static str, i64)]) {
        let dato = |k: &str| datos.iter().find(|(c, _)| *c == k).map_or(0, |&(_, v)| v);
        *self.medidas.hechos.entry(codigo.to_string()).or_insert(0) += 1;
        let m = &mut self.medidas;
        match codigo {
            "tropas.desercion" => {
                let (desertores, escuadra) = (dato("desertores"), dato("escuadra") as u64);
                if let Some((_, s)) = self.n.escuadra(escuadra) {
                    *m.desertores_por_tropa.entry(s.tropa).or_insert(0) += desertores;
                }
                match ejercitos.first().and_then(|&c| self.n.ejercito(c)) {
                    Some(e) => {
                        m.desertores_columna += desertores;
                        let v = &e.columna.viveres;
                        self.militares.hambre += (v.t0 <= t && v.valor_en(t) > 0) as u64;
                    }
                    None if ejercitos.is_empty() => m.desertores_guarnicion += desertores,
                    None => m.desertores_columna += desertores,
                }
            }
            "tropas.reclutadas" => {
                if let Some((_, s)) = self.n.escuadra(dato("escuadra") as u64) {
                    *m.reclutados_por_tropa.entry(s.tropa).or_insert(0) += dato("reclutados");
                }
            }
            "bandidos.caravana_saqueada" | "bandidos.saqueo_rechazado" | "bandidos.caravana_interceptada" | "bandidos.caravana_escapa" => {
                let gana = matches!(codigo, "bandidos.caravana_saqueada" | "bandidos.caravana_interceptada");
                m.combates.push(Combate { tipo: "acoso", gana_atacante: gana, poder_a: dato("poderBandido"), poder_d: dato("defensa"), t });
                let base = self.n.estado().reglas.economia.combate.poder.defensa_base_caravana;
                let clase = if !ejercitos.is_empty() { 0 } else if dato("defensa") == base || dato("directo") == 1 { 2 } else { 1 };
                m.acosos_por_defensa[clase][0] += 1;
                m.acosos_por_defensa[clase][1] += gana as u64;
            }
            "pueblo.guarnicion_repuesta" => {
                let pueblo = dato("pueblo") as u64;
                if let Some((desde, perdidos)) = m.reponiendo.get_mut(&pueblo).and_then(|q| q.pop_front()) {
                    let cada = self.n.estado().reglas.economia.combate.pueblos.cada_minero;
                    self.militares.reposicion += (t != desde + perdidos * cada) as u64;
                    m.reposiciones_pueblo.push(t - desde);
                }
            }
            "avanzada.guarnicion_repuesta" => {
                let avanzada = dato("avanzada") as u64;
                if let Some((desde, perdidos)) = m.reponiendo_avanzada.get_mut(&avanzada).and_then(|q| q.pop_front()) {
                    let cada = soldados_de_serie_completa(&self.n, avanzada).1;
                    self.militares.reposicion += (t != desde + perdidos * cada) as u64;
                    m.reposiciones_avanzada.push(t - desde);
                }
            }
            "cerco.turno_cerrado" | "cerco.fase_ganada" => {
                let (cerco, en) = (dato("cerco") as u64, if codigo == "cerco.fase_ganada" { dato("siguiente") } else { dato("en") });
                self.programar(en - 1, Accion::AntesDelAsedio { cerco });
                self.programar(en, Accion::FinDelAsedio { cerco });
            }
            "cerco.acabado" => m.cercos_acabados[dato("motivo") as usize] += 1,
            "asentamiento.ruinas" => {
                if let Some(&p) = plazas.first() {
                    m.ruinas.push((t, p));
                }
            }
            _ => {}
        }
    }

    fn comprobar(&mut self, t: Instante) {
        if t % (6 * HORA) < OBSERVAR_MIN * MIN || t >= self.fin {
            self.violaciones.sumar(&auditar_cola(&self.n));
            self.violaciones.sumar(&auditar_contenedores(&self.n));
        }
        let n = &self.n;
        let e = n.estado();
        let v = &mut self.militares;
        for h in n.heroes() {
            let antes = self.experiencia_heroe.insert(h.heroe.id, h.heroe.experiencia);
            v.experiencia += antes.is_some_and(|a| h.heroe.experiencia < a) as u64;
            for s in &h.heroe.escuadras {
                let antes = self.experiencia.insert(s.id, (s.experiencia, s.nivel));
                v.experiencia += antes.is_some_and(|(x, nv)| s.experiencia < x || s.nivel < nv) as u64;
            }
        }
        let herido = e.reglas.economia.militar.heroe.herido;
        v.herido += n.heroes().filter(|h| h.heroe.herido_hasta.is_some_and(|x| x > t + herido)).count() as u64;
        let activas: Vec<&combate::ciclo::Batalla> = n.batallas_activas().collect();
        v.batalla += n.batallas().filter(|b| !b.ticket.contexto.tiene_convocatoria()).count() as u64;
        v.batalla += activas.iter().filter(|b| !b.en_convocatoria(t)).count() as u64;
        v.batalla += e.ejercitos.values().filter(|x| x.en_batalla && !activas.iter().any(|b| b.bloqueo.ejercitos.contains(&x.id))).count() as u64;
        let citas: BTreeSet<u64> = e.cola.volcar().iter().filter(|ev| e.generaciones.es_vigente(ev.clave) && matches!(ev.carga, Carga::Militar(SucesoMilitar::Desercion))).map(|ev| ev.clave.entidad).collect();
        for x in e.ejercitos.values().filter(|x| !x.en_batalla) {
            if !x.columna.participantes.is_empty() && x.columna.participantes.iter().all(|p| n.heroe(p.heroe).is_some_and(|h| matches!(h.heroe.presencia.ubicacion, Ubicacion::Cerco(_)))) {
                continue;
            }
            let soldados = n.soldados_de_columna(x.id).unwrap_or(0);
            let hambre = x.columna.viveres.valor_en(t) <= 0 && soldados > 0;
            v.hambre += (hambre != citas.contains(&x.id)) as u64;
        }
        for &(_, p) in &self.medidas.ruinas {
            let (dentro, reside) = (Ubicacion::Asentamiento(p as u32), Some(Residencia::Asentamiento(p as u32)));
            let flota = e.comercio.flota.iter().any(|k| k.origen as u64 == p && k.tipo != TipoCaravana::Construccion);
            v.ruina += (e.asentamientos.contains_key(&p) || flota || n.heroes().any(|h| h.heroe.presencia.ubicacion == dentro || h.heroe.residencia == reside)) as u64;
        }
        for (p, (_, reparada)) in self.medidas.murallas_danadas.iter_mut().filter(|(_, (_, r))| r.is_none()) {
            if e.asentamientos.get(p).is_some_and(|a| !a.economia.recintos.iter().any(|r| r.danado())) {
                *reparada = Some(t);
            }
        }
    }

    fn muestrear(&mut self, dia: i64) {
        let n = &self.n;
        let e = n.estado();
        let escuadras = n.heroes().flat_map(|h| h.heroe.escuadras.iter());
        let (mut soldados, mut en_columna, mut en_guarnicion) = (0, 0, 0);
        for s in escuadras {
            soldados += s.cantidad;
            en_columna += s.cantidad * matches!(s.contenedor, Contenedor::Ejercito(_)) as i64;
            en_guarnicion += s.cantidad * s.en_guarnicion as i64;
        }
        let vivas: BTreeSet<u32> = e.asentamientos.values().map(|a| a.faccion).collect();
        let guerras = e.politica.relaciones.activas().filter(|r| r.tipo == politica::relaciones::TipoRelacion::Guerra).count();
        let exiliados = self.bots.iter().filter(|b| n.heroe(b.heroe).is_some_and(|h| matches!(h.heroe.residencia, Some(Residencia::Campamento(_))))).count();
        let mut niveles: Vec<u32> = Vec::new();
        let mut liderazgos: Vec<i64> = Vec::new();
        let mut escuadras_propias: Vec<usize> = Vec::new();
        for h in self.bots.iter().filter_map(|b| n.heroe(b.heroe)) {
            niveles.push(h.heroe.nivel);
            liderazgos.push(h.heroe.liderazgo_base);
            escuadras_propias.push(h.heroe.escuadras.iter().filter(|s| s.cantidad > 0).count());
        }
        let (nivel_heroe, liderazgo_mediano, escuadras_por_heroe) = (cuantiles(&mut niveles), cuantiles(&mut liderazgos)[0], cuantiles(&mut escuadras_propias)[0]);
        self.muestras.push(Muestra {
            dia: dia as u32,
            soldados,
            en_columna,
            en_guarnicion,
            columnas_en_el_mapa: e.ejercitos.keys().filter(|&&c| n.en_el_mapa(c)).count(),
            plazas: e.asentamientos.len(),
            facciones_vivas: vivas.len(),
            guerras,
            heroes_exiliados: exiliados,
            bandidos: n.campamentos_de_bandidos().count(),
            nivel_heroe,
            liderazgo_mediano,
            escuadras_por_heroe,
        });
    }
}

fn distancia_a_segmento(x: Punto, a: Punto, b: Punto) -> i64 {
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let largo = dx * dx + dy * dy;
    let k = if largo == 0.0 { 0.0 } else { ((((x.x - a.x) as f64) * dx + ((x.y - a.y) as f64) * dy) / largo).clamp(0.0, 1.0) };
    x.dist(Punto::new(a.x + (k * dx) as i64, a.y + (k * dy) as i64))
}

fn soldados_de_serie_completa(n: &Nucleo, avanzada: u64) -> (i64, Instante) {
    let e = n.estado();
    let cr = &e.reglas.economia.combate;
    let escuadras = e.combate.avanzadas.get(&avanzada).map_or(&[][..], |g| &g.escuadras);
    (escuadras.iter().map(|s| cr.militar.tropas.tropa(s.tropa).unidades).sum(), combate::avanzada::reposicion_en(cr, escuadras, 0))
}

fn apuntar_reposicion(q: &mut VecDeque<(Instante, i64)>, antes: Option<(i64, bool)>, despues: i64, llena: i64, t: Instante) {
    let (a, completa) = antes.unwrap_or((llena, true));
    if despues < a {
        match q.back_mut() {
            Some(abierta) if !completa => abierta.1 += a - despues,
            _ => q.push_back((t, a - despues)),
        }
    }
}

pub fn huella(c: &Corrida) -> [u8; 32] {
    c.nucleo.hash_estado()
}

fn descontar(pedido: &mut [(Recurso, i64)], cargado: &[(Recurso, i64)]) {
    for &(r, q) in cargado {
        if let Some(x) = pedido.iter_mut().find(|x| x.0 == r) {
            x.1 -= q;
        }
    }
}

fn hacia(centro: Punto, r: i64, grados: i32) -> Punto {
    let (c, s) = trazado::cos_sen_1000(grados);
    Punto::new(centro.x + r * i64::from(c) / 1000, centro.y + r * i64::from(s) / 1000)
}

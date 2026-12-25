use crate::geo::{Cargado, Geo};
use base::{Instante, Punto, Rng, MS_POR_MINUTO};
use nucleo::{Ajustes, Arranque, Comando, InformeViabilidad, Nucleo, Peticion, Reglas, Resultado};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::time::{Duration, Instant};
use territorio::Viabilidad;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;

pub const NACEN_EN_HORAS: i64 = 48;
pub const CANDIDATOS: usize = 25;
pub const ANILLO_CAMPAMENTO: (i64, i64) = (60_000, 150_000);
pub const ANILLO_PLAZA: (i64, i64) = (60_000, 100_000);
pub const REINTENTO_MIN: i64 = 10;
pub const MAX_REINTENTOS: u32 = 6;
pub const NIVEL_FACCION_2_H: i64 = 48;
pub const NIVEL_FACCION_3_H: i64 = 144;
pub const EXPANSION_CADA_H: i64 = 12;
pub const EXPANSION_PAUSA_H: i64 = 72;
pub const ASCENSO_CADA_MIN: i64 = 60;
pub const VELOCIDAD: i64 = 500;
pub const VIVERES: i64 = 35_000;

pub fn cuenta_de_gobernador(plaza: u64) -> String {
    format!("g{plaza}")
}

pub fn gobernador_de_oficio(n: &mut Nucleo, t: Instante, plaza: u64) -> Option<u64> {
    let (faccion, puerta) = n.estado().asentamientos.get(&plaza).map(|a| (a.faccion, a.posicion))?;
    let rey = n.faccion(faccion).and_then(|f| f.rey)?;
    let cuenta_rey = n.heroe(rey)?.cuenta.clone();
    let cuenta = cuenta_de_gobernador(plaza);
    let columna = n.crear_ejercito(t, &cuenta, faccion, puerta, VELOCIDAD, VIVERES).ok()?;
    let gobernador = n.ejercito(columna)?.columna.lider;
    use asentamiento::Cargo::{Gobernador, MaestroObras, Tesorero};
    let ordenes = [
        (cuenta.clone(), Comando::CambiarResidencia { heroe: gobernador, asentamiento: plaza }),
        (cuenta.clone(), Comando::Guarnecer { asentamiento: plaza, heroe: gobernador }),
        (cuenta_rey, Comando::AsignarCargoLocal { heroe: rey, asentamiento: plaza, cargo: Gobernador, designado: gobernador }),
        (cuenta.clone(), Comando::AsignarCargoLocal { heroe: gobernador, asentamiento: plaza, cargo: Tesorero, designado: gobernador }),
        (cuenta.clone(), Comando::AsignarCargoLocal { heroe: gobernador, asentamiento: plaza, cargo: MaestroObras, designado: gobernador }),
    ];
    for (i, (actor, c)) in ordenes.into_iter().enumerate() {
        if !n.aplicar_en(t, Peticion::nueva(&actor, &format!("gob-{plaza}-{i}"), c)).aceptada() {
            return None;
        }
    }
    Some(gobernador)
}
const RECHAZO_CONDENADA: &str = "batch.sitio_condenado";

pub struct Fundacion {
    pub instante: Instante,
    pub primera: bool,
    pub tras_ms: i64,
    pub verde: bool,
}

#[derive(Default)]
pub struct Registros {
    pub rechazos: BTreeMap<String, u64>,
    pub fundaciones: Vec<Fundacion>,
    pub renuncias: Vec<(u32, bool)>,
    pub ascensos: BTreeMap<String, u64>,
    pub viab_llamadas: u64,
    pub viab_tiempo: Duration,
}

pub struct Corrida {
    pub nucleo: Nucleo,
    pub reg: Registros,
    pub facciones: u32,
    pub pared: Duration,
}

#[derive(Clone, Copy, Debug)]
enum Accion {
    Nace(u32),
    Buscar { f: u32, reintento: u32, desde: Instante, primera: bool },
    Fundar { f: u32, reintento: u32, desde: Instante, primera: bool },
    Expansion(u32),
    Ascenso { plaza: u64 },
    NivelFaccion { f: u32, nivel: u32 },
}

struct Faccion {
    ejercito: u64,
    campamento: usize,
    ocupada: bool,
    plazas: Vec<u64>,
    pausa_hasta: Instante,
}

struct Sim<'a> {
    n: Nucleo,
    geo: &'a Geo,
    rng: Rng,
    fin: Instante,
    cola: BinaryHeap<Reverse<(Instante, usize)>>,
    acciones: Vec<Accion>,
    facciones: Vec<Faccion>,
    reg: Registros,
    contador: u64,
    estres: bool,
}

pub fn nucleo_nuevo(c: &Cargado, semilla: u64) -> Nucleo {
    let mut reglas = Reglas::default();
    let bandidos = &mut std::sync::Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (bandidos.radio_ataque_caravana, bandidos.anillo_minimo, bandidos.anillo_maximo) = (0, 0, 0);
    Nucleo::nuevo(Arranque {
        reglas,
        ajustes: Ajustes::default(),
        semilla,
        inicio: 0,
        rutas: c.rutas.clone(),
        mundo_hash: c.mundo.hash().into(),
        mundo: Some(c.mundo.clone()),
    })
}

pub fn simular(c: &Cargado, geo: &Geo, facciones: u32, dias: u32, semilla: u64, estres: bool) -> Corrida {
    let t0 = Instant::now();
    let mut s = Sim {
        n: nucleo_nuevo(c, semilla),
        geo,
        rng: Rng::derivado(semilla, "batch-territorio"),
        fin: dias as i64 * 24 * HORA,
        cola: BinaryHeap::new(),
        acciones: Vec::new(),
        facciones: Vec::new(),
        reg: Registros::default(),
        contador: 0,
        estres,
    };
    s.nacimientos(facciones);
    s.correr();
    Corrida { nucleo: s.n, reg: s.reg, facciones, pared: t0.elapsed() }
}

impl Sim<'_> {
    fn programar(&mut self, t: Instante, a: Accion) {
        if t <= self.fin {
            self.acciones.push(a);
            self.cola.push(Reverse((t, self.acciones.len() - 1)));
        }
    }

    fn nacimientos(&mut self, facciones: u32) {
        let mut ts: Vec<i64> = (0..facciones).map(|_| self.rng.por_debajo((NACEN_EN_HORAS * HORA) as u64) as i64).collect();
        ts.sort_unstable();
        for (i, t) in ts.into_iter().enumerate() {
            self.programar(t, Accion::Nace(i as u32 + 1));
        }
    }

    fn correr(&mut self) {
        while let Some(Reverse((t, i))) = self.cola.pop() {
            self.n.avanzar_hasta(t);
            match self.acciones[i] {
                Accion::Nace(f) => self.nace(t, f),
                Accion::Buscar { f, reintento, desde, primera } => self.buscar(t, f, reintento, desde, primera),
                Accion::Fundar { f, reintento, desde, primera } => self.fundar(t, f, reintento, desde, primera),
                Accion::Expansion(f) => self.expansion(t, f),
                Accion::Ascenso { plaza } => self.ascenso(t, plaza),
                Accion::NivelFaccion { f, nivel } => { self.admin(t, Comando::FijarNivelFaccion { faccion: f, nivel }); },
            }
        }
        self.n.avanzar_hasta(self.fin);
    }

    fn peticion(&mut self, actor: &str, c: Comando) -> Peticion {
        self.contador += 1;
        let p = Peticion::nueva(actor, &format!("b{}", self.contador), c);
        if actor == "admin" {
            p.de_admin()
        } else {
            p
        }
    }

    fn admin(&mut self, t: Instante, c: Comando) -> nucleo::Respuesta {
        let p = self.peticion("admin", c);
        self.n.aplicar_en(t, p)
    }

    fn como_batch(&mut self, t: Instante, c: Comando) -> nucleo::Respuesta {
        let p = self.peticion("batch", c);
        self.n.aplicar_en(t, p)
    }

    fn rechazo(&mut self, motivo: &str) {
        *self.reg.rechazos.entry(motivo.to_string()).or_insert(0) += 1;
    }

    fn viab(&mut self, p: Punto, f: u32) -> InformeViabilidad {
        let t0 = Instant::now();
        let v = self.n.viabilidad(p, f).expect("el núcleo tiene mundo");
        self.reg.viab_llamadas += 1;
        self.reg.viab_tiempo += t0.elapsed();
        v
    }

    fn nace(&mut self, t: Instante, f: u32) {
        let campamento = f as usize % self.geo.campamentos.len();
        let ejercito = self.n.crear_ejercito(t, "batch", f, self.geo.campamentos[campamento], VELOCIDAD, VIVERES).expect("alta de la columna");
        self.admin(t, Comando::DarCaravanaFundacion { ejercito });
        self.facciones.push(Faccion { ejercito, campamento, ocupada: true, plazas: Vec::new(), pausa_hasta: 0 });
        self.programar(t, Accion::Buscar { f, reintento: 0, desde: t, primera: true });
    }

    fn faccion(&self, f: u32) -> &Faccion {
        &self.facciones[f as usize - 1]
    }

    fn punto_en_anillo(&mut self, c: Punto, (rmin, rmax): (i64, i64)) -> Punto {
        let r = (rmin + self.rng.por_debajo((rmax - rmin) as u64) as i64) as f64;
        let a = (self.rng.por_debajo(360_000) as f64 / 1000.0).to_radians();
        Punto::new(c.x + (r * a.cos()) as i64, c.y + (r * a.sin()) as i64)
    }

    fn origen_de_busqueda(&mut self, f: u32, primera: bool) -> (Punto, (i64, i64)) {
        let fa = self.faccion(f);
        let propias: Vec<u64> = fa.plazas.iter().copied().filter(|id| self.n.estado().asentamientos.contains_key(id)).collect();
        if primera || propias.is_empty() {
            return (self.geo.campamentos[fa.campamento], ANILLO_CAMPAMENTO);
        }
        let id = propias[self.rng.por_debajo(propias.len() as u64) as usize];
        (self.n.estado().asentamientos[&id].posicion, ANILLO_PLAZA)
    }

    fn candidatos(&mut self, f: u32, primera: bool) -> Vec<Punto> {
        let (centro, anillo) = self.origen_de_busqueda(f, primera);
        let mut ambar: Vec<(u8, usize, Punto)> = Vec::new();
        for _ in 0..CANDIDATOS {
            let p = self.punto_en_anillo(centro, anillo);
            let v = self.viab(p, f);
            if let Some(m) = v.motivo {
                self.rechazo(m.codigo());
            } else if v.condenada {
                self.rechazo(RECHAZO_CONDENADA);
            } else if v.color == Viabilidad::Verde {
                return vec![p];
            } else {
                ambar.push(((v.parcelas_libres > 0) as u8 + (v.piedra > 0) as u8, v.parcelas_libres + v.piedra, p));
            }
        }
        ambar.sort_by_key(|&(a, b, _)| Reverse((a, b)));
        ambar.into_iter().map(|(_, _, p)| p).collect()
    }

    fn buscar(&mut self, t: Instante, f: u32, reintento: u32, desde: Instante, primera: bool) {
        let ejercito = self.faccion(f).ejercito;
        for sitio in self.candidatos(f, primera) {
            let r = self.como_batch(t, Comando::MarcharA { ejercito, destino: sitio });
            let llega = match &r.resultado {
                Resultado::Aceptada => self.n.estado().ejercitos[&ejercito].plan.fin().unwrap_or(t),
                Resultado::SinCambios => t,
                Resultado::Rechazada { codigo, .. } => {
                    self.rechazo(codigo);
                    continue;
                }
                Resultado::Duplicada => unreachable!("los ids de petición no se repiten"),
            };
            self.programar(llega.max(t), Accion::Fundar { f, reintento, desde, primera });
            return;
        }
        self.reintentar(t + REINTENTO_MIN * MIN, f, reintento, desde, primera);
    }

    fn reintentar(&mut self, t: Instante, f: u32, reintento: u32, desde: Instante, primera: bool) {
        if reintento >= MAX_REINTENTOS {
            self.reg.renuncias.push((f, primera));
            self.facciones[f as usize - 1].ocupada = false;
            if !primera {
                self.facciones[f as usize - 1].pausa_hasta = t + EXPANSION_PAUSA_H * HORA;
            }
        } else {
            self.programar(t, Accion::Buscar { f, reintento: reintento + 1, desde, primera });
        }
    }

    fn fundar(&mut self, t: Instante, f: u32, reintento: u32, desde: Instante, primera: bool) {
        let ejercito = self.faccion(f).ejercito;
        let aqui = self.n.estado().ejercitos[&ejercito].posicion_en(t);
        let v = self.viab(aqui, f);
        if let Some(m) = v.motivo {
            self.rechazo(m.codigo());
            return self.reintentar(t, f, reintento, desde, primera);
        }
        let r = self.como_batch(t, Comando::Fundar { ejercito, calle: None });
        let Some(&plaza) = r.creadas.first().filter(|_| r.aceptada()) else {
            if let Resultado::Rechazada { codigo, .. } = &r.resultado {
                self.rechazo(codigo);
            }
            return self.reintentar(t, f, reintento, desde, primera);
        };
        self.reg.fundaciones.push(Fundacion { instante: t, primera, tras_ms: t - desde, verde: v.color == Viabilidad::Verde });
        gobernador_de_oficio(&mut self.n, t, plaza).expect("el Gobernador de oficio de la plaza");
        self.tras_fundar(t, f, plaza);
    }

    fn tras_fundar(&mut self, t: Instante, f: u32, plaza: u64) {
        let primera = self.faccion(f).plazas.is_empty();
        self.facciones[f as usize - 1].plazas.push(plaza);
        self.facciones[f as usize - 1].ocupada = false;
        if self.estres {
            let r = self.admin(t, Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 3 });
            assert!(r.aceptada(), "estrés: FijarNivelAsentamiento 3 rechazado: {:?}", r.resultado);
        }
        if primera {
            self.programar(t + NIVEL_FACCION_2_H * HORA, Accion::NivelFaccion { f, nivel: 2 });
            self.programar(t + NIVEL_FACCION_3_H * HORA, Accion::NivelFaccion { f, nivel: 3 });
            self.programar(t + EXPANSION_CADA_H * HORA, Accion::Expansion(f));
        }
        self.programar(t + ASCENSO_CADA_MIN * MIN, Accion::Ascenso { plaza });
    }

    fn ascenso(&mut self, t: Instante, plaza: u64) {
        if !self.n.estado().asentamientos.contains_key(&plaza) {
            return;
        }
        self.programar(t + ASCENSO_CADA_MIN * MIN, Accion::Ascenso { plaza });
        let p = self.peticion(&cuenta_de_gobernador(plaza), Comando::SolicitarAscenso { asentamiento: plaza });
        let r = self.n.aplicar_en(t, p);
        let motivo = match &r.resultado {
            Resultado::Rechazada { codigo, .. } => codigo.to_string(),
            _ => "ok".to_string(),
        };
        *self.reg.ascensos.entry(motivo).or_insert(0) += 1;
    }

    fn expansion(&mut self, t: Instante, f: u32) {
        self.programar(t + EXPANSION_CADA_H * HORA, Accion::Expansion(f));
        let fa = self.faccion(f);
        if fa.ocupada || t < fa.pausa_hasta {
            return;
        }
        let vivas: Vec<_> = fa.plazas.iter().filter_map(|id| self.n.estado().asentamientos.get(id)).collect();
        let nivel_plaza = vivas.first().map_or(0, |a| a.nivel());
        let cap = politica::nivel::cap_fundacion(&self.n.estado().reglas.economia.politica.nivel, self.n.nivel_de_faccion(f)) as usize;
        if nivel_plaza < 2 || vivas.len() >= cap {
            return;
        }
        let ejercito = fa.ejercito;
        self.admin(t, Comando::DarCaravanaFundacion { ejercito });
        self.facciones[f as usize - 1].ocupada = true;
        self.programar(t, Accion::Buscar { f, reintento: 0, desde: t, primera: false });
    }
}

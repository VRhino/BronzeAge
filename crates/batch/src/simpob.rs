use crate::comida;
use crate::economia::{Mapa, Reclamos, Recursos, SinSitio, SinSitioCiudad, SitiosVilla};
use asentamiento::asentamiento::{Asentamiento, Evento, Exterior};
use asentamiento::ascenso::Bloqueo;
use asentamiento::catalogo::{Tipo, TIPOS};
use asentamiento::datos::UNO;
use asentamiento::edificio::Fuente;
use asentamiento::pueblos::Cultivo;
use asentamiento::recurso::{Recurso, TODOS};
use base::{Instante, Mil, Punto, Rng, MS_POR_MINUTO};
use mundo::Mundo;
use nucleo::urbanismo::Urbe;
use nucleo::ReglasEconomia;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};
use territorio::{DistanciasDeFundacion, Terreno, Viabilidad};
use trazado::{Categoria, Rol};

const MIN_POR_DIA: i64 = 1440;
pub const CADA_MIN_ASCENSO: i64 = 60;
pub const CANDIDATOS: usize = 25;
pub const MAX_RONDAS: usize = 40;
pub const ANILLO_CAMPAMENTO: (i64, i64) = crate::sim::ANILLO_CAMPAMENTO;
pub const NIVEL_RECINTO: u8 = 1;
const ID_ALDEA: u64 = 1;
const ID_CANTERA: u64 = 2;

fn clase(b: &Bloqueo) -> usize {
    match b {
        Bloqueo::NivelMaximo => 0,
        Bloqueo::AscensoEnCurso => 1,
        Bloqueo::FaltaPoblacion => 2,
        Bloqueo::FaltanEdificios | Bloqueo::FaltaPueblo => 3,
        Bloqueo::SinCupoDeFaccion => 4,
        Bloqueo::RecursosInsuficientes => 5,
        Bloqueo::SinCesta => 7,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Registro {
    pub primera_lenera: Option<i64>,
    pub primera_cantera: Option<i64>,
    pub primera_aldea: Option<i64>,
    pub nivel2: Option<i64>,
    pub nivel3: Option<i64>,
    pub ascenso_pedido: Option<i64>,
    pub ruinas: Option<i64>,
    pub ruinas_faltantes: Vec<Recurso>,
    pub muertes: i64,
    pub min_deficit_trigo: u64,
    pub pasos: u64,
    pub nutricion_min: Mil,
    pub medidor_min: Mil,
    pub degradacion_max: u32,
    pub colapsos: u32,
    pub pesants_max: i64,
    pub poblacion_nivel2: Option<i64>,
    pub pesants_dia: Vec<i64>,
    pub viviendas_dia: Vec<u32>,
    pub edificios_a: BTreeMap<Tipo, u32>,
    pub edificios_fin: BTreeMap<Tipo, u32>,
    pub sin_sitio: SinSitio,
    pub ciudad: SinSitioCiudad,
    pub piezas_a: usize,
    pub piezas_fin: usize,
    pub primera_ancla: Option<i64>,
    pub bloqueos_horas: [u32; 8],
    pub comprobaciones_n1: u32,
    pub libre_de: [Option<i64>; 8],
    pub ultimos_bloqueos: Vec<usize>,
    pub recinto_comprometido: Option<i64>,
    pub recinto_completado: Option<i64>,
    pub recinto_celdas: usize,
    pub recinto_puertas: usize,
    pub recinto_coste: asentamiento::Costo,
    pub recinto_error: Option<trazado::ErrorMuralla>,
}

pub struct Villa {
    pub pos: Punto,
    pub verde: bool,
    pub parcelas_n1: usize,
    pub densidad_n1: i64,
    pub piedra_n1: usize,
    pub a: Asentamiento,
    pub urbe: Urbe,
    pub radio: Mil,
    pub parcelas: BTreeSet<u32>,
    pub reg: Registro,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Violaciones {
    pub almacen: u64,
    pub poblacion: u64,
    pub medidor: u64,
    pub nivel: u64,
    pub duplicados: u64,
    pub reclamos: u64,
}

impl Violaciones {
    pub fn total(&self) -> u64 {
        self.almacen + self.poblacion + self.medidor + self.nivel + self.duplicados + self.reclamos
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViolacionesCiudad {
    pub plazas: u32,
    pub solape: u64,
    pub suelo: u64,
    pub disco: u64,
    pub sin_salida: u64,
    pub sin_salida_muralla: u64,
    pub economia: u64,
    pub muro: u64,
}

impl ViolacionesCiudad {
    pub fn total(&self) -> u64 {
        self.solape + self.suelo + self.disco + self.sin_salida + self.economia + self.muro
    }
}

pub struct Corrida {
    pub villas: Vec<Villa>,
    pub recursos: Recursos,
    pub reclamos: Reclamos,
    pub violaciones: Violaciones,
    pub ciudades: ViolacionesCiudad,
    pub sin_colocar: u32,
    pub pared: Duration,
    pub pasos: u64,
    pub dia_foto: u32,
}

fn terreno(m: &Mundo, p: Punto, pendiente: Mil) -> Terreno {
    match m.terreno_en(p.x, p.y) {
        None => Terreno::FueraDelMapa,
        Some(c) if c as i32 == 1 => Terreno::Agua,
        Some(_) if !m.transitable_en(p.x, p.y) => Terreno::NoTransitable,
        Some(_) if m.pendiente_en(p.x, p.y).is_some_and(|q| q > pendiente) => Terreno::Empinado,
        Some(_) => Terreno::Firme,
    }
}

fn madera_potencial(mapa: &Mapa, base_lenera: Mil, p: Punto) -> Mil {
    base_lenera * mapa.parcelas_en(p, mapa.reglas.techo(1)).iter().map(|&i| mapa.densidad_ppm[i as usize]).sum::<i64>() / 1_000_000
}

fn colocar(mundo: &Mundo, mapa: &Mapa, plazas: u32, semilla: u64, pendiente: Mil, base_lenera: Mil) -> (Vec<(Punto, bool)>, u32) {
    let mut rng = Rng::derivado(semilla, "poblacion");
    let r = &mapa.reglas;
    let dist = DistanciasDeFundacion { separacion_plazas: r.separacion_plazas, exclusion_campamento: r.exclusion_campamento, distancia_nodo: r.distancia_nodo };
    let (mut plazas_puestas, mut puntos, mut sin_colocar) = (Vec::<Punto>::new(), Vec::new(), 0);
    for i in 0..plazas {
        let centro = mapa.campamentos[i as usize % mapa.campamentos.len()];
        let mut elegido: Option<(Punto, bool)> = None;
        'rondas: for _ in 0..MAX_RONDAS {
            let mut ambar: Vec<((u8, usize), Punto)> = Vec::new();
            for _ in 0..CANDIDATOS {
                let radio = (ANILLO_CAMPAMENTO.0 + rng.por_debajo((ANILLO_CAMPAMENTO.1 - ANILLO_CAMPAMENTO.0) as u64) as i64) as f64;
                let ang = (rng.por_debajo(360_000) as f64 / 1000.0).to_radians();
                let p = Punto::new(centro.x + (radio * ang.cos()) as i64, centro.y + (radio * ang.sin()) as i64);
                if territorio::validar(p, terreno(mundo, p, pendiente), false, &plazas_puestas, mapa.campamentos.iter().copied(), mapa.nodos.iter().map(|n| n.pos), &dist).is_err() {
                    continue;
                }
                if madera_potencial(mapa, base_lenera, p) < nucleo::economia::MADERA_MINIMA_POTENCIAL {
                    continue;
                }
                let (parcelas, piedra) = (mapa.parcelas_en(p, r.radio_inicial).len(), mapa.piedra_en(p, r.radio_inicial).len());
                if territorio::viabilidad(true, parcelas, piedra) == Viabilidad::Verde {
                    elegido = Some((p, true));
                    break 'rondas;
                }
                ambar.push((((parcelas > 0) as u8 + (piedra > 0) as u8, parcelas + piedra), p));
            }
            if let Some(&(_, p)) = ambar.iter().max_by_key(|(k, _)| *k) {
                elegido = Some((p, false));
                break;
            }
        }
        match elegido {
            Some((p, verde)) => {
                plazas_puestas.push(p);
                puntos.push((p, verde));
            }
            None => sin_colocar += 1,
        }
    }
    (puntos, sin_colocar)
}

fn contar(a: &Asentamiento) -> BTreeMap<Tipo, u32> {
    let mut m = BTreeMap::new();
    a.edificios.iter().filter(|e| e.activo()).for_each(|e| *m.entry(e.tipo).or_insert(0) += 1);
    m
}

#[allow(clippy::too_many_arguments)]
fn paso(v: &mut Villa, indice: u32, minuto: i64, re: &ReglasEconomia, mapa: &Mapa, recursos: &mut Recursos, reclamos: &mut Reclamos, viol: &mut Violaciones, murallas: bool) {
    let t: Instante = minuto * MS_POR_MINUTO;
    if murallas && minuto % CADA_MIN_ASCENSO == 0 {
        comprometer_muralla(v, t, minuto, re);
    }
    let Villa { pos, a, radio, parcelas, reg, urbe, .. } = v;
    let (reglas, urb) = (&*re.datos, &*re.urbanismo);
    let sin_tecnologia = |_: &str| false;
    let sin_bonus = |_: Recurso| UNO;
    let mut sitios = SitiosVilla { mapa, reclamos, villa: indice, centro: *pos, radio: *radio, parcelas, sin_sitio: &mut reg.sin_sitio, urbe, urbanismo: urb, ciudad: &mut reg.ciudad, minuto };
    let mut x = Exterior {
        reglas,
        fuentes: recursos,
        sitios: &mut sitios,
        fertilidad: UNO,
        tiene_tecnologia: &sin_tecnologia,
        factor_tecnologia: &sin_bonus,
        nivel_faccion: 1,
        maravilla_desbloqueada: false,
        estatuas_permitidas: 0,
        es_capital: true,
        sin_gobernador: false,
        vasalla: false,
        faccion_tiene_gran_fundicion: false,
        ciudadanos: 1,
        distancia_capital: 0,
        comida_guarnicion: vec![],
        nutrido: Default::default(),
        felicidad_extra: UNO,
        nobleza_extra: UNO,
        recaudacion_extra: UNO,
        ocupacion_conquista: false,
        aedas_residentes: 0,
        valor_guarnicion: 0,
        campamentos: 0,
        cupo_para_recuperar: true,
        batalla_abierta: false,
        importado_24h: &|_| 0,
    };
    let nivel_antes = a.nivel;
    let mut ev = a.avanzar_hasta(t, &mut x);
    reg.pasos += 1;

    if minuto % CADA_MIN_ASCENSO == 0 && !a.pueblos.iter().any(|p| p.es_aldea()) {
        let carro = comercio::acarreo::coste_reposicion(&re.comercio.flota);
        let coste = Asentamiento::costo_de_aldea(reglas, &carro);
        let sitio = Punto::new(pos.x + reglas.pueblos.aldea.separacion_a_plaza + 500, pos.y);
        if a.almacen.tiene(&coste) && a.iniciar_aldea(reglas, ID_ALDEA, sitio, UNO, Cultivo::Trigo, a.nivel, &carro, &mut ev).is_ok() {
            a.almacen.pagar(&coste);
            let requerido = a.pueblo(ID_ALDEA).expect("recién marcada").falta();
            a.entregar_a_pueblo(t, reglas, ID_ALDEA, &requerido, &mut ev).expect("todo entregado");
        }
    }
    if let Some(p) = comida::aldea_que_sube(a, reglas).filter(|_| minuto % CADA_MIN_ASCENSO == 0) {
        let (id, coste) = (p.id, reglas.pueblos.aldea.niveles[&(p.nivel + 1)].coste.clone());
        if a.almacen.tiene(&coste) && a.mejorar_pueblo(reglas, id, &mut ev).is_ok() {
            a.almacen.pagar(&coste);
            let requerido = a.pueblo(id).expect("está").falta();
            a.entregar_a_pueblo(t, reglas, id, &requerido, &mut ev).expect("todo entregado");
        }
    }
    if minuto % CADA_MIN_ASCENSO == 0 {
        if let Some(tipo) = comida::taller_que_falta(a, reglas) {
            a.anadir_manual(t, reglas, &mut x, tipo, &mut ev).ok();
        }
        if let Some(id) = comida::molino_sin_buey(a) {
            if a.almacen.pagar(&re.comercio.flota.buey.costo) {
                a.edificios.iter_mut().find(|e| e.id == id).expect("está").buey = true;
            }
        }
    }

    if minuto % CADA_MIN_ASCENSO == 0 && a.ascenso.is_none() {
        let sin_cupo = politica::nivel::cupo_nivel(&reglas_politica().nivel, 1, a.nivel + 1) == Some(0);
        let bloqueos = a.bloqueos_de_ascenso(reglas, sin_cupo);
        if a.nivel == 1 {
            let mut clases: Vec<usize> = bloqueos.iter().map(clase).collect();
            if !a.insolvencia_de_ascenso(t, reglas, &x).is_empty() {
                clases.push(6);
            }
            reg.comprobaciones_n1 += 1;
            for k in 0..8 {
                if clases.contains(&k) {
                    reg.bloqueos_horas[k] += 1;
                } else {
                    reg.libre_de[k].get_or_insert(minuto);
                }
            }
            reg.ultimos_bloqueos = clases;
        }
        if bloqueos.is_empty() && a.solicitar_ascenso(t, reglas, sin_cupo, &mut ev).is_ok() {
            reg.ascenso_pedido.get_or_insert(minuto);
        }
    }
    drop(x);

    if minuto % CADA_MIN_ASCENSO == 0 && !a.pueblos.iter().any(|p| p.tipo == Tipo::Cantera) {
        let reclamos = &*sitios.reclamos;
        let libre = mapa.piedra_en(*pos, *radio).into_iter().filter(|&n| reclamos.nodo[n as usize].is_none()).min_by_key(|&n| (mapa.nodos[n as usize].pos.dist(*pos), n));
        match libre {
            None => sitios.sin_sitio.denegar(1),
            Some(nodo) => {
                let carro = comercio::acarreo::coste_reposicion(&re.comercio.flota);
                let coste = Asentamiento::costo_de_pueblo(reglas, Tipo::Cantera, &carro);
                if a.almacen.tiene(&coste) && a.iniciar_pueblo(reglas, &sin_tecnologia, ID_CANTERA, Tipo::Cantera, nodo, &carro, &mut ev).is_ok() {
                    a.almacen.pagar(&coste);
                    sitios.reclamos.nodo[nodo as usize] = Some(indice);
                    sitios.sin_sitio.tiene[1] = true;
                    let requerido = a.pueblo(ID_CANTERA).expect("recién marcado").falta();
                    a.entregar_a_pueblo(t, reglas, ID_CANTERA, &requerido, &mut ev).expect("todo entregado");
                }
            }
        }
    }
    let mut sacado = Vec::new();
    for p in &mut a.pueblos {
        for recurso in p.recursos(reglas) {
            sacado.push((recurso, p.almacen.quitar(recurso, p.almacen.cantidad(recurso))));
        }
    }
    for (recurso, n) in sacado {
        a.almacen.agregar(recurso, n);
        a.registrar_acarreo(t, recurso, n);
    }

    for e in ev {
        match e {
            Evento::EdificioCompletado { tipo: Tipo::Lenera, .. } => drop(reg.primera_lenera.get_or_insert(minuto)),
            Evento::PuebloCompletado { id: ID_CANTERA } => drop(reg.primera_cantera.get_or_insert(minuto)),
            Evento::PuebloCompletado { id: ID_ALDEA } => drop(reg.primera_aldea.get_or_insert(minuto)),
            Evento::EdificioGratuito { tipo, .. } if urb.clase(tipo).is_some_and(|c| c.rol == Rol::AnclaSaturacion) => drop(reg.primera_ancla.get_or_insert(minuto)),
            Evento::RecintoCompletado { .. } => {
                reg.recinto_completado.get_or_insert(minuto);
                sincronizar_recintos(a, urbe);
            }
            Evento::NivelSubio { nivel: 2 } => drop(reg.nivel2.get_or_insert(minuto)),
            Evento::NivelSubio { nivel: 3 } => drop(reg.nivel3.get_or_insert(minuto)),
            Evento::Hambruna { pesants, artesanos, nobleza } => reg.muertes += pesants + artesanos + nobleza,
            Evento::MantenimientoColapsado { .. } => reg.colapsos += 1,
            Evento::Ruinas { faltantes } => {
                reg.ruinas.get_or_insert(minuto);
                reg.ruinas_faltantes = faltantes;
                for d in reclamos.parcela.iter_mut().chain(reclamos.nodo.iter_mut()).filter(|d| **d == Some(indice)) {
                    *d = None;
                }
            }
            _ => {}
        }
    }

    let hechos = a.tomar_completados() as i64;
    *radio = (*radio + hechos * mapa.reglas.crecimiento_por_edificio).min(mapa.reglas.techo(a.nivel));

    reg.min_deficit_trigo += a.poblacion.historial.last().is_some_and(|&(comido, necesario)| comido < necesario) as u64;
    reg.nutricion_min = reg.nutricion_min.min(a.poblacion.nutricion);
    reg.medidor_min = reg.medidor_min.min(a.medidor.valor);
    reg.degradacion_max = reg.degradacion_max.max(a.nivel.saturating_sub(a.medidor.nivel_actual));
    reg.pesants_max = reg.pesants_max.max(a.poblacion.pesants);
    if <[i64; 3]>::from(a.poblacion.enteros()).iter().sum::<i64>() >= reglas.nivel.requisitos[&2].poblacion {
        reg.poblacion_nivel2.get_or_insert(minuto);
    }
    let (cantidad, _, resto) = a.almacen.partes();
    viol.almacen += TODOS.iter().filter(|&&r| a.almacen.cantidad(r) < 0 || a.almacen.disponible(r) > a.almacen.capacidad(r) || cantidad[r.indice()] % 1000 != 0 || !(-999..1000).contains(&resto[r.indice()]) || a.almacen.disponible(r) < 0).count() as u64;
    viol.poblacion += (a.poblacion.pesants < 0 || a.poblacion.artesanos < 0 || a.poblacion.nobleza < 0 || a.poblacion.nutricion < 0 || a.poblacion.nutricion > 100_000) as u64;
    viol.medidor += !(0..=100_000).contains(&a.medidor.valor) as u64;
    viol.nivel += (a.nivel < nivel_antes || a.medidor.nivel_actual > a.nivel) as u64;
}

fn comprometer_muralla(v: &mut Villa, t: Instante, minuto: i64, re: &ReglasEconomia) {
    let (a, reg) = (&mut v.a, &mut v.reg);
    let m = &re.datos.muralla;
    if !a.recintos.is_empty() || a.destruido || a.comprobar_comprometer(&re.datos, NIVEL_RECINTO).is_err() {
        return;
    }
    match trazado::trazar_recinto(v.urbe.ciudad(), &m.parametros_de_trazo(), NIVEL_RECINTO) {
        Ok(trazo) => {
            reg.recinto_coste = m.coste_de_trazo(&trazo.celdas, NIVEL_RECINTO);
            reg.recinto_celdas = trazo.celdas.len();
            reg.recinto_puertas = trazo.puertas();
            reg.recinto_comprometido = Some(minuto);
            a.comprometer_recinto(t, NIVEL_RECINTO, trazo.celdas, trazo.red_de_puertas, trazo.tras_pieza, &mut vec![]);
            sincronizar_recintos(a, &mut v.urbe);
        }
        Err(e) => reg.recinto_error = Some(e),
    }
}

fn sincronizar_recintos(a: &Asentamiento, urbe: &mut Urbe) {
    let proyeccion = asentamiento::recintos::proyeccion(&a.recintos);
    if urbe.ciudad().recintos() != proyeccion.as_slice() {
        urbe.set_recintos(proyeccion);
    }
}

fn comprobar_fuentes(villas: &[Villa], reclamos: &Reclamos, viol: &mut Violaciones) {
    let mut vistas = HashSet::new();
    let mut usadas = BTreeSet::new();
    for (i, v) in villas.iter().enumerate().filter(|(_, v)| v.reg.ruinas.is_none()) {
        for n in v.a.pueblos.iter().filter_map(|p| p.nodo()) {
            viol.duplicados += !vistas.insert((1u8, n)) as u64;
            usadas.insert((1u8, n, i as u32));
        }
        for e in &v.a.edificios {
            if let Some(Fuente::Parcela(p)) = e.fuente {
                viol.duplicados += !vistas.insert((0u8, p)) as u64;
                usadas.insert((0u8, p, i as u32));
            }
        }
    }
    let reclamadas: BTreeSet<(u8, u32, u32)> = [(0u8, &reclamos.parcela), (1u8, &reclamos.nodo)]
        .into_iter()
        .flat_map(|(tipo, v)| v.iter().enumerate().filter_map(move |(id, dueno)| dueno.map(|d| (tipo, id as u32, d))))
        .collect();
    viol.reclamos += reclamadas.symmetric_difference(&usadas).count() as u64;
}

fn media_diagonal_mil(r: &trazado::Rect) -> i64 {
    let (a, b) = (r.ancho as i128, r.alto as i128);
    base::isqrt((a * a + b * b) * 1500 * 1500) as i64
}

fn comprobar_ciudades(villas: &[Villa], re: &ReglasEconomia, out: &mut ViolacionesCiudad) {
    for v in villas.iter().filter(|v| !v.a.destruido) {
        out.plazas += 1;
        let c = v.urbe.ciudad();
        let prm = c.params();
        let radio = v.urbe.radio_ul(&v.a.urbano(&re.datos)) as i64;
        let (afueras_min, banda) = (prm.radio_afueras_min_ul as i64, prm.ancho_banda_afueras_ul as i64);
        let ps = c.piezas();
        let muros: HashSet<trazado::Celda> = c.recintos().iter().flat_map(|r| r.muros.iter().copied()).collect();
        out.muro += (c.recintos() != asentamiento::recintos::proyeccion(&v.a.recintos).as_slice()) as u64;
        for (k, p) in ps.iter().enumerate() {
            out.muro += p.rect.celdas().any(|cl| muros.contains(&cl)) as u64;
            out.solape += ps[..k].iter().filter(|q| q.rect.solapa(&p.rect)).count() as u64;
            out.suelo += p.rect.celdas().any(|cl| c.es_calle(cl) || c.es_camino(cl)) as u64;
            let centro2 = p.rect.dist2_centro_al_origen();
            let dentro = match p.categoria {
                Categoria::Afueras => {
                    let tope = radio.max(afueras_min + banda) * 1000 + media_diagonal_mil(&p.rect);
                    centro2 <= tope * tope && p.rect.dist2_borde_al_origen() >= (afueras_min * 1000).pow(2)
                }
                Categoria::Generico => centro2 <= (radio * 1000).pow(2),
                _ => true,
            };
            out.disco += !dentro as u64;
            let sin_salida = !p.rect.adyacentes().into_iter().any(|cl| c.es_calle(cl) || c.es_camino(cl)) as u64;
            if c.recintos().is_empty() {
                out.sin_salida += sin_salida;
            } else {
                out.sin_salida_muralla += sin_salida;
            }
            out.economia += !v.a.edificio(p.id).is_some_and(|e| e.tipo == TIPOS[p.tipo as usize]) as u64;
        }
        out.economia += v.a.edificios.iter().filter(|e| re.urbanismo.clase(e.tipo).is_some() && c.pieza(e.id).is_none()).count() as u64;
    }
}

pub fn simular(mundo: &Mundo, mapa: &Arc<Mapa>, plazas: u32, dias: u32, semilla: u64, murallas: bool) -> Corrida {
    let re = ReglasEconomia::default();
    let reglas = &*re.datos;
    let base_lenera = reglas.catalogo.tipo(Tipo::Lenera).produccion.map_or(0, |(_, b)| b);
    let (puntos, sin_colocar) = colocar(mundo, mapa, plazas, semilla, reglas.pendiente_maxima_fundar, base_lenera);
    let dia_foto = dias.min(7);
    let mut villas: Vec<Villa> = puntos
        .into_iter()
        .enumerate()
        .map(|(i, (pos, verde))| {
            let a = Asentamiento::fundar(reglas, 0, &reglas.materiales_iniciales, reglas.viviendas_iniciales);
            let urbe = Urbe::fundar(&re, semilla, i as u64, None, None);
            let reg = Registro { nutricion_min: a.poblacion.nutricion, medidor_min: a.medidor.valor, pesants_dia: vec![a.poblacion.pesants], viviendas_dia: vec![reglas.viviendas_iniciales], ..Registro::default() };
            Villa { pos, verde, parcelas_n1: mapa.parcelas_en(pos, mapa.reglas.techo(1)).len(), densidad_n1: mapa.parcelas_en(pos, mapa.reglas.techo(1)).iter().map(|&i| mapa.densidad_ppm[i as usize]).sum(), piedra_n1: mapa.piedra_en(pos, mapa.reglas.techo(1)).len(), a, urbe, radio: mapa.reglas.radio_inicial, parcelas: BTreeSet::new(), reg }
        })
        .collect();
    let (mut recursos, mut reclamos, mut viol) = (Recursos::nuevo(mapa), Reclamos::nuevo(mapa), Violaciones::default());
    let t0 = Instant::now();
    for minuto in 1..=dias as i64 * MIN_POR_DIA {
        recursos.ahora = minuto * MS_POR_MINUTO;
        for (i, v) in villas.iter_mut().enumerate().filter(|(_, v)| !v.a.destruido) {
            paso(v, i as u32, minuto, &re, mapa, &mut recursos, &mut reclamos, &mut viol, murallas);
        }
        if minuto % MIN_POR_DIA == 0 {
            let dia = (minuto / MIN_POR_DIA) as u32;
            for v in villas.iter_mut() {
                v.reg.pesants_dia.push(v.a.poblacion.pesants);
                v.reg.viviendas_dia.push(v.a.edificios.iter().filter(|e| e.activo() && e.tipo == Tipo::Vivienda).count() as u32);
                if dia == dia_foto {
                    v.reg.edificios_a = contar(&v.a);
                    v.reg.piezas_a = v.urbe.ciudad().piezas().len();
                }
                if dia == dias {
                    v.reg.edificios_fin = contar(&v.a);
                    v.reg.piezas_fin = v.urbe.ciudad().piezas().len();
                }
            }
        }
    }
    let pared = t0.elapsed();
    comprobar_fuentes(&villas, &reclamos, &mut viol);
    let mut ciudades = ViolacionesCiudad::default();
    comprobar_ciudades(&villas, &re, &mut ciudades);
    let pasos = villas.iter().map(|v| v.reg.pasos).sum();
    Corrida { villas, recursos, reclamos, violaciones: viol, ciudades, sin_colocar, pared, pasos, dia_foto }
}

pub fn hash_estado(c: &Corrida) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for v in &c.villas {
        let (a, p) = (&v.a, &v.a.poblacion);
        (v.pos.x, v.pos.y, v.radio, a.nivel, a.medidor.valor, a.medidor.nivel_actual, p.pesants, p.artesanos, p.nobleza, p.nutricion, a.destruido, a.ascenso.map(|s| s.completa_en)).hash(&mut h);
        (p.restos, p.recuperando, &p.historial).hash(&mut h);
        a.recintos.iter().for_each(|r| (r.id, r.nivel, r.avance, r.siguiente_celda_en, r.completado_en, r.celdas.len()).hash(&mut h));
        a.almacen.partes().hash(&mut h);
        a.edificios.iter().for_each(|e| (e.id, e.tipo, e.estado as u8, e.nivel_interno, e.completa_en, e.fuente.map(|f| format!("{f:?}"))).hash(&mut h));
        v.parcelas.iter().for_each(|p| p.hash(&mut h));
        v.urbe.ciudad().piezas().iter().for_each(|p| (p.id, p.tipo, p.rect.col, p.rect.row, p.rect.ancho, p.rect.alto, p.rotado).hash(&mut h));
    }
    c.recursos.estado().for_each(|s| s.hash(&mut h));
    c.reclamos.parcela.hash(&mut h);
    c.reclamos.nodo.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use asentamiento::edificio::{Edificio, Estado};
    use trazado::{Ciudad, Lado, Pieza, Rect};

    fn villa(re: &ReglasEconomia) -> Villa {
        let r = &re.datos;
        let a = Asentamiento::fundar(r, 0, &r.materiales_iniciales, r.viviendas_iniciales);
        Villa { pos: Punto::new(0, 0), verde: true, parcelas_n1: 0, densidad_n1: 0, piedra_n1: 0, a, urbe: Urbe::fundar(re, 42, 0, None, None), radio: 6_000, parcelas: BTreeSet::new(), reg: Registro::default() }
    }

    fn comprobar(v: &Villa, re: &ReglasEconomia) -> ViolacionesCiudad {
        let mut out = ViolacionesCiudad::default();
        comprobar_ciudades(std::slice::from_ref(v), re, &mut out);
        out
    }

    #[test]
    fn los_invariantes_de_la_ciudad_detectan_lo_que_se_tuerce() {
        let re = ReglasEconomia::default();
        let mut v = villa(&re);
        assert_eq!(comprobar(&v, &re), ViolacionesCiudad { plazas: 1, ..Default::default() }, "una plaza recién fundada cumple todo");
        let c = v.urbe.ciudad();
        let mut piezas = c.piezas().to_vec();
        let pieza = |id, (col, row)| Pieza { id, tipo: Tipo::Almacen as u8 as u16, categoria: Categoria::Generico, rol: Rol::Normal, rect: Rect::new(col, row, 1, 1), rotado: false, frente: Lado::Norte };
        let rodeada = [(60, 0), (59, 0), (61, 0), (60, 1), (60, -1)];
        piezas.extend((50..).zip(rodeada).map(|(id, celda)| pieza(id, celda)));
        v.urbe = Urbe::desde_ciudad(Ciudad::desde_partes(c.semilla(), *c.params(), trazado::LAYOUT_VERSION, piezas, vec![], None).unwrap());
        (50..55).for_each(|id| v.a.edificios.push(Edificio::nuevo(id, Tipo::Almacen, Estado::Activo)));
        let o = comprobar(&v, &re);
        assert_eq!((o.disco, o.sin_salida, o.solape, o.suelo, o.economia), (5, 1, 0, 0, 0), "{o:?}");
        v.a.edificios.pop();
        assert_eq!(comprobar(&v, &re).economia, 1);
    }

    #[test]
    fn el_jugador_compromete_la_empalizada_en_el_nivel_2_y_la_ciudad_la_proyecta() {
        let re = ReglasEconomia::default();
        let mut v = villa(&re);
        comprometer_muralla(&mut v, 60_000, 1, &re);
        assert!(v.a.recintos.is_empty() && v.reg.recinto_comprometido.is_none(), "en el nivel 1 no se puede");
        (v.a.nivel, v.a.medidor.nivel_actual) = (2, 2);
        comprometer_muralla(&mut v, 60_000, 1, &re);
        assert_eq!((v.a.recintos.len(), v.reg.recinto_comprometido), (1, Some(1)));
        assert!(v.reg.recinto_celdas > 0 && v.reg.recinto_puertas > 0 && !v.reg.recinto_coste.is_empty());
        assert_eq!(v.urbe.ciudad().recintos(), asentamiento::recintos::proyeccion(&v.a.recintos).as_slice());
        assert_eq!(comprobar(&v, &re).total(), 0);
        comprometer_muralla(&mut v, 120_000, 2, &re);
        assert_eq!(v.a.recintos.len(), 1, "con un recinto en obra no se compromete otro");
        v.urbe.set_recintos(vec![]);
        assert_eq!(comprobar(&v, &re).muro, 1);
    }
}

fn reglas_politica() -> &'static politica::Reglas {
    static R: std::sync::OnceLock<politica::Reglas> = std::sync::OnceLock::new();
    R.get_or_init(politica::Reglas::cargar)
}

#[test]
fn bch_03_el_hambre_anterior_no_es_deficit_de_trigo_del_minuto_actual() {
    let c = crate::pruebas_auditoria::mundo();
    let mapa = Mapa::de(&c.mundo);
    let re = ReglasEconomia::default();
    let mut corrida = simular(&c.mundo, &mapa, 1, 0, 42, true);
    let v = &mut corrida.villas[0];
    v.a.poblacion.historial = vec![(0, 1000); 15];
    let antes = v.a.poblacion.nutricion;
    corrida.recursos.ahora = MS_POR_MINUTO;
    paso(v, 0, 1, &re, &mapa, &mut corrida.recursos, &mut corrida.reclamos, &mut corrida.violaciones, true);
    let &(comido, necesario) = v.a.poblacion.historial.last().unwrap();
    assert!(necesario > 0 && comido >= necesario, "{comido} de {necesario}");
    assert!(v.a.almacen.cantidad(Recurso::Trigo) > 0);
    assert!(v.a.poblacion.nutricion < antes);
    assert_eq!(v.reg.min_deficit_trigo, 0, "consumo cubierto: {comido} de {necesario}");
}

#[test]
fn bch_03_sin_trigo_el_minuto_cuenta_como_deficit() {
    let c = crate::pruebas_auditoria::mundo();
    let mapa = Mapa::de(&c.mundo);
    let re = ReglasEconomia::default();
    let mut corrida = simular(&c.mundo, &mapa, 1, 0, 42, true);
    let v = &mut corrida.villas[0];
    v.a.poblacion.pesants *= 1000;
    for r in TODOS {
        let n = v.a.almacen.cantidad(r);
        v.a.almacen.quitar(r, n);
    }
    corrida.recursos.ahora = MS_POR_MINUTO;
    paso(v, 0, 1, &re, &mapa, &mut corrida.recursos, &mut corrida.reclamos, &mut corrida.violaciones, true);
    let &(comido, necesario) = v.a.poblacion.historial.last().unwrap();
    assert!(comido < necesario, "{comido} de {necesario}");
    assert_eq!(v.reg.min_deficit_trigo, 1);
}

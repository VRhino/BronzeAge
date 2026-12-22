use crate::ciclo::{Batalla, Contexto, EscuadraEnBatalla, Participante};
use crate::resolucion::Lado;
use militar::heroe::Controlador;
use militar::{CaravanaId, EscuadraId, HeroeId};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Razon {
    ObjetivosCapturados,
    Aniquilacion,
    TiempoAgotado,
    Rendicion,
    TodosAsegurados,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultadoEscuadra {
    pub escuadra: EscuadraId,
    pub desplegados: i64,
    pub supervivientes_al_cierre: i64,
    pub muertos: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultadoHeroe {
    pub heroe: HeroeId,
    pub participo: bool,
    pub sobrevivio_al_cierre: bool,
    pub derrotado: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resultado {
    pub resultado_id: String,
    pub revision: u32,
    pub intento: String,
    pub inicio: i64,
    pub fin: i64,
    pub ganador: Lado,
    pub razon: Razon,
    pub objetivos: Vec<(String, Option<Lado>)>,
    pub por_escuadra: Vec<ResultadoEscuadra>,
    pub por_heroe: Vec<ResultadoHeroe>,
    pub version_servidor: String,
    pub carros_perdidos: Vec<String>,
    pub empate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorResultado {
    Forma,
    AsignacionNoVigente,
    IdRepetido,
    EscuadrasIncompletas,
    HeroesIncompletos,
    EscuadraNoCierra(EscuadraId),
    TiempoAgotadoSinDefensor,
    Duracion,
    CarroInexistente(String),
    CarroSinNombrar(String),
    CarroSinBando(String),
    EmpateInvalido,
    RazonSinEmpate,
    RendicionInvalida,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EfectoEscuadra {
    pub escuadra: EscuadraId,
    pub cantidad: i64,
    pub victoria: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EfectoHeroe {
    pub heroe: HeroeId,
    pub victoria: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Efectos {
    pub ganador: Lado,
    pub heridos: Vec<HeroeId>,
    pub escuadras: Vec<EfectoEscuadra>,
    pub heroes: Vec<EfectoHeroe>,
    pub carros: Vec<(CaravanaId, usize, Lado)>,
    pub empate: bool,
    pub soltar: Vec<EscuadraId>,
}

fn repetidos<T: Ord>(v: impl Iterator<Item = T>) -> bool {
    let mut vistos = BTreeSet::new();
    v.into_iter().any(|x| !vistos.insert(x))
}

fn cerrados<T: Ord + Clone>(a: impl Iterator<Item = T>, b: impl Iterator<Item = T>) -> bool {
    a.collect::<BTreeSet<_>>() == b.collect::<BTreeSet<_>>()
}

impl Resultado {
    pub const OBJETIVO_TESORO: &'static str = "tesoro";

    pub fn bandera_del_tesoro(&self) -> bool {
        self.objetivos.iter().any(|(o, bando)| o == Self::OBJETIVO_TESORO && *bando == Some(Lado::Atacante))
    }
}

impl Batalla {
    pub fn validar_resultado(&self, servidor: &str, res: &Resultado) -> Result<(), ErrorResultado> {
        use ErrorResultado::*;
        if res.por_escuadra.iter().any(|e| e.desplegados < 0 || e.supervivientes_al_cierre < 0 || e.muertos < 0) {
            return Err(Forma);
        }
        let a = self.asignacion.as_ref();
        if a.is_none_or(|a| a.intento != res.intento || a.servidor != servidor) || res.revision != self.ticket.revision {
            return Err(AsignacionNoVigente);
        }
        if res.objetivos.iter().filter(|(o, _)| o == Resultado::OBJETIVO_TESORO).count() > 1 || repetidos(res.por_escuadra.iter().map(|e| e.escuadra)) || repetidos(res.por_heroe.iter().map(|h| h.heroe)) {
            return Err(IdRepetido);
        }
        let escuadras: Vec<&EscuadraEnBatalla> = self.escuadras_de().collect();
        if !cerrados(res.por_escuadra.iter().map(|e| e.escuadra), escuadras.iter().map(|e| e.id)) {
            return Err(EscuadrasIncompletas);
        }
        if !cerrados(res.por_heroe.iter().map(|h| h.heroe), self.heroes_que_combaten()) {
            return Err(HeroesIncompletos);
        }
        for e in &res.por_escuadra {
            let autorizados = escuadras.iter().find(|x| x.id == e.escuadra).map_or(0, |x| x.efectivos);
            if e.muertos > e.desplegados || e.supervivientes_al_cierre.checked_add(e.muertos) != Some(autorizados) || e.desplegados > autorizados {
                return Err(EscuadraNoCierra(e.escuadra));
            }
        }
        let caravana = matches!(self.ticket.contexto, Contexto::Caravana { .. });
        if res.empate && (!caravana || !matches!(res.razon, Razon::TiempoAgotado | Razon::TodosAsegurados)) {
            return Err(EmpateInvalido);
        }
        if res.razon == Razon::Rendicion && (!caravana || res.empate) {
            return Err(RendicionInvalida);
        }
        let humanos_del_perdedor = |ps: &[Participante]| ps.iter().any(|p| p.controlador == Controlador::Humano && !self.salio(p.heroe));
        let perdedor = if res.ganador == Lado::Atacante { &self.ticket.defensor } else { &self.ticket.atacante };
        if res.razon == Razon::Rendicion && !humanos_del_perdedor(&perdedor.participantes) && !self.incorporaciones.iter().any(|i| i.lado != res.ganador && i.participante.controlador == Controlador::Humano && !self.salio(i.participante.heroe)) {
            return Err(RendicionInvalida);
        }
        if !res.empate && (res.razon == Razon::TodosAsegurados || caravana && res.razon == Razon::TiempoAgotado) {
            return Err(RazonSinEmpate);
        }
        if !caravana && res.razon == Razon::TiempoAgotado && res.ganador != Lado::Defensor {
            return Err(TiempoAgotadoSinDefensor);
        }
        if res.fin <= res.inicio || res.fin.checked_sub(res.inicio).is_none_or(|d| d > self.ticket.duracion_maxima) {
            return Err(Duracion);
        }
        self.carros(res).map(|_| ())
    }

    fn carros(&self, res: &Resultado) -> Result<Vec<(CaravanaId, usize, Lado)>, ErrorResultado> {
        use ErrorResultado::*;
        let (Contexto::Caravana { caravanas, .. } | Contexto::SaqueoCaravana { caravanas, .. }) = &self.ticket.contexto else { return Ok(vec![]) };
        let mut carros: Vec<(CaravanaId, usize, Lado)> = vec![];
        for (nombre, bando) in &res.objetivos {
            let carro = nombre.strip_prefix("car-").and_then(|c| c.split_once(':')).and_then(|(k, i)| Some((k.parse::<CaravanaId>().ok()?, i.parse::<usize>().ok()?)));
            match carro {
                Some((k, i)) if caravanas.iter().any(|x| x.id == k && i < x.carros) && !carros.iter().any(|&(k2, i2, _)| (k2, i2) == (k, i)) => {
                    carros.push((k, i, bando.ok_or_else(|| CarroSinBando(nombre.clone()))?));
                }
                _ => return Err(CarroInexistente(nombre.clone())),
            }
        }
        for x in caravanas {
            if let Some(i) = (0..x.carros).find(|&i| !carros.iter().any(|&(k, j, _)| (k, j) == (x.id, i))) {
                return Err(CarroSinNombrar(format!("car-{}:{i}", x.id)));
            }
        }
        Ok(carros)
    }

    pub fn efectos_del_resultado(&self, res: &Resultado) -> Efectos {
        let perdedor = res.ganador.otro();
        let gana = |l: Lado| res.empate || l == res.ganador;
        let mut heridos: Vec<HeroeId> = res
            .por_heroe
            .iter()
            .filter(|h| !res.empate && h.participo && h.derrotado.unwrap_or_else(|| self.lado_de(h.heroe) == Some(perdedor)))
            .map(|h| h.heroe)
            .collect();
        heridos.sort_unstable();
        let t = &self.ticket;
        let sin_heroe = [(Lado::Atacante, &t.atacante), (Lado::Defensor, &t.defensor)].into_iter().flat_map(|(l, b)| b.sin_heroe.iter().map(move |e| (e.id, l)));
        let de_heroes = res.por_heroe.iter().filter(|h| h.participo).filter_map(|h| Some((self.lado_de(h.heroe)?, self.participante(h.heroe)?))).flat_map(|(l, p)| p.escuadras.iter().map(move |e| (e.id, l)));
        let entraron: BTreeMap<EscuadraId, Lado> = sin_heroe.chain(de_heroes).collect();
        Efectos {
            ganador: res.ganador,
            heridos,
            escuadras: res.por_escuadra.iter().map(|e| EfectoEscuadra { escuadra: e.escuadra, cantidad: e.supervivientes_al_cierre, victoria: entraron.get(&e.escuadra).filter(|_| e.desplegados > 0).map(|&l| gana(l)) }).collect(),
            heroes: res.por_heroe.iter().map(|h| EfectoHeroe { heroe: h.heroe, victoria: h.participo.then(|| self.lado_de(h.heroe).is_some_and(gana)) }).collect(),
            carros: self.carros(res).expect("el resultado ya está validado"),
            empate: res.empate,
            soltar: self.escuadras_con_candado(),
        }
    }
}

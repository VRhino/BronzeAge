//! El resultado que manda Unity y su checklist (Batalla_Unity_Ciclo §8.5, §8.6 y §9): cualquier fallo rechaza el resultado **entero**, y lo que se
//! aplica sale de él en una sola pasada. Los tipos son la forma del `BattleResult` del contrato (`battle.proto`), sin los campos que el servidor
//! solo guarda y no interpreta. Del resultado se lee quién ganó, quién participó, quién sobrevivió y los soldados que quedan (D7): la experiencia
//! la pone el motor, 4 o 2 según gane el bando, a cada escuadra que entró y a cada héroe que participó.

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
    /// Solo en batallas de caravana: la votó la mitad más uno de los jugadores conectados del bando que se rinde.
    Rendicion,
    /// Solo en batallas de caravana: todos los carros asegurados (empate).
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
    /// Ausente = se decide por el bando perdedor; `Some(false)` protege al perdedor; `Some(true)` hiere aunque su bando ganara.
    pub derrotado: Option<bool>,
}

/// El `BattleResult`. Se guarda **entero** en la batalla: repetir uno idéntico es idempotente, otro distinto se rechaza.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resultado {
    pub resultado_id: String,
    pub revision: u32,
    pub intento: String,
    /// Instantes reales (ms), no de mundo.
    pub inicio: i64,
    pub fin: i64,
    /// Con `empate`, `ganador` es un valor de relleno (el atacante): no se debe leer.
    pub ganador: Lado,
    pub razon: Razon,
    /// En una batalla de caravana lleva un objetivo por carro (`"car-N:i"`) con el bando que se lo queda.
    pub objetivos: Vec<(String, Option<Lado>)>,
    pub por_escuadra: Vec<ResultadoEscuadra>,
    pub por_heroe: Vec<ResultadoHeroe>,
    pub version_servidor: String,
    /// En desuso: el validador ya no lo lee (los carros van en `objetivos`).
    pub carros_perdidos: Vec<String>,
    /// Empate (batallas de caravana: tiempo o todos asegurados): nadie gana ni sale herido.
    pub empate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorResultado {
    /// Una cifra negativa (lo que el esquema rechaza por forma).
    Forma,
    /// No es el servidor de la asignación activa, o es de otra revisión del ticket.
    AsignacionNoVigente,
    IdRepetido,
    /// `porEscuadra` no cubre exactamente las escuadras de la batalla.
    EscuadrasIncompletas,
    /// `porHeroe` no cubre exactamente a los héroes que siguen combatiendo.
    HeroesIncompletos,
    /// `supervivientes + muertos` no cierra sobre lo autorizado, o `desplegados` lo supera.
    EscuadraNoCierra(EscuadraId),
    /// `tiempo_agotado` y no gana el defensor.
    TiempoAgotadoSinDefensor,
    /// `fin` no es posterior a `inicio` o la partida duró más que `duracionMaximaSegundos`.
    Duracion,
    /// Un objetivo de una batalla de caravana que no es un carro del ticket (`"car-N:i"` mal escrito, de una caravana que no está o con una posición que no tiene) o que se repite.
    CarroInexistente(String),
    /// Un carro del ticket que `objetivos` no nombra.
    CarroSinNombrar(String),
    /// Un carro de `objetivos` sin bando (`capturado_por` ausente).
    CarroSinBando(String),
    /// Empate fuera de una batalla de caravana, o con una razón que no es tiempo agotado ni todos asegurados.
    EmpateInvalido,
    /// `todos_asegurados` sin empate, o `tiempo_agotado` sin empate en una batalla de caravana.
    RazonSinEmpate,
    /// `rendicion` fuera de una batalla de caravana (con empate es `EmpateInvalido`).
    RendicionInvalida,
}

/// Lo que el núcleo aplica de un resultado ya validado (Batalla_Unity_Ciclo §9, pasos 1-2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EfectoEscuadra {
    pub escuadra: EscuadraId,
    /// `cantidad = supervivientesAlCierre`.
    pub cantidad: i64,
    /// Si gana la experiencia de Unity: `Some(gana su bando)` para las que entraron (las de los héroes que participaron y las sin héroe: guarniciones,
    /// escolta, guarnición de serie de un pueblo o una avanzada); `None` para las de un héroe que no participó.
    pub victoria: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EfectoHeroe {
    pub heroe: HeroeId,
    /// `Some(gana su bando)` si participó: gana la experiencia de Unity y su botín (el de la tabla `unity`, que tira el motor: D6 y D7); `None` si no participó.
    pub victoria: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Efectos {
    pub ganador: Lado,
    /// Heridos: los de `porHeroe` con `derrotado: true`; sin ese campo, los del bando perdedor (Doc 5.16.4).
    pub heridos: Vec<HeroeId>,
    pub escuadras: Vec<EfectoEscuadra>,
    pub heroes: Vec<EfectoHeroe>,
    /// Batalla de caravana: por cada carro, su caravana, su posición en su lista y el bando que se lo queda.
    pub carros: Vec<(CaravanaId, usize, Lado)>,
    /// Empate: nadie gana ni sale herido (`ganador` es relleno); la experiencia es la de ganar, para todos.
    pub empate: bool,
    /// Todos los candados de la batalla, que se sueltan.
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
    /// El id del objetivo que Unity nombra en `objetivos` del asedio de una plaza con Tesoro: la bandera opcional del Tesoro (Combate §8.1).
    pub const OBJETIVO_TESORO: &'static str = "tesoro";

    /// ¿Tomó el atacante la bandera del Tesoro? (Una conquista completa la cuenta siempre como tomada, pero eso lo mira quien aplica el resultado.)
    pub fn bandera_del_tesoro(&self) -> bool {
        self.objetivos.iter().any(|(o, bando)| o == Self::OBJETIVO_TESORO && *bando == Some(Lado::Atacante))
    }
}

impl Batalla {
    /// El checklist: cualquier fallo rechaza el resultado entero.
    pub fn validar_resultado(&self, servidor: &str, res: &Resultado) -> Result<(), ErrorResultado> {
        use ErrorResultado::*;
        // Lo que el esquema valida por forma: enteros >= 0.
        if res.por_escuadra.iter().any(|e| e.desplegados < 0 || e.supervivientes_al_cierre < 0 || e.muertos < 0) {
            return Err(Forma);
        }
        // 1. La asignación activa y la revisión vigente.
        let a = self.asignacion.as_ref();
        if a.is_none_or(|a| a.intento != res.intento || a.servidor != servidor) || res.revision != self.ticket.revision {
            return Err(AsignacionNoVigente);
        }
        // 2. Sin ids repetidos.
        if res.objetivos.iter().filter(|(o, _)| o == Resultado::OBJETIVO_TESORO).count() > 1 || repetidos(res.por_escuadra.iter().map(|e| e.escuadra)) || repetidos(res.por_heroe.iter().map(|h| h.heroe)) {
            return Err(IdRepetido);
        }
        // 3. Completitud: las escuadras de la batalla (también las nunca desplegadas) y los héroes que siguen combatiendo.
        let escuadras: Vec<&EscuadraEnBatalla> = self.escuadras_de().collect();
        if !cerrados(res.por_escuadra.iter().map(|e| e.escuadra), escuadras.iter().map(|e| e.id)) {
            return Err(EscuadrasIncompletas);
        }
        if !cerrados(res.por_heroe.iter().map(|h| h.heroe), self.heroes_que_combaten()) {
            return Err(HeroesIncompletos);
        }
        // 4. Por escuadra: cierra sobre lo autorizado y no despliega más.
        for e in &res.por_escuadra {
            let autorizados = escuadras.iter().find(|x| x.id == e.escuadra).map_or(0, |x| x.efectivos);
            if e.muertos > e.desplegados || e.supervivientes_al_cierre.checked_add(e.muertos) != Some(autorizados) || e.desplegados > autorizados {
                return Err(EscuadraNoCierra(e.escuadra));
            }
        }
        // 5. Razón y empate. En caravana el tiempo agotado es empate; fuera, gana el defensor.
        let caravana = matches!(self.ticket.contexto, Contexto::Caravana { .. });
        if res.empate && (!caravana || !matches!(res.razon, Razon::TiempoAgotado | Razon::TodosAsegurados)) {
            return Err(EmpateInvalido);
        }
        if res.razon == Razon::Rendicion && (!caravana || res.empate) {
            return Err(RendicionInvalida);
        }
        // Quien se rinde es un bando con humanos que lo voten: la IA (escolta, carreteros, bandidos) no se rinde.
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
        // 6. Duración.
        // Con la resta comprobada: el servidor de batalla manda los dos instantes tal cual (revisión del 2026-11-29, hallazgo 105).
        if res.fin <= res.inicio || res.fin.checked_sub(res.inicio).is_none_or(|d| d > self.ticket.duracion_maxima) {
            return Err(Duracion);
        }
        // 7. Batalla de caravana: cada carro del ticket, una vez, con su bando.
        self.carros(res).map(|_| ())
    }

    /// Por cada carro, (caravana, posición, bando que se lo queda), en el orden de `objetivos`. Fuera de una batalla de caravana o del saqueo de una (que se juega igual, 2026-12-13) no hay carros.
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

    /// Lo que hay que aplicar de un resultado **ya validado**.
    pub fn efectos_del_resultado(&self, res: &Resultado) -> Efectos {
        let perdedor = res.ganador.otro();
        let gana = |l: Lado| res.empate || l == res.ganador;
        // En empate nadie sale herido, ni quien no participó.
        let mut heridos: Vec<HeroeId> = res
            .por_heroe
            .iter()
            .filter(|h| !res.empate && h.participo && h.derrotado.unwrap_or_else(|| self.lado_de(h.heroe) == Some(perdedor)))
            .map(|h| h.heroe)
            .collect();
        heridos.sort_unstable();
        // Las escuadras que entraron, con su bando: las sin héroe y las de los héroes que participaron (las de quien salió antes ya se cerraron sin experiencia).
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

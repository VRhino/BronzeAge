use crate::contador::Contador;
use crate::{Conjunto, TecId};
use asentamiento::catalogo::entero;
use asentamiento::datos::{bloque_de, mil, num, ppm};
use asentamiento::{Costo, Recurso, Tipo};
use base::{Instante, Mil, MS_POR_MINUTO};
use serde_json::Value;

pub const TECNOLOGIA_AEDAS: &str = include_str!("../../../Docs/Mechanics/Tecnologia_Aedas.md");

pub const HORA: Instante = 60 * MS_POR_MINUTO;
pub const DIA: Instante = 24 * HORA;
pub const SEMANA: Instante = 7 * DIA;

pub const PUNTO_REPUTACION: i64 = 1_000_000;

fn bloque(nombre: &str) -> Value {
    bloque_de(TECNOLOGIA_AEDAS, nombre).unwrap_or_else(|e| panic!("{e}"))
}

fn minutos(v: &Value, ruta: &str) -> Instante {
    (num(v, ruta) * MS_POR_MINUTO as f64).round() as Instante
}

fn texto(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_else(|| panic!("falta el texto «{k}»")).to_owned()
}

fn edificio(n: &str) -> Tipo {
    Tipo::desde_nombre(n).unwrap_or_else(|| panic!("edificio «{n}» desconocido"))
}

fn recurso(n: &str) -> Recurso {
    Recurso::desde_nombre(n).unwrap_or_else(|| panic!("recurso «{n}» desconocido"))
}

fn parte(id: &str, l: &Value) -> Parte {
    let contador = Contador::desde_nombre(&texto(l, "contador")).unwrap_or_else(|| panic!("{id}: contador desconocido"));
    let n = |k: &str| entero(num(l, k), k) as u64;
    match (l.get("umbral"), l.get("porPlaza"), l.get("unaDeCada")) {
        (Some(_), None, None) => Parte { contador, umbral: n("umbral"), cifra: Cifra::Fija },
        (None, Some(_), None) => Parte { contador, umbral: mil(num(l, "porPlaza")).unsigned_abs(), cifra: Cifra::PorCiudad },
        (None, None, Some(_)) => Parte { contador, umbral: n("maximo"), cifra: Cifra::UnaDeCada { cada: n("unaDeCada"), minimo: n("minimo") } },
        _ => panic!("{id}: el logro lleva «umbral», «porPlaza» o «unaDeCada», uno de los tres"),
    }
}

fn posicion_de(texto: &str, k: &str) -> Option<usize> {
    let clave = format!("\"{k}\":");
    texto.match_indices(&clave).map(|(i, _)| i).find(|&i| texto[..i].rsplit('\n').next().is_some_and(|l| l.trim().is_empty()))
}

fn en_orden_del_documento(nombre: &str) -> Vec<(String, Value)> {
    let desde = TECNOLOGIA_AEDAS.find(&format!("<!-- parametros:{nombre} -->")).expect("bloque");
    let texto = &TECNOLOGIA_AEDAS[desde..];
    let mut v: Vec<(usize, String, Value)> = bloque(nombre)
        .as_object()
        .unwrap_or_else(|| panic!("{nombre} es un objeto"))
        .iter()
        .map(|(k, x)| (posicion_de(texto, k).unwrap_or_else(|| panic!("{nombre}: no encuentro «{k}»")), k.clone(), x.clone()))
        .collect();
    v.sort_by_key(|e| e.0);
    v.into_iter().map(|(_, k, x)| (k, x)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condicion {
    Edificio { tipo: Tipo, nivel: u8 },
    Tecnologia(TecId),
    RecursoEnCapital(Recurso),
    CapitalEnNivel { nivel: u8, con: Tipo },
    YacimientoEnTerritorio(Recurso),
    EscuadrasVivas(u32),
    HeroesEnFaccion(u32),
    PlazaEnNivel(u8),
    NivelFaccion(u8),
    ColumnasEnMarcha(u32),
    EdificioEnPlazaDeNivel { tipo: Tipo, nivel_interno: u8, nivel_plaza: u8 },
}

impl Condicion {
    pub fn del_paso_de_capital(&self) -> bool {
        match self {
            Condicion::RecursoEnCapital(_) | Condicion::EscuadrasVivas(_) | Condicion::HeroesEnFaccion(_) | Condicion::ColumnasEnMarcha(_) | Condicion::NivelFaccion(_) => true,
            Condicion::Edificio { .. } | Condicion::Tecnologia(_) | Condicion::CapitalEnNivel { .. } | Condicion::YacimientoEnTerritorio(_) | Condicion::PlazaEnNivel(_) | Condicion::EdificioEnPlazaDeNivel { .. } => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cifra {
    Fija,
    PorCiudad,
    UnaDeCada { cada: u64, minimo: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parte {
    pub contador: Contador,
    pub umbral: u64,
    pub cifra: Cifra,
}

impl Parte {
    pub fn umbral_con(self, ciudades: u32) -> u64 {
        let n = u64::from(ciudades.max(1));
        match self.cifra {
            Cifra::Fija => self.umbral,
            Cifra::PorCiudad => (self.umbral * n).div_ceil(1000),
            Cifra::UnaDeCada { cada, minimo } => (n / cada).max(minimo).min(self.umbral),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Logro {
    pub parte: Parte,
    pub ademas: Option<Parte>,
}

impl Logro {
    pub const fn fijo(contador: Contador, umbral: u64) -> Logro {
        Logro { parte: Parte { contador, umbral, cifra: Cifra::Fija }, ademas: None }
    }

    pub const fn por_plaza(contador: Contador, umbral: u64) -> Logro {
        Logro { parte: Parte { contador, umbral: umbral * 1000, cifra: Cifra::PorCiudad }, ademas: None }
    }

    pub fn partes(self) -> impl Iterator<Item = Parte> {
        std::iter::once(self.parte).chain(self.ademas)
    }

    pub fn por_plazas(self) -> bool {
        self.partes().any(|p| p.cifra != Cifra::Fija)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bonus {
    pub recurso: Recurso,
    pub factor: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HechoEpico {
    Defensa,
    Batalla,
    Conquista,
    Obra,
    Ascenso,
    Adopcion,
    Caravana,
}

impl HechoEpico {
    pub const TODOS: [HechoEpico; 7] = [HechoEpico::Defensa, HechoEpico::Batalla, HechoEpico::Conquista, HechoEpico::Obra, HechoEpico::Ascenso, HechoEpico::Adopcion, HechoEpico::Caravana];

    pub fn nombre(self) -> &'static str {
        ["defensa", "batalla", "conquista", "obra", "ascenso", "adopcion", "caravana"][self as usize]
    }

    pub fn desde_nombre(n: &str) -> Option<HechoEpico> {
        HechoEpico::TODOS.into_iter().find(|h| h.nombre() == n)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capitulo {
    pub hecho: HechoEpico,
    pub cantidad: u32,
    pub edificio: Option<Tipo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinicionEpica {
    pub nombre: String,
    pub capitulos: Vec<Capitulo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definicion {
    pub id: String,
    pub nombre: String,
    pub era: u8,
    pub de_arranque: bool,
    pub logro: Option<Logro>,
    pub hito: Vec<Condicion>,
    pub bonus: Option<Bonus>,
    pub epica: Option<DefinicionEpica>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Era {
    pub id: String,
    pub nombre: String,
    pub orden: u32,
    pub plazo: Instante,
    pub minimo: Instante,
    pub tarifa: Costo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasAedas {
    pub retraso_conocimiento: Instante,
    pub facciones_por_aeda: u32,
    pub minimo_itinerantes: u32,
    pub estancia: Instante,
    pub velocidad: Mil,
    pub memoria_visitas: usize,
    pub cupo_por_nivel: Vec<u32>,
    pub llegada: Instante,
    pub umbral_reputacion_baja: i64,
    pub factor_llegada_reputacion_baja: i64,
    pub bono_felicidad: i64,
    pub bono_nobleza: i64,
    pub enfriamiento_epica: Instante,
    pub carga_minima_caravana: Mil,
    pub claves_recordadas: usize,
    pub factor_oro_venta: i64,
    pub orden_era_maximo_venta: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReglasCampamento {
    pub porcentaje_facciones: i64,
    pub tras_la_primera: Instante,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub catalogo: Vec<Definicion>,
    pub eras: Vec<Era>,
    pub aedas: ReglasAedas,
    pub campamento: ReglasCampamento,
    pub titulos_capitulo: Vec<String>,
    pub ciudad_activa: Instante,
    pub fija_la_primera: Instante,
    pub de_arranque: Conjunto,
    pub por_contador: Vec<Vec<TecId>>,
    pub por_plazas: Conjunto,
    pub piden_capital: Conjunto,
    pub con_bonus: Conjunto,
}

impl Reglas {
    pub fn cargar() -> Self {
        let eras: Vec<(String, Value)> = {
            let mut v = en_orden_del_documento("ERAS");
            v.sort_by_key(|(_, e)| entero(num(e, "orden"), "orden") as u32);
            v
        };
        let tarifas = bloque("TARIFA_ADOPCION");
        let eras: Vec<Era> = eras
            .into_iter()
            .map(|(id, e)| Era {
                tarifa: tarifas[&id].as_object().unwrap_or_else(|| panic!("falta la tarifa de «{id}»")).iter().map(|(r, n)| (recurso(r), mil(n.as_f64().expect("número")))).collect(),
                nombre: texto(&e, "nombre"),
                orden: entero(num(&e, "orden"), "orden") as u32,
                plazo: (num(&e, "plazoSemanas") * SEMANA as f64).round() as Instante,
                minimo: (num(&e, "minimoSemanas") * SEMANA as f64).round() as Instante,
                id,
            })
            .collect();
        let entradas = en_orden_del_documento("TECNOLOGIAS");
        assert!(entradas.len() <= 64, "el Conjunto admite 64 tecnologías");
        let indice = |id: &str| entradas.iter().position(|(k, _)| k == id).unwrap_or_else(|| panic!("tecnología «{id}» desconocida")) as TecId;
        let epicas = bloque("EPICAS");
        let catalogo: Vec<Definicion> = entradas
            .iter()
            .map(|(id, t)| Definicion {
                nombre: texto(t, "nombre"),
                era: eras.iter().position(|e| e.id == texto(t, "era")).unwrap_or_else(|| panic!("{id}: Era desconocida")) as u8,
                de_arranque: t["deArranque"].as_bool() == Some(true),
                logro: t.get("logro").map(|l| Logro { parte: parte(id, l), ademas: l.get("ademas").map(|a| parte(id, a)) }),
                hito: t["hito"].as_array().expect("hito").iter().map(|c| condicion(c, &indice)).collect(),
                bonus: t.get("bonusProduccion").map(|b| Bonus { recurso: recurso(&texto(b, "recurso")), factor: ppm(num(b, "factor")) }),
                epica: epicas.get(id).map(|e| DefinicionEpica {
                    nombre: texto(e, "nombre"),
                    capitulos: e["capitulos"]
                        .as_array()
                        .expect("capitulos")
                        .iter()
                        .map(|c| Capitulo {
                            hecho: HechoEpico::desde_nombre(&texto(c, "hecho")).unwrap_or_else(|| panic!("{id}: hecho desconocido")),
                            cantidad: entero(num(c, "cantidad"), "cantidad") as u32,
                            edificio: c.get("edificio").and_then(Value::as_str).map(edificio),
                        })
                        .collect(),
                }),
                id: id.clone(),
            })
            .collect();
        let a = bloque("AEDAS");
        let cupo = &a["residentes"]["cupoPorNivel"];
        let nivel_maximo = cupo.as_object().expect("cupoPorNivel").keys().map(|k| k.parse::<usize>().expect("nivel")).max().unwrap_or(0);
        let titulos = bloque("TITULO_CAPITULO");
        let umbrales = bloque("UMBRALES");
        let dias = |k: &str| entero(num(&umbrales, k), k) as Instante * DIA;
        let me = bloque("MERCENARIOS");
        let mut r = Reglas {
            de_arranque: Conjunto::VACIO,
            piden_capital: Conjunto::VACIO,
            con_bonus: Conjunto::VACIO,
            por_contador: Vec::new(),
            por_plazas: Conjunto::VACIO,
            catalogo,
            eras,
            aedas: ReglasAedas {
                retraso_conocimiento: minutos(&a, "retrasoConocimientoMinutos"),
                facciones_por_aeda: entero(num(&a, "itinerantes.faccionesPorAeda"), "itinerantes.faccionesPorAeda") as u32,
                minimo_itinerantes: entero(num(&a, "itinerantes.minimo"), "itinerantes.minimo") as u32,
                estancia: minutos(&a, "itinerantes.estanciaMinutos"),
                velocidad: mil(num(&a, "itinerantes.velocidad")),
                memoria_visitas: entero(num(&a, "itinerantes.memoriaVisitas"), "itinerantes.memoriaVisitas") as usize,
                cupo_por_nivel: (0..=nivel_maximo).map(|n| cupo.get(n.to_string()).and_then(Value::as_u64).unwrap_or(0) as u32).collect(),
                llegada: minutos(&a, "residentes.llegadaMinutos"),
                umbral_reputacion_baja: (num(&a, "residentes.umbralReputacionBaja") * PUNTO_REPUTACION as f64).round() as i64,
                factor_llegada_reputacion_baja: entero(num(&a, "residentes.factorLlegadaReputacionBaja"), "residentes.factorLlegadaReputacionBaja"),
                bono_felicidad: ppm(num(&a, "residentes.bonoFelicidad")),
                bono_nobleza: ppm(num(&a, "residentes.bonoNobleza")),
                enfriamiento_epica: minutos(&a, "epica.enfriamientoMinutos"),
                carga_minima_caravana: mil(num(&a, "epica.cargaMinimaCaravana")),
                claves_recordadas: entero(num(&a, "epica.clavesRecordadas"), "epica.clavesRecordadas") as usize,
                factor_oro_venta: entero(num(&a, "venta.factorOro"), "venta.factorOro"),
                orden_era_maximo_venta: entero(num(&a, "venta.ordenEraMaximo"), "venta.ordenEraMaximo") as u32,
            },
            campamento: ReglasCampamento {
                porcentaje_facciones: ppm(num(&me, "tecnologia.porcentajeFacciones")),
                tras_la_primera: (num(&me, "tecnologia.horasTrasLaPrimera") * HORA as f64).round() as Instante,
            },
            titulos_capitulo: HechoEpico::TODOS.iter().map(|h| texto(&titulos, h.nombre())).collect(),
            ciudad_activa: dias("ciudadActivaDias"),
            fija_la_primera: dias("fijaLaPrimeraDias"),
        };
        r.indexar();
        r
    }

    pub fn indexar(&mut self) {
        let de = |f: &dyn Fn(&Definicion) -> bool| self.catalogo.iter().enumerate().filter(|(_, d)| f(d)).map(|(i, _)| i as TecId).collect::<Conjunto>();
        (self.de_arranque, self.piden_capital, self.con_bonus) =
            (de(&|d| d.de_arranque), de(&|d| d.hito.iter().any(Condicion::del_paso_de_capital)), de(&|d| d.bonus.is_some()));
        self.por_plazas = de(&|d| d.logro.is_some_and(Logro::por_plazas));
        let mut por_contador = vec![Vec::new(); Contador::TODOS.len()];
        for (i, d) in self.catalogo.iter().enumerate() {
            for p in d.logro.iter().flat_map(|l| l.partes()) {
                por_contador[p.contador.indice()].push(i as TecId);
            }
        }
        self.por_contador = por_contador;
    }

    pub fn todas(&self) -> Conjunto {
        Conjunto(u64::MAX >> (64 - self.catalogo.len()))
    }

    pub fn buscar(&self, id: &str) -> Option<TecId> {
        self.catalogo.iter().position(|d| d.id == id).map(|i| i as TecId)
    }

    pub fn def(&self, t: TecId) -> &Definicion {
        &self.catalogo[t as usize]
    }

    pub fn orden_era(&self, t: TecId) -> u32 {
        self.eras[self.def(t).era as usize].orden
    }

    pub fn tarifa(&self, t: TecId) -> &Costo {
        &self.eras[self.def(t).era as usize].tarifa
    }
}

impl Default for Reglas {
    fn default() -> Self {
        static REGLAS: std::sync::OnceLock<Reglas> = std::sync::OnceLock::new();
        REGLAS.get_or_init(Reglas::cargar).clone()
    }
}

fn condicion(c: &Value, indice: &impl Fn(&str) -> TecId) -> Condicion {
    let leer = |k: &str| c.get(k).map(|x| x.as_u64().unwrap_or_else(|| panic!("«{k}» de la condición ha de ser entero: {x}")) as u8);
    let nivel = |k: &str| leer(k).unwrap_or_else(|| panic!("«{k}» de la condición: obligatorio"));
    let cantidad = || c.get("cantidad").and_then(Value::as_u64).expect("«cantidad» de la condición") as u32;
    match texto(c, "tipo").as_str() {
        "edificio" => Condicion::Edificio { tipo: edificio(&texto(c, "edificio")), nivel: leer("nivelInterno").unwrap_or(1) },
        "tecnologia" => Condicion::Tecnologia(indice(&texto(c, "id"))),
        "recursoEnCapital" => Condicion::RecursoEnCapital(recurso(&texto(c, "recurso"))),
        "capitalEnNivel" => Condicion::CapitalEnNivel { nivel: nivel("nivel"), con: edificio(&texto(c, "conEdificio")) },
        "yacimientoEnTerritorio" => Condicion::YacimientoEnTerritorio(recurso(&texto(c, "recurso"))),
        "escuadrasVivas" => Condicion::EscuadrasVivas(cantidad()),
        "heroesEnFaccion" => Condicion::HeroesEnFaccion(cantidad()),
        "plazaEnNivel" => Condicion::PlazaEnNivel(nivel("nivel")),
        "nivelFaccion" => Condicion::NivelFaccion(nivel("nivel")),
        "columnasEnMarcha" => Condicion::ColumnasEnMarcha(cantidad()),
        "edificioEnPlazaDeNivel" => Condicion::EdificioEnPlazaDeNivel { tipo: edificio(&texto(c, "edificio")), nivel_interno: nivel("nivelInterno"), nivel_plaza: nivel("nivelPlaza") },
        otro => panic!("condición de hito «{otro}» desconocida"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasTecnologias {
    pub todas: Vec<String>,
    pub de_arranque: Vec<String>,
}

impl ReglasTecnologias {
    pub fn cargar() -> Self {
        let t = bloque("TECNOLOGIAS");
        let todas = t.as_object().expect("TECNOLOGIAS es un objeto");
        ReglasTecnologias { todas: todas.keys().cloned().collect(), de_arranque: todas.iter().filter(|(_, v)| v["deArranque"].as_bool() == Some(true)).map(|(k, _)| k.clone()).collect() }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_sangria_de_una_entrada_no_cambia_su_posicion() {
        let doc = "<!-- parametros:T -->\n{\n  \"a\": {},\n    \"b\": {\n\t\"c\": 1 }\n}";
        let (a, b) = (posicion_de(doc, "a").unwrap(), posicion_de(doc, "b").unwrap());
        assert!(a < b);
        assert_eq!(posicion_de(doc, "d"), None);
        assert_eq!(posicion_de("\"x\": 1 \"y\": 2", "y"), None);
    }

    #[test]
    fn las_cifras_son_las_del_documento() {
        let r = Reglas::cargar();
        assert_eq!(r.catalogo.len(), 39);
        assert_eq!((r.catalogo[0].id.as_str(), r.catalogo[1].id.as_str(), r.catalogo[2].id.as_str()), ("leva_comunal", "hostigamiento_tribal", "metalurgia_cobre"), "orden del documento");
        assert_eq!(r.eras.iter().map(|e| (e.id.as_str(), e.orden, e.plazo)).collect::<Vec<_>>(), vec![("reinos_palaciales", 1, 5 * SEMANA), ("crisis_adaptacion", 2, 6 * SEMANA), ("polis_imperios", 3, 7 * SEMANA), ("profesionalizacion_imperial", 4, 8 * SEMANA), ("hegemonia_macedonica", 5, 26 * SEMANA)]);
        assert!(r.eras.iter().all(|e| e.minimo == SEMANA), "cada Era dura al menos una semana");
        assert_eq!(r.eras[0].tarifa, vec![(Recurso::Madera, 2_000_000), (Recurso::Oro, 100_000)]);
        assert_eq!(r.eras[2].tarifa, vec![(Recurso::LingoteHierro, 300_000), (Recurso::Oro, 600_000)]);
        let a = &r.aedas;
        assert_eq!((a.retraso_conocimiento, a.estancia, a.llegada, a.enfriamiento_epica), (DIA, 6 * HORA, DIA, 6 * HORA));
        assert_eq!((a.facciones_por_aeda, a.minimo_itinerantes, a.velocidad, a.memoria_visitas), (3, 3, 20_000, 4));
        assert_eq!(a.cupo_por_nivel, vec![0, 0, 1, 2, 3, 4]);
        assert_eq!((a.umbral_reputacion_baja, a.factor_llegada_reputacion_baja, a.bono_felicidad, a.bono_nobleza), (-50 * PUNTO_REPUTACION, 3, 50_000, 250_000));
        assert_eq!((a.carga_minima_caravana, a.claves_recordadas, a.factor_oro_venta, a.orden_era_maximo_venta), (100_000, 50, 2, 3));
        assert_eq!((r.campamento.porcentaje_facciones, r.campamento.tras_la_primera), (500_000, 72 * HORA));
        assert_eq!(r.titulos_capitulo[HechoEpico::Obra as usize], "La obra de las manos");
        let canteria = r.def(r.buscar("canteria").unwrap());
        assert_eq!(canteria.bonus, Some(Bonus { recurso: Recurso::Piedra, factor: 1_500_000 }));
        assert_eq!(canteria.logro, Some(Logro::por_plaza(Contador::ExtraidoPiedra, 150_000)));
        let por_plaza = |id: &str| r.def(r.buscar(id).unwrap()).logro;
        assert_eq!(por_plaza("escudos_ligeros"), Some(Logro::por_plaza(Contador::BandidosCampamentosDestruidos, 20)));
        assert_eq!(por_plaza("metalurgia_cobre"), Some(Logro::por_plaza(Contador::ExtraidoCobre, 1_000)));
        assert_eq!(por_plaza("cria_caballar"), Some(Logro::por_plaza(Contador::AnimalesComprados, 5)));
        let aleacion = Logro { ademas: Some(Parte { contador: Contador::ExtraidoEstano, umbral: 1_000_000, cifra: Cifra::PorCiudad }), ..Logro::por_plaza(Contador::ExtraidoCobre, 2_000) };
        assert_eq!(por_plaza("aleacion_bronce"), Some(aleacion));
        let ids: Vec<&str> = r.por_plazas.iter().map(|t| r.def(t).id.as_str()).collect();
        assert_eq!(ids, ["metalurgia_cobre", "aleacion_bronce", "escudos_ligeros", "armamento_palacial", "arqueria_palacial", "cria_caballar", "carros_guerra", "canteria", "bronce_calidad_militar", "forja_hierro_temprana", "panoplia_bronce", "disciplina_formacion", "arco_compuesto", "equitacion_militar", "instituciones_civicas", "ciudadania_militar", "falange_hoplita", "pantalla_escaramuzadores", "arqueria_especializada", "forja_hierro_estandarizada", "bronce_laminado", "caballeria_organizada", "trabajos_asedio", "ejercito_permanente", "cuerpo_oficiales", "infanteria_profesional", "hostigadores_profesionales", "carga_caballeria", "camino_real", "reforma_macedonica", "formacion_cuna", "companeros_reales", "acero_templado"]);
        let bronce = r.def(r.buscar("aleacion_bronce").unwrap());
        assert_eq!(bronce.hito, vec![Condicion::Tecnologia(r.buscar("metalurgia_cobre").unwrap()), Condicion::Edificio { tipo: Tipo::Fundicion, nivel: 2 }, Condicion::RecursoEnCapital(Recurso::Estano)]);
        let civicas = r.def(r.buscar("instituciones_civicas").unwrap());
        assert_eq!(civicas.hito, vec![Condicion::CapitalEnNivel { nivel: 3, con: Tipo::Mercado }]);
        assert_eq!(r.de_arranque, [r.buscar("leva_comunal").unwrap(), r.buscar("hostigamiento_tribal").unwrap()].into_iter().collect());
        assert_eq!(comercio::datos::PUNTO, PUNTO_REPUTACION);
    }

    #[test]
    fn solo_las_de_arranque_van_sin_logro_y_las_demas_con_umbral_positivo() {
        let r = Reglas::cargar();
        for d in &r.catalogo {
            assert_eq!(d.de_arranque, d.logro.is_none(), "{}", d.id);
            assert!(d.logro.is_none_or(|l| l.partes().all(|p| p.umbral > 0)), "{}", d.id);
        }
        let mut arranque: Vec<&str> = r.de_arranque.iter().map(|t| r.def(t).id.as_str()).collect();
        arranque.sort();
        assert_eq!(arranque, ["hostigamiento_tribal", "leva_comunal"]);
    }

    #[test]
    fn un_hito_solo_pide_tecnologias_de_su_era_o_anteriores_y_cada_era_tiene_tarifa() {
        let r = Reglas::cargar();
        for (i, d) in r.catalogo.iter().enumerate() {
            for c in &d.hito {
                if let Condicion::Tecnologia(o) = *c {
                    assert!(r.orden_era(o) <= r.orden_era(i as TecId), "{} pide {}", d.id, r.def(o).id);
                }
            }
        }
        assert!(r.eras.iter().all(|e| e.tarifa.iter().any(|&(rec, n)| rec == Recurso::Oro && n > 0)));
    }

    #[test]
    fn toda_tecnologia_con_logro_tiene_epica_de_3_4_o_5_capitulos_segun_su_era() {
        let r = Reglas::cargar();
        for d in &r.catalogo {
            if d.de_arranque {
                assert!(d.epica.is_none(), "{}", d.id);
                continue;
            }
            let e = d.epica.as_ref().unwrap_or_else(|| panic!("{} sin épica", d.id));
            assert_eq!(e.capitulos.len(), 3 + d.era as usize, "{}", d.id);
            for c in &e.capitulos {
                assert!(c.cantidad > 0);
                assert_eq!(c.hecho == HechoEpico::Obra, c.edificio.is_some(), "{}: solo las obras llevan edificio", d.id);
            }
        }
    }

    #[test]
    fn cada_contador_sabe_que_logros_mira() {
        let r = Reglas::cargar();
        assert_eq!(r.por_contador.iter().map(Vec::len).sum::<usize>(), 38, "una parte por tecnología sin arranque, y la aleación con dos");
        let (cobre, bronce) = (r.buscar("metalurgia_cobre").unwrap(), r.buscar("aleacion_bronce").unwrap());
        assert_eq!(r.por_contador[Contador::ExtraidoCobre.indice()], vec![cobre, bronce], "en el orden del catálogo");
        assert_eq!(r.por_contador[Contador::ExtraidoEstano.indice()], vec![bronce]);
        assert!(r.por_contador.iter().all(|v| v.windows(2).all(|w| w[0] < w[1])));
    }

    #[test]
    fn reglas_tecnologias_de_siempre() {
        let t = ReglasTecnologias::cargar();
        assert_eq!(t.de_arranque, vec!["hostigamiento_tribal".to_owned(), "leva_comunal".to_owned()]);
        assert_eq!(t.todas.len(), 39);
    }
}

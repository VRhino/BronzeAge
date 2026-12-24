use crate::equipo::Equipo;
use crate::inventario::Pieza;
use base::Mil;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const OBJETOS_DEL_HEROE: &str = include_str!("../../../Docs/Mechanics/Objetos_Del_Heroe.md");

pub(crate) const CRISOL: &str = "crisol";

fn bloque(nombre: &str) -> Value {
    let marca = format!("<!-- parametros:{nombre} -->");
    let ini = OBJETOS_DEL_HEROE.find(&marca).unwrap_or_else(|| panic!("no hay bloque «{nombre}»")) + marca.len();
    let resto = &OBJETOS_DEL_HEROE[ini..];
    let fin = resto.find("<!-- /parametros -->").unwrap_or_else(|| panic!("el bloque «{nombre}» no se cierra"));
    let cuerpo = resto[..fin].trim().strip_prefix("```json").and_then(|c| c.strip_suffix("```")).unwrap_or_else(|| panic!("el bloque «{nombre}» no es json"));
    serde_json::from_str(cuerpo).unwrap_or_else(|e| panic!("bloque «{nombre}»: {e}"))
}

fn campo<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or_else(|| panic!("falta «{k}» en {v}"))
}

fn entero(v: &Value, k: &str) -> i64 {
    campo(v, k).as_i64().unwrap_or_else(|| panic!("«{k}» no es un entero en {v}"))
}

fn entero_corto<T: TryFrom<i64>>(v: &Value, k: &str) -> T {
    T::try_from(entero(v, k)).unwrap_or_else(|_| panic!("«{k}» no cabe en su tipo en {v}"))
}

fn texto(v: &Value, k: &str) -> String {
    campo(v, k).as_str().unwrap_or_else(|| panic!("«{k}» no es un texto en {v}")).to_owned()
}

fn lista<'a>(v: &'a Value, k: &str) -> &'a Vec<Value> {
    campo(v, k).as_array().unwrap_or_else(|| panic!("«{k}» no es una lista en {v}"))
}

fn probabilidad(v: &Value) -> Mil {
    let p = campo(v, "probabilidad").as_f64().unwrap_or_else(|| panic!("«probabilidad» no es un número en {v}"));
    let m = (p * 1e6).round();
    assert!((p * 1e6 - m).abs() < 1e-6 && m > 0.0 && m <= 1e6, "la probabilidad {p} no es una millonésima en (0, 1]");
    m as Mil
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atributos {
    pub fuerza: i64,
    pub destreza: i64,
    pub armadura: i64,
    pub vitalidad: i64,
}

impl Atributos {
    fn de(v: &Value) -> Atributos {
        let a = |k: &str| v.get(k).map_or(0, |_| entero(v, k));
        Atributos { fuerza: a("fuerza"), destreza: a("destreza"), armadura: a("armadura"), vitalidad: a("vitalidad") }
    }

    pub fn mas(self, o: Atributos) -> Atributos {
        Atributos { fuerza: self.fuerza + o.fuerza, destreza: self.destreza + o.destreza, armadura: self.armadura + o.armadura, vitalidad: self.vitalidad + o.vitalidad }
    }

    fn por_calidad(self, pct: i64) -> Atributos {
        Atributos { fuerza: por_calidad(self.fuerza, pct), destreza: por_calidad(self.destreza, pct), armadura: por_calidad(self.armadura, pct), vitalidad: por_calidad(self.vitalidad, pct) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PorDano {
    pub perforante: i64,
    pub cortante: i64,
    pub contundente: i64,
}

impl PorDano {
    fn de(v: &Value) -> PorDano {
        PorDano { perforante: entero(v, "perforante"), cortante: entero(v, "cortante"), contundente: entero(v, "contundente") }
    }

    fn por_calidad(self, pct: i64) -> PorDano {
        PorDano { perforante: por_calidad(self.perforante, pct), cortante: por_calidad(self.cortante, pct), contundente: por_calidad(self.contundente, pct) }
    }
}

fn por_calidad(x: i64, pct: i64) -> i64 {
    (x * pct + 50).div_euclid(100)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cifras {
    Arma { atributos: Atributos, dano: PorDano, penetracion: PorDano },
    Armadura { atributos: Atributos, defensa: PorDano, salud: i64 },
}

impl Cifras {
    pub fn total(&self) -> i64 {
        let atributos = |a: &Atributos| a.fuerza + a.destreza + a.armadura + a.vitalidad;
        let por_dano = |d: &PorDano| d.perforante + d.cortante + d.contundente;
        match self {
            Cifras::Arma { atributos: a, dano, penetracion } => atributos(a) + por_dano(dano) + por_dano(penetracion),
            Cifras::Armadura { atributos: a, defensa, salud } => atributos(a) + por_dano(defensa) + salud,
        }
    }

    pub(crate) fn por_calidad(self, pct: i64) -> Cifras {
        match self {
            Cifras::Arma { atributos, dano, penetracion } => Cifras::Arma { atributos: atributos.por_calidad(pct), dano: dano.por_calidad(pct), penetracion: penetracion.por_calidad(pct) },
            Cifras::Armadura { atributos, defensa, salud } => Cifras::Armadura { atributos: atributos.por_calidad(pct), defensa: defensa.por_calidad(pct), salud: por_calidad(salud, pct) },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receta {
    pub plano: String,
    pub crisoles: u32,
    pub materiales: Vec<(String, i64)>,
    pub calidad: (i64, i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeCombate {
    pub metal: String,
    pub tecnologia: Option<String>,
    pub cifras: Cifras,
    pub forja: Option<Receta>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Peso {
    Ligera,
    Media,
    Pesada,
}

impl Peso {
    fn desde_nombre(n: &str) -> Peso {
        match n {
            "ligera" => Peso::Ligera,
            "media" => Peso::Media,
            "pesada" => Peso::Pesada,
            _ => panic!("peso de armadura «{n}» desconocido"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hueco {
    Arma,
    Casco,
    Torso,
    Guantes,
    Pantalones,
    Botas,
    Montura,
}

impl Hueco {
    pub const TODOS: [Hueco; 7] = [Hueco::Arma, Hueco::Casco, Hueco::Torso, Hueco::Guantes, Hueco::Pantalones, Hueco::Botas, Hueco::Montura];

    pub const ARMADURA: [Hueco; 5] = [Hueco::Casco, Hueco::Torso, Hueco::Guantes, Hueco::Pantalones, Hueco::Botas];

    pub fn id(self) -> &'static str {
        match self {
            Hueco::Arma => "arma",
            Hueco::Casco => "casco",
            Hueco::Torso => "torso",
            Hueco::Guantes => "guantes",
            Hueco::Pantalones => "pantalones",
            Hueco::Botas => "botas",
            Hueco::Montura => "montura",
        }
    }

    fn de_armadura(n: &str) -> Hueco {
        match n {
            "casco" => Hueco::Casco,
            "torso" => Hueco::Torso,
            "guantes" => Hueco::Guantes,
            "pantalones" => Hueco::Pantalones,
            "botas" => Hueco::Botas,
            _ => panic!("hueco de armadura «{n}» desconocido"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Consumo {
    ExperienciaTropa(i64),
    ExperienciaHeroePct(i64),
    MonturaDe(Vec<(String, Mil)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tipo {
    Arma { clase: String, combate: DeCombate },
    Armadura { hueco: Hueco, peso: Peso, combate: DeCombate },
    Montura,
    Material,
    Consumible(Consumo),
    Vale(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ficha {
    pub tipo: Tipo,
    pub tier: Option<u8>,
    pub apilable: bool,
    pub precio: i64,
    pub en_tienda: bool,
}

impl Ficha {
    pub(crate) fn de_combate(&self) -> Option<&DeCombate> {
        match &self.tipo {
            Tipo::Arma { combate, .. } | Tipo::Armadura { combate, .. } => Some(combate),
            Tipo::Montura | Tipo::Material | Tipo::Consumible(_) | Tipo::Vale(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clase {
    pub armaduras: BTreeSet<Peso>,
    pub atributos_base: Atributos,
    pub armadura_inicial: Peso,
    pub inicial: Equipo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entrada {
    Fija { objeto: String, cantidad: u32, probabilidad: Mil, solo_si_gana: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabla(pub Vec<Entrada>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Botin {
    pub bandidos: BTreeMap<u8, Tabla>,
    pub pieza_bandidos: BTreeMap<u8, BTreeMap<u8, Mil>>,
    pub unity: Tabla,
    pub primer_encargo: Tabla,
    pub alijo: Tabla,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasForja {
    pub impuesto_por_tier: BTreeMap<u8, i64>,
    pub recargos_pct: Vec<u32>,
    pub recargo_inicial_pct: u32,
    pub era_por_tier: BTreeMap<u8, u8>,
}

fn por_tier(v: &Value, k: &str) -> BTreeMap<u8, i64> {
    campo(v, k)
        .as_object()
        .unwrap_or_else(|| panic!("«{k}» es un objeto por tier"))
        .iter()
        .map(|(t, n)| (t.parse().unwrap_or_else(|_| panic!("«{k}»: tier «{t}»")), n.as_i64().unwrap_or_else(|| panic!("«{k}»: el tier {t} no es un entero"))))
        .collect()
}

impl ReglasForja {
    pub fn tier_maximo(&self, era: u32) -> u8 {
        self.impuesto_por_tier.keys().copied().take_while(|t| self.era_por_tier.get(t).is_none_or(|&pide| u32::from(pide) <= era)).last().unwrap_or(1)
    }

    fn leer(v: &Value, objetos: &BTreeMap<String, Ficha>) -> Self {
        let recargos_pct: Vec<u32> = lista(v, "recargosPct").iter().map(|x| x.as_u64().and_then(|x| u32::try_from(x).ok()).expect("un recargo es un entero")).collect();
        assert!(recargos_pct.first() == Some(&0) && recargos_pct.windows(2).all(|w| w[0] < w[1]), "«recargosPct» empieza en 0 y crece: {recargos_pct:?}");
        let recargo_inicial_pct = entero_corto(v, "recargoInicialPct");
        assert!(recargos_pct.contains(&recargo_inicial_pct), "«recargoInicialPct» es uno de «recargosPct»");
        let impuesto_por_tier = por_tier(v, "impuestoPorTier");
        for (id, f) in objetos {
            if f.de_combate().is_some_and(|c| c.forja.is_some()) {
                assert!(f.tier.is_some_and(|t| impuesto_por_tier.contains_key(&t)), "{id}: su tier no tiene impuesto de forja");
            }
        }
        let era_por_tier = por_tier(v, "eraPorTier").into_iter().map(|(t, e)| (t, u8::try_from(e).expect("una Era es su orden, de 1 a 5"))).collect();
        ReglasForja { impuesto_por_tier, recargos_pct, recargo_inicial_pct, era_por_tier }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Catalogo {
    pub version_objetos: String,
    pub version_clases: String,
    pub venta_pct: i64,
    pub tienda_hasta_tier: u8,
    pub casillas_mochila: u32,
    pub casillas_almacen: u32,
    pub metales: BTreeMap<String, Option<String>>,
    pub objetos: BTreeMap<String, Ficha>,
    pub clases: BTreeMap<String, Clase>,
    pub botin: Botin,
    pub forja: ReglasForja,
}

fn uno_de(v: &Value, k: &str, objetos: &BTreeMap<String, Ficha>) -> Vec<(String, Mil)> {
    let l: Vec<(String, Mil)> = lista(v, k).iter().map(|x| (texto(x, "objeto"), probabilidad(x))).collect();
    for (o, _) in &l {
        assert!(objetos.contains_key(o), "«{k}» nombra el objeto «{o}», que no existe");
    }
    assert_eq!(l.iter().map(|e| e.1).sum::<Mil>(), 1_000_000, "las probabilidades de «{k}» no suman 1");
    l
}

fn tabla(v: &Value, objetos: &BTreeMap<String, Ficha>) -> Tabla {
    Tabla(
        v.as_array()
            .unwrap_or_else(|| panic!("una tabla de botín es una lista: {v}"))
            .iter()
            .map(|e| {
                let objeto = texto(e, "objeto");
                assert!(objetos.contains_key(&objeto), "el botín nombra el objeto «{objeto}», que no existe");
                let solo_si_gana = campo(e, "soloSiGana").as_bool().unwrap_or_else(|| panic!("«soloSiGana» no es un sí o no en {e}"));
                Entrada::Fija { objeto, cantidad: entero_corto(e, "cantidad"), probabilidad: probabilidad(e), solo_si_gana }
            })
            .collect(),
    )
}

fn por_nivel(v: &Value, objetos: &BTreeMap<String, Ficha>) -> BTreeMap<u8, Tabla> {
    v.as_object().unwrap_or_else(|| panic!("las tablas por nivel son un objeto: {v}")).iter().map(|(n, t)| (n.parse().unwrap_or_else(|_| panic!("nivel «{n}»")), tabla(t, objetos))).collect()
}

fn pieza_por_nivel(v: &Value) -> BTreeMap<u8, BTreeMap<u8, Mil>> {
    let numero = |k: &String| k.parse::<u8>().unwrap_or_else(|_| panic!("«{k}» no es un nivel ni un tier"));
    let objeto = |v: &Value| v.as_object().unwrap_or_else(|| panic!("la pieza de botín es un objeto: {v}")).clone();
    objeto(v).iter().map(|(n, tiers)| (numero(n), objeto(tiers).iter().map(|(t, p)| (numero(t), probabilidad(&serde_json::json!({ "probabilidad": p })))).collect())).collect()
}

fn de_combate(o: &Value, tier: Option<u8>, metales: &BTreeMap<String, Option<String>>, cifras: Cifras) -> DeCombate {
    let id = texto(o, "id");
    let metal = texto(o, "metal");
    let tecnologia = metales.get(&metal).unwrap_or_else(|| panic!("{id}: metal «{metal}» desconocido")).clone();
    let f = campo(o, "forja");
    let forja = (!f.is_null()).then(|| {
        assert!(matches!(tier, Some(2..=5)), "{id}: solo se forja en los tiers II a V");
        let calidad = lista(f, "calidad");
        let materiales = campo(f, "materiales").as_object().unwrap_or_else(|| panic!("{id}: los materiales son un objeto")).iter().map(|(r, c)| (r.clone(), c.as_i64().unwrap_or_else(|| panic!("{id}: «{r}» no es un entero")))).collect();
        Receta {
            plano: format!("plano_{}", entero(f, "plano")),
            crisoles: entero_corto(f, "crisoles"),
            materiales,
            calidad: (calidad[0].as_i64().expect("calidad mínima"), calidad[1].as_i64().expect("calidad máxima")),
        }
    });
    DeCombate { metal, tecnologia, cifras, forja }
}

fn ficha(o: &Value, metales: &BTreeMap<String, Option<String>>) -> Ficha {
    let tier = campo(o, "tier").as_u64().map(|t| t as u8);
    let combate = || campo(o, "combate");
    let tipo = match texto(o, "tipo").as_str() {
        "arma" => {
            let c = combate();
            Tipo::Arma { clase: texto(o, "clase"), combate: de_combate(o, tier, metales, Cifras::Arma { atributos: Atributos::de(campo(c, "atributos")), dano: PorDano::de(campo(c, "dano")), penetracion: PorDano::de(campo(c, "penetracion")) }) }
        }
        "armadura" => {
            let c = combate();
            let cifras = Cifras::Armadura { atributos: Atributos::de(campo(c, "atributos")), defensa: PorDano::de(campo(c, "defensa")), salud: entero(c, "salud") };
            Tipo::Armadura { hueco: Hueco::de_armadura(&texto(o, "hueco")), peso: Peso::desde_nombre(&texto(o, "tipoArmadura")), combate: de_combate(o, tier, metales, cifras) }
        }
        "montura" => Tipo::Montura,
        "material" => Tipo::Material,
        "vale" => Tipo::Vale(u8::try_from(entero(o, "dias")).unwrap_or_else(|_| panic!("{}: «dias» cabe en un byte", texto(o, "id")))),
        "consumible" => {
            let e = campo(o, "efecto");
            Tipo::Consumible(match (e.get("experienciaTropa"), e.get("experienciaHeroePct"), e.get("monturaDe")) {
                (Some(_), None, None) => Consumo::ExperienciaTropa(entero(e, "experienciaTropa")),
                (None, Some(_), None) => Consumo::ExperienciaHeroePct(entero(e, "experienciaHeroePct")),
                (None, None, Some(_)) => Consumo::MonturaDe(Vec::new()),
                _ => panic!("{}: el efecto lleva una sola cosa", texto(o, "id")),
            })
        }
        t => panic!("tipo de objeto «{t}» desconocido"),
    };
    let en_tienda = o.get("enTienda").is_none_or(|v| v.as_bool().unwrap_or_else(|| panic!("{}: «enTienda» es un sí o no", texto(o, "id"))));
    Ficha { tipo, tier, apilable: campo(o, "apilable").as_bool().expect("«apilable» es un sí o no"), precio: entero(o, "precio"), en_tienda }
}

impl Catalogo {
    pub fn cargar() -> Self {
        let (ob, cl, bo) = (bloque("OBJETOS"), bloque("CLASES_HEROE"), bloque("BOTIN_OBJETOS"));
        let metales: BTreeMap<String, Option<String>> =
            campo(&ob, "metales").as_object().expect("«metales» es un objeto").iter().map(|(m, t)| (m.clone(), t.as_str().map(str::to_owned))).collect();
        let mut objetos = BTreeMap::new();
        for o in lista(&ob, "objetos") {
            let id = texto(o, "id");
            assert!(objetos.insert(id.clone(), ficha(o, &metales)).is_none(), "el objeto «{id}» está dos veces");
        }
        for o in lista(&ob, "objetos") {
            if let Some(e) = o.get("efecto").filter(|e| e.get("monturaDe").is_some()) {
                let monturas = uno_de(e, "monturaDe", &objetos);
                objetos.get_mut(&texto(o, "id")).expect("recién cargada").tipo = Tipo::Consumible(Consumo::MonturaDe(monturas));
            }
        }
        for (id, f) in &objetos {
            if let Some(r) = f.de_combate().and_then(|c| c.forja.as_ref()) {
                for m in [&r.plano, &CRISOL.to_owned()] {
                    assert!(objetos.get(m).is_some_and(|p| p.apilable && p.tipo == Tipo::Material), "{id}: la forja pide «{m}», que no es un material apilable del catálogo");
                }
            }
        }
        let de_tier_1 = |pred: &dyn Fn(&Tipo) -> bool| -> Vec<&String> { objetos.iter().filter(|(_, f)| f.tier == Some(1) && pred(&f.tipo)).map(|(id, _)| id).collect() };
        let de_inicio = |pred: &dyn Fn(&Tipo) -> bool| -> Vec<&String> {
            objetos.iter().filter(|(_, f)| f.tier == Some(1) && f.de_combate().is_some_and(|c| c.metal == "inicio") && pred(&f.tipo)).map(|(id, _)| id).collect()
        };
        let monturas = de_tier_1(&|t| *t == Tipo::Montura);
        assert_eq!(monturas.len(), 1, "hay una sola montura de tier I, la de inicio");
        let montura = Pieza::del_catalogo(monturas[0]);
        let mut clases = BTreeMap::new();
        for c in lista(&cl, "clases") {
            let id = texto(c, "id");
            let armas = de_inicio(&|t| matches!(t, Tipo::Arma { clase, .. } if *clase == id));
            assert_eq!(armas.len(), 1, "la clase «{id}» tiene una sola arma de inicio (tier I)");
            let peso = Peso::desde_nombre(&texto(c, "armaduraInicial"));
            let pieza = |h: Hueco| {
                let p = de_inicio(&|t| matches!(t, Tipo::Armadura { hueco, peso: q, .. } if *hueco == h && *q == peso));
                assert_eq!(p.len(), 1, "la clase «{id}» tiene una sola pieza de inicio de {h:?} {peso:?}");
                Some(Pieza::del_catalogo(p[0]))
            };
            let inicial = Equipo { arma: Pieza::del_catalogo(armas[0]), casco: None, torso: pieza(Hueco::Torso), guantes: pieza(Hueco::Guantes), pantalones: pieza(Hueco::Pantalones), botas: pieza(Hueco::Botas), montura: Some(montura.clone()) };
            let armaduras = lista(c, "armaduras").iter().map(|p| Peso::desde_nombre(p.as_str().expect("un peso es un texto"))).collect();
            let clase = Clase { armaduras, atributos_base: Atributos::de(campo(c, "atributosBase")), armadura_inicial: peso, inicial };
            assert!(clases.insert(id.clone(), clase).is_none(), "la clase «{id}» está dos veces");
        }
        for (id, f) in &objetos {
            if let Tipo::Arma { clase, .. } = &f.tipo {
                assert!(clases.contains_key(clase), "el arma «{id}» nombra la clase «{clase}», que no existe");
            }
        }
        let botin = Botin {
            bandidos: por_nivel(campo(&bo, "bandidos"), &objetos),
            pieza_bandidos: pieza_por_nivel(campo(&bo, "piezaBandidos")),
            unity: tabla(campo(&bo, "unity"), &objetos),
            primer_encargo: tabla(campo(&bo, "primerEncargoDelDia"), &objetos),
            alijo: tabla(campo(&bo, "alijo"), &objetos),
        };
        let forja = ReglasForja::leer(campo(&ob, "forja"), &objetos);
        Catalogo {
            version_objetos: texto(&ob, "version"),
            version_clases: texto(&cl, "version"),
            venta_pct: entero(&ob, "ventaPct"),
            tienda_hasta_tier: entero_corto(&ob, "tiendaHastaTier"),
            casillas_mochila: entero_corto(&ob, "casillasMochila"),
            casillas_almacen: entero_corto(&ob, "casillasAlmacen"),
            metales,
            objetos,
            clases,
            botin,
            forja,
        }
    }
}

impl Default for Catalogo {
    fn default() -> Self {
        static CATALOGO: std::sync::OnceLock<Catalogo> = std::sync::OnceLock::new();
        CATALOGO.get_or_init(Catalogo::cargar).clone()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cifras(c: &Catalogo, id: &str) -> Vec<i64> {
        match &c.objetos[id].de_combate().unwrap_or_else(|| panic!("{id}")).cifras {
            Cifras::Armadura { atributos: a, defensa: d, salud } => vec![a.fuerza, a.destreza, a.armadura, a.vitalidad, d.perforante, d.cortante, d.contundente, *salud],
            Cifras::Arma { .. } => panic!("{id} es un arma"),
        }
    }

    #[test]
    fn el_juego_de_recluta_es_mejor_que_el_de_inicio_pieza_a_pieza_y_peor_que_el_de_cobre() {
        let c = Catalogo::cargar();
        for peso in ["ligera", "media", "pesada"] {
            let mut juego = [0; 8];
            let mut cobre = [0; 8];
            for h in ["torso", "casco", "pantalones", "guantes", "botas"] {
                let r = cifras(&c, &format!("{h}_{peso}_recluta"));
                assert!(c.objetos[&format!("{h}_{peso}_recluta")].en_tienda && c.objetos[&format!("{h}_{peso}_recluta")].tier == Some(1));
                if h != "casco" {
                    let i = cifras(&c, &format!("{h}_{peso}_inicio"));
                    assert!(r.iter().zip(&i).all(|(r, i)| r >= i) && r != i, "{h} {peso}: {r:?} frente a {i:?}");
                    assert!(!c.objetos[&format!("{h}_{peso}_inicio")].en_tienda);
                }
                juego.iter_mut().zip(&r).for_each(|(t, x)| *t += x);
                cobre.iter_mut().zip(cifras(&c, &format!("{h}_{peso}_cobre"))).for_each(|(t, x)| *t += x);
            }
            assert!(juego[..4].iter().sum::<i64>() < cobre[..4].iter().sum::<i64>() && juego[4..7].iter().sum::<i64>() < cobre[4..7].iter().sum::<i64>() && juego[7] < cobre[7], "{peso}");
        }
    }

    #[test]
    fn el_catalogo_tiene_30_armas_102_armaduras_y_5_monturas() {
        let c = Catalogo::cargar();
        let cuenta = |p: &dyn Fn(&Tipo) -> bool| c.objetos.values().filter(|f| p(&f.tipo)).count();
        assert_eq!(cuenta(&|t| matches!(t, Tipo::Arma { .. })), 30);
        assert_eq!(cuenta(&|t| matches!(t, Tipo::Armadura { .. })), 102, "87 y las 15 del juego de recluta (2026-11-19)");
        assert_eq!(cuenta(&|t| *t == Tipo::Montura), 5);
        assert_eq!(cuenta(&|t| *t == Tipo::Material), 5, "el crisol y los planos II a V");
        assert_eq!(cuenta(&|t| matches!(t, Tipo::Consumible(_))), 9, "ocho medallas y el cofre");
        assert_eq!(c.objetos["vale_contrato_7d"].tipo, Tipo::Vale(7));
        assert_eq!(cuenta(&|t| matches!(t, Tipo::Vale(_))), 1, "el vale de contrato de 7 días");
        assert_eq!(c.clases.len(), 5);
        assert_eq!((c.metales.len(), &c.metales["inicio"], c.metales["acero"].as_deref()), (8, &None, Some("acero_templado")), "el de inicio no pide tecnología");
        assert_eq!((c.venta_pct, c.tienda_hasta_tier, c.casillas_mochila, c.casillas_almacen), (50, 2, 72, 144));
        let f = &c.forja;
        assert_eq!((f.impuesto_por_tier.values().copied().collect::<Vec<_>>(), &f.recargos_pct[..], f.recargo_inicial_pct), (vec![100, 175, 250, 350], &[0, 100, 200, 500][..], 100));
        assert_eq!(f.era_por_tier.iter().map(|(&t, &e)| (t, e)).collect::<Vec<_>>(), [(3, 3), (4, 4), (5, 5)], "del tier III al V, su Era; el II no pide");
        assert_eq!((c.version_objetos.as_str(), c.version_clases.as_str()), ("bronzeage-objetos-2", "bronzeage-clases-1"), "cada bloque lleva su versión");
    }

    #[test]
    fn la_ficha_lleva_la_tecnologia_de_su_metal_sus_cifras_y_su_receta() {
        let c = Catalogo::cargar();
        let coraza = &c.objetos["torso_pesada_bronce"];
        assert_eq!((coraza.tier, coraza.precio, coraza.apilable), (Some(4), 2250, false));
        let Tipo::Armadura { hueco: Hueco::Torso, peso: Peso::Pesada, combate } = &coraza.tipo else { panic!("es un torso pesado") };
        assert_eq!(combate.tecnologia.as_deref(), Some("aleacion_bronce"));
        assert_eq!(combate.cifras, Cifras::Armadura { atributos: Atributos { fuerza: 1, destreza: 0, armadura: 8, vitalidad: 6 }, defensa: PorDano { perforante: 14, cortante: 14, contundente: 8 }, salud: 948 });
        let r = combate.forja.as_ref().expect("se forja");
        assert_eq!((r.plano.as_str(), r.crisoles, r.calidad), ("plano_4", 4, (90, 110)));
        assert_eq!(r.materiales, vec![("cueroCurtido".to_owned(), 4), ("lingoteBronce".to_owned(), 9)]);
        let lanza = &c.objetos["lanza_escudo_redondo_inicio"];
        let Tipo::Arma { clase, combate } = &lanza.tipo else { panic!("es un arma") };
        assert_eq!((clase.as_str(), &combate.tecnologia, &combate.forja), ("lanza_escudo_redondo", &None, &None), "la de inicio no pide tecnología ni se forja");
        assert_eq!(combate.cifras, Cifras::Arma { atributos: Atributos { armadura: 2, ..Atributos::default() }, dano: PorDano { perforante: 71, cortante: 0, contundente: 20 }, penetracion: PorDano { perforante: 2, cortante: 0, contundente: 2 } });
    }

    #[test]
    fn las_probabilidades_pasan_a_millonesimas() {
        let c = Catalogo::cargar();
        assert_eq!(c.botin.unity.0[5], Entrada::Fija { objeto: "plano_5".into(), cantidad: 1, probabilidad: 2_000, solo_si_gana: false }, "0,002 en millonésimas");
        let planos: Vec<_> = c.botin.alijo.0.iter().map(|Entrada::Fija { objeto, probabilidad, .. }| (objeto.as_str(), *probabilidad)).filter(|(o, _)| o.starts_with("plano")).collect();
        assert_eq!(planos, [("plano_2", 100_000), ("plano_3", 50_000), ("plano_4", 10_000), ("plano_5", 2_500)], "el alijo da cada plano por su lado");
        let bandidos3: Vec<_> = c.botin.bandidos[&3].0.iter().map(|Entrada::Fija { objeto, probabilidad, .. }| (objeto.as_str(), *probabilidad)).filter(|(o, _)| o.starts_with("plano")).collect();
        assert_eq!(bandidos3, [("plano_2", 100_000), ("plano_3", 50_000), ("plano_4", 10_000), ("plano_5", 2_500)]);
        assert_eq!(c.objetos["cofre_monturas"].tipo, Tipo::Consumible(Consumo::MonturaDe(vec![("montura_escita".into(), 700_000), ("montura_tesalia".into(), 250_000), ("montura_nisea".into(), 50_000)])));
        assert_eq!(c.botin.bandidos.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn cada_clase_lleva_su_base_sus_armaduras_y_su_equipo_inicial() {
        let c = Catalogo::cargar();
        let dagas = &c.clases["dagas"];
        assert_eq!(dagas.atributos_base, Atributos { fuerza: 3, destreza: 5, armadura: 0, vitalidad: 2 });
        assert_eq!(dagas.armaduras, [Peso::Ligera].into());
        assert_eq!(c.clases["espada_escudo_mediano"].armaduras, [Peso::Media, Peso::Pesada].into());
        for (id, clase) in &c.clases {
            let b = clase.atributos_base;
            assert_eq!(b.fuerza + b.destreza + b.armadura + b.vitalidad, 10, "{id}: todas suman 10 (Objetos_Del_Heroe §2)");
        }
    }

    #[test]
    fn la_calidad_redondea_al_mas_cercano() {
        assert_eq!((por_calidad(71, 90), por_calidad(71, 110), por_calidad(5, 90), por_calidad(5, 110), por_calidad(0, 110)), (64, 78, 5, 6, 0));
    }

    #[test]
    fn el_equipo_nunca_se_apila_y_hay_una_montura_por_tier() {
        let cat = Catalogo::cargar();
        let mut tiers = std::collections::BTreeSet::new();
        for (id, f) in &cat.objetos {
            if matches!(f.tipo, Tipo::Arma { .. } | Tipo::Armadura { .. } | Tipo::Montura) {
                assert!(!f.apilable, "{id}");
            }
            if f.tipo == Tipo::Montura {
                assert!(tiers.insert(f.tier), "{id}");
            }
        }
        assert_eq!(tiers.len(), 5);
    }
}

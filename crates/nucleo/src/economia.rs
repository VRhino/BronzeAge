pub const MADERA_MINIMA_POTENCIAL: Mil = 3_000;

use asentamiento::asentamiento::{Gratuito, Sitios, Urbano};
use asentamiento::catalogo::Tipo;
use asentamiento::edificio::Fuente;
use asentamiento::produccion::Fuentes;
use base::{Instante, Mil, Punto, MS_POR_MINUTO};
use mundo::Mundo;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use territorio::{Disco, Parcela};

use crate::estado::Asentamiento;
use crate::urbanismo::{Urbanismo, Urbe};

const CELDA: i64 = 10_000;
pub const REGENERA_MINERAL_MIN: i64 = 10;

pub(crate) struct Rejilla {
    columnas: i64,
    filas: i64,
    celdas: Vec<Vec<u32>>,
}

impl Rejilla {
    pub(crate) fn nueva(ancho: i64, alto: i64, puntos: impl Iterator<Item = (u32, Punto)>) -> Self {
        let (columnas, filas) = (ancho / CELDA + 1, alto / CELDA + 1);
        let mut celdas = vec![Vec::new(); (columnas * filas) as usize];
        for (id, p) in puntos {
            let (c, f) = ((p.x / CELDA).clamp(0, columnas - 1), (p.y / CELDA).clamp(0, filas - 1));
            celdas[(f * columnas + c) as usize].push(id);
        }
        Self { columnas, filas, celdas }
    }

    pub(crate) fn en_disco(&self, centro: Punto, radio: Mil, posicion: impl Fn(u32) -> Punto) -> Vec<u32> {
        let celda = |v: i64, n: i64| v.div_euclid(CELDA).clamp(0, n - 1);
        let (c0, c1) = (celda(centro.x - radio, self.columnas), celda(centro.x + radio, self.columnas));
        let (f0, f1) = (celda(centro.y - radio, self.filas), celda(centro.y + radio, self.filas));
        let mut v = Vec::new();
        for f in f0..=f1 {
            for c in c0..=c1 {
                v.extend(self.celdas[(f * self.columnas + c) as usize].iter().copied().filter(|&id| posicion(id).dist2(centro) <= (radio as i128).pow(2)));
            }
        }
        v.sort_unstable();
        v
    }
}

pub struct NodoMapa {
    pub pos: Punto,
    pub tipo: Tipo,
    pub inicial: Mil,
}

pub fn posicion_de_pueblo(nodos: &[NodoMapa], p: &asentamiento::pueblos::Pueblo) -> Option<Punto> {
    match p.sitio {
        asentamiento::pueblos::Sitio::Nodo(n) => nodos.get(n as usize).map(|x| x.pos),
        asentamiento::pueblos::Sitio::Punto { pos, .. } => Some(pos),
    }
}

pub struct Mapa {
    pub nodos: Vec<NodoMapa>,
    pub parcelas: Vec<Parcela>,
    pub densidad_ppm: Vec<i64>,
    pub campamentos: Vec<Punto>,
    pub ancho: i64,
    pub alto: i64,
    rej_parcelas: Rejilla,
    rej_piedra: Rejilla,
    rej_minerales: Rejilla,
}

macro_rules! pt {
    ($o:expr) => {
        $o.as_ref().map(|p| Punto::new(p.x, p.y)).unwrap_or_default()
    };
}

impl Mapa {
    pub fn de(m: &Mundo) -> Arc<Mapa> {
        let masas: std::collections::BTreeMap<&str, usize> = m.bosques().iter().enumerate().map(|(i, b)| (b.id.as_str(), i)).collect();
        let parcelas: Vec<Parcela> = m.parcelas().iter().map(|p| Parcela { bosque: masas[p.bosque_id.as_str()] as u32, centro: pt!(p.centro), densidad: p.densidad_milesimas }).collect();
        let nodos: Vec<NodoMapa> = m
            .nodos()
            .iter()
            .filter_map(|n| {
                let tipo = match n.tipo.as_str() {
                    "piedra" => Tipo::Cantera,
                    "oro" => Tipo::Mina,
                    "cobre" => Tipo::MinaCobre,
                    "estano" => Tipo::MinaEstano,
                    "hierro" => Tipo::MinaHierro,
                    _ => return None,
                };
                Some(NodoMapa { pos: pt!(n.posicion), tipo, inicial: n.cantidad_inicial })
            })
            .collect();
        let (ancho, alto) = m.tamano();
        Self::nuevo(nodos, parcelas, m.campamentos().iter().map(|c| pt!(c.posicion)).collect(), ancho, alto)
    }

    pub fn nuevo(nodos: Vec<NodoMapa>, parcelas: Vec<Parcela>, campamentos: Vec<Punto>, ancho: i64, alto: i64) -> Arc<Mapa> {
        let densidad_ppm = parcelas.iter().map(|p| p.densidad as i64 * 1000).collect();
        let de_tipo = |t: Tipo| nodos.iter().enumerate().filter(move |(_, n)| n.tipo == t).map(|(i, n)| (i as u32, n.pos)).collect::<Vec<_>>();
        let rej_piedra = Rejilla::nueva(ancho, alto, de_tipo(Tipo::Cantera).into_iter());
        let minerales = nodos.iter().enumerate().filter(|(_, n)| n.tipo.es_de_pueblo() && n.tipo != Tipo::Cantera).map(|(i, n)| (i as u32, n.pos));
        let rej_minerales = Rejilla::nueva(ancho, alto, minerales);
        let rej_parcelas = Rejilla::nueva(ancho, alto, parcelas.iter().enumerate().map(|(i, p)| (i as u32, p.centro)));
        Arc::new(Mapa { nodos, parcelas, densidad_ppm, campamentos, ancho, alto, rej_parcelas, rej_piedra, rej_minerales })
    }

    pub fn parcelas_en(&self, centro: Punto, radio: Mil) -> Vec<u32> {
        self.rej_parcelas.en_disco(centro, radio, |i| self.parcelas[i as usize].centro)
    }

    pub fn piedra_en(&self, centro: Punto, radio: Mil) -> Vec<u32> {
        self.rej_piedra.en_disco(centro, radio, |i| self.nodos[i as usize].pos)
    }

    pub fn minerales_en(&self, centro: Punto, radio: Mil) -> Vec<u32> {
        self.rej_minerales.en_disco(centro, radio, |i| self.nodos[i as usize].pos)
    }

    pub(crate) fn parcela(&self, centro: Punto, radio: Mil, libre: &dyn Fn(u32) -> bool, en_zona: &dyn Fn(Punto) -> bool) -> Option<u32> {
        let mut locales = self.parcelas_en(centro, radio);
        locales.sort_unstable();
        let ps: Vec<Parcela> = locales.iter().map(|&g| self.parcelas[g as usize]).collect();
        let r2 = (radio as i128).pow(2);
        territorio::elegir_parcela(&ps, centro, |i| libre(locales[i as usize]), |c| c.dist2(centro) <= r2 && en_zona(c)).map(|i| locales[i as usize])
    }

    pub fn proponer(
        &self,
        tipo: Tipo,
        centro: Punto,
        radio: Mil,
        parcela_libre: &dyn Fn(u32) -> bool,
        en_zona: &dyn Fn(Punto) -> bool,
    ) -> Option<Option<Fuente>> {
        match tipo {
            Tipo::Lenera => self.parcela(centro, radio, parcela_libre, en_zona).map(|p| Some(Fuente::Parcela(p))),
            Tipo::Cantera | Tipo::Mina | Tipo::MinaCobre | Tipo::MinaEstano | Tipo::MinaHierro => None,
            _ => Some(None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StockNodo {
    pub stock: Mil,
    pub vacio_desde: Option<Instante>,
}

pub fn regeneracion_ms() -> i64 {
    MS_POR_MINUTO * REGENERA_MINERAL_MIN
}

impl StockNodo {
    pub fn nuevo(inicial: Mil) -> Self {
        Self { stock: inicial, vacio_desde: None }
    }

    pub fn extraer(&mut self, inicial: Mil, regenera_ms: i64, ahora: Instante, pedido: Mil) -> (Mil, bool) {
        if self.stock == 0 {
            match self.vacio_desde {
                Some(desde) if ahora - desde >= regenera_ms => {
                    self.stock = inicial;
                    self.vacio_desde = None;
                }
                _ => return (0, false),
            }
        }
        let sale = pedido.min(self.stock);
        self.stock -= sale;
        let agotado = self.stock == 0;
        if agotado {
            self.vacio_desde = Some(ahora);
        }
        (sale, agotado)
    }
}

pub(crate) struct FuentesMundo<'a> {
    pub mapa: &'a Mapa,
    pub nodos: &'a mut BTreeMap<u32, StockNodo>,
    pub ahora: Instante,
    pub catalogo: &'a asentamiento::catalogo::Catalogo,
    pub contado: [Mil; tecnologia::Contador::N],
    pub agotados: Vec<u32>,
    pub regenerados: Vec<u32>,
}

impl Fuentes for FuentesMundo<'_> {
    fn densidad_parcela(&self, parcela: u32) -> i64 {
        self.mapa.densidad_ppm.get(parcela as usize).copied().unwrap_or(0)
    }

    fn extraer(&mut self, nodo: u32, pedido: Mil) -> Mil {
        let Some(n) = self.mapa.nodos.get(nodo as usize) else { return 0 };
        let stock = self.nodos.entry(nodo).or_insert_with(|| StockNodo::nuevo(n.inicial));
        let vacio = stock.stock == 0;
        let (salido, agotado) = stock.extraer(n.inicial, regeneracion_ms(), self.ahora, pedido);
        if vacio && salido > 0 {
            self.regenerados.push(nodo);
        }
        if agotado {
            self.agotados.push(nodo);
        }
        if let Some(c) = self.catalogo.tipo(n.tipo).produccion.and_then(|(r, _)| tecnologia::contador::de_extraccion(r)) {
            self.contado[c.indice()] += salido;
        }
        salido
    }

    fn fabricado(&mut self, recurso: asentamiento::Recurso, cantidad: Mil) {
        for c in tecnologia::contador::de_fabricacion(recurso) {
            self.contado[c.indice()] += cantidad;
        }
    }
}

pub(crate) struct SitiosPlaza<'a> {
    pub mapa: &'a Mapa,
    pub id: u64,
    pub yo: Disco,
    pub parcelas: &'a mut BTreeSet<u32>,
    pub urbe: &'a mut Urbe,
    pub urbanismo: &'a Urbanismo,
    pub parcelas_ocupadas: &'a mut BTreeMap<u32, u64>,
    pub otras: &'a BTreeMap<u64, Asentamiento>,
    pub contactos: &'a BTreeSet<(u64, u64)>,
    pub vecinos: OnceCell<Vec<Disco>>,
}

impl SitiosPlaza<'_> {
    fn vecinos(&self) -> &[Disco] {
        self.vecinos.get_or_init(|| {
            let id = self.id;
            self.contactos
                .iter()
                .filter_map(|&(a, b)| if a == id { Some(b) } else { (b == id).then_some(a) })
                .filter_map(|o| self.otras.get(&o))
                .map(|o| Disco { centro: o.posicion, radio: o.radio, faccion: o.faccion })
                .collect()
        })
    }
}

impl Sitios for SitiosPlaza<'_> {
    fn proponer(&mut self, tipo: Tipo, u: &Urbano, ids: &mut u32, anclas: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
        let yo = self.yo;
        let ligado = matches!(tipo, Tipo::Lenera | Tipo::Cantera);
        let vecinos: &[Disco] = if ligado { self.vecinos() } else { &[] };
        let po = &*self.parcelas_ocupadas;
        let fuente = self.mapa.proponer(tipo, yo.centro, yo.radio, &|i| !po.contains_key(&i), &|c| territorio::en_zona(c, &yo, vecinos))?;
        let (cabe, nuevas) = self.urbe.proponer(self.urbanismo, tipo, u, ids);
        anclas.extend(nuevas);
        cabe.then_some(fuente)
    }

    fn tomar(&mut self, id: u32, tipo: Tipo, fuente: Option<Fuente>, u: &Urbano, ids: &mut u32) -> Option<Vec<Gratuito>> {
        let gratuitos = self.urbe.tomar(self.urbanismo, id, tipo, u, ids)?;
        match fuente {
            Some(Fuente::Parcela(p)) => {
                self.parcelas_ocupadas.insert(p, self.id);
                self.parcelas.insert(p);
            }
            None => {}
        }
        Some(gratuitos)
    }

    fn puestos_de_mercado(&mut self, nivel: u8, u: &Urbano, ids: &mut u32) -> Vec<Gratuito> {
        self.urbe.puestos(self.urbanismo, nivel, u, ids)
    }

    fn falta_nivel(&self, tipo: Tipo, u: &Urbano) -> bool {
        self.urbe.falta_nivel(self.urbanismo, tipo, u)
    }

    fn hueco_al_mejorar(&mut self, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        self.urbe.hueco_al_mejorar(self.urbanismo, id, tipo, nivel, u)
    }

    fn reubicar(&mut self, id: u32, tipo: Tipo, nivel: u8, u: &Urbano) -> bool {
        self.urbe.reubicar(self.urbanismo, id, tipo, nivel, u)
    }

    fn reclasificar_torres(&mut self, celdas: &mut [trazado::CeldaMuro], nivel: u8, p: &trazado::ParametrosMuralla) {
        self.urbe.reclasificar_torres(celdas, nivel, p);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_extraccion_anota_el_nodo_que_se_agota_y_el_que_se_regenera() {
        let mapa = Mapa::nuevo(vec![NodoMapa { pos: Punto::new(0, 0), tipo: Tipo::Cantera, inicial: 10_000 }], vec![], vec![], 100_000, 100_000);
        let catalogo = asentamiento::Reglas::cargar().catalogo;
        let mut nodos = BTreeMap::new();
        let mut paso = |ahora: Instante, pedido: Mil| {
            let mut f = FuentesMundo { mapa: &mapa, nodos: &mut nodos, ahora, catalogo: &catalogo, contado: [0; tecnologia::Contador::N], agotados: vec![], regenerados: vec![] };
            let salido = f.extraer(0, pedido);
            (salido, f.agotados, f.regenerados)
        };
        assert_eq!(paso(0, 6_000), (6_000, vec![], vec![]));
        assert_eq!(paso(MS_POR_MINUTO, 6_000), (4_000, vec![0], vec![]), "se agota con lo que quedaba");
        assert_eq!(paso(2 * MS_POR_MINUTO, 6_000), (0, vec![], vec![]), "vacío durante su cooldown: nada que anotar");
        let vuelve = MS_POR_MINUTO + regeneracion_ms();
        assert_eq!(paso(vuelve, 6_000), (6_000, vec![], vec![0]), "pasado el cooldown vuelve entero y se anota");
        assert_eq!(paso(vuelve + MS_POR_MINUTO, 10_000), (4_000, vec![0], vec![]));
    }
}

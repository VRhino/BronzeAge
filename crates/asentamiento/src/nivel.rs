use crate::catalogo::Tipo;
use crate::datos::mil;
use crate::edificio::{Edificio, Edificios};
use crate::recurso::{Costo, Recurso};
use base::Mil;
use serde_json::Value;
use std::collections::BTreeMap;

pub const MARGEN_VIVIENDAS: u32 = 2;

#[derive(Clone, Debug, Default)]
pub struct Requisito {
    pub poblacion: i64,
    pub pesants: i64,
    pub artesanos: i64,
    pub edificios: Vec<Tipo>,
    pub edificios_minimo: Option<usize>,
    pub recinto_nivel_minimo: Option<u32>,
    pub nivel_interno_minimo: BTreeMap<Tipo, u8>,
    pub con_nivel: BTreeMap<Tipo, u8>,
    pub pueblos: u32,
}

#[derive(Clone, Debug)]
pub struct CostoAscenso {
    pub costo: Costo,
    pub obra_minutos: i64,
}

#[derive(Clone, Debug)]
pub struct ReglasNivel {
    pub nivel_maximo: u32,
    pub requisitos: BTreeMap<u32, Requisito>,
    pub techo_poblacion: BTreeMap<u32, Mil>,
    pub ascenso: BTreeMap<u32, CostoAscenso>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falta {
    Poblacion,
    Edificios,
    Pueblo,
}

impl ReglasNivel {
    pub fn de(nivel: &Value, ascenso: &Value) -> Self {
        let por_nivel = |v: &Value| -> Vec<(u32, Value)> { v.as_object().expect("objeto por nivel").iter().map(|(k, x)| (k.parse().expect("nivel"), x.clone())).collect() };
        let niveles = |v: &Value| -> BTreeMap<Tipo, u8> { v.as_object().map(|o| o.iter().filter_map(|(k, x)| Some((Tipo::desde_nombre(k)?, x.as_f64()? as u8))).collect()).unwrap_or_default() };
        let tipos = |v: &Value| -> Vec<Tipo> { v.as_array().map(|a| a.iter().filter_map(|x| Tipo::desde_nombre(x.as_str()?)).collect()).unwrap_or_default() };
        let requisitos = por_nivel(&nivel["requisitos"])
            .into_iter()
            .map(|(n, v)| {
                let r = Requisito {
                    poblacion: v["poblacion"].as_f64().unwrap_or(0.0) as i64,
                    pesants: v["pesants"].as_f64().unwrap_or(0.0) as i64,
                    artesanos: v["artesanos"].as_f64().unwrap_or(0.0) as i64,
                    edificios: tipos(&v["edificios"]),
                    edificios_minimo: v["edificiosMinimo"].as_f64().map(|x| x as usize),
                    recinto_nivel_minimo: v["recintoCompletoNivelMinimo"].as_f64().map(|x| x as u32),
                    nivel_interno_minimo: niveles(&v["nivelInternoMinimo"]),
                    con_nivel: niveles(&v["edificiosConNivel"]),
                    pueblos: v["pueblosActivos"].as_f64().unwrap_or(0.0) as u32,
                };
                (n, r)
            })
            .collect();
        let costo = |v: &Value| -> Costo { v.as_object().expect("costo").iter().map(|(k, x)| (Recurso::desde_nombre(k).expect("recurso"), mil(x.as_f64().expect("cantidad")))).collect() };
        ReglasNivel {
            nivel_maximo: nivel["nivelMaximo"].as_f64().expect("nivelMaximo") as u32,
            requisitos,
            techo_poblacion: por_nivel(&nivel["techoPoblacion"]).into_iter().map(|(n, v)| (n, mil(v.as_f64().expect("techo")))).collect(),
            ascenso: por_nivel(&ascenso["porNivelObjetivo"])
                .into_iter()
                .map(|(n, v)| (n, CostoAscenso { costo: costo(&v["costo"]), obra_minutos: v["obraMinutos"].as_f64().expect("obraMinutos") as i64 }))
                .collect(),
        }
    }

    pub fn techo(&self, nivel: u32) -> Mil {
        self.techo_poblacion.get(&nivel).copied().unwrap_or(0)
    }

    pub fn gates(&self, objetivo: u32, edificios: &[Edificio], (pesants, artesanos, nobleza): (i64, i64, i64), recinto_nivel: u32, pueblos: u32) -> Option<Vec<Falta>> {
        let req = self.requisitos.get(&objetivo)?;
        let mut faltas = vec![];
        if pesants + artesanos + nobleza < req.poblacion || pesants < req.pesants || artesanos < req.artesanos {
            faltas.push(Falta::Poblacion);
        }
        let construidos = req.edificios.iter().filter(|&&t| edificios.hay_activo_con_nivel(t, req.nivel_interno_minimo.get(&t).copied().unwrap_or(1))).count();
        let cumple_recinto = req.recinto_nivel_minimo.map_or(true, |m| recinto_nivel >= m);
        let cumple_con_nivel = req.con_nivel.iter().all(|(&t, &n)| edificios.hay_activo_con_nivel(t, n));
        if construidos < req.edificios_minimo.unwrap_or(req.edificios.len()) || !cumple_recinto || !cumple_con_nivel {
            faltas.push(Falta::Edificios);
        }
        if pueblos < req.pueblos {
            faltas.push(Falta::Pueblo);
        }
        Some(faltas)
    }

    pub fn maximo_viviendas(&self, nivel: u32, capacidad_pesants: i64, capacidad_artesanos: i64) -> u32 {
        let techo_alcanza = |hab: i64, cap: i64| if cap <= 0 { 0 } else { (hab + cap - 1) / cap };
        match self.requisitos.get(&(nivel + 1)) {
            Some(r) => techo_alcanza(r.pesants.max(r.poblacion), capacidad_pesants).max(techo_alcanza(r.artesanos, capacidad_artesanos)) as u32 + MARGEN_VIVIENDAS,
            None => techo_alcanza(self.techo(nivel) / 1000, capacidad_pesants) as u32,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;
    use crate::edificio::Estado;

    fn activos(tipos: &[(Tipo, u8)]) -> Vec<Edificio> {
        tipos
            .iter()
            .enumerate()
            .map(|(i, &(t, n))| {
                let mut e = Edificio::nuevo(i as u32, t, Estado::Activo);
                e.nivel_interno = n;
                e
            })
            .collect()
    }

    #[test]
    fn requisitos_techos_y_costes_de_ascenso_son_los_del_canon() {
        let r = Reglas::cargar().nivel;
        assert_eq!((r.requisitos[&2].poblacion, r.requisitos[&3].artesanos, r.requisitos[&4].recinto_nivel_minimo), (400, 800, Some(2)));
        assert_eq!([2, 3, 4, 5].map(|n| (r.requisitos[&n].poblacion, r.requisitos[&n].pesants, r.requisitos[&n].artesanos)), [(400, 0, 0), (0, 1_000, 800), (0, 2_000, 1_600), (0, 4_000, 3_200)]);
        assert_eq!([1, 2, 3, 4, 5].map(|n| r.techo(n)), [600_000, 3_000_000, 12_000_000, 24_000_000, 40_000_000]);
        let a2 = &r.ascenso[&2];
        assert_eq!((a2.obra_minutos, a2.costo.clone()), (30, vec![(Recurso::Madera, 600_000), (Recurso::Oro, 150_000), (Recurso::Piedra, 400_000)]));
        assert_eq!([3, 4, 5].map(|n| r.ascenso[&n].obra_minutos), [360, 1_440, 4_320]);
        let a5 = &r.ascenso[&5].costo;
        for bien in [Recurso::Vino, Recurso::Cerveza, Recurso::Aceite, Recurso::AceiteSesamo] {
            assert!(a5.contains(&(bien, 1_000_000)), "{bien:?}");
        }
        assert_eq!(a5.len(), 7, "con la madera, la piedra y el oro de siempre");
    }

    #[test]
    fn el_nivel_2_pide_400_pesants_una_lenera_y_dos_pueblos_activos() {
        let r = Reglas::cargar().nivel;
        let uno = activos(&[(Tipo::Cantera, 1), (Tipo::Corral, 1), (Tipo::Mina, 1), (Tipo::Granja, 1)]);
        assert_eq!(r.gates(2, &uno, (400, 0, 0), 0, 2), Some(vec![Falta::Edificios]), "sin Leñera no se sube");
        let dos = activos(&[(Tipo::Lenera, 1)]);
        assert_eq!(r.gates(2, &dos, (400, 0, 0), 0, 2), Some(vec![]));
        assert_eq!(r.gates(2, &dos, (400, 0, 0), 0, 1), Some(vec![Falta::Pueblo]), "con un solo pueblo no basta");
        assert_eq!(r.gates(2, &dos, (400, 0, 0), 0, 0), Some(vec![Falta::Pueblo]));
        assert_eq!(r.gates(2, &dos, (399, 0, 0), 0, 2), Some(vec![Falta::Poblacion]));
        assert_eq!(r.gates(2, &dos, (180, 220, 0), 0, 2), Some(vec![]), "cuenta toda la población: los artesanos de los talleres de la plaza 1 también");
        assert_eq!(r.gates(9, &dos, (0, 0, 0), 0, 0), None);
        assert_eq!(r.requisitos[&3].pueblos, 0, "solo el nivel 2 pide el pueblo");
    }

    #[test]
    fn el_nivel_4_pide_un_recinto_de_piedra_y_el_5_el_palacio_a_nivel_3() {
        let r = Reglas::cargar().nivel;
        let e = activos(&[(Tipo::SalaConsejo, 1)]);
        assert_eq!(r.gates(4, &e, (2000, 1600, 0), 1, 0), Some(vec![Falta::Edificios]), "la empalizada (nivel 1) no basta");
        assert_eq!(r.gates(4, &e, (2000, 1600, 0), 2, 0), Some(vec![]));
        let p = activos(&[(Tipo::Palacio, 2)]);
        assert_eq!(r.gates(5, &p, (4000, 3200, 0), 0, 0), Some(vec![Falta::Edificios]));
        assert_eq!(r.gates(5, &activos(&[(Tipo::Palacio, 3)]), (4000, 3200, 0), 0, 0), Some(vec![]));
    }

    #[test]
    fn el_tope_de_viviendas_sale_del_nivel_siguiente() {
        let r = Reglas::cargar().nivel;
        assert_eq!(r.maximo_viviendas(1, 15, 10), 27 + MARGEN_VIVIENDAS);
        assert_eq!(r.maximo_viviendas(2, 15, 10), 80 + MARGEN_VIVIENDAS, "cupo de 820 artesanos para un requisito de 800");
        assert_eq!(r.maximo_viviendas(5, 15, 10), 2667, "en el nivel máximo no hay margen: solo llenan el techo");
    }
}

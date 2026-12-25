use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camino {
    pub puntos: Vec<Punto>,
    pub costes: Vec<i64>,
    pub nodos: Vec<u32>,
    pub espaciado: i64,
}

impl Camino {
    pub fn coste_total(&self) -> i64 {
        self.costes.iter().sum()
    }

    pub fn a_plan(&self, salida: Instante, velocidad: Mil, generacion: u32) -> Plan {
        a_plan_por_minuto(&self.puntos, &self.costes, self.espaciado, salida, velocidad.max(1).saturating_mul(60), generacion)
    }

    pub fn hasta_el_contorno_desde(mut self, k: usize, centro: Punto, radio: Mil) -> Camino {
        let resto = Camino { puntos: self.puntos.split_off(k), costes: self.costes.split_off(k.min(self.costes.len())), nodos: vec![], espaciado: self.espaciado }.hasta_el_contorno(centro, radio);
        self.puntos.extend(resto.puntos);
        self.costes.extend(resto.costes);
        self
    }

    pub fn hasta_el_contorno(mut self, centro: Punto, radio: Mil) -> Camino {
        let dentro = |p: Punto| p.dist2(centro) <= (radio as i128) * (radio as i128);
        let Some(&origen) = self.puntos.first() else { return self };
        if dentro(origen) {
            return Camino { puntos: vec![origen], costes: vec![], nodos: vec![], espaciado: self.espaciado };
        }
        let en_tramo = |a: Punto, b: Punto, f: i64| Punto::new(a.x + ((b.x - a.x) as i128 * f as i128 / UNO as i128) as i64, a.y + ((b.y - a.y) as i128 * f as i128 / UNO as i128) as i64);
        let mas_cerca = |a: Punto, b: Punto| {
            let largo2 = b.dist2(a).max(1);
            let f = ((centro.x - a.x) as i128 * (b.x - a.x) as i128 + (centro.y - a.y) as i128 * (b.y - a.y) as i128) * UNO as i128 / largo2;
            Some(f.clamp(0, UNO as i128) as i64).filter(|&f| dentro(en_tramo(a, b, f)))
        };
        let Some((k, cerca)) = (0..self.puntos.len().saturating_sub(1)).find_map(|k| Some((k, mas_cerca(self.puntos[k], self.puntos[k + 1])?))) else { return self };
        let (a, b) = (self.puntos[k], self.puntos[k + 1]);
        let en = |f: i64| en_tramo(a, b, f);
        let (mut fuera, mut entra) = (0i64, cerca);
        while entra - fuera > 1 {
            let m = (fuera + entra) / 2;
            if dentro(en(m)) { entra = m } else { fuera = m }
        }
        let corte = en(entra);
        let coste = (self.costes.get(k).copied().unwrap_or(0) as i128 * entra as i128 / UNO as i128) as i64;
        self.puntos.truncate(k + 1);
        self.costes.truncate(k);
        if corte != a {
            self.puntos.push(corte);
            self.costes.push(coste);
        }
        self.nodos.truncate(k);
        self
    }
}

pub fn a_plan_por_minuto(puntos: &[Punto], costes: &[i64], espaciado: i64, salida: Instante, velocidad: Mil, generacion: u32) -> Plan {
    debug_assert!(costes.len() + 1 >= puntos.len(), "falta el coste de algún tramo");
    let v = velocidad.max(1) as i128;
    let por_milesima = (MS_POR_MINUTO / 1000) as i128;
    let mut acum: i128 = 0;
    let mut vertices = Vec::with_capacity(puntos.len());
    for (i, &p) in puntos.iter().enumerate() {
        if i > 0 {
            acum += costes.get(i - 1).copied().unwrap_or(0) as i128;
        }
        let ms = (acum * espaciado as i128 * por_milesima + v / 2) / v;
        vertices.push(Vertice { p, en: salida + ms as Instante });
    }
    Plan::nuevo(generacion, vertices)
}

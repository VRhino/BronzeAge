use crate::agua::Agua;
use crate::azar::sorteo_corto;
use crate::ciudad::{idx, Ciudad};
use crate::geom::{Celda, Lado, Rect};
use crate::tipos::Categoria;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eje {
    NorteSur,
    EsteOeste,
}

impl Eje {
    pub fn de_secano(semilla: u64) -> Eje {
        match civico_de_secano(semilla) {
            Lado::Norte | Lado::Sur => Eje::EsteOeste,
            Lado::Este | Lado::Oeste => Eje::NorteSur,
        }
    }
}

fn civico_de_secano(semilla: u64) -> Lado {
    Lado::TODOS[sorteo_corto(semilla, "avenida-que-falta", &[], 4) as usize]
}

const PLAZA_MAYOR: Rect = Rect::new(-3, 0, 6, 3);
pub(crate) const BARRIO_CIVICO: Rect = Rect::new(-7, 0, 14, 8);
const EDIFICIOS_CIVICOS: usize = 4;
const PIEZAS_DEL_MERCADO: usize = 18;

pub(crate) struct Tramo {
    pub hacia: (i32, i32),
    pub pares: Vec<[Celda; 2]>,
}

#[derive(Default)]
pub(crate) struct CalleMayor {
    pub celdas: Vec<Celda>,
    pub tramos: Vec<Tramo>,
}

impl CalleMayor {
    fn abrir(&mut self, hacia: (i32, i32), desvios: &[i32], celda: impl Fn(i32, i32) -> Celda) {
        self.tramos.push(Tramo { hacia, pares: (0..).zip(desvios).map(|(k, &x)| [celda(k, x), celda(k, x + 1)]).collect() });
        for (k, i) in (1..).zip(1..desvios.len()) {
            let (menor, mayor) = desvios[i - 1..].iter().take(3).fold((desvios[i], desvios[i]), |(a, b), &x| (a.min(x), b.max(x)));
            self.celdas.extend((menor..=mayor + 1).map(|z| celda(k, z)));
        }
    }
}

fn quiebros(semilla: u64, lado: usize, largo: i32, seco: impl Fn(i32, i32) -> bool) -> Vec<i32> {
    let azar = |que: &str, n: i64, de: u32| sorteo_corto(semilla, que, &[lado as i64, n], de) as i32;
    let mut desvios = Vec::new();
    let (mut x, mut k, mut n) = (0i32, 4 + azar("quiebro", 0, 5), 0);
    while k <= largo {
        n += 1;
        let hacia = if x.abs() >= 4 { -x.signum() } else if azar("salto-lado", n, 2) == 0 { 1 } else { -1 };
        if (k - 6..=k + 6).all(|q| (-8..=9).all(|z| seco(q, z))) {
            desvios.resize(k.unsigned_abs() as usize, x);
            x += hacia * (1 + azar("salto", n, 3));
        }
        k += 8 + azar("quiebro", n, 7);
    }
    desvios.resize(largo.unsigned_abs() as usize + 1, x);
    desvios
}

impl Ciudad {
    pub(crate) fn es_ciudad(&self) -> bool {
        self.params().largo_calle_mayor > 0
    }

    pub(crate) fn lado_civico(&self) -> Lado {
        self.agua().map_or_else(|| civico_de_secano(self.semilla()), |a| a.lado_civico)
    }

    pub(crate) fn desde_el_centro(&self, zona: Rect) -> Option<Rect> {
        let cu = self.centro()?.rect;
        let (cx, cy, m) = (cu.col + cu.ancho / 2, cu.row + cu.alto / 2, cu.ancho / 2);
        let Rect { col: u, row: v, ancho: w, alto: h } = zona;
        Some(match self.lado_civico() {
            Lado::Norte => Rect::new(cx + u, cy - m - v - h, w, h),
            Lado::Este => Rect::new(cx + m + v, cy + u, h, w),
            Lado::Sur => Rect::new(cx + u, cy + m + v, w, h),
            Lado::Oeste => Rect::new(cx - m - v - h, cy + u, h, w),
        })
    }

    pub(crate) fn plaza_mayor(&self) -> Option<Rect> {
        self.desde_el_centro(PLAZA_MAYOR)
    }

    pub(crate) fn suelo_reservado_a_otros(&self, cat: Categoria) -> Vec<Rect> {
        if !self.es_ciudad() {
            return Vec::new();
        }
        let faltan = |de: Categoria, todas: usize| cat != de && self.piezas().iter().filter(|p| p.categoria == de).count() < todas;
        let mercado = self.piezas().iter().find(|a| a.categoria == Categoria::Mercado && a.rol.es_ancla()).filter(|_| faltan(Categoria::Mercado, PIEZAS_DEL_MERCADO));
        let civico = self.desde_el_centro(BARRIO_CIVICO).filter(|_| faltan(Categoria::Civico, EDIFICIOS_CIVICOS));
        mercado.map(|m| m.rect.ensanchado(self.params().reserva_del_mercado)).into_iter().chain(civico).collect()
    }

    pub(crate) fn calle_mayor(&self) -> CalleMayor {
        let mut calle = CalleMayor::default();
        let (Some(cu), largo) = (self.centro().map(|p| p.rect), self.params().largo_calle_mayor) else { return calle };
        if largo == 0 {
            return calle;
        }
        let (agua, enfrente) = (self.agua(), self.lado_civico().girado(2));
        let moja = |c: Celda| agua.is_some_and(|a| idx(c).is_some_and(|i| a.celdas()[i]));
        let por_la_orilla = agua.filter(|a| !a.admite_puente());
        for lado in Lado::TODOS {
            if lado == self.lado_civico() || lado == enfrente && por_la_orilla.is_none() {
                continue;
            }
            let d = lado.hacia();
            let l = (d.1.abs(), d.0.abs());
            let (c0, r0) = (cu.col + cu.ancho / 2 - (d.0 <= 0) as i32, cu.row + cu.alto / 2 - (d.1 <= 0) as i32);
            let en = |k: i32, x: i32| Celda::new(c0 + d.0 * (k + 2) + l.0 * x, r0 + d.1 * (k + 2) + l.1 * x);
            let mut desvios = quiebros(self.semilla(), lado as usize, largo, |k, x| !moja(en(k, x)));
            if let Some(r) = self.relieve().filter(|_| agua.is_none()) {
                desvios = r.por_la_ladera(&desvios, en);
            }
            if let Some(a) = por_la_orilla.filter(|_| lado == enfrente) {
                if let Some(k) = (7..=40).find(|&k| (-3..=4).any(|x| moja(en(k, desvios[k.unsigned_abs() as usize] + x)))) {
                    let codo = (k - 4).clamp(8, 18);
                    let hasta = codo.unsigned_abs() as usize;
                    let x0 = desvios[hasta];
                    self.doblar_tierra_adentro(&mut calle, a, lado, |j, y, signo| en(codo - 1 + y, x0 + signo * j), l);
                    desvios.truncate(hasta + 1);
                }
            }
            calle.abrir(d, &desvios, en);
        }
        calle.celdas.retain(|&c| idx(c).is_some() && !cu.contiene(c));
        calle
    }

    fn doblar_tierra_adentro(&self, calle: &mut CalleMayor, agua: &Agua, lado: Lado, celda: impl Fn(i32, i32, i32) -> Celda, lateral: (i32, i32)) {
        let hacia = agua.lado.girado(2).hacia();
        let signo = lateral.0 * hacia.0 + lateral.1 * hacia.1;
        let desvios: Vec<i32> = quiebros(self.semilla(), lado as usize + 4, self.params().largo_calle_mayor, |_, _| true).into_iter().map(|y| y.min(0)).collect();
        calle.abrir(hacia, &desvios, |j, y| celda(j, y, signo));
    }
}

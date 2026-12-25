use crate::avenidas::Tramo;
use crate::ciudad::{alrededor, celda_de, idx, inundar, CELDAS, MITAD};
use crate::geom::{Celda, Lado, CELDA_UL};
use base::isqrt;

const ORILLA_LIBRE: i32 = 2;
const FONDO_DE_PLAYA: i32 = 3;
const MEDIO_ANCHO_DE_PLAYA: i32 = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AguaDelSitio {
    pub celdas: Vec<bool>,
    pub mar: bool,
    pub puente_hecho: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agua {
    sitio: AguaDelSitio,
    puente: Vec<usize>,
    cabezas: Option<[[Celda; 2]; 2]>,
    pub(crate) lado: Lado,
    pub(crate) lado_civico: Lado,
    pub(crate) ribera: Vec<bool>,
    pub(crate) otra_orilla: Vec<bool>,
    pub(crate) playa: Vec<bool>,
    tierra_hasta: Vec<u32>,
}

impl Agua {
    pub(crate) fn nueva(sitio: AguaDelSitio) -> Agua {
        let AguaDelSitio { ref celdas, mar, .. } = sitio;
        let hacia = |i: usize| (2 * celda_de(i).col + 1, 2 * celda_de(i).row + 1);
        let (x, y) = (0..CELDAS).filter(|&i| celdas[i]).map(hacia).min_by_key(|(x, y)| x * x + y * y).unwrap_or((0, 1));
        let lado = match (y.abs() >= x.abs(), x > 0, y > 0) {
            (true, _, false) => Lado::Norte,
            (false, true, _) => Lado::Este,
            (true, _, true) => Lado::Sur,
            (false, false, _) => Lado::Oeste,
        };
        let en = |lado: Lado, u: i32, v: i32| {
            let d = lado.hacia();
            idx(Celda::new(d.0 * v + d.1 * u, d.1 * v + d.0 * u))
        };
        let mojadas = |lado: Lado| (0..14).flat_map(|v| (-10..=10).map(move |u| (u, v))).filter(|&(u, v)| en(lado, u, v).is_some_and(|i| celdas[i])).count();
        let lado_civico = [lado.girado(1), lado.girado(3)].into_iter().min_by_key(|&l| mojadas(l)).expect("hay dos lados");
        let junto = |i: usize, n: i32| !celdas[i] && alrededor(celda_de(i), n).any(|v| celdas[v]);
        let mia = inundar(idx(Celda::new(0, 0)), |i| !celdas[i]);
        let otra_orilla = (0..CELDAS).map(|i| !celdas[i] && !mia[i]).collect();
        let ribera = (0..CELDAS).map(|i| junto(i, ORILLA_LIBRE)).collect();
        let mut playa = vec![false; CELDAS];
        if mar {
            let franja = (5..=MITAD).flat_map(|v| (-MEDIO_ANCHO_DE_PLAYA..=MEDIO_ANCHO_DE_PLAYA).map(move |u| (u, v)));
            franja.filter_map(|(u, v)| en(lado, u, v)).filter(|&i| junto(i, FONDO_DE_PLAYA)).for_each(|i| playa[i] = true);
        }
        let mut a = Agua { sitio, puente: Vec::new(), cabezas: None, lado, lado_civico, ribera, otra_orilla, playa, tierra_hasta: Vec::new() };
        a.medir_tierra();
        a
    }

    fn medir_tierra(&mut self) {
        let mut tierra = vec![0u32; 2 * MITAD.unsigned_abs() as usize];
        for i in (0..CELDAS).filter(|&i| !self.celdas()[i] && !self.ribera[i] && (self.puente_hecho() || !self.otra_orilla[i])) {
            let c = celda_de(i);
            tierra[usize::try_from(isqrt((c.col * c.col + c.row * c.row) as i128)).expect("la celda está en la ventana")] += 1;
        }
        self.tierra_hasta = tierra.iter().scan(0, |suma, n| { *suma += n; Some(*suma) }).collect();
    }

    pub fn sitio(&self) -> &AguaDelSitio {
        &self.sitio
    }
    pub(crate) fn celdas(&self) -> &[bool] {
        &self.sitio.celdas
    }
    pub(crate) fn es_mar(&self) -> bool {
        self.sitio.mar
    }
    pub fn admite_puente(&self) -> bool {
        !self.puente.is_empty()
    }
    pub fn puente_hecho(&self) -> bool {
        self.sitio.puente_hecho && self.admite_puente()
    }
    pub fn celdas_de_puente(&self) -> Vec<Celda> {
        self.puente.iter().map(|&i| celda_de(i)).collect()
    }

    pub fn cabezas_de_puente(&self) -> Option<[[Celda; 2]; 2]> {
        self.cabezas
    }
    pub(crate) fn mojadas(&self) -> Vec<Celda> {
        (0..CELDAS).filter(|&i| self.celdas()[i]).map(celda_de).collect()
    }
    pub fn es_tierra(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| !self.celdas()[i])
    }
    pub fn en_la_otra_orilla(&self, c: Celda) -> bool {
        idx(c).is_some_and(|i| self.otra_orilla[i])
    }

    pub(crate) fn moja(&self, i: usize) -> bool {
        self.celdas()[i] && !self.puente().contains(&i)
    }
    pub(crate) fn puente(&self) -> &[usize] {
        if self.sitio.puente_hecho { &self.puente } else { &[] }
    }

    pub(crate) fn prever_puente(&mut self, hacia_el_agua: &Tramo, largo_maximo: u32) {
        let pasos: Vec<Vec<usize>> = hacia_el_agua.pares.iter().map_while(|p| p.iter().map(|&c| idx(c)).collect()).collect();
        let mojado = |p: &Vec<usize>| p.iter().any(|&i| self.celdas()[i]);
        let Some(entra) = pasos.iter().position(mojado) else { return };
        let Some(largo) = pasos[entra..].iter().position(|p| !mojado(p)) else { return };
        if largo <= largo_maximo as usize && pasos[entra + largo].iter().all(|&i| self.otra_orilla[i]) {
            self.cabezas = entra.checked_sub(1).map(|antes| [hacia_el_agua.pares[antes], hacia_el_agua.pares[entra + largo]]);
            self.puente = pasos[entra..entra + largo].iter().flatten().copied().filter(|&i| self.celdas()[i]).collect();
        }
        self.medir_tierra();
    }

    pub(crate) fn abrir_puente(&mut self) {
        self.sitio.puente_hecho = true;
        self.medir_tierra();
    }

    pub(crate) fn radio_con_la_misma_tierra(&self, radio_ul: i32) -> i32 {
        const PI_MILLONESIMAS: u64 = 3_141_593;
        let quiere = PI_MILLONESIMAS * u64::from(radio_ul.unsigned_abs()).pow(2);
        let tope = CELDA_UL * (MITAD - 6);
        let basta = (1..).zip(&self.tierra_hasta).find(|&(_, &n)| u64::from(n) * 1_000_000 * (CELDA_UL as u64).pow(2) >= quiere);
        basta.map_or(tope, |(celdas, _)| (celdas * CELDA_UL).max(radio_ul).min(tope))
    }
}

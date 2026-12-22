pub mod adopcion;
pub mod alijos;
pub mod contador;
pub mod datos;
pub mod epicas;
pub mod estilo;
pub mod estado;
pub mod hito;
pub mod itinerantes;
pub mod residentes;

pub use contador::Contador;
pub use datos::Reglas;
pub use estado::{EstadoTecnologia, TecnologiasFaccion};
pub use itinerantes::AedaItinerante;
pub use residentes::{AedaResidente, Residentes};
pub use epicas::Epica;

pub type TecId = u8;
pub type FaccionId = u32;
pub type AsentamientoId = u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Conjunto(pub u64);

impl Conjunto {
    pub const VACIO: Conjunto = Conjunto(0);

    pub fn contiene(self, t: TecId) -> bool {
        self.0 >> t & 1 == 1
    }

    pub fn poner(&mut self, t: TecId) {
        self.0 |= 1 << t;
    }

    pub fn quitar(&mut self, t: TecId) {
        self.0 &= !(1 << t);
    }

    pub fn union(self, o: Conjunto) -> Conjunto {
        Conjunto(self.0 | o.0)
    }

    pub fn es_subconjunto_de(self, o: Conjunto) -> bool {
        self.0 & !o.0 == 0
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = TecId> {
        let mut resto = self.0;
        std::iter::from_fn(move || {
            (resto != 0).then(|| {
                let t = resto.trailing_zeros() as TecId;
                resto &= resto - 1;
                t
            })
        })
    }
}

impl FromIterator<TecId> for Conjunto {
    fn from_iter<I: IntoIterator<Item = TecId>>(it: I) -> Self {
        let mut c = Conjunto::VACIO;
        it.into_iter().for_each(|t| c.poner(t));
        c
    }
}

pub mod autorizacion;
pub mod capital;
pub mod cargos;
pub mod datos;
pub mod faccion;
pub mod liga;
pub mod nivel;
pub mod nombres;
pub mod propuestas;
pub mod puerta;
pub mod relaciones;
pub mod residencia;
pub mod sigilo;
pub mod tipos;
pub mod titulos;
pub mod traslado;
pub mod tributo;

pub use datos::Reglas;
pub use faccion::{Admision, Faccion, Facciones, Marca, Rango};
pub use propuestas::{Propuesta, Propuestas};
pub use relaciones::{RelacionPolitica, Relaciones};
pub use tipos::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Politica {
    pub facciones: Facciones,
    pub relaciones: Relaciones,
    pub propuestas: Propuestas,
    pub titulos: Vec<titulos::Titulo>,
    pub mayor_desaparecida: FaccionId,
}

mod contorno;
mod fundacion;
mod parcelas;
mod zona;

pub use contorno::contornos;
pub use fundacion::{validar, viabilidad, DistanciasDeFundacion, Motivo, Terreno, Viabilidad};
pub use parcelas::{elegir as elegir_parcela, Parcela};
pub use zona::{en_zona, se_tocan, zona, Disco};

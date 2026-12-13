//! La ocupación rebelde de un pueblo o una atalaya (Orden_Publico §10): el intento de ocupación y, en la estructura ocupada, la lucha contra los rebeldes.

use super::*;
use asentamiento::orden::Incidente;

/// Una estructura de una plaza que pueden ocupar los rebeldes: un pueblo (extractor o aldea) o una avanzada (solo la atalaya).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Estructura {
    Pueblo(u64),
    Avanzada(u64),
}

impl Nucleo {
    /// Los rebeldes intentan ocupar `estructura`, de la plaza `plaza`, con la `gravedad` (1 a 4) del orden de la plaza en este instante.
    // shortcut: provisional de la base de la fase 3; la ocupación sale siempre directa. El encargo B la cambia por el intento entero (decisión 11).
    pub(super) fn intentar_ocupacion(&mut self, plaza: u64, estructura: Estructura, gravedad: u8, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        let (nivel_plaza, e) = (a.economia.nivel, &mut a.economia);
        let incidente = Some(Incidente::Ocupacion { desde: t, gravedad, nivel_plaza });
        match estructura {
            Estructura::Pueblo(id) => e.pueblos.iter_mut().filter(|p| p.id == id).for_each(|p| p.incidente = incidente),
            Estructura::Avanzada(id) => e.avanzadas.iter_mut().filter(|v| v.id == id).for_each(|v| v.incidente = incidente),
        }
    }
}

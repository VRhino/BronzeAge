use crate::azar::sorteo;
use crate::geom::{Celda, Huella, Rect};
use base::Punto;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Categoria {
    Afueras,
    Generico,
    Residencial,
    Industria,
    Militar,
    Mercado,
}

impl Categoria {
    pub fn tiene_barrio(self) -> bool {
        !matches!(self, Categoria::Afueras | Categoria::Generico)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rol {
    Normal,
    Centro,
    AnclaPrimaria,
    AnclaSaturacion,
}

impl Rol {
    pub fn es_ancla(self) -> bool {
        self != Rol::Normal
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Perfil {
    Nucleos,
    Caminera,
    Compacta,
    Gremial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clave {
    Hueco,
    Nivel,
    Borde,
    BordeAfin,
    Centro,
}

impl Perfil {
    pub const TODOS: [Perfil; 4] = [Perfil::Nucleos, Perfil::Caminera, Perfil::Compacta, Perfil::Gremial];

    pub fn por_tradicion(semilla: u64) -> Perfil {
        Perfil::TODOS[sorteo(semilla, "perfil-trazado", &[], 4) as usize]
    }

    pub(crate) fn orden(self) -> [Clave; 5] {
        use Clave::*;
        match self {
            Perfil::Nucleos => [Hueco, Nivel, Borde, BordeAfin, Centro],
            Perfil::Caminera => [Nivel, Hueco, Borde, BordeAfin, Centro],
            Perfil::Compacta => [Centro, Hueco, Nivel, Borde, BordeAfin],
            Perfil::Gremial => [BordeAfin, Hueco, Nivel, Borde, Centro],
        }
    }
}

pub const LAYOUT_VERSION: u32 = 7;
pub const EXPLANADA_DE_PUERTA: i32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parametros {
    pub largo_fila_min: i32,
    pub largo_fila_max: i32,
    pub radio_afueras_min_ul: i32,
    pub ancho_banda_afueras_ul: i32,
    pub separacion_minima_anclas: i32,
    pub separacion_seguridad_anclas: i32,
    pub ancho_calle: i32,
    pub cap_corredor_urbano: u16,
    pub cap_corredor_afueras: u16,
    pub fondo_manzana: i32,
    pub nivel_gate_anclas: u8,
    pub radio_inicial_ul: i32,
    pub crecimiento_por_edificio_ul: i32,
    pub maximo_por_nivel_ul: [i32; 5],
    pub viviendas_iniciales: u32,
}

impl Default for Parametros {
    fn default() -> Self {
        Self {
            largo_fila_min: 4,
            largo_fila_max: 8,
            radio_afueras_min_ul: 60,
            ancho_banda_afueras_ul: 36,
            separacion_minima_anclas: 6,
            separacion_seguridad_anclas: 3,
            ancho_calle: 1,
            cap_corredor_urbano: 12,
            cap_corredor_afueras: 200,
            fondo_manzana: 2,
            nivel_gate_anclas: 2,
            radio_inicial_ul: 30,
            crecimiento_por_edificio_ul: 5,
            maximo_por_nivel_ul: [60, 90, 120, 150, 180],
            viviendas_iniciales: 3,
        }
    }
}

pub fn radio_ciudad(p: &Parametros, edificios_completados: u32, nivel: u8) -> i32 {
    let tope = p.maximo_por_nivel_ul[(nivel.clamp(1, 5) - 1) as usize];
    (p.radio_inicial_ul + p.crecimiento_por_edificio_ul * edificios_completados as i32).min(tope)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pieza {
    pub id: u32,
    pub tipo: u16,
    pub categoria: Categoria,
    pub rol: Rol,
    pub rect: Rect,
    pub rotado: bool,
    pub ancla_llena: bool,
    pub semilla_saturada: bool,
}

impl Pieza {
    pub fn posicion(&self) -> Punto {
        self.rect.centro()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recinto {
    pub muros: Vec<Celda>,
    pub puertas: Vec<Celda>,
    pub red_de_puertas: Vec<CeldaDeRed>,
    pub tras_pieza: u32,
    pub completo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CeldaDeRed {
    pub celda: Celda,
    pub camino: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pedido {
    pub id: u32,
    pub tipo: u16,
    pub categoria: Categoria,
    pub rol: Rol,
    pub huella: Huella,
    pub permitir_rotacion: bool,
    pub perfil: Perfil,
    pub radio_ul: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colocacion {
    pub rect: Rect,
    pub rotado: bool,
}

impl Colocacion {
    pub fn posicion(&self) -> Punto {
        self.rect.centro()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorTrazado {
    IdRepetido(u32),
    FueraDeVentana,
    Ocupada(Celda),
    VersionDeGeometria(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpcionAncla {
    pub tipo: u16,
    pub huella: Huella,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ancla {
    Existente(u32),
    Creada(u32),
    Ninguna,
}

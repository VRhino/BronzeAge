use crate::agua::{Agua, AguaDelSitio};
use crate::ciudad::Ciudad;
use crate::geom::{Celda, Huella, Rect, CELDA_UL};
use crate::relieve::Relieve;
use crate::tipos::*;
use base::Punto;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TipoPieza {
    pub tipo: u16,
    pub huella: Huella,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaFundacion {
    pub semilla: u64,
    pub params: Parametros,
    pub perfil: Perfil,
    pub primer_id: u32,
    pub centro: TipoPieza,
    pub vivienda: TipoPieza,
    pub granja: TipoPieza,
    pub agua: Option<AguaDelSitio>,
    pub relieve: Option<Relieve>,
}

impl Ciudad {
    pub fn fundar(e: &EntradaFundacion) -> Ciudad {
        let mut c = Ciudad::vacia(e.semilla, e.params);
        let radio_ul = e.params.radio_inicial_ul;
        let mut id = e.primer_id;
        let centro = Pedido {
            id,
            tipo: e.centro.tipo,
            categoria: Categoria::Residencial,
            rol: Rol::Centro,
            huella: e.centro.huella,
            permitir_rotacion: false,
            perfil: e.perfil,
            radio_ul,
        };
        let rect = Rect::desde_centro(Punto::new(0, 0), e.centro.huella);
        c.colocar(&centro, Colocacion { rect, rotado: false }).expect("la ciudad vacía admite el Centro Urbano");
        if let Some(r) = &e.relieve {
            c.poner_relieve(r.clone());
        }
        if let Some(a) = &e.agua {
            c.poner_agua(a.clone());
        }
        for _ in 0..e.params.viviendas_iniciales {
            id += 1;
            let ped = Pedido {
                id,
                tipo: e.vivienda.tipo,
                categoria: Categoria::Residencial,
                rol: Rol::Normal,
                huella: e.vivienda.huella,
                permitir_rotacion: false,
                perfil: e.perfil,
                radio_ul,
            };
            c.construir(&ped, 0, &[]);
        }
        id += 1;
        let granja = Pedido {
            id,
            tipo: e.granja.tipo,
            categoria: Categoria::Afueras,
            rol: Rol::Normal,
            huella: e.granja.huella,
            permitir_rotacion: false,
            perfil: e.perfil,
            radio_ul,
        };
        c.construir(&granja, 0, &[]);
        c
    }

    pub fn calles_rectangulos(&self) -> Vec<RectLocal> {
        fusionar_celdas(&self.calles())
    }
    pub fn caminos_rectangulos(&self) -> Vec<RectLocal> {
        fusionar_celdas(&self.caminos())
    }
    pub fn agua_rectangulos(&self) -> Vec<RectLocal> {
        fusionar_celdas(&self.agua().map_or_else(Vec::new, Agua::mojadas))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectLocal {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

pub fn fusionar_celdas(celdas: &[Celda]) -> Vec<RectLocal> {
    let mut por_fila: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for c in celdas {
        por_fila.entry(c.row).or_default().push(c.col);
    }
    let mut v = Vec::new();
    for (row, mut cols) in por_fila {
        cols.sort_unstable();
        cols.dedup();
        let mut inicio = cols[0];
        let mut previa = cols[0];
        for &col in &cols[1..] {
            if col != previa + 1 {
                v.push(RectLocal { x: inicio * CELDA_UL, y: row * CELDA_UL, ancho: (previa - inicio + 1) * CELDA_UL, alto: CELDA_UL });
                inicio = col;
            }
            previa = col;
        }
        v.push(RectLocal { x: inicio * CELDA_UL, y: row * CELDA_UL, ancho: (previa - inicio + 1) * CELDA_UL, alto: CELDA_UL });
    }
    v
}

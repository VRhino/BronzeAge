mod error;
mod fino;
mod relieve;
mod validar;

pub use error::ErrorMundo;
pub use fino::{RelieveFino, TeselaFina};
pub use relieve::{validar_relieve, ErrorRelieve};

use contrato::v1::*;
use prost::Message;
use std::collections::HashMap;
use sha2::{Digest, Sha256};

pub fn hash_acordado(generador: &std::path::Path) -> Option<String> {
    let texto = std::fs::read_to_string(generador.join("mundo-acordado.json")).ok()?;
    let tras = &texto[texto.find("\"hash\"")? + 6..];
    let inicio = tras.find('"')? + 1;
    Some(tras[inicio..inicio + tras[inicio..].find('"')?].to_owned())
}

pub const MILESIMAS: i64 = 1000;
pub const TAMANO_CELDA: u32 = 4000;

#[derive(Debug, Clone)]
pub struct OpcionesValidacion {
    pub tamano_esperado: Option<(i64, i64)>,
    pub rp: i64,
    pub separacion_campamentos: i64,
}

impl Default for OpcionesValidacion {
    fn default() -> Self {
        Self { tamano_esperado: Some((2_667_000, 2_000_000)), rp: 4, separacion_campamentos: 600 }
    }
}

#[derive(Debug)]
pub struct Mundo {
    artefacto: ArtefactoDeMundo,
    ancho: i64,
    alto: i64,
    columnas: usize,
    filas: usize,
    altura: Vec<u16>,
    terreno: Vec<u8>,
    fertilidad: Vec<u8>,
    fertilidad_vid: Vec<u8>,
    fertilidad_oliva: Vec<u8>,
    fertilidad_cebada: Vec<u8>,
    fertilidad_sesamo: Vec<u8>,
    region: Vec<u8>,
    humedad: Vec<u8>,
    densidad_bosque: Vec<u8>,
    anillos: Vec<u8>,
    transitable: Vec<u8>,
    coste: Vec<u16>,
    vados: HashMap<usize, Vec<(i64, i64)>>,
    relieve: std::sync::OnceLock<RelieveFino>,
    mar: std::sync::OnceLock<Vec<bool>>,
}

pub const RADIO_VADO: i64 = 750;

pub fn sha256_hex(datos: &[u8]) -> String {
    Sha256::digest(datos).iter().map(|b| format!("{b:02x}")).collect()
}

impl Mundo {
    pub fn cargar(bytes: &[u8], opciones: &OpcionesValidacion) -> Result<Mundo, ErrorMundo> {
        let artefacto = ArtefactoDeMundo::decode(bytes).map_err(|e| ErrorMundo::Decodificacion(e.to_string()))?;
        validar::validar(artefacto, opciones)
    }

    fn dentro(&self, x: i64, y: i64) -> bool {
        (0..self.ancho).contains(&x) && (0..self.alto).contains(&y)
    }

    fn celda(&self, x: i64, y: i64) -> Option<usize> {
        self.dentro(x, y).then(|| (y / TAMANO_CELDA as i64) as usize * self.columnas + (x / TAMANO_CELDA as i64) as usize)
    }

    pub fn transitable_en(&self, x: i64, y: i64) -> bool {
        self.celda(x, y).is_some_and(|i| self.transitable[i >> 3] >> (i & 7) & 1 == 1)
    }

    pub fn en_vado(&self, x: i64, y: i64) -> bool {
        if !self.dentro(x, y) {
            return false;
        }
        let t = TAMANO_CELDA as i64;
        let (c, f) = (x / t, y / t);
        (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (c + dx, f + dy))).any(|(c, f)| {
            c >= 0
                && f >= 0
                && (c as usize) < self.columnas
                && self.vados.get(&(f as usize * self.columnas + c as usize)).is_some_and(|v| {
                    v.iter().any(|&(vx, vy)| ((vx - x) as i128).pow(2) + ((vy - y) as i128).pow(2) <= (RADIO_VADO as i128).pow(2))
                })
        })
    }

    pub fn pisable_en(&self, x: i64, y: i64) -> bool {
        self.transitable_en(x, y) || self.en_vado(x, y)
    }

    pub fn anillo_en(&self, x: i64, y: i64) -> Option<Anillo> {
        Anillo::try_from(self.anillos[self.celda(x, y)?] as i32).ok()
    }

    pub fn terreno_en(&self, x: i64, y: i64) -> Option<ClaseTerreno> {
        ClaseTerreno::try_from(self.terreno[self.celda(x, y)?] as i32).ok()
    }

    pub fn altura_en(&self, x: i64, y: i64) -> Option<u16> {
        self.celda(x, y).map(|i| self.altura[i])
    }

    pub fn pendiente_en(&self, x: i64, y: i64) -> Option<i64> {
        let h = |x: i64, y: i64| self.altura_en(x, y).map(|a| a as i128);
        let c = h(x, y)?;
        let t = TAMANO_CELDA as i64;
        let (dx, dy) = (h(x + t, y).unwrap_or(c) - h(x - t, y).unwrap_or(c), h(x, y + t).unwrap_or(c) - h(x, y - t).unwrap_or(c));
        let num = (dx * dx + dy * dy) * 1_000_000 * 1_000_000;
        let den = (65_535i128 * 2 * (TAMANO_CELDA as i128 / 1000) * 12).pow(2);
        Some((num / den).isqrt() as i64)
    }

    pub fn fertilidad_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.fertilidad[i])
    }

    pub fn fertilidad_vid_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.fertilidad_vid[i])
    }

    pub fn fertilidad_oliva_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.fertilidad_oliva[i])
    }

    pub fn fertilidad_cebada_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.fertilidad_cebada[i])
    }

    pub fn fertilidad_sesamo_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.fertilidad_sesamo[i])
    }

    pub fn region_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.region[i])
    }

    pub fn nombre_region(&self, id: u8) -> Option<&str> {
        self.regiones().iter().find(|r| r.id == id as u32).map(|r| r.nombre.as_str())
    }

    pub fn humedad_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.humedad[i])
    }

    pub fn densidad_bosque_en(&self, x: i64, y: i64) -> Option<u8> {
        self.celda(x, y).map(|i| self.densidad_bosque[i])
    }

    pub fn coste_en(&self, x: i64, y: i64) -> Option<u16> {
        if self.coste.is_empty() {
            return None;
        }
        self.celda(x, y).map(|i| self.coste[i])
    }

    pub fn tiene_coste(&self) -> bool {
        !self.coste.is_empty()
    }

    pub fn hash(&self) -> &str {
        &self.artefacto.manifiesto.as_ref().expect("validado").hash
    }
    pub fn manifiesto(&self) -> &Manifiesto {
        self.artefacto.manifiesto.as_ref().expect("validado")
    }
    pub fn tamano(&self) -> (i64, i64) {
        let t = self.manifiesto().tamano.expect("validado");
        (t.x, t.y)
    }
    pub fn rejilla(&self) -> (usize, usize) {
        (self.columnas, self.filas)
    }
    pub fn artefacto(&self) -> &ArtefactoDeMundo {
        &self.artefacto
    }
    pub fn regiones(&self) -> &[RegionDeMundo] {
        &self.artefacto.regiones
    }
    pub fn rios(&self) -> &[Rio] {
        &self.artefacto.rios
    }
    pub fn bosques(&self) -> &[ZonaBosque] {
        &self.artefacto.bosques
    }
    pub fn parcelas(&self) -> &[ParcelaBosque] {
        &self.artefacto.parcelas
    }
    pub fn nodos(&self) -> &[NodoRecurso] {
        &self.artefacto.nodos
    }
    pub fn vetas(&self) -> &[Veta] {
        &self.artefacto.vetas
    }
    pub fn campamentos(&self) -> &[CampamentoMercenarios] {
        &self.artefacto.campamentos
    }
    pub fn bandidos_iniciales(&self) -> &[CampamentoBandidos] {
        &self.artefacto.bandidos_iniciales
    }
    pub fn alijos(&self) -> &[Alijo] {
        &self.artefacto.alijos
    }
    pub fn navegacion(&self) -> &GrafoNavegacion {
        self.artefacto.navegacion.as_ref().expect("validado")
    }
}

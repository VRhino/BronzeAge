use crate::catalogo::Tipo;
use crate::recurso::Recurso;
use base::Instante;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    EnCola,
    EnConstruccion,
    Activo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mejora {
    pub nivel_objetivo: u8,
    pub completa_en: Instante,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fuente {
    Parcela(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edificio {
    pub id: u32,
    pub tipo: Tipo,
    pub estado: Estado,
    pub completa_en: Option<Instante>,
    pub prioridad: i64,
    pub nivel_interno: u8,
    pub mejora: Option<Mejora>,
    pub mejora_en_cola: bool,
    pub danado: bool,
    pub arrasado: bool,
    pub fuente: Option<Fuente>,
    pub pausado_por_almacen: bool,
    pub buey: bool,
    pub receta: Option<Recurso>,
    pub por_pagar: bool,
}

impl Edificio {
    pub fn nuevo(id: u32, tipo: Tipo, estado: Estado) -> Self {
        Self { id, tipo, estado, completa_en: None, prioridad: 0, nivel_interno: 1, mejora: None, mejora_en_cola: false, danado: false, arrasado: false, fuente: None, pausado_por_almacen: false, buey: false, receta: None, por_pagar: false }
    }

    pub fn activo(&self) -> bool {
        self.estado == Estado::Activo
    }

    pub fn en_cola(&self) -> bool {
        self.estado == Estado::EnCola || self.mejora_en_cola
    }

    pub fn ocupa_cuadrilla(&self) -> bool {
        (self.estado == Estado::EnConstruccion && !self.danado) || self.mejora.is_some()
    }
}

pub trait Edificios {
    fn activos(&self, t: Tipo) -> usize;
    fn en_cualquier_estado(&self, t: Tipo) -> usize;
    fn hay_activo_con_nivel(&self, t: Tipo, nivel: u8) -> bool;
    fn cuadrillas_ocupadas(&self) -> usize;
    fn en_cola(&self) -> usize;
}

impl Edificios for [Edificio] {
    fn activos(&self, t: Tipo) -> usize {
        self.iter().filter(|e| e.tipo == t && e.activo()).count()
    }
    fn en_cualquier_estado(&self, t: Tipo) -> usize {
        self.iter().filter(|e| e.tipo == t).count()
    }
    fn hay_activo_con_nivel(&self, t: Tipo, nivel: u8) -> bool {
        self.iter().any(|e| e.tipo == t && e.activo() && e.nivel_interno >= nivel)
    }
    fn cuadrillas_ocupadas(&self) -> usize {
        self.iter().filter(|e| e.ocupa_cuadrilla()).count()
    }
    fn en_cola(&self) -> usize {
        self.iter().filter(|e| e.en_cola() && !e.arrasado).count()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuadrillas_cuentan_obras_y_mejoras_pero_no_reconstrucciones() {
        let mut v = [Edificio::nuevo(1, Tipo::Vivienda, Estado::EnConstruccion), Edificio::nuevo(2, Tipo::Granja, Estado::Activo)];
        assert_eq!(v.cuadrillas_ocupadas(), 1);
        v[1].mejora = Some(Mejora { nivel_objetivo: 2, completa_en: 10 });
        assert_eq!(v.cuadrillas_ocupadas(), 2, "una mejora ocupa cuadrilla");
        v[0].danado = true;
        assert_eq!(v.cuadrillas_ocupadas(), 1, "la reconstrucción tras saqueo no ocupa cuadrilla");
        assert_eq!((v.activos(Tipo::Granja), v.en_cualquier_estado(Tipo::Vivienda), v.activos(Tipo::Vivienda)), (1, 1, 0));
        assert!(v.hay_activo_con_nivel(Tipo::Granja, 1) && !v.hay_activo_con_nivel(Tipo::Granja, 2));
        v[1].mejora = None;
        v[1].mejora_en_cola = true;
        assert_eq!((v.cuadrillas_ocupadas(), v.en_cola()), (0, 1), "una mejora en cola cuenta en la cola pero no ocupa cuadrilla");
    }
}

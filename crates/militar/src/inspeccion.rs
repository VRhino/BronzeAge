use crate::catalogo::Tropa;
use crate::datos::Reglas;
use crate::tipos::{FaccionId, HeroeId};
use asentamiento::Recurso;
use base::{Instante, Mil, Punto};
use trazado::CeldaMuro;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Objetivo {
    Ejercito(u64),
    Caravana(u64),
    Asentamiento(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Avistada {
    pub tropa: Tropa,
    pub cantidad: i64,
    pub nivel: u8,
    pub heroe: HeroeId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroeVisto {
    pub heroe: HeroeId,
    pub nivel: u32,
    pub herido_hasta: Option<Instante>,
    pub mercenario: Option<MercenarioVisto>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MercenarioVisto {
    pub contratado: Option<String>,
    pub ficha: Option<(u8, u32, Vec<u8>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecintoAvistado {
    pub nivel: u8,
    pub celdas: Vec<CeldaMuro>,
    pub avance: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Contenido {
    Columna { faccion: Option<FaccionId>, heroes: Vec<HeroeVisto>, escuadras: Vec<Avistada> },
    Caravana { escoltada: bool, recursos: Vec<Recurso> },
    Plaza { faccion: FaccionId, heroes: Vec<HeroeId>, guarnicion: Vec<Avistada>, recintos: Vec<RecintoAvistado>, decisiones: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Informe {
    pub objetivo: Objetivo,
    pub visto_en: Instante,
    pub expira_en: Instante,
    pub donde: Punto,
    pub contenido: Contenido,
}

impl Informe {
    pub fn vigente(&self, ahora: Instante) -> bool {
        ahora < self.expira_en
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorInspeccion {
    LaTuya,
    PlazaPropia,
    Lejos,
}

pub fn validar(r: &Reglas, objetivo: Objetivo, propio: bool, distancia: Mil) -> Result<(), ErrorInspeccion> {
    match objetivo {
        Objetivo::Ejercito(_) if propio => return Err(ErrorInspeccion::LaTuya),
        Objetivo::Asentamiento(_) if propio => return Err(ErrorInspeccion::PlazaPropia),
        _ => {}
    }
    if distancia > r.movimiento.radio_inspeccion {
        return Err(ErrorInspeccion::Lejos);
    }
    Ok(())
}

pub fn anotar(r: &Reglas, informes: &mut Vec<Informe>, objetivo: Objetivo, ahora: Instante, donde: Punto, contenido: Contenido) {
    informes.retain(|i| i.vigente(ahora) && i.objetivo != objetivo);
    informes.push(Informe { objetivo, visto_en: ahora, expira_en: ahora + r.inspeccion.informe, donde, contenido });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use base::MS_POR_MINUTO;

    fn caravana(escoltada: bool) -> Contenido {
        Contenido::Caravana { escoltada, recursos: vec![Recurso::Trigo] }
    }

    #[test]
    fn se_inspecciona_hasta_ocho_y_no_lo_propio() {
        let r = Reglas::cargar();
        assert_eq!(validar(&r, Objetivo::Ejercito(3), false, 8_000), Ok(()), "justo en el límite");
        assert_eq!(validar(&r, Objetivo::Ejercito(3), false, 8_001), Err(ErrorInspeccion::Lejos));
        assert_eq!(validar(&r, Objetivo::Caravana(3), false, 0), Ok(()));
        assert_eq!(validar(&r, Objetivo::Asentamiento(3), false, 5_000), Ok(()));
        assert_eq!(validar(&r, Objetivo::Ejercito(3), true, 99_000), Err(ErrorInspeccion::LaTuya), "lo propio se comprueba antes de la distancia");
        assert_eq!(validar(&r, Objetivo::Asentamiento(3), true, 0), Err(ErrorInspeccion::PlazaPropia));
        assert_eq!(validar(&r, Objetivo::Caravana(3), true, 0), Ok(()));
    }

    #[test]
    fn el_informe_dura_diez_minutos_y_mirar_de_nuevo_lo_renueva() {
        let r = Reglas::cargar();
        let mut informes = Vec::new();
        anotar(&r, &mut informes, Objetivo::Caravana(7), 0, Punto::new(1, 2), caravana(false));
        anotar(&r, &mut informes, Objetivo::Ejercito(9), 4 * MS_POR_MINUTO, Punto::new(3, 4), Contenido::Columna { faccion: None, heroes: vec![HeroeVisto { heroe: 1, nivel: 1, herido_hasta: None, mercenario: None }], escuadras: vec![] });
        assert_eq!(informes.len(), 2);
        assert!(informes[0].vigente(10 * MS_POR_MINUTO - 1) && !informes[0].vigente(10 * MS_POR_MINUTO));
        anotar(&r, &mut informes, Objetivo::Caravana(7), 6 * MS_POR_MINUTO, Punto::new(5, 6), caravana(true));
        assert_eq!(informes.len(), 2);
        let c = informes.iter().find(|i| i.objetivo == Objetivo::Caravana(7)).unwrap();
        assert_eq!((c.visto_en, c.expira_en, c.donde, &c.contenido), (6 * MS_POR_MINUTO, 16 * MS_POR_MINUTO, Punto::new(5, 6), &caravana(true)));
        anotar(&r, &mut informes, Objetivo::Asentamiento(1), 15 * MS_POR_MINUTO, Punto::new(0, 0), Contenido::Plaza { faccion: 2, heroes: vec![], guarnicion: vec![], recintos: vec![], decisiones: vec![] });
        assert_eq!(informes.iter().map(|i| i.objetivo).collect::<Vec<_>>(), [Objetivo::Caravana(7), Objetivo::Asentamiento(1)]);
    }
}

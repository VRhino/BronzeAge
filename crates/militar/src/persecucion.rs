use crate::columna::TipoColumna;
use crate::datos::Reglas;
use base::Mil;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Perseguidor {
    pub tipo: TipoColumna,
    pub hay_heroe_sano: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presa {
    Columna { tipo: TipoColumna, hay_heroe_sano: bool, propia_o_aliada: bool },
    Caravana { adjunta: bool, propia_o_aliada: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPersecucion {
    SinHeroeSano,
    PresaSinHeroeSano,
    ClaseDistinta,
    PropiaOAliada,
    CaravanaAdjunta,
    UnEjercitoNoPersigueCaravanas,
    ACubierto,
    ASiMisma,
    FueraDeVista,
}

pub fn a_la_vista(distancia: Mil, alcance: Mil) -> bool {
    distancia <= alcance
}

pub fn validar(perseguidor: &Perseguidor, presa: &Presa, en_el_mapa: bool, distancia: Mil, alcance: Mil) -> Result<(), ErrorPersecucion> {
    if !perseguidor.hay_heroe_sano {
        return Err(ErrorPersecucion::SinHeroeSano);
    }
    if !a_la_vista(distancia, alcance) {
        return Err(ErrorPersecucion::FueraDeVista);
    }
    match *presa {
        Presa::Columna { tipo, hay_heroe_sano, propia_o_aliada } => {
            if propia_o_aliada {
                return Err(ErrorPersecucion::PropiaOAliada);
            }
            if tipo != perseguidor.tipo {
                return Err(ErrorPersecucion::ClaseDistinta);
            }
            if !hay_heroe_sano {
                return Err(ErrorPersecucion::PresaSinHeroeSano);
            }
        }
        Presa::Caravana { adjunta, propia_o_aliada } => {
            if propia_o_aliada {
                return Err(ErrorPersecucion::PropiaOAliada);
            }
            if adjunta {
                return Err(ErrorPersecucion::CaravanaAdjunta);
            }
            if perseguidor.tipo == TipoColumna::Ejercito {
                return Err(ErrorPersecucion::UnEjercitoNoPersigueCaravanas);
            }
        }
    }
    if !en_el_mapa {
        return Err(ErrorPersecucion::ACubierto);
    }
    Ok(())
}

pub fn alcanzada(r: &Reglas, presa: &Presa, distancia: Mil) -> bool {
    let perseguible = match *presa {
        Presa::Columna { hay_heroe_sano, propia_o_aliada, .. } => hay_heroe_sano && !propia_o_aliada,
        Presa::Caravana { adjunta, propia_o_aliada } => !adjunta && !propia_o_aliada,
    };
    perseguible && distancia <= r.logistica.radio_encuentro
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const YO: Perseguidor = Perseguidor { tipo: TipoColumna::Personal, hay_heroe_sano: true };
    const ELLA: Presa = Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: true, propia_o_aliada: false };
    const CARAVANA: Presa = Presa::Caravana { adjunta: false, propia_o_aliada: false };

    #[test]
    fn se_persigue_lo_que_se_ve_y_justo_en_el_limite_tambien() {
        assert_eq!(validar(&YO, &ELLA, true, 15_000, 15_000), Ok(()));
        assert_eq!(validar(&YO, &ELLA, true, 15_001, 15_000), Err(ErrorPersecucion::FueraDeVista));
        assert_eq!(validar(&YO, &CARAVANA, true, 29_999, 30_000), Ok(()));
        assert!(a_la_vista(30_000, 30_000) && !a_la_vista(30_001, 30_000));
    }

    #[test]
    fn un_ejercito_persigue_ejercitos_y_una_personal_personales_o_caravanas() {
        let ejercito = Perseguidor { tipo: TipoColumna::Ejercito, hay_heroe_sano: true };
        let otro = Presa::Columna { tipo: TipoColumna::Ejercito, hay_heroe_sano: true, propia_o_aliada: false };
        assert_eq!(validar(&ejercito, &otro, true, 0, 30_000), Ok(()));
        assert_eq!(validar(&ejercito, &ELLA, true, 0, 30_000), Err(ErrorPersecucion::ClaseDistinta));
        assert_eq!(validar(&YO, &otro, true, 0, 30_000), Err(ErrorPersecucion::ClaseDistinta));
        assert_eq!(validar(&ejercito, &CARAVANA, true, 0, 30_000), Err(ErrorPersecucion::UnEjercitoNoPersigueCaravanas));
        assert_eq!(validar(&YO, &CARAVANA, true, 0, 30_000), Ok(()));
    }

    #[test]
    fn no_se_persigue_a_los_tuyos_ni_a_un_aliado_ni_a_una_caravana_adjunta() {
        let propia = Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: true, propia_o_aliada: true };
        assert_eq!(validar(&YO, &propia, true, 0, 1), Err(ErrorPersecucion::PropiaOAliada));
        assert_eq!(validar(&YO, &Presa::Caravana { adjunta: false, propia_o_aliada: true }, true, 0, 1), Err(ErrorPersecucion::PropiaOAliada));
        assert_eq!(validar(&YO, &Presa::Caravana { adjunta: true, propia_o_aliada: false }, true, 0, 1), Err(ErrorPersecucion::CaravanaAdjunta));
    }

    #[test]
    fn un_herido_ni_persigue_ni_es_perseguido() {
        let herido = Perseguidor { hay_heroe_sano: false, ..YO };
        assert_eq!(validar(&herido, &ELLA, true, 0, 1), Err(ErrorPersecucion::SinHeroeSano));
        let presa_herida = Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: false, propia_o_aliada: false };
        assert_eq!(validar(&YO, &presa_herida, true, 0, 1), Err(ErrorPersecucion::PresaSinHeroeSano));
    }

    #[test]
    fn una_presa_a_cubierto_no_se_persigue_aunque_este_cerca() {
        assert_eq!(validar(&YO, &ELLA, false, 0, 15_000), Err(ErrorPersecucion::ACubierto));
        assert_eq!(validar(&YO, &CARAVANA, false, 0, 15_000), Err(ErrorPersecucion::ACubierto));
        let propia = Presa::Caravana { adjunta: false, propia_o_aliada: true };
        assert_eq!(validar(&YO, &propia, false, 0, 15_000), Err(ErrorPersecucion::PropiaOAliada));
    }

    #[test]
    fn la_vista_se_comprueba_antes_que_nada_de_la_presa() {
        let propia = Presa::Caravana { adjunta: false, propia_o_aliada: true };
        let herida = Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: false, propia_o_aliada: false };
        let ejercito = Presa::Columna { tipo: TipoColumna::Ejercito, hay_heroe_sano: true, propia_o_aliada: false };
        for presa in [propia, herida, ejercito, ELLA] {
            assert_eq!(validar(&YO, &presa, false, 99_999, 15_000), Err(ErrorPersecucion::FueraDeVista), "{presa:?}");
        }
        assert_eq!(validar(&Perseguidor { hay_heroe_sano: false, ..YO }, &ELLA, true, 99_999, 15_000), Err(ErrorPersecucion::SinHeroeSano));
    }

    #[test]
    fn se_alcanza_a_uno_si_la_presa_es_enemiga_y_perseguible() {
        let r = Reglas::cargar();
        assert!(alcanzada(&r, &ELLA, 2_000));
        assert!(!alcanzada(&r, &ELLA, 2_001));
        assert!(alcanzada(&r, &CARAVANA, 0));
        assert!(!alcanzada(&r, &Presa::Caravana { adjunta: true, propia_o_aliada: false }, 0));
        assert!(!alcanzada(&r, &Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: false, propia_o_aliada: false }, 0), "una columna de heridos es intocable");
        assert!(!alcanzada(&r, &Presa::Columna { tipo: TipoColumna::Personal, hay_heroe_sano: true, propia_o_aliada: true }, 0));
    }
}

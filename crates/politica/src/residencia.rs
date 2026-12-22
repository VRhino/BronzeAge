use crate::datos::Reglas;
use crate::tipos::FaccionId;
use base::Instante;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorResidencia {
    Cooldown { libre_en: Instante },
    PlazaAjena,
    YaReside,
    Vetado,
}

pub fn sin_cooldown(r: &Reglas, ultimo_cambio: Option<Instante>, ahora: Instante) -> Result<(), ErrorResidencia> {
    match ultimo_cambio.map(|t| t + r.cooldown_residencia) {
        Some(libre_en) if ahora < libre_en => Err(ErrorResidencia::Cooldown { libre_en }),
        _ => Ok(()),
    }
}

pub fn puede_mudarse(r: &Reglas, ultimo_cambio: Option<Instante>, ahora: Instante, faccion_del_heroe: Option<FaccionId>, dueña: FaccionId, ya_reside: bool, vetado: bool) -> Result<(), ErrorResidencia> {
    sin_cooldown(r, ultimo_cambio, ahora)?;
    if faccion_del_heroe != Some(dueña) {
        return Err(ErrorResidencia::PlazaAjena);
    }
    if ya_reside {
        return Err(ErrorResidencia::YaReside);
    }
    if vetado {
        return Err(ErrorResidencia::Vetado);
    }
    Ok(())
}

pub fn ciudadanos_para_nobleza(residentes: usize) -> u32 {
    residentes as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::DIA;

    #[test]
    fn el_cooldown_cuenta_desde_el_ultimo_cambio_y_el_primero_es_libre() {
        let r = Reglas::default();
        assert_eq!(sin_cooldown(&r, None, 0), Ok(()));
        let libre_en = DIA + r.cooldown_residencia;
        assert_eq!(sin_cooldown(&r, Some(DIA), libre_en - 1), Err(ErrorResidencia::Cooldown { libre_en }));
        assert_eq!(sin_cooldown(&r, Some(DIA), libre_en), Ok(()));
    }

    #[test]
    fn solo_a_una_plaza_de_la_propia_faccion_sin_veto_y_donde_no_reside() {
        let r = Reglas::default();
        assert_eq!(puede_mudarse(&r, None, 0, Some(1), 1, false, false), Ok(()));
        assert_eq!(puede_mudarse(&r, None, 0, Some(2), 1, false, false), Err(ErrorResidencia::PlazaAjena));
        assert_eq!(puede_mudarse(&r, None, 0, None, 1, false, false), Err(ErrorResidencia::PlazaAjena));
        assert_eq!(puede_mudarse(&r, None, 0, Some(1), 1, true, false), Err(ErrorResidencia::YaReside));
        assert_eq!(puede_mudarse(&r, None, 0, Some(1), 1, false, true), Err(ErrorResidencia::Vetado));
        assert!(matches!(puede_mudarse(&r, Some(0), 1, Some(1), 1, false, false), Err(ErrorResidencia::Cooldown { .. })));
    }

    #[test]
    fn q8_cuentan_todos_los_residentes() {
        assert_eq!(ciudadanos_para_nobleza(3), 3);
    }
}

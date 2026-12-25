use crate::ciclo::Contexto;
use crate::resolucion::Lado;
use militar::FaccionId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorUnion {
    NadieDeFuera,
    SoloColumnasPersonales,
    LadoObligatorio,
    NadieAyudaALosBandidos,
    SinFaccion,
    NoCombateAqui,
    LadoDistinto(Lado),
    HayQueEstarDentro,
    HayQueEstarFuera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Donde {
    Fuera,
    Dentro,
    EnOtroLugar,
}

pub struct Reparto<'a> {
    pub contexto: Contexto,
    pub atacante: Option<FaccionId>,
    pub defensor: Option<FaccionId>,
    pub aliadas_en_batalla: &'a dyn Fn(FaccionId, FaccionId) -> bool,
    pub amigas: &'a dyn Fn(FaccionId, FaccionId) -> bool,
    pub rey_admite_otras: bool,
    pub donde: Donde,
}

pub fn lado_para_unirse(rep: &Reparto, faccion: Option<FaccionId>, columna_personal: bool, pedido: Option<Lado>) -> Result<Lado, ErrorUnion> {
    let fuera = rep.donde == Donde::Fuera;
    let lado = match rep.contexto {
        Contexto::CampoAbierto { solitarios: false, .. } => return Err(ErrorUnion::NadieDeFuera),
        Contexto::CampoAbierto { solitarios: true, .. } => {
            if !columna_personal {
                return Err(ErrorUnion::SoloColumnasPersonales);
            }
            let lado = pedido.ok_or(ErrorUnion::LadoObligatorio)?;
            return if fuera { Ok(lado) } else { Err(ErrorUnion::HayQueEstarFuera) };
        }
        Contexto::CampamentoBandidos { .. } => {
            if pedido == Some(Lado::Defensor) {
                return Err(ErrorUnion::NadieAyudaALosBandidos);
            }
            return if fuera { Ok(Lado::Atacante) } else { Err(ErrorUnion::HayQueEstarFuera) };
        }
        Contexto::SaqueoCaravana { .. } => {
            let f = faccion.ok_or(ErrorUnion::SinFaccion)?;
            if !rep.defensor.is_some_and(|d| d == f || (rep.aliadas_en_batalla)(f, d)) || pedido == Some(Lado::Atacante) {
                return Err(ErrorUnion::NadieAyudaALosBandidos);
            }
            return if fuera { Ok(Lado::Defensor) } else { Err(ErrorUnion::HayQueEstarFuera) };
        }
        Contexto::IntentoOcupacion { .. } | Contexto::Levantamiento { .. } => {
            let f = faccion.ok_or(ErrorUnion::SinFaccion)?;
            if !rep.defensor.is_some_and(|d| d == f || (rep.aliadas_en_batalla)(f, d)) {
                return Err(ErrorUnion::NoCombateAqui);
            }
            if rep.donde != Donde::Dentro {
                return Err(ErrorUnion::HayQueEstarDentro);
            }
            Lado::Defensor
        }
        Contexto::ContraRebeldes { .. } | Contexto::Retoma { .. } => {
            let f = faccion.ok_or(ErrorUnion::SinFaccion)?;
            if !rep.atacante.is_some_and(|a| a == f || (rep.aliadas_en_batalla)(f, a)) {
                return Err(ErrorUnion::NoCombateAqui);
            }
            if !fuera {
                return Err(ErrorUnion::HayQueEstarFuera);
            }
            Lado::Atacante
        }
        Contexto::Caravana { .. } => return Err(ErrorUnion::NoCombateAqui),
        Contexto::Asedio { .. } | Contexto::SaqueoPueblo { .. } | Contexto::Avanzada { .. } | Contexto::Cerco { .. } => {
            let f = faccion.ok_or(ErrorUnion::SinFaccion)?;
            let del_defensor = rep.defensor.is_some_and(|d| d == f || (rep.aliadas_en_batalla)(f, d));
            if del_defensor {
                if rep.donde != Donde::Dentro {
                    return Err(ErrorUnion::HayQueEstarDentro);
                }
                Lado::Defensor
            } else {
                if !fuera {
                    return Err(ErrorUnion::HayQueEstarFuera);
                }
                if rep.rey_admite_otras {
                    if rep.defensor.is_some_and(|d| (rep.amigas)(f, d)) {
                        return Err(ErrorUnion::NoCombateAqui);
                    }
                } else if !rep.atacante.is_some_and(|a| (rep.amigas)(f, a)) {
                    return Err(ErrorUnion::NoCombateAqui);
                }
                Lado::Atacante
            }
        }
    };
    match pedido {
        Some(p) if p != lado => Err(ErrorUnion::LadoDistinto(lado)),
        _ => Ok(lado),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::avanzada::Etapa;
    use crate::caravana::Modalidad;
    use crate::ciclo::{CaravanaEnBatalla, ClaseCaravana, EstructuraOcupable, FaseDeAsalto};
    use base::Punto;

    const ATACANTE: FaccionId = 1;
    const DEFENSOR: FaccionId = 2;
    const ALIADA_DEL_DEFENSOR: FaccionId = 3;
    const OTRA: FaccionId = 4;
    const ALIADA_DEL_ATACANTE: FaccionId = 5;

    fn aliadas(a: FaccionId, b: FaccionId) -> bool {
        matches!((a, b), (ALIADA_DEL_DEFENSOR, DEFENSOR) | (DEFENSOR, ALIADA_DEL_DEFENSOR) | (ALIADA_DEL_ATACANTE, ATACANTE) | (ATACANTE, ALIADA_DEL_ATACANTE))
    }

    fn rep(contexto: Contexto) -> Reparto<'static> {
        Reparto { contexto, atacante: Some(ATACANTE), defensor: Some(DEFENSOR), aliadas_en_batalla: &aliadas, amigas: &amigas, rey_admite_otras: false, donde: Donde::Fuera }
    }

    fn amigas(a: FaccionId, b: FaccionId) -> bool {
        a == b || aliadas(a, b)
    }

    fn admite(contexto: Contexto) -> Reparto<'static> {
        Reparto { rey_admite_otras: true, ..rep(contexto) }
    }

    fn dentro(contexto: Contexto) -> Reparto<'static> {
        Reparto { donde: Donde::Dentro, ..rep(contexto) }
    }

    const ASEDIO: Contexto = Contexto::Asedio { asentamiento: 1, cerco: 0, fase: FaseDeAsalto::Unica, con_muralla: false, puerta_abierta: false, armas: [0; 3] };

    #[test]
    fn la_batalla_campal_no_admite_a_nadie_de_fuera() {
        let c = Contexto::CampoAbierto { punto: Punto::default(), solitarios: false };
        assert_eq!(lado_para_unirse(&rep(c.clone()), Some(OTRA), true, Some(Lado::Atacante)), Err(ErrorUnion::NadieDeFuera));
    }

    #[test]
    fn la_persecucion_es_libre_pero_solo_para_columnas_personales_y_con_lado() {
        let c = Contexto::CampoAbierto { punto: Punto::default(), solitarios: true };
        let r = rep(c.clone());
        assert_eq!(lado_para_unirse(&r, Some(OTRA), true, Some(Lado::Defensor)), Ok(Lado::Defensor));
        assert_eq!(lado_para_unirse(&r, None, true, Some(Lado::Atacante)), Ok(Lado::Atacante), "también sin Facción");
        assert_eq!(lado_para_unirse(&r, Some(OTRA), true, None), Err(ErrorUnion::LadoObligatorio));
        assert_eq!(lado_para_unirse(&r, Some(OTRA), false, Some(Lado::Atacante)), Err(ErrorUnion::SoloColumnasPersonales), "un ejército no se une");
        let desde_dentro = Reparto { donde: Donde::Dentro, ..rep(c.clone()) };
        assert_eq!(lado_para_unirse(&desde_dentro, Some(OTRA), true, Some(Lado::Atacante)), Err(ErrorUnion::HayQueEstarFuera), "quien está dentro de un lugar no se une a una persecución del mapa");
    }

    #[test]
    fn contra_bandidos_cualquiera_siempre_como_atacante() {
        let r = rep(Contexto::CampamentoBandidos { campamento: 1, punto: Punto::default() });
        for f in [None, Some(DEFENSOR), Some(OTRA)] {
            assert_eq!(lado_para_unirse(&r, f, false, None), Ok(Lado::Atacante));
            assert_eq!(lado_para_unirse(&r, f, true, Some(Lado::Atacante)), Ok(Lado::Atacante));
            assert_eq!(lado_para_unirse(&r, f, true, Some(Lado::Defensor)), Err(ErrorUnion::NadieAyudaALosBandidos));
        }
        let desde_dentro = Reparto { donde: Donde::EnOtroLugar, ..rep(Contexto::CampamentoBandidos { campamento: 1, punto: Punto::default() }) };
        assert_eq!(lado_para_unirse(&desde_dentro, None, false, None), Err(ErrorUnion::HayQueEstarFuera));
    }

    #[test]
    fn en_un_asedio_defienden_la_facciones_del_defensor_y_sus_aliadas_y_el_vasallo_cuenta() {
        let r = dentro(ASEDIO);
        assert_eq!(lado_para_unirse(&r, Some(DEFENSOR), false, None), Ok(Lado::Defensor));
        assert_eq!(lado_para_unirse(&r, Some(ALIADA_DEL_DEFENSOR), true, None), Ok(Lado::Defensor), "aliada o vasalla para batalla");
        assert_eq!(lado_para_unirse(&rep(ASEDIO), Some(ATACANTE), false, None), Ok(Lado::Atacante));
        assert_eq!(lado_para_unirse(&r, None, false, None), Err(ErrorUnion::SinFaccion));
    }

    #[test]
    fn con_el_rey_una_amiga_del_defensor_que_no_es_su_aliada_no_ataca() {
        const CO_VASALLA: FaccionId = 6;
        fn amigas_con_covasalla(a: FaccionId, b: FaccionId) -> bool {
            amigas(a, b) || matches!((a, b), (CO_VASALLA, DEFENSOR) | (DEFENSOR, CO_VASALLA))
        }
        let r = Reparto { amigas: &amigas_con_covasalla, ..admite(ASEDIO) };
        assert_eq!(lado_para_unirse(&r, Some(CO_VASALLA), false, None), Err(ErrorUnion::NoCombateAqui));
        assert_eq!(lado_para_unirse(&r, Some(OTRA), false, None), Ok(Lado::Atacante));
    }

    #[test]
    fn un_neutral_ataca_un_asedio_desde_fuera_solo_si_el_rey_admite_otras() {
        assert_eq!(lado_para_unirse(&rep(ASEDIO), Some(OTRA), false, None), Err(ErrorUnion::NoCombateAqui), "sin el Rey, un neutral no se une al ataque");
        assert_eq!(lado_para_unirse(&admite(ASEDIO), Some(OTRA), false, None), Ok(Lado::Atacante), "con el Rey, sí");
        assert_eq!(lado_para_unirse(&rep(ASEDIO), Some(ALIADA_DEL_ATACANTE), false, None), Ok(Lado::Atacante), "una amiga del atacante se une siempre");
        assert_eq!(lado_para_unirse(&admite(ASEDIO), Some(ALIADA_DEL_DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro), "una amiga del defensor nunca ataca, ni con el Rey");
        assert_eq!(lado_para_unirse(&rep(ASEDIO), Some(ALIADA_DEL_DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
        assert_eq!(lado_para_unirse(&dentro(ASEDIO), Some(OTRA), false, None), Err(ErrorUnion::HayQueEstarFuera));
        assert_eq!(lado_para_unirse(&dentro(ASEDIO), Some(ALIADA_DEL_DEFENSOR), false, Some(Lado::Atacante)), Err(ErrorUnion::LadoDistinto(Lado::Defensor)));
    }

    #[test]
    fn pedir_un_lado_distinto_del_que_toca_se_rechaza() {
        let r = rep(ASEDIO);
        assert_eq!(lado_para_unirse(&r, Some(ATACANTE), false, Some(Lado::Defensor)), Err(ErrorUnion::LadoDistinto(Lado::Atacante)));
        assert_eq!(lado_para_unirse(&dentro(ASEDIO), Some(DEFENSOR), false, Some(Lado::Defensor)), Ok(Lado::Defensor));
    }

    #[test]
    fn el_pueblo_y_la_avanzada_se_reparten_como_el_asedio() {
        let punto = Punto::default();
        for c in [
            Contexto::SaqueoPueblo { pueblo: 1, punto },
            Contexto::Avanzada { avanzada: 1, etapa: Etapa::Fuerte, punto },
        ] {
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(ALIADA_DEL_DEFENSOR), false, None), Ok(Lado::Defensor));
            let r = rep(c.clone());
            assert_eq!(lado_para_unirse(&r, Some(ALIADA_DEL_ATACANTE), false, None), Ok(Lado::Atacante), "el pueblo y la avanzada admiten a las amigas del atacante");
            assert_eq!(lado_para_unirse(&r, Some(OTRA), false, None), Err(ErrorUnion::NoCombateAqui));
            assert_eq!(lado_para_unirse(&admite(c.clone()), Some(OTRA), false, None), Ok(Lado::Atacante));
            assert_eq!(lado_para_unirse(&r, None, false, None), Err(ErrorUnion::SinFaccion));
        }
    }

    #[test]
    fn en_un_saqueo_de_caravana_solo_defienden_la_faccion_de_la_caravana_y_sus_aliadas_desde_el_mapa_y_a_los_bandidos_no_los_ayuda_nadie() {
        let c = Contexto::SaqueoCaravana { campamento: 1, nivel: 2, caravanas: vec![CaravanaEnBatalla { id: 1, carros: 2, lado: Lado::Defensor, clase: ClaseCaravana::Comercial }], punto: Punto::default(), modalidad: Modalidad::Disputa };
        let r = admite(c.clone());
        assert_eq!(lado_para_unirse(&r, Some(DEFENSOR), false, None), Ok(Lado::Defensor));
        assert_eq!(lado_para_unirse(&r, Some(ALIADA_DEL_DEFENSOR), false, Some(Lado::Defensor)), Ok(Lado::Defensor));
        for f in [ATACANTE, OTRA] {
            assert_eq!(lado_para_unirse(&r, Some(f), false, None), Err(ErrorUnion::NadieAyudaALosBandidos), "ni un neutral que el Rey admite");
        }
        assert_eq!(lado_para_unirse(&r, Some(DEFENSOR), false, Some(Lado::Atacante)), Err(ErrorUnion::NadieAyudaALosBandidos));
        assert_eq!(lado_para_unirse(&r, None, false, None), Err(ErrorUnion::SinFaccion));
        assert_eq!(lado_para_unirse(&dentro(c), Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarFuera));
    }

    #[test]
    fn en_un_intento_de_ocupacion_solo_defienden_desde_dentro_la_faccion_duena_y_sus_aliadas_y_a_los_rebeldes_no_los_ayuda_nadie() {
        let c = Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Aldea(1), nivel: 1, nivel_plaza: 2, gravedad: 3, punto: Punto::default() };
        for f in [DEFENSOR, ALIADA_DEL_DEFENSOR] {
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(f), false, None), Ok(Lado::Defensor));
        }
        assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(DEFENSOR), false, Some(Lado::Atacante)), Err(ErrorUnion::LadoDistinto(Lado::Defensor)), "el ataque es de los rebeldes");
        for f in [ATACANTE, OTRA, ALIADA_DEL_ATACANTE] {
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(f), false, None), Err(ErrorUnion::NoCombateAqui), "ni desde dentro ni, con el Rey que admite otras, desde fuera");
            assert_eq!(lado_para_unirse(&admite(c.clone()), Some(f), false, None), Err(ErrorUnion::NoCombateAqui));
        }
        assert_eq!(lado_para_unirse(&rep(c.clone()), Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
        assert_eq!(lado_para_unirse(&Reparto { donde: Donde::EnOtroLugar, ..rep(c.clone()) }, Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
        assert_eq!(lado_para_unirse(&dentro(c), None, false, None), Err(ErrorUnion::SinFaccion));
    }

    #[test]
    fn en_un_levantamiento_solo_defienden_desde_dentro_la_faccion_duena_y_sus_aliadas_y_a_los_rebeldes_no_los_ayuda_nadie() {
        let c = Contexto::Levantamiento { asentamiento: 1, nivel_plaza: 2, gravedad: 4, campamentos: vec![1, 2], punto: Punto::default() };
        for f in [DEFENSOR, ALIADA_DEL_DEFENSOR] {
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(f), false, None), Ok(Lado::Defensor));
        }
        assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(DEFENSOR), false, Some(Lado::Atacante)), Err(ErrorUnion::LadoDistinto(Lado::Defensor)));
        for f in [ATACANTE, OTRA, ALIADA_DEL_ATACANTE] {
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(f), false, None), Err(ErrorUnion::NoCombateAqui));
        }
        assert_eq!(lado_para_unirse(&rep(c.clone()), Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
    }

    #[test]
    fn contra_rebeldes_solo_atacan_desde_el_mapa_la_faccion_atacante_y_sus_aliadas_y_nadie_defiende_ni_ayuda_a_los_rebeldes() {
        let c = Contexto::ContraRebeldes { estructura: EstructuraOcupable::Atalaya(1), nivel: 1, nivel_plaza: 2, gravedad: 3, punto: Punto::default(), recuperacion: true };
        for f in [ATACANTE, ALIADA_DEL_ATACANTE] {
            assert_eq!(lado_para_unirse(&rep(c.clone()), Some(f), false, None), Ok(Lado::Atacante));
        }
        assert_eq!(lado_para_unirse(&rep(c.clone()), Some(ATACANTE), false, Some(Lado::Defensor)), Err(ErrorUnion::LadoDistinto(Lado::Atacante)));
        for f in [DEFENSOR, ALIADA_DEL_DEFENSOR, OTRA] {
            assert_eq!(lado_para_unirse(&admite(c.clone()), Some(f), false, None), Err(ErrorUnion::NoCombateAqui));
        }
        assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(ATACANTE), false, None), Err(ErrorUnion::HayQueEstarFuera));
        assert_eq!(lado_para_unirse(&rep(c), None, false, None), Err(ErrorUnion::SinFaccion));
    }

    #[test]
    fn en_una_retoma_solo_atacan_desde_el_mapa_la_faccion_atacante_y_sus_aliadas_y_nadie_defiende_ni_ayuda_a_los_rebeldes() {
        let c = Contexto::Retoma { asentamiento: 1, nivel_plaza: 2, punto: Punto::default() };
        for f in [ATACANTE, ALIADA_DEL_ATACANTE] {
            assert_eq!(lado_para_unirse(&rep(c.clone()), Some(f), false, None), Ok(Lado::Atacante));
        }
        assert_eq!(lado_para_unirse(&rep(c.clone()), Some(ATACANTE), false, Some(Lado::Defensor)), Err(ErrorUnion::LadoDistinto(Lado::Atacante)));
        for f in [DEFENSOR, ALIADA_DEL_DEFENSOR, OTRA] {
            assert_eq!(lado_para_unirse(&admite(c.clone()), Some(f), false, None), Err(ErrorUnion::NoCombateAqui));
        }
        assert_eq!(lado_para_unirse(&dentro(c), Some(ATACANTE), false, None), Err(ErrorUnion::HayQueEstarFuera));
    }

    #[test]
    fn defender_una_plaza_un_pueblo_o_una_avanzada_exige_estar_dentro_y_atacar_exige_estar_fuera() {
        let punto = Punto::default();
        for c in [ASEDIO, Contexto::SaqueoPueblo { pueblo: 1, punto }, Contexto::Avanzada { avanzada: 1, etapa: Etapa::Fuerte, punto }] {
            let en_el_mapa = rep(c.clone());
            assert_eq!(lado_para_unirse(&en_el_mapa, Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
            assert_eq!(lado_para_unirse(&en_el_mapa, Some(ALIADA_DEL_DEFENSOR), true, Some(Lado::Defensor)), Err(ErrorUnion::HayQueEstarDentro));
            let en_otro_lugar = Reparto { donde: Donde::EnOtroLugar, ..rep(c.clone()) };
            assert_eq!(lado_para_unirse(&en_otro_lugar, Some(DEFENSOR), false, None), Err(ErrorUnion::HayQueEstarDentro));
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(DEFENSOR), false, None), Ok(Lado::Defensor));
            assert_eq!(lado_para_unirse(&en_el_mapa, Some(ATACANTE), false, None), Ok(Lado::Atacante));
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(ATACANTE), false, None), Err(ErrorUnion::HayQueEstarFuera), "un héroe de la Facción atacante que está dentro no se une al ataque desde dentro");
            assert_eq!(lado_para_unirse(&en_otro_lugar, Some(ATACANTE), false, None), Err(ErrorUnion::HayQueEstarFuera));
            assert_eq!(lado_para_unirse(&dentro(c.clone()), Some(OTRA), false, None), Err(ErrorUnion::HayQueEstarFuera), "tampoco el neutral");
            assert_eq!(lado_para_unirse(&admite(c.clone()), Some(OTRA), false, None), Ok(Lado::Atacante), "un neutral, desde fuera, se une al ataque si el Rey admite otras");
        }
    }
}

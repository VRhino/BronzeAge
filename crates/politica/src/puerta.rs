use crate::datos::Reglas;
use crate::relaciones::Relaciones;
use crate::tipos::{FaccionId, Grupo, Grupos, HeroeId};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrupoDePuerta {
    Propia,
    De(Grupo),
}

pub fn grupo_de_puerta(relaciones: &Relaciones, del_heroe: Option<FaccionId>, de_la_plaza: FaccionId) -> GrupoDePuerta {
    match del_heroe {
        Some(f) if f == de_la_plaza => GrupoDePuerta::Propia,
        Some(f) if relaciones.comparten_vision(f, de_la_plaza) => GrupoDePuerta::De(Grupo::Aliados),
        Some(f) if relaciones.en_guerra(f, de_la_plaza) => GrupoDePuerta::De(Grupo::Enemigos),
        _ => GrupoDePuerta::De(Grupo::Neutrales),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPuerta {
    Residente,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Puerta {
    pub cerrada_a: Option<Grupos>,
    pub vetados: BTreeSet<HeroeId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visitante {
    pub heroe: HeroeId,
    pub faccion: Option<FaccionId>,
    pub residente: bool,
}

impl Puerta {
    pub fn cerrada(&self, r: &Reglas) -> Grupos {
        self.cerrada_a.unwrap_or(r.puerta_por_defecto)
    }

    pub fn puede_entrar(&self, r: &Reglas, relaciones: &Relaciones, de_la_plaza: FaccionId, v: Visitante) -> bool {
        if v.residente {
            return true;
        }
        if self.vetados.contains(&v.heroe) {
            return false;
        }
        match grupo_de_puerta(relaciones, v.faccion, de_la_plaza) {
            GrupoDePuerta::Propia => true,
            GrupoDePuerta::De(g) => !self.cerrada(r).contiene(g),
        }
    }

    pub fn admite_aedas(&self, r: &Reglas) -> bool {
        !self.cerrada(r).contiene(Grupo::Aedas)
    }

    pub fn fijar(&mut self, cerrada_a: Grupos) {
        self.cerrada_a = Some(cerrada_a);
    }

    pub fn vetar(&mut self, heroe: HeroeId, vetar: bool, es_residente: bool) -> Result<bool, ErrorPuerta> {
        match vetar {
            true if es_residente => Err(ErrorPuerta::Residente),
            true => Ok(self.vetados.insert(heroe)),
            false => Ok(self.vetados.remove(&heroe)),
        }
    }

    pub fn expulsados(&self, r: &Reglas, relaciones: &Relaciones, de_la_plaza: FaccionId, dentro: impl IntoIterator<Item = Visitante>) -> Vec<HeroeId> {
        dentro.into_iter().filter(|&v| !self.puede_entrar(r, relaciones, de_la_plaza, v)).map(|v| v.heroe).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::relaciones::pruebas::facciones;
    use crate::relaciones::TipoRelacion;

    const PROPIA: FaccionId = 1;
    const OTRA: FaccionId = 2;

    fn con(tipo: Option<TipoRelacion>) -> Relaciones {
        let mut rs = Relaciones::default();
        if let Some(t) = tipo {
            rs.crear(&facciones(2), 1, t, PROPIA, OTRA, None, 0).unwrap();
        }
        rs
    }

    fn forastero(faccion: FaccionId) -> Visitante {
        Visitante { heroe: 7, faccion: Some(faccion), residente: false }
    }

    #[test]
    fn el_grupo_sale_de_la_relacion_activa() {
        assert_eq!(grupo_de_puerta(&con(None), Some(PROPIA), PROPIA), GrupoDePuerta::Propia);
        assert_eq!(grupo_de_puerta(&con(None), Some(OTRA), PROPIA), GrupoDePuerta::De(Grupo::Neutrales));
        assert_eq!(grupo_de_puerta(&con(None), None, PROPIA), GrupoDePuerta::De(Grupo::Neutrales), "sin Facción, neutral");
        assert_eq!(grupo_de_puerta(&con(Some(TipoRelacion::Alianza)), Some(OTRA), PROPIA), GrupoDePuerta::De(Grupo::Aliados));
        assert_eq!(grupo_de_puerta(&con(Some(TipoRelacion::Vasallaje)), Some(OTRA), PROPIA), GrupoDePuerta::De(Grupo::Aliados));
        assert_eq!(grupo_de_puerta(&con(Some(TipoRelacion::Guerra)), Some(OTRA), PROPIA), GrupoDePuerta::De(Grupo::Enemigos));
        let mut rota = con(Some(TipoRelacion::Guerra));
        rota.terminar(1);
        assert_eq!(grupo_de_puerta(&rota, Some(OTRA), PROPIA), GrupoDePuerta::De(Grupo::Neutrales), "una relación rota ya no cuenta");
    }

    #[test]
    fn q1_por_defecto_entran_los_aliados_y_se_cierra_a_neutrales_y_enemigos() {
        let (r, p) = (Reglas::default(), Puerta::default());
        assert!(p.puede_entrar(&r, &con(Some(TipoRelacion::Alianza)), PROPIA, forastero(OTRA)));
        assert!(!p.puede_entrar(&r, &con(None), PROPIA, forastero(OTRA)));
        assert!(!p.puede_entrar(&r, &con(Some(TipoRelacion::Guerra)), PROPIA, forastero(OTRA)));
        assert!(p.admite_aedas(&r), "los Aedas entran por defecto");
    }

    #[test]
    fn cada_grupo_se_cierra_y_se_abre_por_separado() {
        let r = Reglas::default();
        let mut p = Puerta::default();
        p.fijar(Grupos::de([Grupo::Aliados, Grupo::Aedas]));
        assert!(!p.puede_entrar(&r, &con(Some(TipoRelacion::Alianza)), PROPIA, forastero(OTRA)));
        assert!(p.puede_entrar(&r, &con(None), PROPIA, forastero(OTRA)));
        assert!(p.puede_entrar(&r, &con(Some(TipoRelacion::Guerra)), PROPIA, forastero(OTRA)));
        assert!(!p.admite_aedas(&r));
    }

    #[test]
    fn la_propia_faccion_nunca_se_bloquea() {
        let r = Reglas::default();
        let mut p = Puerta::default();
        p.fijar(Grupos::de(Grupo::TODOS));
        assert!(p.puede_entrar(&r, &con(None), PROPIA, forastero(PROPIA)));
    }

    #[test]
    fn un_veto_pesa_mas_que_el_grupo_y_un_residente_entra_siempre() {
        let r = Reglas::default();
        let mut p = Puerta::default();
        p.fijar(Grupos::default());
        assert_eq!(p.vetar(7, true, false), Ok(true));
        assert_eq!(p.vetar(7, true, false), Ok(false));
        assert!(!p.puede_entrar(&r, &con(None), PROPIA, forastero(OTRA)));
        assert!(!p.puede_entrar(&r, &con(None), PROPIA, forastero(PROPIA)), "el veto alcanza también a la propia Facción");
        assert_eq!(p.vetar(8, true, true), Err(ErrorPuerta::Residente));
        p.fijar(Grupos::de(Grupo::TODOS));
        assert!(p.puede_entrar(&r, &con(None), PROPIA, Visitante { heroe: 7, faccion: Some(OTRA), residente: true }));
        assert_eq!(p.vetar(7, false, false), Ok(true));
    }

    #[test]
    fn cerrar_o_vetar_expulsa_a_quien_ya_no_puede_entrar() {
        let r = Reglas::default();
        let rs = con(Some(TipoRelacion::Alianza));
        let mut p = Puerta::default();
        let dentro = [forastero(OTRA), Visitante { heroe: 8, faccion: Some(PROPIA), residente: false }, Visitante { heroe: 9, faccion: Some(OTRA), residente: true }];
        assert!(p.expulsados(&r, &rs, PROPIA, dentro).is_empty());
        p.fijar(Grupos::de([Grupo::Aliados]));
        assert_eq!(p.expulsados(&r, &rs, PROPIA, dentro), vec![7], "sale la aliada; la propia y el residente se quedan");
        p.fijar(Grupos::default());
        p.vetar(8, true, false).unwrap();
        assert_eq!(p.expulsados(&r, &rs, PROPIA, dentro), vec![8]);
    }
}

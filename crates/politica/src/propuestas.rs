use crate::faccion::Facciones;
use crate::relaciones::{ErrorDiplomacia, Relaciones, TipoRelacion, Tributo};
use crate::tipos::{FaccionId, HeroeId, PropuestaId, RelacionId};
use crate::datos::ReglasPrestigio;
use crate::{Politica, Reglas};
use base::{Instante, Mil};
use comercio::datos::ReglasReputacion;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pacto {
    Alianza,
    Vasallaje,
}

impl Pacto {
    pub fn tipo(self) -> TipoRelacion {
        match self {
            Pacto::Alianza => TipoRelacion::Alianza,
            Pacto::Vasallaje => TipoRelacion::Vasallaje,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clase {
    Relacion { pacto: Pacto, a: FaccionId, b: FaccionId, tributo: Option<Tributo> },
    Comercio { a: FaccionId, b: FaccionId },
    Anexion { absorbente: FaccionId, absorbida: FaccionId },
    Fusion { a: FaccionId, b: FaccionId, nombre: String, rey: HeroeId },
}

impl Clase {
    pub fn par(&self) -> (FaccionId, FaccionId) {
        match *self {
            Clase::Relacion { a, b, .. } | Clase::Comercio { a, b } | Clase::Fusion { a, b, .. } => (a, b),
            Clase::Anexion { absorbente, absorbida } => (absorbente, absorbida),
        }
    }

    fn misma_clase(&self, o: &Clase) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }

    pub fn nombra(&self, f: FaccionId) -> bool {
        let (a, b) = self.par();
        a == f || b == f
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Propuesta {
    pub id: PropuestaId,
    pub clase: Clase,
    pub propuesta_por: HeroeId,
    pub creada_en: Instante,
    pub expira_en: Instante,
}

impl Propuesta {
    pub fn vigente(&self, ahora: Instante) -> bool {
        ahora < self.expira_en
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPropuesta {
    Diplomacia(ErrorDiplomacia),
    SinRey(FaccionId),
    VasallaDeTercera(FaccionId),
    ReputacionBaja,
    TopeAlianzas(FaccionId),
    YaPendiente,
    Llena,
    NoExiste,
    Caducada,
    BatallaAbierta,
    ReyNoValido,
    NombreVacio,
    NombreDuplicado,
    ProponenteYaNoEsRey,
}

impl From<ErrorDiplomacia> for ErrorPropuesta {
    fn from(e: ErrorDiplomacia) -> Self {
        ErrorPropuesta::Diplomacia(e)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Union {
    Anexion { absorbente: FaccionId, absorbida: FaccionId },
    Fusion { a: FaccionId, b: FaccionId, nombre: String, rey: HeroeId },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Propuestas {
    por_id: BTreeMap<PropuestaId, Propuesta>,
}

impl Propuestas {
    pub fn desde(p: impl IntoIterator<Item = Propuesta>) -> Self {
        Self { por_id: p.into_iter().map(|p| (p.id, p)).collect() }
    }

    pub fn get(&self, id: PropuestaId) -> Option<&Propuesta> {
        self.por_id.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Propuesta> {
        self.por_id.values()
    }

    pub fn vigente(&self, id: PropuestaId, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        let p = self.por_id.get(&id).ok_or(ErrorPropuesta::NoExiste)?;
        if p.vigente(ahora) {
            Ok(p)
        } else {
            Err(ErrorPropuesta::Caducada)
        }
    }

    fn pendiente_entre(&self, clase: &Clase, ahora: Instante) -> bool {
        let (a, b) = clase.par();
        self.por_id.values().any(|p| p.vigente(ahora) && p.clase.misma_clase(clase) && p.clase.nombra(a) && p.clase.nombra(b))
    }

    fn anadir(&mut self, p: Propuesta, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        if self.pendiente_entre(&p.clase, ahora) {
            return Err(ErrorPropuesta::YaPendiente);
        }
        self.por_id.retain(|_, q| q.vigente(ahora) || !q.clase.misma_clase(&p.clase));
        let id = p.id;
        self.por_id.insert(id, p);
        Ok(&self.por_id[&id])
    }

    pub(crate) fn quitar(&mut self, id: PropuestaId) -> Option<Propuesta> {
        self.por_id.remove(&id)
    }
}

fn con_rey(fs: &Facciones, f: FaccionId) -> Result<(), ErrorPropuesta> {
    match fs.get(f) {
        None => Err(ErrorDiplomacia::FaccionNoExiste.into()),
        Some(x) if x.rey.is_none() => Err(ErrorPropuesta::SinRey(f)),
        Some(_) => Ok(()),
    }
}

fn distintas_y_existentes(fs: &Facciones, a: FaccionId, b: FaccionId) -> Result<(), ErrorPropuesta> {
    if a == b {
        return Err(ErrorDiplomacia::MismaFaccion.into());
    }
    if !fs.existe(a) || !fs.existe(b) {
        return Err(ErrorDiplomacia::FaccionNoExiste.into());
    }
    Ok(())
}

fn exigir_acuerdo_posible(fs: &Facciones, rs: &Relaciones, a: FaccionId, b: FaccionId) -> Result<(), ErrorPropuesta> {
    rs.validar_acuerdo(fs, a, b)?;
    con_rey(fs, a)?;
    con_rey(fs, b)
}

pub fn exigir_relacion_posible(fs: &Facciones, rs: &Relaciones, rr: &ReglasReputacion, pacto: Pacto, a: FaccionId, b: FaccionId, reputacion_a: i64) -> Result<(), ErrorPropuesta> {
    rs.validar_par(fs, a, b)?;
    con_rey(fs, a)?;
    con_rey(fs, b)?;
    match pacto {
        Pacto::Vasallaje => match [a, b].into_iter().find(|&f| rs.senora_de(f).is_some()) {
            Some(f) => Err(ErrorPropuesta::VasallaDeTercera(f)),
            None => Ok(()),
        },
        Pacto::Alianza if reputacion_a < rr.umbral_bajo_para_embajador => Err(ErrorPropuesta::ReputacionBaja),
        Pacto::Alianza => Ok(()),
    }
}

fn exigir_tope_de_alianzas(fs: &Facciones, rs: &Relaciones, pr: &ReglasPrestigio, a: FaccionId, b: FaccionId) -> Result<(), ErrorPropuesta> {
    match [a, b].into_iter().find(|&f| rs.alianzas_de(f) >= pr.tope_de_alianzas(fs.get(f).map_or(0, |x| x.prestigio))) {
        Some(f) => Err(ErrorPropuesta::TopeAlianzas(f)),
        None => Ok(()),
    }
}

fn experiencia_de_la_fusion(fs: &Facciones, a: FaccionId, b: FaccionId) -> Mil {
    fs.get(a).zip(fs.get(b)).map_or(0, |(x, y)| x.experiencia.max(y.experiencia))
}

fn exigir_que_caben(fs: &Facciones, r: &Reglas, a: FaccionId, b: FaccionId, experiencia: Mil) -> Result<(), ErrorPropuesta> {
    let juntos = fs.get(a).zip(fs.get(b)).map_or(0, |(x, y)| x.sin_marca().count() + y.sin_marca().count());
    if juntos > crate::nivel::maximo_miembros(&r.nivel, crate::nivel::nivel(&r.nivel, experiencia)) as usize {
        return Err(ErrorPropuesta::Llena);
    }
    Ok(())
}

pub fn exigir_anexion_posible(fs: &Facciones, rs: &Relaciones, absorbente: FaccionId, absorbida: FaccionId) -> Result<(), ErrorPropuesta> {
    distintas_y_existentes(fs, absorbente, absorbida)?;
    con_rey(fs, absorbida)?;
    match rs.senora_ajena(absorbida, absorbente) {
        Some(_) => Err(ErrorPropuesta::VasallaDeTercera(absorbida)),
        None => Ok(()),
    }
}

pub fn exigir_fusion_posible(fs: &Facciones, rs: &Relaciones, a: FaccionId, b: FaccionId, nombre: &str, rey: HeroeId) -> Result<String, ErrorPropuesta> {
    distintas_y_existentes(fs, a, b)?;
    con_rey(fs, a)?;
    con_rey(fs, b)?;
    if fs.get(a).unwrap().rey != Some(rey) && fs.get(b).unwrap().rey != Some(rey) {
        return Err(ErrorPropuesta::ReyNoValido);
    }
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(ErrorPropuesta::NombreVacio);
    }
    if !fs.nombre_libre(nombre, &[a, b]) {
        return Err(ErrorPropuesta::NombreDuplicado);
    }
    for (f, otra) in [(a, b), (b, a)] {
        if rs.senora_ajena(f, otra).is_some() {
            return Err(ErrorPropuesta::VasallaDeTercera(f));
        }
    }
    Ok(nombre.to_string())
}

impl Politica {
    #[allow(clippy::too_many_arguments)]
    pub fn proponer_relacion(&mut self, r: &Reglas, rr: &ReglasReputacion, id: PropuestaId, pacto: Pacto, a: FaccionId, b: FaccionId, tributo: Option<Tributo>, por: HeroeId, reputacion_a: i64, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        exigir_relacion_posible(&self.facciones, &self.relaciones, rr, pacto, a, b, reputacion_a)?;
        if pacto == Pacto::Alianza {
            exigir_tope_de_alianzas(&self.facciones, &self.relaciones, &r.prestigio, a, b)?;
        }
        let tributo = (pacto == Pacto::Vasallaje).then(|| tributo.unwrap_or(Tributo::POR_DEFECTO));
        self.propuestas.anadir(Propuesta { id, clase: Clase::Relacion { pacto, a, b, tributo }, propuesta_por: por, creada_en: ahora, expira_en: ahora + r.caducidad_relacion }, ahora)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn responder_relacion(&mut self, rr: &ReglasReputacion, pr: &ReglasPrestigio, id: PropuestaId, aceptar: bool, reputacion_a: i64, batalla_abierta: bool, relacion: RelacionId, ahora: Instante) -> Result<Option<RelacionId>, ErrorPropuesta> {
        let Clase::Relacion { pacto, a, b, tributo } = self.propuestas.vigente(id, ahora)?.clase.clone() else { return Err(ErrorPropuesta::NoExiste) };
        if aceptar {
            exigir_relacion_posible(&self.facciones, &self.relaciones, rr, pacto, a, b, reputacion_a)?;
            if pacto == Pacto::Alianza {
                exigir_tope_de_alianzas(&self.facciones, &self.relaciones, pr, a, b)?;
            }
            if batalla_abierta {
                return Err(ErrorPropuesta::BatallaAbierta);
            }
            self.relaciones.crear(&self.facciones, relacion, pacto.tipo(), a, b, tributo, ahora)?;
        }
        self.propuestas.quitar(id);
        Ok(aceptar.then_some(relacion))
    }

    pub fn proponer_acuerdo(&mut self, r: &Reglas, id: PropuestaId, a: FaccionId, b: FaccionId, por: HeroeId, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        exigir_acuerdo_posible(&self.facciones, &self.relaciones, a, b)?;
        self.propuestas.anadir(Propuesta { id, clase: Clase::Comercio { a, b }, propuesta_por: por, creada_en: ahora, expira_en: ahora + r.caducidad_relacion }, ahora)
    }

    pub fn responder_acuerdo(&mut self, id: PropuestaId, aceptar: bool, batalla_abierta: bool, ahora: Instante) -> Result<Option<(FaccionId, FaccionId)>, ErrorPropuesta> {
        let Clase::Comercio { a, b } = self.propuestas.vigente(id, ahora)?.clase else { return Err(ErrorPropuesta::NoExiste) };
        if aceptar {
            exigir_acuerdo_posible(&self.facciones, &self.relaciones, a, b)?;
            if batalla_abierta {
                return Err(ErrorPropuesta::BatallaAbierta);
            }
            self.relaciones.firmar_acuerdo(a, b, ahora);
        }
        self.propuestas.quitar(id);
        Ok(aceptar.then_some((a, b)))
    }

    pub fn descartar_propuestas_de_acuerdo(&mut self, a: FaccionId, b: FaccionId) -> Vec<PropuestaId> {
        let ids: Vec<PropuestaId> = self.propuestas.iter().filter(|p| matches!(p.clase, Clase::Comercio { .. }) && p.clase.nombra(a) && p.clase.nombra(b)).map(|p| p.id).collect();
        ids.iter().for_each(|&id| {
            self.propuestas.quitar(id);
        });
        ids
    }

    pub fn retirar_propuesta(&mut self, id: PropuestaId, ahora: Instante) -> Result<Propuesta, ErrorPropuesta> {
        self.propuestas.vigente(id, ahora)?;
        Ok(self.propuestas.quitar(id).expect("vigente"))
    }

    pub fn proponer_anexion(&mut self, r: &Reglas, id: PropuestaId, absorbente: FaccionId, absorbida: FaccionId, por: HeroeId, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        exigir_anexion_posible(&self.facciones, &self.relaciones, absorbente, absorbida)?;
        exigir_que_caben(&self.facciones, r, absorbente, absorbida, self.facciones.get(absorbente).map_or(0, |f| f.experiencia))?;
        self.propuestas.anadir(Propuesta { id, clase: Clase::Anexion { absorbente, absorbida }, propuesta_por: por, creada_en: ahora, expira_en: ahora + r.caducidad_anexion }, ahora)
    }

    pub fn responder_anexion(&mut self, r: &Reglas, id: PropuestaId, aceptar: bool, batalla_abierta: bool, ahora: Instante) -> Result<Option<Union>, ErrorPropuesta> {
        let p = self.propuestas.vigente(id, ahora)?;
        let Clase::Anexion { absorbente, absorbida } = p.clase else { return Err(ErrorPropuesta::NoExiste) };
        let por = p.propuesta_por;
        if aceptar {
            exigir_anexion_posible(&self.facciones, &self.relaciones, absorbente, absorbida)?;
            exigir_que_caben(&self.facciones, r, absorbente, absorbida, self.facciones.get(absorbente).map_or(0, |f| f.experiencia))?;
            if !self.facciones.get(absorbente).is_some_and(|f| f.rey == Some(por) || f.embajador == Some(por)) {
                return Err(ErrorPropuesta::ProponenteYaNoEsRey);
            }
            if batalla_abierta {
                return Err(ErrorPropuesta::BatallaAbierta);
            }
        }
        self.propuestas.quitar(id);
        Ok(aceptar.then_some(Union::Anexion { absorbente, absorbida }))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn proponer_fusion(&mut self, r: &Reglas, id: PropuestaId, a: FaccionId, b: FaccionId, nombre: &str, rey: HeroeId, ahora: Instante) -> Result<&Propuesta, ErrorPropuesta> {
        let nombre = exigir_fusion_posible(&self.facciones, &self.relaciones, a, b, nombre, rey)?;
        exigir_que_caben(&self.facciones, r, a, b, experiencia_de_la_fusion(&self.facciones, a, b))?;
        let por = self.facciones.get(a).and_then(|f| f.rey).expect("con Rey");
        self.propuestas.anadir(Propuesta { id, clase: Clase::Fusion { a, b, nombre, rey }, propuesta_por: por, creada_en: ahora, expira_en: ahora + r.caducidad_fusion }, ahora)
    }

    pub fn responder_fusion(&mut self, r: &Reglas, id: PropuestaId, aceptar: bool, batalla_abierta: bool, ahora: Instante) -> Result<Option<Union>, ErrorPropuesta> {
        let p = self.propuestas.vigente(id, ahora)?.clone();
        let Clase::Fusion { a, b, nombre, rey } = p.clase else { return Err(ErrorPropuesta::NoExiste) };
        if aceptar {
            exigir_fusion_posible(&self.facciones, &self.relaciones, a, b, &nombre, rey)?;
            exigir_que_caben(&self.facciones, r, a, b, experiencia_de_la_fusion(&self.facciones, a, b))?;
            if self.facciones.get(a).and_then(|f| f.rey) != Some(p.propuesta_por) {
                return Err(ErrorPropuesta::ProponenteYaNoEsRey);
            }
            if batalla_abierta {
                return Err(ErrorPropuesta::BatallaAbierta);
            }
        }
        self.propuestas.quitar(id);
        Ok(aceptar.then_some(Union::Fusion { a, b, nombre, rey }))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::DIA;
    use crate::relaciones::pruebas::facciones;
    use crate::relaciones::TipoRelacion;
    use asentamiento::Recurso;
    use comercio::datos::{Reglas as ReglasComercio, PUNTO};

    fn mundo(n: FaccionId) -> Politica {
        Politica { facciones: facciones(n), ..Default::default() }
    }

    fn rr() -> ReglasReputacion {
        ReglasComercio::cargar().reputacion
    }

    #[test]
    fn proponer_y_aceptar_una_alianza() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        let p = m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        assert_eq!((p.expira_en, p.propuesta_por), (3 * DIA, 10));
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 2, 1, None, 20, 0, 0).unwrap_err(), ErrorPropuesta::YaPendiente, "una sola en cualquier sentido");
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, true, 0, false, 50, DIA), Ok(Some(50)));
        assert!(m.relaciones.estan_aliadas(1, 2));
        assert_eq!(m.propuestas.get(1), None);
    }

    #[test]
    fn el_acuerdo_comercial_convive_con_la_alianza_y_no_se_firma_en_guerra() {
        let r = Reglas::default();
        let mut m = mundo(3);
        m.relaciones.crear(&m.facciones, 1, TipoRelacion::Alianza, 1, 2, None, 0).unwrap();
        m.proponer_acuerdo(&r, 1, 1, 2, 10, 0).unwrap();
        assert_eq!(m.proponer_acuerdo(&r, 2, 2, 1, 20, 0).unwrap_err(), ErrorPropuesta::YaPendiente, "una sola en cualquier sentido");
        assert_eq!(m.responder_acuerdo(1, true, true, DIA), Err(ErrorPropuesta::BatallaAbierta));
        assert_eq!(m.responder_acuerdo(1, true, false, 3 * DIA), Err(ErrorPropuesta::Caducada));
        assert_eq!(m.responder_acuerdo(1, true, false, DIA), Ok(Some((1, 2))));
        assert_eq!((m.relaciones.acuerdo_entre(2, 1), m.relaciones.estan_aliadas(1, 2)), (Some(DIA), true), "convive con la alianza");
        assert_eq!(m.proponer_acuerdo(&r, 3, 1, 2, 10, DIA).unwrap_err(), ErrorPropuesta::Diplomacia(ErrorDiplomacia::YaHayAcuerdo));
        m.relaciones.terminar(1);
        assert!(m.relaciones.comercian(1, 2));
        m.relaciones.crear(&m.facciones, 2, TipoRelacion::Guerra, 1, 3, None, 0).unwrap();
        assert_eq!(m.proponer_acuerdo(&r, 4, 3, 1, 30, 0).unwrap_err(), ErrorPropuesta::Diplomacia(ErrorDiplomacia::EnGuerra));
        m.relaciones.terminar(2);
        m.proponer_acuerdo(&r, 5, 1, 3, 10, 0).unwrap();
        m.relaciones.crear(&m.facciones, 3, TipoRelacion::Guerra, 3, 1, None, 0).unwrap();
        assert_eq!(m.responder_acuerdo(5, true, false, 0), Err(ErrorPropuesta::Diplomacia(ErrorDiplomacia::EnGuerra)));
        assert_eq!(m.descartar_propuestas_de_acuerdo(1, 3), vec![5]);
        assert_eq!(m.propuestas.get(5), None);
    }

    #[test]
    fn comercian_con_acuerdo_alianza_o_vasallaje_y_no_sin_nada_o_en_guerra() {
        let mut m = mundo(5);
        let rs = &mut m.relaciones;
        assert!(rs.comercian(1, 1), "la misma Facción");
        assert!(!rs.comercian(1, 2), "sin nada");
        rs.firmar_acuerdo(1, 2, 0);
        rs.crear(&m.facciones, 1, TipoRelacion::Alianza, 1, 3, None, 0).unwrap();
        rs.crear(&m.facciones, 2, TipoRelacion::Vasallaje, 4, 1, None, 0).unwrap();
        rs.crear(&m.facciones, 3, TipoRelacion::Guerra, 1, 5, None, 0).unwrap();
        assert!(rs.comercian(2, 1) && rs.comercian(1, 3) && rs.comercian(1, 4) && !rs.comercian(1, 5));
        assert!(rs.romper_acuerdo(2, 1) && !rs.romper_acuerdo(1, 2) && !rs.comercian(1, 2));
    }

    #[test]
    fn rechazar_quita_y_la_caducada_no_se_contesta() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, false, 0, false, 50, 0), Ok(None));
        assert!(m.relaciones.activas().next().is_none() && m.propuestas.get(1).is_none());
        m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 2, true, 0, false, 50, 3 * DIA), Err(ErrorPropuesta::Caducada));
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 9, true, 0, false, 50, 0), Err(ErrorPropuesta::NoExiste));
        m.proponer_relacion(&r, &rr, 3, Pacto::Alianza, 2, 1, None, 20, 0, 3 * DIA).unwrap();
        assert_eq!(m.propuestas.iter().map(|p| p.id).collect::<Vec<_>>(), vec![3]);
    }

    #[test]
    fn la_alianza_pide_la_reputacion_de_quien_propone() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        assert_eq!(m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, -41 * PUNTO, 0).unwrap_err(), ErrorPropuesta::ReputacionBaja);
        assert!(m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, -40 * PUNTO, 0).is_ok(), "en el umbral, sí");
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, true, -41 * PUNTO, false, 50, 0), Err(ErrorPropuesta::ReputacionBaja));
        assert!(m.propuestas.get(1).is_some(), "un rechazo de la regla no la consume");
    }

    #[test]
    fn el_tope_de_alianzas_mira_a_las_dos_facciones_al_proponer_y_al_aceptar() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(4);
        m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        m.responder_relacion(&rr, &r.prestigio, 1, true, 0, false, 50, 0).unwrap();
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 1, 3, None, 10, 0, 0).unwrap_err(), ErrorPropuesta::TopeAlianzas(1));
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 3, 2, None, 30, 0, 0).unwrap_err(), ErrorPropuesta::TopeAlianzas(2));
        m.facciones.get_mut(1).unwrap().prestigio = r.prestigio.alianza_cada - 1;
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 1, 3, None, 10, 0, 0).unwrap_err(), ErrorPropuesta::TopeAlianzas(1));
        m.facciones.get_mut(1).unwrap().prestigio = r.prestigio.alianza_cada;
        m.proponer_relacion(&r, &rr, 2, Pacto::Alianza, 1, 3, None, 10, 0, 0).unwrap();
        m.proponer_relacion(&r, &rr, 3, Pacto::Alianza, 1, 4, None, 10, 0, 0).unwrap();
        m.responder_relacion(&rr, &r.prestigio, 2, true, 0, false, 51, 0).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 3, true, 0, false, 52, 0), Err(ErrorPropuesta::TopeAlianzas(1)));
        assert!(m.propuestas.get(3).is_some(), "un rechazo de la regla no la consume");
    }

    #[test]
    fn el_vasallaje_lleva_tributo_y_no_lo_pacta_quien_ya_es_vasalla() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(3);
        m.proponer_relacion(&r, &rr, 1, Pacto::Vasallaje, 1, 2, None, 10, 0, 0).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, true, 0, false, 50, 0), Ok(Some(50)));
        assert_eq!(m.relaciones.get(50).unwrap().tributo, Some(Tributo::POR_DEFECTO));
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Vasallaje, 2, 3, None, 20, 0, 0).unwrap_err(), ErrorPropuesta::VasallaDeTercera(2));
        assert_eq!(m.proponer_relacion(&r, &rr, 2, Pacto::Vasallaje, 3, 2, None, 30, 0, 0).unwrap_err(), ErrorPropuesta::VasallaDeTercera(2));
        let t = Tributo { recurso: Recurso::Madera, cantidad_por_minuto: 10_000 };
        let p = m.proponer_relacion(&r, &rr, 3, Pacto::Vasallaje, 1, 3, Some(t), 10, 0, 0).unwrap();
        assert_eq!(p.clase, Clase::Relacion { pacto: Pacto::Vasallaje, a: 1, b: 3, tributo: Some(t) });
    }

    #[test]
    fn aceptar_revalida_el_par_y_las_batallas() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, true, 0, true, 50, 0), Err(ErrorPropuesta::BatallaAbierta));
        m.relaciones.declarar_guerra(&m.facciones, 1, 2, 0, &mut || 60).unwrap();
        assert_eq!(m.responder_relacion(&rr, &r.prestigio, 1, true, 0, false, 50, 0), Err(ErrorPropuesta::Diplomacia(ErrorDiplomacia::YaHayRelacion)));
        assert_eq!(m.retirar_propuesta(1, 0).unwrap().id, 1);
        assert_eq!(m.retirar_propuesta(1, 0), Err(ErrorPropuesta::NoExiste));
    }

    #[test]
    fn la_relacion_pide_rey_en_las_dos() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        m.facciones.dejar(20, 0, false).unwrap();
        assert_eq!(m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap_err(), ErrorPropuesta::SinRey(2));
    }

    #[test]
    fn anexion_propuesta_respuesta_y_vasalla_de_tercera() {
        let r = Reglas::default();
        let mut m = mundo(3);
        assert_eq!(m.proponer_anexion(&r, 1, 1, 1, 10, 0).unwrap_err(), ErrorPropuesta::Diplomacia(ErrorDiplomacia::MismaFaccion));
        m.relaciones.crear(&m.facciones, 70, TipoRelacion::Vasallaje, 3, 2, None, 0).unwrap();
        assert_eq!(m.proponer_anexion(&r, 1, 1, 2, 10, 0).unwrap_err(), ErrorPropuesta::VasallaDeTercera(2));
        assert!(m.proponer_anexion(&r, 1, 3, 2, 30, 0).is_ok(), "su propia señora sí puede absorberla");
        assert_eq!(m.proponer_anexion(&r, 2, 2, 3, 20, 0).unwrap_err(), ErrorPropuesta::YaPendiente);
        assert_eq!(m.responder_anexion(&Reglas::default(), 1, true, true, 0), Err(ErrorPropuesta::BatallaAbierta));
        assert_eq!(m.responder_anexion(&Reglas::default(), 1, true, false, DIA), Ok(Some(Union::Anexion { absorbente: 3, absorbida: 2 })));
        assert!(m.propuestas.get(1).is_none());
    }

    #[test]
    fn la_anexion_y_la_fusion_piden_que_los_ciudadanos_sin_marca_quepan_en_la_que_queda() {
        let r = Reglas::default();
        let mut m = mundo(2);
        (100..120).for_each(|h| m.facciones.otorgar(1, h).unwrap());
        (200..210).for_each(|h| m.facciones.otorgar(2, h).unwrap());
        m.facciones.otorgar_marcado(2, 300, crate::faccion::Marca::Permanente).unwrap();
        assert_eq!(m.proponer_anexion(&r, 1, 1, 2, 10, 0).unwrap_err(), ErrorPropuesta::Llena);
        assert_eq!(m.proponer_fusion(&r, 1, 1, 2, "Delta", 10, 0).unwrap_err(), ErrorPropuesta::Llena);
        (200..202).for_each(|h| assert!(m.facciones.quitar(h).is_some()));
        assert!(m.proponer_anexion(&r, 1, 1, 2, 10, 0).is_ok(), "21 + 9 = 30: cabe justo");
        m.facciones.otorgar(2, 201).unwrap();
        assert_eq!(m.responder_anexion(&r, 1, true, false, 0), Err(ErrorPropuesta::Llena));
        assert!(m.propuestas.get(1).is_some(), "la propuesta sigue");
        m.facciones.quitar(201);
        assert!(m.responder_anexion(&r, 1, true, false, 0).is_ok());
        let mut m = mundo(2);
        (100..120).for_each(|h| m.facciones.otorgar(1, h).unwrap());
        (200..210).for_each(|h| m.facciones.otorgar(2, h).unwrap());
        m.facciones.fijar_experiencia(2, crate::nivel::experiencia_minima(&r.nivel, 3));
        assert!(m.proponer_fusion(&r, 1, 1, 2, "Delta", 10, 0).is_ok());
    }

    #[test]
    fn la_fusion_revisa_el_nombre_como_crear_faccion() {
        let m = mundo(3);
        let (fs, rs) = (&m.facciones, &m.relaciones);
        assert_eq!(exigir_fusion_posible(fs, rs, 1, 2, " f3 ", 10), Err(ErrorPropuesta::NombreDuplicado));
        assert_eq!(exigir_fusion_posible(fs, rs, 1, 2, "   ", 10), Err(ErrorPropuesta::NombreVacio));
        assert_eq!(exigir_fusion_posible(fs, rs, 1, 2, "Delta", 10), Ok("Delta".into()));
        assert_eq!(exigir_fusion_posible(fs, rs, 1, 2, "f1", 10), Ok("f1".into()));
        assert_eq!(exigir_fusion_posible(fs, rs, 1, 2, "Delta", 30), Err(ErrorPropuesta::ReyNoValido));
    }

    #[test]
    fn aceptar_una_fusion_exige_que_el_rey_de_a_siga_siendo_quien_la_propuso() {
        let r = Reglas::default();
        let mut m = mundo(2);
        m.facciones.otorgar(1, 11).unwrap();
        let p = m.proponer_fusion(&r, 1, 1, 2, " Delta ", 20, 0).unwrap();
        assert_eq!((p.propuesta_por, p.clase.clone()), (10, Clase::Fusion { a: 1, b: 2, nombre: "Delta".into(), rey: 20 }));
        m.facciones.asignar_rey(1, 11).unwrap();
        assert_eq!(m.responder_fusion(&Reglas::default(), 1, true, false, 0), Err(ErrorPropuesta::ProponenteYaNoEsRey));
        m.facciones.asignar_rey(1, 10).unwrap();
        assert_eq!(m.responder_fusion(&Reglas::default(), 1, true, false, 0), Ok(Some(Union::Fusion { a: 1, b: 2, nombre: "Delta".into(), rey: 20 })));
    }

    #[test]
    fn cada_clase_tiene_su_propia_pendiente() {
        let (r, rr) = (Reglas::default(), rr());
        let mut m = mundo(2);
        m.proponer_relacion(&r, &rr, 1, Pacto::Alianza, 1, 2, None, 10, 0, 0).unwrap();
        assert!(m.proponer_anexion(&r, 2, 1, 2, 10, 0).is_ok());
        assert!(m.proponer_fusion(&r, 3, 2, 1, "Delta", 20, 0).is_ok());
        assert_eq!(m.responder_anexion(&Reglas::default(), 1, true, false, 0), Err(ErrorPropuesta::NoExiste), "la 1 es de relación");
    }
}

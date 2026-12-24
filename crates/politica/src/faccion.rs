use crate::datos::Reglas;
use crate::nivel;
use crate::sigilo::{MotivoSigilo, Sigilo};
use crate::tipos::{FaccionId, HeroeId};
use base::{Instante, Mil};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Derrota {
    Por(FaccionId),
    Colapso,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marca {
    Temporal,
    Permanente,
    Sequito,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rango {
    Recluta,
    Miembro,
    Embajador,
    Rey,
}

impl Rango {
    pub fn nombre(self) -> &'static str {
        ["recluta", "miembro", "embajador", "rey"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Admision {
    #[default]
    ConPermiso,
    Abierta,
    Cerrada,
}

impl Admision {
    pub fn nombre(self) -> &'static str {
        ["con_permiso", "abierta", "cerrada"][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Faccion {
    pub id: FaccionId,
    pub nombre: String,
    pub sigilo: Sigilo,
    pub rey: Option<HeroeId>,
    pub embajador: Option<HeroeId>,
    pub capital_designada_en: Option<Instante>,
    pub experiencia: Mil,
    pub ciudadanos: Vec<HeroeId>,
    pub solicitudes: Vec<HeroeId>,
    pub derrota: Option<Derrota>,
    pub admite_otras_en_ataques: bool,
    pub marcas: BTreeMap<HeroeId, Marca>,
    pub prestigio: i64,
    pub reclutas: BTreeSet<HeroeId>,
    pub admision: Admision,
    pub busca: String,
}

impl Faccion {
    pub fn nivel(&self, r: &Reglas) -> u32 {
        nivel::nivel(&r.nivel, self.experiencia)
    }

    pub fn es_ciudadano(&self, h: HeroeId) -> bool {
        self.ciudadanos.contains(&h)
    }

    pub fn rango(&self, h: HeroeId) -> Option<Rango> {
        if !self.es_ciudadano(h) || self.marcas.contains_key(&h) {
            return None;
        }
        Some(if self.rey == Some(h) {
            Rango::Rey
        } else if self.embajador == Some(h) {
            Rango::Embajador
        } else if self.reclutas.contains(&h) {
            Rango::Recluta
        } else {
            Rango::Miembro
        })
    }

    pub fn sin_marca(&self) -> impl Iterator<Item = HeroeId> + '_ {
        self.ciudadanos.iter().copied().filter(|h| !self.marcas.contains_key(h))
    }

    pub fn permanentes(&self) -> usize {
        self.marcas.values().filter(|&&m| m == Marca::Permanente).count()
    }

    pub fn llena(&self, r: &Reglas) -> bool {
        self.sin_marca().count() >= nivel::maximo_miembros(&r.nivel, self.nivel(r)) as usize
    }

    pub fn sin_sitio_de_permanente(&self, r: &Reglas) -> bool {
        self.permanentes() >= nivel::maximo_permanentes(&r.nivel, self.nivel(r)) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorFaccion {
    NoExiste,
    NombreVacio,
    NombreDuplicado,
    SigiloInvalido,
    SigiloDuplicado,
    YaPertenece,
    CooldownIngreso { libre_en: Instante },
    NoHaPedido,
    NoPertenece,
    EnEjercito,
    NoCiudadano,
    SinRey,
    Llena,
    Marcado,
    Recluta,
    PuertaCerrada,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facciones {
    por_id: BTreeMap<FaccionId, Faccion>,
    de_heroe: BTreeMap<HeroeId, FaccionId>,
    salidas: BTreeMap<HeroeId, Instante>,
}

fn clave_de_nombre(n: &str) -> String {
    n.trim().to_lowercase()
}

impl Facciones {
    pub fn desde(facciones: impl IntoIterator<Item = Faccion>, salidas: BTreeMap<HeroeId, Instante>) -> Self {
        let por_id: BTreeMap<_, _> = facciones.into_iter().map(|f| (f.id, f)).collect();
        let de_heroe = por_id.values().flat_map(|f| f.ciudadanos.iter().map(move |&h| (h, f.id))).collect();
        Self { por_id, de_heroe, salidas }
    }

    pub fn get(&self, id: FaccionId) -> Option<&Faccion> {
        self.por_id.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: FaccionId) -> Option<&mut Faccion> {
        self.por_id.get_mut(&id)
    }

    pub fn existe(&self, id: FaccionId) -> bool {
        self.por_id.contains_key(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Faccion> {
        self.por_id.values()
    }

    pub fn salidas(&self) -> &BTreeMap<HeroeId, Instante> {
        &self.salidas
    }

    pub fn faccion_de(&self, h: HeroeId) -> Option<FaccionId> {
        self.de_heroe.get(&h).copied()
    }

    pub fn nombre_libre(&self, nombre: &str, excepto: &[FaccionId]) -> bool {
        let clave = clave_de_nombre(nombre);
        !self.por_id.values().any(|f| !excepto.contains(&f.id) && clave_de_nombre(&f.nombre) == clave)
    }

    pub fn crear(&mut self, r: &Reglas, id: FaccionId, actor: HeroeId, nombre: &str, sigilo: Option<Sigilo>) -> Result<&Faccion, ErrorFaccion> {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(ErrorFaccion::NombreVacio);
        }
        if !self.nombre_libre(nombre, &[]) {
            return Err(ErrorFaccion::NombreDuplicado);
        }
        if let Some(s) = &sigilo {
            match r.sigilo.motivo_rechazo(s, self.por_id.values().map(|f| &f.sigilo)) {
                Some(MotivoSigilo::Invalido) => return Err(ErrorFaccion::SigiloInvalido),
                Some(MotivoSigilo::Duplicado) => return Err(ErrorFaccion::SigiloDuplicado),
                None => {}
            }
        }
        if self.de_heroe.contains_key(&actor) {
            return Err(ErrorFaccion::YaPertenece);
        }
        let sigilo = sigilo.unwrap_or_else(|| r.sigilo.sigilo_libre(&format!("f-{id}"), self.por_id.values().map(|f| &f.sigilo)));
        self.sin_solicitudes_de(actor);
        self.por_id.insert(
            id,
            Faccion {
                id,
                nombre: nombre.to_string(),
                sigilo,
                rey: Some(actor),
                embajador: None,
                capital_designada_en: None,
                experiencia: 0,
                ciudadanos: vec![actor],
                solicitudes: vec![],
                derrota: None,
                admite_otras_en_ataques: false,
                marcas: BTreeMap::new(),
                prestigio: 0,
                reclutas: BTreeSet::new(),
                admision: Admision::default(),
                busca: String::new(),
            },
        );
        self.de_heroe.insert(actor, id);
        Ok(&self.por_id[&id])
    }

    pub fn crear_vacia(&mut self, r: &Reglas, id: FaccionId) -> &Faccion {
        if self.por_id.contains_key(&id) {
            return &self.por_id[&id];
        }
        let sigilo = r.sigilo.sigilo_libre(&format!("f-{id}"), self.por_id.values().map(|f| &f.sigilo));
        let f = Faccion {
            id,
            nombre: format!("Facción {id}"),
            sigilo,
            rey: None,
            embajador: None,
            capital_designada_en: None,
            experiencia: 0,
            ciudadanos: vec![],
            solicitudes: vec![],
            derrota: None,
            admite_otras_en_ataques: false,
            marcas: BTreeMap::new(),
            prestigio: 0,
            reclutas: BTreeSet::new(),
            admision: Admision::default(),
            busca: String::new(),
        };
        self.por_id.entry(id).or_insert(f)
    }

    pub fn solicitar(&mut self, r: &Reglas, faccion: FaccionId, h: HeroeId, en_ejercito: bool, ahora: Instante) -> Result<bool, ErrorFaccion> {
        if self.de_heroe.contains_key(&h) {
            return Err(ErrorFaccion::YaPertenece);
        }
        let libre = self.libre_en(r, h, ahora);
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if f.admision == Admision::Cerrada {
            return Err(ErrorFaccion::PuertaCerrada);
        }
        if en_ejercito {
            return Err(ErrorFaccion::EnEjercito);
        }
        if let Some(libre_en) = libre {
            return Err(ErrorFaccion::CooldownIngreso { libre_en });
        }
        if f.solicitudes.contains(&h) {
            return Ok(false);
        }
        if f.llena(r) {
            return Err(ErrorFaccion::Llena);
        }
        f.solicitudes.push(h);
        Ok(true)
    }

    pub fn libre_en(&self, r: &Reglas, h: HeroeId, ahora: Instante) -> Option<Instante> {
        self.salidas.get(&h).map(|&salio| salio + r.cooldown_ingreso).filter(|&x| ahora < x)
    }

    pub fn cancelar_solicitud(&mut self, faccion: FaccionId, h: HeroeId) -> Result<(), ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if !f.solicitudes.contains(&h) {
            return Err(ErrorFaccion::NoHaPedido);
        }
        f.solicitudes.retain(|&x| x != h);
        Ok(())
    }

    pub fn responder(&mut self, r: &Reglas, faccion: FaccionId, h: HeroeId, aceptar: bool, en_ejercito: bool) -> Result<(), ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if !f.solicitudes.contains(&h) {
            return Err(ErrorFaccion::NoHaPedido);
        }
        if aceptar && en_ejercito {
            return Err(ErrorFaccion::EnEjercito);
        }
        if aceptar && f.llena(r) {
            return Err(ErrorFaccion::Llena);
        }
        if !aceptar {
            f.solicitudes.retain(|&x| x != h);
            return Ok(());
        }
        self.otorgar(faccion, h)?;
        let f = self.por_id.get_mut(&faccion).expect("existe");
        if f.rey != Some(h) {
            f.reclutas.insert(h);
        }
        Ok(())
    }

    pub fn ascender(&mut self, faccion: FaccionId, h: HeroeId) -> Result<bool, ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if !f.es_ciudadano(h) {
            return Err(ErrorFaccion::NoCiudadano);
        }
        if f.marcas.contains_key(&h) {
            return Err(ErrorFaccion::Marcado);
        }
        Ok(f.reclutas.remove(&h))
    }

    pub fn fijar_admision(&mut self, faccion: FaccionId, admision: Admision) -> Result<bool, ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        Ok(std::mem::replace(&mut f.admision, admision) != admision)
    }

    pub fn fijar_busca(&mut self, faccion: FaccionId, busca: &str) -> Result<bool, ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        let antes = std::mem::replace(&mut f.busca, busca.to_owned());
        Ok(antes != busca)
    }

    pub fn otorgar(&mut self, faccion: FaccionId, h: HeroeId) -> Result<(), ErrorFaccion> {
        match self.de_heroe.get(&h) {
            Some(&f) if f == faccion => return Ok(()),
            Some(_) => return Err(ErrorFaccion::YaPertenece),
            None => {}
        }
        if !self.por_id.contains_key(&faccion) {
            return Err(ErrorFaccion::NoExiste);
        }
        self.sin_solicitudes_de(h);
        let f = self.por_id.get_mut(&faccion).expect("existe");
        f.ciudadanos.push(h);
        f.rey.get_or_insert(h);
        self.de_heroe.insert(h, faccion);
        Ok(())
    }

    pub fn otorgar_marcado(&mut self, faccion: FaccionId, h: HeroeId, marca: Marca) -> Result<(), ErrorFaccion> {
        if self.de_heroe.contains_key(&h) {
            return Err(ErrorFaccion::YaPertenece);
        }
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        f.ciudadanos.push(h);
        f.marcas.insert(h, marca);
        self.de_heroe.insert(h, faccion);
        self.sin_solicitudes_de(h);
        Ok(())
    }

    pub fn marca_de(&self, h: HeroeId) -> Option<Marca> {
        self.por_id.get(self.de_heroe.get(&h)?)?.marcas.get(&h).copied()
    }

    fn sin_solicitudes_de(&mut self, h: HeroeId) {
        self.por_id.values_mut().for_each(|f| f.solicitudes.retain(|&x| x != h));
    }

    pub fn quitar(&mut self, h: HeroeId) -> Option<FaccionId> {
        let id = self.de_heroe.remove(&h)?;
        let f = self.por_id.get_mut(&id).expect("índice coherente");
        f.ciudadanos.retain(|&x| x != h);
        f.marcas.remove(&h);
        f.reclutas.remove(&h);
        let era_rey = f.rey == Some(h);
        if era_rey {
            let nuevo = f.sin_marca().find(|x| !f.reclutas.contains(x)).or_else(|| f.sin_marca().next());
            f.rey = nuevo;
            nuevo.map(|n| f.reclutas.remove(&n));
        }
        if f.embajador == Some(h) || era_rey && f.embajador == f.rey {
            f.embajador = None;
        }
        Some(id)
    }

    pub fn dejar(&mut self, h: HeroeId, ahora: Instante, en_ejercito: bool) -> Result<FaccionId, ErrorFaccion> {
        if !self.de_heroe.contains_key(&h) {
            return Err(ErrorFaccion::NoPertenece);
        }
        if self.marca_de(h).is_some() {
            return Err(ErrorFaccion::Marcado);
        }
        if en_ejercito {
            return Err(ErrorFaccion::EnEjercito);
        }
        let faccion = self.quitar(h).expect("es ciudadano");
        self.salidas.insert(h, ahora);
        Ok(faccion)
    }

    pub fn asignar_rey(&mut self, faccion: FaccionId, h: HeroeId) -> Result<(), ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if !f.es_ciudadano(h) {
            return Err(ErrorFaccion::NoCiudadano);
        }
        if f.marcas.contains_key(&h) {
            return Err(ErrorFaccion::Marcado);
        }
        if f.reclutas.contains(&h) && f.sin_marca().any(|x| !f.reclutas.contains(&x)) {
            return Err(ErrorFaccion::Recluta);
        }
        f.reclutas.remove(&h);
        f.rey = Some(h);
        Ok(())
    }

    pub fn asignar_embajador(&mut self, faccion: FaccionId, h: HeroeId) -> Result<(), ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        if f.rey.is_none() {
            return Err(ErrorFaccion::SinRey);
        }
        if !f.es_ciudadano(h) {
            return Err(ErrorFaccion::NoCiudadano);
        }
        if f.marcas.contains_key(&h) {
            return Err(ErrorFaccion::Marcado);
        }
        if f.reclutas.contains(&h) {
            return Err(ErrorFaccion::Recluta);
        }
        f.embajador = Some(h);
        Ok(())
    }

    pub fn admitir_otras(&mut self, faccion: FaccionId, admitir: bool) -> Result<bool, ErrorFaccion> {
        let f = self.por_id.get_mut(&faccion).ok_or(ErrorFaccion::NoExiste)?;
        Ok(std::mem::replace(&mut f.admite_otras_en_ataques, admitir) != admitir)
    }

    pub fn aplicar_experiencia(&mut self, r: &Reglas, faccion: FaccionId, delta: Mil) -> Option<u32> {
        let f = self.por_id.get_mut(&faccion).filter(|_| delta > 0)?;
        let antes = f.nivel(r);
        f.experiencia = f.experiencia.saturating_add(delta);
        let despues = f.nivel(r);
        (despues > antes).then_some(despues)
    }

    pub fn sumar_prestigio(&mut self, faccion: FaccionId, delta: i64) -> Option<i64> {
        let f = self.por_id.get_mut(&faccion).filter(|_| delta > 0)?;
        f.prestigio = f.prestigio.saturating_add(delta);
        Some(f.prestigio)
    }

    pub fn fijar_experiencia(&mut self, faccion: FaccionId, experiencia: Mil) -> bool {
        self.por_id.get_mut(&faccion).is_some_and(|f| std::mem::replace(&mut f.experiencia, experiencia) != experiencia)
    }

    pub fn registrar_derrota(&mut self, perdedora: FaccionId, ganadora: Option<FaccionId>) {
        if let Some(f) = self.por_id.get_mut(&perdedora) {
            f.derrota = Some(ganadora.map_or(Derrota::Colapso, Derrota::Por));
        }
    }

    pub fn anular_derrota(&mut self, faccion: FaccionId) {
        if let Some(f) = self.por_id.get_mut(&faccion) {
            f.derrota = None;
        }
    }

    pub fn insertar(&mut self, f: Faccion) {
        f.ciudadanos.iter().for_each(|&h| {
            self.de_heroe.insert(h, f.id);
        });
        self.por_id.insert(f.id, f);
    }

    pub(crate) fn eliminar(&mut self, id: FaccionId) -> Option<Faccion> {
        let f = self.por_id.remove(&id)?;
        f.ciudadanos.iter().for_each(|h| {
            self.de_heroe.remove(h);
        });
        Some(f)
    }

    pub(crate) fn unir_ciudadanos(&mut self, faccion: FaccionId, nuevos: &[HeroeId]) {
        for &h in nuevos {
            match self.de_heroe.insert(h, faccion) {
                Some(o) if o == faccion => continue,
                Some(otra) => {
                    if let Some(o) = self.por_id.get_mut(&otra) {
                        o.ciudadanos.retain(|&x| x != h);
                        if o.reclutas.remove(&h) {
                            self.por_id.get_mut(&faccion).expect("existe").reclutas.insert(h);
                        }
                    }
                }
                None => {}
            }
            self.por_id.get_mut(&faccion).expect("existe").ciudadanos.push(h);
        }
    }
}

#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    use crate::datos::DIA;

    pub(crate) fn r() -> Reglas {
        Reglas::default()
    }

    pub(crate) fn con_faccion(fs: &mut Facciones, id: FaccionId, nombre: &str, rey: HeroeId, mas: &[HeroeId]) {
        fs.crear(&r(), id, rey, nombre, None).unwrap();
        for &h in mas {
            fs.otorgar(id, h).unwrap();
        }
    }

    #[test]
    fn un_marcado_es_ciudadano_pero_nunca_rey_ni_embajador_y_no_deja_la_faccion() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        fs.otorgar_marcado(1, 20, Marca::Permanente).unwrap();
        assert_eq!((fs.faccion_de(20), fs.marca_de(20), fs.marca_de(11)), (Some(1), Some(Marca::Permanente), None));
        assert_eq!(fs.get(1).unwrap().sin_marca().collect::<Vec<_>>(), [10, 11], "en orden de ingreso, sin el marcado");
        assert_eq!(fs.otorgar_marcado(1, 20, Marca::Temporal), Err(ErrorFaccion::YaPertenece));
        assert_eq!(fs.asignar_rey(1, 20), Err(ErrorFaccion::Marcado));
        assert_eq!(fs.asignar_embajador(1, 20), Err(ErrorFaccion::Marcado));
        assert_eq!(fs.dejar(20, 5, false), Err(ErrorFaccion::Marcado));
        assert!(fs.quitar(20).is_some());
        assert_eq!((fs.faccion_de(20), fs.marca_de(20)), (None, None));
        assert!(fs.get(1).unwrap().marcas.is_empty());
    }

    #[test]
    fn la_sucesion_salta_a_los_marcados_y_sin_ninguno_sin_marca_la_faccion_queda_sin_rey() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        fs.otorgar_marcado(1, 20, Marca::Temporal).unwrap();
        fs.otorgar(1, 11).unwrap();
        fs.dejar(10, 0, false).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, Some(11), "el marcado entró antes, pero no hereda");
        fs.dejar(11, 0, false).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, None, "solo queda el marcado: sin Rey");
    }

    #[test]
    fn la_ciudadania_marcada_no_da_el_trono_de_una_faccion_sin_rey() {
        let mut fs = Facciones::default();
        fs.crear_vacia(&r(), 3);
        fs.otorgar_marcado(3, 20, Marca::Permanente).unwrap();
        assert_eq!(fs.get(3).unwrap().rey, None);
        fs.otorgar(3, 11).unwrap();
        assert_eq!(fs.get(3).unwrap().rey, Some(11));
    }

    fn hacer_recluta(fs: &mut Facciones, h: HeroeId) {
        fs.get_mut(1).unwrap().reclutas.insert(h);
    }

    #[test]
    fn el_rango_sale_del_trono_la_embajada_y_los_reclutas_y_el_marcado_no_tiene() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11, 12, 13]);
        fs.otorgar_marcado(1, 20, Marca::Temporal).unwrap();
        hacer_recluta(&mut fs, 12);
        fs.asignar_embajador(1, 11).unwrap();
        let f = fs.get(1).unwrap();
        let rangos: Vec<_> = [10, 11, 12, 13, 20, 99].map(|h| f.rango(h)).into_iter().collect();
        assert_eq!(rangos, [Some(Rango::Rey), Some(Rango::Embajador), Some(Rango::Recluta), Some(Rango::Miembro), None, None]);
        assert!(Rango::Recluta < Rango::Miembro && Rango::Miembro < Rango::Embajador);
        assert_eq!(fs.asignar_embajador(1, 12), Err(ErrorFaccion::Recluta));
        assert_eq!(fs.asignar_rey(1, 12), Err(ErrorFaccion::Recluta), "quedan Miembros");
    }

    #[test]
    fn el_trono_pasa_al_primer_miembro_por_ingreso_y_solo_sin_ellos_a_un_recluta() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11, 12, 13]);
        hacer_recluta(&mut fs, 11);
        hacer_recluta(&mut fs, 13);
        fs.dejar(10, 0, false).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, Some(12), "11 entró antes, pero es Recluta");
        fs.dejar(12, 0, false).unwrap();
        let f = fs.get(1).unwrap();
        assert_eq!((f.rey, f.rango(11)), (Some(11), Some(Rango::Rey)));
        assert_eq!(f.reclutas.iter().copied().collect::<Vec<_>>(), [13], "quien sube al trono deja de ser Recluta y el que se va no deja rastro");
        assert_eq!(fs.asignar_rey(1, 13), Err(ErrorFaccion::Recluta));
        let mut sin_miembros = fs.get(1).unwrap().clone();
        (sin_miembros.rey, sin_miembros.ciudadanos) = (None, vec![13]);
        fs.insertar(sin_miembros);
        assert_eq!(fs.asignar_rey(1, 13), Ok(()), "sin Miembros, el trono puede ir a un Recluta");
    }

    #[test]
    fn al_cambiar_de_faccion_el_recluta_sigue_siendolo() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        con_faccion(&mut fs, 2, "Troya", 20, &[]);
        hacer_recluta(&mut fs, 11);
        fs.unir_ciudadanos(2, &[11]);
        assert!(fs.get(1).unwrap().reclutas.is_empty());
        assert_eq!(fs.get(2).unwrap().rango(11), Some(Rango::Recluta));
    }

    #[test]
    fn crear_hace_al_actor_primer_ciudadano_y_rey() {
        let mut fs = Facciones::default();
        let f = fs.crear(&r(), 1, 10, "  Micenas ", None).unwrap();
        assert_eq!((f.nombre.as_str(), f.rey, f.embajador, f.ciudadanos.clone(), f.experiencia), ("Micenas", Some(10), None, vec![10], 0));
        assert_eq!(f.nivel(&r()), 1);
        assert_eq!(f.sigilo, r().sigilo.sigilo_libre("f-1", [].iter()));
        assert_eq!(fs.faccion_de(10), Some(1));
    }

    #[test]
    fn crear_valida_nombre_sigilo_pertenencia_y_cooldown_en_orden() {
        let mut fs = Facciones::default();
        let r = r();
        assert_eq!(fs.crear(&r, 1, 10, "   ", None).unwrap_err(), ErrorFaccion::NombreVacio);
        fs.crear(&r, 1, 10, "Micenas", None).unwrap();
        assert_eq!(fs.crear(&r, 2, 11, " MICENAS", None).unwrap_err(), ErrorFaccion::NombreDuplicado, "sin mirar mayúsculas");
        let ocupado = fs.get(1).unwrap().sigilo.clone();
        assert_eq!(fs.crear(&r, 2, 11, "Troya", Some(ocupado.clone())).unwrap_err(), ErrorFaccion::SigiloDuplicado);
        let mut malo = ocupado;
        malo.forma = "inventada".into();
        assert_eq!(fs.crear(&r, 2, 11, "Troya", Some(malo)).unwrap_err(), ErrorFaccion::SigiloInvalido);
        assert_eq!(fs.crear(&r, 2, 10, "Troya", None).unwrap_err(), ErrorFaccion::YaPertenece, "1 héroe, 1 Facción");
        fs.crear(&r, 2, 11, "Troya", None).unwrap();
        fs.dejar(10, 5 * DIA, false).unwrap();
        fs.dejar(11, 5 * DIA, false).unwrap();
        fs.otorgar(2, 12).unwrap();
        fs.get_mut(2).unwrap().solicitudes.push(10);
        assert!(fs.crear(&r, 3, 10, "Tebas", None).is_ok(), "sin cooldown de creación");
        assert_eq!(fs.get(2).unwrap().solicitudes, Vec::<HeroeId>::new(), "crear borra sus solicitudes en otras");
    }

    #[test]
    fn tras_dejarla_no_pide_el_ingreso_en_ninguna_hasta_que_pasa_el_cooldown() {
        let mut fs = Facciones::default();
        let r = r();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        con_faccion(&mut fs, 2, "Troya", 20, &[]);
        fs.dejar(11, 5 * DIA, false).unwrap();
        let libre_en = 5 * DIA + r.cooldown_ingreso;
        assert_eq!(fs.solicitar(&r, 2, 11, false, 5 * DIA), Err(ErrorFaccion::CooldownIngreso { libre_en }), "en otra");
        assert_eq!(fs.solicitar(&r, 1, 11, false, libre_en - 1), Err(ErrorFaccion::CooldownIngreso { libre_en }), "tampoco en la que deja");
        assert_eq!(fs.solicitar(&r, 1, 11, false, libre_en), Ok(true));
    }

    #[test]
    fn el_solicitante_cancela_su_solicitud_y_las_demas_siguen() {
        let mut fs = Facciones::default();
        let r = r();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        con_faccion(&mut fs, 2, "Troya", 20, &[]);
        fs.solicitar(&r, 1, 30, false, 0).unwrap();
        fs.solicitar(&r, 2, 30, false, 0).unwrap();
        assert_eq!(fs.cancelar_solicitud(1, 30), Ok(()));
        assert_eq!(fs.get(1).unwrap().solicitudes, Vec::<HeroeId>::new());
        assert_eq!(fs.get(2).unwrap().solicitudes, vec![30]);
        assert_eq!(fs.cancelar_solicitud(1, 30), Err(ErrorFaccion::NoHaPedido), "ya no la tiene");
        assert_eq!(fs.cancelar_solicitud(9, 30), Err(ErrorFaccion::NoExiste));
        assert_eq!(fs.solicitar(&r, 1, 30, false, 0), Ok(true));
    }

    #[test]
    fn pedir_entra_en_la_lista_una_vez_y_un_ciudadano_no_pide() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        assert_eq!(fs.solicitar(&r(), 1, 20, false, 0), Ok(true));
        assert_eq!(fs.solicitar(&r(), 1, 20, false, 0), Ok(false), "pedir dos veces es pedir lo mismo");
        assert_eq!(fs.get(1).unwrap().solicitudes, vec![20]);
        assert_eq!(fs.solicitar(&r(), 1, 11, false, 0), Err(ErrorFaccion::YaPertenece));
        assert_eq!(fs.solicitar(&r(), 9, 21, false, 0), Err(ErrorFaccion::NoExiste));
        assert_eq!(fs.solicitar(&r(), 1, 22, true, 0), Err(ErrorFaccion::EnEjercito));
        assert_eq!(fs.responder(&r(), 1, 20, true, true), Err(ErrorFaccion::EnEjercito));
        assert_eq!(fs.responder(&r(), 1, 20, false, true), Ok(()));
    }

    #[test]
    fn con_la_faccion_llena_no_se_acepta_a_nadie_y_los_marcados_no_ocupan_plaza() {
        let mut fs = Facciones::default();
        let ciudadanos: Vec<HeroeId> = (11..=38).collect();
        con_faccion(&mut fs, 1, "Micenas", 10, &ciudadanos);
        fs.solicitar(&r(), 1, 200, false, 0).unwrap();
        fs.solicitar(&r(), 1, 201, false, 0).unwrap();
        fs.otorgar(1, 39).unwrap();
        (100..103).for_each(|m| fs.otorgar_marcado(1, m, if m == 100 { Marca::Permanente } else { Marca::Temporal }).unwrap());
        assert_eq!(fs.get(1).unwrap().sin_marca().count(), 30);
        assert_eq!(fs.solicitar(&r(), 1, 202, false, 0), Err(ErrorFaccion::Llena), "llena, ni se pide");
        assert_eq!(fs.solicitar(&r(), 1, 200, false, 0), Ok(false), "pedir de nuevo lo que ya estaba pedido no cambia nada");
        assert_eq!(fs.responder(&r(), 1, 200, true, false), Err(ErrorFaccion::Llena));
        assert_eq!(fs.get(1).unwrap().solicitudes, vec![200, 201], "la solicitud sigue ahí");
        assert_eq!(fs.responder(&r(), 1, 200, false, false), Ok(()), "denegar sí");
        assert!(fs.quitar(100).is_some());
        assert_eq!(fs.responder(&r(), 1, 201, true, false), Err(ErrorFaccion::Llena), "un marcado que se va no abre plaza");
        assert!(fs.quitar(39).is_some());
        assert_eq!(fs.responder(&r(), 1, 201, true, false), Ok(()));
        fs.otorgar(1, 202).unwrap();
        assert_eq!(fs.get(1).unwrap().sin_marca().count(), 31);
        assert!(fs.get(1).unwrap().llena(&r()));
    }

    #[test]
    fn sin_sitio_de_permanente_cuenta_solo_los_permanentes() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        (100..115).for_each(|m| fs.otorgar_marcado(1, m, Marca::Temporal).unwrap());
        assert!(!fs.get(1).unwrap().sin_sitio_de_permanente(&r()), "los temporales no cuentan");
        (200..214).for_each(|m| fs.otorgar_marcado(1, m, Marca::Permanente).unwrap());
        assert!(!fs.get(1).unwrap().sin_sitio_de_permanente(&r()), "14 de 15");
        fs.otorgar_marcado(1, 214, Marca::Permanente).unwrap();
        assert!(fs.get(1).unwrap().sin_sitio_de_permanente(&r()), "15 de 15 en el nivel 1");
        fs.otorgar_marcado(1, 215, Marca::Permanente).unwrap();
        assert!(fs.get(1).unwrap().sin_sitio_de_permanente(&r()), "por encima también, y nadie se despide");
        assert_eq!(fs.get(1).unwrap().permanentes(), 16);
    }

    #[test]
    fn aceptada_da_ciudadania_y_quita_todas_las_solicitudes_denegada_solo_la_quita() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        con_faccion(&mut fs, 2, "Troya", 30, &[]);
        fs.solicitar(&r(), 1, 20, false, 0).unwrap();
        fs.solicitar(&r(), 2, 20, false, 0).unwrap();
        fs.solicitar(&r(), 1, 21, false, 0).unwrap();
        fs.responder(&r(), 1, 21, false, false).unwrap();
        assert_eq!(fs.get(1).unwrap().solicitudes, vec![20]);
        assert_eq!(fs.faccion_de(21), None);
        fs.responder(&r(), 1, 20, true, false).unwrap();
        assert_eq!(fs.get(1).unwrap().ciudadanos, vec![10, 20]);
        assert!(fs.get(1).unwrap().solicitudes.is_empty() && fs.get(2).unwrap().solicitudes.is_empty());
        assert_eq!(fs.responder(&r(), 2, 20, true, false), Err(ErrorFaccion::NoHaPedido));
    }

    #[test]
    fn la_sucesion_va_por_orden_de_ingreso() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11, 12]);
        fs.asignar_embajador(1, 11).unwrap();
        assert_eq!(fs.dejar(10, 0, false), Ok(1));
        let f = fs.get(1).unwrap();
        assert_eq!((f.rey, f.embajador, f.ciudadanos.clone()), (Some(11), None, vec![11, 12]));
        fs.dejar(12, 0, false).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, Some(11));
        fs.dejar(11, 0, false).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, None);
        assert_eq!(fs.dejar(11, 0, false), Err(ErrorFaccion::NoPertenece));
    }

    #[test]
    fn el_embajador_que_se_va_libera_su_cargo() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11, 12]);
        fs.asignar_embajador(1, 12).unwrap();
        fs.dejar(12, 0, false).unwrap();
        assert_eq!((fs.get(1).unwrap().rey, fs.get(1).unwrap().embajador), (Some(10), None));
    }

    #[test]
    fn q7_no_se_deja_la_faccion_dentro_de_un_ejercito_ni_siquiera_solo() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        assert_eq!(fs.dejar(11, 0, true), Err(ErrorFaccion::EnEjercito));
        assert_eq!(fs.dejar(10, 0, true), Err(ErrorFaccion::EnEjercito), "el Rey, solo en su ejército, tampoco");
        assert_eq!(fs.faccion_de(11), Some(1), "sigue dentro");
        assert!(fs.salidas().is_empty());
    }

    #[test]
    fn rey_y_embajador_solo_entre_ciudadanos() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[11]);
        assert_eq!(fs.asignar_rey(1, 99), Err(ErrorFaccion::NoCiudadano));
        assert_eq!(fs.asignar_embajador(1, 99), Err(ErrorFaccion::NoCiudadano));
        fs.asignar_embajador(1, 10).unwrap();
        assert_eq!(fs.get(1).unwrap().embajador, Some(10), "el Embajador puede ser el propio Rey");
        fs.asignar_rey(1, 11).unwrap();
        let f = fs.get(1).unwrap();
        assert_eq!((f.rey, f.embajador), (Some(11), Some(10)), "traspaso: el Embajador no se toca");
        fs.dejar(11, 0, false).unwrap();
        fs.dejar(10, 0, false).unwrap();
        assert_eq!(fs.asignar_embajador(1, 10), Err(ErrorFaccion::SinRey));
    }

    #[test]
    fn la_experiencia_es_monotona_y_sube_el_nivel_en_el_momento() {
        let r = r();
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        fs.get_mut(1).unwrap().experiencia = 95_000;
        assert_eq!(fs.aplicar_experiencia(&r, 1, 1_000), None, "sin cruzar el umbral");
        assert_eq!(fs.aplicar_experiencia(&r, 1, -50_000), None);
        assert_eq!(fs.get(1).unwrap().experiencia, 96_000, "lo negativo se ignora");
        assert_eq!(fs.aplicar_experiencia(&r, 1, 10_000), Some(2), "cruzando: nivel 2 en el acto");
        assert_eq!(fs.aplicar_experiencia(&r, 9, 10_000), None);
    }

    #[test]
    fn el_prestigio_solo_sube() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        assert_eq!(fs.sumar_prestigio(1, 5), Some(5));
        assert_eq!(fs.sumar_prestigio(1, 50), Some(55));
        assert_eq!((fs.sumar_prestigio(1, 0), fs.sumar_prestigio(1, -20), fs.sumar_prestigio(9, 5)), (None, None, None), "ni se pierde ni se suma a quien no existe");
        assert_eq!(fs.get(1).unwrap().prestigio, 55);
    }

    #[test]
    fn la_derrota_se_anota_y_se_anula_al_fundar() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        fs.registrar_derrota(1, Some(2));
        assert_eq!(fs.get(1).unwrap().derrota, Some(Derrota::Por(2)));
        fs.registrar_derrota(1, None);
        assert_eq!(fs.get(1).unwrap().derrota, Some(Derrota::Colapso));
        fs.anular_derrota(1);
        assert_eq!(fs.get(1).unwrap().derrota, None);
    }

    #[test]
    fn una_faccion_vacia_vuelve_a_tener_rey_y_el_indice_se_reconstruye() {
        let mut fs = Facciones::default();
        con_faccion(&mut fs, 1, "Micenas", 10, &[]);
        fs.dejar(10, 0, false).unwrap();
        fs.otorgar(1, 20).unwrap();
        assert_eq!(fs.get(1).unwrap().rey, Some(20));
        let copia = Facciones::desde(fs.iter().cloned().collect::<Vec<_>>(), fs.salidas().clone());
        assert_eq!(copia, fs);
        assert_eq!(fs.admitir_otras(1, true), Ok(true));
        assert_eq!(fs.admitir_otras(1, true), Ok(false));
    }

    #[test]
    fn la_que_nombra_la_administracion_nace_vacia_y_su_primer_ciudadano_es_rey() {
        let mut fs = Facciones::default();
        let f = fs.crear_vacia(&r(), 7);
        assert_eq!((f.nombre.as_str(), f.rey, f.ciudadanos.len()), ("Facción 7", None, 0));
        fs.otorgar(7, 30).unwrap();
        fs.otorgar(7, 31).unwrap();
        assert_eq!((fs.get(7).unwrap().rey, fs.faccion_de(31)), (Some(30), Some(7)));
        assert_eq!(fs.crear_vacia(&r(), 7).ciudadanos, vec![30, 31], "si ya existe, no la toca");
    }
}

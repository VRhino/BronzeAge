use crate::codec::{ErrorFormato, Escritor, Lector};
use crate::estado::Asentamiento;
use crate::estado_comercio::ETIQUETA;
use base::Instante;
use std::collections::BTreeMap;

pub(crate) fn entidad_relevo(heroe: u64) -> u64 {
    (41 * ETIQUETA) | heroe
}

pub(crate) fn entidad_abandono(faccion: u32) -> u64 {
    (42 * ETIQUETA) | u64::from(faccion)
}

pub(crate) const ENTIDAD_REVISION: u64 = 41 * ETIQUETA;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Abandono {
    pub desde: Instante,
    pub caida: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvisoGuardado {
    pub version: u64,
    pub codigo: String,
    pub datos: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Buzon {
    pub desde: u64,
    pub avisos: Vec<AvisoGuardado>,
}

impl Buzon {
    pub fn guardar(&mut self, aviso: AvisoGuardado, por_codigo: usize) {
        let del_codigo = |a: &AvisoGuardado| a.codigo == aviso.codigo;
        if self.avisos.iter().filter(|a| del_codigo(a)).count() >= por_codigo {
            let viejo = self.avisos.iter().position(del_codigo).expect("contado");
            self.avisos.remove(viejo);
        }
        self.avisos.push(aviso);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EstadoAusencia {
    pub abandonos: BTreeMap<u32, Abandono>,
    pub revision_en: Option<Instante>,
    pub buzones: BTreeMap<u64, Buzon>,
}

impl EstadoAusencia {
    pub fn abandonada(&self, faccion: u32) -> bool {
        self.abandonos.get(&faccion).is_some_and(|a| a.caida)
    }

    pub fn funciona(&self, a: &Asentamiento) -> bool {
        a.economia.tomada.is_none() && !self.abandonada(a.faccion)
    }

    pub(crate) fn escribir(&self, w: &mut Escritor) {
        w.u64(self.abandonos.len() as u64);
        for (&f, a) in &self.abandonos {
            w.u32(f);
            w.i64(a.desde);
            w.bool(a.caida);
        }
        w.opt_i64(self.revision_en);
        w.u64(self.buzones.len() as u64);
        for (&heroe, b) in &self.buzones {
            w.u64(heroe);
            w.u64(b.desde);
            w.u64(b.avisos.len() as u64);
            for a in &b.avisos {
                w.u64(a.version);
                w.texto(&a.codigo);
                w.bytes(&a.datos);
            }
        }
    }

    pub(crate) fn leer(r: &mut Lector) -> Result<Self, ErrorFormato> {
        let mut abandonos = BTreeMap::new();
        for _ in 0..r.cuenta()? {
            abandonos.insert(r.u32()?, Abandono { desde: r.i64()?, caida: r.bool()? });
        }
        let revision_en = r.opt_i64()?;
        let mut buzones = BTreeMap::new();
        for _ in 0..r.cuenta()? {
            let (heroe, desde) = (r.u64()?, r.u64()?);
            let avisos = (0..r.cuenta()?).map(|_| Ok(AvisoGuardado { version: r.u64()?, codigo: r.texto()?, datos: r.bytes()?.to_vec() })).collect::<Result<_, ErrorFormato>>()?;
            buzones.insert(heroe, Buzon { desde, avisos });
        }
        Ok(EstadoAusencia { abandonos, revision_en, buzones })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_foto_guarda_los_plazos_en_tiempo_de_mundo() {
        let e = EstadoAusencia { abandonos: BTreeMap::from([(3, Abandono { desde: 5, caida: true }), (7, Abandono { desde: 9, caida: false })]), revision_en: Some(11), buzones: BTreeMap::from([(4, Buzon { desde: 2, avisos: vec![AvisoGuardado { version: 3, codigo: "un_codigo".into(), datos: vec![1, 2] }] })]) };
        let mut w = Escritor(vec![]);
        e.escribir(&mut w);
        let mut r = Lector::nuevo(&w.0);
        assert_eq!(EstadoAusencia::leer(&mut r).unwrap(), e);
        r.fin().unwrap();
    }
}

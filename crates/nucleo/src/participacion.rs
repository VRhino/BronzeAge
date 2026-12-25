use crate::codec::{ErrorFormato, Escritor, Lector};
use base::Instante;
use std::collections::BTreeMap;

pub const DOC_PARTICIPACION: &str = include_str!("../../../Docs/Mechanics/Participacion.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reglas {
    pub defensa: u64,
    pub batalla_ganada: u64,
    pub guarnicion_al_dia: u64,
    pub batalla_sin_heroe: u64,
    pub sin_heroe_al_dia: u64,
    pub destacados: usize,
}

impl Reglas {
    pub fn cargar() -> Self {
        let v = asentamiento::datos::bloque_de(DOC_PARTICIPACION, "PARTICIPACION").unwrap_or_else(|e| panic!("{e}"));
        let campo = |c: &str| v.get(c).and_then(|x| x.as_u64()).unwrap_or_else(|| panic!("bloque PARTICIPACION: falta `{c}`"));
        Self { defensa: campo("defensa"), batalla_ganada: campo("batallaGanada"), guarnicion_al_dia: campo("guarnicionAlDia"), batalla_sin_heroe: campo("batallaSinHeroe"), sin_heroe_al_dia: campo("sinHeroeAlDia"), destacados: usize::try_from(campo("destacadosPorSemana")).expect("bloque PARTICIPACION: `destacadosPorSemana`") }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Origen {
    Encargo,
    Batalla,
    Guarnicion,
    SinHeroe,
}

pub type EstadoParticipacion = BTreeMap<u64, BTreeMap<u64, u64>>;

pub(crate) fn escribir(w: &mut Escritor, e: &EstadoParticipacion) {
    w.u64(e.len() as u64);
    for (plaza, heroes) in e {
        w.u64(*plaza);
        w.u64(heroes.len() as u64);
        for (h, p) in heroes {
            w.u64(*h);
            w.u64(*p);
        }
    }
}

pub(crate) fn leer(r: &mut Lector) -> Result<EstadoParticipacion, ErrorFormato> {
    let mut e = EstadoParticipacion::new();
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut heroes = BTreeMap::new();
        for _ in 0..r.cuenta()? {
            heroes.insert(r.u64()?, r.u64()?);
        }
        e.insert(plaza, heroes);
    }
    Ok(e)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guardia {
    pub desde: Instante,
    pub ritmo: BTreeMap<u64, u64>,
    pub acumulado: BTreeMap<u64, u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Actividad {
    pub guardias: BTreeMap<u64, Guardia>,
    pub sin_heroe: BTreeMap<u64, (i64, u64)>,
    pub semana: EstadoParticipacion,
    pub cita: bool,
    pub destacados: BTreeMap<u64, Vec<(u64, u64)>>,
    pub origenes: BTreeMap<u64, [u64; 4]>,
}

pub(crate) fn escribir_actividad(w: &mut Escritor, a: &Actividad) {
    w.u64(a.guardias.len() as u64);
    for (h, g) in &a.guardias {
        w.u64(*h);
        w.i64(g.desde);
        for partes in [&g.ritmo, &g.acumulado] {
            w.u64(partes.len() as u64);
            for (plaza, n) in partes {
                w.u64(*plaza);
                w.u64(*n);
            }
        }
    }
    w.u64(a.sin_heroe.len() as u64);
    for (h, (dia, puntos)) in &a.sin_heroe {
        w.u64(*h);
        w.i64(*dia);
        w.u64(*puntos);
    }
    escribir(w, &a.semana);
    w.bool(a.cita);
    w.u64(a.destacados.len() as u64);
    for (plaza, tres) in &a.destacados {
        w.u64(*plaza);
        w.u64(tres.len() as u64);
        for (h, p) in tres {
            w.u64(*h);
            w.u64(*p);
        }
    }
    w.u64(a.origenes.len() as u64);
    for (h, partes) in &a.origenes {
        w.u64(*h);
        partes.iter().for_each(|&n| w.u64(n));
    }
}

pub(crate) fn leer_actividad(r: &mut Lector) -> Result<Actividad, ErrorFormato> {
    let mut a = Actividad::default();
    for _ in 0..r.cuenta()? {
        let h = r.u64()?;
        let mut g = Guardia { desde: r.i64()?, ..Default::default() };
        for partes in [&mut g.ritmo, &mut g.acumulado] {
            for _ in 0..r.cuenta()? {
                partes.insert(r.u64()?, r.u64()?);
            }
        }
        a.guardias.insert(h, g);
    }
    for _ in 0..r.cuenta()? {
        a.sin_heroe.insert(r.u64()?, (r.i64()?, r.u64()?));
    }
    a.semana = leer(r)?;
    a.cita = r.bool()?;
    for _ in 0..r.cuenta()? {
        let plaza = r.u64()?;
        let mut tres = Vec::new();
        for _ in 0..r.cuenta()? {
            tres.push((r.u64()?, r.u64()?));
        }
        a.destacados.insert(plaza, tres);
    }
    for _ in 0..r.cuenta()? {
        let h = r.u64()?;
        a.origenes.insert(h, [r.u64()?, r.u64()?, r.u64()?, r.u64()?]);
    }
    Ok(a)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_cifras_del_documento_y_la_foto_de_ida_y_vuelta() {
        assert_eq!(Reglas::cargar(), Reglas { defensa: 5, batalla_ganada: 5, guarnicion_al_dia: 5, batalla_sin_heroe: 5, sin_heroe_al_dia: 10, destacados: 3 });
        let e: EstadoParticipacion = [(3, [(7, 10), (9, 5)].into()), (4, [(7, 5)].into())].into();
        let mut w = Escritor(Vec::new());
        escribir(&mut w, &e);
        let bytes = w.0;
        let mut r = Lector::nuevo(&bytes);
        assert_eq!(leer(&mut r).unwrap(), e);
        r.fin().unwrap();

        let guardia = Guardia { desde: 9, ritmo: [(3, 500_000)].into(), acumulado: [(4, 77)].into() };
        let a = Actividad { guardias: [(7, guardia)].into(), sin_heroe: [(7, (2, 10))].into(), semana: e, cita: true, destacados: [(3, vec![(7, 10)])].into(), origenes: [(7, [1, 2, 3, 4])].into() };
        let mut w = Escritor(Vec::new());
        escribir_actividad(&mut w, &a);
        let bytes = w.0;
        let mut r = Lector::nuevo(&bytes);
        assert_eq!(leer_actividad(&mut r).unwrap(), a);
        r.fin().unwrap();
    }
}

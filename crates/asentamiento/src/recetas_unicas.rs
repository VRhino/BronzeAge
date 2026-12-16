//! Los talleres con varias recetas (`Tipo::de_una_receta`; bodega y prensa desde 2026-11-09, el resto desde Equilibrio_Arranque_Progresion §5): cada
//! edificio trabaja una sola de sus recetas, la que dice el recurso que produce (`Edificio.receta`). La bodega y la prensa tienen además un tope de
//! edificios por plaza y otro de recetas distintas según su nivel operativo (`TALLERES_DE_UNA_RECETA`); si el nivel baja y sobran recetas, paran las
//! que empezaron a usarse más tarde. Nada de esto se guarda: se deriva.

use crate::asentamiento::Asentamiento;
use crate::catalogo::{Catalogo, Tipo};
use crate::datos::Reglas;
use crate::edificio::{Edificio, Edificios};
use crate::recurso::Recurso;

/// Por qué no se elige una receta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorReceta {
    NoExiste,
    /// El edificio no es un taller con varias recetas.
    NoSeElige,
    /// Ninguna receta del nivel interno del edificio produce ese recurso.
    Desconocida,
    /// Con el cambio, la plaza trabajaría más recetas distintas en ese tipo de las que caben en su nivel.
    TopePorPlaza,
    /// Ya trabaja esa receta.
    SinCambios,
}

/// El producto de la primera receta del catálogo del tipo (vino, aceite, lingote de cobre, arma de madera): la receta de partida.
pub fn receta_por_defecto(cat: &Catalogo, tipo: Tipo) -> Option<Recurso> {
    cat.tipo(tipo).nivel(1)?.recetas.first().map(|rc| rc.produce)
}

/// El producto de la receta que trabaja el edificio: el elegido o, sin elegir, el de partida. `None` si el tipo no trabaja una sola receta.
pub fn receta_activa(cat: &Catalogo, e: &Edificio) -> Option<Recurso> {
    if !e.tipo.de_una_receta() {
        return None;
    }
    e.receta.or_else(|| receta_por_defecto(cat, e.tipo))
}

/// ¿Alguna receta del nivel interno del edificio produce ese recurso?
fn tiene_la_receta(cat: &Catalogo, e: &Edificio, producto: Recurso) -> bool {
    cat.tipo(e.tipo).nivel(e.nivel_interno).is_some_and(|n| n.recetas.iter().any(|rc| rc.produce == producto))
}

/// Las recetas distintas que trabajan los edificios de ese tipo (de cualquier estado), por el menor id que usa cada una.
/// `cambio` sustituye la receta de un edificio (el que se está eligiendo).
fn recetas_trabajadas(cat: &Catalogo, edificios: &[Edificio], tipo: Tipo, cambio: Option<(u32, Recurso)>) -> Vec<Recurso> {
    let mut usos: Vec<(u32, Recurso)> = edificios
        .iter()
        .filter(|e| e.tipo == tipo)
        .filter_map(|e| match cambio {
            Some((id, producto)) if id == e.id => Some((e.id, producto)),
            _ => receta_activa(cat, e).map(|p| (e.id, p)),
        })
        .collect();
    usos.sort_unstable_by_key(|&(id, _)| id);
    let mut distintas: Vec<Recurso> = vec![];
    for (_, producto) in usos {
        if !distintas.contains(&producto) {
            distintas.push(producto);
        }
    }
    distintas
}

/// Los ids de los edificios cuya receta está parada porque la plaza, en ese nivel operativo, no cabe en su tope de recetas distintas:
/// siguen trabajando las primeras recetas por el menor id que las usa. Orden ascendente por id.
pub fn recetas_paradas(r: &Reglas, edificios: &[Edificio], nivel: u32) -> Vec<u32> {
    let mut paradas: Vec<u32> = vec![];
    for (&tipo, taller) in &r.construccion.talleres_de_una_receta {
        let distintos = recetas_trabajadas(&r.catalogo, edificios, tipo, None);
        let caben = taller.recetas_distintas(nivel) as usize;
        if distintos.len() <= caben {
            continue;
        }
        let sobran = &distintos[caben..];
        let del_tipo = edificios.iter().filter(|e| e.tipo == tipo);
        paradas.extend(del_tipo.filter(|e| receta_activa(&r.catalogo, e).is_some_and(|i| sobran.contains(&i))).map(|e| e.id));
    }
    paradas.sort_unstable();
    paradas
}

impl Asentamiento {
    /// ¿La plaza ya tiene todos los edificios de ese tipo que caben (cualquier estado)? Solo la bodega y la prensa tienen tope.
    pub(crate) fn tope_por_plaza(&self, r: &Reglas, tipo: Tipo) -> bool {
        r.construccion.talleres_de_una_receta.get(&tipo).is_some_and(|t| self.edificios.en_cualquier_estado(tipo) as u32 >= t.maximo_por_plaza)
    }

    /// La receta con la que nace un edificio nuevo de ese tipo: la que trabaja la plaza (la del menor id que no está parada) o, si no hay
    /// ninguno, la primera del catálogo.
    pub(crate) fn receta_de_partida(&self, r: &Reglas, tipo: Tipo) -> Option<Recurso> {
        if !tipo.de_una_receta() {
            return None;
        }
        let paradas = recetas_paradas(r, &self.edificios, self.nivel_actual());
        let vigente = self.edificios.iter().filter(|e| e.tipo == tipo && !paradas.contains(&e.id)).min_by_key(|e| e.id);
        vigente.and_then(|e| receta_activa(&r.catalogo, e)).or_else(|| receta_por_defecto(&r.catalogo, tipo))
    }

    /// Los ids de los edificios con la receta parada en el nivel operativo de ahora.
    pub fn recetas_paradas(&self, r: &Reglas) -> Vec<u32> {
        recetas_paradas(r, &self.edificios, self.nivel_actual())
    }

    /// `elegirReceta`: el edificio pasa a trabajar la receta que produce `producto`. En la bodega y la prensa se comprueba el tope de recetas distintas del
    /// nivel operativo al elegir (con el cambio hecho, contando los edificios de cualquier estado).
    pub fn elegir_receta(&mut self, r: &Reglas, edificio: u32, producto: Recurso) -> Result<(), ErrorReceta> {
        let i = self.edificios.iter().position(|e| e.id == edificio).ok_or(ErrorReceta::NoExiste)?;
        let e = &self.edificios[i];
        if !e.tipo.de_una_receta() {
            return Err(ErrorReceta::NoSeElige);
        }
        if !tiene_la_receta(&r.catalogo, e, producto) {
            return Err(ErrorReceta::Desconocida);
        }
        if receta_activa(&r.catalogo, e) == Some(producto) {
            return Err(ErrorReceta::SinCambios);
        }
        let con_tope = r.construccion.talleres_de_una_receta.get(&e.tipo);
        if con_tope.is_some_and(|t| recetas_trabajadas(&r.catalogo, &self.edificios, e.tipo, Some((edificio, producto))).len() as u32 > t.recetas_distintas(self.nivel_actual())) {
            return Err(ErrorReceta::TopePorPlaza);
        }
        self.edificios[i].receta = Some(producto);
        Ok(())
    }
}

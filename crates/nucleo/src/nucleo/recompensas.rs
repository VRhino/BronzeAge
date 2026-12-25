use super::*;
use crate::estado::Dato;
use crate::recompensas::{Elemento, Fija, Recompensa};
use asentamiento::Recurso;
use militar::catalogo::Tropa;

pub(super) enum Destino {
    Heroe(u64),
    Plaza(u64),
    Capital(u32),
}

pub(super) struct Cobro {
    pub destino: Destino,
    pub faccion: Option<u32>,
    pub participacion: Option<(u64, u64)>,
}

pub(super) struct Dado {
    pub datos: Vec<(&'static str, i64)>,
    pub valores: Vec<(&'static str, Dato)>,
}

impl Nucleo {
    pub(super) fn repartir(&mut self, t: Instante, r: &Recompensa, cobro: Cobro) -> Result<Dado, Respuesta> {
        let mut entregas = Vec::new();
        let mut tropas = Vec::new();
        let mut objetos = Vec::new();
        let mut monedas = 0;
        let mut xp = match r.fija {
            Some(Fija::Experiencia(x)) => x,
            Some(Fija::Participacion(_)) | None => 0,
        };
        for e in &r.lista {
            match e {
                &Elemento::Recurso(rec, n) => entregas.push((rec, n)),
                &Elemento::Oro(n) => entregas.push((Recurso::Oro, n)),
                &Elemento::Experiencia(n) => xp += n,
                &Elemento::Tropa(tropa, n) => tropas.push((tropa, n)),
                Elemento::Objeto(o, n) => objetos.push((o.clone(), *n)),
                &Elemento::Monedas(n) => monedas += n,
            }
        }
        let mut dado = Dado { datos: Vec::new(), valores: Vec::new() };
        let mut escuadras = Vec::new();
        if !entregas.is_empty() || !tropas.is_empty() {
            match cobro.destino {
                Destino::Heroe(h) => escuadras = self.dar_al_heroe(t, h, &entregas, &tropas)?,
                Destino::Plaza(a) => self.dar_a_la_plaza(a, &entregas)?,
                Destino::Capital(f) => {
                    let capital = self.capital_de(f).ok_or_else(|| Respuesta::rechazo(rechazos::MISION_SIN_CAPITAL, format!("{} no tiene plaza donde dejar la recompensa", ids::faccion(f)), self.estado.version))?;
                    self.dar_a_la_plaza(capital, &entregas)?;
                }
            }
        }
        if let (Some(Fija::Participacion(puntos)), Some((plaza, heroe))) = (r.fija, cobro.participacion) {
            if !self.es_marcado(heroe) {
                self.sumar_participacion(crate::participacion::Origen::Encargo, plaza, &[heroe], puntos);
                dado.datos.push(("participacion", puntos as i64));
            }
        }
        if let Destino::Heroe(h) = cobro.destino {
            self.entregar_objetos(t, h, "mision", objetos);
            if monedas > 0 {
                self.heroe_mut(h).heroe.monedas += i64::try_from(monedas).unwrap_or(i64::MAX);
                self.tr.tocar(Clase::Heroe, h);
                dado.datos.push(("monedas", i64::try_from(monedas).unwrap_or(i64::MAX)));
            }
        }
        if let (Some(f), true) = (cobro.faccion, xp > 0) {
            self.dar_experiencia(t, f, xp, super::experiencia::motivo::MISION);
            dado.datos.push(("xp", xp));
        }
        if let Some(&(_, oro)) = entregas.iter().find(|(rec, _)| *rec == Recurso::Oro) {
            dado.datos.push(("oro", oro));
        }
        let recursos: Vec<Dato> = entregas.iter().filter(|(rec, _)| *rec != Recurso::Oro).map(|&(rec, n)| Dato::Lista(vec![Dato::Texto(rec.nombre().to_owned()), Dato::Numero(n)])).collect();
        if !recursos.is_empty() {
            dado.valores.push(("recursos", Dato::Lista(recursos)));
        }
        let escuadras: Vec<Dato> = escuadras.into_iter().filter(|&(_, sumados, _)| sumados > 0).map(|(tropa, sumados, id)| Dato::Lista(vec![Dato::Texto(tropa.nombre().to_owned()), Dato::Numero(sumados), Dato::Texto(ids::escuadra(id))])).collect();
        if !escuadras.is_empty() {
            dado.valores.push(("escuadras", Dato::Lista(escuadras)));
        }
        Ok(dado)
    }

    fn dar_al_heroe(&mut self, t: Instante, heroe: u64, entregas: &[(Recurso, Mil)], tropas: &[(Tropa, i64)]) -> Result<Vec<(Tropa, i64, u64)>, Respuesta> {
        let v = self.estado.version;
        let entregas = if self.es_mercenario(heroe) { &[][..] } else { entregas };
        let hn = self.heroe(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(heroe), v))?;
        if hn.heroe.residencia.is_none() {
            return Err(Respuesta::rechazo(rechazos::HEROE_SIN_RESIDENCIA, "sin residencia no hay almacén personal ni campamento donde dejar la recompensa", v));
        }
        for &(tropa, _) in tropas {
            self.escuadra_de_tropa_libre(heroe, tropa)?;
        }
        let hn = self.heroe(heroe).expect("existe");
        let lleva: Mil = hn.almacen_personal.values().sum();
        if lleva + entregas.iter().map(|&(_, n)| n).sum::<Mil>() > self.estado.reglas.economia.comercio.mercenarios.capacidad_almacen_personal {
            return Err(Respuesta::rechazo(rechazos::ALMACEN_PERSONAL_LLENO, "la recompensa no cabe en tu almacén personal", v));
        }
        for &(rec, n) in entregas {
            *self.heroe_mut(heroe).almacen_personal.entry(rec).or_insert(0) += n;
        }
        Ok(tropas
            .iter()
            .map(|&(tropa, soldados)| {
                let (id, _, sumados) = self.sumar_soldados(t, heroe, tropa, soldados);
                (tropa, sumados, id)
            })
            .collect())
    }

    fn dar_a_la_plaza(&mut self, a: u64, entregas: &[(Recurso, Mil)]) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let plaza = self.estado.asentamientos.get_mut(&a).ok_or_else(|| Respuesta::rechazo(rechazos::ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(a), v))?;
        if entregas.iter().any(|&(rec, n)| plaza.economia.almacen.espacio(rec) < n) {
            return Err(Respuesta::rechazo(rechazos::MISION_ALMACEN_LLENO, "la recompensa no cabe en el almacén de la plaza", v));
        }
        for &(rec, n) in entregas {
            plaza.economia.almacen.agregar(rec, n);
        }
        self.tr.tocar(Clase::Asentamiento, a);
        Ok(())
    }
}

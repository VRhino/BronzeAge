use super::*;
use crate::estado::Dato;
use crate::nucleo::equipo::{rechazo_de_equipo, rechazo_de_inventario};
use crate::nucleo::heroes::rechazo_de_heroe;
use ::mercenarios::Fijado;
use std::collections::btree_map::Entry;
use militar::heroe::DatosLoadout;
use objetos::datos::Hueco;
use objetos::equipo::ErrorEquipo;
use objetos::{Equipo, Inventario, Pieza};

const NOMBRE_DEL_LOADOUT: &str = "Séquito";

impl Nucleo {
    pub(super) fn exigir_en_su_sequito(&self, p: &Peticion, heroe: u64, mercenario: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        match self.estado.contratos.contratos.get(&mercenario) {
            Some(c) if c.comandante() == Some(heroe) => Ok(()),
            _ => Err(Respuesta::rechazo(rechazos::MERCENARIO_SIN_CONTRATO, "ese mercenario no va en tu Séquito", self.estado.version)),
        }
    }

    fn exigir_juntos(&self, heroe: u64, mercenario: u64) -> Result<(), Respuesta> {
        self.lugar_de_equipar(heroe)?;
        self.lugar_de_equipar(mercenario)?;
        let (comandante, merc) = (&self.heroe(heroe).expect("autorizado").heroe, &self.heroe(mercenario).expect("tiene contrato").heroe);
        if comandante.presencia.ubicacion != merc.presencia.ubicacion {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_NO_JUNTOS, "el equipo y el loadout del mercenario se cambian estando los dos juntos dentro de una plaza, un pueblo o un campamento", self.estado.version));
        }
        Ok(())
    }

    fn guardar_fijado(&mut self, mercenario: u64, fijado: Fijado) {
        if fijado == Fijado::default() {
            self.estado.contratos.fijado.remove(&mercenario);
        } else {
            self.estado.contratos.fijado.insert(mercenario, fijado);
        }
    }

    fn hecho_de_fijado(&mut self, t: Instante, mercenario: u64, comandante: u64, que: &'static str, fijado: bool) {
        let datos = vec![("mercenario", mercenario as i64), ("comandante", comandante as i64), ("fijado", i64::from(fijado))];
        let valores = vec![("que", Dato::Texto(que.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], valores, ..EventoNucleo::nuevo("mercenarios.fijado", t, datos) });
    }

    fn hecho_de_equipo(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        if let Some(f) = self.heroe(mercenario).and_then(|h| h.faccion) {
            self.tr.tocar(Clase::Faccion, u64::from(f));
        }
        self.emitir_nombrando(t, "heroe.equipo_cambiado", vec![], vec![comandante], vec![("heroe", mercenario as i64)]);
    }

    fn devolver_pieza(&mut self, t: Instante, mercenario: u64, comandante: u64, hueco: Hueco, pieza: Pieza) {
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &mut self.heroe_mut(comandante).heroe;
        let destino = if h.mochila.meter(&mr.objetos, pieza.clone(), 1).is_ok() {
            "mochila"
        } else {
            h.consigna.push(pieza);
            "consigna"
        };
        let datos = vec![("mercenario", mercenario as i64), ("comandante", comandante as i64)];
        let valores = vec![("hueco", Dato::Texto(hueco.id().into())), ("destino", Dato::Texto(destino.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], valores, ..EventoNucleo::nuevo("mercenarios.prestamo_devuelto", t, datos) });
    }

    pub(super) fn equipar_a_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, casilla: u32) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        self.exigir_juntos(heroe, mercenario)?;
        let v = self.estado.version;
        let rechazo = |(c, m): (&'static str, &'static str)| Respuesta::rechazo(c, m, v);
        let (comandante, merc) = (&self.heroe(heroe).expect("autorizado").heroe, &self.heroe(mercenario).expect("tiene contrato").heroe);
        let mr = self.estado.reglas.economia.militar.clone();
        let (mut equipo, mut mochila_del_comandante) = (merc.equipo.clone(), comandante.mochila.clone());
        let pieza = mochila_del_comandante.sacar(casilla, 1).map_err(|e| rechazo(rechazo_de_inventario(e, MOCHILA_LLENA)))?;
        let hueco = Equipo::hueco_de(&mr.objetos, &pieza).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
        let antes = equipo.pieza_en(hueco).cloned();
        let mut sobras = Inventario::vacio(16);
        let puesta = if hueco == Hueco::Arma { equipo.cambiar_arma(&mut sobras, &mr.objetos, pieza).map(|_| ()) } else { equipo.equipar_pieza(&mut sobras, &mr.objetos, pieza) };
        puesta.map_err(|e| rechazo(rechazo_de_equipo(e)))?;
        if hueco == Hueco::Arma && !sobras.casillas.is_empty() {
            return Err(rechazo(rechazo_de_equipo(ErrorEquipo::Incompatible)));
        }
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        let devuelta = match fijado.prestadas.entry(hueco) {
            Entry::Occupied(_) => antes,
            Entry::Vacant(libre) => {
                libre.insert(antes);
                None
            }
        };

        self.heroe_mut(mercenario).heroe.equipo = equipo;
        self.heroe_mut(heroe).heroe.mochila = mochila_del_comandante;
        self.guardar_fijado(mercenario, fijado);
        if let Some(pieza) = devuelta {
            self.devolver_pieza(t, mercenario, heroe, hueco, pieza);
        }
        self.hecho_de_equipo(t, mercenario, heroe);
        self.hecho_de_fijado(t, mercenario, heroe, hueco.id(), true);
        Ok(vec![])
    }

    pub(super) fn fijar_loadout_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, escuadras: &[u64]) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        self.exigir_juntos(heroe, mercenario)?;
        let v = self.estado.version;
        let fijado_antes = self.estado.contratos.fijado.get(&mercenario).and_then(|f| f.loadout);
        let anterior = fijado_antes.and_then(|id| self.heroe(mercenario)?.heroe.loadouts.iter().find(|l| l.id == id));
        if anterior.is_some_and(|l| l.activo && l.escuadras == escuadras) {
            return Err(Respuesta::sin_cambios(v));
        }
        let nombre = anterior.map_or_else(|| NOMBRE_DEL_LOADOUT.to_owned(), |l| l.nombre.clone());
        let datos = DatosLoadout { id: fijado_antes, nombre, escuadras: escuadras.to_vec(), activo: Some(true) };
        let mr = self.estado.reglas.economia.militar.clone();
        let Estado { militar, siguiente_id, .. } = &mut self.estado;
        let h = &mut militar.heroes.get_mut(&mercenario).expect("tiene contrato").heroe;
        let (id, _) = h
            .guardar_loadout(&mr, datos, || {
                *siguiente_id += 1;
                *siguiente_id - 1
            })
            .map_err(|e| {
                let (c, m) = rechazo_de_heroe(e);
                Respuesta::rechazo(c, m, v)
            })?;
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        self.estado.contratos.fijado.entry(mercenario).or_default().loadout = Some(id);
        self.hecho_de_fijado(t, mercenario, heroe, "loadout", true);
        Ok(vec![])
    }

    pub(super) fn soltar_equipo_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, hueco: Hueco) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let v = self.estado.version;
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        let Some(propia) = fijado.prestadas.remove(&hueco) else { return Err(Respuesta::sin_cambios(v)) };
        let mr = self.estado.reglas.economia.militar.clone();
        let mut equipo = self.heroe(mercenario).expect("tiene contrato").heroe.equipo.clone();
        let prestada = if hueco == Hueco::Arma {
            let mut sobras = Inventario::vacio(16);
            let vieja = equipo.cambiar_arma(&mut sobras, &mr.objetos, propia.expect("un arma prestada guarda la del mercenario")).map_err(|e| {
                let (c, m) = rechazo_de_equipo(e);
                Respuesta::rechazo(c, m, v)
            })?;
            if !sobras.casillas.is_empty() {
                return Err(Respuesta::rechazo(MERCENARIO_FIJADO, "soltar esa arma sacaría armaduras del mercenario: suelta antes las armaduras", v));
            }
            Some(vieja)
        } else {
            equipo.restaurar(hueco, propia)
        };
        self.heroe_mut(mercenario).heroe.equipo = equipo;
        self.guardar_fijado(mercenario, fijado);
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        if let Some(pieza) = prestada {
            self.devolver_pieza(t, mercenario, heroe, hueco, pieza);
        }
        self.hecho_de_equipo(t, mercenario, heroe);
        self.hecho_de_fijado(t, mercenario, heroe, hueco.id(), false);
        Ok(vec![])
    }

    pub(super) fn soltar_loadout_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        if fijado.loadout.take().is_none() {
            return Err(Respuesta::sin_cambios(self.estado.version));
        }
        self.guardar_fijado(mercenario, fijado);
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        self.hecho_de_fijado(t, mercenario, heroe, "loadout", false);
        Ok(vec![])
    }

    pub(super) fn soltar_lo_fijado(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        self.estado.contratos.contigo.remove(&mercenario);
        let Some(fijado) = self.estado.contratos.fijado.remove(&mercenario) else { return };
        let mr = self.estado.reglas.economia.militar.clone();
        let mut huecos: Vec<_> = fijado.prestadas.into_iter().collect();
        huecos.sort_by_key(|(h, _)| *h == Hueco::Arma);
        let hay = !huecos.is_empty();
        for (hueco, propia) in huecos {
            let equipo = &mut self.heroe_mut(mercenario).heroe.equipo;
            let prestada = if hueco == Hueco::Arma {
                // shortcut: una armadura suya que la clase de su arma no admite se descarta, llevarla a la consigna del comandante cuando duela.
                let mut sobras = Inventario::vacio(16);
                Some(equipo.cambiar_arma(&mut sobras, &mr.objetos, propia.expect("un arma prestada guarda la del mercenario")).expect("era el arma que llevaba"))
            } else {
                equipo.restaurar(hueco, propia)
            };
            if let Some(pieza) = prestada {
                self.devolver_pieza(t, mercenario, comandante, hueco, pieza);
            }
        }
        if hay {
            self.hecho_de_equipo(t, mercenario, comandante);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, comandante);
    }

    pub(super) fn recoger_de_la_consigna(&mut self, p: &Peticion, heroe: u64, casilla: u32) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &mut self.heroe_mut(heroe).heroe;
        let i = usize::try_from(casilla).ok().filter(|&i| i < h.consigna.len());
        let i = i.ok_or_else(|| Respuesta::rechazo(rechazos::CONSIGNA_SIN_PIEZA, "no hay nada en esa casilla de tu consigna", v))?;
        h.mochila.meter(&mr.objetos, h.consigna[i].clone(), 1).map_err(|e| {
            let (c, m) = rechazo_de_inventario(e, rechazos::MOCHILA_LLENA);
            Respuesta::rechazo(c, m, v)
        })?;
        h.consigna.remove(i);
        self.tr.tocar(Clase::Heroe, heroe);
        Ok(vec![])
    }
}

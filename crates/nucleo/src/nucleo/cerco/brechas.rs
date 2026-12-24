use super::*;
use crate::estado_cercos::Brecha;
use asentamiento::{recintos, Cargo, Recurso};
use trazado::ClaseCelda;

impl Nucleo {
    pub(super) fn ejecutar_brechas(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let Comando::RepararBrecha { asentamiento: plaza, cargo, brecha } = p.comando else { unreachable!("solo se llama con la orden de reparar") };
        self.plaza_o_rechazo(plaza)?;
        self.autorizar_en_plaza(p, plaza, None)?;
        if !matches!(cargo, Cargo::Gobernador | Cargo::MaestroObras) {
            return Err(rechazo(rechazos::MURALLAS_SIN_CARGO, "solo el Gobernador o el Maestro de Obras cierran una brecha"));
        }
        let desconocida = || rechazo(rechazos::CERCO_BRECHA_DESCONOCIDA, "la plaza no tiene esa brecha");
        let b = *self.estado.cercos.plazas.get(&plaza).and_then(|x| x.brechas.iter().find(|b| b.id == brecha)).ok_or_else(desconocida)?;
        if b.cierra_en.is_some() {
            return Err(rechazo(rechazos::CERCO_BRECHA_EN_OBRA, "esa brecha ya se está cerrando"));
        }
        let con_cerco = self.cercos_de(plaza).next().is_some().then_some(self.estado.reglas.economia.combate.cerco.brecha_obra);
        let datos = self.estado.reglas.economia.datos.clone();
        let eco = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia;
        let rec = eco.recintos.iter().find(|r| r.id == b.recinto).ok_or_else(desconocida)?;
        let coste = eco.coste_de_muralla(&datos, datos.muralla.coste_de_trazo(&rec.celdas[b.desde as usize..(b.desde + b.celdas) as usize], rec.nivel));
        let duracion = con_cerco.unwrap_or_else(|| eco.tiempo_de_celdas(&datos, rec.nivel, b.celdas));
        if !eco.almacen.pagar(&coste) {
            return Err(rechazo(rechazos::CERCO_SIN_MATERIALES, "el almacén no paga esas celdas"));
        }
        let fila = self.estado.cercos.plazas.get_mut(&plaza).expect("tiene la brecha");
        fila.brechas.iter_mut().find(|x| x.id == brecha).expect("existe").cierra_en = Some(t + duracion);
        self.hecho_de_brecha(t, "cerco.brecha_en_obra", plaza, &b, vec![("cierraEn", t + duracion)]);
        Ok(vec![])
    }

    pub(super) fn mirar_brechas(&mut self, plaza: u64, t: Instante) {
        self.cerrar_brechas(plaza, t);
        let r = &self.estado.reglas.economia.combate.cerco;
        let (cada, tope, madera, ancho, salida) = (r.brecha_cada, r.brechas_abiertas, r.brecha_madera, r.brecha_celdas, r.salida_cada);
        if self.estado.cercos.plazas.get(&plaza).is_some_and(|x| x.brechas.len() >= tope || x.ultima_brecha_en.is_some_and(|u| t < u + cada)) {
            return;
        }
        let puede = |c: &Cerco| t >= c.desde + cada && c.almacen.get(&Recurso::Madera).copied().unwrap_or(0) >= madera && c.sin_viveres_desde.is_none() && c.ultima_salida_ganada.is_none_or(|u| t >= u + salida);
        let Some(cerco) = self.orden_de_turno(plaza, t).into_iter().find(|&c| self.cerco(c).is_some_and(puede)) else { return };
        let abiertas = self.brechas_abiertas(plaza);
        let Some(rec) = self.estado.asentamientos.get(&plaza).and_then(|a| recintos::de_referencia(&a.economia.recintos)) else { return };
        let recinto = rec.id;
        let en_pie = u32::try_from(rec.levantadas()).expect("las celdas de un recinto caben en u32");
        let sitios: Vec<u32> = (ancho..=en_pie)
            .map(|fin| fin - ancho)
            .filter(|&d| {
                rec.celdas[d as usize..(d + ancho) as usize].iter().all(|c| c.clase == ClaseCelda::Muro)
                    && !abiertas.iter().any(|b| b.recinto == recinto && d < b.desde + b.celdas && b.desde < d + ancho)
            })
            .collect();
        if sitios.is_empty() {
            return;
        }
        let desde = sitios[usize::try_from(self.estado.rng.por_debajo(sitios.len() as u64)).expect("un índice de la lista")];
        *self.cerco_mut(cerco).expect("existe").almacen.get_mut(&Recurso::Madera).expect("tiene madera") -= madera;
        let fila = self.estado.cercos.plazas.entry(plaza).or_default();
        let b = Brecha { id: fila.siguiente_brecha, recinto, desde, celdas: ancho, abierta_en: t, cierra_en: None };
        fila.siguiente_brecha += 1;
        fila.ultima_brecha_en = Some(t);
        fila.brechas.push(b);
        let mut datos = vec![("cerco", cerco as i64)];
        datos.extend(self.cerco(cerco).map(|c| [("faccionAtacante", i64::from(c.atacante)), ("faccionDefensora", i64::from(c.defensor))]).into_iter().flatten());
        self.hecho_de_brecha(t, "cerco.brecha_abierta", plaza, &b, datos);
    }

    fn cerrar_brechas(&mut self, plaza: u64, t: Instante) {
        let cada = self.estado.reglas.economia.combate.cerco.brecha_cada;
        let Some(fila) = self.estado.cercos.plazas.get_mut(&plaza) else { return };
        let (cerradas, abiertas): (Vec<Brecha>, Vec<Brecha>) = fila.brechas.iter().partition(|b| b.cierra_en.is_some_and(|en| t >= en));
        fila.brechas = abiertas;
        if fila.brechas.is_empty() && fila.descanso.is_none() && fila.arrasada_hasta.is_none() && fila.reconquista.is_none() && fila.ultima_brecha_en.is_none_or(|u| t >= u + cada) {
            self.estado.cercos.plazas.remove(&plaza);
        }
        for b in cerradas {
            self.hecho_de_brecha(t, "cerco.brecha_cerrada", plaza, &b, vec![]);
        }
    }

    fn hecho_de_brecha(&mut self, t: Instante, codigo: &'static str, plaza: u64, b: &Brecha, extra: Vec<(&'static str, i64)>) {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (punto, mut facciones) = (a.posicion, vec![a.faccion]);
        facciones.extend(self.cercos_de(plaza).map(|c| c.atacante));
        facciones.sort_unstable();
        facciones.dedup();
        let mut datos = vec![("plaza", plaza as i64), ("brecha", i64::from(b.id)), ("recinto", i64::from(b.recinto)), ("desde", i64::from(b.desde)), ("celdas", i64::from(b.celdas))];
        datos.extend(extra);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto: Some(punto), facciones, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    pub fn brechas_abiertas(&self, plaza: u64) -> Vec<Brecha> {
        self.estado.cercos.plazas.get(&plaza).map_or_else(Vec::new, |x| x.brechas.clone())
    }

    pub fn puerta_abierta(&self, plaza: u64) -> bool {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return false };
        self.cercos_de(plaza).next().is_some() && self.estado.reglas.economia.datos.orden.estado(a.economia.orden.efectivo).id == "colapso"
    }
}

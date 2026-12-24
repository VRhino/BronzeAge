use super::*;
use crate::estado_cercos::{Cerco, Cita, Descanso, HoraDeAsalto};
use combate::cerco::{dia_local, dias_de_espera, elegir_turno, frena_el_descanso, instante_de, peso, peso_con_espera, recitar, Aspirante, DIA};
use combate::conquista::esta_protegida;
use std::collections::BTreeSet;

fn dias_de_cita(c: &Cita, desfase: i64) -> [i64; 2] {
    let dia = dia_local(c.en, desfase);
    [dia, dia + i64::from(c.fases == 2 && c.fase == 0)]
}

fn correr_hasta_libre(cita: &mut Cita, desfase: i64, ocupado: impl Fn(i64) -> bool) {
    while dias_de_cita(cita, desfase).into_iter().any(&ocupado) {
        cita.en += DIA;
    }
}

impl Nucleo {
    pub(super) fn ejecutar_turno(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match p.comando {
            Comando::AjustarHora { desfase } => self.ajustar_hora(t, desfase),
            Comando::FijarHoraDeAsalto { heroe, faccion, hora } => {
                self.exigir_rey(p, heroe, faccion)?;
                self.fijar_hora_de_asalto(t, heroe, faccion, hora)?;
            }
            _ => unreachable!("solo se llama con órdenes del turno"),
        }
        Ok(vec![])
    }

    fn fijar_hora_de_asalto(&mut self, t: Instante, heroe: u64, faccion: u32, hora: u8) -> Result<(), Respuesta> {
        let r = &self.estado.reglas.economia.combate.cerco;
        if !(r.hora_minima..=r.hora_maxima).contains(&hora) {
            return Err(Respuesta::rechazo(rechazos::CERCO_HORA_INVALIDA, format!("de {} a {}", r.hora_minima, r.hora_maxima), self.estado.version));
        }
        let vigente = self.hora_de(faccion, t);
        let pendiente = self.estado.cercos.horas.get(&faccion).and_then(|h| h.cambio).filter(|&(_, desde)| desde > t).map(|(h, _)| h);
        if hora == pendiente.unwrap_or(vigente) {
            return Err(Respuesta::sin_cambios(self.estado.version));
        }
        let desde = t + if hora == vigente { 0 } else { r.cambio_de_hora };
        self.estado.cercos.horas.insert(faccion, HoraDeAsalto { hora: vigente, cambio: (hora != vigente).then_some((hora, desde)) });
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        let datos = vec![("faccion", i64::from(faccion)), ("hora", i64::from(hora)), ("desde", desde), ("heroe", heroe as i64)];
        self.hecho_de_relacion(t, "cerco.hora_cambiada", vec![faccion], datos, vec![]);
        Ok(())
    }

    fn ajustar_hora(&mut self, t: Instante, desfase: i64) {
        let viejo = std::mem::replace(&mut self.estado.desfase_local, desfase);
        let cierre = self.estado.reglas.economia.combate.cerco.cierre_de_turno;
        let dia = |en: Instante| dia_local(en, desfase);
        let mut cercos: Vec<Cerco> = self.estado.cercos.cercos.values().cloned().collect();
        cercos.sort_by_key(|c| c.cita.map(|x| x.en));
        let mut ocupados: BTreeSet<(u32, i64)> = BTreeSet::new();
        let mut aplazados = Vec::new();
        for c in &mut cercos {
            if c.batalla.is_none() {
                c.primera_hora = recitar(c.primera_hora, viejo, desfase, t);
            }
            let Some(cita) = &mut c.cita else { continue };
            if c.batalla.is_none() {
                let corrido = cita.en + viejo - desfase;
                cita.en = recitar(cita.en, viejo, desfase, t);
                if cita.en != corrido {
                    aplazados.push((c.defensor, c.id));
                    continue;
                }
            }
            ocupados.extend(dias_de_cita(cita, desfase).map(|d| (c.defensor, d)));
        }
        for &(defensor, id) in &aplazados {
            let cita = cercos.iter_mut().find(|c| c.id == id).and_then(|c| c.cita.as_mut()).expect("tiene cita");
            correr_hasta_libre(cita, desfase, |d| ocupados.contains(&(defensor, d)));
            ocupados.extend(dias_de_cita(cita, desfase).map(|d| (defensor, d)));
        }
        for cerrado in self.estado.cercos.dias_cerrados.values_mut() {
            *cerrado = (*cerrado).min(dia(t + cierre) + 1);
        }
        for &(defensor, ocupado) in &ocupados {
            self.cerrar_dia(defensor, ocupado);
        }
        for c in cercos {
            if self.cerco(c.id) != Some(&c) {
                let id = c.id;
                *self.cerco_mut(id).expect("existe") = c;
            }
        }
        for (_, id) in aplazados {
            self.avisar_del_aplazamiento(t, id);
        }
    }

    fn avisar_del_aplazamiento(&mut self, t: Instante, id: u64) {
        let c = self.cerco(id).expect("aplazado").clone();
        let datos = vec![("siguiente", c.cita.expect("con cita").en)];
        self.avisar_de_cerco(t, "cerco.asalto_aplazado", &c, datos);
    }

    pub(super) fn aplazar_cita(&mut self, id: u64, t: Instante) {
        let desfase = self.estado.desfase_local;
        let c = self.cerco(id).expect("con cita");
        let (defensor, mut cita) = (c.defensor, c.cita.expect("con cita"));
        let ocupados: BTreeSet<i64> = self.cercos_contra(defensor).filter(|c| c.id != id).filter_map(|c| c.cita).flat_map(|x| dias_de_cita(&x, desfase)).collect();
        cita.en += DIA;
        correr_hasta_libre(&mut cita, desfase, |d| ocupados.contains(&d));
        self.cerrar_dia(defensor, dias_de_cita(&cita, desfase)[1]);
        self.cerco_mut(id).expect("existe").cita = Some(cita);
        self.avisar_del_aplazamiento(t, id);
    }

    fn cerrar_dia(&mut self, defensor: u32, dia: i64) {
        let cerrado = self.estado.cercos.dias_cerrados.entry(defensor).or_insert(dia);
        *cerrado = (*cerrado).max(dia);
    }

    pub(super) fn cerrar_turno(&mut self, defensor: u32, t: Instante) {
        if let Some((hora, _)) = self.estado.cercos.horas.get(&defensor).and_then(|h| h.cambio).filter(|&(_, desde)| desde <= t) {
            self.estado.cercos.horas.insert(defensor, HoraDeAsalto { hora, cambio: None });
            self.tr.tocar(Clase::Faccion, u64::from(defensor));
        }
        let r = &self.estado.reglas.economia.combate.cerco;
        let desfase = self.estado.desfase_local;
        let dia = dia_local(t + r.cierre_de_turno, desfase);
        if self.estado.cercos.dias_cerrados.get(&defensor).is_some_and(|&cerrado| cerrado >= dia) {
            return;
        }
        let aspirantes: Vec<Aspirante> = self
            .cercos_contra(defensor)
            .filter_map(|c| {
                let asalto = instante_de(dia, c.hora, desfase);
                (c.primera_hora <= asalto).then(|| self.aspirante(c, t, asalto))
            })
            .collect();
        let Some(elegido) = elegir_turno(t, &aspirantes, r) else { return };
        self.estado.cercos.dias_cerrados.insert(defensor, dia);
        let Some(Aspirante { cerco: id, asalto, .. }) = elegido else { return };
        let c = self.cerco(id).expect("aspiraba").clone();
        let fases = if self.estado.asentamientos.get(&c.plaza).is_some_and(|a| a.nivel() >= 5) { 2 } else { 1 };
        let cita = Cita { en: asalto, fase: 0, fases, peso: self.peso_de(c.atacante, t) };
        self.estado.cercos.dias_cerrados.insert(defensor, dia + i64::from(fases - 1));
        self.cerco_mut(id).expect("aspiraba").cita = Some(cita);
        let datos = vec![("en", asalto), ("peso", cita.peso)];
        self.avisar_de_cerco(t, "cerco.turno_cerrado", &c, datos);
    }

    fn aspirante(&self, c: &Cerco, t: Instante, asalto: Instante) -> Aspirante {
        let peso = self.peso_de(c.atacante, t);
        let desfase = self.estado.desfase_local;
        let fila = self.estado.cercos.plazas.get(&c.plaza);
        let frenado = fila.and_then(|p| p.arrasada_hasta).is_some_and(|h| dia_local(asalto, desfase) < dia_local(h, desfase))
            || !c.reconquista && fila.and_then(|p| p.descanso).is_some_and(|d| frena_el_descanso(d.hasta, d.peso, peso, asalto, desfase));
        let protegida = self.estado.asentamientos.get(&c.plaza).is_some_and(|a| esta_protegida(a.protegida_hasta, asalto));
        Aspirante {
            cerco: c.id,
            asalto,
            peso_de_turno: self.peso_de_turno(c, asalto),
            lazo_roto: self.lazo_roto(c.atacante, c.defensor, t),
            plantado_en: c.plantado_en,
            puede: c.cita.is_none() && c.libre() && !frenado && !protegida,
            reconquista: c.reconquista,
        }
    }

    pub fn peso_de(&self, faccion: u32, t: Instante) -> i64 {
        let prestigio = self.estado.politica.facciones.get(faccion).map_or(0, |f| f.prestigio);
        peso(prestigio, self.estado.comercio.reputacion_en(faccion, t), &self.estado.reglas.economia.combate.cerco)
    }

    pub fn peso_de_turno(&self, cerco: &Cerco, en: Instante) -> i64 {
        peso_con_espera(self.peso_de(cerco.atacante, self.estado.ahora), dias_de_espera(cerco.primera_hora, en), &self.estado.reglas.economia.combate.cerco)
    }

    pub fn lazo_roto(&self, atacante: u32, defensor: u32, t: Instante) -> bool {
        self.estado.politica.relaciones.lazo_roto_por(atacante, defensor, t - self.estado.reglas.economia.combate.cerco.lazo_roto)
    }

    pub fn orden_de_turno(&self, plaza: u64, t: Instante) -> Vec<u64> {
        let mut orden: Vec<_> = self.cercos_de(plaza).map(|c| (c.cita.is_none(), self.aspirante(c, t, t).clave(), c.id)).collect();
        orden.sort_unstable();
        orden.into_iter().map(|(_, _, id)| id).collect()
    }

    pub fn dar_descanso(&mut self, plaza: u64, peso: i64, t: Instante) {
        let hasta = t + self.estado.reglas.economia.combate.cerco.descanso;
        self.estado.cercos.plazas.entry(plaza).or_default().descanso = Some(Descanso { hasta, peso });
        self.tr.tocar(Clase::Asentamiento, plaza);
    }

    pub fn hora_de(&self, faccion: u32, t: Instante) -> u8 {
        let partida = self.estado.reglas.economia.combate.cerco.hora_de_partida;
        self.estado.cercos.horas.get(&faccion).map_or(partida, |h| h.cambio.filter(|&(_, desde)| desde <= t).map_or(h.hora, |(nueva, _)| nueva))
    }
}

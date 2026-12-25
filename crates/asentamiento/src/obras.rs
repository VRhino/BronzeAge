use crate::asentamiento::{Asentamiento, Evento, Exterior};
use crate::catalogo::{Tipo, TipoEdificio};
use crate::datos::{Reglas, UNO};
use crate::edificio::{Edificio, Edificios, Estado, Mejora};
use crate::poblacion::PoliticaAlimentaria;
use crate::recurso::{Costo, Recurso, N};
use base::{Instante, Mil, MS_POR_MINUTO};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorObra {
    TecnologiaFaltante,
    PrestigioInsuficiente,
    SoloEnCapital,
    TipoNoManual,
    Unico,
    TopeAlmacenes,
    TopeViviendas,
    NivelInsuficiente,
    FaltaEdificio,
    SoloPorPueblo,
    SoloEnAldea,
    TopeTransformacion,
    TopePorPlaza,
    GranFundicion,
    ColaLlena,
    SinSitio,
    SinSitioPorNivel,
    RecursosInsuficientes,
    NoExiste,
    NoEstaEnCola,
    NoEstaEnObra,
    NoEsMejorable,
}

pub(crate) fn minutos(tiempo: i64, factor_ppm: i64) -> i64 {
    ((tiempo as i128 * factor_ppm as i128 + UNO as i128 / 2) / UNO as i128).max(1) as i64
}

fn base_de_mejora(r: &Reglas, tipo: Tipo, nivel: u8) -> i64 {
    let def = r.catalogo.tipo(tipo);
    def.nivel(nivel).and_then(|n| n.obra_minutos).unwrap_or_else(|| def.tiempo_minutos * r.construccion.multiplicador_mejora_por_nivel.pow(u32::from(nivel) - 1))
}

fn admite_interno(def: &TipoEdificio, nivel: u8, suyo: u32) -> bool {
    def.nivel(nivel).is_none_or(|l| suyo >= l.requisito_nivel_asentamiento)
}

fn invertido(r: &Reglas, tipo: Tipo, nivel: u8) -> Costo {
    let def = r.catalogo.tipo(tipo);
    let mut total = def.costo.clone();
    for n in 2..=nivel {
        for &(rec, c) in def.nivel(n).map_or(&[][..], |l| &l.costo_mejora[..]) {
            match total.iter_mut().find(|(x, _)| *x == rec) {
                Some(f) => f.1 += c,
                None => total.push((rec, c)),
            }
        }
    }
    total
}

fn reparacion(r: &Reglas, e: &Edificio) -> (Costo, i64, i64) {
    let def = r.catalogo.tipo(e.tipo);
    let (mut costo, base, fraccion) = if e.arrasado {
        let mejoras: i64 = (2..=e.nivel_interno).map(|n| base_de_mejora(r, e.tipo, n)).sum();
        (invertido(r, e.tipo, e.nivel_interno), def.tiempo_minutos + mejoras, r.fraccion_reconstruccion_arrasado)
    } else {
        (def.costo.clone(), def.tiempo_minutos, r.fraccion_reconstruccion)
    };
    costo.iter_mut().for_each(|(_, n)| *n = (*n * fraccion + UNO - 1) / UNO);
    (costo, base, fraccion)
}

impl Asentamiento {
    pub fn puede_iniciar(&self, r: &Reglas, tipo: Tipo, costo: &Costo, reserva: &[Mil; N]) -> bool {
        let propio = r.construccion.recurso_propio.get(&tipo).copied();
        self.almacen.tiene(costo) && costo.iter().all(|&(rec, n)| Some(rec) == propio || reserva[rec.indice()] <= 0 || self.almacen.cantidad(rec) - n >= reserva[rec.indice()])
    }

    pub fn aplicar_capacidad(&mut self, r: &Reglas, tipo: Tipo, nivel: u8, signo: i64) {
        let def = r.catalogo.tipo(tipo);
        match tipo {
            Tipo::Almacen => self.almacen.ampliar_todos(signo * def.capacidad_por_recurso),
            Tipo::Granero => {
                let cap = def.nivel(nivel).map_or(0, |n| n.capacidad_trigo);
                self.almacen.ampliar(Recurso::Trigo, signo * cap);
            }
            Tipo::Tesoro => {
                let cap = def.nivel(nivel).map_or(0, |n| n.capacidad_oro);
                self.almacen.ampliar(Recurso::Oro, signo * cap);
            }
            _ => {}
        }
    }

    pub(crate) fn completar_obras(&mut self, t: Instante, r: &Reglas, x: &mut Exterior, ev: &mut Vec<Evento>) {
        let hechos: Vec<usize> = (0..self.edificios.len()).filter(|&i| self.edificios[i].estado == Estado::EnConstruccion && self.edificios[i].completa_en.is_none_or(|c| t >= c)).collect();
        for i in hechos {
            let e = &mut self.edificios[i];
            e.estado = Estado::Activo;
            e.completa_en = None;
            let reparado = std::mem::take(&mut e.danado);
            let arrasado = std::mem::take(&mut e.arrasado);
            let (id, tipo, nivel) = (e.id, e.tipo, e.nivel_interno);
            self.aplicar_capacidad(r, tipo, nivel, 1);
            self.completados_pendientes += u32::from(!arrasado);
            ev.push(Evento::EdificioCompletado { id, tipo, nivel, arrasado });
            if tipo == Tipo::Mercado && !reparado {
                self.levantar_puestos(r, x, nivel, ev);
            }
        }
    }

    fn levantar_puestos(&mut self, r: &Reglas, x: &mut Exterior, nivel: u8, ev: &mut Vec<Evento>) {
        let u = self.urbano(r);
        let gratuitos = x.sitios.puestos_de_mercado(nivel, &u, &mut self.siguiente_edificio);
        self.alta_gratuitos(gratuitos, ev);
    }

    pub(crate) fn arrancar_obras(&mut self, t: Instante, r: &Reglas, ev: &mut Vec<Evento>) {
        let mut cupo = r.construccion.necesidades.maximo_en_construccion_simultanea.saturating_sub(self.edificios.cuadrillas_ocupadas());
        let mut cola: Vec<usize> = (0..self.edificios.len()).filter(|&i| self.edificios[i].en_cola()).collect();
        cola.sort_by_key(|&i| std::cmp::Reverse(self.edificios[i].prioridad));
        let factor_tiempo = self.factor_de_obra(r);
        for i in cola {
            let (tipo, danado) = (self.edificios[i].tipo, self.edificios[i].danado);
            if cupo == 0 && !danado {
                continue;
            }
            if self.edificios[i].mejora_en_cola {
                if !admite_interno(r.catalogo.tipo(tipo), self.edificios[i].nivel_interno + 1, self.nivel) {
                    continue;
                }
                // shortcut: el hueco de una huella que crece se mira al encolar y no al arrancar, mirarlo aquí (pasando `Exterior`) si una mejora se queda sin hueco en partida.
                let completa_en = t + self.minutos_de_mejora(r, &self.edificios[i]) * MS_POR_MINUTO;
                let e = &mut self.edificios[i];
                let nivel = e.nivel_interno + 1;
                (e.mejora, e.mejora_en_cola) = (Some(Mejora { nivel_objetivo: nivel, completa_en }), false);
                ev.push(Evento::MejoraIniciada { id: e.id, nivel, completa_en });
                cupo -= 1;
                continue;
            }
            let mut base = r.catalogo.tipo(tipo).tiempo_minutos;
            let mut factor = factor_tiempo;
            let suyo = if self.edificios[i].arrasado { self.nivel_actual() } else { self.nivel };
            if !self.nivel_alcanza(r, &self.edificios[i], suyo) {
                continue;
            }
            if self.edificios[i].por_pagar {
                if !self.almacen.pagar(&r.catalogo.tipo(tipo).costo) {
                    continue;
                }
                self.edificios[i].por_pagar = false;
            }
            if danado {
                let (costo, suya, fraccion) = reparacion(r, &self.edificios[i]);
                if !self.almacen.pagar(&costo) {
                    continue;
                }
                base = suya;
                factor = crate::datos::por(factor, fraccion);
            }
            let e = &mut self.edificios[i];
            let completa_en = t + minutos(base, factor) * MS_POR_MINUTO;
            e.estado = Estado::EnConstruccion;
            e.completa_en = Some(completa_en);
            ev.push(Evento::ObraIniciada { id: e.id, tipo, completa_en });
            if !danado {
                cupo -= 1;
            }
        }
    }

    pub fn coste_de_reparacion(r: &Reglas, e: &Edificio) -> Costo {
        reparacion(r, e).0
    }

    fn nivel_alcanza(&self, r: &Reglas, e: &Edificio, suyo: u32) -> bool {
        let def = r.catalogo.tipo(e.tipo);
        suyo >= def.nivel_construccion && (2..=e.nivel_interno).all(|n| admite_interno(def, n, suyo))
    }

    pub(crate) fn parar_obras_sin_nivel(&mut self, r: &Reglas, suyo: u32) {
        for i in 0..self.edificios.len() {
            let e = &self.edificios[i];
            if e.estado == Estado::EnConstruccion && !self.nivel_alcanza(r, e, suyo) {
                let e = &mut self.edificios[i];
                (e.estado, e.completa_en, e.por_pagar) = (Estado::EnCola, None, !e.danado);
            } else if e.mejora.is_some_and(|m| !admite_interno(r.catalogo.tipo(e.tipo), m.nivel_objetivo, suyo)) {
                self.edificios[i].mejora = None;
            }
        }
    }

    pub fn elegible_para_mejora(&self, r: &Reglas, e: &Edificio, x: &Exterior) -> bool {
        if !e.activo() || e.mejora.is_some() || e.mejora_en_cola || !r.construccion.con_niveles.contains(&e.tipo) {
            return false;
        }
        let Some(sig) = r.catalogo.tipo(e.tipo).nivel(e.nivel_interno + 1) else { return false };
        self.nivel_actual() >= sig.requisito_nivel_asentamiento
            && sig.tecnologia.as_deref().is_none_or(|t| (x.tiene_tecnologia)(t))
            && sig.requiere_edificio.is_none_or(|(t, n)| self.edificios.hay_activo_con_nivel(t, n))
    }

    pub fn minutos_de_obra(&self, r: &Reglas, base: i64) -> i64 {
        minutos(base, self.factor_de_obra(r))
    }

    pub fn minutos_de_mejora(&self, r: &Reglas, e: &Edificio) -> i64 {
        let base = base_de_mejora(r, e.tipo, e.nivel_interno + 1);
        minutos(base, self.factor_de_obra(r))
    }

    pub(crate) fn terminar_mejoras(&mut self, t: Instante, r: &Reglas, x: &mut Exterior, ev: &mut Vec<Evento>) {
        for i in 0..self.edificios.len() {
            let Some(m) = self.edificios[i].mejora else { continue };
            if t < m.completa_en {
                continue;
            }
            let (id, tipo, viejo) = (self.edificios[i].id, self.edificios[i].tipo, self.edificios[i].nivel_interno);
            let u = self.urbano(r);
            if !x.sitios.reubicar(id, tipo, m.nivel_objetivo, &u) {
                continue;
            }
            if matches!(tipo, Tipo::Granero | Tipo::Tesoro) {
                self.aplicar_capacidad(r, tipo, m.nivel_objetivo, 1);
                self.aplicar_capacidad(r, tipo, viejo, -1);
            }
            let e = &mut self.edificios[i];
            e.nivel_interno = m.nivel_objetivo;
            e.mejora = None;
            ev.push(Evento::MejoraCompletada { id: e.id, nivel: m.nivel_objetivo });
            if tipo == Tipo::Mercado {
                self.levantar_puestos(r, x, m.nivel_objetivo, ev);
            }
        }
    }

    pub(crate) fn encolar_mejoras_automaticas(&mut self, r: &Reglas, x: &mut Exterior, reserva: &[Mil; N]) {
        let mut cupo = r.construccion.necesidades.maximo_en_cola.saturating_sub(self.edificios.en_cola()).saturating_sub(1);
        for i in 0..self.edificios.len() {
            if cupo == 0 {
                break;
            }
            if !self.elegible_para_mejora(r, &self.edificios[i], x) {
                continue;
            }
            let (tipo, nivel) = (self.edificios[i].tipo, self.edificios[i].nivel_interno);
            let costo = r.catalogo.tipo(tipo).nivel(nivel + 1).map(|n| n.costo_mejora.clone()).unwrap_or_default();
            let id = self.edificios[i].id;
            if !self.puede_iniciar(r, tipo, &costo, reserva) || !x.sitios.hueco_al_mejorar(id, tipo, nivel + 1, &self.urbano(r)) || !self.almacen.pagar(&costo) {
                continue;
            }
            let e = &mut self.edificios[i];
            (e.mejora_en_cola, e.prioridad) = (true, r.construccion.bandas.transformacion);
            cupo -= 1;
        }
    }

    fn tope_transformacion(&self, r: &Reglas, tipo: Tipo) -> bool {
        matches!(tipo, Tipo::Fundicion | Tipo::Curtiduria | Tipo::Armeria | Tipo::Carpinteria)
            && r.construccion.necesidades.maximo_transformacion_por_nivel.get(&self.nivel_actual()).is_some_and(|&tope| self.edificios.en_cualquier_estado(tipo) as u32 >= tope)
    }

    pub fn anadir_manual(&mut self, t: Instante, r: &Reglas, x: &mut Exterior, tipo: Tipo, ev: &mut Vec<Evento>) -> Result<u32, ErrorObra> {
        let def = r.catalogo.tipo(tipo);
        let c = &r.construccion;
        if tipo.es_de_pueblo() {
            return Err(ErrorObra::SoloPorPueblo);
        }
        if tipo.solo_en_aldea() {
            return Err(ErrorObra::SoloEnAldea);
        }
        if def.tecnologia.as_deref().is_some_and(|t| !(x.tiene_tecnologia)(t)) {
            return Err(ErrorObra::TecnologiaFaltante);
        }
        if tipo == Tipo::Maravilla && !x.maravilla_desbloqueada {
            return Err(ErrorObra::PrestigioInsuficiente);
        }
        if tipo == Tipo::Estatua {
            if !x.es_capital {
                return Err(ErrorObra::SoloEnCapital);
            }
            if self.edificios.en_cualquier_estado(Tipo::Estatua) as u32 >= x.estatuas_permitidas {
                return Err(ErrorObra::PrestigioInsuficiente);
            }
        }
        if matches!(tipo, Tipo::CentroUrbano | Tipo::PuestoMercado) {
            return Err(ErrorObra::TipoNoManual);
        }
        if c.unicos.contains(&tipo) && self.edificios.en_cualquier_estado(tipo) > 0 {
            return Err(ErrorObra::Unico);
        }
        if tipo == Tipo::Almacen && c.necesidades.maximo_almacenes_por_nivel.get(&self.nivel_actual()).is_some_and(|&m| self.edificios.en_cualquier_estado(Tipo::Almacen) as u32 >= m) {
            return Err(ErrorObra::TopeAlmacenes);
        }
        if tipo == Tipo::Vivienda && self.edificios.en_cualquier_estado(Tipo::Vivienda) as u32 >= self.maximo_viviendas(r) {
            return Err(ErrorObra::TopeViviendas);
        }
        if self.nivel_actual() < def.nivel_construccion {
            return Err(ErrorObra::NivelInsuficiente);
        }
        if def.nivel(1).and_then(|n| n.requiere_edificio).is_some_and(|(t, n)| !self.edificios.hay_activo_con_nivel(t, n)) {
            return Err(ErrorObra::FaltaEdificio);
        }
        if self.tope_transformacion(r, tipo) {
            return Err(ErrorObra::TopeTransformacion);
        }
        if self.tope_por_plaza(r, tipo) {
            return Err(ErrorObra::TopePorPlaza);
        }
        if tipo == Tipo::GranFundicion && (def.nivel_faccion_minimo.is_some_and(|m| x.nivel_faccion < m) || !x.es_capital || x.faccion_tiene_gran_fundicion) {
            return Err(ErrorObra::GranFundicion);
        }
        if self.edificios.en_cola() >= c.necesidades.maximo_en_cola {
            return Err(ErrorObra::ColaLlena);
        }
        let reserva = self.reserva(r, x, false);
        if !self.puede_iniciar(r, tipo, &def.costo, &reserva) {
            return Err(ErrorObra::RecursosInsuficientes);
        }
        let Some(fuente) = self.proponer(x, tipo, &self.urbano(r), ev) else { return Err(self.sin_sitio(r, x, tipo)) };
        let id = self.siguiente_edificio;
        self.siguiente_edificio += 1;
        let u = self.urbano(r);
        let Some(gratuitos) = x.sitios.tomar(id, tipo, fuente, &u, &mut self.siguiente_edificio) else {
            self.siguiente_edificio = id;
            return Err(self.sin_sitio(r, x, tipo));
        };
        self.almacen.pagar(&def.costo);
        self.alta_gratuitos(gratuitos, ev);
        let mut e = Edificio::nuevo(id, tipo, Estado::EnCola);
        e.prioridad = c.bandas.manual;
        e.fuente = fuente;
        e.receta = self.receta_de_partida(r, tipo);
        self.edificios.push(e);
        ev.push(Evento::Encolada { id, tipo });
        self.arrancar_obras(t, r, ev);
        Ok(id)
    }

    fn sin_sitio(&self, r: &Reglas, x: &Exterior, tipo: Tipo) -> ErrorObra {
        if x.sitios.falta_nivel(tipo, &self.urbano(r)) { ErrorObra::SinSitioPorNivel } else { ErrorObra::SinSitio }
    }

    pub fn maximo_viviendas(&self, r: &Reglas) -> u32 {
        let v = r.catalogo.tipo(Tipo::Vivienda);
        r.nivel.maximo_viviendas(self.nivel_actual(), v.capacidad_pesants / 1000, v.capacidad_artesanos / 1000)
    }

    pub fn quitar_de_cola(&mut self, r: &Reglas, id: u32) -> Result<(), ErrorObra> {
        let i = self.edificios.iter().position(|e| e.id == id).ok_or(ErrorObra::NoExiste)?;
        if self.edificios[i].mejora_en_cola {
            let e = &mut self.edificios[i];
            e.mejora_en_cola = false;
            let costo = r.catalogo.tipo(e.tipo).nivel(e.nivel_interno + 1).map(|n| n.costo_mejora.clone()).unwrap_or_default();
            self.almacen.devolver(&costo);
            return Ok(());
        }
        if self.edificios[i].estado != Estado::EnCola {
            return Err(ErrorObra::NoEstaEnCola);
        }
        let (tipo, nivel, danado) = (self.edificios[i].tipo, self.edificios[i].nivel_interno, self.edificios[i].danado);
        if self.edificios[i].arrasado || self.edificios[i].por_pagar {
            self.edificios.remove(i);
            return Ok(());
        }
        let mut total = invertido(r, tipo, nivel);
        if danado {
            total.iter_mut().for_each(|(_, n)| *n = *n * r.fraccion_reconstruccion / UNO);
        }
        self.almacen.devolver(&total);
        self.edificios.remove(i);
        Ok(())
    }

    pub fn cancelar_obra(&mut self, t: Instante, r: &Reglas, id: u32, ev: &mut Vec<Evento>) -> Result<bool, ErrorObra> {
        let i = self.edificios.iter().position(|e| e.id == id).ok_or(ErrorObra::NoExiste)?;
        let e = &mut self.edificios[i];
        let quitado = if e.estado == Estado::EnConstruccion {
            self.edificios.remove(i);
            true
        } else if e.mejora.take().is_some() {
            false
        } else {
            return Err(ErrorObra::NoEstaEnObra);
        };
        ev.push(Evento::ObraCancelada { id, mejora: !quitado });
        self.arrancar_obras(t, r, ev);
        Ok(quitado)
    }

    pub fn mover_en_cola(&mut self, id: u32, arriba: bool) -> Result<(), ErrorObra> {
        let mut orden: Vec<usize> = (0..self.edificios.len()).filter(|&i| self.edificios[i].en_cola()).collect();
        orden.sort_by_key(|&i| std::cmp::Reverse(self.edificios[i].prioridad));
        let pos = orden.iter().position(|&i| self.edificios[i].id == id).ok_or(ErrorObra::NoEstaEnCola)?;
        let vecino = if arriba { pos.checked_sub(1) } else { (pos + 1 < orden.len()).then_some(pos + 1) };
        if let Some(v) = vecino {
            let (a, b) = (orden[pos], orden[v]);
            if self.edificios[a].prioridad == self.edificios[b].prioridad {
                self.edificios.swap(a, b);
            } else {
                let p = self.edificios[a].prioridad;
                self.edificios[a].prioridad = self.edificios[b].prioridad;
                self.edificios[b].prioridad = p;
            }
        }
        Ok(())
    }

    pub fn mejorar_ahora(&mut self, t: Instante, r: &Reglas, x: &mut Exterior, id: u32, ev: &mut Vec<Evento>) -> Result<(), ErrorObra> {
        let i = self.edificios.iter().position(|e| e.id == id).ok_or(ErrorObra::NoExiste)?;
        if !self.elegible_para_mejora(r, &self.edificios[i], x) {
            return Err(ErrorObra::NoEsMejorable);
        }
        if self.edificios.en_cola() >= r.construccion.necesidades.maximo_en_cola {
            return Err(ErrorObra::ColaLlena);
        }
        let (tipo, nivel) = (self.edificios[i].tipo, self.edificios[i].nivel_interno);
        let costo = r.catalogo.tipo(tipo).nivel(nivel + 1).map(|n| n.costo_mejora.clone()).unwrap_or_default();
        let reserva = self.reserva(r, x, false);
        if !self.puede_iniciar(r, tipo, &costo, &reserva) {
            return Err(ErrorObra::RecursosInsuficientes);
        }
        if !x.sitios.hueco_al_mejorar(id, tipo, nivel + 1, &self.urbano(r)) {
            return Err(ErrorObra::SinSitio);
        }
        self.almacen.pagar(&costo);
        let e = &mut self.edificios[i];
        (e.mejora_en_cola, e.prioridad) = (true, r.construccion.bandas.manual);
        ev.push(Evento::Encolada { id, tipo });
        self.arrancar_obras(t, r, ev);
        Ok(())
    }

    pub fn alternar_auto_construccion(&mut self, pausada: bool) -> bool {
        std::mem::replace(&mut self.auto_pausada, pausada) != pausada
    }

    pub fn alternar_receta(&mut self, recurso: Recurso, pausada: bool) -> bool {
        let esta = self.recetas_pausadas.contains(&recurso);
        match (pausada, esta) {
            (true, false) => self.recetas_pausadas.push(recurso),
            (false, true) => self.recetas_pausadas.retain(|&x| x != recurso),
            _ => return false,
        }
        true
    }

    pub fn pausar_consumo(&mut self, r: &Reglas, recurso: Recurso, pausado: bool) -> Option<bool> {
        if !r.poblacion.bienes.iter().any(|b| b.recurso == recurso) {
            return None;
        }
        if self.consumo_pausado.contains(&recurso) == pausado {
            return Some(false);
        }
        if pausado {
            self.consumo_pausado.push(recurso);
        } else {
            self.consumo_pausado.retain(|&x| x != recurso);
        }
        let orden = |x: &Recurso| r.poblacion.bienes.iter().position(|b| b.recurso == *x);
        self.consumo_pausado.sort_by_key(orden);
        Some(true)
    }

    pub fn elegir_politica_alimentaria(&mut self, r: &Reglas, ahora: Instante, politica: PoliticaAlimentaria) -> Result<bool, Instante> {
        if politica == self.politica_alimentaria {
            return Ok(false);
        }
        let libre_desde = self.politica_alimentaria_cambiada_en.map(|t| t + r.poblacion.alimentaria.enfriamiento_minutos * MS_POR_MINUTO);
        if let Some(t) = libre_desde.filter(|&t| ahora < t) {
            return Err(t);
        }
        (self.politica_alimentaria, self.politica_alimentaria_cambiada_en) = (politica, Some(ahora));
        Ok(true)
    }

    pub fn restablecer_politica_alimentaria(&mut self) {
        (self.politica_alimentaria, self.politica_alimentaria_cambiada_en) = (PoliticaAlimentaria::Normal, None);
    }

    pub fn calibrar_reserva(&mut self, r: &Reglas, recurso: Recurso, valor: Mil) {
        self.reserva_manual[recurso.indice()] = valor.clamp(0, r.construccion.necesidades.reserva_manual_maxima);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::recurso::TODOS;

    fn palacio(r: &Reglas, nivel: u32, arrasado: bool) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], 0);
        (a.nivel, a.medidor.nivel_actual) = (nivel, nivel);
        for rec in TODOS {
            a.almacen.ampliar(rec, 100_000_000);
            a.almacen.poner(rec, 10_000_000);
        }
        a.edificios.retain(|e| e.tipo == Tipo::CentroUrbano);
        a.edificios.push(Edificio { nivel_interno: 3, danado: true, arrasado, ..Edificio::nuevo(9, Tipo::Palacio, Estado::EnCola) });
        a
    }

    fn pagado(a: &Asentamiento) -> Vec<(Recurso, Mil)> {
        TODOS.into_iter().map(|r| (r, 10_000_000 - a.almacen.cantidad(r))).filter(|&(_, n)| n != 0).collect()
    }

    fn ordenado(mut c: Costo) -> Costo {
        c.sort_by_key(|&(r, _)| r.indice());
        c
    }

    fn mitad(c: &Costo) -> Costo {
        ordenado(c.iter().map(|&(r, n)| (r, n / 2)).collect())
    }

    #[test]
    fn reparar_un_palacio_de_nivel_3_arrasado_cobra_la_mitad_de_los_tres_niveles_y_uno_conquistado_la_del_basico() {
        let r = Reglas::cargar();
        let def = r.catalogo.tipo(Tipo::Palacio);
        let mut todo = def.costo.clone();
        for n in [2, 3] {
            for &(rec, c) in &def.nivel(n).unwrap().costo_mejora {
                match todo.iter_mut().find(|(x, _)| *x == rec) {
                    Some(f) => f.1 += c,
                    None => todo.push((rec, c)),
                }
            }
        }
        let minutos_todo = def.tiempo_minutos + base_de_mejora(&r, Tipo::Palacio, 2) + base_de_mejora(&r, Tipo::Palacio, 3);
        for (arrasado, coste, minutos) in [(true, todo, minutos_todo), (false, def.costo.clone(), def.tiempo_minutos)] {
            let mut a = palacio(&r, 5, arrasado);
            a.arrancar_obras(0, &r, &mut vec![]);
            assert_eq!(pagado(&a), mitad(&coste), "arrasado {arrasado}");
            assert_eq!(a.edificios[1].completa_en, Some(minutos / 2 * MS_POR_MINUTO), "arrasado {arrasado}");
        }
    }

    #[test]
    fn lo_encolado_que_pide_un_nivel_perdido_espera_y_la_obra_parada_se_vuelve_a_pagar() {
        let r = Reglas::cargar();
        let costo = r.catalogo.tipo(Tipo::SalaConsejo).costo.clone();
        let parada = |nivel: u32, por_pagar: bool| {
            let mut a = palacio(&r, nivel, false);
            a.edificios[1] = Edificio { por_pagar, ..Edificio::nuevo(9, Tipo::SalaConsejo, Estado::EnCola) };
            a
        };
        for por_pagar in [false, true] {
            let mut a = parada(2, por_pagar);
            a.arrancar_obras(0, &r, &mut vec![]);
            assert_eq!((pagado(&a), a.edificios[1].estado), (vec![], Estado::EnCola));
        }
        let mut a = parada(3, true);
        a.arrancar_obras(0, &r, &mut vec![]);
        assert_eq!((pagado(&a), a.edificios[1].estado, a.edificios[1].por_pagar), (ordenado(costo), Estado::EnConstruccion, false));

        let mut a = parada(3, true);
        for rec in TODOS {
            a.almacen.poner(rec, 0);
        }
        a.arrancar_obras(0, &r, &mut vec![]);
        assert_eq!(a.edificios[1].estado, Estado::EnCola, "sin con qué pagarla, espera");
        assert_eq!(a.quitar_de_cola(&r, 9), Ok(()));
        assert!(TODOS.into_iter().all(|rec| a.almacen.cantidad(rec) == 0), "quitarla no devuelve lo que se perdió");

        for (nivel, arranca) in [(2, false), (3, true)] {
            let mut a = parada(nivel, false);
            a.edificios[1] = Edificio { nivel_interno: 2, mejora_en_cola: true, ..Edificio::nuevo(9, Tipo::Barracon, Estado::Activo) };
            a.arrancar_obras(0, &r, &mut vec![]);
            assert_eq!(a.edificios[1].mejora.is_some(), arranca, "nivel {nivel}");
        }
    }

    #[test]
    fn con_el_operativo_bajado_por_mantenimiento_la_cola_y_las_reparaciones_de_conquista_avanzan_y_lo_arrasado_espera() {
        let r = Reglas::cargar();
        let a_medias = |edificio: Edificio| {
            let mut a = palacio(&r, 4, false);
            a.medidor.nivel_actual = 2;
            a.edificios[1] = edificio;
            a.arrancar_obras(0, &r, &mut vec![]);
            (a.edificios[1].estado, a.edificios[1].mejora.is_some())
        };
        let sala = Edificio::nuevo(9, Tipo::SalaConsejo, Estado::EnCola);
        let barracon = Edificio { nivel_interno: 2, mejora_en_cola: true, ..Edificio::nuevo(9, Tipo::Barracon, Estado::Activo) };
        let conquistado = Edificio { danado: true, ..Edificio::nuevo(9, Tipo::Palacio, Estado::EnCola) };
        let arrasado = Edificio { arrasado: true, ..conquistado.clone() };
        assert_eq!(a_medias(sala), (Estado::EnConstruccion, false), "obra encolada");
        assert_eq!(a_medias(barracon), (Estado::Activo, true), "mejora encolada");
        assert_eq!(a_medias(conquistado), (Estado::EnConstruccion, false), "reparación de conquista");
        assert_eq!(a_medias(arrasado), (Estado::EnCola, false), "lo arrasado sigue mirando el operativo");
    }

    #[test]
    fn lo_arrasado_que_pide_un_nivel_perdido_no_se_repara_ni_si_lo_pide_su_nivel_interno() {
        let r = Reglas::cargar();
        let def = r.catalogo.tipo(Tipo::Palacio);
        let interno = (2..=3).map(|n| def.nivel(n).unwrap().requisito_nivel_asentamiento).max().unwrap();
        assert!(interno > def.nivel_construccion);
        for nivel in [def.nivel_construccion - 1, interno - 1] {
            let mut a = palacio(&r, nivel, true);
            a.arrancar_obras(0, &r, &mut vec![]);
            assert_eq!((pagado(&a), a.edificios[1].estado), (vec![], Estado::EnCola), "nivel {nivel}");
        }
        let mut a = palacio(&r, interno, true);
        a.arrancar_obras(0, &r, &mut vec![]);
        assert_eq!(a.edificios[1].estado, Estado::EnConstruccion);
    }

    #[test]
    fn quitar_de_la_cola_lo_arrasado_no_devuelve_nada_y_no_ocupa_hueco_en_ella() {
        let r = Reglas::cargar();
        let mut a = palacio(&r, 5, true);
        assert_eq!(a.edificios.en_cola(), 0);
        assert_eq!(a.quitar_de_cola(&r, 9), Ok(()));
        assert_eq!((pagado(&a), a.edificios.len()), (vec![], 1));
    }

}

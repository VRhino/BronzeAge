use super::recompensas::{Cobro, Destino};
use super::*;
use crate::estado::Dato;
use crate::misiones::Dueno;
use asentamiento::catalogo::Tipo;
use asentamiento::asentamiento::Evento as EventoEco;

pub fn id_de_dueno(d: Dueno) -> String {
    match d {
        Dueno::Heroe(h) => ids::heroe(h),
        Dueno::Asentamiento(a) => ids::asentamiento(a),
        Dueno::Faccion(f) => ids::faccion(f),
    }
}

pub(crate) fn valor_de_estado(e: &crate::estado::Estado, d: Dueno, contador: &str) -> u64 {
    match (d, contador) {
        (Dueno::Asentamiento(a), _) => {
            let Some(a) = e.asentamientos.get(&a) else { return 0 };
            let tiene = |t: Tipo| u64::from(a.economia.edificios.iter().any(|x| x.tipo == t && x.activo()));
            match contador {
                "mercado" => tiene(Tipo::Mercado),
                "barracon" => tiene(Tipo::Barracon),
                "nivel" => u64::from(a.nivel()),
                "artesanos" => u64::from(a.economia.poblacion.artesanos > 0),
                "nobles" => u64::from(a.economia.poblacion.nobleza > 0),
                "aldeas" => u64::from(a.economia.aldeas_activas()),
                _ => 0,
            }
        }
        (Dueno::Faccion(f), "capital") => u64::from(e.asentamientos.values().any(|a| a.faccion == f)),
        _ => 0,
    }
}

impl Nucleo {
    pub fn misiones_de(&self, d: Dueno) -> Option<&crate::misiones::DeDueno> {
        self.estado.misiones.de(d)
    }

    pub(super) fn avance(&mut self, t: Instante, d: Dueno, contador: &str, n: u64) {
        if let Dueno::Heroe(h) = d {
            self.avance_recurrente(t, h, contador, n);
        }
        let r = self.estado.misiones.catalogo.clone();
        let antes = self.estado.misiones.de(d).cloned();
        let cumplidas = self.estado.misiones.sumar(&r, d, contador, n);
        self.tras_avance(t, d, cumplidas, false);
        self.tocar_si_cambio(d, antes);
    }

    fn tocar_si_cambio(&mut self, d: Dueno, antes: Option<crate::misiones::DeDueno>) {
        if self.estado.misiones.de(d) != antes.as_ref() {
            self.tocar_dueno(d);
        }
    }

    pub(super) fn avance_de_heroes(&mut self, t: Instante, heroes: &[u64], contador: &str, n: u64) {
        for &h in heroes {
            self.avance(t, Dueno::Heroe(h), contador, n);
        }
    }

    pub(super) fn mirar_misiones(&mut self, t: Instante, d: Dueno) {
        let antes = self.estado.misiones.de(d).cloned();
        self.tras_avance(t, d, Vec::new(), true);
        self.tocar_si_cambio(d, antes);
    }

    pub(super) fn misiones_con_plaza(&mut self, t: Instante, heroe: u64) {
        let Some(f) = self.heroe(heroe).and_then(|h| h.faccion) else { return };
        if self.plazas_de(f).next().is_none() {
            return;
        }
        let d = Dueno::Heroe(heroe);
        let r = self.estado.misiones.catalogo.clone();
        let antes = self.estado.misiones.de(d).cloned();
        let cumplidas = self.estado.misiones.cumplir_con_plaza(&r, d);
        self.tras_avance(t, d, cumplidas, false);
        self.tocar_si_cambio(d, antes);
    }

    pub(super) fn misiones_con_plaza_de_faccion(&mut self, t: Instante, faccion: u32) {
        let ciudadanos = self.estado.politica.facciones.get(faccion).map(|f| f.ciudadanos.clone()).unwrap_or_default();
        for h in ciudadanos {
            self.misiones_con_plaza(t, h);
        }
    }

    fn tras_avance(&mut self, t: Instante, d: Dueno, mut cumplidas: Vec<u16>, mut mirar: bool) {
        let r = self.estado.misiones.catalogo.clone();
        loop {
            mirar |= !cumplidas.is_empty();
            for i in std::mem::take(&mut cumplidas) {
                self.anunciar_cumplida(t, d, &r.misiones[i as usize].id);
            }
            if !mirar {
                return;
            }
            mirar = false;
            for c in self.estado.misiones.de_estado_activos(&r, d) {
                let valor = valor_de_estado(&self.estado, d, c);
                cumplidas.extend(self.estado.misiones.record(&r, d, c, valor));
            }
            if cumplidas.is_empty() {
                return;
            }
        }
    }

    fn anunciar_cumplida(&mut self, t: Instante, d: Dueno, id: &str) {
        let valores = vec![("mision", Dato::Texto(id.to_owned())), ("dueno", Dato::Texto(id_de_dueno(d)))];
        let base = EventoNucleo { valores, ..EventoNucleo::nuevo("mision.cumplida", t, vec![]) };
        let evento = match d {
            Dueno::Heroe(h) => EventoNucleo { heroes: vec![h], ..base },
            Dueno::Asentamiento(a) => EventoNucleo { asentamientos: vec![a], punto: self.estado.asentamientos.get(&a).map(|x| x.posicion), ..base },
            Dueno::Faccion(f) => EventoNucleo { facciones: vec![f], ..base },
        };
        self.tr.emitir(&self.estado, evento);
        self.tocar_dueno(d);
    }

    pub(super) fn tocar_dueno(&mut self, d: Dueno) {
        match d {
            Dueno::Heroe(h) => self.tr.tocar(Clase::Heroe, h),
            Dueno::Asentamiento(a) => self.tr.tocar(Clase::Asentamiento, a),
            Dueno::Faccion(f) => self.tr.tocar(Clase::Faccion, u64::from(f)),
        }
    }

    pub(super) fn misiones_de_sucesos(&mut self, id: u64, t: Instante, sucesos: &[EventoEco]) {
        let d = Dueno::Asentamiento(id);
        let mut mirar = false;
        for s in sucesos {
            match s {
                EventoEco::PuebloCompletado { id: p } if self.pueblo(*p).is_some_and(|(_, x)| x.es_aldea()) => mirar = true,
                EventoEco::PuebloCompletado { .. } => self.avance(t, d, "pueblos", 1),
                EventoEco::PuebloDestruido { .. } => mirar = true,
                EventoEco::RecintoCompletado { .. } => self.avance(t, d, "recintos", 1),
                EventoEco::AvanzadaCompletada { .. } => self.avance(t, d, "avanzadas", 1),
                EventoEco::EdificioCompletado { .. } | EventoEco::MejoraCompletada { .. } | EventoEco::NivelSubio { .. } | EventoEco::PrimerosArtesanos | EventoEco::PrimerosNobles => mirar = true,
                _ => {}
            }
        }
        if mirar {
            self.mirar_misiones(t, d);
        }
    }

    pub(super) fn avance_de_reclutamiento(&mut self, t: Instante, heroe: u64, edificio: Tipo, soldados: u64, nueva: bool) {
        let d = Dueno::Heroe(heroe);
        if nueva {
            self.avance(t, d, "escuadrones", 1);
        }
        let clase = match edificio {
            Tipo::CentroUrbano | Tipo::Barracon => "infanteria",
            Tipo::GaleriaDeTiro => "tiro",
            Tipo::Caballerizas => "caballeria",
            _ => return,
        };
        self.avance(t, d, clase, soldados);
    }

    pub(super) fn fijar_misiones_unicas(&mut self, t: Instante, texto: &str) -> Result<bool, Respuesta> {
        let v = self.estado.version;
        let invalida = |m: String| Respuesta::rechazo(rechazos::MISION_UNICAS_INVALIDAS, m, v);
        let json = serde_json::from_str(texto).map_err(|e| invalida(e.to_string()))?;
        let nuevo = crate::misiones::Reglas::desde(&json, &self.estado.reglas.economia.militar).map_err(invalida)?;
        if let Some(m) = nuevo.misiones.iter().find(|m| self.estado.recurrentes.catalogo.buscar(&m.id).is_some()) {
            return Err(invalida(format!("{}: ese id es de una misión recurrente", m.id)));
        }
        let viejo = self.estado.misiones.catalogo.clone();
        for m in &viejo.misiones {
            match nuevo.misiones.iter().find(|n| n.id == m.id) {
                None => return Err(Respuesta::rechazo(rechazos::MISION_UNICAS_FALTA, format!("{}: no se puede quitar una misión", m.id), v)),
                Some(n) if n.clase != m.clase => return Err(Respuesta::rechazo(rechazos::MISION_UNICAS_CAMBIA_DE_DUENO, format!("{}: no puede cambiar de dueño", m.id), v)),
                Some(_) => {}
            }
        }
        if *viejo == nuevo {
            return Ok(false);
        }
        let indice: Vec<u16> = viejo.misiones.iter().map(|m| nuevo.buscar(m.clase, &m.id).expect("mirado")).collect();
        for x in self.estado.misiones.duenos.values_mut() {
            for hechas in [&mut x.cumplidas, &mut x.reclamadas] {
                *hechas = hechas.iter().map(|&i| indice[i as usize]).collect();
            }
        }
        self.estado.misiones.catalogo = std::sync::Arc::new(nuevo);
        let duenos: Vec<Dueno> = self
            .estado
            .militar
            .heroes
            .keys()
            .map(|&h| Dueno::Heroe(h))
            .chain(self.estado.asentamientos.keys().map(|&a| Dueno::Asentamiento(a)))
            .chain(self.estado.politica.facciones.iter().map(|f| Dueno::Faccion(f.id)))
            .collect();
        for d in duenos {
            if let Dueno::Heroe(h) = d {
                self.misiones_con_plaza(t, h);
            }
            let r = self.estado.misiones.catalogo.clone();
            let cumplidas = self.estado.misiones.cumplir(&r, d);
            self.tras_avance(t, d, cumplidas, true);
            self.tocar_dueno(d);
        }
        Ok(true)
    }

    pub(super) fn reclamar_recompensa(&mut self, t: Instante, p: &Peticion, heroe: u64, dueno: Dueno, mision: &str) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        if !p.admin {
            self.autorizar_heroe(p, heroe, false)?;
        }
        if self.es_del_tablon(dueno, mision) {
            return self.reclamar_recurrente(t, p, heroe, dueno, mision);
        }
        let r = self.estado.misiones.catalogo.clone();
        let i = r.buscar(dueno.clase(), mision).ok_or_else(|| rechazo(rechazos::MISION_DESCONOCIDA, format!("{mision} no es una misión de {}", id_de_dueno(dueno))))?;
        let x = self.estado.misiones.de(dueno);
        if x.is_some_and(|x| x.reclamadas.contains(&i)) {
            return Err(rechazo(rechazos::MISION_YA_RECLAMADA, format!("{mision} ya se reclamó")));
        }
        if !x.is_some_and(|x| x.cumplidas.contains(&i)) {
            return Err(rechazo(rechazos::MISION_NO_CUMPLIDA, format!("{mision} aún no se ha cumplido")));
        }
        if !p.admin && !self.puede_reclamar(heroe, dueno) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, format!("no puedes reclamar las misiones de {}", id_de_dueno(dueno))));
        }
        let cobro = match dueno {
            Dueno::Heroe(h) => Cobro { destino: Destino::Heroe(h), faccion: self.heroe(h).and_then(|x| x.faccion), participacion: None },
            Dueno::Asentamiento(a) => Cobro { destino: Destino::Plaza(a), faccion: self.estado.asentamientos.get(&a).map(|x| x.faccion), participacion: Some((a, Some(heroe).filter(|&h| self.heroe(h).is_some()).into_iter().collect())) },
            Dueno::Faccion(f) => Cobro { destino: Destino::Capital(f), faccion: Some(f), participacion: None },
        };
        let dado = self.repartir(t, &r.misiones[i as usize].recompensa, cobro)?;
        self.estado.misiones.duenos.entry(dueno).or_default().reclamadas.insert(i);
        self.tocar_dueno(dueno);
        let mut valores = vec![("mision", Dato::Texto(mision.to_owned())), ("dueno", Dato::Texto(id_de_dueno(dueno)))];
        valores.extend(dado.valores);
        let base = EventoNucleo { valores, heroes: vec![heroe], ..EventoNucleo::nuevo("mision.reclamada", t, dado.datos) };
        let evento = match dueno {
            Dueno::Heroe(_) => base,
            Dueno::Asentamiento(a) => EventoNucleo { asentamientos: vec![a], punto: self.estado.asentamientos.get(&a).map(|x| x.posicion), ..base },
            Dueno::Faccion(f) => EventoNucleo { facciones: vec![f], ..base },
        };
        self.tr.emitir(&self.estado, evento);
        Ok(())
    }

    pub(super) fn puede_reclamar(&self, heroe: u64, dueno: Dueno) -> bool {
        match dueno {
            Dueno::Heroe(h) => h == heroe,
            Dueno::Asentamiento(a) => match self.estado.asentamientos.get(&a).and_then(|x| x.cargos.titular(asentamiento::Cargo::Gobernador)) {
                Some(g) => g == heroe,
                None => self.reside_como_miembro(heroe, a as u32),
            },
            Dueno::Faccion(f) => self.estado.politica.facciones.get(f).is_some_and(|x| x.rey == Some(heroe)),
        }
    }
}

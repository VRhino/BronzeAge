use super::*;
use crate::estado::{entidad_era, Dato, PRIO_ERA};
use crate::estado_ausencia::ENTIDAD_REVISION;
use militar::catalogo::Tropa;
use tecnologia::contador::{BandoDeBatalla, Contador, Delta, EscuadraDeBatalla};
use tecnologia::{Conjunto, TecId};

pub(super) const NIVELES_INDICE: usize = 8;

pub(super) fn con_hoplitas(mut tropas: impl Iterator<Item = Tropa>) -> bool {
    tropas.any(|t| t == Tropa::HoplitasCiudadanos)
}

fn indice_de_nivel(nivel: u32) -> usize {
    (nivel as usize).min(NIVELES_INDICE - 1)
}

impl Nucleo {
    pub fn tecnologia(&self) -> &tecnologia::EstadoTecnologia {
        &self.estado.tecnologia
    }

    pub fn tiene_tecnologia(&self, faccion: u32, tecnologia: &str) -> bool {
        self.estado.tiene_tecnologia(faccion, tecnologia)
    }

    pub fn orden_era(&self) -> u32 {
        self.estado.reglas.economia.tecnologia.eras[self.estado.tecnologia.era as usize].orden
    }

    pub fn plazas_en_nivel(&self, nivel: u32) -> u32 {
        self.espacio.plazas_por_nivel[indice_de_nivel(nivel)..].iter().sum()
    }

    pub(super) fn plazas_con_alcanzado(&self, nivel: u32) -> u32 {
        self.espacio.plazas_por_alcanzado[indice_de_nivel(nivel)..].iter().sum()
    }

    pub(super) fn contar_alcanzado(&mut self, antes: Option<u32>, ahora: Option<u32>) {
        if antes == ahora {
            return;
        }
        let indice = &mut self.espacio.plazas_por_alcanzado;
        if let Some(n) = antes {
            indice[indice_de_nivel(n)] -= 1;
        }
        if let Some(n) = ahora {
            indice[indice_de_nivel(n)] += 1;
        }
    }

    pub(super) fn bando_de_batalla(&self, heroes: &[u64], escuadras: impl IntoIterator<Item = (Tropa, i64, i64)>) -> BandoDeBatalla {
        let tropas = &self.estado.reglas.economia.militar.tropas;
        let escuadras: Vec<(Tropa, i64, i64)> = escuadras.into_iter().filter(|&(_, antes, _)| antes > 0).collect();
        BandoDeBatalla {
            facciones: heroes.iter().filter_map(|&h| self.heroe(h)?.faccion).collect(),
            heroes: heroes.len() as u32,
            soldados: escuadras.iter().map(|&(_, antes, _)| antes as u64).sum(),
            escuadras: escuadras
                .iter()
                .map(|&(t, _, despues)| {
                    let d = tropas.tropa(t);
                    EscuadraDeBatalla { edificio: d.edificio, escalon: d.escalon, sin_soldados: despues <= 0 }
                })
                .collect(),
        }
    }

    pub(super) fn con_rey(&self, heroes: impl IntoIterator<Item = u64>) -> bool {
        heroes.into_iter().any(|h| self.heroe(h).and_then(|x| x.faccion).and_then(|f| self.estado.politica.facciones.get(f)).is_some_and(|f| f.rey == Some(h)))
    }

    pub(super) fn contar(&mut self, t: Instante, d: Delta) {
        if d.es_vacio() {
            return;
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        let fijados = self.estado.tecnologia.aplicar(&r, &d, t);
        self.contadores_en = self.estado.version + 1;
        self.tras_logros(t, &fijados);
    }

    pub(super) fn subir_record(&mut self, t: Instante, c: Contador, valor: u64) {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let fijados = self.estado.tecnologia.subir_record(&r, c, valor, t);
        self.contadores_en = self.estado.version + 1;
        self.tras_logros(t, &fijados);
    }

    pub(super) fn contar_flujos(&mut self, t: Instante, contado: &[Mil; Contador::N]) {
        let Estado { reglas, tecnologia, .. } = &mut self.estado;
        let mut fijados = Vec::new();
        for (i, &n) in contado.iter().enumerate().filter(|(_, &n)| n > 0) {
            fijados.extend(tecnologia.sumar_milesimas(&reglas.economia.tecnologia, Contador::TODOS[i], n as u64, t));
        }
        self.tras_logros(t, &fijados);
    }

    pub(super) fn contar_comercio_entre_facciones(&mut self, t: Instante, mil: Mil) {
        let r = &self.estado.reglas.economia.tecnologia;
        let camino_real = r.buscar("camino_real").expect("camino_real está en TECNOLOGIAS");
        if mil <= 0 || !self.estado.tecnologia.era_abierta(r, camino_real) {
            return;
        }
        let mut contado = [0; Contador::N];
        contado[Contador::ComercioEntreFacciones.indice()] = mil;
        self.contar_flujos(t, &contado);
        self.contadores_en = self.estado.version + 1;
    }

    pub(super) fn contar_nivel(&mut self, t: Instante, faccion: u32, antes: Option<u32>, ahora: Option<u32>) {
        if antes == ahora {
            return;
        }
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        let indice = &mut self.espacio.plazas_por_nivel;
        if let Some(n) = antes {
            indice[indice_de_nivel(n)] -= 1;
        }
        if let Some(n) = ahora {
            indice[indice_de_nivel(n)] += 1;
        }
        if ahora.unwrap_or(0) <= antes.unwrap_or(0) {
            return;
        }
        self.mirar_aparicion(faccion);
        let r = self.estado.reglas.economia.tecnologia.clone();
        let mut fijados = Vec::new();
        for nivel in 2..=3 {
            let Some(c) = Contador::de_plazas_en_nivel(nivel as u8) else { continue };
            fijados.extend(self.estado.tecnologia.subir_record(&r, c, u64::from(self.plazas_en_nivel(nivel)), t));
        }
        self.tras_logros(t, &fijados);
    }

    fn ciudades_activas(&self) -> u32 {
        let plazo = self.estado.reglas.economia.tecnologia.ciudad_activa;
        let activas: std::collections::BTreeSet<u64> = self
            .estado
            .militar
            .heroes
            .values()
            .filter(|h| !h.faccion.and_then(|f| self.estado.politica.facciones.get(f)).is_some_and(|f| f.marcas.contains_key(&h.heroe.id)))
            .filter(|h| self.conectado_en(h.heroe.id, plazo))
            .filter_map(|h| match h.heroe.residencia {
                Some(militar::heroe::Residencia::Asentamiento(a)) => Some(u64::from(a)),
                _ => None,
            })
            .filter(|a| self.estado.asentamientos.contains_key(a))
            .collect();
        u32::try_from(activas.len()).unwrap_or(u32::MAX)
    }

    fn revisar_ciudades(&mut self, t: Instante) {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let (activas, antes) = (self.ciudades_activas(), self.estado.tecnologia.ciudades.clone());
        let fijados = self.estado.tecnologia.revisar_ciudades(&r, activas, t);
        if antes != self.estado.tecnologia.ciudades {
            self.tr.tocar(Clase::Tecnologia, 0);
        }
        self.tras_logros(t, &fijados);
    }

    fn armar_revision(&mut self, t: Instante) {
        if self.estado.ausencia.revision_en.is_some() || self.estado.politica.facciones.iter().next().is_none() {
            return;
        }
        let te = &self.estado.tecnologia;
        let primera = te.era_desde + self.estado.reglas.economia.tecnologia.fija_la_primera;
        let en = if te.ciudades[usize::from(te.era)].is_none() && te.era == 0 { t.max(primera) } else { t + tecnologia::datos::DIA };
        let clave = self.estado.generaciones.clave(ENTIDAD_REVISION);
        self.estado.cola.programar(en, PRIO_ERA, clave, Carga::Revision);
        self.estado.ausencia.revision_en = Some(en);
    }

    pub(super) fn cita_de_revision(&mut self, t: Instante) {
        self.estado.ausencia.revision_en = None;
        self.revisar_ciudades(t);
        self.armar_revision(t);
    }

    fn tras_logros(&mut self, t: Instante, fijados: &[TecId]) {
        if fijados.is_empty() {
            return;
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        for &x in fijados {
            let partes: Vec<_> = self.estado.tecnologia.partes_del_logro(&r, x).collect();
            for (contador, umbral) in partes {
                let valores = vec![("contador", Dato::Texto(contador.nombre().to_owned()))];
                self.tr.emitir(&self.estado, EventoNucleo { valores, publico: true, ..EventoNucleo::nuevo("tecnologia.logro", t, vec![("umbral", umbral as i64)]) });
            }
        }
        self.tocar_lo_publico();
        self.mirar_aparicion_de_todas();
        self.cantar(t);
        self.mirar_era(t);
    }

    fn tocar_lo_publico(&mut self) {
        self.tr.tocar(Clase::Tecnologia, 0);
        let facciones = crate::proyeccion::audiencia::facciones(&self.estado);
        self.tr.tocar_todos(Clase::Faccion, facciones.into_iter().map(u64::from));
    }

    fn mirar_era(&mut self, t: Instante) {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let Some(cambio) = self.estado.tecnologia.avanzar_era(&r, t) else {
            let antes = self.estado.tecnologia.proxima_era_en(&r).map(|en| en.max(t));
            if self.estado.era_en.is_some() && self.estado.era_en != antes {
                self.estado.generaciones.subir(entidad_era());
                self.estado.era_en = None;
                self.armar_era(t);
            }
            return;
        };
        self.revisar_ciudades(t);
        let era = &r.eras[cambio.era as usize];
        let datos = vec![("orden", i64::from(era.orden)), ("porPlazo", cambio.por_plazo as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { valores: vec![("era", Dato::Texto(era.id.clone()))], publico: true, ..EventoNucleo::nuevo("era.comienza", t, datos) });
        self.tocar_lo_publico();
        self.mirar_aparicion_de_todas();
        self.cantar(t);
        self.estado.generaciones.subir(entidad_era());
        self.estado.era_en = None;
        self.armar_era(t);
    }

    pub(super) fn armar_era(&mut self, t: Instante) {
        self.armar_revision(t);
        if self.estado.era_en.is_some() || self.estado.politica.facciones.iter().next().is_none() {
            return;
        }
        let r = &self.estado.reglas.economia.tecnologia;
        let Some(en) = self.estado.tecnologia.proxima_era_en(r) else { return };
        let en = en.max(t);
        let clave = self.estado.generaciones.clave(entidad_era());
        self.estado.cola.programar(en, PRIO_ERA, clave, Carga::Era);
        self.estado.era_en = Some(en);
    }

    pub(super) fn cita_de_era(&mut self, t: Instante) {
        self.estado.era_en = None;
        self.mirar_era(t);
        self.armar_era(t);
    }

    pub(super) fn fijar_tecnologias(&mut self, t: Instante, faccion: u32, tecnologias: &[String]) -> Result<bool, String> {
        let r = self.estado.reglas.economia.tecnologia.clone();
        let mut dadas = Conjunto::VACIO;
        for x in tecnologias {
            dadas.poner(r.buscar(x).ok_or_else(|| x.clone())?);
        }
        let antes = self.estado.tecnologia.de(&r, faccion);
        let adoptadas = r.de_arranque.union(dadas);
        if antes.adoptadas == adoptadas && dadas.es_subconjunto_de(antes.aparecidas) {
            return Ok(false);
        }
        for x in dadas.iter() {
            self.registrar_aparicion(faccion, x, t);
        }
        self.estado.tecnologia.de_mut(&r, faccion).adoptadas = adoptadas;
        self.tocar_armerias_de(faccion);
        self.subir_estilo_de_faccion(faccion);
        self.mirar_aparicion(faccion);
        Ok(true)
    }
}

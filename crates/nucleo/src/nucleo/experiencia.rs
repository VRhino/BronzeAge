use super::*;
use crate::estado::Dato;
use asentamiento::edificio::Edificios;
use asentamiento::Tipo;
use politica::autorizacion::Actor;
use politica::capital::{self, ErrorCapital, PlazaDeCapital};
use politica::nivel::{self as reglas_nivel, Hecho};

pub(super) mod motivo {
    pub const TRUEQUE: i64 = 1;
    pub const COMBATE: i64 = 2;
    pub const BATALLA: i64 = 3;
    pub const EDIFICIO: i64 = 4;
    pub const CONQUISTA: i64 = 5;
    pub const ASCENSO: i64 = 6;
    pub const FUNDACION: i64 = 7;
    pub const BANDIDOS: i64 = 8;
    pub const MISION: i64 = 9;
}

fn rechazo_de_capital(e: ErrorCapital) -> (&'static str, String) {
    use rechazos::*;
    match e {
        ErrorCapital::PlazaAjena => (CAPITAL_PLAZA_AJENA, "la plaza no es de la Facción".into()),
        ErrorCapital::SinPalacio => (CAPITAL_SIN_PALACIO, "la plaza no tiene un Palacio activo".into()),
        ErrorCapital::YaEsLaCapital => (CAPITAL_YA_ES_LA_CAPITAL, "la plaza ya es la capital".into()),
        ErrorCapital::Cooldown { libre_en } => (CAPITAL_COOLDOWN, format!("la capital designada sigue en pie: se podrá trasladar desde {libre_en}")),
    }
}

impl Nucleo {
    pub fn nivel_de_faccion(&self, faccion: u32) -> u32 {
        self.estado.politica.facciones.get(faccion).map_or(1, |f| f.nivel(&self.estado.reglas.economia.politica))
    }

    pub(super) fn dar_experiencia(&mut self, t: Instante, faccion: u32, delta: Mil, motivo: i64) {
        if delta <= 0 || !self.estado.politica.facciones.existe(faccion) {
            return;
        }
        let r = self.estado.reglas.economia.politica.clone();
        let sube = self.estado.politica.facciones.aplicar_experiencia(&r, faccion, delta);
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        let total = self.estado.politica.facciones.get(faccion).map_or(0, |f| f.experiencia);
        self.emitir_propio(t, "faccion.experiencia", vec![], vec![("faccion", i64::from(faccion)), ("motivo", motivo), ("cantidad", delta), ("experiencia", total)]);
        if let Some(nivel) = sube {
            self.emitir_propio(t, "faccion.nivel_subio", vec![], vec![("faccion", i64::from(faccion)), ("nivel", i64::from(nivel))]);
        }
    }

    pub(super) fn dar_experiencia_por(&mut self, t: Instante, faccion: u32, hecho: Hecho, motivo: i64) {
        let delta = reglas_nivel::xp_de(&self.estado.reglas.economia.politica.nivel, hecho);
        self.dar_experiencia(t, faccion, delta, motivo);
    }

    pub(super) fn experiencia_de_combate(&mut self, t: Instante, informe: &combate::resolucion::Informe) {
        let ratio = self.estado.reglas.economia.politica.nivel.ratio_combate_digno;
        let heroes = informe.atacante.heroes.iter().chain(&informe.defensor.heroes).copied().collect();
        self.experiencia_si_digno(t, informe.digno(ratio), heroes);
    }

    pub(super) fn experiencia_de_asalto(&mut self, t: Instante, heroes: &[u64], poder_atacante: Mil, defensa: Mil) {
        let digno = reglas_nivel::combate_digno(&self.estado.reglas.economia.politica.nivel, poder_atacante, defensa);
        self.experiencia_si_digno(t, digno, heroes.to_vec());
    }

    fn experiencia_si_digno(&mut self, t: Instante, digno: bool, heroes: Vec<u64>) {
        if digno {
            self.experiencia_por_heroes(t, heroes, |heroes| Hecho::Combate { heroes, digno: true }, motivo::COMBATE);
        }
    }

    pub(super) fn experiencia_de_batalla(&mut self, t: Instante, por_faccion: std::collections::BTreeMap<u32, u32>) {
        for (f, n) in por_faccion {
            self.dar_experiencia_por(t, f, Hecho::BatallaUnity { heroes: n }, motivo::BATALLA);
        }
    }

    fn experiencia_por_heroes(&mut self, t: Instante, heroes: Vec<u64>, hecho: impl Fn(u32) -> Hecho, motivo: i64) {
        let mut por_faccion: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
        for f in heroes.into_iter().filter_map(|h| self.heroe(h).and_then(|x| x.faccion)) {
            *por_faccion.entry(f).or_insert(0) += 1;
        }
        for (f, n) in por_faccion {
            self.dar_experiencia_por(t, f, hecho(n), motivo);
        }
    }

    pub(super) fn experiencia_de_bandidos(&mut self, t: Instante, faccion: Option<u32>) {
        let Some(f) = faccion else { return };
        let nivel_faccion = self.nivel_de_faccion(f);
        self.dar_experiencia_por(t, f, Hecho::Bandidos { nivel_faccion }, motivo::BANDIDOS);
    }

    pub(super) fn registrar_derrota(&mut self, perdedora: u32, ganadora: Option<u32>) {
        self.estado.politica.facciones.registrar_derrota(perdedora, ganadora);
        self.tr.tocar(Clase::Faccion, u64::from(perdedora));
    }

    fn plazas_de_capital(&self, faccion: u32, todas: bool) -> impl Iterator<Item = PlazaDeCapital> + Clone + '_ {
        self.plazas_de(faccion).map(move |a| PlazaDeCapital {
            id: a.id as u32,
            faccion,
            desde: a.de_la_faccion_desde,
            palacio_activo: (todas || a.capital_de == Some(faccion)) && a.economia.edificios.activos(Tipo::Palacio) > 0,
            marca: a.capital_de,
        })
    }

    pub fn capital_de(&self, faccion: u32) -> Option<u64> {
        let plazas = self.plazas_de_capital(faccion, false);
        let libres = plazas.clone().filter(|p| !self.es_tomada(u64::from(p.id)));
        capital::efectiva(faccion, libres).or_else(|| capital::efectiva(faccion, plazas)).map(u64::from)
    }

    pub(super) fn exterior_de_capital(&self, id: u64, nivel_faccion: u32) -> (bool, Mil, bool) {
        let a = &self.estado.asentamientos[&id];
        let sola = self.espacio.plazas_por_faccion.get(&a.faccion).is_none_or(|s| s.len() <= 1);
        let capital = if sola { Some(id) } else { self.capital_de(a.faccion) };
        match capital {
            Some(c) if c != id => (false, a.posicion.dist(self.estado.asentamientos[&c].posicion), false),
            _ => {
                let minimo = self.estado.reglas.economia.datos.catalogo.tipo(Tipo::GranFundicion).nivel_faccion_minimo;
                let cuenta = minimo.is_none_or(|m| nivel_faccion >= m);
                (true, 0, cuenta && self.plazas_de(a.faccion).any(|p| p.economia.edificios.en_cualquier_estado(Tipo::GranFundicion) > 0))
            }
        }
    }

    pub(crate) fn mantenimiento_de_plaza(&self, id: u64) -> asentamiento::Costo {
        let a = &self.estado.asentamientos[&id];
        let (_, distancia, _) = self.exterior_de_capital(id, self.nivel_de_faccion(a.faccion));
        a.economia.coste_mantenimiento(&self.estado.reglas.economia.datos, distancia)
    }

    pub(crate) fn extraccion_de_plaza(&self, id: u64) -> asentamiento::Costo {
        let (Some(geo), Some(fertilidad)) = (self.geografia.as_ref(), self.fertilidad_de_zona(id)) else { return vec![] };
        let densidad = |p: u32| geo.mapa.densidad_ppm.get(p as usize).copied().unwrap_or(0);
        self.estado.asentamientos[&id].economia.extraccion_con_todos(&self.estado.reglas.economia.datos, fertilidad, &densidad)
    }

    fn nombres_en_uso(&self) -> impl Iterator<Item = &str> {
        self.estado.asentamientos.values().flat_map(|a| std::iter::once(a.nombre.as_str()).chain(a.economia.pueblos.iter().map(|p| p.nombre.as_str())))
    }

    pub(super) fn nombre_de_ciudad_libre(&self, id: u64) -> String {
        politica::nombres::ciudad_libre(self.nombres_en_uso(), &ids::asentamiento(id)).unwrap_or_default().to_owned()
    }

    pub(super) fn nombre_de_pueblo_libre(&self, id: u64) -> String {
        politica::nombres::ciudad_libre(self.nombres_en_uso(), &ids::pueblo(id)).unwrap_or_default().to_owned()
    }

    pub(super) fn ejecutar_capital_y_nombre(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        match &p.comando {
            Comando::DesignarCapital { heroe, faccion, asentamiento } => {
                self.autorizar_heroe(p, *heroe, false)?;
                if !self.estado.politica.facciones.existe(*faccion) {
                    return Err(rechazo(rechazos::FACCION_NO_EXISTE, "la Facción no existe".into()));
                }
                if !(Actor { yo: *heroe, politica: &self.estado.politica, vista: self }).rey_de_faccion(*faccion) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "solo el Rey designa la capital".into()));
                }
                self.plaza_o_rechazo(*asentamiento)?;
                self.rechazar_si_tomada(p, *asentamiento)?;
                if self.cercos_contra(*faccion).next().is_some() {
                    return Err(rechazo(rechazos::CERCO_CAPITAL_CERCADA, "no se traslada la capital con una ciudad cercada".into()));
                }
                let (r, plazas) = (self.estado.reglas.economia.politica.clone(), self.plazas_de_capital(*faccion, true).collect::<Vec<_>>());
                let quitar = self.estado.politica.facciones.designar_capital(&r, *faccion, &plazas, *asentamiento as u32, t).expect("la Facción existe").map_err(|e| {
                    let (c, m) = rechazo_de_capital(e);
                    rechazo(c, m)
                })?;
                for q in quitar.into_iter().map(u64::from) {
                    self.estado.asentamientos.get_mut(&q).expect("es de la Facción").capital_de = None;
                    self.tr.tocar(Clase::Asentamiento, q);
                }
                self.estado.asentamientos.get_mut(asentamiento).expect("existe").capital_de = Some(*faccion);
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                self.mirar_aparicion(*faccion);
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
                self.emitir_propio(t, "faccion.capital_designada", vec![*asentamiento], vec![("faccion", i64::from(*faccion)), ("asentamiento", *asentamiento as i64), ("heroe", *heroe as i64)]);
                self.mirar_misiones(t, Dueno::Faccion(*faccion));
                Ok(vec![])
            }
            Comando::RenombrarAsentamiento { heroe, asentamiento, nombre } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.plaza_o_rechazo(*asentamiento)?;
                self.rechazar_si_tomada(p, *asentamiento)?;
                if !self.es_gobernador_residente(*heroe, *asentamiento) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "solo el Gobernador de la plaza le cambia el nombre".into()));
                }
                let limpio = nombre.trim().to_owned();
                if self.estado.asentamientos[asentamiento].nombre == limpio {
                    return Err(Respuesta::sin_cambios(v));
                }
                self.exigir_nombre_libre(&limpio, "una plaza", *asentamiento)?;
                let a = self.estado.asentamientos.get_mut(asentamiento).expect("existe");
                a.nombre = limpio.clone();
                self.tr.tocar(Clase::Asentamiento, *asentamiento);
                let punto = Some(a.posicion);
                let datos = vec![("asentamiento", *asentamiento as i64), ("heroe", *heroe as i64)];
                self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![*asentamiento], punto, valores: vec![("nombre", Dato::Texto(limpio))], ..EventoNucleo::nuevo("asentamiento.renombrado", t, datos) });
                Ok(vec![])
            }
            Comando::RenombrarPueblo { heroe, pueblo, nombre } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let (plaza, pu) = self.pueblo(*pueblo).ok_or_else(|| rechazo(rechazos::PUEBLO_DESCONOCIDO, ids::pueblo(*pueblo)))?;
                self.rechazar_si_tomada(p, plaza)?;
                if !self.es_gobernador_residente(*heroe, plaza) {
                    return Err(rechazo(rechazos::NO_AUTORIZADO, "solo el Gobernador de la plaza madre le cambia el nombre al pueblo".into()));
                }
                let limpio = nombre.trim().to_owned();
                if pu.nombre == limpio {
                    return Err(Respuesta::sin_cambios(v));
                }
                self.exigir_nombre_libre(&limpio, "un pueblo", *pueblo)?;
                let pu = self.estado.asentamientos.get_mut(&plaza).and_then(|a| a.economia.pueblos.iter_mut().find(|x| x.id == *pueblo)).expect("existe");
                pu.nombre = limpio.clone();
                self.tr.tocar(Clase::Pueblo, *pueblo);
                let punto = self.posicion_de_pueblo(*pueblo);
                let datos = vec![("pueblo", *pueblo as i64), ("asentamiento", plaza as i64), ("heroe", *heroe as i64)];
                self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto, valores: vec![("nombre", Dato::Texto(limpio))], ..EventoNucleo::nuevo("pueblo.renombrado", t, datos) });
                Ok(vec![])
            }
            _ => unreachable!("solo se llama con DesignarCapital, RenombrarAsentamiento y RenombrarPueblo"),
        }
    }

    fn es_gobernador_residente(&self, heroe: u64, plaza: u64) -> bool {
        (Actor { yo: heroe, politica: &self.estado.politica, vista: self }).cargo_en_el_sitio(plaza as u32, &[asentamiento::Cargo::Gobernador])
    }

    fn exigir_nombre_libre(&self, limpio: &str, que: &str, id: u64) -> Result<(), Respuesta> {
        self.exigir_nombre_de_jugador(limpio, que, rechazos::ASENTAMIENTO_NOMBRE_LARGO, rechazos::ASENTAMIENTO_NOMBRE_CONTROL)?;
        let normal = politica::nombres::normalizar(limpio);
        let repetido = self.estado.asentamientos.values().any(|a| {
            (a.id != id && politica::nombres::normalizar(&a.nombre) == normal) || a.economia.pueblos.iter().any(|p| p.id != id && politica::nombres::normalizar(&p.nombre) == normal)
        });
        if !limpio.is_empty() && repetido {
            return Err(Respuesta::rechazo(rechazos::ASENTAMIENTO_NOMBRE_DUPLICADO, "otra plaza o pueblo ya se llama así", self.estado.version));
        }
        Ok(())
    }
}

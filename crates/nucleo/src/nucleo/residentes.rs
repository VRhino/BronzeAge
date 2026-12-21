use super::*;
use crate::estado::{entidad_residentes, Dato, PRIO_RESIDENTES};
use asentamiento::catalogo::Tipo;
use asentamiento::edificio::Edificios;
use tecnologia::epicas::{Avance, ErrorEpica, Hecho};
use tecnologia::residentes::{self as reglas_residentes, Llegada};
use tecnologia::{Residentes, TecId};

pub(super) fn por_plaza(r: &Residentes) -> BTreeMap<u64, u32> {
    let mut m = BTreeMap::new();
    for a in &r.aedas {
        *m.entry(u64::from(a.plaza)).or_insert(0) += 1;
    }
    m
}

fn rechazo_de_epica(e: ErrorEpica) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorEpica::NoViveAqui => (EPICA_NO_VIVE_AQUI, "ese Aeda no vive en esta plaza"),
        ErrorEpica::SinEpica => (EPICA_SIN_EPICA, "esa tecnología no tiene épica"),
        ErrorEpica::AedaAjeno => (EPICA_AEDA_AJENO, "el Aeda aún no se ha asentado con el dueño actual de la plaza"),
        ErrorEpica::YaCanta => (EPICA_YA_CANTA, "el Aeda ya canta una épica: hay que abandonarla antes"),
        ErrorEpica::SinLogro => (EPICA_SIN_LOGRO, "el logro del servidor de esa tecnología aún no se ha cumplido"),
        ErrorEpica::EraCerrada => (EPICA_ERA_CERRADA, "la Era de esa tecnología aún no ha empezado"),
        ErrorEpica::YaAparecida => (EPICA_YA_APARECIDA, "esa tecnología ya le ha aparecido a la Facción"),
        ErrorEpica::OtroLaCanta => (EPICA_OTRO_LA_CANTA, "otro Aeda de la Facción ya canta la épica de esa tecnología"),
        ErrorEpica::NoCanta => (EPICA_NO_CANTA, "el Aeda no canta ninguna épica"),
    }
}

impl Nucleo {
    pub fn residentes(&self) -> &Residentes {
        &self.estado.residentes
    }

    pub fn residentes_en(&self, plaza: u64) -> u32 {
        self.espacio.residentes_por_plaza.get(&plaza).copied().unwrap_or(0)
    }

    pub(super) fn mecenazgo(&self, faccion: u32) -> i64 {
        let residentes: u32 = self.plazas_de(faccion).map(|a| self.residentes_en(a.id)).sum();
        i64::from(self.estado.residentes.cumplidas_de(faccion)) * 10 + i64::from(residentes)
    }

    fn cupo_de_residentes(&self, plaza: u64) -> u32 {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return 0 };
        let eco = &a.economia;
        reglas_residentes::cupo(&self.estado.reglas.economia.tecnologia, eco.edificios.activos(Tipo::Palacio) > 0, eco.poblacion.nobleza > 0, a.nivel_actual().min(u8::MAX as u32) as u8)
    }

    pub(super) fn revisar_residentes(&mut self, plaza: u64, t: Instante) {
        loop {
            let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
            let faccion = a.faccion;
            let cupo = self.cupo_de_residentes(plaza);
            let ajuste = self.estado.residentes.ajustar(plaza as u32, cupo, t);
            for &aeda in &ajuste.salen {
                self.contar_residente(plaza, -1);
                self.tocar_residente(aeda);
                self.emitir_propio(t, "aedas.residente_se_va", vec![plaza], vec![("aedaResidente", i64::from(aeda)), ("faccion", i64::from(faccion)), ("cupo", i64::from(cupo))]);
            }
            if !ajuste.salen.is_empty() {
                self.tocar_residentes(faccion, plaza);
            }
            let Some(espera) = ajuste.espera else {
                return self.programar_llegada(plaza, None);
            };
            let r = self.estado.reglas.economia.tecnologia.clone();
            let umbral = r.aedas.umbral_reputacion_baja;
            let rep = self.estado.comercio.reputacion.get(&faccion);
            let baja = rep.map_or(0, |x| x.valor_en(t)) <= umbral;
            let sube = rep.filter(|_| baja).and_then(|x| x.cruce_de(umbral + 1, t));
            match reglas_residentes::llegada(&r, espera, t, baja, sube) {
                Llegada::MirarEn(en) => return self.programar_llegada(plaza, Some(en.max(t + 1))),
                Llegada::Llega => {
                    let aeda = self.estado.residentes.llega(plaza as u32, faccion, t);
                    self.contar_residente(plaza, 1);
                    self.tocar_residente(aeda);
                    self.tocar_residentes(faccion, plaza);
                    self.emitir_propio(t, "aedas.residente_llega", vec![plaza], vec![("aedaResidente", i64::from(aeda)), ("faccion", i64::from(faccion))]);
                }
            }
        }
    }

    fn programar_llegada(&mut self, plaza: u64, en: Option<Instante>) {
        let actual = self.estado.residentes_citas.get(&plaza).copied();
        if actual == en {
            return;
        }
        let entidad = entidad_residentes(plaza);
        if actual.is_some() {
            self.estado.generaciones.subir(entidad);
        }
        match en {
            Some(en) => {
                self.estado.residentes_citas.insert(plaza, en);
                let clave = self.estado.generaciones.clave(entidad);
                self.estado.cola.programar(en, PRIO_RESIDENTES, clave, Carga::Residentes);
            }
            None => {
                self.estado.residentes_citas.remove(&plaza);
            }
        }
    }

    pub(super) fn cita_de_residentes(&mut self, entidad: u64, t: Instante) {
        let plaza = crate::estado_comercio::id_de_entidad(entidad);
        self.estado.residentes_citas.remove(&plaza);
        self.revisar_residentes(plaza, t);
    }

    pub(super) fn reputacion_de_residentes(&mut self, faccion: u32, t: Instante) {
        if self.estado.residentes_citas.is_empty() {
            return;
        }
        let esperan: Vec<u64> = self.plazas_de(faccion).map(|a| a.id).filter(|p| self.estado.residentes_citas.contains_key(p)).collect();
        for p in esperan {
            self.revisar_residentes(p, t);
        }
    }

    pub(super) fn contar_residente(&mut self, plaza: u64, d: i32) {
        let n = self.espacio.residentes_por_plaza.entry(plaza).or_insert(0);
        *n = n.saturating_add_signed(d);
        if *n == 0 {
            self.espacio.residentes_por_plaza.remove(&plaza);
        }
    }

    pub(super) fn tocar_residente(&mut self, aeda: u32) {
        self.tr.tocar(Clase::Residente, u64::from(aeda));
    }

    pub(super) fn tocar_residentes(&mut self, faccion: u32, plaza: u64) {
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.tr.tocar(Clase::Asentamiento, plaza);
    }

    pub(super) fn residentes_tras_la_ruina(&mut self, plaza: u64) {
        let fuera = self.estado.residentes.quitar_plaza(plaza as u32);
        self.tr.tocar_todos(Clase::Residente, fuera.iter().map(|&a| u64::from(a)));
        if !fuera.is_empty() {
            self.espacio.residentes_por_plaza.remove(&plaza);
        }
        self.programar_llegada(plaza, None);
    }

    pub(super) fn residentes_tras_la_conquista(&mut self, t: Instante, plaza: u64, vieja: u32, nueva: u32) {
        let pasan: Vec<u64> = self.estado.residentes.de_plaza(plaza as u32).iter().map(|a| u64::from(a.id)).collect();
        self.tr.tocar_todos(Clase::Residente, pasan);
        for (aeda, tec) in self.estado.residentes.cambiar_de_dueno(plaza as u32, nueva) {
            self.epica_perdida(t, aeda, vieja, tec, Some(plaza), "conquista");
        }
        self.revisar_residentes(plaza, t);
    }

    pub(super) fn trasladar_residentes(&mut self, t: Instante, origen: u32, destino: u32, plazas: &[u64]) {
        let res = &mut self.estado.residentes;
        let pasan: Vec<u64> = res.aedas.iter().filter(|a| a.faccion == origen).map(|a| u64::from(a.id)).collect();
        self.tr.tocar_todos(Clase::Residente, pasan);
        let res = &mut self.estado.residentes;
        res.aedas.iter_mut().filter(|a| a.faccion == origen).for_each(|a| a.faccion = destino);
        if let Some(n) = res.cumplidas.remove(&origen) {
            *res.cumplidas.entry(destino).or_insert(0) += n;
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        let aparecidas = self.estado.tecnologia.de(&r, destino).aparecidas;
        let sobran: Vec<TecId> = self.estado.residentes.aedas.iter().filter(|a| a.faccion == destino).filter_map(|a| a.epica.as_ref().map(|e| e.tec)).filter(|&x| aparecidas.contiene(x)).collect();
        for x in sobran {
            self.epicas_sobrantes(t, destino, x);
        }
        for (aeda, x) in self.estado.residentes.unificar(destino) {
            let plaza = self.estado.residentes.get(aeda).map(|a| u64::from(a.plaza));
            self.epica_perdida(t, aeda, destino, x, plaza, "unificada");
        }
        for &p in plazas {
            self.revisar_residentes(p, t);
        }
    }

    pub(super) fn epicas_sobrantes(&mut self, t: Instante, faccion: u32, x: TecId) {
        let sobran = self.estado.residentes.al_aparecer(faccion, x);
        if sobran.is_empty() {
            return;
        }
        for aeda in sobran {
            let plaza = self.estado.residentes.get(aeda).map(|a| u64::from(a.plaza));
            self.epica_perdida(t, aeda, faccion, x, plaza, "aparecida");
        }
    }

    fn epica_perdida(&mut self, t: Instante, aeda: u32, faccion: u32, x: TecId, plaza: Option<u64>, motivo: &'static str) {
        let mut datos = vec![("aedaResidente", i64::from(aeda)), ("faccion", i64::from(faccion))];
        datos.extend(plaza.map(|p| ("plaza", p as i64)));
        let tecnologia = self.estado.reglas.economia.tecnologia.def(x).id.clone();
        let valores = vec![("tecnologia", Dato::Texto(tecnologia)), ("motivo", Dato::Texto(motivo.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { facciones: vec![faccion], valores, ..EventoNucleo::nuevo("aedas.epica_abandonada", t, datos) });
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.tocar_residente(aeda);
    }

    pub(super) fn ejecutar_epica(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let (heroe, plaza, aeda, tecnologia) = match p.comando {
            Comando::EmpezarEpica { heroe, asentamiento, aeda, tecnologia } => (heroe, asentamiento, aeda, Some(tecnologia)),
            Comando::AbandonarEpica { heroe, asentamiento, aeda } => (heroe, asentamiento, aeda, None),
            _ => unreachable!("solo las órdenes de las épicas"),
        };
        let v = self.estado.version;
        let rechazo = |(c, m): (&'static str, &str)| Respuesta::rechazo(c, m, v);
        let duena = self.plaza_o_rechazo(plaza)?.faccion;
        self.autorizar_en_plaza(p, plaza, Some(heroe))?;
        let r = self.estado.reglas.economia.tecnologia.clone();
        let (codigo, x, mut datos, motivo) = match tecnologia {
            Some(x) => {
                if usize::from(x) >= r.catalogo.len() {
                    return Err(rechazo((rechazos::TECNOLOGIA_DESCONOCIDA, "esa tecnología no existe")));
                }
                let capitulos = self.estado.residentes.empezar_epica(&r, &self.estado.tecnologia, plaza as u32, duena, aeda, x).map_err(|e| rechazo(rechazo_de_epica(e)))?;
                ("aedas.epica_empieza", x, vec![("capitulo", 0), ("capitulos", i64::from(capitulos))], None)
            }
            None => {
                let x = self.estado.residentes.abandonar_epica(plaza as u32, aeda).map_err(|e| rechazo(rechazo_de_epica(e)))?;
                ("aedas.epica_abandonada", x, vec![], Some("orden"))
            }
        };
        datos.extend([("aedaResidente", i64::from(aeda)), ("faccion", i64::from(duena))]);
        let mut valores = vec![("tecnologia", Dato::Texto(r.def(x).id.clone()))];
        valores.extend(motivo.map(|m| ("motivo", Dato::Texto(m.into()))));
        let punto = self.estado.asentamientos.get(&plaza).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto, valores, ..EventoNucleo::nuevo(codigo, t, datos) });
        self.tr.tocar(Clase::Faccion, u64::from(duena));
        self.tocar_residente(aeda);
        if codigo == "aedas.epica_empieza" {
            self.avance(t, Dueno::Faccion(duena), "epicas", 1);
        }
        Ok(vec![])
    }

    pub(super) fn hecho_epico(&mut self, h: Option<Hecho>) {
        if let Some(h) = h {
            self.hechos_epicos.push(h);
        }
    }

    pub(super) fn hecho_de_caravana(&mut self, caravana: u64, comercial: bool, origen: u64, carga: Mil) {
        let faccion = self.estado.asentamientos.get(&origen).map(|a| a.faccion);
        let h = Hecho::caravana(&self.estado.reglas.economia.tecnologia, caravana, comercial, origen as u32, faccion, carga);
        self.hecho_epico(h);
    }

    pub(super) fn avanzar_epicas(&mut self, t: Instante) {
        if self.hechos_epicos.is_empty() {
            return;
        }
        let hechos = std::mem::take(&mut self.hechos_epicos);
        if !self.estado.residentes.aedas.iter().any(|a| a.epica.is_some()) {
            return;
        }
        let r = self.estado.reglas.economia.tecnologia.clone();
        let Estado { residentes, tecnologia, asentamientos, .. } = &mut self.estado;
        let avances = residentes.avanzar_epicas(&r, tecnologia, &hechos, |p| asentamientos.get(&u64::from(p)).map(|a| a.faccion), t);
        for av in avances {
            match av {
                Avance::Hecho { aeda } => {
                    if let Some(a) = self.estado.residentes.get(aeda) {
                        let f = a.faccion;
                        self.tr.tocar(Clase::Faccion, u64::from(f));
                    }
                    self.tocar_residente(aeda);
                }
                Avance::Capitulo { aeda, plaza, faccion, tec, capitulo, capitulos } => {
                    self.hecho_de_epica(t, "aedas.epica_capitulo", aeda, plaza, faccion, tec, capitulo, capitulos, &r);
                }
                Avance::Cumplida { aeda, plaza, faccion, tec, capitulos, primera } => {
                    if primera {
                        self.citas_del_descubrimiento(tec, t);
                    }
                    self.epicas_sobrantes(t, faccion, tec);
                    self.mirar_aparicion(faccion);
                    self.hecho_de_epica(t, "aedas.epica_tecnologia", aeda, plaza, faccion, tec, capitulos, capitulos, &r);
                    self.tr.emitir(&self.estado, EventoNucleo { publico: true, ..EventoNucleo::nuevo("aedas.epica_cumplida", t, vec![("aedaResidente", i64::from(aeda)), ("faccion", i64::from(faccion))]) });
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hecho_de_epica(&mut self, t: Instante, codigo: &'static str, aeda: u32, plaza: u32, faccion: u32, x: TecId, capitulo: u8, capitulos: u8, r: &tecnologia::Reglas) {
        let plaza = u64::from(plaza);
        let datos = vec![("aedaResidente", i64::from(aeda)), ("faccion", i64::from(faccion)), ("capitulo", i64::from(capitulo)), ("capitulos", i64::from(capitulos))];
        let valores = vec![("tecnologia", Dato::Texto(r.def(x).id.clone()))];
        let punto = self.estado.asentamientos.get(&plaza).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto, valores, ..EventoNucleo::nuevo(codigo, t, datos) });
        self.tr.tocar(Clase::Faccion, u64::from(faccion));
        self.tocar_residente(aeda);
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::construccion::factores_extra;
    use asentamiento::datos::UNO;

    #[test]
    fn la_felicidad_es_el_producto_de_la_ocupacion_y_los_residentes_y_la_nobleza_solo_los_residentes() {
        let r = tecnologia::Reglas::default();
        let (bf, bn) = (r.aedas.bono_felicidad, r.aedas.bono_nobleza);
        assert_eq!(factores_extra(&r, None, 0), (UNO, UNO));
        assert_eq!(factores_extra(&r, None, 2), (UNO + 2 * bf, UNO + 2 * bn));
        assert_eq!(factores_extra(&r, Some(UNO / 2), 0), (UNO / 2, UNO), "sin residentes, la ocupación de siempre");
        assert_eq!(factores_extra(&r, Some(UNO / 2), 4), ((UNO + 4 * bf) / 2, UNO + 4 * bn), "con los dos, el producto");
    }
}

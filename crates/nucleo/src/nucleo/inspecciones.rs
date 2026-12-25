use super::*;
use militar::inspeccion::{self, Avistada, Contenido, ErrorInspeccion, HeroeVisto, Informe, Objetivo, RecintoAvistado};
use militar::presencia::Ubicacion;

impl Nucleo {
    pub(super) fn defensa_vista(&self, x: u64) -> Contenido {
        let a = &self.estado.asentamientos[&x];
        let dentro = self.heroes().filter(|h| h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(x as u32)).map(|h| h.heroe.id).collect();
        let guarnicion = self.escuadras_de_guarnicion(x).into_iter().filter(|s| s.con_soldados());
        let guarnicion = guarnicion.map(|s| Avistada { tropa: s.tropa, cantidad: s.cantidad, nivel: s.nivel, heroe: s.heroe }).collect();
        let recintos = a.economia.recintos.iter().filter(|r| r.levantadas() > 0).map(|r| RecintoAvistado { nivel: r.nivel, celdas: r.celdas.clone(), avance: r.levantadas() as u32 }).collect();
        Contenido::Plaza { faccion: a.faccion, heroes: dentro, guarnicion, recintos, decisiones: a.economia.decisiones.values().cloned().collect() }
    }

    pub(super) fn sabe_como_va(&self, id: u64, x: u64) -> bool {
        let Some(e) = self.estado.ejercitos.get(&id) else { return false };
        Self::participantes_de(e).into_iter().any(|h| self.informes_de_inspeccion(h).iter().any(|i| i.objetivo == Objetivo::Ejercito(x)))
    }

    pub fn informes_de_inspeccion(&self, heroe: u64) -> Vec<&Informe> {
        self.heroe(heroe).into_iter().flat_map(|h| h.informes.iter()).filter(|i| i.vigente(self.estado.ahora)).collect()
    }

    pub(super) fn inspeccionar(&mut self, t: Instante, p: &Peticion, heroe: u64, objetivo: Objetivo) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let (id, e) = self.columna_a_bordo(heroe)?;
        if e.en_batalla {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está apartada por una batalla".into()));
        }
        let (aqui, faccion) = (e.posicion_en(t), e.columna.faccion);
        let a_cubierto = || rechazo(rechazos::INSPECCION_A_CUBIERTO, "no está en el mapa: no se la puede mirar".into());
        let alcance = self.alcance_de_vista(id).unwrap_or(0);
        let visto = |p: Punto| militar::persecucion::a_la_vista(aqui.dist(p), alcance);
        let fuera = || rechazo(rechazos::INSPECCION_FUERA_DE_VISTA, "no lo ves desde tu columna".into());

        let (donde, propio, contenido, aviso) = match objetivo {
            Objetivo::Ejercito(x) => {
                let o = self.estado.ejercitos.get(&x).filter(|o| visto(o.posicion_en(t))).ok_or_else(fuera)?;
                if !self.columna_en_el_mapa(o) {
                    return Err(a_cubierto());
                }
                let escuadras = self.escuadras_de_columna(x).into_iter().filter(|s| s.con_soldados()).map(|s| Avistada { tropa: s.tropa, cantidad: s.cantidad, nivel: s.nivel, heroe: s.heroe }).collect();
                let visto = |h: u64| self.heroe(h).map_or(HeroeVisto { heroe: h, nivel: 0, herido_hasta: None, mercenario: None }, |x| HeroeVisto { heroe: h, nivel: x.heroe.nivel, herido_hasta: x.heroe.herido_hasta, mercenario: Some(crate::proyeccion::mercenarios::visto_de(&self.estado, h)) });
                let heroes = Self::participantes_de(o).into_iter().map(visto).collect();
                (o.posicion_en(t), x == id, Contenido::Columna { faccion: o.columna.faccion, heroes, escuadras }, ("columna.observada", Some(x), vec![]))
            }
            Objetivo::Caravana(x) if self.estado.fundacion.caravanas.contains_key(&x) => {
                use crate::estado_fundacion::{Origen, Situacion};
                let k = &self.estado.fundacion.caravanas[&x];
                let pos = match k.situacion {
                    Situacion::Adjunta(c) => self.estado.ejercitos.get(&c).map_or(k.posicion_en(t), |o| o.posicion_en(t)),
                    _ => k.posicion_en(t),
                };
                if !visto(pos) {
                    return Err(fuera());
                }
                let donde = match k.situacion {
                    Situacion::Retornando(_) => k.posicion_en(t),
                    Situacion::Adjunta(c) => match self.estado.ejercitos.get(&c) {
                        Some(o) if self.columna_en_el_mapa(o) => o.posicion_en(t),
                        _ => return Err(a_cubierto()),
                    },
                    Situacion::Disponible => return Err(a_cubierto()),
                };
                let mut recursos: Vec<asentamiento::Recurso> = k.contenido.iter().filter(|(_, &n)| n > 0).map(|(&r, _)| r).collect();
                recursos.sort_by_key(|r| r.nombre());
                let plazas = match k.origen {
                    Origen::Plaza(a) if self.estado.asentamientos.contains_key(&a) => vec![a],
                    _ => vec![],
                };
                (donde, false, Contenido::Caravana { escoltada: matches!(k.situacion, Situacion::Adjunta(_)), recursos }, ("caravana.observada", None, plazas))
            }
            Objetivo::Caravana(x) => {
                let k = self.estado.comercio.caravana(x).ok_or_else(fuera)?;
                if !visto(self.posicion_de_caravana(x, t).unwrap_or(k.posicion)) {
                    return Err(fuera());
                }
                if !matches!(k.estado, EstadoCaravana::EnTransito | EstadoCaravana::Retornando | EstadoCaravana::Adjunta) {
                    return Err(a_cubierto());
                }
                let mut recursos: Vec<asentamiento::Recurso> = k.contenido.iter().filter(|(_, &n)| n > 0).map(|(&r, _)| r).collect();
                recursos.sort_by_key(|r| r.nombre());
                let donde = self.posicion_de_caravana(x, t).unwrap_or(k.posicion);
                (donde, false, Contenido::Caravana { escoltada: k.estado == EstadoCaravana::Adjunta || !k.escolta.is_empty() || !k.escolta_mercenarios.is_empty(), recursos }, ("caravana.observada", None, vec![k.origen as u64]))
            }
            Objetivo::Asentamiento(x) => {
                if !self.estado.asentamientos.get(&x).is_some_and(|a| visto(a.posicion)) {
                    return Err(fuera());
                }
                let a = self.plaza_o_rechazo(x)?;
                (a.posicion, faccion == Some(a.faccion), self.defensa_vista(x), ("asentamiento.observado", None, vec![x]))
            }
        };
        let mr = self.estado.reglas.economia.militar.clone();
        inspeccion::validar(&mr, objetivo, propio, aqui.dist(donde)).map_err(|er| {
            let (c, m) = match er {
                ErrorInspeccion::LaTuya => (rechazos::INSPECCION_LA_TUYA, "esa columna es la tuya"),
                ErrorInspeccion::PlazaPropia => (rechazos::INSPECCION_PLAZA_PROPIA, "esa plaza es de tu Facción"),
                ErrorInspeccion::Lejos => (rechazos::INSPECCION_LEJOS, "hay que acercarse más para inspeccionar"),
            };
            rechazo(c, m.into())
        })?;

        let informes = &mut self.heroe_mut(heroe).informes;
        inspeccion::anotar(&mr, informes, objetivo, t, donde, contenido);
        if let Objetivo::Ejercito(x) = objetivo {
            if faccion.is_none() || self.estado.ejercitos.get(&x).and_then(|o| o.columna.faccion) != faccion {
                self.avance(t, crate::misiones::Dueno::Heroe(heroe), "gente", 1);
            }
        }
        let (codigo, columna, plazas) = aviso;
        let datos = vec![("observador", heroe as i64)];
        match columna {
            Some(x) => self.evento_de_columna(codigo, t, x, vec![], datos),
            None => self.emitir_propio(t, codigo, plazas, datos),
        }
        Ok(vec![])
    }
}

//! Inspeccionar (Movimiento_Ejercitos §12, Doc 5.12.3, fase 4C): mirar de cerca, a ≤ `radioInspeccion`, una columna ajena, una caravana o la defensa de
//! una plaza de otra Facción. Las condiciones y la forma del informe son de `militar::inspeccion`; aquí se mira el estado, se guarda el informe en el héroe
//! y se avisa al observado: obtener información cuesta ser visto.
//!
//! Lo que se ve es lo que la niebla niega de lejos y nada más: de una columna, sus héroes (su nivel y su herida) y cada escuadra con soldados (tropa, cuántos, su nivel, de quién); de una
//! caravana, si va escoltada y **qué** recursos lleva (nunca cuántos); de una plaza, la guarnición de sus residentes, los héroes que hay dentro y sus recintos de muralla con
//! cuántas celdas hay levantadas (nunca su almacén). El informe dura `INSPECCION.informeMinutos` y se lee con [`Nucleo::informes_de_inspeccion`].

use super::*;
use militar::inspeccion::{self, Avistada, Contenido, ErrorInspeccion, HeroeVisto, Informe, Objetivo, RecintoAvistado};
use militar::presencia::Ubicacion;

impl Nucleo {
    /// La defensa de una plaza tal como se ve de cerca (o la cuenta un Informe de la taberna): la guarnición de sus residentes, los héroes que hay dentro y los recintos con alguna celda levantada
    /// (todo su anillo y cuántas hay en pie: el que solo está trazado no defiende). Nunca su almacén.
    pub(super) fn defensa_vista(&self, x: u64) -> Contenido {
        let a = &self.estado.asentamientos[&x];
        let dentro = self.heroes().filter(|h| h.heroe.presencia.ubicacion == Ubicacion::Asentamiento(x as u32)).map(|h| h.heroe.id).collect();
        let guarnicion = self.escuadras_de_guarnicion(x).into_iter().filter(|s| s.con_soldados());
        let guarnicion = guarnicion.map(|s| Avistada { tropa: s.tropa, cantidad: s.cantidad, nivel: s.nivel, heroe: s.heroe }).collect();
        let recintos = a.economia.recintos.iter().filter(|r| r.levantadas() > 0).map(|r| RecintoAvistado { nivel: r.nivel, celdas: r.celdas.clone(), avance: r.levantadas() as u32 }).collect();
        Contenido::Plaza { faccion: a.faccion, heroes: dentro, guarnicion, recintos }
    }

    /// ¿Tiene alguno de los héroes de la columna `id` un informe vigente de la columna `x`? Sin él, un rechazo no dice que la otra solo lleva heridos: la herida de un héroe de otra Facción
    /// solo se sabe inspeccionando (decisión del autor del 2026-12-14).
    pub(super) fn sabe_como_va(&self, id: u64, x: u64) -> bool {
        let Some(e) = self.estado.ejercitos.get(&id) else { return false };
        Self::participantes_de(e).into_iter().any(|h| self.informes_de_inspeccion(h).iter().any(|i| i.objetivo == Objetivo::Ejercito(x)))
    }

    /// Los informes de inspección vigentes de un héroe, en el orden en que los hizo.
    pub fn informes_de_inspeccion(&self, heroe: u64) -> Vec<&Informe> {
        self.heroe(heroe).into_iter().flat_map(|h| h.informes.iter()).filter(|i| i.vigente(self.estado.ahora)).collect()
    }

    /// `inspeccionar`. La puede dar quien manda en el héroe, que tiene que ir a bordo de una columna que no esté en batalla. Todo se comprueba antes de
    /// guardar el informe.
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
        // Lo que no se ve desde la columna, o no existe, da siempre «fuera de vista», antes que nada que dependa del objetivo (decisión del autor del 2026-11-29, hallazgo 47).
        let alcance = self.alcance_de_vista(id).unwrap_or(0);
        let visto = |p: Punto| militar::persecucion::a_la_vista(aqui.dist(p), alcance);
        let fuera = || rechazo(rechazos::INSPECCION_FUERA_DE_VISTA, "no lo ves desde tu columna".into());

        // Qué se mira: dónde está, si es de los suyos, lo que se ve y a quién se avisa.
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
            // La Caravana de Fundación se mira como una caravana más (paridad P3): la que vuelve sola o la que va en una columna en el mapa; parada en su origen, a cubierto.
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
                // Por su nombre, como el TypeScript (`Object.keys(contenido).sort()`; paridad P3).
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
        // El aviso es para el observado: la columna, o la plaza (la de origen, si es una caravana).
        let (codigo, columna, plazas) = aviso;
        let datos = vec![("observador", heroe as i64)];
        match columna {
            Some(x) => self.evento_de_columna(codigo, t, x, vec![], datos),
            None => self.emitir_propio(t, codigo, plazas, datos),
        }
        Ok(vec![])
    }
}

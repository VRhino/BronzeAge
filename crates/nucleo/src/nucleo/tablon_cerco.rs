use super::*;
use crate::estado::{Dato, DIA};
use crate::estado_cercos::Cerco;
use crate::estado_encargos::{FilaDeCerco, ObjetivoEncargo, ABASTECER, ASALTO, CORTAR, ESCOLTAR, MATERIALES, SALIDA, TAREAS_DE_CERCO};
use crate::memoria::Sitio;
use asentamiento::Recurso;
use crate::comando::ObjetivoAtaque;
use crate::nucleo::mercado::id32;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use std::collections::BTreeMap;
use ::mercenarios::Objetivo;

pub(super) struct Llegada {
    lider: u64,
    heroes: Vec<u64>,
    caravanas: Vec<u64>,
    carga: BTreeMap<Recurso, Mil>,
}

pub(super) struct Presa {
    cerco: u64,
    rivales: Vec<(u8, u64)>,
    objetivos: Vec<Objetivo>,
}

impl Nucleo {
    fn ayuda_en(&self, cerco: u64, defensor: bool, heroe: u64) -> bool {
        !self.es_marcado(heroe) && self.cerco(cerco).is_some_and(|c| if defensor { self.heroe(heroe).and_then(|h| h.faccion) == Some(c.defensor) } else { self.cerco_admite(c, heroe) })
    }

    fn fila_de_cerco(&mut self, cerco: u64, defensor: bool, heroe: u64) -> &mut FilaDeCerco {
        self.tr.tocar(Clase::Cerco, cerco);
        self.estado.encargos.cercos.entry((cerco, defensor, heroe)).or_default()
    }

    pub(crate) fn clasificacion_de_cerco(&self, cerco: u64, defensor: bool) -> Vec<(u64, FilaDeCerco)> {
        let filas = self.estado.encargos.cercos.range((cerco, defensor, 0)..=(cerco, defensor, u64::MAX));
        let mut v: Vec<(u64, FilaDeCerco)> = filas.map(|(&(_, _, h), f)| (h, f.clone())).collect();
        v.sort_by_key(|(h, f)| (std::cmp::Reverse(f.puntos), *h));
        v
    }

    fn apuntar_puntos(&mut self, t: Instante, cerco: u64, defensor: bool, heroe: u64, tarea: usize, veces: u32) {
        if veces == 0 {
            return;
        }
        let Some(c) = self.cerco(cerco) else { return };
        let (plaza, faccion) = (c.plaza, if defensor { c.defensor } else { c.atacante });
        let puntos = self.estado.reglas.economia.encargos.cerco.puntos[tarea] * u64::from(veces);
        let fila = self.fila_de_cerco(cerco, defensor, heroe);
        fila.puntos += puntos;
        if let Some(Residencia::Asentamiento(a)) = self.heroe(heroe).and_then(|h| h.heroe.residencia) {
            self.sumar_participacion(crate::participacion::Origen::Encargo, u64::from(a), &[heroe], puntos);
        }
        let datos = vec![("cerco", cerco as i64), ("plaza", plaza as i64), ("heroe", heroe as i64), ("puntos", puntos as i64)];
        let valores = vec![("tarea", Dato::Texto(TAREAS_DE_CERCO[tarea].into()))];
        self.tr.emitir(&self.estado, EventoNucleo { facciones: vec![faccion], heroes: vec![heroe], valores, ..EventoNucleo::nuevo("cerco.ayuda", t, datos) });
    }

    fn automatico(&mut self, t: Instante, cerco: u64, defensor: bool, heroe: u64, tarea: usize, veces: u32) {
        if veces > 0 {
            self.fila_de_cerco(cerco, defensor, heroe).veces[tarea] += veces;
            self.apuntar_puntos(t, cerco, defensor, heroe, tarea, veces);
        }
    }

    pub(super) fn puntos_de_encargo_de_cerco(&mut self, t: Instante, cerco: u64, heroe: u64, objetivo: ObjetivoEncargo) {
        let tarea = match objetivo {
            ObjetivoEncargo::Material { recurso: Recurso::Trigo, .. } => ABASTECER,
            ObjetivoEncargo::Material { .. } => MATERIALES,
            ObjetivoEncargo::Escolta { .. } => ESCOLTAR,
            ObjetivoEncargo::Ataque { .. } => CORTAR,
            ObjetivoEncargo::Salida => SALIDA,
            ObjetivoEncargo::Asalto => ASALTO,
            ObjetivoEncargo::Porte { .. } | ObjetivoEncargo::Limpieza { .. } | ObjetivoEncargo::Guarnicion { .. } => return,
        };
        self.apuntar_puntos(t, cerco, false, heroe, tarea, 1);
    }

    fn encargo_del_mando(&mut self, t: Instante, cerco: u64, heroe: u64, vale: impl Fn(ObjetivoEncargo) -> bool) {
        if let Some(&id) = self.en_curso(t, heroe, Some(cerco), |e| vale(e.objetivo)).first() {
            self.cumplir_encargo(t, id, heroe);
        }
    }

    fn entrega_al_cerco(&mut self, t: Instante, cerco: u64, defensor: bool, heroe: u64, recurso: Recurso, n: Mil) -> Mil {
        let i = usize::from(recurso != Recurso::Trigo);
        let unidad = self.estado.reglas.economia.encargos.cerco.unidad[i];
        if n <= 0 {
            return 0;
        }
        let fila = self.fila_de_cerco(cerco, defensor, heroe);
        let nuevo = (n + fila.resto[i].min(0)).max(0);
        let total = fila.resto[i] + n;
        fila.resto[i] = if total > 0 { total % unidad } else { total };
        let veces = u32::try_from(total.max(0) / unidad).unwrap_or(u32::MAX);
        self.automatico(t, cerco, defensor, heroe, if i == 0 { ABASTECER } else { MATERIALES }, veces);
        nuevo
    }

    fn pide_el_campamento(&self, c: &Cerco, recurso: Recurso) -> Mil {
        let r = &self.estado.reglas.economia.combate.cerco;
        let abre = self.brechas_abiertas(c.plaza).len() < r.brechas_abiertas;
        let brecha = if recurso == Recurso::Madera && abre { r.brecha_madera } else { 0 };
        let ampliar = r.almacen_ampliaciones.get(usize::from(c.ampliaciones)).and_then(|a| a.coste.iter().find(|(x, _)| *x == recurso)).map_or(0, |x| x.1);
        let arma = if recurso == Recurso::Madera { self.madera_de_la_mejor_arma(c) } else { 0 };
        brecha.max(ampliar).max(arma)
    }

    pub(crate) fn materiales_que_faltan_en_el_campamento(&self, c: &Cerco) -> BTreeMap<Recurso, Mil> {
        let falta = |r: Recurso| (r, self.pide_el_campamento(c, r) - c.almacen.get(&r).copied().unwrap_or(0));
        [Recurso::Madera, Recurso::Piedra].into_iter().map(falta).filter(|&(_, n)| n > 0).collect()
    }

    pub(crate) fn materiales_que_faltan_en_la_ciudad(&self, plaza: u64) -> BTreeMap<Recurso, Mil> {
        let Some(almacen) = self.estado.asentamientos.get(&plaza).map(|a| &a.economia.almacen) else { return BTreeMap::new() };
        let coste = self.coste_de_las_brechas(plaza).into_iter().filter(|(r, _)| matches!(r, Recurso::Madera | Recurso::Piedra));
        coste.map(|(r, n)| (r, n - almacen.cantidad(r))).filter(|&(_, n)| n > 0).collect()
    }

    pub(super) fn ayuda_de_deposito(&mut self, t: Instante, cerco: u64, heroe: u64, recurso: Recurso, metido: Mil, antes: Mil) {
        let plaza = self.cerco(cerco).expect("existe").plaza;
        let nuevo = self.saldar_lo_sacado(t, heroe, plaza, recurso, metido);
        if !self.ayuda_en(cerco, false, heroe) {
            return;
        }
        let c = self.cerco(cerco).expect("existe");
        let cuenta = match recurso {
            Recurso::Trigo => nuevo,
            Recurso::Madera | Recurso::Piedra => nuevo.min((self.pide_el_campamento(c, recurso) - antes).max(0)),
            _ => return,
        };
        let mut n = self.entrega_al_cerco(t, cerco, false, heroe, recurso, cuenta);
        let objetivo = ObjetivoEncargo::Material { recurso, sitio: Sitio::Plaza(plaza) };
        for id in self.en_curso(t, heroe, Some(cerco), |e| e.objetivo == objetivo) {
            let e = self.estado.encargos.encargos.get_mut(&id).expect("existe");
            let cantidad = e.cantidad;
            let a = e.aceptaciones.get_mut(&heroe).expect("aceptado");
            let cabe = n.min(cantidad - a.avance);
            if cabe <= 0 {
                continue;
            }
            n -= cabe;
            a.avance += cabe;
            if a.avance == cantidad {
                self.cumplir_encargo(t, id, heroe);
            }
        }
    }

    pub(super) fn comido_del_campamento(&mut self, cerco: u64, heroe: u64, tomado: Mil) {
        if tomado > 0 && self.ayuda_en(cerco, false, heroe) {
            self.fila_de_cerco(cerco, false, heroe).resto[0] -= tomado;
        }
    }

    pub(super) fn ayuda_en_la_ciudad(&mut self, t: Instante, plaza: u64, heroe: u64, recurso: Recurso, libre: Mil, movido: Mil) {
        let Some(cerco) = self.cercos_de(plaza).map(|c| c.id).find(|&c| self.ayuda_en(c, true, heroe)) else { return };
        let cuenta = match recurso {
            Recurso::Trigo => libre,
            Recurso::Madera | Recurso::Piedra => {
                let antes = self.estado.asentamientos[&plaza].economia.almacen.cantidad(recurso) - movido;
                libre.min((self.coste_de_las_brechas(plaza).get(&recurso).copied().unwrap_or(0) - antes).max(0))
            }
            _ => return,
        };
        self.entrega_al_cerco(t, cerco, true, heroe, recurso, cuenta);
    }

    pub(super) fn llegada_a_cerco(&self, cerco: u64, heroe: u64) -> Option<Llegada> {
        self.cerco(cerco)?;
        let (id, e) = self.columna_a_bordo(heroe).ok()?;
        Some(Llegada { lider: e.columna.lider, heroes: Self::participantes_de(e), caravanas: e.caravanas_adjuntas.to_vec(), carga: self.material_de_columna(id) })
    }

    pub(super) fn escolta_de_cerco(&mut self, t: Instante, cerco: u64, llegada: Llegada) {
        let Some(c) = self.cerco(cerco) else { return };
        let devuelto = |r: Recurso| {
            let de = llegada.heroes.iter().filter_map(|&h| self.estado.encargos.sacado.get(&(h, c.plaza, r)).filter(|f| f.1 > t));
            de.map(|f| f.0).sum::<Mil>()
        };
        let hace_falta: Mil = llegada
            .carga
            .iter()
            .map(|(&r, &n)| (r, (n - devuelto(r)).max(0)))
            .map(|(r, n)| match r {
                Recurso::Trigo => n.min(self.sitio_en_cerco(c, r)),
                Recurso::Madera | Recurso::Piedra => n.min(self.materiales_que_faltan_en_el_campamento(c).get(&r).copied().unwrap_or(0)),
                _ => 0,
            })
            .sum();
        if hace_falta < self.estado.reglas.economia.encargos.cerco.carga_de_escolta {
            return;
        }
        let hoy = t.div_euclid(DIA);
        for heroe in llegada.heroes.into_iter().filter(|&h| h != llegada.lider) {
            if !self.ayuda_en(cerco, false, heroe) {
                continue;
            }
            if self.estado.encargos.cercos.get(&(cerco, false, heroe)).is_none_or(|f| f.escoltado != Some(hoy)) {
                self.fila_de_cerco(cerco, false, heroe).escoltado = Some(hoy);
                self.automatico(t, cerco, false, heroe, ESCOLTAR, 1);
            }
            self.encargo_del_mando(t, cerco, heroe, |o| matches!(o, ObjetivoEncargo::Escolta { caravana } if llegada.caravanas.contains(&caravana)));
        }
    }

    fn rival_nuevo(&mut self, t: Instante, cerco: u64, heroe: u64, rivales: &[(u8, u64)]) -> bool {
        let hoy = t.div_euclid(DIA);
        let fila = self.fila_de_cerco(cerco, false, heroe);
        if fila.dia != hoy {
            fila.dia = hoy;
            fila.rivales.clear();
        }
        let nuevo = !rivales.iter().any(|r| fila.rivales.contains(r));
        fila.rivales.extend(rivales);
        nuevo
    }

    pub(super) fn presas_de_cerco(&self, t: Instante, atacados: &[Objetivo]) -> Vec<Presa> {
        let presa = |c: &Cerco| {
            let mut p = Presa { cerco: c.id, rivales: vec![], objetivos: vec![] };
            let rel = &self.estado.politica.relaciones;
            let defiende = |f| f == c.defensor || rel.estan_aliadas(f, c.defensor) || rel.en_guerra(f, c.atacante);
            for &o in atacados {
                let rival = match o {
                    Objetivo::Caravana(x) => self.estado.comercio.caravana(x).filter(|k| [Some(k.origen), k.destino].into_iter().flatten().any(|a| u64::from(a) == c.plaza)).map(|_| (0, x)),
                    Objetivo::Ejercito(x) => self.ejercito(x).filter(|e| e.columna.faccion.is_some_and(defiende) && self.en_zona(c.plaza, e.posicion_en(t))).map(|e| (1, e.columna.lider)),
                    _ => None,
                };
                if let Some(rival) = rival {
                    p.rivales.push(rival);
                    p.objetivos.push(o);
                }
            }
            (!p.rivales.is_empty()).then_some(p)
        };
        self.estado.cercos.cercos.values().filter_map(presa).collect()
    }

    pub(super) fn cortar_convoyes(&mut self, t: Instante, presas: &[Presa], ganadores: &[u64]) {
        for presa in presas {
            for &heroe in ganadores {
                if !self.ayuda_en(presa.cerco, false, heroe) {
                    continue;
                }
                if self.rival_nuevo(t, presa.cerco, heroe, &presa.rivales) {
                    self.automatico(t, presa.cerco, false, heroe, CORTAR, 1);
                }
                self.encargo_del_mando(t, presa.cerco, heroe, |o| match o {
                    ObjetivoEncargo::Ataque { objetivo: ObjetivoAtaque::Ejercito(x) } => presa.objetivos.contains(&Objetivo::Ejercito(x)),
                    ObjetivoEncargo::Ataque { objetivo: ObjetivoAtaque::Caravana(x) } => presa.objetivos.contains(&Objetivo::Caravana(x)),
                    _ => false,
                });
            }
        }
    }

    pub(super) fn ayuda_de_salida(&mut self, t: Instante, cerco: u64, gana_la_salida: bool, ganadores: &[u64], jefe_de_la_salida: u64) {
        for &heroe in ganadores {
            if !self.ayuda_en(cerco, gana_la_salida, heroe) {
                continue;
            }
            if gana_la_salida {
                self.automatico(t, cerco, true, heroe, SALIDA, 1);
            } else {
                if self.rival_nuevo(t, cerco, heroe, &[(1, jefe_de_la_salida)]) {
                    self.automatico(t, cerco, false, heroe, SALIDA, 1);
                }
                self.encargo_del_mando(t, cerco, heroe, |o| o == ObjetivoEncargo::Salida);
            }
        }
    }

    pub(super) fn ayuda_de_asalto(&mut self, t: Instante, cerco: u64) {
        let Some(c) = self.cerco(cerco) else { return };
        let Some(en) = c.cita.map(|x| x.en) else { return };
        let dentro = [(false, self.dentro_de(Ubicacion::Cerco(cerco))), (true, self.dentro_de(Ubicacion::Asentamiento(id32(c.plaza))))];
        for (defensor, heroes) in dentro {
            for heroe in heroes {
                if !self.ayuda_en(cerco, defensor, heroe) || self.estado.encargos.cercos.get(&(cerco, defensor, heroe)).is_some_and(|f| f.asalto == Some(en)) {
                    continue;
                }
                self.fila_de_cerco(cerco, defensor, heroe).asalto = Some(en);
                self.automatico(t, cerco, defensor, heroe, ASALTO, 1);
                if !defensor {
                    self.encargo_del_mando(t, cerco, heroe, |o| o == ObjetivoEncargo::Asalto);
                }
            }
        }
    }
}

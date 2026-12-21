use crate::asentamiento::{Asentamiento, Evento, Exterior};
use crate::catalogo::Tipo;
use crate::datos::{razon, Reglas, UNO};
use crate::edificio::{Edificio, Edificios, Estado, Fuente};
use crate::recurso::N;
use base::{Instante, Mil};

struct Candidato {
    tipo: Tipo,
    score: i64,
    fuente: Option<Fuente>,
}

impl Asentamiento {
    fn pendiente(&self, tipo: Tipo) -> bool {
        self.edificios.iter().any(|e| e.tipo == tipo && !e.activo())
    }

    fn puede_pagar(&self, r: &Reglas, x: &Exterior, tipo: Tipo, reserva: &[Mil; N]) -> bool {
        let def = r.catalogo.tipo(tipo);
        def.tecnologia.as_deref().map_or(true, |t| (x.tiene_tecnologia)(t)) && self.puede_iniciar(r, tipo, &def.costo, reserva)
    }

    fn tiene_insumo_de_arranque(&self, r: &Reglas, tipo: Tipo) -> bool {
        let Some(n1) = r.catalogo.tipo(tipo).nivel(1) else { return true };
        n1.recetas.is_empty() || n1.recetas.iter().any(|rc| rc.consume_por_unidad.iter().any(|&(i, _)| self.almacen.cantidad(i) > 0))
    }

    fn alcanzo_tope_transformacion(&self, r: &Reglas, tipo: Tipo, ya_comprometidos: usize) -> bool {
        r.construccion.necesidades.maximo_transformacion_por_nivel.get(&self.nivel_actual()).is_some_and(|&t| (self.edificios.en_cualquier_estado(tipo) + ya_comprometidos) as u32 >= t)
    }

    fn ocupacion_maxima(&self) -> i64 {
        crate::recurso::TODOS.iter().filter(|&&r| self.almacen.capacidad(r) > 0).map(|&r| razon(self.almacen.cantidad(r), self.almacen.capacidad(r))).max().unwrap_or(0)
    }

    pub(crate) fn evaluar_necesidades(&mut self, _t: Instante, x: &mut Exterior, reserva: &[Mil; N], ev: &mut Vec<Evento>) {
        let r = x.reglas;
        let c = &r.construccion;
        let n = &c.necesidades;
        let mut candidatos: Vec<Candidato> = vec![];
        let u = self.urbano(r);
        let (cap_p, cap_a, _) = self.capacidades(r);
        let (hab_p, hab_a) = (self.poblacion.pesants * 1000, self.poblacion.artesanos * 1000);

        if (self.edificios.activos(Tipo::Lenera) as u32) < c.extraccion_maxima_por_tipo && !self.pendiente(Tipo::Lenera) && self.puede_pagar(r, x, Tipo::Lenera, reserva) {
            if let Some(fuente) = self.proponer(x, Tipo::Lenera, &u, ev) {
                let urgencia = if self.edificios.activos(Tipo::Lenera) == 0 {
                    100
                } else if self.almacen.cantidad(crate::recurso::Recurso::Madera) < reserva[crate::recurso::Recurso::Madera.indice()] {
                    90
                } else {
                    30
                };
                candidatos.push(Candidato { tipo: Tipo::Lenera, score: c.bandas.supervivencia + urgencia, fuente });
            }
        }

        let ocup = |hab: Mil, cap: Mil| if cap <= 0 { UNO } else { razon(hab, cap) };
        let ocupacion_viviendas = ocup(hab_p, cap_p).max(ocup(hab_a, cap_a));
        if (cap_p == 0 || ocupacion_viviendas >= n.umbral_vivienda_ocupada)
            && !self.pendiente(Tipo::Vivienda)
            && (self.edificios.en_cualquier_estado(Tipo::Vivienda) as u32) < self.maximo_viviendas(r)
            && self.puede_pagar(r, x, Tipo::Vivienda, reserva)
        {
            if let Some(fuente) = self.proponer(x, Tipo::Vivienda, &u, ev) {
                candidatos.push(Candidato { tipo: Tipo::Vivienda, score: c.bandas.crecimiento + ocupacion_viviendas / 10_000, fuente });
            }
        }

        let trigo = crate::recurso::Recurso::Trigo;
        let ocupacion_trigo = if self.almacen.capacidad(trigo) > 0 { razon(self.almacen.cantidad(trigo), self.almacen.capacidad(trigo)) } else { 0 };
        if ocupacion_trigo >= n.umbral_almacen_ampliacion && self.edificios.en_cualquier_estado(Tipo::Granero) == 0 && self.puede_pagar(r, x, Tipo::Granero, reserva) {
            if let Some(fuente) = self.proponer(x, Tipo::Granero, &u, ev) {
                candidatos.push(Candidato { tipo: Tipo::Granero, score: c.bandas.crecimiento + ocupacion_trigo / 10_000, fuente });
            }
        }

        let ocupacion = self.ocupacion_maxima();
        let tope_almacenes = n.maximo_almacenes_por_nivel.get(&self.nivel_actual()).is_some_and(|&m| self.edificios.en_cualquier_estado(Tipo::Almacen) as u32 >= m);
        if ocupacion >= n.umbral_almacen_ampliacion && !self.pendiente(Tipo::Almacen) && !tope_almacenes && self.puede_pagar(r, x, Tipo::Almacen, reserva) {
            if let Some(fuente) = self.proponer(x, Tipo::Almacen, &u, ev) {
                candidatos.push(Candidato { tipo: Tipo::Almacen, score: c.bandas.crecimiento + ocupacion / 10_000, fuente });
            }
        }

        let base_fundicion = r.catalogo.tipo(Tipo::Fundicion).nivel_construccion;
        let tres = [Tipo::Curtiduria, Tipo::Armeria, Tipo::Fundicion];
        if self.nivel_actual() >= base_fundicion && !tres.iter().any(|&t| self.pendiente(t)) {
            for tipo in tres {
                if self.nivel_actual() < r.catalogo.tipo(tipo).nivel_construccion || self.alcanzo_tope_transformacion(r, tipo, 0) || !self.tiene_insumo_de_arranque(r, tipo) || !self.puede_pagar(r, x, tipo, reserva) {
                    continue;
                }
                if let Some(fuente) = self.proponer(x, tipo, &u, ev) {
                    candidatos.push(Candidato { tipo, score: c.bandas.transformacion, fuente });
                    break;
                }
            }
        }

        if self.nivel_actual() >= r.catalogo.tipo(Tipo::Carpinteria).nivel_construccion
            && !self.alcanzo_tope_transformacion(r, Tipo::Carpinteria, 0)
            && !self.pendiente(Tipo::Carpinteria)
            && self.puede_pagar(r, x, Tipo::Carpinteria, reserva)
        {
            if let Some(fuente) = self.proponer(x, Tipo::Carpinteria, &u, ev) {
                candidatos.push(Candidato { tipo: Tipo::Carpinteria, score: c.bandas.transformacion, fuente });
            }
        }

        candidatos.sort_by_key(|c| std::cmp::Reverse(c.score));
        let mut cupo = n.maximo_en_cola.saturating_sub(self.edificios.en_cola());
        let mut comprometidos: Vec<Tipo> = vec![];
        for cand in candidatos {
            if cupo == 0 {
                break;
            }
            let def = r.catalogo.tipo(cand.tipo);
            let en_este_commit = comprometidos.iter().filter(|&&t| t == cand.tipo).count();
            if matches!(cand.tipo, Tipo::Fundicion | Tipo::Curtiduria | Tipo::Armeria | Tipo::Carpinteria) && self.alcanzo_tope_transformacion(r, cand.tipo, en_este_commit) {
                continue;
            }
            if !self.puede_iniciar(r, cand.tipo, &def.costo, reserva) {
                continue;
            }
            let id = self.siguiente_edificio;
            self.siguiente_edificio += 1;
            let u = self.urbano(r);
            let Some(gratuitos) = x.sitios.tomar(id, cand.tipo, cand.fuente, &u, &mut self.siguiente_edificio) else {
                self.siguiente_edificio = id;
                continue;
            };
            self.almacen.pagar(&def.costo);
            self.alta_gratuitos(gratuitos, ev);
            let mut e = Edificio::nuevo(id, cand.tipo, Estado::EnCola);
            e.prioridad = cand.score;
            e.fuente = cand.fuente;
            e.receta = self.receta_de_partida(r, cand.tipo);
            self.edificios.push(e);
            ev.push(Evento::NecesidadDetectada { id, tipo: cand.tipo, prioridad: cand.score });
            comprometidos.push(cand.tipo);
            cupo -= 1;
        }
    }
}

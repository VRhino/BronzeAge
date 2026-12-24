use crate::asentamiento::{Ascenso, Asentamiento, Evento, Exterior};
use crate::catalogo::Tipo;
use crate::datos::{por, Reglas};
use crate::mantenimiento;
use crate::nivel::Falta;
use crate::produccion;
use crate::recintos;
use crate::recurso::{Costo, Recurso};
use base::{Instante, Mil, MS_POR_MINUTO};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bloqueo {
    NivelMaximo,
    AscensoEnCurso,
    FaltaPoblacion,
    FaltanEdificios,
    FaltaPueblo,
    SinCesta,
    SinCupoDeFaccion,
    RecursosInsuficientes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Insolvencia {
    pub recurso: Recurso,
    pub llega: Mil,
    pub pide: Mil,
}

impl Asentamiento {
    fn ingreso_bruto(&self, t: Instante, r: &Reglas, x: &Exterior, recurso: Recurso) -> Mil {
        let (p, a, _) = self.poblacion.enteros();
        let mano = produccion::mano_de_obra(&r.catalogo, &self.edificios, p, a, self.trabajadores_de_pueblos(r));
        let mut total = self.acarreo_por_minuto(t, recurso);
        for e in self.edificios.iter().filter(|e| e.activo()) {
            let def = r.catalogo.tipo(e.tipo);
            match (e.tipo, def.produccion) {
                (Tipo::Granja, _) if recurso == Recurso::Trigo => {
                    let base = def.nivel(e.nivel_interno).map_or(0, |n| n.produccion_base_trigo);
                    total += por(por(por(base, x.fertilidad), mano.pesants), self.factor(r, "factorProduccionTrigo"));
                }
                (t, Some((rec, base))) if t.usa_pesants() && t != Tipo::Granja && rec == recurso => {
                    total += por(por(base, mano.pesants), (x.factor_tecnologia)(rec));
                }
                _ => {}
            }
        }
        if recurso == Recurso::Oro {
            let entorno = self.entorno_poblacion(r, x);
            total += self.poblacion.recaudacion_por_minuto(&r.poblacion, &entorno);
        }
        total
    }

    fn mantenimiento_en(&self, r: &Reglas, x: &Exterior, objetivo: u32) -> Costo {
        mantenimiento::coste(&r.mantenimiento, &self.edificios, self.elementos_de_mapa_activos(), objetivo, x.distancia_capital, &recintos::upkeep(&r.muralla, &self.recintos))
    }

    pub fn bloqueos_de_ascenso(&self, r: &Reglas, sin_cupo_de_faccion: bool) -> Vec<Bloqueo> {
        let objetivo = self.nivel + 1;
        let mut b = vec![];
        if self.nivel >= r.nivel.nivel_maximo {
            b.push(Bloqueo::NivelMaximo);
        }
        if self.ascenso.is_some() {
            b.push(Bloqueo::AscensoEnCurso);
        }
        for f in r.nivel.gates(objetivo, &self.edificios, self.poblacion.enteros(), recintos::nivel_del_mejor_completo(&self.recintos), self.pueblos_activos() as u32).unwrap_or_default() {
            b.push(match f {
                Falta::Poblacion => Bloqueo::FaltaPoblacion,
                Falta::Edificios => Bloqueo::FaltanEdificios,
                Falta::Pueblo => Bloqueo::FaltaPueblo,
            });
        }
        if !r.orden.cesta_entera(objetivo, &self.poblacion) {
            b.push(Bloqueo::SinCesta);
        }
        if sin_cupo_de_faccion {
            b.push(Bloqueo::SinCupoDeFaccion);
        }
        if let Some(a) = r.nivel.ascenso.get(&objetivo) {
            if !self.almacen.tiene(&a.costo) {
                b.push(Bloqueo::RecursosInsuficientes);
            }
        }
        b
    }

    pub fn insolvencia_de_ascenso(&self, t: Instante, r: &Reglas, x: &Exterior) -> Vec<Insolvencia> {
        let objetivo = self.nivel + 1;
        if self.nivel >= r.nivel.nivel_maximo {
            return vec![];
        }
        self.mantenimiento_en(r, x, objetivo)
            .iter()
            .map(|&(recurso, pide)| Insolvencia { recurso, llega: self.ingreso_bruto(t, r, x, recurso), pide })
            .filter(|f| f.llega < f.pide)
            .collect()
    }

    pub fn solicitar_ascenso(&mut self, t: Instante, r: &Reglas, sin_cupo_de_faccion: bool, ev: &mut Vec<Evento>) -> Result<(), Vec<Bloqueo>> {
        let bloqueos = self.bloqueos_de_ascenso(r, sin_cupo_de_faccion);
        if !bloqueos.is_empty() {
            return Err(bloqueos);
        }
        let objetivo = self.nivel + 1;
        let a = &r.nivel.ascenso[&objetivo];
        self.almacen.pagar(&a.costo);
        let completa_en = t + self.minutos_de_obra(r, a.obra_minutos) * MS_POR_MINUTO;
        self.ascenso = Some(Ascenso { nivel_objetivo: objetivo, iniciado_en: t, completa_en });
        ev.push(Evento::AscensoIniciado { objetivo, completa_en });
        Ok(())
    }

    pub fn bajar_nivel(&mut self, r: &Reglas, nivel: u32) -> bool {
        let nivel = nivel.max(1);
        if nivel >= self.nivel {
            return false;
        }
        self.nivel_record = self.nivel_record.max(self.nivel);
        self.nivel = nivel;
        self.decisiones.retain(|&n, _| n <= nivel);
        self.medidor.nivel_actual = self.medidor.nivel_actual.min(nivel);
        self.ascenso = None;
        self.parar_obras_sin_nivel(r, nivel);
        if let Some(tomada) = &mut self.tomada {
            tomada.nivel_reservado = tomada.nivel_reservado.min(nivel);
        }
        let (cupo, total) = (r.nivel.techo(nivel) / 1000, self.poblacion.total());
        if total > cupo {
            let tras = |n: i64| n * cupo / total;
            let p = &mut self.poblacion;
            (p.pesants, p.artesanos, p.nobleza) = (tras(p.pesants), tras(p.artesanos), tras(p.nobleza));
            p.restos = [0; 3];
        }
        true
    }

    pub(crate) fn terminar_ascenso(&mut self, t: Instante, ev: &mut Vec<Evento>) {
        let Some(a) = self.ascenso else { return };
        if t < a.completa_en {
            return;
        }
        if self.medidor.nivel_actual == self.nivel {
            self.medidor.nivel_actual = a.nivel_objetivo;
        }
        self.nivel = a.nivel_objetivo;
        self.ascenso = None;
        ev.push(Evento::NivelSubio { nivel: a.nivel_objetivo });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::asentamiento::Tomada;

    fn plaza(r: &Reglas) -> Asentamiento {
        let mut a = Asentamiento::fundar(r, 0, &[], 0);
        (a.nivel, a.medidor.nivel_actual) = (5, 5);
        a.ascenso = Some(Ascenso { nivel_objetivo: 5, iniciado_en: 0, completa_en: 10 });
        a.tomada = Some(Tomada { desde: 0, suelo_poblacion: 0, nivel_reservado: 5 });
        (a.poblacion.pesants, a.poblacion.artesanos, a.poblacion.nobleza) = (6_000, 3_000, 1_000);
        a
    }

    #[test]
    fn bajar_de_nivel_baja_los_dos_niveles_cancela_la_obra_y_echa_a_quien_no_cabe() {
        let r = Reglas::cargar();
        let mut a = plaza(&r);
        assert!(a.bajar_nivel(&r, 3));
        assert_eq!((a.nivel, a.nivel_actual(), a.ascenso, a.tomada.map(|t| t.nivel_reservado)), (3, 3, None, Some(3)));
        assert_eq!(r.nivel.techo(3), 12_000_000);
        assert_eq!(a.poblacion.enteros(), (6_000, 3_000, 1_000), "caben en el techo del 3: nadie se va");
        assert!(a.bajar_nivel(&r, 2));
        assert_eq!(a.poblacion.enteros(), (1_800, 900, 300), "techo 3000: se van en proporción");
    }

    #[test]
    fn bajar_al_mismo_nivel_o_a_uno_mayor_no_hace_nada_y_el_operativo_ya_mas_bajo_se_queda() {
        let r = Reglas::cargar();
        let mut a = plaza(&r);
        assert!(!a.bajar_nivel(&r, 5) && !a.bajar_nivel(&r, 6));
        assert!(a.ascenso.is_some());
        a.medidor.nivel_actual = 2;
        assert!(a.bajar_nivel(&r, 4));
        assert_eq!((a.nivel, a.nivel_actual()), (4, 2));
        assert!(a.bajar_nivel(&r, 0));
        assert_eq!((a.nivel, a.nivel_actual()), (1, 1), "el 1 es el suelo");
    }
}

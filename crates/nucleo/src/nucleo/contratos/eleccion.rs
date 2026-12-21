use super::*;
use crate::estado::Dato;
use crate::nucleo::heroes::rechazo_de_heroe;
use ::mercenarios::contrato::{gestiona, gestiona_ambito};
use ::mercenarios::progresion::orden_de_reparto;
use ::mercenarios::Eleccion;
use objetos::datos::{Atributos, Hueco};

impl Nucleo {
    pub(super) fn quien_decide(&self, c: &Contrato) -> Option<u64> {
        c.comandante().or_else(|| Some(c.firmado_por).filter(|&f| self.heroe(f).is_some() && gestiona(&self.puestos_de(f), c)))
    }

    pub(super) fn pieza_al_completar(&mut self, t: Instante, c: &Contrato) {
        let mercenario = c.mercenario;
        let candidatas = self.piezas_a_elegir(mercenario);
        let Some((hueco, pieza)) = candidatas.first().cloned() else { return };
        let Some(decide) = self.quien_decide(c) else { return self.poner_si_es_mejor(t, mercenario, hueco, pieza) };
        let vence = t + self.estado.reglas.economia.contratos.eleccion_pieza;
        let plaza = match c.ambito {
            Ambito::Plaza(plaza) if c.comandante().is_none() => Some(plaza),
            _ => None,
        };
        let piezas = candidatas.len() as i64;
        self.estado.contratos.elecciones.insert(mercenario, Eleccion { decide, plaza, candidatas, vence });
        self.citar_contrato(mercenario, SucesoContrato::VenceEleccion, vence);
        self.tr.tocar(Clase::Heroe, decide);
        let datos = vec![("mercenario", mercenario as i64), ("decide", decide as i64), ("piezas", piezas), ("vence", vence)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![decide], ..EventoNucleo::nuevo("mercenarios.eleccion_pieza", t, datos) });
    }

    pub(super) fn resolver_eleccion(&mut self, t: Instante, mercenario: u64, hueco: Option<Hueco>) {
        let Some(e) = self.estado.contratos.elecciones.remove(&mercenario) else { return };
        let elegida = e.candidatas.into_iter().find(|(h, _)| hueco.is_none_or(|x| x == *h)).expect("el hueco elegido es de una candidata");
        self.tr.tocar(Clase::Heroe, e.decide);
        let motivo = if hueco.is_some() { "elegida" } else { "automatica" };
        let valores = vec![("hueco", Dato::Texto(elegida.0.id().into())), ("motivo", Dato::Texto(motivo.into()))];
        let datos = vec![("mercenario", mercenario as i64), ("decide", e.decide as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![e.decide], valores, ..EventoNucleo::nuevo("mercenarios.pieza_elegida", t, datos) });
        self.poner_si_es_mejor(t, mercenario, elegida.0, elegida.1);
    }

    pub(super) fn vence_eleccion(&mut self, mercenario: u64, t: Instante) {
        if self.estado.contratos.elecciones.get(&mercenario).is_some_and(|e| e.vence == t) {
            self.resolver_eleccion(t, mercenario, None);
        }
    }

    pub(super) fn elegir_pieza_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, hueco: Hueco) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let e = self.estado.contratos.elecciones.get(&mercenario).filter(|e| e.decide == heroe);
        let e = e.ok_or_else(|| Respuesta::rechazo(MERCENARIO_SIN_ELECCION, "no hay ninguna pieza que elijas tú para ese mercenario", v))?;
        if e.plaza.is_some_and(|plaza| !gestiona_ambito(&self.puestos_de(heroe), Ambito::Plaza(plaza))) {
            return Err(Respuesta::rechazo(MERCENARIO_SIN_ELECCION, "ya no tienes cargo sobre la plaza de ese contrato", v));
        }
        if !e.candidatas.iter().any(|(h, _)| *h == hueco) {
            return Err(Respuesta::rechazo(MERCENARIO_PIEZA_INVALIDA, "ese hueco no es el de ninguna de las piezas que se ofrecen", v));
        }
        self.resolver_eleccion(t, mercenario, Some(hueco));
        Ok(vec![])
    }

    pub(super) fn repartir_puntos_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, reparto: Atributos) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let manda = self.estado.contratos.contratos.get(&mercenario).and_then(|c| self.quien_decide(c)) == Some(heroe);
        if !manda {
            return Err(Respuesta::rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente que mandes tú", self.estado.version));
        }
        let mr = self.estado.reglas.economia.militar.clone();
        self.heroe_mut(mercenario).heroe.repartir_atributos(&mr, reparto).map_err(|e| {
            let (c, m) = rechazo_de_heroe(e);
            Respuesta::rechazo(c, m, self.estado.version)
        })?;
        let c = &self.estado.contratos.contratos[&mercenario];
        let (ambito, contratante, cedido_a) = (c.ambito, c.contratante, c.cedido_a);
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tocar_contratante(ambito, contratante, cedido_a);
        let datos = vec![("mercenario", mercenario as i64), ("fuerza", reparto.fuerza), ("destreza", reparto.destreza), ("armadura", reparto.armadura), ("vitalidad", reparto.vitalidad)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![heroe], ..EventoNucleo::nuevo("mercenarios.puntos_repartidos", t, datos) });
        Ok(vec![])
    }

    pub(super) fn repartir_puntos_solo(&mut self, mercenario: u64) {
        let Estado { militar, reglas, .. } = &mut self.estado;
        let (mr, d) = (&reglas.economia.militar, &reglas.economia.contratos);
        let h = &mut militar.heroes.get_mut(&mercenario).expect("existe").heroe;
        let pesos = *d.reparto_atributos.get(h.clase(mr)).expect("todas las clases del catálogo tienen reparto (lo vigila una prueba)");
        while h.puntos_de_atributo > 0 {
            let r = h.puntos_repartidos;
            let uno = |a: usize| Atributos { fuerza: i64::from(a == 0), destreza: i64::from(a == 1), armadura: i64::from(a == 2), vitalidad: i64::from(a == 3) };
            let orden = orden_de_reparto(pesos, [r.fuerza, r.destreza, r.armadura, r.vitalidad]);
            if !orden.into_iter().any(|a| h.repartir_atributos(mr, uno(a)).is_ok()) {
                break;
            }
        }
        self.tr.tocar(Clase::Heroe, mercenario);
    }

    pub(super) fn puntos_al_subir_de_nivel(&mut self, mercenario: u64) {
        if !self.es_marcado(mercenario) {
            return self.repartir_puntos_solo(mercenario);
        }
        let c = &self.estado.contratos.contratos[&mercenario];
        let (ambito, contratante, cedido_a) = (c.ambito, c.contratante, c.cedido_a);
        self.tocar_contratante(ambito, contratante, cedido_a);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_militar::HeroeNucleo;
    use crate::{Ajustes, Arranque, Reglas};
    use ::mercenarios::{Ficha, Objetivo, Trabajo};
    use contrato::v1::GrafoNavegacion;
    use militar::heroe::{Controlador, Heroe};
    use rutas::Rutas;
    use std::sync::Arc;

    const MERC: u64 = 7;

    fn nucleo_con_mercenario() -> Nucleo {
        let reglas = Reglas::default();
        let rutas = Arc::new(Rutas::desde_grafo(&GrafoNavegacion::default()));
        let mut n = Nucleo::nuevo(Arranque { reglas: reglas.clone(), ajustes: Ajustes::default(), semilla: 1, inicio: 0, rutas, mundo_hash: "h".into(), mundo: None });
        n.estado.militar.insertar(HeroeNucleo::nuevo(Heroe::nuevo(&reglas.economia.militar, MERC, Controlador::Bot, 0, 1, "dagas").expect("una clase del catálogo"), "", None));
        n.estado.contratos.fichas.insert(MERC, Ficha::nueva());
        n
    }

    #[test]
    fn sin_contrato_los_puntos_que_gana_al_subir_se_reparten_solos_y_con_contrato_esperan() {
        let mut n = nucleo_con_mercenario();
        n.experiencia_de_heroe(0, MERC, 3_000);
        let h = &n.heroe(MERC).unwrap().heroe;
        assert_eq!((h.nivel, h.puntos_de_atributo, h.puntos_repartidos.destreza), (2, 0, 1), "el de más peso (destreza) se lleva el primero");
        n.estado.contratos.contratos.insert(
            MERC,
            Contrato {
                mercenario: MERC,
                contratante: Contratante::Heroe(1),
                ambito: Ambito::Personal,
                trabajo: Trabajo::ServicioPersonal,
                objetivo: Objetivo::Heroe(1),
                plazo: Some(1),
                firmado_por: 1,
                puesto_firma: None,
                firmado_en: 0,
                vence: None,
                campamento_base: 0,
                orden: None,
                fin_aplazado: None,
                renombre: 0,
                cedido_a: None,
                devolucion_aplazada: false,
                retenido_hasta: None,
                juramentado: false,
            },
        );
        let falta = n.heroe(MERC).unwrap().heroe.falta_para_subir(&n.estado.reglas.economia.militar);
        n.experiencia_de_heroe(0, MERC, falta);
        let h = &n.heroe(MERC).unwrap().heroe;
        assert_eq!((h.nivel, h.puntos_de_atributo, h.puntos_repartidos.destreza), (3, 1, 1), "bajo contrato espera a quien manda");
        n.repartir_puntos_solo(MERC);
        let h = &n.heroe(MERC).unwrap().heroe;
        assert_eq!((h.puntos_de_atributo, h.puntos_repartidos.fuerza, h.puntos_repartidos.destreza), (0, 1, 1), "con destreza 1, 3/1 de fuerza gana a 4/2");
    }
}

use super::puerta::Desenlace;
use super::*;
use ::mercenarios::contrato::duracion;
use ::mercenarios::progresion::{extra_por_buena, quita_por_mala, renombre_de_ataque};
use ::mercenarios::{Contrato, Fin, Medalla};

fn leal_a_los(dias: u32) -> Instante {
    Instante::from(dias) * duracion(1)
}

impl Nucleo {
    fn ganar(&mut self, t: Instante, heroe: u64, n: u32) {
        let Some(c) = self.estado.contratos.contratos.get_mut(&heroe) else { return };
        if c.trabajo == Trabajo::Permanente {
            self.apuntar_renombre(t, heroe, n);
        } else {
            c.renombre += n;
            let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);
            self.tr.tocar(Clase::Heroe, heroe);
            self.tocar_contratante(ambito, contratante, cedido_a);
        }
    }

    fn guarda(&self, heroe: u64, objetivo: &Objetivo) -> bool {
        let su_plaza = self.estado.contratos.contratos.get(&heroe).and_then(Contrato::disponible_en).map(Objetivo::Plaza);
        self.ordenado(heroe, TipoOrden::Guardar, objetivo) || su_plaza == Some(*objetivo)
    }

    pub(super) fn renombre_de_batalla(&mut self, t: Instante, d: &Desenlace) {
        let defensa_ganada = self.estado.reglas.economia.contratos.renombre.defensa_ganada;
        if d.gana_atacante {
            let bandidos = d.atacados.iter().any(|o| matches!(o, Objetivo::Bandidos(_)));
            for &h in d.atacantes {
                if !self.es_marcado(h) {
                    continue;
                }
                if d.atacados.iter().any(|o| self.ordenado(h, TipoOrden::Atacar, o)) {
                    let n = renombre_de_ataque(&self.estado.reglas.economia.contratos, d.nivel_bandidos);
                    self.ganar(t, h, n);
                }
                if bandidos {
                    self.apuntar_medalla(t, h, Medalla::CazadorDeBandidos, 1);
                }
            }
        } else {
            for &h in d.defensores {
                if d.atacados.iter().any(|o| self.guarda(h, o)) {
                    self.ganar(t, h, defensa_ganada);
                    self.apuntar_medalla(t, h, Medalla::Muralla, 1);
                }
            }
        }
    }

    pub(super) fn ganar_por_escolta(&mut self, t: Instante, caravana: u64) -> Vec<u64> {
        if self.estado.comercio.caravana(caravana).is_none() {
            return Vec::new();
        }
        let cedidas = self.escolta_en_combate(caravana);
        let escolta = self.defensores_de_la_caravana(caravana, &cedidas);
        let llegada = self.estado.reglas.economia.contratos.renombre.escolta_llegada;
        let guardaban: Vec<u64> = escolta.into_iter().filter(|&h| self.ordenado(h, TipoOrden::Guardar, &Objetivo::Caravana(caravana))).collect();
        for &h in &guardaban {
            self.ganar(t, h, llegada);
            self.apuntar_medalla(t, h, Medalla::BuenCamino, 1);
        }
        guardaban
    }

    pub(super) fn apuntar_al_acabar(&mut self, t: Instante, c: &Contrato, fin: Fin) -> (u32, bool) {
        if c.trabajo == Trabajo::Permanente || fin == Fin::Despido {
            return (0, false);
        }
        self.apuntar_renombre(t, c.mercenario, c.renombre);
        let palabra = fin == Fin::Plazo;
        if palabra {
            self.apuntar_medalla(t, c.mercenario, Medalla::PalabraCumplida, 1);
        }
        (c.renombre, palabra)
    }

    pub(super) fn valorar_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, buena: bool) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let candidatos = [Some(Contratante::Heroe(heroe)), faccion.map(Contratante::Faccion)];
        let abierto = candidatos.into_iter().flatten().find_map(|k| Some((k, *self.estado.contratos.terminados.get(&(mercenario, k))?)).filter(|(_, x)| !x.valorado && t < x.valorable_hasta));
        let (contratante, terminado) = abierto.ok_or_else(|| rechazo(MERCENARIO_SIN_VALORACION, "no hay un contrato de ese mercenario contigo ni con tu Facción que valorar: no ha acabado, ya lo valoraron o se cerró el plazo"))?;
        let es_su_rey = matches!(contratante, Contratante::Faccion(f) if self.faccion(f).is_some_and(|x| x.rey == Some(heroe)));
        if terminado.firmado_por != heroe && !es_su_rey {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo valora quien firmó el contrato o el Rey de la Facción"));
        }

        let d = &self.estado.reglas.economia.contratos;
        let (extra, quita) = (extra_por_buena(d, terminado.renombre), quita_por_mala(d, terminado.renombre));
        self.estado.contratos.terminados.get_mut(&(mercenario, contratante)).expect("lo acabamos de leer").valorado = true;
        let renombre = if buena {
            self.ficha_mut(mercenario).historial.buenas += 1;
            self.apuntar_renombre(t, mercenario, extra);
            self.apuntar_medalla(t, mercenario, Medalla::BienValorado, 1);
            extra
        } else {
            let ficha = self.ficha_mut(mercenario);
            let antes = ficha.renombre;
            ficha.historial.malas += 1;
            ficha.restar_renombre(quita);
            if let Some(cuenta) = ficha.contadores.get_mut(&Medalla::PalabraCumplida).filter(|_| terminado.palabra) {
                *cuenta = cuenta.saturating_sub(1);
            }
            antes - ficha.renombre
        };
        let datos = vec![Self::contratante_en_hecho(contratante), ("mercenario", mercenario as i64), ("valorador", heroe as i64), ("buena", i64::from(buena)), ("renombre", i64::from(renombre))];
        let (heroes, facciones) = Self::oyen(mercenario, contratante);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, facciones, ..EventoNucleo::nuevo("mercenarios.valorado", t, datos) });
        Ok(vec![])
    }

    pub(super) fn citar_leal(&mut self, mercenario: u64, firmado_en: Instante) {
        for dias in self.estado.reglas.economia.contratos.umbrales(Medalla::Leal) {
            self.citar_contrato(mercenario, SucesoContrato::Leal, firmado_en + leal_a_los(dias));
        }
    }

    pub(super) fn cita_leal(&mut self, mercenario: u64, t: Instante) {
        let Some(c) = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.trabajo == Trabajo::Permanente) else { return };
        let firmado = t - c.firmado_en;
        let Some(dias) = self.estado.reglas.economia.contratos.umbrales(Medalla::Leal).into_iter().find(|&dias| leal_a_los(dias) == firmado) else { return };
        let cuenta = self.estado.contratos.fichas.get(&mercenario).and_then(|f| f.contadores.get(&Medalla::Leal)).copied().unwrap_or(0);
        if dias > cuenta {
            self.apuntar_medalla(t, mercenario, Medalla::Leal, dias - cuenta);
        }
    }
}

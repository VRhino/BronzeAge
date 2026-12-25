use super::*;
use crate::estado::Estado;
use objetos::datos::Hueco;
use objetos::mejora::{candidata, es_mejor, huecos_por_peor, peor_hueco};
use objetos::{Equipo, Pieza};

impl Nucleo {
    fn equipo_propio_de(&self, mercenario: u64) -> Equipo {
        let prestadas = self.estado.contratos.fijado.get(&mercenario).map(|f| &f.prestadas);
        let mut propio = self.heroe(mercenario).expect("el mercenario existe").heroe.equipo.clone();
        for (&hueco, apartada) in prestadas.into_iter().flatten() {
            match (hueco, apartada) {
                (Hueco::Arma, Some(arma)) => propio.arma = arma.clone(),
                _ => {
                    propio.restaurar(hueco, apartada.clone());
                }
            }
        }
        propio
    }

    fn forjar_candidata(&mut self, mercenario: u64, propio: &Equipo, hueco: Hueco) -> Option<Pieza> {
        let (nivel, era) = (self.heroe(mercenario).expect("el mercenario existe").heroe.nivel, self.orden_era());
        let Estado { reglas, rng, siguiente_id, .. } = &mut self.estado;
        let cat = &reglas.economia.militar.objetos;
        let tier = reglas.economia.contratos.tier_de_nivel(nivel).min(cat.forja.tier_maximo(era));
        let mut tirada = rng.clone();
        let pieza = candidata(cat, propio, hueco, tier, *siguiente_id, &mut tirada)?;
        *rng = tirada;
        if pieza.forjada.is_some() {
            *siguiente_id += 1;
        }
        Some(pieza)
    }

    pub(super) fn mejorar_equipo_propio(&mut self, t: Instante, mercenario: u64) {
        let propio = self.equipo_propio_de(mercenario);
        let hueco = peor_hueco(&self.estado.reglas.economia.militar.objetos, &propio);
        let Some(pieza) = self.forjar_candidata(mercenario, &propio, hueco) else { return };
        self.poner_si_es_mejor(t, mercenario, hueco, pieza);
    }

    pub(super) fn piezas_a_elegir(&mut self, mercenario: u64) -> Vec<(Hueco, Pieza)> {
        let propio = self.equipo_propio_de(mercenario);
        let cuantas = self.estado.reglas.economia.contratos.eleccion_piezas;
        let mut piezas = Vec::new();
        for hueco in huecos_por_peor(&self.estado.reglas.economia.militar.objetos, &propio) {
            if piezas.len() == cuantas {
                break;
            }
            let Some(pieza) = self.forjar_candidata(mercenario, &propio, hueco) else { continue };
            if es_mejor(&self.estado.reglas.economia.militar.objetos, &pieza, propio.pieza_en(hueco)) {
                piezas.push((hueco, pieza));
            }
        }
        piezas
    }

    pub(super) fn poner_si_es_mejor(&mut self, t: Instante, mercenario: u64, hueco: Hueco, pieza: Pieza) {
        let propio = self.equipo_propio_de(mercenario);
        if !es_mejor(&self.estado.reglas.economia.militar.objetos, &pieza, propio.pieza_en(hueco)) {
            return;
        }
        if self.estado.contratos.fijado.get(&mercenario).is_some_and(|f| f.prestadas.contains_key(&hueco)) {
            self.estado.contratos.fijado.get_mut(&mercenario).expect("tiene un préstamo").prestadas.insert(hueco, Some(pieza));
        } else {
            let equipo = &mut self.heroe_mut(mercenario).heroe.equipo;
            if hueco == Hueco::Arma {
                equipo.arma = pieza;
            } else {
                equipo.restaurar(hueco, Some(pieza));
            }
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tocar_tablon_de(mercenario);
        let oyen: Vec<u64> = [Some(mercenario), self.estado.contratos.contratos.get(&mercenario).and_then(Contrato::comandante)].into_iter().flatten().collect();
        oyen.iter().for_each(|&h| self.tr.tocar(Clase::Heroe, h));
        self.emitir_nombrando(t, "heroe.equipo_cambiado", vec![], oyen, vec![("heroe", mercenario as i64)]);
    }
}

#[cfg(test)]
mod pruebas;

//! El equipo propio por trabajo (Mercenarios_Por_Contrato §3.7): al subir de nivel y al completar un contrato, el mercenario recibe una pieza forjada para su peor hueco, sin plano ni crisoles.
//! Las reglas son del crate `objetos` (`mejora`); aquí está el mundo: su nivel y la Era dan el tier, lo prestado por su comandante no cuenta como suyo y se lo cuenta el hecho.

use super::*;
use objetos::datos::Hueco;
use objetos::mejora::{candidata, es_mejor, peor_hueco};

impl Nucleo {
    /// Da a `mercenario` una pieza de su peor hueco, de tier el menor entre el que abre su nivel y el que abre la Era, si es mejor que la que lleva ahí. El hueco que su comandante le tiene prestado se mide
    /// por la pieza propia que quedó apartada, y es esa la que se cambia. La pieza que sale se descarta (no hay mochila donde guardarla). Sin pieza que forjar (tier I) no hace nada.
    pub(super) fn mejorar_equipo_propio(&mut self, t: Instante, mercenario: u64) {
        let cat = &self.estado.reglas.economia.militar.objetos;
        let h = &self.heroe(mercenario).expect("el mercenario existe").heroe;
        let tier = self.estado.reglas.economia.contratos.tier_de_nivel(h.nivel).min(cat.forja.tier_maximo(self.orden_era()));
        let prestadas = self.estado.contratos.fijado.get(&mercenario).map(|f| &f.prestadas);
        // Lo suyo: lo que lleva puesto, con lo apartado en el hueco de cada préstamo.
        let mut propio = h.equipo.clone();
        for (&hueco, apartada) in prestadas.into_iter().flatten() {
            match (hueco, apartada) {
                (Hueco::Arma, Some(arma)) => propio.arma = arma.clone(),
                _ => {
                    propio.restaurar(hueco, apartada.clone());
                }
            }
        }
        let hueco = peor_hueco(cat, &propio);
        let (id, mut rng) = (self.estado.siguiente_id, self.estado.rng.clone());
        let Some(pieza) = candidata(cat, &propio, hueco, tier, id, &mut rng) else { return };
        let mejor = es_mejor(cat, &pieza, propio.pieza_en(hueco));
        let en_prestamo = prestadas.is_some_and(|p| p.contains_key(&hueco));
        self.estado.rng = rng;
        if pieza.forjada.is_some() {
            self.estado.siguiente_id += 1;
        }
        if !mejor {
            return;
        }
        if en_prestamo {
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
        let oyen: Vec<u64> = [Some(mercenario), self.estado.contratos.contratos.get(&mercenario).and_then(Contrato::comandante)].into_iter().flatten().collect();
        oyen.iter().for_each(|&h| self.tr.tocar(Clase::Heroe, h));
        self.emitir_nombrando(t, "heroe.equipo_cambiado", vec![], oyen, vec![("heroe", mercenario as i64)]);
    }
}

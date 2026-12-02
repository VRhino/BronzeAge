//! La XP de Mando del comandante (Mercenarios_Por_Contrato §8.4): la gana por las batallas y las escoltas en que participan él y algún mercenario de su Séquito, en los mismos momentos
//! en que esos hechos dan renombre al mercenario ([`Nucleo::tras_batalla`] y [`Nucleo::escolta_llega`]), y solo conectado. Siempre por `Contrato::comandante()`: el Séquito, sea quien sea
//! el que paga a cada mercenario, es el de su comandante.
//!
//! Dos hechos, que oye solo el comandante: `mercenarios.mando_xp` (lo ganado, el total y los mercenarios que estuvieron) y `mercenarios.mando_nivel` (el nivel nuevo y las plazas que abre).

use super::*;
use crate::estado::Dato;
use ::mercenarios::lealtad::Suma;
use ::mercenarios::mando::ClaseBatalla;
use std::collections::BTreeMap;

impl Nucleo {
    /// El comandante del Séquito en que va `mercenario`, si va en uno.
    fn comandante_de(&self, mercenario: u64) -> Option<u64> {
        self.estado.contratos.contratos.get(&mercenario).and_then(Contrato::comandante)
    }

    /// ¿Está conectado `heroe`? Con la salida del mundo ya pedida (la gracia de la caída) o fuera del mundo, no (Mercenarios_Por_Contrato §3.4).
    fn conectado(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| !h.heroe.presencia.fuera && h.heroe.presencia.desconecta_en.is_none())
    }

    /// Lo que da una batalla resuelta a los comandantes que estuvieron en ella con algún mercenario de su Séquito (§8.4), uno por bando. La clase de la batalla sale de lo atacado: una
    /// plaza es un asedio y unos bandidos, bandidos; en el acoso y la emboscada de los bandidos no hay héroes atacantes. Quien defendía con `guardar` lo atacado y no perdió suma además la defensa.
    pub(super) fn mando_de_batalla(&mut self, t: Instante, d: &Desenlace) {
        let datos = self.estado.reglas.economia.contratos.clone();
        // shortcut: unos atacantes sin héroes se toman por bandidos (el acoso y la emboscada no los traen), y un ataque de Facción sin ningún héroe participante no existe; si lo hubiera, `Desenlace` diría la clase.
        let clase = if d.atacados.iter().any(|o| matches!(o, Objetivo::Plaza(_))) {
            ClaseBatalla::Asedio
        } else if d.atacantes.is_empty() || d.atacados.iter().any(|o| matches!(o, Objetivo::Bandidos(_))) {
            ClaseBatalla::Bandidos
        } else {
            ClaseBatalla::Facciones
        };
        for (heroes, gana, defiende) in [(d.atacantes, d.gana_atacante, false), (d.defensores, !d.gana_atacante, true)] {
            // Cada comandante presente con los mercenarios de su Séquito que lo estaban, y si alguno guardaba lo atacado.
            let mut presentes: BTreeMap<u64, (Vec<u64>, bool)> = BTreeMap::new();
            for &m in heroes {
                let Some(comandante) = self.comandante_de(m).filter(|c| heroes.contains(c)) else { continue };
                let guardaba = defiende && gana && d.atacados.iter().any(|o| self.ordenado(m, TipoOrden::Guardar, o));
                let (mercenarios, guardan) = presentes.entry(comandante).or_default();
                mercenarios.push(m);
                *guardan |= guardaba;
            }
            for (comandante, (mercenarios, guardaba)) in presentes {
                let xp = datos.mando.xp_de_batalla(clase, gana) + if guardaba { datos.mando.xp.defensa } else { 0 };
                self.ganar_mando(t, comandante, xp, &mercenarios, gana);
            }
        }
    }

    /// Una caravana llega a su destino y `guardaban` la guardaban con su orden `guardar` yendo en su escolta cedida (§8.4): cada comandante de ellos gana la XP de la escolta una vez, esté o no con ella.
    pub(super) fn mando_de_escolta(&mut self, t: Instante, guardaban: &[u64]) {
        let xp = self.estado.reglas.economia.contratos.mando.xp.escolta;
        let mut por_comandante: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for &m in guardaban {
            if let Some(comandante) = self.comandante_de(m) {
                por_comandante.entry(comandante).or_default().push(m);
            }
        }
        for (comandante, mercenarios) in por_comandante {
            self.ganar_mando(t, comandante, xp, &mercenarios, false);
        }
    }

    /// Suma `xp` al Mando de `comandante`, si está conectado, y lo cuenta: lo ganado y, si cruza un nivel, el nivel nuevo con las plazas que abre. Cada pareja con un mercenario que la ganó
    /// suma además su lealtad (§8.5): el día de servicio y, si su bando ganó la batalla (`victoria`), la victoria conjunta.
    fn ganar_mando(&mut self, t: Instante, comandante: u64, xp: u32, mercenarios: &[u64], victoria: bool) {
        if !self.conectado(comandante) {
            return;
        }
        let mando = &self.estado.reglas.economia.contratos.mando;
        let antes = self.estado.contratos.mando.get(&comandante).copied().unwrap_or(0);
        let total = antes.saturating_add(xp);
        let (nivel_antes, nivel, plazas) = (mando.nivel(antes), mando.nivel(total), mando.plazas_de(mando.nivel(total)));
        self.estado.contratos.mando.insert(comandante, total);
        self.tr.tocar(Clase::Heroe, comandante);
        for &m in mercenarios {
            self.sumar_lealtad(t, comandante, m, Suma::DiaDeServicio);
            if victoria {
                self.sumar_lealtad(t, comandante, m, Suma::Victoria);
            }
        }
        let datos = vec![("comandante", comandante as i64), ("xp", i64::from(xp)), ("total", i64::from(total)), ("nivel", i64::from(nivel))];
        let nombres = Dato::Lista(mercenarios.iter().map(|&m| Dato::Numero(m as i64)).collect());
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![comandante], valores: vec![("mercenarios", nombres)], ..EventoNucleo::nuevo("mercenarios.mando_xp", t, datos) });
        if nivel > nivel_antes {
            let datos = vec![("comandante", comandante as i64), ("nivel", i64::from(nivel)), ("plazas", plazas as i64)];
            self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![comandante], ..EventoNucleo::nuevo("mercenarios.mando_nivel", t, datos) });
        }
    }
}

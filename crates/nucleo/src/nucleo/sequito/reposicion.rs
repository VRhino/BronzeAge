//! La reposición pagada del Séquito (Mercenarios_Por_Contrato §3.6): el comandante paga con sus monedas para dejar completas las escuadras propias de un mercenario de su Séquito, estando los dos
//! dentro de su residencia (su plaza o su campamento). Lo que se puede reponer ahora y a qué precio lo dice [`Nucleo::reponibles`]; la vista lo enseña y la orden ([`Nucleo::reponer_mercenario`])
//! lo cobra con la misma cuenta.

use super::*;
use crate::Dato;
use ::mercenarios::contrato::precio_reponer;
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

/// Una escuadra que el comandante puede reponer ahora: su id, su tropa, los soldados que le faltan y lo que cuesta, en monedas.
pub(super) struct Reponible {
    pub(super) escuadra: u64,
    pub(super) tropa: Tropa,
    pub(super) faltan: i64,
    pub(super) precio: i64,
}

impl Nucleo {
    /// `comandante` y `mercenario` están los dos dentro de la residencia del comandante (su plaza o su campamento).
    fn juntos_en_su_residencia(&self, comandante: u64, mercenario: u64) -> bool {
        let (Some(cmd), Some(m)) = (self.heroe(comandante).map(|h| &h.heroe), self.heroe(mercenario).map(|h| &h.heroe)) else { return false };
        let sitio = match cmd.residencia {
            Some(Residencia::Asentamiento(a)) => Ubicacion::Asentamiento(a),
            Some(Residencia::Campamento(c)) => Ubicacion::Mercenarios(c),
            None => return false,
        };
        cmd.presencia.ubicacion == sitio && m.presencia.ubicacion == sitio
    }

    /// Las escuadras de `mercenario` que `comandante` puede reponer ahora, en el orden de sus escuadras: el mercenario va en su Séquito y los dos están dentro de la residencia del comandante; la escuadra es
    /// propia, no está en una batalla, está con él allí (en su columna o, si reside donde está, en su campamento; no en una guarnición ni de escolta) y le faltan soldados. Vacío si no se puede reponer nada.
    pub(super) fn reponibles(&self, comandante: u64, mercenario: u64) -> Vec<Reponible> {
        let en_su_sequito = self.estado.contratos.contratos.get(&mercenario).is_some_and(|c| c.comandante() == Some(comandante));
        if !en_su_sequito || !self.juntos_en_su_residencia(comandante, mercenario) {
            return Vec::new();
        }
        let (cmd, m) = (&self.heroe(comandante).expect("están juntos").heroe, &self.heroe(mercenario).expect("están juntos").heroe);
        let columna = self.estado.ejercito_de_heroe(mercenario);
        let con_el = |c: Contenedor| match c {
            Contenedor::Ejercito(x) => Some(x) == columna,
            Contenedor::Campamento => m.residencia == cmd.residencia,
            _ => false,
        };
        let (mr, d) = (&self.estado.reglas.economia.militar, &self.estado.reglas.economia.contratos);
        m.escuadras
            .iter()
            .filter(|s| s.prestada.is_none() && s.reserva_batalla.is_none() && con_el(s.contenedor))
            .filter_map(|s| {
                let tropa = mr.tropas.tropa(s.tropa);
                let faltan = tropa.unidades - s.cantidad.max(0);
                (faltan > 0).then(|| Reponible { escuadra: s.id, tropa: s.tropa, faltan, precio: precio_reponer(d, tropa.escalon, faltan) })
            })
            .collect()
    }

    /// `reponer_mercenario` (§3.6): el comandante paga con sus monedas la reposición de las escuadras que [`Nucleo::reponibles`] dice (solo `escuadra` si viene) y quedan completas. Todo o nada: sin monedas
    /// para el total no se repone ninguna. Emite `sequito.repuesto { comandante, mercenario, monedas; escuadras: [[escuadra, soldados]...] }`, que oyen los dos.
    pub(super) fn reponer_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, escuadra: Option<u64>) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let v = self.estado.version;
        if !self.juntos_en_su_residencia(heroe, mercenario) {
            return Err(Respuesta::rechazo(SEQUITO_NO_ESTAN_JUNTOS, "reponer su tropa se paga estando los dos dentro de tu plaza o de tu campamento", v));
        }
        let mut a_reponer = self.reponibles(heroe, mercenario);
        a_reponer.retain(|r| escuadra.is_none_or(|e| e == r.escuadra));
        if a_reponer.is_empty() {
            return Err(Respuesta::rechazo(SEQUITO_NADA_QUE_REPONER, "no hay tropa que reponer", v));
        }
        let total: i64 = a_reponer.iter().map(|r| r.precio).sum();
        if self.heroe(heroe).expect("autorizado").heroe.monedas < total {
            return Err(Respuesta::rechazo(HEROE_SIN_MONEDAS, "no tienes monedas para reponer esa tropa", v));
        }
        self.heroe_mut(heroe).heroe.monedas -= total;
        let escuadras = a_reponer.iter().map(|r| {
            let (id, _, sumados) = self.sumar_soldados(t, mercenario, r.tropa, r.faltan);
            Dato::Lista(vec![Dato::Texto(ids::escuadra(id)), Dato::Numero(sumados)])
        });
        let escuadras = Dato::Lista(escuadras.collect());
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Heroe, mercenario);
        let datos = vec![("comandante", heroe as i64), ("mercenario", mercenario as i64), ("monedas", total)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, heroe], valores: vec![("escuadras", escuadras)], ..EventoNucleo::nuevo("sequito.repuesto", t, datos) });
        Ok(vec![])
    }
}

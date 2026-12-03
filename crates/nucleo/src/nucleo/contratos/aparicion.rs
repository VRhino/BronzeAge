//! Los mercenarios que crea y mueve el motor: sin cuenta, sin jugador detrás (diseño «mercenarios al motor», paso 4; Mercenarios_Por_Contrato §3.1). Nacen, esperan ofrecidos en su campamento y,
//! al acabar su contrato, vuelven a él. No piensan: los despiertan los avisos de la puerta (el arranque de la partida y un jugador humano que entra al mundo), el tablón (se contrata o se retira a
//! uno) y las citas de la cola (`SucesoContrato::Volver`); no hay bucle que los recorra.
//!
//! # Cuántos
//! Cada campamento tiene como mínimo `minimoPorCampamento` ofrecidos (los de BotsBrain cuentan igual): al arrancar la partida y siempre que uno deje el tablón nace otro hasta volver a él. Por cada
//! jugador humano que entra al mundo nacen además `porJugadorHumano` en su campamento. Con más de `maximoPorCampamento` se retira el menos apto de los del motor (`conducta::sobran`), que
//! desaparece del mundo con todo lo suyo.
//!
//! # Volver
//! Sin contrato, un mercenario del motor está en su campamento base (donde reside), ofrecido. Al acabar su contrato, si ya está dentro se ofrece al momento; si no, sale de donde esté (una plaza, un
//! pueblo, una avanzada, otro campamento, un ejército) y viaja en columna a la puerta de su campamento, donde entra y se ofrece. Si el viaje se frustra (sin ruta, en batalla, interceptado), reintenta
//! con una cita cada `reintentoVueltaMinutos`; la cita de la llegada comprueba además que llegó.

use super::*;
use crate::estado::{entidad_contrato, SucesoContrato};
use ::mercenarios::conducta::{faltan, nombre, sobran, Aptitud};
use ::mercenarios::Oferta;
use militar::heroe::{Controlador, Heroe};
use militar::presencia::Ubicacion;

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// ¿Es un mercenario del motor, sin cuenta?
    pub(super) fn es_del_motor(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(HeroeNucleo::del_motor)
    }

    /// Los ofrecidos del tablón de `campamento`, por id.
    fn ofrecidos_de(&self, campamento: u32) -> Vec<u64> {
        self.estado.contratos.ofertas.iter().filter(|(_, o)| o.campamento == campamento).map(|(&h, _)| h).collect()
    }

    // ───────────────────────────── Nacer ─────────────────────────────

    /// La partida nace: cada campamento del artefacto tiene sus ofrecidos.
    pub(super) fn sembrar_mercenarios(&mut self, t: Instante) {
        for (campamento, _) in self.puertas_de_campamentos().collect::<Vec<_>>() {
            self.reponer_ofrecidos(t, campamento);
        }
    }

    /// Un jugador humano entra al mundo por primera vez en `campamento`, donde nace: nacen en él los que dicen las reglas.
    pub(super) fn nacen_por_humano(&mut self, t: Instante, campamento: u32) {
        for _ in 0..self.estado.reglas.economia.contratos.aparicion.por_humano {
            self.nace_un_mercenario(t, campamento);
        }
    }

    /// Nacen los que falten en el tablón de `campamento` para llegar al mínimo.
    pub(super) fn reponer_ofrecidos(&mut self, t: Instante, campamento: u32) {
        let minimo = self.estado.reglas.economia.contratos.aparicion.minimo as usize;
        for _ in 0..faltan(self.ofrecidos_de(campamento).len(), minimo) {
            self.nace_un_mercenario(t, campamento);
        }
    }

    /// Nace un mercenario del motor en `campamento`: nivel 1, rango `a_sueldo`, sin cuenta ni Facción, residente en el campamento y ofrecido en su tablón desde el primer instante, con su ficha y su leva propia.
    /// Su nombre y su clase salen de la semilla del núcleo y su id: la misma partida da los mismos.
    fn nace_un_mercenario(&mut self, t: Instante, campamento: u32) {
        let mr = self.estado.reglas.economia.militar.clone();
        let (id, loadout) = (self.estado.siguiente_id, self.estado.siguiente_id + 1);
        self.estado.siguiente_id += 2;
        let clases: Vec<&String> = mr.objetos.clases.keys().collect();
        let clase = clases[(trazado::hash(self.semilla, "mercenario_clase", &[id as i64]) % clases.len() as u64) as usize];
        // shortcut: la clase se reparte al azar determinista entre todas, sin equilibrarlas por campamento; equilibrar pide contar las de cada tablón, y se hará si el reparto se nota.
        let heroe = Heroe::nuevo(&mr, id, Controlador::Bot, campamento, loadout, clase).expect("la clase sale del catálogo");
        self.estado.militar.insertar(HeroeNucleo::nuevo(heroe, "", None));
        let nombres = &self.estado.reglas.economia.contratos.aparicion.nombres;
        let llamado = nombre(nombres, trazado::hash(self.semilla, "mercenario_nombre", &[id as i64]), |x| self.estado.militar.nombre_en_uso(x));
        if let Some(d) = &self.nombres {
            d.poner(id, &llamado);
        }
        self.estado.militar.nombres.insert(id, llamado);
        self.tr.tocar(Clase::Heroe, id);
        self.tr.tocar(Clase::Campamento, u64::from(campamento));
        self.emitir_nombrando(t, "mercenarios.nacido", vec![], vec![id], vec![("heroe", id as i64), ("campamento", i64::from(campamento))]);
        self.ofrecer(t, id, campamento);
    }

    // ───────────────────────────── Retirar ─────────────────────────────

    /// Si el tablón de `campamento` pasa del máximo, se retira el menos apto de los del motor (los de BotsBrain no se tocan: son de una cuenta).
    pub(super) fn limitar_ofrecidos(&mut self, t: Instante, campamento: u32) {
        let maximo = self.estado.reglas.economia.contratos.aparicion.maximo as usize;
        let ofrecidos = self.ofrecidos_de(campamento);
        let pasan = ofrecidos.len().saturating_sub(maximo);
        if pasan == 0 {
            return;
        }
        let del_motor: Vec<Aptitud> = ofrecidos
            .into_iter()
            .filter(|&h| self.es_del_motor(h))
            .map(|h| {
                let hn = self.heroe(h).expect("ofrecido y del motor");
                let tropa = hn.heroe.escuadras.iter().filter(|e| e.prestada.is_none()).map(|e| e.cantidad).sum();
                Aptitud { heroe: h, nivel: hn.heroe.nivel, tropa, renombre: self.estado.contratos.fichas.get(&h).map_or(0, |f| f.renombre) }
            })
            .collect();
        for h in sobran(&del_motor, del_motor.len().saturating_sub(pasan)) {
            self.retirar_del_mundo(t, h);
        }
    }

    /// Un mercenario del motor, ofrecido y dentro de su campamento, desaparece del mundo con su ficha, su renombre, sus medallas, su tropa y todo lo que el estado guarda de él.
    fn retirar_del_mundo(&mut self, t: Instante, heroe: u64) {
        let oferta = self.estado.contratos.ofertas.remove(&heroe).expect("solo se retira a un ofrecido");
        let campamento = u64::from(oferta.campamento);
        let escuadras: Vec<u64> = self.heroe(heroe).expect("existe").heroe.escuadras.iter().map(|e| e.id).collect();
        self.emitir_nombrando(t, "mercenarios.retirado", vec![], vec![], vec![("heroe", heroe as i64), ("campamento", campamento as i64)]);
        let c = &mut self.estado.contratos;
        c.fichas.remove(&heroe);
        c.esperas.retain(|&(m, _), _| m != heroe);
        c.terminados.retain(|&(m, _), _| m != heroe);
        c.cesiones.remove(&heroe);
        c.lealtad.retain(|&(_, m), _| m != heroe);
        c.prioridad_sequito.values_mut().for_each(|l| l.retain(|&m| m != heroe));
        c.renovacion_auto.remove(&heroe);
        c.fijado.remove(&heroe);
        let decide = c.elecciones.remove(&heroe).map(|e| e.decide);
        let m = &mut self.estado.militar;
        m.heroes.remove(&heroe);
        m.por_cuenta.entry(String::new()).or_default().retain(|&h| h != heroe);
        if m.por_cuenta[""].is_empty() {
            m.por_cuenta.remove("");
        }
        m.nombres.remove(&heroe);
        m.aspectos.remove(&heroe);
        self.estado.misiones.duenos.remove(&Dueno::Heroe(heroe));
        self.estado.participacion.retain(|_, p| p.remove(&heroe).is_none() || !p.is_empty());
        self.estado.combate.destruidos.remove(&heroe);
        // Sus citas pendientes (la de volver, las de sus plazos) mueren con la generación.
        self.estado.generaciones.subir(heroe);
        self.estado.generaciones.subir(entidad_contrato(heroe));
        self.tr.tocar(Clase::Heroe, heroe);
        decide.iter().for_each(|&h| self.tr.tocar(Clase::Heroe, h));
        self.tr.tocar(Clase::Campamento, campamento);
        self.tr.tocar_todos(Clase::Escuadra, escuadras);
    }

    // ───────────────────────────── Esperar y volver ─────────────────────────────

    /// Pone a `heroe` en el tablón de `campamento` y, la primera vez, le da su ficha y su leva propia (§3.1, §8.3): devuelve sus escuadras nuevas. Lo comparten la orden de las cuentas de bots y el
    /// mercenario del motor. Con el tablón por encima del máximo, se retira al menos apto de los del motor.
    pub(super) fn ofrecer(&mut self, t: Instante, heroe: u64, campamento: u32) -> Vec<u64> {
        self.estado.contratos.ofertas.insert(heroe, Oferta { campamento, desde: t });
        self.estado.contratos.fichas.entry(heroe).or_insert_with(::mercenarios::Ficha::nueva);
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Campamento, u64::from(campamento));
        self.emitir_nombrando(t, "mercenarios.ofrecido", vec![], vec![heroe], vec![("heroe", heroe as i64), ("campamento", i64::from(campamento))]);
        let nuevas = self.dar_leva_propia(t, heroe);
        self.limitar_ofrecidos(t, campamento);
        nuevas
    }

    /// Acaba de llegar a su base: entró en su campamento y se ofrece de nuevo. Antes de ofrecerse repone gratis su tropa (§8.3).
    fn llega_a_su_base(&mut self, t: Instante, heroe: u64, campamento: u32) {
        self.emitir_nombrando(t, "mercenarios.de_vuelta", vec![], vec![heroe], vec![("heroe", heroe as i64), ("campamento", i64::from(campamento))]);
        self.reponer_tropa(t, heroe);
        self.ofrecer(t, heroe, campamento);
    }

    /// Lo que hace un mercenario del motor sin contrato que aún no está ofrecido en su campamento base: si ya está dentro, se ofrece; si no, sale de donde esté y viaja a su puerta, y a la llegada entra y
    /// se ofrece. Lo despierta el fin de su contrato y la cita `Volver`. Una cita vieja (ya ofrecido, con otro contrato, desaparecido) no hace nada. Si no puede ahora, reintenta con una cita.
    pub(super) fn volver_a_casa(&mut self, t: Instante, mercenario: u64) {
        if !self.es_del_motor(mercenario) || self.estado.contratos.contratos.contains_key(&mercenario) || self.estado.contratos.ofertas.contains_key(&mercenario) {
            return;
        }
        let Some(base) = self.campamento_de_residencia(mercenario) else { return };
        let reintento = t + self.estado.reglas.economia.contratos.aparicion.reintento_vuelta;
        // Una batalla en curso aplaza la salida: ni él ni su tropa se mueven hasta que acabe.
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            return self.citar_contrato(mercenario, SucesoContrato::Volver, reintento);
        }
        let donde = self.heroe(mercenario).expect("existe").heroe.presencia.ubicacion;
        let puerta_del_lugar = match donde {
            Ubicacion::Mercenarios(c) if c == base => return self.llega_a_su_base(t, mercenario, base),
            Ubicacion::Mercenarios(c) => self.puerta_de_campamento(c),
            Ubicacion::Asentamiento(a) => self.estado.asentamientos.get(&u64::from(a)).map(|p| p.posicion),
            Ubicacion::Pueblo(x) => self.posicion_de_pueblo(x),
            Ubicacion::Avanzada(x) => self.posicion_de_avanzada(x),
            Ubicacion::Columna(_) | Ubicacion::Desconectado(_) => None,
        };
        if let Some(puerta) = puerta_del_lugar {
            self.salir_al_mapa(t, mercenario, puerta);
        }
        // Va en una columna: sola, o con otros si el fin de su contrato no pudo separarlo.
        let Ok((mut id, e)) = self.columna_a_bordo(mercenario) else { return self.citar_contrato(mercenario, SucesoContrato::Volver, reintento) };
        if e.columna.participantes.len() > 1 {
            match self.separar_del_ejercito(t, mercenario) {
                Ok(sola) => id = sola,
                Err(_) => return self.citar_contrato(mercenario, SucesoContrato::Volver, reintento),
            }
        }
        if self.esta_en_el_campamento(mercenario, base, t) {
            self.entrar_en_campamento(t, mercenario, base);
            return self.llega_a_su_base(t, mercenario, base);
        }
        let puerta = self.puerta_de_campamento(base).expect("su campamento base existe");
        let origen = self.estado.ejercitos[&id].posicion_en(t);
        self.metricas.rutas_calculadas += 1;
        let (hasta, opciones) = (self.destino_de_marcha(puerta), self.opciones_de_columna());
        match self.rutas.ruta_con(&mut self.escritorio, origen, hasta, &opciones).map(|c| self.cortar_en_el_contorno(c, puerta)) {
            Some(camino) if camino.puntos.len() >= 2 => {
                self.fijar_persecucion(id, None);
                self.poner_ruta(id, t, camino);
                let llega_en = self.estado.ejercitos[&id].plan.vertices.last().map_or(reintento, |v| v.en);
                self.citar_contrato(mercenario, SucesoContrato::Volver, llega_en);
            }
            _ => self.citar_contrato(mercenario, SucesoContrato::Volver, reintento),
        }
    }
}

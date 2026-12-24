use super::*;
use crate::estado::{entidad_contrato, SucesoContrato};
use ::mercenarios::conducta::{faltan, nombre, sobran, Aptitud};
use ::mercenarios::Oferta;
use militar::heroe::{Controlador, Heroe};
use militar::presencia::Ubicacion;

impl Nucleo {
    fn ofrecidos_de(&self, campamento: u32) -> Vec<u64> {
        self.estado.contratos.ofertas.iter().filter(|(_, o)| o.campamento == campamento).map(|(&h, _)| h).collect()
    }

    pub(super) fn sembrar_mercenarios(&mut self, t: Instante) {
        for (campamento, _) in self.puertas_de_campamentos().collect::<Vec<_>>() {
            self.reponer_ofrecidos(t, campamento);
        }
    }

    pub(super) fn nacen_por_humano(&mut self, t: Instante, campamento: u32) {
        for _ in 0..self.estado.reglas.economia.contratos.aparicion.por_humano {
            self.nace_un_mercenario(t, campamento);
        }
    }

    pub(super) fn reponer_ofrecidos(&mut self, t: Instante, campamento: u32) {
        let minimo = self.estado.reglas.economia.contratos.aparicion.minimo as usize;
        for _ in 0..faltan(self.ofrecidos_de(campamento).len(), minimo) {
            self.nace_un_mercenario(t, campamento);
        }
    }

    fn nace_un_mercenario(&mut self, t: Instante, campamento: u32) {
        let mr = self.estado.reglas.economia.militar.clone();
        let (id, loadout) = (self.estado.siguiente_id, self.estado.siguiente_id + 1);
        self.estado.siguiente_id += 2;
        let clases: Vec<&String> = mr.objetos.clases.keys().collect();
        let clase = clases[(trazado::hash(self.semilla, "mercenario_clase", &[id as i64]) % clases.len() as u64) as usize];
        // shortcut: la clase se reparte al azar sin equilibrarlas por campamento, contar las de cada tablón si el reparto se nota.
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

    pub(super) fn limitar_ofrecidos(&mut self, t: Instante, campamento: u32) {
        let maximo = self.estado.reglas.economia.contratos.aparicion.maximo as usize;
        let ofrecidos = self.ofrecidos_de(campamento);
        let pasan = ofrecidos.len().saturating_sub(maximo);
        if pasan == 0 {
            return;
        }
        let aptitudes: Vec<Aptitud> = ofrecidos
            .into_iter()
            .map(|h| {
                let hn = self.heroe(h).expect("ofrecido existe");
                let tropa = hn.heroe.escuadras.iter().map(|e| e.cantidad).sum();
                Aptitud { heroe: h, nivel: hn.heroe.nivel, tropa, renombre: self.estado.contratos.fichas.get(&h).map_or(0, |f| f.renombre) }
            })
            .collect();
        for h in sobran(&aptitudes, aptitudes.len().saturating_sub(pasan)) {
            self.retirar_del_mundo(t, h);
        }
    }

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
        let a = &mut self.estado.actividad;
        for tabla in [&mut self.estado.participacion, &mut a.semana] {
            tabla.retain(|_, p| p.remove(&heroe).is_none() || !p.is_empty());
        }
        a.destacados.retain(|_, tres| {
            tres.retain(|x| x.0 != heroe);
            !tres.is_empty()
        });
        a.origenes.remove(&heroe);
        a.guardias.remove(&heroe);
        a.sin_heroe.remove(&heroe);
        self.estado.combate.destruidos.remove(&heroe);
        self.estado.generaciones.subir(heroe);
        self.estado.generaciones.subir(entidad_contrato(heroe));
        self.tr.tocar(Clase::Heroe, heroe);
        decide.iter().for_each(|&h| self.tr.tocar(Clase::Heroe, h));
        self.tr.tocar(Clase::Campamento, campamento);
        self.tr.tocar_todos(Clase::Escuadra, escuadras);
    }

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

    fn llega_a_su_base(&mut self, t: Instante, heroe: u64, campamento: u32) {
        self.emitir_nombrando(t, "mercenarios.de_vuelta", vec![], vec![heroe], vec![("heroe", heroe as i64), ("campamento", i64::from(campamento))]);
        self.reponer_tropa(t, heroe);
        self.ofrecer(t, heroe, campamento);
    }

    pub(super) fn volver_a_casa(&mut self, t: Instante, mercenario: u64) {
        if self.estado.contratos.contratos.contains_key(&mercenario) || self.estado.contratos.ofertas.contains_key(&mercenario) {
            return;
        }
        let Some(base) = self.campamento_de_residencia(mercenario) else { return };
        let reintento = t + self.estado.reglas.economia.contratos.aparicion.reintento_vuelta;
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            return self.citar_contrato(mercenario, SucesoContrato::Volver, reintento);
        }
        self.reconectar_mercenario(t, mercenario);
        let donde = self.heroe(mercenario).expect("existe").heroe.presencia.ubicacion;
        let puerta_del_lugar = match donde {
            Ubicacion::Mercenarios(c) if c == base => return self.llega_a_su_base(t, mercenario, base),
            Ubicacion::Mercenarios(c) => self.puerta_de_campamento(c),
            Ubicacion::Asentamiento(a) => self.estado.asentamientos.get(&u64::from(a)).map(|p| p.posicion),
            Ubicacion::Pueblo(x) => self.posicion_de_pueblo(x),
            Ubicacion::Avanzada(x) => self.posicion_de_avanzada(x),
            Ubicacion::Cerco(x) => self.cerco(x).map(|c| c.posicion),
            Ubicacion::Columna(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => None,
        };
        if let Some(puerta) = puerta_del_lugar {
            self.salir_al_mapa(t, mercenario, puerta);
        }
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
        let llega_en = self.marchar_hacia(t, id, puerta).unwrap_or(reintento);
        self.citar_contrato(mercenario, SucesoContrato::Volver, llega_en);
    }
}

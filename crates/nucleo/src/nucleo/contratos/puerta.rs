use super::*;
use crate::estado::{entidad_contrato, PRIO_CONTRATO};
use ::mercenarios::contrato::tarifa;
use ::mercenarios::lealtad::Suma;
use ::mercenarios::{Ambito, Fin, Medalla, Orden, Puesto};
use asentamiento::datos::UNO;
use base::UNIDAD;
use asentamiento::Cargo;
use militar::heroe::Residencia;
use objetos::datos::{Atributos, Hueco};
use militar::mercenarios::precio;

pub(in crate::nucleo) struct Desenlace<'a> {
    pub atacados: &'a [Objetivo],
    pub atacantes: &'a [u64],
    pub defensores: &'a [u64],
    pub tropa_defensora: &'a [u64],
    pub gana_atacante: bool,
    pub empate: bool,
    pub jugada: bool,
    pub nivel_bandidos: Option<u8>,
}

pub(in crate::nucleo) fn duenos_en_pie<'a>(escuadras: impl IntoIterator<Item = &'a militar::escuadra::Escuadra>) -> Vec<u64> {
    escuadras.into_iter().filter(|s| s.con_soldados()).map(|s| s.heroe).collect()
}

impl Nucleo {
    pub(in crate::nucleo) fn sacar_de_su_columna(&mut self, t: Instante, heroe: u64) {
        self.separar_de_su_columna(t, heroe);
    }

    pub(in crate::nucleo) fn soltar_orden_de_caravana(&mut self, mercenario: u64, t: Instante, caravana: u64) {
        self.acabar_guardia_de_caravana(mercenario, t, caravana);
    }

    pub(in crate::nucleo) fn es_marcado(&self, heroe: u64) -> bool {
        self.estado.contratos.contratos.contains_key(&heroe)
    }

    pub(in crate::nucleo) fn tocar_tablon_de(&mut self, heroe: u64) {
        if let Some(oferta) = self.estado.contratos.ofertas.get(&heroe) {
            self.tr.tocar(Clase::Campamento, u64::from(oferta.campamento));
        }
    }

    pub(crate) fn es_personal(&self, heroe: u64) -> bool {
        self.estado.contratos.contratos.get(&heroe).is_some_and(Contrato::es_personal)
    }

    pub(in crate::nucleo) fn reside_como_miembro(&self, heroe: u64, plaza: u32) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.residencia == Some(Residencia::Asentamiento(plaza))) && !self.es_personal(heroe)
    }

    pub(in crate::nucleo) fn plaza_de_contrato(&self, heroe: u64) -> Option<u64> {
        match self.estado.contratos.contratos.get(&heroe)?.ambito {
            Ambito::Plaza(a) => Some(a),
            Ambito::Personal => None,
        }
    }

    // shortcut: toca la plaza aunque el mercenario no haya cambiado de sitio, comparar con dónde estaba si pesa en el tráfico.
    pub(in crate::nucleo) fn tocar_plazas_del_pool(&mut self) {
        let tocados = &self.tr.tocados;
        let plazas: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| tocados.contiene(Clase::Heroe, c.mercenario)).filter_map(|c| if let Ambito::Plaza(p) = c.ambito { Some(p) } else { None }).collect();
        self.tr.tocar_todos(Clase::Asentamiento, plazas);
    }

    pub(in crate::nucleo) fn es_mercenario(&self, heroe: u64) -> bool {
        self.estado.contratos.fichas.contains_key(&heroe)
    }

    pub(in crate::nucleo) fn equipo_propio_al_subir_de_nivel(&mut self, t: Instante, heroe: u64, niveles: u32) {
        if self.es_mercenario(heroe) {
            (0..niveles).for_each(|_| self.mejorar_equipo_propio(t, heroe));
        }
    }

    pub(in crate::nucleo) fn puntos_de_mercenario_al_subir_de_nivel(&mut self, heroe: u64) {
        if self.es_mercenario(heroe) {
            self.puntos_al_subir_de_nivel(heroe);
        }
    }

    pub(in crate::nucleo) fn sin_mercenarios(&self, heroes: &[u64]) -> usize {
        heroes.iter().filter(|&&h| !self.es_mercenario(h)).count()
    }

    pub(in crate::nucleo) fn es_mercenario_solo(&self, heroe: u64) -> bool {
        self.es_mercenario(heroe) && !self.es_marcado(heroe)
    }

    pub(crate) fn tropas_de_premio(&self, mercenario: u64) -> Vec<Tropa> {
        self.tropas_de_premio_de(mercenario)
    }

    pub(in crate::nucleo) fn guarda_la_avanzada(&self, heroe: u64, avanzada: u64) -> bool {
        self.orden_de(heroe).is_some_and(|o| o.tipo == TipoOrden::Guardar && o.objetivo == Objetivo::Avanzada(avanzada))
    }

    pub(in crate::nucleo) fn base_del_permanente(&self, heroe: u64) -> Option<u32> {
        self.estado.contratos.contratos.get(&heroe).filter(|c| c.trabajo == Trabajo::Permanente).map(|c| c.campamento_base)
    }

    pub(in crate::nucleo) fn rechazo_por_contrato(&self, t: Instante, p: &Peticion) -> Option<Respuesta> {
        self.rechazo_de_guardas(t, p)
    }

    pub(crate) fn tarifa_de(&self, mercenario: u64, plazo: Option<u8>) -> Mil {
        let e = &self.estado.reglas.economia;
        let h = &self.heroe(mercenario).expect("el mercenario existe").heroe;
        let tropa: Mil = h.escuadras.iter().map(|s| precio(&e.militar, e.militar.tropas.tropa(s.tropa), e.militar.tropas.tropa(s.tropa).unidades, UNO, false)).sum();
        let prestadas = self.estado.contratos.fijado.get(&mercenario).map(|f| &f.prestadas);
        let equipo_en_monedas: i64 = Hueco::TODOS
            .iter()
            .filter_map(|&hueco| match prestadas.and_then(|p| p.get(&hueco)) {
                Some(apartada) => apartada.as_ref(),
                None => h.equipo.pieza_en(hueco),
            })
            .map(|p| e.militar.objetos.objetos[&p.objeto].precio)
            .sum();
        let valor_propio = tropa + equipo_en_monedas * UNIDAD / i64::from(e.contratos.monedas_por_oro);
        let rango = self.estado.contratos.fichas.get(&mercenario).map_or(1, |f| f.rango);
        tarifa(&e.contratos, plazo, h.nivel, valor_propio, rango).expect("el plazo es uno de la tabla")
    }

    pub(in crate::nucleo) fn quitar_oferta(&mut self, t: Instante, heroe: u64) -> bool {
        let Some(oferta) = self.estado.contratos.ofertas.remove(&heroe) else { return false };
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Campamento, u64::from(oferta.campamento));
        self.emitir_nombrando(t, "mercenarios.oferta_retirada", vec![], vec![heroe], vec![("heroe", heroe as i64), ("campamento", i64::from(oferta.campamento))]);
        self.reponer_ofrecidos(t, oferta.campamento);
        true
    }

    pub(in crate::nucleo) fn arranca_la_partida(&mut self, t: Instante) {
        self.sembrar_mercenarios(t)
    }

    pub(in crate::nucleo) fn entra_un_jugador_humano(&mut self, t: Instante, campamento: u32) {
        self.nacen_por_humano(t, campamento)
    }

    pub(in crate::nucleo) fn columna_para(&mut self, heroes: &[u64]) {
        self.despertar_mercenarios(heroes)
    }

    pub(in crate::nucleo) fn batalla_abierta(&mut self, batalla: u64) {
        self.despertar_a_los_que_guardan(batalla)
    }

    pub(in crate::nucleo) fn conducta_tras_batalla(&mut self, d: &Desenlace) {
        let heroes: Vec<u64> = d.atacantes.iter().chain(d.defensores).copied().collect();
        self.despertar_mercenarios(&heroes)
    }

    pub(in crate::nucleo) fn terminar_contrato(&mut self, t: Instante, mercenario: u64, fin: Fin) {
        self.terminar_o_aplazar(t, mercenario, fin)
    }

    pub(in crate::nucleo) fn convocatoria_parte(&mut self, convocatoria: u64, ejercito: u64) {
        self.pasar_a_ejercito(Objetivo::Convocatoria(convocatoria), ejercito)
    }

    pub(in crate::nucleo) fn ejercito_absorbido(&mut self, absorbido: u64, ejercito: u64) {
        self.pasar_a_ejercito(Objetivo::Ejercito(absorbido), ejercito)
    }

    pub(in crate::nucleo) fn campana(&mut self, t: Instante, siguieron: &[u64], objetivo: Objetivo) {
        for &h in siguieron {
            if self.orden_de(h).is_some_and(|o| o.tipo == TipoOrden::Unirse && o.objetivo == objetivo && o.unido) {
                self.apuntar_medalla(t, h, Medalla::Campana, 1);
            }
        }
    }

    pub(in crate::nucleo) fn escuadra_de_tropa_libre(&self, heroe: u64, tropa: Tropa) -> Result<(), Respuesta> {
        self.escuadra_libre_de_batalla(heroe, tropa)
    }

    pub(in crate::nucleo) fn sumar_soldados(&mut self, t: Instante, heroe: u64, tropa: Tropa, soldados: i64) -> (u64, bool, i64) {
        self.sumar_a_la_escuadra(t, heroe, tropa, soldados)
    }

    pub(in crate::nucleo) fn escuadras_al_salir(&self, heroe: u64) -> Vec<u64> {
        self.escuadras_de_salida(heroe)
    }

    pub(in crate::nucleo) fn ejecutar_contratos(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::ContratarMercenario { heroe, mercenario, trabajo, plazo, residencia, pagar_con } => self.contratar_mercenario(t, p, *heroe, *mercenario, *trabajo, *plazo, *residencia, *pagar_con),
            Comando::ProrrogarContrato { heroe, mercenario, plazo, pagar_con } => self.prorrogar_contrato(t, p, *heroe, *mercenario, *plazo, *pagar_con),
            Comando::OrdenarMercenario { heroe, mercenarios, tipo, objetivo } => self.ordenar_mercenario(t, p, *heroe, mercenarios, *tipo, *objetivo),
            Comando::TerminarOrdenMercenario { heroe, mercenarios } => self.terminar_orden_mercenario(t, p, *heroe, mercenarios),
            Comando::MudarMercenario { heroe, mercenario, plaza } => self.mudar_mercenario(t, p, *heroe, *mercenario, *plaza),
            Comando::AnadirMercenarioACaravana { heroe, caravana, mercenario } => self.anadir_mercenario_a_caravana(t, p, *heroe, *caravana, *mercenario),
            Comando::QuitarMercenarioDeCaravana { heroe, caravana, mercenario } => self.quitar_mercenario_de_caravana(t, p, *heroe, *caravana, *mercenario),
            Comando::EntrarEnCaravana { heroe, caravana } => self.entrar_en_caravana_por_orden(t, p, *heroe, *caravana),
            Comando::DespedirMercenario { heroe, mercenario } => self.despedir_mercenario(t, p, *heroe, *mercenario),
            Comando::ValorarMercenario { heroe, mercenario, buena } => self.valorar_mercenario(t, p, *heroe, *mercenario, *buena),
            Comando::ElegirPremioDeTropa { heroe, mercenario, tropa } => self.elegir_premio_de_tropa(t, p, *heroe, *mercenario, *tropa),
            Comando::Juramentar { heroe, mercenario, pagar_con } => self.juramentar(t, p, *heroe, *mercenario, *pagar_con),
            Comando::ConfigurarRenovacion { heroe, mercenario, plazo } => self.configurar_renovacion(p, *heroe, *mercenario, *plazo),
            Comando::ElegirPiezaDeMercenario { heroe, mercenario, hueco } => self.elegir_pieza_de_mercenario(t, p, *heroe, *mercenario, *hueco),
            Comando::RepartirPuntosDeMercenario { heroe, mercenario, fuerza, destreza, armadura, vitalidad } => {
                self.repartir_puntos_de_mercenario(t, p, *heroe, *mercenario, Atributos { fuerza: *fuerza, destreza: *destreza, armadura: *armadura, vitalidad: *vitalidad })
            }
            _ => unreachable!("solo se llama con órdenes de los contratos de mercenarios"),
        }
    }

    pub(in crate::nucleo) fn vigilar_contratos(&mut self, t: Instante) {
        if self.estado.contratos.contratos.is_empty() {
            return;
        }
        self.vigilar_ordenes(t);
        self.vigilar_fines(t);
    }

    pub(in crate::nucleo) fn suceso_de_contrato(&mut self, mercenario: u64, suceso: SucesoContrato, t: Instante) {
        match suceso {
            SucesoContrato::Vence => self.vence_contrato(mercenario, t),
            SucesoContrato::VenceOrden => self.vence_orden(mercenario, t),
            SucesoContrato::Leal => self.cita_leal(mercenario, t),
            SucesoContrato::Aviso => self.aviso_de_vencimiento(mercenario, t),
            SucesoContrato::Volver => self.volver_a_casa(t, mercenario),
            SucesoContrato::Conducta => self.conducta_de(t, mercenario),
            SucesoContrato::VenceEleccion => self.vence_eleccion(mercenario, t),
            SucesoContrato::VenceCesion | SucesoContrato::Seguir => unreachable!("la cita de una cesión o de seguir al comandante la despacha el Séquito"),
        }
    }

    pub(in crate::nucleo) fn puestos_de(&self, heroe: u64) -> Vec<Puesto> {
        let Some(h) = self.heroe(heroe) else { return Vec::new() };
        let Some(f) = h.faccion.and_then(|f| self.faccion(f)) else { return Vec::new() };
        let mut puestos = Vec::new();
        if f.rey == Some(heroe) {
            puestos.push(Puesto::Rey);
        }
        if f.embajador == Some(heroe) {
            puestos.push(Puesto::Embajador);
        }
        if let Some(Residencia::Asentamiento(a)) = h.heroe.residencia {
            let id = u64::from(a);
            if let Some(plaza) = self.estado.asentamientos.get(&id).filter(|p| p.faccion == f.id) {
                let locales = [(Cargo::General, Puesto::General(id)), (Cargo::Gobernador, Puesto::Gobernador(id)), (Cargo::MaestroCaravanas, Puesto::MaestroCaravanas(id))];
                puestos.extend(locales.into_iter().filter(|&(cargo, _)| plaza.cargos.es_titular(cargo, heroe)).map(|(_, puesto)| puesto));
            }
        }
        puestos
    }

    pub(in crate::nucleo) fn citar_contrato(&mut self, mercenario: u64, suceso: SucesoContrato, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_contrato(mercenario));
        self.estado.cola.programar(en, PRIO_CONTRATO, clave, Carga::Contrato(suceso));
    }

    pub(in crate::nucleo) fn columnas_juntas(&self, a: u64, b: u64, t: Instante) -> bool {
        match (self.columna_del_heroe(a), self.columna_del_heroe(b)) {
            (Some(a), Some(b)) => a.posicion_en(t).dist(b.posicion_en(t)) <= self.radio_puerta(),
            _ => false,
        }
    }

    pub(in crate::nucleo) fn ordenado(&self, heroe: u64, tipo: TipoOrden, objetivo: &Objetivo) -> bool {
        self.orden_de(heroe).is_some_and(|o| o.tipo == tipo && o.objetivo == *objetivo)
    }

    pub(in crate::nucleo) fn fijar_orden_del_comandante(&mut self, t: Instante, mercenario: u64, orden: Option<Orden>) {
        self.fijar_orden(mercenario, orden);
        if let Some(o) = orden {
            self.hecho_de_orden(t, "mercenarios.ordenado", mercenario, &o, vec![]);
        }
    }

    pub(in crate::nucleo) fn reiniciar_orden_del_cedido(&mut self, t: Instante, mercenario: u64) {
        self.reiniciar_orden(t, mercenario)
    }

    pub(in crate::nucleo) fn vigilar_orden_de(&mut self, t: Instante, mercenario: u64) {
        self.vigilar_orden(t, mercenario)
    }

    pub(in crate::nucleo) fn sumar_lealtad_de_pareja(&mut self, t: Instante, comandante: u64, mercenario: u64, que: Suma) {
        self.sumar_lealtad(t, comandante, mercenario, que)
    }

    pub(in crate::nucleo) fn renombre_tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.renombre_de_batalla(t, d)
    }

    pub(in crate::nucleo) fn cumplir_ordenes_tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.cumplir_ataques(t, d)
    }

    pub(in crate::nucleo) fn renombre_tras_escolta(&mut self, t: Instante, caravana: u64) -> Vec<u64> {
        self.ganar_por_escolta(t, caravana)
    }
}

impl Estado {
    pub(crate) fn comandante_de(&self, heroe: u64) -> Option<u64> {
        self.contratos.contratos.get(&heroe).and_then(Contrato::comandante)
    }

    pub(crate) fn mercenario_con_objetivo(&self, mercenario: u64, o: Objetivo) -> bool {
        self.contratos.contratos.get(&mercenario).is_some_and(|c| c.objetivo == o || c.orden.is_some_and(|x| x.objetivo == o))
    }
}

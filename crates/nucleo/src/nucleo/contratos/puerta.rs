//! La puerta de los contratos: lo único de `contratos/` que se ve desde fuera. Es fina: las consultas de una línea se resuelven aquí y lo demás delega en el fichero que hace el trabajo (por eso su
//! función lleva otro nombre allí). Nada de fuera de `contratos/` y de `sequito/` lee `EstadoContratos`: lo que pregunta lo contesta una función de este fichero (`tests/frontera_mercenarios.rs`).
//!
//! Tres partes: lo que llama el resto del núcleo, lo que llama `sequito/` (que va encima y usa a este bloque, nunca al revés) y las lecturas de solo lectura sobre el estado, para quien no tiene un `Nucleo`.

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

/// Lo que una batalla resuelta dice a los mercenarios (decisión 19 del plan): a las órdenes de mando, todo lo que se atacó en ella (en campo abierto, cada columna defensora) y quiénes lo
/// atacaron; al renombre, además, quiénes lo defendían, quién ganó y, contra unos bandidos, su nivel.
pub(in crate::nucleo) struct Desenlace<'a> {
    pub atacados: &'a [Objetivo],
    pub atacantes: &'a [u64],
    /// Los héroes del bando que defendía lo atacado. Contra unos bandidos, ninguno.
    pub defensores: &'a [u64],
    /// ¿Ganó el bando atacante? El renombre de atacar solo llega si gana (decisión del autor del 2026-11-01), y el de defender solo si no.
    pub gana_atacante: bool,
    /// El nivel de los bandidos atacados, si lo eran: da el renombre de destruirlos.
    pub nivel_bandidos: Option<u8>,
}

impl Nucleo {
    // ───────────────────────────── Para el resto del núcleo ─────────────────────────────

    /// Quien guardaba la caravana `caravana` deja de hacerlo porque lo sacan de ella (playtest del 2026-12-07, §7): [`Nucleo::acabar_guardia_de_caravana`].
    pub(in crate::nucleo) fn soltar_orden_de_caravana(&mut self, mercenario: u64, t: Instante, caravana: u64) {
        self.acabar_guardia_de_caravana(mercenario, t, caravana);
    }

    /// ¿Es `heroe` un mercenario contratado, un ciudadano con marca? Su contrato y su marca nacen y acaban juntos, y el contrato es lo que se mira en cada orden: un mapa pequeño.
    pub(in crate::nucleo) fn es_marcado(&self, heroe: u64) -> bool {
        self.estado.contratos.contratos.contains_key(&heroe)
    }

    /// Marca el tablón donde está ofrecido `heroe`, si lo está: lo que enseña de él (su ficha, lo que lleva puesto) cambió.
    pub(in crate::nucleo) fn tocar_tablon_de(&mut self, heroe: u64) {
        if let Some(oferta) = self.estado.contratos.ofertas.get(&heroe) {
            self.tr.tocar(Clase::Campamento, u64::from(oferta.campamento));
        }
    }

    /// ¿Es `heroe` un mercenario personal de alguien? No usa los almacenes de la plaza de su comandante (Mercenarios_Por_Contrato §3.4); el cedido sí, como el permanente que es.
    pub(crate) fn es_personal(&self, heroe: u64) -> bool {
        self.estado.contratos.contratos.get(&heroe).is_some_and(Contrato::es_personal)
    }

    /// ¿Reside `heroe` en la plaza `plaza` como uno de sus residentes? El mercenario del Séquito reside donde su comandante (Mercenarios_Por_Contrato §3.4) pero no cuenta como residente: ni cargos, ni
    /// misiones, ni guarnición, ni comida, ni nobleza.
    pub(in crate::nucleo) fn reside_como_miembro(&self, heroe: u64, plaza: u32) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.residencia == Some(Residencia::Asentamiento(plaza))) && !self.es_personal(heroe)
    }

    /// La plaza de la que cuelga el contrato de `heroe`, si tiene uno que no es personal.
    pub(in crate::nucleo) fn plaza_de_contrato(&self, heroe: u64) -> Option<u64> {
        match self.estado.contratos.contratos.get(&heroe)?.ambito {
            Ambito::Plaza(a) => Some(a),
            Ambito::Personal => None,
        }
    }

    /// `Asentamiento.contratos` lleva dónde está cada mercenario del pool (2026-12-12): lo que toca a uno de ellos toca a su plaza, como el Séquito toca a su comandante. Se mira al cerrar cada versión.
    // shortcut: toca la plaza aunque el mercenario no haya cambiado de sitio; si pesa en el tráfico, comparar con dónde estaba.
    pub(in crate::nucleo) fn tocar_plazas_del_pool(&mut self) {
        let tocados = &self.tr.tocados;
        let plazas: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| tocados.contiene(Clase::Heroe, c.mercenario)).filter_map(|c| if let Ambito::Plaza(p) = c.ambito { Some(p) } else { None }).collect();
        self.tr.tocar_todos(Clase::Asentamiento, plazas);
    }

    /// ¿Tiene `heroe` ficha de mercenario, ofrecido o contratado? Un mercenario no tiene mochila ni almacén personal donde recibir botín ni recompensas (Mercenarios_Por_Contrato §3.6, 2026-12-03).
    pub(in crate::nucleo) fn es_mercenario(&self, heroe: u64) -> bool {
        self.estado.contratos.fichas.contains_key(&heroe)
    }

    /// `heroe` ha subido `niveles` de nivel: si es un mercenario, gana una pieza de equipo propio por cada uno (lo hace `mejorar_equipo_propio`).
    pub(in crate::nucleo) fn equipo_propio_al_subir_de_nivel(&mut self, t: Instante, heroe: u64, niveles: u32) {
        if self.es_mercenario(heroe) {
            (0..niveles).for_each(|_| self.mejorar_equipo_propio(t, heroe));
        }
    }

    /// `heroe` ha subido de nivel: si es un mercenario, sus puntos de atributo se reparten solos (sin contrato) o esperan a quien manda (con él).
    pub(in crate::nucleo) fn puntos_de_mercenario_al_subir_de_nivel(&mut self, heroe: u64) {
        if self.es_mercenario(heroe) {
            self.puntos_al_subir_de_nivel(heroe);
        }
    }

    /// ¿Es `heroe` un mercenario sin contrato (ofrecido o libre)? No consume víveres (Mercenarios_Por_Contrato §8.3, 2026-12-03).
    pub(in crate::nucleo) fn es_mercenario_solo(&self, heroe: u64) -> bool {
        self.es_mercenario(heroe) && !self.es_marcado(heroe)
    }

    /// Las tropas que `mercenario` puede elegir hoy con un premio de tropa, para la vista de quien lo manda (lo hace `tropas_de_premio_de`).
    pub(crate) fn tropas_de_premio(&self, mercenario: u64) -> Vec<Tropa> {
        self.tropas_de_premio_de(mercenario)
    }

    /// ¿Tiene `heroe` vigente un `guardar` de esta avanzada? Es la única excepción a `avanzada.no_resides` (§6.1): quien la guarda guarnece sin residir en su plaza madre.
    pub(in crate::nucleo) fn guarda_la_avanzada(&self, heroe: u64, avanzada: u64) -> bool {
        self.orden_de(heroe).is_some_and(|o| o.tipo == TipoOrden::Guardar && o.objetivo == Objetivo::Avanzada(avanzada))
    }

    /// El campamento base de `heroe` si tiene un contrato permanente vigente. Lo pregunta el veto de una plaza (Mercenarios_Por_Contrato §11): vetar a un permanente que reside en ella le
    /// quita esa residencia y lo manda allí, sin perder el contrato.
    pub(in crate::nucleo) fn base_del_permanente(&self, heroe: u64) -> Option<u32> {
        self.estado.contratos.contratos.get(&heroe).filter(|c| c.trabajo == Trabajo::Permanente).map(|c| c.campamento_base)
    }

    /// Lo lleva `rechazo_de_guardas`: lo que un ofrecido y un mercenario con marca no hacen por su cuenta, antes del despacho de cada orden.
    pub(in crate::nucleo) fn rechazo_por_contrato(&self, t: Instante, p: &Peticion) -> Option<Respuesta> {
        self.rechazo_de_guardas(t, p)
    }

    /// Lo que cobra hoy el tablón por contratar a `mercenario`: `plazo` son los días de un temporal, o `None` el permanente. Su valor es 20 de oro por nivel más lo que costaría
    /// reclutar hoy cada escuadra suya, no prestada, **completa** (la tropa se le repone al firmar), sin recargo de reputación ni descuento (duda 1 del plan), más el precio de catálogo
    /// de su equipo propio (lo que lleva puesto y es suyo, y lo suyo que apartó un préstamo; no lo prestado); lo demás lo hace [`::mercenarios::contrato::tarifa`]. El plazo ha de ser uno de la tabla.
    pub(crate) fn tarifa_de(&self, mercenario: u64, plazo: Option<u8>) -> Mil {
        let e = &self.estado.reglas.economia;
        let h = &self.heroe(mercenario).expect("el mercenario existe").heroe;
        let tropa: Mil = h.escuadras.iter().filter(|s| s.prestada.is_none()).map(|s| precio(&e.militar, e.militar.tropas.tropa(s.tropa), e.militar.tropas.tropa(s.tropa).unidades, UNO, false)).sum();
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
        // Sin ficha todavía, el rango es el primero.
        let rango = self.estado.contratos.fichas.get(&mercenario).map_or(1, |f| f.rango);
        tarifa(&e.contratos, plazo, u8::try_from(h.nivel).unwrap_or(u8::MAX), valor_propio, rango).expect("el plazo es uno de la tabla")
    }

    /// Quita la oferta de `heroe` del tablón y se lo cuenta, si la tenía. Se retira sola al mudarse de residencia (§3).
    pub(in crate::nucleo) fn quitar_oferta(&mut self, t: Instante, heroe: u64) -> bool {
        let Some(oferta) = self.estado.contratos.ofertas.remove(&heroe) else { return false };
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Campamento, u64::from(oferta.campamento));
        self.emitir_nombrando(t, "mercenarios.oferta_retirada", vec![], vec![heroe], vec![("heroe", heroe as i64), ("campamento", i64::from(oferta.campamento))]);
        self.reponer_ofrecidos(t, oferta.campamento);
        true
    }

    /// La partida nace: cada campamento del artefacto tiene sus ofrecidos (lo hace `sembrar_mercenarios`).
    pub(in crate::nucleo) fn arranca_la_partida(&mut self, t: Instante) {
        self.sembrar_mercenarios(t)
    }

    /// Un jugador humano entra al mundo por primera vez, naciendo en el campamento `campamento`: en él nacen más mercenarios (lo hace `nacen_por_humano`). Los bots no cuentan: lo decide quien llama, que
    /// ve el controlador del héroe.
    pub(in crate::nucleo) fn entra_un_jugador_humano(&mut self, t: Instante, campamento: u32) {
        self.nacen_por_humano(t, campamento)
    }

    /// Las columnas de `heroes` acaban de parar (llegan o dejan de perseguir): los mercenarios del motor de entre ellos dan su siguiente paso (lo hace `despertar_mercenarios`).
    pub(in crate::nucleo) fn columna_para(&mut self, heroes: &[u64]) {
        self.despertar_mercenarios(heroes)
    }

    /// Se abre la batalla `batalla`: quienes guardan lo que se ataca en ella pueden unirse a defenderlo (lo hace `despertar_a_los_que_guardan`).
    pub(in crate::nucleo) fn batalla_abierta(&mut self, batalla: u64) {
        self.despertar_a_los_que_guardan(batalla)
    }

    /// Acaba una batalla: quienes combatieron en ella, si son mercenarios del motor, dan su siguiente paso.
    pub(in crate::nucleo) fn conducta_tras_batalla(&mut self, d: &Desenlace) {
        let heroes: Vec<u64> = d.atacantes.iter().chain(d.defensores).copied().collect();
        self.despertar_mercenarios(&heroes)
    }

    /// Acaba el contrato de `mercenario` por `fin`, o lo aplaza si combate él o su tropa (lo hace `terminar_o_aplazar`). El contrato ha de existir.
    pub(in crate::nucleo) fn terminar_contrato(&mut self, t: Instante, mercenario: u64, fin: Fin) {
        self.terminar_o_aplazar(t, mercenario, fin)
    }

    /// Una convocatoria parte y el ejército que nace (`ejercito`) es aquello que acompañaban los contratos y las órdenes `unirse` (lo hace `pasar_a_ejercito`).
    pub(in crate::nucleo) fn convocatoria_parte(&mut self, convocatoria: u64, ejercito: u64) {
        self.pasar_a_ejercito(convocatoria, ejercito)
    }

    /// Un ejército se deshace (se desarma a la puerta de un lugar o se queda sin nadie) o una convocatoria se cancela (`objetivo`): cada uno de `siguieron` que lo acompañaba con su orden
    /// `unirse` y estuvo dentro cuenta una Campaña (§9). Se llama antes de que la orden se cierre: si hubiera salido antes, ya habría caducado (`unido` es que estuvo dentro).
    pub(in crate::nucleo) fn campana(&mut self, t: Instante, siguieron: &[u64], objetivo: Objetivo) {
        for &h in siguieron {
            if self.orden_de(h).is_some_and(|o| o.tipo == TipoOrden::Unirse && o.objetivo == objetivo && o.unido) {
                self.apuntar_medalla(t, h, Medalla::Campana, 1);
            }
        }
    }

    /// Sumar soldados a la escuadra de `tropa` de `heroe` mientras está en una batalla los perdería: quien suma lo comprueba antes con esto (`escuadra.en_batalla`). Lo hace `escuadra_libre_de_batalla`.
    pub(in crate::nucleo) fn escuadra_de_tropa_libre(&self, heroe: u64, tropa: Tropa) -> Result<(), Respuesta> {
        self.escuadra_libre_de_batalla(heroe, tropa)
    }

    /// Suma `soldados` a la escuadra de `tropa` de `heroe` y devuelve su id, si es nueva y cuántos se sumaron (lo hace `sumar_a_la_escuadra`).
    pub(in crate::nucleo) fn sumar_soldados(&mut self, t: Instante, heroe: u64, tropa: Tropa, soldados: i64) -> (u64, bool, i64) {
        self.sumar_a_la_escuadra(t, heroe, tropa, soldados)
    }

    /// Las escuadras con las que sale `heroe` de su campamento (lo hace `escuadras_de_salida`): las de su loadout fijado o las que caben en su Liderazgo.
    pub(in crate::nucleo) fn escuadras_al_salir(&self, heroe: u64) -> Vec<u64> {
        self.escuadras_de_salida(heroe)
    }

    /// Despacha los comandos de los contratos, cada uno a la función de su parte. Los del Séquito los despacha `ejecutar_sequito`.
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

    /// Lo que depende del mundo se mira al cerrar cada versión (decisión 18 del plan): las órdenes cuyo objetivo cayó o que la paz anuló, y los contratos que deben acabar.
    pub(in crate::nucleo) fn vigilar_contratos(&mut self, t: Instante) {
        if self.estado.contratos.contratos.is_empty() {
            return;
        }
        self.vigilar_ordenes(t);
        self.vigilar_fines(t);
    }

    /// Vence un plazo del contrato de `mercenario` (`Carga::Contrato`). La cita de una cesión (`VenceCesion`) y la de seguir al comandante (`Seguir`) son del Séquito: no llegan aquí.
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

    // ───────────────────────────── Para el Séquito ─────────────────────────────

    /// Los cargos con los que `heroe` firma u ordena (§3, §6.5), de más rango a menos: el trono y la embajada de su Facción y, si reside en una plaza suya, los cargos locales que
    /// ocupa en ella. Un marcado no tiene ninguno.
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

    /// Pone en la cola un plazo del contrato de `mercenario` para el instante `en` (decisión 17 del plan). No sube generaciones: la cita que quede vieja (un contrato
    /// prorrogado, una orden sustituida, un contrato acabado) se ignora al vencer porque su instante ya no es el guardado.
    pub(in crate::nucleo) fn citar_contrato(&mut self, mercenario: u64, suceso: SucesoContrato, en: Instante) {
        let clave = self.estado.generaciones.clave(entidad_contrato(mercenario));
        self.estado.cola.programar(en, PRIO_CONTRATO, clave, Carga::Contrato(suceso));
    }

    /// ¿Van `a` y `b` en columnas, la misma o dos a la puerta una de otra (`radioPuerta`)?
    pub(in crate::nucleo) fn columnas_juntas(&self, a: u64, b: u64, t: Instante) -> bool {
        match (self.columna_del_heroe(a), self.columna_del_heroe(b)) {
            (Some(a), Some(b)) => a.posicion_en(t).dist(b.posicion_en(t)) <= self.radio_puerta(),
            _ => false,
        }
    }

    /// ¿Tiene `heroe` vigente la orden `tipo` sobre `objetivo`?
    pub(in crate::nucleo) fn ordenado(&self, heroe: u64, tipo: TipoOrden, objetivo: &Objetivo) -> bool {
        self.orden_de(heroe).is_some_and(|o| o.tipo == tipo && o.objetivo == *objetivo)
    }

    /// Su comandante deja a `mercenario` de su Séquito con `orden` (`None`: sin ninguna), sin pasar por `ordenar_mercenario`: lo hacen las órdenes de añadir al ejército que prepara y de quitarlo, y
    /// cuentan el hecho `mercenarios.ordenado` si hay orden (lo hace `fijar_orden`).
    pub(in crate::nucleo) fn fijar_orden_del_comandante(&mut self, t: Instante, mercenario: u64, orden: Option<Orden>) {
        self.fijar_orden(mercenario, orden);
        if let Some(o) = orden {
            self.hecho_de_orden(t, "mercenarios.ordenado", mercenario, &o, vec![]);
        }
    }

    /// Cancela la orden de `mercenario` porque su cesión empieza o acaba y le da la inicial de su contrato como es ahora (lo hace `reiniciar_orden`).
    pub(in crate::nucleo) fn reiniciar_orden_del_cedido(&mut self, t: Instante, mercenario: u64) {
        self.reiniciar_orden(t, mercenario)
    }

    /// Mira si la orden vigente de `mercenario` ha caducado (lo hace `vigilar_orden`): lo pide el Séquito cuando su comandante cambia de Facción.
    pub(in crate::nucleo) fn vigilar_orden_de(&mut self, t: Instante, mercenario: u64) {
        self.vigilar_orden(t, mercenario)
    }

    /// Suma a la pareja de `comandante` y `mercenario` lo que da `que` (lo hace `sumar_lealtad`).
    pub(in crate::nucleo) fn sumar_lealtad_de_pareja(&mut self, t: Instante, comandante: u64, mercenario: u64, que: Suma) {
        self.sumar_lealtad(t, comandante, mercenario, que)
    }

    /// El primer paso tras una batalla: el renombre que da a los mercenarios (lo hace `renombre_de_batalla`), antes de la XP de Mando y de cerrar las órdenes.
    pub(in crate::nucleo) fn renombre_tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.renombre_de_batalla(t, d)
    }

    /// El último paso tras una batalla: cumplir las órdenes `atacar` de quienes atacaron lo que nombran (lo hace `cumplir_ataques`).
    pub(in crate::nucleo) fn cumplir_ordenes_tras_batalla(&mut self, t: Instante, d: &Desenlace) {
        self.cumplir_ataques(t, d)
    }

    /// Lo que gana una escolta cuando su caravana llega (lo hace `ganar_por_escolta`): devuelve a quienes la guardaban, que es lo que el Séquito premia a sus comandantes.
    pub(in crate::nucleo) fn renombre_tras_escolta(&mut self, t: Instante, caravana: u64) -> Vec<u64> {
        self.ganar_por_escolta(t, caravana)
    }
}

/// Las lecturas del estado de los contratos para quien solo tiene el `Estado` (la proyección) o no debe tocarlo.
impl Estado {
    /// Su comandante, si `heroe` va en un Séquito: quien lo paga si es personal, o a quien se cedió.
    pub(crate) fn comandante_de(&self, heroe: u64) -> Option<u64> {
        self.contratos.contratos.get(&heroe).and_then(Contrato::comandante)
    }

    /// ¿Tiene `mercenario` un contrato, o una orden vigente, cuyo objetivo es `o`?
    pub(crate) fn mercenario_con_objetivo(&self, mercenario: u64, o: Objetivo) -> bool {
        self.contratos.contratos.get(&mercenario).is_some_and(|c| c.objetivo == o || c.orden.is_some_and(|x| x.objetivo == o))
    }
}

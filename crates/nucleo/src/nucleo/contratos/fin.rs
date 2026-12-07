//! El fin del contrato: despido, plazo y lo que lo acaba desde el mundo (Mercenarios_Por_Contrato §7). Tarea T6 del plan.
//!
//! # Cuándo acaba
//! Por despido ([`Nucleo::despedir_mercenario`]), por plazo (`SucesoContrato::Vence`, [`Nucleo::vence_contrato`]) o por lo que le pasa al mundo mientras dura, que se mira al cerrar cada
//! versión ([`Nucleo::vigilar_fines`]): la plaza que firmó se pierde, no queda en la Facción ningún ciudadano sin marca, o el mercenario ya no es ciudadano de ella (la administración, una
//! anexión o una fusión). Todos pasan por [`Nucleo::terminar_contrato`], que o lo aplaza hasta que acabe la batalla del mercenario o lo cumple.
//!
//! # La salida de la Facción
//! Se separa de su ejército o de su convocatoria donde esté, sale de la Facción con la sucesión de siempre (`politica::quitar`: nunca fue Rey, así que no hay sucesión que hacer) y deja lo que
//! la ciudadanía le daba ([`Nucleo::tras_cambiar_de_faccion`]: su guarnición en pueblos). Lo que no es de la ciudadanía sino del contrato lo hace este fichero: el permanente vuelve a residir en
//! su campamento base sin cooldown y quien queda dentro de un lugar que ya no le admite sale al mapa. Si la Facción se queda sin nadie, es el caso de siempre («Facción sin nadie»): el
//! primero que reciba la ciudadanía será su Rey. Nunca se devuelve oro.

use super::*;
use crate::codec_contratos::trabajo_a_u8;
use crate::estado::Dato;
use crate::nucleo::dentro::MOTIVO_PUERTA_CERRADA;
use ::mercenarios::contrato::gestiona;
use ::mercenarios::{Ambito, Contrato, Fin, Terminado};
use militar::columna::TipoColumna;
use militar::heroe::Residencia;

/// El motivo que lleva el hecho `mercenarios.terminado` (§7).
fn motivo(fin: Fin) -> &'static str {
    match fin {
        Fin::Plazo => "plazo",
        Fin::Despido => "despido",
        Fin::PlazaPerdida => "plaza_perdida",
        Fin::SinCiudadanos => "sin_ciudadanos",
        Fin::FaccionPerdida => "faccion_perdida",
    }
}

impl Nucleo {
    /// `despedir_mercenario` (§7): quien podría firmar hoy ese contrato lo da por acabado, a distancia y sin devolver nada; el de un Séquito personal, solo su comandante, y el cedido, la Facción (el comandante lo devuelve al pool con `acabar_cesion`). Despedir a quien combate se acepta y el fin espera a que acabe su
    /// batalla; despedir a quien ya tiene un fin aplazado no cambia nada.
    pub(super) fn despedir_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion));
        let c = c.ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        if c.faccion().is_some() && !gestiona(&self.puestos_de(heroe), c) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey, el Embajador y los cargos de la plaza del contrato lo despiden"));
        }
        if c.fin_aplazado.is_some() {
            return Err(Respuesta::sin_cambios(v));
        }
        self.terminar_contrato(t, mercenario, Fin::Despido);
        Ok(vec![])
    }

    /// Vence el plazo de `mercenario` (`SucesoContrato::Vence`): si su contrato sigue venciendo en `t`, se renueva solo si tiene la renovación automática y fondos (§3.5); si no, el personal se queda
    /// retenido junto a su comandante ([`Nucleo::retener`]) y el resto acaba por plazo. Si ya estaba retenido y se le acaba el tiempo, acaba por plazo; si se prorrogó o ya acabó, esta cita quedó vieja.
    pub(super) fn vence_contrato(&mut self, mercenario: u64, t: Instante) {
        let Some((retenido_hasta, vence, retiene)) = self.estado.contratos.contratos.get(&mercenario).map(|c| (c.retenido_hasta, c.vence, c.es_personal() && c.fin_aplazado.is_none())) else { return };
        if retenido_hasta == Some(t) {
            self.terminar_contrato(t, mercenario, Fin::Plazo);
        } else if retenido_hasta.is_none() && vence == Some(t) && !self.renovar_solo(t, mercenario) {
            if retiene {
                self.retener(t, mercenario);
            } else {
                self.terminar_contrato(t, mercenario, Fin::Plazo);
            }
        }
    }

    /// El contrato personal de `mercenario` venció sin renovación: se queda en el Séquito, obedeciendo y ocupando su plaza, tanto tiempo como dice la lealtad de la pareja (de 6 h a 48 h). Su comandante
    /// aún puede renovarlo; si pasa el tiempo, acaba por plazo. Quien ya tiene un fin aplazado por una batalla no se retiene: acaba como siempre.
    fn retener(&mut self, t: Instante, mercenario: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let (comandante, ambito, contratante, cedido_a) = (c.comandante().expect("el personal tiene comandante"), c.ambito, c.contratante, c.cedido_a);
        let valor = self.estado.contratos.lealtad.get(&(comandante, mercenario)).map_or(0, |l| l.valor);
        let hasta = t + self.estado.reglas.economia.contratos.lealtad.retencion(valor);
        self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").retenido_hasta = Some(hasta);
        self.citar_contrato(mercenario, SucesoContrato::Vence, hasta);
        self.tocar_contratante(ambito, contratante, cedido_a);
        self.tr.tocar(Clase::Heroe, mercenario);
        let datos = vec![("comandante", comandante as i64), ("mercenario", mercenario as i64), ("hasta", hasta)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], ..EventoNucleo::nuevo("mercenarios.retenido", t, datos) });
    }

    /// Los contratos que el mundo acaba (§7, decisión 18 del plan), al cerrar cada versión. Un contrato solo cambia de fin por lo que toca a una Facción (su ciudadanía, la residencia de un
    /// permanente, que viaja con ella), a una plaza (cambia de dueño o cae) o a una batalla (se cierra o alguien sale de ella): sin nada de eso tocado, no se mira ninguno. Cada uno se mira
    /// con consultas de coste logarítmico, sin recorrer héroes ni plazas.
    pub(super) fn vigilar_fines(&mut self, t: Instante) {
        let tocados = &self.tr.tocados;
        if [Clase::Faccion, Clase::Asentamiento, Clase::Batalla].into_iter().all(|c| tocados.de(c).is_empty()) {
            return;
        }
        let (mut acaban, mut a_la_capital, mut a_casa) = (Vec::new(), Vec::new(), Vec::new());
        for c in self.estado.contratos.contratos.values() {
            match self.fin_del_mundo(c) {
                Some(fin) => acaban.push((c.mercenario, fin)),
                // Su plaza cayó y la Facción conserva otra (si no, `fin_del_mundo` ya lo acabó): el permanente pasa a su capital.
                None if c.trabajo == Trabajo::Permanente && c.fin_aplazado.is_none() && c.faccion().is_some_and(|f| self.plaza_caida(c, f)) => {
                    a_la_capital.extend(c.faccion().and_then(|f| self.capital_de(f)).map(|capital| (c.mercenario, capital)))
                }
                // Solo si no vive ya allí: se le volvía a mudar en cada versión y se le vaciaba la guarnición de avanzada (revisión del motor, 2026-11-29, hallazgo 76).
                None if c.trabajo == Trabajo::Permanente
                    && c.faccion().is_some_and(|f| !self.reside_en_plaza_de(c.mercenario, f))
                    && self.heroe(c.mercenario).and_then(|h| h.heroe.residencia) != Some(Residencia::Campamento(c.campamento_base)) =>
                {
                    a_casa.push((c.mercenario, c.campamento_base))
                }
                None => {}
            }
        }
        for (mercenario, fin) in acaban {
            self.terminar_contrato(t, mercenario, fin);
        }
        for (mercenario, capital) in a_la_capital {
            self.trasladar_permanente(mercenario, capital);
        }
        // Sin plaza de su Facción donde residir (la perdió, la Facción se quedó sin plazas, la administración lo mudó) vuelve a su campamento base sin perder el contrato (§7). Si la Facción tiene
        // otras plazas, la reubicación de siempre (`reubicar_residentes`) ya lo dejó en una y no llega aquí.
        for (mercenario, base) in a_casa {
            self.mudar_de_residencia(mercenario, Some(Residencia::Campamento(base)));
        }
    }

    /// Acaba el contrato de `mercenario` por `fin`, o lo aplaza si combate él o su tropa (§7, decisión C del diseño; la tropa, decisión del autor del 2026-11-29): el primer fin que llega es el
    /// que se cumple al acabar su batalla, y de eso se ocupa [`Nucleo::vigilar_fines`]. El contrato ha de existir.
    pub(super) fn terminar_o_aplazar(&mut self, t: Instante, mercenario: u64, fin: Fin) {
        if self.heroe_en_batalla(mercenario) || self.tropa_en_batalla(mercenario) {
            let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien acaba tiene contrato");
            c.fin_aplazado.get_or_insert(fin);
            let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);
            self.tr.tocar(Clase::Heroe, mercenario);
            self.tocar_contratante(ambito, contratante, cedido_a);
            return;
        }
        let c = self.estado.contratos.contratos.remove(&mercenario).expect("quien acaba tiene contrato");
        self.estado.contratos.renovacion_auto.remove(&mercenario);
        if let (Fin::Despido, Contratante::Heroe(comandante)) = (fin, c.contratante) {
            self.lealtad_por_despido(comandante, mercenario);
        }
        c.orden.iter().map(|o| o.objetivo).chain([c.objetivo]).for_each(|o| self.tocar_objetivo(&o));
        self.tocar_contratante(c.ambito, c.contratante, c.cedido_a);
        if let Some(comandante) = c.comandante() {
            // shortcut: el fin del contrato llama al Séquito para devolver lo prestado, en mitad de su secuencia (el orden de los hechos y de los «tocar» importa); invertirlo pide un gancho en cada camino que acaba un contrato, y se hará cuando el Séquito pueda acabar solo con el contrato (paso 3 del diseño).
            self.soltar_lo_fijado_al_acabar(t, mercenario, comandante);
        }
        // Completarlo (vencer el plazo, no despido ni lo que lo acaba desde el mundo) vale una pieza de equipo propio a elegir, con lo prestado ya devuelto.
        if fin == Fin::Plazo {
            self.pieza_al_completar(t, &c);
        }
        // Los puntos que no repartió quien mandaba se reparten solos, sea cual sea el fin.
        self.repartir_puntos_solo(mercenario);
        // Una cesión sin contestar muere con el contrato: lo que le propusieron al comandante ya no existe.
        if let Some(cesion) = self.estado.contratos.cesiones.remove(&mercenario) {
            self.tr.tocar(Clase::Heroe, cesion.a);
        }
        // En ruta, sale de la caravana donde esté, como al acabar cualquier contrato en el mapa.
        self.salir_de_su_caravana(t, mercenario);
        self.separar_de_su_columna(t, mercenario);
        // Sale de la Facción en el mismo instante. Si ya no es ciudadano marcado de ella (la administración, una anexión o una fusión) no hay de qué sacarlo, pero su copia en el héroe sí
        // se pone al día: el traslado de una Facción no la toca en los marcados.
        let antes = c.faccion().or_else(|| self.estado.politica.facciones.faccion_de(mercenario));
        if self.estado.politica.facciones.marca_de(mercenario).is_some() {
            self.estado.politica.facciones.quitar(mercenario);
        }
        self.tras_cambiar_de_faccion(t, mercenario, antes);
        // Sin ciudadanía no se reside en una plaza: el permanente vuelve a su campamento base, sin cooldown (también el que una plaza perdida dejó en el campamento más cercano), y el del Séquito, que
        // residía con su comandante, también; el temporal sigue donde reside, que es un campamento.
        let base = Some(Residencia::Campamento(c.campamento_base));
        if self.heroe(mercenario).is_some_and(|h| matches!(h.heroe.residencia, Some(Residencia::Asentamiento(_))) || ((c.trabajo == Trabajo::Permanente || c.es_personal()) && h.heroe.residencia != base)) {
            self.mudar_de_residencia(mercenario, Some(Residencia::Campamento(c.campamento_base)));
        }
        // Y quien está dentro de una plaza, un pueblo o una avanzada que ya no le admite sale al mapa solo, con su carro (5B-1).
        self.echar_si_ya_no_entra(t, mercenario, MOTIVO_PUERTA_CERRADA);
        let apuntado = self.apuntar_al_acabar(t, &c, fin);
        self.apuntar_fin(t, &c, fin, apuntado);
        // Si era el último ciudadano de una Facción sin plazas ni relaciones, se borra (Diplomacia_Facciones §3.3). Quien iba en un Séquito no lo era: su comandante sigue en la suya.
        if let Some(faccion) = c.faccion() {
            self.disolver_si_vacia(t, faccion);
        }
        // Vuelve a su campamento base, sea cual sea el fin.
        self.volver_a_casa(t, mercenario);
    }

    /// El fin que el mundo le ha puesto ya a `c`, si alguno: el aplazado cuya batalla acabó o, si no tiene, el primero de los que se dan ahora. De más grave a menos: el mercenario ya no es
    /// ciudadano marcado de la Facción del contrato (o ella ya no existe), la plaza que lo firmó se perdió y no queda en la Facción ningún ciudadano sin marca.
    fn fin_del_mundo(&self, c: &Contrato) -> Option<Fin> {
        let mercenario = c.mercenario;
        if let Some(fin) = c.fin_aplazado {
            return (!self.heroe_en_batalla(mercenario) && !self.tropa_en_batalla(mercenario)).then_some(fin);
        }
        // El Séquito no depende de la Facción de su comandante: la sigue (`sequito_sigue_a_su_comandante`) y solo acaba por plazo o despido.
        let faccion = c.faccion()?;
        let fs = &self.estado.politica.facciones;
        if fs.faccion_de(mercenario) != Some(faccion) || fs.marca_de(mercenario).is_none() {
            return Some(Fin::FaccionPerdida);
        }
        // Con su plaza caída, el temporal acaba y el permanente pasa a la capital: solo acaba si la Facción se quedó sin plazas.
        if self.plaza_caida(c, faccion) && (c.trabajo != Trabajo::Permanente || self.capital_de(faccion).is_none()) {
            return Some(Fin::PlazaPerdida);
        }
        fs.get(faccion).is_some_and(|f| f.sin_marca().next().is_none()).then_some(Fin::SinCiudadanos)
    }

    /// ¿Cayó la plaza de la que cuelga `c`, de la Facción `faccion`? Se perdió, se destruyó o cambió de dueño.
    fn plaza_caida(&self, c: &Contrato, faccion: u32) -> bool {
        matches!(c.ambito, Ambito::Plaza(plaza) if self.estado.asentamientos.get(&plaza).is_none_or(|a| a.faccion != faccion))
    }

    /// ¿Reside `heroe` en una plaza de la Facción `faccion`?
    fn reside_en_plaza_de(&self, heroe: u64, faccion: u32) -> bool {
        match self.heroe(heroe).and_then(|h| h.heroe.residencia) {
            Some(Residencia::Asentamiento(a)) => self.estado.asentamientos.get(&u64::from(a)).is_some_and(|p| p.faccion == faccion),
            Some(Residencia::Campamento(_)) | None => false,
        }
    }

    /// Se separa de su convocatoria y de su ejército o formación, con lo suyo y donde esté (§7). Una columna personal o un ejército de uno solo no tienen de qué separarse. Un mercenario
    /// con una orden `atacar` puede convocar (guardas): si la lidera, que no puede separarse, la cancela.
    fn separar_de_su_columna(&mut self, t: Instante, mercenario: u64) {
        if let Some(lider) = self.estado.militar.convocatoria_de(mercenario).map(|c| c.lider) {
            let resultado = if lider == mercenario { self.cancelar_convocatoria(t, mercenario) } else { self.separar_de_convocatoria(t, mercenario) };
            resultado.expect("el Líder de una convocatoria la cancela y quien va en ella se separa: ninguno falla");
        }
        let Ok((id, e)) = self.columna_a_bordo(mercenario) else { return };
        let c = &e.columna;
        if c.participantes.len() < 2 || (c.tipo != TipoColumna::Ejercito && !c.es_formacion()) {
            return;
        }
        // El Líder no se separa: cede antes el mando con la sucesión automática, que deja a los marcados para el final (decisión 14 del plan).
        if c.lider == mercenario {
            let sucesor = self.sucesor_automatico(c, mercenario).expect("queda otro participante");
            self.ceder_el_mando(t, id, mercenario, sucesor).expect("el sucesor va en la columna y no es el Líder");
        }
        self.separar_del_ejercito(t, mercenario).expect("va en un ejército con más gente y ya no es su Líder");
    }

    /// Lo que deja el contrato acabado: la cuenta de la ficha, la espera de recontrato si fue un despido, lo que queda por valorar (con lo que se `apuntó` al acabar, que es lo que una
    /// valoración cambia) y el hecho `mercenarios.terminado`, que oyen la Facción y el mercenario. `esperas` y `terminados` se podan de vencidos al insertar, no al leer.
    fn apuntar_fin(&mut self, t: Instante, c: &Contrato, fin: Fin, (renombre, palabra): (u32, bool)) {
        let d = &self.estado.reglas.economia.contratos;
        let (espera, valoracion) = (d.espera_recontrato, d.valoracion);
        let estado = &mut self.estado.contratos;
        let ficha = estado.fichas.get_mut(&c.mercenario).expect("la ficha nace con el primer ofrecimiento");
        if fin == Fin::Despido {
            ficha.historial.despidos += 1;
            estado.esperas.retain(|_, hasta| *hasta > t);
            estado.esperas.insert((c.mercenario, c.contratante), t + espera);
        } else {
            ficha.historial.terminados += 1;
        }
        estado.terminados.retain(|_, x| x.valorable_hasta > t);
        estado.terminados.insert((c.mercenario, c.contratante), Terminado { firmado_por: c.firmado_por, renombre, palabra, valorable_hasta: t + valoracion, valorado: false });
        self.tr.tocar(Clase::Heroe, c.mercenario);
        let datos = vec![Self::contratante_en_hecho(c.contratante), ("mercenario", c.mercenario as i64), ("trabajo", i64::from(trabajo_a_u8(c.trabajo)))];
        let valores = vec![("motivo", Dato::Texto(motivo(fin).into()))];
        let (mut heroes, facciones) = Self::oyen(c.mercenario, c.contratante);
        // El comandante al que estaba cedido también se entera de que sale de su Séquito.
        heroes.extend(c.cedido_a);
        self.tr.emitir(&self.estado, EventoNucleo { heroes, facciones, valores, ..EventoNucleo::nuevo("mercenarios.terminado", t, datos) });
    }
}

//! Las órdenes de mando y mudar a un permanente (Mercenarios_Por_Contrato §6). Tarea T5 del plan.
//!
//! # El ciclo de una orden (§6.3)
//! Cada contrato tiene como mucho una orden **vigente**: la inicial de su trabajo al firmar (solo el del Séquito tiene; el de plaza entra sin orden, disponible) y, después, la que le dé quien tenga alcance
//! y rango ([`Nucleo::ordenar_mercenario`]). Una orden acaba de cuatro modos y en todos vuelve la inicial del contrato si aún vale (`inicial_de`; para el de plaza, ninguna):
//! - **cumplida**: un `atacar` a unos bandidos es **un solo ataque** (decisión 6 del plan); se cumple en la primera batalla que resuelve su ataque, gane o pierda ([`Nucleo::tras_batalla`], llamada desde
//!   cada camino de batalla);
//! - **caducada** por su plazo (`atacar`, una cita `VenceOrden` en la cola), porque su objetivo desapareció o dejó de ser de la Facción o porque el mercenario ya no va dentro de lo que acompañaba
//!   ([`Nucleo::vigilar_ordenes`], al cerrar cada versión): deshacerse el ejército o cancelarse la convocatoria a la que se unía lo deja sin orden;
//! - **terminada** por quien podría darla ([`Nucleo::terminar_orden_mercenario`]);
//! - **sustituida** por otra de igual o más rango.
//!
//! La orden de quien deja el cargo sigue vigente hasta que acaba por uno de esos caminos (§15): lleva el puesto con el que se dio, no a quien lo ocupa hoy. La inicial del contrato no
//! lleva puesto y no tiene rango: la sustituye cualquier cargo que alcance al mercenario.
//!
//! # Quién lo oye
//! Los hechos de una orden (`ordenado`, `orden_cumplida`, `orden_caducada`, `orden_terminada`) y `mudado` los oyen el mercenario y quien la dio, y nadie más (decisión 20 del plan): por eso no llevan claves
//! que nombren Facción, columna o `heroe` (esas las completa [`EventoNucleo`] por su cuenta).

use super::puerta::Desenlace;
use super::*;
use crate::codec_contratos::tipo_orden_a_u8;
use crate::estado::Dato;
use ::mercenarios::contrato::orden_inicial;
use ::mercenarios::orden::{admite, comandante_ordena, puesto_para_ordenar, sustituye, ErrorOrden};
use ::mercenarios::{Ambito, Contrato, Orden, Puesto};
use militar::heroe::Residencia;
use std::collections::BTreeSet;

/// Cuántos mercenarios lleva como mucho una misma orden (decisión 23 del plan).
const MAXIMO_POR_ORDEN: usize = 16;

/// Por qué caduca una orden (hecho `mercenarios.orden_caducada`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Caducidad {
    /// Venció su plazo (`atacar`).
    Plazo,
    /// El objetivo desapareció o ya no es de la Facción.
    ObjetivoPerdido,
    /// Estuvo dentro de lo que acompañaba (`unirse`) y ya no lo está.
    Salida,
    /// Su cesión a un Séquito empieza o acaba: las órdenes de antes se cancelan (Mercenarios_Por_Contrato §6.7).
    Cesion,
}

impl Caducidad {
    /// El motivo tal como lo dice el hecho.
    fn id(self) -> &'static str {
        match self {
            Caducidad::Plazo => "plazo",
            Caducidad::ObjetivoPerdido => "objetivo",
            Caducidad::Salida => "salida",
            Caducidad::Cesion => "cesion",
        }
    }
}

/// Cómo acaba una orden vigente.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cierre {
    /// Se hizo lo que pedía: el ataque se libró.
    Cumplida,
    Caducada(Caducidad),
}

/// El rechazo que corresponde a un fallo de las reglas puras de las órdenes: su código y su mensaje.
fn rechazo_de_orden(e: ErrorOrden) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorOrden::ObjetivoInvalido => (MERCENARIO_OBJETIVO_INVALIDO, "el objetivo no es de la clase que pide esa orden o no es de quien debe ser"),
        ErrorOrden::FueraDeContrato => (MERCENARIO_ORDEN_FUERA_DE_CONTRATO, "su trabajo no admite esa orden"),
        ErrorOrden::SinAlcance => (MERCENARIO_SIN_ALCANCE, "ninguno de tus cargos alcanza a ese mercenario con esa orden"),
    }
}

impl Nucleo {
    // ───────────────────────────── Consultas ─────────────────────────────

    /// La plaza donde reside `heroe`, si reside en una.
    pub(in crate::nucleo) fn plaza_de_residencia(&self, heroe: u64) -> Option<u64> {
        match self.heroe(heroe)?.heroe.residencia {
            Some(Residencia::Asentamiento(a)) => Some(u64::from(a)),
            _ => None,
        }
    }

    /// ¿Va `heroe` dentro de ese ejército o de esa convocatoria? (`unirse`, §6.1)
    pub(super) fn va_dentro_de(&self, heroe: u64, objetivo: &Objetivo) -> bool {
        match *objetivo {
            Objetivo::Ejercito(id) => self.ejercito(id).is_some_and(|e| e.columna.participa(heroe)),
            Objetivo::Convocatoria(id) => self.convocatoria(id).is_some_and(|c| c.integrantes.iter().any(|i| i.heroe == heroe)),
            Objetivo::Caravana(id) => self.heroe(heroe).is_some_and(|h| h.heroe.presencia.ubicacion == militar::presencia::Ubicacion::Caravana(id)),
            _ => false,
        }
    }

    /// Por qué ya no vale la orden `o` del contrato `c`, si ya no vale (§6.3). El plazo no está aquí: lo cumple su cita.
    fn caducidad_de(&self, c: &Contrato, o: &Orden) -> Option<Caducidad> {
        let Some(s) = self.situacion(&o.objetivo) else { return Some(Caducidad::ObjetivoPerdido) };
        // La Facción del contrato o, en el Séquito, la de su comandante hoy: sin ella no hay nada que guardar.
        let ya_no_es_suyo = self.faccion_del_contrato(c).is_none_or(|f| s.duena != Some(f));
        match o.tipo {
            TipoOrden::Guardar => ya_no_es_suyo.then_some(Caducidad::ObjetivoPerdido),
            // Unos bandidos no son de nadie: solo caduca si desaparecen (arriba) o por su plazo.
            TipoOrden::Atacar => None,
            // Acompañar a su comandante no caduca: va donde él va.
            TipoOrden::Unirse if matches!(o.objetivo, Objetivo::Heroe(_)) => None,
            TipoOrden::Unirse if ya_no_es_suyo => Some(Caducidad::ObjetivoPerdido),
            TipoOrden::Unirse => (o.unido && !self.va_dentro_de(c.mercenario, &o.objetivo)).then_some(Caducidad::Salida),
        }
    }

    /// La orden inicial del contrato `c` tal como se daría en `t` (§6.3), si la tiene y todavía vale: su objetivo existe y no habría caducado nada más darla.
    fn inicial_de(&self, c: &Contrato, t: Instante) -> Option<Orden> {
        let orden = orden_inicial(&self.estado.reglas.economia.contratos, c, t)?;
        self.caducidad_de(c, &orden).is_none().then_some(orden)
    }

    /// ¿Tocó la transición que se cierra la Facción del contrato (la de su comandante, en el Séquito) o lo que nombra la orden? Solo entonces puede haber cambiado algo para ella.
    fn tocada(&self, c: &Contrato, o: &Orden) -> bool {
        let tocados = &self.tr.tocados;
        self.faccion_del_contrato(c).is_some_and(|f| tocados.contiene(Clase::Faccion, u64::from(f))) || {
            let (clase, id) = entidad_de(&o.objetivo);
            tocados.contiene(clase, id)
        }
    }

    // ───────────────────────────── Ayudas ─────────────────────────────

    /// Deja `orden` como la vigente de `mercenario` (o ninguna) con su plazo en la cola, y toca lo que lee la proyección: su héroe, su Facción y lo que nombran la orden que deja y la nueva. Una `unirse` nace con `unido` si el
    /// mercenario ya va dentro de lo que acompaña. La cita que quedó vieja se ignora al vencer porque su instante ya no es el guardado.
    pub(super) fn fijar_orden(&mut self, mercenario: u64, orden: Option<Orden>) {
        let orden = orden.map(|o| Orden { unido: o.unido || (o.tipo == TipoOrden::Unirse && self.va_dentro_de(mercenario, &o.objetivo)), ..o });
        let c = self.estado.contratos.contratos.get_mut(&mercenario).expect("quien recibe o pierde una orden tiene contrato");
        let anterior = std::mem::replace(&mut c.orden, orden);
        let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);
        if let Some(vence) = orden.and_then(|o| o.vence) {
            self.citar_contrato(mercenario, SucesoContrato::VenceOrden, vence);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tocar_contratante(ambito, contratante, cedido_a);
        anterior.into_iter().chain(orden).for_each(|o| self.tocar_objetivo(&o.objetivo));
        self.despertar_mercenario(mercenario);
    }

    /// Un hecho sobre la orden `o` de `mercenario`: lo oyen él y quien la dio.
    pub(super) fn hecho_de_orden(&mut self, t: Instante, codigo: &'static str, mercenario: u64, o: &Orden, valores: Vec<(&'static str, Dato)>) {
        let datos = vec![("mercenario", mercenario as i64), ("ordenante", o.dada_por as i64), ("tipo", i64::from(tipo_orden_a_u8(o.tipo)))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, o.dada_por], valores, ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    /// La orden vigente de `mercenario` acaba (§6.3): se lo cuenta a él y a quien la dio, y vuelve la inicial del contrato si la tiene y aún vale (el de plaza, ninguna).
    fn cerrar_orden(&mut self, t: Instante, mercenario: u64, cierre: Cierre) {
        let Some((c, cerrada)) = self.estado.contratos.contratos.get(&mercenario).and_then(|c| Some((c, c.orden?))) else { return };
        let inicial = self.inicial_de(c, t);
        match cierre {
            Cierre::Cumplida => self.hecho_de_orden(t, "mercenarios.orden_cumplida", mercenario, &cerrada, vec![]),
            Cierre::Caducada(motivo) => self.hecho_de_orden(t, "mercenarios.orden_caducada", mercenario, &cerrada, vec![("motivo", Dato::Texto(motivo.id().into()))]),
        }
        self.fijar_orden(mercenario, inicial);
    }

    /// Cancela la orden vigente de `mercenario` porque su cesión empieza o acaba (Mercenarios_Por_Contrato §6.7) y le da la inicial de su contrato como es ahora: `unirse` a su comandante si está cedido, ninguna
    /// si vuelve al pool. Sin orden vigente, solo le da esa inicial.
    pub(super) fn reiniciar_orden(&mut self, t: Instante, mercenario: u64) {
        if self.orden_de(mercenario).is_some() {
            self.cerrar_orden(t, mercenario, Cierre::Caducada(Caducidad::Cesion));
        } else {
            let inicial = self.inicial_de(&self.estado.contratos.contratos[&mercenario], t);
            self.fijar_orden(mercenario, inicial);
        }
    }

    // ───────────────────────────── Órdenes ─────────────────────────────

    /// Una orden lleva de 1 a 16 mercenarios, sin repetir (`mercenario.lista_invalida`).
    fn comprobar_lista(mercenarios: &[u64], v: u64) -> Result<(), Respuesta> {
        if !(1..=MAXIMO_POR_ORDEN).contains(&mercenarios.len()) || mercenarios.iter().collect::<BTreeSet<_>>().len() != mercenarios.len() {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_LISTA_INVALIDA, format!("una orden lleva de 1 a {MAXIMO_POR_ORDEN} mercenarios, sin repetir"), v));
        }
        Ok(())
    }

    /// `ordenar_mercenario` (§6.1, §6.5; decisión 23 del plan): un cargo da la misma orden a entre 1 y 16 mercenarios de su Facción, a distancia (`atacar`, solo a unos bandidos). A los de su Séquito, solo el comandante, sin cargo ni rango
    /// (Mercenarios_Por_Contrato §3.4): su orden la sustituye siempre la suya. Se comprueba cada uno con las reglas de
    /// siempre antes de tocar nada: si uno falla no entra ninguna y el rechazo lo nombra. Quien ya tiene esa misma orden (tipo y objetivo) se queda como está; si la tienen todos, no cambia nada.
    pub(super) fn ordenar_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        Self::comprobar_lista(mercenarios, v)?;
        if tipo == TipoOrden::Guardar {
            let plaza = match objetivo {
                Objetivo::Plaza(a) => Some(a),
                Objetivo::Pueblo(x) => self.pueblo(x).map(|(a, _)| a),
                Objetivo::Avanzada(x) => self.avanzada(x).and_then(|(madre, _)| madre),
                Objetivo::Caravana(x) => self.caravana(x).map(|c| u64::from(c.origen)),
                _ => None,
            };
            if let Some(plaza) = plaza {
                self.rechazar_si_tomada(p, plaza)?;
            }
        }
        let d = self.estado.reglas.economia.contratos.clone();
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let puestos = self.puestos_de(heroe);
        let situacion = self.situacion(&objetivo);
        let mut nuevos = Vec::new();
        for &m in mercenarios {
            let nombra = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, format!("{}: {mensaje}", ids::heroe(m)), v);
            let de_orden = |e: ErrorOrden| {
                let (codigo, mensaje) = rechazo_de_orden(e);
                nombra(codigo, mensaje)
            };
            let c = self.estado.contratos.contratos.get(&m).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| nombra(MERCENARIO_SIN_CONTRATO, "no tiene un contrato vigente contigo ni con tu Facción"))?;
            // Los de una plaza tomada se quedan en ella y la defienden: no reciben órdenes (Orden_Publico §10.4).
            if let Ambito::Plaza(suya) = c.ambito {
                self.rechazar_si_tomada(p, suya)?;
            }
            let s = situacion.as_ref().ok_or_else(|| nombra(MERCENARIO_OBJETIVO_INVALIDO, "el objetivo no existe"))?;
            // A quien va en un Séquito, también al cedido, solo le ordena su comandante; a los demás, un cargo (y a un cedido, ninguno le alcanza).
            let puesto = if c.comandante() == Some(heroe) {
                comandante_ordena(faccion, heroe, tipo, &objetivo, s).map_err(de_orden).map(|()| None)?
            } else {
                Some(puesto_para_ordenar(c, &puestos, tipo, &objetivo, s, heroe).map_err(de_orden)?)
            };
            admite(&d, c, tipo).map_err(de_orden)?;
            if c.orden.is_some_and(|o| o.tipo == tipo && o.objetivo == objetivo) {
                continue;
            }
            if !puesto.is_none_or(|p| sustituye(c.orden.as_ref(), p)) {
                return Err(nombra(MERCENARIO_ORDEN_DE_MAS_RANGO, "su orden vigente la dio un cargo de más rango que el tuyo"));
            }
            nuevos.push((m, puesto));
        }
        if nuevos.is_empty() {
            return Err(Respuesta::sin_cambios(v));
        }

        let vence = (tipo == TipoOrden::Atacar).then_some(t + d.plazo_orden);
        for (m, puesto) in nuevos {
            let orden = Orden { tipo, objetivo, dada_por: heroe, puesto, dada_en: t, vence, unido: false };
            self.fijar_orden(m, Some(orden));
            self.hecho_de_orden(t, "mercenarios.ordenado", m, &orden, vec![]);
        }
        Ok(vec![])
    }

    /// `terminar_orden_mercenario` (§6.3, 2026-12-12): quien podría dar la orden vigente de entre 1 y 16 mercenarios de su Facción (o de su Séquito) la termina, con el mismo alcance y la misma regla de rango que
    /// para darla. Todo o nada: se comprueba cada uno antes de tocar nada, y la inicial del contrato (la del Séquito: «Contigo») no es una orden que se pueda terminar (`mercenario.sin_orden`). El de plaza
    /// queda sin orden, disponible; el del Séquito vuelve a su inicial; quien escoltaba una caravana sale de ella, y quien acompañaba a un ejército o a una convocatoria sale de ellos. Hecho `mercenarios.orden_terminada`.
    pub(super) fn terminar_orden_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenarios: &[u64]) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        Self::comprobar_lista(mercenarios, v)?;
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let puestos = self.puestos_de(heroe);
        let mut terminadas = Vec::new();
        for &m in mercenarios {
            let nombra = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, format!("{}: {mensaje}", ids::heroe(m)), v);
            let c = self.estado.contratos.contratos.get(&m).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| nombra(MERCENARIO_SIN_CONTRATO, "no tiene un contrato vigente contigo ni con tu Facción"))?;
            let inicial = self.inicial_de(c, t).map(|i| (i.tipo, i.objetivo));
            let o = c.orden.filter(|o| inicial != Some((o.tipo, o.objetivo))).ok_or_else(|| nombra(MERCENARIO_SIN_ORDEN, "no tiene una orden que terminar"))?;
            if c.comandante() != Some(heroe) {
                let s = self.situacion(&o.objetivo).ok_or_else(|| nombra(MERCENARIO_OBJETIVO_INVALIDO, "el objetivo de su orden ya no existe"))?;
                let puesto = puesto_para_ordenar(c, &puestos, o.tipo, &o.objetivo, &s, heroe).map_err(|e| {
                    let (codigo, mensaje) = rechazo_de_orden(e);
                    nombra(codigo, mensaje)
                })?;
                if !sustituye(Some(&o), puesto) {
                    return Err(nombra(MERCENARIO_ORDEN_DE_MAS_RANGO, "su orden vigente la dio un cargo de más rango que el tuyo"));
                }
            }
            terminadas.push((m, o));
        }
        for (m, o) in terminadas {
            match (o.tipo, o.objetivo) {
                (TipoOrden::Guardar, Objetivo::Caravana(caravana)) => self.sacar_de_la_escolta(t, m, caravana),
                (_, objetivo) => {
                    let inicial = self.inicial_de(&self.estado.contratos.contratos[&m], t);
                    self.fijar_orden(m, inicial);
                    // shortcut: si no puede salir ahora (en batalla) se queda en el ejército o la convocatoria, ya sin orden, hasta que salga o se deshagan; mejorarlo si se nota.
                    match objetivo {
                        Objetivo::Convocatoria(_) if self.estado.militar.convocatoria_de(m).is_some() => drop(self.separar_de_convocatoria(t, m)),
                        Objetivo::Ejercito(_) if self.va_dentro_de(m, &objetivo) => drop(self.separar_del_ejercito(t, m)),
                        _ => {}
                    }
                }
            }
            self.hecho_de_orden(t, "mercenarios.orden_terminada", m, &o, vec![("terminada_por", Dato::Numero(heroe as i64))]);
        }
        Ok(vec![])
    }

    /// `mudar_mercenario` (§5, §6.2): el Rey o el Embajador cambian a un permanente de plaza, a distancia y sin cooldown. Su `guardar` de la plaza vieja pasa a ser de la nueva.
    pub(super) fn mudar_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, plaza: u64) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.autorizar_heroe(p, heroe, false)?;
        let v = self.estado.version;
        let rechazo = |codigo: &'static str, mensaje: &str| Respuesta::rechazo(codigo, mensaje, v);
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let c = self.estado.contratos.contratos.get(&mercenario).filter(|c| c.lo_paga(heroe, faccion)).ok_or_else(|| rechazo(MERCENARIO_SIN_CONTRATO, "ese mercenario no tiene un contrato vigente contigo ni con tu Facción"))?;
        if !self.puestos_de(heroe).iter().any(|x| matches!(x, Puesto::Rey | Puesto::Embajador)) {
            return Err(rechazo(MERCENARIO_SIN_ALCANCE, "solo el Rey o el Embajador mudan a un permanente"));
        }
        if c.trabajo != Trabajo::Permanente {
            return Err(rechazo(MERCENARIO_TIPO_DE_CONTRATO, "solo se muda a un permanente: el temporal sigue en su campamento"));
        }
        if c.cedido_a.is_some() {
            return Err(rechazo(MERCENARIO_CEDIDO, "está cedido a un Séquito: para mudarlo hay que revocar antes la cesión"));
        }
        if self.estado.asentamientos.get(&plaza).is_none_or(|a| Some(a.faccion) != c.faccion()) {
            return Err(rechazo(MERCENARIO_OBJETIVO_INVALIDO, "el permanente reside en una plaza de la Facción"));
        }
        if self.plaza_de_residencia(mercenario) == Some(plaza) && c.ambito == Ambito::Plaza(plaza) {
            return Err(Respuesta::sin_cambios(v));
        }

        self.trasladar_permanente(mercenario, plaza);
        let datos = vec![("mercenario", mercenario as i64), ("ordenante", heroe as i64), ("plaza", plaza as i64)];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, heroe], ..EventoNucleo::nuevo("mercenarios.mudado", t, datos) });
        Ok(vec![])
    }

    /// Traspasa al permanente `mercenario` a la plaza `plaza`, que ha de ser de su Facción: pasa a residir en ella y su contrato, a colgar de ella. Si guardaba la plaza donde residía, su `guardar` pasa a la nueva.
    /// Lo hacen `mudar_mercenario` y, cuando cae la plaza de la que colgaba, el fin del mundo (`vigilar_fines`).
    pub(super) fn trasladar_permanente(&mut self, mercenario: u64, plaza: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let vieja = self.plaza_de_residencia(mercenario);
        let guardaba_la_vieja = c.orden.filter(|o| o.tipo == TipoOrden::Guardar && vieja.is_some_and(|a| o.objetivo == Objetivo::Plaza(a)));
        let (contratante, ambito, cedido_a) = (c.contratante, c.ambito, c.cedido_a);

        if vieja != Some(plaza) {
            self.mudar_de_residencia(mercenario, Some(Residencia::Asentamiento(plaza as u32)));
        }
        self.estado.contratos.contratos.get_mut(&mercenario).expect("lo acabamos de leer").ambito = Ambito::Plaza(plaza);
        // Tanto la plaza de la que colgaba como la nueva cambian su pool.
        self.tocar_contratante(ambito, contratante, cedido_a);
        self.tocar_contratante(Ambito::Plaza(plaza), contratante, cedido_a);
        if let Some(o) = guardaba_la_vieja {
            self.fijar_orden(mercenario, Some(Orden { objetivo: Objetivo::Plaza(plaza), ..o }));
        }
        // Sin orden, el disponible vuelve a su plaza, que ahora es otra.
        self.despertar_mercenario(mercenario);
    }

    /// Quien guardaba la caravana `caravana` deja de hacerlo (lo sacan de ella): su orden de guardarla acaba y vuelve la inicial de su contrato.
    pub(super) fn acabar_guardia_de_caravana(&mut self, mercenario: u64, t: Instante, caravana: u64) {
        let Some(c) = self.estado.contratos.contratos.get(&mercenario) else { return };
        if !c.orden.is_some_and(|o| o.tipo == TipoOrden::Guardar && o.objetivo == Objetivo::Caravana(caravana)) {
            return;
        }
        let inicial = self.inicial_de(c, t);
        self.fijar_orden(mercenario, inicial);
    }

    // ───────────────────────────── El ciclo de la orden ─────────────────────────────

    /// Tras resolverse una batalla (decisión 19 del plan), para cada mercenario que atacó alguno de los objetivos de su orden `atacar`, cumplirla, gane o pierda. Un ataque es una sola vez (decisión 6). Antes
    /// vienen el renombre que da la batalla ([`Nucleo::renombre_de_batalla`], que es lo que explican las órdenes) y la XP de Mando de los comandantes, que es del Séquito: los tres pasos los encadena [`Nucleo::tras_batalla`].
    pub(super) fn cumplir_ataques(&mut self, t: Instante, d: &Desenlace) {
        for &h in d.atacantes {
            let cumple = self.estado.contratos.contratos.get(&h).and_then(|c| c.orden).is_some_and(|o| o.tipo == TipoOrden::Atacar && d.atacados.contains(&o.objetivo));
            if cumple {
                self.cerrar_orden(t, h, Cierre::Cumplida);
            }
        }
    }

    /// Al cerrar cada versión (decisión 18 del plan): las órdenes de las que la transición tocó su objetivo o su Facción pueden haber caducado (§6.3). Una `unirse` cuyo mercenario ya va
    /// dentro lo apunta (`unido`), porque desde entonces salir la hace caducar.
    pub(super) fn vigilar_ordenes(&mut self, t: Instante) {
        let tocadas: Vec<u64> = self.estado.contratos.contratos.values().filter(|c| c.orden.is_some_and(|o| self.tocada(c, &o))).map(|c| c.mercenario).collect();
        for m in tocadas {
            self.vigilar_orden(t, m);
        }
    }

    /// Mira si la orden vigente de `mercenario` ha caducado y, si es una `unirse` y ya va dentro, lo apunta. También la llama el Séquito cuando su comandante cambia de Facción.
    pub(super) fn vigilar_orden(&mut self, t: Instante, mercenario: u64) {
        let c = &self.estado.contratos.contratos[&mercenario];
        let Some(o) = c.orden else { return };
        match self.caducidad_de(c, &o) {
            Some(motivo) => self.cerrar_orden(t, mercenario, Cierre::Caducada(motivo)),
            None if o.tipo == TipoOrden::Unirse && !o.unido && self.va_dentro_de(mercenario, &o.objetivo) => self.fijar_orden(mercenario, Some(Orden { unido: true, ..o })),
            None => {}
        }
    }

    /// Una convocatoria parte y el ejército que nace (`ejercito`) es aquello que acompañaban (§6.3): los contratos de acompañarla y las órdenes `unirse` a ella pasan a ser del ejército,
    /// y las órdenes conservan si el mercenario ya estaba dentro. Solo caducan si la convocatoria se cancela.
    pub(super) fn pasar_a_ejercito(&mut self, convocatoria: u64, ejercito: u64) {
        let (antes, ahora) = (Objetivo::Convocatoria(convocatoria), Objetivo::Ejercito(ejercito));
        let mut cambiados = Vec::new();
        for c in self.estado.contratos.contratos.values_mut() {
            let mut cambia = false;
            if c.objetivo == antes {
                c.objetivo = ahora;
                cambia = true;
            }
            if let Some(o) = c.orden.as_mut().filter(|o| o.objetivo == antes) {
                o.objetivo = ahora;
                cambia = true;
            }
            if cambia {
                cambiados.push((c.mercenario, c.ambito, c.contratante, c.cedido_a));
            }
        }
        if !cambiados.is_empty() {
            self.tocar_objetivo(&ahora);
        }
        for (mercenario, ambito, contratante, cedido_a) in cambiados {
            self.despertar_mercenario(mercenario);
            self.tr.tocar(Clase::Heroe, mercenario);
            self.tocar_contratante(ambito, contratante, cedido_a);
        }
    }

    /// Vence el plazo de la orden de `mercenario` (`atacar`): caduca si el instante sigue siendo el guardado; si la sustituyeron, esta cita es la vieja.
    pub(super) fn vence_orden(&mut self, mercenario: u64, t: Instante) {
        let vence = self.estado.contratos.contratos.get(&mercenario).and_then(|c| c.orden).is_some_and(|o| o.vence == Some(t));
        if vence {
            self.cerrar_orden(t, mercenario, Cierre::Caducada(Caducidad::Plazo));
        }
    }
}

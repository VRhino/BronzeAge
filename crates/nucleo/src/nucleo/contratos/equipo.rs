//! El equipo y el loadout de un mercenario del Séquito que elige su comandante (Mercenarios_Por_Contrato §3.7), personal o cedido.
//!
//! # Qué hace cada orden
//! El comandante pone al mercenario una pieza ([`Nucleo::equipar_a_mercenario`]): una que el mercenario ya tiene en su mochila o una suya, en préstamo; elige su loadout entre las escuadras que
//! el mercenario ya tiene ([`Nucleo::fijar_loadout_de_mercenario`]), y suelta lo que fijó ([`Nucleo::soltar_equipo_de_mercenario`], [`Nucleo::soltar_loadout_de_mercenario`]). Todo con las funciones
//! con que un héroe se equipa y guarda loadouts él mismo (`Equipo::equipar_pieza`, `Heroe::guardar_loadout`), así que valen sus validaciones y sus rechazos.
//!
//! # Lo fijado
//! Cada hueco que pone el comandante y el loadout que elige quedan fijados en `EstadoContratos::fijado`: el mercenario no los cambia ([`Nucleo::rechazo_si_fijado`], desde `guardas`) hasta que el
//! comandante los suelte o acabe el contrato. Lo que no fijó lo sigue eligiendo el mercenario. Una pieza prestada nunca sale del hueco por otra vía: el mercenario no puede quitarla ni cambiarla (con
//! la pieza en su equipo no hay casilla desde la que venderla, forjarla o pasarla a otro héroe), ni un arma nueva que cambie su clase la desplaza.
//!
//! # La devolución
//! Las piezas prestadas vuelven al almacén de objetos del comandante cuando acaba el contrato personal (por cualquier causa) o el cedido vuelve al pool ([`Nucleo::soltar_lo_fijado`]), y cuando
//! las suelta el comandante o las sustituye por otra. Si el almacén está lleno, como con lo que llega sin pedirlo (`objetos::entregar`): a su mochila y, si tampoco cabe, se pierde.

use super::*;
use crate::estado::Dato;
use crate::nucleo::equipo::{rechazo_de_equipo, rechazo_de_inventario};
use crate::nucleo::heroes::rechazo_de_heroe;
use ::mercenarios::{Fijado, PiezaFijada};
use militar::heroe::DatosLoadout;
use objetos::datos::Hueco;
use objetos::{entregar, Destino, Equipo, Inventario, Pieza};

/// El nombre del loadout que crea el comandante cuando el mercenario aún no tiene uno fijado.
const NOMBRE_DEL_LOADOUT: &str = "Séquito";

impl Nucleo {
    // ───────────────────────────── Ayudas ─────────────────────────────

    /// Autoriza al comandante `heroe` y exige que `mercenario` vaya en su Séquito, personal o cedido.
    pub(super) fn exigir_en_su_sequito(&self, p: &Peticion, heroe: u64, mercenario: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        match self.estado.contratos.contratos.get(&mercenario) {
            Some(c) if c.comandante() == Some(heroe) => Ok(()),
            _ => Err(Respuesta::rechazo(rechazos::MERCENARIO_SIN_CONTRATO, "ese mercenario no va en tu Séquito", self.estado.version)),
        }
    }

    /// El comandante y el mercenario están juntos dentro de una plaza, un pueblo o un campamento y ninguno tiene tropa en batalla: lo que pide cambiar el equipo o el loadout del mercenario.
    fn exigir_juntos(&self, heroe: u64, mercenario: u64) -> Result<(), Respuesta> {
        self.lugar_de_equipar(heroe)?;
        self.lugar_de_equipar(mercenario)?;
        let (comandante, merc) = (&self.heroe(heroe).expect("autorizado").heroe, &self.heroe(mercenario).expect("tiene contrato").heroe);
        if comandante.presencia.ubicacion != merc.presencia.ubicacion {
            return Err(Respuesta::rechazo(rechazos::MERCENARIO_NO_JUNTOS, "el equipo y el loadout del mercenario se cambian estando los dos juntos dentro de una plaza, un pueblo o un campamento", self.estado.version));
        }
        Ok(())
    }

    /// Lo fijado de `mercenario` tras un cambio: sin nada fijado no queda entrada.
    fn guardar_fijado(&mut self, mercenario: u64, fijado: Fijado) {
        if fijado == Fijado::default() {
            self.estado.contratos.fijado.remove(&mercenario);
        } else {
            self.estado.contratos.fijado.insert(mercenario, fijado);
        }
    }

    /// El hecho de que el comandante fija o suelta `que` (un hueco del equipo o `loadout`) de `mercenario`; lo oyen los dos.
    fn hecho_de_fijado(&mut self, t: Instante, mercenario: u64, comandante: u64, que: &'static str, fijado: bool, prestada: bool) {
        let datos = vec![("mercenario", mercenario as i64), ("comandante", comandante as i64), ("fijado", i64::from(fijado)), ("prestada", i64::from(prestada))];
        let valores = vec![("que", Dato::Texto(que.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], valores, ..EventoNucleo::nuevo("mercenarios.fijado", t, datos) });
    }

    /// El equipo de `mercenario` cambió: lo oyen él y su comandante.
    fn hecho_de_equipo(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        self.emitir_nombrando(t, "heroe.equipo_cambiado", vec![], vec![comandante], vec![("heroe", mercenario as i64)]);
    }

    /// Una pieza prestada sale del equipo de `mercenario` y vuelve al almacén de objetos de su comandante; si no cabe, a su mochila, y si tampoco, se pierde (`objetos::entregar`, que entrega
    /// primero al inventario que se le da primero: aquí el almacén). El hecho dice adónde fue.
    fn devolver_pieza(&mut self, t: Instante, mercenario: u64, comandante: u64, hueco: Hueco, pieza: Pieza) {
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &mut self.heroe_mut(comandante).heroe;
        // `entregar` nombra el destino por el primer inventario que se le pasa: aquí el almacén va primero, así que `Mochila` es el almacén y `Almacen` la mochila.
        let destino = match entregar(&mut h.almacen_objetos, &mut h.mochila, &mr.objetos, pieza, 1) {
            Ok(Destino::Mochila) => "almacen",
            Ok(Destino::Almacen) => "mochila",
            Ok(Destino::Perdido) | Err(_) => "perdido",
        };
        let datos = vec![("mercenario", mercenario as i64), ("comandante", comandante as i64)];
        let valores = vec![("hueco", Dato::Texto(hueco.id().into())), ("destino", Dato::Texto(destino.into()))];
        self.tr.emitir(&self.estado, EventoNucleo { heroes: vec![mercenario, comandante], valores, ..EventoNucleo::nuevo("mercenarios.prestamo_devuelto", t, datos) });
    }

    /// El comandante de `mercenario`, si va en un Séquito: se toca cuando cambia lo que su `HEROE` enseña del equipo del mercenario.
    pub(in crate::nucleo) fn tocar_comandante_de(&mut self, mercenario: u64) {
        if let Some(comandante) = self.estado.contratos.contratos.get(&mercenario).and_then(Contrato::comandante) {
            self.tr.tocar(Clase::Heroe, comandante);
        }
    }

    // ───────────────────────────── Órdenes del comandante ─────────────────────────────

    /// `equipar_a_mercenario` (§3.7): el comandante, junto al mercenario en una plaza, un pueblo o un campamento y sin tropa de ninguno de los dos en batalla, le pone la pieza de la casilla `casilla` de la
    /// mochila del mercenario o, con `prestada`, de la suya (también el arma: la del mercenario se guarda aparte hasta que acabe el préstamo). Fija el hueco. Lo que el mercenario llevaba va a su mochila, salvo una pieza prestada, que vuelve al comandante. Un
    /// cambio que movería otro hueco fijado se rechaza (`mercenario.fijado`): primero se suelta.
    pub(super) fn equipar_a_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, casilla: u32, prestada: bool) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        self.exigir_juntos(heroe, mercenario)?;
        let v = self.estado.version;
        let rechazo = |(c, m): (&'static str, &'static str)| Respuesta::rechazo(c, m, v);
        let (comandante, merc) = (&self.heroe(heroe).expect("autorizado").heroe, &self.heroe(mercenario).expect("tiene contrato").heroe);
        let mr = self.estado.reglas.economia.militar.clone();
        let (mut equipo, mut mochila, mut mochila_del_comandante) = (merc.equipo.clone(), merc.mochila.clone(), comandante.mochila.clone());
        let de_donde = if prestada { &mut mochila_del_comandante } else { &mut mochila };
        let pieza = de_donde.sacar(casilla, 1).map_err(|e| rechazo(rechazo_de_inventario(e, MOCHILA_LLENA)))?;
        let hueco = Equipo::hueco_de(&mr.objetos, &pieza).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        // La pieza prestada que estaba en ese hueco no va a la mochila del mercenario: vuelve a su dueño.
        let era_prestada = fijado.equipo.get(&hueco) == Some(&PiezaFijada::Prestada);
        let mut devuelta = None;
        if hueco == Hueco::Arma {
            // El arma que sale no va a la mochila: si era prestada vuelve a su dueño y la del mercenario, que estaba aparte, queda libre; si era suya, queda libre ella.
            let vieja = equipo.cambiar_arma(&mut mochila, &mr.objetos, pieza).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
            let propia = if era_prestada {
                devuelta = Some(vieja);
                fijado.arma_propia.take()
            } else {
                Some(vieja)
            };
            if prestada {
                fijado.arma_propia = propia;
            } else if let Some(propia) = propia {
                mochila.meter(&mr.objetos, propia, 1).map_err(|e| rechazo(rechazo_de_inventario(e, MOCHILA_LLENA)))?;
            }
        } else {
            devuelta = if era_prestada { equipo.retirar(hueco) } else { None };
            equipo.equipar_pieza(&mut mochila, &mr.objetos, pieza).map_err(|e| rechazo(rechazo_de_equipo(e)))?;
        }
        if fijado.equipo.keys().any(|&h| h != hueco && equipo.pieza_en(h) != merc.equipo.pieza_en(h)) {
            return Err(Respuesta::rechazo(MERCENARIO_FIJADO, "ese cambio movería otro hueco que tienes fijado: suéltalo antes", v));
        }
        fijado.equipo.insert(hueco, if prestada { PiezaFijada::Prestada } else { PiezaFijada::Suya });

        let m = self.heroe_mut(mercenario);
        (m.heroe.equipo, m.heroe.mochila) = (equipo, mochila);
        self.heroe_mut(heroe).heroe.mochila = mochila_del_comandante;
        self.guardar_fijado(mercenario, fijado);
        if let Some(pieza) = devuelta {
            self.devolver_pieza(t, mercenario, heroe, hueco, pieza);
        }
        self.hecho_de_equipo(t, mercenario, heroe);
        self.hecho_de_fijado(t, mercenario, heroe, hueco.id(), true, prestada);
        Ok(vec![])
    }

    /// `fijar_loadout_de_mercenario` (§3.7): el comandante, junto al mercenario como en `equipar_a_mercenario`, elige el loadout del mercenario entre las escuadras que éste ya tiene y dentro de su Liderazgo, con las reglas de `guardar_loadout`: lo
    /// escribe como el loadout activo del mercenario (el que ya tenía fijado o uno nuevo) y lo fija.
    pub(super) fn fijar_loadout_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, escuadras: &[u64]) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        self.exigir_juntos(heroe, mercenario)?;
        let v = self.estado.version;
        let fijado_antes = self.estado.contratos.fijado.get(&mercenario).and_then(|f| f.loadout);
        let anterior = fijado_antes.and_then(|id| self.heroe(mercenario)?.heroe.loadouts.iter().find(|l| l.id == id));
        if anterior.is_some_and(|l| l.activo && l.escuadras == escuadras) {
            return Err(Respuesta::sin_cambios(v));
        }
        let nombre = anterior.map_or_else(|| NOMBRE_DEL_LOADOUT.to_owned(), |l| l.nombre.clone());
        let datos = DatosLoadout { id: fijado_antes, nombre, escuadras: escuadras.to_vec(), activo: Some(true) };
        let mr = self.estado.reglas.economia.militar.clone();
        let Estado { militar, siguiente_id, .. } = &mut self.estado;
        let h = &mut militar.heroes.get_mut(&mercenario).expect("tiene contrato").heroe;
        let (id, _) = h
            .guardar_loadout(&mr, datos, || {
                *siguiente_id += 1;
                *siguiente_id - 1
            })
            .map_err(|e| {
                let (c, m) = rechazo_de_heroe(e);
                Respuesta::rechazo(c, m, v)
            })?;
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        self.estado.contratos.fijado.entry(mercenario).or_default().loadout = Some(id);
        self.hecho_de_fijado(t, mercenario, heroe, "loadout", true, false);
        Ok(vec![])
    }

    /// `soltar_equipo_de_mercenario` (§3.7): el comandante suelta un hueco que fijó: el mercenario vuelve a elegirlo. Una pieza prestada vuelve a su almacén de objetos y el hueco queda vacío. Soltar lo que
    /// no está fijado no cambia nada.
    pub(super) fn soltar_equipo_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64, hueco: Hueco) -> Result<Vec<u64>, Respuesta> {
        use rechazos::*;
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let v = self.estado.version;
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        let Some(pieza_fijada) = fijado.equipo.remove(&hueco) else { return Err(Respuesta::sin_cambios(v)) };
        let prestada = pieza_fijada == PiezaFijada::Prestada;
        let mr = self.estado.reglas.economia.militar.clone();
        let merc = &self.heroe(mercenario).expect("tiene contrato").heroe;
        let (mut equipo, mut mochila) = (merc.equipo.clone(), merc.mochila.clone());
        let devuelta = if !prestada {
            None
        } else if hueco == Hueco::Arma {
            // Vuelve su arma, y la clase puede sacar armaduras: si fuera una fijada, se rechaza.
            let propia = fijado.arma_propia.take().expect("un arma prestada guarda la del mercenario");
            let vieja = equipo.cambiar_arma(&mut mochila, &mr.objetos, propia).map_err(|e| {
                let (c, m) = rechazo_de_equipo(e);
                Respuesta::rechazo(c, m, v)
            })?;
            if fijado.equipo.keys().any(|&h| equipo.pieza_en(h) != merc.equipo.pieza_en(h)) {
                return Err(Respuesta::rechazo(MERCENARIO_FIJADO, "soltar esa arma movería otro hueco que tienes fijado: suéltalo antes", v));
            }
            Some(vieja)
        } else {
            equipo.retirar(hueco)
        };
        self.guardar_fijado(mercenario, fijado);
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        if let Some(pieza) = devuelta {
            let m = self.heroe_mut(mercenario);
            (m.heroe.equipo, m.heroe.mochila) = (equipo, mochila);
            self.devolver_pieza(t, mercenario, heroe, hueco, pieza);
            self.hecho_de_equipo(t, mercenario, heroe);
        }
        self.hecho_de_fijado(t, mercenario, heroe, hueco.id(), false, prestada);
        Ok(vec![])
    }

    /// `soltar_loadout_de_mercenario` (§3.7): el comandante suelta el loadout que fijó: el mercenario vuelve a elegirlo y el loadout se queda como está. Sin loadout fijado no cambia nada.
    pub(super) fn soltar_loadout_de_mercenario(&mut self, t: Instante, p: &Peticion, heroe: u64, mercenario: u64) -> Result<Vec<u64>, Respuesta> {
        self.exigir_en_su_sequito(p, heroe, mercenario)?;
        let mut fijado = self.estado.contratos.fijado.get(&mercenario).cloned().unwrap_or_default();
        if fijado.loadout.take().is_none() {
            return Err(Respuesta::sin_cambios(self.estado.version));
        }
        self.guardar_fijado(mercenario, fijado);
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, heroe);
        self.hecho_de_fijado(t, mercenario, heroe, "loadout", false, false);
        Ok(vec![])
    }

    // ───────────────────────────── Al acabar ─────────────────────────────

    /// Acaba lo que `comandante` tenía fijado de `mercenario` porque su contrato personal acaba o el cedido vuelve al pool: las piezas prestadas vuelven a su almacén de objetos (también si el
    /// comandante ya no es jugador) y lo fijado deja de estarlo. Sin nada fijado, no hace nada.
    pub(super) fn soltar_lo_fijado(&mut self, t: Instante, mercenario: u64, comandante: u64) {
        let Some(mut fijado) = self.estado.contratos.fijado.remove(&mercenario) else { return };
        let mr = self.estado.reglas.economia.militar.clone();
        let mut devuelto = false;
        // Primero las armaduras prestadas y al final el arma: así la clase de la suya ya se mide contra lo que de verdad le queda puesto.
        for (hueco, _) in fijado.equipo.iter().filter(|(h, p)| **p == PiezaFijada::Prestada && **h != Hueco::Arma) {
            if let Some(pieza) = self.heroe_mut(mercenario).heroe.equipo.retirar(*hueco) {
                self.devolver_pieza(t, mercenario, comandante, *hueco, pieza);
                devuelto = true;
            }
        }
        if let Some(propia) = fijado.arma_propia.take() {
            let m = &mut self.heroe_mut(mercenario).heroe;
            let prestada = match m.equipo.cambiar_arma(&mut m.mochila, &mr.objetos, propia.clone()) {
                Ok(vieja) => vieja,
                Err(_) => {
                    // shortcut: con la mochila llena y una clase que no admite su armadura, esa armadura se pierde; cuando haga falta, que vaya al almacén del mercenario.
                    let mut sobras = Inventario::vacio(16);
                    let vieja = m.equipo.cambiar_arma(&mut sobras, &mr.objetos, propia).expect("era el arma que llevaba");
                    for c in sobras.casillas.into_values() {
                        let _ = m.mochila.meter(&mr.objetos, c.pieza, c.cantidad);
                    }
                    vieja
                }
            };
            self.devolver_pieza(t, mercenario, comandante, Hueco::Arma, prestada);
            devuelto = true;
        }
        if devuelto {
            self.hecho_de_equipo(t, mercenario, comandante);
        }
        self.tr.tocar(Clase::Heroe, mercenario);
        self.tr.tocar(Clase::Heroe, comandante);
    }

    // ───────────────────────────── Lo que el mercenario no cambia ─────────────────────────────

    /// Lo que un mercenario con algo fijado por su comandante no hace por su cuenta (`mercenario.fijado`): quitar o cambiar un hueco fijado (también el arma que sacaría una armadura fijada
    /// porque su clase no la admite), y guardar o borrar el loadout fijado o activar otro. Lo demás lo hace como siempre. Lo llama `rechazo_por_contrato`.
    pub(super) fn rechazo_si_fijado(&self, comando: &Comando) -> Option<Respuesta> {
        let (heroe, mover) = match comando {
            Comando::EquiparObjeto { heroe, .. } | Comando::DesequiparObjeto { heroe, .. } | Comando::GuardarLoadout { heroe, .. } | Comando::BorrarLoadout { heroe, .. } => (*heroe, comando),
            _ => return None,
        };
        let fijado = self.estado.contratos.fijado.get(&heroe)?;
        let h = &self.heroe(heroe)?.heroe;
        let toca = match mover {
            Comando::EquiparObjeto { casilla, .. } => {
                // Se prueba el cambio en copias: si la orden no vale, la rechaza la orden misma.
                let (mut e, mut m) = (h.equipo.clone(), h.mochila.clone());
                e.equipar(&mut m, &self.estado.reglas.economia.militar.objetos, *casilla).is_ok() && fijado.equipo.keys().any(|&k| e.pieza_en(k) != h.equipo.pieza_en(k))
            }
            Comando::DesequiparObjeto { hueco, .. } => fijado.equipo.contains_key(hueco),
            Comando::GuardarLoadout { loadout, activo, .. } => fijado.loadout.is_some() && (*loadout == fijado.loadout || *activo == Some(true)),
            Comando::BorrarLoadout { loadout, .. } => Some(*loadout) == fijado.loadout,
            _ => unreachable!("solo se mira con los comandos de arriba"),
        };
        toca.then(|| Respuesta::rechazo(rechazos::MERCENARIO_FIJADO, "tu comandante tiene eso fijado: no lo cambias hasta que lo suelte o acabe el contrato", self.estado.version))
    }
}

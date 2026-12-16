//! Amigos y bloqueados en el núcleo (Grupos_Y_Chat §3). El estado y la foto son de `crate::social`; la proyección, de `proyeccion::propios`.
//!
//! La amistad es mutua: se pide por nombre y el otro acepta (si los dos se piden, queda hecha). Bloquear rompe la amistad y quita las solicitudes entre los dos. Quien te tiene bloqueado no
//! lo nota: tu solicitud se acepta como la de cualquiera y se queda sin llegar. Ninguna orden emite hechos: lo que cambia llega por el `Heroe` propio de cada uno.

use super::*;
use crate::social::Relaciones;
use militar::heroe::Controlador;

impl Nucleo {
    /// «`a` tiene bloqueado a `b` o `b` a `a`»: lo mira el grupo (invitar, pedir entrar) y lo mirará el chat.
    pub fn bloquea(&self, a: u64, b: u64) -> bool {
        let bloqueado = |de: u64, a_quien: u64| self.estado.social.get(&de).is_some_and(|r| r.bloqueados.contains(&a_quien));
        bloqueado(a, b) || bloqueado(b, a)
    }

    /// Aplica `f` a las relaciones de `h`. Si dice que cambió algo, toca al héroe para que le llegue; el héroe sin ninguna relación no ocupa sitio en el estado.
    fn cambiar_relaciones(&mut self, h: u64, f: impl FnOnce(&mut Relaciones) -> bool) -> bool {
        let r = self.estado.social.entry(h).or_default();
        let cambio = f(r);
        if *r == Relaciones::default() {
            self.estado.social.remove(&h);
        }
        if cambio {
            self.tr.tocar(Clase::Heroe, h);
        }
        cambio
    }

    /// El héroe de jugador de nombre `nombre` (sin distinguir mayúsculas, como el nombre único del héroe).
    // shortcut: solo se encuentra al que eligió nombre al crearse (no al «Héroe N» de por defecto), y se recorre la tabla entera; con un índice por nombre si pesa.
    fn heroe_social(&self, nombre: &str) -> Result<u64, Respuesta> {
        let v = self.estado.version;
        let buscado = nombre.trim().to_lowercase();
        let id = self.estado.militar.nombres.iter().find(|(_, n)| n.to_lowercase() == buscado).map(|(&id, _)| id);
        let id = id.ok_or_else(|| Respuesta::rechazo(rechazos::SOCIAL_HEROE_DESCONOCIDO, format!("no hay ningún héroe llamado «{}»", nombre.trim()), v))?;
        self.exigir_de_jugador(id)?;
        Ok(id)
    }

    /// Rechaza al bot y al héroe que no es de un jugador (el sintético de la administración, el mercenario del motor).
    fn exigir_de_jugador(&self, id: u64) -> Result<(), Respuesta> {
        match self.heroe(id) {
            Some(h) if h.heroe.controlador != Controlador::Bot && !h.sintetico && !h.del_motor() => Ok(()),
            _ => Err(Respuesta::rechazo(rechazos::SOCIAL_ES_BOT, "los bots no entran en lo social", self.estado.version)),
        }
    }

    /// Hace amigos a `a` y a `b`, si ninguno está en el tope.
    fn hacer_amigos(&mut self, a: u64, b: u64) -> Result<(), Respuesta> {
        let tope = self.estado.reglas.economia.social.max_amigos;
        if [a, b].iter().any(|h| self.estado.social.get(h).is_some_and(|r| r.amigos.len() >= tope)) {
            return Err(Respuesta::rechazo(rechazos::SOCIAL_TOPE_AMIGOS, format!("uno de los dos ya tiene {tope} amigos"), self.estado.version));
        }
        self.cambiar_relaciones(a, |r| r.amigos.insert(b));
        self.cambiar_relaciones(b, |r| r.amigos.insert(a));
        Ok(())
    }

    /// Las cinco órdenes de amigos y bloqueados. `Ok(false)`: no cambia nada.
    pub(super) fn ejecutar_social(&mut self, p: &Peticion) -> Result<bool, Respuesta> {
        let v = self.estado.version;
        let reglas = self.estado.reglas.economia.social.clone();
        let (Comando::PedirAmistad { heroe: a, .. } | Comando::ResponderAmistad { heroe: a, .. } | Comando::QuitarAmistad { heroe: a, .. } | Comando::Bloquear { heroe: a, .. } | Comando::Desbloquear { heroe: a, .. }) = p.comando
        else {
            unreachable!("solo se llama con órdenes de amigos y bloqueados")
        };
        self.autorizar_heroe(p, a, true)?;
        self.exigir_de_jugador(a)?;
        match &p.comando {
            Comando::PedirAmistad { nombre, .. } => {
                let b = self.heroe_social(nombre)?;
                if b == a {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_UNO_MISMO, "no puedes ser amigo de ti mismo", v));
                }
                let (tuyas, mias) = (self.estado.social.get(&a).cloned().unwrap_or_default(), self.estado.social.get(&b).cloned().unwrap_or_default());
                if tuyas.bloqueados.contains(&b) {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_BLOQUEADO, "le tienes bloqueado: desbloquéalo antes de pedirle amistad", v));
                }
                if tuyas.amigos.contains(&b) {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_YA_AMIGOS, "ya sois amigos", v));
                }
                if tuyas.recibidas.contains(&b) {
                    self.hacer_amigos(a, b)?;
                    self.cambiar_relaciones(a, |r| r.recibidas.remove(&b));
                    self.cambiar_relaciones(b, |r| r.enviadas.remove(&a));
                    return Ok(true);
                }
                if !tuyas.enviadas.contains(&b) && tuyas.enviadas.len() >= reglas.max_solicitudes {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_TOPE_SOLICITUDES, format!("ya tienes {} solicitudes enviadas", reglas.max_solicitudes), v));
                }
                // Quien te bloqueó, o tiene la bandeja llena, no la recibe; tú la ves enviada igual.
                let llega = !mias.bloqueados.contains(&a) && mias.recibidas.len() < reglas.max_solicitudes;
                let enviada = self.cambiar_relaciones(a, |r| r.enviadas.insert(b));
                let recibida = self.cambiar_relaciones(b, |r| llega && r.recibidas.insert(a));
                Ok(enviada | recibida)
            }
            Comando::ResponderAmistad { de, si, .. } => {
                if !self.estado.social.get(&a).is_some_and(|r| r.recibidas.contains(de)) {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_SIN_SOLICITUD, "ese héroe no te ha pedido amistad", v));
                }
                if *si {
                    self.hacer_amigos(a, *de)?;
                }
                self.cambiar_relaciones(a, |r| r.recibidas.remove(de));
                self.cambiar_relaciones(*de, |r| r.enviadas.remove(&a));
                Ok(true)
            }
            Comando::QuitarAmistad { otro, .. } => {
                let tuyo = self.cambiar_relaciones(a, |r| r.amigos.remove(otro) | r.enviadas.remove(otro));
                let suyo = self.cambiar_relaciones(*otro, |r| r.amigos.remove(&a) | r.recibidas.remove(&a));
                Ok(tuyo | suyo)
            }
            Comando::Bloquear { nombre, .. } => {
                let b = self.heroe_social(nombre)?;
                if b == a {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_UNO_MISMO, "no puedes bloquearte a ti mismo", v));
                }
                if self.estado.social.get(&a).is_some_and(|r| r.bloqueados.contains(&b)) {
                    return Ok(false);
                }
                if self.estado.social.get(&a).is_some_and(|r| r.bloqueados.len() >= reglas.max_bloqueados) {
                    return Err(Respuesta::rechazo(rechazos::SOCIAL_TOPE_BLOQUEADOS, format!("ya tienes {} bloqueados", reglas.max_bloqueados), v));
                }
                self.cambiar_relaciones(a, |r| {
                    r.amigos.remove(&b);
                    r.recibidas.remove(&b);
                    r.enviadas.remove(&b);
                    r.bloqueados.insert(b)
                });
                self.cambiar_relaciones(b, |r| r.amigos.remove(&a) | r.recibidas.remove(&a) | r.enviadas.remove(&a));
                Ok(true)
            }
            Comando::Desbloquear { otro, .. } => Ok(self.cambiar_relaciones(a, |r| r.bloqueados.remove(otro))),
            _ => unreachable!("solo se llama con órdenes de amigos y bloqueados"),
        }
    }
}

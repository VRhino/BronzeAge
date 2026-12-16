//! Los grupos (Grupos_Y_Chat §3): las siete órdenes, sus reglas y salir del grupo al salir del mundo. El estado y su foto son de [`crate::grupos`].
//!
//! Invitar y pedir entrar no tocan nada más que la invitación o la solicitud, que viven `GRUPO.invitacionSegundos` y se miran con `vence` al contestarlas. Las vencidas se podan al
//! final de la siguiente orden de grupo aceptada ([`Nucleo::podar_grupos`]): una orden rechazada no deja rastro, así que no puede podar. Si quien invita no tiene grupo, la invitación
//! lleva el id que tendrá el grupo (el mismo para todas sus invitaciones vivas) y el grupo nace al aceptar el primero.

use super::*;
use crate::estado::{Dato, EventoNucleo};
use crate::grupos::{Grupo, Invitacion, Solicitud};
use asentamiento::datos::{por, UNO};
use combate::ciclo::Batalla;
use combate::resolucion::Lado;

/// Por qué sale alguien del grupo (`grupo.sale.motivo`).
pub(super) const POR_SU_PIE: &str = "propio";
const EXPULSADO: &str = "expulsado";
const FUERA_DEL_MUNDO: &str = "fuera_del_mundo";

impl Nucleo {
    /// Las siete órdenes del grupo.
    pub(super) fn ejecutar_grupos(&mut self, t: Instante, p: &Peticion) -> Result<(), Respuesta> {
        let (Comando::InvitarAGrupo { heroe, .. }
        | Comando::ResponderInvitacionGrupo { heroe, .. }
        | Comando::PedirEntrarEnGrupo { heroe, .. }
        | Comando::ResponderSolicitudGrupo { heroe, .. }
        | Comando::SalirDelGrupo { heroe }
        | Comando::ExpulsarDelGrupo { heroe, .. }
        | Comando::PasarMandoDelGrupo { heroe, .. }) = &p.comando
        else {
            unreachable!("solo se llama con las órdenes del grupo")
        };
        let heroe = *heroe;
        self.autorizar_heroe(p, heroe, false)?;
        if !self.es_de_jugador(heroe) {
            return Err(self.no(rechazos::GRUPO_ES_BOT, "un bot no forma grupos"));
        }
        match &p.comando {
            Comando::InvitarAGrupo { nombre, .. } => self.invitar_a_grupo(t, heroe, nombre)?,
            Comando::ResponderInvitacionGrupo { grupo, si, .. } => self.responder_invitacion(t, heroe, *grupo, *si)?,
            Comando::PedirEntrarEnGrupo { nombre, .. } => self.pedir_entrar_en_grupo(t, heroe, nombre)?,
            Comando::ResponderSolicitudGrupo { solicitante, si, .. } => self.responder_solicitud(t, heroe, *solicitante, *si)?,
            Comando::SalirDelGrupo { .. } => {
                if self.estado.grupos.de_heroe(heroe).is_none() {
                    return Err(self.no(rechazos::GRUPO_NO_EN_GRUPO, "no estás en un grupo"));
                }
                self.sacar_del_grupo(t, heroe, POR_SU_PIE);
            }
            Comando::ExpulsarDelGrupo { miembro, .. } => {
                self.exigir_miembro_al_jefe(heroe, *miembro)?;
                self.sacar_del_grupo(t, *miembro, EXPULSADO);
            }
            Comando::PasarMandoDelGrupo { miembro, .. } => {
                let id = self.exigir_miembro_al_jefe(heroe, *miembro)?;
                self.estado.grupos.grupos.get_mut(&id).expect("existe").jefe = *miembro;
                self.tr.tocar(Clase::Grupo, id);
                self.hecho_de_grupo(t, "grupo.mando", self.miembros_del_grupo(id), vec![("grupo", id as i64), ("heroe", *miembro as i64)], vec![]);
            }
            _ => unreachable!("solo se llama con las órdenes del grupo"),
        }
        self.podar_grupos(t);
        Ok(())
    }

    fn no(&self, codigo: &'static str, texto: &str) -> Respuesta {
        Respuesta::rechazo(codigo, texto, self.estado.version)
    }

    /// Un jugador de verdad: ni un bot, ni un héroe del motor (un mercenario), ni uno de campo del andamiaje.
    pub(crate) fn es_de_jugador(&self, heroe: u64) -> bool {
        self.heroe(heroe).is_some_and(|h| h.heroe.controlador == militar::heroe::Controlador::Humano && !h.del_motor() && !h.sintetico)
    }

    fn miembros_del_grupo(&self, grupo: u64) -> Vec<u64> {
        self.estado.grupos.grupos.get(&grupo).map(|g| g.miembros.clone()).unwrap_or_default()
    }

    /// Si alguno de `miembros` (menos `heroe`) combate en el bando `lado` de la batalla `b`.
    fn companero_en_el_lado(b: &Batalla, miembros: &[u64], heroe: u64, lado: Lado) -> bool {
        miembros.iter().any(|&m| m != heroe && !b.salio(m) && b.lado_de(m) == Some(lado))
    }

    /// Unirse a `b` por `lado` no puede dejar a `heroe` frente a un compañero de grupo que ya combate en ella (`grupo.companero_enfrente`).
    pub(super) fn exigir_sin_companero_enfrente(&self, b: &Batalla, heroe: u64, lado: Lado) -> Result<(), Respuesta> {
        let miembros = self.estado.grupos.de_heroe(heroe).map_or(&[][..], |g| &g.miembros[..]);
        if Self::companero_en_el_lado(b, miembros, heroe, lado.otro()) {
            return Err(self.no(rechazos::GRUPO_COMPANERO_ENFRENTE, "tu compañero de grupo está en el otro bando"));
        }
        Ok(())
    }

    /// Que `nuevo` entre en el grupo de `miembros` no puede dejar a dos en bandos contrarios de una batalla viva (`grupo.companero_enfrente`).
    fn exigir_sin_enfrentados(&self, t: Instante, miembros: &[u64], nuevo: u64) -> Result<(), Respuesta> {
        let enfrente = |b: &Batalla| b.lado_de(nuevo).filter(|_| !b.salio(nuevo)).is_some_and(|l| Self::companero_en_el_lado(b, miembros, nuevo, l.otro()));
        if self.estado.batallas.batallas.values().filter(|b| b.activa(t)).any(enfrente) {
            return Err(self.no(rechazos::GRUPO_COMPANERO_ENFRENTE, "tu compañero de grupo está en el otro bando"));
        }
        Ok(())
    }

    /// No se abre un ataque contra una columna o una caravana donde va un compañero de grupo de quien ataca (`grupo.companero`).
    pub(super) fn exigir_sin_companeros(&self, atacantes: &[u64], defensores: &[u64]) -> Result<(), Respuesta> {
        let juntos = |a: &u64| self.estado.grupos.de_heroe(*a).is_some_and(|g| defensores.iter().any(|d| g.miembros.contains(d)));
        if atacantes.iter().any(juntos) {
            return Err(self.no(rechazos::GRUPO_COMPANERO, "no se ataca a un compañero de grupo"));
        }
        Ok(())
    }

    /// La experiencia `ganada` de `heroe` (o de una escuadra suya) con el bono del grupo: `GRUPO.bonoExperienciaPorCompanero` por cada compañero suyo en `bando`, los del mismo bando de la batalla.
    pub(super) fn con_bono_de_grupo(&self, ganada: Mil, heroe: u64, bando: &[u64]) -> Mil {
        let Some(g) = self.estado.grupos.de_heroe(heroe) else { return ganada };
        let companeros = bando.iter().filter(|&&h| h != heroe && g.miembros.contains(&h)).count() as i64;
        por(ganada, UNO + companeros * self.estado.reglas.economia.grupos.bono_experiencia)
    }

    /// El grupo de `heroe`, que ha de ser su jefe, y `miembro`, que ha de ser otro miembro suyo (expulsar y pasar el mando).
    fn exigir_miembro_al_jefe(&self, heroe: u64, miembro: u64) -> Result<u64, Respuesta> {
        let Some(g) = self.estado.grupos.de_heroe(heroe) else { return Err(self.no(rechazos::GRUPO_NO_EN_GRUPO, "no estás en un grupo")) };
        if g.jefe != heroe {
            return Err(self.no(rechazos::GRUPO_NO_ERES_JEFE, "solo el jefe del grupo lo manda"));
        }
        if miembro == heroe || !g.miembros.contains(&miembro) {
            return Err(self.no(rechazos::GRUPO_NO_EN_GRUPO, "ese héroe no es otro miembro de tu grupo"));
        }
        Ok(g.id)
    }

    /// El héroe de ese nombre, que ha de ser un jugador en el mundo y no haberte bloqueado.
    fn heroe_para_el_grupo(&self, actor: u64, nombre: &str) -> Result<u64, Respuesta> {
        let no_conectado = || self.no(rechazos::GRUPO_NO_CONECTADO, "ese héroe no está conectado");
        let id = self.estado.militar.heroe_por_nombre(nombre).ok_or_else(no_conectado)?;
        if !self.es_de_jugador(id) {
            return Err(self.no(rechazos::GRUPO_ES_BOT, "los bots no entran en grupos"));
        }
        if self.heroe(id).is_some_and(|h| h.heroe.presencia.fuera) {
            return Err(no_conectado());
        }
        if self.bloquea(id, actor) {
            return Err(self.no(rechazos::GRUPO_BLOQUEADO, "ese héroe no está conectado"));
        }
        Ok(id)
    }

    fn invitar_a_grupo(&mut self, t: Instante, heroe: u64, nombre: &str) -> Result<(), Respuesta> {
        let propio = self.estado.grupos.de_heroe(heroe).map(|g| (g.id, g.jefe, g.miembros.len()));
        if let Some((_, jefe, miembros)) = propio {
            if jefe != heroe {
                return Err(self.no(rechazos::GRUPO_NO_ERES_JEFE, "solo el jefe del grupo invita"));
            }
            if miembros >= self.estado.reglas.economia.grupos.maximo {
                return Err(self.no(rechazos::GRUPO_LLENO, "el grupo está lleno"));
            }
        }
        let objetivo = self.heroe_para_el_grupo(heroe, nombre)?;
        if objetivo == heroe || self.estado.grupos.de_heroe(objetivo).is_some() {
            return Err(self.no(rechazos::GRUPO_YA_EN_GRUPO, "ese héroe ya está en un grupo"));
        }
        let vivas = self.estado.grupos.invitaciones.iter().find(|i| i.de == heroe && i.vence > t).map(|i| i.grupo);
        let grupo = match propio.map(|g| g.0).or(vivas) {
            Some(g) => g,
            None => self.nuevo_id(),
        };
        let vence = t + self.estado.reglas.economia.grupos.invitacion;
        let invitaciones = &mut self.estado.grupos.invitaciones;
        invitaciones.retain(|i| !(i.de == heroe && i.para == objetivo));
        invitaciones.push(Invitacion { grupo, de: heroe, para: objetivo, vence });
        self.tr.tocar(Clase::Heroe, objetivo);
        self.hecho_de_grupo(t, "grupo.invitado", vec![heroe, objetivo], vec![("grupo", grupo as i64), ("heroe", objetivo as i64), ("de", heroe as i64), ("vence", vence)], vec![]);
        Ok(())
    }

    fn responder_invitacion(&mut self, t: Instante, heroe: u64, grupo: u64, si: bool) -> Result<(), Respuesta> {
        let Some(inv) = self.estado.grupos.invitaciones.iter().find(|i| i.grupo == grupo && i.para == heroe && i.vence > t).copied() else {
            return Err(self.no(rechazos::GRUPO_INVITACION_CADUCADA, "esa invitación ya no existe"));
        };
        if si {
            if self.estado.grupos.de_heroe(heroe).is_some() {
                return Err(self.no(rechazos::GRUPO_YA_EN_GRUPO, "ya estás en un grupo"));
            }
            match self.estado.grupos.grupos.get(&grupo) {
                Some(g) if g.miembros.len() >= self.estado.reglas.economia.grupos.maximo => return Err(self.no(rechazos::GRUPO_LLENO, "el grupo está lleno")),
                Some(_) => {}
                // El grupo nace ahora: quien invitó sigue sin grupo y sigue en el mundo (si se fue, sus invitaciones se fueron con él).
                None if self.estado.grupos.de_heroe(inv.de).is_some() => return Err(self.no(rechazos::GRUPO_INVITACION_CADUCADA, "quien te invitó ya está en otro grupo")),
                None => {}
            }
            let mut miembros = self.miembros_del_grupo(grupo);
            if miembros.is_empty() {
                miembros.push(inv.de);
            }
            self.exigir_sin_enfrentados(t, &miembros, heroe)?;
        }
        self.estado.grupos.invitaciones.retain(|i| !(i.grupo == grupo && i.para == heroe));
        self.tr.tocar(Clase::Heroe, heroe);
        if si {
            if let std::collections::btree_map::Entry::Vacant(nuevo) = self.estado.grupos.grupos.entry(grupo) {
                nuevo.insert(Grupo { id: grupo, jefe: inv.de, miembros: vec![inv.de] });
                self.tr.tocar(Clase::Heroe, inv.de);
                self.hecho_de_grupo(t, "grupo.creado", vec![inv.de], vec![("grupo", grupo as i64), ("heroe", inv.de as i64)], vec![]);
            }
            self.entrar_en_grupo(t, grupo, heroe);
        }
        Ok(())
    }

    fn pedir_entrar_en_grupo(&mut self, t: Instante, heroe: u64, nombre: &str) -> Result<(), Respuesta> {
        if self.estado.grupos.de_heroe(heroe).is_some() {
            return Err(self.no(rechazos::GRUPO_YA_EN_GRUPO, "ya estás en un grupo"));
        }
        let miembro = self.heroe_para_el_grupo(heroe, nombre)?;
        let Some(g) = self.estado.grupos.de_heroe(miembro) else { return Err(self.no(rechazos::GRUPO_NO_EN_GRUPO, "ese héroe no está en un grupo")) };
        let (id, jefe, miembros) = (g.id, g.jefe, g.miembros.len());
        if miembros >= self.estado.reglas.economia.grupos.maximo {
            return Err(self.no(rechazos::GRUPO_LLENO, "el grupo está lleno"));
        }
        if self.bloquea(jefe, heroe) {
            return Err(self.no(rechazos::GRUPO_BLOQUEADO, "ese héroe no está conectado"));
        }
        let vence = t + self.estado.reglas.economia.grupos.invitacion;
        let solicitudes = &mut self.estado.grupos.solicitudes;
        solicitudes.retain(|s| !(s.grupo == id && s.heroe == heroe));
        solicitudes.push(Solicitud { grupo: id, heroe, vence });
        self.tr.tocar(Clase::Grupo, id);
        self.hecho_de_grupo(t, "grupo.solicitado", vec![heroe, jefe], vec![("grupo", id as i64), ("heroe", heroe as i64), ("vence", vence)], vec![]);
        Ok(())
    }

    fn responder_solicitud(&mut self, t: Instante, heroe: u64, solicitante: u64, si: bool) -> Result<(), Respuesta> {
        let Some(g) = self.estado.grupos.de_heroe(heroe) else { return Err(self.no(rechazos::GRUPO_NO_EN_GRUPO, "no estás en un grupo")) };
        if g.jefe != heroe {
            return Err(self.no(rechazos::GRUPO_NO_ERES_JEFE, "solo el jefe del grupo contesta las solicitudes"));
        }
        let (id, miembros) = (g.id, g.miembros.len());
        if !self.estado.grupos.solicitudes.iter().any(|s| s.grupo == id && s.heroe == solicitante && s.vence > t) {
            return Err(self.no(rechazos::GRUPO_INVITACION_CADUCADA, "esa solicitud ya no existe"));
        }
        if si {
            if self.estado.grupos.de_heroe(solicitante).is_some() {
                return Err(self.no(rechazos::GRUPO_YA_EN_GRUPO, "ese héroe ya está en un grupo"));
            }
            if miembros >= self.estado.reglas.economia.grupos.maximo {
                return Err(self.no(rechazos::GRUPO_LLENO, "el grupo está lleno"));
            }
            self.exigir_sin_enfrentados(t, &self.miembros_del_grupo(id), solicitante)?;
        }
        self.estado.grupos.solicitudes.retain(|s| !(s.grupo == id && s.heroe == solicitante));
        self.tr.tocar(Clase::Grupo, id);
        if si {
            self.entrar_en_grupo(t, id, solicitante);
        }
        Ok(())
    }

    /// `heroe` entra en el grupo `grupo` (que existe): lo que tuviera pendiente deja de valer.
    fn entrar_en_grupo(&mut self, t: Instante, grupo: u64, heroe: u64) {
        let g = &mut self.estado.grupos;
        g.grupos.get_mut(&grupo).expect("existe").miembros.push(heroe);
        g.invitaciones.retain(|i| i.para != heroe);
        g.solicitudes.retain(|s| s.heroe != heroe);
        self.tr.tocar(Clase::Grupo, grupo);
        self.tr.tocar(Clase::Heroe, heroe);
        self.hecho_de_grupo(t, "grupo.entra", self.miembros_del_grupo(grupo), vec![("grupo", grupo as i64), ("heroe", heroe as i64)], vec![]);
    }

    /// `heroe` deja su grupo por `motivo`: si el grupo se queda en uno, se deshace; si era el jefe, el mando pasa al miembro más antiguo. Lo que invitó deja de valer.
    pub(super) fn sacar_del_grupo(&mut self, t: Instante, heroe: u64, motivo: &'static str) {
        let Some(g) = self.estado.grupos.de_heroe(heroe) else { return };
        let (id, oyen) = (g.id, g.miembros.clone());
        let restantes: Vec<u64> = oyen.iter().copied().filter(|&m| m != heroe).collect();
        self.estado.grupos.invitaciones.retain(|i| i.de != heroe);
        self.tr.tocar(Clase::Heroe, heroe);
        self.tr.tocar(Clase::Grupo, id);
        self.hecho_de_grupo(t, "grupo.sale", oyen, vec![("grupo", id as i64), ("heroe", heroe as i64)], vec![("motivo", Dato::Texto(motivo.into()))]);
        if restantes.len() < 2 {
            self.estado.grupos.grupos.remove(&id);
            self.estado.grupos.invitaciones.retain(|i| i.grupo != id);
            self.estado.grupos.solicitudes.retain(|s| s.grupo != id);
            self.tr.tocar_todos(Clase::Heroe, restantes.iter().copied());
            self.hecho_de_grupo(t, "grupo.deshecho", restantes, vec![("grupo", id as i64)], vec![]);
            return;
        }
        let g = self.estado.grupos.grupos.get_mut(&id).expect("existe");
        g.miembros = restantes.clone();
        if g.jefe == heroe {
            g.jefe = restantes[0];
            self.hecho_de_grupo(t, "grupo.mando", restantes.clone(), vec![("grupo", id as i64), ("heroe", restantes[0] as i64)], vec![]);
        }
    }

    /// Salir del mundo es salir del grupo, y sus invitaciones y solicitudes pendientes, las que hizo y las que recibió, dejan de valer (`heroe.sale_del_mundo`).
    pub(super) fn salir_del_grupo_al_irse(&mut self, t: Instante, heroe: u64) {
        self.sacar_del_grupo(t, heroe, FUERA_DEL_MUNDO);
        let g = &mut self.estado.grupos;
        let (invitaciones, solicitudes) = (g.invitaciones.len(), g.solicitudes.len());
        g.invitaciones.retain(|i| i.de != heroe && i.para != heroe);
        let propias: Vec<u64> = g.solicitudes.iter().filter(|s| s.heroe == heroe).map(|s| s.grupo).collect();
        g.solicitudes.retain(|s| s.heroe != heroe);
        if invitaciones != g.invitaciones.len() || solicitudes != g.solicitudes.len() {
            self.tr.tocar(Clase::Heroe, heroe);
            self.tr.tocar_todos(Clase::Grupo, propias);
        }
    }

    /// Quita las invitaciones y solicitudes vencidas y toca a quien las veía.
    fn podar_grupos(&mut self, t: Instante) {
        let g = &mut self.estado.grupos;
        let heroes: Vec<u64> = g.invitaciones.iter().filter(|i| i.vence <= t).map(|i| i.para).collect();
        let grupos: Vec<u64> = g.solicitudes.iter().filter(|s| s.vence <= t).map(|s| s.grupo).collect();
        g.invitaciones.retain(|i| i.vence > t);
        g.solicitudes.retain(|s| s.vence > t);
        self.tr.tocar_todos(Clase::Heroe, heroes);
        self.tr.tocar_todos(Clase::Grupo, grupos);
    }

    /// El grupo viaja en el `HEROE` de cada miembro y dice dónde está cada uno: lo que toca a un miembro toca a su grupo. Se mira al cerrar cada versión.
    // shortcut: busca el grupo de cada héroe tocado recorriendo los grupos; un índice héroe → grupo cuando haya miles.
    pub(super) fn tocar_grupos(&mut self) {
        if self.estado.grupos.grupos.is_empty() {
            return;
        }
        let tocados = self.tr.tocados.de(Clase::Heroe).to_vec();
        let grupos: Vec<u64> = tocados.into_iter().filter_map(|h| self.estado.grupos.de_heroe(h).map(|g| g.id)).collect();
        self.tr.tocar_todos(Clase::Grupo, grupos);
    }

    /// Un hecho del grupo: lo oyen `oyen`.
    fn hecho_de_grupo(&mut self, t: Instante, codigo: &'static str, oyen: Vec<u64>, datos: Vec<(&'static str, i64)>, valores: Vec<(&'static str, Dato)>) {
        self.tr.emitir(&self.estado, EventoNucleo { heroes: oyen, valores, ..EventoNucleo::nuevo(codigo, t, datos) });
    }
}

mod asalto;
mod brechas;
mod campamento;
mod finales;
mod plantar;
#[cfg(test)]
#[macro_use]
mod pruebas;
mod salidas;
mod turno;

use super::*;
use crate::estado_cercos::{entidad_cerco, Cerco};
use militar::escuadra::Contenedor;
use militar::presencia::Ubicacion;

impl Nucleo {
    pub(super) fn ejecutar_cerco(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::PlantarCerco { .. } | Comando::LevantarCerco { .. } => self.ejecutar_plantar(t, p),
            Comando::GuarnecerCerco { .. } | Comando::RetirarDeCerco { .. } | Comando::DepositarEnCerco { .. } | Comando::RepostarEnCerco { .. } => self.ejecutar_campamento(t, p),
            Comando::FijarHoraDeAsalto { .. } | Comando::AjustarHora { .. } => self.ejecutar_turno(t, p),
            Comando::AbrirAsalto { .. } => self.ejecutar_asalto(t, p),
            Comando::ElegirFinDeCerco { .. } => self.ejecutar_finales(t, p),
            Comando::RepararBrecha { .. } => self.ejecutar_brechas(t, p),
            _ => unreachable!("solo se llama con órdenes del cerco"),
        }
    }

    pub(super) fn sincronizar_cercos(&mut self, plaza: u64, t: Instante) {
        self.reconciliar_cercos(plaza, t);
        self.alimentar_cercos(plaza, t);
        self.mirar_brechas(plaza, t);
        if let Some(defensor) = self.estado.asentamientos.get(&plaza).map(|a| a.faccion) {
            self.cerrar_turno(defensor, t);
        }
        self.mirar_asaltos(plaza, t);
        self.mirar_elecciones(plaza, t);
    }

    pub fn cerco(&self, id: u64) -> Option<&Cerco> {
        self.estado.cercos.cercos.get(&id)
    }

    pub fn cercos_de(&self, plaza: u64) -> impl Iterator<Item = &Cerco> {
        self.estado.cercos.cercos.values().filter(move |c| c.plaza == plaza)
    }

    pub fn cercos_contra(&self, faccion: u32) -> impl Iterator<Item = &Cerco> {
        self.estado.cercos.cercos.values().filter(move |c| c.defensor == faccion)
    }

    pub(super) fn cerco_o_rechazo(&self, id: u64) -> Result<&Cerco, Respuesta> {
        self.cerco(id).ok_or_else(|| Respuesta::rechazo(rechazos::CERCO_DESCONOCIDO, ids::cerco(id), self.estado.version))
    }

    pub fn cerco_mut(&mut self, id: u64) -> Option<&mut Cerco> {
        let cerco = self.estado.cercos.cercos.get_mut(&id)?;
        self.tr.tocar(Clase::Cerco, id);
        Some(cerco)
    }

    pub fn asalto_inminente(&self, plaza: u64, t: Instante) -> bool {
        let bloqueo = self.estado.reglas.economia.combate.cerco.bloqueo;
        self.cercos_de(plaza).any(|c| c.batalla.is_none() && c.cita.is_some_and(|cita| t >= cita.en - bloqueo))
    }

    pub fn poner_cerco(&mut self, t: Instante, cerco: Cerco) {
        let entidad = entidad_cerco(cerco.id);
        self.espacio.rejilla.apuntar_con_huella(entidad, self.estado.generaciones.actual(entidad), &::encuentros::plan_quieto(cerco.posicion, t, 0), 0);
        let datos = vec![("cerco", cerco.id as i64), ("plaza", cerco.plaza as i64), ("faccionAtacante", i64::from(cerco.atacante)), ("faccionDefensora", i64::from(cerco.defensor)), ("lider", cerco.lider as i64)];
        self.tr.tocar(Clase::Cerco, cerco.id);
        self.avisar_de_cerco(t, "cerco.plantado", &cerco, datos);
        self.estado.cercos.cercos.insert(cerco.id, cerco);
    }

    pub fn desmontar_cerco(&mut self, t: Instante, id: u64, motivo: i64) -> Cerco {
        let cerco = self.estado.cercos.cercos.get(&id).expect("se desmonta un cerco puesto").clone();
        self.vaciar_lugar(t, Ubicacion::Cerco(id), cerco.posicion, cerco.plaza, super::dentro::MOTIVO_DESTRUIDO);
        self.liberar_guarnicion_de_jugadores(Contenedor::Cerco(id), false);
        self.estado.cercos.cercos.remove(&id);
        self.apartar(entidad_cerco(id));
        self.tr.tocar(Clase::Cerco, id);
        let datos = vec![("cerco", id as i64), ("plaza", cerco.plaza as i64), ("faccionAtacante", i64::from(cerco.atacante)), ("faccionDefensora", i64::from(cerco.defensor)), ("motivo", motivo)];
        self.avisar_de_cerco(t, "cerco.acabado", &cerco, datos);
        cerco
    }

    fn avisar_de_cerco(&mut self, t: Instante, codigo: &'static str, cerco: &Cerco, datos: Vec<(&'static str, i64)>) {
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![cerco.plaza], punto: Some(cerco.posicion), facciones: vec![cerco.atacante, cerco.defensor], ..EventoNucleo::nuevo(codigo, t, datos) });
    }
}

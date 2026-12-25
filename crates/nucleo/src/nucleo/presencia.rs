use super::*;
use crate::estado_ausencia::AvisoGuardado;
use crate::proyeccion::{audiencia::principal, eventos::evento_dominio};
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use prost::Message;

impl Nucleo {
    pub fn ultima_conexion(&self, heroe: u64) -> Option<Instante> {
        self.heroe(heroe).map(|h| h.heroe.presencia.fuera_desde.unwrap_or(self.estado.ahora))
    }

    pub fn conectado_en(&self, heroe: u64, plazo: Mil) -> bool {
        self.ultima_conexion(heroe).is_some_and(|u| self.estado.ahora - u <= plazo)
    }

    pub(super) fn sacar_del_mundo(&mut self, t: Instante, heroe: u64, punto: Punto) {
        let presencia = &mut self.heroe_mut(heroe).heroe.presencia;
        let estaba = presencia.fuera();
        presencia.salir_del_mundo(punto, t);
        if !estaba {
            self.cambia_presencia(t, heroe, false);
        }
    }

    pub(super) fn cambia_presencia(&mut self, t: Instante, heroe: u64, dentro: bool) {
        if dentro {
            self.correr_medalla(t, heroe);
        } else {
            self.parar_medalla(t, heroe);
            if let Some(b) = self.estado.ausencia.buzones.get_mut(&heroe) {
                b.avisos.retain(|a| a.version > b.desde);
            }
        }
        self.ausencia_al_cambiar_de_presencia(t, heroe, dentro);
    }

    pub(super) fn abrir_buzon(&mut self, heroe: u64) {
        if self.heroe(heroe).is_some_and(|h| h.heroe.controlador == Controlador::Humano) {
            self.estado.ausencia.buzones.entry(heroe).or_default().desde = self.estado.version;
        }
    }

    pub fn avisos_de_su_ausencia(&self, heroe: u64) -> &[AvisoGuardado] {
        self.estado.ausencia.buzones.get(&heroe).map_or(&[], |b| &b.avisos)
    }

    pub(super) fn guardar_para_los_ausentes(&mut self, v: u64, hechos: &[EventoNucleo]) {
        if hechos.is_empty() {
            return;
        }
        let por_codigo = self.estado.reglas.economia.militar.presencia.avisos_por_codigo;
        let mut buzones = std::mem::take(&mut self.estado.ausencia.buzones);
        for (&heroe, buzon) in &mut buzones {
            for ev in hechos.iter().filter(|ev| self.oye_ausente(heroe, ev)) {
                buzon.guardar(AvisoGuardado { version: v, codigo: ev.codigo.to_string(), datos: evento_dominio(self, ev, v).encode_to_vec() }, por_codigo);
            }
        }
        self.estado.ausencia.buzones = buzones;
    }

    fn oye_ausente(&self, heroe: u64, ev: &EventoNucleo) -> bool {
        let Some(h) = self.heroe(heroe).filter(|h| h.heroe.presencia.ausente()) else { return false };
        let suyo = |x: &u64| self.heroe(*x).and_then(|x| principal(&self.estado, x)) == Some(heroe);
        let dentro = matches!(h.heroe.presencia.ubicacion, Ubicacion::Asentamiento(p) if ev.asentamientos.contains(&u64::from(p)));
        dentro || ev.heroes.iter().any(suyo) || h.faccion.is_some_and(|f| ev.facciones.contains(&f))
    }
}

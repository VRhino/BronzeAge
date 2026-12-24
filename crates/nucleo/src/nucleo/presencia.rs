use super::*;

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
        }
        self.ausencia_al_cambiar_de_presencia(t, heroe, dentro);
    }
}

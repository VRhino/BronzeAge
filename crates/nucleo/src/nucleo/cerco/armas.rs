use super::*;
use asentamiento::Recurso;
use base::Mil;
use combate::cerco::Arma;

impl Nucleo {
    pub(super) fn armar_en_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64, arma: Arma) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        self.exigir_mando(heroe, self.cerco_o_rechazo(cerco)?)?;
        self.columna_en_cerco(p, t, heroe, cerco)?;
        let c = self.cerco(cerco).expect("existe");
        self.admite_arma(c, arma).map_err(|(codigo, m)| rechazo(codigo, m))?;
        if c.armando.is_some() {
            return Err(rechazo(rechazos::CERCO_YA_SE_ARMA, "el campamento ya está armando otra: se arma una cada vez"));
        }
        let regla = &self.estado.reglas.economia.combate.cerco.armas[arma as usize];
        let (madera, lista_en) = (regla.madera, t + regla.obra);
        if c.almacen.get(&Recurso::Madera).copied().unwrap_or(0) < madera {
            return Err(rechazo(rechazos::CERCO_SIN_MATERIALES, "el almacén del campamento no tiene la madera que cuesta esa arma"));
        }
        let c = self.cerco_mut(cerco).expect("existe");
        *c.almacen.get_mut(&Recurso::Madera).expect("tiene lo que cuesta") -= madera;
        c.almacen.retain(|_, n| *n > 0);
        c.armando = Some((arma, lista_en));
        Ok(vec![])
    }

    fn admite_arma(&self, c: &Cerco, arma: Arma) -> Result<(), (&'static str, &'static str)> {
        let regla = &self.estado.reglas.economia.combate.cerco.armas[arma as usize];
        if c.cita.is_some_and(|x| x.fase > 0) {
            return Err((rechazos::CERCO_EN_ASALTO, "la muralla ya se asaltó: en el Interior no se usan armas de asedio"));
        }
        if !self.estado.tiene_tecnologia(c.atacante, &regla.tecnologia) {
            return Err((rechazos::CERCO_SIN_TECNOLOGIA, "la Facción que cerca no tiene la tecnología de esa arma"));
        }
        if !self.recintos_en_pie(c.plaza).iter().any(|r| r.nivel >= regla.muralla_minima) {
            return Err((rechazos::CERCO_ARMA_NO_SIRVE, "esa arma no sirve contra lo que protege a la ciudad"));
        }
        let hay = c.armas[arma as usize] + u32::from(c.armando.is_some_and(|(a, _)| a == arma));
        if regla.tope.is_some_and(|tope| hay >= tope) {
            return Err((rechazos::CERCO_ARMAS_AL_MAXIMO, "el campamento ya tiene todas las armas de esa clase que admite"));
        }
        Ok(())
    }

    pub(in crate::nucleo) fn madera_de_la_mejor_arma(&self, c: &Cerco) -> Mil {
        let armas = &self.estado.reglas.economia.combate.cerco.armas;
        Arma::TODAS.into_iter().filter(|&a| self.admite_arma(c, a).is_ok()).map(|a| armas[a as usize].madera).max().unwrap_or(0)
    }

    pub(super) fn mirar_armas(&mut self, plaza: u64, t: Instante) {
        let listas: Vec<(u64, Arma)> = self.cercos_de(plaza).filter_map(|c| c.armando.filter(|x| t >= x.1).map(|x| (c.id, x.0))).collect();
        for (id, arma) in listas {
            let c = self.cerco_mut(id).expect("recién listado");
            c.armando = None;
            c.armas[arma as usize] += 1;
            let atacante = c.atacante;
            let (datos, valores) = (vec![("cerco", id as i64), ("plaza", plaza as i64)], vec![("arma", Dato::Texto(arma.nombre().into()))]);
            self.tr.emitir(&self.estado, EventoNucleo { facciones: vec![atacante], valores, ..EventoNucleo::nuevo("cerco.arma_lista", t, datos) });
        }
    }

    pub(super) fn perder_un_arma(&mut self, cerco: u64) -> Option<Arma> {
        let armas = &self.estado.reglas.economia.combate.cerco.armas;
        let madera = Arma::TODAS.map(|a| armas[a as usize].madera);
        let c = self.cerco_mut(cerco)?;
        if let Some((arma, _)) = c.armando.take() {
            return Some(arma);
        }
        let arma = Arma::TODAS.into_iter().filter(|&a| c.armas[a as usize] > 0).max_by_key(|&a| madera[a as usize])?;
        c.armas[arma as usize] -= 1;
        Some(arma)
    }
}

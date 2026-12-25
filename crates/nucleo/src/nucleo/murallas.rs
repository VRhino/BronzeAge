use super::*;
use crate::comando::rechazos::*;
use asentamiento::asentamiento::Evento as EventoEco;
use asentamiento::recintos::{self, ErrorRecinto, Recinto};
use asentamiento::{Cargo, Costo};
use combate::asedio;
use trazado::{edificios_extramuros, interior_de, trazar_recinto, CeldaMuro, Ciudad, ErrorMuralla, Trazo};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presupuesto {
    pub nivel: u8,
    pub trazo: Trazo,
    pub coste: Costo,
    pub extramuros: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecintoEnPie {
    pub id: u32,
    pub nivel: u8,
    pub celdas: Vec<CeldaMuro>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPresupuesto {
    SinPlaza,
    NivelInexistente,
    Trazo(ErrorMuralla),
}

fn extramuros_de(ciudad: &Ciudad, recinto: &Recinto) -> usize {
    interior_de(ciudad, &recinto.celdas).map_or(0, |i| edificios_extramuros(ciudad, &i))
}

fn rechazo_de_recinto(e: ErrorRecinto) -> (&'static str, String) {
    match e {
        ErrorRecinto::NivelInexistente => (MURALLAS_NIVEL_INEXISTENTE, "no existe ese nivel de recinto (1 empalizada, 2 muro de piedra, 3 muralla con adarve)".into()),
        ErrorRecinto::NivelDePlaza { necesario, actual } => (MURALLAS_NIVEL_DE_PLAZA, format!("ese recinto pide una plaza de nivel {necesario} y esta es de nivel {actual}")),
        ErrorRecinto::NivelInferior { actual } => (MURALLAS_NIVEL_INFERIOR, format!("la muralla ya es de nivel {actual}: se amplía de ese nivel o de otro mejor")),
        ErrorRecinto::EnObra => (MURALLAS_EN_OBRA, "la muralla está en obra (sin cerrar, mejorándose, ampliándose, con una brecha o dañada por una conquista): hay que terminarla antes".into()),
        ErrorRecinto::Arrabal { extramuros, minimo } => (MURALLAS_ARRABAL, format!("ampliar exige {minimo} edificios fuera del recinto y solo hay {extramuros}")),
        ErrorRecinto::NoExiste => (MURALLAS_RECINTO_DESCONOCIDO, "la plaza no tiene ese recinto".into()),
        ErrorRecinto::Incompleto => (MURALLAS_INCOMPLETO, "el recinto no está completo: primero se cierra el anillo".into()),
        ErrorRecinto::YaMejorando => (MURALLAS_YA_MEJORANDO, "el recinto ya se está mejorando".into()),
        ErrorRecinto::EnElMaximo => (MURALLAS_EN_EL_MAXIMO, "el recinto ya está en su nivel máximo".into()),
        ErrorRecinto::YaCerrado => (MURALLAS_YA_CERRADO, "un recinto que alguna vez estuvo completo no se abandona".into()),
    }
}

fn rechazo_de_trazo(e: ErrorMuralla) -> (&'static str, String) {
    match e {
        ErrorMuralla::SinCentroUrbano => (MURALLAS_SIN_CENTRO_URBANO, "la plaza no tiene Centro Urbano que amurallar".into()),
        ErrorMuralla::NoSePuedeCerrar => (MURALLAS_NO_SE_PUEDE_CERRAR, "no hay trazo válido: el anillo no se puede cerrar en esta ciudad".into()),
        ErrorMuralla::FueraDeVentana => (MURALLAS_FUERA_DE_LA_VENTANA, "el anillo no cabe en la ventana de la ciudad".into()),
    }
}

impl Nucleo {
    pub fn presupuesto_de_recinto(&self, plaza: u64, nivel: u8) -> Result<Presupuesto, ErrorPresupuesto> {
        let a = self.estado.asentamientos.get(&plaza).ok_or(ErrorPresupuesto::SinPlaza)?;
        let m = &self.estado.reglas.economia.datos.muralla;
        if !m.existe(nivel) {
            return Err(ErrorPresupuesto::NivelInexistente);
        }
        let ciudad = a.urbe.ciudad();
        let trazo = trazar_recinto(ciudad, &m.parametros_de_trazo(), nivel).map_err(ErrorPresupuesto::Trazo)?;
        let anterior = a.economia.recintos.last();
        Ok(Presupuesto {
            nivel,
            coste: a.economia.coste_de_muralla(&self.estado.reglas.economia.datos, recintos::coste_de_recinto(m, &a.economia.recintos, &trazo.celdas, nivel)),
            extramuros: anterior.map_or(0, |r| extramuros_de(ciudad, r)),
            trazo,
        })
    }

    pub fn multiplicador_de_plaza(&self, plaza: u64) -> i64 {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return asedio::SIN_RECINTO };
        let referencia = recintos::de_referencia(&a.economia.recintos);
        let en_pie = |b: &crate::estado_cercos::Brecha| referencia.filter(|r| r.id == b.recinto).map_or(0, |r| (b.celdas as usize).min(r.levantadas().saturating_sub(b.desde as usize)));
        let mut caidas: usize = self.brechas_abiertas(plaza).iter().map(en_pie).sum();
        if self.puerta_abierta(plaza) {
            caidas += self.estado.reglas.economia.combate.cerco.brecha_celdas as usize;
        }
        recintos::multiplicador_con_caidas(&self.estado.reglas.economia.datos.muralla, &a.economia.recintos, caidas)
    }

    pub fn recintos_en_pie(&self, plaza: u64) -> Vec<RecintoEnPie> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return vec![] };
        let rs = &a.economia.recintos;
        let en_pie = rs.iter().enumerate().map(|(k, r)| RecintoEnPie { id: r.id, nivel: r.nivel, celdas: recintos::sin_repetir(&rs[..k], &r.celdas[..r.levantadas()]).collect() });
        en_pie.filter(|r| !r.celdas.is_empty()).collect()
    }

    pub(super) fn celdas_por_levantar(&self, plaza: u64) -> Vec<CeldaMuro> {
        let rs = &self.estado.asentamientos[&plaza].economia.recintos;
        rs.iter().enumerate().flat_map(|(k, r)| recintos::sin_repetir(&rs[..k], &r.celdas[r.levantadas()..])).collect()
    }

    pub(super) fn sincronizar_recintos(&mut self, id: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&id) else { return };
        let proyeccion = recintos::proyeccion(&a.economia.recintos);
        if a.urbe.ciudad().recintos() != proyeccion {
            a.urbe.set_recintos(proyeccion);
        }
        if let Some(x) = self.estado.cercos.plazas.get_mut(&id) {
            x.brechas.retain(|b| a.economia.recintos.iter().any(|r| r.id == b.recinto));
        }
    }

    pub(super) fn ejecutar_murallas(&mut self, t: Instante, p: &Peticion) -> Result<Option<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let (Comando::ComprometerRecinto { asentamiento, .. } | Comando::MejorarRecinto { asentamiento, .. } | Comando::AbandonarRecinto { asentamiento, .. }) = &p.comando else {
            unreachable!("solo se llama con órdenes de murallas")
        };
        let id = *asentamiento;
        if !self.estado.asentamientos.contains_key(&id) {
            return Err(rechazo(ASENTAMIENTO_DESCONOCIDO, ids::asentamiento(id)));
        }
        self.autorizar_en_plaza(p, id, None)?;
        let plaza = &self.estado.asentamientos[&id];
        let datos = self.estado.reglas.economia.datos.clone();
        let de_recinto = |e: ErrorRecinto| {
            let (c, m) = rechazo_de_recinto(e);
            rechazo(c, m)
        };
        let con_cargo = |cargo: Cargo| match cargo {
            Cargo::Gobernador | Cargo::MaestroObras => Ok(()),
            _ => Err(rechazo(MURALLAS_SIN_CARGO, "solo el Gobernador o el Maestro de Obras encargan o mejoran una muralla".into())),
        };
        let mut sucesos: Vec<EventoEco> = vec![];
        let mut creada = None;
        let con_obra = match &p.comando {
            Comando::ComprometerRecinto { cargo, nivel, .. } => {
                con_cargo(*cargo)?;
                let eco = &plaza.economia;
                let anterior = eco.comprobar_comprometer(&datos, *nivel).map_err(de_recinto)?;
                if !self.brechas_abiertas(id).is_empty() {
                    return Err(de_recinto(ErrorRecinto::EnObra));
                }
                let ciudad = plaza.urbe.ciudad();
                if let Some(ant) = anterior {
                    datos.muralla.arrabal_suficiente(extramuros_de(ciudad, ant)).map_err(de_recinto)?;
                }
                let trazo = trazar_recinto(ciudad, &datos.muralla.parametros_de_trazo(), *nivel).map_err(|e| {
                    let (c, m) = rechazo_de_trazo(e);
                    rechazo(c, m)
                })?;
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                creada = Some(eco.comprometer_recinto(t, *nivel, trazo.celdas, trazo.red_de_puertas, trazo.tras_pieza, &mut sucesos) as u64);
                true
            }
            Comando::MejorarRecinto { cargo, recinto, .. } => {
                con_cargo(*cargo)?;
                plaza.economia.comprobar_mejora(&datos, *recinto).map_err(de_recinto)?;
                self.estado.asentamientos.get_mut(&id).expect("existe").economia.iniciar_mejora(*recinto, &mut sucesos);
                true
            }
            Comando::AbandonarRecinto { recinto, .. } => {
                let eco = &mut self.estado.asentamientos.get_mut(&id).expect("existe").economia;
                eco.abandonar_recinto(*recinto, &mut sucesos).map_err(de_recinto)?;
                false
            }
            _ => unreachable!("solo se llama con órdenes de murallas"),
        };
        if con_obra {
            sucesos.extend(self.con_exterior(id, t, |eco, x| {
                let mut ev = vec![];
                eco.levantar_recintos(t, x, &mut ev);
                ev
            })
            .expect("la plaza existe y hay mundo"));
        }
        self.anotar_sucesos(id, t, &sucesos);
        self.tr.tocar(Clase::Asentamiento, id);
        Ok(creada)
    }
}

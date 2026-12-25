use super::*;
use crate::estado::{SucesoMilitar, PRIO_LLEGADA};
use crate::estado_militar::entidad_peticion_de_convocatoria;
use crate::comando::CaravanaAlPartir;
use crate::nucleo::salidas::{Destino, Reservas};
use ::mercenarios::Objetivo;
use asentamiento::Recurso;
use militar::columna::TipoColumna;
use militar::convocatoria::{lugar_de, Aspirante, Convocatoria, ErrorConvocatoria, ErrorPartir, Lugar, Seleccion, Union};

fn rechazo_de_convocatoria(e: ErrorConvocatoria) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorConvocatoria::FueraDeUnLugar => (CONVOCATORIA_FUERA_DE_UN_LUGAR, "se convoca desde dentro de una plaza o de un campamento"),
        ErrorConvocatoria::SinFaccion => (CONVOCATORIA_SIN_FACCION, "sin Facción no hay compañeros con quienes formar un ejército"),
        ErrorConvocatoria::YaEnConvocatoria => (CONVOCATORIA_YA_EN_ELLA, "ya vas en una convocatoria"),
        ErrorConvocatoria::PoliticaInvalida => (CONVOCATORIA_POLITICA_INVALIDA, "la política de una convocatoria es aceptar o preguntar"),
        ErrorConvocatoria::OtroLugar => (CONVOCATORIA_OTRO_LUGAR, "solo se une quien está dentro del mismo lugar"),
        ErrorConvocatoria::OtraFaccion => (CONVOCATORIA_OTRA_FACCION, "un ejército lo componen ciudadanos de una sola Facción"),
        ErrorConvocatoria::NoEstas => (CONVOCATORIA_NO_ESTAS, "no vas en esa convocatoria"),
        ErrorConvocatoria::ElLiderCancela => (CONVOCATORIA_EL_LIDER_CANCELA, "el Líder no se separa de su ejército: lo cancela"),
        ErrorConvocatoria::SoloElLider => (CONVOCATORIA_SOLO_EL_LIDER, "solo el Líder puede hacerlo"),
        ErrorConvocatoria::NoHayPeticion => (CONVOCATORIA_NO_HAY_PETICION, "no hay una petición de ese héroe"),
        ErrorConvocatoria::PeticionCaducada => (CONVOCATORIA_PETICION_CADUCADA, "la petición caducó: el silencio vale como un no"),
    }
}

impl Nucleo {
    fn lineas_de(carga: &comercio::Carga) -> Vec<(Recurso, Mil)> {
        carga.iter().map(|(&r, &n)| (r, n)).collect()
    }

    fn plazas_del_lugar(lugar: Lugar) -> Vec<u64> {
        match lugar {
            Lugar::Asentamiento(a) => vec![a as u64],
            Lugar::Campamento(_) => vec![],
        }
    }

    fn hecho_de_convocatoria(&mut self, t: Instante, codigo: &'static str, (faccion, lugar): (u32, Lugar), mut datos: Vec<(&'static str, i64)>) {
        if let Lugar::Campamento(c) = lugar {
            datos.push(("campamento", c as i64));
        }
        let asentamientos = Self::plazas_del_lugar(lugar);
        let punto = asentamientos.first().and_then(|p| self.estado.asentamientos.get(p)).map(|a| a.posicion);
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos, punto, facciones: vec![faccion], ..EventoNucleo::nuevo(codigo, t, datos) });
    }

    fn lugar_del_heroe(&self, heroe: u64) -> Option<Lugar> {
        lugar_de(self.heroe(heroe)?.heroe.presencia.ubicacion)
    }

    fn convocatoria_del_heroe(&self, heroe: u64) -> Result<&Convocatoria, Respuesta> {
        self.estado.militar.convocatoria_de(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::CONVOCATORIA_NO_ESTAS, "no vas en ninguna convocatoria", self.estado.version))
    }

    pub(super) fn separar_de_convocatoria(&mut self, t: Instante, heroe: u64) -> Result<(), Respuesta> {
        let mut c = self.convocatoria_del_heroe(heroe)?.clone();
        c.separarse(heroe).map_err(|e| respuesta_de(self.estado.version, e))?;
        let (id, del) = (c.id, (c.faccion, c.lugar));
        self.estado.militar.convocatorias.insert(id, c);
        self.tr.tocar(Clase::Convocatoria, id);
        self.hecho_de_convocatoria(t, "convocatoria.separado", del, vec![("convocatoria", id as i64), ("heroe", heroe as i64)]);
        Ok(())
    }

    pub(super) fn unir_sequito_a_convocatoria(&mut self, t: Instante, heroe: u64, convocatoria: u64, escuadras: &[u64]) -> Result<(), Respuesta> {
        let v = self.estado.version;
        let mut c = self.estado.militar.convocatorias.get(&convocatoria).cloned().ok_or_else(|| Respuesta::rechazo(rechazos::CONVOCATORIA_DESCONOCIDA, format!("convocatoria-{convocatoria}"), v))?;
        let faccion = self.heroe(heroe).and_then(|h| h.faccion);
        let aspirante = Aspirante { heroe, lugar: self.lugar_del_heroe(heroe), faccion, ya_en_convocatoria: self.estado.militar.convocatoria_de(heroe).is_some() };
        let seleccion = Self::lineas_a_seleccion(escuadras, &[]);
        c.aceptar(&aspirante, seleccion.clone(), t).map_err(|e| respuesta_de(v, e))?;
        self.comprobar_seleccion(t, heroe, c.lugar, &seleccion)?;
        let del = (c.faccion, c.lugar);
        self.estado.militar.convocatorias.insert(convocatoria, c);
        self.tr.tocar(Clase::Convocatoria, convocatoria);
        self.hecho_de_convocatoria(t, "convocatoria.unido", del, vec![("convocatoria", convocatoria as i64), ("heroe", heroe as i64)]);
        Ok(())
    }

    pub(super) fn cancelar_convocatoria(&mut self, t: Instante, heroe: u64) -> Result<(), Respuesta> {
        let c = self.convocatoria_del_heroe(heroe)?.clone();
        let avisados = c.cancelar(heroe).map_err(|e| respuesta_de(self.estado.version, e))?;
        let integrantes: Vec<u64> = c.integrantes.iter().map(|i| i.heroe).collect();
        self.campana(t, &integrantes, Objetivo::Convocatoria(c.id));
        self.estado.militar.convocatorias.remove(&c.id);
        self.tr.tocar(Clase::Convocatoria, c.id);
        c.peticiones.iter().for_each(|x| {
            self.estado.generaciones.subir(entidad_peticion_de_convocatoria(x.heroe));
        });
        self.hecho_de_convocatoria(t, "convocatoria.cancelada", (c.faccion, c.lugar), vec![("convocatoria", c.id as i64), ("lider", heroe as i64), ("avisados", avisados.len() as i64)]);
        Ok(())
    }

    pub(super) fn disolver_convocatorias_de_plaza(&mut self, t: Instante, plaza: u64) {
        let lugar = Lugar::Asentamiento(plaza as u32);
        let ids: Vec<u64> = self.estado.militar.convocatorias.values().filter(|c| c.lugar == lugar).map(|c| c.id).collect();
        for id in ids {
            let Some(c) = self.estado.militar.convocatorias.remove(&id) else { continue };
            let integrantes: Vec<u64> = c.integrantes.iter().map(|i| i.heroe).collect();
            self.campana(t, &integrantes, Objetivo::Convocatoria(c.id));
            self.tr.tocar(Clase::Convocatoria, c.id);
            for x in &c.peticiones {
                self.estado.generaciones.subir(entidad_peticion_de_convocatoria(x.heroe));
            }
            let avisados = integrantes.iter().filter(|&&h| h != c.lider).count();
            self.hecho_de_convocatoria(t, "convocatoria.cancelada", (c.faccion, c.lugar), vec![("convocatoria", c.id as i64), ("lider", c.lider as i64), ("avisados", avisados as i64)]);
        }
    }

    fn comprobar_seleccion(&mut self, t: Instante, heroe: u64, lugar: Lugar, seleccion: &Seleccion) -> Result<(), Respuesta> {
        self.validar_salida(t, heroe, lugar, &seleccion.escuadras, &Self::lineas_de(&seleccion.carga), false, &mut Reservas::default()).map(|_| ())
    }

    fn lineas_a_seleccion(escuadras: &[u64], carga: &[(Recurso, Mil)]) -> Seleccion {
        Seleccion { escuadras: escuadras.to_vec(), carga: carga.iter().filter(|(_, n)| *n != 0).fold(comercio::Carga::new(), |mut m, &(r, n)| {
            *m.entry(r).or_insert(0) += n;
            m
        }) }
    }

    pub(super) fn ejecutar_convocatorias(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let de_convocatoria = |e: ErrorConvocatoria| respuesta_de(v, e);
        let mr = self.estado.reglas.economia.militar.clone();
        match &p.comando {
            Comando::ConvocarEjercito { heroe, escuadras, carga, politica } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let hn = self.heroe(*heroe).expect("existe");
                let (lugar, faccion) = (self.lugar_del_heroe(*heroe), hn.faccion);
                let todas: Vec<Convocatoria> = self.estado.militar.convocatorias.values().cloned().collect();
                let seleccion = Self::lineas_a_seleccion(escuadras, carga);
                let id = self.estado.siguiente_id;
                let c = Convocatoria::convocar(&todas, id, *heroe, lugar, faccion, *politica, seleccion.clone(), t).map_err(de_convocatoria)?;
                self.comprobar_seleccion(t, *heroe, c.lugar, &seleccion)?;
                self.estado.siguiente_id += 1;
                self.hecho_de_convocatoria(t, "convocatoria.convocada", (c.faccion, c.lugar), vec![("convocatoria", id as i64), ("lider", *heroe as i64), ("politica", crate::codec_columna::politica_a_u8(*politica) as i64)]);
                self.estado.militar.convocatorias.insert(id, c);
                self.tr.tocar(Clase::Convocatoria, id);
                Ok(vec![id])
            }
            Comando::UnirseAConvocatoria { heroe, convocatoria, escuadras, carga } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let mut c = self.estado.militar.convocatorias.get(convocatoria).cloned().ok_or_else(|| Respuesta::rechazo(rechazos::CONVOCATORIA_DESCONOCIDA, format!("convocatoria-{convocatoria}"), v))?;
                let hn = self.heroe(*heroe).expect("existe");
                let aspirante = Aspirante { heroe: *heroe, lugar: self.lugar_del_heroe(*heroe), faccion: hn.faccion, ya_en_convocatoria: self.estado.militar.convocatoria_de(*heroe).is_some() };
                let seleccion = Self::lineas_a_seleccion(escuadras, carga);
                let union = c.unirse(&mr, &aspirante, seleccion.clone(), t).map_err(de_convocatoria)?;
                self.comprobar_seleccion(t, *heroe, c.lugar, &seleccion)?;
                let del = (c.faccion, c.lugar);
                self.estado.militar.convocatorias.insert(*convocatoria, c);
                self.tr.tocar(Clase::Convocatoria, *convocatoria);
                match union {
                    Union::Unido => {
                        self.hecho_de_convocatoria(t, "convocatoria.unido", del, vec![("convocatoria", *convocatoria as i64), ("heroe", *heroe as i64)]);
                        self.avance(t, Dueno::Heroe(*heroe), "uniones", 1);
                    }
                    Union::Pedida { expira_en } => {
                        let clave = self.estado.generaciones.clave(entidad_peticion_de_convocatoria(*heroe));
                        self.estado.cola.programar(expira_en, PRIO_LLEGADA, clave, Carga::Militar(SucesoMilitar::CaducaPeticionDeConvocatoria { convocatoria: *convocatoria }));
                        self.hecho_de_convocatoria(t, "convocatoria.union_pedida", del, vec![("convocatoria", *convocatoria as i64), ("heroe", *heroe as i64), ("expiraEn", expira_en)]);
                    }
                }
                Ok(vec![])
            }
            Comando::ResponderPeticionDeConvocatoria { heroe, convocatoria, solicitante, aceptar } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let mut c = self.estado.militar.convocatorias.get(convocatoria).cloned().ok_or_else(|| Respuesta::rechazo(rechazos::CONVOCATORIA_DESCONOCIDA, format!("convocatoria-{convocatoria}"), v))?;
                let peticion = c.retirar_peticion(*heroe, *solicitante, t).map_err(de_convocatoria)?;
                let del = (c.faccion, c.lugar);
                if *aceptar {
                    let hn = self.heroe(*solicitante).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_DESCONOCIDO, ids::heroe(*solicitante), v))?;
                    let aspirante = Aspirante { heroe: *solicitante, lugar: self.lugar_del_heroe(*solicitante), faccion: hn.faccion, ya_en_convocatoria: self.estado.militar.convocatoria_de(*solicitante).is_some() };
                    c.aceptar(&aspirante, peticion.seleccion.clone(), t).map_err(de_convocatoria)?;
                    self.comprobar_seleccion(t, *solicitante, c.lugar, &peticion.seleccion)?;
                }
                self.estado.militar.convocatorias.insert(*convocatoria, c);
                self.tr.tocar(Clase::Convocatoria, *convocatoria);
                let codigo = if *aceptar { "convocatoria.unido" } else { "convocatoria.union_rechazada" };
                self.hecho_de_convocatoria(t, codigo, del, vec![("convocatoria", *convocatoria as i64), ("heroe", *solicitante as i64)]);
                if *aceptar {
                    self.avance(t, Dueno::Heroe(*solicitante), "uniones", 1);
                }
                Ok(vec![])
            }
            Comando::CambiarSeleccionDeConvocatoria { heroe, escuadras, carga } => {
                self.autorizar_heroe(p, *heroe, false)?;
                let mut c = self.convocatoria_del_heroe(*heroe)?.clone();
                let seleccion = Self::lineas_a_seleccion(escuadras, carga);
                c.cambiar_seleccion(*heroe, seleccion.clone()).map_err(de_convocatoria)?;
                self.comprobar_seleccion(t, *heroe, c.lugar, &seleccion)?;
                let (id, del) = (c.id, (c.faccion, c.lugar));
                self.estado.militar.convocatorias.insert(id, c);
                self.tr.tocar(Clase::Convocatoria, id);
                self.hecho_de_convocatoria(t, "convocatoria.seleccion_cambiada", del, vec![("convocatoria", id as i64), ("heroe", *heroe as i64)]);
                Ok(vec![])
            }
            Comando::SepararseDeConvocatoria { heroe } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.separar_de_convocatoria(t, *heroe).map(|()| vec![])
            }
            Comando::CancelarConvocatoria { heroe } => {
                self.autorizar_heroe(p, *heroe, true)?;
                self.cancelar_convocatoria(t, *heroe).map(|()| vec![])
            }
            Comando::PartirConvocatoria { heroe, caravana_fundacion, caravanas } => self.partir_convocatoria(t, p, *heroe, *caravana_fundacion, caravanas),
            _ => unreachable!("solo se llama con órdenes de convocatoria"),
        }
    }

    fn partir_convocatoria(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: Option<u64>, comerciales: &[CaravanaAlPartir]) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        let c = self.convocatoria_del_heroe(heroe)?.clone();
        if let Some(k) = caravana.filter(|_| heroe == c.lider) {
            self.validar_fundacion_al_salir(k, c.lugar, Some(c.faccion))?;
        }
        let dentro: Vec<u64> = c.integrantes.iter().map(|i| i.heroe).filter(|&h| self.heroe(h).is_some_and(|hn| !hn.heroe.presencia.fuera() && lugar_de(hn.heroe.presencia.ubicacion) == Some(c.lugar))).collect();
        let (mut planes, mut reservas) = (Vec::new(), Reservas::default());
        let resultado = c.partir(heroe, &|h| dentro.contains(&h), &mut |i| {
            let plan = self.validar_salida(t, i.heroe, c.lugar, &i.seleccion.escuadras, &Self::lineas_de(&i.seleccion.carga), false, &mut reservas)?;
            if i.heroe != c.lider {
                self.comprobar_fusion(&plan, c.faccion)?;
            }
            planes.push(plan);
            Ok(())
        });
        match resultado {
            Err(ErrorPartir::SoloElLider) => Err(respuesta_de(v, ErrorConvocatoria::SoloElLider)),
            Err(ErrorPartir::LiderFuera) => Err(Respuesta::rechazo(rechazos::CONVOCATORIA_LIDER_FUERA, "el Líder ya no está dentro del lugar", v)),
            Err(ErrorPartir::NoPuedeSalir { heroe: h, motivo: Respuesta { resultado: Resultado::Rechazada { codigo, mensaje, .. }, .. } }) => {
                Err(Respuesta::rechazo(rechazos::CONVOCATORIA_NO_PUEDE_SALIR, format!("el héroe {h} no puede salir con lo elegido ({codigo}): {mensaje}"), v))
            }
            Err(ErrorPartir::NoPuedeSalir { .. }) => unreachable!("la simulación solo rechaza"),
            Ok(_) => {
                self.validar_comerciales_al_salir(p, &c, comerciales, reservas)?;
                let (lider, otros) = planes.split_first().expect("el Líder sale el primero");
                let base = self.aplicar_salida(t, lider, Destino::Columna { tipo: TipoColumna::Ejercito, politica: c.politica });
                for plan in otros {
                    self.aplicar_salida(t, plan, Destino::Unirse(base));
                }
                self.estado.militar.convocatorias.remove(&c.id);
                self.tr.tocar(Clase::Convocatoria, c.id);
                self.convocatoria_parte(c.id, base);
                c.peticiones.iter().for_each(|x| {
                    self.estado.generaciones.subir(entidad_peticion_de_convocatoria(x.heroe));
                });
                self.evento_de_columna("convocatoria.partio", t, base, Self::plazas_del_lugar(c.lugar), vec![("convocatoria", c.id as i64), ("heroes", planes.len() as i64)]);
                if let Some(k) = caravana {
                    self.llevar_fundacion_al_salir(t, k, base, c.lider);
                }
                for (k, carga) in comerciales {
                    self.adjuntar_caravana(t, p, *k, base).expect("validada antes de partir");
                    for &(recurso, cantidad) in carga {
                        let Lugar::Asentamiento(a) = c.lugar else { unreachable!("una comercial solo se engancha en una plaza") };
                        self.cargar_caravana(t, p, base, *k, u64::from(a), recurso, cantidad).expect("validada antes de partir");
                    }
                }
                Ok(vec![base])
            }
        }
    }

    fn validar_comerciales_al_salir(&self, p: &Peticion, c: &Convocatoria, comerciales: &[CaravanaAlPartir], reservas: Reservas) -> Result<(), Respuesta> {
        if comerciales.is_empty() {
            return Ok(());
        }
        let v = self.estado.version;
        let Lugar::Asentamiento(a) = c.lugar else {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_FUERA_DE_LA_PUERTA, "en un campamento no hay caravanas comerciales que enganchar", v));
        };
        let plaza = u64::from(a);
        let sitio = self.puerta_de(c.lugar);
        let mut almacen = reservas.almacen.unwrap_or_else(|| self.estado.asentamientos[&plaza].economia.almacen.clone());
        let mut vistas = std::collections::BTreeSet::new();
        for (k, carga) in comerciales {
            if !vistas.insert(*k) {
                return Err(Respuesta::rechazo(rechazos::CARAVANA_ESTADO_INVALIDO, format!("{} se repite", ids::caravana(*k)), v));
            }
            self.comprobar_enganche(*k, Some(c.faccion), sitio)?;
            let caravana = self.estado.comercio.caravana(*k).expect("comprobada al enganchar");
            let mut libre = self.capacidad_de_caravana(caravana) - caravana.carga_total();
            for &(recurso, cantidad) in carga {
                let pedido = base::entero(cantidad);
                super::a_mano::exigir_positiva(pedido, "hay que cargar al menos una unidad", v)?;
                self.rechazar_si_tomada(p, plaza)?;
                self.comprobar_almacen_para_caravana(plaza, Some(c.faccion))?;
                self.exigir_miembro_de_cuenta(p, Some(c.faccion))?;
                let cargado = self.cuanto_entra_en_caravana(recurso, pedido, libre, almacen.cantidad(recurso))?;
                almacen.quitar(recurso, cargado);
                libre -= cargado;
            }
        }
        Ok(())
    }

    pub(super) fn caduca_peticion_de_convocatoria(&mut self, convocatoria: u64, solicitante: u64, t: Instante) {
        let Some(c) = self.estado.militar.convocatorias.get_mut(&convocatoria) else { return };
        let antes = c.peticiones.len();
        c.peticiones.retain(|x| !(x.heroe == solicitante && t >= x.expira_en));
        if c.peticiones.len() == antes {
            return;
        }
        self.tr.tocar(Clase::Convocatoria, convocatoria);
        let del = (c.faccion, c.lugar);
        self.hecho_de_convocatoria(t, "convocatoria.peticion_caducada", del, vec![("convocatoria", convocatoria as i64), ("heroe", solicitante as i64)]);
    }
}

fn respuesta_de(version: u64, e: ErrorConvocatoria) -> Respuesta {
    let (c, m) = rechazo_de_convocatoria(e);
    Respuesta::rechazo(c, m, version)
}

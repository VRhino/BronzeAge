use super::*;
use crate::memoria::Sitio;
use crate::estado::Dato;
use crate::codec_economia::recurso_a_u8;
use asentamiento::Recurso;
use base::{entero, UNIDAD};
use comercio::{de, sumar, total, Carga as Mercancia};
use militar::convocatoria::Lugar;
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;

pub(super) fn quitar(carga: &mut Mercancia, r: Recurso, n: Mil) {
    if let Some(x) = carga.get_mut(&r) {
        *x -= n;
        if *x <= 0 {
            carga.remove(&r);
        }
    }
}

pub(super) fn exigir_positiva(n: Mil, texto: &str, version: u64) -> Result<(), Respuesta> {
    if n > 0 {
        return Ok(());
    }
    Err(Respuesta::rechazo(rechazos::CANTIDAD_NO_POSITIVA, texto, version))
}

impl Nucleo {
    pub(super) fn ejecutar_a_mano(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::Desechar { heroe, caravana, recurso, cantidad } => self.desechar(p, *heroe, *caravana, *recurso, *cantidad),
            Comando::GuardarEnAlmacenPersonal { heroe, recurso, cantidad } => self.mover_almacen_personal(t, p, *heroe, *recurso, *cantidad, true),
            Comando::SacarDelAlmacenPersonal { heroe, recurso, cantidad } => self.mover_almacen_personal(t, p, *heroe, *recurso, *cantidad, false),
            Comando::CargarCaravana { ejercito, caravana, asentamiento, recurso, cantidad } => self.cargar_caravana(t, p, *ejercito, *caravana, *asentamiento, *recurso, *cantidad),
            Comando::DescargarCaravana { ejercito, caravana, asentamiento, recurso, cantidad } => self.descargar_caravana(t, p, (*ejercito, *caravana, *asentamiento), *recurso, *cantidad),
            Comando::ReclamarCaravana { heroe, caravana, politica } => self.reclamar_caravana(t, p, *heroe, *caravana, *politica),
            Comando::SoltarCaravana { ejercito, caravana, heroe } => self.soltar_caravana(t, p, *ejercito, *caravana, *heroe),
            Comando::CargarDePlaza { heroe, asentamiento, recurso, cantidad } => self.mover_almacen_de_plaza(t, p, *heroe, *asentamiento, *recurso, *cantidad, true),
            Comando::DejarEnPlaza { heroe, asentamiento, recurso, cantidad } => self.mover_almacen_de_plaza(t, p, *heroe, *asentamiento, *recurso, *cantidad, false),
            Comando::CerrarAlmacenACiudadanos { asentamiento, cerrado } => self.cerrar_almacen_a_ciudadanos(t, p, *asentamiento, *cerrado),
            Comando::CerrarReclutamientoACiudadanos { asentamiento, cerrado } => self.cerrar_reclutamiento_a_ciudadanos(t, p, *asentamiento, *cerrado),
            _ => unreachable!("solo se llama con las órdenes del almacén personal y de las caravanas a mano"),
        }
    }

    fn desechar(&mut self, p: &Peticion, heroe: u64, caravana: Option<u64>, recurso: Recurso, cantidad: Option<Mil>) -> Result<Vec<u64>, Respuesta> {
        use comercio::caravana::EstadoCaravana;
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        if self.heroe_en_batalla(heroe) {
            return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "no se puede desechar durante una batalla"));
        }
        let mut adjunta = None;
        let (carga, clase, id) = if let Some(id) = caravana {
            let i = self.estado.comercio.posicion_caravana(id).ok_or_else(|| rechazo(rechazos::CARAVANA_DESCONOCIDA, &ids::caravana(id)))?;
            let k = &self.estado.comercio.flota[i];
            self.exigir_cargo_en_origen(p, heroe, k.origen as u64, "solo la autoridad logística de la plaza de origen puede desechar")?;
            adjunta = self.estado.columna_de_llamada(id);
            if k.estado == EstadoCaravana::EnBatalla || (k.estado == EstadoCaravana::Adjunta && adjunta.is_none()) {
                return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la caravana está en batalla"));
            }
            (&mut self.estado.comercio.flota[i].contenido, Clase::Caravana, id)
        } else if let Some(e) = self.columna_del_heroe(heroe) {
            if e.columna.lider != heroe {
                return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder puede desechar carga común"));
            }
            if e.en_batalla {
                return Err(rechazo(rechazos::COLUMNA_EN_BATALLA, "la columna está en batalla"));
            }
            let id = e.id;
            (&mut self.estado.ejercitos.get_mut(&id).expect("existe").columna.carga, Clase::Ejercito, id)
        } else {
            (&mut self.estado.militar.heroes.get_mut(&heroe).expect("existe").carro, Clase::Heroe, heroe)
        };
        let lleva = de(carga, recurso);
        let n = cantidad.unwrap_or(lleva);
        if cantidad.is_some() {
            exigir_positiva(n, "la cantidad debe ser positiva", v)?;
        }
        if lleva <= 0 || n > lleva {
            return Err(rechazo(rechazos::CARRO_NO_LLEVA, "no hay suficiente cantidad de ese recurso a bordo"));
        }
        quitar(carga, recurso, n);
        self.tr.tocar(clase, id);
        if let Some(c) = adjunta {
            self.tr.tocar(Clase::Ejercito, c);
        }
        if caravana.is_none() && clase == Clase::Ejercito {
            self.tr.tocar(Clase::Heroe, heroe);
        }
        Ok(vec![])
    }

    fn mover_almacen_personal(&mut self, t: Instante, p: &Peticion, heroe: u64, recurso: Recurso, cantidad: Mil, guarda: bool) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let hn = self.heroe(heroe).expect("existe");
        let (lugar, dentro) = match (hn.heroe.residencia, hn.heroe.presencia.ubicacion) {
            (Some(Residencia::Asentamiento(a)), u) => (Lugar::Asentamiento(a), u == Ubicacion::Asentamiento(a)),
            (Some(Residencia::Campamento(c)), u) => (Lugar::Campamento(c), u == Ubicacion::Mercenarios(c)),
            (None, _) => return Err(rechazo(rechazos::HEROE_SIN_RESIDENCIA, "sin residencia no hay almacén personal".into())),
        };
        let (columna, capacidad) = if dentro {
            match hn.columna.filter(|c| self.estado.ejercitos.contains_key(c)) {
                Some(c) => (Some(c), self.capacidad_de_carga(c).unwrap_or(0)),
                None => (None, self.capacidad_carro()),
            }
        } else {
            let (c, e) = self.columna_a_bordo(heroe)?;
            if e.columna.lider != heroe {
                return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder de la columna mueve lo de su carro".into()));
            }
            if !p.admin && !self.a_la_puerta_de(lugar, e.posicion_en(t)) {
                return Err(rechazo(rechazos::ALMACEN_PERSONAL_FUERA_DE_TU_RESIDENCIA, "el almacén personal está en tu residencia: dentro, o con tu columna a su puerta".into()));
            }
            (Some(c), self.capacidad_de_carga(c).unwrap_or(0))
        };
        let pedido = entero(cantidad);
        exigir_positiva(pedido, "hay que mover al menos una unidad", v)?;
        let carga = columna.map_or(&hn.carro, |c| &self.estado.ejercitos[&c].columna.carga);
        let movido = if guarda {
            let lleva = de(carga, recurso);
            let sitio = self.estado.reglas.economia.comercio.mercenarios.capacidad_almacen_personal - total(&hn.almacen_personal);
            let movido = entero(pedido.min(lleva).min(sitio));
            if movido <= 0 {
                return Err(if lleva < UNIDAD {
                    rechazo(rechazos::CARRO_NO_LLEVA, format!("el carro no lleva {}", recurso.nombre()))
                } else {
                    rechazo(rechazos::ALMACEN_PERSONAL_LLENO, "tu almacén personal está lleno".into())
                });
            }
            movido
        } else {
            let guardado = de(&hn.almacen_personal, recurso);
            let movido = entero(pedido.min(guardado).min(capacidad - total(carga)));
            if movido <= 0 {
                return Err(if guardado < UNIDAD {
                    rechazo(rechazos::ALMACEN_SIN_EXISTENCIAS, format!("no hay {} en tu almacén personal", recurso.nombre()))
                } else {
                    rechazo(rechazos::CARRO_LLENO, "el carro está lleno".into())
                });
            }
            movido
        };
        let hn = self.estado.militar.heroes.get_mut(&heroe).expect("existe");
        let carro = match columna {
            Some(c) => &mut self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga,
            None => &mut hn.carro,
        };
        let (de_aqui, a_alli) = if guarda { (carro, &mut hn.almacen_personal) } else { (&mut hn.almacen_personal, carro) };
        quitar(de_aqui, recurso, movido);
        sumar(a_alli, recurso, movido);
        self.tr.tocar(Clase::Heroe, heroe);
        if let Some(c) = columna {
            self.tr.tocar(Clase::Ejercito, c);
        }
        let datos = vec![("heroe", heroe as i64), ("recurso", recurso_a_u8(recurso) as i64), ("cantidad", movido)];
        let sentido = Dato::Texto(if guarda { "guarda" } else { "saca" }.into());
        self.tr.emitir(&self.estado, EventoNucleo { valores: vec![("sentido", sentido)], ..EventoNucleo::nuevo("heroe.almacen_personal", t, datos) });
        Ok(vec![])
    }

    pub(super) fn carro_dentro(&self, heroe: u64, aqui: Residencia) -> Result<(Option<u64>, Mil), Respuesta> {
        if let Some(c) = self.columna_que_lleva(heroe) {
            return Ok((Some(c), self.capacidad_de_carga(c).unwrap_or(0)));
        }
        let hn = self.heroe(heroe).expect("existe");
        if hn.heroe.residencia != Some(aqui) {
            return Err(Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "no trajiste carro aquí", self.estado.version));
        }
        Ok(match hn.columna.filter(|c| self.estado.ejercitos.contains_key(c)) {
            Some(c) => (Some(c), self.capacidad_de_carga(c).unwrap_or(0)),
            None => (None, self.capacidad_carro()),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn mover_almacen_de_plaza(&mut self, t: Instante, p: &Peticion, heroe: u64, plaza: u64, recurso: Recurso, cantidad: Mil, saca: bool) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let a = self.plaza_o_rechazo(plaza)?;
        if saca || !self.estado.reglas.economia.datos.poblacion.bienes.iter().any(|b| b.recurso == recurso) {
            self.rechazar_si_tomada(p, plaza)?;
        }
        let (duena, cerrado) = (a.faccion, a.almacen_cerrado_a_ciudadanos);
        let con_cargo = [asentamiento::Cargo::Gobernador, asentamiento::Cargo::Tesorero].iter().any(|&c| a.cargos.titular(c) == Some(heroe));
        let hn = self.heroe(heroe).expect("existe");
        if !p.admin {
            let dentro = hn.heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32);
            if !dentro && !self.a_la_puerta_de_plaza(heroe, plaza) {
                return Err(rechazo(rechazos::HEROE_NO_ESTA_EN_LA_PLAZA, format!("el héroe no está dentro de {} ni con su columna a su puerta", ids::asentamiento(plaza))));
            }
            if !dentro {
                let lider = self.columna_que_lleva(heroe).is_some_and(|c| self.estado.ejercitos[&c].columna.lider == heroe);
                if !lider {
                    return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "a la puerta, solo el Líder de la columna mueve su carro".into()));
                }
                if !self.puede_entrar_en_plaza(heroe, plaza) {
                    return Err(rechazo(rechazos::ALMACEN_SOLO_CIUDADANOS, "la plaza no te abre su puerta".into()));
                }
            }
            if saca {
                self.exigir_miembro(heroe)?;
                if hn.faccion != Some(duena) {
                    return Err(rechazo(rechazos::ALMACEN_SOLO_CIUDADANOS, "solo los ciudadanos de su Facción sacan del almacén de la plaza".into()));
                }
                if cerrado && !con_cargo {
                    return Err(rechazo(rechazos::ALMACEN_CERRADO, "el Gobernador ha cerrado el almacén de la plaza a los ciudadanos: solo sacan él y el Tesorero".into()));
                }
            } else {
                let aliada = hn.faccion.is_some_and(|f| matches!(self.estado.relacion(f, duena), Some(crate::estado_militar::Relacion::Alianza | crate::estado_militar::Relacion::Vasallaje)));
                if hn.faccion != Some(duena) && !aliada {
                    return Err(rechazo(rechazos::ALMACEN_NI_FACCION_NI_ALIADA, "solo su Facción y las aliadas o vasallas dejan en el almacén de la plaza".into()));
                }
            }
        }
        let (columna, capacidad) = self.carro_dentro(heroe, Residencia::Asentamiento(plaza as u32))?;
        let pedido = entero(cantidad);
        exigir_positiva(pedido, "hay que mover al menos una unidad", v)?;
        let carga = columna.map_or(&self.heroe(heroe).expect("existe").carro, |c| &self.estado.ejercitos[&c].columna.carga);
        let (lleva, libre_carro) = (de(carga, recurso), (capacidad - total(carga)).max(0));
        let movido = if saca {
            let reserva = if recurso == Recurso::Trigo {
                let mr = self.estado.reglas.economia.militar.clone();
                militar::reclutamiento::reserva_de_trigo(&mr, self.trigo_que_come(plaza))
            } else {
                0
            };
            let de_sobra = (self.estado.asentamientos[&plaza].economia.almacen.cantidad(recurso) - reserva).max(0);
            let movido = entero(pedido.min(de_sobra).min(libre_carro));
            if movido <= 0 {
                return Err(if de_sobra < UNIDAD {
                    rechazo(rechazos::ALMACEN_SIN_EXISTENCIAS, format!("el almacén de la plaza no tiene {} de sobra", recurso.nombre()))
                } else {
                    rechazo(rechazos::CARRO_LLENO, "el carro está lleno".into())
                });
            }
            movido
        } else {
            let sitio = self.estado.asentamientos[&plaza].economia.almacen.espacio(recurso).max(0);
            let movido = entero(pedido.min(lleva).min(sitio));
            if movido <= 0 {
                return Err(if lleva < UNIDAD {
                    rechazo(rechazos::CARRO_NO_LLEVA, format!("el carro no lleva {}", recurso.nombre()))
                } else {
                    rechazo(rechazos::ALMACEN_SIN_SITIO, format!("el almacén de la plaza no tiene sitio para {}", recurso.nombre()))
                });
            }
            movido
        };
        let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
        if saca {
            almacen.quitar(recurso, movido);
        } else {
            almacen.agregar(recurso, movido);
        }
        let carro = match columna {
            Some(c) => &mut self.estado.ejercitos.get_mut(&c).expect("existe").columna.carga,
            None => &mut self.estado.militar.heroes.get_mut(&heroe).expect("existe").carro,
        };
        if saca {
            sumar(carro, recurso, movido);
        } else {
            quitar(carro, recurso, movido);
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tr.tocar(Clase::Heroe, heroe);
        if let Some(c) = columna {
            self.tr.tocar(Clase::Ejercito, c);
        }
        if saca {
            self.sacar_para_encargos(t, heroe, plaza, recurso, movido);
        } else {
            self.entregar_a_encargos(t, heroe, Sitio::Plaza(plaza), recurso, movido);
        }
        let codigo = if saca { "almacen.cargado_en_carro" } else { "almacen.dejado_del_carro" };
        self.emitir_propio(t, codigo, vec![plaza], vec![("plaza", plaza as i64), ("heroe", heroe as i64), ("recurso", recurso_a_u8(recurso) as i64), ("cantidad", movido)]);
        Ok(vec![])
    }

    fn cerrar_almacen_a_ciudadanos(&mut self, t: Instante, p: &Peticion, plaza: u64, cerrado: bool) -> Result<Vec<u64>, Respuesta> {
        self.plaza_o_rechazo(plaza)?;
        self.autorizar_en_plaza(p, plaza, None)?;
        let a = self.estado.asentamientos.get_mut(&plaza).expect("existe");
        if a.almacen_cerrado_a_ciudadanos == cerrado {
            return Err(Respuesta::sin_cambios(self.estado.version));
        }
        a.almacen_cerrado_a_ciudadanos = cerrado;
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "almacen.cierre_a_ciudadanos", vec![plaza], vec![("plaza", plaza as i64), ("cerrado", cerrado as i64)]);
        Ok(vec![])
    }

    fn cerrar_reclutamiento_a_ciudadanos(&mut self, t: Instante, p: &Peticion, plaza: u64, cerrado: bool) -> Result<Vec<u64>, Respuesta> {
        self.plaza_o_rechazo(plaza)?;
        self.autorizar_en_plaza(p, plaza, None)?;
        let a = self.estado.asentamientos.get_mut(&plaza).expect("existe");
        if a.reclutamiento_cerrado_a_ciudadanos == cerrado {
            return Err(Respuesta::sin_cambios(self.estado.version));
        }
        a.reclutamiento_cerrado_a_ciudadanos = cerrado;
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "reclutamiento.cierre_a_ciudadanos", vec![plaza], vec![("plaza", plaza as i64), ("cerrado", cerrado as i64)]);
        Ok(vec![])
    }

    fn caravana_a_la_puerta(&self, t: Instante, p: &Peticion, (ejercito, caravana, plaza): (u64, u64, u64), cantidad: Mil) -> Result<(usize, Mil), Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
        if !self.manda_columna(p, e, false) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya".into()));
        }
        let i = self.estado.comercio.posicion_caravana(caravana).ok_or_else(|| rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana)))?;
        if !e.caravanas_adjuntas.contains(&caravana) {
            return Err(rechazo(rechazos::CARAVANA_NO_ESTA_ADJUNTA, "la caravana no va con esta columna".into()));
        }
        let pedido = entero(cantidad);
        exigir_positiva(pedido, "hay que mover al menos una unidad", v)?;
        let (aqui, faccion) = (e.posicion_en(t), e.columna.faccion);
        let a = self.plaza_o_rechazo(plaza)?;
        self.rechazar_si_tomada(p, plaza)?;
        if !p.admin && !self.en_la_puerta_de_plaza(a, aqui) {
            return Err(rechazo(rechazos::ASENTAMIENTO_FUERA_DE_LA_PUERTA, "la columna no está a la puerta de la plaza".into()));
        }
        self.comprobar_almacen_para_caravana(plaza, faccion)?;
        Ok((i, pedido))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn cargar_caravana(&mut self, t: Instante, p: &Peticion, ejercito: u64, caravana: u64, plaza: u64, recurso: Recurso, cantidad: Mil) -> Result<Vec<u64>, Respuesta> {
        let (i, pedido) = self.caravana_a_la_puerta(t, p, (ejercito, caravana, plaza), cantidad)?;
        self.exigir_miembro_de_cuenta(p, self.estado.ejercitos[&ejercito].columna.faccion)?;
        let a = &self.estado.asentamientos[&plaza];
        let existencias = a.economia.almacen.cantidad(recurso);
        let libre_columna = self.capacidad_de_carga(ejercito).unwrap_or(0) - total(&self.estado.ejercitos[&ejercito].columna.carga);
        let c = &self.estado.comercio.flota[i];
        let espacio = (self.capacidad_de_caravana(c) - c.carga_total()).min(libre_columna);
        let cargado = self.cuanto_entra_en_caravana(recurso, pedido, espacio, existencias)?;
        let sacado = self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen.quitar(recurso, cargado);
        debug_assert_eq!(sacado, cargado);
        sumar(&mut self.estado.comercio.flota[i].contenido, recurso, cargado);
        let lider = self.estado.ejercitos[&ejercito].columna.lider;
        self.sacar_para_encargos(t, lider, plaza, recurso, cargado);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tr.tocar(Clase::Caravana, caravana);
        self.evento_de_columna("ejercito.caravana_cargada", t, ejercito, vec![plaza], vec![("caravana", caravana as i64), ("plaza", plaza as i64), ("recurso", recurso_a_u8(recurso) as i64), ("cargado", cargado)]);
        Ok(vec![])
    }

    fn descargar_caravana(&mut self, t: Instante, p: &Peticion, (ejercito, caravana, plaza): (u64, u64, u64), recurso: Recurso, cantidad: Mil) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let (i, pedido) = self.caravana_a_la_puerta(t, p, (ejercito, caravana, plaza), cantidad)?;
        let lleva = de(&self.estado.comercio.flota[i].contenido, recurso);
        let almacen = &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia.almacen;
        let descargado = entero(pedido.min(lleva).min(almacen.espacio(recurso).max(0)));
        if descargado <= 0 {
            return Err(if lleva < UNIDAD {
                rechazo(rechazos::CARAVANA_NADA_QUE_MOVER, format!("la caravana no lleva {}", recurso.nombre()))
            } else {
                rechazo(rechazos::ALMACEN_SIN_SITIO, format!("el almacén de la plaza no tiene sitio para {}", recurso.nombre()))
            });
        }
        let guardado = almacen.agregar(recurso, descargado);
        debug_assert_eq!(guardado, descargado);
        quitar(&mut self.estado.comercio.flota[i].contenido, recurso, descargado);
        let lider = self.estado.ejercitos[&ejercito].columna.lider;
        if u64::from(self.estado.comercio.flota[i].origen) == plaza {
            self.saldar_lo_sacado(t, lider, plaza, recurso, descargado);
        } else {
            self.entregar_a_encargos(t, lider, Sitio::Plaza(plaza), recurso, descargado);
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tr.tocar(Clase::Caravana, caravana);
        self.evento_de_columna("ejercito.caravana_descargada", t, ejercito, vec![plaza], vec![("caravana", caravana as i64), ("plaza", plaza as i64), ("recurso", recurso_a_u8(recurso) as i64), ("descargado", descargado)]);
        Ok(vec![])
    }

    pub(super) fn comprobar_almacen_para_caravana(&self, plaza: u64, faccion: Option<u32>) -> Result<(), Respuesta> {
        if faccion != self.estado.asentamientos.get(&plaza).map(|a| a.faccion) && !self.abre_su_almacen_a(plaza, faccion) {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_PLAZA_AJENA, "esa plaza no abre su almacén a esta columna", self.estado.version));
        }
        Ok(())
    }

    pub(super) fn cuanto_entra_en_caravana(&self, recurso: Recurso, pedido: Mil, espacio: Mil, existencias: Mil) -> Result<Mil, Respuesta> {
        let v = self.estado.version;
        if espacio < UNIDAD {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_SIN_CAPACIDAD, "la caravana ya va llena", v));
        }
        let cargado = entero(pedido.min(espacio).min(existencias));
        if cargado <= 0 {
            return Err(Respuesta::rechazo(rechazos::ALMACEN_SIN_EXISTENCIAS, format!("no hay {} en el almacén de la plaza", recurso.nombre()), v));
        }
        Ok(cargado)
    }

    fn reclamar_caravana(&mut self, t: Instante, p: &Peticion, heroe: u64, caravana: u64, politica: militar::columna::Politica) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        self.autorizar_heroe(p, heroe, false)?;
        if self.estado.fundacion.caravanas.contains_key(&caravana) {
            return self.reclamar_fundacion(t, heroe, caravana, politica);
        }
        if self.estado.comercio.posicion_caravana(caravana).is_none() {
            return Err(Respuesta::rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana), v));
        }
        self.columna_a_bordo(heroe)?;
        Err(Respuesta::rechazo(rechazos::CARAVANA_NO_RECLAMABLE, "solo se reclama la Caravana de Fundación que vuelve sola a su origen", v))
    }

    fn soltar_caravana(&mut self, t: Instante, p: &Peticion, ejercito: u64, caravana: u64, heroe: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
        if !self.manda_columna(p, e, false) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya".into()));
        }
        if !self.manda_columna(p, e, true) {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder engancha y aparca las caravanas".into()));
        }
        self.autorizar_heroe(p, heroe, false)?;
        if !e.columna.participantes.iter().any(|x| x.heroe == heroe) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "el héroe no va en esa columna".into()));
        }
        if self.estado.fundacion.caravanas.contains_key(&caravana) {
            return self.soltar_fundacion(t, ejercito, caravana, heroe);
        }
        if self.estado.comercio.posicion_caravana(caravana).is_none() {
            return Err(rechazo(rechazos::CARAVANA_DESCONOCIDA, ids::caravana(caravana)));
        }
        if !e.caravanas_adjuntas.contains(&caravana) {
            return Err(rechazo(rechazos::CARAVANA_NO_ESTA_ADJUNTA, "la caravana no va con esta columna".into()));
        }
        let hn = self.heroe(heroe).expect("existe");
        let plaza = match hn.heroe.presencia.ubicacion {
            Ubicacion::Asentamiento(a) if hn.columna == Some(ejercito) => u64::from(a),
            _ => return Err(rechazo(rechazos::CARAVANA_SOLTAR_SOLO_DENTRO, "una caravana solo se suelta dentro de una plaza: hay que entrar antes".into())),
        };
        let origen = self.estado.comercio.caravana(caravana).expect("existe").origen as u64;
        if self.estado.asentamientos.get(&origen).map(|o| o.faccion) != Some(self.plaza_o_rechazo(plaza)?.faccion) {
            return Err(rechazo(rechazos::CARAVANA_PLAZA_AJENA, "una caravana solo se suelta en una plaza de su Facción".into()));
        }
        let dentro: Vec<u64> = e
            .columna
            .participantes
            .iter()
            .map(|x| x.heroe)
            .filter(|&h| self.heroe(h).is_some_and(|hn| hn.columna == Some(ejercito) && hn.heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32)))
            .collect();
        self.dejar_caravana(t, ejercito, caravana, plaza, "ejercito.caravana_soltada", &[("heroe", heroe as i64)])?;
        let e = &self.estado.ejercitos[&ejercito];
        if let ([h], true) = (dentro.as_slice(), e.caravanas_adjuntas.is_empty() && e.columna.participantes.len() == 1) {
            if self.heroe(*h).is_some_and(|hn| hn.heroe.residencia == Some(Residencia::Asentamiento(plaza as u32))) {
                self.recoger_en_residencia(t, *h, ejercito, Ubicacion::Asentamiento(plaza as u32));
            }
        }
        Ok(vec![])
    }
}

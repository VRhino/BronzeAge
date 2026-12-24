use super::*;
use crate::estado::Dato;
use crate::memoria::Sitio;
use militar::presencia::Ubicacion;
use politica::propuestas::{Clase as ClaseDePropuesta, ErrorPropuesta, Union};
use politica::traslado::{Cambio, Plan};
use std::collections::BTreeSet;

fn de_union(e: ErrorPropuesta) -> (&'static str, &'static str) {
    use rechazos::*;
    match e {
        ErrorPropuesta::Diplomacia(d) => super::diplomacia::de_diplomacia(d),
        ErrorPropuesta::SinRey(_) => (DIPLOMACIA_SIN_REY, "una de las dos Facciones no tiene Rey que acepte o consienta"),
        ErrorPropuesta::VasallaDeTercera(_) => (DIPLOMACIA_VASALLA_DE_TERCERA, "una de las dos es vasalla de una tercera: su señora tiene que liberarla antes"),
        ErrorPropuesta::ReputacionBaja => (DIPLOMACIA_REPUTACION_BAJA, "con esa reputación nadie pacta"),
        ErrorPropuesta::TopeAlianzas(_) => (DIPLOMACIA_TOPE_ALIANZAS, "una de las dos ya tiene todas las alianzas que le deja su prestigio"),
        ErrorPropuesta::Llena => (FACCION_LLENA, "la Facción que quedaría pasa del máximo de miembros de su nivel"),
        ErrorPropuesta::YaPendiente => (DIPLOMACIA_YA_PENDIENTE, "ya hay una propuesta de esa clase pendiente entre las dos"),
        ErrorPropuesta::NoExiste => (DIPLOMACIA_PROPUESTA_DESCONOCIDA, "esa propuesta no existe"),
        ErrorPropuesta::Caducada => (DIPLOMACIA_PROPUESTA_CADUCADA, "la propuesta caducó"),
        ErrorPropuesta::BatallaAbierta => (DIPLOMACIA_BATALLA_ABIERTA, "alguna de las dos combate en una batalla abierta: se contesta cuando termine"),
        ErrorPropuesta::ReyNoValido => (DIPLOMACIA_REY_NO_VALIDO, "el Rey de la Facción nueva ha de ser el Rey de una de las dos"),
        ErrorPropuesta::NombreVacio => (FACCION_NOMBRE_VACIO, "la Facción nueva necesita un nombre"),
        ErrorPropuesta::NombreDuplicado => (FACCION_NOMBRE_DUPLICADO, "otra Facción ya se llama así"),
        ErrorPropuesta::ProponenteYaNoEsRey => (DIPLOMACIA_PROPONENTE_YA_NO_ES_REY, "quien la propuso ya no tiene la autoridad que tenía en la Facción que la propuso"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeUnion {
    Anexion,
    Fusion,
}

impl Nucleo {
    pub(super) fn ejecutar_anexion_y_fusion(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |(c, m): (&'static str, &'static str)| Respuesta::rechazo(c, m, v);
        let r = self.estado.reglas.economia.politica.clone();
        match &p.comando {
            Comando::ProponerAnexion { heroe, absorbente, absorbida } => {
                self.autorizar_heroe(p, *heroe, false)?;
                self.exigir_rey_o_embajador(*heroe, *absorbente)?;
                let id = self.estado.siguiente_id;
                self.estado.politica.proponer_anexion(&r, id, *absorbente, *absorbida, *heroe, t).map_err(|e| rechazo(de_union(e)))?;
                self.gastar_ids_hasta(Some(id));
                self.tr.tocar_todos(Clase::Faccion, [u64::from(*absorbente), u64::from(*absorbida)]);
                let datos = vec![("propuesta", id as i64), ("faccionA", i64::from(*absorbente)), ("faccionB", i64::from(*absorbida)), ("heroe", *heroe as i64)];
                self.hecho_de_relacion(t, "diplomacia.anexion_propuesta", vec![*absorbente, *absorbida], datos, vec![]);
                Ok(vec![id])
            }
            Comando::ResponderAnexion { heroe, propuesta, aceptar } => {
                let (a, b) = self.propuesta_de_union(*propuesta, t, DeUnion::Anexion)?;
                self.exigir_rey(p, *heroe, b)?;
                let batalla = self.union_en_batalla(a, b);
                let union = self.estado.politica.responder_anexion(&r, *propuesta, *aceptar, batalla, t).map_err(|e| rechazo(de_union(e)))?;
                self.tr.tocar_todos(Clase::Faccion, [u64::from(a), u64::from(b)]);
                let datos = vec![("propuesta", *propuesta as i64), ("faccionA", i64::from(a)), ("faccionB", i64::from(b)), ("heroe", *heroe as i64)];
                let Some(Union::Anexion { absorbente, absorbida }) = union else {
                    self.hecho_de_relacion(t, "diplomacia.anexion_rechazada", vec![a, b], datos, vec![]);
                    return Ok(vec![]);
                };
                let plan = politica::traslado::anexionar(&mut self.estado.politica, absorbente, absorbida);
                self.trasladar(t, &plan, true);
                self.hecho_de_relacion(t, "diplomacia.anexion", vec![absorbente, absorbida], datos, vec![]);
                Ok(vec![])
            }
            Comando::RetirarAnexion { heroe, propuesta } => {
                let (a, b) = self.propuesta_de_union(*propuesta, t, DeUnion::Anexion)?;
                self.exigir_autoridad(p, *heroe, a)?;
                self.estado.politica.retirar_propuesta(*propuesta, t).map_err(|e| rechazo(de_union(e)))?;
                self.tr.tocar_todos(Clase::Faccion, [u64::from(a), u64::from(b)]);
                let datos = vec![("propuesta", *propuesta as i64), ("faccionA", i64::from(a)), ("faccionB", i64::from(b)), ("heroe", *heroe as i64)];
                self.hecho_de_relacion(t, "diplomacia.anexion_retirada", vec![a, b], datos, vec![]);
                Ok(vec![])
            }
            Comando::ProponerFusion { heroe, a, b, nombre, rey } => {
                self.exigir_rey(p, *heroe, *a)?;
                self.exigir_nombre_de_jugador(nombre, "una Facción", rechazos::FACCION_NOMBRE_LARGO, rechazos::FACCION_NOMBRE_CONTROL)?;
                let id = self.estado.siguiente_id;
                let nombre = self.estado.politica.proponer_fusion(&r, id, *a, *b, nombre, *rey, t).map_err(|e| rechazo(de_union(e)))?.clase.clone();
                let ClaseDePropuesta::Fusion { nombre, .. } = nombre else { unreachable!("es de fusión") };
                self.gastar_ids_hasta(Some(id));
                self.tr.tocar_todos(Clase::Faccion, [u64::from(*a), u64::from(*b)]);
                let datos = vec![("propuesta", id as i64), ("faccionA", i64::from(*a)), ("faccionB", i64::from(*b)), ("heroe", *heroe as i64), ("rey", *rey as i64)];
                self.hecho_de_relacion(t, "diplomacia.fusion_propuesta", vec![*a, *b], datos, vec![("nombre", Dato::Texto(nombre))]);
                Ok(vec![id])
            }
            Comando::ResponderFusion { heroe, propuesta, aceptar } => {
                let (a, b) = self.propuesta_de_union(*propuesta, t, DeUnion::Fusion)?;
                self.exigir_rey(p, *heroe, b)?;
                let batalla = self.union_en_batalla(a, b);
                let union = self.estado.politica.responder_fusion(&r, *propuesta, *aceptar, batalla, t).map_err(|e| rechazo(de_union(e)))?;
                self.tr.tocar_todos(Clase::Faccion, [u64::from(a), u64::from(b)]);
                let mut datos = vec![("propuesta", *propuesta as i64), ("faccionA", i64::from(a)), ("faccionB", i64::from(b)), ("heroe", *heroe as i64)];
                let Some(union) = union else {
                    self.hecho_de_relacion(t, "diplomacia.fusion_rechazada", vec![a, b], datos, vec![]);
                    return Ok(vec![]);
                };
                let c = self.fusionar(t, &union);
                let Union::Fusion { nombre, rey, .. } = union else { unreachable!("es de fusión") };
                datos.extend([("faccion", i64::from(c)), ("rey", rey as i64)]);
                self.hecho_de_relacion(t, "diplomacia.fusion", vec![a, b, c], datos, vec![("nombre", Dato::Texto(nombre))]);
                Ok(vec![u64::from(c)])
            }
            Comando::RetirarFusion { heroe, propuesta } => {
                let (a, b) = self.propuesta_de_union(*propuesta, t, DeUnion::Fusion)?;
                self.exigir_rey(p, *heroe, a)?;
                self.estado.politica.retirar_propuesta(*propuesta, t).map_err(|e| rechazo(de_union(e)))?;
                self.tr.tocar_todos(Clase::Faccion, [u64::from(a), u64::from(b)]);
                let datos = vec![("propuesta", *propuesta as i64), ("faccionA", i64::from(a)), ("faccionB", i64::from(b)), ("heroe", *heroe as i64)];
                self.hecho_de_relacion(t, "diplomacia.fusion_retirada", vec![a, b], datos, vec![]);
                Ok(vec![])
            }
            _ => unreachable!("solo se llama con órdenes de anexión y fusión"),
        }
    }

    fn union_en_batalla(&self, a: u32, b: u32) -> bool {
        let t = self.estado.ahora;
        let de_las_dos = |h: u64| self.estado.militar.heroes.get(&h).and_then(|x| x.faccion).is_some_and(|f| f == a || f == b);
        self.faccion_en_batalla(a) || self.faccion_en_batalla(b) || self.batallas().any(|x| x.activa(t) && x.heroes_que_combaten().any(de_las_dos))
    }

    fn propuesta_de_union(&self, id: u64, t: Instante, clase: DeUnion) -> Result<(u32, u32), Respuesta> {
        let v = self.estado.version;
        let p = self.estado.politica.propuestas.vigente(id, t).map_err(|e| {
            let (c, m) = de_union(e);
            Respuesta::rechazo(c, m, v)
        })?;
        match (&p.clase, clase) {
            (ClaseDePropuesta::Anexion { absorbente, absorbida }, DeUnion::Anexion) => Ok((*absorbente, *absorbida)),
            (ClaseDePropuesta::Fusion { a, b, .. }, DeUnion::Fusion) => Ok((*a, *b)),
            _ => Err(Respuesta::rechazo(rechazos::DIPLOMACIA_PROPUESTA_DESCONOCIDA, if clase == DeUnion::Anexion { "esa propuesta no es de anexión" } else { "esa propuesta no es de fusión" }, v)),
        }
    }

    fn fusionar(&mut self, t: Instante, union: &Union) -> u32 {
        let Union::Fusion { a, b, rey, .. } = *union else { unreachable!("es de fusión") };
        let c = self.siguiente_faccion();
        let de_rey_electo = if self.estado.politica.facciones.get(a).and_then(|f| f.rey) == Some(rey) { a } else { b };
        let rr = self.estado.reglas.economia.comercio.reputacion.clone();
        let rep = self.reputacion(a).max(self.reputacion(b));
        if rep != 0 || self.estado.comercio.reputacion.contains_key(&a) || self.estado.comercio.reputacion.contains_key(&b) {
            self.estado.comercio.reputacion.insert(c, comercio::reputacion::Reputacion::desde(&rr, rep, t, 0));
            self.programar_reputacion(c, t);
        }
        let tec = &mut self.estado.tecnologia;
        if tec.por_faccion.contains_key(&a) || tec.por_faccion.contains_key(&b) {
            let rt = &self.estado.reglas.economia.tecnologia;
            let (x, y) = (tec.de(rt, a), tec.de(rt, b));
            let aparecidas = x.aparecidas.union(y.aparecidas);
            let reveladas = tecnologia::Conjunto(x.reveladas.union(y.reveladas).0 & !aparecidas.0);
            tec.por_faccion.insert(c, tecnologia::TecnologiasFaccion { aparecidas, adoptadas: x.adoptadas.union(y.adoptadas), reveladas });
        }
        for x in self.estado.asentamientos.values_mut() {
            let marca = politica::traslado::marca_tras_fusion(x.capital_de, a, b, de_rey_electo, c);
            if marca != x.capital_de {
                x.capital_de = marca;
                self.tr.tocar(Clase::Asentamiento, x.id);
            }
        }
        let r = self.estado.reglas.economia.politica.clone();
        let planes = politica::traslado::fusionar(&mut self.estado.politica, &r, c, union).expect("la respuesta ya revalidó la fusión");
        self.tr.tocar(Clase::Faccion, u64::from(c));
        for plan in &planes {
            self.trasladar(t, plan, false);
        }
        c
    }

    pub(super) fn trasladar(&mut self, t: Instante, plan: &Plan, anexion: bool) {
        let (origen, destino) = (plan.origen, plan.destino);
        let sin_plazas_antes = self.plazas_de(origen).next().is_none() || self.plazas_de(destino).next().is_none();
        self.tr.tocar_todos(Clase::Faccion, [u64::from(origen), u64::from(destino)]);

        for c in &plan.cambios {
            if let Cambio::Heredado { relacion, .. } | Cambio::Rota { relacion } = c {
                self.tocar_relacion(t, *relacion);
            }
        }
        for c in &plan.cambios {
            if let Cambio::AcuerdoRoto { con } = c {
                self.anotar_acuerdo_roto(t, origen, *con, None);
            }
        }
        for c in &plan.cambios {
            if let Cambio::Derrota { faccion } = c {
                self.tr.tocar(Clase::Faccion, u64::from(*faccion));
            }
        }

        let plazas: Vec<u64> = self.plazas_de(origen).map(|a| a.id).collect();
        for &id in &plazas {
            let a = self.estado.asentamientos.get_mut(&id).expect("existe");
            a.faccion = destino;
            self.estado.encargos.fondos.remove(&id);
            a.resto_tributo = 0;
            if anexion {
                a.de_la_faccion_desde = t;
            }
            self.tr.tocar(Clase::Asentamiento, id);
            self.cambiar_plaza_de_faccion(id, origen, Some(destino));
        }
        for x in self.estado.asentamientos.values_mut().filter(|x| x.capital_de == Some(origen)) {
            x.capital_de = None;
            self.tr.tocar(Clase::Asentamiento, x.id);
        }
        self.trasladar_residentes(t, origen, destino, &plazas);
        if !plazas.is_empty() && self.estado.politica.facciones.get(destino).is_some_and(|f| f.derrota.is_some()) {
            self.estado.politica.facciones.anular_derrota(destino);
        }

        let nuevos: Vec<u64> = plan.cambios.iter().find_map(|c| if let Cambio::Ciudadanos { nuevos } = c { Some(nuevos.clone()) } else { None }).unwrap_or_default();
        for &h in &nuevos {
            self.tras_cambiar_de_faccion(t, h, Some(origen));
        }
        self.mirar_misiones_de_faccion(t, destino);

        let columnas: Vec<u64> = self.estado.ejercitos.values().filter(|e| e.columna.faccion == Some(origen)).map(|e| e.id).collect();
        for id in columnas {
            self.estado.ejercitos.get_mut(&id).expect("existe").columna.faccion = Some(destino);
            self.tr.tocar(Clase::Ejercito, id);
        }
        let convocatorias: Vec<u64> = self.estado.militar.convocatorias.values().filter(|c| c.faccion == origen).map(|c| c.id).collect();
        for id in convocatorias {
            self.estado.militar.convocatorias.get_mut(&id).expect("existe").faccion = destino;
            self.tr.tocar(Clase::Convocatoria, id);
        }
        let fundaciones: Vec<u64> = self.estado.fundacion.caravanas.values().filter(|c| c.faccion == Some(origen)).map(|c| c.id).collect();
        for id in fundaciones {
            self.estado.fundacion.caravanas.get_mut(&id).expect("existe").faccion = Some(destino);
            self.tr.tocar(Clase::Caravana, id);
        }
        self.estado.comercio.red.trasladar_faccion(origen, destino);
        let cercos: Vec<u64> = self.estado.cercos.cercos.values().filter(|c| c.atacante == origen).map(|c| c.id).collect();
        for id in cercos {
            let c = self.cerco_mut(id).expect("existe");
            c.atacante = destino;
            let defensor = c.defensor;
            if !self.son_amigas(destino, defensor) && !self.estado.politica.relaciones.en_guerra(destino, defensor) {
                self.declarar_guerra(t, destino, defensor);
            }
        }

        if self.estado.comercio.reputacion.remove(&origen).is_some() {
            self.estado.generaciones.subir(crate::estado_comercio::entidad_reputacion(origen));
        }
        self.estado.tecnologia.por_faccion.remove(&origen);
        for p in self.estado.tecnologia.primeros.iter_mut().flatten().filter(|p| p.faccion == origen) {
            p.faccion = destino;
        }

        self.uniones_de_memoria.push((origen, destino));

        if sin_plazas_antes {
            self.reprogramar_anillos(t);
        }

        let movidas: BTreeSet<u64> = plazas.iter().copied().collect();
        let ciudadanos: BTreeSet<u64> = nuevos.iter().copied().collect();
        let dentro: Vec<u64> = self
            .heroes()
            .filter(|h| {
                let plaza = match h.heroe.presencia.ubicacion {
                    Ubicacion::Asentamiento(a) => Some(u64::from(a)),
                    Ubicacion::Pueblo(x) => self.pueblo(x).map(|(m, _)| m),
                    Ubicacion::Avanzada(x) => self.avanzada(x).and_then(|(m, _)| m),
                    Ubicacion::Cerco(_) | Ubicacion::Columna(_) | Ubicacion::Mercenarios(_) | Ubicacion::Caravana(_) | Ubicacion::Desconectado(_) => None,
                };
                plaza.is_some_and(|p| movidas.contains(&p) || ciudadanos.contains(&h.heroe.id))
            })
            .map(|h| h.heroe.id)
            .collect();
        for h in dentro {
            self.echar_si_ya_no_entra(t, h, super::dentro::MOTIVO_CAMBIA_DE_DUENO);
        }
    }

    pub(super) fn fundir_memorias(&mut self) {
        for (origen, destino) in std::mem::take(&mut self.uniones_de_memoria) {
            let propio = |n: &Nucleo, s: Sitio| match s {
                Sitio::Plaza(id) => n.estado.asentamientos.get(&id).is_some_and(|a| a.faccion == destino),
                Sitio::Pueblo(id) => n.pueblo(id).is_some_and(|(m, _)| n.estado.asentamientos.get(&m).is_some_and(|a| a.faccion == destino)),
                Sitio::Avanzada(id) => n.avanzada(id).and_then(|(m, _)| m).is_some_and(|m| n.estado.asentamientos.get(&m).is_some_and(|a| a.faccion == destino)),
            };
            let mut mem = std::mem::take(&mut self.estado.memoria);
            if let Some(m) = mem.exploracion.remove(&origen) {
                match mem.exploracion.get_mut(&destino) {
                    Some(d) => d.fundir(&m),
                    None => {
                        mem.exploracion.insert(destino, m);
                    }
                }
            }
            if let Some(fichas) = mem.fichas.remove(&origen) {
                let de = mem.fichas.entry(destino).or_default();
                for (s, f) in fichas.into_iter().filter(|&(s, _)| !propio(self, s)) {
                    de.entry(s).or_insert(f);
                }
                if de.is_empty() {
                    mem.fichas.remove(&destino);
                }
            }
            if let Some(informes) = mem.informes.remove(&origen) {
                let de = mem.informes.entry(destino).or_default();
                for (plaza, i) in informes.into_iter().filter(|&(p, _)| !propio(self, Sitio::Plaza(p))) {
                    de.entry(plaza).or_insert(i);
                }
                if de.is_empty() {
                    mem.informes.remove(&destino);
                }
            }
            mem.miradas.iter_mut().filter(|m| m.faccion == origen).for_each(|m| m.faccion = destino);
            self.estado.memoria = mem;
        }
    }
}

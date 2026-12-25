use super::*;
use crate::proyeccion::vista::{Mirada, Perspectiva};
use militar::escuadra::Contenedor;
use crate::comando::ObjetivoAtaque;
use crate::estado_combate::OrigenBandidos;
use contrato::v1::TipoEntidad;
use objetos::{entregar, Destino, Pieza};
use vision::Rect;
use crate::estado::{entidad_encargo, entidad_encargo_automatico, Dato, DIA, PRIO_ENCARGO};
use crate::estado_encargos::{Aceptacion, Cupo, DiaDeHeroe, DuenoEncargo, EncargoDeTablon, ObjetivoEncargo, Paga};
use crate::memoria::Sitio;
use asentamiento::{Cargo, Recurso, Tipo};
use politica::faccion::Rango;
use std::collections::BTreeSet;

const MINUTO: Instante = 60_000;
const CARGO_GENERAL: u8 = 2;
const CARGO_REY: u8 = 5;
const CARGO_EMBAJADOR: u8 = 6;

fn cerco_del_dueno(d: DuenoEncargo) -> Option<u64> {
    match d {
        DuenoEncargo::Cerco(x) => Some(x),
        DuenoEncargo::Ciudad(_) | DuenoEncargo::Faccion(_) => None,
    }
}

fn cargo_de_objetivo(o: &ObjetivoEncargo) -> &'static [(u8, Cargo)] {
    const TESORERO: (u8, Cargo) = (1, Cargo::Tesorero);
    const GENERAL: (u8, Cargo) = (CARGO_GENERAL, Cargo::General);
    const OBRAS: (u8, Cargo) = (3, Cargo::MaestroObras);
    const CARAVANAS: (u8, Cargo) = (4, Cargo::MaestroCaravanas);
    match o {
        ObjetivoEncargo::Porte { .. } => &[TESORERO, CARAVANAS],
        ObjetivoEncargo::Material { .. } => &[OBRAS, TESORERO],
        ObjetivoEncargo::Escolta { .. } => &[CARAVANAS, GENERAL],
        ObjetivoEncargo::Limpieza { .. } | ObjetivoEncargo::Guarnicion { .. } | ObjetivoEncargo::Ataque { .. } | ObjetivoEncargo::Salida | ObjetivoEncargo::Asalto => &[GENERAL],
    }
}

impl Nucleo {
    pub(super) fn ejecutar_tablon(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::ColgarEncargo { .. } => return self.colgar_encargo(t, p),
            Comando::AceptarEncargo { heroe, encargo } => self.aceptar_encargo(t, p, *heroe, *encargo)?,
            Comando::DejarEncargo { heroe, encargo } => self.dejar_encargo(t, p, *heroe, *encargo)?,
            Comando::RetirarEncargo { heroe, encargo } => self.retirar_encargo(t, p, *heroe, *encargo)?,
            Comando::CobrarEncargo { heroe, encargo } => self.cobrar_encargo(t, p, *heroe, *encargo)?,
            Comando::PremiarEncargo { heroe, encargo, premio } => self.premiar_encargo(t, p, *heroe, *encargo, *premio)?,
            _ => unreachable!("solo se llama con las órdenes del tablón"),
        }
        Ok(vec![])
    }

    fn no_encargo(&self, codigo: &'static str, mensaje: &str) -> Respuesta {
        Respuesta::rechazo(codigo, mensaje, self.estado.version)
    }

    fn ciudad_de_sitio(&self, s: Sitio) -> Option<u64> {
        match s {
            Sitio::Plaza(x) => self.estado.asentamientos.contains_key(&x).then_some(x),
            Sitio::Pueblo(x) => self.pueblo(x).map(|(madre, _)| madre),
            Sitio::Avanzada(x) => self.avanzada(x).and_then(|(madre, _)| madre),
        }
    }

    fn hay_obra(&self, s: Sitio) -> bool {
        match s {
            Sitio::Plaza(_) => false,
            Sitio::Pueblo(x) => self.pueblo(x).is_some_and(|(_, p)| !p.falta().is_empty()),
            Sitio::Avanzada(x) => self.avanzada(x).is_some_and(|(_, a)| a.obra.as_ref().is_some_and(|o| !o.falta().is_empty())),
        }
    }

    fn plaza_de_faccion(&self, plaza: u64, faccion: u32) -> bool {
        self.estado.asentamientos.get(&plaza).is_some_and(|a| a.faccion == faccion && !a.economia.destruido)
    }

    fn faccion_del_objetivo(&self, o: ObjetivoAtaque) -> Option<u32> {
        let de_plaza = |x: u64| self.estado.asentamientos.get(&x).map(|a| a.faccion);
        match o {
            ObjetivoAtaque::Asentamiento(x) => de_plaza(x),
            ObjetivoAtaque::Pueblo(x) => de_plaza(self.ciudad_de_sitio(Sitio::Pueblo(x))?),
            ObjetivoAtaque::Avanzada(x) => de_plaza(self.ciudad_de_sitio(Sitio::Avanzada(x))?),
            ObjetivoAtaque::Caravana(x) => de_plaza(u64::from(self.estado.comercio.caravana(x)?.origen)),
            ObjetivoAtaque::Ejercito(x) => self.ejercito(x)?.columna.faccion,
            ObjetivoAtaque::Campamento(_) | ObjetivoAtaque::Cerco(_) => None,
        }
    }

    fn dueno_en_pie(&self, e: &EncargoDeTablon) -> bool {
        match e.dueno {
            DuenoEncargo::Ciudad(x) => self.plaza_de_faccion(x, e.faccion),
            DuenoEncargo::Faccion(f) => self.faccion(f).is_some(),
            DuenoEncargo::Cerco(x) => self.cerco(x).is_some_and(|c| c.atacante == e.faccion),
        }
    }

    fn vigente(&self, e: &EncargoDeTablon) -> bool {
        if let DuenoEncargo::Cerco(x) = e.dueno {
            return self.vigente_en_cerco(x, e);
        }
        let propio = |s: Sitio| self.ciudad_de_sitio(s).is_some_and(|c| self.plaza_de_faccion(c, e.faccion) && !matches!(e.dueno, DuenoEncargo::Ciudad(x) if x != c));
        match e.objetivo {
            ObjetivoEncargo::Porte { destino, origen, .. } => self.plaza_de_faccion(destino, e.faccion) && origen.is_none_or(|o| o != destino && self.plaza_de_faccion(o, e.faccion)),
            ObjetivoEncargo::Material { sitio, .. } => propio(sitio) && (!e.obra || self.hay_obra(sitio)),
            ObjetivoEncargo::Guarnicion { sitio } => propio(sitio),
            ObjetivoEncargo::Escolta { caravana } => self.estado.comercio.caravana(caravana).is_some_and(|k| self.plaza_de_faccion(u64::from(k.origen), e.faccion)),
            ObjetivoEncargo::Limpieza { campamento } => self.estado.combate.bandidos.contains_key(&campamento),
            ObjetivoEncargo::Ataque { objetivo } => self.faccion_del_objetivo(objetivo).is_some_and(|f| f != e.faccion && self.estado.relacion(e.faccion, f) == Some(crate::estado_militar::Relacion::Guerra)),
            ObjetivoEncargo::Salida | ObjetivoEncargo::Asalto => false,
        }
    }

    fn vigente_en_cerco(&self, cerco: u64, e: &EncargoDeTablon) -> bool {
        let Some(c) = self.cerco(cerco).filter(|c| c.atacante == e.faccion) else { return false };
        let ajeno = |f: Option<u32>| f.is_some_and(|f| f != e.faccion);
        match e.objetivo {
            ObjetivoEncargo::Material { recurso: Recurso::Trigo | Recurso::Madera | Recurso::Piedra, sitio } => sitio == Sitio::Plaza(c.plaza),
            ObjetivoEncargo::Escolta { caravana } => self.estado.comercio.caravana(caravana).is_some_and(|k| self.plaza_de_faccion(u64::from(k.origen), e.faccion)),
            ObjetivoEncargo::Ataque { objetivo: o @ (ObjetivoAtaque::Ejercito(_) | ObjetivoAtaque::Caravana(_)) } => ajeno(self.faccion_del_objetivo(o)),
            ObjetivoEncargo::Salida | ObjetivoEncargo::Asalto => true,
            _ => false,
        }
    }

    fn conocido(&self, e: &EncargoDeTablon) -> bool {
        let mirada = || Mirada::de(self, Perspectiva::Faccion(e.faccion));
        let sitio = |s: Sitio, p: Option<Punto>| {
            let m = mirada();
            p.is_some_and(|p| m.ve(p)) || m.recuerda(s)
        };
        let avistado = |tipo: TipoEntidad, id: u64| {
            let todo = Rect { min: Punto::new(Mil::MIN, Mil::MIN), max: Punto::new(Mil::MAX, Mil::MAX) };
            mirada().contenido(None, todo, &Default::default()).iter().any(|v| v.clave == (tipo as i32, id))
        };
        match e.objetivo {
            ObjetivoEncargo::Limpieza { campamento } => self.estado.combate.bandidos.get(&campamento).is_some_and(|c| {
                matches!((c.origen, e.dueno), (OrigenBandidos::Descontento(p), DuenoEncargo::Ciudad(x)) if p == x) || mirada().ve(c.posicion)
            }),
            ObjetivoEncargo::Ataque { objetivo } => match objetivo {
                ObjetivoAtaque::Asentamiento(x) => sitio(Sitio::Plaza(x), self.estado.asentamientos.get(&x).map(|a| a.posicion)),
                ObjetivoAtaque::Pueblo(x) => sitio(Sitio::Pueblo(x), self.pueblo(x).and_then(|(_, p)| self.posicion_del_pueblo(p))),
                ObjetivoAtaque::Avanzada(x) => sitio(Sitio::Avanzada(x), self.avanzada(x).map(|(_, a)| a.posicion)),
                ObjetivoAtaque::Ejercito(x) => avistado(TipoEntidad::Ejercito, x),
                ObjetivoAtaque::Caravana(x) => avistado(TipoEntidad::Caravana, x),
                ObjetivoAtaque::Campamento(_) | ObjetivoAtaque::Cerco(_) => false,
            },
            _ => true,
        }
    }

    fn elegible(&self, e: &EncargoDeTablon, heroe: u64) -> bool {
        !self.es_marcado(heroe)
            && match e.dueno {
                DuenoEncargo::Ciudad(x) => u32::try_from(x).is_ok_and(|x| self.reside_como_miembro(heroe, x)),
                DuenoEncargo::Faccion(f) => self.faccion(f).is_some_and(|f| f.rango(heroe).is_some()),
                DuenoEncargo::Cerco(x) => self.cerco(x).is_some_and(|c| c.atacante == e.faccion && self.cerco_admite(c, heroe)),
            }
    }

    pub(crate) fn abiertos_de(&self, d: DuenoEncargo) -> usize {
        self.estado.encargos.encargos.values().filter(|e| e.dueno == d && !e.cerrado).count()
    }

    pub(crate) fn tope_de_abiertos(&self, d: DuenoEncargo) -> usize {
        let r = &self.estado.reglas.economia.encargos;
        match d {
            DuenoEncargo::Ciudad(x) if self.estado.asentamientos.get(&x).is_some_and(|a| a.economia.edificios.iter().any(|x| x.tipo == Tipo::SalaConsejo && x.activo())) => r.abiertos_ciudad_con_sala,
            DuenoEncargo::Ciudad(_) => r.abiertos_ciudad,
            DuenoEncargo::Cerco(_) => r.cerco.del_mando,
            DuenoEncargo::Faccion(_) => r.abiertos_faccion,
        }
    }

    fn cupo_de(&self, plaza: u64, t: Instante) -> Cupo {
        self.estado.encargos.cupos.get(&plaza).copied().unwrap_or_default().en(t.div_euclid(DIA))
    }

    fn cupo_del_nivel(&self, plaza: u64) -> [u32; 4] {
        let r = &self.estado.reglas.economia.encargos;
        let nivel = self.estado.asentamientos.get(&plaza).map_or(1, |a| a.economia.nivel_actual()).max(1) as usize;
        let mut fila = r.cupo_por_nivel[nivel.min(r.cupo_por_nivel.len()) - 1];
        let era = self.estado.reglas.economia.tecnologia.eras[usize::from(self.estado.tecnologia.era)].orden;
        if era < r.planos_3_desde_era {
            fila[3] = 0;
        }
        fila
    }

    pub(crate) fn cupo_restante(&self, plaza: u64, t: Instante) -> [u32; 4] {
        let (c, fila) = (self.cupo_de(plaza, t), self.cupo_del_nivel(plaza));
        [fila[0].saturating_sub(c.heroe), fila[1].saturating_sub(c.unidad), fila[2].saturating_sub(c.planos_2), fila[3].saturating_sub(c.planos_3)]
    }

    fn gastar_cupo(&mut self, t: Instante, plaza: u64, por_persona: Paga, personas: u32) -> Result<Cupo, Respuesta> {
        let libre = self.cupo_restante(plaza, t);
        let pide = [por_persona.medallas_heroe, por_persona.medallas_unidad, por_persona.planos_2, por_persona.planos_3];
        let total = |i: usize| pide[i].checked_mul(personas).filter(|&n| n <= libre[i]);
        let [Some(h), Some(u), Some(p2), Some(p3)] = std::array::from_fn(total) else {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_CUPO, "el cupo de medallas y planos de la ciudad no da para tanto"));
        };
        let mut c = self.cupo_de(plaza, t);
        c.heroe += h;
        c.unidad += u;
        c.planos_2 += p2;
        c.planos_3 += p3;
        if [h, u, p2, p3] != [0; 4] {
            self.estado.encargos.cupos.insert(plaza, c);
        }
        Ok(Cupo { heroe: h, unidad: u, planos_2: p2, planos_3: p3, ..c })
    }

    fn apuntar_prometido(&mut self, id: u64, gasto: Cupo) {
        if [gasto.heroe, gasto.unidad, gasto.planos_2, gasto.planos_3] == [0; 4] {
            return;
        }
        let p = self.estado.encargos.prometido.entry(id).or_default();
        *p = p.en(gasto.dia);
        p.heroe += gasto.heroe;
        p.unidad += gasto.unidad;
        p.planos_2 += gasto.planos_2;
        p.planos_3 += gasto.planos_3;
    }

    fn devolver_cupo(&mut self, t: Instante, plaza: u64, id: u64) {
        let Some(p) = self.estado.encargos.prometido.get(&id) else { return };
        let p = p.en(t.div_euclid(DIA));
        let mut c = self.cupo_de(plaza, t);
        c.heroe -= p.heroe;
        c.unidad -= p.unidad;
        c.planos_2 -= p.planos_2;
        c.planos_3 -= p.planos_3;
        self.estado.encargos.cupos.insert(plaza, c);
    }

    pub(crate) fn fondo_publicado(&self, plaza: u64) -> u64 {
        let real = || self.estado.asentamientos.get(&plaza).map_or(0, |a| a.forja.fondo);
        u64::try_from(self.estado.encargos.fondos.get(&plaza).copied().unwrap_or_else(real)).unwrap_or(0)
    }

    fn tocar_encargo(&mut self, dueno: DuenoEncargo, pagadora: u64) {
        if let DuenoEncargo::Cerco(x) = dueno {
            return self.tr.tocar(Clase::Cerco, x);
        }
        if let Some(a) = self.estado.asentamientos.get(&pagadora) {
            self.estado.encargos.fondos.insert(pagadora, a.forja.fondo);
            self.tr.tocar_todos(Clase::Faccion, a.capital_de.map(u64::from));
        }
        self.tr.tocar(Clase::Asentamiento, pagadora);
        match dueno {
            DuenoEncargo::Ciudad(x) => self.tr.tocar(Clase::Asentamiento, x),
            DuenoEncargo::Faccion(f) => self.tr.tocar(Clase::Faccion, u64::from(f)),
            DuenoEncargo::Cerco(_) => unreachable!("sale antes"),
        }
    }

    fn hecho_de_encargo(&mut self, t: Instante, codigo: &'static str, id: u64, heroe: Option<u64>) {
        let Some(e) = self.estado.encargos.encargos.get(&id) else { return };
        let (plazas, facciones) = match e.dueno {
            DuenoEncargo::Ciudad(x) => (vec![x], vec![]),
            DuenoEncargo::Faccion(f) => (vec![], vec![f]),
            DuenoEncargo::Cerco(_) => (vec![], vec![e.faccion]),
        };
        let valores = vec![("encargoId", Dato::Texto(ids::encargo(id)))];
        let datos = heroe.map(|h| ("heroe", h as i64)).into_iter().collect();
        let evento = EventoNucleo { asentamientos: plazas, facciones, heroes: heroe.into_iter().collect(), valores, ..EventoNucleo::nuevo(codigo, t, datos) };
        self.tr.emitir(&self.estado, evento);
    }

    fn publicar_encargo(&mut self, t: Instante, e: EncargoDeTablon) -> u64 {
        let id = self.estado.siguiente_id;
        self.estado.siguiente_id += 1;
        let (dueno, pagadora, hasta) = (e.dueno, e.pagadora, e.hasta);
        self.estado.encargos.encargos.insert(id, e);
        let entidad = entidad_encargo(id);
        self.estado.cola.programar(hasta, PRIO_ENCARGO, self.estado.generaciones.clave(entidad), Carga::Encargo);
        self.tocar_encargo(dueno, pagadora);
        self.hecho_de_encargo(t, "encargo.colgado", id, None);
        id
    }

    fn colgar_encargo(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        let Comando::ColgarEncargo { heroe, dueno, objetivo, cantidad, puestos, plazo, paga, ref texto } = p.comando else { unreachable!("solo se llama al colgar") };
        self.autorizar_heroe(p, heroe, false)?;
        let sin_cargo = || self.no_encargo(rechazos::ENCARGO_SIN_CARGO, "tu cargo no cuelga ese encargo");
        let (faccion, pagadora, cargo) = match dueno {
            DuenoEncargo::Ciudad(x) => {
                self.plaza_o_rechazo(x)?;
                self.rechazar_si_tomada(p, x)?;
                let a = &self.estado.asentamientos[&x];
                let cargo = if a.cargos.es_titular(Cargo::Gobernador, heroe) { Some(0) } else { cargo_de_objetivo(&objetivo).iter().find(|&&(_, c)| a.cargos.es_titular(c, heroe)).map(|&(n, _)| n) };
                (a.faccion, x, cargo.ok_or_else(sin_cargo)?)
            }
            DuenoEncargo::Faccion(f) => {
                let x = self.faccion(f).ok_or_else(sin_cargo)?;
                let cargo = if x.rey == Some(heroe) { CARGO_REY } else if x.embajador == Some(heroe) { CARGO_EMBAJADOR } else { return Err(sin_cargo()) };
                let capital = self.capital_de(f).ok_or_else(|| self.no_encargo(rechazos::ENCARGO_SIN_FONDOS, "la Facción no tiene capital de la que pagar"))?;
                (f, capital, cargo)
            }
            DuenoEncargo::Cerco(x) => {
                let c = self.cerco(x).ok_or_else(|| self.no_encargo(rechazos::TABLON_DESCONOCIDO, "no hay ese tablón"))?;
                self.exigir_mando(heroe, c).map_err(|_| sin_cargo())?;
                let rey = self.faccion(c.atacante).is_some_and(|f| f.rey == Some(heroe));
                (c.atacante, c.plaza, if rey { CARGO_REY } else { CARGO_GENERAL })
            }
        };
        if self.es_marcado(heroe) {
            return Err(sin_cargo());
        }
        let r = self.estado.reglas.economia.encargos.clone();
        let cantidad = if objetivo.de_carga() { base::entero(cantidad) } else { cantidad };
        let de_una_vez = matches!(objetivo, ObjetivoEncargo::Escolta { .. } | ObjetivoEncargo::Limpieza { .. } | ObjetivoEncargo::Ataque { .. } | ObjetivoEncargo::Salida | ObjetivoEncargo::Asalto);
        let guardia_larga = matches!(objetivo, ObjetivoEncargo::Guarnicion { .. }) && cantidad > plazo / MINUTO;
        let negativa = paga.monedas < 0;
        let poca = matches!((dueno, objetivo), (DuenoEncargo::Cerco(_), ObjetivoEncargo::Material { recurso, .. }) if cantidad < r.cerco.unidad[usize::from(recurso != Recurso::Trigo)]);
        if poca || cantidad <= 0 || puestos == 0 || plazo <= 0 || plazo > r.plazo_maximo || (de_una_vez && cantidad != 1) || guardia_larga || negativa || paga.medallas_heroe > r.medallas_heroe_por_dia {
            return Err(self.no_encargo(rechazos::ENCARGO_CIFRAS_INVALIDAS, "cantidad, puestos, plazo o paga fuera de rango"));
        }
        let maximo = self.estado.reglas.economia.politica.texto_jugador_maximo;
        self.exigir_texto_de_jugador(texto, "el texto del encargo", maximo, rechazos::ENCARGO_TEXTO_LARGO, rechazos::ENCARGO_TEXTO_CONTROL)?;
        let obra = matches!(objetivo, ObjetivoEncargo::Material { sitio, .. } if self.hay_obra(sitio));
        let e = EncargoDeTablon { dueno, objetivo, cantidad, puestos, hasta: t + plazo, paga, texto: texto.trim().to_owned(), autor: heroe, cargo, faccion, pagadora, obra, cerrado: false, aceptaciones: Default::default() };
        if !self.vigente(&e) || !self.conocido(&e) || matches!(objetivo, ObjetivoEncargo::Guarnicion { sitio } if !self.cabe_guardia(sitio)) {
            return Err(self.no_encargo(rechazos::ENCARGO_OBJETIVO_INVALIDO, "ese objetivo no vale para este tablón"));
        }
        if self.abiertos_de(dueno) >= self.tope_de_abiertos(dueno) {
            return Err(self.no_encargo(rechazos::ENCARGO_TOPE_ABIERTOS, "el tablón ya no admite más encargos abiertos"));
        }
        let monedas = paga.monedas.checked_mul(i64::from(puestos)).filter(|&n| n <= self.estado.asentamientos[&pagadora].forja.fondo);
        let monedas = monedas.ok_or_else(|| self.no_encargo(rechazos::ENCARGO_SIN_FONDOS, "el fondo no cubre la paga de todos los puestos"))?;
        if matches!(dueno, DuenoEncargo::Cerco(_)) && paga != Paga::default() {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_CUPO, "el tablón del cerco paga solo Participación"));
        }
        if cargo != 0 && paga != (Paga { monedas: paga.monedas, ..Default::default() }) {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_CUPO, "medallas y planos solo los promete el Gobernador, y nunca el tablón de la Facción"));
        }
        let gasto = match dueno {
            DuenoEncargo::Ciudad(x) => self.gastar_cupo(t, x, paga, puestos)?,
            _ => Cupo::default(),
        };
        self.estado.asentamientos.get_mut(&pagadora).expect("existe").forja.fondo -= monedas;
        let id = self.publicar_encargo(t, e);
        self.apuntar_prometido(id, gasto);
        Ok(vec![id])
    }

    fn encargo_o_rechazo(&self, id: u64) -> Result<&EncargoDeTablon, Respuesta> {
        self.estado.encargos.encargos.get(&id).ok_or_else(|| self.no_encargo(rechazos::ENCARGO_DESCONOCIDO, "no hay ese encargo"))
    }

    fn aceptar_encargo(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let e = self.encargo_o_rechazo(id)?;
        if e.cerrado || e.hasta <= t {
            return Err(self.no_encargo(rechazos::ENCARGO_CERRADO, "ese encargo ya está cerrado"));
        }
        if let DuenoEncargo::Ciudad(x) = e.dueno {
            self.rechazar_si_tomada(p, x)?;
        }
        if !self.elegible(e, heroe) {
            return Err(self.no_encargo(rechazos::ENCARGO_NO_ELEGIBLE, "ese tablón es para los residentes de la ciudad o los ciudadanos de la Facción"));
        }
        if matches!(e.objetivo, ObjetivoEncargo::Porte { origen: Some(_), .. }) && self.faccion(e.faccion).and_then(|f| f.rango(heroe)).is_none_or(|r| r == Rango::Recluta) {
            return Err(self.no_encargo(rechazos::ENCARGO_PIDE_MIEMBRO, "un porte que saca del almacén es para Miembros"));
        }
        if e.aceptaciones.contains_key(&heroe) {
            return Err(self.no_encargo(rechazos::ENCARGO_YA_ACEPTADO, "ya lo tienes aceptado"));
        }
        if e.aceptaciones.len() >= e.puestos as usize {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_PUESTOS, "no quedan puestos"));
        }
        let (dueno, pagadora) = (e.dueno, e.pagadora);
        self.estado.encargos.encargos.get_mut(&id).expect("existe").aceptaciones.insert(heroe, Aceptacion::default());
        self.tocar_encargo(dueno, pagadora);
        self.hecho_de_encargo(t, "encargo.aceptado", id, Some(heroe));
        Ok(())
    }

    fn dejar_encargo(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let e = self.encargo_o_rechazo(id)?;
        if e.aceptaciones.get(&heroe).is_none_or(|a| a.cumplida) {
            return Err(self.no_encargo(rechazos::ENCARGO_NO_ACEPTADO, "no tienes ese encargo en curso"));
        }
        let (dueno, pagadora) = (e.dueno, e.pagadora);
        self.estado.encargos.encargos.get_mut(&id).expect("existe").aceptaciones.remove(&heroe);
        self.tocar_encargo(dueno, pagadora);
        self.hecho_de_encargo(t, "encargo.dejado", id, Some(heroe));
        Ok(())
    }

    fn retirar_encargo(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let e = self.encargo_o_rechazo(id)?;
        let manda = match e.dueno {
            DuenoEncargo::Ciudad(x) => self.estado.asentamientos.get(&x).is_some_and(|a| a.cargos.es_titular(Cargo::Gobernador, heroe)),
            DuenoEncargo::Faccion(f) => self.faccion(f).is_some_and(|f| f.rey == Some(heroe)),
            DuenoEncargo::Cerco(_) => self.faccion(e.faccion).is_some_and(|f| f.rey == Some(heroe)),
        };
        if (e.autor != heroe && !manda) || self.es_marcado(heroe) {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_CARGO, "solo lo retira quien lo colgó o quien manda el tablón"));
        }
        if !e.aceptaciones.is_empty() {
            return Err(self.no_encargo(rechazos::ENCARGO_CON_ACEPTADOS, "ya lo ha aceptado alguien"));
        }
        if let DuenoEncargo::Ciudad(x) = e.dueno {
            self.devolver_cupo(t, x, id);
        }
        self.hecho_de_encargo(t, "encargo.retirado", id, None);
        self.quitar_encargo(id);
        Ok(())
    }

    fn cobrar_encargo(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let e = self.encargo_o_rechazo(id)?;
        if self.es_marcado(heroe) || e.aceptaciones.get(&heroe).is_none_or(|a| !a.cumplida || a.cobrada) {
            return Err(self.no_encargo(rechazos::ENCARGO_NADA_QUE_COBRAR, "no tienes nada que cobrar de ese encargo"));
        }
        let (dueno, pagadora, paga) = (e.dueno, e.pagadora, e.paga);
        let dia = self.dia_de_heroe(heroe, t);
        let tope = self.estado.reglas.economia.encargos.medallas_heroe_por_dia;
        if dia.medallas + paga.medallas_heroe > tope {
            return Err(self.no_encargo(rechazos::ENCARGO_TOPE_MEDALLAS, "hoy ya no puedes cobrar más medallas de héroe del tablón: mañana sigue ahí"));
        }
        let objetos = [("medalla_heroe_muy_pequena", paga.medallas_heroe), ("medalla_tropa_pequena", paga.medallas_unidad), ("plano_2", paga.planos_2), ("plano_3", paga.planos_3)];
        let objetos: Vec<(String, u32)> = objetos.into_iter().filter(|&(_, n)| n > 0).map(|(o, n)| (o.to_owned(), n)).collect();
        let catalogo = &self.estado.reglas.economia.militar.objetos;
        let h = &self.heroe(heroe).expect("autorizado").heroe;
        let (mut mochila, mut almacen) = (h.mochila.clone(), h.almacen_objetos.clone());
        if !objetos.iter().all(|(o, n)| matches!(entregar(&mut mochila, &mut almacen, catalogo, Pieza::del_catalogo(o), *n), Ok(Destino::Mochila | Destino::Almacen))) {
            return Err(self.no_encargo(rechazos::MOCHILA_LLENA, "no te cabe la paga en la mochila ni en el almacén de objetos: haz sitio y cobra después"));
        }
        if paga.medallas_heroe > 0 {
            self.estado.encargos.dias.insert(heroe, DiaDeHeroe { medallas: dia.medallas + paga.medallas_heroe, ..dia });
        }
        let e = self.estado.encargos.encargos.get_mut(&id).expect("existe");
        e.aceptaciones.get_mut(&heroe).expect("aceptado").cobrada = true;
        let acabado = e.cerrado && e.aceptaciones.values().all(|a| !a.cumplida || a.cobrada);
        self.heroe_mut(heroe).heroe.monedas += paga.monedas;
        self.entregar_objetos(t, heroe, "encargo", objetos);
        self.tr.tocar(Clase::Heroe, heroe);
        self.tocar_encargo(dueno, pagadora);
        self.hecho_de_encargo(t, "encargo.cobrado", id, Some(heroe));
        self.avance(t, crate::misiones::Dueno::Heroe(heroe), "encargos_cobrados", 1);
        if acabado {
            self.quitar_encargo(id);
        }
        Ok(())
    }

    fn premiar_encargo(&mut self, t: Instante, p: &Peticion, heroe: u64, id: u64, premio: Paga) -> Result<(), Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let e = self.encargo_o_rechazo(id)?;
        let DuenoEncargo::Ciudad(plaza) = e.dueno else { return Err(self.no_encargo(rechazos::ENCARGO_SIN_CUPO, "solo se premian los encargos de una ciudad")) };
        self.rechazar_si_tomada(p, plaza)?;
        if self.es_marcado(heroe) || !self.estado.asentamientos.get(&plaza).is_some_and(|a| a.cargos.es_titular(Cargo::Gobernador, heroe)) || e.autor == heroe {
            return Err(self.no_encargo(rechazos::ENCARGO_SIN_CARGO, "premia el Gobernador el encargo de otro cargo"));
        }
        if e.cerrado || e.hasta <= t {
            return Err(self.no_encargo(rechazos::ENCARGO_CERRADO, "ese encargo ya está cerrado"));
        }
        let suma = |a: u32, b: u32| a.saturating_add(b);
        let medallas_heroe = suma(e.paga.medallas_heroe, premio.medallas_heroe);
        let tope = self.estado.reglas.economia.encargos.medallas_heroe_por_dia;
        if premio.monedas != 0 || premio == Paga::default() || medallas_heroe > tope {
            return Err(self.no_encargo(rechazos::ENCARGO_CIFRAS_INVALIDAS, "el premio son medallas o planos, con el tope de medallas por persona"));
        }
        let paga = Paga { monedas: e.paga.monedas, medallas_heroe, medallas_unidad: suma(e.paga.medallas_unidad, premio.medallas_unidad), planos_2: suma(e.paga.planos_2, premio.planos_2), planos_3: suma(e.paga.planos_3, premio.planos_3) };
        let (pagadora, personas) = (e.pagadora, e.puestos.saturating_sub(u32::try_from(e.aceptaciones.values().filter(|a| a.cobrada).count()).unwrap_or(u32::MAX)));
        let gasto = self.gastar_cupo(t, plaza, premio, personas)?;
        self.apuntar_prometido(id, gasto);
        self.estado.encargos.encargos.get_mut(&id).expect("existe").paga = paga;
        self.tocar_encargo(DuenoEncargo::Ciudad(plaza), pagadora);
        self.hecho_de_encargo(t, "encargo.premiado", id, None);
        Ok(())
    }

    fn devolver(&mut self, dueno: DuenoEncargo, pagadora: u64, monedas: i64, puestos: usize) -> u64 {
        let destino = match dueno {
            DuenoEncargo::Faccion(f) => self.capital_de(f).or_else(|| Some(pagadora).filter(|&x| self.plaza_de_faccion(x, f))),
            _ => Some(pagadora),
        };
        let Some(destino) = destino else { return pagadora };
        if let Some(a) = self.estado.asentamientos.get_mut(&destino) {
            a.forja.fondo += monedas * puestos as i64;
        }
        destino
    }

    fn quitar_encargo(&mut self, id: u64) {
        let Some(e) = self.estado.encargos.encargos.remove(&id) else { return };
        let cuentan = |a: &&Aceptacion| if e.cerrado { a.cumplida && !a.cobrada } else { a.cobrada };
        let n = e.aceptaciones.values().filter(cuentan).count();
        let donde = self.devolver(e.dueno, e.pagadora, e.paga.monedas, if e.cerrado { n } else { e.puestos as usize - n });
        self.estado.encargos.prometido.remove(&id);
        self.estado.generaciones.subir(entidad_encargo(id));
        self.tocar_encargo(e.dueno, donde);
    }

    fn cerrar_encargo(&mut self, t: Instante, id: u64, codigo: &'static str) {
        let hasta = t + self.estado.reglas.economia.encargos.plazo_maximo;
        let Some(e) = self.estado.encargos.encargos.get_mut(&id) else { return };
        (e.cerrado, e.hasta) = (true, hasta);
        let (dueno, pagadora, monedas) = (e.dueno, e.pagadora, e.paga.monedas);
        let libres = e.puestos as usize - e.aceptaciones.values().filter(|a| a.cumplida).count();
        let pendientes = e.aceptaciones.values().any(|a| a.cumplida && !a.cobrada);
        let donde = self.devolver(dueno, pagadora, monedas, libres);
        self.tocar_encargo(dueno, donde);
        self.hecho_de_encargo(t, codigo, id, None);
        if pendientes {
            let entidad = entidad_encargo(id);
            self.estado.cola.programar(hasta, PRIO_ENCARGO, self.estado.generaciones.clave(entidad), Carga::Encargo);
        } else {
            self.quitar_encargo(id);
        }
    }

    pub(crate) fn dia_de_heroe(&self, heroe: u64, t: Instante) -> DiaDeHeroe {
        let dia = t.div_euclid(DIA);
        self.estado.encargos.dias.get(&heroe).copied().filter(|d| d.dia == dia).unwrap_or(DiaDeHeroe { dia, ..Default::default() })
    }

    pub(super) fn cumplir_encargo(&mut self, t: Instante, id: u64, heroe: u64) {
        let Some(e) = self.estado.encargos.encargos.get_mut(&id) else { return };
        let cantidad = e.cantidad;
        let Some(a) = e.aceptaciones.get_mut(&heroe) else { return };
        (a.avance, a.cumplida, a.desde) = (cantidad, true, None);
        let (dueno, pagadora, faccion) = (e.dueno, e.pagadora, e.faccion);
        let propio = e.autor == heroe && matches!(dueno, DuenoEncargo::Ciudad(_));
        let primero = e.aceptaciones.values().filter(|a| a.cumplida).count() == 1;
        let objetivo = e.objetivo;
        if let DuenoEncargo::Cerco(cerco) = dueno {
            e.aceptaciones.get_mut(&heroe).expect("aceptado").cobrada = true;
            self.tocar_encargo(dueno, pagadora);
            self.hecho_de_encargo(t, "encargo.cumplido", id, Some(heroe));
            self.cerrar_si_completo(t, id);
            return self.puntos_de_encargo_de_cerco(t, cerco, heroe, objetivo);
        }
        self.tocar_encargo(dueno, pagadora);
        self.hecho_de_encargo(t, "encargo.cumplido", id, Some(heroe));
        if propio {
            self.avance(t, crate::misiones::Dueno::Heroe(heroe), "encargo_propio_cumplido", 1);
        }
        let r = self.estado.reglas.economia.encargos.clone();
        let plaza = match dueno {
            DuenoEncargo::Ciudad(x) => Some(x),
            _ => match self.heroe(heroe).and_then(|h| h.heroe.residencia) {
                Some(militar::heroe::Residencia::Asentamiento(x)) => Some(u64::from(x)),
                _ => None,
            },
        };
        if let Some(plaza) = plaza {
            let dia = self.dia_de_heroe(heroe, t);
            if dia.con_participacion < r.encargos_con_participacion_por_dia {
                self.sumar_participacion(crate::participacion::Origen::Encargo, plaza, &[heroe], r.participacion);
                self.estado.encargos.dias.insert(heroe, DiaDeHeroe { con_participacion: dia.con_participacion + 1, ..dia });
                self.tr.tocar(Clase::Heroe, heroe);
            }
        }
        let tablon = match dueno {
            DuenoEncargo::Ciudad(x) => (false, x),
            DuenoEncargo::Faccion(f) => (true, u64::from(f)),
            DuenoEncargo::Cerco(_) => unreachable!("los del cerco salen antes"),
        };
        let con_experiencia = primero && {
            let dia = t.div_euclid(DIA);
            let hoy = self.estado.encargos.experiencia.entry(tablon).or_default();
            *hoy = (dia, if hoy.0 == dia { hoy.1 + 1 } else { 1 });
            hoy.1 <= r.encargos_con_experiencia_por_dia
        };
        if con_experiencia {
            self.dar_experiencia(t, faccion, r.experiencia, super::experiencia::motivo::MISION);
        }
        let dia = self.dia_de_heroe(heroe, t);
        if !dia.cumplido {
            self.estado.encargos.dias.insert(heroe, DiaDeHeroe { cumplido: true, ..dia });
            self.tr.tocar(Clase::Heroe, heroe);
            self.botin_de_objetos(t, heroe, super::botin_de_objetos::Fuente::Encargo);
        }
        self.cerrar_si_completo(t, id);
    }

    fn cerrar_si_completo(&mut self, t: Instante, id: u64) {
        if self.estado.encargos.encargos.get(&id).is_some_and(|e| e.aceptaciones.values().filter(|a| a.cumplida).count() == e.puestos as usize) {
            self.cerrar_encargo(t, id, "encargo.cerrado");
        }
    }

    pub(super) fn en_curso(&self, t: Instante, heroe: u64, cerco: Option<u64>, vale: impl Fn(&EncargoDeTablon) -> bool) -> Vec<u64> {
        let mut v: Vec<(Instante, u64)> = self
            .estado
            .encargos
            .encargos
            .iter()
            .filter(|(_, e)| cerco_del_dueno(e.dueno) == cerco && !e.cerrado && e.hasta > t && e.aceptaciones.get(&heroe).is_some_and(|a| !a.cumplida) && vale(e) && self.elegible(e, heroe))
            .map(|(&id, e)| (e.hasta, id))
            .collect();
        v.sort_unstable();
        v.into_iter().map(|(_, id)| id).collect()
    }

    fn cumplir_el_primero(&mut self, t: Instante, heroe: u64, vale: impl Fn(&EncargoDeTablon) -> bool) {
        if let Some(&id) = self.en_curso(t, heroe, None, vale).first() {
            self.cumplir_encargo(t, id, heroe);
        }
    }

    fn companeros(&self, heroe: u64) -> Vec<u64> {
        let columna = self.estado.ejercito_de_heroe(heroe).and_then(|e| self.ejercito(e));
        columna.map_or_else(|| vec![heroe], |e| e.columna.participantes.iter().map(|p| p.heroe).collect())
    }

    pub(super) fn sacar_para_encargos(&mut self, t: Instante, heroe: u64, ciudad: u64, recurso: Recurso, n: Mil) {
        if n <= 0 {
            return;
        }
        let hasta = t + self.estado.reglas.economia.encargos.plazo_maximo;
        // shortcut: lo sacado se olvida a los 7 días o pasa a una columna de la que se sale quien lo sacó, seguir la carga por unidades si se abusa
        self.estado.encargos.sacado.retain(|_, &mut (_, h)| h > t);
        let fila = self.estado.encargos.sacado.entry((heroe, ciudad, recurso)).or_insert((0, hasta));
        *fila = (fila.0 + n, hasta);
        for e in self.estado.encargos.encargos.values_mut() {
            if matches!(e.objetivo, ObjetivoEncargo::Porte { recurso: r, origen: Some(o), .. } if r == recurso && o == ciudad) {
                if let Some(a) = e.aceptaciones.get_mut(&heroe).filter(|a| !a.cumplida) {
                    a.sacado += n;
                }
            }
        }
        self.tr.tocar(Clase::Heroe, heroe);
    }

    pub(super) fn comprado_para_encargos(&mut self, t: Instante, ejercito: u64, ciudad: u64, movido: &[(Recurso, Mil)]) {
        let Some(lider) = self.ejercito(ejercito).map(|e| e.columna.lider) else { return };
        for &(recurso, n) in movido {
            if n < 0 {
                self.saldar_lo_sacado(t, lider, ciudad, recurso, -n);
            } else {
                self.sacar_para_encargos(t, lider, ciudad, recurso, n);
            }
        }
    }

    fn descontar_sacado(&mut self, heroe: u64, origen: u64, recurso: Recurso, n: Mil) {
        for e in self.estado.encargos.encargos.values_mut() {
            if matches!(e.objetivo, ObjetivoEncargo::Porte { recurso: r, origen: Some(o), .. } if r == recurso && o == origen) {
                if let Some(a) = e.aceptaciones.get_mut(&heroe) {
                    a.sacado = (a.sacado - n).max(0);
                }
            }
        }
    }

    pub(super) fn saldar_lo_sacado(&mut self, t: Instante, heroe: u64, ciudad: u64, recurso: Recurso, mut n: Mil) -> Mil {
        for quien in self.companeros(heroe) {
            let Some(fila) = self.estado.encargos.sacado.get_mut(&(quien, ciudad, recurso)).filter(|f| f.1 > t) else { continue };
            let vuelve = fila.0.min(n);
            if vuelve <= 0 {
                continue;
            }
            fila.0 -= vuelve;
            if fila.0 == 0 {
                self.estado.encargos.sacado.remove(&(quien, ciudad, recurso));
            }
            n -= vuelve;
            self.descontar_sacado(quien, ciudad, recurso, vuelve);
            self.tr.tocar(Clase::Heroe, quien);
        }
        n
    }

    pub(super) fn entregar_a_encargos(&mut self, t: Instante, heroe: u64, sitio: Sitio, recurso: Recurso, n: Mil) {
        let Some(ciudad) = self.ciudad_de_sitio(sitio) else { return };
        let movido = n;
        let suya = self.heroe(heroe).and_then(|h| h.faccion);
        if recurso == Recurso::Trigo && sitio == Sitio::Plaza(ciudad) && self.estado.asentamientos.get(&ciudad).is_some_and(|a| Some(a.faccion) == suya) {
            self.avance(t, crate::misiones::Dueno::Heroe(heroe), "trigo_dejado", u64::try_from(n / base::UNIDAD).unwrap_or(0));
        }
        let mut n = self.saldar_lo_sacado(t, heroe, ciudad, recurso, n);
        let vale = |e: &EncargoDeTablon| match e.objetivo {
            ObjetivoEncargo::Material { recurso: r, sitio: s } => r == recurso && s == sitio,
            ObjetivoEncargo::Porte { recurso: r, destino, .. } => r == recurso && sitio == Sitio::Plaza(destino),
            _ => false,
        };
        for id in self.en_curso(t, heroe, None, vale) {
            let e = &self.estado.encargos.encargos[&id];
            let (a, dueno, pagadora, cantidad) = (e.aceptaciones[&heroe], e.dueno, e.pagadora, e.cantidad);
            let origen = match e.objetivo {
                ObjetivoEncargo::Porte { origen, .. } => origen,
                _ => None,
            };
            let cabe = n.min(cantidad - a.avance).min(origen.map_or(i64::MAX, |_| a.sacado));
            if cabe <= 0 {
                continue;
            }
            n -= cabe;
            self.estado.encargos.encargos.get_mut(&id).expect("existe").aceptaciones.get_mut(&heroe).expect("aceptado").avance += cabe;
            if let Some(origen) = origen {
                self.descontar_sacado(heroe, origen, recurso, cabe);
            }
            self.tocar_encargo(dueno, pagadora);
            if a.avance + cabe == cantidad {
                self.cumplir_encargo(t, id, heroe);
            }
        }
        if sitio == Sitio::Plaza(ciudad) {
            self.ayuda_en_la_ciudad(t, ciudad, heroe, recurso, n, movido);
        }
    }

    pub(super) fn escolta_de_encargos(&mut self, t: Instante, caravana: u64) {
        let mut heroes: BTreeSet<u64> = self.estado.comercio.caravana(caravana).into_iter().flat_map(|k| k.escolta.iter().map(|s| s.heroe)).collect();
        heroes.extend(self.estado.columna_de_llamada(caravana).and_then(|e| self.ejercito(e)).into_iter().flat_map(|e| e.columna.participantes.iter().map(|p| p.heroe)));
        for heroe in heroes {
            self.avance(t, crate::misiones::Dueno::Heroe(heroe), "gente", 1);
            self.cumplir_el_primero(t, heroe, |e| e.objetivo == ObjetivoEncargo::Escolta { caravana });
        }
    }

    pub(super) fn limpieza_de_encargos(&mut self, t: Instante, campamento: u64, heroes: &[u64]) {
        for &heroe in heroes {
            self.cumplir_el_primero(t, heroe, |e| e.objetivo == ObjetivoEncargo::Limpieza { campamento });
        }
    }

    pub(super) fn ataque_de_encargos(&mut self, t: Instante, atacados: &[::mercenarios::Objetivo], atacantes: &[u64]) {
        use ::mercenarios::Objetivo;
        let atacado = |o: ObjetivoAtaque| {
            atacados.contains(&match o {
                ObjetivoAtaque::Ejercito(x) => Objetivo::Ejercito(x),
                ObjetivoAtaque::Caravana(x) => Objetivo::Caravana(x),
                ObjetivoAtaque::Asentamiento(x) => Objetivo::Plaza(x),
                ObjetivoAtaque::Pueblo(x) => Objetivo::Pueblo(x),
                ObjetivoAtaque::Avanzada(x) => Objetivo::Avanzada(x),
                ObjetivoAtaque::Campamento(_) | ObjetivoAtaque::Cerco(_) => return false,
            })
        };
        for &heroe in atacantes {
            self.cumplir_el_primero(t, heroe, |e| matches!(e.objetivo, ObjetivoEncargo::Ataque { objetivo } if atacado(objetivo)));
        }
    }

    fn cabe_guardia(&self, sitio: Sitio) -> bool {
        let cupo = match sitio {
            Sitio::Plaza(x) => self.cupo_de_guarnicion(x),
            Sitio::Pueblo(x) => self.cupo_de_guarnicion_de_pueblo(x),
            Sitio::Avanzada(x) => self.cupo_de_guarnicion_de_avanzada(x),
        };
        cupo.is_some_and(|c| c > 0)
    }

    fn en_guardia(&self, heroe: u64, sitio: Sitio) -> bool {
        let residente = matches!(sitio, Sitio::Plaza(x) if u32::try_from(x).is_ok_and(|x| self.reside_como_miembro(heroe, x)));
        self.heroe(heroe).is_some_and(|h| {
            h.heroe.escuadras.iter().any(|s| {
                s.con_soldados()
                    && match s.contenedor {
                        Contenedor::Plaza(x) => sitio == Sitio::Plaza(x),
                        Contenedor::Pueblo(x) => sitio == Sitio::Pueblo(x),
                        Contenedor::Avanzada(x) => sitio == Sitio::Avanzada(x),
                        Contenedor::Campamento => residente && s.en_guarnicion,
                        _ => false,
                    }
            })
        })
    }

    fn vigilar_guardias(&mut self, t: Instante) {
        let mut guardias: Vec<(Instante, u64, Sitio)> = self
            .estado
            .encargos
            .encargos
            .iter()
            .filter_map(|(&id, e)| match e.objetivo {
                ObjetivoEncargo::Guarnicion { sitio } if !e.aceptaciones.is_empty() => Some((e.hasta, id, sitio)),
                _ => None,
            })
            .collect();
        guardias.sort_unstable_by_key(|g| (g.0, g.1));
        let mut ocupados = BTreeSet::new();
        for (hasta, id, sitio) in guardias {
            let e = &self.estado.encargos.encargos[&id];
            let (dueno, pagadora, dura) = (e.dueno, e.pagadora, e.cantidad * MINUTO);
            let cambios: Vec<(u64, Option<Instante>)> = e
                .aceptaciones
                .iter()
                .filter(|(_, a)| !a.cumplida)
                .filter_map(|(&h, a)| {
                    let esta = !e.cerrado && self.elegible(e, h) && self.en_guardia(h, sitio) && ocupados.insert((h, sitio));
                    (a.desde.is_some() != esta).then_some((h, esta.then_some(t)))
                })
                .collect();
            for (h, desde) in cambios {
                self.estado.encargos.encargos.get_mut(&id).expect("existe").aceptaciones.get_mut(&h).expect("aceptado").desde = desde;
                if desde.is_some() && t + dura < hasta {
                    let entidad = entidad_encargo(id);
                    self.estado.cola.programar(t + dura, PRIO_ENCARGO, self.estado.generaciones.clave(entidad), Carga::Encargo);
                }
                self.tocar_encargo(dueno, pagadora);
            }
        }
    }

    fn puede_haber_cambiado(&self, e: &EncargoDeTablon) -> bool {
        let tocado = |clase, id| self.tr.tocados.contiene(clase, id);
        let plaza = |x| tocado(Clase::Asentamiento, x);
        let DuenoEncargo::Ciudad(ciudad) = e.dueno else { return true };
        match e.objetivo {
            ObjetivoEncargo::Porte { destino, origen, .. } => plaza(ciudad) || plaza(destino) || origen.is_some_and(plaza),
            ObjetivoEncargo::Material { sitio, .. } | ObjetivoEncargo::Guarnicion { sitio } => {
                plaza(ciudad)
                    || match sitio {
                        Sitio::Plaza(x) => plaza(x),
                        Sitio::Pueblo(x) => tocado(Clase::Pueblo, x),
                        Sitio::Avanzada(x) => tocado(Clase::Avanzada, x),
                    }
            }
            _ => true,
        }
    }

    pub(super) fn vigilar_encargos(&mut self, t: Instante) {
        debug_assert!(self.estado.encargos.encargos.values().filter(|e| !self.puede_haber_cambiado(e)).all(|e| self.dueno_en_pie(e) && (e.cerrado || self.vigente(e))), "un encargo dejó de valer sin que se tocara nada de lo suyo");
        // shortcut: los ataques, las escoltas, las limpiezas y el tablón de la Facción se repasan en cada versión, filtrarlos por lo tocado si pesan
        let revisar: Vec<(u64, bool)> = self.estado.encargos.encargos.iter().filter(|(_, e)| self.puede_haber_cambiado(e)).filter_map(|(&id, e)| (!self.dueno_en_pie(e)).then_some((id, false)).or_else(|| (!e.cerrado && !self.vigente(e)).then_some((id, true)))).collect();
        for (id, solo_cierra) in revisar {
            if solo_cierra {
                self.cerrar_encargo(t, id, "encargo.cerrado");
            } else {
                self.quitar_encargo(id);
            }
        }
        for &id in self.tr.tocados.de(Clase::Asentamiento) {
            if let Some(a) = self.estado.asentamientos.get(&id) {
                self.estado.encargos.fondos.entry(id).or_insert(a.forja.fondo);
            }
        }
        self.vigilar_guardias(t);
        let con_abiertos: BTreeSet<u64> = self.estado.encargos.encargos.values().filter(|e| !e.cerrado).filter_map(|e| if let DuenoEncargo::Ciudad(x) = e.dueno { Some(x) } else { None }).collect();
        let sin: BTreeSet<u64> = self.estado.asentamientos.iter().filter(|(id, a)| !con_abiertos.contains(id) && !a.economia.destruido && a.economia.tomada.is_none()).map(|(&id, _)| id).collect();
        self.estado.encargos.sin_ninguno.retain(|id, _| sin.contains(id));
        let plazo = self.estado.reglas.economia.encargos.automatico;
        for id in sin {
            if self.estado.encargos.sin_ninguno.contains_key(&id) {
                continue;
            }
            self.estado.encargos.sin_ninguno.insert(id, t);
            let entidad = entidad_encargo_automatico(id);
            self.estado.cola.programar(t + plazo, PRIO_ENCARGO, self.estado.generaciones.clave(entidad), Carga::EncargoAutomatico);
        }
    }

    pub(super) fn cita_de_encargo(&mut self, id: u64, t: Instante) {
        let Some(e) = self.estado.encargos.encargos.get(&id) else { return };
        if let ObjetivoEncargo::Guarnicion { sitio } = e.objetivo {
            let cumplen: Vec<u64> = e.aceptaciones.iter().filter(|(&h, a)| !a.cumplida && a.desde.is_some_and(|d| d + e.cantidad * MINUTO <= t) && self.elegible(e, h) && self.en_guardia(h, sitio)).map(|(&h, _)| h).collect();
            for h in cumplen {
                self.cumplir_encargo(t, id, h);
            }
        }
        let Some((hasta, cerrado)) = self.estado.encargos.encargos.get(&id).map(|e| (e.hasta, e.cerrado)) else { return };
        if hasta <= t {
            if cerrado {
                self.quitar_encargo(id);
            } else {
                self.cerrar_encargo(t, id, "encargo.vencido");
            }
        }
    }

    pub(crate) fn coste_de_las_brechas(&self, plaza: u64) -> std::collections::BTreeMap<Recurso, Mil> {
        let mut muralla = std::collections::BTreeMap::new();
        let Some(eco) = self.estado.asentamientos.get(&plaza).map(|a| &a.economia) else { return muralla };
        let datos = &self.estado.reglas.economia.datos;
        for b in self.brechas_abiertas(plaza).into_iter().filter(|b| b.cierra_en.is_none()) {
            let Some(r) = eco.recintos.iter().find(|r| r.id == b.recinto) else { continue };
            for (recurso, n) in eco.coste_de_muralla(datos, datos.muralla.coste_de_trazo(&r.celdas[b.desde as usize..(b.desde + b.celdas) as usize], r.nivel)) {
                *muralla.entry(recurso).or_insert(0) += n;
            }
        }
        muralla
    }

    pub(crate) fn borradores(&self, plaza: u64) -> Vec<(ObjetivoEncargo, i64, u32)> {
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return vec![] };
        let eco = &a.economia;
        let mut faltan: Vec<(ObjetivoEncargo, Mil)> = vec![];
        for p in &eco.pueblos {
            faltan.extend(p.falta().into_iter().map(|(recurso, n)| (ObjetivoEncargo::Material { recurso, sitio: Sitio::Pueblo(p.id) }, n)));
        }
        for v in &eco.avanzadas {
            faltan.extend(v.obra.iter().flat_map(|o| o.falta()).map(|(recurso, n)| (ObjetivoEncargo::Material { recurso, sitio: Sitio::Avanzada(v.id) }, n)));
        }
        faltan.extend(self.coste_de_las_brechas(plaza).into_iter().map(|(recurso, n)| (ObjetivoEncargo::Material { recurso, sitio: Sitio::Plaza(plaza) }, n - eco.almacen.cantidad(recurso))));
        faltan.extend(asentamiento::recurso::TODOS.iter().map(|&recurso| (ObjetivoEncargo::Porte { recurso, destino: plaza, origen: None }, eco.reserva_manual[recurso.indice()] - eco.almacen.cantidad(recurso))));
        let r = &self.estado.reglas.economia.encargos;
        let ya = |o: &ObjetivoEncargo| self.estado.encargos.encargos.values().any(|e| !e.cerrado && e.dueno == DuenoEncargo::Ciudad(plaza) && e.objetivo == *o);
        let n = r.puestos_automaticos;
        faltan.into_iter().filter(|(o, falta)| *falta > 0 && !ya(o)).map(|(o, falta)| (o, base::entero((falta + i64::from(n) * base::UNIDAD - 1) / i64::from(n)), n)).take(r.borradores).collect()
    }

    pub(super) fn encargo_automatico(&mut self, plaza: u64, t: Instante) {
        let r = self.estado.reglas.economia.encargos.clone();
        if self.estado.encargos.sin_ninguno.get(&plaza).is_none_or(|&desde| desde + r.automatico > t) {
            return;
        }
        let Some(a) = self.estado.asentamientos.get(&plaza) else { return };
        let (faccion, donde) = (a.faccion, a.posicion);
        let bandidos = || {
            let mirada = Mirada::de(self, Perspectiva::Faccion(faccion));
            let a_la_vista = self.estado.combate.bandidos.values().filter(|c| mirada.ve(c.posicion));
            a_la_vista.min_by_key(|c| (donde.dist2(c.posicion), c.id)).map(|c| (ObjetivoEncargo::Limpieza { campamento: c.id }, 1, r.puestos_automaticos))
        };
        let sitio = Sitio::Plaza(plaza);
        let guardia = || self.cabe_guardia(sitio).then_some((ObjetivoEncargo::Guarnicion { sitio }, r.guarnicion_automatica, r.puestos_automaticos));
        let Some((objetivo, cantidad, puestos)) = self.borradores(plaza).into_iter().next().or_else(bandidos).or_else(guardia) else {
            self.estado.encargos.sin_ninguno.remove(&plaza);
            return;
        };
        let obra = matches!(objetivo, ObjetivoEncargo::Material { sitio, .. } if self.hay_obra(sitio));
        let e = EncargoDeTablon { dueno: DuenoEncargo::Ciudad(plaza), objetivo, cantidad, puestos, hasta: t + r.plazo_maximo, paga: Paga::default(), texto: String::new(), autor: 0, cargo: 0, faccion, pagadora: plaza, obra, cerrado: false, aceptaciones: Default::default() };
        self.estado.encargos.sin_ninguno.remove(&plaza);
        self.publicar_encargo(t, e);
    }
}

#[cfg(test)]
pub(in crate::nucleo) mod pruebas;

#[cfg(test)]
mod pruebas_capital {
    use super::super::tomada::pruebas::dos_plazas;
    use super::*;

    #[test]
    fn lo_no_cumplido_del_tablon_de_la_faccion_va_a_su_capital_y_nunca_a_quien_la_conquisto() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let admin = |n: &mut Nucleo, id: &str, c: Comando| {
            let r = n.aplicar_en(n.ahora(), Peticion::nueva("admin", id, c).de_admin());
            assert!(r.aceptada(), "{r:?}");
        };
        let alta = Comando::CrearHeroe { cuenta: "rey".into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() };
        let rey = n.aplicar_en(n.ahora(), Peticion::nueva("rey", "alta", alta)).creadas[0];
        admin(&mut n, "f", Comando::FijarFaccionDeHeroe { heroe: rey, faccion: Some(1) });
        n.estado.politica.facciones.asignar_rey(1, rey).unwrap();
        let capital = n.capital_de(1).unwrap();
        let otra = if capital == a { b } else { a };
        admin(&mut n, "m", Comando::DarFondoMonedas { asentamiento: capital, cantidad: 1_000 });
        let c = Comando::ColgarEncargo { heroe: rey, dueno: DuenoEncargo::Faccion(1), objetivo: ObjetivoEncargo::Porte { recurso: Recurso::Piedra, destino: otra, origen: None }, cantidad: base::UNIDAD, puestos: 1, plazo: DIA, paga: Paga { monedas: 100, ..Default::default() }, texto: String::new() };
        let r = n.aplicar_en(n.ahora(), Peticion::nueva("rey", "cuelga", c));
        assert!(r.aceptada(), "{r:?}");
        let fondo = |n: &Nucleo, x| n.estado.asentamientos[&x].forja.fondo;
        let (en_capital, en_otra) = (fondo(&n, capital), fondo(&n, otra));
        n.estado.asentamientos.get_mut(&capital).unwrap().faccion = 2;
        n.cambiar_plaza_de_faccion(capital, 1, Some(2));
        n.avanzar_hasta(n.ahora() + DIA);
        assert_eq!((fondo(&n, capital), fondo(&n, otra)), (en_capital, en_otra + 100));
    }
}

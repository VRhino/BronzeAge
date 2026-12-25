use super::*;
use asentamiento::datos::{razon, UNO};
use asentamiento::Recurso;
use militar::racion::{self, racion_columna};
use militar::liderazgo;
use std::collections::{BTreeMap, BTreeSet};

const MOTIVO_HAMBRE: i64 = 2;

type Bocas = (Vec<u64>, BTreeSet<u64>, Vec<(u64, u64, i64)>);

impl Nucleo {
    pub(super) fn ejecutar_campamento(&mut self, t: Instante, p: &Peticion) -> Result<Vec<u64>, Respuesta> {
        match &p.comando {
            Comando::GuarnecerCerco { heroe, cerco, escuadras } => self.guarnecer_cerco(t, p, *heroe, *cerco, escuadras),
            Comando::RetirarDeCerco { heroe, cerco, escuadras } => self.retirar_de_cerco(t, p, *heroe, *cerco, escuadras),
            Comando::DepositarEnCerco { ejercito, cerco, recurso, cantidad } => self.depositar_en_cerco(t, p, *ejercito, *cerco, *recurso, *cantidad),
            Comando::RepostarEnCerco { heroe, cerco } => self.repostar_en_cerco(t, p, *heroe, *cerco),
            Comando::AmpliarAlmacenDeCerco { heroe, cerco } => self.ampliar_almacen_de_cerco(t, p, *heroe, *cerco),
            Comando::ArmarEnCerco { heroe, cerco, arma } => self.armar_en_cerco(t, p, *heroe, *cerco, *arma),
            _ => unreachable!("solo se llama con órdenes del campamento de cerco"),
        }
    }

    pub(super) fn columna_en_cerco(&self, p: &Peticion, t: Instante, heroe: u64, cerco: u64) -> Result<u64, Respuesta> {
        let v = self.estado.version;
        let puerta = self.cerco_o_rechazo(cerco)?.posicion;
        if self.heroe(heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco)) {
            return self.columna_que_lleva(heroe).ok_or_else(|| Respuesta::rechazo(rechazos::HEROE_SIN_COLUMNA, "el héroe no trajo columna", v));
        }
        let (id, e) = self.columna_a_bordo(heroe)?;
        if !p.admin && !self.a_la_puerta(puerta, self.radio_en(puerta), e.posicion_en(t)) {
            return Err(Respuesta::rechazo(rechazos::CERCO_FUERA_DE_LA_PUERTA, "la columna no está a la puerta del campamento ni el héroe dentro", v));
        }
        Ok(id)
    }

    fn exigir_admitido(&self, cerco: u64, heroe: u64) -> Result<(), Respuesta> {
        let c = self.cerco_o_rechazo(cerco)?;
        if !self.cerco_admite(c, heroe) {
            return Err(Respuesta::rechazo(rechazos::CERCO_FACCION_AJENA, format!("el campamento del cerco no admite al héroe {heroe}"), self.estado.version));
        }
        Ok(())
    }

    fn escuadras_propias(&self, heroe: u64, ids: &[u64], contenedor: Contenedor, fuera: (&'static str, &'static str)) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        if ids.is_empty() {
            return Err(rechazo(rechazos::SALIDA_SIN_ESCUADRAS, "hay que nombrar al menos una escuadra".into()));
        }
        let h = &self.heroe(heroe).expect("existe").heroe;
        let mut vistas = BTreeSet::new();
        for &id in ids {
            let s = h.escuadra(id).ok_or_else(|| rechazo(rechazos::ESCUADRA_AJENA, format!("la escuadra {id} no es tuya")))?;
            if !vistas.insert(id) {
                return Err(rechazo(rechazos::ESCUADRA_REPETIDA, format!("la escuadra {id} se repite")));
            }
            if s.contenedor != contenedor {
                return Err(rechazo(fuera.0, format!("la escuadra {id} {}", fuera.1)));
            }
            if s.reserva_batalla.is_some() {
                return Err(rechazo(rechazos::ESCUADRA_EN_BATALLA, format!("la escuadra {id} está reservada para una batalla")));
            }
        }
        Ok(vistas.into_iter().collect())
    }

    fn guarnecer_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64, escuadras: &[u64]) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let columna = self.columna_en_cerco(p, t, heroe, cerco)?;
        self.exigir_admitido(cerco, heroe)?;
        let ids = self.escuadras_propias(heroe, escuadras, Contenedor::Ejercito(columna), (rechazos::ESCUADRA_FUERA_DE_TU_COLUMNA, "no va en tu columna"))?;
        let h = &self.heroe(heroe).expect("existe").heroe;
        if let Some(id) = ids.iter().find(|&&id| !h.escuadra(id).expect("propia").con_soldados()) {
            return Err(Respuesta::rechazo(rechazos::ESCUADRA_ANIQUILADA, format!("la escuadra {id} está aniquilada"), self.estado.version));
        }
        let antes = self.velocidad_de_ejercito(columna).unwrap_or(0);
        self.estado.ejercitos.get_mut(&columna).expect("existe").columna.escuadras.retain(|s| !ids.contains(s));
        self.poner_escuadras_en(&[heroe], &ids, Contenedor::Cerco(cerco), t);
        self.recomponer_columna(columna, t, antes);
        self.tr.tocar(Clase::Ejercito, columna);
        self.tr.tocar(Clase::Cerco, cerco);
        Ok(vec![])
    }

    fn retirar_de_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64, escuadras: &[u64]) -> Result<Vec<u64>, Respuesta> {
        self.autorizar_heroe(p, heroe, false)?;
        let columna = self.columna_en_cerco(p, t, heroe, cerco)?;
        let ids = self.escuadras_propias(heroe, escuadras, Contenedor::Cerco(cerco), (rechazos::CERCO_NO_ESTAS_DENTRO, "no está en este campamento"))?;
        let mr = self.estado.reglas.economia.militar.clone();
        let h = &self.heroe(heroe).expect("existe").heroe;
        let fuera = h.escuadras.iter().filter(|s| matches!(s.contenedor, Contenedor::Ejercito(_)) || ids.contains(&s.id));
        if !liderazgo::puede_llevar(&mr, h.liderazgo_base, fuera) {
            return Err(Respuesta::rechazo(rechazos::LIDERAZGO_SUPERADO, "las escuadras pasan del Liderazgo del héroe", self.estado.version));
        }
        let antes = self.velocidad_de_ejercito(columna).unwrap_or(0);
        self.estado.ejercitos.get_mut(&columna).expect("existe").columna.escuadras.extend(&ids);
        self.poner_escuadras_en(&[heroe], &ids, Contenedor::Ejercito(columna), t);
        self.sincronizar_hambre(columna, t);
        self.recomponer_columna(columna, t, antes);
        self.tr.tocar(Clase::Ejercito, columna);
        self.tr.tocar(Clase::Cerco, cerco);
        Ok(vec![])
    }

    fn depositar_en_cerco(&mut self, t: Instante, p: &Peticion, ejercito: u64, cerco: u64, recurso: Recurso, cantidad: Mil) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: String| Respuesta::rechazo(c, m, v);
        let e = self.estado.ejercitos.get(&ejercito).ok_or_else(|| rechazo(rechazos::EJERCITO_DESCONOCIDO, ids::ejercito(ejercito)))?;
        if !self.manda_columna(p, e, false) {
            return Err(rechazo(rechazos::NO_AUTORIZADO, "la columna no es tuya".into()));
        }
        let puerta = self.cerco_o_rechazo(cerco)?.posicion;
        self.exigir_admitido(cerco, e.columna.lider)?;
        let dentro = e.columna.participantes.iter().any(|x| self.cuenta_de(x.heroe) == Some(p.actor.as_str()) && self.heroe(x.heroe).is_some_and(|h| h.heroe.presencia.ubicacion == Ubicacion::Cerco(cerco)));
        if !dentro && !p.admin && !self.a_la_puerta(puerta, self.radio_en(puerta), e.posicion_en(t)) {
            return Err(rechazo(rechazos::CERCO_FUERA_DE_LA_PUERTA, "la columna no está a la puerta del campamento ni dentro".into()));
        }
        if cantidad <= 0 {
            return Err(rechazo(rechazos::CANTIDAD_NO_POSITIVA, "hay que depositar una cantidad positiva".into()));
        }
        let lleva = self.material_de_columna(ejercito).get(&recurso).copied().unwrap_or(0);
        if lleva == 0 {
            return Err(rechazo(rechazos::CERCO_NADA_QUE_DEPOSITAR, format!("la columna no lleva {}", recurso.nombre())));
        }
        let sitio = self.sitio_en_cerco(self.cerco(cerco).expect("existe"), recurso);
        if sitio == 0 {
            return Err(rechazo(rechazos::CERCO_ALMACEN_LLENO, format!("en el almacén del campamento no cabe más {}", recurso.nombre())));
        }
        let metido = cantidad.min(lleva).min(sitio);
        let lider = e.columna.lider;
        let antes = self.cerco(cerco).expect("existe").almacen.get(&recurso).copied().unwrap_or(0);
        self.quitar_de_columna(ejercito, &vec![(recurso, metido)]);
        *self.cerco_mut(cerco).expect("existe").almacen.entry(recurso).or_insert(0) += metido;
        self.tr.tocar(Clase::Ejercito, ejercito);
        self.ayuda_de_deposito(t, cerco, lider, recurso, metido, antes);
        Ok(vec![])
    }

    pub fn sitio_en_cerco(&self, c: &Cerco, recurso: Recurso) -> Mil {
        let tope = self.estado.reglas.economia.combate.cerco.tope_de_almacen(c.ampliaciones);
        base::entero((tope - c.almacen.get(&recurso).copied().unwrap_or(0)).max(0))
    }

    fn ampliar_almacen_de_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        self.exigir_mando(heroe, self.cerco_o_rechazo(cerco)?)?;
        self.columna_en_cerco(p, t, heroe, cerco)?;
        let c = self.cerco(cerco).expect("existe");
        let Some(coste) = self.estado.reglas.economia.combate.cerco.almacen_ampliaciones.get(usize::from(c.ampliaciones)).map(|a| a.coste.clone()) else {
            return Err(rechazo(rechazos::CERCO_ALMACEN_AL_MAXIMO, "el almacén del campamento ya no se amplía más"));
        };
        if coste.iter().any(|(r, n)| c.almacen.get(r).copied().unwrap_or(0) < *n) {
            return Err(rechazo(rechazos::CERCO_SIN_MATERIALES, "el almacén del campamento no tiene la madera y la piedra que cuesta ampliarlo"));
        }
        let c = self.cerco_mut(cerco).expect("existe");
        for (r, n) in coste {
            *c.almacen.get_mut(&r).expect("tiene lo que cuesta") -= n;
        }
        c.almacen.retain(|_, n| *n > 0);
        c.ampliaciones += 1;
        Ok(vec![])
    }

    fn repostar_en_cerco(&mut self, t: Instante, p: &Peticion, heroe: u64, cerco: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        self.autorizar_heroe(p, heroe, false)?;
        let columna = self.columna_en_cerco(p, t, heroe, cerco)?;
        self.exigir_admitido(cerco, heroe)?;
        let e = &self.estado.ejercitos[&columna];
        if e.columna.lider != heroe {
            return Err(rechazo(rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder reposta"));
        }
        if e.columna.viveres.maximo.unwrap_or(0) - e.columna.viveres.valor_en(t) < base::UNIDAD {
            return Err(rechazo(rechazos::COLUMNA_VIVERES_LLENOS, "los víveres ya están llenos"));
        }
        let hay = self.cerco(cerco).expect("existe").almacen.get(&Recurso::Trigo).copied().unwrap_or(0);
        if hay < base::UNIDAD {
            return Err(rechazo(rechazos::REPOSTAR_SIN_EXISTENCIAS, "el almacén del campamento no tiene ni una unidad de trigo"));
        }
        let tomado = racion::llenar_en_unidades(&mut self.estado.ejercitos.get_mut(&columna).expect("existe").columna.viveres, t, hay);
        let c = self.cerco_mut(cerco).expect("existe");
        sacar_trigo(&mut c.almacen, tomado);
        self.comido_del_campamento(cerco, heroe, tomado);
        self.reprogramar_columna(columna, t);
        self.avance(t, Dueno::Heroe(heroe), "repostajes", 1);
        Ok(vec![])
    }

    pub(super) fn alimentar_cercos(&mut self, plaza: u64, t: Instante) {
        let ids: Vec<u64> = self.cercos_de(plaza).map(|c| c.id).collect();
        for id in ids {
            self.alimentar_cerco(id, t);
        }
    }

    fn bocas_de_cerco(&self, id: u64) -> Bocas {
        let dentro = self.dentro_de(Ubicacion::Cerco(id));
        let columnas: BTreeSet<u64> = dentro.iter().filter_map(|&h| self.columna_que_lleva(h)).collect();
        let tropa = self
            .heroes()
            .flat_map(|h| h.heroe.escuadras.iter().map(move |s| (h.heroe.id, s)))
            .filter(|(_, s)| s.contenedor == Contenedor::Cerco(id) || matches!(s.contenedor, Contenedor::Ejercito(c) if columnas.contains(&c)))
            .map(|(h, s)| (h, s.id, s.cantidad.max(0)))
            .collect();
        (dentro, columnas, tropa)
    }

    fn necesidad_de_cerco(&self, c: &Cerco, soldados: i64, heroes: usize) -> Mil {
        let mr = &self.estado.reglas.economia.militar;
        let racion = |soldados: i64, heroes: usize| racion_columna(mr, soldados, heroes, racion::Estado::Estacionada);
        self.estado.reglas.economia.combate.cerco.comida_del_campamento * racion(soldados, heroes).max(racion(c.dotacion.0, c.dotacion.1))
    }

    pub fn consumo_de_cerco(&self, c: &Cerco) -> Mil {
        let (dentro, _, tropa) = self.bocas_de_cerco(c.id);
        self.necesidad_de_cerco(c, tropa.iter().map(|x| x.2).sum(), dentro.len())
    }

    fn alimentar_cerco(&mut self, id: u64, t: Instante) {
        let (dentro, columnas, tropa) = self.bocas_de_cerco(id);
        let c = &self.estado.cercos.cercos[&id];
        let (stock, atacante, plaza) = (c.almacen.get(&Recurso::Trigo).copied().unwrap_or(0), c.atacante, c.plaza);
        let necesidad = self.necesidad_de_cerco(c, tropa.iter().map(|x| x.2).sum(), dentro.len());
        let mr = self.estado.reglas.economia.militar.clone();
        let del_almacen = necesidad.min(stock);
        let mut falta = necesidad - del_almacen;
        for columna in columnas {
            let Some(e) = self.estado.ejercitos.get_mut(&columna).filter(|e| !e.en_batalla) else { continue };
            let v = &mut e.columna.viveres;
            let toma = falta.min(v.valor_en(t));
            if toma > 0 {
                *v = base::Ritmo { valor_en_t0: v.valor_en(t) - toma, t0: t, ..*v };
                falta -= toma;
                self.tr.tocar(Clase::Ejercito, columna);
            }
        }
        let suministro = if necesidad == 0 { UNO } else { razon(necesidad - falta, necesidad) };
        let mut deserciones = Vec::new();
        for (heroe, escuadra, _) in tropa {
            let Some(h) = self.estado.militar.heroes.get_mut(&heroe) else { continue };
            let Some(s) = h.heroe.escuadra_mut(escuadra).filter(|s| s.cantidad > 0 && s.reserva_batalla.is_none()) else { continue };
            self.tr.tocar(Clase::Heroe, heroe);
            s.paso_de_hambre(&mr, t, suministro);
            let desertores = s.desertar(&mr, t);
            if desertores > 0 {
                deserciones.push((s.plaza_origen.map(u64::from), heroe, escuadra, desertores));
            }
        }
        for (origen, heroe, escuadra, desertores) in deserciones {
            self.emitir_propio(t, "tropas.desercion", origen.into_iter().collect(), vec![("heroe", heroe as i64), ("escuadra", escuadra as i64), ("desertores", desertores)]);
        }
        let hambre = self.estado.reglas.economia.combate.cerco.hambre_esperando_turno;
        let c = self.cerco_mut(id).expect("existe");
        sacar_trigo(&mut c.almacen, del_almacen);
        let empieza = falta > 0 && c.sin_viveres_desde.is_none();
        c.sin_viveres_desde = (falta > 0).then(|| c.sin_viveres_desde.unwrap_or(t));
        let se_levanta = c.cita.is_none() && c.libre() && t >= c.primera_hora && c.sin_viveres_desde.is_some_and(|desde| t - desde >= hambre);
        if empieza {
            self.tr.emitir(&self.estado, EventoNucleo { facciones: vec![atacante], ..EventoNucleo::nuevo("cerco.sin_viveres", t, vec![("cerco", id as i64), ("plaza", plaza as i64)]) });
        }
        if se_levanta {
            self.desmontar_cerco(t, id, MOTIVO_HAMBRE);
        }
    }

    pub(in crate::nucleo) fn guarnicion_de_cercos_tras_cambiar_de_faccion(&mut self, heroe: u64) {
        let Some(h) = self.heroe(heroe) else { return };
        let ajenos: BTreeSet<u64> = h
            .heroe
            .escuadras
            .iter()
            .filter_map(|e| if let Contenedor::Cerco(x) = e.contenedor { Some(x) } else { None })
            .filter(|&x| self.cerco(x).is_none_or(|c| !self.cerco_admite(c, heroe)))
            .collect();
        if ajenos.is_empty() {
            return;
        }
        for e in self.heroe_mut(heroe).heroe.escuadras.iter_mut().filter(|e| matches!(e.contenedor, Contenedor::Cerco(x) if ajenos.contains(&x))) {
            e.contenedor = Contenedor::Campamento;
            e.en_guarnicion = false;
        }
        self.tr.tocar_todos(Clase::Cerco, ajenos);
    }
}

fn sacar_trigo(almacen: &mut BTreeMap<Recurso, Mil>, cantidad: Mil) {
    if cantidad > 0 {
        let queda = almacen[&Recurso::Trigo] - cantidad;
        if queda > 0 {
            almacen.insert(Recurso::Trigo, queda);
        } else {
            almacen.remove(&Recurso::Trigo);
        }
    }
}

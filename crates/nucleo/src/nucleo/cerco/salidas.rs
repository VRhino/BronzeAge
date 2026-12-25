use super::*;
use crate::nucleo::combates::caidos;
use crate::nucleo::contratos::puerta::{duenos_en_pie, Desenlace};
use asentamiento::Recurso;
use combate::asedio::{heridos_del_asedio, resolver_asedio, Asedio, SIN_RECINTO};
use combate::resolucion::Bando;
use militar::escuadra::Escuadra;
use militar::Carga as Mercancia;

impl Nucleo {
    pub fn guarnicion_de_jugadores_de_cerco(&self, id: u64) -> Vec<&Escuadra> {
        self.heroes().flat_map(|h| h.heroe.escuadras.iter()).filter(|e| e.contenedor == Contenedor::Cerco(id)).collect()
    }

    pub(in crate::nucleo) fn atacar_cerco(&mut self, t: Instante, p: &Peticion, cerco: u64) -> Result<Vec<u64>, Respuesta> {
        let v = self.estado.version;
        let rechazo = |c: &'static str, m: &str| Respuesta::rechazo(c, m, v);
        let Comando::Atacar { heroe, declara_guerra, .. } = p.comando else { unreachable!("solo se llama desde atacar") };
        let c = self.cerco_o_rechazo(cerco)?;
        let (plaza, sitiadora, posicion, en_asalto, ultima) = (c.plaza, c.atacante, c.posicion, c.batalla.is_some(), c.ultima_salida_ganada);
        let (id, e) = self.columna_a_bordo(heroe)?;
        if !Self::es_ejercito(e) {
            return Err(rechazo(rechazos::COMBATE_SOLO_UN_EJERCITO, "solo un ejército sale contra un campamento de cerco"));
        }
        let Some(yo) = e.columna.faccion else {
            return Err(rechazo(rechazos::COMBATE_SIN_FACCION, "una columna sin Facción no tiene guerra que declarar"));
        };
        let guerra = self.comprobar_agresion(e, t, posicion, 0, Some(sitiadora), declara_guerra)?;
        if self.bloqueos().cercos.contains(&cerco) {
            return Err(rechazo(rechazos::BATALLA_BLOQUEADO, "ese campamento ya está en una batalla"));
        }
        if en_asalto {
            return Err(rechazo(rechazos::CERCO_EN_ASALTO, "ese cerco está asaltando la ciudad"));
        }
        if self.asalto_inminente(plaza, t) {
            return Err(rechazo(rechazos::CERCO_ASALTO_INMINENTE, "el asalto es inminente: ya no se ataca el campamento"));
        }
        let cr = self.estado.reglas.economia.combate.clone();
        if ultima.is_some_and(|u| t < u + cr.cerco.salida_cada) {
            return Err(rechazo(rechazos::CERCO_SALIDA_RECIENTE, "a ese campamento ya se le ganó una salida hace poco"));
        }
        let mut atac = self.tropa_de_columna(id, t, cr.batalla.capacidad_asedio);
        if !atac.escuadras.iter().any(Escuadra::con_soldados) {
            return Err(rechazo(rechazos::COMBATE_SIN_ATACANTES, "sin soldados no hay con quién combatir: un héroe solo no sale contra un campamento"));
        }

        let mut defensa: Vec<Escuadra> = self.guarnicion_de_jugadores_de_cerco(cerco).into_iter().cloned().collect();
        let dentro = self.defensores_de_dentro(Ubicacion::Cerco(cerco), sitiadora, None, cr.batalla.capacidad_asedio, t);
        defensa.extend(dentro.tropa.escuadras.iter().cloned());
        if self.estado.reglas.batallas_en_unity && defensa.iter().any(Escuadra::con_soldados) {
            let ap = self.apertura_de_salida(t, heroe, id, cerco);
            self.abrir_batalla_de_ataque(t, ap, guerra);
            return Ok(vec![]);
        }

        let columnas = [self.columnas_de(&atac.escuadras), self.columnas_de(&dentro.tropa.escuadras)].concat();
        let tropa_defensora = duenos_en_pie(&defensa);
        let participantes = Self::participantes_de(&self.estado.ejercitos[&id]);
        if let Some((a, b)) = guerra {
            self.declarar_guerra(t, a, b);
        }
        let resultado = resolver_asedio(&cr, false, Bando { escuadras: &mut atac.escuadras, heroes: &atac.heroes }, Bando { escuadras: &mut defensa, heroes: &dentro.tropa.heroes }, SIN_RECINTO, &mut self.estado.rng);
        if let Asedio::Combate(i) = &resultado {
            self.experiencia_de_informe(t, i, &mut atac.escuadras, &mut defensa);
        }
        self.volcar_escuadras(&atac.escuadras);
        self.volcar_escuadras(&defensa);
        let gana = resultado.conquistada();
        self.defensa_de_vasallo(t, Some(sitiadora), &dentro.tropa.heroes, !gana);
        self.herir_heroes(&heridos_del_asedio(&resultado, &participantes), t);
        let mut bajas = vec![];
        let mut chatarra = Mercancia::new();
        if let Asedio::Combate(i) = &resultado {
            self.experiencia_de_combate(t, i);
            self.monedas_de_informe(t, i);
            self.prestigio_de_informe(t, i);
            chatarra = i.chatarra.clone();
            bajas = vec![("bajasAtacante", caidos(&i.atacante.bajas)), ("bajasDefensor", caidos(&i.defensor.bajas))];
        }
        self.cerrar_salida(t, cerco, yo, &[id], gana, bajas);
        if gana {
            self.cargar_botin_en(id, &chatarra);
        } else {
            self.guardar_en_campamento(cerco, &chatarra);
        }
        self.recomponer_tras_bajas(&columnas, t);
        if matches!(resultado, Asedio::Combate(_)) {
            let ganadores = if gana { participantes.clone() } else { dentro.tropa.heroes.to_vec() };
            self.ayuda_de_salida(t, cerco, gana, &ganadores, heroe);
            self.participacion_de_batalla(&[], &[], &ganadores);
            self.participacion_sin_heroe_en_su_casa(t, &tropa_defensora, &dentro.tropa.heroes);
        }
        self.tras_batalla(t, &Desenlace { atacados: &[], atacantes: &participantes, defensores: &dentro.tropa.heroes, tropa_defensora: &tropa_defensora, gana_atacante: gana, empate: false, jugada: false, nivel_bandidos: None });
        Ok(vec![])
    }

    pub(in crate::nucleo) fn guardar_en_campamento(&mut self, cerco: u64, botin: &Mercancia) {
        for (&r, &n) in botin {
            let cabe = n.min(self.cerco(cerco).map_or(0, |c| self.sitio_en_cerco(c, r)));
            if cabe > 0 {
                *self.cerco_mut(cerco).expect("existe").almacen.entry(r).or_insert(0) += cabe;
            }
        }
    }

    pub(in crate::nucleo) fn cerrar_salida(&mut self, t: Instante, cerco: u64, yo: u32, columnas: &[u64], gana: bool, extra: Vec<(&'static str, i64)>) {
        let Some(c) = self.cerco(cerco) else { return };
        let (plaza, sitiadora, defensora, posicion) = (c.plaza, c.atacante, c.defensor, c.posicion);
        let mut viveres = 0;
        if gana {
            let trigo = c.almacen.get(&Recurso::Trigo).copied().unwrap_or(0);
            let parte = base::entero(asentamiento::datos::por(trigo, self.estado.reglas.economia.combate.cerco.salida_viveres));
            viveres = self.repartir_en_columnas(columnas, &Mercancia::from([(Recurso::Trigo, parte)])).values().sum();
            let c = self.cerco_mut(cerco).expect("existe");
            c.ultima_salida_ganada = Some(t);
            if viveres > 0 {
                *c.almacen.entry(Recurso::Trigo).or_insert(0) -= viveres;
            }
        }
        let mut datos = vec![("cerco", cerco as i64), ("plaza", plaza as i64), ("faccionAtacante", i64::from(sitiadora)), ("faccionDefensora", i64::from(defensora)), ("faccionSalida", i64::from(yo)), ("gana", i64::from(gana)), ("viveres", viveres)];
        datos.extend(extra);
        let perdida = if gana { self.perder_un_arma(cerco) } else { None };
        let valores = perdida.map(|a| ("armaPerdida", Dato::Texto(a.nombre().into()))).into_iter().collect();
        let mut facciones = vec![sitiadora, defensora, yo];
        facciones.sort_unstable();
        facciones.dedup();
        self.tr.emitir(&self.estado, EventoNucleo { asentamientos: vec![plaza], punto: Some(posicion), facciones, valores, ..EventoNucleo::nuevo("cerco.salida", t, datos) });
    }
}

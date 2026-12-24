use super::*;
use crate::estado::{Forja, SucesoCombate, PRIO_ASENTAMIENTO};
use crate::estado_combate::entidad_conquista;
use crate::misiones::Dueno;
use asentamiento::Recurso;
use combate::conquista::{aplicar_conquista, aplicar_desalojo, faccion_derrotada, planear_desalojo, refugio, residencia_tras_desalojo, Afectado, Salida};
use comercio::ruina::Motivo as MotivoDeCierre;
use militar::columna::{Columna, Politica, TipoColumna};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use militar::{total, Carga as Mercancia};
use std::collections::BTreeSet;

impl Nucleo {
    pub fn protegida_hasta(&self, plaza: u64) -> Option<Instante> {
        self.estado.asentamientos.get(&plaza)?.protegida_hasta
    }

    pub fn ocupada_hasta(&self, plaza: u64) -> Option<Instante> {
        self.estado.asentamientos.get(&plaza)?.ocupada_hasta
    }

    pub(super) fn casas_de(&self, heroes: &[u64]) -> Vec<u64> {
        heroes
            .iter()
            .filter_map(|&h| match self.heroe(h)?.heroe.residencia {
                Some(Residencia::Asentamiento(casa)) => Some(u64::from(casa)),
                _ => None,
            })
            .filter(|casa| self.estado.asentamientos.contains_key(casa))
            .collect()
    }

    pub(super) fn saquear_oro(&mut self, t: Instante, plaza: u64, atacantes: &[u64]) {
        if atacantes.is_empty() {
            return;
        }
        let (cr, datos) = (self.estado.reglas.economia.combate.clone(), self.estado.reglas.economia.datos.clone());
        let robado = combate::conquista::saquear_oro(&cr, &datos, &mut self.estado.asentamientos.get_mut(&plaza).expect("existe").economia, t);
        if robado == 0 {
            return;
        }
        self.tr.tocar(Clase::Asentamiento, plaza);
        let casas = self.casas_de(atacantes);
        if casas.is_empty() {
            return;
        }
        let parte = robado / casas.len() as i64;
        for casa in casas {
            self.estado.asentamientos.get_mut(&casa).expect("filtrada").economia.almacen.agregar(Recurso::Oro, parte);
            self.tr.tocar(Clase::Asentamiento, casa);
        }
    }

    pub(super) fn conquistar_plaza(&mut self, t: Instante, plaza: u64, conquistador: u32, ejercito: u64, lucharon: &[(u64, Vec<u64>)]) -> Mercancia {
        let cr = self.estado.reglas.economia.combate.clone();
        let datos = self.estado.reglas.economia.datos.clone();
        let (vieja, posicion) = {
            let a = &self.estado.asentamientos[&plaza];
            (a.faccion, a.posicion)
        };

        let dentro = Ubicacion::Asentamiento(plaza as u32);
        let ids: BTreeSet<u64> = self.estado.militar.residentes_de(plaza).map(|h| h.heroe.id).chain(self.heroes().filter(|h| h.heroe.presencia.ubicacion == dentro).map(|h| h.heroe.id)).collect();
        let afectados: Vec<Afectado> = ids
            .into_iter()
            .map(|id| {
                let h = self.heroe(id).expect("existe");
                let sobrevivieron = |ids: &Vec<u64>| ids.iter().copied().filter(|s| h.heroe.escuadra(*s).is_some_and(|e| e.con_soldados())).collect();
                Afectado {
                    heroe: id,
                    residente: h.heroe.residencia == Some(Residencia::Asentamiento(plaza as u32)),
                    dentro: h.heroe.presencia.ubicacion == dentro,
                    columna: h.columna,
                    lucharon: lucharon.iter().find(|(l, _)| *l == id).map(|(_, ids)| sobrevivieron(ids)).unwrap_or_default(),
                }
            })
            .collect();

        self.tr.tocar(Clase::Faccion, u64::from(vieja));
        self.tr.tocar(Clase::Faccion, u64::from(conquistador));
        let forja_de_partida = Forja::de_partida(&self.estado.reglas.economia.militar.objetos.forja);
        let c = {
            let a = self.estado.asentamientos.get_mut(&plaza).expect("existe");
            a.faccion = conquistador;
            (a.puerta, a.cargos) = Default::default();
            a.fundadores.clear();
            a.de_la_faccion_desde = t;
            (a.resto_tributo, a.permite_reabastecer_aliados, a.almacen_cerrado_a_ciudadanos, a.reclutamiento_cerrado_a_ciudadanos) = (0, false, false, false);
            a.forja = Forja { fondo: a.forja.fondo, ..forja_de_partida };
            let c = aplicar_conquista(&cr, &datos, &mut a.economia, t);
            (a.protegida_hasta, a.conquistada_hasta, a.ocupada_hasta) = (Some(c.protegida_hasta), Some(c.protegida_hasta), Some(c.ocupacion_hasta));
            a.economia.limitar_orden_por_conquista(&datos);
            a.economia.agravios.clear();
            (a.economia.tomada, a.economia.retomada_hasta) = (None, None);
            c
        };
        if c.muralla_danada {
            self.reparar_muralla_danada(t, plaza);
        }
        let entidad = entidad_conquista(plaza);
        self.estado.generaciones.subir(entidad);
        let clave = self.estado.generaciones.clave(entidad);
        self.estado.cola.programar(c.protegida_hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinProteccion));
        self.estado.cola.programar(c.ocupacion_hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinOcupacion));
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.descontento_tras_conquista(plaza, t);
        self.incidentes_tras_conquista(plaza, t);
        self.levantamiento_tras_conquista(plaza, vieja, t);
        self.cambiar_plaza_de_faccion(plaza, vieja, Some(conquistador));
        self.residentes_tras_la_conquista(t, plaza, vieja, conquistador);
        self.tr.tocar_todos(Clase::Faccion, [u64::from(vieja), u64::from(conquistador)]);
        self.dar_experiencia_por(t, conquistador, politica::nivel::Hecho::Conquista, super::experiencia::motivo::CONQUISTA);
        self.dar_prestigio(t, conquistador, self.estado.reglas.economia.politica.prestigio.conquista, super::prestigio::motivo::CONQUISTA);
        self.avance(t, Dueno::Faccion(conquistador), "conquistas", 1);
        self.mirar_misiones(t, Dueno::Faccion(conquistador));
        self.misiones_con_plaza_de_faccion(t, conquistador);
        self.avanzadas_de_la_madre_conquistada(plaza, t);
        self.contactos_nuevos(plaza, t);
        self.vaciar_tras_conquista(t, plaza);
        self.guarnicion_de_pueblos_tras_conquista(plaza);
        let nueva = self.estado.asentamientos[&plaza].faccion;
        self.liberar_guarnicion_de_visita(plaza, |h| h.faccion != Some(nueva));
        let defensores: Vec<u64> = lucharon.iter().map(|(h, _)| *h).collect();
        let robado = self.pierden_la_mitad_del_carro(&defensores);

        self.disolver_convocatorias_de_plaza(t, plaza);
        let refugio_de = refugio(&self.estado.asentamientos.values().filter(|a| a.faccion == vieja && a.id != plaza).map(|a| (a.id as u32, a.posicion.dist(posicion))).collect::<Vec<_>>());
        let campamento = self.geografia.as_ref().and_then(|g| g.mapa.campamentos.iter().enumerate().min_by_key(|(_, c)| c.dist2(posicion)).map(|(i, _)| i as u32)).unwrap_or(0);
        let nueva = residencia_tras_desalojo(refugio_de, campamento);
        for d in planear_desalojo(&afectados, nueva) {
            if d.residencia.is_some() {
                self.mudar_de_residencia(d.heroe, d.residencia);
                aplicar_desalojo(&mut self.heroe_mut(d.heroe).heroe, &d);
            }
            match &d.salida {
                None => {}
                Some(Salida::ALaColumna { columna, escuadras }) => {
                    if !escuadras.is_empty() {
                        self.tras_retomar(t, *columna, escuadras, &Mercancia::new(), 0, TipoColumna::Personal, Politica::Rechazar);
                    }
                    self.ubicar_en_columna(d.heroe, *columna);
                }
                Some(Salida::ColumnaNueva { con_faccion_de_la_plaza, escuadras }) => {
                    self.columna_de_salida(t, d.heroe, posicion, con_faccion_de_la_plaza.then_some(vieja), escuadras);
                }
            }
            self.emitir_propio(t, "heroe.desalojado", vec![plaza], vec![("heroe", d.heroe as i64), ("residente", d.residencia.is_some() as i64), ("dentro", d.salida.is_some() as i64)]);
            self.si_esta_fuera_sale_del_mundo(d.heroe, t);
        }

        self.cerrar_comercio(plaza, MotivoDeCierre::Conquista, t);

        let quedan = self.plazas_de(vieja).count();
        if faccion_derrotada(quedan) {
            self.registrar_derrota(vieja, Some(conquistador));
            self.diplomacia_tras_derrota(t, vieja);
            self.emitir_propio(t, "faccion.derrotada", vec![plaza], vec![("faccion", vieja as i64), ("por", conquistador as i64)]);
            self.reprogramar_anillos(t);
        }
        self.emitir_propio(
            t,
            "asentamiento.conquistada",
            vec![plaza],
            vec![
                ("faccionAnterior", vieja as i64),
                ("faccion", conquistador as i64),
                ("ejercito", ejercito as i64),
                ("protegidaHasta", c.protegida_hasta),
                ("ocupadaHasta", c.ocupacion_hasta),
                ("edificiosDanados", c.edificios_danados.len() as i64),
                ("pesantsPerdidos", c.poblacion_perdida.0),
                ("artesanosPerdidos", c.poblacion_perdida.1),
                ("noblezaPerdida", c.poblacion_perdida.2),
                ("murallaCompleta", c.muralla_completa as i64),
                ("murallaDanada", c.muralla_danada as i64),
                ("carroPerdido", total(&robado)),
            ],
        );
        robado
    }

    pub(super) fn reparar_muralla_danada(&mut self, t: Instante, plaza: u64) {
        self.sincronizar_recintos(plaza);
        let sucesos = self.con_exterior(plaza, t, |eco, x| {
            let mut ev = vec![];
            eco.levantar_recintos(t, x, &mut ev);
            ev
        });
        self.anotar_sucesos(plaza, t, &sucesos.unwrap_or_default());
    }

    pub(super) fn columna_de_salida(&mut self, t: Instante, heroe: u64, posicion: Punto, faccion: Option<u32>, escuadras: &[u64]) -> u64 {
        let posicion = self.al_borde(posicion);
        let mr = self.militar_de(faccion);
        let id = self.nuevo_id();
        let hn = self.heroe_mut(heroe);
        let (viveres, carro) = (std::mem::take(&mut hn.heroe.viveres), std::mem::take(&mut hn.carro));
        let heroes = [heroe];
        let militar = &self.estado.militar;
        let columna = Columna::salir(&mr, id, faccion, heroe, TipoColumna::Personal, Politica::Rechazar, escuadras.to_vec(), carro, viveres, t, &|ids| militar.soldados_de(&heroes, ids));
        let e = self.columna_suelta(columna, posicion);
        self.alta_de_columna(t, e);
        self.ubicar_en_columna(heroe, id);
        id
    }

    pub(super) fn proteger_al_fundar(&mut self, plaza: u64, t: Instante) {
        let hasta = t + self.estado.reglas.economia.combate.ocupacion.proteccion;
        self.estado.asentamientos.get_mut(&plaza).expect("existe").protegida_hasta = Some(hasta);
        let clave = self.estado.generaciones.clave(entidad_conquista(plaza));
        self.estado.cola.programar(hasta, PRIO_ASENTAMIENTO, clave, Carga::Combate(SucesoCombate::FinProteccion));
    }

    pub(super) fn fin_de_proteccion(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.protegida_hasta = None;
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "asentamiento.proteccion_terminada", vec![plaza], vec![]);
    }

    pub(super) fn fin_de_ocupacion(&mut self, plaza: u64, t: Instante) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        (a.ocupada_hasta, a.economia.ocupado) = (None, false);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.emitir_propio(t, "asentamiento.ocupacion_terminada", vec![plaza], vec![]);
    }
}

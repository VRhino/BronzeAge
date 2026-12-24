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
        self.estado.encargos.fondos.remove(&plaza);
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
        self.mirar_misiones_de_faccion(t, conquistador);
        self.avanzadas_de_la_madre_conquistada(plaza, t);
        self.actualizar_tierra(t);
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

#[cfg(test)]
mod pruebas {
    use super::super::pueblos::pruebas::{alrededor, avanzada, ordenar};
    use super::super::tomada::pruebas::dos_plazas;
    use super::*;
    use crate::nucleo::construccion::MotivoRuina;
    use asentamiento::avanzadas::Estado as EstadoAvanzada;
    use asentamiento::catalogo::Tipo;
    use asentamiento::edificio::Fuente;
    use combate::caravana::Zona;

    fn mio(n: &Nucleo, id: u64, centro: Punto) -> Vec<Punto> {
        alrededor(centro, 1_000, 100_000).filter(|&p| n.en_zona(id, p)).collect()
    }

    fn empujada(n: &mut Nucleo, plaza: u64) -> Punto {
        let centro = n.estado.asentamientos[&plaza].posicion;
        let antes = mio(n, plaza, centro);
        let geo = n.geografia.clone().expect("mundo");
        let donde = alrededor(centro, 15_000, 30_000).find(|&p| n.en_zona(plaza, p) && geo.es_tierra_firme(p)).expect("tierra propia");
        n.estado.asentamientos.get_mut(&plaza).expect("existe").economia.avanzadas = vec![avanzada(9_001, donde, EstadoAvanzada::Operativa)];
        n.rehacer_tierra();
        *mio(n, plaza, centro).iter().find(|p| !antes.contains(p)).expect("la avanzada gana tierra")
    }

    #[test]
    fn al_conquistar_la_provincia_entera_pasa_y_sus_obras_empujan_para_la_nueva() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.asentamientos.get_mut(&b).expect("existe").faccion = 2;
        n.rehacer_tierra();
        let ganado = empujada(&mut n, b);
        let centro = n.estado.asentamientos[&b].posicion;
        let provincia = mio(&n, b, centro);
        assert_eq!(n.faccion_del_suelo(&[ganado]), [Some(2)]);
        assert_eq!(n.estado.asentamientos[&a].faccion, 1);
        n.conquistar_plaza(n.ahora(), b, 1, 0, &[]);
        assert!(n.faccion_del_suelo(&provincia).iter().all(|&f| f == Some(1)), "la provincia entera pasa");
        assert_eq!(n.faccion_del_suelo(&[ganado]), [Some(1)], "y la avanzada empuja para la nueva");
    }

    #[test]
    fn retomada_sin_que_nadie_construya_la_frontera_vuelve_a_donde_estaba() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let ganado = empujada(&mut n, a);
        let antes = n.lazos_zona(a);
        n.quedar_tomada(n.ahora(), a);
        n.cerrar_version(n.ahora(), false);
        assert!(!n.en_zona(a, ganado) && n.lazos_zona(a) != antes, "tomada, se encoge");
        n.retomar_plaza(n.ahora(), a);
        n.cerrar_version(n.ahora(), false);
        assert_eq!(n.lazos_zona(a), antes);
        assert!(n.en_zona(a, ganado));
    }

    #[test]
    fn en_ruinas_la_plaza_suelta_toda_su_provincia() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let ganado = empujada(&mut n, a);
        let centro = n.estado.asentamientos[&a].posicion;
        let provincia = mio(&n, a, centro);
        assert!(provincia.contains(&ganado));
        n.arruinar(n.ahora(), a, MotivoRuina::Arrasada, None);
        assert!(n.faccion_del_suelo(&provincia).iter().all(Option::is_none) && n.lazos_zona(a).is_empty());
    }

    #[test]
    fn la_lenera_conserva_su_parcela_aunque_quede_fuera_de_la_tierra() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let geo = n.geografia.clone().expect("mundo");
        let centro = n.estado.asentamientos[&a].posicion;
        for (pa, i) in geo.mapa.parcelas.iter().zip(0u32..) {
            if pa.centro.dist(centro) <= 17_000 {
                n.estado.parcelas_ocupadas.insert(i, u64::MAX);
            }
        }
        assert_eq!(ordenar(&mut n, Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::Lenera }), None);
        let lenera = |n: &Nucleo| n.estado.asentamientos[&a].economia.edificios.iter().find(|e| e.tipo == Tipo::Lenera).and_then(|e| e.fuente);
        let fuente = lenera(&n);
        let Some(Fuente::Parcela(p)) = fuente else { panic!("la Leñera toma una parcela") };
        n.estado.asentamientos.get_mut(&a).expect("existe").radio = 1_000;
        n.rehacer_tierra();
        assert!(!n.en_zona(a, geo.mapa.parcelas[p as usize].centro), "queda fuera");
        n.avanzar_hasta(n.ahora() + 10 * base::MS_POR_MINUTO);
        assert_eq!((lenera(&n), n.estado.parcelas_ocupadas.get(&p)), (fuente, Some(&a)));
    }

    #[test]
    fn la_fertilidad_de_una_plaza_se_mide_hasta_donde_llega_su_tierra_y_no_su_radio() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let geo = n.geografia.clone().expect("mundo");
        let centro = n.estado.asentamientos[&a].posicion;
        let medida = |n: &Nucleo, radio| geo.fertilidad_de_zona(centro, radio, &|p| n.en_zona(a, p));
        let alcance = n.radio_que_cubre(a);
        let otro = (1..=300).map(|u| u * 1_000).find(|&r| medida(&n, r) != medida(&n, alcance)).expect("un radio que mide distinto");
        n.estado.asentamientos.get_mut(&a).expect("existe").radio = otro;
        assert_eq!(n.fertilidad_de_zona(a), Some(medida(&n, alcance)));
    }

    #[test]
    fn la_zona_de_un_asalto_es_la_de_la_tierra_que_empuja_la_avanzada() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let centro = n.estado.asentamientos[&a].posicion;
        let antes = mio(&n, a, centro);
        let ganado = empujada(&mut n, a);
        assert!(!antes.contains(&ganado));
        assert_eq!((n.zona_en(ganado, Some(1)), n.zona_en(ganado, Some(2))), (Zona::DelDuenoOAliado, Zona::Ajena));
    }

    #[test]
    fn una_caravana_que_cruza_tierra_ajena_lejos_de_su_ciudad_para_en_ella() {
        let Some((mut n, _, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.estado.asentamientos.get_mut(&b).expect("existe").faccion = 2;
        n.rehacer_tierra();
        let centro = n.estado.asentamientos[&b].posicion;
        n.estado.asentamientos.get_mut(&b).expect("existe").radio = 1_000;
        let lejos: Vec<Punto> = alrededor(centro, 18_000, 18_000).filter(|&p| n.en_zona(b, p)).collect();
        let cruza = lejos.into_iter().find_map(|p| {
            let destino = Punto::new(2 * p.x - centro.x, 2 * p.y - centro.y);
            let ruta = n.trazar_ruta(998, 999, p, destino, 1, 0)?;
            ruta.paradas.iter().any(|x| u64::from(x.0) == b).then_some(())
        });
        assert!(cruza.is_some(), "una ruta que sale de su provincia para en la ciudad");
    }

    #[test]
    fn la_plaza_reposta_a_la_columna_que_esta_en_su_tierra_y_no_solo_en_su_radio() {
        let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let ganado = empujada(&mut n, a);
        let e = n.crear_ejercito(n.ahora(), "r", 1, ganado, 500, 100_000).expect("columna");
        let columna = &mut n.estado.ejercitos.get_mut(&e).expect("existe").columna;
        (columna.tipo, columna.viveres.maximo) = (TipoColumna::Personal, Some(1_000_000_000));
        let eco = &mut n.estado.asentamientos.get_mut(&a).expect("existe").economia;
        eco.almacen.agregar(Recurso::Trigo, 100_000_000);
        n.estado.asentamientos.get_mut(&a).expect("existe").radio = 1_000;
        let antes = n.estado.ejercitos[&e].columna.viveres.valor_en(n.ahora());
        n.repostar_en_la_zona(a, n.ahora());
        assert!(n.estado.ejercitos[&e].columna.viveres.valor_en(n.ahora()) > antes);
    }
}


//! La plaza tomada por los rebeldes (Orden_Publico §11.4): cómo entra en ese estado (pierde un levantamiento) y cómo sale de él (su Facción la retoma).

use super::mercado::id32;
use super::*;
use crate::estado_comercio::entidad_trueque;
use asentamiento::edificio::Estado as EstadoEdificio;
use comercio::evento::Evento as EventoComercio;
use comercio::orden_mercado::EstadoOrden;
use comercio::ruina::{cancelar_trueques, TruequeCancelado};

impl Nucleo {
    pub(super) fn es_tomada(&self, plaza: u64) -> bool {
        self.estado.asentamientos.get(&plaza).is_some_and(|a| a.economia.tomada.is_some())
    }

    /// ¿Tiene la plaza un levantamiento convocado (desde la convocatoria hasta que se cancela o su batalla se decide)?
    pub(super) fn levantamiento_convocado(&self, plaza: u64) -> bool {
        self.estado.combate.levantamientos.get(&plaza).is_some_and(|l| l.batalla_en.is_some())
    }

    /// El rechazo de una orden de administración sobre una plaza tomada; la administración del servidor no se rechaza (Orden_Publico §11.4).
    pub(super) fn rechazar_si_tomada(&self, p: &Peticion, plaza: u64) -> Result<(), Respuesta> {
        if p.admin || !self.es_tomada(plaza) {
            return Ok(());
        }
        Err(Respuesta::rechazo(rechazos::ORDEN_PLAZA_TOMADA, format!("{} está tomada por los rebeldes: no se administra ni se saca nada de ella", ids::asentamiento(plaza)), self.estado.version))
    }

    /// Los rebeldes ganan el levantamiento: la plaza queda tomada. Su cola de obras, sus obras en marcha, sus mejoras y su ascenso se cancelan devolviendo lo pagado; sus órdenes de mercado y
    /// sus trueques se anulan sin tocar la flota; sus políticas se anulan y sus plazos de levantamiento se borran (§11.4).
    pub(super) fn quedar_tomada(&mut self, t: Instante, plaza: u64) {
        let datos = self.estado.reglas.economia.datos.clone();
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.quedar_tomada(&datos, t);
        // Lo pagado vuelve al almacén (lo que no cabe se pierde). Un edificio dañado que espera su reconstrucción no ha pagado nada: ni se toca; si ya la había empezado, vuelve a esperar.
        let e = &mut a.economia;
        if let Some(asc) = e.ascenso.take() {
            e.almacen.devolver(&datos.nivel.ascenso[&asc.nivel_objetivo].costo);
        }
        let mut quitados = vec![];
        for id in e.edificios.iter().map(|x| x.id).collect::<Vec<_>>() {
            let x = e.edificios.iter_mut().find(|x| x.id == id).expect("existe");
            let def = datos.catalogo.tipo(x.tipo);
            if let Some(m) = x.mejora.take() {
                let costo = def.nivel(m.nivel_objetivo).map(|n| n.costo_mejora.clone()).unwrap_or_default();
                e.almacen.devolver(&costo);
            } else if x.estado == EstadoEdificio::EnConstruccion && x.danado {
                (x.estado, x.completa_en) = (EstadoEdificio::EnCola, None);
                let mitad: Vec<_> = def.costo.iter().map(|&(rec, n)| (rec, (n * datos.fraccion_reconstruccion + asentamiento::datos::UNO - 1) / asentamiento::datos::UNO)).collect();
                e.almacen.devolver(&mitad);
            } else if x.estado == EstadoEdificio::EnConstruccion {
                e.almacen.devolver(&def.costo);
                quitados.push((id, x.fuente));
                e.edificios.retain(|y| y.id != id);
            } else if (x.estado == EstadoEdificio::EnCola && !x.danado) || x.mejora_en_cola {
                let fuente = x.fuente;
                e.quitar_de_cola(&datos, id).expect("está en la cola");
                if e.edificio(id).is_none() {
                    quitados.push((id, fuente));
                }
            }
        }
        e.politicas = Default::default();
        e.restablecer_politica_alimentaria();
        e.consumo_pausado.clear();
        for (id, fuente) in quitados {
            if let Some(a) = self.estado.asentamientos.get_mut(&plaza) {
                a.urbe.quitar(id); // su pieza deja de ocupar suelo
            }
            self.liberar_fuente(plaza, fuente);
        }
        let pid = id32(plaza);
        let activas: Vec<u64> = self.estado.comercio.libro.ordenes.iter().filter(|o| o.asentamiento == pid && o.estado == EstadoOrden::Activa).map(|o| o.id).collect();
        for orden in activas {
            self.cancelar_orden(t, orden);
        }
        for TruequeCancelado { acuerdo, socia } in cancelar_trueques(pid, &mut self.estado.comercio.acuerdos) {
            self.tr.tocar(Clase::Acuerdo, acuerdo);
            self.invalidar_comercio(entidad_trueque(acuerdo));
            self.emitir_comercio(t, EventoComercio::TruequeCancelado { acuerdo, socia }, vec![socia as u64], &[]);
        }
        self.estado.combate.levantamientos.remove(&plaza);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tocar_capital_de(plaza);
        self.emitir_propio(t, "orden.plaza_tomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    /// La Facción dueña gana la retoma: la plaza deja de estar tomada, sus ocupaciones se liberan, los plazos de sus incidentes y de su descontento empiezan de nuevo (se conservan las
    /// resistencias y los campamentos) y queda sin levantamientos durante `calma`.
    pub(super) fn retomar_plaza(&mut self, t: Instante, plaza: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.retomar(&self.estado.reglas.economia.datos, t);
        // Lo que venció mientras estaba tomada (obras de avanzadas, celdas de muralla) se acaba ahora.
        self.fines_de_plaza(plaza, t);
        self.incidentes_tras_retoma(plaza, t);
        self.descontento_tras_retoma(plaza, t);
        let calma = self.estado.reglas.economia.datos.orden.levantamiento.calma;
        self.estado.combate.levantamientos.entry(plaza).or_default().en_calma_hasta = Some(t + calma);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tocar_capital_de(plaza);
        self.emitir_propio(t, "orden.plaza_retomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    /// La capital de la Facción de la plaza puede haber cambiado (una tomada no hace de capital): la Facción la vuelve a contar.
    fn tocar_capital_de(&mut self, plaza: u64) {
        if let Some(a) = self.estado.asentamientos.get(&plaza) {
            self.tr.tocar(Clase::Faccion, u64::from(a.faccion));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::estado_combate::{CampamentoBandidos, OrigenBandidos, PlazosDeDescontento, PlazosDeLevantamiento};
    use asentamiento::asentamiento::Ascenso;
    use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada, Etapa};
    use asentamiento::catalogo::Tipo;
    use asentamiento::edificio::{Edificio, Mejora};
    use asentamiento::orden::Incidente;
    use asentamiento::pueblos::{EstadoPueblo, Pueblo, Sitio};
    use asentamiento::Recurso;
    use mundo::{Mundo, OpcionesValidacion};
    use rutas::Rutas;
    use std::collections::BTreeMap;

    const MIN: Instante = base::MS_POR_MINUTO;

    /// Un núcleo sobre el mundo acordado con dos plazas de la Facción 1 (la segunda, de otro campamento); `None` si no está el artefacto (se omite, como las pruebas de `tests/`).
    fn dos_plazas() -> Option<(Nucleo, u64, u64)> {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
        let texto = std::fs::read_to_string(raiz.join("mundo-acordado.json")).ok()?;
        let tras = &texto[texto.find("\"hash\"")? + 6..];
        let inicio = tras.find('"')? + 1;
        let hash = &tras[inicio..inicio + tras[inicio..].find('"')?];
        let m = Mundo::cargar(&std::fs::read(raiz.join(format!("salida/mundo/mundo-{hash}.bin"))).ok()?, &OpcionesValidacion::default()).ok()?;
        let (rutas, mundo_hash) = (Arc::new(Rutas::desde_mundo(&m)), m.hash().to_string());
        let mut reglas = Reglas::default();
        let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
        (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
        let mut n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes::default(), semilla: 3, inicio: 0, rutas, mundo_hash, mundo: Some(Arc::new(m)) });
        let admin = |id: &str, c: Comando| Peticion::nueva("admin", id, c).de_admin();
        assert!(n.aplicar_en(0, admin("nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 })).aceptada());
        let mut plazas = vec![];
        for campamento in [0, 1] {
            let c = n.puerta_de_campamento(campamento)?;
            let sitio = (0..12)
                .flat_map(|k| (0..360).map(move |g| (50_000 + k * 10_000, g)))
                .map(|(r, g)| {
                    let (co, se) = trazado::cos_sen_1000(g);
                    Punto::new(c.x + r * i64::from(co) / 1000, c.y + r * i64::from(se) / 1000)
                })
                .find(|&p| n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde))?;
            let e = n.crear_ejercito(0, &format!("c{campamento}"), 1, sitio, 500, 100_000).ok()?;
            assert!(n.aplicar_en(0, admin(&format!("car{campamento}"), Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
            let r = n.aplicar_en(0, Peticion::nueva(&format!("c{campamento}"), &format!("f{campamento}"), Comando::Fundar { ejercito: e }));
            assert!(r.aceptada(), "{r:?}");
            plazas.push(r.creadas[0]);
        }
        Some((n, plazas[0], plazas[1]))
    }

    fn hechos(n: &Nucleo, codigo: &str) -> Vec<EventoNucleo> {
        n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }

    fn sumar(total: &mut BTreeMap<Recurso, i64>, costo: &[(Recurso, i64)]) {
        costo.iter().for_each(|&(r, n)| *total.entry(r).or_default() += n);
    }

    #[test]
    fn al_quedar_tomada_se_devuelve_la_cola_las_obras_las_mejoras_y_el_ascenso_pero_no_lo_que_no_se_pago() {
        let Some((mut n, plaza, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let datos = n.estado.reglas.economia.datos.clone();
        let (vivienda, con_niveles) = (datos.catalogo.tipo(Tipo::Vivienda), datos.construccion.con_niveles[0]);
        let mejora = datos.catalogo.tipo(con_niveles).nivel(2).expect("tiene nivel 2").costo_mejora.clone();
        let (mitad, ascenso): (Vec<_>, _) = (vivienda.costo.iter().map(|&(r, c)| (r, (c * datos.fraccion_reconstruccion + 999_999) / 1_000_000)).collect(), datos.nivel.ascenso[&2].costo.clone());
        let eco = &mut n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
        let (en_cola, en_obra, danado_en_cola, danado_en_obra, con_mejora, mejora_en_cola) = (9_001, 9_002, 9_003, 9_004, 9_005, 9_006);
        let e = |id, tipo, estado| Edificio::nuevo(id, tipo, estado);
        let mut obra = e(en_obra, Tipo::Vivienda, asentamiento::edificio::Estado::EnConstruccion);
        obra.completa_en = Some(10 * MIN);
        let mut danado1 = e(danado_en_cola, Tipo::Vivienda, asentamiento::edificio::Estado::EnCola);
        danado1.danado = true;
        let mut danado2 = e(danado_en_obra, Tipo::Vivienda, asentamiento::edificio::Estado::EnConstruccion);
        (danado2.danado, danado2.completa_en) = (true, Some(10 * MIN));
        let mut m1 = e(con_mejora, con_niveles, asentamiento::edificio::Estado::Activo);
        m1.mejora = Some(Mejora { nivel_objetivo: 2, completa_en: 10 * MIN });
        let mut m2 = e(mejora_en_cola, con_niveles, asentamiento::edificio::Estado::Activo);
        m2.mejora_en_cola = true;
        eco.edificios.extend([e(en_cola, Tipo::Vivienda, asentamiento::edificio::Estado::EnCola), obra, danado1, danado2, m1, m2]);
        eco.ascenso = Some(Ascenso { nivel_objetivo: 2, iniciado_en: 0, completa_en: 10 * MIN });
        asentamiento::recurso::TODOS.iter().for_each(|&r| eco.almacen.ampliar(r, 100_000_000)); // que quepa todo lo devuelto
        let antes: Vec<i64> = asentamiento::recurso::TODOS.iter().map(|&r| eco.almacen.cantidad(r)).collect();
        let mut esperado = BTreeMap::new();
        for costo in [&vivienda.costo, &vivienda.costo, &mejora, &mejora, &mitad, &ascenso] {
            sumar(&mut esperado, costo);
        }
        n.quedar_tomada(MIN, plaza);
        let eco = &n.estado.asentamientos[&plaza].economia;
        for (&r, &c) in &esperado {
            assert_eq!(eco.almacen.cantidad(r) - antes[r.indice()], c, "se devuelve lo pagado de {}", r.nombre());
        }
        let ids: Vec<u32> = eco.edificios.iter().map(|x| x.id).collect();
        assert!(![en_cola, en_obra].iter().any(|i| ids.contains(i)), "la cola y la obra desaparecen");
        let x = |id| eco.edificio(id).unwrap();
        assert!(x(danado_en_cola).danado && x(danado_en_cola).estado == asentamiento::edificio::Estado::EnCola, "el dañado sin pagar ni se toca");
        assert!(x(danado_en_obra).danado && x(danado_en_obra).estado == asentamiento::edificio::Estado::EnCola, "el que se reconstruía vuelve a esperar");
        assert!(x(con_mejora).mejora.is_none() && x(con_mejora).activo() && !x(mejora_en_cola).mejora_en_cola && x(mejora_en_cola).activo(), "las mejoras se cancelan y el edificio sigue");
        assert!(eco.ascenso.is_none());
        assert_eq!(eco.orden.efectivo, -100_000);
        assert_eq!(eco.tomada.map(|t| t.desde), Some(MIN));
    }

    #[test]
    fn al_quedar_tomada_se_cancelan_ordenes_de_mercado_y_trueques_sin_tocar_la_flota_y_se_anulan_politicas_y_plazos() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let admin = |id: &str, c: Comando| Peticion::nueva("admin", id, c).de_admin();
        for (i, plaza) in [a, b].into_iter().enumerate() {
            n.estado.asentamientos.get_mut(&plaza).unwrap().economia.edificios.push(Edificio::nuevo(9_100 + i as u32, Tipo::Mercado, asentamiento::edificio::Estado::Activo));
            assert!(n.aplicar_en(0, admin(&format!("m{i}"), Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Madera, cantidad: 100_000 })).aceptada());
        }
        let madera = n.estado.asentamientos[&a].economia.almacen.cantidad(Recurso::Madera);
        let orden = n.aplicar_en(0, admin("orden", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Recurso::Madera, cantidad: 40_000, precio: None }));
        assert!(orden.aceptada(), "{orden:?}");
        assert_eq!(n.estado.asentamientos[&a].economia.almacen.cantidad(Recurso::Madera), madera - 40_000, "lo apartado sale del almacén");
        let trueque = n.aplicar_en(0, admin("trueque", Comando::ProponerTrueque { a, b, lineas_a: vec![(Recurso::Madera, 1_000)], lineas_b: vec![(Recurso::Piedra, 1_000)] }));
        assert!(trueque.aceptada(), "{trueque:?}");
        let caravana = n.aplicar_en(0, admin("caravana", Comando::CrearCaravana { asentamiento: a })).creadas[0];
        let flota = |n: &Nucleo| n.estado.comercio.flota_de(a).map(|k| (k.id, k.origen, k.estado)).collect::<Vec<_>>();
        let (flota_antes, v0) = (flota(&n), n.estado.version);
        assert_eq!(flota_antes.len(), 1);
        let eco = &mut n.estado.asentamientos.get_mut(&a).unwrap().economia;
        eco.politicas = asentamiento::politicas::Politicas::desde_activas(vec![asentamiento::politicas::Activa { id: "x".into(), cargo: asentamiento::Cargo::Gobernador, expira_en: 1_000 * MIN }]);
        eco.politica_alimentaria = asentamiento::poblacion::PoliticaAlimentaria::Austeridad;
        eco.consumo_pausado.push(Recurso::Trigo);
        n.estado.combate.levantamientos.insert(a, PlazosDeLevantamiento { convoca_en: Some(5), ..Default::default() });
        n.quedar_tomada(MIN, a);
        n.cerrar_version(MIN, true);
        let eco = &n.estado.asentamientos[&a].economia;
        assert_eq!(eco.almacen.cantidad(Recurso::Madera), madera, "lo apartado vuelve");
        assert!(n.estado.comercio.libro.ordenes.iter().all(|o| o.estado != comercio::orden_mercado::EstadoOrden::Activa), "sin órdenes activas");
        assert!(n.estado.comercio.acuerdos.iter().all(|x| x.estado != comercio::trueque::EstadoTrueque::Propuesto && x.estado != comercio::trueque::EstadoTrueque::Activo), "trueques fuera");
        assert_eq!(flota(&n), flota_antes, "la flota ni se mueve ni se destruye ({caravana})");
        assert!(eco.politicas.activas().is_empty() && eco.consumo_pausado.is_empty());
        assert_eq!(eco.politica_alimentaria, asentamiento::poblacion::PoliticaAlimentaria::Normal);
        assert!(n.estado.combate.levantamientos.get(&a).is_none());
        assert_eq!(hechos(&n, "orden.plaza_tomada").len(), 1);
        assert!(n.cambios_desde(v0).is_some());
    }

    fn pueblo(id: u64, incidente: Option<Incidente>) -> Pueblo {
        Pueblo { id, tipo: Tipo::Mina, sitio: Sitio::Nodo(0), nivel: 1, estado: EstadoPueblo::Activo, mejora: None, rebano: None, almacen: asentamiento::Almacen::nuevo(1_000_000), carro: None, lleno: false, nombre: String::new(), incidente }
    }

    /// La capital sin designar es la plaza más antigua; tomada, pasa a la siguiente y vuelve al retomarla; con todas tomadas es la de siempre, y una tomada no se designa.
    #[test]
    fn una_plaza_tomada_no_hace_de_capital_mientras_lo_este() {
        let Some((mut n, vieja, nueva)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let t = n.ahora();
        assert_eq!(n.capital_de(1), Some(vieja));
        n.quedar_tomada(t, vieja);
        assert_eq!((n.capital_de(1), n.plaza_de_oro(nueva)), (Some(nueva), nueva), "la tesorería se va con la capital");
        let rey = n.faccion(1).and_then(|f| f.rey).expect("F1 tiene Rey");
        let cuenta = n.heroe(rey).unwrap().cuenta.clone();
        let r = n.aplicar_en(t, Peticion::nueva(&cuenta, "capital", Comando::DesignarCapital { heroe: rey, faccion: 1, asentamiento: vieja }));
        assert!(matches!(r.resultado, Resultado::Rechazada { codigo: rechazos::ORDEN_PLAZA_TOMADA, .. }), "{r:?}");
        n.quedar_tomada(t, nueva);
        assert_eq!(n.capital_de(1), Some(vieja), "con todas tomadas, la de siempre");
        n.retomar_plaza(t, nueva);
        assert_eq!(n.capital_de(1), Some(nueva));
        n.retomar_plaza(t, vieja);
        assert_eq!(n.capital_de(1), Some(vieja), "vuelve al retomarla");
    }

    #[test]
    fn al_retomar_se_liberan_las_ocupaciones_se_conservan_resistencias_y_campamentos_y_hay_48_horas_de_calma() {
        let Some((mut n, plaza, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let ocupacion = Some(Incidente::Ocupacion { desde: 10, gravedad: 1, nivel_plaza: 1 });
        let eco = &mut n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.pueblos.push(pueblo(9_001, Some(Incidente::Resistencia { desde: 5 })));
        eco.pueblos.push(pueblo(9_002, ocupacion));
        eco.avanzadas.push(Avanzada { id: 9_200, posicion: Punto::new(0, 0), etapa: Etapa::Atalaya, estado: EstadoAvanzada::Operativa, obra: None, almacen: asentamiento::Almacen::nuevo(0), incidente: ocupacion });
        let campamento = 77;
        n.estado.combate.bandidos.insert(campamento, CampamentoBandidos { id: campamento, posicion: Punto::new(1_000, 1_000), nivel: 1, origen: OrigenBandidos::Descontento(plaza), bosque: None, ultimo_saqueo: None });
        n.estado.combate.incidentes.insert(plaza, crate::estado_combate::PlazosDeIncidentes { ocupacion_en: Some(7), ..Default::default() });
        n.estado.combate.descontento.insert(plaza, PlazosDeDescontento { ancla: Some(7), ..Default::default() });
        n.quedar_tomada(MIN, plaza);
        let t = 100 * MIN;
        n.retomar_plaza(t, plaza);
        n.cerrar_version(t, true);
        let eco = &n.estado.asentamientos[&plaza].economia;
        let (r, datos) = (&n.estado.reglas.economia.datos.orden, &n.estado.reglas.economia.datos);
        assert_eq!((eco.tomada, eco.orden.efectivo, eco.retomada_hasta), (None, r.tomada.orden_al_retomar, Some(t + r.tomada.retoma)));
        assert!(eco.pueblos.iter().find(|p| p.id == 9_001).unwrap().incidente.is_some(), "la resistencia se queda");
        assert!(eco.pueblos.iter().find(|p| p.id == 9_002).unwrap().incidente.is_none() && eco.avanzadas[0].incidente.is_none(), "las ocupaciones se liberan");
        assert!(n.estado.combate.bandidos.contains_key(&campamento), "el campamento de descontento se queda");
        let liberadas = hechos(&n, "orden.liberada");
        assert!(liberadas.len() == 2 && liberadas.iter().all(|h| h.dato("causa") == Some(super::incidentes::causa::BATALLA)), "{liberadas:?}");
        assert_eq!(hechos(&n, "orden.plaza_retomada").len(), 1);
        assert_eq!(n.estado.combate.levantamientos[&plaza].en_calma_hasta, Some(t + 48 * 60 * MIN), "48 h sin levantamientos ({:?})", datos.orden.levantamiento.calma);
        assert!(n.estado.combate.incidentes.get(&plaza).is_none_or(|d| d.ocupacion_en.is_none()), "el ciclo de ocupaciones empieza de nuevo");
        assert_eq!(n.estado.combate.descontento.get(&plaza).and_then(|d| d.ancla), Some(t), "el de descontento, también");
    }
}

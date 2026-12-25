use super::mercado::id32;
use super::*;
use crate::estado::PRIO_CONTRATO;
use asentamiento::edificio::Estado as EstadoEdificio;
use comercio::orden_mercado::EstadoOrden;

impl Nucleo {
    pub(super) fn es_tomada(&self, plaza: u64) -> bool {
        self.estado.asentamientos.get(&plaza).is_some_and(|a| a.economia.tomada.is_some())
    }

    pub(super) fn levantamiento_convocado(&self, plaza: u64) -> bool {
        self.estado.combate.levantamientos.get(&plaza).is_some_and(|l| l.batalla_en.is_some())
    }

    pub(super) fn rechazar_si_tomada(&self, p: &Peticion, plaza: u64) -> Result<(), Respuesta> {
        if p.admin || !self.es_tomada(plaza) {
            return Ok(());
        }
        Err(Respuesta::rechazo(rechazos::ORDEN_PLAZA_TOMADA, format!("{} está tomada por los rebeldes: no se administra ni se saca nada de ella", ids::asentamiento(plaza)), self.estado.version))
    }

    pub(super) fn quedar_tomada(&mut self, t: Instante, plaza: u64) {
        let datos = self.estado.reglas.economia.datos.clone();
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.quedar_tomada(&datos, t);
        let clave = self.estado.generaciones.clave(plaza);
        self.estado.cola.programar(t + datos.orden.tomada.ruina, PRIO_CONTRATO, clave, Carga::Ruina);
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
                e.almacen.devolver(&asentamiento::asentamiento::Asentamiento::coste_de_reparacion(&datos, x));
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
        e.restablecer_politica_alimentaria();
        e.consumo_pausado.clear();
        for (id, fuente) in quitados {
            if let Some(a) = self.estado.asentamientos.get_mut(&plaza) {
                a.urbe.quitar(id);
            }
            self.liberar_fuente(plaza, fuente);
        }
        let pid = id32(plaza);
        let activas: Vec<u64> = self.estado.comercio.libro.ordenes.iter().filter(|o| o.asentamiento == pid && o.estado == EstadoOrden::Activa).map(|o| o.id).collect();
        for orden in activas {
            self.cancelar_orden(t, orden);
        }
        self.estado.combate.levantamientos.remove(&plaza);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tocar_capital_de(plaza);
        self.emitir_propio(t, "orden.plaza_tomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    pub(super) fn retomar_plaza(&mut self, t: Instante, plaza: u64) {
        let Some(a) = self.estado.asentamientos.get_mut(&plaza) else { return };
        a.economia.retomar(&self.estado.reglas.economia.datos, t);
        self.fines_de_plaza(plaza, t);
        self.incidentes_tras_retoma(plaza, t);
        self.descontento_tras_retoma(plaza, t);
        let calma = self.estado.reglas.economia.datos.orden.levantamiento.calma;
        self.estado.combate.levantamientos.entry(plaza).or_default().en_calma_hasta = Some(t + calma);
        self.tr.tocar(Clase::Asentamiento, plaza);
        self.tocar_capital_de(plaza);
        self.emitir_propio(t, "orden.plaza_retomada", vec![plaza], vec![("plaza", plaza as i64)]);
    }

    fn tocar_capital_de(&mut self, plaza: u64) {
        if let Some(a) = self.estado.asentamientos.get(&plaza) {
            self.tr.tocar(Clase::Faccion, u64::from(a.faccion));
        }
    }
}

#[cfg(test)]
pub(super) mod pruebas {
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

    pub(in super::super) fn dos_plazas() -> Option<(Nucleo, u64, u64)> {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
        let hash = mundo::hash_acordado(&raiz)?;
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
            let r = n.aplicar_en(0, Peticion::nueva(&format!("c{campamento}"), &format!("f{campamento}"), Comando::Fundar { ejercito: e, calle: None }));
            assert!(r.aceptada(), "{r:?}");
            plazas.push(r.creadas[0]);
        }
        Some((n, plazas[0], plazas[1]))
    }

    #[test]
    fn bajar_de_nivel_en_el_nucleo_deja_al_dia_los_contadores_y_la_zona_no_se_encoge() {
        let Some((mut n, plaza, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let admin = Peticion::nueva("admin", "n4", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 4 }).de_admin();
        assert!(n.aplicar_en(0, admin).aceptada());
        let radio = n.estado.asentamientos[&plaza].radio;
        assert_eq!((n.plazas_en_nivel(4), n.plazas_con_alcanzado(4)), (1, 1));
        assert!(n.bajar_nivel_de_plaza(0, plaza, 2));
        assert_eq!((n.plazas_en_nivel(3), n.plazas_con_alcanzado(3), n.plazas_en_nivel(2)), (0, 0, 1));
        let a = &n.estado.asentamientos[&plaza];
        assert_eq!((a.nivel(), a.nivel_actual(), a.radio), (2, 2, radio));
        assert!(!n.bajar_nivel_de_plaza(0, plaza, 2), "no hay nada que bajar");
        assert!(!n.bajar_nivel_de_plaza(0, 999_999, 1));
    }

    #[test]
    fn la_ruina_dice_su_motivo_y_quien_la_derribo_en_el_hecho_y_en_la_cronica() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        n.arruinar(0, a, MotivoRuina::Abandonada, None);
        n.estado.asentamientos.get_mut(&b).unwrap().nombre = "Uruk".into();
        n.arruinar(0, b, MotivoRuina::Arrasada, Some(2));
        n.cerrar_version(0, true);
        let texto = |e: &EventoNucleo| e.valores.iter().find_map(|(k, d)| match d {
            crate::estado::Dato::Texto(s) if *k == "motivo" => Some(s.clone()),
            _ => None,
        });
        let ruinas = hechos(&n, "asentamiento.ruinas");
        assert_eq!(ruinas.iter().map(texto).collect::<Vec<_>>(), [Some("abandonada".into()), Some("arrasada".into())]);
        assert_eq!((ruinas[0].dato("por"), &ruinas[0].facciones[..]), (None, &[1][..]));
        assert_eq!((ruinas[1].dato("por"), &ruinas[1].facciones[..]), (Some(2), &[1, 2][..]));
        assert_eq!(n.faccion(1).unwrap().derrota, Some(politica::faccion::Derrota::Por(2)));
        assert_eq!(hechos(&n, "faccion.derrotada")[0].dato("por"), Some(2));
        let cronica: Vec<_> = hechos(&n, "cronica.entrada").into_iter().filter(|e| texto(e).is_some()).collect();
        assert_eq!((texto(&cronica[1]), cronica[1].dato("por")), (Some("arrasada".into()), Some(2)));
        let nombre = crate::estado::Dato::Texto("Uruk".into());
        assert!(cronica[1].valores.contains(&("nombre", nombre)) && cronica[1].dato("faccion") == Some(1), "{:?}", cronica[1]);
        let tipado = crate::proyeccion::eventos::evento_dominio(&n, &ruinas[1], 1).tipado;
        assert_eq!(tipado, Some(contrato::v1::evento_dominio::Tipado::PlazaEnRuinas(contrato::v1::PlazaEnRuinas { asentamiento_id: crate::proyeccion::ids::asentamiento(b), recursos_faltantes: vec![], motivo: "arrasada".into(), ganador_faccion_id: Some("f-2".into()), nombre: "Uruk".into(), faccion_id: "f-1".into() })));
    }

    #[test]
    fn la_ruina_por_mantenimiento_espera_a_que_acabe_la_batalla_y_la_conquistada_no_cae() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let ord = |n: &mut Nucleo, id: &str, c: Comando| {
            let r = n.aplicar_en(n.ahora(), Peticion::nueva("admin", id, c).de_admin());
            assert!(r.aceptada(), "{r:?}");
        };
        ord(&mut n, "g", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(crate::Relacion::Guerra) });
        let mut asaltos = vec![];
        for plaza in [a, b] {
            let p = n.estado.asentamientos[&plaza].posicion;
            let ejercito = n.crear_ejercito(n.ahora(), &format!("rival{plaza}"), 2, Punto::new(p.x + 3_000, p.y), 500, 100_000).unwrap();
            let heroe = n.estado.ejercitos[&ejercito].columna.lider;
            n.estado.politica.facciones.asignar_rey(2, heroe).unwrap();
            let tropa = militar::catalogo::Tropa::MiliciaLanceros;
            let cantidad = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
            ord(&mut n, &format!("e{plaza}"), Comando::DarEscuadra { heroe, tropa, cantidad });
            n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
            ord(&mut n, &format!("s{plaza}"), Comando::AbrirAsalto { heroe, asentamiento: plaza });
            let eco = &mut n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
            (eco.fundado_en, eco.medidor.valor) = (-100 * 24 * 60 * MIN, 1);
            for recurso in asentamiento::recurso::TODOS {
                eco.almacen.quitar(recurso, i64::MAX);
            }
            asaltos.push(heroe);
        }
        n.avanzar_hasta(n.ahora() + 2 * MIN);
        assert_eq!(n.bloqueos().asentamientos.len(), 2, "las dos batallas siguen abiertas");
        for plaza in [a, b] {
            assert_eq!(n.estado.asentamientos.get(&plaza).map(|x| x.economia.medidor.valor), Some(0), "agotado, pero la batalla la sostiene");
        }
        let asalto = n.batallas().find(|x| x.bloqueo.asentamiento.map(u64::from) == Some(a)).unwrap().id;
        n.estado.batallas.batallas.get_mut(&asalto).unwrap().iniciada_por = asaltos[0];
        ord(&mut n, "x", Comando::CancelarBatalla { heroe: asaltos[0], batalla: asalto });
        n.avanzar_hasta(n.ahora() + 2 * MIN);
        assert!(!n.estado.asentamientos.contains_key(&a), "resistió, y cae al acabar");
        while !n.bloqueos().asentamientos.is_empty() {
            n.avanzar_hasta(n.ahora() + MIN);
        }
        n.avanzar_hasta(n.ahora() + 5 * MIN);
        assert_eq!(n.estado.asentamientos.get(&b).map(|x| x.faccion), Some(2), "la conquistada no cae por lo que debía el anterior dueño");
    }

    #[test]
    fn un_recluta_no_recibe_embajada_ni_cargo_y_su_rango_se_proyecta() {
        let Some((mut n, plaza, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let fundador = n.faccion(1).unwrap().ciudadanos.clone();
        let (rey, otro) = (fundador[0], fundador[1]);
        let mut f = n.faccion(1).unwrap().clone();
        f.reclutas.insert(otro);
        n.estado.politica.facciones.insertar(f);
        let cuenta = n.heroe(rey).unwrap().cuenta.clone();
        let codigo = |n: &mut Nucleo, id: &str, c: Comando| match n.aplicar_en(0, Peticion::nueva(&cuenta, id, c)).resultado {
            crate::comando::Resultado::Rechazada { codigo, .. } => codigo,
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        };
        assert_eq!(codigo(&mut n, "e", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: otro }), crate::comando::rechazos::FACCION_RECLUTA);
        let cargo = Comando::AsignarCargoLocal { heroe: rey, asentamiento: plaza, cargo: politica::Cargo::Gobernador, designado: otro };
        assert_eq!(codigo(&mut n, "c", cargo), crate::comando::rechazos::FACCION_RECLUTA);
        let miembros = crate::proyeccion::propios::faccion(&n, 1).miembros;
        let rango = |h: u64| miembros.iter().find(|m| m.heroe_id == crate::proyeccion::ids::heroe(h)).and_then(|m| m.rango.clone());
        assert_eq!((rango(rey), rango(otro)), (Some("rey".into()), Some("recluta".into())));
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
        asentamiento::recurso::TODOS.iter().for_each(|&r| eco.almacen.ampliar(r, 100_000_000));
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
    fn al_quedar_tomada_se_cancelan_ordenes_de_mercado_sin_tocar_la_flota_y_las_decisiones_quedan_sin_efecto() {
        let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
        let admin = |id: &str, c: Comando| Peticion::nueva("admin", id, c).de_admin();
        for (i, plaza) in [a, b].into_iter().enumerate() {
            n.estado.asentamientos.get_mut(&plaza).unwrap().economia.edificios.push(Edificio::nuevo(9_100 + i as u32, Tipo::Mercado, asentamiento::edificio::Estado::Activo));
            assert!(n.aplicar_en(0, admin(&format!("m{i}"), Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Madera, cantidad: 100_000 })).aceptada());
        }
        let madera = n.estado.asentamientos[&a].economia.almacen.cantidad(Recurso::Madera);
        let orden = n.aplicar_en(0, admin("orden", Comando::ColocarOrdenMercado { asentamiento: a, venta: true, recurso: Recurso::Madera, cantidad: 40_000, precio: None, a_cambio: false, duracion: None }));
        assert!(orden.aceptada(), "{orden:?}");
        assert_eq!(n.estado.asentamientos[&a].economia.almacen.cantidad(Recurso::Madera), madera - 40_000, "lo apartado sale del almacén");
        let caravana = n.aplicar_en(0, admin("caravana", Comando::CrearCaravana { asentamiento: a })).creadas[0];
        let flota = |n: &Nucleo| n.estado.comercio.flota_de(a).map(|k| (k.id, k.origen, k.estado)).collect::<Vec<_>>();
        let (flota_antes, v0) = (flota(&n), n.estado.version);
        assert_eq!(flota_antes.len(), 1);
        let eco = &mut n.estado.asentamientos.get_mut(&a).unwrap().economia;
        eco.decisiones = [(1, "compacta".to_string())].into();
        eco.politica_alimentaria = asentamiento::poblacion::PoliticaAlimentaria::Austeridad;
        eco.consumo_pausado.push(Recurso::Trigo);
        n.estado.combate.levantamientos.insert(a, PlazosDeLevantamiento { batalla_en: Some(5), ..Default::default() });
        n.quedar_tomada(MIN, a);
        n.cerrar_version(MIN, true);
        let eco = &n.estado.asentamientos[&a].economia;
        assert_eq!(eco.almacen.cantidad(Recurso::Madera), madera, "lo apartado vuelve");
        assert!(n.estado.comercio.libro.ordenes.iter().all(|o| o.estado != comercio::orden_mercado::EstadoOrden::Activa), "sin órdenes activas");
        assert_eq!(flota(&n), flota_antes, "la flota ni se mueve ni se destruye ({caravana})");
        assert!(eco.consumo_pausado.is_empty());
        assert_eq!((eco.decisiones.len(), eco.factor(&n.estado.reglas.economia.datos, "factorCosteMuralla")), (1, asentamiento::datos::UNO), "la tomada las conserva sin efecto");
        assert_eq!(eco.politica_alimentaria, asentamiento::poblacion::PoliticaAlimentaria::Normal);
        assert!(!n.estado.combate.levantamientos.contains_key(&a));
        assert_eq!(hechos(&n, "orden.plaza_tomada").len(), 1);
        assert!(n.cambios_desde(v0).is_some());
    }

    fn pueblo(id: u64, incidente: Option<Incidente>) -> Pueblo {
        Pueblo { id, tipo: Tipo::Mina, sitio: Sitio::Nodo(0), nivel: 1, estado: EstadoPueblo::Activo, mejora: None, rebano: None, almacen: asentamiento::Almacen::nuevo(1_000_000), carro: None, lleno: false, nombre: String::new(), incidente, saqueado_hasta: None }
    }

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
        assert_eq!(n.estado.combate.levantamientos[&plaza].en_calma_hasta, Some(t + 24 * 60 * MIN), "24 h sin levantamientos ({:?})", datos.orden.levantamiento.calma);
        assert!(n.estado.combate.incidentes.get(&plaza).is_none_or(|d| d.ocupacion_en.is_none()), "el ciclo de ocupaciones empieza de nuevo");
        assert_eq!(n.estado.combate.descontento.get(&plaza).and_then(|d| d.ancla), Some(t), "el de descontento, también");
    }
}

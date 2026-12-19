//! Las órdenes de los jugadores sobre un asentamiento: cola manual, reembolsos, mejoras y bloqueos del ascenso.

use asentamiento::asentamiento::{Ascenso, Asentamiento, Evento, Exterior, Gratuito, Sitios, SitiosLibres, Urbano};
use asentamiento::ascenso::Bloqueo;
use asentamiento::catalogo::Tipo;
use asentamiento::datos::{Reglas, UNO};
use asentamiento::edificio::{Edificio, Edificios, Estado, Fuente};
use asentamiento::obras::ErrorObra;
use asentamiento::produccion::Fuentes;
use asentamiento::pueblos::{EstadoPueblo, Pueblo, Sitio};
use asentamiento::recurso::Recurso;
use asentamiento::poblacion::PoliticaAlimentaria::{Austeridad, Bonanza, Normal, Racionamiento};
use asentamiento::Almacen;
use base::{Mil, MS_POR_MINUTO};

struct SinMundo;
impl Fuentes for SinMundo {
    fn densidad_parcela(&self, _: u32) -> i64 {
        0
    }
    fn extraer(&mut self, _: u32, _: Mil) -> Mil {
        0
    }
}

/// Un yacimiento inagotable: da todo lo que se le pide.
struct Veta;
impl Fuentes for Veta {
    fn densidad_parcela(&self, _: u32) -> i64 {
        0
    }
    fn extraer(&mut self, _: u32, pedido: Mil) -> Mil {
        pedido
    }
}

/// Un asentamiento rico para probar órdenes sin esperar a la economía, que comió entera la cesta de todos los niveles el minuto anterior.
fn rico(r: &Reglas) -> Asentamiento {
    let mut a = Asentamiento::fundar(r, 0, &[], 3);
    a.poblacion.cesta = r.poblacion.bienes.iter().filter(|b| b.aporte > 0).map(|b| (b.recurso, 1_000, UNO)).collect();
    for &rec in asentamiento::recurso::TODOS.iter() {
        a.almacen.ampliar(rec, 10_000_000);
        a.almacen.poner(rec, 5_000_000);
    }
    a
}

/// Las reglas con la Granja de antes del 2026-11-11, que subía a los niveles 2, 3 y 4 (2×3, 4×3 y 6×6; 240, 480 y 960 minutos): la Granja de hoy no
/// sube de nivel, pero las mejoras y la huella que crece siguen siendo reglas del motor y se prueban con ella.
fn con_granja_mejorable() -> Reglas {
    let mut r = Reglas::cargar();
    let mut b = asentamiento::datos::bloque("EDIFICIO_CATALOGO");
    let nivel = |trigo: i64, (ancho, alto): (i64, i64), (madera, piedra): (i64, i64), obra: i64| {
        serde_json::json!({ "trabajadoresRequeridos": 4, "recetas": [], "produccionBaseTrigo": trigo, "tamano": { "ancho": ancho, "alto": alto },
            "costoMejora": { "madera": madera, "piedra": piedra }, "obraMinutos": obra })
    };
    let niveles = b["granja"]["niveles"].as_object_mut().expect("niveles de la Granja");
    niveles.insert("2".into(), nivel(180, (2, 3), (60, 20), 240));
    niveles.insert("3".into(), nivel(240, (4, 3), (120, 40), 480));
    niveles.insert("4".into(), nivel(360, (6, 6), (240, 80), 960));
    r.catalogo = asentamiento::catalogo::Catalogo::de(&b);
    r
}

/// Ocupa todas las cuadrillas con obras que no acabarán (así lo que se encargue después espera en la cola).
fn ocupar_cuadrillas(a: &mut Asentamiento, r: &Reglas) {
    for k in 0..r.construccion.necesidades.maximo_en_construccion_simultanea as u32 {
        let mut e = Edificio::nuevo(900 + k, Tipo::Vivienda, Estado::EnConstruccion);
        e.completa_en = Some(i64::MAX / 2);
        a.edificios.push(e);
    }
}

macro_rules! exterior {
    ($r:expr, $sitios:expr, $mundo:expr) => {
        Exterior {
            reglas: $r,
            fuentes: &mut $mundo,
            sitios: &mut $sitios,
            fertilidad: UNO,
            tiene_tecnologia: &|_| false,
            factor_tecnologia: &|_| UNO,
            nivel_faccion: 1,
            maravilla_desbloqueada: false,
            estatuas_permitidas: 0,
            es_capital: true,
            faccion_tiene_gran_fundicion: false,
            ciudadanos: 0,
            distancia_capital: 0,
            comida_guarnicion: vec![],
            nutrido: Default::default(),
            felicidad_extra: UNO,
            nobleza_extra: UNO,
            recaudacion_extra: UNO,
            ocupacion_conquista: false,
            aedas_residentes: 0,
            valor_guarnicion: 0,
            campamentos: 0,
            cupo_para_recuperar: true,
            importado_24h: &|_| 0,
        }
    };
}

#[test]
fn la_cola_manual_paga_al_encolar_respeta_los_topes_y_se_reembolsa_entera_al_quitar() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let antes = a.almacen.cantidad(Recurso::Madera);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    assert_eq!(a.almacen.cantidad(Recurso::Madera), antes - 10_000, "paga los 10 de madera al encolar");
    assert_eq!(a.edificio(id).unwrap().prioridad, 900, "banda «manual»");
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::CentroUrbano, &mut vec![]), Err(ErrorObra::TipoNoManual));
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Palacio, &mut vec![]), Err(ErrorObra::NivelInsuficiente), "el Palacio pide nivel 3");
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Maravilla, &mut vec![]), Err(ErrorObra::PrestigioInsuficiente), "la Maravilla pide el umbral de prestigio de la Facción, no una Era");
    a.quitar_de_cola(&r, id).unwrap();
    assert_eq!(a.almacen.cantidad(Recurso::Madera), antes, "se devuelve el coste completo");
    assert!(a.edificio(id).is_none());
    assert_eq!(a.quitar_de_cola(&r, id), Err(ErrorObra::NoExiste));
    // Cola de cuatro: la quinta se rechaza.
    for _ in 0..4 {
        a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    }
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]), Err(ErrorObra::ColaLlena));
}

#[test]
fn la_maravilla_pide_el_umbral_de_prestigio_y_la_estatua_la_capital_y_un_umbral_por_estatua() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    // La Maravilla: sin el umbral, el prestigio; con él se llega al nivel 5 de plaza que también pide (esta es de nivel 1).
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Maravilla, &mut vec![]), Err(ErrorObra::PrestigioInsuficiente));
    x.maravilla_desbloqueada = true;
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Maravilla, &mut vec![]), Err(ErrorObra::NivelInsuficiente));
    // La estatua: fuera de la capital, ni con prestigio de sobra; en la capital, tantas como estatuas deja el prestigio, contando las que están en obra.
    (x.es_capital, x.estatuas_permitidas) = (false, 2);
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Estatua, &mut vec![]), Err(ErrorObra::SoloEnCapital));
    x.es_capital = true;
    x.estatuas_permitidas = 0;
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Estatua, &mut vec![]), Err(ErrorObra::PrestigioInsuficiente), "sin ningún umbral alcanzado");
    x.estatuas_permitidas = 2;
    a.anadir_manual(0, &r, &mut x, Tipo::Estatua, &mut vec![]).unwrap();
    a.anadir_manual(0, &r, &mut x, Tipo::Estatua, &mut vec![]).unwrap();
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Estatua, &mut vec![]), Err(ErrorObra::PrestigioInsuficiente), "las dos en obra ya cuentan");
    assert_eq!(a.edificios.en_cualquier_estado(Tipo::Estatua), 2);
}

#[test]
fn cancelar_una_obra_en_curso_no_devuelve_nada_y_la_cola_toma_la_cuadrilla_libre() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let espera = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    assert_eq!(a.cancelar_obra(5, &r, espera, &mut vec![]), Err(ErrorObra::NoEstaEnObra), "en la cola se quita, no se cancela");
    let madera = a.almacen.cantidad(Recurso::Madera);
    let mut ev = vec![];
    assert_eq!(a.cancelar_obra(5 * MS_POR_MINUTO, &r, 900, &mut ev), Ok(true));
    assert!(a.edificio(900).is_none(), "el edificio en construcción desaparece");
    assert_eq!(a.almacen.cantidad(Recurso::Madera), madera, "no se recupera nada");
    assert_eq!(ev[0], Evento::ObraCancelada { id: 900, mejora: false });
    assert!(matches!(ev[1], Evento::ObraIniciada { id, .. } if id == espera), "la que esperaba arranca en ese instante: {ev:?}");
    assert_eq!(a.edificio(espera).unwrap().estado, Estado::EnConstruccion);
    // Una mejora en curso se abandona: el edificio sigue activo en su nivel.
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let nivel = a.edificio(granja).unwrap().nivel_interno;
    a.edificios.iter_mut().find(|e| e.id == granja).unwrap().mejora = Some(asentamiento::edificio::Mejora { nivel_objetivo: nivel + 1, completa_en: i64::MAX / 2 });
    let mut ev = vec![];
    assert_eq!(a.cancelar_obra(6 * MS_POR_MINUTO, &r, granja, &mut ev), Ok(false));
    let g = a.edificio(granja).unwrap();
    assert_eq!((g.estado, g.nivel_interno, g.mejora), (Estado::Activo, nivel, None));
    assert_eq!(ev[0], Evento::ObraCancelada { id: granja, mejora: true });
    assert_eq!(a.cancelar_obra(6 * MS_POR_MINUTO, &r, granja, &mut vec![]), Err(ErrorObra::NoEstaEnObra), "activo y sin mejora");
    assert_eq!(a.cancelar_obra(6 * MS_POR_MINUTO, &r, 12_345, &mut vec![]), Err(ErrorObra::NoExiste));
}

#[test]
fn los_tipos_unicos_y_los_topes_de_nivel_se_hacen_cumplir() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    a.medidor.nivel_actual = 2;
    a.nivel = 2;
    let mut x = exterior!(&r, s, w);
    a.anadir_manual(0, &r, &mut x, Tipo::Taberna, &mut vec![]).unwrap();
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Taberna, &mut vec![]), Err(ErrorObra::Unico));
    // La Granja es única (2026-11-02): la de la fundación es la de la ciudad.
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Granja, &mut vec![]), Err(ErrorObra::Unico));
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::GranFundicion, &mut vec![]), Err(ErrorObra::NivelInsuficiente), "pide capital de nivel 4");
    // Tres Fundiciones en el nivel 2; la cuarta choca con el tope de transformación.
    for _ in 0..3 {
        let id = a.anadir_manual(0, &r, &mut x, Tipo::Fundicion, &mut vec![]).unwrap();
        a.edificios.iter_mut().find(|e| e.id == id).unwrap().estado = Estado::EnConstruccion; // libera el cupo de la cola
    }
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Fundicion, &mut vec![]), Err(ErrorObra::TopeTransformacion));
}

#[test]
fn en_la_plaza_1_se_encargan_barracon_galeria_armeria_y_fundicion_con_tope_de_dos_talleres_y_el_palacio_pide_la_3() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    let encargar = |a: &mut Asentamiento, x: &mut Exterior, tipo| {
        let id = a.anadir_manual(0, &r, x, tipo, &mut vec![])?;
        a.edificios.iter_mut().find(|e| e.id == id).unwrap().estado = Estado::EnConstruccion; // libera el cupo de la cola
        Ok::<u32, ErrorObra>(id)
    };
    assert_eq!(a.nivel_actual(), 1);
    assert!(encargar(&mut a, &mut x, Tipo::Barracon).is_ok() && encargar(&mut a, &mut x, Tipo::GaleriaDeTiro).is_ok());
    for taller in [Tipo::Armeria, Tipo::Fundicion] {
        assert!(encargar(&mut a, &mut x, taller).is_ok() && encargar(&mut a, &mut x, taller).is_ok(), "{taller:?}: dos en la plaza 1");
        assert_eq!(encargar(&mut a, &mut x, taller), Err(ErrorObra::TopeTransformacion), "{taller:?}: la tercera, no");
    }
    assert_eq!(encargar(&mut a, &mut x, Tipo::Curtiduria), Err(ErrorObra::NivelInsuficiente), "la Curtiduría sigue en la plaza 2");
    assert_eq!(r.catalogo.tipo(Tipo::Caballerizas).nivel_construccion, 2, "las Caballerizas se quedan en la plaza 2");
    a.medidor.nivel_actual = 2;
    assert_eq!(encargar(&mut a, &mut x, Tipo::Palacio), Err(ErrorObra::NivelInsuficiente), "el Palacio, no en la plaza 2");
    a.medidor.nivel_actual = 3;
    assert!(encargar(&mut a, &mut x, Tipo::Palacio).is_ok(), "sí en la 3");
}

#[test]
fn la_auto_construccion_levanta_talleres_ya_en_la_plaza_1() {
    // Sus artesanos cuentan para los 400 habitantes del nivel 2 (2026-12-16), así que no frenan el ascenso.
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    (a.nivel, a.medidor.nivel_actual) = (1, 1);
    let mut x = exterior!(&r, s, w);
    a.avanzar_hasta(60 * MS_POR_MINUTO, &mut x);
    assert!([Tipo::Armeria, Tipo::Fundicion].iter().any(|&t| a.edificios.en_cualquier_estado(t) > 0));
}

#[test]
fn las_obras_nuevas_tardan_lo_de_cada_tramo_de_plaza() {
    let r = Reglas::cargar();
    let (obra, mejora) = (|t| r.catalogo.tipo(t).tiempo_minutos, |t, n| r.catalogo.tipo(t).nivel(n).and_then(|n| n.obra_minutos));
    // Plaza 1, 2, 3 y 4: construir (barracón, taberna, palacio, gran fundición) y mejorar (palacio a 2 en la plaza 3 y a 3 en la 4).
    assert_eq!([Tipo::Barracon, Tipo::Taberna, Tipo::Palacio, Tipo::GranFundicion].map(obra), [20, 30, 480, 1440]);
    assert_eq!([mejora(Tipo::Barracon, 2), mejora(Tipo::Barracon, 3), mejora(Tipo::Palacio, 2), mejora(Tipo::Palacio, 3)], [Some(120), Some(360), Some(8640), Some(17280)]);
    assert_eq!([mejora(Tipo::Granero, 2), mejora(Tipo::Granero, 3), mejora(Tipo::Granero, 4), mejora(Tipo::Fundicion, 3)], [Some(40), Some(80), Some(160), Some(1440)]);
    assert_eq!([2, 3, 4, 5].map(|n| r.nivel.ascenso[&n].obra_minutos), [30, 360, 1440, 4320], "ascenso: 30 min, 6 h, 24 h y 72 h");
    // Pueblos y aldeas: extractor y aldea a nivel 1, y los niveles 2 y 3 de ambos.
    assert_eq!(obra(Tipo::MinaCobre), 20);
    let p = &r.pueblos;
    assert_eq!((p.aldea.niveles[&1].obra_minutos, p.aldea.niveles[&2].obra_minutos, p.aldea.niveles[&3].obra_minutos), (30, 60, 180));
    assert_eq!((p.extractor.niveles[&2].obra_minutos, p.extractor.niveles[&3].obra_minutos), (60, 180));
}

#[test]
fn la_fundacion_trae_60_campesinos_6_viviendas_150_de_madera_y_60_de_piedra() {
    let r = Reglas::cargar();
    let a = Asentamiento::fundar(&r, 0, &r.materiales_iniciales, r.viviendas_iniciales);
    assert_eq!((a.poblacion.pesants, a.edificios.en_cualquier_estado(Tipo::Vivienda)), (60, 6));
    assert_eq!((a.almacen.cantidad(Recurso::Madera), a.almacen.cantidad(Recurso::Piedra), a.almacen.cantidad(Recurso::Oro)), (150_000, 60_000, 100_000));
}

#[test]
fn el_empuje_de_fundacion_dura_24_horas_desde_fundado_en_y_acelera_el_crecimiento() {
    let r = Reglas::cargar();
    let fundado = 5 * MS_POR_MINUTO;
    let (mut con, mut sin) = (Asentamiento::fundar(&r, fundado, &r.materiales_iniciales, r.viviendas_iniciales), Asentamiento::fundar(&r, fundado, &r.materiales_iniciales, r.viviendas_iniciales));
    let fin = fundado + 24 * 60 * MS_POR_MINUTO;
    assert_eq!((con.empuje_hasta(&r), con.en_empuje(&r, fundado), con.en_empuje(&r, fin - 1), con.en_empuje(&r, fin)), (fin, true, true, false));
    // Un minuto dentro del empuje frente a uno de la misma plaza fuera de él: crece más deprisa dentro.
    let (mut s1, mut w1, mut s2, mut w2) = (SitiosLibres, SinMundo, SitiosLibres, SinMundo);
    con.auto_pausada = true;
    sin.auto_pausada = true;
    sin.fundado_en = fundado - 24 * 60 * MS_POR_MINUTO;
    let (mut x1, mut x2) = (exterior!(&r, s1, w1), exterior!(&r, s2, w2));
    for m in 1..=30 {
        con.avanzar_hasta(fundado + m * MS_POR_MINUTO, &mut x1);
        sin.avanzar_hasta(fundado + m * MS_POR_MINUTO, &mut x2);
    }
    assert!(con.poblacion.pesants > sin.poblacion.pesants, "con empuje {} frente a sin él {}", con.poblacion.pesants, sin.poblacion.pesants);
}

#[test]
fn con_solo_trigo_se_cobra_el_20_por_ciento_de_los_impuestos_salvo_en_el_empuje_de_fundacion() {
    // Economia_Construccion §9.2b: la misma plaza, el mismo minuto, dentro y fuera del empuje de fundación.
    let r = Reglas::cargar();
    let oro_del_minuto = |fundado_en: i64| {
        let mut a = Asentamiento::fundar(&r, 0, &r.materiales_iniciales, r.viviendas_iniciales);
        a.fundado_en = fundado_en;
        a.auto_pausada = true;
        a.poblacion.pesants = 10_000;
        let (mut s, mut w) = (SitiosLibres, SinMundo);
        let mut x = exterior!(&r, s, w);
        let antes = a.almacen.cantidad(Recurso::Oro);
        a.avanzar_minuto(MS_POR_MINUTO, &mut x);
        a.almacen.cantidad(Recurso::Oro) - antes
    };
    let (dentro, fuera) = (oro_del_minuto(0), oro_del_minuto(-48 * 60 * MS_POR_MINUTO));
    assert!(fuera > 0 && (dentro - 5 * fuera).abs() <= 5, "dentro {dentro}, fuera {fuera}");
}

#[test]
fn mover_en_cola_intercambia_prioridades_con_el_vecino() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let ids: Vec<u32> = (0..3).map(|_| a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap()).collect();
    for (k, &id) in ids.iter().enumerate() {
        a.edificios.iter_mut().find(|e| e.id == id).unwrap().prioridad = 900 - k as i64; // orden: 0, 1, 2
    }
    a.mover_en_cola(ids[2], true).unwrap();
    let prioridad = |a: &Asentamiento, id| a.edificio(id).unwrap().prioridad;
    assert_eq!((prioridad(&a, ids[2]), prioridad(&a, ids[1])), (899, 898), "sube una posición y el vecino baja");
    a.mover_en_cola(ids[2], true).unwrap();
    assert_eq!(prioridad(&a, ids[2]), 900, "llega a la cabeza");
    a.mover_en_cola(ids[2], true).unwrap();
    assert_eq!(prioridad(&a, ids[2]), 900, "en el extremo no hace nada");
}

#[test]
fn mover_en_cola_a_igual_prioridad_cambia_el_orden() {
    // 2026-12-09 (Víctor): las obras añadidas a mano tienen todas la misma prioridad y ◀ ▶ no las movía.
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let ids: Vec<u32> = (0..3).map(|_| a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap()).collect();
    let cola = |a: &Asentamiento| -> Vec<u32> {
        let mut c: Vec<&Edificio> = a.edificios.iter().filter(|e| ids.contains(&e.id)).collect();
        c.sort_by_key(|e| std::cmp::Reverse(e.prioridad));
        c.iter().map(|e| e.id).collect()
    };
    assert_eq!(cola(&a), ids, "de partida, en el orden en que se añadieron");
    a.mover_en_cola(ids[2], true).unwrap();
    assert_eq!(cola(&a), vec![ids[0], ids[2], ids[1]], "sube una posición");
    a.mover_en_cola(ids[0], false).unwrap();
    assert_eq!(cola(&a), vec![ids[2], ids[0], ids[1]], "baja una posición");
}

#[test]
fn la_granja_de_la_fundacion_no_sube_de_nivel() {
    // 2026-11-11 (decisión del autor): la Granja tiene un solo nivel; ni a mano ni sola se mejora.
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    assert_eq!(a.mejorar_ahora(0, &r, &mut x, granja, &mut vec![]), Err(ErrorObra::NoEsMejorable));
    a.avanzar_minuto(MS_POR_MINUTO, &mut x);
    assert!(a.edificio(granja).unwrap().mejora.is_none(), "la auto-construcción tampoco la mejora");
}

#[test]
fn el_palacio_no_sube_al_nivel_3_sin_camino_real() {
    // Tecnologia_Aedas: la mejora a 3 pide la tecnología Camino Real.
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    (a.nivel, a.medidor.nivel_actual) = (4, 4);
    let mut palacio = Edificio::nuevo(500, Tipo::Palacio, Estado::Activo);
    palacio.nivel_interno = 2;
    a.edificios.push(palacio);
    let mut x = exterior!(&r, s, w);
    assert_eq!(a.mejorar_ahora(0, &r, &mut x, 500, &mut vec![]), Err(ErrorObra::NoEsMejorable));
    x.tiene_tecnologia = &|t| t == "camino_real";
    assert_eq!(a.mejorar_ahora(0, &r, &mut x, 500, &mut vec![]), Ok(()));
}

#[test]
fn una_mejora_manual_paga_ocupa_cuadrilla_y_sube_el_nivel_al_terminar() {
    let r = con_granja_mejorable();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    a.mejorar_ahora(0, &r, &mut x, granja, &mut vec![]).unwrap();
    assert_eq!(a.edificios.cuadrillas_ocupadas(), 1);
    assert_eq!(a.mejorar_ahora(0, &r, &mut x, granja, &mut vec![]), Err(ErrorObra::NoEsMejorable), "ya se está mejorando");
    // La obra base de la Granja son 120 minutos; el nivel 2 tarda ×2 = 240.
    let m = a.edificio(granja).unwrap().mejora.unwrap();
    assert_eq!((m.nivel_objetivo, m.completa_en), (2, 240 * MS_POR_MINUTO));
    let mut ev = vec![];
    let mut s2 = SitiosLibres;
    let mut w2 = SinMundo;
    let mut x2 = exterior!(&r, s2, w2);
    for minuto in 1..=240 {
        ev.extend(a.avanzar_hasta(minuto * MS_POR_MINUTO, &mut x2));
    }
    assert!(ev.contains(&Evento::MejoraCompletada { id: granja, nivel: 2 }));
    assert_eq!(a.edificio(granja).unwrap().nivel_interno, 2);
}

/// Una ciudad donde la Granja no puede crecer: no hay hueco para su huella nueva.
struct SinHuecoParaCrecer;
impl Sitios for SinHuecoParaCrecer {
    fn proponer(&mut self, tipo: Tipo, u: &Urbano, ids: &mut u32, anclas: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
        SitiosLibres.proponer(tipo, u, ids, anclas)
    }
    fn tomar(&mut self, _: u32, _: Tipo, _: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
        Some(vec![])
    }
    fn hueco_al_mejorar(&mut self, _: u32, tipo: Tipo, _: u8, _: &Urbano) -> bool {
        tipo != Tipo::Granja
    }
}

#[test]
fn la_mejora_automatica_no_arranca_sin_hueco_para_la_huella_nueva() {
    let r = con_granja_mejorable();
    let arranca = |sitios: &mut dyn Sitios| {
        let mut a = rico(&r);
        let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
        let mut w = SinMundo;
        let mut x = exterior!(&r, *sitios, w);
        a.avanzar_minuto(MS_POR_MINUTO, &mut x); // la encola
        a.avanzar_minuto(2 * MS_POR_MINUTO, &mut x); // y arranca
        let g = a.edificio(granja).unwrap();
        g.mejora.is_some() || g.mejora_en_cola
    };
    assert!(arranca(&mut SitiosLibres), "con hueco, la Granja mejora sola");
    assert!(!arranca(&mut SinHuecoParaCrecer), "sin hueco no se encola (como la manual) y no retiene cuadrilla");
}

#[test]
fn el_ascenso_informa_todos_los_bloqueos_a_la_vez_y_la_insolvencia_es_solo_una_advertencia() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (Asentamiento::fundar(&r, 0, &[(Recurso::Madera, 50_000)], 3), SitiosLibres, SinMundo);
    let x = exterior!(&r, s, w);
    let b = a.bloqueos_de_ascenso(&r, false);
    assert_eq!(b, vec![Bloqueo::FaltaPoblacion, Bloqueo::FaltanEdificios, Bloqueo::FaltaPueblo, Bloqueo::SinCesta, Bloqueo::RecursosInsuficientes], "la insolvencia ya no bloquea (2026-11-10)");
    // Sin pueblo de cantera no hay ingreso de piedra para el nivel 2: es la advertencia, con lo que llega y lo que pide.
    let aviso = a.insolvencia_de_ascenso(0, &r, &x);
    let piedra = aviso.iter().find(|f| f.recurso == Recurso::Piedra).expect("advierte de la piedra");
    assert!(piedra.llega == 0 && piedra.pide > 0, "{piedra:?}");
    // Sin cupo de Facción: con el cupo del nivel 2 ocupado.
    assert!(a.bloqueos_de_ascenso(&r, true).contains(&Bloqueo::SinCupoDeFaccion));
    // En el nivel máximo (el 5, sin techo provisional desde Economia_Construccion §11.2) no hay nivel siguiente del que advertir.
    a.nivel = 5;
    assert!(a.bloqueos_de_ascenso(&r, false).contains(&Bloqueo::NivelMaximo));
    assert!(a.insolvencia_de_ascenso(0, &r, &x).is_empty());
}

#[test]
fn una_plaza_que_no_cubre_el_mantenimiento_del_nivel_siguiente_sube_igual() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    // Cumple los requisitos del nivel 2: la población, los edificios (con su nivel) y dos pueblos activos (2026-11-11), minas de cobre, que no traen piedra.
    let req = &r.nivel.requisitos[&2];
    (a.poblacion.pesants, a.poblacion.artesanos) = (req.pesants.max(req.poblacion), req.artesanos);
    let mut id = 500;
    for (t, nivel) in req.edificios.iter().map(|&t| (t, req.nivel_interno_minimo.get(&t).copied().unwrap_or(1))).chain(req.con_nivel.iter().map(|(&t, &n)| (t, n))) {
        let mut e = Edificio::nuevo(id, t, Estado::Activo);
        e.nivel_interno = nivel;
        a.edificios.push(e);
        id += 1;
    }
    a.pueblos.push(pueblo_activo(&r, Tipo::MinaCobre, None));
    assert_eq!(a.bloqueos_de_ascenso(&r, false), vec![Bloqueo::FaltaPueblo], "con un pueblo no basta");
    a.pueblos.push(Pueblo { id: 8, sitio: Sitio::Nodo(2), ..pueblo_activo(&r, Tipo::MinaCobre, None) });
    assert_eq!(a.bloqueos_de_ascenso(&r, false), vec![], "nada bloquea la subida");
    let x = exterior!(&r, s, w);
    assert!(a.insolvencia_de_ascenso(0, &r, &x).iter().any(|f| f.recurso == Recurso::Piedra), "sin cantera no llega piedra");
    drop(x);
    let mut ev = vec![];
    assert_eq!(a.solicitar_ascenso(0, &r, false, &mut ev), Ok(()), "la advertencia no impide subir");
    assert_eq!(a.ascenso.map(|x| x.nivel_objetivo), Some(2));
}

/// Una plaza de nivel 4 que cumple los requisitos del 5 (4.000 pesants, 3.200 artesanos y el Palacio 3) y tiene 5.000 de cada recurso.
fn lista_para_el_nivel_5(r: &Reglas) -> Asentamiento {
    let mut a = rico(r);
    a.nivel = 4;
    a.medidor.nivel_actual = 4;
    (a.poblacion.pesants, a.poblacion.artesanos) = (4_000, 3_200);
    let mut palacio = Edificio::nuevo(500, Tipo::Palacio, Estado::Activo);
    palacio.nivel_interno = 3;
    a.edificios.push(palacio);
    a
}

#[test]
fn del_nivel_4_se_sube_al_5_pagando_tambien_mil_de_vino_cerveza_y_los_dos_aceites() {
    // Economia_Construccion §11.2 (autor, 2026-11-11): sin techo provisional, la obra del nivel 5 cuesta además 1.000 de cada bien.
    let r = Reglas::cargar();
    let bienes = [Recurso::Vino, Recurso::Cerveza, Recurso::Aceite, Recurso::AceiteSesamo];
    let mut a = lista_para_el_nivel_5(&r);
    assert_eq!(a.bloqueos_de_ascenso(&r, false), vec![]);
    let mut ev = vec![];
    assert_eq!(a.solicitar_ascenso(0, &r, false, &mut ev), Ok(()));
    assert_eq!(a.ascenso.map(|x| x.nivel_objetivo), Some(5));
    assert_eq!(bienes.map(|b| a.almacen.cantidad(b)), [4_000_000; 4], "cobra los 1.000 de cada bien");
}

#[test]
fn subir_pide_comer_entera_la_cesta_del_nivel_el_minuto_anterior() {
    // Economia_Construccion §11.2: 2 carne; 3 además pan y queso; 4 además vino y cerveza; 5 además los dos aceites. «Entera» es la cobertura sin castigo de orden.
    use Recurso::*;
    let r = Reglas::cargar();
    let a = lista_para_el_nivel_5(&r);
    let sin = |bien: Recurso, cobertura: i64| {
        let mut b = lista_para_el_nivel_5(&r);
        b.poblacion.cesta.iter_mut().filter(|c| c.0 == bien).for_each(|c| c.2 = cobertura);
        b.bloqueos_de_ascenso(&r, false)
    };
    assert_eq!(a.bloqueos_de_ascenso(&r, false), vec![], "con la cesta entera sube");
    for bien in [Vino, Cerveza, Aceite, AceiteSesamo] {
        assert_eq!(sin(bien, UNO - 1), vec![Bloqueo::SinCesta], "al 5 pide {bien:?} entero");
        assert_eq!(sin(bien, 0), vec![Bloqueo::SinCesta]);
    }
    // La carne, el pan y el queso también cuentan en el nivel 5; el castigo de orden y la subida piden lo mismo.
    for bien in [Carne, Pan, Queso] {
        assert_eq!(sin(bien, 500_000), vec![Bloqueo::SinCesta], "al 5 pide {bien:?} entero");
    }
    // Al 2 solo pide la carne.
    let mut b = rico(&r);
    b.poblacion.cesta = vec![(Carne, 1_000, UNO)];
    assert!(r.orden.cesta_entera(2, &b.poblacion) && !r.orden.cesta_entera(3, &b.poblacion));
    // Con una plaza que sí pide subir, el rechazo no cobra nada.
    let mut c = lista_para_el_nivel_5(&r);
    c.poblacion.cesta.clear();
    assert_eq!(c.solicitar_ascenso(0, &r, false, &mut vec![]), Err(vec![Bloqueo::SinCesta]));
    assert!(c.ascenso.is_none() && c.almacen.cantidad(Madera) == 5_000_000);
}

#[test]
fn sin_alguno_de_los_cuatro_bienes_no_se_sube_al_nivel_5() {
    let r = Reglas::cargar();
    for bien in [Recurso::Vino, Recurso::Cerveza, Recurso::Aceite, Recurso::AceiteSesamo] {
        let mut a = lista_para_el_nivel_5(&r);
        a.almacen.quitar(bien, 4_001_000);
        assert_eq!(a.bloqueos_de_ascenso(&r, false), vec![Bloqueo::RecursosInsuficientes], "con 999 de {bien:?}");
        assert_eq!(a.solicitar_ascenso(0, &r, false, &mut vec![]), Err(vec![Bloqueo::RecursosInsuficientes]));
        assert!(a.ascenso.is_none());
        assert_eq!((a.almacen.cantidad(Recurso::Madera), a.almacen.cantidad(bien)), (5_000_000, 999_000), "no cobra nada");
    }
}

#[test]
fn pausar_la_auto_construccion_y_las_recetas_es_idempotente() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[], 3);
    assert!(a.alternar_auto_construccion(true));
    assert!(!a.alternar_auto_construccion(true), "ya estaba pausada");
    assert!(a.alternar_receta(Recurso::LingoteCobre, true) && !a.alternar_receta(Recurso::LingoteCobre, true));
    assert!(a.alternar_receta(Recurso::LingoteCobre, false));
    a.calibrar_reserva(&r, Recurso::Madera, 5_000_000);
    assert_eq!(a.reserva_manual[Recurso::Madera.indice()], 999_000, "tope de la reserva manual");
}

#[test]
fn pausar_el_consumo_vale_para_los_bienes_de_consumo_el_trigo_incluido_y_guarda_su_orden() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[], 3);
    assert_eq!(a.pausar_consumo(&r, Recurso::Madera, true), Err(()), "la madera no es un bien de consumo");
    assert_eq!(a.pausar_consumo(&r, Recurso::Aceite, true), Ok(true));
    assert_eq!(a.pausar_consumo(&r, Recurso::Aceite, true), Ok(false), "ya estaba pausado");
    assert_eq!(a.pausar_consumo(&r, Recurso::Carne, true), Ok(true));
    let orden: Vec<Recurso> = r.poblacion.bienes.iter().map(|b| b.recurso).filter(|x| [Recurso::Aceite, Recurso::Carne].contains(x)).collect();
    assert_eq!(a.consumo_pausado, orden, "en el orden de BIENES_DE_CONSUMO");
    assert_eq!(a.pausar_consumo(&r, Recurso::Aceite, false), Ok(true));
    assert_eq!(a.consumo_pausado, vec![Recurso::Carne]);
    assert_eq!(a.pausar_consumo(&r, Recurso::Trigo, true), Ok(true), "el trigo se pausa como los demás");
}

#[test]
fn el_aceite_de_sesamo_se_pausa_como_los_demas_bienes_de_consumo() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[], 3);
    assert_eq!(a.pausar_consumo(&r, Recurso::AceiteSesamo, true), Ok(true));
    assert_eq!(a.consumo_pausado, vec![Recurso::AceiteSesamo]);
}

#[test]
fn la_politica_alimentaria_se_cambia_con_enfriamiento_de_24_horas_sin_salida_de_emergencia_y_la_conquista_lo_borra() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[], 3);
    let min = |m: i64| m * MS_POR_MINUTO;
    assert_eq!(r.poblacion.alimentaria.enfriamiento_minutos, 1440);
    assert_eq!(a.elegir_politica_alimentaria(&r, min(5), Normal), Ok(false), "ya es Normal: no cambia ni empieza plazo");
    assert_eq!(a.politica_alimentaria_cambiada_en, None);
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10), Austeridad), Ok(true), "el primer cambio de una plaza recién fundada es libre");
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10 + 1439), Normal), Err(min(10 + 1440)), "a los 1439 minutos, no; dice cuándo");
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10 + 1439), Bonanza), Err(min(10 + 1440)), "vale para las cuatro, y no hay vuelta anticipada a Normal");
    assert_eq!(a.politica_alimentaria, Austeridad);
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10 + 1440), Normal), Ok(true), "a los 1440, sí");
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10 + 1440 + 1439), Racionamiento), Err(min(10 + 2 * 1440)), "cada cambio abre un plazo nuevo");
    a.elegir_politica_alimentaria(&r, min(10 + 2 * 1440), Racionamiento).unwrap();
    a.restablecer_politica_alimentaria();
    assert_eq!((a.politica_alimentaria, a.politica_alimentaria_cambiada_en), (Normal, None));
    assert_eq!(a.elegir_politica_alimentaria(&r, min(10 + 2 * 1440 + 1), Bonanza), Ok(true), "la conquista borra el plazo");
}

#[test]
fn la_politica_alimentaria_de_la_plaza_fija_su_racion() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[(Recurso::Trigo, 100_000)], 3);
    let n = asentamiento::datos::por(60_000, r.poblacion.consumo_por_habitante);
    assert_eq!(a.comida_de_poblacion(&r), vec![(Recurso::Trigo, n)]);
    a.elegir_politica_alimentaria(&r, 0, Racionamiento).unwrap();
    let t = a.comida_de_poblacion(&r)[0].1;
    assert!(t >= asentamiento::datos::por(n, 650_000) && t <= asentamiento::datos::por(n, 650_000) + 1, "0,65 de la necesidad, hacia arriba: {t} de {n}");
}

#[test]
fn los_minerales_y_la_cantera_solo_van_por_pueblo() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    a.medidor.nivel_actual = 2;
    a.nivel = 2;
    let mut x = exterior!(&r, s, w);
    // Desde el 2026-11-01 tampoco la primera Cantera se construye en la plaza: el pueblo extractor se funda desde el nivel 1.
    for t in [Tipo::Cantera, Tipo::Mina, Tipo::MinaCobre, Tipo::MinaEstano, Tipo::MinaHierro] {
        assert_eq!(a.anadir_manual(0, &r, &mut x, t, &mut vec![]), Err(ErrorObra::SoloPorPueblo), "{t:?}");
    }
    // El Corral y la Leñera siguen dentro de la ciudad: no son de pueblo.
    assert!(!Tipo::Corral.es_de_pueblo() && !Tipo::Lenera.es_de_pueblo());
}

/// Un pueblo activo de ese tipo sobre el nodo 1, sin pasar por la obra.
fn pueblo_activo(r: &Reglas, tipo: Tipo, carro: Option<u64>) -> Pueblo {
    Pueblo { id: 7, tipo, sitio: Sitio::Nodo(1), nivel: 1, mejora: None, rebano: None, estado: EstadoPueblo::Activo, almacen: Almacen::nuevo(r.pueblos.capacidad_almacen), carro, lleno: false, nombre: String::new(), incidente: None }
}

#[test]
fn lo_que_llega_por_acarreo_cuenta_en_la_solvencia_del_ascenso_y_el_pueblo_paga_mantenimiento_y_pide_pesants() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let insolvente = |a: &Asentamiento, s: &mut SitiosLibres, w: &mut SinMundo| {
        let x = exterior!(&r, *s, *w);
        a.insolvencia_de_ascenso(0, &r, &x).into_iter().map(|f| f.recurso).collect::<Vec<_>>()
    };
    // Al subir al nivel 2 se paga también piedra: sin ingreso de piedra, la advertencia de solvencia la nombra.
    assert!(insolvente(&a, &mut s, &mut w).contains(&Recurso::Piedra));
    a.pueblos.push(pueblo_activo(&r, Tipo::Cantera, None));
    assert!(insolvente(&a, &mut s, &mut w).contains(&Recurso::Piedra), "un pueblo sin carro no entrega nada");
    a.pueblos[0].carro = Some(3);
    assert!(insolvente(&a, &mut s, &mut w).contains(&Recurso::Piedra), "con carro pero sin que llegue nada, tampoco: la producción nominal no cuenta");
    a.registrar_acarreo(0, Recurso::Piedra, 0); // el carro llegó a un almacén lleno: no ingresó nada
    assert!(insolvente(&a, &mut s, &mut w).contains(&Recurso::Piedra), "con el almacén lleno un pueblo no hace solvente a nadie");
    a.registrar_acarreo(0, Recurso::Piedra, 14_400_000); // 10 por minuto de media, lo que sacaba la Cantera
    assert!(!insolvente(&a, &mut s, &mut w).contains(&Recurso::Piedra), "lo que ingresó en las últimas 24 h cuenta como acarreo");
    // Paga mantenimiento como un edificio activo más y pide pesants.
    let sin = Asentamiento::fundar(&r, 0, &[], 3).coste_mantenimiento(&r, 0);
    assert!(a.coste_mantenimiento(&r, 0)[0].1 > sin[0].1);
    let mut veta = Veta;
    a.auto_pausada = true; // sin obras automáticas que gasten piedra
    let mut x = exterior!(&r, s, veta);
    let ev = a.avanzar_minuto(MS_POR_MINUTO, &mut x);
    assert!(!ev.iter().any(|e| matches!(e, Evento::PuebloLleno { .. })));
    assert_eq!(a.pueblos[0].almacen.cantidad(Recurso::Piedra), 10_000, "10 por minuto de la Cantera, con pesants de sobra");
    assert!(a.almacen.cantidad(Recurso::Piedra) <= 5_000_000, "lo extraído no entra en el almacén de la plaza (la mejora automática de la Granja sí gasta piedra)");
}

// ───────────────────── Economía por minuto con fines exactos (2026-10-22) ─────────────────────

#[test]
fn una_obra_manual_arranca_en_el_instante_de_la_orden_si_hay_cuadrilla_libre() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    let t = 7 * MS_POR_MINUTO + 1_234;
    let mut ev = vec![];
    let id = a.anadir_manual(t, &r, &mut x, Tipo::Vivienda, &mut ev).unwrap();
    let completa_en = t + r.catalogo.tipo(Tipo::Vivienda).tiempo_minutos * MS_POR_MINUTO;
    let e = a.edificio(id).unwrap();
    assert_eq!((e.estado, e.completa_en), (Estado::EnConstruccion, Some(completa_en)), "arranca en el instante exacto de la orden, no en el paso siguiente");
    assert_eq!(ev, vec![Evento::Encolada { id, tipo: Tipo::Vivienda }, Evento::ObraIniciada { id, tipo: Tipo::Vivienda, completa_en }], "en este orden");
    assert_eq!(a.edificios.cuadrillas_ocupadas(), 1);

    // Sin cuadrilla libre se queda en la cola, sin suceso de arranque.
    let (mut b, mut s2, mut w2) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut b, &r);
    let mut x2 = exterior!(&r, s2, w2);
    let mut ev = vec![];
    let id = b.anadir_manual(t, &r, &mut x2, Tipo::Vivienda, &mut ev).unwrap();
    assert_eq!((b.edificio(id).unwrap().estado, ev), (Estado::EnCola, vec![Evento::Encolada { id, tipo: Tipo::Vivienda }]));
}

#[test]
fn el_fin_de_una_obra_libera_la_cuadrilla_y_arranca_la_siguiente_en_ese_mismo_instante() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    let cuadrillas = r.construccion.necesidades.maximo_en_construccion_simultanea;
    let t0 = 3_000;
    let ids: Vec<u32> = (0..=cuadrillas).map(|_| a.anadir_manual(t0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap()).collect();
    let (en_obra, espera) = (&ids[..cuadrillas], ids[cuadrillas]);
    let fin = t0 + r.catalogo.tipo(Tipo::Vivienda).tiempo_minutos * MS_POR_MINUTO;
    assert!(en_obra.iter().all(|&i| a.edificio(i).unwrap().completa_en == Some(fin)));
    assert_eq!(a.edificio(espera).unwrap().estado, Estado::EnCola, "la cuadrilla está ocupada");

    assert!(a.cumplir_fines(fin - 1, &mut x).is_empty(), "un milisegundo antes no acaba nada");
    assert_eq!(a.edificio(espera).unwrap().estado, Estado::EnCola);
    let ev = a.cumplir_fines(fin, &mut x);
    assert_eq!(ev.iter().filter(|e| matches!(e, Evento::EdificioCompletado { .. })).count(), cuadrillas, "{ev:?}");
    assert!(en_obra.iter().all(|&i| a.edificio(i).unwrap().activo()));
    assert_eq!(a.tomar_completados(), cuadrillas as u32, "la zona crece uno por edificio, en ese instante");
    let nueva_fin = fin + r.catalogo.tipo(Tipo::Vivienda).tiempo_minutos * MS_POR_MINUTO;
    assert_eq!((a.edificio(espera).unwrap().estado, e_fin(&a, espera)), (Estado::EnConstruccion, nueva_fin), "la siguiente de la cola empieza en el mismo milisegundo");
    assert!(ev.contains(&Evento::ObraIniciada { id: espera, tipo: Tipo::Vivienda, completa_en: nueva_fin }));
    assert!(a.cumplir_fines(fin, &mut x).is_empty(), "idempotente: una cita repetida no encuentra nada");
}

fn e_fin(a: &Asentamiento, id: u32) -> i64 {
    a.edificio(id).unwrap().completa_en.unwrap()
}

#[test]
fn una_mejora_y_un_ascenso_acaban_en_su_instante_exacto_y_el_paso_de_minuto_ya_no_los_cierra() {
    let r = con_granja_mejorable();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    let t = 90_500;
    let mut ev = vec![];
    a.mejorar_ahora(t, &r, &mut x, granja, &mut ev).unwrap();
    let fin = t + 240 * MS_POR_MINUTO;
    assert_eq!(ev, vec![Evento::Encolada { id: granja, tipo: Tipo::Granja }, Evento::MejoraIniciada { id: granja, nivel: 2, completa_en: fin }]);
    // El ascenso a mano, con la obra puesta a un instante que no es de minuto.
    let fin_ascenso = fin - 777;
    a.ascenso = Some(Ascenso { nivel_objetivo: 2, iniciado_en: t, completa_en: fin_ascenso });

    assert!(a.cumplir_fines(fin_ascenso - 1, &mut x).is_empty());
    assert_eq!(a.cumplir_fines(fin_ascenso, &mut x), vec![Evento::NivelSubio { nivel: 2 }], "el nivel sube en su milisegundo");
    assert_eq!((a.nivel, a.ascenso), (2, None));
    assert!(a.cumplir_fines(fin - 1, &mut x).is_empty());
    assert_eq!(a.cumplir_fines(fin, &mut x), vec![Evento::MejoraCompletada { id: granja, nivel: 2 }]);
    assert_eq!(a.edificios.cuadrillas_ocupadas(), 0, "la cuadrilla queda libre");

    // El paso de minuto no cierra obras: lo que vence entre pasos tiene su cita.
    let mut b = rico(&r);
    let id = b.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    let fin_obra = e_fin(&b, id);
    b.avanzar_minuto(fin_obra + 5 * MS_POR_MINUTO, &mut x);
    assert_eq!(b.edificio(id).unwrap().estado, Estado::EnConstruccion, "avanzar_minuto no completa nada: lo hace cumplir_fines en su instante");
}

#[test]
fn una_politica_caduca_en_su_instante_exacto() {
    use asentamiento::politicas::{Activador, Cargo};
    let r = Reglas::cargar();
    let mut a = rico(&r);
    let id = &r.politicas.catalogo.iter().find(|p| p.cargo == Cargo::Gobernador.clave()).expect("hay políticas del Gobernador").id;
    let activador = Activador { cargo: Cargo::Gobernador, cargo_ocupado: true, nivel_faccion: 1, sala_consejo: false };
    let t = 12_345;
    let expira = a.politicas.activar(&r.politicas, id, &activador, t).unwrap();
    assert_eq!(expira, t + r.politicas.duracion_minutos * MS_POR_MINUTO);
    assert!(a.caducar_politicas(expira - 1).is_empty());
    assert_eq!(a.caducar_politicas(expira), vec![Evento::PoliticaExpirada { id: id.clone() }]);
    assert!(a.politicas.activas().is_empty());
}

#[test]
fn avanzar_hasta_cumple_los_fines_en_su_instante_y_deja_el_paso_en_el_minuto() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    a.auto_pausada = true;
    let t0 = 30_000;
    let id = a.anadir_manual(t0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    let fin = e_fin(&a, id);
    let minuto_del_fin = (fin / MS_POR_MINUTO + 1) * MS_POR_MINUTO;
    // Los pasos anteriores no la cierran; el que pasa por `fin` la cumple (en `fin`, no en el minuto) y luego da su paso.
    for m in 1..minuto_del_fin / MS_POR_MINUTO {
        assert!(!a.avanzar_hasta(m * MS_POR_MINUTO, &mut x).iter().any(|e| matches!(e, Evento::EdificioCompletado { .. })), "minuto {m}");
    }
    let ev = a.avanzar_hasta(minuto_del_fin, &mut x);
    assert!(ev.contains(&Evento::EdificioCompletado { id, tipo: Tipo::Vivienda, nivel: 1 }) && a.edificio(id).unwrap().activo());
    assert_eq!(a.ultimo_minuto, minuto_del_fin);
}

#[test]
fn una_plaza_degradada_solo_recupera_el_nivel_con_cupo_de_su_faccion() {
    // 2026-11-04 (decisión del autor): recuperarse no salta el cupo de nivel. Sin cupo, el operativo se queda donde está aunque la racha sana sobre; con cupo, sube en el minuto.
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    a.nivel = 2;
    a.medidor.nivel_actual = 1;
    a.medidor.racha = r.mantenimiento.minutos_sanos_para_recuperar_nivel + 10;
    let mut x = exterior!(&r, s, w);
    x.cupo_para_recuperar = false;
    let t = 2 * 24 * 60 * MS_POR_MINUTO;
    let ev = a.avanzar_minuto(t, &mut x);
    assert_eq!(a.medidor.nivel_actual, 1, "sin cupo no recupera");
    assert!(!ev.iter().any(|e| matches!(e, Evento::MantenimientoRecuperado { .. })));
    x.cupo_para_recuperar = true;
    let ev = a.avanzar_minuto(t + MS_POR_MINUTO, &mut x);
    assert_eq!(a.medidor.nivel_actual, 2, "con cupo recupera en el minuto: la racha siguió contando");
    assert!(ev.contains(&Evento::MantenimientoRecuperado { nivel: 2 }));
}

#[test]
fn la_via_rapida_acorta_la_subida_de_nivel_de_la_plaza_al_arrancar() {
    // Economia_Construccion §11 (autor, 2026-11-15): toda obra usa `factorTiempoConstruccion`, también la subida de nivel de la plaza.
    let r = Reglas::cargar();
    let base = r.nivel.ascenso[&5].obra_minutos;
    let mut sin = lista_para_el_nivel_5(&r);
    sin.solicitar_ascenso(0, &r, false, &mut vec![]).unwrap();
    assert_eq!(sin.ascenso.unwrap().completa_en, base * MS_POR_MINUTO, "sin política, la obra de catálogo");
    let mut a = lista_para_el_nivel_5(&r);
    let gobernador = asentamiento::Activador { cargo: asentamiento::Cargo::Gobernador, cargo_ocupado: true, nivel_faccion: 1, sala_consejo: false };
    a.politicas.activar(&r.politicas, "via_rapida", &gobernador, 0).unwrap();
    let factor = a.politicas.factor(&r.politicas, "factorTiempoConstruccion");
    a.solicitar_ascenso(0, &r, false, &mut vec![]).unwrap();
    let minutos = ((base as i128 * factor as i128 + UNO as i128 / 2) / UNO as i128).max(1) as i64;
    assert!(minutos < base);
    assert_eq!(a.ascenso.unwrap().completa_en, minutos * MS_POR_MINUTO);
}

/// La mejora de la Granja de `con_granja_mejorable` cuesta 60 de madera y 20 de piedra (milésimas ×1000).
const COSTE_MEJORA_GRANJA: [(Recurso, Mil); 2] = [(Recurso::Madera, 60_000), (Recurso::Piedra, 20_000)];

#[test]
fn una_mejora_manual_sin_cuadrilla_se_encola_pagada_y_quitarla_devuelve_el_coste() {
    let r = con_granja_mejorable();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    let antes = COSTE_MEJORA_GRANJA.map(|(rec, _)| a.almacen.cantidad(rec));
    let mut ev = vec![];
    a.mejorar_ahora(0, &r, &mut x, granja, &mut ev).unwrap();
    let g = a.edificio(granja).unwrap();
    assert_eq!((g.estado, g.mejora_en_cola, g.mejora, g.prioridad), (Estado::Activo, true, None, 900), "en cola, en la banda manual, sin cuadrilla");
    assert_eq!(ev, vec![Evento::Encolada { id: granja, tipo: Tipo::Granja }]);
    for (k, &(rec, n)) in COSTE_MEJORA_GRANJA.iter().enumerate() {
        assert_eq!(a.almacen.cantidad(rec), antes[k] - n, "paga al encolar");
    }
    assert_eq!(a.edificios.en_cola(), 1);
    assert_eq!(a.mejorar_ahora(0, &r, &mut x, granja, &mut vec![]), Err(ErrorObra::NoEsMejorable), "una sola mejora pendiente por edificio");
    a.quitar_de_cola(&r, granja).unwrap();
    let g = a.edificio(granja).unwrap();
    assert_eq!((g.estado, g.mejora_en_cola, g.nivel_interno), (Estado::Activo, false, 1), "el edificio sigue activo");
    for (k, &(rec, _)) in COSTE_MEJORA_GRANJA.iter().enumerate() {
        assert_eq!(a.almacen.cantidad(rec), antes[k], "se devuelve el coste");
    }
    assert_eq!(a.quitar_de_cola(&r, granja), Err(ErrorObra::NoEstaEnCola));
}

#[test]
fn la_mejora_en_cola_arranca_por_prioridad_cuando_queda_una_cuadrilla_y_se_mueve_como_un_edificio() {
    let r = con_granja_mejorable();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    a.mejorar_ahora(0, &r, &mut x, granja, &mut vec![]).unwrap();
    let vivienda = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    // A igual prioridad manda el sitio en la lista: la Granja (más antigua) va primero; ▼ la baja tras la vivienda.
    a.mover_en_cola(granja, false).unwrap();
    let orden = |a: &Asentamiento| {
        let mut c: Vec<&Edificio> = a.edificios.iter().filter(|e| e.en_cola()).collect();
        c.sort_by_key(|e| std::cmp::Reverse(e.prioridad));
        c.iter().map(|e| e.id).collect::<Vec<_>>()
    };
    assert_eq!(orden(&a), vec![vivienda, granja], "la mejora se mueve en la cola como un edificio");
    // Se libera una sola cuadrilla: la toma la vivienda, que va delante.
    let mut ev = vec![];
    a.cancelar_obra(MS_POR_MINUTO, &r, 900, &mut ev).unwrap();
    assert!(matches!(ev[..], [Evento::ObraCancelada { .. }, Evento::ObraIniciada { id, .. }] if id == vivienda), "{ev:?}");
    assert!(a.edificio(granja).unwrap().mejora_en_cola, "la mejora espera su turno");
    // Se libera otra: ahora arranca la mejora, que ya no está en cola y sí ocupa cuadrilla.
    let mut ev = vec![];
    a.cancelar_obra(2 * MS_POR_MINUTO, &r, 901, &mut ev).unwrap();
    assert!(matches!(ev[..], [Evento::ObraCancelada { .. }, Evento::MejoraIniciada { id, nivel: 2, .. }] if id == granja), "{ev:?}");
    let g = a.edificio(granja).unwrap();
    assert!(!g.mejora_en_cola && g.mejora.is_some() && g.ocupa_cuadrilla());
}

#[test]
fn la_mejora_automatica_se_encola_pagada_en_la_banda_baja_y_deja_un_hueco_de_cola() {
    let r = con_granja_mejorable();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let granja = a.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap().id;
    let mut x = exterior!(&r, s, w);
    let antes = a.almacen.cantidad(Recurso::Madera);
    a.avanzar_minuto(MS_POR_MINUTO, &mut x);
    let g = a.edificio(granja).unwrap();
    assert_eq!((g.mejora_en_cola, g.mejora, g.prioridad), (true, None, r.construccion.bandas.transformacion), "encolada sin arrancar: no hay cuadrilla");
    assert!(a.almacen.cantidad(Recurso::Madera) <= antes - 60_000, "pagada al encolar");
    // Con la cola a un hueco de llenarse, la automática no la ocupa.
    let mut b = rico(&r);
    ocupar_cuadrillas(&mut b, &r);
    for _ in 0..r.construccion.necesidades.maximo_en_cola - 1 {
        b.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    }
    b.avanzar_minuto(MS_POR_MINUTO, &mut x);
    let granja_b = b.edificios.iter().find(|e| e.tipo == Tipo::Granja).unwrap();
    assert!(!granja_b.mejora_en_cola, "el último hueco de la cola es de los edificios nuevos");
}

#[test]
fn el_tesoro_pide_plaza_2_es_unico_y_guarda_oro_con_una_parte_que_no_se_roba() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    let (base, minuto) = (a.almacen.capacidad(Recurso::Oro), MS_POR_MINUTO);
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Tesoro, &mut vec![]), Err(ErrorObra::NivelInsuficiente), "plaza 1");
    // Sin Tesoro todo el oro es robable.
    a.almacen.poner(Recurso::Oro, 5_000_000);
    assert_eq!((a.oro_protegido(&r), a.oro_robable(&r)), (0, 5_000_000));
    (a.nivel, a.medidor.nivel_actual) = (2, 2);
    let tesoro = a.anadir_manual(0, &r, &mut x, Tipo::Tesoro, &mut vec![]).expect("plaza 2");
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Tesoro, &mut vec![]), Err(ErrorObra::Unico));
    // En obra no guarda ni protege nada.
    assert_eq!((a.almacen.capacidad(Recurso::Oro), a.oro_protegido(&r)), (base, 0));
    // Nivel 1 (1 h): 20.000 de capacidad y 2.000 protegidas.
    a.cumplir_fines(60 * minuto, &mut x);
    assert_eq!((a.almacen.capacidad(Recurso::Oro), a.oro_protegido(&r), a.oro_robable(&r)), (base + 20_000_000, 2_000_000, 3_000_000));
    // Robable: lo guardado menos lo protegido, nunca negativo.
    a.almacen.poner(Recurso::Oro, 1_000_000);
    assert_eq!(a.oro_robable(&r), 0);
    // Nivel 2 (6 h, plaza 3) y nivel 3 (24 h, plaza 4): la mejora suma el delta. Las mejoras piden además bronce, hierro y oro.
    for (rec, n) in [(Recurso::Piedra, 10_000_000), (Recurso::LingoteBronce, 500_000), (Recurso::LingoteHierro, 200_000), (Recurso::Oro, 5_000_000)] {
        a.almacen.poner(rec, n);
    }
    for (plaza, nivel, desde, horas, capacidad, protegido) in [(3, 2, 60, 6, 60_000_000, 12_000_000), (4, 3, 420, 24, 150_000_000, 45_000_000)] {
        (a.nivel, a.medidor.nivel_actual) = (plaza, plaza);
        a.mejorar_ahora(desde * minuto, &r, &mut x, tesoro, &mut vec![]).unwrap();
        a.cumplir_fines((desde + horas * 60) * minuto, &mut x);
        assert_eq!(a.edificio(tesoro).unwrap().nivel_interno, nivel);
        assert_eq!((a.almacen.capacidad(Recurso::Oro), a.oro_protegido(&r)), (base + capacidad, protegido));
    }
    // Lo que hace una conquista al dañarlo: quita su capacidad (y, al no estar activo, ya no protege).
    a.aplicar_capacidad(&r, Tipo::Tesoro, 3, -1);
    assert_eq!(a.almacen.capacidad(Recurso::Oro), base);
}

#[test]
fn tra_01_perder_el_sitio_antes_de_pagar_no_da_de_alta_ni_cobra() {
    struct SinReserva(bool);
    impl Sitios for SinReserva {
        fn proponer(&mut self, _: Tipo, _: &Urbano, _: &mut u32, _: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
            Some(None)
        }
        fn tomar(&mut self, _: u32, _: Tipo, _: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
            self.0 = true;
            None
        }
    }

    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SinReserva(false), SinMundo);
    let saldo = |a: &Asentamiento| asentamiento::recurso::TODOS.iter().map(|&rec| a.almacen.cantidad(rec)).collect::<Vec<_>>();
    let antes = (saldo(&a), a.siguiente_edificio, a.edificios.len());
    let mut eventos = Vec::new();
    let mut x = exterior!(&r, s, w);
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut eventos), Err(ErrorObra::SinSitio));
    assert!(s.0);
    assert!(eventos.is_empty());
    assert_eq!((saldo(&a), a.siguiente_edificio, a.edificios.len()), antes);
}

#[test]
fn ase_03_quitar_una_vivienda_en_cola_devuelve_el_importe_cobrado_con_espacio() {
    let mut r = Reglas::cargar();
    let mut b = asentamiento::datos::bloque("EDIFICIO_CATALOGO");
    b["vivienda"]["costo"]["madera"] = serde_json::json!(10.5);
    r.catalogo = asentamiento::catalogo::Catalogo::de(&b);
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let antes = a.almacen.cantidad(Recurso::Madera);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    assert_eq!(antes - a.almacen.cantidad(Recurso::Madera), 11_000);
    a.quitar_de_cola(&r, id).unwrap();
    assert_eq!(a.almacen.cantidad(Recurso::Madera), antes);
}

#[test]
fn ase_03_la_devolucion_con_almacen_lleno_no_supera_el_tope_ni_se_repite() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    ocupar_cuadrillas(&mut a, &r);
    let mut x = exterior!(&r, s, w);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    a.almacen.agregar(Recurso::Madera, a.almacen.espacio(Recurso::Madera));
    let lleno = a.almacen.clone();
    a.quitar_de_cola(&r, id).unwrap();
    assert_eq!(a.almacen.cantidad(Recurso::Madera), lleno.cantidad(Recurso::Madera));
    let tras = a.almacen.clone();
    assert_eq!(a.quitar_de_cola(&r, id), Err(ErrorObra::NoExiste));
    assert_eq!(a.almacen, tras);
}

#[test]
fn ase_07_un_salto_de_tres_minutos_no_equivale_a_tres_pasos() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    a.auto_pausada = true;
    let mut b = a.clone();
    let mut x = exterior!(&r, s, w);
    for k in 1..=3 {
        a.avanzar_hasta(k * MS_POR_MINUTO, &mut x);
    }
    b.avanzar_hasta(3 * MS_POR_MINUTO, &mut x);
    assert_eq!(a.ultimo_minuto, b.ultimo_minuto);
    assert_ne!(a.almacen, b.almacen);
}

#[test]
fn ase_08_fin_de_obra_antes_del_minuto_coincide_con_el_paso_del_batch() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    a.auto_pausada = true;
    let mut x = exterior!(&r, s, w);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    a.edificios.iter_mut().find(|e| e.id == id).unwrap().completa_en = Some(MS_POR_MINUTO);
    let mut b = a.clone();
    let mut ev = a.cumplir_fines(MS_POR_MINUTO, &mut x);
    assert!(!ev.is_empty());
    ev.extend(a.avanzar_minuto(MS_POR_MINUTO, &mut x));
    ev.extend(a.caducar_politicas(MS_POR_MINUTO));
    assert_eq!(ev, b.avanzar_hasta(MS_POR_MINUTO, &mut x));
    assert_eq!(a, b);
}

#[test]
fn ase_12_el_compromiso_directo_presupone_un_trazo_ya_validado() {
    let r = Reglas::cargar();
    let mut a = rico(&r);
    assert!(a.comprobar_comprometer(&r, 0).is_err());
    let antes = a.almacen.clone();
    a.comprometer_recinto(0, 0, vec![], vec![], 0, &mut vec![]);
    assert_eq!(a.recintos.len(), 1);
    assert_eq!(a.almacen, antes);
}

#[test]
fn ase_13_una_plaza_destruida_no_completa_la_obra_ni_produce() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Vivienda, &mut vec![]).unwrap();
    let fin = a.edificio(id).unwrap().completa_en.unwrap();
    a.destruido = true;
    let antes = a.clone();
    assert!(a.cumplir_fines(fin, &mut x).is_empty());
    assert!(a.avanzar_minuto(fin, &mut x).is_empty());
    assert_eq!(a, antes);
}

#[test]
fn ase_04_sin_recursos_no_se_reserva_suelo_ni_se_genera_un_ancla() {
    struct SinConsulta;
    impl Sitios for SinConsulta {
        fn proponer(&mut self, _: Tipo, _: &Urbano, _: &mut u32, _: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
            panic!("se propuso una obra sin fondos")
        }
        fn tomar(&mut self, _: u32, _: Tipo, _: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
            panic!("se reservó una obra sin fondos")
        }
    }
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SinConsulta, SinMundo);
    a.almacen.poner(Recurso::Madera, 0);
    let antes = a.clone();
    let mut x = exterior!(&r, s, w);
    let mut ev = vec![];
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Barracon, &mut ev), Err(ErrorObra::RecursosInsuficientes));
    assert!(ev.is_empty());
    assert_eq!(a, antes);
}

#[test]
fn ase_09_perder_el_sitio_tras_proponer_conserva_solo_el_ancla_gratuita() {
    struct SinReserva;
    impl Sitios for SinReserva {
        fn proponer(&mut self, _: Tipo, _: &Urbano, ids: &mut u32, anclas: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
            anclas.push(Gratuito { id: *ids, tipo: Tipo::PlazaDeArmas, nivel_interno: 1 });
            *ids += 1;
            Some(None)
        }
        fn tomar(&mut self, _: u32, _: Tipo, _: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
            None
        }
    }
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (rico(&r), SinReserva, SinMundo);
    let antes = a.clone();
    let id = a.siguiente_edificio;
    let mut x = exterior!(&r, s, w);
    let mut ev = vec![];
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Barracon, &mut ev), Err(ErrorObra::SinSitio));
    assert_eq!(ev, [Evento::EdificioGratuito { id, tipo: Tipo::PlazaDeArmas, nivel: 1 }]);
    assert_eq!(a.siguiente_edificio, id + 1);
    assert_eq!(a.almacen, antes.almacen);
    assert_eq!(a.edificios.len(), antes.edificios.len() + 1);
    assert_eq!(a.edificio(id).unwrap().tipo, Tipo::PlazaDeArmas);
    assert!(a.edificio(id + 1).is_none());
}

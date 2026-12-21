//! La bodega y la prensa trabajan una sola receta (`TALLERES_DE_UNA_RECETA`, 2026-11-09): receta de partida, tope de edificios por plaza,
//! elección con tope de recetas distintas por nivel y recetas paradas cuando la plaza baja de nivel.

use asentamiento::asentamiento::{Asentamiento, Evento, Exterior, SitiosLibres};
use asentamiento::catalogo::Tipo;
use asentamiento::datos::{Reglas, UNO};
use asentamiento::edificio::{Edificio, Estado};
use asentamiento::obras::ErrorObra;
use asentamiento::produccion::Fuentes;
use asentamiento::recetas_unicas::{receta_activa, ErrorReceta};
use asentamiento::recurso::Recurso::{self, *};
use base::Mil;

struct SinMundo;
impl Fuentes for SinMundo {
    fn densidad_parcela(&self, _: u32) -> i64 {
        0
    }
    fn extraer(&mut self, _: u32, _: Mil) -> Mil {
        0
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

/// Una plaza rica del nivel dado (alcanzado y operativo) con las bodegas y prensas que se pidan, activas y con su receta (`None` = sin elegir).
fn plaza(r: &Reglas, nivel: u32, talleres: &[(u32, Tipo, Option<Recurso>)]) -> Asentamiento {
    let mut a = Asentamiento::fundar(r, 0, &[], 3);
    for &rec in asentamiento::recurso::TODOS.iter() {
        a.almacen.ampliar(rec, 10_000_000);
        a.almacen.poner(rec, 5_000_000);
    }
    a.nivel = nivel;
    a.medidor.nivel_actual = nivel;
    for &(id, tipo, receta) in talleres {
        a.edificios.push(Edificio { receta, ..Edificio::nuevo(id, tipo, Estado::Activo) });
    }
    a
}

fn bodegas(r: &Reglas, nivel: u32, recetas: &[Recurso]) -> Asentamiento {
    let talleres: Vec<_> = recetas.iter().enumerate().map(|(k, &i)| (100 + k as u32, Tipo::Bodega, Some(i))).collect();
    plaza(r, nivel, &talleres)
}

fn activo(a: &Asentamiento, r: &Reglas, id: u32) -> Option<Recurso> {
    receta_activa(&r.catalogo, a.edificio(id).unwrap())
}

#[test]
fn sin_elegir_la_bodega_y_la_prensa_trabajan_la_primera_receta_del_catalogo() {
    let r = Reglas::cargar();
    let a = plaza(&r, 5, &[(100, Tipo::Bodega, None), (101, Tipo::Prensa, None), (102, Tipo::Granja, None)]);
    assert_eq!([100, 101, 102].map(|id| activo(&a, &r, id)), [Some(Vino), Some(Aceite), None], "la granja no elige receta");
    let b = plaza(&r, 5, &[(100, Tipo::Bodega, Some(Cerveza)), (101, Tipo::Prensa, Some(AceiteSesamo))]);
    assert_eq!([100, 101].map(|id| activo(&b, &r, id)), [Some(Cerveza), Some(AceiteSesamo)]);
}

#[test]
fn la_armeria_la_fundicion_y_la_curtiduria_tambien_eligen_receta_sin_tope_de_recetas_ni_de_edificios() {
    let r = Reglas::cargar();
    let mut a = plaza(&r, 1, &[(100, Tipo::Armeria, None), (101, Tipo::Armeria, None), (102, Tipo::Fundicion, None), (103, Tipo::Curtiduria, None)]);
    assert_eq!([100, 102, 103].map(|id| activo(&a, &r, id)), [Some(ArmaMadera), Some(LingoteCobre), Some(Cuero)], "la primera del catálogo");
    assert_eq!(a.elegir_receta(&r, 100, ArmaCobre), Ok(()));
    assert_eq!(a.elegir_receta(&r, 101, ArmaMadera), Err(ErrorReceta::SinCambios), "la de partida cuenta como la actual");
    assert_eq!(a.elegir_receta(&r, 100, ArmaduraBasica), Err(ErrorReceta::Desconocida), "la armadura básica no sale en la armería 1");
    assert_eq!(a.elegir_receta(&r, 102, ArmaCobre), Err(ErrorReceta::Desconocida), "la fundición no hace armas");
    // Dos armerías con recetas distintas a la vez: el tope de recetas distintas es solo de la bodega y la prensa.
    assert_eq!(a.elegir_receta(&r, 101, ArmaCobre), Ok(()));
    assert!(a.recetas_paradas(&r).is_empty());
    a.edificios.iter_mut().find(|e| e.id == 100).unwrap().nivel_interno = 2;
    assert_eq!(a.elegir_receta(&r, 100, ArmaduraBasica), Ok(()), "en la armería 2, sí");
    assert!(a.recetas_paradas(&r).is_empty());
}

#[test]
fn una_armeria_nueva_nace_con_la_receta_que_la_plaza_ya_trabaja() {
    let r = Reglas::cargar();
    let (mut s, mut w) = (SitiosLibres, SinMundo);
    let mut a = plaza(&r, 2, &[]);
    let mut x = exterior!(&r, s, w);
    let primera = a.anadir_manual(0, &r, &mut x, Tipo::Armeria, &mut vec![]).unwrap();
    assert_eq!(a.edificio(primera).unwrap().receta, Some(ArmaMadera));
    a.elegir_receta(&r, primera, ArmaCobre).unwrap();
    let segunda = a.anadir_manual(0, &r, &mut x, Tipo::Armeria, &mut vec![]).unwrap();
    assert_eq!(a.edificio(segunda).unwrap().receta, Some(ArmaCobre));
}

#[test]
fn la_armeria_levantada_por_la_auto_construccion_nace_con_la_receta_que_la_plaza_ya_trabaja() {
    let r = Reglas::cargar();
    let (mut s, mut w) = (SitiosLibres, SinMundo);
    let mut talleres = vec![(100, Tipo::Armeria, Some(ArmaCobre))];
    talleres.extend((0..5).flat_map(|k| [(110 + k, Tipo::Curtiduria, None), (120 + k, Tipo::Fundicion, None)]));
    let mut a = plaza(&r, 3, &talleres);
    let mut x = exterior!(&r, s, w);
    let mut nueva = None;
    for t in 1..=60 {
        for e in a.avanzar_minuto(t, &mut x) {
            if let Evento::NecesidadDetectada { id, tipo: Tipo::Armeria, .. } = e {
                nueva = Some(id);
            }
        }
    }
    let id = nueva.expect("la auto-construcción levanta una segunda Armería");
    assert_eq!(a.edificio(id).unwrap().receta, Some(ArmaCobre));
}

#[test]
fn una_plaza_admite_tres_bodegas_y_tres_prensas_contando_todos_los_estados() {
    let r = Reglas::cargar();
    let (mut a, mut s, mut w) = (plaza(&r, 5, &[]), SitiosLibres, SinMundo);
    let mut x = exterior!(&r, s, w);
    for tipo in [Tipo::Bodega, Tipo::Prensa] {
        for _ in 0..3 {
            a.anadir_manual(0, &r, &mut x, tipo, &mut vec![]).unwrap();
        }
        assert_eq!(a.anadir_manual(0, &r, &mut x, tipo, &mut vec![]), Err(ErrorObra::TopePorPlaza), "{tipo:?}: la cuarta, no (las de la cola cuentan)");
    }
}

#[test]
fn el_edificio_nuevo_nace_con_la_receta_de_la_plaza_o_con_la_primera_del_catalogo() {
    let r = Reglas::cargar();
    let (mut s, mut w) = (SitiosLibres, SinMundo);
    let mut a = plaza(&r, 5, &[]);
    let mut x = exterior!(&r, s, w);
    let primera = a.anadir_manual(0, &r, &mut x, Tipo::Bodega, &mut vec![]).unwrap();
    assert_eq!(a.edificio(primera).unwrap().receta, Some(Vino), "sin ninguna, la primera del catálogo");
    a.elegir_receta(&r, primera, Cerveza).unwrap();
    let segunda = a.anadir_manual(0, &r, &mut x, Tipo::Bodega, &mut vec![]).unwrap();
    assert_eq!(a.edificio(segunda).unwrap().receta, Some(Cerveza), "la receta que la plaza trabaja");
    let prensa = a.anadir_manual(0, &r, &mut x, Tipo::Prensa, &mut vec![]).unwrap();
    assert_eq!(a.edificio(prensa).unwrap().receta, Some(Aceite), "cada tipo, con la suya");
    assert_eq!(a.anadir_manual(0, &r, &mut x, Tipo::Molino, &mut vec![]).map(|id| a.edificio(id).unwrap().receta), Ok(None), "un molino no elige");
}

#[test]
fn la_receta_de_partida_salta_las_paradas_y_toma_la_del_menor_id_que_trabaja() {
    let r = Reglas::cargar();
    // En el nivel 4 solo cabe una bebida: la cerveza (id 100, la primera en usarse) trabaja y el vino (101) está parado.
    let (mut s, mut w) = (SitiosLibres, SinMundo);
    let mut a = bodegas(&r, 4, &[Cerveza, Vino]);
    let mut x = exterior!(&r, s, w);
    let id = a.anadir_manual(0, &r, &mut x, Tipo::Bodega, &mut vec![]).unwrap();
    assert_eq!(a.edificio(id).unwrap().receta, Some(Cerveza));
}

#[test]
fn elegir_receta_rechaza_lo_que_no_es_de_una_bodega_o_una_prensa() {
    let r = Reglas::cargar();
    let mut a = plaza(&r, 5, &[(100, Tipo::Bodega, None), (101, Tipo::Prensa, None), (102, Tipo::Molino, None)]);
    assert_eq!(a.elegir_receta(&r, 999, Vino), Err(ErrorReceta::NoExiste));
    assert_eq!(a.elegir_receta(&r, 102, Trigo), Err(ErrorReceta::NoSeElige), "el molino no elige");
    assert_eq!(a.elegir_receta(&r, 100, Aceite), Err(ErrorReceta::Desconocida), "la bodega no produce aceite");
    assert_eq!(a.elegir_receta(&r, 101, Cerveza), Err(ErrorReceta::Desconocida));
    assert_eq!(a.elegir_receta(&r, 100, Vino), Err(ErrorReceta::SinCambios), "la receta de partida cuenta como la actual");
    assert_eq!(a.elegir_receta(&r, 100, Cerveza), Ok(()));
    assert_eq!(a.edificio(100).unwrap().receta, Some(Cerveza));
    assert_eq!(a.elegir_receta(&r, 100, Cerveza), Err(ErrorReceta::SinCambios));
}

#[test]
fn la_bodega_admite_una_bebida_distinta_en_los_niveles_3_y_4_y_dos_en_el_5() {
    let r = Reglas::cargar();
    for nivel in [3, 4] {
        let mut a = bodegas(&r, nivel, &[Vino, Vino]);
        assert_eq!(a.elegir_receta(&r, 101, Cerveza), Err(ErrorReceta::TopePorPlaza), "nivel {nivel}: vino y cerveza a la vez, no");
        assert_eq!(a.elegir_receta(&r, 101, Vino), Err(ErrorReceta::SinCambios));
        // Cambiar la única bodega de una receta a otra sí cabe: sigue habiendo una sola bebida.
        let mut sola = bodegas(&r, nivel, &[Vino]);
        assert_eq!(sola.elegir_receta(&r, 100, Cerveza), Ok(()));
        // Y todas a la vez, de una en una, no: la primera que se cambia ya reparte dos bebidas.
        assert_eq!(a.elegir_receta(&r, 100, Cerveza), Err(ErrorReceta::TopePorPlaza));
    }
    let mut a = bodegas(&r, 5, &[Vino, Vino, Vino]);
    assert_eq!(a.elegir_receta(&r, 101, Cerveza), Ok(()), "en el nivel 5, vino y cerveza");
    assert_eq!(a.elegir_receta(&r, 102, Cerveza), Ok(()));
    assert!(a.recetas_paradas(&r).is_empty());
}

#[test]
fn la_prensa_trabaja_siempre_una_sola_fuente_de_aceite() {
    let r = Reglas::cargar();
    for nivel in [4, 5] {
        let mut a = plaza(&r, nivel, &[(100, Tipo::Prensa, None), (101, Tipo::Prensa, None)]);
        assert_eq!(a.elegir_receta(&r, 101, AceiteSesamo), Err(ErrorReceta::TopePorPlaza), "nivel {nivel}: aceite de oliva y de sésamo a la vez, nunca");
        let mut sola = plaza(&r, nivel, &[(100, Tipo::Prensa, None)]);
        assert_eq!(sola.elegir_receta(&r, 100, AceiteSesamo), Ok(()));
    }
}

#[test]
fn el_tope_se_comprueba_con_los_edificios_de_cualquier_estado() {
    let r = Reglas::cargar();
    let mut a = bodegas(&r, 4, &[Vino]);
    a.edificios.push(Edificio { receta: Some(Cerveza), ..Edificio::nuevo(101, Tipo::Bodega, Estado::EnCola) });
    // La cerveza ya está en una bodega que espera en la cola (en el nivel 4 sobra una de las dos).
    assert_eq!(a.recetas_paradas(&r), vec![101]);
    assert_eq!(a.elegir_receta(&r, 100, Cerveza), Ok(()), "cambiar la única de vino a cerveza deja una sola bebida");
    assert!(a.recetas_paradas(&r).is_empty());
}

#[test]
fn al_bajar_de_nivel_paran_las_recetas_que_sobran_y_vuelven_al_recuperarlo() {
    let r = Reglas::cargar();
    // Vino en 100 y 102, cerveza en 101: por el menor id, el vino va primero. En el nivel 5 trabajan las dos.
    let mut a = bodegas(&r, 5, &[Vino, Cerveza, Vino]);
    assert!(a.recetas_paradas(&r).is_empty());
    a.medidor.nivel_actual = 4;
    assert_eq!(a.recetas_paradas(&r), vec![101], "queda el vino (el menor id, 100); la cerveza para");
    // El orden lo da el menor id de cada receta, no el recurso.
    let mut b = bodegas(&r, 5, &[Cerveza, Vino, Cerveza]);
    b.medidor.nivel_actual = 4;
    assert_eq!(b.recetas_paradas(&r), vec![101], "ahora trabaja la cerveza y para el vino");
    // Elegir otra receta resuelve la parada.
    assert_eq!(a.elegir_receta(&r, 101, Vino), Ok(()));
    assert!(a.recetas_paradas(&r).is_empty());
    // Recuperar el nivel las devuelve sin tocar nada guardado.
    let mut c = bodegas(&r, 5, &[Vino, Cerveza]);
    c.medidor.nivel_actual = 3;
    assert_eq!(c.recetas_paradas(&r), vec![101]);
    c.medidor.nivel_actual = 5;
    assert!(c.recetas_paradas(&r).is_empty());
}

#[test]
fn cada_tipo_cuenta_sus_propias_recetas_paradas() {
    let r = Reglas::cargar();
    // En el nivel 4 cada tipo deja una sola receta, la del menor id; la bodega y la prensa no se mezclan.
    let mut a = plaza(&r, 5, &[(10, Tipo::Bodega, Some(Cerveza)), (11, Tipo::Bodega, Some(Vino)), (12, Tipo::Prensa, Some(AceiteSesamo)), (13, Tipo::Prensa, Some(Aceite))]);
    a.medidor.nivel_actual = 4;
    assert_eq!(a.recetas_paradas(&r), vec![11, 13], "bodega: para el vino; prensa: para el aceite de oliva (el de sésamo tiene el menor id)");
}

#[test]
fn bajar_de_nivel_no_cambia_la_receta_elegida_ni_la_proyecta_distinta() {
    let r = Reglas::cargar();
    let mut a = bodegas(&r, 5, &[Vino, Cerveza]);
    a.medidor.nivel_actual = 4;
    assert_eq!(a.edificio(101).unwrap().receta, Some(Cerveza), "parada no es cambiada: nada se borra");
}

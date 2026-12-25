use super::*;
use crate::participacion::Origen;
use crate::nucleo::tablon::pruebas::{montar, Esc};
use crate::Comando;
use asentamiento::avanzadas::{Avanzada, Estado, Etapa};
use militar::catalogo::Tropa;

const HORA: Instante = DIA / 24;
const ATALAYA: u64 = 800;

fn guarnecida(tropa: Tropa) -> Option<(Esc, u64)> {
    let mut e = montar()?;
    let ana = e.ana;
    let eco = &mut e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().economia;
    eco.avanzadas.push(Avanzada { id: ATALAYA, posicion: base::Punto::new(0, 0), etapa: Etapa::Atalaya, estado: Estado::Operativa, obra: None, almacen: eco.almacen.clone(), incidente: None });
    assert_eq!(e.n.cupo_de_guarnicion_de_avanzada(ATALAYA), Some(14));
    let s = e.ok("admin", Comando::DarEscuadra { heroe: ana, tropa, cantidad: militar::Reglas::cargar().tropas.tropa(tropa).unidades });
    Some((e, s))
}

fn poner(e: &mut Esc, escuadra: u64, contenedor: Contenedor) {
    let (ana, t) = (e.ana, e.n.ahora());
    e.n.heroe_mut(ana).heroe.escuadra_mut(escuadra).unwrap().contenedor = contenedor;
    e.n.cerrar_version(t, false);
}

fn hasta(e: &mut Esc, t: Instante) {
    while e.n.ahora() < t {
        let plaza = e.plaza;
        e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.almacen.agregar(asentamiento::Recurso::Trigo, 1_000 * base::UNIDAD);
        e.n.avanzar_hasta((e.n.ahora() + HORA).min(t));
    }
}

fn puntos(e: &Esc) -> u64 {
    e.n.participacion_en(e.plaza).and_then(|x| x.get(&e.ana)).copied().unwrap_or(0)
}

#[test]
fn un_dia_entero_con_el_cupo_lleno_da_cinco_y_con_la_mitad_dos() {
    for (tropa, sale) in [(Tropa::MiliciaLanceros, 5), (Tropa::Lenadores, 2)] {
        let Some((mut e, s)) = guarnecida(tropa) else { return };
        poner(&mut e, s, Contenedor::Avanzada(ATALAYA));
        assert_eq!(puntos(&e), 0, "se paga al acabar el día");
        hasta(&mut e, DIA);
        assert_eq!(puntos(&e), sale, "{tropa:?}");
        hasta(&mut e, 2 * DIA);
        assert_eq!(puntos(&e), 2 * sale, "cada día, sin tocar nada");
        let foto = e.n.estado.serializar();
        assert_eq!(crate::Estado::deserializar(&foto, &e.n.estado.reglas, &e.n.estado.mundo_hash).unwrap().actividad, e.n.estado.actividad);
    }
}

#[test]
fn cuenta_la_media_del_dia_ni_llenarlo_a_ultima_hora_ni_entrar_y_salir_suman_de_mas() {
    let Some((mut e, s)) = guarnecida(Tropa::MiliciaLanceros) else { return };
    hasta(&mut e, DIA - HORA);
    poner(&mut e, s, Contenedor::Avanzada(ATALAYA));
    hasta(&mut e, DIA);
    assert_eq!(puntos(&e), 0);
    poner(&mut e, s, Contenedor::Campamento);
    for k in 0..48 {
        hasta(&mut e, DIA + k * HORA / 2);
        poner(&mut e, s, if k % 2 == 0 { Contenedor::Avanzada(ATALAYA) } else { Contenedor::Campamento });
    }
    hasta(&mut e, 2 * DIA);
    assert_eq!(puntos(&e), 2, "48 entradas y salidas valen lo que el rato que estuvo dentro: medio día");
    hasta(&mut e, 3 * DIA);
    assert_eq!(puntos(&e), 2, "fuera no suma");
}

#[test]
fn repartir_las_tropas_entre_sitios_no_pasa_de_cinco_y_un_cargado_del_mando_no_gana() {
    let Some((mut e, s)) = guarnecida(Tropa::MiliciaLanceros) else { return };
    let ana = e.ana;
    let otra = e.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: Tropa::MiliciaLanceros, cantidad: 25 });
    let plaza = e.plaza;
    poner(&mut e, s, Contenedor::Avanzada(ATALAYA));
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.edificios.push(asentamiento::edificio::Edificio::nuevo(9_000, asentamiento::Tipo::Barracon, asentamiento::edificio::Estado::Activo));
    assert!(e.n.cupo_de_guarnicion(plaza).unwrap() > 0);
    poner(&mut e, otra, Contenedor::Plaza(plaza));
    hasta(&mut e, DIA);
    assert_eq!(puntos(&e), 5, "avanzada llena y plaza a la vez: el tope es uno");
    let sin_soldados = |e: &mut Esc, x| e.n.heroe_mut(ana).heroe.escuadra_mut(x).unwrap().cantidad = 0;
    sin_soldados(&mut e, s);
    sin_soldados(&mut e, otra);
    e.n.cerrar_version(DIA, false);
    hasta(&mut e, 2 * DIA);
    assert_eq!(puntos(&e), 5, "una escuadra sin soldados no guarnece");
}

#[test]
fn las_batallas_sin_tu_heroe_dan_cinco_con_tope_de_diez_al_dia() {
    let Some(mut e) = montar() else { return };
    let (plaza, ana) = (e.plaza, e.ana);
    e.n.participacion_sin_heroe(1, plaza, &[ana], &[ana]);
    assert_eq!(puntos(&e), 0, "si estás en la batalla no es sin ti");
    for k in 1..=3 {
        e.n.participacion_sin_heroe(k, plaza, &[ana, ana, u64::MAX], &[]);
    }
    assert_eq!(puntos(&e), 10, "tres batallas en un día, dos escuadras cada una");
    e.n.participacion_sin_heroe(DIA, plaza, &[ana], &[]);
    assert_eq!(puntos(&e), 15, "mañana vuelve a contar");
}

#[test]
fn dejar_en_un_pueblo_o_en_el_almacen_material_que_nadie_pidio_no_da_nada() {
    let Some(mut e) = montar() else { return };
    let (plaza, ana, t) = (e.plaza, e.ana, e.n.ahora());
    e.n.entregar_a_encargos(t, ana, crate::memoria::Sitio::Plaza(plaza), asentamiento::Recurso::Madera, 500 * base::UNIDAD);
    assert_eq!(puntos(&e), 0);
}

#[test]
fn cada_semana_solo_su_faccion_oye_y_ve_a_las_tres_personas_que_mas_aportaron() {
    let Some(mut e) = montar() else { return };
    let plaza = e.plaza;
    let heroes: Vec<u64> = ["b", "c", "d", "f"].iter().map(|c| e.ok(c, Comando::CrearHeroe { cuenta: (*c).into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() })).collect();
    for (&h, n) in heroes.iter().zip([5, 20, 10, 15]) {
        e.n.sumar_participacion(Origen::Batalla, plaza, &[h], n);
    }
    let t = e.n.ahora();
    e.n.cerrar_version(t, true);
    let hechos = |e: &Esc, codigo: &str| e.n.registro.iter().flat_map(|c| &c.eventos).filter(|x| x.codigo == codigo).cloned().collect::<Vec<_>>();
    let tres = |e: &Esc| crate::proyeccion::interior::asentamiento(&e.n, plaza).unwrap().destacados_de_la_semana.into_iter().map(|d| (d.heroe_id, d.puntos)).collect::<Vec<_>>();
    e.n.avanzar_hasta(7 * DIA - 1);
    assert!(hechos(&e, "participacion.semana").is_empty() && tres(&e).is_empty());
    e.n.avanzar_hasta(7 * DIA);
    let semana = hechos(&e, "participacion.semana");
    assert_eq!(semana.len(), 1);
    assert_eq!((&semana[0].facciones[..], semana[0].publico, semana[0].asentamientos.len(), semana[0].heroes.len()), (&[1][..], false, 0, 0), "ni la crónica ni un forastero que esté dentro");
    assert!(hechos(&e, "cronica.entrada").iter().all(|x| !x.valores.contains(&("tipo", Dato::Texto("participacion.semana".into())))));
    let esperados = [(heroes[1], 20), (heroes[3], 15), (heroes[2], 10)].map(|(h, p)| (ids::heroe(h), p)).to_vec();
    assert_eq!(tres(&e), esperados);
    let foto = e.n.estado.serializar();
    assert_eq!(crate::Estado::deserializar(&foto, &e.n.estado.reglas, &e.n.estado.mundo_hash).unwrap().actividad, e.n.estado.actividad);
    e.n.sumar_participacion(Origen::Batalla, plaza, &[heroes[0]], 7);
    e.n.cerrar_version(7 * DIA, false);
    e.n.avanzar_hasta(14 * DIA);
    assert_eq!(tres(&e), [(ids::heroe(heroes[0]), 7)], "se reemplaza cada semana");
    e.n.avanzar_hasta(21 * DIA);
    assert!(tres(&e).is_empty(), "una semana sin aportes la vacía");
    e.n.sumar_participacion(Origen::Batalla, plaza, &[heroes[0]], 7);
    e.n.cerrar_version(21 * DIA, false);
    e.n.avanzar_hasta(28 * DIA);
    assert!(e.n.estado.actividad.destacados.contains_key(&plaza));
    e.n.arruinar(28 * DIA, plaza, crate::nucleo::construccion::MotivoRuina::Abandonada, None);
    assert!(e.n.estado.actividad.destacados.is_empty());
}

#[test]
fn una_escuadra_de_guarnicion_cuenta_segun_sus_soldados() {
    for (soldados, sale) in [(1, 0), (13, 2)] {
        let Some((mut e, s)) = guarnecida(Tropa::MiliciaLanceros) else { return };
        let ana = e.ana;
        e.n.heroe_mut(ana).heroe.escuadra_mut(s).unwrap().cantidad = soldados;
        poner(&mut e, s, Contenedor::Avanzada(ATALAYA));
        hasta(&mut e, DIA);
        assert_eq!(puntos(&e), sale, "{soldados} soldados de 25");
    }
}

#[test]
fn la_semana_del_heroe_dice_lo_que_ha_sumado_por_origen_y_solo_a_el() {
    let Some((mut e, s)) = guarnecida(Tropa::MiliciaLanceros) else { return };
    let (plaza, ana) = (e.plaza, e.ana);
    poner(&mut e, s, Contenedor::Avanzada(ATALAYA));
    let t = e.n.ahora();
    e.aceptado(crate::estado_encargos::ObjetivoEncargo::Material { recurso: asentamiento::Recurso::Madera, sitio: crate::memoria::Sitio::Plaza(plaza) });
    e.n.entregar_a_encargos(t, ana, crate::memoria::Sitio::Plaza(plaza), asentamiento::Recurso::Madera, base::UNIDAD);
    e.n.participacion_de_batalla(&[plaza], &[ana], &[ana]);
    e.n.participacion_sin_heroe(t, plaza, &[ana], &[]);
    e.n.cerrar_version(t, false);
    let semana = |e: &Esc| crate::proyeccion::propios::heroe(&e.n, e.n.heroe(ana).unwrap()).semana.expect("su semana");
    let hoy = semana(&e);
    assert_eq!((hoy.encargos, hoy.batallas, hoy.guarnicion, hoy.sin_heroe, hoy.sin_heroe_hoy, hoy.guarnicion_al_dia), (10, 10, 0, 5, 5, 5_000));
    let v = e.n.version();
    hasta(&mut e, DIA);
    let manana = semana(&e);
    assert!(manana.guarnicion > 0 && manana.sin_heroe_hoy == 0, "{manana:?}");
    assert_eq!(manana.encargos + manana.batallas + manana.guarnicion + manana.sin_heroe, puntos(&e), "los cuatro suman lo ganado");
    assert!(e.n.cambios_desde(v).expect("registro").any(|c| c.en == DIA && c.tocados.de(Clase::Heroe).contains(&ana)), "a medianoche se le manda");
    assert_eq!(crate::proyeccion::audiencia::de(&e.n.estado, Clase::Heroe, ana), [crate::proyeccion::ambito::Ambito::Heroe(ana)]);
    let foto = e.n.estado.serializar();
    assert_eq!(crate::Estado::deserializar(&foto, &e.n.estado.reglas, &e.n.estado.mundo_hash).unwrap().actividad, e.n.estado.actividad);
    poner(&mut e, s, Contenedor::Campamento);
    hasta(&mut e, 7 * DIA);
    let nueva = semana(&e);
    assert_eq!((nueva.encargos, nueva.batallas, nueva.guarnicion, nueva.sin_heroe, nueva.guarnicion_al_dia), (0, 0, 0, 0, 0));
}

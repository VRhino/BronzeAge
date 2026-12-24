use super::*;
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
fn cada_semana_la_cronica_destaca_a_las_tres_personas_que_mas_aportaron() {
    let Some(mut e) = montar() else { return };
    let plaza = e.plaza;
    let heroes: Vec<u64> = ["b", "c", "d", "f"].iter().map(|c| e.ok(c, Comando::CrearHeroe { cuenta: (*c).into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() })).collect();
    for (&h, n) in heroes.iter().zip([5, 20, 10, 15]) {
        e.n.sumar_participacion(plaza, &[h], n);
    }
    let t = e.n.ahora();
    e.n.cerrar_version(t, true);
    let cantadas = |e: &Esc| e.n.registro.iter().flat_map(|c| &c.eventos).filter(|x| x.codigo == "cronica.entrada" && x.valores.contains(&("tipo", Dato::Texto("participacion.semana".into())))).cloned().collect::<Vec<_>>();
    e.n.avanzar_hasta(7 * DIA - 1);
    assert!(cantadas(&e).is_empty());
    e.n.avanzar_hasta(7 * DIA);
    let cronica = cantadas(&e);
    assert_eq!(cronica.len(), 1);
    let tres = [heroes[1], heroes[3], heroes[2]].map(|h| Dato::Texto(ids::heroe(h))).to_vec();
    assert!(cronica[0].valores.contains(&("heroeIds", Dato::Lista(tres))), "{:?}", cronica[0]);
    e.n.avanzar_hasta(14 * DIA);
    assert_eq!(cantadas(&e).len(), 1, "una semana sin aportes no canta nada");
}

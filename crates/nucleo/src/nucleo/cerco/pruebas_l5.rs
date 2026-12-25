use super::pruebas::{montar, mundo, retocado, Esc, ATACANTE, DEFENSOR, M};
use super::*;
use crate::comando::rechazos;
use crate::estado_cercos::Cita;
use crate::{FinDeAsalto, Respuesta, Resultado};
use asentamiento::catalogo::Tipo;
use asentamiento::edificio::Edificio;
use asentamiento::recintos::Recinto;
use asentamiento::Recurso;
use base::Punto;
use combate::cerco::primera_hora;
use base::MS_POR_MINUTO;
use comercio::datos::PUNTO;
use politica::relaciones::TipoRelacion;
use trazado::{Celda, CeldaMuro, ClaseCelda};

const DIA: i64 = 24 * 60 * MS_POR_MINUTO;

fn en_guerra(e: &mut Esc, a: u32, b: u32) {
    let t = e.n.ahora();
    e.n.declarar_guerra(t, a, b);
    e.n.cerrar_version(t, false);
}

fn heroe_de(e: &Esc, cuenta: &str) -> u64 {
    e.n.heroes().find(|h| h.cuenta == cuenta).expect("héroe de la cuenta").heroe.id
}

fn con_almacen(e: &mut Esc, plaza: u64, recurso: Recurso, n: i64) {
    let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.almacen;
    let hay = a.cantidad(recurso);
    a.quitar(recurso, hay);
    a.agregar(recurso, n);
}

fn hay(e: &Esc, recurso: Recurso) -> i64 {
    e.n.estado().asentamientos[&e.plaza].economia.almacen.cantidad(recurso)
}

fn ganado(e: &mut Esc, ajustar: impl FnOnce(&mut Cerco)) -> (u64, u64) {
    en_guerra(e, ATACANTE, DEFENSOR);
    let id = e.con_cerco(|c| {
        c.cita = Some(Cita { en: c.desde, fase: 0, fases: 1, peso: 100 });
        ajustar(c);
    });
    let lider = e.lider;
    e.ok("leo", Comando::EntrarEnCerco { cerco: id, heroe: lider });
    let columna = e.n.heroe(lider).unwrap().columna.unwrap();
    let t = e.n.ahora();
    e.n.abrir_eleccion(t, id, vec![columna], vec![]);
    e.n.cerrar_version(t, false);
    (id, columna)
}

fn elegir_el_final(e: &mut Esc, cuenta: &str, cerco: u64, fin: FinDeAsalto, tributo: Option<(Recurso, i64)>) -> Respuesta {
    let heroe = heroe_de(e, cuenta);
    e.pedir(cuenta, Comando::ElegirFinDeCerco { heroe, cerco, fin, tributo })
}

fn que_daria(e: &Esc, cerco: u64) -> finales::OpcionesDeFin {
    e.n.opciones_de_fin(e.n.cerco(cerco).unwrap()).expect("hay elección")
}

fn rechazada(r: &Respuesta, codigo: &str) {
    assert!(matches!(&r.resultado, Resultado::Rechazada { codigo: c, .. } if *c == codigo), "{r:?}");
}

fn de_nivel(e: &mut Esc, nivel: u32) {
    let (t, plaza) = (e.n.ahora(), e.plaza);
    let a = e.n.estado.asentamientos.get_mut(&plaza).unwrap();
    let (alcanzado, operativo) = (a.nivel(), a.nivel_actual());
    (a.economia.nivel, a.economia.medidor.nivel_actual) = (nivel, nivel);
    e.n.contar_alcanzado(Some(alcanzado), Some(nivel));
    e.n.contar_nivel(t, DEFENSOR, Some(operativo), Some(nivel));
    e.n.cerrar_version(t, false);
}

fn edificar(e: &mut Esc, tipos: &[Tipo]) {
    let plaza = e.plaza;
    let datos = e.n.estado().reglas.economia.datos.clone();
    let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    for &tipo in tipos {
        a.edificios.push(Edificio::nuevo(a.siguiente_edificio, tipo, asentamiento::edificio::Estado::Activo));
        a.siguiente_edificio += 1;
        a.aplicar_capacidad(&datos, tipo, 1, 1);
    }
}

fn segunda_ciudad(m: &M, e: &mut Esc) -> (u64, u64) {
    e.ok("admin", Comando::FijarNivelFaccion { faccion: DEFENSOR, nivel: 2 });
    let (casa, rey) = e.fundar(m, "eva", DEFENSOR);
    (rey, casa)
}

fn cercar_desde(e: &mut Esc, rey: u64, casa: u64) -> u64 {
    let plaza = e.plaza;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, Some(rey));
    let posicion = e.n.estado().asentamientos[&plaza].posicion;
    let columna = e.n.crear_ejercito(e.n.ahora(), "eva", DEFENSOR, Punto::new(posicion.x + 3_000, posicion.y), 500, 100_000).unwrap();
    let lider = e.n.ejercito(columna).unwrap().columna.lider;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, Some(lider));
    let carga = &mut e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.carga;
    carga.insert(Recurso::Madera, 5_000_000);
    carga.insert(Recurso::Oro, 2_000_000);
    e.ok("eva", Comando::PlantarCerco { heroe: lider, asentamiento: plaza, declara_guerra: true }).creadas[0]
}

fn vecina(m: &M, e: &mut Esc) {
    e.fundar(m, "cid", 3);
}

#[test]
fn quedarsela_conquista_y_pasa_el_almacen_del_campamento() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    con_almacen(&mut e, plaza, Recurso::Madera, 0);
    let (id, _) = ganado(&mut e, |c| {
        c.almacen.insert(Recurso::Madera, 30_000);
    });
    let dueno = crate::misiones::Dueno::Faccion(ATACANTE);
    let catalogo = e.n.estado.misiones.catalogo.clone();
    let previas = catalogo.de(dueno.clase()).filter(|(_, m)| m.condiciones.iter().all(|(c, _)| c != "conquistas")).map(|(i, _)| i);
    e.n.estado.misiones.duenos.entry(dueno).or_default().cumplidas.extend(previas);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, ATACANTE);
    assert!(e.n.cerco(id).is_none());
    assert_eq!(hay(&e, Recurso::Madera), 30_000);
    assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(5));
    assert_eq!(e.hechos("asentamiento.conquistada").len(), 1);
    let (conquistadora, _) = catalogo.de(dueno.clase()).find(|(_, m)| m.condiciones.iter().any(|(c, _)| c == "conquistas")).unwrap();
    assert!(e.n.misiones_de(dueno).unwrap().cumplidas.contains(&conquistadora), "la conquista cuenta");
}

#[test]
fn la_conquista_conserva_las_decisiones_de_la_ciudad() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    let decisiones: std::collections::BTreeMap<u32, String> = [(2, "una".into()), (3, "otra".into())].into();
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.decisiones = decisiones.clone();
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    let a = &e.n.estado().asentamientos[&plaza];
    assert_eq!((a.faccion, &a.economia.decisiones), (ATACANTE, &decisiones));
}

#[test]
fn al_caer_la_ciudad_quien_estaba_dentro_desconectado_no_sale_al_mapa_hasta_que_vuelve() {
    let m = con_mundo!();
    let mut e = montar(m);
    let bea = heroe_de(&e, "bea");
    let ubicacion = |e: &Esc| e.n.heroe(bea).unwrap().heroe.presencia.ubicacion;
    assert!(matches!(ubicacion(&e), Ubicacion::Asentamiento(_)));
    e.ok("bea", Comando::CerrarSesion { heroe: bea });
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    assert!(matches!(ubicacion(&e), Ubicacion::Desconectado(_)));
    e.ok("bea", Comando::Conectarse { heroe: bea });
    assert!(matches!(ubicacion(&e), Ubicacion::Columna(_)));
}

#[test]
fn sin_respuesta_en_diez_minutos_se_queda_la_ciudad() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (id, _) = ganado(&mut e, |_| {});
    let hasta = e.n.cerco(id).unwrap().eleccion.as_ref().unwrap().hasta;
    assert_eq!(hasta - e.n.ahora(), 10 * MS_POR_MINUTO);
    e.n.avanzar_hasta(hasta - MS_POR_MINUTO);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, DEFENSOR);
    e.n.avanzar_hasta(hasta + 2 * MS_POR_MINUTO);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, ATACANTE);
    assert!(e.n.cerco(id).is_none());
}

#[test]
fn elige_el_rey_y_el_lider_solo_si_el_rey_no_esta() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (id, _) = ganado(&mut e, |_| {});
    rechazada(&elegir_el_final(&mut e, "leo", id, FinDeAsalto::Quedarsela, None), rechazos::CERCO_NO_ELIGES_TU);
    let rey = heroe_de(&e, "ana");
    e.n.heroe_mut(rey).heroe.presencia.fuera_desde = Some(0);
    let r = elegir_el_final(&mut e, "leo", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
}

#[test]
fn mientras_se_elige_la_ciudad_y_el_campamento_no_se_tocan() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (id, columna) = ganado(&mut e, |_| {});
    let b = e.n.bloqueos();
    assert!(b.asentamientos.contains(&u32::try_from(plaza).unwrap()) && b.cercos.contains(&id));
    let r = e.pedir("leo", Comando::DepositarEnCerco { ejercito: columna, cerco: id, recurso: Recurso::Madera, cantidad: 1_000 });
    rechazada(&r, rechazos::BATALLA_BLOQUEADO);
}

#[test]
fn arrasar_deja_cada_nivel_en_el_que_dice_la_tabla_y_la_ciudad_sigue_con_su_duenyo() {
    let m = con_mundo!();
    for (nivel, queda) in [(5, 3), (4, 2), (3, 2), (2, 1)] {
        let mut e = montar(m);
        let plaza = e.plaza;
        de_nivel(&mut e, nivel);
        con_almacen(&mut e, plaza, Recurso::Madera, 90_000);
        let (id, columna) = ganado(&mut e, |c| {
            c.almacen.insert(Recurso::Trigo, 7_000);
        });
        assert_eq!(que_daria(&e, id).nivel_al_arrasar, queda);
        let antes = e.n.ejercito(columna).unwrap().columna.carga.get(&Recurso::Trigo).copied().unwrap_or(0);
        let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
        assert!(r.aceptada(), "{r:?}");
        let a = &e.n.estado().asentamientos[&plaza];
        assert_eq!((a.nivel(), a.faccion), (queda, DEFENSOR), "de {nivel}");
        assert!(a.nivel_actual() <= queda);
        assert_eq!(a.economia.medidor.valor, e.n.estado().reglas.economia.datos.mantenimiento.medidor_inicial);
        assert_eq!(a.economia.sin_cobro_hasta, e.n.ahora() + DIA);
        assert_eq!(hay(&e, Recurso::Madera), 90_000, "solo se toca el oro");
        let carga = e.n.ejercito(e.n.heroe(e.lider).unwrap().columna.unwrap()).unwrap().columna.carga.get(&Recurso::Trigo).copied().unwrap_or(0);
        assert_eq!(carga - antes, 7_000, "el almacén del campamento vuelve a los carros");
        assert_eq!(e.hechos("cerco.arrasada")[0].dato("nivel"), Some(i64::from(queda)));
        assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(8));
        assert_eq!(e.n.estado().cercos.plazas[&plaza].arrasada_hasta, Some(e.n.ahora() + 7 * DIA));
    }
}

#[test]
fn arrasar_de_3_a_2_devuelve_a_la_cola_la_obra_que_pide_el_3_y_deja_la_del_2() {
    use asentamiento::edificio::Estado;
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    let (id, _) = ganado(&mut e, |_| {});
    let fin = e.n.ahora() + 5 * DIA;
    let edificios = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.edificios;
    for (i, tipo) in [(900, Tipo::SalaConsejo), (901, Tipo::Carpinteria)] {
        edificios.push(Edificio { completa_en: Some(fin), ..Edificio::nuevo(i, tipo, Estado::EnConstruccion) });
    }
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    let t = e.n.ahora() + DIA / 24;
    e.n.avanzar_hasta(t);
    let a = &e.n.estado().asentamientos[&plaza].economia;
    let de = |i| a.edificios.iter().find(|x| x.id == i).map(|x| (x.estado, x.completa_en)).unwrap();
    assert_eq!((de(900), de(901)), ((Estado::EnCola, None), (Estado::EnConstruccion, Some(fin))));
}

#[test]
fn arrasar_la_de_nivel_1_la_deja_en_ruinas_reubica_a_sus_residentes_y_derrota_a_su_faccion() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let bea = heroe_de(&e, "bea");
    let (id, _) = ganado(&mut e, |_| {});
    let otro = e.con_cerco(|c| c.atacante = 3);
    assert_eq!(que_daria(&e, id).nivel_al_arrasar, 0);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    assert!(!e.n.estado().asentamientos.contains_key(&plaza));
    assert!(e.n.cerco(id).is_none() && e.n.cerco(otro).is_none() && !e.n.estado().cercos.plazas.contains_key(&plaza));
    let motivos: Vec<_> = e.hechos("cerco.acabado").iter().map(|h| h.dato("motivo")).collect();
    assert_eq!(motivos, vec![Some(8), Some(1)], "los demás cercos se levantan sin castigo");
    assert!(matches!(e.n.heroe(bea).unwrap().heroe.residencia, Some(militar::heroe::Residencia::Campamento(_))));
    assert_eq!(e.hechos("faccion.derrotada")[0].dato("por"), Some(i64::from(ATACANTE)));
    assert_eq!(e.hechos("asentamiento.ruinas")[0].dato("por"), Some(i64::from(ATACANTE)));
}

#[test]
fn arrasar_roba_el_oro_antes_de_dañar_y_deja_en_pie_lo_que_sostiene_la_ciudad() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let casa = e.n.plazas_de(ATACANTE).next().unwrap().id;
    let lider = e.lider;
    e.n.heroe_mut(lider).heroe.residencia = Some(militar::heroe::Residencia::Asentamiento(u32::try_from(casa).unwrap()));
    de_nivel(&mut e, 3);
    let nuevos = [Tipo::Tesoro, Tipo::Palacio, Tipo::Lenera, Tipo::Almacen, Tipo::Granero, Tipo::Cantera];
    edificar(&mut e, &nuevos);
    con_almacen(&mut e, plaza, Recurso::Oro, 3_000_000);
    con_almacen(&mut e, casa, Recurso::Oro, 0);
    let t = e.n.ahora();
    let eco = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    eco.ascenso = Some(asentamiento::asentamiento::Ascenso { nivel_objetivo: 4, iniciado_en: t, completa_en: t + DIA });
    e.n.estado.cercos.plazas.entry(plaza).or_default().brechas.push(crate::estado_cercos::Brecha { id: 1, recinto: 1, desde: 0, celdas: 4, abierta_en: t, cierra_en: Some(t + DIA) });
    let robable = e.n.estado().asentamientos[&plaza].economia.oro_robable(&e.n.estado().reglas.economia.datos);
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().asentamientos[&casa].economia.almacen.cantidad(Recurso::Oro), robable * 3 / 10, "el Tesoro aún protegía");
    let a = &e.n.estado().asentamientos[&plaza].economia;
    assert_eq!(a.ascenso, None);
    for x in &a.edificios {
        let se_salva = matches!(x.tipo, Tipo::CentroUrbano | Tipo::Vivienda | Tipo::Granja | Tipo::Lenera | Tipo::Almacen | Tipo::Granero);
        assert_eq!((x.danado, x.arrasado), (!se_salva, !se_salva), "{:?}", x.tipo);
    }
    assert!(e.n.estado().cercos.plazas[&plaza].brechas.is_empty());
}

#[test]
fn la_proyeccion_marca_arrasado_lo_arrasado_y_no_lo_danado_por_conquista() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    let id_cuartel = cuartel(&mut e);
    let recinto = |id| Recinto { id, nivel: 1, celdas: (0..4).map(|k| CeldaMuro { celda: Celda::new(k, 0), clase: ClaseCelda::Muro }).collect(), red_de_puertas: vec![], tras_pieza: 0, avance: 3, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: Some(0), arrasado: false };
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.recintos = vec![recinto(1)];
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    let ver = |e: &Esc| {
        let p = crate::proyeccion::vista::plaza_desde_dentro(&e.n, plaza);
        let cuartel = p.edificios.iter().find(|x| x.tipo == "barracon").expect("el cuartel");
        ((cuartel.danado, cuartel.arrasado), p.recintos.iter().map(|x| x.arrasado).collect::<Vec<_>>())
    };
    assert_eq!(ver(&e), ((true, true), vec![true]));
    let eco = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    eco.edificios.iter_mut().find(|x| x.id == id_cuartel).unwrap().arrasado = false;
    eco.recintos = vec![recinto(2)];
    assert_eq!(ver(&e), ((true, false), vec![false]));
}

#[test]
fn una_ciudad_tomada_que_se_arrasa_sigue_tomada() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 4);
    let t = e.n.ahora();
    e.n.quedar_tomada(t, plaza);
    e.n.cerrar_version(t, false);
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    let a = &e.n.estado().asentamientos[&plaza].economia;
    assert_eq!((a.nivel, a.tomada.map(|x| x.nivel_reservado)), (2, Some(2)));
}

#[test]
fn una_ciudad_arrasada_sin_ordenes_no_cae_en_ruinas_en_30_dias() {
    let m = con_mundo!();
    for nivel in 2..=5 {
        let mut e = montar(m);
        let plaza = e.plaza;
        e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Lenera });
        e.n.avanzar_hasta(e.n.ahora() + DIA);
        de_nivel(&mut e, nivel);
        edificar(&mut e, &[Tipo::Palacio, Tipo::Tesoro, Tipo::SalaConsejo, Tipo::Cantera, Tipo::Barracon, Tipo::Mercado, Tipo::Almacen, Tipo::Granero]);
        let (id, _) = ganado(&mut e, |_| {});
        con_almacen(&mut e, plaza, Recurso::Madera, 0);
        con_almacen(&mut e, plaza, Recurso::Piedra, 0);
        con_almacen(&mut e, plaza, Recurso::Oro, 0);
        let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
        assert!(r.aceptada(), "{r:?}");
        std::sync::Arc::make_mut(&mut e.n.estado.reglas.economia.datos).orden.levantamiento.aviso = 1_000 * DIA;
        e.n.avanzar_hasta(e.n.ahora() + 30 * DIA);
        assert!(e.n.estado().asentamientos.contains_key(&plaza), "arrasada de nivel {nivel}");
        assert!(e.hechos("asentamiento.ruinas").is_empty(), "arrasada de nivel {nivel}");
    }
}

#[test]
fn quien_la_perdio_la_cerca_a_mitad_de_precio_y_asalta_antes_que_uno_de_mas_peso() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (rey, casa) = segunda_ciudad(m, &mut e);
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    let t = e.n.ahora();
    let reconquista = e.n.estado().cercos.plazas[&plaza].reconquista.expect("derecho");
    assert_eq!((reconquista.faccion, reconquista.hasta), (DEFENSOR, t + 7 * DIA));

    let nivel = i64::from(e.n.estado().asentamientos[&plaza].economia.nivel_actual());
    let mio = cercar_desde(&mut e, rey, casa);
    let c = e.n.cerco(mio).unwrap();
    assert!(c.reconquista);
    assert_eq!(c.pagado, vec![(Recurso::Madera, 375_000 * nivel), (Recurso::Oro, 150_000 * nivel)]);
    assert_eq!(e.n.estado().cercos.plazas[&plaza].reconquista, None, "se gasta al plantar");

    let prestigio = 900 - e.n.faccion(3).map_or(0, |f| f.prestigio);
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 3, nivel: 2 });
    e.n.estado.politica.facciones.sumar_prestigio(3, prestigio);
    e.n.declarar_guerra(t, 3, ATACANTE);
    let fuerte = e.con_cerco(|c| (c.atacante, c.defensor, c.plantado_en) = (3, ATACANTE, t - DIA));
    e.n.dar_descanso(plaza, i64::MAX, t);
    let cierre = e.n.cerco(mio).unwrap().primera_hora - DIA;
    e.n.estado.ahora = cierre;
    e.n.cerrar_turno(ATACANTE, cierre);
    e.n.cerrar_version(cierre, false);
    assert!(e.n.cerco(mio).unwrap().cita.is_some(), "va primero y el descanso no le frena");
    assert_eq!(e.n.cerco(fuerte).unwrap().cita, None);
}

#[test]
fn al_octavo_dia_la_reconquista_ya_no_vale() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (rey, casa) = segunda_ciudad(m, &mut e);
    let (id, _) = ganado(&mut e, |_| {});
    elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    e.n.estado.cercos.plazas.get_mut(&plaza).unwrap().reconquista.as_mut().unwrap().hasta = e.n.ahora();
    let nivel = i64::from(e.n.estado().asentamientos[&plaza].economia.nivel_actual());
    let falta = e.n.estado().reglas.economia.combate.cerco.prestigio_minimo - e.n.faccion(DEFENSOR).unwrap().prestigio;
    e.n.estado.politica.facciones.sumar_prestigio(DEFENSOR, falta.max(0));
    let mio = cercar_desde(&mut e, rey, casa);
    let c = e.n.cerco(mio).unwrap();
    assert!(!c.reconquista);
    assert_eq!(c.pagado, vec![(Recurso::Madera, 750_000 * nivel), (Recurso::Oro, 300_000 * nivel)]);
}

#[test]
fn arrasada_nadie_la_asalta_durante_7_dias_tampoco_quien_pesa_mas_ni_quien_reconquista() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 3, nivel: 2 });
    e.n.estado.politica.facciones.sumar_prestigio(3, 900);
    en_guerra(&mut e, 3, DEFENSOR);
    let (id, _) = ganado(&mut e, |_| {});
    let t = e.n.ahora();
    let citado = e.con_cerco(|c| (c.atacante, c.reconquista, c.cita, c.primera_hora) = (3, true, Some(Cita { en: t + DIA, fase: 0, fases: 1, peso: i64::MAX }), primera_hora(t + 2 * DIA, 21, 0)));
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.cerco(citado).unwrap().cita, None, "la cita que ya tenía cae");
    let primera = e.n.cerco(citado).unwrap().primera_hora;
    for dia in 0..8 {
        let cierre = primera - DIA + dia * DIA;
        e.n.estado.ahora = cierre;
        e.n.cerrar_turno(DEFENSOR, cierre);
        e.n.cerrar_version(cierre, false);
        if let Some(c) = e.n.cerco(citado).unwrap().cita {
            let hasta = e.n.estado().cercos.plazas[&plaza].arrasada_hasta.unwrap();
            assert!(c.en >= hasta - DIA, "citado antes de acabar el descanso");
            return;
        }
    }
    panic!("acabado el descanso, se cita");
}

#[test]
fn volver_a_subir_a_un_nivel_perdido_no_canta_ni_premia_otra_vez() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 2);
    let subir = |e: &mut Esc| {
        let t = e.n.ahora();
        let eco = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.ascenso = Some(asentamiento::asentamiento::Ascenso { nivel_objetivo: 3, iniciado_en: t, completa_en: t });
        e.n.fines_de_plaza(plaza, t);
        e.n.cerrar_version(t, false);
        let cantadas = e.hechos("cronica.entrada").len();
        let premios = e.n.faccion(DEFENSOR).map(|f| (f.prestigio, f.experiencia)).unwrap();
        (cantadas, premios)
    };
    let primera = subir(&mut e);
    assert!(primera.0 > 0);
    let t = e.n.ahora();
    assert!(e.n.bajar_nivel_de_plaza(t, plaza, 2));
    e.n.cerrar_version(t, false);
    assert_eq!(subir(&mut e), primera);
    assert_eq!(e.n.estado().asentamientos[&plaza].nivel(), 3);
}

#[test]
fn hacerla_vasalla_acaba_la_guerra_y_no_se_rebela_en_siete_dias() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let trigo = Recurso::Trigo.indice();
    let t = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.tendencia;
    (t.produccion[trigo], t.producido[trigo]) = (50_000, 0);
    let (id, _) = ganado(&mut e, |_| {});
    let tendencia = e.n.estado().asentamientos[&plaza].economia.tendencia.produccion[trigo];
    let o = que_daria(&e, id);
    assert_eq!((o.sin_vasallaje, o.tributo_maximo[&Recurso::Trigo]), (None, tendencia / 10));
    rechazada(&elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, Some((Recurso::Trigo, tendencia / 10 + 1))), rechazos::CERCO_TRIBUTO_EXCESIVO);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, Some((Recurso::Trigo, tendencia / 10)));
    assert!(r.aceptada(), "{r:?}");
    let rel = e.n.relacion_activa(ATACANTE, DEFENSOR).expect("vasallaje").clone();
    assert_eq!((rel.tipo, rel.a, rel.b, rel.tributo.unwrap().cantidad_por_minuto), (TipoRelacion::Vasallaje, ATACANTE, DEFENSOR, tendencia / 10));
    assert_eq!(rel.sin_rebelion_hasta, Some(e.n.ahora() + 7 * DIA));
    assert!(!e.n.estado().cercos.plazas.contains_key(&plaza), "sin cinco héroes no hay descanso");
    assert_eq!(e.hechos("cerco.vasallaje").len(), 1);
    let rey = heroe_de(&e, "bea");
    rechazada(&e.pedir("bea", Comando::RebelionVasallo { heroe: rey, relacion: rel.id }), rechazos::CERCO_SIN_REBELION_AUN);
}

#[test]
fn una_vasalla_de_otra_no_se_puede_hacer_vasalla() {
    let m = con_mundo!();
    let mut e = montar(m);
    vecina(m, &mut e);
    let t = e.n.ahora();
    e.n.fijar_relacion(t, 3, DEFENSOR, Some(crate::estado_militar::Relacion::Vasallaje)).unwrap();
    let (id, _) = ganado(&mut e, |_| {});
    let o = que_daria(&e, id);
    assert_eq!((o.sin_vasallaje, o.tributo_maximo.len()), (Some(rechazos::CERCO_VASALLAJE_IMPOSIBLE), 0));
    rechazada(&elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, None), rechazos::CERCO_VASALLAJE_IMPOSIBLE);
}

#[test]
fn solo_la_capital_hace_vasalla_a_su_faccion() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (vieja, _) = e.fundar(m, "cid", 3);
    let desde = e.n.estado().asentamientos[&plaza].de_la_faccion_desde;
    let a = e.n.estado.asentamientos.get_mut(&vieja).unwrap();
    (a.faccion, a.de_la_faccion_desde) = (DEFENSOR, desde - 1);
    e.n.cambiar_plaza_de_faccion(vieja, 3, Some(DEFENSOR));
    assert_eq!(e.n.capital_de(DEFENSOR), Some(vieja));
    let (id, _) = ganado(&mut e, |_| {});
    assert_eq!(que_daria(&e, id).sin_vasallaje, Some(rechazos::CERCO_NO_ES_LA_CAPITAL));
    rechazada(&elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, None), rechazos::CERCO_NO_ES_LA_CAPITAL);
    e.n.estado.asentamientos.get_mut(&vieja).unwrap().de_la_faccion_desde = desde + 1;
    assert_eq!(que_daria(&e, id).sin_vasallaje, None);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, None);
    assert!(r.aceptada(), "{r:?}");
}

#[test]
fn perder_el_asalto_reparte_el_almacen_veta_y_descansa() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    con_almacen(&mut e, plaza, Recurso::Madera, 0);
    let id = e.con_cerco(|c| {
        c.almacen.insert(Recurso::Madera, 40_000);
        c.cita = Some(Cita { en: 1, fase: 0, fases: 1, peso: 77 });
    });
    let t = e.n.ahora();
    let antes = e.n.reputacion(ATACANTE);
    e.n.perder_asalto(t, id, true, true);
    e.n.cerrar_version(t, false);
    assert!(e.n.cerco(id).is_none());
    assert_eq!(hay(&e, Recurso::Madera), 20_000);
    assert_eq!(e.n.estado().cercos.vetos[&(ATACANTE, plaza)], t + 7 * DIA);
    assert_eq!(e.n.estado().cercos.plazas[&plaza].descanso.unwrap().peso, 77);
    assert_eq!(e.n.reputacion(ATACANTE), antes);
    assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(3));
}

#[test]
fn no_presentarse_cuesta_reputacion_y_no_da_descanso() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    let id = e.con_cerco(|_| {});
    let t = e.n.ahora();
    let antes = e.n.reputacion(ATACANTE);
    e.n.perder_asalto(t, id, false, false);
    e.n.cerrar_version(t, false);
    assert_eq!(e.n.reputacion(ATACANTE), antes - 25 * PUNTO);
    assert!(!e.n.estado().cercos.plazas.contains_key(&plaza));
    assert_eq!(e.n.estado().cercos.vetos[&(ATACANTE, plaza)], t + 7 * DIA);
    assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(4));
}

#[test]
fn dejarse_conquistar_por_un_amigo_no_levanta_los_cercos_de_los_demas() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    vecina(m, &mut e);
    let t = e.n.ahora();
    e.n.fijar_relacion(t, 3, DEFENSOR, Some(crate::estado_militar::Relacion::Alianza)).unwrap();
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    let ajeno = e.con_cerco(|c| c.cita = Some(Cita { en: 9, fase: 0, fases: 1, peso: 1 }));
    let del_duenyo = e.con_cerco(|c| c.atacante = 3);
    let t = e.n.ahora();
    e.n.conquistar_plaza(t, plaza, 3, 0, &[]);
    e.n.reconciliar_cercos(plaza, t);
    e.n.cerrar_version(t, false);
    assert!(e.n.cerco(del_duenyo).is_none(), "el del nuevo dueño se levanta sin castigo");
    assert!(e.n.estado().cercos.vetos.is_empty());
    let c = e.n.cerco(ajeno).expect("sigue").clone();
    assert_eq!((c.defensor, c.desde, c.cita), (3, t, None));
    assert!(c.primera_hora >= t + 2 * DIA && c.primera_hora < t + 3 * DIA);
    assert!(e.n.estado().politica.relaciones.en_guerra(ATACANTE, 3));
    assert_eq!(e.hechos("cerco.cambia_de_defensor").len(), 1);
}

#[test]
fn la_paz_a_mitad_de_cerco_lo_levanta() {
    let m = con_mundo!();
    let mut e = montar(m);
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    let id = e.con_cerco(|_| {});
    e.n.avanzar_hasta(e.n.ahora() + 2 * MS_POR_MINUTO);
    assert!(e.n.cerco(id).is_some(), "en guerra sigue");
    let t = e.n.ahora();
    e.n.fijar_relacion(t, ATACANTE, DEFENSOR, None).unwrap();
    e.n.avanzar_hasta(t + 2 * MS_POR_MINUTO);
    assert!(e.n.cerco(id).is_none());
    assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(1));
}

#[test]
fn una_ciudad_en_ruinas_levanta_sus_cercos() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    let id = e.con_cerco(|_| {});
    let t = e.n.ahora();
    e.n.estado.asentamientos.remove(&plaza);
    e.n.reconciliar_cercos(plaza, t);
    assert!(e.n.cerco(id).is_none());
}

#[test]
fn no_se_traslada_la_capital_con_una_ciudad_cercada() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    e.con_cerco(|_| {});
    let rey = heroe_de(&e, "bea");
    let r = e.pedir("bea", Comando::DesignarCapital { heroe: rey, faccion: DEFENSOR, asentamiento: plaza });
    rechazada(&r, rechazos::CERCO_CAPITAL_CERCADA);
}

#[test]
fn anexionada_la_atacante_el_cerco_pasa_a_la_que_queda() {
    let m = con_mundo!();
    let mut e = montar(m);
    vecina(m, &mut e);
    en_guerra(&mut e, ATACANTE, DEFENSOR);
    let id = e.con_cerco(|_| {});
    let (rey_3, rey_1) = (heroe_de(&e, "cid"), heroe_de(&e, "ana"));
    let r = e.ok("cid", Comando::ProponerAnexion { heroe: rey_3, absorbente: 3, absorbida: ATACANTE });
    e.ok("ana", Comando::ResponderAnexion { heroe: rey_1, propuesta: r.creadas[0], aceptar: true });
    assert_eq!(e.n.cerco(id).expect("sigue").atacante, 3);
    e.n.avanzar_hasta(e.n.ahora() + 2 * MS_POR_MINUTO);
    assert_eq!(e.n.cerco(id).expect("sigue tras el paso de minuto").atacante, 3);
}

#[test]
fn con_cinco_heroes_el_vasallaje_da_descanso() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let (id, columna) = ganado(&mut e, |_| {});
    let posicion = e.n.cerco(id).unwrap().posicion;
    let mut columnas = vec![columna];
    for i in 0..4 {
        columnas.push(e.n.crear_ejercito(e.n.ahora(), &format!("h{i}"), ATACANTE, posicion, 500, 100_000).unwrap());
    }
    let t = e.n.ahora();
    e.n.abrir_eleccion(t, id, columnas, vec![]);
    e.n.cerrar_version(t, false);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Vasalla, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().cercos.plazas[&plaza].descanso.unwrap().peso, 100);
}

#[test]
fn al_levantarse_el_cerco_los_de_dentro_salen_con_el_motivo_cerco_levantado() {
    use contrato::v1::evento_dominio::Tipado;
    let m = con_mundo!();
    let mut e = montar(m);
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    let h = e.hechos("heroe.expulsado");
    assert!(!h.is_empty());
    for x in &h {
        let Some(Tipado::HeroeExpulsado(t)) = crate::proyeccion::eventos::evento_dominio(&e.n, x, 1).tipado else { panic!("sin tipar") };
        assert_eq!(t.motivo, "cerco_levantado");
    }
}

#[test]
fn arrasar_se_lleva_el_treinta_por_ciento_del_oro_y_nada_de_los_demas_recursos() {
    let m = con_mundo!();
    let mut e = montar(m);
    de_nivel(&mut e, 2);
    let plaza = e.plaza;
    let casa = *e.n.estado().asentamientos.iter().find(|(_, a)| a.faccion == ATACANTE).unwrap().0;
    let lider = e.lider;
    e.n.heroe_mut(lider).heroe.residencia = Some(militar::heroe::Residencia::Asentamiento(u32::try_from(casa).unwrap()));
    let capacidad = |e: &Esc, r| e.n.estado().asentamientos[&plaza].economia.almacen.capacidad(r);
    let llenos = [Recurso::Madera, Recurso::Piedra, Recurso::Trigo];
    for r in llenos {
        let mitad = capacidad(&e, r) / 2;
        con_almacen(&mut e, plaza, r, mitad + 5_000);
    }
    con_almacen(&mut e, plaza, Recurso::Oro, 1_000_000);
    con_almacen(&mut e, casa, Recurso::Oro, 0);
    let (id, _) = ganado(&mut e, |_| {});
    let robable = e.n.estado().asentamientos[&plaza].economia.oro_robable(&e.n.estado().reglas.economia.datos);
    let oro = hay(&e, Recurso::Oro);
    assert!(robable > 0);
    let o = que_daria(&e, id);
    assert_eq!(o.oro, robable * 3 / 10, "lo que se enseña antes de elegir es lo que se lleva");
    let antes = llenos.map(|r| hay(&e, r));
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(oro - hay(&e, Recurso::Oro), robable * 3 / 10);
    assert_eq!(e.n.estado().asentamientos[&casa].economia.almacen.cantidad(Recurso::Oro), robable * 3 / 10);
    assert_eq!(llenos.map(|r| hay(&e, r)), antes);
}

#[test]
fn anexionada_o_fusionada_la_defensora_los_cercos_siguen_contra_la_que_queda() {
    let m = con_mundo!();
    for fusion in [false, true] {
        let mut e = montar(m);
        vecina(m, &mut e);
        e.ok("admin", Comando::FijarNivelFaccion { faccion: 4, nivel: 2 });
        let t = e.n.ahora();
        e.n.fijar_relacion(t, 3, 4, Some(crate::estado_militar::Relacion::Vasallaje)).unwrap();
        en_guerra(&mut e, ATACANTE, DEFENSOR);
        en_guerra(&mut e, 4, DEFENSOR);
        let enemigo = e.con_cerco(|c| c.cita = Some(Cita { en: c.desde + DIA, fase: 0, fases: 1, peso: 1 }));
        let amigo = e.con_cerco(|c| c.atacante = 4);
        let (rey_2, rey_3) = (heroe_de(&e, "bea"), heroe_de(&e, "cid"));
        let queda = if fusion {
            let p = e.ok("cid", Comando::ProponerFusion { heroe: rey_3, a: 3, b: DEFENSOR, nombre: "Nueva".into(), rey: rey_3 }).creadas[0];
            u32::try_from(e.ok("bea", Comando::ResponderFusion { heroe: rey_2, propuesta: p, aceptar: true }).creadas[0]).unwrap()
        } else {
            let p = e.ok("cid", Comando::ProponerAnexion { heroe: rey_3, absorbente: 3, absorbida: DEFENSOR }).creadas[0];
            e.ok("bea", Comando::ResponderAnexion { heroe: rey_2, propuesta: p, aceptar: true });
            3
        };
        e.n.avanzar_hasta(e.n.ahora() + 2 * MS_POR_MINUTO);
        let c = e.n.cerco(enemigo).expect("sigue").clone();
        assert_eq!((c.defensor, c.cita), (queda, None), "fusión {fusion}");
        assert!(e.n.estado().politica.relaciones.en_guerra(ATACANTE, queda), "fusión {fusion}");
        assert_eq!(e.hechos("cerco.cambia_de_defensor").len(), 1, "fusión {fusion}");
        assert!(e.n.cerco(amigo).is_none(), "fusión {fusion}");
        assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(1));
        assert!(e.n.estado().cercos.vetos.is_empty());
    }
}

fn terminar_obra(e: &mut Esc, edificio: u32) {
    let (t, plaza) = (e.n.ahora(), e.plaza);
    let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    let x = a.edificios.iter_mut().find(|x| x.id == edificio).unwrap();
    (x.estado, x.completa_en) = (asentamiento::edificio::Estado::EnConstruccion, Some(t));
    e.n.fines_de_plaza(plaza, t);
    e.n.cerrar_version(t, false);
}

fn premios(e: &Esc) -> (i64, i64) {
    let f = e.n.faccion(DEFENSOR).unwrap();
    (f.experiencia, f.prestigio)
}

fn cuartel(e: &mut Esc) -> u32 {
    edificar(e, &[Tipo::Barracon]);
    let plaza = e.plaza;
    e.n.estado().asentamientos[&plaza].economia.edificios.iter().find(|x| x.tipo == Tipo::Barracon).unwrap().id
}

#[test]
fn reparar_lo_arrasado_no_premia_y_lo_conquistado_o_lo_nuevo_si() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    let id_cuartel = cuartel(&mut e);
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    for arrasado in [true, false] {
        let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
        let x = a.edificios.iter_mut().find(|x| x.id == id_cuartel).unwrap();
        (x.danado, x.arrasado) = (true, arrasado);
        e.n.estado.asentamientos.get_mut(&plaza).unwrap().radio = 1;
        let antes = premios(&e);
        terminar_obra(&mut e, id_cuartel);
        let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
        assert!(a.edificios.iter().any(|x| x.id == id_cuartel && x.activo() && !x.danado));
        assert_eq!(e.n.estado.asentamientos[&plaza].radio > 1, !arrasado, "la zona crece por reparar solo lo conquistado");
        assert_eq!(premios(&e).0 > antes.0, !arrasado, "arrasado {arrasado}");
    }
    let antes = premios(&e);
    terminar_obra(&mut e, id_cuartel);
    assert!(premios(&e).0 > antes.0, "uno nuevo sí da experiencia");
}

#[test]
fn quedar_tomada_con_una_reparacion_arrasada_a_medias_devuelve_lo_pagado_por_ella() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    edificar(&mut e, &[Tipo::Palacio]);
    let datos = e.n.estado().reglas.economia.datos.clone();
    let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    let x = a.edificios.iter_mut().find(|x| x.tipo == Tipo::Palacio).unwrap();
    (x.nivel_interno, x.estado, x.danado, x.arrasado) = (3, asentamiento::edificio::Estado::EnConstruccion, true, true);
    let pagado = asentamiento::asentamiento::Asentamiento::coste_de_reparacion(&datos, x);
    for &(recurso, _) in &pagado {
        a.almacen.ampliar(recurso, 100_000_000);
        a.almacen.poner(recurso, 0);
    }
    let t = e.n.ahora();
    e.n.quedar_tomada(t, plaza);
    for &(recurso, n) in &pagado {
        assert_eq!(hay(&e, recurso), n, "{recurso:?}");
    }
}

#[test]
fn el_derecho_pasa_al_siguiente_perdedor_y_quedarsela_se_lo_quita_al_cerco_de_reconquista_ajeno() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    vecina(m, &mut e);
    en_guerra(&mut e, 3, DEFENSOR);
    let ajeno = e.con_cerco(|c| (c.atacante, c.reconquista) = (3, true));
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Quedarsela, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().cercos.plazas[&plaza].reconquista.map(|x| x.faccion), Some(DEFENSOR));
    let c = e.n.cerco(ajeno).expect("sigue, contra el nuevo dueño");
    assert_eq!((c.defensor, c.reconquista), (ATACANTE, false));

    let t = e.n.ahora();
    e.n.abrir_eleccion(t, ajeno, vec![], vec![]);
    let vence = t + e.n.estado().reglas.economia.combate.cerco.eleccion;
    e.n.mirar_elecciones(plaza, vence);
    e.n.cerrar_version(vence, false);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 3);
    assert_eq!(e.n.estado().cercos.plazas[&plaza].reconquista.map(|x| x.faccion), Some(ATACANTE));
}


#[test]
fn el_asalto_a_una_ciudad_arrasada_abre_su_ticket_igual_tras_guardar_y_cargar() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    de_nivel(&mut e, 3);
    con_almacen(&mut e, plaza, Recurso::Madera, 5_000_000);
    let id_cuartel = u32::try_from(e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Barracon }).creadas[0]).unwrap();
    e.n.avanzar_hasta(e.n.ahora() + 5 * DIA);
    let trazo = e.n.presupuesto_de_recinto(plaza, 1).expect("la plaza se puede amurallar").trazo;
    let avance = i32::try_from(trazo.celdas.len()).unwrap() - 1;
    let muralla = Recinto { id: 1, nivel: 1, celdas: trazo.celdas, red_de_puertas: trazo.red_de_puertas, tras_pieza: trazo.tras_pieza, avance, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: Some(0), arrasado: false };
    let celdas: Vec<CeldaMuro> = muralla.celdas.clone();
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.recintos = vec![muralla];
    let (id, _) = ganado(&mut e, |_| {});
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Arrasarla, None);
    assert!(r.aceptada(), "{r:?}");
    let eco = &e.n.estado().asentamientos[&plaza].economia;
    assert!(eco.recintos[0].arrasado && eco.edificios.iter().any(|x| x.id == id_cuartel && x.arrasado));
    e.n.estado.cercos.plazas.get_mut(&plaza).unwrap().arrasada_hasta = None;
    let donde = e.n.estado().asentamientos[&plaza].posicion;
    let columna = e.n.crear_ejercito(e.n.ahora(), "tim", ATACANTE, Punto::new(donde.x + 3_000, donde.y), 500, 100_000).unwrap();
    let otro = e.n.ejercito(columna).unwrap().columna.lider;
    let tropa = militar::Tropa::EspadachinesBronce;
    let cantidad = e.n.estado().reglas.economia.militar.tropas.tropa(tropa).unidades;
    e.ok("admin", Comando::DarEscuadra { heroe: otro, tropa, cantidad });
    let casa = e.n.plazas_de(ATACANTE).next().unwrap().id;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, Some(otro));
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
    let (cargada, _dir) = retocado(m, &e.n, |_| {});
    let abrir = |e: &mut Esc| {
        let cerco = e.ok("admin", Comando::AbrirAsalto { heroe: otro, asentamiento: plaza }).creadas[0];
        let batalla = e.n.cerco(cerco).unwrap().batalla.expect("la convocatoria ya está abierta");
        (batalla, e.n.batalla(batalla).unwrap().ticket.clone())
    };
    let (batalla, ticket) = abrir(&mut e);
    let p = ticket.plaza.as_ref().expect("el ticket lleva la plaza");
    let en_pie: Vec<CeldaMuro> = p.recintos.iter().flat_map(|r| r.celdas.clone()).collect();
    assert!(en_pie.len() < celdas.len(), "la muralla arrasada no está entera");
    assert_eq!([en_pie, p.por_levantar.clone()].concat(), celdas);
    assert!(p.edificios.iter().any(|x| x.id == id_cuartel && x.danado), "el cuartel arrasado va como dañado");
    let vuelta = crate::Estado::deserializar(&e.n.estado().serializar(), &e.n.estado().reglas, m.0.hash()).unwrap();
    assert_eq!(vuelta.batallas.batallas[&batalla].ticket, ticket);
    e.n = cargada;
    assert_eq!(abrir(&mut e).1.plaza, ticket.plaza, "la ciudad cargada de la foto abre la misma");
}

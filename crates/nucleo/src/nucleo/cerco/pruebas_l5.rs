use super::pruebas::{montar, mundo, Esc, ATACANTE, DEFENSOR, M};
use super::*;
use crate::comando::rechazos;
use crate::estado_cercos::Cita;
use crate::{FinDeAsalto, Respuesta, Resultado};
use asentamiento::Recurso;
use base::MS_POR_MINUTO;
use comercio::datos::PUNTO;
use politica::relaciones::TipoRelacion;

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
fn saquear_deja_la_ciudad_a_su_duenyo_con_la_mitad_del_almacen_y_descanso() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let capacidad = e.n.estado().asentamientos[&plaza].economia.almacen.capacidad(Recurso::Madera);
    con_almacen(&mut e, plaza, Recurso::Madera, capacidad);
    let (id, columna) = ganado(&mut e, |_| {});
    let antes = e.n.ejercito(columna).unwrap().columna.carga.get(&Recurso::Madera).copied().unwrap_or(0);
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Saquearla, None);
    assert!(r.aceptada(), "{r:?}");
    let cogido = e.n.ejercito(e.n.heroe(e.lider).unwrap().columna.unwrap()).unwrap().columna.carga.get(&Recurso::Madera).copied().unwrap_or(0) - antes;
    assert!(cogido > 0 && cogido <= capacidad / 2, "{cogido}");
    assert_eq!(hay(&e, Recurso::Madera), capacidad - cogido);
    assert!(hay(&e, Recurso::Madera) >= capacidad / 2);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, DEFENSOR);
    let d = e.n.estado().cercos.plazas[&plaza].descanso.expect("descansa");
    assert_eq!((d.hasta - e.n.ahora(), d.peso), (3 * DIA, 100));
    assert_eq!(e.hechos("cerco.saqueo").len(), 1);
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
fn saquear_se_lleva_el_treinta_por_ciento_del_oro_y_lo_que_pasa_de_la_mitad_de_cada_almacen() {
    let m = con_mundo!();
    let mut e = montar(m);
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
    let (id, columna) = ganado(&mut e, |_| {});
    let robable = e.n.estado().asentamientos[&plaza].economia.oro_robable(&e.n.estado().reglas.economia.datos);
    let oro = hay(&e, Recurso::Oro);
    assert!(robable > 0);
    let carga = |e: &Esc, r| e.n.ejercito(columna).unwrap().columna.carga.get(&r).copied().unwrap_or(0);
    let antes = llenos.map(|r| carga(&e, r));
    let o = que_daria(&e, id);
    assert_eq!((o.oro, o.saqueo), (robable * 3 / 10, llenos.map(|r| (r, 5_000)).into()), "lo que se enseña antes de elegir es lo que se lleva");
    let r = elegir_el_final(&mut e, "ana", id, FinDeAsalto::Saquearla, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(oro - hay(&e, Recurso::Oro), robable * 3 / 10);
    assert_eq!(e.n.estado().asentamientos[&casa].economia.almacen.cantidad(Recurso::Oro), robable * 3 / 10);
    for (i, r) in llenos.into_iter().enumerate() {
        assert_eq!(hay(&e, r), capacidad(&e, r) / 2, "{r:?}");
        assert_eq!(carga(&e, r) - antes[i], 5_000, "{r:?}");
    }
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

use super::pruebas::*;
use super::*;
use crate::estado_cercos::{Cita, Descanso, HoraDeAsalto, PlazaCercada};
use crate::{Comando, Resultado};
use base::MS_POR_MINUTO;
use combate::cerco::{dia_local, hora_local, instante_de, primera_hora};
use comercio::datos::PUNTO;
use comercio::reputacion::Reputacion;

const HORA: Instante = 60 * MS_POR_MINUTO;
const DIA: Instante = 24 * HORA;

fn faccion(e: &mut Esc, f: u32, prestigio: i64, reputacion: i64) -> u32 {
    if e.n.faccion(f).is_none() {
        e.ok("admin", Comando::FijarNivelFaccion { faccion: f, nivel: 2 });
    }
    let falta = prestigio - e.n.faccion(f).unwrap().prestigio;
    if falta > 0 {
        e.n.estado.politica.facciones.sumar_prestigio(f, falta);
    }
    let rr = e.n.estado.reglas.economia.comercio.reputacion.clone();
    let t = e.n.ahora();
    e.n.estado.comercio.reputacion.insert(f, Reputacion::desde(&rr, reputacion * PUNTO, t, 0));
    f
}

fn en_guerra(e: &mut Esc, atacante: u32) {
    let t = e.n.ahora();
    if !e.n.estado.politica.relaciones.en_guerra(atacante, DEFENSOR) {
        e.n.declarar_guerra(t, atacante, DEFENSOR);
    }
}

fn cercar(e: &mut Esc, atacante: u32, plantado: Instante) -> u64 {
    en_guerra(e, atacante);
    let t = e.n.ahora();
    e.con_cerco(|c| {
        c.atacante = atacante;
        c.plantado_en = plantado;
        c.primera_hora = primera_hora(t + 2 * DIA, 21, 0);
    })
}

fn cierre(e: &Esc, id: u64) -> Instante {
    e.n.cerco(id).unwrap().primera_hora - DIA
}

fn cerrar_dia(e: &mut Esc, t: Instante) {
    e.n.estado.ahora = t;
    e.n.cerrar_turno(DEFENSOR, t);
    e.n.cerrar_version(t, false);
}

fn cita(e: &Esc, id: u64) -> Option<Cita> {
    e.n.cerco(id).unwrap().cita
}

#[test]
fn el_turno_se_cierra_24_horas_antes_y_lo_gana_el_de_mas_peso() {
    let m = con_mundo!();
    let mut e = montar(m);
    let chico = faccion(&mut e, ATACANTE, 180, 0);
    let grande = faccion(&mut e, 3, 420, 20);
    let a = cercar(&mut e, chico, 0);
    let b = cercar(&mut e, grande, 5);
    let t = cierre(&e, a);
    cerrar_dia(&mut e, t - 1);
    assert_eq!((cita(&e, a), cita(&e, b)), (None, None), "aún no es la hora de cerrar");
    cerrar_dia(&mut e, t);
    let peso = e.n.peso_de(grande, t);
    assert!(peso > 420_000 && peso <= 462_000, "la reputación decae con las horas: {peso}");
    assert_eq!(cita(&e, b), Some(Cita { en: t + DIA, fase: 0, fases: 1, peso }));
    assert_eq!(cita(&e, a), None);
    cerrar_dia(&mut e, t + MS_POR_MINUTO);
    assert_eq!(cita(&e, a), None);
    assert_eq!(e.hechos("cerco.turno_cerrado").len(), 1);
}

#[test]
fn un_asalto_al_dia_por_faccion_aunque_le_cerquen_dos_ciudades() {
    let m = con_mundo!();
    let mut e = montar(m);
    let otra = *e.n.estado().asentamientos.keys().find(|&&p| p != e.plaza).unwrap();
    let chico = faccion(&mut e, ATACANTE, 100, 0);
    let grande = faccion(&mut e, 3, 200, 0);
    let a = cercar(&mut e, chico, 0);
    let b = cercar(&mut e, grande, 0);
    e.n.cerco_mut(a).unwrap().plaza = otra;
    let t = cierre(&e, a);
    cerrar_dia(&mut e, t);
    assert!(cita(&e, b).is_some() && cita(&e, a).is_none());
    cerrar_dia(&mut e, t + DIA);
    assert_eq!(cita(&e, a).unwrap().en, t + 2 * DIA, "al otro le toca al día siguiente");
}

#[test]
fn el_minuto_de_la_plaza_cierra_el_turno() {
    let m = con_mundo!();
    let mut e = montar(m);
    let a = cercar(&mut e, ATACANTE, 0);
    let t = cierre(&e, a);
    e.n.avanzar_hasta(t - 2 * MS_POR_MINUTO);
    assert_eq!(cita(&e, a), None);
    e.n.avanzar_hasta(t + 2 * MS_POR_MINUTO);
    assert_eq!(cita(&e, a).unwrap().en, t + DIA);
}

#[test]
fn el_descanso_frena_a_quien_pesa_igual_pero_no_a_quien_pesa_mas_y_esperar_no_lo_salta() {
    let m = con_mundo!();
    let mut e = montar(m);
    let mediano = faccion(&mut e, ATACANTE, 180, 0);
    let a = cercar(&mut e, mediano, 0);
    let t = cierre(&e, a);
    let plaza = e.plaza;
    e.n.dar_descanso(plaza, 180_000, t + DIA - MS_POR_MINUTO * 30);
    cerrar_dia(&mut e, t);
    cerrar_dia(&mut e, t + DIA);
    cerrar_dia(&mut e, t + 2 * DIA);
    assert_eq!(cita(&e, a), None, "pesa igual: descansa tres días");
    assert_eq!(e.n.peso_de_turno(e.n.cerco(a).unwrap(), t + 4 * DIA), 315_000, "y la espera le suma para el orden");
    cerrar_dia(&mut e, t + 3 * DIA);
    assert_eq!(cita(&e, a).unwrap().en, t + 4 * DIA);

    let fuerte = faccion(&mut e, 3, 181, 0);
    let b = cercar(&mut e, fuerte, 0);
    e.n.estado.cercos.cercos.remove(&a);
    e.n.estado.cercos.dias_cerrados.clear();
    e.n.estado.cercos.plazas.insert(plaza, PlazaCercada { descanso: Some(Descanso { hasta: t + 9 * DIA, peso: 180_000 }), ..Default::default() });
    let t = cierre(&e, b);
    cerrar_dia(&mut e, t);
    assert!(cita(&e, b).is_some(), "pesa más: el descanso no le frena");
}

#[test]
fn con_el_triple_de_peso_enfrente_nueve_dias_de_espera_se_llevan_el_turno() {
    let m = con_mundo!();
    let mut e = montar(m);
    let debil = faccion(&mut e, ATACANTE, 100, 0);
    let fuerte = faccion(&mut e, 3, 300, 0);
    let a = cercar(&mut e, debil, 9);
    let b = cercar(&mut e, fuerte, 0);
    e.n.cerco_mut(b).unwrap().primera_hora += 9 * DIA;
    let t = cierre(&e, b);
    cerrar_dia(&mut e, t);
    assert!(cita(&e, a).is_some() && cita(&e, b).is_none());
}

#[test]
fn a_igual_peso_va_quien_planto_antes_y_quien_rompio_el_lazo_va_detras() {
    let m = con_mundo!();
    let mut e = montar(m);
    let tarde = faccion(&mut e, ATACANTE, 100, 0);
    let pronto = faccion(&mut e, 3, 100, 0);
    let a = cercar(&mut e, tarde, 9);
    let b = cercar(&mut e, pronto, 3);
    let traidor = faccion(&mut e, 4, 900, 0);
    let r = e.n.estado.siguiente_id;
    e.n.estado.siguiente_id += 1;
    let t = e.n.ahora();
    let politica = &mut e.n.estado.politica;
    politica.relaciones.crear(&politica.facciones, r, politica::relaciones::TipoRelacion::Alianza, traidor, DEFENSOR, None, 0).unwrap();
    politica.relaciones.romper(r, traidor, t).unwrap();
    let c = cercar(&mut e, traidor, 0);
    let plaza = e.plaza;
    assert!(e.n.lazo_roto(traidor, DEFENSOR, t) && !e.n.lazo_roto(DEFENSOR, traidor, t));
    assert!(!e.n.lazo_roto(traidor, DEFENSOR, t + 7 * DIA));
    assert_eq!(e.n.orden_de_turno(plaza, t), vec![b, a, c]);
    let t = cierre(&e, a);
    cerrar_dia(&mut e, t);
    assert!(cita(&e, b).is_some() && cita(&e, a).is_none() && cita(&e, c).is_none());
    assert_eq!(e.n.orden_de_turno(plaza, t)[0], b, "el citado va primero");
}

#[test]
fn una_plaza_de_nivel_5_reserva_tambien_el_dia_siguiente() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.nivel = 5;
    let primero = faccion(&mut e, ATACANTE, 200, 0);
    let segundo = faccion(&mut e, 3, 100, 0);
    let a = cercar(&mut e, primero, 0);
    let b = cercar(&mut e, segundo, 0);
    let t = cierre(&e, a);
    cerrar_dia(&mut e, t);
    assert_eq!(cita(&e, a).map(|c| (c.fase, c.fases)), Some((0, 2)));
    cerrar_dia(&mut e, t + DIA);
    assert_eq!(cita(&e, b), None, "ese día es del Interior");
    cerrar_dia(&mut e, t + 2 * DIA);
    assert!(cita(&e, b).is_some());
}

#[test]
fn la_hora_de_asalto_la_cambia_el_rey_y_vale_a_los_siete_dias() {
    let m = con_mundo!();
    let mut e = montar(m);
    let rey = e.n.faccion(ATACANTE).unwrap().rey.unwrap();
    let pedir = |e: &mut Esc, hora| e.pedir("ana", Comando::FijarHoraDeAsalto { heroe: rey, faccion: ATACANTE, hora }).resultado;
    let lider = e.lider;
    let r = e.pedir("leo", Comando::FijarHoraDeAsalto { heroe: lider, faccion: ATACANTE, hora: 19 });
    assert!(matches!(r.resultado, Resultado::Rechazada { codigo: rechazos::NO_AUTORIZADO, .. }), "{r:?}");
    for hora in [17, 24] {
        assert!(matches!(pedir(&mut e, hora), Resultado::Rechazada { codigo: rechazos::CERCO_HORA_INVALIDA, .. }), "{hora}");
    }
    assert!(!matches!(pedir(&mut e, 19), Resultado::Rechazada { .. }));
    let t = e.n.ahora();
    assert_eq!((e.n.hora_de(ATACANTE, t + 7 * DIA - 1), e.n.hora_de(ATACANTE, t + 7 * DIA)), (21, 19));
    assert!(!matches!(pedir(&mut e, 21), Resultado::Rechazada { .. }), "pedir la vigente cancela el cambio");
    assert_eq!(e.n.hora_de(ATACANTE, t + 8 * DIA), 21);
    assert!(!matches!(pedir(&mut e, 23), Resultado::Rechazada { .. }));
    e.n.cerrar_turno(ATACANTE, t + 7 * DIA);
    assert_eq!(e.n.estado.cercos.horas[&ATACANTE], HoraDeAsalto { hora: 23, cambio: None });
    assert_eq!(e.hechos("cerco.hora_cambiada").len(), 3);
}

fn ajustar(e: &mut Esc, desfase: i64) {
    e.ok("admin", Comando::AjustarHora { desfase });
}

#[test]
fn al_cambiar_la_hora_de_verano_los_asaltos_conservan_la_hora_de_reloj() {
    let m = con_mundo!();
    let mut e = montar(m);
    ajustar(&mut e, HORA);
    let en = instante_de(5, 21, HORA);
    let id = e.con_cerco(|c| {
        c.primera_hora = en;
        c.cita = Some(Cita { en, fase: 0, fases: 1, peso: 1 });
    });
    ajustar(&mut e, 2 * HORA);
    let c = e.n.cerco(id).unwrap();
    assert_eq!((c.primera_hora, c.cita.unwrap().en), (en - HORA, en - HORA));
    assert_eq!((hora_local(en - HORA, 2 * HORA), dia_local(en - HORA, 2 * HORA)), (21, 5));
}

#[test]
fn con_el_servidor_parado_a_la_hora_del_asalto_pasa_al_siguiente_dia_libre() {
    let m = con_mundo!();
    let mut e = montar(m);
    let en = instante_de(0, 21, 0);
    let citado = |en| Cita { en, fase: 0, fases: 1, peso: 1 };
    en_guerra(&mut e, ATACANTE);
    let parado = e.con_cerco(|c| {
        c.primera_hora = en;
        c.cita = Some(citado(en));
    });
    let siguiente = e.con_cerco(|c| c.cita = Some(citado(en + DIA)));
    let convocado = e.con_cerco(|c| {
        c.cita = Some(citado(en));
        c.batalla = Some(7);
    });
    e.n.avanzar_hasta(en - 30 * MS_POR_MINUTO);
    let desfase = 5 * HORA;
    ajustar(&mut e, desfase);
    let c = e.n.cerco(parado).unwrap();
    assert_eq!(c.primera_hora, en - desfase + DIA);
    assert_eq!(c.cita.unwrap().en, en - desfase + 2 * DIA, "el día de mañana ya tiene asalto");
    assert_eq!(e.hechos("cerco.asalto_aplazado").iter().map(|h| h.dato("cerco")).collect::<Vec<_>>(), vec![Some(parado as i64)], "solo se avisa del que se mueve de día");
    assert_eq!(hora_local(c.cita.unwrap().en, desfase), 21);
    assert_eq!(cita(&e, siguiente).unwrap().en, en + DIA - desfase);
    assert_eq!(cita(&e, convocado).unwrap().en, en, "lo convocado no se toca");
    assert_eq!(e.n.estado.cercos.dias_cerrados[&DEFENSOR], 2);
}

#[test]
fn si_otra_batalla_tiene_la_ciudad_a_la_hora_el_asalto_pasa_al_siguiente_dia_libre() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    en_guerra(&mut e, ATACANTE);
    let en = instante_de(3, 21, 0);
    let citado = |en, fases| Cita { en, fase: 0, fases, peso: 1 };
    let id = e.con_cerco(|c| c.cita = Some(citado(en, 2)));
    e.con_cerco(|c| c.cita = Some(citado(en + 2 * DIA, 1)));
    let ap = e.n.apertura_de_levantamiento(e.n.ahora(), plaza);
    let ajena = e.n.abrir_batalla(e.n.ahora(), ap);
    e.n.estado.batallas.batallas.get_mut(&ajena).unwrap().expira_en = en + HORA;
    let mirar = |e: &mut Esc, t| {
        e.n.estado.ahora = t;
        e.n.mirar_asaltos(plaza, t);
        e.n.cerrar_version(t, false);
    };
    mirar(&mut e, en - 10 * MS_POR_MINUTO);
    assert_eq!(cita(&e, id), Some(citado(en, 2)), "antes de la hora espera");
    mirar(&mut e, en);
    let nueva = en + 3 * DIA;
    assert_eq!(cita(&e, id), Some(citado(nueva, 2)), "ni el día siguiente ni el otro dejan sitio a dos fases");
    assert_eq!(e.n.cerco(id).unwrap().batalla, None);
    assert_eq!(e.n.estado.cercos.dias_cerrados[&DEFENSOR], 7);
    assert_eq!(e.hechos("cerco.asalto_aplazado").iter().map(|h| (h.dato("cerco"), h.dato("siguiente"))).collect::<Vec<_>>(), vec![(Some(id as i64), Some(nueva))]);
    e.n.estado.batallas.batallas.remove(&ajena);
    mirar(&mut e, nueva - 10 * MS_POR_MINUTO);
    let batalla = e.n.cerco(id).unwrap().batalla.expect("convocado");
    assert_eq!(e.n.batalla(batalla).unwrap().convocatoria_hasta, Some(nueva));
}

#[test]
fn al_ajustar_la_hora_el_nivel_5_sin_jugar_reserva_tambien_su_segundo_dia() {
    let m = con_mundo!();
    let mut e = montar(m);
    let en = instante_de(0, 21, 0);
    en_guerra(&mut e, ATACANTE);
    let parado = e.con_cerco(|c| {
        c.primera_hora = en;
        c.cita = Some(Cita { en, fase: 0, fases: 1, peso: 1 });
    });
    let desfase = 5 * HORA;
    e.con_cerco(|c| {
        c.cita = Some(Cita { en: en - desfase + DIA, fase: 0, fases: 2, peso: 1 });
        c.batalla = Some(7);
    });
    e.n.avanzar_hasta(en - 30 * MS_POR_MINUTO);
    ajustar(&mut e, desfase);
    assert_eq!(cita(&e, parado).unwrap().en, en - desfase + 3 * DIA, "mañana son las Murallas y pasado el Interior");
}

#[test]
fn cambiar_la_hora_de_asalto_no_mueve_un_cerco_ya_plantado() {
    let m = con_mundo!();
    let mut e = montar(m);
    let a = cercar(&mut e, ATACANTE, 0);
    let rey = e.n.faccion(DEFENSOR).unwrap().rey.unwrap();
    e.ok("bea", Comando::FijarHoraDeAsalto { heroe: rey, faccion: DEFENSOR, hora: 19 });
    let t = cierre(&e, a) + 8 * DIA;
    assert_eq!(e.n.hora_de(DEFENSOR, t), 19);
    cerrar_dia(&mut e, t);
    let c = e.n.cerco(a).unwrap();
    assert_eq!((c.hora, hora_local(c.cita.unwrap().en, 0)), (21, 21));
}

#[test]
fn el_descanso_es_por_ciudad_la_otra_de_la_misma_faccion_se_puede_asaltar() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    e.ok("admin", Comando::FijarNivelFaccion { faccion: DEFENSOR, nivel: 2 });
    let (otra, _) = e.fundar(m, "dos", DEFENSOR);
    let primero = faccion(&mut e, ATACANTE, 500, 0);
    let a = cercar(&mut e, primero, 0);
    e.n.cerco_mut(a).unwrap().cita = Some(Cita { en: 1, fase: 0, fases: 1, peso: 500_000 });
    let t = e.n.ahora();
    e.n.perder_asalto(t, a, true, true);
    assert!(e.n.estado.cercos.plazas[&plaza].descanso.is_some());
    let medio = faccion(&mut e, 3, 400, 0);
    let chico = faccion(&mut e, 4, 100, 0);
    let frenado = cercar(&mut e, medio, 0);
    let libre = cercar(&mut e, chico, 0);
    e.n.cerco_mut(libre).unwrap().plaza = otra;
    let t = cierre(&e, frenado);
    cerrar_dia(&mut e, t);
    assert!(cita(&e, libre).is_some(), "la otra ciudad no descansa");
    assert_eq!(cita(&e, frenado), None, "la asaltada sí, aunque pese más");
}

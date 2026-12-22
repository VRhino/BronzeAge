use super::pruebas::{montar, mundo, Esc, ATACANTE, DEFENSOR};
use super::*;
use crate::comando::rechazos::*;
use crate::comando::ObjetivoAtaque;
use crate::estado_cercos::{Brecha, Cita, PlazaCercada};
use asentamiento::recintos::Recinto;
use asentamiento::Cargo;
use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Contexto, EstadoBatalla, FaseDeAsalto, Instancia};
use militar::presencia::Ubicacion;
use militar::Tropa;

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;

fn codigo(r: &crate::Respuesta) -> &'static str {
    match &r.resultado {
        crate::Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn dotar(e: &mut Esc, heroe: u64, tropa: Tropa) {
    let cantidad = e.n.estado().reglas.economia.militar.tropas.tropa(tropa).unidades;
    e.ok("admin", Comando::DarEscuadra { heroe, tropa, cantidad });
}

fn junto_a(e: &Esc, dx: i64) -> Punto {
    let p = e.n.estado().asentamientos[&e.plaza].posicion;
    Punto::new(p.x + dx, p.y)
}

fn otro(e: &mut Esc, cuenta: &str, faccion: u32) -> u64 {
    let pos = junto_a(e, 3_000);
    let c = e.n.crear_ejercito(e.n.ahora(), cuenta, faccion, pos, 500, 100_000).unwrap();
    let h = e.n.ejercito(c).unwrap().columna.lider;
    dotar(e, h, Tropa::MiliciaLanceros);
    h
}

fn guerra(e: &mut Esc) {
    let t = e.n.ahora();
    e.n.declarar_guerra(t, ATACANTE, DEFENSOR);
    e.n.cerrar_version(t, false);
}

fn general(e: &mut Esc, heroe: u64) {
    let plaza = e.n.estado.asentamientos.iter().find(|(_, a)| a.faccion == ATACANTE).map(|(&id, _)| id).unwrap();
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().cargos.fijar(Cargo::General, Some(heroe));
}

fn sin_proteccion(e: &mut Esc) {
    let plaza = e.plaza;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().protegida_hasta = None;
}

fn abrir_asalto(e: &mut Esc) -> (u64, u64) {
    let heroe = e.lider;
    let plaza = e.plaza;
    let r = e.ok("admin", Comando::AbrirAsalto { heroe, asentamiento: plaza });
    let cerco = r.creadas[0];
    (cerco, e.n.cerco(cerco).unwrap().batalla.expect("la convocatoria ya está abierta"))
}

fn preparar(e: &mut Esc) {
    sin_proteccion(e);
    let lider = e.lider;
    dotar(e, lider, Tropa::EspadachinesBronce);
    general(e, lider);
}

fn contexto(e: &Esc, batalla: u64) -> (FaseDeAsalto, bool) {
    match e.n.batalla(batalla).unwrap().ticket.contexto {
        Contexto::Asedio { fase, con_muralla, .. } => (fase, con_muralla),
        ref c => panic!("{c:?}"),
    }
}

fn amurallar(e: &mut Esc) {
    let t = e.n.ahora();
    let trazo = e.n.presupuesto_de_recinto(e.plaza, 1).expect("la plaza se puede amurallar").trazo;
    let avance = i32::try_from(trazo.celdas.len()).unwrap() - 1;
    let r = Recinto { id: 1, nivel: 1, celdas: trazo.celdas, red_de_puertas: trazo.red_de_puertas, tras_pieza: trazo.tras_pieza, avance, mejora: None, siguiente_celda_en: None, comprometido_en: t, completado_en: Some(t) };
    let plaza = e.plaza;
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.recintos.push(r);
}

#[test]
fn atacar_una_ciudad_se_rechaza_y_solo_el_cerco_la_asalta() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let (lider, plaza) = (e.lider, e.plaza);
    let r = e.pedir("leo", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    assert_eq!(codigo(&r), CERCO_HACE_FALTA);
    assert_eq!(e.n.batallas().count(), 0);
}

#[test]
fn abrir_asalto_planta_mete_a_todos_y_cita_a_la_hora_exacta() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let t = e.n.ahora();
    let (cerco, batalla) = abrir_asalto(&mut e);
    let c = e.n.cerco(cerco).unwrap().clone();
    assert_eq!((c.cita.unwrap().en, c.cita.unwrap().fases, c.dotacion.1, c.pagado.len()), (t + 10 * MIN, 1, 1, 0));
    assert_eq!(e.n.heroe(e.lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Cerco(cerco));
    let b = e.n.batalla(batalla).unwrap();
    assert_eq!((b.convocatoria_hasta, b.ticket.duracion_maxima), (Some(t + 10 * MIN), 30 * MIN));
    assert_eq!(b.heroes_que_combaten().count(), 0, "al abrir no hay héroes en ningún bando");
    assert_eq!(b.bloqueo.cerco, Some(cerco));
    assert_eq!(e.hechos("cerco.asalto_convocado").len(), 1);
    assert_eq!(e.n.relacion(ATACANTE, DEFENSOR), Some(crate::Relacion::Guerra));
}

#[test]
fn abrir_asalto_mantiene_los_rechazos_de_plantar() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (lider, plaza) = (e.lider, e.plaza);
    dotar(&mut e, lider, Tropa::EspadachinesBronce);
    let pide = |e: &mut Esc| codigo(&e.pedir("admin", Comando::AbrirAsalto { heroe: lider, asentamiento: plaza }));
    assert_eq!(pide(&mut e), CERCO_SOLO_REY_O_GENERAL);
    general(&mut e, lider);
    assert_eq!(pide(&mut e), COMBATE_PLAZA_PROTEGIDA);
    sin_proteccion(&mut e);
    e.con_cerco(|_| {});
    assert_eq!(pide(&mut e), CERCO_YA_LA_CERCAS);
}

#[test]
fn con_muralla_el_asalto_dura_45_minutos() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    amurallar(&mut e);
    let (_, batalla) = abrir_asalto(&mut e);
    assert_eq!(contexto(&e, batalla), (FaseDeAsalto::Unica, true));
    assert_eq!(e.n.batalla(batalla).unwrap().ticket.duracion_maxima, 45 * MIN);
}

#[test]
fn solo_quien_esta_en_el_campamento_ataca() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let fuera = otro(&mut e, "tim", ATACANTE);
    let (cerco, batalla) = abrir_asalto(&mut e);
    let r = e.pedir("tim", Comando::UnirseABatalla { heroe: fuera, batalla, lado: None, escuadras: vec![] });
    assert_eq!(codigo(&r), CERCO_NO_ESTAS_DENTRO);
    let lider = e.lider;
    e.ok("leo", Comando::UnirseABatalla { heroe: lider, batalla, lado: None, escuadras: vec![] });
    assert_eq!(e.n.batalla(batalla).unwrap().lado_de(lider), Some(combate::resolucion::Lado::Atacante));
    e.ok("tim", Comando::EntrarEnCerco { cerco, heroe: fuera });
    e.ok("tim", Comando::UnirseABatalla { heroe: fuera, batalla, lado: None, escuadras: vec![] });
}

#[test]
fn en_la_convocatoria_la_duena_entra_en_su_ciudad_y_se_une_a_defender() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let plaza = e.plaza;
    let dueno = otro(&mut e, "bea2", DEFENSOR);
    let columna = e.n.estado.ejercito_de_heroe(dueno).unwrap();
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.tipo = militar::columna::TipoColumna::Personal;
    let puerta = e.n.estado().asentamientos[&plaza].posicion;
    e.n.estado.ejercitos.get_mut(&columna).unwrap().posicion = puerta;
    let (_, batalla) = abrir_asalto(&mut e);
    e.ok("bea2", Comando::EntrarEnAsentamiento { asentamiento: plaza, heroe: dueno });
    e.ok("bea2", Comando::UnirseABatalla { heroe: dueno, batalla, lado: None, escuadras: vec![] });
    assert_eq!(e.n.batalla(batalla).unwrap().lado_de(dueno), Some(combate::resolucion::Lado::Defensor));
}

#[test]
fn quien_cambio_de_faccion_despues_de_plantarse_no_entra_en_ningun_bando() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let tim = otro(&mut e, "tim", ATACANTE);
    let (cerco, batalla) = abrir_asalto(&mut e);
    e.ok("tim", Comando::EntrarEnCerco { cerco, heroe: tim });
    let salidas = [(tim, e.n.ahora() + 1)].into();
    let facciones: Vec<_> = e.n.estado.politica.facciones.iter().cloned().collect();
    e.n.estado.politica.facciones = politica::faccion::Facciones::desde(facciones, salidas);
    let r = e.pedir("tim", Comando::UnirseABatalla { heroe: tim, batalla, lado: None, escuadras: vec![] });
    assert_eq!(codigo(&r), CERCO_RECIEN_LLEGADO);
}

#[test]
fn con_numeros_atacan_los_del_campamento_sin_unirse_y_ganar_abre_la_eleccion() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let (cerco, batalla) = abrir_asalto(&mut e);
    let en = e.n.cerco(cerco).unwrap().cita.unwrap().en;
    e.n.avanzar_hasta(en - 1);
    assert_eq!(e.n.batalla(batalla).unwrap().estado, EstadoBatalla::Convocando, "no se resuelve antes de la hora");
    let faccion = e.n.estado().asentamientos[&e.plaza].faccion;
    e.n.avanzar_hasta(en);
    assert_eq!(e.n.batalla(batalla).unwrap().estado, EstadoBatalla::Aplicada);
    let c = e.n.cerco(cerco).expect("con la elección pendiente sigue puesto");
    assert_eq!((c.batalla, c.eleccion.as_ref().map(|x| x.hasta)), (None, Some(en + 10 * MIN)));
    assert_eq!(e.n.estado().asentamientos[&e.plaza].faccion, faccion, "ganar ya no conquista: elige luego");
    assert_eq!(e.hechos("combate.asedio_conquista").len(), 1);
}

#[test]
fn nadie_en_el_campamento_a_la_hora_es_no_presentado() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let (cerco, _) = abrir_asalto(&mut e);
    let lider = e.lider;
    e.ok("leo", Comando::SalirDeCerco { cerco, heroe: lider });
    let en = e.n.cerco(cerco).unwrap().cita.unwrap().en;
    e.n.avanzar_hasta(en);
    assert!(e.n.cerco(cerco).is_none());
    let h = e.hechos("cerco.acabado");
    assert_eq!((h.len(), h[0].dato("motivo")), (1, Some(4)));
    assert!(e.hechos("combate.asedio_conquista").is_empty());
}

#[test]
fn en_unity_nadie_se_une_al_ataque_y_no_se_presenta() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    e.n.estado.reglas.batallas_en_unity = true;
    let (cerco, _) = abrir_asalto(&mut e);
    let en = e.n.cerco(cerco).unwrap().cita.unwrap().en;
    e.n.avanzar_hasta(en);
    let h = e.hechos("cerco.acabado");
    assert_eq!(h.first().and_then(|h| h.dato("motivo")), Some(4), "los del campamento que no se unen no cuentan");
}

fn en_unity(e: &mut Esc) -> (u64, u64) {
    e.n.estado.reglas.batallas_en_unity = true;
    preparar(e);
    let (cerco, batalla) = abrir_asalto(e);
    let lider = e.lider;
    e.ok("leo", Comando::UnirseABatalla { heroe: lider, batalla, lado: None, escuadras: vec![] });
    (cerco, batalla)
}

#[test]
fn si_ningun_servidor_la_coge_se_resuelve_con_numeros_al_vencer() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cerco, batalla) = en_unity(&mut e);
    let expira = e.n.batalla(batalla).unwrap().expira_en;
    e.n.avanzar_hasta(expira - 1);
    assert!(e.n.cerco(cerco).unwrap().eleccion.is_none());
    e.n.avanzar_hasta(expira);
    assert_eq!(e.n.batalla(batalla).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(e.n.cerco(cerco).unwrap().eleccion.is_some(), "con números el que está en el campamento gana");
}

#[test]
fn una_batalla_en_curso_que_se_agota_la_gana_el_defensor() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cerco, batalla) = en_unity(&mut e);
    let en = e.n.cerco(cerco).unwrap().cita.unwrap().en;
    e.n.avanzar_hasta(en);
    let t = e.n.ahora();
    let revision = e.n.batalla(batalla).unwrap().ticket.revision;
    let asignacion = combate::ciclo::Asignacion { intento: "a1".into(), servidor: String::new(), revision, instancia: Instancia { host: "h".into(), puerto: 1, protocolo: "udp".into() }, tokens: vec![] };
    for (id, c) in [("as", Comando::RegistrarAsignacion { batalla, asignacion }), ("in", Comando::ConfirmarInicio { batalla, intento: "a1".into(), revision })] {
        let r = e.n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, c));
        assert!(r.aceptada(), "{r:?}");
    }
    let expira = e.n.batalla(batalla).unwrap().expira_en;
    e.n.avanzar_hasta(expira);
    assert!(e.n.cerco(cerco).is_none(), "pierde el campamento");
    assert_eq!(e.hechos("cerco.acabado")[0].dato("motivo"), Some(3));
}

#[test]
fn el_nivel_5_se_juega_en_dos_dias_y_solo_la_segunda_decide() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    let lider = e.lider;
    let posicion = junto_a(&e, 3_000);
    let en = e.n.ahora() + 10 * MIN;
    let cerco = e.con_cerco(|c| {
        c.posicion = posicion;
        c.cita = Some(Cita { en, fase: 0, fases: 2, peso: 1 });
        c.almacen.insert(asentamiento::Recurso::Trigo, 100_000);
    });
    guerra(&mut e);
    e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    e.n.avanzar_hasta(en - 10 * MIN);
    let t = e.n.ahora();
    e.n.mirar_asaltos(e.plaza, t);
    let primera = e.n.cerco(cerco).unwrap().batalla.unwrap();
    assert_eq!(contexto(&e, primera).0, FaseDeAsalto::Murallas);
    e.n.avanzar_hasta(en);
    let c = e.n.cerco(cerco).unwrap();
    assert_eq!(c.cita.map(|x| (x.en, x.fase)), Some((en + 24 * HORA, 1)));
    assert!(c.eleccion.is_none(), "ganar las murallas no basta");
    assert_eq!(e.hechos("cerco.fase_ganada").len(), 1);
    e.n.avanzar_hasta(en + 24 * HORA - 5 * MIN);
    let segunda = e.n.cerco(cerco).unwrap().batalla.expect("la segunda convocatoria se abre sola");
    assert_eq!(contexto(&e, segunda).0, FaseDeAsalto::Interior);
    e.n.avanzar_hasta(en + 24 * HORA);
    assert!(e.n.cerco(cerco).unwrap().eleccion.is_some());
}

#[test]
fn con_numeros_una_brecha_debilita_la_muralla() {
    let m = con_mundo!();
    let multiplicador = |brecha: bool| {
        let mut e = montar(m);
        preparar(&mut e);
        amurallar(&mut e);
        if brecha {
            let plaza = e.plaza;
            let b = Brecha { id: 1, recinto: 1, desde: 0, celdas: 4, abierta_en: 0, cierra_en: None };
            e.n.estado.cercos.plazas.insert(plaza, PlazaCercada { brechas: vec![b], siguiente_brecha: 2, ultima_brecha_en: None, descanso: None });
        }
        let (cerco, _) = abrir_asalto(&mut e);
        let en = e.n.cerco(cerco).unwrap().cita.unwrap().en;
        e.n.avanzar_hasta(en);
        let h = e.hechos("combate.asedio_conquista").into_iter().chain(e.hechos("combate.asedio_resistido")).next().expect("hubo asalto");
        h.dato("multiplicadorMuralla").expect("lo lleva")
    };
    let (sin, con) = (multiplicador(false), multiplicador(true));
    assert!(con < sin, "con brecha {con}, sin brecha {sin}");
}

#[test]
fn retomar_se_bloquea_con_el_asalto_al_caer() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let en = e.n.ahora() + 30 * MIN;
    e.con_cerco(|c| c.cita = Some(Cita { en, fase: 0, fases: 1, peso: 1 }));
    let t = e.n.ahora();
    assert!(e.n.asalto_inminente(plaza, t));
    let h = otro(&mut e, "bea2", DEFENSOR);
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.tomada = Some(asentamiento::asentamiento::Tomada { desde: 0, suelo_poblacion: 0, nivel_reservado: 1 });
    let r = e.pedir("bea2", Comando::RecuperarEstructura { heroe: h, objetivo: ObjetivoAtaque::Asentamiento(plaza) });
    assert_eq!(codigo(&r), CERCO_ASALTO_INMINENTE);
}

#[test]
fn con_la_eleccion_pendiente_no_se_vuelve_a_convocar() {
    let m = con_mundo!();
    let mut e = montar(m);
    preparar(&mut e);
    guerra(&mut e);
    let t = e.n.ahora();
    let cerco = e.con_cerco(|c| {
        c.cita = Some(Cita { en: t, fase: 0, fases: 1, peso: 1 });
        c.eleccion = Some(crate::estado_cercos::Eleccion { hasta: t + 10 * MIN, columnas: vec![], lucharon: vec![] });
    });
    let plaza = e.plaza;
    e.n.mirar_asaltos(plaza, t);
    assert!(e.n.cerco(cerco).unwrap().batalla.is_none());
}

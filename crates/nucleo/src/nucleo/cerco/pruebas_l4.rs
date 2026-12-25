use super::pruebas::*;
use super::*;
use crate::comando::rechazos::*;
use crate::estado_cercos::Cita;
use crate::{Peticion, Resultado};
use asentamiento::asentamiento::Tomada;
use asentamiento::recintos::Recinto;
use asentamiento::Cargo;
use asentamiento::Recurso::{Madera, Oro, Piedra, Trigo};
use base::MS_POR_MINUTO;
use crate::ObjetivoAtaque;
use combate::ciclo::{Asignacion, Contexto, Instancia, Token};
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use combate::resolucion::Lado;
use militar::catalogo::Tropa;
use militar::escuadra::Escuadra;
use trazado::{Celda, CeldaMuro, ClaseCelda};

const HORA: Instante = 60 * MS_POR_MINUTO;
const DIA: Instante = 24 * HORA;

pub(super) fn amurallada(m: &super::pruebas::M, nivel: u8) -> Esc {
    let mut e = montar(m);
    if nivel > 0 {
        muralla(&mut e, nivel, 60, &[0]);
    }
    e
}

fn muralla(e: &mut Esc, nivel: u8, largo: i32, puertas: &[i32]) {
    let celdas: Vec<CeldaMuro> = (0..largo).map(|k| CeldaMuro { celda: Celda::new(k, 0), clase: if puertas.contains(&k) { ClaseCelda::Puerta } else { ClaseCelda::Muro } }).collect();
    let eco = &mut e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().economia;
    eco.recintos = vec![Recinto { id: 1, nivel, avance: largo - 1, celdas, red_de_puertas: vec![], tras_pieza: 0, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: Some(0), arrasado: false }];
}

fn guerra(e: &mut Esc) {
    e.pedir("admin", Comando::FijarRelacion { a: ATACANTE, b: DEFENSOR, relacion: Some(crate::Relacion::Guerra) });
}

fn cerco_abastecido(e: &mut Esc) -> u64 {
    guerra(e);
    e.con_cerco(|c| {
        c.primera_hora = c.plantado_en + 30 * DIA;
        c.almacen.insert(Madera, 1_000_000);
        c.almacen.insert(Trigo, 100_000);
    })
}

fn en(e: &mut Esc, t: Instante) {
    e.n.estado.ahora = t;
    let plaza = e.plaza;
    e.n.mirar_brechas(plaza, t);
    e.n.cerrar_version(t, false);
}

fn abiertas(e: &Esc) -> usize {
    e.n.brechas_abiertas(e.plaza).len()
}

fn madera(e: &Esc, cerco: u64) -> i64 {
    e.n.cerco(cerco).unwrap().almacen[&Madera]
}

fn codigo(r: &crate::Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn reparar(e: &mut Esc, cargo: Cargo, brecha: u32) -> crate::Respuesta {
    let asentamiento = e.plaza;
    e.pedir("admin", Comando::RepararBrecha { asentamiento, cargo, brecha })
}

fn repara_todo(e: &mut Esc) {
    for b in e.n.brechas_abiertas(e.plaza).into_iter().filter(|b| b.cierra_en.is_none()) {
        let r = reparar(e, Cargo::MaestroObras, b.id);
        assert!(r.aceptada(), "{r:?}");
    }
}

fn surtir(e: &mut Esc) {
    let a = &mut e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().economia.almacen;
    for r in [Madera, Piedra, Oro] {
        a.ampliar(r, 10_000_000);
        a.poner(r, 5_000_000);
    }
}

#[test]
fn sin_hacer_nada_llegan_varias_brechas_reparando_solo_la_ultima_y_ganando_salidas_ninguna() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    for (dia, n) in [(1, 1), (2, 2), (3, 3)] {
        en(&mut e, t0 + dia * DIA);
        assert_eq!(abiertas(&e), n, "día {dia}");
    }
    assert_eq!(madera(&e, cerco), 400_000, "200 por brecha");
    assert_eq!(e.hechos("cerco.brecha_abierta").len(), 3);
    let b = e.n.brechas_abiertas(e.plaza);
    assert!(b.iter().all(|b| b.celdas == 4 && b.desde >= 1 && b.desde + 4 <= 60), "sin la puerta: {b:?}");
    for (i, x) in b.iter().enumerate() {
        assert!(b[i + 1..].iter().all(|y| x.desde + 4 <= y.desde || y.desde + 4 <= x.desde), "no se solapan");
    }

    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    surtir(&mut e);
    cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    for dia in 1..=3 {
        en(&mut e, t0 + dia * DIA);
        assert_eq!(abiertas(&e), 1, "quien repara llega solo con la última, día {dia}");
        repara_todo(&mut e);
    }
    en(&mut e, t0 + 4 * DIA);
    assert_eq!(e.hechos("cerco.brecha_cerrada").len(), 3);

    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    for dia in 1..=3 {
        e.n.cerco_mut(cerco).unwrap().ultima_salida_ganada = Some(t0 + dia * DIA - HORA);
        en(&mut e, t0 + dia * DIA);
    }
    assert_eq!((abiertas(&e), madera(&e, cerco)), (0, 1_000_000));
}

#[test]
fn diez_cercos_abren_una_sola_brecha_al_dia_y_la_abre_el_primero_que_puede() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    let cercos: Vec<u64> = (0..10).map(|_| cerco_abastecido(&mut e)).collect();
    e.n.cerco_mut(cercos[0]).unwrap().almacen.insert(Madera, 199_999);
    let t0 = e.n.ahora();
    en(&mut e, t0 + DIA);
    en(&mut e, t0 + DIA + 23 * HORA);
    assert_eq!(abiertas(&e), 1);
    assert_eq!(cercos.iter().map(|&c| madera(&e, c)).filter(|&w| w < 1_000_000).collect::<Vec<_>>(), vec![199_999, 800_000]);
    en(&mut e, t0 + 2 * DIA);
    assert_eq!(abiertas(&e), 2);
}

#[test]
fn una_brecha_pide_un_dia_de_cerco_madera_viveres_sitio_y_como_mucho_tres_abiertas() {
    let m = con_mundo!();
    let montado = || {
        let mut e = montar(m);
        muralla(&mut e, 2, 60, &[0]);
        e
    };
    let mut e = montado();
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    en(&mut e, t0 + DIA - 1);
    assert_eq!(abiertas(&e), 0, "antes de 24 h");
    e.n.cerco_mut(cerco).unwrap().sin_viveres_desde = Some(t0);
    en(&mut e, t0 + DIA);
    assert_eq!(abiertas(&e), 0, "sin víveres");
    e.n.cerco_mut(cerco).unwrap().sin_viveres_desde = None;
    e.n.cerco_mut(cerco).unwrap().almacen.insert(Madera, 199_999);
    en(&mut e, t0 + DIA);
    assert_eq!(abiertas(&e), 0, "sin 200 de madera");
    e.n.cerco_mut(cerco).unwrap().almacen.insert(Madera, 2_000_000);
    e.n.cerco_mut(cerco).unwrap().ultima_salida_ganada = Some(t0 + DIA);
    en(&mut e, t0 + 2 * DIA - 1);
    assert_eq!(abiertas(&e), 0, "salida perdida hace menos de 24 h");
    for dia in 2..8 {
        en(&mut e, t0 + dia * DIA);
    }
    assert_eq!((abiertas(&e), madera(&e, cerco)), (3, 1_400_000), "tres abiertas como mucho");

    let mut e = montar(m);
    muralla(&mut e, 2, 7, &[3]);
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    en(&mut e, t0 + DIA);
    assert_eq!((abiertas(&e), madera(&e, cerco)), (0, 1_000_000), "sin cuatro celdas seguidas ni se abre ni se cobra");
}

#[test]
fn reparar_cuesta_sus_celdas_y_tarda_un_dia_con_cerco_y_lo_de_levantarlas_sin_el() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    en(&mut e, t0 + DIA);
    let brecha = e.n.brechas_abiertas(e.plaza)[0].id;
    let vacio = &mut e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().economia.almacen;
    for r in [Madera, Piedra, Oro] {
        vacio.poner(r, 0);
    }
    assert_eq!(codigo(&reparar(&mut e, Cargo::MaestroObras, brecha + 7)), CERCO_BRECHA_DESCONOCIDA);
    assert_eq!(codigo(&reparar(&mut e, Cargo::Tesorero, brecha)), MURALLAS_SIN_CARGO);
    assert_eq!(codigo(&reparar(&mut e, Cargo::MaestroObras, brecha)), CERCO_SIN_MATERIALES);
    surtir(&mut e);
    let antes = [Madera, Piedra, Oro].map(|r| e.n.estado().asentamientos[&e.plaza].economia.almacen.cantidad(r));
    let r = reparar(&mut e, Cargo::Gobernador, brecha);
    assert!(r.aceptada(), "{r:?}");
    let ahora = [Madera, Piedra, Oro].map(|r| e.n.estado().asentamientos[&e.plaza].economia.almacen.cantidad(r));
    assert_eq!([0, 1, 2].map(|i| antes[i] - ahora[i]), [100_000, 108_000, 80_000]);
    assert_eq!(e.n.brechas_abiertas(e.plaza)[0].cierra_en, Some(t0 + 2 * DIA));
    assert_eq!(codigo(&reparar(&mut e, Cargo::Gobernador, brecha)), CERCO_BRECHA_EN_OBRA);
    e.n.cerco_mut(cerco).unwrap().almacen.insert(Madera, 0);
    en(&mut e, t0 + 2 * DIA - 1);
    assert_eq!(abiertas(&e), 1);
    en(&mut e, t0 + 2 * DIA);
    assert_eq!(abiertas(&e), 0);

    e.n.cerco_mut(cerco).unwrap().almacen.insert(Madera, 500_000);
    en(&mut e, t0 + 3 * DIA);
    let brecha = e.n.brechas_abiertas(e.plaza)[0].id;
    let t = e.n.ahora();
    e.n.desmontar_cerco(t, cerco, 0);
    let r = reparar(&mut e, Cargo::MaestroObras, brecha);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.brechas_abiertas(e.plaza)[0].cierra_en, Some(t + 4 * 30 * MS_POR_MINUTO), "cuatro celdas de piedra a 30 min");
}

#[test]
fn una_brecha_y_la_puerta_abierta_restan_celdas_con_numeros_y_van_al_ticket() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 40, &[0]);
    let plaza = e.plaza;
    let entero = e.n.multiplicador_de_plaza(plaza);
    let cerco = cerco_abastecido(&mut e);
    let t0 = e.n.ahora();
    en(&mut e, t0 + DIA);
    assert_eq!(e.n.multiplicador_de_plaza(plaza), 1_000_000 + (entero - 1_000_000) * 36 / 40);
    assert!(!e.n.puerta_abierta(plaza));
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.orden.efectivo = -100_000;
    assert!(e.n.puerta_abierta(plaza));
    assert_eq!(e.n.multiplicador_de_plaza(plaza), 1_000_000 + (entero - 1_000_000) * 32 / 40);

    let b = e.n.brechas_abiertas(plaza)[0];
    let c = e.n.cerco(cerco).unwrap().clone();
    let ap = e.n.apertura_de_asalto(&c, t0 + DIA);
    let batalla = e.n.abrir_batalla(t0 + DIA, ap);
    let de_la_foto = crate::Estado::deserializar(&e.n.estado().serializar(), &e.n.estado().reglas, m.0.hash()).unwrap();
    for estado in [e.n.estado(), &de_la_foto] {
        assert_eq!(estado.batallas.batallas[&batalla].ticket.plaza.as_ref().unwrap().recintos[0].brechas, vec![(b.desde, 4)]);
    }

    let t = e.n.ahora();
    e.n.desmontar_cerco(t, cerco, 0);
    assert!(!e.n.puerta_abierta(plaza), "sin cerco no hay puerta abierta");
}

fn dar_tropa(e: &mut Esc, columna: u64, cuantos: i64) {
    let heroe = e.n.ejercito(columna).unwrap().columna.lider;
    let id = 90_000 + columna;
    let mr = e.n.estado.reglas.economia.militar.clone();
    let mut s = Escuadra::nueva(&mr, id, heroe, Tropa::MiliciaLanceros, cuantos, None, 0);
    s.cantidad = cuantos;
    s.contenedor = Contenedor::Ejercito(columna);
    e.n.estado.militar.heroes.get_mut(&heroe).unwrap().heroe.escuadras.push(s);
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.escuadras.push(id);
}

pub(super) fn sitiador(e: &mut Esc, cerco: u64) -> u64 {
    let posicion = e.n.cerco(cerco).unwrap().posicion;
    let columna = e.n.crear_ejercito(e.n.ahora(), "eva", DEFENSOR, posicion, 500, 100_000).unwrap();
    dar_tropa(e, columna, 40);
    e.n.ejercito(columna).unwrap().columna.lider
}

fn guarnicion(e: &mut Esc, cerco: u64, cuantos: i64) {
    let lider = e.lider;
    let mr = e.n.estado.reglas.economia.militar.clone();
    let mut s = Escuadra::nueva(&mr, 80_000, lider, Tropa::MiliciaLanceros, cuantos, None, 0);
    s.cantidad = cuantos;
    s.contenedor = Contenedor::Cerco(cerco);
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.escuadras.push(s);
}

pub(super) fn salida(e: &mut Esc, heroe: u64, cerco: u64) -> crate::Respuesta {
    e.pedir("eva", Comando::Atacar { heroe, objetivo: ObjetivoAtaque::Cerco(cerco), declara_guerra: true })
}

fn trigo(e: &Esc, cerco: u64) -> i64 {
    e.n.cerco(cerco).unwrap().almacen.get(&Trigo).copied().unwrap_or(0)
}

#[test]
fn la_guarnicion_del_campamento_que_pelea_una_salida_sin_su_heroe_le_da_cinco() {
    let m = con_mundo!();
    for en_unity in [false, true] {
        let mut e = montar(m);
        e.n.estado.reglas.batallas_en_unity = en_unity;
        muralla(&mut e, 2, 60, &[0]);
        let cerco = cerco_abastecido(&mut e);
        let (lider, plaza) = (e.lider, e.plaza);
        guarnicion(&mut e, cerco, 25);
        let h = &mut e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe;
        h.residencia = Some(militar::heroe::Residencia::Asentamiento(u32::try_from(plaza).unwrap()));
        h.presencia.ubicacion = Ubicacion::Mercenarios(0);
        let heroe = sitiador(&mut e, cerco);
        let r = salida(&mut e, heroe, cerco);
        assert!(r.aceptada(), "{r:?}");
        if en_unity {
            let id = e.n.batallas().next().expect("la guarnición pelea").id;
            jugar(&mut e, id, Lado::Defensor);
        }
        assert_eq!(e.n.participacion_en(plaza).and_then(|x| x.get(&lider)).copied(), Some(5), "unity {en_unity}");
    }
}

#[test]
fn una_salida_ganada_se_lleva_el_treinta_por_ciento_y_no_se_repite_en_un_dia() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    let cerco = cerco_abastecido(&mut e);
    let heroe = sitiador(&mut e, cerco);
    let r = salida(&mut e, heroe, cerco);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.batallas().count(), 0, "sin nadie que defienda no hay batalla");
    assert_eq!(trigo(&e, cerco), 70_000);
    let h = e.hechos("cerco.salida");
    assert_eq!((h.len(), h[0].dato("gana"), h[0].dato("viveres")), (1, Some(1), Some(30_000)));
    assert_eq!(e.n.estado().relacion(DEFENSOR, ATACANTE), Some(crate::Relacion::Guerra));
    assert_eq!(codigo(&salida(&mut e, heroe, cerco)), CERCO_SALIDA_RECIENTE);
    let t0 = e.n.cerco(cerco).unwrap().desde;
    en(&mut e, t0 + DIA - 1);
    assert_eq!(abiertas(&e), 0);
    e.n.estado.ahora = t0 + DIA;
    let r = salida(&mut e, heroe, cerco);
    assert!(r.aceptada(), "{r:?}");
}

#[test]
fn la_salida_espera_a_la_cita_y_al_asalto_y_quien_la_pierde_no_se_lleva_nada() {
    let m = con_mundo!();
    let mut e = montar(m);
    let cerco = cerco_abastecido(&mut e);
    let heroe = sitiador(&mut e, cerco);
    let en_una_hora = e.n.ahora() + HORA;
    e.n.cerco_mut(cerco).unwrap().cita = Some(Cita { en: en_una_hora, fase: 0, fases: 1, peso: 1 });
    assert_eq!(codigo(&salida(&mut e, heroe, cerco)), CERCO_ASALTO_INMINENTE);
    e.n.cerco_mut(cerco).unwrap().batalla = Some(1);
    assert_eq!(codigo(&salida(&mut e, heroe, cerco)), CERCO_EN_ASALTO);
    let c = e.n.cerco_mut(cerco).unwrap();
    (c.batalla, c.cita) = (None, None);
    guarnicion(&mut e, cerco, 400);
    let r = salida(&mut e, heroe, cerco);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!((trigo(&e, cerco) >= 100_000, e.n.cerco(cerco).unwrap().ultima_salida_ganada), (true, None));
    let h = e.hechos("cerco.salida");
    assert_eq!((h[0].dato("gana"), h[0].dato("viveres")), (Some(0), Some(0)));
}

pub(super) fn jugar(e: &mut Esc, id: u64, ganador: Lado) {
    let t = e.n.ahora();
    let b = e.n.batalla(id).unwrap();
    let (revision, humanos): (u32, Vec<u64>) = (b.ticket.revision, b.heroes_que_combaten().collect());
    let tokens = humanos.iter().filter(|&&h| b.participante(h).is_some_and(|p| p.controlador == militar::heroe::Controlador::Humano)).map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: i64::MAX / 2 }).collect();
    let a = Asignacion { intento: "a1".into(), servidor: "x".into(), revision, instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() }, tokens };
    let res = ResultadoDeBatalla {
        resultado_id: format!("res-{id}"),
        revision,
        intento: "a1".into(),
        inicio: 1_000,
        fin: 61_000,
        ganador,
        razon: Razon::ObjetivosCapturados,
        objetivos: if matches!(b.ticket.contexto, Contexto::Caravana { .. } | Contexto::SaqueoCaravana { .. }) { vec![] } else { vec![("bandera".into(), Some(ganador))] },
        por_escuadra: b.escuadras_de().map(|e| ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos, muertos: 0 }).collect(),
        por_heroe: humanos.iter().map(|&h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    };
    for (k, c) in [Comando::RegistrarAsignacion { batalla: id, asignacion: a }, Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }, Comando::AplicarResultado { batalla: id, resultado: res }].into_iter().enumerate() {
        let r = e.n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", &format!("s{id}-{k}"), c));
        assert!(r.aceptada(), "{r:?}");
    }
}

#[test]
fn con_servidores_la_salida_es_una_batalla_y_su_resultado_reparte_los_viveres() {
    let m = con_mundo!();
    for (ganador, queda) in [(Lado::Atacante, 70_000), (Lado::Defensor, 100_000)] {
        let mut e = montar(m);
        e.n.estado.reglas.batallas_en_unity = true;
        let cerco = cerco_abastecido(&mut e);
        guarnicion(&mut e, cerco, 20);
        let heroe = sitiador(&mut e, cerco);
        let r = salida(&mut e, heroe, cerco);
        assert!(r.aceptada(), "{r:?}");
        let id = e.n.batallas().next().expect("abre batalla").id;
        let b = e.n.batalla(id).unwrap();
        assert!(matches!(b.ticket.contexto, Contexto::Cerco { cerco: x, .. } if x == cerco));
        assert_eq!((b.bloqueo.cerco, b.ticket.defensor.sin_heroe.len()), (Some(cerco), 1));
        jugar(&mut e, id, ganador);
        assert_eq!(trigo(&e, cerco), queda, "{ganador:?}");
        assert_eq!(e.n.cerco(cerco).unwrap().ultima_salida_ganada.is_some(), ganador == Lado::Atacante);
        assert_eq!(e.hechos("cerco.salida").len(), 1);
        assert_eq!(e.n.clasificacion_de_cerco(cerco, true).iter().any(|(h, f)| *h == heroe && f.puntos == 10), ganador == Lado::Atacante, "{ganador:?}");
    }
}

fn en_colapso(e: &mut Esc) {
    let a = e.n.estado.asentamientos.get_mut(&e.plaza).unwrap();
    a.protegida_hasta = None;
    a.economia.orden.efectivo = -100_000;
}

fn levantamiento(e: &mut Esc, t: Instante) -> Option<Instante> {
    e.n.estado.ahora = t;
    let plaza = e.plaza;
    e.n.sincronizar_levantamiento(plaza, t);
    e.n.estado.combate.levantamientos.get(&plaza).and_then(|d| d.batalla_en)
}

#[test]
fn con_cerco_no_se_convoca_un_levantamiento_y_el_convocado_antes_solo_espera_al_asalto() {
    let m = con_mundo!();
    let mut e = montar(m);
    en_colapso(&mut e);
    guerra(&mut e);
    let t0 = e.n.ahora();
    e.con_cerco(|_| {});
    assert_eq!(levantamiento(&mut e, t0), None, "con el cerco puesto no se convoca");

    let mut e = montar(m);
    en_colapso(&mut e);
    guerra(&mut e);
    let t0 = e.n.ahora();
    let en = levantamiento(&mut e, t0).expect("sin cerco se convoca");
    let cerco = e.con_cerco(|c| c.cita = Some(Cita { en: en + HORA / 2, fase: 0, fases: 1, peso: 1 }));
    assert_eq!(levantamiento(&mut e, en), Some(en), "el convocado antes sigue, pero espera al asalto");
    assert_eq!(e.n.batallas().count(), 0);
    let asentamiento = e.plaza;
    let h = e.n.heroes().find(|h| h.cuenta == "bea").unwrap().heroe.id;
    e.n.estado.militar.heroes.get_mut(&h).unwrap().heroe.presencia.ubicacion = Ubicacion::Asentamiento(u32::try_from(asentamiento).unwrap());
    assert_eq!(codigo(&e.pedir("bea", Comando::SofocarLevantamiento { heroe: h, asentamiento })), CERCO_ASALTO_INMINENTE);
    e.n.cerco_mut(cerco).unwrap().cita = None;
    levantamiento(&mut e, en);
    assert_ne!(e.n.estado.combate.levantamientos.get(&asentamiento).and_then(|d| d.batalla_en), Some(en), "sin asalto a la vista, estalla");
}

#[test]
fn con_el_asalto_inminente_la_plaza_tomada_no_se_retoma() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let posicion = e.n.estado().asentamientos[&plaza].posicion;
    let columna = e.n.crear_ejercito(e.n.ahora(), "eva", DEFENSOR, posicion, 500, 100_000).unwrap();
    dar_tropa(&mut e, columna, 40);
    let heroe = e.n.ejercito(columna).unwrap().columna.lider;
    guerra(&mut e);
    let t = e.n.ahora();
    let a = e.n.estado.asentamientos.get_mut(&plaza).unwrap();
    a.economia.tomada = Some(Tomada { desde: t, suelo_poblacion: 0, nivel_reservado: 1 });
    e.con_cerco(|c| c.cita = Some(Cita { en: t + HORA / 2, fase: 0, fases: 1, peso: 1 }));
    let r = e.pedir("eva", Comando::RecuperarEstructura { heroe, objetivo: ObjetivoAtaque::Asentamiento(plaza) });
    assert_eq!(codigo(&r), CERCO_ASALTO_INMINENTE);
}

#[test]
fn la_brecha_no_exige_trigo_en_el_almacen_solo_no_estar_sin_viveres() {
    let m = con_mundo!();
    for (viveres, brechas) in [(100_000, 1), (0, 0)] {
        let mut e = montar(m);
        muralla(&mut e, 2, 60, &[0]);
        let cerco = cerco_abastecido(&mut e);
        let c = e.n.cerco_mut(cerco).unwrap();
        c.almacen.remove(&Trigo);
        c.dotacion = (100, 1);
        let lider = e.lider;
        e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
        let columna = e.n.heroe(lider).unwrap().columna.unwrap();
        let t = e.n.ahora() + DIA;
        let v = &mut e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.viveres;
        *v = base::Ritmo { valor_en_t0: viveres, t0: t, ..*v };
        e.n.estado.ahora = t;
        let plaza = e.plaza;
        e.n.alimentar_cercos(plaza, t);
        assert_eq!(e.n.cerco(cerco).unwrap().sin_viveres_desde.is_none(), viveres > 0);
        en(&mut e, t);
        assert_eq!(abiertas(&e), brechas, "víveres en las columnas: {viveres}");
    }
}

#[test]
fn en_una_salida_defiende_el_campamento_quien_este_dentro() {
    let m = con_mundo!();
    for en_unity in [false, true] {
        let mut e = montar(m);
        e.n.estado.reglas.batallas_en_unity = en_unity;
        let cerco = cerco_abastecido(&mut e);
        let lider = e.lider;
        let columna = e.n.heroe(lider).unwrap().columna.unwrap();
        dar_tropa(&mut e, columna, 400);
        e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
        assert!(e.n.guarnicion_de_jugadores_de_cerco(cerco).is_empty());
        let heroe = sitiador(&mut e, cerco);
        let r = salida(&mut e, heroe, cerco);
        assert!(r.aceptada(), "{r:?}");
        if en_unity {
            let id = e.n.batallas().next().expect("con alguien dentro hay batalla").id;
            e.ok("leo", Comando::UnirseABatalla { heroe: lider, batalla: id, lado: None, escuadras: vec![] });
            let b = e.n.batalla(id).unwrap();
            assert!(b.heroes_que_combaten().any(|h| h == lider));
        } else {
            let h = e.hechos("cerco.salida");
            assert_eq!((h[0].dato("gana"), h[0].dato("viveres")), (Some(0), Some(0)));
        }
    }
}

#[test]
fn la_cronica_de_un_cerco_nombra_primero_a_la_atacante_aunque_su_numero_sea_mayor() {
    let m = con_mundo!();
    let mut e = montar(m);
    muralla(&mut e, 2, 60, &[0]);
    guerra(&mut e);
    let cerco = e.con_cerco(|c| {
        (c.atacante, c.defensor) = (DEFENSOR, ATACANTE);
        c.primera_hora = c.plantado_en + 30 * DIA;
        c.almacen.insert(Madera, 1_000_000);
        c.almacen.insert(Trigo, 100_000);
    });
    let c = e.n.cerco(cerco).expect("existe").clone();
    let t = e.n.ahora() + DIA;
    en(&mut e, t);
    let avisos = ["cerco.plantado", "cerco.turno_cerrado", "cerco.asalto_convocado", "cerco.asalto_aplazado", "cerco.eleccion", "cerco.acabado"];
    for codigo in avisos {
        e.n.avisar_de_cerco(t, codigo, &c, vec![]);
    }
    e.n.cerrar_version(t, false);
    let esperado = crate::estado::Dato::Lista([DEFENSOR, ATACANTE].map(|f| crate::estado::Dato::Texto(crate::proyeccion::ids::faccion(f))).to_vec());
    let entradas = e.hechos("cronica.entrada");
    for tipo in avisos.iter().copied().chain(["cerco.brecha_abierta"]) {
        let suya = |x: &&crate::EventoNucleo| x.valores.contains(&("tipo", crate::estado::Dato::Texto(tipo.into())));
        let facciones: Vec<_> = entradas.iter().filter(suya).map(|x| x.valores.iter().find(|v| v.0 == "faccionIds").map(|v| &v.1)).collect();
        assert!(!facciones.is_empty() && facciones.iter().all(|&f| f == Some(&esperado)), "{tipo}: {facciones:?}");
    }
}

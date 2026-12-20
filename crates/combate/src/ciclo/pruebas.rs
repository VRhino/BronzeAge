use super::*;
use crate::resolucion::apoyo::r;
use crate::resultado::{Razon, ResultadoEscuadra, ResultadoHeroe};
use base::MS_POR_MINUTO;

const MIN: i64 = MS_POR_MINUTO;
const ASEDIO: Contexto = Contexto::Asedio { asentamiento: 9 };
const SAQUEO: Contexto = Contexto::SaqueoCaravana { campamento: 3, nivel: 2, caravanas: Vec::new(), punto: Punto { x: 0, y: 0 }, modalidad: Modalidad::Disputa };
const INTENTO: Contexto = Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Atalaya(4), nivel: 1, nivel_plaza: 3, gravedad: 2, punto: Punto { x: 0, y: 0 } };
const RECUPERAR: Contexto = Contexto::ContraRebeldes { estructura: EstructuraOcupable::Atalaya(4), nivel: 1, nivel_plaza: 3, gravedad: 2, punto: Punto { x: 0, y: 0 }, recuperacion: true };
const CONTRA_REBELDES: Contexto = Contexto::ContraRebeldes { estructura: EstructuraOcupable::Atalaya(4), nivel: 1, nivel_plaza: 3, gravedad: 2, punto: Punto { x: 0, y: 0 }, recuperacion: false };
const CAMPAL: Contexto = Contexto::CampoAbierto { punto: Punto { x: 0, y: 0 }, solitarios: false };

fn part(heroe: HeroeId, controlador: Controlador, escuadras: &[(EscuadraId, i64)]) -> Participante {
    Participante {
        heroe,
        faccion: Some(heroe as u32),
        controlador,
        escuadras: escuadras.iter().map(|&(id, efectivos)| EscuadraEnBatalla { dueno: Some(heroe), ..EscuadraEnBatalla::sin_dueno(id, Tropa::MiliciaLanceros, efectivos) }).collect(),
    }
}

/// Atacante: héroe 1 (humano, escuadra 10 de 25). Defensor: héroe 2 (bot, escuadra 20 de 25) y una escuadra sin dueño (30, 13).
fn ticket(contexto: Contexto) -> Ticket {
    Ticket::nuevo(
        r(),
        contexto,
        BandoDeTicket::nuevo(Some(1), vec![part(1, Controlador::Humano, &[(10, 25)])], vec![]),
        BandoDeTicket::nuevo(Some(2), vec![part(2, Controlador::Bot, &[(20, 25)])], vec![EscuadraEnBatalla::sin_dueno(30, Tropa::MiliciaLanceros, 13)]),
    )
}

fn batalla(contexto: Contexto) -> Batalla {
    Batalla::abrir(r(), 1, 1, Punto::default(), ticket(contexto), Bloqueo { ejercitos: vec![100, 200], caravanas: vec![5], asentamiento: Some(9), ..Default::default() }, 1_000)
}

fn asignacion(intento: &str, servidor: &str, revision: u32, tokens: &[HeroeId]) -> Asignacion {
    Asignacion {
        intento: intento.into(),
        servidor: servidor.into(),
        revision,
        instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() },
        tokens: tokens.iter().map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: 99 }).collect(),
    }
}

/// Una batalla asignada y en curso.
fn en_curso(contexto: Contexto) -> Batalla {
    let convocatoria = contexto.tiene_convocatoria();
    let mut b = batalla(contexto);
    let t = if convocatoria { 1_000 + 30_000 } else { 1_000 };
    b.registrar_asignacion(r(), t, asignacion("a1", "srv", 0, &[1])).unwrap();
    b.confirmar_inicio(r(), t + 10, "a1", "srv", 0).unwrap();
    b
}

/// Un resultado válido para `b`: todos sobreviven menos 5 por escuadra; gana el atacante.
fn resultado(b: &Batalla) -> Resultado {
    Resultado {
        resultado_id: "res-1".into(),
        revision: b.ticket.revision,
        intento: "a1".into(),
        inicio: 10_000,
        fin: 70_000,
        ganador: Lado::Atacante,
        razon: Razon::ObjetivosCapturados,
        objetivos: vec![("bandera".into(), Some(Lado::Atacante))],
        por_escuadra: b
            .escuadras_de()
            .map(|e| ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos - 5, muertos: 5 })
            .collect(),
        por_heroe: b.heroes_que_combaten().map(|h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    }
}

#[test]
fn la_bandera_del_tesoro_es_el_objetivo_tesoro_capturado_por_el_atacante() {
    let b = en_curso(Contexto::Asedio { asentamiento: 3 });
    let con = |objetivos: Vec<(String, Option<Lado>)>| Resultado { objetivos, ..resultado(&b) }.bandera_del_tesoro();
    assert!(!con(vec![("bandera".into(), Some(Lado::Atacante))]), "la bandera final no es la del Tesoro");
    assert!(con(vec![("bandera".into(), Some(Lado::Defensor)), ("tesoro".into(), Some(Lado::Atacante))]));
    assert!(!con(vec![("tesoro".into(), Some(Lado::Defensor))]) && !con(vec![("tesoro".into(), None)]), "en manos del defensor o de nadie no se toma");
}

#[test]
fn el_contexto_decide_capacidad_duracion_y_convocatoria() {
    let r = r();
    let p = Punto::default();
    let asedio_like = [
        ASEDIO,
        Contexto::Avanzada { avanzada: 1, etapa: Etapa::Fuerte, punto: p },
        Contexto::Caravana { caravanas: vec![CaravanaEnBatalla { id: 1, carros: 3, lado: crate::resolucion::Lado::Defensor, clase: crate::ciclo::ClaseCaravana::Comercial }], punto: p, modalidad: Modalidad::Disputa },
    ];
    let resto = [
        CAMPAL,
        Contexto::CampoAbierto { punto: p, solitarios: true },
        Contexto::CampamentoBandidos { campamento: 1, punto: p },
        Contexto::SaqueoPueblo { pueblo: 1, punto: p },
    ];
    for c in asedio_like {
        assert_eq!((c.capacidad(r), c.duracion(r)), (15, 30 * MIN));
    }
    for c in resto {
        assert_eq!((c.capacidad(r), c.duracion(r)), (5, 15 * MIN), "{c:?}: también el saqueo de un pueblo");
        assert!(!c.tiene_convocatoria());
    }
    assert!(ASEDIO.tiene_convocatoria());
    // El saqueo de una caravana: cinco por bando, 15 minutos y convocatoria (Orden_Publico §7.6).
    assert_eq!((SAQUEO.capacidad(r), SAQUEO.duracion(r)), (5, 15 * MIN));
    assert!(SAQUEO.tiene_convocatoria());
    // El intento de ocupación, igual: cinco por bando, 15 minutos y convocatoria (Orden_Publico §8.3).
    assert_eq!((INTENTO.capacidad(r), INTENTO.duracion(r)), (5, 15 * MIN));
    assert!(INTENTO.tiene_convocatoria());
    // «Recuperar»: lo mismo, con convocatoria; el ataque de un enemigo a la estructura ocupada, sin ella, como el de un pueblo.
    assert_eq!((RECUPERAR.capacidad(r), RECUPERAR.duracion(r)), (5, 15 * MIN));
    assert!(RECUPERAR.tiene_convocatoria() && !CONTRA_REBELDES.tiene_convocatoria());
    // El levantamiento popular: capacidad y duración de asedio, con convocatoria (Orden_Publico §9.3).
    let levantamiento = Contexto::Levantamiento { asentamiento: 1, nivel_plaza: 2, gravedad: 4, campamentos: vec![1], punto: p };
    assert_eq!((levantamiento.capacidad(r), levantamiento.duracion(r)), (15, 30 * MIN));
    assert!(levantamiento.tiene_convocatoria());
    // La retoma de una plaza tomada, como un asedio: quince por bando, 30 minutos y convocatoria (Orden_Publico §10.5).
    let retoma = Contexto::Retoma { asentamiento: 1, nivel_plaza: 2, punto: p };
    assert_eq!((retoma.capacidad(r), retoma.duracion(r)), (15, 30 * MIN));
    assert!(retoma.tiene_convocatoria());
}

#[test]
fn abrir_congela_el_ticket_y_fija_el_plazo_de_asignacion() {
    let b = batalla(CAMPAL);
    assert_eq!((b.estado, b.ticket.revision, b.convocatoria_hasta), (EstadoBatalla::Convocando, 0, None));
    assert_eq!(b.expira_en, 1_000 + 5 * MIN);
    assert_eq!((b.ticket.atacante.capacidad, b.ticket.defensor.capacidad, b.ticket.duracion_maxima), (5, 5, 15 * MIN));
    let a = batalla(ASEDIO);
    assert_eq!(a.convocatoria_hasta, Some(1_000 + 30_000));
    assert_eq!(a.expira_en, 1_000 + 30_000 + 5 * MIN, "el plazo de asignación corre desde el fin de la convocatoria");
    assert_eq!((a.ticket.atacante.capacidad, a.ticket.duracion_maxima), (15, 30 * MIN));
}

#[test]
fn el_ticket_no_se_recorta_por_capacidad_al_abrir() {
    let muchos: Vec<Participante> = (1..=7).map(|h| part(h, Controlador::Humano, &[])).collect();
    let t = Ticket::nuevo(r(), CAMPAL, BandoDeTicket::nuevo(Some(1), muchos, vec![]), BandoDeTicket::nuevo(None, vec![], vec![]));
    assert_eq!((t.atacante.participantes.len(), t.atacante.capacidad), (7, 5), "los que sobran esperan en la cola de Unity");
}

#[test]
fn solo_una_convocando_fuera_de_convocatoria_se_ofrece_al_servidor_de_batalla() {
    let a = batalla(ASEDIO);
    assert!(!a.pendiente_de_asignar(1_000 + 29_999));
    assert!(a.pendiente_de_asignar(1_000 + 30_000));
    assert!(!a.pendiente_de_asignar(a.expira_en), "ni una vencida");
    assert!(batalla(CAMPAL).pendiente_de_asignar(1_000));
}

#[test]
fn el_candado_es_de_las_escuadras_con_dueno() {
    let b = batalla(CAMPAL);
    assert_eq!(b.escuadras_con_candado(), vec![10, 20], "la 30, sin dueño (bandidos, carreteros), no se bloquea");
    assert_eq!(b.escuadras_de().count(), 3);
    assert_eq!(b.heroes_que_combaten().collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!((b.lado_de(1), b.lado_de(2), b.lado_de(9)), (Some(Lado::Atacante), Some(Lado::Defensor), None));
}

#[test]
fn vencer_cierra_sin_castigo_y_suelta_los_candados() {
    for estado in [0, 1, 2] {
        let mut b = if estado == 0 { batalla(CAMPAL) } else { en_curso(CAMPAL) };
        if estado == 1 {
            b.estado = EstadoBatalla::Asignada;
        }
        assert_eq!(b.vencer(b.expira_en - 1), None, "antes de su plazo no vence");
        assert_eq!(b.vencer(b.expira_en), Some(vec![10, 20]));
        assert_eq!((b.estado, b.cerrada_en), (EstadoBatalla::Fallida, Some(b.expira_en)));
        assert_eq!(b.vencer(b.expira_en + 1), None, "una cerrada no vuelve a vencer");
        assert!(!b.activa(b.expira_en - 1), "cerrada ya no está activa");
    }
}

#[test]
fn una_vencida_deja_de_ser_activa_aunque_su_evento_no_haya_pasado() {
    let b = batalla(CAMPAL);
    assert!(b.activa(b.expira_en - 1) && !b.activa(b.expira_en));
    assert_eq!(candados_vencidos(&[b.clone()], b.expira_en - 1), Vec::<EscuadraId>::new());
    assert_eq!(candados_vencidos(&[b.clone()], b.expira_en), vec![10, 20]);
    assert_eq!(b.estado, EstadoBatalla::Convocando, "no se cierra: eso es del evento");
    let mut cerrada = b.clone();
    cerrada.vencer(b.expira_en);
    assert!(candados_vencidos(&[cerrada], b.expira_en + 1).is_empty(), "una ya cerrada no vuelve a soltar");
}

#[test]
fn los_bloqueos_salen_solo_de_las_activas() {
    let mut otra = batalla(CAMPAL);
    otra.id = 2;
    otra.bloqueo = Bloqueo { ejercitos: vec![300], campamento: Some(4), pueblo: Some(6), avanzada: Some(8), ..Default::default() };
    otra.expira_en = 50;
    let b = batalla(ASEDIO);
    let bl = bloqueos_de(&[b.clone(), otra.clone()], 1_001);
    assert_eq!(bl.ejercitos, BTreeSet::from([100, 200]));
    assert_eq!((bl.caravanas, bl.asentamientos, bl.heroes), (BTreeSet::from([5]), BTreeSet::from([9]), BTreeSet::from([1, 2])));
    assert!(bl.campamentos.is_empty() && bl.pueblos.is_empty(), "la vencida no bloquea");
    otra.expira_en = 5_000;
    let bl = bloqueos_de(&[otra], 1_001);
    assert_eq!((bl.campamentos, bl.pueblos, bl.avanzadas), (BTreeSet::from([4]), BTreeSet::from([6]), BTreeSet::from([8])));
}

#[test]
fn quien_esta_dentro_de_la_plaza_asediada_tampoco_da_ordenes() {
    let bl = bloqueos_de(&[batalla(ASEDIO)], 1_001);
    assert!(bl.heroe_bloqueado(1, None), "combate");
    assert!(bl.heroe_bloqueado(77, Some(9)), "dentro de la plaza asediada");
    assert!(!bl.heroe_bloqueado(77, Some(3)));
    assert!(!bl.heroe_bloqueado(77, None));
}

#[test]
fn unirse_en_la_convocatoria_entra_en_el_ticket_sin_subir_la_revision() {
    let mut b = batalla(ASEDIO);
    let sec = b.unirse(1_010, Lado::Defensor, vec![part(3, Controlador::Humano, &[(40, 25)])], Some(300)).unwrap();
    assert!(sec.is_empty() && b.incorporaciones.is_empty());
    assert_eq!((b.ticket.defensor.participantes.len(), b.ticket.revision), (2, 0));
    assert!(b.bloqueo.ejercitos.contains(&300) && b.escuadras_con_candado().contains(&40));
    b.unirse(1_011, Lado::Defensor, vec![part(4, Controlador::Bot, &[])], Some(300)).unwrap();
    assert_eq!(b.bloqueo.ejercitos.iter().filter(|&&c| c == 300).count(), 1, "la columna no se duplica");
}

#[test]
fn sin_servidores_el_asedio_se_resuelve_con_numeros_al_acabar_la_convocatoria() {
    let mut b = batalla(ASEDIO);
    assert_eq!(b.resolver_con_numeros(1_000 + 30_000 - 1), None, "en la convocatoria, todavía no");
    let liberar = b.resolver_con_numeros(1_000 + 30_000).unwrap();
    assert_eq!(liberar, b.escuadras_con_candado(), "suelta todos los candados");
    assert_eq!((b.estado, b.cerrada_en, b.aplicada_en, b.resultado.is_none()), (EstadoBatalla::Aplicada, Some(31_000), Some(31_000), true));
    assert_eq!(b.resolver_con_numeros(31_001), None, "una vez");
    assert_eq!(batalla(CAMPAL).resolver_con_numeros(99_000), None, "solo lo que tiene convocatoria");
}

/// Los bandidos de un saqueo no tienen héroes y el defensor es solo `part(3)`, humano, con una escuadra.
fn saqueo_con_un_humano(contexto: Contexto) -> Batalla {
    let ticket = Ticket::nuevo(r(), contexto, BandoDeTicket::nuevo(None, vec![], vec![]), BandoDeTicket::nuevo(Some(2), vec![part(3, Controlador::Humano, &[(40, 25)])], vec![]));
    Batalla::abrir(r(), 1, 0, Punto::default(), ticket, Bloqueo::default(), 1_000)
}

#[test]
fn un_saqueo_tiene_convocatoria_de_30_s_y_quien_se_une_y_se_baja_no_lo_cancela() {
    let mut b = saqueo_con_un_humano(SAQUEO);
    assert_eq!((b.convocatoria_hasta, b.expira_en), (Some(1_000 + 30_000), 1_000 + 30_000 + 5 * MIN));
    let sec = b.unirse(1_010, Lado::Defensor, vec![part(4, Controlador::Humano, &[(41, 25)])], Some(300)).unwrap();
    assert!(sec.is_empty() && b.ticket.defensor.participantes.len() == 2, "en la convocatoria entra en el ticket");
    // Se bajan los dos humanos: un asedio se cancela sin castigo, un saqueo sigue en pie (si no, bastaría unirse y bajarse para salvar a la caravana).
    for h in [3, 4] {
        assert!(!b.bajarse(r(), 1_020, h).unwrap().cancelada);
    }
    assert_eq!((b.estado, b.humanos()), (EstadoBatalla::Convocando, 0));
    let mut a = saqueo_con_un_humano(ASEDIO);
    assert!(a.bajarse(r(), 1_020, 3).unwrap().cancelada, "el asedio sí se cancela");
}

#[test]
fn un_intento_de_ocupacion_no_se_cancela_aunque_se_bajen_todos_los_humanos_y_si_se_agota_el_tiempo_queda_aplicado() {
    let mut b = saqueo_con_un_humano(INTENTO);
    assert_eq!((b.convocatoria_hasta, b.expira_en), (Some(1_000 + 30_000), 1_000 + 30_000 + 5 * MIN));
    assert!(!b.bajarse(r(), 1_020, 3).unwrap().cancelada);
    assert_eq!((b.estado, b.humanos()), (EstadoBatalla::Convocando, 0));
    assert_eq!(b.agotar_el_tiempo(b.expira_en), Some(vec![]));
    assert_eq!(b.estado, EstadoBatalla::Aplicada);
}

#[test]
fn si_se_agota_el_tiempo_de_un_saqueo_queda_aplicada_sin_resultado_y_suelta_los_candados() {
    for estado in [EstadoBatalla::Convocando, EstadoBatalla::EnCurso] {
        let mut b = saqueo_con_un_humano(SAQUEO);
        b.estado = estado;
        assert_eq!(b.agotar_el_tiempo(b.expira_en - 1), None, "antes de su plazo no");
        assert_eq!(b.agotar_el_tiempo(b.expira_en), Some(vec![40]));
        assert_eq!((b.estado, b.aplicada_en, b.resultado.is_none()), (EstadoBatalla::Aplicada, Some(b.expira_en), true));
        assert_eq!(b.agotar_el_tiempo(b.expira_en + 1), None, "una vez");
    }
}

#[test]
fn quien_se_une_desde_dentro_sin_columna_no_aparta_ninguna() {
    let mut b = batalla(ASEDIO);
    let columnas = b.bloqueo.ejercitos.clone();
    b.unirse(1_010, Lado::Defensor, vec![part(3, Controlador::Humano, &[(40, 25)])], None).unwrap();
    assert_eq!(b.bloqueo.ejercitos, columnas, "un residente dentro de su plaza no tiene columna que apartar");
    assert!(b.escuadras_con_candado().contains(&40) && b.lado_de(3) == Some(Lado::Defensor));
}

#[test]
fn unirse_despues_es_una_incorporacion_con_secuencia_y_el_ticket_no_cambia() {
    let mut b = batalla(CAMPAL);
    let antes = b.ticket.clone();
    let s1 = b.unirse(2_000, Lado::Atacante, vec![part(3, Controlador::Humano, &[(40, 25)]), part(4, Controlador::Humano, &[])], Some(300)).unwrap();
    let s2 = b.unirse(2_001, Lado::Atacante, vec![part(5, Controlador::Bot, &[])], Some(301)).unwrap();
    assert_eq!((s1, s2), (vec![1, 2], vec![3]));
    assert_eq!(b.ticket, antes, "ni cambia ni sube de revisión");
    assert_eq!(b.incorporaciones.iter().map(|i| (i.secuencia, i.lado, i.participante.heroe)).collect::<Vec<_>>(), vec![(1, Lado::Atacante, 3), (2, Lado::Atacante, 4), (3, Lado::Atacante, 5)]);
    assert_eq!(b.lado_de(5), Some(Lado::Atacante));
    assert!(b.escuadras_con_candado().contains(&40));
}

#[test]
fn un_bando_lleno_no_admite_a_nadie_y_la_cola_es_solo_de_los_del_principio() {
    let mut b = batalla(CAMPAL); // 1 atacante dentro, capacidad 5
    b.unirse(2_000, Lado::Atacante, (3..=6).map(|h| part(h, Controlador::Bot, &[])).collect(), Some(300)).unwrap();
    assert_eq!(b.unirse(2_001, Lado::Atacante, vec![part(7, Controlador::Bot, &[])], Some(301)), Err(ErrorBatalla::LadoLleno));
    assert!(!b.bloqueo.ejercitos.contains(&301), "rechazado no bloquea nada");
    assert!(b.unirse(2_001, Lado::Defensor, vec![part(7, Controlador::Bot, &[])], Some(301)).is_ok(), "el otro bando tiene sitio");
}

#[test]
fn un_heroe_no_entra_dos_veces() {
    let mut b = batalla(CAMPAL);
    assert_eq!(b.unirse(2_000, Lado::Defensor, vec![part(1, Controlador::Bot, &[])], Some(300)), Err(ErrorBatalla::YaCombate(1)), "ya combate en el otro bando");
    assert_eq!(b.unirse(2_000, Lado::Atacante, vec![part(3, Controlador::Bot, &[]), part(3, Controlador::Bot, &[])], Some(300)), Err(ErrorBatalla::YaCombate(3)), "repetido en la misma columna");
    assert!(b.incorporaciones.is_empty() && !b.bloqueo.ejercitos.contains(&300));
}

#[test]
fn no_se_une_a_una_cerrada_ni_vencida_ni_quien_ya_salio() {
    let mut b = batalla(CAMPAL);
    assert_eq!(b.unirse(b.expira_en, Lado::Atacante, vec![part(3, Controlador::Bot, &[])], Some(300)), Err(ErrorBatalla::NoActiva));
    b.salidas.push(Salida { heroe: 3, motivo: MotivoSalida::NoConectado, derrotado: false, en: 1 });
    assert_eq!(b.unirse(2_000, Lado::Atacante, vec![part(3, Controlador::Bot, &[])], Some(300)), Err(ErrorBatalla::YaSalio(3)));
}

#[test]
fn la_asignacion_pasa_a_asignada_con_el_plazo_de_inicio_y_repetirla_no_cambia_nada() {
    let mut b = batalla(CAMPAL);
    let a = asignacion("a1", "srv", 0, &[1]);
    assert_eq!(b.registrar_asignacion(r(), 2_000, a.clone()), Ok(Efecto::Aplicado(())));
    assert_eq!((b.estado, b.expira_en), (EstadoBatalla::Asignada, 2_000 + 5 * MIN));
    let foto = b.clone();
    assert_eq!(b.registrar_asignacion(r(), 3_000, a), Ok(Efecto::SinCambios));
    assert_eq!(b, foto, "sin cambios de verdad");
    assert_eq!(b.registrar_asignacion(r(), 3_000, asignacion("a2", "srv", 0, &[1])), Err(ErrorBatalla::YaAsignada), "otro intento");
    assert_eq!(b.registrar_asignacion(r(), 3_000, asignacion("a1", "otro", 0, &[1])), Err(ErrorBatalla::YaAsignada), "otro servidor: gana el primero");
}

#[test]
fn la_asignacion_exige_fuera_de_convocatoria_revision_vigente_y_tokens_de_humanos_de_la_batalla() {
    let mut a = batalla(ASEDIO);
    assert_eq!(a.registrar_asignacion(r(), 1_010, asignacion("a1", "srv", 0, &[1])), Err(ErrorBatalla::EnConvocatoria));
    let mut b = batalla(CAMPAL);
    assert_eq!(b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 1, &[1])), Err(ErrorBatalla::RevisionVieja));
    assert_eq!(b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[2])), Err(ErrorBatalla::TokenInvalido(2)), "los bots no se conectan");
    assert_eq!(b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[1, 9])), Err(ErrorBatalla::TokenInvalido(9)), "ni quien no combate");
    assert_eq!(b.estado, EstadoBatalla::Convocando, "un rechazo no cambia nada");
    assert_eq!(b.registrar_asignacion(r(), b.expira_en, asignacion("a1", "srv", 0, &[1])), Err(ErrorBatalla::NoActiva));
}

#[test]
fn el_inicio_lo_confirma_solo_el_servidor_de_la_asignacion_y_fija_el_plazo_de_la_partida() {
    let mut b = batalla(CAMPAL);
    assert_eq!(b.confirmar_inicio(r(), 2_000, "a1", "srv", 0), Err(ErrorBatalla::ServidorAjeno), "sin asignación");
    b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[1])).unwrap();
    assert_eq!(b.confirmar_inicio(r(), 2_100, "a1", "otro", 0), Err(ErrorBatalla::ServidorAjeno));
    assert_eq!(b.confirmar_inicio(r(), 2_100, "a9", "srv", 0), Err(ErrorBatalla::ServidorAjeno));
    assert_eq!(b.confirmar_inicio(r(), 2_100, "a1", "srv", 3), Err(ErrorBatalla::RevisionVieja));
    assert_eq!(b.confirmar_inicio(r(), 2_100, "a1", "srv", 0), Ok(Efecto::Aplicado(())));
    assert_eq!((b.estado, b.iniciada_en, b.expira_en), (EstadoBatalla::EnCurso, Some(2_100), 2_100 + 15 * MIN + 5 * MIN), "duración máxima + margen");
    assert_eq!(b.confirmar_inicio(r(), 2_200, "a1", "srv", 0), Ok(Efecto::SinCambios));
}

#[test]
fn un_asedio_dura_30_minutos_mas_el_margen() {
    let b = en_curso(ASEDIO);
    assert_eq!(b.expira_en, b.iniciada_en.unwrap() + 30 * MIN + 5 * MIN);
}

#[test]
fn un_token_nuevo_del_mismo_heroe_sustituye_al_anterior() {
    let mut b = en_curso(CAMPAL);
    b.unirse(3_000, Lado::Atacante, vec![part(3, Controlador::Humano, &[])], Some(300)).unwrap();
    let nuevo = |h, t: &str| Token { heroe: h, token: t.into(), expira_en: 1 };
    b.registrar_tokens(3_001, "a1", "srv", vec![nuevo(3, "x"), nuevo(1, "y")]).unwrap();
    let toks = &b.asignacion.as_ref().unwrap().tokens;
    assert_eq!(toks.len(), 2);
    assert_eq!(toks.iter().find(|t| t.heroe == 1).unwrap().token, "y");
    assert_eq!(b.registrar_tokens(3_002, "a1", "srv", vec![nuevo(2, "bot")]), Err(ErrorBatalla::TokenInvalido(2)));
    assert_eq!(b.registrar_tokens(3_002, "a1", "otro", vec![]), Err(ErrorBatalla::ServidorAjeno));
    let mut sin_asignar = batalla(CAMPAL);
    assert_eq!(sin_asignar.registrar_tokens(2_000, "a1", "srv", vec![]), Err(ErrorBatalla::ServidorAjeno));
}

fn salida(heroe: HeroeId, motivo: MotivoSalida, derrotado: bool, escuadras: &[(EscuadraId, i64, i64)], revision: u32) -> SalidaBatalla {
    SalidaBatalla {
        intento: "a1".into(),
        revision,
        heroe,
        motivo,
        derrotado,
        escuadras: escuadras.iter().map(|&(escuadra, supervivientes, muertos)| EscuadraDeSalida { escuadra, supervivientes, muertos }).collect(),
    }
}

fn asignada_con_tres() -> Batalla {
    let mut b = batalla(CAMPAL);
    b.unirse(1_500, Lado::Atacante, vec![part(3, Controlador::Humano, &[(40, 25)])], Some(300)).unwrap();
    b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[1, 3])).unwrap();
    b
}

#[test]
fn no_conectado_antes_de_empezar_sube_la_revision_reabre_y_no_castiga() {
    let mut b = asignada_con_tres();
    let Ok(Efecto::Aplicado(s)) = b.registrar_salida(r(), 2_500, "srv", salida(3, MotivoSalida::NoConectado, false, &[], 0)) else { panic!() };
    assert_eq!((s.liberar.clone(), s.herido, s.cancelada, s.reabierta), (vec![40], false, false, true));
    assert!(s.bajas.is_empty(), "sus escuadras quedan intactas");
    assert_eq!((b.estado, b.ticket.revision, b.asignacion.is_none(), b.expira_en), (EstadoBatalla::Convocando, 1, true, 2_500 + 5 * MIN));
    assert!(b.participante(3).is_none() && b.incorporaciones.is_empty(), "su participación se quita y no entra nadie en su lugar");
    assert!(!b.escuadras_con_candado().contains(&40));
    // Repetir la salida de quien ya salió no cambia nada, aunque la revisión y la asignación ya no sean las del mensaje.
    let foto = b.clone();
    assert_eq!(b.registrar_salida(r(), 2_600, "srv", salida(3, MotivoSalida::NoConectado, false, &[], 0)), Ok(Efecto::SinCambios));
    assert_eq!(b, foto);
}

#[test]
fn la_asignacion_vieja_deja_de_valer_tras_una_salida_previa() {
    let mut b = asignada_con_tres();
    b.registrar_salida(r(), 2_500, "srv", salida(3, MotivoSalida::NoConectado, false, &[], 0)).unwrap();
    assert_eq!(b.confirmar_inicio(r(), 2_600, "a1", "srv", 0), Err(ErrorBatalla::ServidorAjeno));
    assert_eq!(b.registrar_asignacion(r(), 2_600, asignacion("a1", "srv", 0, &[1])), Err(ErrorBatalla::RevisionVieja), "la revisión vigente es la 1");
    assert!(b.registrar_asignacion(r(), 2_600, asignacion("a2", "srv", 1, &[1])).is_ok());
}

#[test]
fn si_no_queda_ningun_humano_o_el_atacante_se_queda_sin_heroes_se_cancela_sin_castigo() {
    let mut b = batalla(CAMPAL);
    b.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[1])).unwrap();
    let Ok(Efecto::Aplicado(s)) = b.registrar_salida(r(), 2_100, "srv", salida(1, MotivoSalida::NoConectado, false, &[], 0)) else { panic!() };
    assert!(s.cancelada && !s.reabierta && !s.herido);
    assert_eq!((b.estado, b.cerrada_en), (EstadoBatalla::Cancelada, Some(2_100)));
    assert_eq!(s.liberar, vec![20, 10], "todos los candados");

    // Con humanos en el otro bando pero sin ningún héroe atacante tampoco sigue.
    let mut c = Batalla::abrir(
        r(),
        2,
        1,
        Punto::default(),
        Ticket::nuevo(r(), CAMPAL, BandoDeTicket::nuevo(Some(1), vec![part(1, Controlador::Humano, &[(10, 25)])], vec![]), BandoDeTicket::nuevo(Some(2), vec![part(2, Controlador::Humano, &[])], vec![])),
        Bloqueo::default(),
        1_000,
    );
    c.registrar_asignacion(r(), 2_000, asignacion("a1", "srv", 0, &[1, 2])).unwrap();
    let Ok(Efecto::Aplicado(s)) = c.registrar_salida(r(), 2_100, "srv", salida(1, MotivoSalida::NoConectado, false, &[], 0)) else { panic!() };
    assert!(s.cancelada, "queda un humano, pero el atacante se quedó sin héroes");
}

#[test]
fn eliminado_en_curso_aplica_las_bajas_hiere_si_derrotado_y_no_toca_el_ticket() {
    let mut b = en_curso(CAMPAL);
    b.unirse(3_000, Lado::Atacante, vec![part(3, Controlador::Humano, &[(40, 25)])], Some(300)).unwrap();
    let ticket = b.ticket.clone();
    let Ok(Efecto::Aplicado(s)) = b.registrar_salida(r(), 4_000, "srv", salida(3, MotivoSalida::Eliminado, true, &[(40, 9, 16)], 0)) else { panic!() };
    assert_eq!((s.bajas, s.liberar, s.herido, s.cancelada, s.reabierta), (vec![(40, 9)], vec![40], true, false, false));
    assert_eq!((b.estado, b.ticket == ticket), (EstadoBatalla::EnCurso, true));
    assert!(b.salio(3) && b.participante(3).is_none());
    assert_eq!(b.salidas[0], Salida { heroe: 3, motivo: MotivoSalida::Eliminado, derrotado: true, en: 4_000 });
    // El resultado final ya no lo repite: ni su héroe ni sus escuadras.
    let res = resultado(&b);
    assert!(res.por_heroe.iter().all(|h| h.heroe != 3) && res.por_escuadra.iter().all(|e| e.escuadra != 40));
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
}

#[test]
fn una_salida_con_escuadras_ajenas_repetidas_o_que_no_cierran_se_rechaza_sin_cambios() {
    let mut b = en_curso(CAMPAL);
    let foto = b.clone();
    for escuadras in [&[(20, 20, 5)][..], &[(10, 10, 15), (10, 10, 15)], &[(10, 10, 14)], &[(10, -1, 26)]] {
        assert_eq!(b.registrar_salida(r(), 4_000, "srv", salida(1, MotivoSalida::Abandono, false, escuadras, 0)), Err(ErrorBatalla::SalidaInvalida), "{escuadras:?}");
    }
    assert_eq!(b, foto);
}

#[test]
fn una_salida_en_curso_que_omite_una_escuadra_autorizada_se_rechaza_entera() {
    let mut b = en_curso(CAMPAL);
    b.unirse(3_000, Lado::Atacante, vec![part(3, Controlador::Humano, &[(40, 25), (41, 10)])], Some(300)).unwrap();
    let foto = b.clone();
    for escuadras in [&[][..], &[(40, 20, 5)], &[(41, 10, 0)]] {
        assert_eq!(b.registrar_salida(r(), 4_000, "srv", salida(3, MotivoSalida::Eliminado, true, escuadras, 0)), Err(ErrorBatalla::SalidaIncompleta), "{escuadras:?}");
    }
    assert_eq!(b, foto, "nada cambia");
    let Ok(Efecto::Aplicado(s)) = b.registrar_salida(r(), 4_000, "srv", salida(3, MotivoSalida::Eliminado, true, &[(41, 10, 0), (40, 20, 5)], 0)) else { panic!() };
    assert_eq!(s.bajas, vec![(41, 10), (40, 20)], "con todas, en cualquier orden");
}

#[test]
fn el_motivo_tiene_que_corresponder_al_estado_y_el_heroe_combatir() {
    let mut asignada = asignada_con_tres();
    assert_eq!(asignada.registrar_salida(r(), 2_100, "srv", salida(3, MotivoSalida::Eliminado, true, &[], 0)), Err(ErrorBatalla::EstadoInvalido), "eliminado solo con la partida en curso");
    let mut curso = en_curso(CAMPAL);
    assert_eq!(curso.registrar_salida(r(), 4_000, "srv", salida(1, MotivoSalida::NoConectado, false, &[], 0)), Err(ErrorBatalla::EstadoInvalido), "no_conectado solo antes de empezar");
    assert_eq!(curso.registrar_salida(r(), 4_000, "srv", salida(9, MotivoSalida::Abandono, false, &[], 0)), Err(ErrorBatalla::NoCombate(9)));
    assert_eq!(curso.registrar_salida(r(), 4_000, "otro", salida(1, MotivoSalida::Abandono, false, &[], 0)), Err(ErrorBatalla::ServidorAjeno));
    assert_eq!(curso.registrar_salida(r(), 4_000, "srv", salida(1, MotivoSalida::Abandono, false, &[], 7)), Err(ErrorBatalla::RevisionVieja));
}

#[test]
fn si_sale_quien_la_inicio_pasa_al_primer_atacante_que_queda() {
    let mut b = en_curso(CAMPAL);
    b.unirse(3_000, Lado::Atacante, vec![part(3, Controlador::Humano, &[]), part(4, Controlador::Bot, &[])], Some(300)).unwrap();
    b.registrar_salida(r(), 4_000, "srv", salida(1, MotivoSalida::Desconexion, false, &[(10, 25, 0)], 0)).unwrap();
    assert_eq!(b.iniciada_por, 3);
    b.registrar_salida(r(), 4_001, "srv", salida(2, MotivoSalida::Abandono, false, &[(20, 25, 0)], 0)).unwrap();
    assert_eq!(b.iniciada_por, 3, "si sale otro, no cambia");
}

#[test]
fn quien_la_inicio_la_cancela_antes_de_empezar_y_suelta_los_candados() {
    let mut b = batalla(ASEDIO);
    assert_eq!(b.cancelar(1_010, 2), Err(ErrorBatalla::NoPuedeCancelar), "solo quien la inició");
    assert_eq!(b.cancelar(1_010, 1), Ok(vec![10, 20]));
    assert_eq!((b.estado, b.cerrada_en), (EstadoBatalla::Cancelada, Some(1_010)));
    assert_eq!(b.cancelar(1_011, 1), Err(ErrorBatalla::NoActiva));
    let mut curso = en_curso(CAMPAL);
    assert_eq!(curso.cancelar(4_000, 1), Err(ErrorBatalla::NoPuedeCancelar), "empezada la partida, ya no");
    let mut asignada = asignada_con_tres();
    assert!(asignada.cancelar(2_100, 1).is_ok(), "asignada todavía se puede");
}

#[test]
fn un_resultado_valido_se_aplica_en_una_mutacion_y_devuelve_los_efectos() {
    let mut b = en_curso(CAMPAL);
    let res = resultado(&b);
    let Ok(Efecto::Aplicado(e)) = b.aplicar_resultado(5_000, "srv", res.clone()) else { panic!() };
    assert_eq!((b.estado, b.aplicada_en, b.cerrada_en, b.resultado.as_ref()), (EstadoBatalla::Aplicada, Some(5_000), Some(5_000), Some(&res)));
    assert_eq!(e.ganador, Lado::Atacante);
    assert_eq!(e.heridos, vec![2], "sin `derrotado`, el bando perdedor");
    assert_eq!(e.soltar, vec![10, 20]);
    let por_id = |id| e.escuadras.iter().find(|x| x.escuadra == id).unwrap();
    assert_eq!((por_id(10).cantidad, por_id(30).cantidad), (20, 8), "la sin dueño también viene");
    assert_eq!((por_id(10).victoria, por_id(20).victoria, por_id(30).victoria), (Some(true), Some(false), Some(false)), "la experiencia según gane su bando, también a la sin héroe");
    assert_eq!(e.heroes.iter().map(|h| (h.heroe, h.victoria)).collect::<Vec<_>>(), vec![(1, Some(true)), (2, Some(false))]);
}

#[test]
fn quien_no_participo_no_gana_experiencia_ni_sus_escuadras() {
    let mut b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    res.por_heroe[1].participo = false;
    let Ok(Efecto::Aplicado(e)) = b.aplicar_resultado(5_000, "srv", res) else { panic!() };
    let por_id = |id| e.escuadras.iter().find(|x| x.escuadra == id).unwrap();
    assert_eq!((por_id(20).cantidad, por_id(20).victoria, por_id(30).victoria), (20, None, Some(false)), "sus bajas sí; la guarnición sin héroe entró igual");
    assert_eq!(e.heroes.iter().map(|h| (h.heroe, h.victoria)).collect::<Vec<_>>(), vec![(1, Some(true)), (2, None)]);
}

#[test]
fn el_herido_sale_de_derrotado_y_no_del_bando() {
    let mut b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    res.por_heroe[0].derrotado = Some(true); // gana el atacante, pero Unity lo da por derrotado
    res.por_heroe[1].derrotado = Some(false); // pierde el defensor, pero explícitamente no
    let Ok(Efecto::Aplicado(e)) = b.aplicar_resultado(5_000, "srv", res) else { panic!() };
    assert_eq!(e.heridos, vec![1]);
}

#[test]
fn repetir_el_mismo_resultado_no_cambia_nada_y_otro_distinto_se_rechaza() {
    let mut b = en_curso(CAMPAL);
    let res = resultado(&b);
    b.aplicar_resultado(5_000, "srv", res.clone()).unwrap();
    let foto = b.clone();
    assert_eq!(b.aplicar_resultado(9_000, "srv", res.clone()), Ok(Efecto::SinCambios));
    assert_eq!(b, foto);
    let mut otro = res;
    otro.resultado_id = "res-2".into();
    assert_eq!(b.aplicar_resultado(9_000, "srv", otro), Err(ErrorBatalla::OtroResultado));
    assert_eq!(b, foto);
}

#[test]
fn sobre_una_cancelada_fallida_o_sin_empezar_se_rechaza_y_una_vencida_en_curso_tambien() {
    let res = resultado(&en_curso(CAMPAL));
    let mut cancelada = batalla(CAMPAL);
    cancelada.cancelar(1_100, 1).unwrap();
    assert_eq!(cancelada.aplicar_resultado(1_200, "srv", res.clone()), Err(ErrorBatalla::EstadoInvalido));
    assert_eq!(batalla(CAMPAL).aplicar_resultado(1_200, "srv", res.clone()), Err(ErrorBatalla::EstadoInvalido), "convocando");
    let mut b = en_curso(CAMPAL);
    let tarde = b.expira_en;
    assert_eq!(b.aplicar_resultado(tarde, "srv", res), Err(ErrorBatalla::NoActiva), "fuera de plazo");
    assert_eq!(b.estado, EstadoBatalla::EnCurso);
}

fn rechazo(modifica: impl FnOnce(&mut Resultado)) -> ErrorResultado {
    let b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    modifica(&mut res);
    b.validar_resultado("srv", &res).unwrap_err()
}

#[test]
fn el_checklist_rechaza_cada_fallo_y_nunca_aplica_a_medias() {
    use ErrorResultado::*;
    assert_eq!(rechazo(|r| r.intento = "otro".into()), AsignacionNoVigente);
    assert_eq!(rechazo(|r| r.revision = 4), AsignacionNoVigente);
    assert_eq!(rechazo(|r| r.por_escuadra[0].muertos = -1), Forma);
    assert_eq!(rechazo(|r| r.por_escuadra[1] = r.por_escuadra[0].clone()), IdRepetido);
    assert_eq!(rechazo(|r| r.por_heroe[1] = r.por_heroe[0].clone()), IdRepetido);
    assert_eq!(rechazo(|r| drop(r.por_escuadra.pop())), EscuadrasIncompletas);
    assert_eq!(rechazo(|r| r.por_escuadra[0].escuadra = 99), EscuadrasIncompletas);
    assert_eq!(rechazo(|r| { r.por_heroe.pop(); }), HeroesIncompletos);
    assert_eq!(rechazo(|r| r.por_escuadra[0].supervivientes_al_cierre += 1), EscuadraNoCierra(10));
    assert_eq!(rechazo(|r| r.por_escuadra[0].desplegados = 26), EscuadraNoCierra(10));
    assert_eq!(rechazo(|r| r.razon = Razon::TiempoAgotado), TiempoAgotadoSinDefensor);
    assert_eq!(rechazo(|r| r.fin = r.inicio), Duracion);
    assert_eq!(rechazo(|r| r.fin = r.inicio + 15 * MIN + 1), Duracion);
    // Unos instantes extremos no desbordan la resta (revisión del 2026-11-29, hallazgo 105): se rechazan.
    assert_eq!(rechazo(|r| (r.inicio, r.fin) = (i64::MIN, 1)), Duracion);
}

#[test]
fn una_batalla_de_caravana_admite_15_por_bando_y_dura_hasta_30_minutos() {
    let b = en_caravana();
    assert_eq!((b.ticket.atacante.capacidad, b.ticket.defensor.capacidad, b.ticket.duracion_maxima), (15, 15, 30 * MIN));
    let mut res = resultado_caravana(&b);
    res.razon = Razon::TiempoAgotado;
    res.empate = true;
    res.fin = res.inicio + 30 * MIN;
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
    res.fin += 1;
    assert_eq!(b.validar_resultado("srv", &res), Err(ErrorResultado::Duracion));
}

#[test]
fn el_tiempo_agotado_lo_gana_el_defensor_y_la_duracion_maxima_es_valida() {
    let b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    res.razon = Razon::TiempoAgotado;
    res.ganador = Lado::Defensor;
    res.fin = res.inicio + 15 * MIN;
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
    let efectos = b.efectos_del_resultado(&res);
    assert_eq!(efectos.heridos, vec![1], "pierde el atacante");
}

/// Dos caravanas en juego: la 1 con 3 carros y la 7 con 2.
fn en_caravana() -> Batalla {
    let c = |id, carros| CaravanaEnBatalla { id, carros, lado: Lado::Defensor, clase: crate::ciclo::ClaseCaravana::Comercial };
    en_curso(Contexto::Caravana { caravanas: vec![c(1, 3), c(7, 2)], punto: Punto::default(), modalidad: Modalidad::Disputa })
}

/// Un resultado válido de caravana: los 5 carros, `a` para el atacante y el resto para el defensor.
fn resultado_caravana(b: &Batalla) -> Resultado {
    let mut res = resultado(b);
    res.objetivos = ["car-1:0", "car-1:1", "car-1:2", "car-7:0", "car-7:1"].iter().enumerate().map(|(n, c)| (c.to_string(), Some(if n < 2 { Lado::Atacante } else { Lado::Defensor }))).collect();
    res
}

#[test]
fn en_caravana_cada_carro_del_ticket_va_una_vez_con_su_bando() {
    use ErrorResultado::*;
    let b = en_caravana();
    let res = resultado_caravana(&b);
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
    let carros = b.efectos_del_resultado(&res).carros;
    assert_eq!(carros, vec![(1, 0, Lado::Atacante), (1, 1, Lado::Atacante), (1, 2, Lado::Defensor), (7, 0, Lado::Defensor), (7, 1, Lado::Defensor)], "la posición 0 es de cada lista");
    let con = |m: &dyn Fn(&mut Resultado)| {
        let mut r = res.clone();
        m(&mut r);
        b.validar_resultado("srv", &r)
    };
    assert_eq!(con(&|r| drop(r.objetivos.pop())), Err(CarroSinNombrar("car-7:1".into())));
    assert_eq!(con(&|r| r.objetivos.clear()), Err(CarroSinNombrar("car-1:0".into())));
    assert_eq!(con(&|r| r.objetivos[0].1 = None), Err(CarroSinBando("car-1:0".into())));
    assert_eq!(con(&|r| r.objetivos[1] = r.objetivos[0].clone()), Err(CarroInexistente("car-1:0".into())), "repetido");
    for malo in ["car-1:3", "car-7:2", "car-9:0", "car-x:0", "car-1:x", "1:0", "car-1", "car-1:-1", "bandera", ""] {
        assert_eq!(con(&|r| r.objetivos.push((malo.into(), Some(Lado::Atacante)))), Err(CarroInexistente(malo.into())), "{malo:?}");
    }
    // Fuera de una batalla de caravana los objetivos no son carros.
    let campal = en_curso(CAMPAL);
    assert_eq!(campal.validar_resultado("srv", &resultado(&campal)), Ok(()));
    assert_eq!(campal.efectos_del_resultado(&resultado(&campal)).carros, vec![]);
}

#[test]
fn el_empate_solo_vale_en_caravana_con_tiempo_o_todos_asegurados() {
    use ErrorResultado::*;
    let b = en_caravana();
    for razon in [Razon::TiempoAgotado, Razon::TodosAsegurados] {
        let mut res = resultado_caravana(&b);
        (res.razon, res.empate) = (razon, true);
        assert_eq!(b.validar_resultado("srv", &res), Ok(()), "{razon:?}");
        let e = b.efectos_del_resultado(&res);
        assert!(e.empate && e.heridos.is_empty() && e.heroes.iter().all(|h| h.victoria == Some(true)) && e.escuadras.iter().all(|x| x.victoria != Some(false)), "nadie herido y 4 de experiencia para todos");
    }
    for razon in [Razon::ObjetivosCapturados, Razon::Aniquilacion, Razon::Rendicion] {
        let mut res = resultado_caravana(&b);
        (res.razon, res.empate) = (razon, true);
        assert_eq!(b.validar_resultado("srv", &res), Err(EmpateInvalido), "{razon:?}");
    }
    // Fuera de caravana, ni con tiempo agotado.
    let campal = en_curso(CAMPAL);
    let mut res = resultado(&campal);
    (res.razon, res.empate) = (Razon::TiempoAgotado, true);
    assert_eq!(campal.validar_resultado("srv", &res), Err(EmpateInvalido));
}

#[test]
fn todos_asegurados_pide_empate_y_en_caravana_el_tiempo_agotado_tambien() {
    use ErrorResultado::*;
    let b = en_caravana();
    for razon in [Razon::TodosAsegurados, Razon::TiempoAgotado] {
        let mut res = resultado_caravana(&b);
        res.razon = razon;
        res.ganador = Lado::Defensor;
        assert_eq!(b.validar_resultado("srv", &res), Err(RazonSinEmpate), "{razon:?}: no gana el defensor");
    }
    let campal = en_curso(CAMPAL);
    let mut res = resultado(&campal);
    res.razon = Razon::TodosAsegurados;
    assert_eq!(campal.validar_resultado("srv", &res), Err(RazonSinEmpate));
}

#[test]
fn la_ia_no_se_rinde() {
    // El defensor del banco de pruebas es un bot.
    let b = en_caravana();
    let mut res = resultado_caravana(&b);
    res.razon = Razon::Rendicion;
    assert_eq!(b.validar_resultado("srv", &res), Err(ErrorResultado::RendicionInvalida), "el defensor sin humanos no se rinde");
    res.razon = Razon::ObjetivosCapturados;
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
}

#[test]
fn la_rendicion_solo_vale_en_caravana_y_con_ganador() {
    let mut b = en_caravana();
    b.ticket.defensor.participantes[0].controlador = Controlador::Humano;
    let mut res = resultado_caravana(&b);
    res.razon = Razon::Rendicion;
    assert_eq!(b.validar_resultado("srv", &res), Ok(()));
    assert_eq!(b.efectos_del_resultado(&res).heridos, vec![2], "se rinde el defensor");
    let campal = en_curso(CAMPAL);
    let mut res = resultado(&campal);
    res.razon = Razon::Rendicion;
    assert_eq!(campal.validar_resultado("srv", &res), Err(ErrorResultado::RendicionInvalida));
}

#[test]
fn el_servidor_del_resultado_tiene_que_ser_el_de_la_asignacion() {
    let b = en_curso(CAMPAL);
    assert_eq!(b.validar_resultado("otro", &resultado(&b)), Err(ErrorResultado::AsignacionNoVigente));
}

#[test]
fn una_batalla_cerrada_se_retira_pasada_la_retencion() {
    let r = r();
    let mut b = batalla(CAMPAL);
    assert!(!b.retirable(r, i64::MAX), "una activa nunca");
    b.cancelar(2_000, 1).unwrap();
    assert!(!b.retirable(r, 2_000 + 60 * MIN - 1));
    assert!(b.retirable(r, 2_000 + 60 * MIN));
    let mut vieja = b.clone();
    vieja.cerrada_en = None;
    vieja.aplicada_en = Some(500);
    assert!(vieja.retirable(r, 500 + 60 * MIN), "sin cerradaEn cuenta aplicadaEn");
    vieja.aplicada_en = None;
    assert!(!vieja.retirable(r, vieja.expira_en + 60 * MIN - 1) && vieja.retirable(r, vieja.expira_en + 60 * MIN), "y en su defecto expiraEn");
}

#[test]
fn el_battle_id_es_un_uuid_determinista_del_game_id_y_el_contador() {
    assert_eq!(uuid_de_batalla("partida-1", 7), "ce4631ea-8538-59b0-0000-000000000007");
    assert_eq!(uuid_de_batalla("", 0), "811c9dc5-0100-0193-0000-000000000000");
    assert_eq!(uuid_de_batalla("partida-1", 7), uuid_de_batalla("partida-1", 7));
    let ids: BTreeSet<String> = (0..1000).map(|n| uuid_de_batalla("partida-1", n)).collect();
    assert_eq!(ids.len(), 1000, "el contador los distingue");
    assert_ne!(uuid_de_batalla("partida-1", 7), uuid_de_batalla("partida-2", 7));
    let u = uuid_de_batalla("x", u64::MAX);
    assert_eq!(u.len(), 36);
    assert_eq!(u.matches('-').count(), 4);
    assert!(u.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
}

/// Propiedad: sea cual sea la secuencia de mensajes, un rechazo no cambia nada, una cerrada no vuelve a cambiar, la revisión solo sube, nadie combate
/// dos veces y todo candado es de una escuadra de la batalla.
#[test]
fn ninguna_secuencia_de_mensajes_deja_la_batalla_incoherente() {
    use base::Rng;
    for semilla in 0..300 {
        let mut rng = Rng::nuevo(semilla);
        let mut b = batalla(if semilla % 2 == 0 { CAMPAL } else { ASEDIO });
        let mut ahora = 1_000;
        let mut intento = 0;
        for _ in 0..40 {
            ahora += rng.por_debajo(40_000) as i64;
            let antes = b.clone();
            let heroe = 1 + rng.por_debajo(8);
            let lado = if rng.por_debajo(2) == 0 { Lado::Atacante } else { Lado::Defensor };
            let revision = if rng.por_debajo(4) == 0 { 9 } else { b.ticket.revision };
            let cambio = match rng.por_debajo(9) {
                0 | 1 => b.unirse(ahora, lado, vec![part(heroe + 2, if heroe % 2 == 0 { Controlador::Humano } else { Controlador::Bot }, &[(100 + heroe, 25)])], Some(300 + heroe)).is_ok(),
                2 => {
                    intento += 1;
                    matches!(b.registrar_asignacion(r(), ahora, asignacion(&format!("a{intento}"), "srv", revision, &[1])), Ok(Efecto::Aplicado(_)))
                }
                3 => matches!(b.confirmar_inicio(r(), ahora, &format!("a{intento}"), "srv", revision), Ok(Efecto::Aplicado(_))),
                4 => {
                    let motivo = [MotivoSalida::NoConectado, MotivoSalida::Eliminado, MotivoSalida::Abandono][rng.por_debajo(3) as usize];
                    let escuadras = b.participante(heroe).map_or(vec![], |p| p.escuadras.iter().map(|e| EscuadraDeSalida { escuadra: e.id, supervivientes: e.efectivos, muertos: 0 }).collect());
                    matches!(b.registrar_salida(r(), ahora, "srv", SalidaBatalla { intento: format!("a{intento}"), revision, heroe, motivo, derrotado: false, escuadras }), Ok(Efecto::Aplicado(_)))
                }
                5 => b.cancelar(ahora, 1 + rng.por_debajo(3)).is_ok(),
                6 => b.vencer(ahora).is_some(),
                7 => {
                    let mut res = resultado(&b);
                    res.intento = format!("a{intento}");
                    matches!(b.aplicar_resultado(ahora, "srv", res), Ok(Efecto::Aplicado(_)))
                }
                _ => b.registrar_tokens(ahora, &format!("a{intento}"), "srv", vec![]).is_ok(),
            };
            if !cambio {
                assert_eq!(b, antes, "semilla {semilla}: un mensaje que no se aplica no puede cambiar nada");
            }
            if antes.cerrada() {
                assert_eq!(b, antes, "semilla {semilla}: una cerrada no cambia");
            }
            assert!(b.ticket.revision >= antes.ticket.revision && b.ticket.revision <= antes.ticket.revision + 1);
            let combatientes: Vec<HeroeId> = b.heroes_que_combaten().collect();
            assert_eq!(combatientes.iter().collect::<BTreeSet<_>>().len(), combatientes.len(), "semilla {semilla}: nadie combate dos veces");
            let escuadras: BTreeSet<EscuadraId> = b.escuadras_de().map(|e| e.id).collect();
            assert!(b.escuadras_con_candado().iter().all(|e| escuadras.contains(e)), "semilla {semilla}");
            assert!(b.ticket.atacante.participantes.len() + b.ticket.defensor.participantes.len() + b.incorporaciones.len() >= combatientes.len());
        }
    }
}

#[test]
fn recuperar_tiene_convocatoria_de_30_s_y_solo_quien_la_inicio_la_cancela() {
    let ticket = Ticket::nuevo(r(), RECUPERAR, BandoDeTicket::nuevo(Some(1), vec![part(3, Controlador::Humano, &[(40, 25)])], vec![]), BandoDeTicket::nuevo(None, vec![], vec![]));
    let abrir = || Batalla::abrir(r(), 1, 3, Punto::default(), ticket.clone(), Bloqueo::default(), 1_000);
    let b = abrir();
    assert_eq!((b.convocatoria_hasta, b.expira_en), (Some(1_000 + 30_000), 1_000 + 30_000 + 5 * MIN));
    assert_eq!(abrir().cancelar(1_500, 4), Err(ErrorBatalla::NoPuedeCancelar), "nadie más la cancela");
    let mut b = abrir();
    assert_eq!(b.cancelar(1_500, 3), Ok(vec![40]));
    assert_eq!(b.estado, EstadoBatalla::Cancelada);
}

#[test]
fn bat_01_las_bajas_no_superan_a_los_desplegados() {
    let b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    let mut aceptados = Vec::new();
    for (desplegados, muertos) in [(0, 0), (0, 25), (4, 5), (5, 5), (25, 25)] {
        let s = res.por_escuadra.iter_mut().find(|s| s.escuadra == 10).unwrap();
        (s.desplegados, s.muertos, s.supervivientes_al_cierre) = (desplegados, muertos, 25 - muertos);
        if b.validar_resultado("srv", &res).is_ok() {
            aceptados.push((desplegados, muertos));
        }
    }
    assert_eq!(aceptados, [(0, 0), (5, 5), (25, 25)]);
}

#[test]
fn bat_02_el_tesoro_no_puede_pertenecer_a_dos_bandos_en_ningun_orden() {
    for lado in [Lado::Atacante, Lado::Defensor] {
        let mut b = en_curso(ASEDIO);
        let mut res = resultado(&b);
        res.ganador = Lado::Defensor;
        res.objetivos = vec![("bandera".into(), Some(Lado::Defensor)), ("tesoro".into(), Some(lado))];
        assert!(b.validar_resultado("srv", &res).is_ok());
        res.objetivos.push(("tesoro".into(), Some(lado.otro())));
        let antes = b.clone();
        assert!(b.aplicar_resultado(80_000, "srv", res).is_err());
        assert_eq!(b, antes);
    }
}

#[test]
fn bat_03_sin_despliegue_no_hay_experiencia_con_o_sin_dueno() {
    let b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    for s in &mut res.por_escuadra {
        s.supervivientes_al_cierre += s.muertos;
        (s.muertos, s.desplegados) = (0, 0);
    }
    b.validar_resultado("srv", &res).unwrap();
    let efectos = b.efectos_del_resultado(&res);
    assert_eq!(efectos.escuadras.len(), 3);
    assert!(efectos.escuadras.iter().all(|s| s.victoria.is_none()), "{:?}", efectos.escuadras);
}

#[test]
fn bat_05_sobrevivir_y_ser_derrotado_son_independientes() {
    let b = en_curso(CAMPAL);
    for vivo in [true, false] {
        for derrotado in [true, false] {
            let mut res = resultado(&b);
            for h in &mut res.por_heroe {
                h.sobrevivio_al_cierre = vivo;
                h.derrotado = Some(derrotado);
            }
            b.validar_resultado("srv", &res).unwrap();
            assert_eq!(b.efectos_del_resultado(&res).heridos, if derrotado { vec![1, 2] } else { vec![] });
        }
    }
}

#[test]
fn bat_06_12_la_suma_imposible_se_rechaza_sin_aplicar_efectos() {
    let mut b = en_curso(CAMPAL);
    let antes = b.clone();
    let mut res = resultado(&b);
    res.por_escuadra[0].supervivientes_al_cierre = i64::MAX;
    assert!(b.aplicar_resultado(80_000, "srv", res).is_err());
    assert_eq!(b, antes);
}

#[test]
fn bat_07_la_asignacion_y_la_renovacion_tratan_igual_dos_tokens_del_mismo_heroe() {
    let mut a = asignacion("a1", "srv", 0, &[1, 1]);
    a.tokens[1].token = "nuevo".into();
    let mut inicial = batalla(CAMPAL);
    let mut activa = en_curso(CAMPAL);
    let alta = inicial.registrar_asignacion(r(), 2_000, a.clone()).is_ok();
    let renovacion = activa.registrar_tokens(2_000, "a1", "srv", a.tokens).is_ok();
    assert_eq!(alta, renovacion);
    if alta {
        assert_eq!(inicial.asignacion.unwrap().tokens, activa.asignacion.unwrap().tokens);
    }
}

#[test]
fn bat_08_repetir_intento_y_servidor_preserva_la_asignacion_original() {
    let mut b = batalla(CAMPAL);
    let mut a = asignacion("a1", "srv", 0, &[1]);
    b.registrar_asignacion(r(), 2_000, a.clone()).unwrap();
    let antes = b.clone();
    a.instancia.puerto += 1;
    a.revision += 1;
    a.tokens.clear();
    assert_eq!(b.registrar_asignacion(r(), 3_000, a), Ok(Efecto::SinCambios));
    assert_eq!(antes, b);
}

#[test]
fn bat_09_el_ganador_de_relleno_no_altera_los_efectos_del_empate() {
    let b = en_caravana();
    let efectos = |ganador| {
        let mut res = resultado_caravana(&b);
        (res.razon, res.empate, res.ganador) = (Razon::TiempoAgotado, true, ganador);
        b.validar_resultado("srv", &res).unwrap();
        let e = b.efectos_del_resultado(&res);
        assert!(e.empate);
        (e.heridos, e.heroes, e.escuadras, e.carros, e.soltar)
    };
    assert_eq!(efectos(Lado::Atacante), efectos(Lado::Defensor));
}

#[test]
fn bat_10_reordenar_filas_no_es_una_repeticion_identica() {
    let mut b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    b.aplicar_resultado(80_000, "srv", res.clone()).unwrap();
    let antes = b.clone();
    res.por_escuadra.reverse();
    assert_eq!(b.aplicar_resultado(81_000, "srv", res), Err(ErrorBatalla::OtroResultado));
    assert_eq!(antes, b);
}

#[test]
fn bat_12_un_carro_omitido_no_llega_al_calculo_de_efectos() {
    let mut b = en_caravana();
    let antes = b.clone();
    let mut res = resultado_caravana(&b);
    res.objetivos.pop();
    assert!(matches!(b.aplicar_resultado(80_000, "srv", res), Err(ErrorBatalla::Resultado(ErrorResultado::CarroSinNombrar(_)))));
    assert_eq!(antes, b);
}

#[test]
fn bat_13_el_resto_va_al_primer_carro_con_hueco() {
    use crate::botin::{repartir_botin, CarroDeColumna};
    use asentamiento::Recurso::Trigo;
    let carro = CarroDeColumna { carga: Default::default(), capacidad: 2 * base::UNIDAD };
    let mut carros = [carro.clone(), carro];
    let perdido = repartir_botin(&mut carros, &[(Trigo, 3 * base::UNIDAD)].into());
    assert!(perdido.is_empty());
    assert_eq!(carros.map(|c| c.carga[&Trigo]), [2 * base::UNIDAD, base::UNIDAD]);
}

#[test]
fn bat_03_un_soldado_desplegado_basta_para_ganar_experiencia() {
    let b = en_curso(CAMPAL);
    let mut res = resultado(&b);
    for s in &mut res.por_escuadra {
        s.supervivientes_al_cierre += s.muertos;
        (s.muertos, s.desplegados) = (0, 1);
    }
    b.validar_resultado("srv", &res).unwrap();
    let efectos = b.efectos_del_resultado(&res);
    assert_eq!(efectos.escuadras.len(), 3);
    for s in efectos.escuadras {
        assert_eq!(s.victoria, Some(s.escuadra == 10));
    }
}

#[test]
fn bat_04_sin_participacion_no_hay_herida_ni_por_bando_ni_por_derrota_explicita() {
    let b = en_curso(CAMPAL);
    let mut casos = Vec::new();
    for derrotado in [Some(false), None, Some(true)] {
        let mut res = resultado(&b);
        let h = res.por_heroe.iter_mut().find(|h| h.heroe == 2).unwrap();
        (h.participo, h.derrotado) = (false, derrotado);
        let s = res.por_escuadra.iter_mut().find(|s| s.escuadra == 20).unwrap();
        (s.desplegados, s.muertos, s.supervivientes_al_cierre) = (0, 0, 25);
        if b.validar_resultado("srv", &res).is_ok() && b.efectos_del_resultado(&res).heridos.contains(&2) {
            casos.push(derrotado);
        }
    }
    assert!(casos.is_empty(), "herido sin participar con derrotado = {casos:?}");
}

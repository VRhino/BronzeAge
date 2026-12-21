//! El ciclo de la batalla de Unity en el núcleo (fase 4E; Batalla_Unity_Ciclo, Reloj_Y_Eventos §6): abrir con `atacar`, el ticket congelado, el candado de las
//! escuadras y el bloqueo de las columnas, la convocatoria de un asedio, unirse, los cinco mensajes del servidor de batalla con su idempotencia, los plazos como
//! eventos de prioridad 1, las consecuencias del resultado y la retención de las cerradas. Las pruebas de la primera mitad corren sobre la retícula sintética de
//! `comun` (columnas de administración, bandidos de administración); las de la segunda, sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`) y se omiten si no está.

mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, CaravanaEnBatalla, EscuadraDeSalida, EstadoBatalla, Instancia, MotivoSalida, SalidaBatalla, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comun::c;
use militar::catalogo::Tropa;
use militar::heroe::Controlador;
use nucleo::{rechazos, Ajustes, Arranque, Carga, Comando, Nucleo, ObjetivoAtaque, Peticion, Relacion, Reglas, Resultado, Respuesta, SucesoBatalla};
use tecnologia::Contador;
use std::collections::BTreeSet;

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;

type Hecho = (Instante, Vec<u64>, Vec<u64>, Vec<(&'static str, i64)>);

fn hechos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.ejercitos.clone(), e.asentamientos.clone(), e.datos.clone())).collect()
}

fn dato(h: &Hecho, clave: &str) -> i64 {
    h.3.iter().find(|(k, _)| *k == clave).unwrap_or_else(|| panic!("el hecho no lleva «{clave}»: {h:?}")).1
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn admin(id: &str, comando: Comando) -> Peticion {
    Peticion::nueva("admin", id, comando).de_admin()
}

fn rastro(n: &Nucleo) -> (u64, [u8; 32], u64, u64) {
    (n.version(), n.hash_estado(), n.estado().rng.estado(), n.estado().siguiente_id)
}

fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

/// Un núcleo sobre la retícula sintética con servidores de batalla (`batallas_en_unity`).
fn nucleo_unity() -> Nucleo {
    let mut a = comun::arranque(comun::reticula(40, 5));
    a.reglas.batallas_en_unity = true;
    Nucleo::nuevo(a)
}

/// Una columna de la cuenta en `p`: devuelve (columna, héroe).
fn columna(n: &mut Nucleo, cuenta: &str, faccion: u32, p: Punto) -> (u64, u64) {
    let id = n.crear_ejercito(n.ahora(), cuenta, faccion, p, 500, 350_000).unwrap();
    (id, n.ejercito(id).unwrap().columna.lider)
}

fn dar(n: &mut Nucleo, id: &str, heroe: u64, tropa: Tropa) -> u64 {
    let r = n.aplicar_en(n.ahora(), admin(id, Comando::DarEscuadra { heroe, tropa, cantidad: completa(tropa) }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn humano(n: &mut Nucleo, heroe: u64) {
    let r = n.aplicar_en(n.ahora(), admin(&format!("humano-{heroe}"), Comando::FijarControlador { heroe, controlador: Controlador::Humano }));
    assert!(r.aceptada(), "{r:?}");
}

fn atacar(n: &mut Nucleo, t: Instante, actor: &str, id: &str, heroe: u64, objetivo: ObjetivoAtaque, guerra: bool) -> Respuesta {
    n.aplicar_en(t, Peticion::nueva(actor, id, Comando::Atacar { heroe, objetivo, declara_guerra: guerra }))
}

/// Un mensaje del servidor de batalla `srv`.
fn msg(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) -> Respuesta {
    n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando))
}

fn asignacion(intento: &str, revision: u32, tokens: &[u64]) -> Asignacion {
    Asignacion {
        intento: intento.into(),
        servidor: "ignorado: lo pone el actor".into(),
        revision,
        instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() },
        tokens: tokens.iter().map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: 9_999_999 }).collect(),
    }
}

/// Registra la asignación `a1` y confirma el inicio de la batalla `id` en el instante `t`.
fn en_curso(n: &mut Nucleo, id: u64, t: Instante, humanos: &[u64]) {
    let revision = n.batalla(id).unwrap().ticket.revision;
    assert!(msg(n, t, &format!("as-{id}-{t}"), Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, humanos) }).aceptada());
    assert!(msg(n, t, &format!("in-{id}-{t}"), Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    assert_eq!(n.batalla(id).unwrap().estado, EstadoBatalla::EnCurso);
}

/// Un resultado válido de la batalla `id`: de cada escuadra mueren `muertos` y el resto sobrevive; gana `ganador`; todos los héroes participan.
fn resultado(n: &Nucleo, id: u64, ganador: Lado, muertos: i64) -> ResultadoDeBatalla {
    let b = n.batalla(id).unwrap();
    ResultadoDeBatalla {
        resultado_id: format!("res-{id}"),
        revision: b.ticket.revision,
        intento: "a1".into(),
        inicio: 1_000,
        fin: 61_000,
        ganador,
        razon: Razon::ObjetivosCapturados,
        objetivos: comun::objetivos_de_batalla(&b, ganador),
        por_escuadra: b
            .escuadras_de()
            .map(|e| {
                let m = muertos.min(e.efectivos);
                ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos - m, muertos: m }
            })
            .collect(),
        por_heroe: b.heroes_que_combaten().map(|h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    }
}

/// Un mensaje que se rechaza no deja rastro: ni versión, ni hecho, ni tirada, ni id (el reloj sí avanza hasta su instante, y por eso se mide después).
fn rechazado(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) -> &'static str {
    n.avanzar_hasta(t);
    let antes = rastro(n);
    let r = msg(n, t, id, comando);
    assert_eq!(rastro(n), antes, "{r:?}");
    codigo(&r)
}

/// Un mensaje ya aplicado, repetido: responde bien y no cambia nada.
fn repetido(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) {
    n.avanzar_hasta(t);
    let antes = rastro(n);
    assert_eq!(msg(n, t, id, comando).resultado, Resultado::SinCambios);
    assert_eq!(rastro(n), antes, "ni versión, ni hecho, ni tirada, ni id");
}

fn aplicar(n: &mut Nucleo, t: Instante, id: &str, batalla: u64, r: ResultadoDeBatalla) -> Respuesta {
    msg(n, t, id, Comando::AplicarResultado { batalla, resultado: r })
}

fn soldados(n: &Nucleo, heroe: u64, escuadra: u64) -> i64 {
    n.heroe(heroe).unwrap().heroe.escuadra(escuadra).unwrap().cantidad
}

fn candado(n: &Nucleo, heroe: u64, escuadra: u64) -> Option<u64> {
    n.heroe(heroe).unwrap().heroe.escuadra(escuadra).unwrap().reserva_batalla
}

/// Dos columnas de Facciones distintas, a menos de `radioEncuentro` una de otra y en guerra. Ana (F1, humana) lleva espadachines y arqueros; beto (F2, bot), una
/// milicia. Reglas con servidores de batalla.
struct Choque {
    n: Nucleo,
    ana: (u64, u64),
    beto: (u64, u64),
    fuerte: Vec<u64>,
    debil: u64,
}

fn choque() -> Choque {
    choque_en(nucleo_unity())
}

fn choque_en(mut n: Nucleo) -> Choque {
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    let beto = columna(&mut n, "beto", 2, Punto::new(c(10, 2).x + 1_000, c(10, 2).y));
    let fuerte = vec![dar(&mut n, "d1", ana.1, Tropa::EspadachinesBronce), dar(&mut n, "d2", ana.1, Tropa::ArquerosCompuesto)];
    let debil = dar(&mut n, "d3", beto.1, Tropa::MiliciaLanceros);
    humano(&mut n, ana.1);
    let r = n.aplicar_en(n.ahora(), admin("guerra", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) }));
    assert!(r.aceptada(), "{r:?}");
    Choque { n, ana, beto, fuerte, debil }
}

/// El choque con la batalla ya abierta por ana a los 10 minutos. Devuelve el id de la batalla.
fn batalla_abierta() -> (Choque, u64) {
    let mut x = choque();
    let r = atacar(&mut x.n, 10 * MIN, "ana", "a1", x.ana.1, ObjetivoAtaque::Ejercito(x.beto.0), false);
    assert!(r.aceptada(), "{r:?}");
    let id = *x.n.batallas().map(|b| &b.id).next().expect("se abrió una batalla");
    (x, id)
}

// ───────────────────────────── 1. Abrir ─────────────────────────────

#[test]
fn atacar_con_un_humano_y_servidores_de_batalla_abre_una_batalla_en_lugar_de_resolver_con_numeros() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    // Lo que vence antes del ataque (los títulos de prestigio, a los 10 minutos: 5F) no es de la orden.
    x.n.avanzar_hasta(10 * MIN);
    let (v, rng0, ids0) = (x.n.version(), x.n.estado().rng.estado(), x.n.estado().siguiente_id);
    let r = atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(x.n.version(), v + 1, "una orden aceptada sube la versión una vez");
    assert_eq!(x.n.estado().rng.estado(), rng0, "abrir una batalla no gasta una tirada: Unity decide lo de dentro");
    assert!(hechos(&x.n, "combate.resuelto").is_empty(), "no se resolvió con números");

    let b = x.n.batallas().next().unwrap();
    assert_eq!(b.id, ids0, "toma el siguiente id de la partida");
    assert_eq!(x.n.estado().siguiente_id, ids0 + 1, "y ninguno más: las escuadras de un combate campal ya tenían el suyo");
    assert_eq!((b.estado, b.iniciada_por, b.ticket.revision), (EstadoBatalla::Convocando, ana.1, 0));
    assert_eq!((b.convocatoria_hasta, b.expira_en), (None, 10 * MIN + 5 * MIN), "sin convocatoria: el plazo de asignación corre desde ya");
    assert_eq!((b.ticket.duracion_maxima, b.ticket.atacante.capacidad, b.ticket.defensor.capacidad), (15 * MIN, 5, 5));
    assert_eq!((b.ticket.atacante.faccion, b.ticket.defensor.faccion), (Some(1), Some(2)));
    assert_eq!(b.ticket.atacante.participantes.len() + b.ticket.defensor.participantes.len(), 2);
    let a = &b.ticket.atacante.participantes[0];
    assert_eq!((a.heroe, a.controlador), (ana.1, Controlador::Humano));
    assert_eq!(a.escuadras.iter().map(|e| (e.id, e.efectivos, e.dueno)).collect::<Vec<_>>(), x.fuerte.iter().map(|&e| (e, soldados(&x.n, ana.1, e), Some(ana.1))).collect::<Vec<_>>());
    assert_eq!(b.bloqueo.ejercitos, vec![ana.0, beto.0]);
    // Lo que combate queda apartado: columnas fuera del espacio, escuadras con el candado de la batalla, nada que comer.
    let id = b.id;
    for col in [ana.0, beto.0] {
        let e = x.n.ejercito(col).unwrap();
        assert!(e.en_batalla && !x.n.en_el_mapa(col));
        assert_eq!(e.columna.estado, militar::racion::Estado::Apartada);
        assert_eq!(e.columna.viveres.valor_en(100 * MIN), e.columna.viveres.valor_en(10 * MIN), "apartada no come");
    }
    assert_eq!([candado(&x.n, ana.1, x.fuerte[0]), candado(&x.n, ana.1, x.fuerte[1]), candado(&x.n, beto.1, x.debil)], [Some(id); 3]);
    assert_eq!(x.n.batallas_pendientes(), vec![id], "sin convocatoria sale hacia Unity al abrirse");
    assert!(x.n.heroe_en_batalla(ana.1) && x.n.heroe_en_batalla(beto.1));
    let bl = x.n.bloqueos();
    assert_eq!((bl.heroes.len(), bl.ejercitos.len()), (2, 2));
    // El hecho de apertura lo oyen las dos columnas.
    let h = &hechos(&x.n, "batalla.abierta");
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].0, h[0].1.clone(), dato(&h[0], "batalla"), dato(&h[0], "contexto"), dato(&h[0], "heroesAtacante"), dato(&h[0], "heroesDefensor")), (10 * MIN, vec![ana.0, beto.0], id as i64, 1, 1, 1));
    // La batalla programa su vencimiento (prioridad 1) y nada más: ni un evento por entidad ociosa.
    let citas: Vec<_> = x.n.estado().cola.volcar().into_iter().filter(|e| matches!(e.carga, Carga::Batalla(_)) && x.n.estado().generaciones.es_vigente(e.clave)).collect();
    assert_eq!(citas.len(), 1);
    assert_eq!((citas[0].instante, citas[0].prioridad, citas[0].carga.clone()), (15 * MIN, nucleo::PRIO_BATALLA, Carga::Batalla(SucesoBatalla::Vence)));
    // El uuid del contrato es determinista, único por batalla y reversible.
    let uuid = x.n.uuid_de_batalla(id);
    assert_eq!((uuid.len(), x.n.id_de_batalla(&uuid)), (36, Some(id)));
    assert_eq!(x.n.id_de_batalla("00000000-0000-0000-0000-000000000000"), None);
}

#[test]
fn el_ticket_congela_la_formacion_elegida_y_las_que_permite_la_tecnologia_de_la_faccion_al_abrir() {
    let mut x = choque();
    let ana = x.ana;
    let f = x.n.estado().reglas.economia.militar.formaciones.clone();
    let elegir = |n: &mut Nucleo, id: &str, escuadra: u64, formacion: &str| {
        let r = n.aplicar_en(n.ahora(), Peticion::nueva("ana", id, Comando::ElegirFormacion { heroe: ana.1, escuadra, formacion: formacion.into() }));
        assert!(r.aceptada(), "{r:?}");
    };
    let tecnologias = |n: &mut Nucleo, id: &str, tecnologias: Vec<String>| {
        let r = n.aplicar_en(n.ahora(), admin(id, Comando::FijarTecnologias { faccion: 1, tecnologias }));
        assert!(r.aceptada(), "{r:?}");
    };
    // F1 adopta Disciplina de formación: los espadachines, en testudo; los arqueros, en columna. La milicia de beto (F2) sigue en la de reposo.
    tecnologias(&mut x.n, "t1", vec!["disciplina_formacion".into()]);
    elegir(&mut x.n, "f1", x.fuerte[0], "testudo");
    elegir(&mut x.n, "f2", x.fuerte[1], "columna");
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(x.beto.0), false).aceptada());
    let id = *x.n.batallas().map(|b| &b.id).next().unwrap();
    let de = |n: &Nucleo, atacante: bool| {
        let t = &n.batalla(id).unwrap().ticket;
        let bando = if atacante { &t.atacante } else { &t.defensor };
        bando.participantes[0].escuadras.iter().map(|e| (e.formacion, e.formaciones)).collect::<Vec<_>>()
    };
    let (testudo, columna) = (f.por_id("testudo").unwrap(), f.por_id("columna").unwrap());
    assert_eq!(de(&x.n, true), vec![(testudo, 0xFF), (columna, 0xFF)], "con la tecnología, las ocho");
    assert_eq!(de(&x.n, false), vec![(0, 0b1111)], "sin ella, la de reposo y las tres de siempre");
    // En el contrato, por sus ids.
    let t = nucleo::proyeccion::batalla::ticket(&x.n, x.n.batalla(id).unwrap());
    let a = &t.atacante.as_ref().unwrap().participantes[0].escuadras[0];
    assert_eq!((a.formacion.as_str(), a.formaciones_permitidas.len(), a.formaciones_permitidas[0].as_str()), ("testudo", 8, "reposo"));
    let d = &t.defensor.as_ref().unwrap().participantes[0].escuadras[0];
    assert_eq!((d.formacion.as_str(), d.formaciones_permitidas.clone()), ("reposo", ["reposo", "linea", "columna", "dispersa"].map(String::from).to_vec()));
    // Congelado: perder la tecnología con la batalla abierta no toca el ticket; y un héroe que combate no elige otra (el candado de la batalla).
    tecnologias(&mut x.n, "t2", vec![]);
    assert_eq!(de(&x.n, true), vec![(testudo, 0xFF), (columna, 0xFF)]);
    let r = x.n.aplicar_en(x.n.ahora(), Peticion::nueva("ana", "f3", Comando::ElegirFormacion { heroe: ana.1, escuadra: x.fuerte[1], formacion: "linea".into() }));
    assert_eq!(codigo(&r), rechazos::BATALLA_BLOQUEADO);

    // Una elegida que la Facción ya no permite al abrir viaja como la de reposo, sin tocar la de la escuadra.
    let mut y = choque();
    tecnologias(&mut y.n, "t1", vec!["disciplina_formacion".into()]);
    elegir(&mut y.n, "f1", y.fuerte[0], "cuna");
    tecnologias(&mut y.n, "t2", vec![]);
    assert!(atacar(&mut y.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(y.beto.0), false).aceptada());
    let b = y.n.batallas().next().unwrap();
    assert_eq!(b.ticket.atacante.participantes[0].escuadras.iter().map(|e| (e.formacion, e.formaciones)).collect::<Vec<_>>(), vec![(0, 0b1111), (0, 0b1111)]);
    assert_eq!(y.n.heroe(ana.1).unwrap().heroe.escuadra(y.fuerte[0]).unwrap().formacion, f.por_id("cuna").unwrap());
}

#[test]
fn bot_contra_bot_abre_batalla_en_unity_y_sin_servidores_de_batalla_se_resuelve_con_numeros() {
    // Bot contra bot, con servidores de batalla: va a Unity igual (decisión del autor, cuarta ronda). Sin tokens, porque no hay ningún humano.
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    assert!(x.n.aplicar_en(MIN, admin("bot", Comando::FijarControlador { heroe: ana.1, controlador: Controlador::Bot })).aceptada());
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    assert_eq!((x.n.batallas().count(), hechos(&x.n, "combate.resuelto").len()), (1, 0), "se abrió una batalla de Unity y no se resolvió con números");
    assert!(x.n.ejercito(ana.0).unwrap().en_batalla);
    let id = x.n.batallas().next().unwrap().id;
    en_curso(&mut x.n, id, 11 * MIN, &[]);
    let res = resultado(&x.n, id, Lado::Atacante, 1);
    assert!(aplicar(&mut x.n, 12 * MIN, "res", id, res).aceptada());
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(!x.n.ejercito(ana.0).unwrap().en_batalla, "al aplicar el resultado la columna vuelve al mundo");
    // Sin servidores de batalla (el interruptor es una regla de la partida) se resuelve con números, con o sin humanos.
    let mut n = comun::nucleo(40, 5);
    let (ana, beto) = (columna(&mut n, "ana", 1, c(10, 2)), columna(&mut n, "beto", 2, Punto::new(c(10, 2).x + 1_000, c(10, 2).y)));
    dar(&mut n, "d1", ana.1, Tropa::EspadachinesBronce);
    dar(&mut n, "d2", beto.1, Tropa::MiliciaLanceros);
    humano(&mut n, ana.1);
    assert!(n.aplicar_en(n.ahora(), admin("g", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) })).aceptada());
    assert!(atacar(&mut n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    assert_eq!((n.batallas().count(), hechos(&n, "combate.resuelto").len()), (0, 1));
}

#[test]
fn las_batallas_en_unity_son_una_regla_de_la_partida_y_una_foto_no_se_arranca_con_la_otra() {
    for creada in [false, true] {
        let reglas = Reglas { batallas_en_unity: creada, ..Reglas::default() };
        let bytes = nucleo::Estado::nuevo(reglas.clone(), "h".into(), 1, 0).serializar();
        assert!(nucleo::Estado::deserializar(&bytes, &reglas, "h").is_ok());
        let Err(e) = nucleo::Estado::deserializar(&bytes, &Reglas { batallas_en_unity: !creada, ..Reglas::default() }, "h") else { panic!("arrancó con la otra regla") };
        assert!(e.0.contains("BRONZEAGE_BATALLAS_EN_UNITY") && e.0.contains(if creada { "se creó con las batallas en Unity" } else { "se creó con las batallas con números" }), "{}", e.0);
    }
}

#[test]
fn las_validaciones_del_combate_con_numeros_valen_tambien_para_abrir_y_una_rechazada_no_deja_rastro() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    let lejana = columna(&mut x.n, "hugo", 2, c(30, 2));
    humano(&mut x.n, lejana.1);
    let antes = rastro(&x.n);
    // Sin guerra (la Facción 3 no está en guerra con la 1), lejos y con un herido: nada de eso abre una batalla.
    let tercera = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x, c(10, 2).y + 1_000));
    let antes_tercera = rastro(&x.n);
    assert_eq!(codigo(&atacar(&mut x.n, 10 * MIN, "ana", "r1", ana.1, ObjetivoAtaque::Ejercito(tercera.0), false)), rechazos::GUERRA_CONFIRMAR);
    assert_eq!(codigo(&atacar(&mut x.n, 10 * MIN, "ana", "r2", ana.1, ObjetivoAtaque::Ejercito(lejana.0), true)), rechazos::COMBATE_LEJOS);
    assert!(x.n.aplicar_en(10 * MIN, admin("h", Comando::HerirHeroe { heroe: ana.1 })).aceptada());
    assert_eq!(codigo(&atacar(&mut x.n, 10 * MIN, "ana", "r3", ana.1, ObjetivoAtaque::Ejercito(beto.0), false)), rechazos::HEROE_HERIDO);
    assert_eq!(x.n.batallas().count(), 0);
    assert_eq!(x.n.estado().rng.estado(), antes.2);
    assert_eq!(x.n.estado().siguiente_id, antes_tercera.3, "ninguna rechazada gastó un id");
    assert_eq!(x.n.relacion(1, 3), None, "ni declaró la guerra");
}

// ───────────────────────────── 2. Bloqueo y candado ─────────────────────────────

#[test]
fn lo_que_combate_no_se_mueve_ni_recibe_ordenes_ni_se_ataca_y_la_administracion_si_puede() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    let tercera = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x, c(10, 2).y + 1_000));
    dar(&mut x.n, "dg", tercera.1, Tropa::EspadachinesBronce);
    humano(&mut x.n, tercera.1);
    assert!(x.n.aplicar_en(11 * MIN, admin("g3", Comando::FijarRelacion { a: 3, b: 2, relacion: Some(Relacion::Guerra) })).aceptada());
    let antes = rastro(&x.n);
    let con = |x: &mut Choque, actor: &str, i: &str, c: Comando| codigo(&x.n.aplicar_en(11 * MIN, Peticion::nueva(actor, i, c)));
    // Sus héroes y su columna: ni marchar, ni estacionar, ni ninguna orden del héroe.
    assert_eq!(con(&mut x, "ana", "b1", Comando::MarcharA { ejercito: ana.0, destino: c(20, 2) }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(con(&mut x, "ana", "b2", Comando::Estacionar { ejercito: ana.0 }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(con(&mut x, "ana", "b3", Comando::PasarAViveres { heroe: ana.1, cantidad: 1_000 }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(con(&mut x, "beto", "b4", Comando::DejarDePerseguir { heroe: beto.1 }), rechazos::BATALLA_BLOQUEADO);
    // Nadie más la ataca ni la sigue ni la inspecciona: el objetivo está apartado.
    assert_eq!(con(&mut x, "gus", "b5", Comando::Atacar { heroe: tercera.1, objetivo: ObjetivoAtaque::Ejercito(beto.0), declara_guerra: true }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(con(&mut x, "gus", "b6", Comando::Perseguir { heroe: tercera.1, objetivo: militar::inspeccion::Objetivo::Ejercito(ana.0) }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(con(&mut x, "gus", "b7", Comando::Inspeccionar { heroe: tercera.1, objetivo: militar::inspeccion::Objetivo::Ejercito(ana.0) }), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(rastro(&x.n), antes, "un rechazo por el candado no deja rastro: ni versión, ni tirada, ni id");
    // Lo que no toca la batalla sigue: la tercera columna marcha, y la administración (andamiaje de escenarios) no lleva candado.
    assert!(x.n.aplicar_en(11 * MIN, Peticion::nueva("gus", "ok1", Comando::MarcharA { ejercito: tercera.0, destino: c(20, 3) })).aceptada());
    assert!(x.n.aplicar_en(11 * MIN, admin("ok2", Comando::DarSuministro { ejercito: ana.0, recurso: asentamiento::Recurso::Trigo, cantidad: 1_000 })).aceptada());
    // Salir del mundo se anota sin candado y no ocurre mientras combate (§5.1): volver a conectarse lo anula.
    assert!(x.n.aplicar_en(11 * MIN, Peticion::nueva("ana", "d1", Comando::Desconectarse { heroe: ana.1 })).aceptada());
    x.n.avanzar_hasta(14 * MIN + 31_000);
    assert!(!x.n.heroe(ana.1).unwrap().heroe.presencia.fuera, "pasó el retardo de 2 min 30 s y sigue en el mundo: combate");
    assert!(x.n.aplicar_en(14 * MIN + 32_000, Peticion::nueva("ana", "c1", Comando::Conectarse { heroe: ana.1 })).aceptada());
    assert!(x.n.batalla(id).unwrap().activa(x.n.ahora()));
}

#[test]
fn cancelar_antes_de_empezar_lo_hace_quien_la_inicio_y_nadie_pierde_nada() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    x.n.avanzar_hasta(11 * MIN);
    let antes = rastro(&x.n);
    let cancela = |x: &mut Choque, t: Instante, actor: &str, i: &str, heroe: u64| x.n.aplicar_en(t, Peticion::nueva(actor, i, Comando::CancelarBatalla { heroe, batalla: id }));
    assert_eq!(codigo(&cancela(&mut x, 11 * MIN, "beto", "c1", beto.1)), rechazos::BATALLA_NO_PUEDE_CANCELAR, "solo quien la inició");
    assert_eq!(codigo(&cancela(&mut x, 11 * MIN, "beto", "c2", ana.1)), rechazos::NO_AUTORIZADO, "ni con el héroe de otro");
    assert_eq!(codigo(&x.n.aplicar_en(11 * MIN, Peticion::nueva("ana", "c3", Comando::CancelarBatalla { heroe: ana.1, batalla: id + 100 }))), rechazos::BATALLA_NO_EXISTE);
    assert_eq!(rastro(&x.n), antes);
    let r = cancela(&mut x, 11 * MIN, "ana", "c4", ana.1);
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.cerrada_en), (EstadoBatalla::Cancelada, Some(11 * MIN)));
    assert_eq!(hechos(&x.n, "batalla.cancelada").len(), 1);
    // Todo vuelve: columnas al espacio, escuadras sin candado, héroes sanos y sin castigo, ni una baja.
    for col in [ana.0, beto.0] {
        assert!(!x.n.ejercito(col).unwrap().en_batalla && x.n.en_el_mapa(col));
        assert_eq!(x.n.ejercito(col).unwrap().columna.estado, militar::racion::Estado::Estacionada);
    }
    assert_eq!([candado(&x.n, ana.1, x.fuerte[0]), candado(&x.n, ana.1, x.fuerte[1]), candado(&x.n, beto.1, x.debil)], [None; 3]);
    assert!(!x.n.heroe_herido(ana.1) && !x.n.heroe_herido(beto.1) && !x.n.heroe_en_batalla(ana.1));
    assert_eq!(codigo(&cancela(&mut x, 12 * MIN, "ana", "c5", ana.1)), rechazos::BATALLA_NO_EXISTE, "una cerrada ya no existe para el contrato");
    // Y se puede atacar de nuevo: la batalla anterior ya no bloquea.
    assert!(atacar(&mut x.n, 12 * MIN, "ana", "a2", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
}

#[test]
fn no_se_cancela_una_partida_que_ya_empezo() {
    let (mut x, id) = batalla_abierta();
    en_curso(&mut x.n, id, 11 * MIN, &[x.ana.1]);
    let r = x.n.aplicar_en(12 * MIN, Peticion::nueva("ana", "c1", Comando::CancelarBatalla { heroe: x.ana.1, batalla: id }));
    assert_eq!(codigo(&r), rechazos::BATALLA_NO_PUEDE_CANCELAR);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::EnCurso);
}

// ───────────────────────────── 3. Los cinco mensajes ─────────────────────────────

#[test]
fn el_ciclo_completo_con_los_cinco_mensajes_sus_rechazos_y_su_idempotencia() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    // Antes de la asignación no hay token para nadie.
    assert_eq!(x.n.token_de_jugador(ana.1, id), nucleo::TokenDeJugador::SinToken);
    assert_eq!(x.n.token_de_jugador(ana.1, id + 100), nucleo::TokenDeJugador::NoExiste);
    // 1. Asignación: solo con la credencial de un servidor de batalla, con la revisión vigente y con tokens de humanos de esta batalla.
    x.n.avanzar_hasta(11 * MIN);
    let antes = rastro(&x.n);
    let r = x.n.aplicar_en(11 * MIN, Peticion::nueva("ana", "m0", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[ana.1]) }));
    assert_eq!(rastro(&x.n), antes);
    assert_eq!(codigo(&r), rechazos::BATALLA_SIN_CREDENCIAL, "ni la sesión de un jugador ni la administración");
    assert_eq!(rechazado(&mut x.n, 11 * MIN, "m1", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[beto.1]) }), rechazos::BATALLA_TOKEN_INVALIDO, "los bot no se conectan: no llevan token");
    assert_eq!(rechazado(&mut x.n, 11 * MIN, "m2", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 3, &[ana.1]) }), rechazos::BATALLA_REVISION_VIEJA, "otra revisión del ticket");
    assert_eq!(rechazado(&mut x.n, 11 * MIN, "m3", Comando::RegistrarAsignacion { batalla: id + 100, asignacion: asignacion("a1", 0, &[ana.1]) }), rechazos::BATALLA_NO_EXISTE);
    assert_eq!(rechazado(&mut x.n, 11 * MIN, "m4", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 0 }), rechazos::BATALLA_SERVIDOR_AJENO, "sin asignación no hay inicio");

    let r = msg(&mut x.n, 11 * MIN, "asignar", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[ana.1]) });
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.expira_en), (EstadoBatalla::Asignada, 16 * MIN), "plazo de inicio: 5 minutos desde la asignación");
    assert_eq!(b.asignacion.as_ref().unwrap().servidor, "srv", "el servidor lo pone la credencial del actor");
    assert_eq!(hechos(&x.n, "batalla.asignada").len(), 1);
    assert_eq!(x.n.batallas_pendientes(), Vec::<u64>::new(), "ya no está pendiente de asignar");
    match x.n.token_de_jugador(ana.1, id) {
        nucleo::TokenDeJugador::Token { instancia, token, expira_en } => assert_eq!((instancia.puerto, token.as_str(), expira_en), (7777, format!("t{}", ana.1).as_str(), 9_999_999)),
        otro => panic!("{otro:?}"),
    }
    assert_eq!(x.n.token_de_jugador(beto.1, id), nucleo::TokenDeJugador::SinToken, "un bot combate, pero no se conecta: no tiene token");
    assert_eq!(x.n.token_de_jugador(9_999, id), nucleo::TokenDeJugador::NoCombate, "quien no combate en ella no lo lee");
    // Repetir la misma asignación (mismo intento y mismo servidor): responde bien sin cambiar nada.
    repetido(&mut x.n, 11 * MIN + 1_000, "asignar-otra-vez", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[ana.1]) });
    // Otro servidor con otro intento: gana la primera.
    x.n.avanzar_hasta(11 * MIN + 2_000);
    let antes = rastro(&x.n);
    let r = x.n.aplicar_en(11 * MIN + 2_000, Peticion::de_servidor_de_batalla("otro", "m5", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a2", 0, &[ana.1]) }));
    assert_eq!((rastro(&x.n), codigo(&r)), (antes, rechazos::BATALLA_YA_ASIGNADA));

    // 2. Inicio: solo el servidor de la asignación activa, con su revisión.
    x.n.avanzar_hasta(12 * MIN);
    let antes = rastro(&x.n);
    let r = x.n.aplicar_en(12 * MIN, Peticion::de_servidor_de_batalla("otro", "m6", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 0 }));
    assert_eq!((rastro(&x.n), codigo(&r)), (antes, rechazos::BATALLA_SERVIDOR_AJENO), "no es su asignación");
    assert_eq!(rechazado(&mut x.n, 12 * MIN, "m7", Comando::ConfirmarInicio { batalla: id, intento: "a2".into(), revision: 0 }), rechazos::BATALLA_SERVIDOR_AJENO, "otro intento");
    assert_eq!(rechazado(&mut x.n, 12 * MIN, "m8", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 1 }), rechazos::BATALLA_REVISION_VIEJA, "otra revisión");
    let r = msg(&mut x.n, 12 * MIN, "inicio", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 0 });
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.iniciada_en, b.expira_en), (EstadoBatalla::EnCurso, Some(12 * MIN), 12 * MIN + 15 * MIN + 5 * MIN), "duración máxima más 5 minutos de margen");
    assert_eq!(hechos(&x.n, "batalla.en_curso").len(), 1);
    repetido(&mut x.n, 12 * MIN + 1, "inicio-otra-vez", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 0 });

    // 3. Tokens: solo de humanos, el nuevo sustituye al anterior y no deja hecho.
    let t = |h: u64, token: &str| Token { heroe: h, token: token.into(), expira_en: 1 };
    assert_eq!(rechazado(&mut x.n, 13 * MIN, "m9", Comando::RegistrarTokens { batalla: id, intento: "a1".into(), tokens: vec![t(beto.1, "x")] }), rechazos::BATALLA_TOKEN_INVALIDO);
    assert_eq!(rechazado(&mut x.n, 13 * MIN, "m10", Comando::RegistrarTokens { batalla: id, intento: "a2".into(), tokens: vec![t(ana.1, "x")] }), rechazos::BATALLA_SERVIDOR_AJENO, "solo del servidor de la asignación activa");
    let eventos0 = x.n.cambios_desde(0).unwrap().map(|c| c.eventos.len()).sum::<usize>();
    let r = msg(&mut x.n, 13 * MIN, "tokens", Comando::RegistrarTokens { batalla: id, intento: "a1".into(), tokens: vec![t(ana.1, "nuevo")] });
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(x.n.cambios_desde(0).unwrap().map(|c| c.eventos.len()).sum::<usize>(), eventos0, "sin hecho: que alguien tenga su token no es noticia");
    assert_eq!(x.n.batalla(id).unwrap().asignacion.as_ref().unwrap().tokens, vec![t(ana.1, "nuevo")]);
    repetido(&mut x.n, 13 * MIN, "tokens-otra-vez", Comando::RegistrarTokens { batalla: id, intento: "a1".into(), tokens: vec![t(ana.1, "nuevo")] });

    // 4. Resultado: el checklist entero o nada.
    x.n.avanzar_hasta(14 * MIN);
    let antes = rastro(&x.n);
    let bueno = resultado(&x.n, id, Lado::Atacante, 5);
    let malo = |x: &mut Choque, i: &str, f: &dyn Fn(&mut ResultadoDeBatalla)| {
        let mut r = bueno.clone();
        f(&mut r);
        let r = aplicar(&mut x.n, 14 * MIN, i, id, r);
        assert_eq!(rastro(&x.n), antes, "un resultado rechazado no cambia nada: {r:?}");
        codigo(&r)
    };
    assert_eq!(malo(&mut x, "r1", &|r| r.intento = "a2".into()), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r2", &|r| r.revision = 1), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r3", &|r| r.por_escuadra.push(r.por_escuadra[0].clone())), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r4", &|r| {
        r.por_escuadra.pop();
    }), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r5", &|r| {
        r.por_heroe.pop();
    }), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r6", &|r| r.por_escuadra[0].muertos += 1), rechazos::BATALLA_RESULTADO_INVALIDO, "no cierra sobre lo autorizado");
    assert_eq!(malo(&mut x, "r7", &|r| (r.razon, r.ganador) = (Razon::TiempoAgotado, Lado::Atacante)), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert_eq!(malo(&mut x, "r8", &|r| r.fin = r.inicio + 15 * MIN + 1), rechazos::BATALLA_RESULTADO_INVALIDO, "dura más que la duración máxima");
    assert_eq!(malo(&mut x, "r10", &|r| r.empate = true), rechazos::BATALLA_RESULTADO_INVALIDO, "no hay empate fuera de una batalla de caravana");
    let r = x.n.aplicar_en(14 * MIN, Peticion::nueva("ana", "r11", Comando::AplicarResultado { batalla: id, resultado: bueno.clone() }));
    assert_eq!(codigo(&r), rechazos::BATALLA_SIN_CREDENCIAL);

    let r = aplicar(&mut x.n, 14 * MIN, "resultado", id, bueno.clone());
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.aplicada_en, b.cerrada_en, b.resultado.as_ref()), (EstadoBatalla::Aplicada, Some(14 * MIN), Some(14 * MIN), Some(&bueno)));
    let h = &hechos(&x.n, "batalla.aplicada")[0];
    assert_eq!((h.0, dato(h, "ganaElAtacante")), (14 * MIN, 1));
    // Repetido: bien y sin cambios. Otro distinto: «ya se aplicó con otro resultado».
    repetido(&mut x.n, 15 * MIN, "resultado-otra-vez", Comando::AplicarResultado { batalla: id, resultado: bueno.clone() });
    let mut otro = bueno.clone();
    otro.ganador = Lado::Defensor;
    let antes = rastro(&x.n);
    let r = aplicar(&mut x.n, 15 * MIN, "resultado-otro", id, otro);
    assert_eq!(codigo(&r), rechazos::BATALLA_OTRO_RESULTADO);
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("otro resultado")), "{r:?}");
    assert_eq!(rastro(&x.n), antes);
    // Una cerrada rechaza todo mensaje salvo ese resultado repetido: 404 en la asignación, el inicio, los tokens y la salida.
    for (i, c) in [
        Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[ana.1]) },
        Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision: 0 },
        Comando::RegistrarTokens { batalla: id, intento: "a1".into(), tokens: vec![] },
        Comando::RegistrarSalida { batalla: id, salida: SalidaBatalla { intento: "a1".into(), revision: 0, heroe: ana.1, motivo: MotivoSalida::Abandono, derrotado: false, escuadras: vec![] } },
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(codigo(&msg(&mut x.n, 16 * MIN, &format!("cerrada-{i}"), c)), rechazos::BATALLA_NO_EXISTE);
    }
}

// ───────────────────────────── 4. Aplicar el resultado ─────────────────────────────

/// Juega la batalla entera: cada escuadra pierde `muertos`, gana ana, y `ajusta` toca el resultado antes de mandarlo. Beto lleva un carro con trigo y madera.
fn jugada(muertos: i64, ajusta: &dyn Fn(&Choque, &mut ResultadoDeBatalla)) -> (Choque, u64) {
    let mut x = choque();
    for (id, r, q) in [("s1", asentamiento::Recurso::Trigo, 100_000), ("s2", asentamiento::Recurso::Madera, 41_000)] {
        assert!(x.n.aplicar_en(0, admin(id, Comando::DarSuministro { ejercito: x.beto.0, recurso: r, cantidad: q })).aceptada());
    }
    let (ana, beto) = (x.ana, x.beto);
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    en_curso(&mut x.n, id, 11 * MIN, &[ana.1]);
    let mut r = resultado(&x.n, id, Lado::Atacante, muertos);
    ajusta(&x, &mut r);
    let resp = aplicar(&mut x.n, 20 * MIN, "res", id, r);
    assert!(resp.aceptada(), "{resp:?}");
    (x, id)
}

#[test]
fn el_resultado_deja_las_bajas_la_experiencia_el_botin_el_carro_y_la_chatarra_y_las_columnas_vuelven_al_mundo() {
    let (x, id) = jugada(5, &|_, _| {});
    let (ana, beto) = (x.ana, x.beto);
    let monedas0 = militar::Reglas::cargar().heroe.monedas_iniciales;
    // Cada escuadra cierra sobre sus supervivientes, con la experiencia que pone el motor (D7): 4 si su bando gana y 2 si pierde, en milésimas, diga lo que diga Unity.
    for (h, e, antes, xp) in [(ana.1, x.fuerte[0], completa(Tropa::EspadachinesBronce), 4_000), (ana.1, x.fuerte[1], completa(Tropa::ArquerosCompuesto), 4_000), (beto.1, x.debil, completa(Tropa::MiliciaLanceros), 2_000)] {
        let s = x.n.heroe(h).unwrap().heroe.escuadra(e).unwrap();
        assert_eq!((s.cantidad, s.experiencia, s.reserva_batalla), (antes - 5, xp, None), "supervivientes, 4 o 2 puntos y sin candado");
    }
    // El héroe suma su experiencia (la de su bando, una vez) y las monedas de ganar a otra Facción (`MONEDAS.ganador`; al perdedor, `MONEDAS.perdedor`): Unity no manda botín (D7).
    let monedas = combate::Reglas::cargar().monedas;
    let h = &x.n.heroe(ana.1).unwrap().heroe;
    assert_eq!((h.experiencia, h.nivel, h.monedas), (4_000, 2, monedas0 + monedas.ganador), "4 de experiencia pasan del 3 que pide el nivel 2");
    assert_eq!(x.n.heroe(beto.1).unwrap().heroe.experiencia, 2_000);
    assert_eq!(x.n.heroe(beto.1).unwrap().heroe.monedas, monedas0 + monedas.perdedor, "el perdedor de otra Facción también cobra");
    assert_eq!(x.n.estado().combate.encuentros.get(&(1, 2)).map(Vec::len), Some(1), "y el par anota su encuentro");
    // Heridos: el bando que pierde (sin `derrotado`); el que gana, no.
    assert!(x.n.heroe_herido(beto.1) && !x.n.heroe_herido(ana.1));
    assert_eq!(x.n.heroe(beto.1).unwrap().heroe.herido_hasta, Some(20 * MIN + 2 * MIN));
    // El que pierde entrega la mitad (hacia abajo) de su carro y el ganador cobra además la chatarra de los caídos de los dos bandos.
    let carga = |col: u64| x.n.ejercito(col).unwrap().columna.carga.clone();
    assert_eq!((carga(beto.0)[&asentamiento::Recurso::Trigo], carga(beto.0)[&asentamiento::Recurso::Madera]), (50_000, 21_000));
    let ganada = carga(ana.0);
    assert_eq!((ganada[&asentamiento::Recurso::Trigo], ganada[&asentamiento::Recurso::Madera]), (50_000, 20_000));
    let chatarra: i64 = ganada.iter().filter(|(r, _)| matches!(r, asentamiento::Recurso::ChatarraCobre | asentamiento::Recurso::ChatarraBronce | asentamiento::Recurso::ChatarraHierro)).map(|(_, n)| n).sum();
    assert!(chatarra > 0, "los caídos dejan chatarra");
    // Lo apartado vuelve: al espacio, quieto (no había plan), comiendo otra vez.
    for col in [ana.0, beto.0] {
        let e = x.n.ejercito(col).unwrap();
        assert!(!e.en_batalla && x.n.en_el_mapa(col) && e.columna.estado == militar::racion::Estado::Estacionada);
        assert!(e.columna.viveres.valor_en(100 * MIN) < e.columna.viveres.valor_en(21 * MIN), "vuelve a comer");
    }
    assert!(!x.n.heroe_en_batalla(ana.1) && x.n.bloqueos().ejercitos.is_empty());
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    // Unity decide la batalla: abrirla no gasta ninguna tirada y aplicar el resultado, solo las de la tabla `unity` de cada héroe que participó, en el orden de `porHeroe` (D6).
    let mut rng = base::Rng::derivado(42, "nucleo");
    let unity = &objetos::Catalogo::default().botin.unity;
    for h in &x.n.batalla(id).unwrap().resultado.as_ref().unwrap().por_heroe {
        unity.tirar(h.heroe == ana.1, &mut rng);
    }
    assert_eq!(x.n.estado().rng.estado(), rng.estado());
    // La experiencia de Facción de una batalla de Unity (5C): 2,5 por héroe que participó, a la Facción con la que entró, sin filtro de dignidad.
    assert_eq!((x.n.faccion(1).unwrap().experiencia, x.n.faccion(2).unwrap().experiencia), (2_500, 2_500));
    // Los logros (6B, D10): los suma el resultado aplicado, no `batalla.aplicada` (D18): una librada en campo abierto, sin hoplitas; y combaten los Reyes (Tecnologia_Aedas §2.1: el primer
    // ciudadano de cada Facción de administración lo es).
    assert_eq!(comun::logros_de_hechos(&x.n), vec![(Contador::BatallasLibradas, 1), (Contador::BatallasCampoAbierto, 1), (Contador::BatallasConRey, 1)]);
}

#[test]
fn el_botin_de_unity_lo_tira_el_motor_con_la_tabla_unity_y_lo_de_ganar_solo_va_al_bando_ganador() {
    // D6 y D7: Unity ya no manda botín; a cada héroe que participó, la tabla `unity` con el rng del estado, y lo de `soloSiGana` solo si gana su bando.
    let (x, id) = jugada(5, &|_, _| {});
    let (ana, beto) = (x.ana, x.beto);
    let mut rng = base::Rng::derivado(42, "nucleo");
    let unity = &objetos::Catalogo::default().botin.unity;
    let esperado: Vec<comun::Botin> = x.n.batalla(id).unwrap().resultado.as_ref().unwrap().por_heroe.iter()
        .map(|h| comun::Botin { heroe: h.heroe, origen: "unity".into(), mochila: unity.tirar(h.heroe == ana.1, &mut rng), almacen: vec![], perdido: vec![] })
        .collect();
    assert_eq!(comun::botines(&x.n), esperado, "un hecho por héroe, con lo de su tirada y todo a la mochila");
    let crisoles = |h: u64| x.n.heroe(h).unwrap().heroe.mochila.casillas.values().filter(|c| c.pieza.objeto == "crisol").map(|c| c.cantidad).sum::<u32>();
    assert_eq!((crisoles(ana.1), crisoles(beto.1)), (2, 1), "uno siempre y otro solo si gana");
    let solo_si_gana = |o: &str| o.starts_with("medalla") || o == "cofre_monturas";
    assert!(!x.n.heroe(beto.1).unwrap().heroe.mochila.casillas.values().any(|c| solo_si_gana(&c.pieza.objeto)), "el que pierde no saca medallas ni el cofre");
}

#[test]
fn una_batalla_de_unity_cuenta_los_contadores_de_las_eras_iv_y_v_con_las_escuadras_que_dice_unity() {
    // Ana suma carros de guerra (Caballerizas, escalón 4) a sus espadachines (Barracón) y arqueros (Galería de tiro); beto, otros carros, que Unity deja sin soldados.
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    dar(&mut x.n, "d4", ana.1, Tropa::CarrosGuerra);
    let elite = dar(&mut x.n, "d5", beto.1, Tropa::CarrosGuerra);
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    en_curso(&mut x.n, id, 11 * MIN, &[ana.1]);
    let mut r = resultado(&x.n, id, Lado::Atacante, 0);
    let e = r.por_escuadra.iter_mut().find(|e| e.escuadra == elite).unwrap();
    (e.supervivientes_al_cierre, e.muertos) = (0, e.desplegados);
    assert!(aplicar(&mut x.n, 20 * MIN, "res", id, r).aceptada());
    // Gana a campo abierto con caballería de élite, con armas combinadas, persiguiendo con caballería, y cae una escuadra de élite; combaten los Reyes (el primer ciudadano de cada Facción
    // de administración lo es). Sin coalición ni tres héroes.
    let c = |k: Contador| x.n.tecnologia().contador(k);
    let suben = [Contador::BatallasArmasCombinadas, Contador::BatallasCampoAbiertoConCaballeria, Contador::BatallasCampoAbiertoConCaballeriaElite, Contador::EscuadrasEliteDestruidas, Contador::PersecucionesDeCaballeria, Contador::BatallasConRey];
    assert_eq!(suben.map(c), [1; 6]);
    assert_eq!([Contador::BatallasContraCoalicion, Contador::BatallasConTresHeroes].map(c), [0; 2]);
}

#[test]
fn quien_queda_herido_sale_de_derrotado_y_no_del_bando() {
    // Sin `derrotado` pierde el bando perdedor; `derrotado: false` explícito protege al perdedor; `derrotado: true` hiere aunque su bando ganara.
    let (x, _) = jugada(2, &|x, r| {
        r.por_heroe.iter_mut().find(|h| h.heroe == x.beto.1).unwrap().derrotado = Some(false);
        r.por_heroe.iter_mut().find(|h| h.heroe == x.ana.1).unwrap().derrotado = Some(true);
    });
    assert!(!x.n.heroe_herido(x.beto.1) && x.n.heroe_herido(x.ana.1));
    let (x, _) = jugada(2, &|_, _| {});
    assert!(x.n.heroe_herido(x.beto.1) && !x.n.heroe_herido(x.ana.1));
}

#[test]
fn si_pierde_el_atacante_es_el_quien_entrega_la_mitad_de_su_carro_al_defensor() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    assert!(x.n.aplicar_en(0, admin("s1", Comando::DarSuministro { ejercito: ana.0, recurso: asentamiento::Recurso::Piedra, cantidad: 31_000 })).aceptada());
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    en_curso(&mut x.n, id, 11 * MIN, &[ana.1]);
    let mut r = resultado(&x.n, id, Lado::Defensor, 0);
    r.razon = Razon::TiempoAgotado;
    assert!(aplicar(&mut x.n, 12 * MIN, "res", id, r).aceptada());
    assert!(x.n.heroe_herido(ana.1) && !x.n.heroe_herido(beto.1), "si se agota el tiempo gana el defensor");
    let carga = |c: u64, r| x.n.ejercito(c).unwrap().columna.carga.get(&r).copied().unwrap_or(0);
    assert_eq!((carga(ana.0, asentamiento::Recurso::Piedra), carga(beto.0, asentamiento::Recurso::Piedra)), (16_000, 15_000));
}

// ───────────────────────────── 5. Los plazos ─────────────────────────────

fn citas_de_batalla(n: &Nucleo) -> Vec<(Instante, u8, SucesoBatalla)> {
    n.estado().cola.volcar().into_iter().filter(|e| n.estado().generaciones.es_vigente(e.clave)).filter_map(|e| if let Carga::Batalla(s) = e.carga { Some((e.instante, e.prioridad, s)) } else { None }).collect()
}

fn libres(x: &Choque) {
    for col in [x.ana.0, x.beto.0] {
        let e = x.n.ejercito(col).unwrap();
        assert!(!e.en_batalla && x.n.en_el_mapa(col), "la columna {col} volvió al mundo");
    }
    assert_eq!([candado(&x.n, x.ana.1, x.fuerte[0]), candado(&x.n, x.ana.1, x.fuerte[1]), candado(&x.n, x.beto.1, x.debil)], [None; 3]);
    assert!(!x.n.heroe_herido(x.ana.1) && !x.n.heroe_herido(x.beto.1), "fallida: nadie gana ni pierde");
}

#[test]
fn una_batalla_que_nadie_asigna_falla_a_los_cinco_minutos_sin_castigo_y_a_su_hora_exacta() {
    let (mut x, id) = batalla_abierta();
    x.n.avanzar_hasta(15 * MIN - 1);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Convocando);
    assert!(x.n.heroe_en_batalla(x.ana.1));
    x.n.avanzar_hasta(15 * MIN);
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.cerrada_en), (EstadoBatalla::Fallida, Some(15 * MIN)));
    assert_eq!(hechos(&x.n, "batalla.fallida").len(), 1);
    assert_eq!(hechos(&x.n, "batalla.fallida")[0].0, 15 * MIN);
    libres(&x);
    // Una batalla que vence en un instante no bloquea en ese mismo instante: las órdenes de ese instante ya ven la columna libre.
    assert!(x.n.aplicar_en(15 * MIN, Peticion::nueva("ana", "m", Comando::MarcharA { ejercito: x.ana.0, destino: c(20, 2) })).aceptada());
    // Queda la retirada, a la hora de retención desde el cierre, y nada más.
    assert_eq!(citas_de_batalla(&x.n), vec![(15 * MIN + HORA, nucleo::PRIO_BATALLA, SucesoBatalla::Retira)]);
    assert_eq!(msg(&mut x.n, 16 * MIN, "tarde", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", 0, &[x.ana.1]) }).resultado, Resultado::Rechazada { codigo: rechazos::BATALLA_NO_EXISTE, mensaje: format!("batalla-{id}"), detalle: None });
}

#[test]
fn una_asignada_que_nadie_inicia_y_una_en_curso_sin_resultado_fallan_cuando_vence_su_plazo() {
    let (mut x, id) = batalla_abierta();
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[x.ana.1]) }).aceptada());
    assert_eq!(citas_de_batalla(&x.n), vec![(16 * MIN, nucleo::PRIO_BATALLA, SucesoBatalla::Vence)], "asignarla reprograma el plazo: la cita vieja murió con su generación");
    x.n.avanzar_hasta(16 * MIN - 1);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Asignada);
    x.n.avanzar_hasta(16 * MIN);
    assert_eq!((x.n.batalla(id).unwrap().estado, x.n.batalla(id).unwrap().cerrada_en), (EstadoBatalla::Fallida, Some(16 * MIN)));
    libres(&x);

    // En curso: la duración máxima (15 min) más el margen (5 min) desde el inicio.
    let (mut x, id) = batalla_abierta();
    en_curso(&mut x.n, id, 11 * MIN, &[x.ana.1]);
    assert_eq!(x.n.batalla(id).unwrap().expira_en, 31 * MIN);
    x.n.avanzar_hasta(31 * MIN - 1);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::EnCurso);
    // Al llegar el instante exacto del plazo, la batalla ya está fallida (409: no está en curso) y el resultado se rechaza.
    let r = resultado(&x.n, id, Lado::Atacante, 1);
    let (v, h) = (x.n.version(), x.n.hash_estado());
    let tarde = aplicar(&mut x.n, 31 * MIN, "tarde", id, r);
    assert_eq!(codigo(&tarde), rechazos::BATALLA_ESTADO_INVALIDO);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Fallida);
    assert!(x.n.version() > v && x.n.hash_estado() != h, "lo que cambió fue el vencimiento, no el rechazo");
    libres(&x);
    assert_eq!(soldados(&x.n, x.ana.1, x.fuerte[0]), completa(Tropa::EspadachinesBronce), "ni una baja");
}

#[test]
fn la_convocatoria_de_un_asedio_y_los_plazos_son_citas_de_prioridad_uno_sin_eventos_por_entidad_ociosa() {
    // Sin batallas la cola no guarda ninguna cita de batalla.
    let x = choque();
    assert!(citas_de_batalla(&x.n).is_empty());
    let (mut x, id) = batalla_abierta();
    let b = x.n.batalla(id).unwrap();
    assert_eq!(b.convocatoria_hasta, None);
    // Cerrada y retirada, la cola queda como estaba.
    x.n.avanzar_hasta(15 * MIN + HORA);
    assert!(x.n.batalla(id).is_none() && citas_de_batalla(&x.n).is_empty());
}

// ───────────────────────────── 6. Las salidas ─────────────────────────────

fn salida(intento: &str, revision: u32, heroe: u64, motivo: MotivoSalida, derrotado: bool, escuadras: Vec<EscuadraDeSalida>) -> SalidaBatalla {
    SalidaBatalla { intento: intento.into(), revision, heroe, motivo, derrotado, escuadras }
}

#[test]
fn quien_no_llega_a_conectarse_sale_sin_castigo_la_revision_sube_y_sin_humanos_se_cancela() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
    // Solo se sale así antes de empezar, el servidor de la asignación y quien combata.
    x.n.avanzar_hasta(12 * MIN);
    let antes = rastro(&x.n);
    let sale = |x: &mut Choque, i: &str, s: SalidaBatalla| msg(&mut x.n, 12 * MIN, i, Comando::RegistrarSalida { batalla: id, salida: s });
    assert_eq!(codigo(&sale(&mut x, "s0", salida("a1", 0, 9_999, MotivoSalida::NoConectado, false, vec![]))), rechazos::BATALLA_NO_COMBATE, "no combate en ella");
    assert_eq!(codigo(&sale(&mut x, "s1", salida("a2", 0, beto.1, MotivoSalida::NoConectado, false, vec![]))), rechazos::BATALLA_SERVIDOR_AJENO, "otro intento");
    assert_eq!(codigo(&sale(&mut x, "s2", salida("a1", 0, beto.1, MotivoSalida::Eliminado, false, vec![]))), rechazos::BATALLA_ESTADO_INVALIDO, "eliminado solo con la partida en curso");
    assert_eq!(rastro(&x.n), antes);
    // Beto (un bot) no llega: la batalla vuelve a `convocando` con el ticket sin él y una revisión más; su columna queda libre.
    let r = sale(&mut x, "s3", salida("a1", 0, beto.1, MotivoSalida::NoConectado, false, vec![]));
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.ticket.revision, b.asignacion.is_none(), b.expira_en), (EstadoBatalla::Convocando, 1, true, 12 * MIN + 5 * MIN), "plazo de asignación otra vez");
    assert!(b.ticket.defensor.participantes.is_empty() && b.salio(beto.1));
    assert_eq!(hechos(&x.n, "batalla.revisada").len(), 1);
    assert!(!x.n.ejercito(beto.0).unwrap().en_batalla && x.n.ejercito(ana.0).unwrap().en_batalla, "su columna deja de estar quieta; la de ana sigue");
    assert_eq!(candado(&x.n, beto.1, x.debil), None);
    assert_eq!(citas_de_batalla(&x.n), vec![(17 * MIN, nucleo::PRIO_BATALLA, SucesoBatalla::Vence)]);
    assert_eq!(x.n.token_de_jugador(ana.1, id), nucleo::TokenDeJugador::SinToken, "la asignación y los tokens anteriores dejan de valer");
    // Repetir la salida de quien ya salió: bien y sin cambios (se mira antes de comprobar la asignación, que ya no existe).
    let antes = rastro(&x.n);
    assert_eq!(sale(&mut x, "s3-otra-vez", salida("a1", 0, beto.1, MotivoSalida::NoConectado, false, vec![])).resultado, Resultado::SinCambios);
    assert_eq!(rastro(&x.n), antes);
    // Quien salió no vuelve a entrar: en una campal entre columnas ya no entra nadie de fuera, y eso se mira antes (hallazgo 45: antes se mandaba desde otra cuenta y
    // se rechazaba por no ser suyo). «Ya salió» lo prueban `combate::ciclo` (`b.unirse` tras salir) y `bajarse` más abajo.
    assert_eq!(codigo(&x.n.aplicar_en(12 * MIN + 1, Peticion::nueva("beto", "u0", Comando::UnirseABatalla { heroe: beto.1, batalla: id, lado: None, escuadras: vec![] }))), rechazos::BATALLA_NADIE_DE_FUERA);
    // La asignación vieja ya no vale; la nueva, con la revisión 1.
    assert_eq!(codigo(&msg(&mut x.n, 13 * MIN, "as-vieja", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a3", 0, &[ana.1]) })), rechazos::BATALLA_REVISION_VIEJA);
    assert!(msg(&mut x.n, 13 * MIN, "as-nueva", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a3", 1, &[ana.1]) }).aceptada());
    // Ana, el último humano, tampoco llega: se cancela sin castigo y se sueltan todos los candados.
    let r = sale(&mut x, "s4", salida("a3", 1, ana.1, MotivoSalida::NoConectado, false, vec![]));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Cancelada);
    assert_eq!(hechos(&x.n, "batalla.cancelada").len(), 1);
    libres(&x);
}

#[test]
fn con_la_partida_en_curso_la_salida_aplica_las_bajas_hiere_al_derrotado_y_el_resultado_ya_no_la_repite() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    en_curso(&mut x.n, id, 11 * MIN, &[ana.1]);
    let autorizadas = completa(Tropa::MiliciaLanceros);
    let sale = |x: &mut Choque, i: &str, s: SalidaBatalla| msg(&mut x.n, 12 * MIN, i, Comando::RegistrarSalida { batalla: id, salida: s });
    x.n.avanzar_hasta(12 * MIN);
    let antes = rastro(&x.n);
    // Las escuadras tienen que ser suyas, no repetirse y cerrar sobre lo autorizado.
    let (fuerte0, debil) = (x.fuerte[0], x.debil);
    let mala = |e: Vec<EscuadraDeSalida>| salida("a1", 0, beto.1, MotivoSalida::Eliminado, true, e);
    let e = |escuadra: u64, supervivientes: i64, muertos: i64| EscuadraDeSalida { escuadra, supervivientes, muertos };
    assert_eq!(codigo(&sale(&mut x, "s1", mala(vec![e(fuerte0, 1, 1)]))), rechazos::BATALLA_SALIDA_INVALIDA, "la escuadra es de ana");
    assert_eq!(codigo(&sale(&mut x, "s2", mala(vec![e(debil, 1, 1), e(debil, 1, 1)]))), rechazos::BATALLA_SALIDA_INVALIDA, "repetida");
    assert_eq!(codigo(&sale(&mut x, "s3", mala(vec![e(debil, 1, 1)]))), rechazos::BATALLA_SALIDA_INVALIDA, "no cierra sobre lo autorizado");
    assert_eq!(codigo(&sale(&mut x, "s3b", mala(vec![]))), rechazos::BATALLA_SALIDA_INCOMPLETA, "tiene que nombrar todas sus escuadras");
    assert_eq!(codigo(&sale(&mut x, "s4", salida("a1", 0, beto.1, MotivoSalida::NoConectado, false, vec![]))), rechazos::BATALLA_ESTADO_INVALIDO, "no_conectado solo antes de empezar");
    assert_eq!(rastro(&x.n), antes);
    let r = sale(&mut x, "s5", mala(vec![e(debil, 10, autorizadas - 10)]));
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.ticket.revision, b.salidas.len(), b.salio(beto.1)), (EstadoBatalla::EnCurso, 0, 1, true), "el ticket no cambia");
    assert_eq!(soldados(&x.n, beto.1, x.debil), 10, "las bajas, aplicadas");
    assert!(x.n.heroe_herido(beto.1) && !x.n.heroe_herido(ana.1));
    assert_eq!(candado(&x.n, beto.1, x.debil), None, "libre");
    assert!(!x.n.ejercito(beto.0).unwrap().en_batalla, "su columna ya no está quieta");
    assert_eq!(hechos(&x.n, "batalla.salida").len(), 1);
    // El resultado final cubre solo a los que siguen combatiendo.
    let mut con_todos = resultado(&x.n, id, Lado::Atacante, 3);
    con_todos.por_heroe.push(ResultadoHeroe { heroe: beto.1, participo: true, sobrevivio_al_cierre: false, derrotado: None });
    assert_eq!(codigo(&aplicar(&mut x.n, 13 * MIN, "r1", id, con_todos)), rechazos::BATALLA_RESULTADO_INVALIDO);
    let bueno = resultado(&x.n, id, Lado::Atacante, 3);
    assert_eq!((bueno.por_heroe.len(), bueno.por_escuadra.len()), (1, 2), "ana y sus dos escuadras");
    assert!(aplicar(&mut x.n, 13 * MIN, "r2", id, bueno).aceptada());
    assert_eq!(soldados(&x.n, beto.1, x.debil), 10, "lo suyo no se vuelve a tocar");
    assert_eq!(x.n.heroe(beto.1).unwrap().heroe.herido_hasta, Some(12 * MIN + 2 * MIN), "ni se le hiere dos veces");
    // Los hechos de la batalla nombran a quien combate o combatió en ella (el cursor del TypeScript, paridad P4): beto, que ya salió, oye el resultado.
    let nombrados = |codigo: &str| x.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| e.heroes.clone()).collect::<Vec<_>>();
    let mut ambos = vec![ana.1, beto.1];
    ambos.sort_unstable();
    assert_eq!(nombrados("batalla.abierta"), vec![ambos.clone()]);
    assert_eq!(nombrados("batalla.aplicada"), vec![ambos]);
}

// ───────────────────────────── 7. Unirse ─────────────────────────────

/// Ana (F1, humana, con arqueros) ataca a las 10 min un campamento de bandidos de nivel 2 que tiene a un paso. Devuelve la batalla y el campamento.
struct Bandidos {
    n: Nucleo,
    ana: (u64, u64),
    campamento: u64,
    id: u64,
}

fn contra_bandidos() -> Bandidos {
    let mut n = nucleo_unity();
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto);
    humano(&mut n, ana.1);
    let r = n.aplicar_en(n.ahora(), admin("b1", Comando::ColocarBandidos { posicion: Punto::new(c(10, 2).x + 1_000, c(10, 2).y), nivel: 2 }));
    let campamento = r.creadas[0];
    n.avanzar_hasta(5 * MIN);
    let r = atacar(&mut n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(campamento), false);
    assert!(r.aceptada(), "{r:?}");
    let id = n.batallas().next().expect("se abrió").id;
    Bandidos { n, ana, campamento, id }
}

#[test]
fn contra_un_campamento_de_bandidos_se_juega_un_evento_pve_cualquiera_se_une_como_atacante_y_el_campamento_cae() {
    let mut x = contra_bandidos();
    let (ana, id) = (x.ana, x.id);
    let b = x.n.batalla(id).unwrap();
    // El ticket: un campamento de bandidos y su nivel, sin defensores (lo que hay dentro lo pone Conquest con su plantilla; 2026-12-03); nadie ayuda a los bandidos.
    assert!(matches!(b.ticket.contexto, combate::ciclo::Contexto::CampamentoBandidos { campamento, .. } if u64::from(campamento) == x.campamento));
    assert_eq!((b.ticket.defensor.faccion, b.ticket.defensor.participantes.len(), b.ticket.defensor.sin_heroe.len()), (None, 0, 0));
    let publicado = nucleo::proyeccion::batalla::ticket(&x.n, b);
    let Some(contrato::v1::contexto_estrategico::Tipo::CampamentoBandidos(ctx)) = publicado.contexto_estrategico.and_then(|c| c.tipo) else { panic!("contexto de bandidos") };
    assert_eq!(ctx.nivel, 2, "el nivel del campamento va en el contexto");
    assert_eq!(b.bloqueo.campamento, Some(x.campamento as u32));
    assert_eq!(hechos(&x.n, "evento_pve.abierta").len(), 1);
    assert!(hechos(&x.n, "batalla.abierta").is_empty(), "contra bandidos el prefijo es evento_pve.");
    // Mientras dura, ni el campamento se ataca otra vez ni se simula.
    let otra = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
    dar(&mut x.n, "dg", otra.1, Tropa::EspadachinesBronce);
    humano(&mut x.n, otra.1);
    assert_eq!(codigo(&atacar(&mut x.n, 11 * MIN, "gus", "x1", otra.1, ObjetivoAtaque::Campamento(x.campamento), false)), rechazos::BATALLA_BLOQUEADO);
    // Gus la ve sin ticket pero con su resumen (contrato 0.72.0): un campamento de bandidos, el mismo id que el campamento del mapa, un héroe de 5 y a qué bando unirse.
    let vista = |x: &Bandidos, h: u64| nucleo::proyeccion::propios::batalla(&x.n, x.n.batalla(id).unwrap(), nucleo::proyeccion::propios::Espectador::Heroe(Some(h)));
    let de_gus = vista(&x, otra.1);
    let r = de_gus.resumen.as_ref().expect("resumida");
    let Some(contrato::v1::contexto_estrategico::Tipo::CampamentoBandidos(ctx)) = r.contexto.as_ref().and_then(|c| c.tipo.clone()) else { panic!("contexto de bandidos") };
    assert_eq!(de_gus.bloqueo_campamento_id.as_deref(), Some(ctx.campamento_id.as_str()), "el campamento bloqueado con el id del campamento del mapa");
    assert!(de_gus.ticket.is_none() && de_gus.lado_para_unirse == Some(contrato::v1::LadoId::Atacante as i32));
    let at = r.atacante.as_ref().unwrap();
    assert_eq!((at.heroes, at.capacidad_maxima, r.defensor.as_ref().unwrap().faccion_id.as_deref()), (1, 5, None));

    // Unirse: sin candado de batalla, pero con sus condiciones.
    let une = |x: &mut Bandidos, t: Instante, actor: &str, i: &str, heroe: u64, lado: Option<Lado>| x.n.aplicar_en(t, Peticion::nueva(actor, i, Comando::UnirseABatalla { heroe, batalla: id, lado, escuadras: vec![] }));
    x.n.avanzar_hasta(11 * MIN);
    let antes = rastro(&x.n);
    assert_eq!(codigo(&une(&mut x, 11 * MIN, "ana", "u1", ana.1, None)), rechazos::BATALLA_YA_COMBATE, "ya combate");
    assert_eq!(codigo(&une(&mut x, 11 * MIN, "gus", "u2", ana.1, None)), rechazos::NO_AUTORIZADO, "el héroe es de otro");
    assert_eq!(codigo(&une(&mut x, 11 * MIN, "gus", "u3", otra.1, Some(Lado::Defensor))), rechazos::BATALLA_NADIE_AYUDA_A_BANDIDOS, "nadie ayuda a los bandidos");
    assert_eq!(codigo(&x.n.aplicar_en(11 * MIN, Peticion::nueva("gus", "u4", Comando::UnirseABatalla { heroe: otra.1, batalla: id + 100, lado: None, escuadras: vec![] }))), rechazos::BATALLA_NO_EXISTE);
    assert_eq!(rastro(&x.n), antes);
    let lejos = columna(&mut x.n, "hugo", 2, c(30, 2));
    dar(&mut x.n, "dh", lejos.1, Tropa::EspadachinesBronce);
    assert_eq!(codigo(&une(&mut x, 11 * MIN, "hugo", "u5", lejos.1, None)), rechazos::BATALLA_LEJOS, "a más de radioEncuentro de la batalla");
    assert!(x.n.aplicar_en(11 * MIN, admin("h", Comando::HerirHeroe { heroe: otra.1 })).aceptada());
    assert_eq!(codigo(&une(&mut x, 11 * MIN, "gus", "u6", otra.1, None)), rechazos::BATALLA_INVALIDA, "herido");
    assert!(x.n.aplicar_en(11 * MIN, admin("h2", Comando::HerirHeroe { heroe: lejos.1 })).aceptada());
    x.n.avanzar_hasta(13 * MIN);

    // Gus, que es de una Facción cualquiera, se une como atacante: una incorporación, y el ticket no cambia ni sube de revisión.
    let ticket0 = x.n.batalla(id).unwrap().ticket.clone();
    let r = une(&mut x, 13 * MIN, "gus", "u7", otra.1, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(r.creadas, vec![1], "la secuencia de su incorporación");
    let b = x.n.batalla(id).unwrap();
    assert_eq!(b.ticket, ticket0);
    assert_eq!((b.incorporaciones.len(), b.incorporaciones[0].secuencia, b.incorporaciones[0].lado, b.incorporaciones[0].participante.heroe), (1, 1, Lado::Atacante, otra.1));
    assert_eq!(b.bloqueo.ejercitos, vec![ana.0, otra.0]);
    assert!(x.n.ejercito(otra.0).unwrap().en_batalla && x.n.heroe_en_batalla(otra.1));
    assert_eq!(candado(&x.n, otra.1, x.n.ejercito(otra.0).unwrap().columna.escuadras[0]), Some(id));
    assert_eq!(hechos(&x.n, "evento_pve.refuerzos").len(), 1);
    assert_eq!(x.n.token_de_jugador(otra.1, id), nucleo::TokenDeJugador::SinToken, "combate en ella");
    // Llena el bando (5 héroes por bando): el sexto no entra.
    let mut mas = vec![];
    for k in 0..4 {
        let col = columna(&mut x.n, &format!("c{k}"), 3, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
        dar(&mut x.n, &format!("dc{k}"), col.1, Tropa::MiliciaLanceros);
        mas.push(col);
    }
    for (k, col) in mas.iter().enumerate() {
        let r = une(&mut x, 13 * MIN, &format!("c{k}"), &format!("uu{k}"), col.1, None);
        if k < 3 {
            assert!(r.aceptada(), "{r:?}");
        } else {
            assert_eq!(codigo(&r), rechazos::BATALLA_LADO_LLENO, "ese bando está lleno");
        }
    }
    assert_eq!(x.n.batalla(id).unwrap().incorporaciones.len(), 4);
    assert_eq!(vista(&x, mas[3].1).resumen.unwrap().atacante.unwrap().heroes, 5, "el resumen dice que ya no queda hueco");
    assert_eq!(x.n.incorporaciones_vigentes(id).iter().map(|i| i.secuencia).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    assert_eq!(x.n.ticket_publicado(id).map(|t| t.revision), Some(0));

    // Juegan y ganan: el campamento desaparece y paga su botín (nivel 2) a cada héroe atacante, al carro de su columna.
    en_curso(&mut x.n, id, 14 * MIN, &[ana.1]);
    let res = resultado(&x.n, id, Lado::Atacante, 3);
    assert_eq!(res.por_heroe.len(), 5, "los héroes de las incorporaciones también");
    let heridos0 = x.n.heroe_herido(ana.1);
    assert!(aplicar(&mut x.n, 15 * MIN, "res", id, res).aceptada());
    assert!(x.n.campamento_de_bandidos(x.campamento).is_none());
    use asentamiento::Recurso::{Madera, Oro, Piedra, Trigo};
    let carga = |col: u64, r| x.n.ejercito(col).unwrap().columna.carga.get(&r).copied().unwrap_or(0);
    let total = |r| [ana.0, otra.0].into_iter().chain(mas.iter().take(3).map(|m| m.0)).map(|col| carga(col, r)).sum::<i64>();
    let nivel = &combate::Reglas::cargar().bandidos.niveles[1];
    assert_eq!([Madera, Piedra, Trigo].map(total), [5 * nivel.botin_por_heroe, 5 * nivel.botin_por_heroe, 5 * nivel.trigo_por_heroe], "madera, piedra y trigo del nivel 2 por héroe, repartidos por rondas entre las cinco columnas");
    assert_eq!(total(Oro), 0, "los bandidos ya no dan oro");
    assert_eq!(hechos(&x.n, "evento_pve.aplicada").len(), 1);
    // Los objetos: la tabla de bandidos de su nivel, a cada héroe, como con números; la tabla `unity` no se tira contra bandidos (decisión del autor del 2026-11-12).
    let botines = comun::botines(&x.n);
    assert!(botines.iter().all(|b| b.origen == "bandidos") && !botines.is_empty(), "{botines:?}");
    // Y los de las Eras IV y V (Tecnologia_Aedas §2.1): el bando atacante lleva cinco héroes, y entre ellos el Rey de su Facción.
    let logros = vec![(Contador::BandidosCampamentosDestruidos, 1), (Contador::BatallasLibradas, 1), (Contador::BatallasConTresHeroes, 1), (Contador::BatallasConRey, 1)];
    assert_eq!(comun::logros_de_hechos(&x.n), logros, "el campamento destruido por Unity cuenta (6B)");
    // Solo la experiencia de bandidos (1 ÷ nivel 1) para la Facción atacante, no la de la batalla: el mismo premio que con números (5C-4).
    assert_eq!((x.n.faccion(1).map(|f| f.experiencia), x.n.faccion(3).map_or(0, |f| f.experiencia)), (Some(1_000), 0));
    assert!(!heridos0 && !x.n.heroe_herido(ana.1), "gana el atacante");
    for col in [ana.0, otra.0].into_iter().chain(mas.iter().take(3).map(|m| m.0)) {
        assert!(!x.n.ejercito(col).unwrap().en_batalla);
    }
    assert!(!x.n.ejercito(mas[3].0).unwrap().en_batalla, "la que no entró nunca estuvo apartada");
    assert_eq!(x.n.estado().combate.reaparecen.len() + x.n.estado().combate.bandidos.len(), x.n.estado().combate.reaparecen.len(), "el campamento destruido no está");
}

#[test]
fn en_una_batalla_campal_nadie_de_fuera_se_une() {
    let (mut x, id) = batalla_abierta();
    let otra = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
    dar(&mut x.n, "dg", otra.1, Tropa::EspadachinesBronce);
    x.n.avanzar_hasta(11 * MIN);
    let antes = rastro(&x.n);
    let r = x.n.aplicar_en(11 * MIN, Peticion::nueva("gus", "u1", Comando::UnirseABatalla { heroe: otra.1, batalla: id, lado: Some(Lado::Atacante), escuadras: vec![] }));
    assert_eq!(codigo(&r), rechazos::BATALLA_NADIE_DE_FUERA);
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("nadie de fuera")), "{r:?}");
    assert_eq!(rastro(&x.n), antes);
}

// ───────────────────────────── 8. Retención, fotos y determinismo ─────────────────────────────

#[test]
fn una_cerrada_se_conserva_una_hora_para_repetir_su_resultado_y_luego_sale_del_estado_y_va_al_historico() {
    let (mut x, id) = batalla_abierta();
    en_curso(&mut x.n, id, 11 * MIN, &[x.ana.1]);
    let res = resultado(&x.n, id, Lado::Atacante, 1);
    assert!(aplicar(&mut x.n, 14 * MIN, "res", id, res.clone()).aceptada());
    assert_eq!(citas_de_batalla(&x.n), vec![(14 * MIN + HORA, nucleo::PRIO_BATALLA, SucesoBatalla::Retira)], "al cerrarse solo queda la retirada");
    // Durante la hora se repite el resultado idéntico (bien, sin cambios) y se consulta.
    x.n.avanzar_hasta(14 * MIN + HORA - 1);
    repetido(&mut x.n, 14 * MIN + HORA - 1, "otra-vez", Comando::AplicarResultado { batalla: id, resultado: res.clone() });
    assert!(x.n.batalla(id).is_some() && x.n.tomar_batallas_retiradas().is_empty());
    // A la hora exacta sale del estado y de la cola; lo retirado se recoge una vez para el histórico.
    x.n.avanzar_hasta(14 * MIN + HORA);
    assert!(x.n.batalla(id).is_none() && citas_de_batalla(&x.n).is_empty());
    assert_eq!(hechos(&x.n, "batalla.retirada")[0].0, 14 * MIN + HORA);
    let retiradas = x.n.tomar_batallas_retiradas();
    assert_eq!((retiradas.len(), retiradas[0].id, retiradas[0].estado, retiradas[0].resultado.as_ref()), (1, id, EstadoBatalla::Aplicada, Some(&res)));
    assert!(x.n.tomar_batallas_retiradas().is_empty());
    // Después de retirada no existe para el contrato: ni siquiera un resultado idéntico.
    assert_eq!(rechazado(&mut x.n, 14 * MIN + HORA + 1, "tarde", Comando::AplicarResultado { batalla: id, resultado: res }), rechazos::BATALLA_NO_EXISTE);
    assert!(x.n.batallas_pendientes().is_empty() && x.n.batallas().next().is_none());
}

/// La batalla del campo a mitad de partida: asignada con su token, en curso, con una incorporación... no; con una salida y un resultado pendiente.
fn a_mitad() -> (Nucleo, u64) {
    let mut x = contra_bandidos();
    let otra = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
    dar(&mut x.n, "dg", otra.1, Tropa::EspadachinesBronce);
    assert!(x.n.aplicar_en(11 * MIN, Peticion::nueva("gus", "u", Comando::UnirseABatalla { heroe: otra.1, batalla: x.id, lado: None, escuadras: vec![] })).aceptada());
    en_curso(&mut x.n, x.id, 12 * MIN, &[x.ana.1]);
    assert!(msg(&mut x.n, 13 * MIN, "tk", Comando::RegistrarTokens { batalla: x.id, intento: "a1".into(), tokens: vec![Token { heroe: x.ana.1, token: "otro".into(), expira_en: 5 }] }).aceptada());
    (x.n, x.id)
}

fn reglas_unity() -> Reglas {
    Reglas { batallas_en_unity: true, ..comun::reglas() }
}

#[test]
fn la_foto_a_mitad_de_una_batalla_recupera_lo_mismo_y_cada_campo_cambia_el_hash() {
    let (n, id) = a_mitad();
    let reglas = reglas_unity();
    let bytes = n.estado().serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let vuelta = nucleo::Estado::deserializar(&bytes, &reglas, "hash-de-prueba").unwrap();
    assert_eq!(vuelta.serializar(), bytes, "serializar → deserializar → serializar es idéntico");
    assert_eq!(vuelta.batallas, n.estado().batallas);
    assert_eq!(vuelta.hash(), n.hash_estado());
    // Las reglas tienen que ser las mismas (el interruptor de los servidores de batalla es una regla).
    assert!(nucleo::Estado::deserializar(&bytes, &comun::reglas(), "hash-de-prueba").is_err(), "sin servidores de batalla las reglas no coinciden");
    assert!(nucleo::Estado::deserializar(&bytes[..bytes.len() - 7], &reglas, "hash-de-prueba").is_err(), "truncada");

    // Cada campo del estado de las batallas cambia el hash (y ninguno coincide con otro cambio).
    type Cambio = (&'static str, Box<dyn Fn(&mut nucleo::Estado)>);
    let batalla = move |f: fn(&mut combate::ciclo::Batalla)| -> Box<dyn Fn(&mut nucleo::Estado)> { Box::new(move |s| f(s.batallas.batallas.get_mut(&id).unwrap())) };
    let cambios: Vec<Cambio> = vec![
        ("estado", batalla(|b| b.estado = EstadoBatalla::Asignada)),
        ("iniciada_por", batalla(|b| b.iniciada_por += 1)),
        ("punto", batalla(|b| b.punto.x += 1)),
        ("revision", batalla(|b| b.ticket.revision += 1)),
        ("duracion", batalla(|b| b.ticket.duracion_maxima += 1)),
        ("contexto", batalla(|b| b.ticket.contexto = combate::ciclo::Contexto::SaqueoPueblo { pueblo: 1, punto: Punto::new(0, 0) })),
        ("capacidad", batalla(|b| b.ticket.atacante.capacidad += 1)),
        ("faccion_del_bando", batalla(|b| b.ticket.defensor.faccion = Some(9))),
        ("controlador", batalla(|b| b.ticket.atacante.participantes[0].controlador = Controlador::Bot)),
        ("efectivos", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].efectivos -= 1)),
        ("tropa", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].tropa = Tropa::Arqueros)),
        ("escuadra.nivel", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].nivel += 1)),
        ("escuadra.experiencia", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].experiencia += 1)),
        ("escuadra.moral", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].moral -= 1)),
        ("escuadra.formacion", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].formacion = 3)),
        ("escuadra.formaciones", batalla(|b| b.ticket.atacante.participantes[0].escuadras[0].formaciones ^= 0b10)),
        ("plaza", batalla(|b| b.ticket.plaza = Some(combate::ciclo::PlazaCongelada { layout_version: 3, unidades_por_celda: 3, edificios: vec![], recintos: vec![] }))),
        ("sin_heroe", batalla(|b| b.ticket.defensor.sin_heroe.push(combate::ciclo::EscuadraEnBatalla::sin_dueno(99, Tropa::Granjeros, 10)))),
        ("incorporacion.lado", batalla(|b| b.incorporaciones[0].lado = Lado::Defensor)),
        ("incorporacion.secuencia", batalla(|b| b.incorporaciones[0].secuencia += 1)),
        ("salidas", batalla(|b| b.salidas.push(combate::ciclo::Salida { heroe: 1, motivo: MotivoSalida::Abandono, derrotado: true, en: 3 }))),
        ("bloqueo.ejercitos", batalla(|b| b.bloqueo.ejercitos.push(77))),
        ("bloqueo.caravanas", batalla(|b| b.bloqueo.caravanas.push(77))),
        ("bloqueo.asentamiento", batalla(|b| b.bloqueo.asentamiento = Some(3))),
        ("bloqueo.pueblo", batalla(|b| b.bloqueo.pueblo = Some(3))),
        ("expira_en", batalla(|b| b.expira_en += 1)),
        ("convocatoria_hasta", batalla(|b| b.convocatoria_hasta = Some(5))),
        ("iniciada_en", batalla(|b| b.iniciada_en = None)),
        ("aplicada_en", batalla(|b| b.aplicada_en = Some(1))),
        ("cerrada_en", batalla(|b| b.cerrada_en = Some(1))),
        ("asignacion.token", batalla(|b| b.asignacion.as_mut().unwrap().tokens[0].token.push('x'))),
        ("asignacion.puerto", batalla(|b| b.asignacion.as_mut().unwrap().instancia.puerto += 1)),
        ("asignacion.servidor", batalla(|b| b.asignacion.as_mut().unwrap().servidor.push('x'))),
        ("asignacion.ninguna", batalla(|b| b.asignacion = None)),
        ("resultado", batalla(|b| b.estado = EstadoBatalla::Cancelada)),
        ("ninguna", Box::new(move |s| {
            s.batallas.batallas.remove(&id);
        })),
        ("plan_en_pausa", Box::new(|s| s.ejercitos.values_mut().next().unwrap().plan_en_pausa = Some(nucleo::PlanEnPausa { desde: 1, velocidad: 2, plan: Default::default() }))),
        ("en_batalla", Box::new(|s| s.ejercitos.values_mut().next().unwrap().en_batalla ^= true)),
        ("reserva", Box::new(|s| s.militar.heroes.values_mut().next().unwrap().heroe.escuadras[0].reserva_batalla = None)),
    ];
    let base = n.hash_estado();
    let mut vistos = BTreeSet::from([base]);
    for (nombre, cambio) in &cambios {
        let mut e = nucleo::Estado::deserializar(&bytes, &reglas, "hash-de-prueba").unwrap();
        cambio(&mut e);
        assert!(vistos.insert(e.hash()), "el cambio «{nombre}» no cambia el hash (o coincide con otro)");
        // Y lo que cambia se serializa y se lee igual.
        let otra = nucleo::Estado::deserializar(&e.serializar(), &reglas, "hash-de-prueba").unwrap();
        assert_eq!(otra.hash(), e.hash(), "«{nombre}» no vuelve igual de la foto");
    }
    // Un resultado distinto también cambia el hash.
    let mut e = nucleo::Estado::deserializar(&bytes, &reglas, "hash-de-prueba").unwrap();
    let mut res = resultado(&n, id, Lado::Atacante, 1);
    e.batallas.batallas.get_mut(&id).unwrap().resultado = Some(res.clone());
    let h1 = e.hash();
    res.por_heroe[0].derrotado = Some(true);
    e.batallas.batallas.get_mut(&id).unwrap().resultado = Some(res);
    assert_ne!(e.hash(), h1);
    assert_eq!(nucleo::Estado::deserializar(&e.serializar(), &reglas, "hash-de-prueba").unwrap().hash(), e.hash());
}

fn arranque_persistente() -> Arranque {
    let mut a = comun::arranque(comun::reticula(40, 5));
    a.reglas = reglas_unity();
    a.ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    a
}

#[test]
fn una_foto_con_la_batalla_asignada_y_el_registro_reconstruyen_el_mismo_mundo_y_los_plazos_vencen_a_su_hora() {
    let dir = tempfile::tempdir().unwrap();
    let ana_y_el_resto = |n: &mut Nucleo| {
        let ana = columna(n, "ana", 1, c(10, 2));
        dar(n, "d1", ana.1, Tropa::ArquerosCompuesto);
        humano(n, ana.1);
        let b = n.aplicar_en(n.ahora(), admin("b1", Comando::ColocarBandidos { posicion: Punto::new(c(10, 2).x + 1_000, c(10, 2).y), nivel: 1 })).creadas[0];
        (ana, b)
    };
    // El mundo que no se interrumpe.
    let sin_parar = {
        let mut n = Nucleo::nuevo(arranque_persistente());
        let (ana, b) = ana_y_el_resto(&mut n);
        assert!(atacar(&mut n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(b), false).aceptada());
        let id = n.batallas().next().unwrap().id;
        let revision = n.batalla(id).unwrap().ticket.revision;
        assert!(msg(&mut n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
        assert!(msg(&mut n, 11 * MIN + 30_000, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
        n.avanzar_hasta(40 * MIN);
        (n.hash_estado(), n.batalla(id).unwrap().clone())
    };
    assert_eq!(sin_parar.1.estado, EstadoBatalla::Fallida, "el resultado no llegó a tiempo");
    // El que se apaga a mitad de partida, con una foto después de asignarla.
    let (a_mitad, id, ana) = {
        let mut n = Nucleo::con_persistencia(arranque_persistente(), dir.path(), Default::default()).unwrap();
        let (ana, b) = ana_y_el_resto(&mut n);
        assert!(atacar(&mut n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(b), false).aceptada());
        let id = n.batallas().next().unwrap().id;
        let revision = n.batalla(id).unwrap().ticket.revision;
        assert!(msg(&mut n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
        n.foto_ahora();
        assert!(msg(&mut n, 11 * MIN + 30_000, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
        assert!(n.metricas().ordenes_aceptadas >= 7, "los mensajes del servidor de batalla entran al registro como las demás órdenes");
        n.apagar().unwrap();
        (n.hash_estado(), id, ana)
    };
    let mut n = Nucleo::con_persistencia(arranque_persistente(), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo, con la batalla en curso");
    let b = n.batalla(id).unwrap();
    assert_eq!((b.estado, b.iniciada_en, b.expira_en), (EstadoBatalla::EnCurso, Some(11 * MIN + 30_000), 11 * MIN + 30_000 + 20 * MIN));
    assert!(n.ejercito(ana.0).unwrap().en_batalla && n.heroe_en_batalla(ana.1));
    // El plazo vence a su hora aunque se recuperara de una foto y de un registro.
    n.avanzar_hasta(11 * MIN + 30_000 + 20 * MIN - 1);
    assert_eq!(n.batalla(id).unwrap().estado, EstadoBatalla::EnCurso);
    n.avanzar_hasta(40 * MIN);
    assert_eq!(n.batalla(id).unwrap(), &sin_parar.1);
    assert_eq!(n.hash_estado(), sin_parar.0);
    n.apagar().unwrap();
}

/// Un guion de dos batallas con las órdenes en instantes fijos: `avanzar` solo decide cómo se mueve el reloj entre ellas.
fn guion(avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    avanzar(&mut x.n, 10 * MIN);
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    avanzar(&mut x.n, 11 * MIN);
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
    avanzar(&mut x.n, 12 * MIN);
    assert!(msg(&mut x.n, 12 * MIN, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    avanzar(&mut x.n, 14 * MIN);
    let res = resultado(&x.n, id, Lado::Atacante, 4);
    assert!(aplicar(&mut x.n, 14 * MIN, "res", id, res).aceptada());
    // La segunda: contra bandidos, y nadie la asigna.
    avanzar(&mut x.n, 20 * MIN);
    let b = x.n.aplicar_en(20 * MIN, admin("b1", Comando::ColocarBandidos { posicion: Punto::new(c(10, 2).x, c(10, 2).y + 1_000), nivel: 3 })).creadas[0];
    avanzar(&mut x.n, 21 * MIN);
    assert!(atacar(&mut x.n, 21 * MIN, "ana", "a2", ana.1, ObjetivoAtaque::Campamento(b), false).aceptada());
    x.n.avanzar_hasta(3 * HORA);
    x.n
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let normal = guion(&|n, t| n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), guion(&|n, t| n.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), guion(&|_, _| {}).hash_estado(), "acelerado: las órdenes llevan su instante");
    let a_trozos = guion(&|n, t| {
        let ahora = n.ahora();
        for s in 1..=5 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    // El guion hizo lo que se espera: una aplicada y una fallida, ya retiradas al cabo de la hora, y sin citas pendientes.
    assert!(normal.batallas().next().is_none() && citas_de_batalla(&normal).is_empty());
    for h in ["batalla.abierta", "batalla.asignada", "batalla.en_curso", "batalla.aplicada", "evento_pve.abierta", "evento_pve.fallida", "batalla.retirada"] {
        assert!(!hechos(&normal, h).is_empty(), "el guion no produjo «{h}»");
    }
    assert_eq!(hechos(&normal, "batalla.retirada").len(), 2);
}

/// Una batalla de bot contra bot (también va a Unity, sin tokens) con las órdenes en instantes fijos.
fn guion_de_bots(avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    assert!(x.n.aplicar_en(MIN, admin("bot", Comando::FijarControlador { heroe: ana.1, controlador: Controlador::Bot })).aceptada());
    avanzar(&mut x.n, 10 * MIN);
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    avanzar(&mut x.n, 11 * MIN);
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[]) }).aceptada());
    avanzar(&mut x.n, 12 * MIN);
    assert!(msg(&mut x.n, 12 * MIN, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    avanzar(&mut x.n, 14 * MIN);
    let res = resultado(&x.n, id, Lado::Atacante, 4);
    assert!(aplicar(&mut x.n, 14 * MIN, "res", id, res).aceptada());
    x.n.avanzar_hasta(3 * HORA);
    x.n
}

#[test]
fn una_batalla_de_bot_contra_bot_da_el_mismo_hash_normal_acelerado_y_a_trozos_y_su_foto_vuelve_igual() {
    let normal = guion_de_bots(&|n, t| n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), guion_de_bots(&|_, _| {}).hash_estado(), "acelerado");
    let a_trozos = guion_de_bots(&|n, t| {
        let ahora = n.ahora();
        for s in 1..=5 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares");
    assert!(normal.batallas().next().is_none() && citas_de_batalla(&normal).is_empty(), "aplicada y retirada, sin citas pendientes");
    assert_eq!((hechos(&normal, "batalla.aplicada").len(), hechos(&normal, "combate.resuelto").len()), (1, 0));
    let bytes = normal.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &reglas_unity(), "hash-de-prueba").unwrap();
    assert_eq!(vuelta.serializar(), bytes);
}

// ═════════════════════════════ El mundo real ═════════════════════════════

use asentamiento::catalogo::Tipo;
use asentamiento::pueblos::EstadoPueblo;
use asentamiento::Recurso::{self, *};
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use militar::heroe::Residencia;
use militar::presencia::Ubicacion;
use mundo::Mundo;
use rutas::Rutas;
use std::sync::Arc;

type M = (Arc<Mundo>, Arc<Rutas>);

/// El mundo acordado (`comun::real::mundo`, que se niega con otro; revisión del 2026-11-29, hallazgo 26: esta copia tomaba el primer `mundo-*.bin` de la carpeta).
fn mundo() -> Option<&'static M> {
    comun::real::mundo()
}

macro_rules! con_mundo {
    () => {
        match mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn arranque_mundo(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: reglas_unity(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

fn campamento_mas_cercano(m: &Mundo, p: Punto) -> u32 {
    (0..m.campamentos().len()).min_by_key(|&i| campamento(m, i).dist2(p)).unwrap() as u32
}

/// Un sitio verde con mucho bosque a 10 u del campamento `i`: una plaza que no cae en ruinas por falta de madera.
fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    let c = campamento(m, i);
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r as i64, g as i32);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento {i}");
}

fn fundar(n: &mut Nucleo, t: Instante, nombre: &str, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, admin(&format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("f-{nombre}"), Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

/// Dos plazas de Facciones distintas (F1 con «ana» junto al campamento 0, F2 con «beto» junto al 3) sobre un núcleo con servidores de batalla.
struct Esc {
    n: Nucleo,
    a: u64,
    b: u64,
    cuenta: u64,
}

impl Esc {
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        // Andamiaje (5E): una orden de plaza de quien mandaba en ella antes del sistema 5 se da como administración (`comun::mandaba`), salvo con la cuenta precedida de «!», que la da
        // tal cual (para probar el candado de batalla, que la administración no lleva).
        let (actor, andamiaje) = actor.strip_prefix('!').map_or((actor, true), |a| (a, false));
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        self.n.aplicar_en(self.n.ahora(), if actor == "admin" || andamiaje && comun::mandaba(&self.n, actor, &p.comando) { p.de_admin() } else { p })
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    /// Deja pasar el día de protección con que nacen las plazas (Doc 1.2).
    fn sin_proteccion(&mut self) {
        for plaza in [self.a, self.b] {
            if let Some(h) = self.n.protegida_hasta(plaza) {
                self.n.avanzar_hasta(h.max(self.n.ahora()));
            }
        }
    }
    fn pos(&self, plaza: u64) -> Punto {
        self.n.estado().asentamientos[&plaza].posicion
    }
    fn dar(&mut self, plaza: u64, recurso: Recurso, cantidad: i64) {
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
    /// Un héroe humano de la cuenta, ciudadano de `faccion`, que reside en la plaza y está dentro.
    fn heroe_en(&mut self, m: &Mundo, cuenta: &str, faccion: u32, plaza: u64) -> u64 {
        let campamento = campamento_mas_cercano(m, self.pos(plaza));
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }
    /// Escuadras completas de esas tropas para el héroe, en su campamento, y su loadout activo las lleva: defiende en persona.
    fn defensor(&mut self, heroe: u64, tropas: &[Tropa]) -> Vec<u64> {
        let ids: Vec<u64> = tropas.iter().map(|&t| self.ok("admin", Comando::DarEscuadra { heroe, tropa: t, cantidad: completa(t) }).creadas[0]).collect();
        let loadout = self.n.heroe(heroe).unwrap().heroe.loadouts[0].id;
        self.ok("admin", Comando::GuardarLoadout { heroe, loadout: Some(loadout), nombre: "Default".into(), escuadras: ids.clone(), activo: Some(true) });
        ids
    }
    /// Un ejército de administración de `cuenta`/`faccion` a 2 u de `p`, con las tropas dadas y su héroe humano.
    fn ejercito(&mut self, cuenta: &str, faccion: u32, p: Punto, tropas: &[Tropa]) -> (u64, u64) {
        let (col, h) = columna(&mut self.n, cuenta, faccion, Punto::new(p.x + 1_000, p.y));
        for &t in tropas {
            self.ok("admin", Comando::DarEscuadra { heroe: h, tropa: t, cantidad: completa(t) });
        }
        humano(&mut self.n, h);
        (col, h)
    }
    fn atacar(&mut self, actor: &str, heroe: u64, objetivo: ObjetivoAtaque, guerra: bool) -> Respuesta {
        self.cuenta += 1;
        let t = self.n.ahora();
        atacar(&mut self.n, t, actor, &format!("o{}", self.cuenta), heroe, objetivo, guerra)
    }
    fn carga(&self, columna: u64, r: Recurso) -> i64 {
        self.n.ejercito(columna).unwrap().columna.carga.get(&r).copied().unwrap_or(0)
    }
}

fn montar(m: &M, semilla: u64) -> Esc {
    montar_con(Nucleo::nuevo(arranque_mundo(m, semilla)), m, 2)
}

/// Como [`montar`], con la plaza B de la misma Facción que la A (una caravana sin encargo solo va a plazas de su Facción).
fn montar_hermanas(m: &M, semilla: u64) -> Esc {
    montar_con(Nucleo::nuevo(arranque_mundo(m, semilla)), m, 1)
}

/// Como [`montar`], sin los bandidos que aparecen solos ([`comun::sin_bandidos_que_aparecen`]) y con la plaza B de la misma Facción que la A.
fn montar_hermanas_sin_bandidos_que_aparecen(m: &M, semilla: u64) -> Esc {
    let mut a = arranque_mundo(m, semilla);
    a.reglas = comun::sin_bandidos_que_aparecen(a.reglas);
    montar_con(Nucleo::nuevo(a), m, 1)
}

/// Las dos plazas, la B de la Facción `faccion_b`.
fn montar_con(mut n: Nucleo, m: &M, faccion_b: u32) -> Esc {
    if faccion_b == 1 {
        assert!(n.aplicar_en(0, Peticion::nueva("admin", "nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }).de_admin()).aceptada());
    }
    let (pa, pb) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, faccion_b));
    let (a, b) = (fundar(&mut n, 0, "a", "ana", 1, pa), fundar(&mut n, 0, "b", "beto", faccion_b, pb));
    let mut e = Esc { n, a, b, cuenta: 0 };
    for plaza in [a, b] {
        e.dar(plaza, Madera, 350_000);
        e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
        // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
        e.ok("admin", comun::acceso(plaza, true, true, false));
    }
    e.avanzar(9 * HORA);
    e.sin_proteccion();
    e
}

// ───────────────────────────── Asedio ─────────────────────────────

/// Beto (humano, F2) dentro de la plaza B con su loadout; el ejército de ana (humana, F1) a su puerta; carla (F2) llega con su columna.
struct Asedio {
    e: Esc,
    beto: u64,
    ana: (u64, u64),
}

fn asedio(m: &'static M, semilla: u64) -> Asedio {
    let mut e = montar(m, semilla);
    let b = e.b;
    let beto = e.heroe_en(&m.0, "beto", 2, b);
    e.defensor(beto, &[Tropa::MiliciaLanceros]);
    let ana = e.ejercito("ana", 1, e.pos(b), &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    Asedio { e, beto, ana }
}

#[test]
fn en_la_convocatoria_defienden_los_aliados_y_los_vasallos_que_estan_dentro_y_los_neutrales_y_los_enemigos_no_aunque_esten_dentro() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    // La plaza B es de la Facción 2: la 4 es su aliada, la 5 su vasalla, la 3 no tiene relación con ella y la 6 está en guerra con ella (a esta, «beto» le abre la puerta).
    for (x, r) in [(4, Relacion::Alianza), (5, Relacion::Vasallaje), (6, Relacion::Guerra)] {
        e.ok("admin", Comando::FijarRelacion { a: 2, b: x, relacion: Some(r) });
    }
    e.ok("beto", comun::acceso(b, true, true, true));
    let gente: Vec<(&str, u32, (u64, u64))> = [("alia", 4), ("vasa", 5), ("nora", 3), ("enri", 6)].into_iter().map(|(c, f)| (c, f, e.ejercito(c, f, e.pos(b), &[Tropa::MiliciaLanceros]))).collect();
    for (cuenta, _, col) in &gente {
        e.ok(cuenta, Comando::Guarnecer { asentamiento: b, heroe: col.1 });
        assert_eq!(e.n.heroe(col.1).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(b as u32), "{cuenta} está dentro");
    }
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora();
    // Nadie entra de oficio, tampoco el residente que está dentro: el ticket solo trae la guarnición (aquí no hay) y cada uno se une si quiere.
    assert!(e.n.batalla(id).unwrap().ticket.defensor.participantes.is_empty());
    let r = e.n.aplicar_en(t + 500, Peticion::nueva("beto", "ub", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "el residente que está dentro defiende si se une: {r:?}");
    for (k, (cuenta, faccion, col)) in gente.iter().enumerate() {
        let r = e.n.aplicar_en(t + 1_000 * (k as i64 + 1), Peticion::nueva(cuenta, &format!("u{k}"), Comando::UnirseABatalla { heroe: col.1, batalla: id, lado: None, escuadras: vec![] }));
        if matches!(faccion, 4 | 5) {
            assert!(r.aceptada(), "{cuenta} (F{faccion}), aliado o vasallo y dentro, defiende: {r:?}");
        } else {
            assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA, "{cuenta} (F{faccion}) no defiende nunca");
            assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("hay que estar fuera")), "desde dentro no se ataca: {r:?}");
            assert!(!e.n.ejercito(col.0).unwrap().en_batalla, "su columna sigue libre");
        }
    }
    let defensores: Vec<u64> = e.n.batalla(id).unwrap().ticket.defensor.participantes.iter().map(|p| p.heroe).collect();
    assert_eq!(defensores, vec![beto, gente[0].2 .1, gente[1].2 .1], "el residente que se unió y los dos aliados que se unieron");
}

#[test]
fn un_asedio_tiene_convocatoria_de_30_segundos_quien_se_une_entra_en_el_ticket_y_si_gana_el_atacante_hay_conquista() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    let visitante = e.ejercito("carla", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let neutral = e.ejercito("nora", 3, e.pos(b), &[Tropa::MiliciaLanceros]);
    let tarde = e.ejercito("dora", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let a_la_puerta = e.ejercito("fede", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    // Solo defiende quien está dentro: Carla y Dora, de la Facción del defensor, entran de visita con su ejército (que se desarma en la puerta y entra con todo); Fede, de la misma Facción, se queda en el mapa a la puerta. Nora, de una Facción sin relación con ella, entra también (la puerta se cierra solo a los enemigos), pero dentro tampoco defiende.
    for (cuenta, h) in [("carla", visitante.1), ("dora", tarde.1), ("nora", neutral.1)] {
        e.ok(cuenta, Comando::Guarnecer { asentamiento: b, heroe: h });
    }
    assert!(!e.n.en_el_mapa(visitante.0) && !e.n.en_el_mapa(tarde.0) && e.n.en_el_mapa(a_la_puerta.0));
    // Una orden de mercado y un trueque de la plaza B, de antes del asedio (hallazgo 51: el candado mira también sus plazas).
    e.dar(b, Recurso::Madera, 10_000);
    let orden = e.ok("admin", Comando::ColocarOrdenMercado { asentamiento: b, venta: true, recurso: Recurso::Madera, cantidad: 1_000, precio: Some(1_000) }).creadas[0];
    let trueque = e.ok("admin", Comando::ProponerTrueque { a: e.a, b, lineas_a: vec![(Recurso::Madera, 1_000)], lineas_b: vec![(Recurso::Madera, 1_000)] }).creadas[0];
    e.n.avanzar_hasta(e.n.ahora() + MIN);
    let t = e.n.ahora();
    // Abre `atacar` (con la guerra declarada): una batalla de asedio con convocatoria, sin gastar una tirada ni resolver nada.
    let rng0 = e.n.estado().rng.estado();
    let r = e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().rng.estado(), rng0);
    assert!(hechos(&e.n, "combate.asedio_conquista").is_empty() && hechos(&e.n, "combate.asedio_resistido").is_empty());
    assert_eq!(e.n.relacion(1, 2), Some(Relacion::Guerra));
    let id = e.n.batallas().next().unwrap().id;
    let bt = e.n.batalla(id).unwrap();
    assert_eq!((bt.convocatoria_hasta, bt.expira_en), (Some(t + 30_000), t + 30_000 + 5 * MIN));
    assert_eq!((bt.ticket.duracion_maxima, bt.ticket.atacante.capacidad), (30 * MIN, 15), "asedio de 15 contra 15, 30 minutos");
    assert_eq!(bt.ticket.defensor.faccion, Some(2));
    assert!(bt.ticket.defensor.participantes.is_empty(), "al abrir no entra nadie de oficio, ni el residente que está dentro: solo la guarnición");
    assert_eq!(bt.bloqueo.asentamiento, Some(e.b as u32));
    assert_eq!(citas_de_batalla(&e.n), vec![(t + 30_000, nucleo::PRIO_BATALLA, SucesoBatalla::FinConvocatoria), (t + 30_000 + 5 * MIN, nucleo::PRIO_BATALLA, SucesoBatalla::Vence)]);
    // La plaza sigue produciendo, pero nadie dentro da órdenes, ni se la asedia otra vez, ni se marcha su ejército.
    assert_eq!(codigo(&e.ord("beto", Comando::PasarAViveres { heroe: beto, cantidad: 1 })), rechazos::BATALLA_BLOQUEADO, "quien está dentro de la plaza asediada no da órdenes");
    let otro = e.ejercito("gus", 3, e.pos(b), &[Tropa::EspadachinesBronce]);
    assert_eq!(codigo(&e.atacar("gus", otro.1, ObjetivoAtaque::Asentamiento(b), true)), rechazos::BATALLA_BLOQUEADO, "una plaza que ya está en una batalla no se asedia otra vez");
    assert_eq!(codigo(&e.ord("ana", Comando::MarcharA { ejercito: ana.0, destino: e.pos(b) })), rechazos::BATALLA_BLOQUEADO);
    for c in [Comando::CancelarOrdenMercado { orden }, Comando::AceptarTrueque { acuerdo: trueque }, Comando::RechazarTrueque { acuerdo: trueque }] {
        assert_eq!(codigo(&e.ord("gus", c.clone())), rechazos::BATALLA_BLOQUEADO, "{c:?} toca la plaza asediada");
    }
    // En la convocatoria no se publica ni se asigna.
    assert!(e.n.batallas_pendientes().is_empty() && e.n.ticket_publicado(id).is_none(), "el ticket no se publica durante la convocatoria");
    let revision = e.n.batalla(id).unwrap().ticket.revision;
    assert_eq!(rechazado(&mut e.n, t + 10_000, "as0", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }), rechazos::BATALLA_EN_CONVOCATORIA);
    // El residente que está dentro no entra de oficio: se une él, con su loadout, y en la convocatoria entra en el ticket.
    e.n.avanzar_hasta(t + 10_000);
    let r = e.n.aplicar_en(t + 10_000, Peticion::nueva("beto", "ub", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada() && r.creadas.is_empty(), "{r:?}");
    assert_eq!(e.n.batalla(id).unwrap().ticket.defensor.participantes[0].escuadras.len(), 1, "con el loadout que tiene en el campamento");
    // Carla (de la Facción del defensor) se une: durante la convocatoria entra EN EL TICKET, como una de las del principio (revisión 0, sin incorporación).
    e.n.avanzar_hasta(t + 10_000);
    let r = e.n.aplicar_en(t + 10_000, Peticion::nueva("carla", "u1", Comando::UnirseABatalla { heroe: visitante.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    assert!(r.creadas.is_empty(), "sin secuencia: no es una incorporación");
    let bt = e.n.batalla(id).unwrap();
    assert_eq!((bt.ticket.revision, bt.incorporaciones.len(), bt.ticket.defensor.participantes.len()), (0, 0, 2));
    assert_eq!(hechos(&e.n, "batalla.refuerzos").len(), 2, "beto y carla");
    // Fede es de la Facción del defensor y está a la puerta, a ≤ radioEncuentro de la batalla, pero en el mapa no se defiende: hay que estar dentro.
    let ticket_antes = e.n.batalla(id).unwrap().ticket.clone();
    let r = e.n.aplicar_en(t + 10_500, Peticion::nueva("fede", "u1b", Comando::UnirseABatalla { heroe: a_la_puerta.1, batalla: id, lado: None, escuadras: vec![] }));
    assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA);
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("hay que estar dentro")), "{r:?}");
    let r = e.n.aplicar_en(t + 10_600, Peticion::nueva("fede", "u1c", Comando::UnirseABatalla { heroe: a_la_puerta.1, batalla: id, lado: Some(Lado::Defensor), escuadras: vec![] }));
    assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA, "pedir el bando que le toca tampoco lo salva");
    assert!(e.n.batalla(id).unwrap().ticket == ticket_antes && !e.n.ejercito(a_la_puerta.0).unwrap().en_batalla, "su columna sigue libre y el ticket no cambió");
    // Un neutral que entró en la plaza no defiende (no es amigo del dueño) ni ataca desde dentro: no se une a ningún bando.
    let r = e.n.aplicar_en(t + 11_000, Peticion::nueva("nora", "u2", Comando::UnirseABatalla { heroe: neutral.1, batalla: id, lado: None, escuadras: vec![] }));
    assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA);
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("hay que estar fuera")), "{r:?}");
    // La convocatoria acaba en un evento exacto: ya se publica, y el ticket no se asignaba hasta entonces.
    e.n.avanzar_hasta(t + 30_000 - 1);
    assert!(e.n.batallas_pendientes().is_empty() && hechos(&e.n, "batalla.convocatoria_cerrada").is_empty());
    e.n.avanzar_hasta(t + 30_000);
    assert_eq!(e.n.batallas_pendientes(), vec![id]);
    assert!(e.n.ticket_publicado(id).is_some());
    assert_eq!(hechos(&e.n, "batalla.convocatoria_cerrada")[0].0, t + 30_000);
    // Quien está dentro y llega después entra como incorporación: el ticket no cambia.
    let ticket0 = e.n.batalla(id).unwrap().ticket.clone();
    let r = e.n.aplicar_en(t + 40_000, Peticion::nueva("dora", "u3", Comando::UnirseABatalla { heroe: tarde.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(r.creadas, vec![1]);
    let bt = e.n.batalla(id).unwrap();
    assert_eq!((bt.ticket == ticket0, bt.incorporaciones.len(), bt.incorporaciones[0].lado), (true, 1, Lado::Defensor));

    // Asignada a los dos humanos del lado de los defensores y a ana, en curso y resultado: gana el atacante.
    let defensores = [beto, visitante.1, tarde.1];
    en_curso(&mut e.n, id, t + 50_000, &[ana.1, beto]);
    // Lo que llevan a la batalla los defensores y cuántas de sus escuadras entran (de cada una mueren 4); lo que el residente dejaba en su campamento (sus levas) se pierde con la plaza, no en la batalla.
    let en_batalla: Vec<u64> = e.n.batalla(id).unwrap().escuadras_de().map(|s| s.id).collect();
    let vivos0 = defensores.map(|h| {
        let x = &e.n.heroe(h).unwrap().heroe.escuadras;
        (x.iter().filter(|s| en_batalla.contains(&s.id)).map(|s| s.cantidad).sum::<i64>(), x.iter().filter(|s| en_batalla.contains(&s.id)).count() as i64)
    });
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    assert_eq!(res.por_heroe.len(), 4, "ana, beto, carla (en el ticket) y dora (incorporada)");
    let faccion_vieja = e.n.estado().asentamientos[&b].faccion;
    let r = aplicar(&mut e.n, t + 5 * MIN, "res", id, res);
    assert!(r.aceptada(), "{r:?}");
    let a = &e.n.estado().asentamientos[&b];
    assert_eq!((faccion_vieja, a.faccion), (2, 1), "la plaza pasa a la Facción atacante");
    assert_eq!((a.protegida_hasta, a.ocupada_hasta), (Some(t + 5 * MIN + 24 * HORA), Some(t + 5 * MIN + 90 * MIN)));
    assert!(a.economia.ocupado);
    let c = &hechos(&e.n, "asentamiento.conquistada")[0];
    assert_eq!((c.2.clone(), dato(c, "faccion"), dato(c, "faccionAnterior"), dato(c, "ejercito")), (vec![b], 1, 2, ana.0 as i64));
    // Los defensores: heridos (perdieron), desalojados con las escuadras que les quedaron; el residente a su nueva casa.
    assert!(defensores.iter().all(|&h| e.n.heroe_herido(h)) && !e.n.heroe_herido(ana.1));
    assert!(defensores.iter().all(|&h| matches!(e.n.heroe(h).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_))), "salen a la calle");
    assert_eq!(e.n.heroe(beto).unwrap().heroe.residencia, Some(Residencia::Campamento(campamento_mas_cercano(&m.0, e.pos(b)))));
    // Con las escuadras que les quedaron, medidas después del resultado (revisión del 2026-11-29, hallazgo 110: antes se medía antes de aplicarlo).
    for (&h, &(antes, k)) in defensores.iter().zip(&vivos0) {
        let ahora: i64 = e.n.heroe(h).unwrap().heroe.escuadras.iter().filter(|s| en_batalla.contains(&s.id)).map(|s| s.cantidad).sum();
        assert!(k > 0 && ahora == antes - 4 * k, "héroe {h}: {antes} − 4 × {k} ≠ {ahora}");
    }
    assert_eq!(hechos(&e.n, "batalla.aplicada")[0].0, t + 5 * MIN);
    assert!(e.n.bloqueos().asentamientos.is_empty() && !e.n.ejercito(ana.0).unwrap().en_batalla && !e.n.ejercito(visitante.0).unwrap().en_batalla);
    // Una conquista nueva descarta los plazos de la anterior y la plaza ya no está bloqueada: sus órdenes vuelven.
    assert_eq!(codigo(&e.atacar("gus", otro.1, ObjetivoAtaque::Asentamiento(b), true)), rechazos::COMBATE_PLAZA_PROTEGIDA);
}

#[test]
fn un_asedio_que_gana_el_defensor_no_conquista_hiere_al_atacante_y_la_chatarra_se_queda_en_la_plaza() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    let metal0: i64 = [ChatarraCobre, ChatarraBronce, ChatarraHierro].iter().map(|&r| e.n.economia(b).unwrap().almacen.cantidad(r)).sum();
    let t = e.n.ahora();
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    // El residente no entra de oficio: se une él, y entonces es de los que defienden.
    assert!(e.n.aplicar_en(t + 1_000, Peticion::nueva("beto", "ub", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    e.n.avanzar_hasta(t + 40_000);
    en_curso(&mut e.n, id, t + 40_000, &[ana.1, beto]);
    let res = resultado(&e.n, id, Lado::Defensor, 6);
    assert!(aplicar(&mut e.n, t + 10 * MIN, "res", id, res).aceptada());
    let a = &e.n.estado().asentamientos[&b];
    assert_eq!((a.faccion, a.protegida_hasta, a.ocupada_hasta, a.economia.ocupado), (2, None, None, false));
    assert!(e.n.heroe_herido(ana.1) && !e.n.heroe_herido(beto));
    assert_eq!(e.n.heroe(beto).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(b as u32), "los defensores siguen dentro");
    let metal: i64 = [ChatarraCobre, ChatarraBronce, ChatarraHierro].iter().map(|&r| e.n.economia(b).unwrap().almacen.cantidad(r)).sum();
    assert!(metal > metal0, "la chatarra de los caídos, al almacén de la plaza que resiste");
    assert!(hechos(&e.n, "asentamiento.conquistada").is_empty());
    // Los logros (6B): resiste en combate y con un héroe defensor; nada de conquista.
    let tec = e.n.tecnologia();
    let cuenta = [Contador::BatallasLibradas, Contador::AsediosResistidosEnCombate, Contador::AsediosResistidosConResidentes, Contador::ConquistasConMurallaCompleta].map(|c| tec.contador(c));
    assert_eq!(cuenta, [1, 1, 1, 0]);
}

// ───────────────────────────── Saqueo del oro (Combate §8.1) ─────────────────────────────

/// «ana» (que reside en la plaza A) y «gus» (en la C), de F1, asedian la plaza B de «beto» (F2), que guarda 10 000 de oro sin Tesoro. Almacenes enormes, así que todo cabe en todas.
struct Saqueo {
    e: Esc,
    c: u64,
    beto: u64,
    ana: (u64, u64),
    gus: (u64, u64),
}

fn saqueo(m: &'static M) -> Saqueo {
    let mut reglas = reglas_unity();
    std::sync::Arc::make_mut(&mut reglas.economia.datos).capacidad_inicial = 100_000_000;
    let mut n = Nucleo::nuevo(Arranque { reglas, ..arranque_mundo(m, 7) });
    assert!(n.aplicar_en(0, Peticion::nueva("admin", "nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }).de_admin()).aceptada());
    let (pa, pb, pc) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, 2), sitio_rico(&n, &m.0, 1, 1));
    let (a, b) = (fundar(&mut n, 0, "a", "ana", 1, pa), fundar(&mut n, 0, "b", "beto", 2, pb));
    let c = fundar(&mut n, 0, "c", "gus", 1, pc);
    let mut e = Esc { n, a, b, cuenta: 0 };
    for plaza in [a, b, c] {
        e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        for r in [Madera, Piedra, Trigo, Oro] {
            e.dar(plaza, r, 50_000_000);
        }
    }
    e.sin_proteccion();
    e.dar(b, Oro, 10_000_000);
    let beto = e.heroe_en(&m.0, "beto", 2, b);
    e.defensor(beto, &[Tropa::MiliciaLanceros]);
    let ana = e.ejercito("ana", 1, e.pos(b), &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let gus = e.ejercito("gus", 1, e.pos(b), &[Tropa::EspadachinesBronce]);
    for (h, plaza) in [(ana.1, a), (gus.1, c)] {
        e.ord("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        assert_eq!(e.n.heroe(h).unwrap().heroe.residencia, Some(Residencia::Asentamiento(plaza as u32)));
    }
    Saqueo { e, c, beto, ana, gus }
}

impl Saqueo {
    /// El oro de las plazas A, B y C.
    fn oro(&self) -> [i64; 3] {
        [self.e.a, self.e.b, self.c].map(|p| self.e.n.economia(p).unwrap_or_else(|| panic!("as-{p} no existe; hay {:?}", self.e.n.estado().asentamientos.keys().collect::<Vec<_>>())).almacen.cantidad(Oro))
    }

    /// Un asedio a B: «gus» se une al ataque y «beto», a la defensa. Lo aplica a los 5 minutos con el ganador y el bando que dice Unity que tomó la bandera del Tesoro (si nombra esa bandera).
    /// Devuelve el instante del resultado y el oro de A, B y C justo antes de aplicarlo.
    fn asediar(&mut self, ganador: Lado, tesoro: Option<Lado>) -> (Instante, [i64; 3]) {
        let (b, ana, gus, beto) = (self.e.b, self.ana, self.gus, self.beto);
        let t = self.e.n.ahora();
        let r = self.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true);
        assert!(r.aceptada(), "{r:?}");
        let id = self.e.n.batallas().map(|x| x.id).max().unwrap();
        assert!(self.e.n.aplicar_en(t + 1_000, Peticion::nueva("beto", &format!("ub{t}"), Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());
        assert!(self.e.n.aplicar_en(t + 2_000, Peticion::nueva("gus", &format!("ug{t}"), Comando::UnirseABatalla { heroe: gus.1, batalla: id, lado: None, escuadras: vec![] })).aceptada());
        self.e.n.avanzar_hasta(t + 40_000);
        en_curso(&mut self.e.n, id, t + 40_000, &[ana.1, gus.1, beto]);
        let mut res = resultado(&self.e.n, id, ganador, 4);
        res.objetivos = vec![("bandera".into(), Some(ganador))];
        res.objetivos.extend(tesoro.map(|l| ("tesoro".to_string(), Some(l))));
        let ahora = t + 5 * MIN;
        self.e.n.avanzar_hasta(ahora);
        let antes = self.oro();
        let r = aplicar(&mut self.e.n, ahora, &format!("res{t}"), id, res);
        assert!(r.aceptada(), "{r:?}");
        (ahora, antes)
    }

    fn sin_saqueo_hasta(&self) -> Option<Instante> {
        self.e.n.estado().asentamientos[&self.e.b].economia.tesoro_sin_saqueo_hasta
    }
}

/// Lo que se lleva el saqueo de `oro` milésimas (el 30 %, en unidades enteras) y lo que le toca a cada uno de los dos héroes (también en unidades enteras).
fn robado_y_parte(oro: i64) -> (i64, i64) {
    let robado = oro * 3 / 10 / 1_000 * 1_000;
    (robado, robado / 2 / 1_000 * 1_000)
}

#[test]
fn la_conquista_se_lleva_el_30_por_ciento_del_oro_y_lo_reparte_entre_las_plazas_de_residencia_de_los_heroes() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    let (ahora, [a0, b0, c0]) = s.asediar(Lado::Atacante, None);
    assert_eq!(s.e.n.estado().asentamientos[&s.e.b].faccion, 1, "la plaza cae");
    let (robado, parte) = robado_y_parte(b0);
    let [a1, b1, c1] = s.oro();
    assert_eq!((b0 - b1, a1 - a0, c1 - c0), (robado, parte, parte), "el 30 % sale de B y llega directo, a partes iguales, a la plaza de cada héroe");
    assert_eq!(s.sin_saqueo_hasta(), Some(ahora + 24 * HORA));
    assert!(robado > 0 && s.e.n.ejercito(s.ana.0).unwrap().columna.carga.get(&Oro).is_none_or(|&o| o == 0), "el oro no va en carros");
}

/// Decisión del autor del 2026-12-16: la parte de quien no reside en ninguna plaza no se pierde, se reparte entre los que sí.
#[test]
fn el_atacante_sin_plaza_de_residencia_no_cuenta_en_el_reparto_del_oro() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    let gus = s.gus.1;
    s.e.ok("admin", Comando::FijarResidencia { heroe: gus, residencia: None });
    let (_, [a0, b0, c0]) = s.asediar(Lado::Atacante, None);
    let (robado, _) = robado_y_parte(b0);
    let [a1, b1, c1] = s.oro();
    assert_eq!((b0 - b1, a1 - a0, c1 - c0), (robado, robado, 0), "todo a la plaza de «ana», la única con residencia");
}

#[test]
fn la_bandera_del_tesoro_sin_conquista_tambien_saquea_y_el_asedio_perdido_sin_bandera_no_se_lleva_nada() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    // Gana el defensor y el atacante no toca el Tesoro: nada.
    let (_, antes) = s.asediar(Lado::Defensor, None);
    assert_eq!(s.oro(), antes);
    assert_eq!(s.sin_saqueo_hasta(), None);
    s.e.avanzar(HORA);
    let (_, antes) = s.asediar(Lado::Defensor, Some(Lado::Defensor));
    assert_eq!(s.oro(), antes, "la bandera del Tesoro en manos del defensor no es saqueo");
    assert_eq!(s.sin_saqueo_hasta(), None);
    s.e.avanzar(HORA);
    // Gana el defensor pero los atacantes tomaron la bandera del Tesoro: saqueo sin conquista, y la plaza sigue siendo de F2.
    let (ahora, [a0, b0, c0]) = s.asediar(Lado::Defensor, Some(Lado::Atacante));
    assert_eq!(s.e.n.estado().asentamientos[&s.e.b].faccion, 2, "no hay conquista");
    let (robado, parte) = robado_y_parte(b0);
    let [a1, b1, c1] = s.oro();
    assert_eq!((b0 - b1, a1 - a0, c1 - c0), (robado, parte, parte));
    assert_eq!(s.sin_saqueo_hasta(), Some(ahora + 24 * HORA));
}

#[test]
fn tras_un_saqueo_el_tesoro_no_se_vuelve_a_saquear_en_24_horas_aunque_la_plaza_siga_siendo_atacable() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    let (primero, _) = s.asediar(Lado::Defensor, Some(Lado::Atacante));
    s.e.avanzar(2 * HORA);
    // Dentro de las 24 h la plaza se asedia otra vez y toman otra vez la bandera, pero el oro no se mueve y el plazo sigue siendo el del primer saqueo.
    let (_, antes) = s.asediar(Lado::Defensor, Some(Lado::Atacante));
    assert_eq!(s.oro(), antes);
    assert_eq!(s.sin_saqueo_hasta(), Some(primero + 24 * HORA));
    // Pasadas las 24 h, vuelve a saquearse.
    s.e.n.avanzar_hasta(primero + 24 * HORA);
    let (ahora, [a0, b0, c0]) = s.asediar(Lado::Defensor, Some(Lado::Atacante));
    let (robado, parte) = robado_y_parte(b0);
    let [a1, b1, c1] = s.oro();
    assert_eq!((b0 - b1, a1 - a0, c1 - c0), (robado, parte, parte));
    assert_eq!(s.sin_saqueo_hasta(), Some(ahora + 24 * HORA));
}

#[test]
fn el_oro_que_no_cabe_en_la_plaza_de_destino_se_pierde() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    let a = s.e.a;
    // La plaza A, la de «ana», está llena de oro.
    let cap = s.e.n.economia(a).unwrap().almacen.capacidad(Oro);
    s.e.dar(a, Oro, cap);
    let (_, [a0, b0, c0]) = s.asediar(Lado::Atacante, None);
    assert_eq!(a0, cap, "llena");
    let (robado, parte) = robado_y_parte(b0);
    let [a1, b1, c1] = s.oro();
    assert_eq!((b0 - b1, a1 - a0, c1 - c0), (robado, 0, parte), "la mitad de A no cabe y se pierde; el oro robado no se crea ni se queda en B");
}

/// Un asedio de Unity ganado por el atacante contra una plaza con su empalizada completa: la conquista daña el anillo igual que con números (Murallas §9.6) y la
/// reparación sigue sola. La plaza B lleva almacenes enormes, nivel 2 y la empalizada cerrada antes de que llegue el ejército.
#[test]
fn por_unity_la_conquista_daña_la_muralla_un_30_por_ciento_igual_que_con_numeros() {
    let m = con_mundo!();
    let mut reglas = reglas_unity();
    std::sync::Arc::make_mut(&mut reglas.economia.datos).capacidad_inicial = 100_000_000;
    let mut n = Nucleo::nuevo(Arranque { reglas, ..arranque_mundo(m, 7) });
    let (pa, pb) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, 2));
    let (a, b) = (fundar(&mut n, 0, "a", "ana", 1, pa), fundar(&mut n, 0, "b", "beto", 2, pb));
    let mut e = Esc { n, a, b, cuenta: 0 };
    for plaza in [a, b] {
        e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
    }
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 2 });
    for r in [Madera, Piedra, Oro] {
        e.dar(b, r, 5_000_000);
    }
    e.n.avanzar_hasta(HORA + 30_000);
    e.ok("beto", Comando::ComprometerRecinto { asentamiento: b, cargo: asentamiento::Cargo::MaestroObras, nivel: 1 });
    while !e.n.economia(b).unwrap().recintos[0].completo() {
        let r = &e.n.economia(b).unwrap().recintos[0];
        let ahora = e.n.ahora();
        e.n.avanzar_hasta(r.siguiente_celda_en.filter(|&s| s > ahora).unwrap_or(ahora + MIN));
    }
    let antes = e.n.economia(b).unwrap().recintos[0].clone();
    let (celdas, perdidas) = (antes.celdas.len(), antes.celdas.len() * 300_000 / 1_000_000);
    e.sin_proteccion();

    let beto = e.heroe_en(&m.0, "beto", 2, b);
    e.defensor(beto, &[Tropa::MiliciaLanceros]);
    let ana = e.ejercito("ana", 1, e.pos(b), &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let t = e.n.ahora();
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    assert!(e.n.aplicar_en(t + 1_000, Peticion::nueva("beto", "ub", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    e.n.avanzar_hasta(t + 40_000);
    en_curso(&mut e.n, id, t + 40_000, &[ana.1, beto]);
    // Unity no resuelve la muralla con un multiplicador: el recinto no se toca hasta que se aplica el resultado.
    assert_eq!(e.n.economia(b).unwrap().recintos[0], antes);
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    let ahora = t + 5 * MIN;
    assert!(aplicar(&mut e.n, ahora, "res", id, res).aceptada());
    let a = &e.n.estado().asentamientos[&b];
    assert_eq!(a.faccion, 1, "la plaza cae");
    let c = &hechos(&e.n, "asentamiento.conquistada")[0];
    assert_eq!((dato(c, "murallaCompleta"), dato(c, "murallaDanada")), (1, 1));
    let rec = &a.economia.recintos[0];
    assert_eq!(rec.levantadas(), celdas - perdidas + 1, "pierde el 30 % de las celdas y la reparación levanta ya la primera");
    assert!(rec.danado() && rec.completado_en == antes.completado_en);
    assert_eq!(rec.siguiente_celda_en, Some(ahora + 15 * MIN));
    assert!(!e.n.ciudad(b).unwrap().recintos()[0].completo, "la ciudad ya no ve el anillo completo");
    // Los logros (6B): la muralla se mira antes de que la dañe la conquista; contra una muralla completa y conquistada con ella.
    assert_eq!(comun::logros_de_hechos(&e.n), vec![(Contador::BatallasLibradas, 1), (Contador::AsediosContraMurallaCompleta, 1), (Contador::ConquistasConMurallaCompleta, 1)]);
}

#[test]
fn el_visitante_amigo_que_se_une_a_defender_y_pierde_deja_la_mitad_del_carro_y_quien_no_se_une_no_pierde_nada() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    // «carla» y «dora», de la Facción del dueño (F2), entran de visita con 31 000 de madera y de piedra en el carro; «beto» reside dentro y tampoco se une.
    let carla = e.ejercito("carla", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let dora = e.ejercito("dora", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::DarSuministro { ejercito: carla.0, recurso: Madera, cantidad: 31_000 });
    e.ok("admin", Comando::DarSuministro { ejercito: dora.0, recurso: Piedra, cantidad: 31_000 });
    for (cuenta, h) in [("carla", carla.1), ("dora", dora.1)] {
        e.ok(cuenta, Comando::Guarnecer { asentamiento: b, heroe: h });
    }
    let t = e.n.ahora();
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let bt = e.n.batalla(id).unwrap();
    assert!(bt.ticket.defensor.participantes.is_empty() && bt.lado_de(beto).is_none() && bt.lado_de(carla.1).is_none(), "nadie de dentro está en el ticket al abrir");
    // Solo «carla» acepta, con la tropa de su columna; «dora» y «beto» no combaten.
    let r = e.n.aplicar_en(t + 1_000, Peticion::nueva("carla", "uc", Comando::UnirseABatalla { heroe: carla.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    let bt = e.n.batalla(id).unwrap();
    assert_eq!((bt.lado_de(carla.1), bt.lado_de(dora.1), bt.lado_de(beto)), (Some(Lado::Defensor), None, None));
    assert_eq!(bt.participante(carla.1).unwrap().escuadras.len(), 1);
    // Gana el atacante: la plaza cae; «carla» pierde la mitad del carro (hacia abajo), que es del vencedor; «dora» y «beto» no combatieron y no pierden nada.
    en_curso(&mut e.n, id, t + 40_000, &[ana.1, carla.1]);
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    let r = aplicar(&mut e.n, t + 5 * MIN, "res", id, res);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().asentamientos[&b].faccion, 1);
    let Ubicacion::Columna(sale) = e.n.heroe(carla.1).unwrap().heroe.presencia.ubicacion else { panic!("«carla» sale a la calle") };
    assert_eq!(e.carga(sale, Madera), 31_000 - 15_000);
    assert_eq!(dato(&hechos(&e.n, "asentamiento.conquistada")[0], "carroPerdido"), 15_000);
    assert!(e.carga(ana.0, Madera) > 0, "lo robado es del vencedor");
    assert_eq!((e.carga(dora.0, Piedra), e.n.heroe_herido(dora.1), e.n.heroe_herido(beto)), (31_000, false, false), "quien no se unió no pierde nada");
}

/// Durante un asedio quien está dentro y no se ha unido a la defensa solo puede salir (cuarta ronda): cualquier otra orden sigue bloqueada, la salida es al mapa con todo lo suyo y,
/// una vez fuera, el neutral puede unirse al ataque; el amigo que se unió a defender no sale hasta que acaba y el residente sale con `SalirAlMundo`.
#[test]
fn durante_un_asedio_quien_esta_dentro_y_no_se_unio_solo_puede_salir_y_el_defensor_unido_no_sale() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    let carla = e.ejercito("carla", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let dora = e.ejercito("dora", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let nora = e.ejercito("nora", 3, e.pos(b), &[Tropa::MiliciaLanceros]);
    // El Rey atacante admite otras Facciones en sus ataques: «nora», neutral, podrá unirse al ataque desde fuera.
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    e.ok("ana", Comando::AdmitirOtrasFacciones { heroe: rey, faccion: 1, admitir: true });
    for (cuenta, h) in [("carla", carla.1), ("dora", dora.1), ("nora", nora.1)] {
        e.ok(cuenta, Comando::Guarnecer { asentamiento: b, heroe: h });
    }
    let t = e.n.ahora();
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    // «carla», amiga del dueño, se une a defender: desde ese momento combate y no sale hasta que acaba.
    assert!(e.n.aplicar_en(t + 500, Peticion::nueva("carla", "uc", Comando::UnirseABatalla { heroe: carla.1, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    let antes = rastro(&e.n);
    let r = e.ord("carla", Comando::SalirDeAsentamiento { asentamiento: b, heroe: carla.1 });
    assert_eq!((codigo(&r), rastro(&e.n)), (rechazos::BATALLA_BLOQUEADO, antes), "el defensor unido no sale y el rechazo no deja rastro");
    // Quien no se unió solo puede salir: cualquier otra orden se rechaza, también para el neutral.
    for (cuenta, h) in [("dora", dora.1), ("nora", nora.1)] {
        let antes = rastro(&e.n);
        let r = e.ord(cuenta, Comando::VaciarCarro { heroe: h });
        assert_eq!((codigo(&r), rastro(&e.n)), (rechazos::BATALLA_BLOQUEADO, antes), "{cuenta} dentro solo puede salir");
    }
    // El neutral sale al mapa con todo lo suyo (su columna) y, fuera, la regla de la tercera ronda le deja unirse al ataque.
    e.ok("nora", Comando::SalirDeAsentamiento { asentamiento: b, heroe: nora.1 });
    assert_eq!((e.n.heroe(nora.1).unwrap().heroe.presencia.ubicacion, e.n.en_el_mapa(nora.0)), (Ubicacion::Columna(nora.0), true));
    let r = e.n.aplicar_en(t + 1_000, Peticion::nueva("nora", "un", Comando::UnirseABatalla { heroe: nora.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.batalla(id).unwrap().lado_de(nora.1), Some(Lado::Atacante));
    // La amiga que no se unió también sale, pero fuera ya no puede defender: «para defender hay que estar dentro».
    e.ok("dora", Comando::SalirDeAsentamiento { asentamiento: b, heroe: dora.1 });
    assert_eq!(e.n.heroe(dora.1).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(dora.0));
    let r = e.n.aplicar_en(t + 2_000, Peticion::nueva("dora", "ud", Comando::UnirseABatalla { heroe: dora.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("para defender hay que estar dentro")), "{r:?}");
    // El residente que no se unió sale con `SalirAlMundo`, que no es otra cosa que su salida.
    e.ok("beto", Comando::SalirAlMundo { asentamiento: b, heroe: beto, escuadras: vec![], carga: vec![] });
    assert!(matches!(e.n.heroe(beto).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_)));
}

/// 5B-10 (decisión del autor del 2026-10-24): nadie se muda de una plaza en batalla, tampoco quien ya salió de ella (su campamento se iría con él): las tres órdenes de residencia y dejar la
/// Facción se rechazan sin dejar rastro.
#[test]
fn nadie_se_muda_de_una_plaza_en_batalla_aunque_ya_este_fuera() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    e.ok("beto", Comando::SalirAlMundo { asentamiento: b, heroe: beto, escuadras: vec![], carga: vec![] });
    for c in [Comando::ResidirEnCampamento { heroe: beto, campamento: 0 }, Comando::DejarResidencia { heroe: beto }, Comando::DejarFaccion { heroe: beto }] {
        let antes = rastro(&e.n);
        let r = e.ord("beto", c.clone());
        assert_eq!((codigo(&r), rastro(&e.n)), (rechazos::BATALLA_BLOQUEADO, antes), "{c:?}");
    }
}

/// Lo mismo en el saqueo de un pueblo: quien está dentro y no se unió puede salir (`SalirDePueblo`); quien se unió a la defensa, no.
#[test]
fn durante_el_saqueo_de_un_pueblo_quien_esta_dentro_y_no_se_unio_solo_puede_salir_y_el_defensor_unido_no_sale() {
    let m = con_mundo!();
    let (mut e, _madre, pueblo, sitio) = con_pueblo(m);
    let res = e.ejercito("res", 1, sitio, &[Tropa::Lenadores]);
    let neu = e.ejercito("neu", 3, sitio, &[Tropa::Lenadores]);
    for (cuenta, h) in [("res", res.1), ("neu", neu.1)] {
        e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
    }
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    // El Rey atacante admite otras Facciones en sus ataques: el neutral, fuera, se une al saqueo.
    e.ok("beto", Comando::AdmitirOtrasFacciones { heroe: saqueador.1, faccion: 2, admitir: true });
    let t = e.n.ahora();
    assert!(e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    assert!(e.n.aplicar_en(t + 500, Peticion::nueva("res", "ur", Comando::UnirseABatalla { heroe: res.1, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    assert_eq!(codigo(&e.ord("res", Comando::SalirDePueblo { pueblo, heroe: res.1 })), rechazos::BATALLA_BLOQUEADO, "el defensor unido no sale");
    assert_eq!(codigo(&e.ord("neu", Comando::VaciarCarro { heroe: neu.1 })), rechazos::BATALLA_BLOQUEADO, "dentro, sin unirse, solo se puede salir");
    e.ok("neu", Comando::SalirDePueblo { pueblo, heroe: neu.1 });
    assert_eq!((e.n.heroe(neu.1).unwrap().heroe.presencia.ubicacion, e.n.en_el_mapa(neu.0)), (Ubicacion::Columna(neu.0), true));
    let r = e.n.aplicar_en(t + 1_000, Peticion::nueva("neu", "un", Comando::UnirseABatalla { heroe: neu.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "fuera, el neutral se une al ataque: {r:?}");
}

#[test]
fn con_servidores_de_batalla_un_bot_que_asedia_abre_batalla_en_unity_haya_o_no_un_humano_en_algun_bando_y_unity_la_resuelve() {
    let m = con_mundo!();
    for humano_dentro in [true, false] {
        let Asedio { mut e, beto, ana } = asedio(m, 7);
        let b = e.b;
        e.ok("admin", Comando::FijarControlador { heroe: ana.1, controlador: Controlador::Bot });
        if !humano_dentro {
            e.ok("admin", Comando::FijarControlador { heroe: beto, controlador: Controlador::Bot });
        }
        let t = e.n.ahora();
        let r = e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true);
        assert!(r.aceptada(), "{r:?}");
        assert_eq!(e.n.batallas().count(), 1, "toda batalla va a Unity, también bot contra bot (humano dentro: {humano_dentro})");
        assert_eq!(hechos(&e.n, "combate.asedio_conquista").len() + hechos(&e.n, "combate.asedio_resistido").len(), 0, "BronzeAge no la resuelve con números");
        // Sin ningún humano en el ticket nadie lleva token: Unity la toma, la juega como pueda y manda el resultado.
        let id = e.n.batallas().next().unwrap().id;
        assert!(e.n.batalla(id).unwrap().ticket.atacante.participantes.iter().all(|p| p.controlador == Controlador::Bot));
        en_curso(&mut e.n, id, t + MIN, &[]);
        let res = resultado(&e.n, id, Lado::Atacante, 4);
        assert!(aplicar(&mut e.n, t + 2 * MIN, "res", id, res).aceptada());
        assert_eq!(hechos(&e.n, "asentamiento.conquistada").len(), 1);
    }
}

/// Un asedio por Unity con quien está dentro uniéndose a la defensa (el residente en la convocatoria, la visitante después, como incorporación) y la conquista: las órdenes llevan
/// su instante y `avanzar` solo decide cómo se mueve el reloj entre ellas.
fn guion_de_asedio(m: &'static M, avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    // El Rey atacante admite otras Facciones en sus ataques: «nora», neutral, se une al ataque.
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    e.ok("ana", Comando::AdmitirOtrasFacciones { heroe: rey, faccion: 1, admitir: true });
    let carla = e.ejercito("carla", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    e.ok("carla", Comando::Guarnecer { asentamiento: b, heroe: carla.1 });
    // Â«noraÂ», neutral, entra tambiÃ©n; el dueÃ±o abre la puerta a todos, enemigos incluidos (la conquista lo devolverÃ¡ al de por defecto).
    let nora = e.ejercito("nora", 3, e.pos(b), &[Tropa::MiliciaLanceros]);
    e.ok("nora", Comando::Guarnecer { asentamiento: b, heroe: nora.1 });
    e.ok("beto", comun::acceso(b, true, true, true));
    let t = e.n.ahora();
    avanzar(&mut e.n, t + MIN);
    assert!(atacar(&mut e.n, t + MIN, "ana", "g1", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    avanzar(&mut e.n, t + MIN + 10_000);
    assert!(e.n.aplicar_en(t + MIN + 10_000, Peticion::nueva("beto", "g2", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    // Â«noraÂ», dentro y sin unirse, sale durante la convocatoria y, fuera, se une al ataque.
    avanzar(&mut e.n, t + MIN + 20_000);
    assert!(e.n.aplicar_en(t + MIN + 20_000, Peticion::nueva("nora", "g4", Comando::SalirDeAsentamiento { asentamiento: b, heroe: nora.1 })).aceptada());
    avanzar(&mut e.n, t + MIN + 25_000);
    assert!(e.n.aplicar_en(t + MIN + 25_000, Peticion::nueva("nora", "g5", Comando::UnirseABatalla { heroe: nora.1, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    avanzar(&mut e.n, t + 2 * MIN);
    assert!(e.n.aplicar_en(t + 2 * MIN, Peticion::nueva("carla", "g3", Comando::UnirseABatalla { heroe: carla.1, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    avanzar(&mut e.n, t + 3 * MIN);
    en_curso(&mut e.n, id, t + 3 * MIN, &[ana.1, beto, nora.1]);
    avanzar(&mut e.n, t + 8 * MIN);
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    assert!(aplicar(&mut e.n, t + 8 * MIN, "res", id, res).aceptada());
    e.n.avanzar_hasta(t + 3 * HORA);
    e.n
}

#[test]
fn unirse_a_la_defensa_desde_dentro_da_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let m = con_mundo!();
    let normal = guion_de_asedio(m, &|n, t| n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), guion_de_asedio(m, &|n, t| n.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), guion_de_asedio(m, &|_, _| {}).hash_estado(), "acelerado: las órdenes llevan su instante");
    let a_trozos = guion_de_asedio(m, &|n, t| {
        let ahora = n.ahora();
        for s in 1..=5 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    assert_eq!(hechos(&normal, "batalla.refuerzos").len(), 3);
    assert_eq!(hechos(&normal, "asentamiento.conquistada").len(), 1);
    let b = hechos(&normal, "asentamiento.conquistada")[0].2[0];
    let p = &normal.estado().asentamientos[&b];
    assert_eq!((&p.puerta, p.cargos), (&Default::default(), Default::default()), "al conquistarla su puerta vuelve a la de por defecto y sus cargos se vacían");
    // La foto de después de la conquista recupera lo mismo.
    let bytes = normal.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &arranque_mundo(m, 7).reglas, &m.0.hash().to_string()).unwrap();
    assert_eq!(vuelta.serializar(), bytes);
}

// ───────────────────────────── Caravanas ─────────────────────────────

impl Esc {
    /// Una caravana de la plaza con `carros` carros con buey, fuera del reparto automático.
    fn caravana(&mut self, actor: &str, plaza: u64, carros: u32) -> u64 {
        let id = self.ok(actor, Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
        self.ok(actor, Comando::ReservarCaravana { caravana: id, reservada: true });
        for k in 0..carros {
            self.ok(actor, Comando::AnadirCarro { caravana: id, tipo: TipoCarro::Basico });
            self.ok(actor, Comando::AnadirAnimal { caravana: id, carro: k, animal: Animal::Buey });
        }
        self.ok(actor, Comando::TerminarCaravana { caravana: id });
        id
    }
    /// Prepara la caravana de A hacia B con 100 de cobre y avanza hasta que sale. Devuelve el instante de salida.
    fn lanzar(&mut self, caravana: u64) -> Instante {
        let (a, b) = (self.a, self.b);
        self.dar(a, Cobre, 300_000);
        self.ok("ana", Comando::PrepararCaravana { caravana, destino: b, carga: vec![(Cobre, 100_000)], salir_en: None, escolta: None });
        for _ in 0..600 {
            if self.n.caravana(caravana).unwrap().estado == EstadoCaravana::EnTransito {
                return self.n.caravana(caravana).unwrap().plan.as_ref().unwrap().inicio().unwrap();
            }
            self.avanzar(MIN);
        }
        panic!("la caravana no salió");
    }
}

#[test]
fn una_caravana_atacada_por_un_humano_se_juega_en_unity_y_unity_dice_que_carros_se_pierden() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7);
    let (a, b) = (e.a, e.b);
    // Dos carros y una escolta de milicia cedida por un héroe residente.
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let (v0, rng0) = (e.n.version(), e.n.estado().rng.estado());
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    assert_eq!((e.n.version(), e.n.estado().rng.estado()), (v0 + 1, rng0));
    let id = e.n.batallas().next().unwrap().id;
    let bt = e.n.batalla(id).unwrap();
    // En la zona del dueño: aguante. Defiende la escolta cedida; la caravana va en el ticket con sus dos carros.
    assert!(matches!(&bt.ticket.contexto, combate::ciclo::Contexto::Caravana { caravanas, modalidad: combate::caravana::Modalidad::Aguante, .. } if *caravanas == vec![CaravanaEnBatalla { id: ca, carros: 2, lado: combate::resolucion::Lado::Defensor, clase: combate::ciclo::ClaseCaravana::Comercial }]));
    assert_eq!((bt.ticket.defensor.faccion, bt.ticket.defensor.participantes.len()), (Some(1), 0));
    assert_eq!(bt.ticket.defensor.sin_heroe.iter().map(|s| (s.id, s.dueno)).collect::<Vec<_>>(), vec![(milicia, Some(carla))]);
    assert_eq!((bt.bloqueo.caravanas.clone(), bt.bloqueo.ejercitos.clone()), (vec![ca], vec![atacante.0]));
    assert_eq!(candado(&e.n, carla, milicia), Some(id), "la escolta lleva el candado");
    // La caravana queda apartada (su plan en pausa) y nadie la toca; el hecho llega a su plaza de origen.
    assert_eq!(e.n.caravana(ca).unwrap().estado, EstadoCaravana::EnBatalla);
    assert_eq!(codigo(&e.ord("!ana", Comando::AnadirCarro { caravana: ca, tipo: TipoCarro::Basico })), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(hechos(&e.n, "batalla.abierta")[0].2, vec![a], "se entera la plaza de origen de la caravana");
    // Gana el atacante y Unity dice que se pierde el carro 1: en un aguante tampoco se salva nada (DISENO_CARAVANAS §11, 7).
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[atacante.1]);
    let mut res = resultado(&e.n, id, Lado::Atacante, 5);
    res.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Atacante))];
    // Un carro que no existe se rechaza entero.
    let mut mala = res.clone();
    mala.objetivos.push((format!("car-{ca}:2"), Some(Lado::Atacante)));
    assert_eq!(rechazado(&mut e.n, t + MIN, "mala", Comando::AplicarResultado { batalla: id, resultado: mala }), rechazos::BATALLA_RESULTADO_INVALIDO);
    assert!(aplicar(&mut e.n, t + 2 * MIN, "res", id, res).aceptada());
    let k = e.n.caravana(ca).unwrap();
    assert_eq!((k.carros.len(), k.contenido[&Cobre], k.estado), (1, 50_000, EstadoCaravana::EnTransito), "pierde el carro con su mitad de la carga, también en un aguante, y sigue su viaje");
    assert!(e.n.ejercito(atacante.0).unwrap().caravanas_adjuntas.is_empty() && e.carga(atacante.0, Cobre) == 0, "la F2 no tiene plazas, sin origen no hay caravana nueva: lo robado se destruye");
    let s = e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap();
    assert_eq!((s.cantidad, s.contenedor, s.reserva_batalla), (0, militar::escuadra::Contenedor::Campamento, None), "la escolta cae: a 0 y de vuelta al campamento de su héroe");
    assert!(k.escolta.is_empty() && !e.n.ejercito(atacante.0).unwrap().en_batalla);
    assert!(!hechos(&e.n, "comercio.caravana_sale_de_batalla").is_empty());
    // Los logros (6B): la caravana capturada en Unity, la batalla librada (con Rey: el atacante es el primero de la F2, que aquí no tiene plazas) y los dos bueyes de la caravana.
    assert_eq!(comun::logros_de_hechos(&e.n), vec![(Contador::CaravanasDestruidasOCapturadas, 1), (Contador::AnimalesComprados, 2), (Contador::BatallasLibradas, 1), (Contador::BatallasConRey, 1)]);
    let _ = b;
}

#[test]
fn si_la_caravana_resiste_en_unity_conserva_sus_carros_su_escolta_sus_supervivientes_y_el_atacante_queda_herido() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[atacante.1]);
    let res = resultado(&e.n, id, Lado::Defensor, 5);
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    // La caravana sigue su viaje intacta; la escolta, con los supervivientes que dijo Unity y todavía cedida; el atacante, herido y sin nada.
    let k = e.n.caravana(ca).unwrap();
    assert_eq!((k.carros.len(), k.contenido[&Cobre], k.estado, k.escolta.len()), (2, 100_000, EstadoCaravana::EnTransito, 1));
    let s = e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap();
    assert_eq!((s.cantidad, s.contenedor, s.reserva_batalla), (20, militar::escuadra::Contenedor::Escolta(ca), None));
    assert!(e.n.heroe_herido(atacante.1) && !e.n.ejercito(atacante.0).unwrap().en_batalla);
    assert_eq!(e.carga(atacante.0, Cobre), 0);
}

#[test]
fn si_unity_da_por_perdidos_todos_los_carros_la_caravana_desaparece() {
    let m = con_mundo!();
    // Sin los bandidos que aparecen solos; los del artefacto pueden caer en el camino, así que se ataca en el tramo fuera de toda zona y antes de ellos. Beto, de la F2, tiene su plaza C.
    let mut e = montar_hermanas_sin_bandidos_que_aparecen(m, 10);
    let (ahora, pc) = (e.n.ahora(), sitio_rico(&e.n, &m.0, 6, 2));
    let c = fundar(&mut e.n, ahora, "c", "zoe", 2, pc);
    let ca = e.caravana("ana", e.a, 1);
    e.lanzar(ca);
    let (desde, hasta) = comun::tramo_libre_de_la_caravana(&e.n, ca).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    // Fuera de las plazas no hay zona de nadie: disputa de carros.
    e.n.avanzar_hasta((desde + hasta) / 2);
    let donde = e.n.posicion_de_caravana(ca, e.n.ahora()).unwrap();
    let atacante = e.ejercito("beto", 2, donde, &[Tropa::ArquerosCompuesto]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let bt = e.n.batalla(id).unwrap();
    assert!(matches!(&bt.ticket.contexto, combate::ciclo::Contexto::Caravana { caravanas, modalidad: combate::caravana::Modalidad::Disputa, .. } if *caravanas == vec![CaravanaEnBatalla { id: ca, carros: 1, lado: combate::resolucion::Lado::Defensor, clase: combate::ciclo::ClaseCaravana::Comercial }]));
    // Sin escolta defienden los carreteros, que no son de nadie (una escuadra sin dueño con id de la partida, fuera de cualquier héroe).
    let carreteros = &bt.ticket.defensor.sin_heroe[0];
    assert_eq!((carreteros.dueno, carreteros.efectivos, carreteros.tropa), (None, 13, Tropa::MiliciaLanceros));
    assert_eq!(e.n.escuadra(carreteros.id).map(|_| ()), None);
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[atacante.1]);
    let mut res = resultado(&e.n, id, Lado::Atacante, 5);
    res.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Atacante))];
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    assert!(e.n.caravana(ca).is_none());
    assert!(hechos(&e.n, "comercio.caravana_perdida").iter().any(|h| dato(h, "caravana") == ca as i64));
    let robada = e.n.ejercito(atacante.0).unwrap().caravanas_adjuntas.iter().filter_map(|&k| e.n.caravana(k)).next().expect("los carros robados son una caravana nueva enganchada al ejército");
    assert_eq!((robada.carros.len(), robada.contenido[&Cobre], robada.estado, robada.origen as u64), (1, 100_000, EstadoCaravana::Adjunta, c), "el carro y toda la carga, para quien los tomó, con la plaza de su Facción más cercana de origen");
}

/// El asalto de beto (F2) a la caravana de ana, de dos carros, en el aguante de A y con una escolta cedida de carla, resuelto con el resultado que sale de `ajuste` (parte de uno que
/// gana el atacante sin muertos). Devuelve la partida, la caravana, el atacante, y la escuadra de la escolta.
fn asalto_resuelto(m: &'static M, ajuste: &dyn Fn(&mut ResultadoDeBatalla, u64)) -> (Esc, u64, (u64, u64), (u64, u64)) {
    let mut e = montar_hermanas(m, 7);
    // Beto, de la F2, tiene su plaza C: es el origen de la caravana nueva con los carros que se lleve.
    let (ahora, pc) = (e.n.ahora(), sitio_rico(&e.n, &m.0, 6, 2));
    fundar(&mut e.n, ahora, "c", "zoe", 2, pc);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[atacante.1]);
    let mut res = resultado(&e.n, id, Lado::Atacante, 0);
    ajuste(&mut res, ca);
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    (e, ca, atacante, (carla, milicia))
}

/// DISENO_CARAVANAS §6: en un empate (se acaba el tiempo o todos los carros asegurados) nadie sale herido, cada carro se queda con su bando y todos ganan 4 de experiencia, como el que gana.
#[test]
fn un_empate_en_una_batalla_de_caravana_no_hiere_a_nadie_conserva_los_carros_y_da_a_todos_la_experiencia_del_que_gana() {
    let m = con_mundo!();
    let escolta_gana = |(e, _, _, (carla, milicia)): &(Esc, u64, (u64, u64), (u64, u64))| e.n.heroe(*carla).unwrap().heroe.escuadra(*milicia).unwrap().experiencia;
    // Se acaba el tiempo con el carro 1 en manos del atacante, que fue el último en controlarlo.
    let empate = asalto_resuelto(m, &|r, ca| {
        (r.empate, r.razon) = (true, Razon::TiempoAgotado);
        r.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Atacante))];
    });
    let pierde = asalto_resuelto(m, &|r, ca| r.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Defensor))]);
    let gana = asalto_resuelto(m, &|r, ca| {
        (r.ganador, r.objetivos) = (Lado::Defensor, vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Defensor))]);
    });
    let (e, ca, atacante, (carla, milicia)) = &empate;
    assert!(!e.n.heroe_herido(atacante.1), "en un empate nadie sale herido");
    let robada = e.n.ejercito(atacante.0).unwrap().caravanas_adjuntas.iter().filter_map(|&k| e.n.caravana(k)).collect::<Vec<_>>();
    assert_eq!((e.n.caravana(*ca).unwrap().carros.len(), robada.len(), robada[0].carros.len(), robada[0].contenido[&Cobre]), (1, 1, 1, 50_000), "cada carro, para el último bando que lo controló, con su mitad de la carga");
    assert_eq!(e.n.heroe(*carla).unwrap().heroe.escuadra(*milicia).unwrap().cantidad, 25, "la escolta no cae por perder un carro en un empate");
    assert_eq!(e.n.caravana(*ca).unwrap().escolta.iter().map(|c| c.id).collect::<Vec<_>>(), vec![*milicia], "y sigue asignada a la caravana: no se va a casa");
    assert!(escolta_gana(&gana) > escolta_gana(&pierde), "el que gana gana más que el que pierde");
    assert_eq!(escolta_gana(&empate), escolta_gana(&gana), "en un empate, 4 para todos: también para quien el relleno de `ganador` daría 2");
}

/// DISENO_CARAVANAS §11: si el bando de la caravana gana pero pierde un carro, su escolta no cae ni se va a casa: sigue con lo que le queda de caravana.
#[test]
fn si_el_bando_de_la_caravana_gana_pero_pierde_un_carro_su_escolta_sigue_asignada() {
    let m = con_mundo!();
    let (e, ca, _, (carla, milicia)) = asalto_resuelto(m, &|r, ca| {
        r.ganador = Lado::Defensor;
        r.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Atacante))];
    });
    assert_eq!(e.n.caravana(ca).unwrap().carros.len(), 1, "perdió un carro");
    assert_eq!(e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap().cantidad, 25);
    assert_eq!(e.n.caravana(ca).unwrap().escolta.iter().map(|c| c.id).collect::<Vec<_>>(), vec![milicia], "sigue asignada");
}

/// DISENO_CARAVANAS §6 y §7: quien se rinde pierde y sale herido; la caravana, que defendía, sigue entera.
#[test]
fn quien_se_rinde_en_una_batalla_de_caravana_sale_herido_y_el_otro_bando_se_queda_con_los_carros() {
    let m = con_mundo!();
    let (e, ca, atacante, _) = asalto_resuelto(m, &|r, ca| {
        (r.ganador, r.razon) = (Lado::Defensor, Razon::Rendicion);
        r.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Defensor)), (format!("car-{ca}:1"), Some(Lado::Defensor))];
    });
    assert!(e.n.heroe_herido(atacante.1), "el que se rinde sale herido");
    assert_eq!(e.n.caravana(ca).unwrap().carros.len(), 2);
    // La escolta y los carreteros son IA y nunca se rinden: si el atacante los extermina, se lleva los dos carros con su carga y la escolta cae: una caravana nueva enganchada a su ejército.
    let (e, ca, atacante, (carla, milicia)) = asalto_resuelto(m, &|r, ca| {
        (r.ganador, r.razon) = (Lado::Atacante, Razon::Aniquilacion);
        r.objetivos = vec![(format!("car-{ca}:0"), Some(Lado::Atacante)), (format!("car-{ca}:1"), Some(Lado::Atacante))];
    });
    assert!(e.n.caravana(ca).is_none() && !e.n.heroe_herido(atacante.1));
    let robada = e.n.ejercito(atacante.0).unwrap().caravanas_adjuntas.iter().filter_map(|&k| e.n.caravana(k)).collect::<Vec<_>>();
    assert_eq!((robada.len(), robada[0].carros.len(), robada[0].contenido[&Cobre]), (1, 2, 100_000));
    assert_eq!(e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap().cantidad, 0, "la escolta del bando que pierde cae");
}

// ───────────────────────────── Bandidos que acosan (quinta ronda) ─────────────────────────────

/// El primer instante (en pasos de un segundo) en que el plan está a ≤ `radioAtaqueCaravana` de `donde`.
fn llegada_al_radio(plan: &base::Plan, donde: Punto, desde: Instante) -> Instante {
    let radio = combate::Reglas::cargar().bandidos.radio_ataque_caravana;
    (desde..).step_by(1_000).find(|&t| plan.posicion_en(t).unwrap().dist(donde) <= radio).expect("el plan cruza el radio")
}

/// Un trozo de tierra libre cerca de A donde marchar 60 u hacia el este sin acercarse a ningún campamento de bandidos de los que ya hay (los de las plazas y los de las vetas también
/// acosan: la prueba solo quiere el suyo). Devuelve su inicio y su fin.
fn tramo_sin_bandidos(e: &Esc) -> (Punto, Punto) {
    let ya: Vec<Punto> = e.n.campamentos_de_bandidos().map(|b| b.posicion).collect();
    let libre = |p: Punto| e.n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none()) && ya.iter().all(|b| b.dist(p) > 45_000);
    let centro = e.pos(e.a);
    for r in (80..=240).step_by(20).map(|k| k * 1_000) {
        for g in (0..360).step_by(15) {
            let p = comun::real::hacia(centro, r as i64, g as i32);
            let (medio, fin) = (Punto::new(p.x + 30_000, p.y), Punto::new(p.x + 60_000, p.y));
            if [p, medio, fin].into_iter().all(libre) {
                return (p, fin);
            }
        }
    }
    panic!("sin un tramo libre de bandidos cerca de A");
}

/// Una columna de ana con esas tropas y su héroe humano, con esas caravanas (ya creadas, de A) enganchadas y con algo de cobre cada una, y 41 000 de madera en el carro, que marcha 60 u por un tramo libre de bandidos, y
/// un campamento de bandidos de ese nivel al 40 % del camino. Devuelve la columna, el campamento y el instante exacto en que el plan entra a ≤ 7 u de él.
fn columna_hacia_bandidos(e: &mut Esc, caravanas: &[u64], tropas: &[Tropa], nivel: u8) -> ((u64, u64), u64, Instante) {
    let (inicio, fin_del_tramo) = tramo_sin_bandidos(e);
    let col = columna(&mut e.n, "ana", 1, inicio);
    for &t in tropas {
        e.ok("admin", Comando::DarEscuadra { heroe: col.1, tropa: t, cantidad: completa(t) });
    }
    humano(&mut e.n, col.1);
    e.ok("admin", Comando::DarSuministro { ejercito: col.0, recurso: Madera, cantidad: 41_000 });
    // Un carro vacío no se asalta (Orden_Publico §7.1): cada caravana lleva diez de cobre.
    let a = e.a;
    e.dar(a, Cobre, 100_000);
    for &caravana in caravanas {
        e.ok("admin", Comando::AdjuntarCaravana { caravana, ejercito: col.0 });
        e.ok("admin", Comando::CargarCaravana { ejercito: col.0, caravana, asentamiento: a, recurso: Cobre, cantidad: 10_000 });
    }
    e.ok("ana", Comando::MarcharA { ejercito: col.0, destino: fin_del_tramo });
    let plan = e.n.ejercito(col.0).unwrap().plan.clone();
    let (t0, fin) = (plan.inicio().unwrap(), plan.fin().unwrap());
    let donde = plan.posicion_en(t0 + (fin - t0) * 4 / 10).unwrap();
    let campamento = e.ok("admin", Comando::ColocarBandidos { posicion: donde, nivel }).creadas[0];
    (col, campamento, llegada_al_radio(&plan, donde, e.n.ahora()))
}

#[test]
fn los_bandidos_que_acosan_una_caravana_adjunta_a_una_columna_con_heroes_la_juegan_en_unity_y_el_resultado_se_aplica() {
    let m = con_mundo!();
    // Gana el bandido o gana la columna, con un humano a bordo o con un bot (también va a Unity, sin tokens).
    for (gana_el_bandido, humano) in [(true, true), (false, true), (true, false)] {
        let mut e = montar(m, 7);
        let ca = e.caravana("ana", e.a, 1);
        let (col, camp, llegada) = columna_hacia_bandidos(&mut e, &[ca], &[Tropa::EspadachinesBronce], 3);
        if !humano {
            e.ok("admin", Comando::FijarControlador { heroe: col.1, controlador: Controlador::Bot });
        }
        e.n.avanzar_hasta(llegada - 1_000);
        assert!(e.n.batallas().next().is_none(), "aún no ha llegado al radio");
        e.n.avanzar_hasta(llegada + 1_000);
        // La columna se detiene y se abre la convocatoria: nadie se ha llevado nada todavía.
        assert_eq!(hechos(&e.n, "bandidos.saqueo_convocado").len(), 1);
        e.n.avanzar_hasta(llegada + 31_000);

        // Con servidores de batalla y héroes a bordo no se tira con números: se abre una batalla de saqueo en la que atacan los bandidos y defienden los héroes de la columna.
        let con_numeros = hechos(&e.n, "bandidos.caravana_saqueada").len() + hechos(&e.n, "bandidos.saqueo_rechazado").len();
        assert_eq!((con_numeros, e.n.batallas().count()), (0, 1), "una batalla de saqueo, sin tirada con números");
        let bt = e.n.batallas().next().unwrap();
        let id = bt.id;
        assert!(matches!(&bt.ticket.contexto, combate::ciclo::Contexto::SaqueoCaravana { campamento, nivel: 3, caravanas, modalidad: combate::caravana::Modalidad::Disputa, .. } if *caravanas == vec![CaravanaEnBatalla { id: ca, carros: 1, lado: combate::resolucion::Lado::Defensor, clase: combate::ciclo::ClaseCaravana::Comercial }] && *campamento as u64 == camp));
        assert_eq!(bt.iniciada_por, 0, "nadie la inicia: ningún héroe puede cancelarla");
        let (atacante, defensor) = (&bt.ticket.atacante, &bt.ticket.defensor);
        assert_eq!((atacante.faccion, atacante.participantes.len(), atacante.sin_heroe.len()), (None, 0, 0), "los bandidos no son de nadie ni llevan héroes ni escuadras: su composición es del servidor de batallas");
        assert_eq!((defensor.faccion, defensor.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), defensor.sin_heroe.len()), (Some(1), vec![col.1], 0));
        assert_eq!((bt.bloqueo.ejercitos.clone(), bt.bloqueo.caravanas.clone(), bt.bloqueo.campamento), (vec![col.0], vec![ca], Some(camp as u32)));
        assert_eq!(hechos(&e.n, "evento_pve.abierta").len(), 1);
        assert_eq!(dato(&hechos(&e.n, "evento_pve.abierta")[0], "contexto"), 6);
        assert_eq!((e.n.caravana(ca).unwrap().estado, e.n.ejercito(col.0).unwrap().en_batalla), (EstadoCaravana::EnBatalla, true));
        let r = e.ord("ana", Comando::CancelarBatalla { heroe: col.1, batalla: id });
        assert_eq!(codigo(&r), rechazos::BATALLA_NO_PUEDE_CANCELAR, "ni el defensor la cancela: {r:?}");
        let a = e.a;
        assert_eq!(codigo(&e.ord("ana", Comando::MarcharA { ejercito: col.0, destino: e.pos(a) })), rechazos::BATALLA_BLOQUEADO);

        // Unity decide, como en una batalla de caravana (decisión del autor del 2026-12-13): el resultado da su carro a uno u otro bando.
        let t = e.n.ahora() + MIN;
        let humanos: Vec<u64> = if humano { vec![col.1] } else { vec![] };
        en_curso(&mut e.n, id, t, &humanos);
        let res = resultado(&e.n, id, if gana_el_bandido { Lado::Atacante } else { Lado::Defensor }, 5);
        assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
        let ej = e.n.ejercito(col.0).unwrap();
        assert!(!ej.en_batalla && ej.marchando(), "la columna retoma su camino");
        // Si gana la columna, el campamento nivel 3 le paga a su héroe madera y piedra (`botinPorHeroe`) y trigo (`trigoPorHeroe`) al carro.
        let premio = combate::Reglas::cargar().bandidos.niveles[2].botin_por_heroe;
        assert_eq!(e.carga(col.0, Madera), if gana_el_bandido { 41_000 } else { 41_000 + premio }, "el carro de la columna no se toca: los bandidos solo roban de la caravana");
        if gana_el_bandido {
            // Ganan los bandidos con su único carro: lo destruyen con lo que lleva y la caravana se pierde; no se roba ningún porcentaje.
            assert!(e.n.caravana(ca).is_none() && ej.caravanas_adjuntas.is_empty(), "la caravana se pierde con su carro");
            let h = &hechos(&e.n, "bandidos.caravana_saqueada")[0];
            assert_eq!((dato(h, "caravana"), dato(h, "carrosPerdidos")), (ca as i64, 1));
        } else {
            let k = e.n.caravana(ca).unwrap();
            assert_eq!((k.estado, ej.caravanas_adjuntas.clone()), (EstadoCaravana::Adjunta, vec![ca]), "sigue enganchada a su columna");
            assert_eq!(k.contenido.values().sum::<i64>(), 10_000, "intacta");
            assert_eq!(dato(&hechos(&e.n, "bandidos.saqueo_rechazado")[0], "carrosPerdidos"), 0);
        }
        // Si gana la columna, los bandidos que la emboscaron caen (2026-11-06), con el premio de destruirlos; si ganan ellos, siguen donde estaban.
        assert_eq!(e.n.campamento_de_bandidos(camp).is_some(), gana_el_bandido, "el campamento cae si lo vence la columna");
        assert_eq!(hechos(&e.n, "bandidos.campamento_vencido").len(), !gana_el_bandido as usize);
        // Y el cruce acabó ahí: los bandidos no la acosan otra vez.
        e.n.avanzar_hasta(t + 20 * MIN);
        assert_eq!(e.n.batallas().filter(|b| b.id != id).count(), 0, "no se abre otra batalla");
        assert_eq!(hechos(&e.n, "evento_pve.abierta").len(), 1);
    }
}

#[test]
fn los_bandidos_que_acosan_una_caravana_sin_heroes_la_resuelven_con_numeros_aunque_haya_servidores_de_batalla() {
    let m = con_mundo!();
    // Suelta, con una escolta de tropa cedida pero sin héroe a bordo.
    // Sin los bandidos que aparecen solos; el suyo va en el tramo del viaje fuera de toda zona y antes de los del artefacto.
    let mut e = montar_hermanas_sin_bandidos_que_aparecen(m, 10);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    e.lanzar(ca);
    let plan = e.n.caravana(ca).unwrap().plan.clone().unwrap();
    let (desde, hasta) = comun::tramo_libre_de_la_caravana(&e.n, ca).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    let donde = plan.posicion_en(desde + (hasta - desde) * 6 / 10).unwrap();
    let camp = e.ok("admin", Comando::ColocarBandidos { posicion: donde, nivel: 3 }).creadas[0];
    let llegada = llegada_al_radio(&plan, donde, e.n.ahora());
    e.n.avanzar_hasta(llegada - 1_000);
    let rng0 = e.n.estado().rng.estado();
    e.n.avanzar_hasta(llegada + 1_000);
    let suyos = |e: &Esc, c: &str| hechos(&e.n, c).into_iter().filter(|h| dato(h, "campamento") == camp as i64).count();
    assert_eq!(suyos(&e, "bandidos.caravana_saqueada") + suyos(&e, "bandidos.saqueo_rechazado"), 0, "durante la convocatoria no se tira nada");
    assert_eq!(e.n.estado().rng.estado(), rng0);
    e.n.avanzar_hasta(llegada + 31_000);
    assert_eq!(suyos(&e, "bandidos.caravana_saqueada") + suyos(&e, "bandidos.saqueo_rechazado"), 1, "una tirada con números");
    assert_eq!(e.n.batallas().filter(|b| b.estado != EstadoBatalla::Aplicada).count(), 0, "ninguna batalla de Unity: solo la convocatoria, resuelta con números");
    assert_ne!(e.n.estado().rng.estado(), rng0, "gastó la tirada");

    // Adjunta a una columna cuyos héroes están todos heridos: tampoco hay héroes que defiendan.
    let mut e = montar(m, 7);
    let ca = e.caravana("ana", e.a, 1);
    let (col, camp, llegada) = columna_hacia_bandidos(&mut e, &[ca], &[Tropa::EspadachinesBronce], 3);
    e.n.avanzar_hasta(llegada - 2_000);
    e.ok("admin", Comando::HerirHeroe { heroe: col.1 });
    e.n.avanzar_hasta(llegada + 31_000);
    let suyos = |e: &Esc, c: &str| hechos(&e.n, c).into_iter().filter(|h| dato(h, "campamento") == camp as i64).count();
    assert_eq!(suyos(&e, "bandidos.caravana_saqueada") + suyos(&e, "bandidos.saqueo_rechazado"), 1);
    assert_eq!(e.n.batallas().filter(|b| b.estado != EstadoBatalla::Aplicada).count(), 0);
}

#[test]
fn los_bandidos_que_acosan_una_columna_con_dos_caravanas_juegan_las_dos_en_la_misma_batalla_de_unity_y_el_resultado_se_aplica_a_cada_una() {
    let m = con_mundo!();
    // Gana el bandido (Unity le da el único carro de una caravana y uno de los dos de la otra) o gana la columna.
    for gana_el_bandido in [true, false] {
        let mut e = montar(m, 7);
        let a = e.a;
        // Dos caravanas de A, de uno y de dos carros, cada una con la escolta de milicia que cede un héroe residente.
        let ca1 = e.caravana("ana", a, 1);
        e.avanzar(10 * MIN);
        let ca2 = e.caravana("ana", a, 2);
        let escolta = |e: &mut Esc, cuenta: &str, caravana: u64| {
            let heroe = e.heroe_en(&m.0, cuenta, 1, a);
            let milicia = e.ok("admin", Comando::DarEscuadra { heroe, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
            e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana });
            e.ok(cuenta, Comando::AsignarEscolta { caravana, heroe, escuadras: vec![milicia] });
            e.ok("admin", Comando::TerminarCaravana { caravana });
            (heroe, milicia)
        };
        let (esc1, esc2) = (escolta(&mut e, "carla", ca1), escolta(&mut e, "dora", ca2));
        let (col, camp, llegada) = columna_hacia_bandidos(&mut e, &[ca1, ca2], &[Tropa::EspadachinesBronce], 3);
        e.n.avanzar_hasta(llegada + 31_000);

        // Una sola batalla con las dos caravanas en el contexto, cada una con sus carros, y las dos bloqueadas junto a la columna y el campamento.
        assert_eq!((hechos(&e.n, "bandidos.caravana_saqueada").len() + hechos(&e.n, "bandidos.saqueo_rechazado").len(), e.n.batallas().count()), (0, 1), "una batalla, sin tirada con números");
        let bt = e.n.batallas().next().unwrap();
        let id = bt.id;
        assert!(matches!(&bt.ticket.contexto, combate::ciclo::Contexto::SaqueoCaravana { caravanas, modalidad: combate::caravana::Modalidad::Disputa, .. } if *caravanas == vec![CaravanaEnBatalla { id: ca1, carros: 1, lado: combate::resolucion::Lado::Defensor, clase: combate::ciclo::ClaseCaravana::Comercial }, CaravanaEnBatalla { id: ca2, carros: 2, lado: combate::resolucion::Lado::Defensor, clase: combate::ciclo::ClaseCaravana::Comercial }]));
        assert_eq!((bt.bloqueo.ejercitos.clone(), bt.bloqueo.caravanas.clone(), bt.bloqueo.campamento), (vec![col.0], vec![ca1, ca2], Some(camp as u32)));
        assert_eq!(bt.ticket.defensor.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), vec![col.1], "defienden los héroes de la columna; las escoltas cedidas no combaten");
        for ca in [ca1, ca2] {
            assert_eq!(e.n.caravana(ca).unwrap().estado, EstadoCaravana::EnBatalla, "las dos quedan apartadas");
            assert_eq!(codigo(&e.ord("!ana", Comando::AnadirCarro { caravana: ca, tipo: TipoCarro::Basico })), rechazos::BATALLA_BLOQUEADO);
        }
        assert_eq!(hechos(&e.n, "evento_pve.abierta").len(), 1);

        // El resultado nombra cada carro una vez, como en una batalla de caravana: un objetivo que no es un carro del ticket, o uno repetido, lo rechaza entero.
        let t = e.n.ahora() + MIN;
        en_curso(&mut e.n, id, t, &[col.1]);
        for (k, carro) in ["0".to_string(), format!("car-{}:0", ca2 + 1_000), format!("car-{ca1}:1"), format!("car-{ca2}:2"), format!("car-{ca2}:1"), format!("car-{ca2}:x")].into_iter().enumerate() {
            let mut mala = resultado(&e.n, id, Lado::Atacante, 5);
            // El quinto es un carro válido, pero repetido: el resultado ya los nombra todos.
            mala.objetivos.push((carro, Some(Lado::Atacante)));
            assert_eq!(rechazado(&mut e.n, t + (k as i64 + 1) * 1_000, &format!("mala{k}"), Comando::AplicarResultado { batalla: id, resultado: mala }), rechazos::BATALLA_RESULTADO_INVALIDO, "caso {k}");
        }

        // La foto a mitad de la batalla lleva las dos caravanas y vuelve idéntica; la del formato anterior (una sola caravana) se rechaza con su motivo.
        let bytes = e.n.estado().serializar();
        assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
        let vuelta = nucleo::Estado::deserializar(&bytes, &arranque_mundo(m, 7).reglas, &m.0.hash().to_string()).unwrap();
        assert_eq!((vuelta.serializar(), vuelta.batallas.clone()), (bytes.clone(), e.n.estado().batallas.clone()));

        let mut res = resultado(&e.n, id, if gana_el_bandido { Lado::Atacante } else { Lado::Defensor }, 5);
        if gana_el_bandido {
            res.objetivos = vec![(format!("car-{ca1}:0"), Some(Lado::Atacante)), (format!("car-{ca2}:0"), Some(Lado::Atacante)), (format!("car-{ca2}:1"), Some(Lado::Defensor))];
        }
        assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
        let ej = e.n.ejercito(col.0).unwrap();
        assert!(!ej.en_batalla && ej.marchando(), "la columna retoma su camino");
        let premio = combate::Reglas::cargar().bandidos.niveles[2].botin_por_heroe;
        assert_eq!(e.carga(col.0, Madera), if gana_el_bandido { 41_000 } else { 41_000 + premio }, "el carro de la columna no se toca; si gana la columna, el botín del campamento nivel 3");
        let escuadra = |(h, s): (u64, u64)| e.n.heroe(h).unwrap().heroe.escuadra(s).map(|s| (s.cantidad, s.contenedor, s.reserva_batalla)).unwrap();
        if gana_el_bandido {
            // Los bandidos destruyen los carros que se quedan: la de un carro se pierde (su escolta vuelve entera a su héroe) y a la de dos le queda uno, protegido de todos los campamentos y sin
            // la carga del carro perdido; ningún porcentaje robado.
            assert_eq!((e.n.caravana(ca1).is_none(), e.n.caravana(ca2).unwrap().carros.len(), ej.caravanas_adjuntas.clone()), (true, 1, vec![ca2]));
            let k = e.n.caravana(ca2).unwrap();
            assert!(k.protegida_hasta.is_some_and(|h| h > t) && k.contenido.values().sum::<i64>() < 10_000);
            let (cantidad, contenedor, _) = escuadra(esc1);
            assert!(cantidad == 25 && contenedor != militar::escuadra::Contenedor::Escolta(ca1), "{contenedor:?}");
            assert_eq!(escuadra(esc2), (25, militar::escuadra::Contenedor::Escolta(ca2), None), "la escolta de la que sigue no cae: no combatió");
            let perdidos: Vec<(i64, i64)> = hechos(&e.n, "bandidos.caravana_saqueada").iter().map(|h| (dato(h, "caravana"), dato(h, "carrosPerdidos"))).collect();
            assert_eq!(perdidos, vec![(ca1 as i64, 1), (ca2 as i64, 1)]);
        } else {
            // Gana la columna con todos los carros: las dos siguen enteras, sin protección, y la escolta cedida, que no combate, sigue cedida y entera.
            assert_eq!((e.n.caravana(ca1).unwrap().carros.len(), e.n.caravana(ca2).unwrap().carros.len(), ej.caravanas_adjuntas.clone()), (1, 2, vec![ca1, ca2]));
            for (esc, ca) in [(esc1, ca1), (esc2, ca2)] {
                let k = e.n.caravana(ca).unwrap();
                assert_eq!((k.protegida_hasta.is_some_and(|h| h > t), k.contenido.values().sum::<i64>()), (false, 10_000));
                assert_eq!(escuadra(esc), (25, militar::escuadra::Contenedor::Escolta(ca), None));
            }
        }
        assert_eq!(e.n.campamento_de_bandidos(camp).is_some(), gana_el_bandido, "cae si lo vence la columna (2026-11-06)");
        e.n.avanzar_hasta(t + 20 * MIN);
        assert_eq!(hechos(&e.n, "evento_pve.abierta").len(), 1, "no se abre otra batalla");
    }
}

/// El saqueo (Encargo D): la columna se detiene 30 s con el campamento y la caravana reservados, el hecho avisa a la Facción, la foto vuelve igual a mitad de la convocatoria y a mitad de la
/// batalla, y si Conquest no contesta en el tiempo de la batalla gana el defensor: cae el campamento y los héroes que lucharon cobran sus monedas.
#[test]
fn el_saqueo_detiene_la_columna_30_s_y_si_se_agota_el_tiempo_de_la_batalla_gana_el_defensor() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let ca = e.caravana("ana", e.a, 1);
    let (col, camp, llegada) = columna_hacia_bandidos(&mut e, &[ca], &[Tropa::EspadachinesBronce], 3);
    let monedas0 = e.n.heroe(col.1).unwrap().heroe.monedas;
    e.n.avanzar_hasta(llegada + 1_000);

    // Convocatoria: la columna y la caravana paradas, el campamento reservado y nada robado; el hecho dice cuándo empieza.
    let avisos = hechos(&e.n, "bandidos.saqueo_convocado");
    assert_eq!(avisos.len(), 1);
    let bt = e.n.batallas().next().unwrap();
    let id = bt.id;
    assert_eq!((dato(&avisos[0], "campamento"), dato(&avisos[0], "caravana"), dato(&avisos[0], "nivel"), dato(&avisos[0], "batalla")), (camp as i64, ca as i64, 3, id as i64));
    assert_eq!(dato(&avisos[0], "empiezaEn"), avisos[0].0 + 30_000);
    assert_eq!((bt.convocatoria_hasta, bt.bloqueo.campamento, bt.bloqueo.caravanas.clone()), (Some(avisos[0].0 + 30_000), Some(camp as u32), vec![ca]));
    assert_eq!((e.n.caravana(ca).unwrap().estado, e.n.ejercito(col.0).unwrap().en_batalla), (EstadoCaravana::EnBatalla, true));
    assert_eq!(hechos(&e.n, "bandidos.caravana_saqueada").len() + hechos(&e.n, "bandidos.saqueo_rechazado").len(), 0);
    let foto = |e: &Esc| {
        let bytes = e.n.estado().serializar();
        let vuelta = nucleo::Estado::deserializar(&bytes, &arranque_mundo(m, 7).reglas, &m.0.hash().to_string()).unwrap();
        assert_eq!((vuelta.serializar(), vuelta.batallas.clone()), (bytes, e.n.estado().batallas.clone()));
    };
    foto(&e);

    // Acaba la convocatoria con un héroe: batalla de Unity, la misma, con el contexto nuevo; la foto a mitad de la batalla vuelve igual.
    e.n.avanzar_hasta(avisos[0].0 + 31_000);
    assert_eq!((e.n.batallas().count(), hechos(&e.n, "bandidos.saqueo_convocado").len()), (1, 1), "ni otra batalla ni otro saqueo del mismo campamento");
    let bt = e.n.batalla(id).unwrap();
    assert!(matches!(bt.ticket.contexto, combate::ciclo::Contexto::SaqueoCaravana { nivel: 3, .. }));
    let expira = bt.expira_en;
    foto(&e);

    // Sin resultado de Conquest, a los 15 min gana el defensor: cae el campamento, el botín va a la caravana y las monedas al héroe que lucha.
    e.n.avanzar_hasta(expira + 1_000);
    assert_eq!((e.n.campamento_de_bandidos(camp).is_none(), hechos(&e.n, "bandidos.campamento_vencido").len()), (true, 1));
    assert!(e.n.heroe(col.1).unwrap().heroe.monedas > monedas0, "monedas al héroe que defendió");
    assert_eq!(e.n.caravana(ca).unwrap().estado, EstadoCaravana::Adjunta);
    assert!(!e.n.ejercito(col.0).unwrap().en_batalla);
    assert_eq!(hechos(&e.n, "bandidos.caravana_saqueada").len(), 0, "nadie saqueó");
    foto(&e);
}

/// Una batalla de saqueo de caravanas contra bandidos de principio a fin con las órdenes en instantes fijos: `avanzar` solo decide cómo se mueve el reloj hasta el cruce.
fn guion_de_acoso(m: &'static M, avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    let mut e = montar(m, 7);
    let ca1 = e.caravana("ana", e.a, 1);
    e.avanzar(10 * MIN);
    let ca2 = e.caravana("ana", e.a, 2);
    let (col, _, llegada) = columna_hacia_bandidos(&mut e, &[ca1, ca2], &[Tropa::EspadachinesBronce], 3);
    avanzar(&mut e.n, llegada - 1_000);
    e.n.avanzar_hasta(llegada + MIN);
    let id = e.n.batallas().next().expect("el acoso abrió una batalla").id;
    let t = llegada + MIN;
    let revision = e.n.batalla(id).unwrap().ticket.revision;
    let r = msg(&mut e.n, t, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[col.1]) });
    assert!(r.aceptada(), "{r:?}");
    avanzar(&mut e.n, t + MIN);
    assert!(msg(&mut e.n, t + MIN, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    avanzar(&mut e.n, t + 3 * MIN);
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    assert!(aplicar(&mut e.n, t + 3 * MIN, "res", id, res).aceptada());
    e.n.avanzar_hasta(t + 3 * HORA);
    e.n
}

#[test]
fn el_acoso_de_bandidos_por_unity_da_el_mismo_hash_normal_acelerado_y_a_trozos_y_su_foto_vuelve_igual() {
    let m = con_mundo!();
    let normal = guion_de_acoso(m, &|n, t| n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), guion_de_acoso(m, &|n, t| n.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), guion_de_acoso(m, &|_, _| {}).hash_estado(), "acelerado: las órdenes llevan su instante");
    let a_trozos = guion_de_acoso(m, &|n, t| {
        let ahora = n.ahora();
        for s in 1..=5 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    assert_eq!((hechos(&normal, "evento_pve.abierta").len(), hechos(&normal, "evento_pve.aplicada").len(), hechos(&normal, "batalla.retirada").len()), (1, 1, 1));
    assert!(normal.batallas().next().is_none() && citas_de_batalla(&normal).is_empty(), "aplicada y retirada, sin citas pendientes");
    let bytes = normal.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &arranque_mundo(m, 7).reglas, &m.0.hash().to_string()).unwrap();
    assert_eq!(vuelta.serializar(), bytes);
}

// ───────────────────────────── Pueblos ─────────────────────────────

/// Con tierra de cultivo en la zona inicial (algo de fertilidad a 6 u o menos): sin ella las Granjas no dan nada y la plaza se queda sin gente.
fn fertil(m: &Mundo, p: Punto) -> bool {
    (0..40).map(|i: i32| comun::real::hacia(p, 1_200 * i64::from(i % 5), i * 9)).any(|q| m.fertilidad_en(q.x, q.y).is_some_and(|f| f >= 77))
}

fn sitio_junto_a(n: &Nucleo, m: &Mundo, c: Punto, r: i64) -> Option<Punto> {
    (0..36).map(|g| comun::real::hacia(c, r, (g * 10) as i32)).find(|&p| {
        n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3 && !v.condenada) && fertil(m, p)
    })
}

/// La plaza madre de «ana» (F1, nivel 2) con un pueblo de cobre levantado y activo, media hora después de acabar su obra (a 10 por minuto, más de la mitad
/// de su almacén sin llenar el carro): (escenario, madre, pueblo, sitio del pueblo).
fn con_pueblo(m: &M) -> (Esc, u64, u64, Punto) {
    // El almacén local de antes (500, el del carro): desde el 2026-11-05 mide 1.000 y su mitad protegida es justo lo que llena el carro, así que el pueblo apenas pasa de ella.
    let mut arr = arranque_mundo(m, 7);
    std::sync::Arc::make_mut(&mut arr.reglas.economia.datos).pueblos.capacidad_almacen = 500_000;
    // El saqueo se mide con el almacén por encima de su mitad: el carro sale solo lleno, sin la salida a los 30 minutos (2026-12-05).
    std::sync::Arc::make_mut(&mut arr.reglas.economia.comercio).flota.espera_acarreo = i64::MAX;
    let mut n = Nucleo::nuevo(arr);
    let mapa = nucleo::economia::Mapa::de(&m.0);
    // El nodo más rico que tenga un sitio al lado: los de poca reserva se vacían en la primera hora y el pueblo no llega a la mitad de su almacén.
    let mut ricos: Vec<usize> = (0..mapa.nodos.len()).filter(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre).collect();
    ricos.sort_by_key(|&i| std::cmp::Reverse(mapa.nodos[i].inicial));
    let (cobre, sitio) = ricos
        .into_iter()
        .find_map(|i| sitio_junto_a(&n, &m.0, mapa.nodos[i].pos, 13_000).map(|p| (i as u32, p)))
        .expect("hay un nodo de cobre junto a un sitio rico");
    let madre = fundar(&mut n, 0, "m", "ana", 1, sitio);
    let mut e = Esc { n, a: madre, b: 0, cuenta: 0 };
    e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: madre, pausada: true });
    // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
    e.ok("admin", comun::acceso(madre, true, true, false));
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: madre, nivel: 2 });
    for _ in 0..9 {
        e.ok("admin", Comando::AgrandarZona { asentamiento: madre });
    }
    let pueblo = e.ok("ana", Comando::MarcarPueblo { asentamiento: madre, nodo: cobre }).creadas[0];
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let col = e.n.crear_ejercito(0, "ana", 1, sitio, 500, 100_000).unwrap();
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 100_000 });
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 12_000 });
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo });
    let EstadoPueblo::EnObra { completa_en } = e.n.pueblo(pueblo).unwrap().1.estado else { panic!("debía estar en obra") };
    e.n.avanzar_hasta(completa_en + 30 * MIN);
    (e, madre, pueblo, sitio)
}

#[test]
fn el_saqueo_de_un_pueblo_en_unity_se_lleva_lo_que_hay_sobre_la_mitad_y_la_guarnicion_se_repone_a_las_6_horas() {
    let m = con_mundo!();
    let (mut e, madre, pueblo, sitio) = con_pueblo(m);
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let t = e.n.ahora();
    assert!(e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let bt = e.n.batalla(id).unwrap();
    assert!(matches!(bt.ticket.contexto, combate::ciclo::Contexto::SaqueoPueblo { pueblo: p, .. } if p == pueblo));
    assert_eq!((bt.ticket.defensor.faccion, bt.ticket.defensor.sin_heroe.len(), bt.ticket.defensor.sin_heroe[0].efectivos), (Some(1), 1, 30), "los 30 mineros de serie, con la Facción de la plaza madre");
    assert_eq!(bt.bloqueo.pueblo, Some(pueblo));
    // El ticket dice cómo es el pueblo, para montarlo en el campo (2026-12-14).
    let Some(contrato::v1::contexto_estrategico::Tipo::SaqueoPueblo(c)) = nucleo::proyeccion::batalla::ticket(&e.n, bt).contexto_estrategico.and_then(|c| c.tipo) else { panic!("debía ser un saqueo de pueblo") };
    let p = c.pueblo.expect("el ticket lleva el pueblo");
    assert_eq!((p.tipo(), p.nivel, p.recurso.as_str(), p.cultivo), (contrato::v1::TipoEstructuraOcupable::EstructuraExtractor, 1, "cobre", None));
    assert_eq!(codigo(&e.ord("!ana", Comando::DestruirPueblo { pueblo })), rechazos::BATALLA_BLOQUEADO, "un pueblo en una batalla no recibe órdenes");
    let uuid = e.n.uuid_de_batalla(id);
    assert_eq!(nucleo::proyeccion::propios::pueblo(&e.n, madre, e.n.pueblo(pueblo).unwrap().1).batalla_id, Some(uuid), "el asedio se ve desde fuera: el pueblo lleva la batalla que se juega contra él");
    let otro = e.ejercito("gus", 3, sitio, &[Tropa::EspadachinesBronce]);
    assert_eq!(codigo(&e.atacar("gus", otro.1, ObjetivoAtaque::Pueblo(pueblo), true)), rechazos::BATALLA_BLOQUEADO);
    en_curso(&mut e.n, id, t + MIN, &[saqueador.1]);
    let res = resultado(&e.n, id, Lado::Atacante, 10);
    // Lo guardado al llegar el resultado: el pueblo sigue extrayendo mientras se juega (lo que saca en esos minutos depende del nodo).
    e.n.avanzar_hasta(t + 2 * MIN);
    let guardado = e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre);
    assert!(aplicar(&mut e.n, t + 2 * MIN, "res", id, res).aceptada());
    // Se lleva lo que está por encima de la mitad; la guarnición de serie queda en 20 y vuelve un minero cada 12 minutos.
    assert_eq!(e.carga(saqueador.0, Cobre), guardado - 250_000, "lo saqueado");
    assert_eq!(e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre), 250_000, "el pueblo conserva la mitad protegida");
    let g = &e.n.estado().combate.guarniciones[&pueblo];
    assert_eq!((g.escuadra.cantidad, g.repone_en), (20, Some(t + 2 * MIN + 12 * MIN)));
    assert_eq!(e.n.estado().asentamientos[&madre].faccion, 1);
    e.n.avanzar_hasta(t + 2 * MIN + 10 * 12 * MIN);
    assert_eq!(e.n.estado().combate.guarniciones[&pueblo].escuadra.cantidad, 30);
}

#[test]
fn al_ataque_solo_se_une_quien_esta_fuera_y_el_residente_que_defiende_y_pierde_el_asedio_por_unity_pierde_la_mitad_del_carro() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    // «beto», residente, trae a su plaza 41 000 de madera en el carro (entrar en la residencia no lo vacía).
    e.dar(b, Madera, 100_000);
    let salida = e.ok("beto", Comando::SalirAlMundo { asentamiento: b, heroe: beto, escuadras: vec![], carga: vec![(Madera, 41_000)] }).creadas[0];
    e.ok("beto", Comando::EntrarEnAsentamiento { asentamiento: b, heroe: beto });
    assert!(e.n.ejercito(salida).is_none() && e.n.heroe(beto).unwrap().carro.get(&Madera) == Some(&41_000));
    // «olga», de la Facción atacante (F1), entra en la plaza como neutral (la puerta se cierra solo a los enemigos): está dentro. «pablo», también de F1, se queda en el mapa a la puerta.
    let intruso = e.ejercito("olga", 1, e.pos(b), &[Tropa::MiliciaLanceros]);
    e.ok("olga", Comando::Guarnecer { asentamiento: b, heroe: intruso.1 });
    // Desde fuera, en el mapa, se une al ataque quien no es amigo del dueño: un neutral (F3, sin relación con F2) y un enemigo (F6, en guerra con F2) que no son de la Facción atacante; un amigo del dueño (F2) no.
    e.ok("admin", Comando::FijarRelacion { a: 2, b: 6, relacion: Some(Relacion::Guerra) });
    let neutral = e.ejercito("neus", 3, e.pos(b), &[Tropa::MiliciaLanceros]);
    let enemigo = e.ejercito("enri", 6, e.pos(b), &[Tropa::MiliciaLanceros]);
    let amigo = e.ejercito("fede", 2, e.pos(b), &[Tropa::MiliciaLanceros]);
    let refuerzo = e.ejercito("pablo", 1, e.pos(b), &[Tropa::MiliciaLanceros]);
    // El Rey atacante admite otras Facciones en sus ataques: el neutral y el enemigo del dueño se unen; el amigo del dueño no.
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    e.ok("ana", Comando::AdmitirOtrasFacciones { heroe: rey, faccion: 1, admitir: true });
    assert!(!e.n.en_el_mapa(intruso.0) && e.n.en_el_mapa(refuerzo.0));
    let soldados_intruso = e.n.soldados_de_columna(intruso.0).unwrap();
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora();
    // El residente no entra de oficio: se une él a la defensa.
    assert!(e.n.aplicar_en(t + 500, Peticion::nueva("beto", "ub", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());

    // Al atacante solo se une quien está fuera, en el mapa: «olga», de la propia Facción atacante pero dentro, no ataca desde dentro; «pablo» sí.
    let ticket_antes = e.n.batalla(id).unwrap().ticket.clone();
    for (k, lado) in [None, Some(Lado::Atacante)].into_iter().enumerate() {
        let r = e.n.aplicar_en(t + 1_000 * (k as i64 + 1), Peticion::nueva("olga", &format!("o{k}"), Comando::UnirseABatalla { heroe: intruso.1, batalla: id, lado, escuadras: vec![] }));
        assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA);
        assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("hay que estar fuera")), "{r:?}");
    }
    assert!(e.n.batalla(id).unwrap().ticket == ticket_antes && !e.n.ejercito(intruso.0).unwrap().en_batalla, "su columna sigue libre y el ticket no cambió");
    let r = e.n.aplicar_en(t + 3_000, Peticion::nueva("pablo", "p1", Comando::UnirseABatalla { heroe: refuerzo.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    assert!(e.n.batalla(id).unwrap().ticket.atacante.participantes.iter().any(|p| p.heroe == refuerzo.1), "«pablo» entra en el bando atacante");
    // El neutral y el enemigo del dueño se unen al ataque desde fuera, aunque no sean de la Facción atacante; el amigo del dueño, fuera, no: a la puerta solo se ataca.
    for (k, (cuenta, col)) in [("neus", neutral), ("enri", enemigo)].into_iter().enumerate() {
        let r = e.n.aplicar_en(t + 3_500 + 100 * k as i64, Peticion::nueva(cuenta, &format!("n{k}"), Comando::UnirseABatalla { heroe: col.1, batalla: id, lado: None, escuadras: vec![] }));
        assert!(r.aceptada(), "{cuenta} es neutral o enemigo del dueño y está fuera: {r:?}");
        assert_eq!(e.n.batalla(id).unwrap().lado_de(col.1), Some(Lado::Atacante));
    }
    let r = e.n.aplicar_en(t + 3_700, Peticion::nueva("fede", "a1", Comando::UnirseABatalla { heroe: amigo.1, batalla: id, lado: Some(Lado::Atacante), escuadras: vec![] }));
    assert_eq!(codigo(&r), rechazos::BATALLA_INVALIDA);
    assert!(matches!(&r.resultado, Resultado::Rechazada { mensaje, .. } if mensaje.contains("hay que estar dentro")), "el amigo del dueño solo defiende, y desde dentro: {r:?}");
    assert_eq!(e.n.batalla(id).unwrap().lado_de(amigo.1), None);
    // Y el estado de asedio se ve desde fuera.
    assert_eq!(e.n.batalla_sobre(Ubicacion::Asentamiento(b as u32)).map(|x| x.id), Some(id));

    // Gana el atacante: la plaza cae, «beto» (defensor en persona) pierde la mitad del carro, que se reparte entre las columnas atacantes; «olga» sale con lo suyo sin perder nada.
    en_curso(&mut e.n, id, t + 50_000, &[ana.1, beto]);
    let res = resultado(&e.n, id, Lado::Atacante, 4);
    let r = aplicar(&mut e.n, t + 5 * MIN, "res", id, res);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().asentamientos[&b].faccion, 1);
    let Ubicacion::Columna(sale) = e.n.heroe(beto).unwrap().heroe.presencia.ubicacion else { panic!("«beto» sale a la calle") };
    assert_eq!(e.carga(sale, Madera), 41_000 - 20_000, "la mitad, hacia abajo");
    let conquista = &hechos(&e.n, "asentamiento.conquistada")[0];
    assert_eq!(dato(conquista, "carroPerdido"), 20_000);
    assert!([ana.0, refuerzo.0, neutral.0, enemigo.0].iter().map(|&c| e.carga(c, Madera)).sum::<i64>() >= 20_000, "lo robado, repartido entre las columnas del vencedor (también las de los neutrales y enemigos que se unieron al ataque)");
    assert_eq!((e.n.heroe(intruso.1).unwrap().heroe.presencia.ubicacion, e.n.en_el_mapa(intruso.0), e.n.soldados_de_columna(intruso.0).unwrap(), e.n.heroe_herido(intruso.1)), (Ubicacion::Columna(intruso.0), true, soldados_intruso, false));
}

#[test]
fn en_el_saqueo_de_un_pueblo_por_unity_de_oficio_solo_defienden_los_mineros_y_se_unen_los_residentes_y_los_amigos_de_dentro_y_el_residente_que_pierde_deja_la_mitad_del_carro() {
    let m = con_mundo!();
    let (mut e, madre, pueblo, sitio) = con_pueblo(m);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(Relacion::Alianza) });
    // Dentro del pueblo: un residente de la madre con 31 000 de madera en el carro y un aliado visitante con 31 000 de piedra, los dos con tropa floja.
    let res = e.ejercito("res", 1, sitio, &[Tropa::Lenadores]);
    e.ok("admin", Comando::FijarResidencia { heroe: res.1, residencia: Some(Residencia::Asentamiento(madre as u32)) });
    e.ok("admin", Comando::DarSuministro { ejercito: res.0, recurso: Madera, cantidad: 31_000 });
    let alia = e.ejercito("alia", 3, sitio, &[Tropa::Lenadores]);
    e.ok("admin", Comando::DarSuministro { ejercito: alia.0, recurso: Piedra, cantidad: 31_000 });
    for (cuenta, h) in [("res", res.1), ("alia", alia.1)] {
        e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
    }
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let t = e.n.ahora();
    assert!(e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    // De oficio solo defienden los mineros: ni el residente que está dentro ni el aliado están en el ticket; los dos se unen, con las escuadras de su columna.
    let defensor = &e.n.batalla(id).unwrap().ticket.defensor;
    assert_eq!((defensor.participantes.len(), defensor.sin_heroe.len()), (0, 1));
    assert_eq!(codigo(&e.ord("alia", Comando::VaciarCarro { heroe: alia.1 })), rechazos::BATALLA_BLOQUEADO, "quien está dentro de un pueblo atacado y no se ha unido solo puede salir: cualquier otra orden se rechaza");
    for (k, (cuenta, h)) in [("res", res.1), ("alia", alia.1)].into_iter().enumerate() {
        let r = e.n.aplicar_en(t + 1_000 * (k as i64 + 1), Peticion::nueva(cuenta, &format!("u{k}"), Comando::UnirseABatalla { heroe: h, batalla: id, lado: None, escuadras: vec![] }));
        assert!(r.aceptada(), "{r:?}");
        assert_eq!(e.n.batalla(id).unwrap().lado_de(h), Some(Lado::Defensor));
        assert_eq!(e.n.batalla(id).unwrap().participante(h).unwrap().escuadras.len(), 1, "con la escuadra de su columna");
    }
    // Gana el atacante: el pueblo es saqueado (no cae), los dos siguen dentro, y los dos defensores, residente y visitante amigo, pierden la mitad del carro.
    en_curso(&mut e.n, id, t + MIN, &[saqueador.1, res.1]);
    let res_final = resultado(&e.n, id, Lado::Atacante, 10);
    assert!(aplicar(&mut e.n, t + 2 * MIN, "res", id, res_final).aceptada());
    assert_eq!((e.n.heroe(res.1).unwrap().heroe.presencia.ubicacion, e.n.heroe(alia.1).unwrap().heroe.presencia.ubicacion), (Ubicacion::Pueblo(pueblo), Ubicacion::Pueblo(pueblo)));
    assert_eq!(e.carga(res.0, Madera), 31_000 - 15_000, "el residente pierde la mitad, hacia abajo");
    assert_eq!(e.carga(alia.0, Piedra), 31_000 - 15_000, "el visitante amigo que defendió también: misma regla para todos");
    assert!(e.carga(saqueador.0, Madera) + e.carga(saqueador.0, Piedra) >= 15_000, "lo robado, de los dos, es del vencedor (lo que le quepa en el carro)");
    assert_eq!(e.n.estado().asentamientos[&madre].faccion, 1);
}

/// Revisión del 2026-11-29 (hallazgo 16): si la plaza madre cae ante la Facción del saqueador mientras dura el saqueo de su pueblo, al ganarlo no saquea lo que
/// ya es suyo (antes se llevaba el almacén de su propio pueblo y castigaba a sus defensores).
#[test]
fn ganar_el_saqueo_de_un_pueblo_cuya_madre_ya_es_tuya_no_saquea_nada() {
    let m = con_mundo!();
    let (mut e, madre, pueblo, sitio) = con_pueblo(m);
    e.sin_proteccion();
    let guardia = e.heroe_en(&m.0, "guardia", 1, madre);
    e.defensor(guardia, &[Tropa::MiliciaLanceros]);
    // Una convocatoria en la madre: al caer, se disuelve (hallazgo 33).
    let convocatoria = e.ok("guardia", Comando::ConvocarEjercito { heroe: guardia, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Aceptar }).creadas[0];
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let t = e.n.ahora();
    assert!(e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    let saqueo = e.n.batallas().next().unwrap().id;
    let sitiador = e.ejercito("gus", 2, e.pos(madre), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let r = e.atacar("gus", sitiador.1, ObjetivoAtaque::Asentamiento(madre), false);
    assert!(r.aceptada(), "{r:?}");
    let asedio = e.n.batallas().map(|b| b.id).find(|&b| b != saqueo).expect("el asedio");
    en_curso(&mut e.n, asedio, t + MIN, &[]);
    let r = resultado(&e.n, asedio, Lado::Atacante, 4);
    assert!(aplicar(&mut e.n, t + 2 * MIN, "res", asedio, r).aceptada());
    assert_eq!(e.n.estado().asentamientos[&madre].faccion, 2, "la madre ya es de la Facción del saqueador");
    assert!(!e.n.estado().militar.convocatorias.contains_key(&convocatoria), "la convocatoria de la plaza conquistada se disuelve");
    let almacen = e.n.pueblo(pueblo).unwrap().1.almacen.clone();
    let carro = e.carga(saqueador.0, Cobre);
    en_curso(&mut e.n, saqueo, t + 3 * MIN, &[saqueador.1]);
    let r = resultado(&e.n, saqueo, Lado::Atacante, 4);
    assert!(aplicar(&mut e.n, t + 4 * MIN, "res2", saqueo, r).aceptada());
    // El pueblo sigue extrayendo mientras dura: lo que tiene no baja (con el mundo de antes del 2026-11-29 su nodo no daba más y se comparaba igual).
    let despues = &e.n.pueblo(pueblo).unwrap().1.almacen;
    assert!(asentamiento::recurso::TODOS.iter().all(|&r| despues.cantidad(r) >= almacen.cantidad(r)), "no saquea su propio pueblo: {almacen:?} → {despues:?}");
    assert_eq!(e.carga(saqueador.0, Cobre), carro);
}

// ───────────────────────────── La batalla bajo la niebla (4H T3d) ─────────────────────────────

/// Un espectador que no es de ninguno de los dos bandos recibe la batalla por su `VISTA` si ve su punto (resumida: sin ticket ni token); quien no la ve, no. Quien combate la ve entera también en
/// su vista, y las columnas que la batalla aparta no viajan como avistadas (la batalla las sustituye).
#[test]
fn la_batalla_se_ve_bajo_la_niebla_resumida_para_un_espectador_de_otra_faccion_y_entera_para_quien_combate() {
    use contrato::v1::{entidad::Cuerpo, TipoEntidad};
    use nucleo::proyeccion::vista::{Mirada, Perspectiva};
    let (mut x, id) = batalla_abierta();
    let punto = x.n.batalla(id).unwrap().punto;
    let cerca = columna(&mut x.n, "nora", 3, Punto::new(punto.x + 10_000, punto.y));
    columna(&mut x.n, "lejos", 4, Punto::new(punto.x + 100_000, punto.y));
    let rect = vision::Rect { min: Punto::new(-1_000_000, -1_000_000), max: Punto::new(10_000_000, 10_000_000) };
    let ver = |n: &Nucleo, f: u32, viewer: u64| {
        let mirada = Mirada::de(n, Perspectiva::Faccion(f));
        let contenido = mirada.contenido(Some(viewer), rect, &Default::default());
        let batalla = contenido.iter().find(|v| v.clave == (TipoEntidad::Batalla as i32, id)).and_then(|v| v.cuerpo());
        let columnas: Vec<String> = contenido.iter().filter(|v| v.clave.0 == TipoEntidad::Ejercito as i32).map(|v| nucleo::proyeccion::ids::ejercito(v.clave.1)).collect();
        (batalla, columnas)
    };
    let (b, columnas) = ver(&x.n, 3, cerca.1);
    let Some(Cuerpo::Batalla(b)) = b else { panic!("la espectadora de F3 ve la batalla") };
    assert!(b.ticket.is_none() && b.asignacion_propia.is_none() && b.lado_propio.is_none(), "resumida: {b:?}");
    let apartadas = [nucleo::proyeccion::ids::ejercito(x.ana.0), nucleo::proyeccion::ids::ejercito(x.beto.0)];
    assert!(columnas.iter().all(|c| !apartadas.contains(c)), "las columnas en la batalla no viajan como avistadas: {columnas:?}");
    assert!(ver(&x.n, 4, 0).0.is_none(), "a 100 u no se ve");
    let (b, _) = ver(&x.n, 1, x.ana.1);
    let Some(Cuerpo::Batalla(b)) = b else { panic!("quien combate la ve en su vista") };
    assert!(b.ticket.is_some() && b.lado_propio.is_some(), "entera para quien combate");
}

// ───────────────────────────── El histórico (paridad P4) ─────────────────────────────

#[test]
fn con_persistencia_la_batalla_retirada_se_anexa_al_historico_de_la_partida() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = comun::arranque(comun::reticula(40, 5));
    a.reglas.batallas_en_unity = true;
    let n = Nucleo::abrir_partida(a, dir.path(), Default::default(), vec![], Some("partida-de-prueba"), "").unwrap();
    let mut x = choque_en(n);
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", x.ana.1, ObjetivoAtaque::Ejercito(x.beto.0), false).aceptada());
    let id = *x.n.batallas().map(|b| &b.id).next().unwrap();
    let uuid = x.n.uuid_de_batalla(id);
    // Nadie la asigna: falla a los 15 minutos y se retira una hora después.
    x.n.avanzar_hasta(15 * MIN + HORA - 1);
    assert!(!dir.path().join(nucleo::HISTORICO_DE_BATALLAS).exists(), "aún se conserva en el estado");
    x.n.avanzar_hasta(15 * MIN + HORA);
    assert!(x.n.batalla(id).is_none());
    assert!(x.n.tomar_batallas_retiradas().is_empty(), "con persistencia va al histórico, no se acumula");
    let texto = std::fs::read_to_string(dir.path().join(nucleo::HISTORICO_DE_BATALLAS)).unwrap();
    let lineas: Vec<serde_json::Value> = texto.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lineas.len(), 1);
    let l = &lineas[0];
    assert_eq!((l["gameId"].as_str(), l["batalla"]["battleId"].as_str(), l["batalla"]["id"].as_u64()), (Some("partida-de-prueba"), Some(uuid.as_str()), Some(id)));
    assert_eq!((l["batalla"]["estado"].as_str(), l["batalla"]["cerradaEn"].as_i64(), l["batalla"]["iniciadaPor"].as_u64()), (Some("Fallida"), Some(15 * MIN), Some(x.ana.1)));
    assert_eq!(l["batalla"]["atacante"]["participantes"][0]["heroe"].as_u64(), Some(x.ana.1));
    assert!(l["archivadaMs"].as_i64().unwrap() > 0 && l["batalla"]["resultado"].is_null());
    // El `gameId` fijado cambia el `battleId`: es el de la partida, no el del mundo y la semilla.
    assert_ne!(nucleo::Nucleo::nuevo(comun::arranque(comun::reticula(40, 5))).uuid_de_batalla(id), uuid);
}

// ───────────────────────────── Bajarse y el cierre (2026-11-16) ─────────────────────────────

fn bajarse(n: &mut Nucleo, t: Instante, actor: &str, id: &str, heroe: u64, batalla: u64) -> Respuesta {
    n.aplicar_en(t, Peticion::nueva(actor, id, Comando::BajarseDeBatalla { heroe, batalla }))
}

#[test]
fn bajarse_antes_de_empezar_lo_comprueba_todo_la_columna_atacada_pelea_y_con_la_partida_en_curso_no_se_puede() {
    let (mut x, id) = batalla_abierta();
    let (ana, beto) = (x.ana, x.beto);
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
    x.n.avanzar_hasta(12 * MIN);
    let antes = rastro(&x.n);
    assert_eq!(codigo(&bajarse(&mut x.n, 12 * MIN, "ana", "b0", beto.1, id)), rechazos::NO_AUTORIZADO, "solo con un héroe suyo");
    assert_eq!(codigo(&bajarse(&mut x.n, 12 * MIN, "ana", "b1", ana.1, id + 100)), rechazos::BATALLA_NO_EXISTE);
    let gus = columna(&mut x.n, "gus", 3, c(20, 2));
    let antes_gus = rastro(&x.n);
    assert_eq!(codigo(&bajarse(&mut x.n, 12 * MIN, "gus", "b2", gus.1, id)), rechazos::BATALLA_NO_COMBATE, "no combate en ella");
    assert_eq!(rastro(&x.n), antes_gus);
    assert_ne!(antes, antes_gus);
    // Beto es la columna atacada en campo abierto: está obligada a pelear y no se baja (decisión del autor del 2026-11-29; lo que pasa al bajarse lo prueba
    // `si_se_baja_quien_la_inicio_la_hereda_otro_atacante…`, contra bandidos).
    let antes = rastro(&x.n);
    assert_eq!(codigo(&bajarse(&mut x.n, 12 * MIN, "beto", "b3", beto.1, id)), rechazos::BATALLA_OBLIGADA_A_PELEAR);
    assert_eq!(rastro(&x.n), antes);
    // Con la partida en curso ya no se baja nadie: se sale desde la batalla (la asignación `a1` ya está registrada).
    assert!(msg(&mut x.n, 13 * MIN, "in", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }).aceptada());
    assert_eq!(codigo(&bajarse(&mut x.n, 14 * MIN, "ana", "b5", ana.1, id)), rechazos::BATALLA_YA_EMPEZADA);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::EnCurso);
}

#[test]
fn si_se_baja_quien_la_inicio_la_hereda_otro_atacante_y_si_se_baja_el_ultimo_humano_se_cancela() {
    let mut x = contra_bandidos();
    let (ana, id) = (x.ana, x.id);
    let gus = columna(&mut x.n, "gus", 3, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
    dar(&mut x.n, "dg", gus.1, Tropa::EspadachinesBronce);
    humano(&mut x.n, gus.1);
    let r = x.n.aplicar_en(11 * MIN, Peticion::nueva("gus", "u1", Comando::UnirseABatalla { heroe: gus.1, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    // Ana, que la inició, se baja: sigue para gus, que pasa a ser quien la inició; la columna de ana vuelve al mundo.
    let r = bajarse(&mut x.n, 12 * MIN, "ana", "b1", ana.1, id);
    assert!(r.aceptada(), "{r:?}");
    let b = x.n.batalla(id).unwrap();
    assert_eq!((b.estado, b.iniciada_por), (EstadoBatalla::Convocando, gus.1));
    assert!(b.heroes_que_combaten().eq([gus.1]));
    assert!(!x.n.ejercito(ana.0).unwrap().en_batalla && x.n.ejercito(gus.0).unwrap().en_batalla);
    assert!(x.n.campamento_de_bandidos(x.campamento).is_some());
    // Una incorporación nueva no repite la secuencia de la que se fue.
    let hugo = columna(&mut x.n, "hugo", 4, Punto::new(c(10, 2).x + 500, c(10, 2).y + 500));
    dar(&mut x.n, "dh", hugo.1, Tropa::MiliciaLanceros);
    let r = x.n.aplicar_en(12 * MIN, Peticion::nueva("hugo", "u2", Comando::UnirseABatalla { heroe: hugo.1, batalla: id, lado: None, escuadras: vec![] }));
    assert_eq!(r.creadas, vec![2], "{r:?}");
    // Gus, el último humano, se baja: se cancela y todo vuelve.
    let r = bajarse(&mut x.n, 13 * MIN, "gus", "b2", gus.1, id);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Cancelada);
    assert_eq!(hechos(&x.n, "evento_pve.cancelada").len(), 1);
    for col in [ana.0, gus.0, hugo.0] {
        assert!(!x.n.ejercito(col).unwrap().en_batalla);
    }
    // Y ana, que se bajó, sigue viendo la batalla cerrada en su ámbito mientras se conserva.
    let visor = nucleo::proyeccion::audiencia::heroe_de_sesion(x.n.estado(), "ana");
    let vista = nucleo::proyeccion::propios::batalla(&x.n, x.n.batalla(id).unwrap(), nucleo::proyeccion::propios::Espectador::Heroe(visor));
    assert_eq!(vista.estado, contrato::v1::EstadoBatalla::BatallaCancelada as i32);
    assert!(vista.salida_propia.is_some());
}

fn cierres(n: &Nucleo) -> Vec<nucleo::EventoNucleo> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == "heroe.cierre_batalla").cloned().collect()
}

fn lista<'a>(e: &'a nucleo::EventoNucleo, clave: &str) -> &'a [nucleo::Dato] {
    match e.valores.iter().find(|(k, _)| *k == clave) {
        Some((_, nucleo::Dato::Lista(l))) => l,
        otro => panic!("«{clave}»: {otro:?}"),
    }
}

/// `[recurso, cantidad]` de una lista de recursos del hecho de cierre.
fn recursos(e: &nucleo::EventoNucleo, clave: &str) -> Vec<(String, i64)> {
    use nucleo::Dato::{Lista, Numero, Texto};
    lista(e, clave)
        .iter()
        .map(|d| match d {
            Lista(v) => match v.as_slice() {
                [Texto(r), Numero(n)] => (r.clone(), *n),
                otro => panic!("{otro:?}"),
            },
            otro => panic!("{otro:?}"),
        })
        .collect()
}

#[test]
fn el_cierre_de_la_batalla_cuenta_a_cada_heroe_lo_que_gano_y_perdio_en_un_hecho_suyo() {
    let (x, id) = jugada(5, &|_, _| {});
    let (ana, beto) = (x.ana, x.beto);
    let monedas = combate::Reglas::cargar().monedas;
    let cierres = cierres(&x.n);
    assert_eq!(cierres.len(), 2, "uno por héroe del resultado");
    let de = |h: u64| cierres.iter().find(|e| e.heroes == [h]).unwrap_or_else(|| panic!("el cierre de {h}"));
    let d = |e: &nucleo::EventoNucleo, k: &str| e.datos.iter().find(|(c, _)| *c == k).map(|(_, v)| *v);
    let (a, b) = (de(ana.1), de(beto.1));
    assert!(a.facciones.is_empty() && a.asentamientos.is_empty() && !a.publico, "privado del héroe");
    for (e, gana, herido, mon, xp, col) in [(a, 1, 0, monedas.ganador, 4_000, ana.0), (b, 0, 1, monedas.perdedor, 2_000, beto.0)] {
        assert_eq!(
            [d(e, "batalla"), d(e, "ganaSuBando"), d(e, "herido"), d(e, "monedas"), d(e, "experiencia"), d(e, "columna")],
            [Some(id as i64), Some(gana), Some(herido), Some(mon), Some(xp), Some(col as i64)]
        );
    }
    // El carro: beto entrega la mitad; ana cobra eso y la chatarra.
    let botin = recursos(a, "botin");
    assert!(botin.contains(&("trigo".into(), 50_000)) && botin.contains(&("madera".into(), 20_000)) && botin.len() > 2, "{botin:?}");
    assert!(recursos(a, "perdidoDelCarro").is_empty());
    assert_eq!(recursos(b, "perdidoDelCarro"), vec![("madera".to_owned(), 20_000), ("trigo".to_owned(), 50_000)]);
    assert!(recursos(b, "botin").is_empty());
    // Cada escuadra: id, supervivientes, muertos y experiencia ganada.
    use nucleo::Dato::{Lista, Numero, Texto};
    let escuadras = |e: &nucleo::EventoNucleo| lista(e, "escuadras").iter().map(|d| match d { Lista(v) => match v.as_slice() { [Texto(id), Numero(s), Numero(m), Numero(xp)] => (id.clone(), *s, *m, *xp), o => panic!("{o:?}") }, o => panic!("{o:?}") }).collect::<Vec<_>>();
    let id_esc = nucleo::proyeccion::ids::escuadra;
    assert_eq!(escuadras(a), vec![(id_esc(x.fuerte[0]), completa(Tropa::EspadachinesBronce) - 5, 5, 4_000), (id_esc(x.fuerte[1]), completa(Tropa::ArquerosCompuesto) - 5, 5, 4_000)]);
    assert_eq!(escuadras(b), vec![(id_esc(x.debil), completa(Tropa::MiliciaLanceros) - 5, 5, 2_000)]);
    // Los objetos son los de su `heroe.botin`.
    let objetos = lista(a, "objetos").len() + lista(b, "objetos").len();
    let tirados: usize = comun::botines(&x.n).iter().map(|b| b.mochila.len() + b.almacen.len()).sum();
    assert_eq!(objetos, tirados);
}

#[test]
fn en_su_base_el_heroe_elige_que_escuadras_de_su_campamento_lleva_y_fuera_de_ella_entran_todas_las_que_lleva() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    // Otra milicia: el Liderazgo de un héroe nuevo da para una escuadra así.
    let segunda = e.ok("admin", Comando::DarEscuadra { heroe: beto, tropa: Tropa::MiliciaLanceros, cantidad: completa(Tropa::MiliciaLanceros) }).creadas[0];
    let milicia = e.n.heroe(beto).unwrap().heroe.loadouts[0].escuadras[0];
    let de_ana = e.n.ejercito(ana.0).unwrap().columna.escuadras[0];
    let pablo = e.ejercito("pablo", 1, e.pos(b), &[Tropa::MiliciaLanceros]);
    let de_pablo = e.n.ejercito(pablo.0).unwrap().columna.escuadras[0];
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora();
    let une = |e: &mut Esc, k: &str, cuenta: &str, heroe: u64, escuadras: Vec<u64>| e.n.aplicar_en(t, Peticion::nueva(cuenta, k, Comando::UnirseABatalla { heroe, batalla: id, lado: None, escuadras }));
    let antes = rastro(&e.n);
    assert_eq!(codigo(&une(&mut e, "u1", "beto", beto, vec![de_ana])), rechazos::ESCUADRA_AJENA);
    assert_eq!(codigo(&une(&mut e, "u2", "beto", beto, vec![segunda, segunda])), rechazos::ESCUADRA_REPETIDA);
    assert_eq!(codigo(&une(&mut e, "u3", "pablo", pablo.1, vec![de_ana])), rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS, "fuera de su base, las elegidas son todas las que lleva");
    assert_eq!(codigo(&une(&mut e, "u3b", "pablo", pablo.1, vec![de_pablo, de_pablo])), rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS);
    assert_eq!(rastro(&e.n), antes);
    // Beto lleva solo la segunda milicia, aunque su loadout activo diga la primera; el loadout no cambia.
    let r = une(&mut e, "u4", "beto", beto, vec![segunda]);
    assert!(r.aceptada(), "{r:?}");
    let batalla = e.n.batalla(id).unwrap();
    assert_eq!(batalla.participante(beto).unwrap().escuadras.iter().map(|x| x.id).collect::<Vec<_>>(), vec![segunda]);
    assert_eq!(e.n.heroe(beto).unwrap().heroe.loadouts[0].escuadras, vec![milicia]);
    let h = &e.n.heroe(beto).unwrap().heroe;
    assert_eq!((h.escuadra(segunda).unwrap().reserva_batalla, h.escuadra(milicia).unwrap().reserva_batalla), (Some(id), None));
    // Pablo, desde fuera, entra con la lista de todo lo que lleva (o sin lista, que es lo mismo).
    let r = une(&mut e, "u5", "pablo", pablo.1, vec![de_pablo]);
    assert!(r.aceptada(), "{r:?}");
}

#[test]
fn quien_ya_defiende_cambia_sus_escuadras_elegidas_antes_de_empezar_y_con_la_partida_en_curso_no() {
    let m = con_mundo!();
    let Asedio { mut e, beto, ana } = asedio(m, 7);
    let b = e.b;
    let segunda = e.ok("admin", Comando::DarEscuadra { heroe: beto, tropa: Tropa::MiliciaLanceros, cantidad: completa(Tropa::MiliciaLanceros) }).creadas[0];
    let primera = e.n.heroe(beto).unwrap().heroe.loadouts[0].escuadras[0];
    let de_ana = e.n.ejercito(ana.0).unwrap().columna.escuadras[0];
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = e.n.batallas().next().unwrap().id;
    let t = e.n.ahora();
    let elige = |e: &mut Esc, k: &str, cuenta: &str, heroe: u64, escuadras: Vec<u64>, en: Instante| e.n.aplicar_en(en, Peticion::nueva(cuenta, k, Comando::ElegirEscuadrasDeBatalla { heroe, batalla: id, escuadras }));
    assert_eq!(codigo(&elige(&mut e, "e0", "beto", beto, vec![segunda], t)), rechazos::BATALLA_NO_COMBATE, "aún no combate");
    // Beto entra con su loadout (la primera milicia) y, en la preparación, cambia a la segunda.
    assert!(e.n.aplicar_en(t, Peticion::nueva("beto", "u1", Comando::UnirseABatalla { heroe: beto, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    let antes = rastro(&e.n);
    assert_eq!(codigo(&elige(&mut e, "e1", "beto", beto, vec![], t)), rechazos::BATALLA_INVALIDA, "al menos una");
    assert_eq!(codigo(&elige(&mut e, "e2", "beto", beto, vec![de_ana], t)), rechazos::ESCUADRA_AJENA);
    assert_eq!(codigo(&elige(&mut e, "e3", "ana", beto, vec![segunda], t)), rechazos::NO_AUTORIZADO);
    assert_eq!(rastro(&e.n), antes);
    assert_eq!(elige(&mut e, "e4", "beto", beto, vec![primera], t).resultado, Resultado::SinCambios, "la misma lista");
    let revision = e.n.batalla(id).unwrap().ticket.revision;
    let r = elige(&mut e, "e5", "beto", beto, vec![segunda], t);
    assert!(r.aceptada(), "{r:?}");
    let batalla = e.n.batalla(id).unwrap();
    assert_eq!(batalla.participante(beto).unwrap().escuadras.iter().map(|x| x.id).collect::<Vec<_>>(), vec![segunda]);
    assert_eq!(batalla.ticket.revision, revision, "en la convocatoria el ticket aún no se publicó");
    let h = &e.n.heroe(beto).unwrap().heroe;
    assert_eq!((h.escuadra(segunda).unwrap().reserva_batalla, h.escuadra(primera).unwrap().reserva_batalla), (Some(id), None), "candado nuevo, el viejo suelto");
    assert_eq!(h.loadouts[0].escuadras, vec![primera], "el loadout no cambia");
    // Con la batalla ya asignada, cambiar vuelve a convocarla con una revisión más.
    let fin = e.n.batalla(id).unwrap().convocatoria_hasta.unwrap_or(t) + 1;
    e.n.avanzar_hasta(fin);
    let humanos: Vec<u64> = e.n.batalla(id).unwrap().heroes_que_combaten().collect();
    let revision = e.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut e.n, fin, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a0", revision, &humanos) }).aceptada());
    assert!(elige(&mut e, "e5b", "beto", beto, vec![primera], fin).aceptada());
    let batalla = e.n.batalla(id).unwrap();
    assert_eq!((batalla.estado, batalla.ticket.revision, batalla.asignacion.is_none()), (EstadoBatalla::Convocando, revision + 1, true));
    // Con la partida en curso ya no se cambia.
    en_curso(&mut e.n, id, fin, &humanos);
    assert_eq!(codigo(&elige(&mut e, "e6", "beto", beto, vec![primera], fin)), rechazos::BATALLA_YA_EMPEZADA);
}

#[test]
fn fuera_de_su_base_las_elegidas_son_todas_las_que_lleva_aunque_ya_combata() {
    let (mut x, id) = batalla_abierta();
    let ana = x.ana;
    let revision = x.n.batalla(id).unwrap().ticket.revision;
    assert!(msg(&mut x.n, 11 * MIN, "as", Comando::RegistrarAsignacion { batalla: id, asignacion: asignacion("a1", revision, &[ana.1]) }).aceptada());
    // Fuera de su base, las elegidas son todo lo que lleva: otra lista se rechaza y la misma no cambia nada.
    let elige = |x: &mut Choque, k: &str, escuadras: Vec<u64>| x.n.aplicar_en(12 * MIN, Peticion::nueva("ana", k, Comando::ElegirEscuadrasDeBatalla { heroe: ana.1, batalla: id, escuadras }));
    let fuerte = x.fuerte.clone();
    assert_eq!(codigo(&elige(&mut x, "e1", vec![fuerte[0]])), rechazos::BATALLA_SIN_ELEGIR_ESCUADRAS);
    assert_eq!(elige(&mut x, "e2", fuerte).resultado, Resultado::SinCambios);
    assert_eq!(x.n.batalla(id).unwrap().estado, EstadoBatalla::Asignada);
}

/// Revisión del 2026-11-29 (hallazgo 87): con Unity, el ejército derrotado en campo abierto pierde también la mitad de los carros de cada caravana adjunta, como con números (Combate §5.4).
#[test]
fn con_unity_el_ejercito_derrotado_en_campo_abierto_pierde_la_mitad_de_los_carros_de_sus_caravanas_adjuntas() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let ca = e.caravana("ana", e.a, 2);
    let (inicio, _) = tramo_sin_bandidos(&e);
    let ana = e.ejercito("ana", 1, inicio, &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::AdjuntarCaravana { caravana: ca, ejercito: ana.0 });
    let beto = e.ejercito("beto", 2, Punto::new(inicio.x + 1_000, inicio.y), &[Tropa::EspadachinesBronce]);
    assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Ejercito(ana.0), true).aceptada());
    let id = e.n.batallas().next().expect("una batalla de Unity").id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[ana.1, beto.1]);
    let res = resultado(&e.n, id, Lado::Atacante, 0);
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    assert_eq!(e.n.caravana(ca).map(|k| k.carros.len()), Some(1), "la adjunta pierde la mitad de sus dos carros");
    assert_eq!(hechos(&e.n, "ejercito.caravanas_perdidas").len(), 1);
}

/// Revisión del 2026-11-29 (hallazgo 97): con Unity, el saqueo que ganan los bandidos se lleva también la Caravana de Fundación adjunta, que se juega su carro en la batalla (autor, 2026-12-13).
#[test]
fn con_unity_el_acoso_que_ganan_los_bandidos_se_lleva_tambien_la_caravana_de_fundacion_adjunta() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let ca = e.caravana("ana", e.a, 1);
    let (col, camp, _) = columna_hacia_bandidos(&mut e, &[ca], &[Tropa::EspadachinesBronce], 3);
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col.0 });
    // Con la de Fundación la columna va a su paso: el cruce, con el plan nuevo.
    let plan = e.n.ejercito(col.0).unwrap().plan.clone();
    let donde = e.n.campamento_de_bandidos(camp).unwrap().posicion;
    let llegada = llegada_al_radio(&plan, donde, e.n.ahora());
    e.n.avanzar_hasta(llegada + 31_000);
    let id = e.n.batallas().next().expect("una batalla de Unity").id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[col.1]);
    let res = resultado(&e.n, id, Lado::Atacante, 5);
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    assert!(e.n.estado().fundacion.de_columna(col.0).is_none(), "los bandidos se la llevan");
    assert_eq!(hechos(&e.n, "fundacion.caravana_perdida").len(), 1);
}

/// Revisión del 2026-11-29 (hallazgo 90): una formación a la que atacan y cuyo plazo vence en la batalla no se deshace en ella (quien naciera fuera quedaría en el mapa, atacable,
/// mientras combate): se deshace al salir.
#[test]
fn una_formacion_cuyo_plazo_vence_en_una_batalla_no_se_deshace_hasta_que_sale_de_ella() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let (a, b) = (e.a, e.b);
    let (dani, eli, zed) = (e.heroe_en(&m.0, "dani", 1, a), e.heroe_en(&m.0, "eli", 1, a), e.heroe_en(&m.0, "zed", 2, b));
    let salir = |e: &mut Esc, cuenta: &str, plaza: u64, heroe: u64| {
        let escuadras = e.defensor(heroe, &[Tropa::MiliciaLanceros]);
        e.ok(cuenta, Comando::SalirAlMundo { asentamiento: plaza, heroe, escuadras, carga: vec![] }).creadas[0]
    };
    let cz = salir(&mut e, "zed", b, zed);
    let cd = salir(&mut e, "dani", a, dani);
    salir(&mut e, "eli", a, eli);
    // Zed se acerca a la puerta de A, donde salieron dani y eli.
    let junto = e.n.ejercito(cd).unwrap().posicion;
    e.ok("zed", Comando::MarcharA { ejercito: cz, destino: Punto::new(junto.x + 1_000, junto.y) });
    let fin = e.n.ejercito(cz).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(fin);
    // Dani organiza, eli se une (dos: una formación) y zed les ataca.
    e.ok("dani", Comando::OrganizarEjercito { heroe: dani, politica: militar::columna::Politica::Aceptar });
    e.ok("eli", Comando::UnirseEnCampo { heroe: eli, ejercito: cd });
    let vence = e.n.ejercito(cd).unwrap().columna.formacion_expira_en.expect("una formación");
    assert!(e.atacar("zed", zed, ObjetivoAtaque::Ejercito(cd), true).aceptada());
    let id = e.n.batallas().next().expect("una batalla de Unity").id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[dani, eli, zed]);
    e.n.avanzar_hasta(vence + MIN);
    assert_eq!((e.n.ejercito(cd).unwrap().columna.participantes.len(), e.n.heroe(eli).unwrap().columna), (2, Some(cd)), "en la batalla no se deshace");
    let res = resultado(&e.n, id, Lado::Defensor, 0);
    assert!(aplicar(&mut e.n, vence + 2 * MIN, "res", id, res).aceptada());
    assert_ne!(e.n.heroe(eli).unwrap().columna, Some(cd), "al salir de la batalla, sí");
    assert!(!e.n.ejercito(cd).unwrap().columna.es_formacion());
}

/// Revisión del 2026-11-29 (hallazgo 109): una persecución (dos columnas personales) se juega con Unity como `CampoAbierto { solitarios: true }`, y a ella solo se une una columna personal,
/// eligiendo bando (Batalla_Unity_Ciclo §7).
#[test]
fn a_una_persecucion_solo_se_une_una_columna_personal_y_eligiendo_bando() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let (a, b) = (e.a, e.b);
    let (dani, eli, zed) = (e.heroe_en(&m.0, "dani", 1, a), e.heroe_en(&m.0, "eli", 1, a), e.heroe_en(&m.0, "zed", 2, b));
    let salir = |e: &mut Esc, cuenta: &str, plaza: u64, heroe: u64| {
        let escuadras = e.defensor(heroe, &[Tropa::MiliciaLanceros]);
        e.ok(cuenta, Comando::SalirAlMundo { asentamiento: plaza, heroe, escuadras, carga: vec![] }).creadas[0]
    };
    let cz = salir(&mut e, "zed", b, zed);
    let cd = salir(&mut e, "dani", a, dani);
    salir(&mut e, "eli", a, eli);
    let junto = e.n.ejercito(cd).unwrap().posicion;
    e.ok("zed", Comando::MarcharA { ejercito: cz, destino: Punto::new(junto.x + 1_000, junto.y) });
    let fin = e.n.ejercito(cz).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(fin);
    assert!(e.atacar("zed", zed, ObjetivoAtaque::Ejercito(cd), true).aceptada());
    let id = e.n.batallas().next().expect("una batalla de Unity").id;
    assert!(matches!(e.n.batalla(id).unwrap().ticket.contexto, combate::ciclo::Contexto::CampoAbierto { solitarios: true, .. }), "una persecución");
    let unirse = |heroe, lado| Comando::UnirseABatalla { heroe, batalla: id, lado, escuadras: vec![] };
    // Un ejército no se une, aunque elija bando.
    let ej = e.ejercito("gus", 1, junto, &[Tropa::MiliciaLanceros]);
    assert_eq!(codigo(&e.ord("gus", unirse(ej.1, Some(Lado::Defensor)))), rechazos::BATALLA_SOLO_PERSONALES);
    // Una columna personal, sin bando no; eligiéndolo, sí.
    assert_eq!(codigo(&e.ord("eli", unirse(eli, None))), rechazos::BATALLA_LADO_OBLIGATORIO);
    assert!(e.ord("eli", unirse(eli, Some(Lado::Defensor))).aceptada());
}

// ───────────────────────────── Unirse a una batalla de caravana (DISENO_CARAVANAS 9.6) ─────────────────────────────

/// Una caravana de la F1 atacada por un ejército de la F2: devuelve la batalla.
fn caravana_atacada(e: &mut Esc) -> u64 {
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    e.n.batallas().next().unwrap().id
}

/// Un héroe humano de `cuenta` y `faccion` que llega con su columna a la batalla `id` y pide unirse.
fn une_con(e: &mut Esc, cuenta: &str, faccion: u32, id: u64, lado: Option<Lado>) -> Respuesta {
    let p = e.n.batalla(id).unwrap().punto;
    let col = e.ejercito(cuenta, faccion, p, &[Tropa::MiliciaLanceros]);
    e.ord(cuenta, Comando::UnirseABatalla { heroe: col.1, batalla: id, lado, escuadras: vec![] })
}

#[test]
fn a_una_batalla_de_caravana_solo_se_unen_las_facciones_amigas_de_su_bando() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7);
    let id = caravana_atacada(&mut e);
    // La F1 es la dueña de la caravana: F3 su aliada, F4 su vasalla, F5 su señora y F6 otra vasalla de F5. La F2 ataca y no tiene amigas.
    for (a, b, r) in [(1, 3, Relacion::Alianza), (1, 4, Relacion::Vasallaje), (5, 1, Relacion::Vasallaje), (5, 6, Relacion::Vasallaje)] {
        e.ok("admin", Comando::FijarRelacion { a, b, relacion: Some(r) });
    }
    for (cuenta, faccion) in [("c1", 1), ("c3", 3), ("c4", 4), ("c5", 5), ("c6", 6)] {
        let r = une_con(&mut e, cuenta, faccion, id, None);
        assert!(r.aceptada(), "la F{faccion} es amiga del bando: {r:?}");
    }
    let b = e.n.batalla(id).unwrap();
    assert!(b.incorporaciones.iter().all(|i| i.lado == Lado::Defensor) && b.incorporaciones.len() == 5);
}

#[test]
fn a_una_batalla_de_caravana_no_se_une_quien_no_es_amigo_de_ningun_bando_ni_quien_no_tiene_faccion() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7);
    let id = caravana_atacada(&mut e);
    // Sin relación con la F1 (la dueña) ni con la F2 (la atacante).
    assert_eq!(codigo(&une_con(&mut e, "c3", 3, id, None)), rechazos::BATALLA_NO_COMBATE_AQUI);
    // En guerra con la dueña tampoco.
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 4, relacion: Some(Relacion::Guerra) });
    assert_eq!(codigo(&une_con(&mut e, "c4", 4, id, Some(Lado::Defensor))), rechazos::BATALLA_NO_COMBATE_AQUI);
    // Sin Facción.
    let p = e.n.batalla(id).unwrap().punto;
    let col = e.ejercito("c5", 1, p, &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: col.1, faccion: None });
    assert_eq!(codigo(&e.ord("c5", Comando::UnirseABatalla { heroe: col.1, batalla: id, lado: None, escuadras: vec![] })), rechazos::BATALLA_SIN_FACCION);
    // Pidiendo el bando que no le toca.
    assert_eq!(codigo(&une_con(&mut e, "c1", 1, id, Some(Lado::Atacante))), rechazos::BATALLA_LADO_DISTINTO);
}

#[test]
fn a_una_batalla_de_caravana_no_se_une_un_ejercito_que_lleva_caravanas() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7);
    // La comercial que irá adjunta se crea antes: entre una caravana y otra hay un tiempo mínimo.
    let a = e.a;
    let k = e.caravana("ana", a, 1);
    e.avanzar(10 * MIN);
    let id = caravana_atacada(&mut e);
    let p = e.n.batalla(id).unwrap().punto;
    // Una caravana de fundación.
    let col = e.ejercito("c1", 1, p, &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col.0 });
    assert_eq!(codigo(&e.ord("c1", Comando::UnirseABatalla { heroe: col.1, batalla: id, lado: None, escuadras: vec![] })), rechazos::BATALLA_LLEVA_CARAVANAS);
    // Una comercial adjunta.
    let col = e.ejercito("c2", 1, p, &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::AdjuntarCaravana { caravana: k, ejercito: col.0 });
    assert_eq!(codigo(&e.ord("c2", Comando::UnirseABatalla { heroe: col.1, batalla: id, lado: None, escuadras: vec![] })), rechazos::BATALLA_LLEVA_CARAVANAS);
}

#[test]
fn al_bando_de_los_bandidos_de_una_emboscada_no_se_une_nadie() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let ca = e.caravana("ana", e.a, 1);
    let (_, _, llegada) = columna_hacia_bandidos(&mut e, &[ca], &[Tropa::EspadachinesBronce], 3);
    e.n.avanzar_hasta(llegada + MIN);
    let id = e.n.batallas().next().expect("el acoso abrió una batalla").id;
    assert_eq!(codigo(&une_con(&mut e, "gus", 3, id, Some(Lado::Atacante))), rechazos::BATALLA_NADIE_AYUDA_A_BANDIDOS);
    assert_eq!(codigo(&une_con(&mut e, "hugo", 3, id, None)), rechazos::BATALLA_NADIE_AYUDA_A_BANDIDOS, "la F3 no es amiga de la columna saqueada: en un saqueo solo queda el bando de los bandidos");
    // Una Facción amiga de la columna emboscada sí defiende con ella.
    let r = une_con(&mut e, "ivan", 1, id, None);
    assert!(r.aceptada(), "{r:?}");
}

/// DISENO_CARAVANAS 9.5: ejército contra ejército con una caravana de fundación en cualquier bando es una batalla de caravana con todas las caravanas de los dos bandos, cada una con su lado
/// y su clase; la comercial adjunta del otro bando también entra. Sin ninguna de fundación sigue siendo campo abierto.
#[test]
fn un_ejercito_con_caravana_de_fundacion_en_cualquier_bando_abre_una_batalla_de_caravana_con_todas_las_caravanas() {
    use combate::ciclo::{ClaseCaravana, Contexto};
    for ataca_con_la_de_fundacion in [false, true] {
        let m = con_mundo!();
        let mut e = montar(m, 7);
        let ca = e.caravana("ana", e.a, 2);
        let (inicio, _) = tramo_sin_bandidos(&e);
        let ana = e.ejercito("ana", 1, inicio, &[Tropa::MiliciaLanceros]);
        e.ok("admin", Comando::AdjuntarCaravana { caravana: ca, ejercito: ana.0 });
        let beto = e.ejercito("beto", 2, Punto::new(inicio.x + 1_000, inicio.y), &[Tropa::EspadachinesBronce]);
        let con_fundacion = if ataca_con_la_de_fundacion { beto.0 } else { ana.0 };
        e.ok("admin", Comando::DarCaravanaFundacion { ejercito: con_fundacion });
        let fundacion = e.n.estado().fundacion.de_columna(con_fundacion).expect("lleva la de fundación");
        assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Ejercito(ana.0), true).aceptada());
        let bt = e.n.batallas().next().expect("una batalla");
        let Contexto::Caravana { caravanas, .. } = &bt.ticket.contexto else { panic!("no es de caravana: {:?}", bt.ticket.contexto) };
        let comercial = CaravanaEnBatalla { id: ca, carros: 2, lado: Lado::Defensor, clase: ClaseCaravana::Comercial };
        let de_fundacion = CaravanaEnBatalla { id: fundacion, carros: 1, lado: if ataca_con_la_de_fundacion { Lado::Atacante } else { Lado::Defensor }, clase: ClaseCaravana::Fundacion };
        // Primero las del atacante, luego las del defensor.
        assert_eq!(*caravanas, if ataca_con_la_de_fundacion { vec![de_fundacion, comercial] } else { vec![comercial, de_fundacion] });
        assert_eq!(bt.bloqueo.caravanas.len(), 2);
        // La foto a mitad de la batalla vuelve idéntica, con la clase y el lado de cada caravana (también una de fundación del atacante).
        let bytes = e.n.estado().serializar();
        let vuelta = nucleo::Estado::deserializar(&bytes, &arranque_mundo(m, 7).reglas, &m.0.hash().to_string()).unwrap();
        assert_eq!((vuelta.serializar(), vuelta.batallas.clone()), (bytes.clone(), e.n.estado().batallas.clone()));
    }
}

/// Solo un ejército inicia una batalla de caravana: una columna personal no puede atacar una caravana (comercial o de fundación).
#[test]
fn una_columna_personal_no_puede_atacar_una_caravana() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let a = e.a;
    let ca = e.caravana("ana", a, 1);
    // Un héroe suelto: su columna es personal (sale del campamento 0, sin tropas).
    let h = e.ok("beto", Comando::CrearHeroe { cuenta: "beto".into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(2) });
    e.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None });
    assert_eq!(codigo(&e.atacar("beto", h, ObjetivoAtaque::Caravana(ca), true)), rechazos::COMBATE_SOLO_UN_EJERCITO);
    assert!(e.n.batallas().next().is_none());
}

/// DISENO_CARAVANAS 9.5 y el saqueo (autor, 2026-12-13): los bandidos que saquean a una columna que lleva solo la caravana de fundación abren la batalla de saqueo con la de fundación en el ticket.
#[test]
fn los_bandidos_que_saquean_a_una_columna_con_solo_la_de_fundacion_abren_batalla_con_ella_en_el_ticket() {
    use combate::ciclo::{ClaseCaravana, Contexto};
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let (col, camp, _) = columna_hacia_bandidos(&mut e, &[], &[Tropa::EspadachinesBronce], 3);
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col.0 });
    let fundacion = e.n.estado().fundacion.de_columna(col.0).expect("la lleva");
    // Sin caravanas al salir, la columna no atraía a los bandidos: al llevar la de fundación se vuelve a marchar para que el cruce se calcule.
    let destino = { let p = &e.n.ejercito(col.0).unwrap().plan; p.posicion_en(p.fin().unwrap()).unwrap() };
    e.ok("ana", Comando::MarcharA { ejercito: col.0, destino });
    let plan = e.n.ejercito(col.0).unwrap().plan.clone();
    let donde = e.n.campamento_de_bandidos(camp).unwrap().posicion;
    let llegada = llegada_al_radio(&plan, donde, e.n.ahora());
    e.n.avanzar_hasta(llegada + 1_000);
    let bt = e.n.batallas().next().expect("el saqueo abrió una batalla");
    let Contexto::SaqueoCaravana { caravanas, .. } = &bt.ticket.contexto else { panic!("no es un saqueo") };
    assert_eq!(*caravanas, vec![CaravanaEnBatalla { id: fundacion, carros: 1, lado: Lado::Defensor, clase: ClaseCaravana::Fundacion }]);
    assert_eq!(bt.bloqueo.caravanas, vec![fundacion]);
    // Unity le da su carro a los bandidos: la de fundación se pierde, sin tirada con números.
    let id = bt.id;
    e.n.avanzar_hasta(llegada + 31_000);
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[col.1]);
    let res = resultado(&e.n, id, Lado::Atacante, 0);
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    assert!(e.n.estado().fundacion.de_columna(col.0).is_none(), "los bandidos destruyen su carro");
    let h = &hechos(&e.n, "bandidos.caravana_interceptada")[0];
    assert_eq!((dato(h, "caravana"), dato(h, "carrosPerdidos")), (fundacion as i64, 1));
    assert_eq!(hechos(&e.n, "fundacion.caravana_perdida").len(), 1);
}

/// Obligado a pelear: en una batalla de caravana no se baja el ejército atacado ni quien lleva una caravana suya en ella; el atacante sin caravana sí podría.
#[test]
fn en_una_batalla_de_caravana_el_atacado_y_quien_lleva_caravana_no_se_bajan() {
    for ataca_con_la_de_fundacion in [false, true] {
        let m = con_mundo!();
        let mut e = montar(m, 7);
        let (inicio, _) = tramo_sin_bandidos(&e);
        let ana = e.ejercito("ana", 1, inicio, &[Tropa::MiliciaLanceros]);
        let beto = e.ejercito("beto", 2, Punto::new(inicio.x + 1_000, inicio.y), &[Tropa::EspadachinesBronce]);
        e.ok("admin", Comando::DarCaravanaFundacion { ejercito: if ataca_con_la_de_fundacion { beto.0 } else { ana.0 } });
        assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Ejercito(ana.0), true).aceptada());
        let id = e.n.batallas().next().expect("una batalla").id;
        let antes = rastro(&e.n);
        let t = e.n.ahora();
        let mut bajar = |actor: &str, h: u64, c: &str| codigo(&e.n.aplicar_en(t, Peticion::nueva(actor, c, Comando::BajarseDeBatalla { heroe: h, batalla: id })));
        assert_eq!(bajar("ana", ana.1, "b1"), rechazos::BATALLA_OBLIGADA_A_PELEAR, "el atacado no se baja");
        if ataca_con_la_de_fundacion {
            assert_eq!(bajar("beto", beto.1, "b2"), rechazos::BATALLA_OBLIGADA_A_PELEAR, "quien lleva la de fundación tampoco");
        }
        assert_eq!(rastro(&e.n), antes);
    }
}

/// DISENO_CARAVANAS §11: ejército contra ejército con la caravana de fundación del atacante. Gana el defensor el carro de fundación y un carro comercial: la de fundación desaparece, el defensor
/// engancha una caravana nueva con el carro de fundación (con sus materiales) y el comercial (con su carga), y la carga de los carros de los dos ejércitos no cambia.
#[test]
fn en_ejercito_contra_ejercito_con_fundacion_los_carros_ganados_van_a_una_caravana_nueva_con_su_carga_y_la_del_ejercito_perdedor_no_se_toca() {
    let m = con_mundo!();
    let mut e = montar(m, 7);
    let b = e.b;
    // La caravana de fundación sale de la plaza B (F2): hace falta nivel 2 de plaza y de Facción, un héroe residente y su coste en el almacén.
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 2 });
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 2, nivel: 2 });
    let costo = e.n.costo_caravana_fundacion();
    for (&r, &n) in &costo {
        e.dar(b, r, n);
    }
    let heroe = e.heroe_en(&m.0, "beto", 2, b);
    let fundacion = e.ok("beto", Comando::LanzarCaravanaFundacion { heroe, asentamiento: b }).creadas[0];
    e.avanzar(10 * MIN);
    let comercial = e.caravana("beto", b, 2);
    e.dar(b, Cobre, 100_000);
    let (inicio, _) = tramo_sin_bandidos(&e);
    let ana = e.ejercito("ana", 1, inicio, &[Tropa::MiliciaLanceros]);
    let beto = e.ejercito("beto", 2, Punto::new(inicio.x + 1_000, inicio.y), &[Tropa::EspadachinesBronce]);
    for caravana in [fundacion, comercial] {
        e.ok("admin", Comando::AdjuntarCaravana { caravana, ejercito: beto.0 });
    }
    e.ok("admin", Comando::CargarCaravana { ejercito: beto.0, caravana: comercial, asentamiento: b, recurso: Cobre, cantidad: 40_000 });
    let cobre = e.n.caravana(comercial).unwrap().contenido[&Cobre];
    for ej in [ana.0, beto.0] {
        e.ok("admin", Comando::DarSuministro { ejercito: ej, recurso: Madera, cantidad: 41_000 });
    }
    assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Ejercito(ana.0), true).aceptada());
    let id = e.n.batallas().next().expect("una batalla de caravana").id;
    let t = e.n.ahora() + MIN;
    en_curso(&mut e.n, id, t, &[ana.1, beto.1]);
    let mut res = resultado(&e.n, id, Lado::Defensor, 0);
    res.objetivos = vec![(format!("car-{fundacion}:0"), Some(Lado::Defensor)), (format!("car-{comercial}:0"), Some(Lado::Defensor)), (format!("car-{comercial}:1"), Some(Lado::Atacante))];
    assert!(aplicar(&mut e.n, t + MIN, "res", id, res).aceptada());
    assert!(!e.n.estado().fundacion.caravanas.contains_key(&fundacion), "la caravana de fundación del que pierde su carro deja de existir");
    // El hecho de apertura repetido ahora sigue diciendo que una era de fundación, aunque ya no exista.
    let abierta = e.n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).find(|x| x.codigo == "batalla.abierta").cloned().expect("el hecho de apertura");
    let Some(contrato::v1::evento_dominio::Tipado::BatallaAbierta(t)) = nucleo::proyeccion::eventos::evento_dominio(&e.n, &abierta, 1).tipado else { panic!("no es tipado") };
    let Some(contrato::v1::contexto_estrategico::Tipo::Caravana(c)) = t.contexto.and_then(|c| c.tipo) else { panic!("no es de caravana") };
    assert!(c.caravanas.iter().any(|k| k.caravana_id == nucleo::proyeccion::ids::caravana(fundacion) && k.clase == contrato::v1::ClaseCaravana::Fundacion as i32), "{c:?}");
    let robada = e.n.ejercito(ana.0).unwrap().caravanas_adjuntas.iter().filter_map(|&k| e.n.caravana(k)).collect::<Vec<_>>();
    assert_eq!(robada.len(), 1, "una caravana nueva enganchada al ejército que gana");
    let mut esperado = costo.clone();
    esperado.insert(Cobre, cobre / 2);
    assert_eq!((robada[0].carros.len(), robada[0].origen as u64, &robada[0].contenido), (2, e.a, &esperado), "el carro de fundación con sus materiales y el comercial con su mitad de la carga");
    assert_eq!((e.n.caravana(comercial).unwrap().carros.len(), e.n.caravana(comercial).unwrap().contenido[&Cobre]), (1, cobre - cobre / 2));
    assert_eq!((e.carga(ana.0, Madera), e.carga(beto.0, Madera)), (41_000, 41_000), "la carga de los ejércitos no cambia: solo cambian de manos los carros");
    assert!(e.n.heroe_herido(beto.1) && !e.n.heroe_herido(ana.1));
}

#[test]
fn bat_01_sin_despliegue_no_se_pueden_perder_todos_los_soldados() {
    let mut x = choque();
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", x.ana.1, ObjetivoAtaque::Ejercito(x.beto.0), false).aceptada());
    let id = x.n.batallas().next().unwrap().id;
    en_curso(&mut x.n, id, 11 * MIN, &[x.ana.1]);
    let mut res = resultado(&x.n, id, Lado::Atacante, 0);
    let s = res.por_escuadra.iter_mut().find(|s| s.escuadra == x.debil).unwrap();
    assert!(s.desplegados > 0);
    (s.muertos, s.desplegados, s.supervivientes_al_cierre) = (s.desplegados, 0, 0);
    x.n.avanzar_hasta(20 * MIN);
    let antes = x.n.hash_estado();
    let resp = aplicar(&mut x.n, 20 * MIN, "res", id, res);
    assert!(!resp.aceptada(), "{resp:?}");
    assert_eq!(x.n.hash_estado(), antes);
}

#[test]
fn bat_02_dos_duenos_del_tesoro_no_permiten_saquear() {
    let m = con_mundo!();
    let mut s = saqueo(m);
    let (b, ana, gus, beto) = (s.e.b, s.ana.1, s.gus.1, s.beto);
    let t = s.e.n.ahora();
    assert!(s.e.atacar("ana", ana, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = s.e.n.batallas().map(|x| x.id).max().unwrap();
    for (nombre, heroe, dt) in [("beto", beto, 1_000), ("gus", gus, 2_000)] {
        assert!(s.e.n.aplicar_en(t + dt, Peticion::nueva(nombre, "unir", Comando::UnirseABatalla { heroe, batalla: id, lado: None, escuadras: vec![] })).aceptada());
    }
    s.e.n.avanzar_hasta(t + 40_000);
    en_curso(&mut s.e.n, id, t + 40_000, &[ana, gus, beto]);
    let mut res = resultado(&s.e.n, id, Lado::Defensor, 4);
    res.objetivos = vec![("bandera".into(), Some(Lado::Defensor)), ("tesoro".into(), Some(Lado::Defensor)), ("tesoro".into(), Some(Lado::Atacante))];
    let ahora = t + 5 * MIN;
    s.e.n.avanzar_hasta(ahora);
    let antes = s.oro();
    let resp = aplicar(&mut s.e.n, ahora, "tesoro", id, res);
    assert_eq!((resp.aceptada(), s.oro(), s.sin_saqueo_hasta()), (false, antes, None));
}

#[test]
fn bat_03_solo_la_escuadra_desplegada_gana_experiencia() {
    let (x, _) = jugada(0, &|x, res| {
        res.por_escuadra.iter_mut().find(|s| s.escuadra == x.fuerte[0]).unwrap().desplegados = 0;
    });
    let h = &x.n.heroe(x.ana.1).unwrap().heroe;
    assert!(h.escuadra(x.fuerte[1]).unwrap().experiencia > 0);
    assert_eq!(h.escuadra(x.fuerte[0]).unwrap().experiencia, 0);
}

#[test]
fn bat_04_el_heroe_que_no_participo_no_sale_herido_por_perder_su_bando() {
    let (x, _) = jugada(0, &|x, res| {
        res.por_heroe.iter_mut().find(|h| h.heroe == x.beto.1).unwrap().participo = false;
        res.por_escuadra.iter_mut().find(|s| s.escuadra == x.debil).unwrap().desplegados = 0;
    });
    assert_eq!(x.n.heroe(x.beto.1).unwrap().heroe.experiencia, 0);
    assert!(!x.n.heroe_herido(x.beto.1));
}

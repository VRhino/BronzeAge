//! La economía de las plazas dentro del núcleo (Economia_Construccion): cada plaza fundada vive sola, un minuto de mundo por evento,
//! se guarda en las fotos y reacciona a las órdenes. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las
//! pruebas que lo necesitan se omiten si no está.

mod comun;
use asentamiento::catalogo::Tipo;
use asentamiento::{Cargo, Recurso};
use base::{Instante, Punto, MS_POR_MINUTO};
use mundo::Mundo;
use nucleo::{rechazos, Ajustes, Arranque, Comando, Estado, Nucleo, Peticion, Reglas, Resultado};
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;
const DIA: i64 = 24 * HORA;

/// El mundo acordado (`comun::real::mundo`, que se niega con otro; revisión del 2026-11-29, hallazgo 26: esta copia tomaba el primer `mundo-*.bin` de la carpeta).
fn mundo() -> Option<&'static (Arc<Mundo>, Arc<Rutas>)> {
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

type M = (Arc<Mundo>, Arc<Rutas>);

/// Las reglas por defecto sin acoso ni anillo de bandidos: estos tests miden otra cosa y se calibraron sin ellos (los de `combate.rs` miden los bandidos).
fn sin_bandidos() -> Reglas {
    let mut r = Reglas::default();
    let b = &mut std::sync::Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    r
}

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: sin_bandidos(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn nuevo(m: &M) -> Nucleo {
    Nucleo::nuevo(arranque(m, 7))
}

fn admin(id: &str, c: Comando) -> Peticion {
    Peticion::nueva("admin", id, c).de_admin()
}

/// La dueña de las plazas de estas pruebas (5E: sus órdenes de plaza, como administración: `comun::como_dueno`).
fn ana(id: &str, c: Comando) -> Peticion {
    comun::como_dueno(Peticion::nueva("ana", id, c))
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

/// Primer punto fundable en anillos alrededor del campamento `i` (verde: con bosque y piedra en la zona inicial).
fn sitio(n: &Nucleo, m: &Mundo, i: usize, r: i64, grado0: i64, faccion: u32, exigir_verde: bool) -> Punto {
    let c = campamento(m, i);
    for r in (0..8).map(|k| r + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r as i64, (grado0 + g) as i32);
            if let Some(v) = n.viabilidad(p, faccion) {
                if v.motivo.is_none() && (!exigir_verde || v.color == territorio::Viabilidad::Verde) {
                    return p;
                }
            }
        }
    }
    panic!("sin sitio fundable cerca del campamento {i}");
}

/// Un sitio verde con mucho bosque a 10 u (al menos 6 parcelas): una plaza que no cae en ruinas por falta de madera.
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

/// Una columna de `faccion` en `p` con caravana, que funda en `t`; devuelve el id de la plaza.
fn fundar_en(n: &mut Nucleo, t: Instante, nombre: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, "ana", faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, admin(&format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    let r = n.aplicar_en(t, ana(&format!("f-{nombre}"), Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn codigo(r: &nucleo::Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

/// Eventos de crónica con ese código: `(instante, plazas, datos)`.
type Hecho = (Instante, Vec<u64>, Vec<(&'static str, i64)>);

fn eventos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.asentamientos.clone(), e.datos.clone())).collect()
}

fn tipo_idx(t: Tipo) -> i64 {
    t as u8 as i64
}

/// Un «jugador» que cada hora pide la subida de nivel de la plaza (si algo lo bloquea, la orden se rechaza y no deja rastro).
fn hora_de_jugador(n: &mut Nucleo, id: u64, hora: i64) {
    let t = hora * HORA;
    n.avanzar_hasta(t);
    n.aplicar_en(t, ana(&format!("asc{id}-{hora}"), Comando::SolicitarAscenso { asentamiento: id }));
}

// ───────────────────────────── 1. La plaza vive sola ─────────────────────────────

#[test]
fn una_plaza_vive_sola_construye_crece_y_sube_al_nivel_2() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let fundada = 90_123; // una fase que no es múltiplo de minuto: los pasos caen en `fundado_en + k·60 s`
    let id = fundar_en(&mut n, fundada, "a", 1, p);
    let mut poblacion_al_pedir = None;
    for hora in 2..=12 * 24 {
        hora_de_jugador(&mut n, id, hora);
        // El nivel 2 pide comer carne (Economia_Construccion §11.2): el jugador la compra cada hora y la plaza la come el minuto siguiente.
        assert!(n.aplicar_en(hora * HORA, admin(&format!("carne{hora}"), Comando::DarRecursos { asentamiento: id, recurso: Recurso::Carne, cantidad: 300_000 })).aceptada());
        let eco = n.economia(id).expect("la plaza sigue viva");
        if poblacion_al_pedir.is_none() && eco.ascenso.is_some() {
            let (p, a, n) = eco.poblacion.enteros();
            poblacion_al_pedir = Some(p + a + n);
        }
        if hora == 2 {
            // La piedra del mantenimiento del nivel 2 sale de un pueblo de cantera (2026-11-01): el jugador lo levanta enseguida.
            comun::levantar_cantera(&mut n, "ana", id).expect("hay piedra en la zona");
        }
        if hora == 24 {
            // El nivel 2 pide un pueblo activo; el jugador levanta además la aldea agrícola el primer día (en el nivel 1 caben dos).
            comun::levantar_aldea(&mut n, "ana", id).expect("hay sitio fértil para la aldea");
        }
    }
    assert_eq!(n.pueblos_de(id).iter().filter(|p| p.activo()).count(), 2, "la cantera y la aldea están en pie");
    let eco = n.economia(id).expect("la plaza sigue viva");
    let completados = eventos(&n, "construccion.edificio_completado");
    let de_tipo = |t: Tipo| completados.iter().filter(|(_, _, d)| d.contains(&("tipo", tipo_idx(t)))).count();
    assert!(de_tipo(Tipo::Lenera) >= 1 && de_tipo(Tipo::Cantera) == 0, "construye su Leñera sola, y ninguna Cantera: {completados:?}");
    assert!(eventos(&n, "asentamiento.nivel_subio").iter().any(|(_, _, d)| d.contains(&("nivel", 2))), "sube al nivel 2 pidiéndolo");
    assert_eq!((eco.nivel, eco.nivel_actual()), (2, 2));
    // El nivel 2 pide 400 de población total (desde el 2026-12-16; antes 400 pesants); el gate de 399 frente a 400 lo fija `asentamiento` (`nivel.rs`).
    let pedidos = n.estado().reglas.economia.datos.nivel.requisitos[&2].poblacion;
    assert_eq!(pedidos, 400);
    assert!(poblacion_al_pedir.is_some_and(|p| p >= pedidos), "se pidió la subida con {poblacion_al_pedir:?} habitantes");
    assert!(eco.poblacion.pesants > 20, "la población crece: {}", eco.poblacion.pesants);
    assert!(eco.almacen.cantidad(Recurso::Madera) >= 0);
    // Los pasos de minuto caen en `fundado_en + k·60 s`, mirando o no; lo que acaba no espera al paso: cae en el instante exacto que dijo al empezar.
    let necesidades = eventos(&n, "construccion.necesidad_detectada");
    assert!(!necesidades.is_empty(), "alguna necesidad detectada que comprobar");
    for (en, ..) in necesidades {
        assert_eq!((en - fundada) % MIN, 0, "necesidad_detectada en {en}");
    }
    let dato = |d: &[(&str, i64)], k: &str| d.iter().find(|(c, _)| *c == k).map(|&(_, v)| v);
    let iniciadas = eventos(&n, "construccion.obra_iniciada");
    for (en, _, d) in &completados {
        let promesa = iniciadas.iter().find(|(_, _, i)| dato(i, "edificio") == dato(d, "edificio")).and_then(|(_, _, i)| dato(i, "completaEn"));
        assert_eq!(Some(*en), promesa, "el edificio {:?} acaba en el instante que prometió", dato(d, "edificio"));
    }
    let promesas: Vec<i64> = eventos(&n, "asentamiento.ascenso_iniciado").iter().filter_map(|(_, _, d)| dato(d, "completaEn")).collect();
    let subidas = eventos(&n, "asentamiento.nivel_subio");
    assert!(!subidas.is_empty() && subidas.iter().all(|(en, ..)| promesas.contains(en)), "el nivel sube en el milisegundo de su obra: {subidas:?} frente a {promesas:?}");
    assert!(subidas.iter().any(|(en, ..)| (en - fundada) % MIN != 0), "el ascenso se pidió a una hora en punto y acaba a esa hora más sus minutos: no cae en el paso de minuto de la plaza");
    // La zona creció 1 unidad por edificio completado, sin pasar del techo del nivel alcanzado; el tiempo solo no la agranda.
    let r = &n.estado().reglas.territorio;
    let esperado = (r.radio_inicial + completados.len() as i64 * r.crecimiento_por_edificio).min(r.techo(2));
    assert_eq!(n.radio_zona(id), Some(esperado));
    // La experiencia de Facción (5C): 1 por edificio completado y 30 × 2 por el ascenso, en el instante de cada uno; la primera plaza no da nada. El nivel sale de ella.
    let xp = eventos(&n, "faccion.experiencia");
    let por = |motivo: i64| xp.iter().filter(|(_, _, d)| dato(d, "motivo") == Some(motivo)).map(|(_, _, d)| dato(d, "cantidad").unwrap()).collect::<Vec<_>>();
    assert_eq!(por(4), vec![1_000; completados.len()], "un punto por edificio completado");
    assert_eq!(por(6), vec![60_000], "30 × el nivel alcanzado");
    assert!(por(7).is_empty(), "fundar la primera plaza no da experiencia");
    let experiencia = n.faccion(1).unwrap().experiencia;
    assert_eq!(experiencia, 1_000 * completados.len() as i64 + 60_000);
    let nivel = politica::nivel::nivel(&n.estado().reglas.economia.politica.nivel, experiencia);
    assert_eq!(n.nivel_de_faccion(1), nivel);
    assert_eq!(eventos(&n, "faccion.nivel_subio").len() as u32, nivel - 1, "un aviso por umbral cruzado");
    // Cada edificio ligado a un yacimiento tiene tomado su sitio: parcelas y nodos reclamados cuadran con las fuentes.
    use asentamiento::edificio::Fuente;
    let a = &n.estado().asentamientos[&id];
    let parcelas: std::collections::BTreeSet<u32> = eco.edificios.iter().filter_map(|e| if let Some(Fuente::Parcela(p)) = e.fuente { Some(p) } else { None }).collect();
    assert_eq!(a.parcelas, parcelas);
    assert!(n.estado().nodos_reclamados.values().all(|&dueno| dueno == id) && !n.estado().nodos_reclamados.is_empty());
    // El stock de la piedra extraída es estado del núcleo.
    assert!(!n.estado().yacimientos.is_empty());
}

#[test]
fn un_paso_sin_novedades_no_sube_la_version() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    // Con la auto-construcción pausada y sin obras, los primeros minutos solo mueven ritmos (población, comida, almacén).
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    let (v, h) = (n.version(), n.hash_estado());
    n.avanzar_hasta(5 * MIN);
    assert_eq!(n.version(), v, "los ritmos no cierran versión");
    assert_ne!(n.hash_estado(), h, "pero el estado sí cambia (población, comida, mantenimiento)");
    // Las citas iniciales de bandidos (una por campamento de mercenarios y una por plaza) se agotan en los primeros minutos; después queda un paso por minuto. El plazo de los títulos (5F)
    // vence a los 10 minutos de lo primero que pasó y se rearma en el paso siguiente: entre los minutos 10 y 15 no hay ninguno. La tabla de precios de mercado se rehace una vez por
    // minuto mientras el mundo se mueve (su plazo global, 2026-10-27).
    n.avanzar_hasta(10 * MIN);
    let antes = n.metricas().eventos;
    n.avanzar_hasta(15 * MIN);
    assert_eq!(n.metricas().eventos - antes, 10, "un paso de la plaza y uno de la tabla de precios por minuto");
}

// ───────────────────────────── 2. Determinismo ─────────────────────────────

/// Dos plazas, tres días, órdenes a horas fijas; `avanzar` decide cómo se trocea el avance entre órdenes.
fn correr(m: &M, semilla: u64, avanzar: &dyn Fn(&mut Nucleo, Instante)) -> Nucleo {
    correr_con(m, semilla, false, avanzar).0
}

/// Lo mismo, con o sin sesiones (`seguir_pertenencias`, que es lo que hace el actor al arrancar), y con la versión del mundo al llegar cada hora.
fn correr_con(m: &M, semilla: u64, sesiones: bool, avanzar: &dyn Fn(&mut Nucleo, Instante)) -> (Nucleo, Vec<u64>) {
    let mut n = Nucleo::nuevo(arranque(m, semilla));
    let (pa, pb) = (sitio(&n, &m.0, 0, 50_000, 0, 1, true), sitio(&n, &m.0, 3, 50_000, 0, 2, true));
    let (a, b) = (fundar_en(&mut n, 0, "a", 1, pa), fundar_en(&mut n, 17 * MIN + 5, "b", 2, pb));
    if sesiones {
        n.seguir_pertenencias();
    }
    let mut versiones = Vec::new();
    for hora in 1..=3 * 24 {
        let t = hora * HORA;
        avanzar(&mut n, t);
        versiones.push(n.version());
        for (id, x) in [(a, "a"), (b, "b")] {
            n.aplicar_en(t, ana(&format!("asc-{x}-{hora}"), Comando::SolicitarAscenso { asentamiento: id }));
        }
        if hora == 5 {
            n.aplicar_en(t, ana("viv", Comando::AnadirEdificio { asentamiento: a, tipo: Tipo::Vivienda }));
            n.aplicar_en(t, ana("rac", Comando::ActivarPolitica { asentamiento: b, politica: "aranceles".into(), cargo: Cargo::Tesorero }));
        }
        if hora == 30 {
            n.aplicar_en(t, ana("res", Comando::CalibrarReserva { asentamiento: b, recurso: Recurso::Madera, valor: 20_000 }));
        }
    }
    n.avanzar_hasta(3 * DIA + 7 * MIN);
    (n, versiones)
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_y_da_igual_como_se_trocee_el_avance() {
    let m = con_mundo!();
    let normal = correr(m, 3, &|n, t| n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), correr(m, 3, &|n, t| n.avanzar_hasta(t)).hash_estado(), "repetible");
    // Sin avances intermedios (solo el que hace cada orden al entrar): el modo acelerado de un golpe.
    assert_eq!(normal.hash_estado(), correr(m, 3, &|_, _| {}).hash_estado());
    // En pasos pequeños e irregulares (como el modo en vivo con pulsos).
    let a_trozos = correr(m, 3, &|n, t| {
        let ahora = n.ahora();
        for s in 1..=5 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado());
    assert_ne!(normal.hash_estado(), correr(m, 4, &|n, t| n.avanzar_hasta(t)).hash_estado(), "otra semilla, otro mundo");
}

/// 4H T3c (decisión del autor 2026-10-23): lo que el paso de minuto cambia dentro de la plaza lleva su propia secuencia y no sube la versión del mundo, así que el contador `version` y el hash son los mismos
/// con sesiones que sin ellas (antes, con ellas el paso cerraba una versión por plaza y minuto y una repetición del registro sin sesiones acababa en otra versión).
#[test]
fn la_version_y_el_hash_son_los_mismos_con_sesiones_y_sin_ellas() {
    let m = con_mundo!();
    let (sin, v_sin) = correr_con(m, 3, false, &|n, t| n.avanzar_hasta(t));
    let (con, v_con) = correr_con(m, 3, true, &|n, t| n.avanzar_hasta(t));
    assert_eq!(v_sin, v_con, "la versión del mundo al llegar cada hora");
    assert_eq!((sin.version(), sin.hash_estado()), (con.version(), con.hash_estado()));
    assert!(sin.version() > 0 && sin.version() < 3 * 24 * 60, "las órdenes y los sucesos suben versión, no los 4.320 pasos de minuto: {}", sin.version());
    // La secuencia interior, en cambio, es la misma y cuenta los pasos: la plaza `a` se fundó en 0 y la `b` cinco milisegundos después de los 17 minutos.
    let plazas: Vec<u64> = sin.estado().asentamientos.keys().copied().collect();
    for id in plazas {
        assert_eq!(sin.version_interior(id), con.version_interior(id));
        let pasos = (3 * DIA + 7 * MIN - sin.estado().asentamientos[&id].fundado_en) / MIN;
        assert_eq!(sin.version_interior(id), Some(pasos as u64), "un paso por minuto vivido");
    }
}

// ───────────────────────────── 3. Recuperación desde foto ─────────────────────────────

#[test]
fn una_simulacion_de_dias_con_fotos_y_recuperacion_a_mitad_da_el_mismo_hash() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    // Las mismas órdenes, con y sin interrupción.
    let tramo = |n: &mut Nucleo, ids: (u64, u64), desde: i64, hasta: i64| {
        for hora in desde..=hasta {
            let t = hora * HORA;
            n.avanzar_hasta(t);
            for (id, x) in [(ids.0, "a"), (ids.1, "b")] {
                n.aplicar_en(t, ana(&format!("asc-{x}-{hora}"), Comando::SolicitarAscenso { asentamiento: id }));
            }
            if hora % 17 == 0 {
                n.aplicar_en(t, ana(&format!("viv-{hora}"), Comando::AnadirEdificio { asentamiento: ids.0, tipo: Tipo::Vivienda }));
                n.aplicar_en(t, ana(&format!("mv-{hora}"), Comando::AlternarAutoConstruccion { asentamiento: ids.1, pausada: hora % 34 != 0 }));
            }
        }
    };
    let fundar_dos = |n: &mut Nucleo| {
        let (pa, pb) = (sitio(n, &m.0, 0, 50_000, 0, 1, true), sitio(n, &m.0, 3, 50_000, 0, 2, true));
        (fundar_en(n, 0, "a", 1, pa), fundar_en(n, 5 * MIN, "b", 2, pb))
    };

    // Sin interrumpir, en memoria.
    let sin_parar = {
        let mut n = Nucleo::nuevo(con(ajustes.clone()));
        let ids = fundar_dos(&mut n);
        tramo(&mut n, ids, 1, 4 * 24);
        tramo(&mut n, ids, 4 * 24 + 1, 8 * 24);
        n.hash_estado()
    };

    // Con foto a mitad y caída: se recupera de la foto + el registro y se sigue.
    let (ids, a_mitad) = {
        let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let ids = fundar_dos(&mut n);
        tramo(&mut n, ids, 1, 2 * 24);
        assert!(n.metricas().ordenes_aceptadas > 4, "las órdenes de economía entran al registro: {}", n.metricas().ordenes_aceptadas);
        n.foto_ahora(); // la foto lleva economías, yacimientos, reclamos y los pasos de minuto de la cola
        tramo(&mut n, ids, 2 * 24 + 1, 4 * 24);
        n.apagar().unwrap();
        (ids, n.hash_estado())
    };
    let mut n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo");
    tramo(&mut n, ids, 4 * 24 + 1, 8 * 24);
    assert_eq!(n.hash_estado(), sin_parar, "recuperar a mitad no cambia el mundo");
    n.apagar().unwrap();
}

// ───────────────────────────── 4. Las órdenes y sus rechazos ─────────────────────────────

#[test]
fn las_ordenes_de_economia_y_sus_rechazos() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    let t = 0;
    let orden = |n: &mut Nucleo, i: &str, c: Comando| n.aplicar_en(t, ana(i, c));

    // Autorización y existencia.
    let casi = |actor: &str, i: &str, c: Comando| Peticion::nueva(actor, i, c);
    assert_eq!(codigo(&n.aplicar_en(t, casi("luis", "x1", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true }))), rechazos::NO_AUTORIZADO);
    assert_eq!(codigo(&orden(&mut n, "x2", Comando::SolicitarAscenso { asentamiento: 999 })), rechazos::ASENTAMIENTO_DESCONOCIDO);
    assert!(n.aplicar_en(t, casi("luis", "x3", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true }).de_admin()).aceptada(), "la administración manda en todas");
    assert_eq!(orden(&mut n, "x4", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true }).resultado, Resultado::SinCambios);
    assert!(orden(&mut n, "x5", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: false }).aceptada());

    // Añadir, reordenar, quitar (con reembolso) y los errores de obra. Las dos cuadrillas se ocupan primero: una obra encargada a mano
    // arranca en el instante de la orden si hay cuadrilla libre, y solo las que esperan están en la cola.
    assert!(n.aplicar_en(t, admin("madera", Comando::DarRecursos { asentamiento: id, recurso: Recurso::Madera, cantidad: 200_000 })).aceptada());
    for (i, tipo) in [(0, Tipo::Vivienda), (1, Tipo::Vivienda)] {
        let r = orden(&mut n, &format!("t{i}"), Comando::AnadirEdificio { asentamiento: id, tipo });
        assert!(r.aceptada(), "{r:?}");
        let e = n.economia(id).unwrap().edificio(r.creadas[0] as u32).unwrap();
        assert_eq!((e.estado, e.completa_en.is_some()), (asentamiento::edificio::Estado::EnConstruccion, true), "arranca al instante de la orden");
    }
    let madera0 = n.economia(id).unwrap().almacen.cantidad(Recurso::Madera);
    let r1 = orden(&mut n, "v1", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda });
    assert!(r1.aceptada(), "{r1:?}");
    let v1 = r1.creadas[0] as u32;
    let r2 = orden(&mut n, "v2", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda });
    assert!(r2.aceptada(), "{r2:?}");
    let g = r2.creadas[0] as u32;
    assert!(n.economia(id).unwrap().almacen.cantidad(Recurso::Madera) < madera0, "se paga al encolar");
    // Dos manuales con la misma prioridad: se cambian de sitio en la cola (2026-12-09; antes no se movían). `g` es la última: bajar no hace nada.
    assert_eq!(orden(&mut n, "m1", Comando::MoverEnCola { asentamiento: id, edificio: g, arriba: false }).resultado, Resultado::SinCambios, "la última no baja");
    let primera = |n: &Nucleo| n.economia(id).unwrap().edificios.iter().find(|e| e.id == v1 || e.id == g).unwrap().id;
    assert_eq!(primera(&n), v1);
    assert!(orden(&mut n, "m2", Comando::MoverEnCola { asentamiento: id, edificio: g, arriba: true }).aceptada(), "a igual prioridad, sube");
    assert_eq!(primera(&n), g, "y pasa delante");
    assert_eq!(codigo(&orden(&mut n, "m3", Comando::MoverEnCola { asentamiento: id, edificio: 9_999, arriba: true })), rechazos::OBRA_NO_ESTA_EN_COLA);
    assert!(orden(&mut n, "q1", Comando::QuitarDeCola { asentamiento: id, edificio: v1 }).aceptada());
    assert!(n.economia(id).unwrap().edificio(v1).is_none());
    assert_eq!(codigo(&orden(&mut n, "q2", Comando::QuitarDeCola { asentamiento: id, edificio: v1 })), rechazos::EDIFICIO_DESCONOCIDO);
    // Cancelar una obra en curso (2026-11-06): el edificio desaparece sin devolver nada y la que esperaba toma su cuadrilla en ese instante.
    let en_obra = n.economia(id).unwrap().edificios.iter().find(|e| e.estado == asentamiento::edificio::Estado::EnConstruccion).unwrap().id;
    assert_eq!(codigo(&orden(&mut n, "o1", Comando::CancelarConstruccion { asentamiento: id, edificio: g })), rechazos::OBRA_NO_ESTA_EN_CURSO, "en la cola se quita, no se cancela");
    let madera = n.economia(id).unwrap().almacen.cantidad(Recurso::Madera);
    assert!(orden(&mut n, "o2", Comando::CancelarConstruccion { asentamiento: id, edificio: en_obra }).aceptada());
    assert!(n.economia(id).unwrap().edificio(en_obra).is_none());
    assert_eq!(n.economia(id).unwrap().almacen.cantidad(Recurso::Madera), madera, "no se recupera nada");
    assert_eq!(n.economia(id).unwrap().edificio(g).unwrap().estado, asentamiento::edificio::Estado::EnConstruccion, "la que esperaba arranca");
    assert_eq!(eventos(&n, "construccion.obra_cancelada").len(), 1);
    assert_eq!(codigo(&orden(&mut n, "o3", Comando::CancelarConstruccion { asentamiento: id, edificio: en_obra })), rechazos::EDIFICIO_DESCONOCIDO);
    assert_eq!(codigo(&orden(&mut n, "a1", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::CentroUrbano })), rechazos::OBRA_TIPO_NO_MANUAL);
    assert_eq!(codigo(&orden(&mut n, "a2", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Palacio })), rechazos::OBRA_NIVEL_INSUFICIENTE);
    assert_eq!(codigo(&orden(&mut n, "a3", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Maravilla })), rechazos::OBRA_PRESTIGIO_INSUFICIENTE);
    assert_eq!(codigo(&orden(&mut n, "a4", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::MinaCobre })), rechazos::OBRA_SOLO_POR_PUEBLO, "las minas van por pueblo extractor");
    assert_eq!(codigo(&orden(&mut n, "u1", Comando::MejorarEdificio { asentamiento: id, edificio: 9_999 })), rechazos::EDIFICIO_DESCONOCIDO);
    assert_eq!(codigo(&orden(&mut n, "u2", Comando::MejorarEdificio { asentamiento: id, edificio: g })), rechazos::OBRA_NO_MEJORABLE, "aún no está activo");

    // La Cantera tampoco va ya en la ciudad (2026-11-01); la Leñera toma una parcela y al quitarla de la cola la devuelve.
    assert_eq!(codigo(&orden(&mut n, "c1", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Cantera })), rechazos::OBRA_SOLO_POR_PUEBLO);
    let r4 = orden(&mut n, "l1", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Lenera });
    assert!(r4.aceptada(), "{r4:?}");
    assert_eq!(n.estado().asentamientos[&id].parcelas.len(), 1);
    assert!(orden(&mut n, "l2", Comando::QuitarDeCola { asentamiento: id, edificio: r4.creadas[0] as u32 }).aceptada());
    assert!(n.estado().asentamientos[&id].parcelas.is_empty() && n.estado().parcelas_ocupadas.is_empty(), "quitar de la cola libera la parcela");

    // Recetas y reserva.
    assert!(orden(&mut n, "r1", Comando::AlternarReceta { asentamiento: id, recurso: Recurso::LingoteBronce, pausada: true }).aceptada());
    assert_eq!(orden(&mut n, "r2", Comando::AlternarReceta { asentamiento: id, recurso: Recurso::LingoteBronce, pausada: true }).resultado, Resultado::SinCambios);
    assert!(orden(&mut n, "k1", Comando::CalibrarReserva { asentamiento: id, recurso: Recurso::Madera, valor: 5_000 }).aceptada());
    assert_eq!(n.economia(id).unwrap().reserva_manual[Recurso::Madera.indice()], 5_000);
    assert_eq!(orden(&mut n, "k2", Comando::CalibrarReserva { asentamiento: id, recurso: Recurso::Madera, valor: 5_000 }).resultado, Resultado::SinCambios);

    // Ascenso: todos los bloqueos a la vez, con el código del primero.
    let r = orden(&mut n, "s1", Comando::SolicitarAscenso { asentamiento: id });
    assert_eq!(codigo(&r), rechazos::ASCENSO_FALTA_POBLACION);
    let Resultado::Rechazada { mensaje, .. } = &r.resultado else { unreachable!() };
    assert!(mensaje.contains("faltan edificios") && mensaje.contains("faltan recursos"), "{mensaje}");
    // La solvencia del nivel siguiente ya no bloquea (2026-11-10): no sale en el rechazo, sino en el interior como advertencia (ver más abajo).
    assert!(!mensaje.contains("mantenimiento"), "{mensaje}");

    // Políticas.
    let pol = |i: &str, pol: &str, cargo| ana(i, Comando::ActivarPolitica { asentamiento: id, politica: pol.into(), cargo });
    assert_eq!(codigo(&n.aplicar_en(t, pol("p1", "no_existe", Cargo::Gobernador))), rechazos::POLITICA_DESCONOCIDA);
    assert_eq!(codigo(&n.aplicar_en(t, pol("p2", "comercio_abierto", Cargo::MaestroObras))), rechazos::POLITICA_FUERA_DE_POOL);
    assert!(n.aplicar_en(t, pol("p3", "via_rapida", Cargo::MaestroObras)).aceptada());
    assert_eq!(codigo(&n.aplicar_en(t, pol("p4", "via_rapida", Cargo::MaestroObras))), rechazos::POLITICA_YA_ACTIVA);
    // Tampoco la activa otro cargo: el Gobernador no puede activar la que ya tiene el Maestro de Obras.
    assert_eq!(codigo(&n.aplicar_en(t, pol("p4b", "via_rapida", Cargo::Gobernador))), rechazos::POLITICA_YA_ACTIVA);
    assert_eq!(codigo(&n.aplicar_en(t, pol("p5", "postura_defensiva", Cargo::MaestroObras))), rechazos::POLITICA_SIN_SLOT);
    assert_eq!(n.economia(id).unwrap().politicas.activas().len(), 1);
    // Caduca sola a su hora exacta (150 min de la duración por defecto), con su cita en la cola.
    n.avanzar_hasta(150 * MIN - 1);
    assert_eq!(n.economia(id).unwrap().politicas.activas().len(), 1, "un milisegundo antes sigue activa");
    n.avanzar_hasta(150 * MIN);
    assert!(n.economia(id).unwrap().politicas.activas().is_empty());
    // La advertencia de solvencia la deja el paso de minuto en el interior (y en la plaza propia): sin pueblo de cantera no llega piedra para el mantenimiento
    // del nivel 2.
    let interior = nucleo::proyeccion::interior::asentamiento(&n, id).expect("existe");
    let piedra = interior.insolvencia_ascenso.iter().find(|f| f.recurso == "piedra").expect("advierte de la piedra");
    assert!(piedra.llega == 0 && piedra.pide > 0, "{piedra:?}");
    assert_eq!(nucleo::proyeccion::propios::plaza_propia(&n, id, Default::default()).insolvencia_ascenso, interior.insolvencia_ascenso, "la plaza propia lo lleva igual");
    assert_eq!(eventos(&n, "politica.expirada").iter().map(|(en, ..)| *en).collect::<Vec<_>>(), vec![150 * MIN]);

    // Una orden rechazada o sin cambios no deja rastro; las aceptadas, sí (versión y plaza tocada).
    let v = n.version();
    let h = n.hash_estado();
    assert_eq!(codigo(&n.aplicar_en(150 * MIN, ana("z1", Comando::QuitarDeCola { asentamiento: id, edificio: 9_999 }))), rechazos::EDIFICIO_DESCONOCIDO);
    assert_eq!((n.version(), n.hash_estado()), (v, h));
}

#[test]
fn la_cola_se_reordena_intercambiando_prioridades() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    // Dos Viviendas a mano ocupan las dos cuadrillas; el primer paso compromete la Leñera (auto-construcción) y una tercera Vivienda a mano
    // queda en cola detrás de ella, con otra prioridad (la Cantera, que antes hacía de segunda, ya no se construye en la plaza: 2026-11-01; ni otra Granja, 2026-11-02).
    assert!(n.aplicar_en(0, admin("madera", Comando::DarRecursos { asentamiento: id, recurso: Recurso::Madera, cantidad: 300_000 })).aceptada());
    for k in 0..2 {
        assert!(n.aplicar_en(0, ana(&format!("viv{k}"), Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda })).aceptada());
    }
    n.avanzar_hasta(MIN);
    let r = n.aplicar_en(MIN, ana("viv2", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda }));
    assert!(r.aceptada(), "{r:?}");
    let cola = |n: &Nucleo| {
        let mut v: Vec<(i64, u32)> = n.economia(id).unwrap().edificios.iter().filter(|e| e.estado == asentamiento::edificio::Estado::EnCola).map(|e| (e.prioridad, e.id)).collect();
        v.sort_by_key(|&(p, _)| std::cmp::Reverse(p));
        v
    };
    let antes = cola(&n);
    assert!(antes.len() >= 2 && antes[0].0 != antes[1].0, "{antes:?}");
    let v = n.version();
    let r = n.aplicar_en(MIN, ana("sube", Comando::MoverEnCola { asentamiento: id, edificio: antes[1].1, arriba: true }));
    assert!(r.aceptada() && r.version_tras > v, "{r:?}");
    let despues = cola(&n);
    assert_eq!((despues[0].1, despues[1].1), (antes[1].1, antes[0].1), "el segundo pasó al primer puesto");
    assert_eq!(n.estado().asentamientos[&id].version, r.version_tras, "la plaza queda tocada en esa versión");
    assert_eq!(n.aplicar_en(MIN, ana("sube2", Comando::MoverEnCola { asentamiento: id, edificio: antes[1].1, arriba: true })).resultado, Resultado::SinCambios, "ya es el primero");
}

// ───────────────────────────── 5 y 6. Ruinas ─────────────────────────────

#[test]
fn una_plaza_que_se_arruina_libera_sus_parcelas_y_nodos_y_su_evento_de_minuto_se_invalida() {
    let m = con_mundo!();
    // El primer sitio, girando alrededor del campamento 0, con un yacimiento libre en la zona (con el mundo del 2026-11-29 el de 0° no tiene ninguno).
    let (mut n, id) = (0..360)
        .step_by(15)
        .find_map(|g| {
            let mut n = nuevo(m);
            let p = sitio(&n, &m.0, 0, 50_000, g, 1, true);
            let id = fundar_en(&mut n, 0, "a", 1, p);
            (!n.candidatos_de_pueblo(id).is_empty()).then_some((n, id))
        })
        .expect("un sitio con un yacimiento en la zona");
    let pb = sitio_rico(&n, &m.0, 3, 2);
    let otra = fundar_en(&mut n, 0, "b", 2, pb);
    // Sin Leñera no hay madera para el mantenimiento: la auto-construcción pausada, una parcela por la vía de administración y un
    // pueblo de cantera marcado (toma un nodo). Los dos yacimientos quedan reclamados por la plaza condenada.
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    let parcela = n.aplicar_en(0, admin("parcela", Comando::ReclamarParcela { asentamiento: id }));
    assert!(parcela.aceptada(), "{parcela:?}");
    let candidatos = n.candidatos_de_pueblo(id);
    let nodo = candidatos.iter().find(|c| c.1 == Tipo::Cantera).unwrap_or(&candidatos[0]).0;
    assert!(n.aplicar_en(0, ana("cantera", Comando::MarcarPueblo { asentamiento: id, nodo })).aceptada());
    assert_eq!((n.estado().parcelas_ocupadas.len(), n.estado().nodos_reclamados.len()), (1, 1));
    let gen_antes = n.estado().generaciones.actual(id);
    let descartados_antes = n.eventos_descartados();

    let mut dia = 0;
    while n.economia(id).is_some() {
        dia += 1;
        assert!(dia <= 60, "debería haber caído en ruinas");
        n.avanzar_hasta(dia * DIA);
    }
    let ruinas = eventos(&n, "asentamiento.ruinas");
    assert_eq!(ruinas.len(), 1);
    assert_eq!(ruinas[0].1, vec![id]);
    assert!(ruinas[0].2[0].1 != 0, "lleva los recursos que no pudo pagar");
    // Los hechos de la cascada de la ruina siguen llegando a la Facción de la plaza, que ya no está en el estado (4H T5), y la crónica canta las ruinas.
    let hechos: Vec<&nucleo::EventoNucleo> = n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).collect();
    let de = |codigo: &str| hechos.iter().filter(|e| e.codigo == codigo).copied().collect::<Vec<_>>();
    assert_eq!(de("asentamiento.ruinas")[0].facciones, vec![1]);
    let disperso = de("bandidos.campamento_disperso");
    // Sus diez campamentos de bandidos (`porPlaza`, 2026-11-02) y los tres fundacionales (Orden_Publico §6.1) se dispersan con ella.
    let por_plaza = n.estado().reglas.economia.combate.bandidos.por_plaza as usize + 3;
    assert!(disperso.len() == por_plaza && disperso.iter().all(|d| d.facciones == vec![1] && d.dato("asentamientoArruinado") == Some(id as i64)), "sus campamentos de bandidos se dispersan: {disperso:?}");
    let derrota = de("faccion.derrotada");
    assert!(derrota.len() == 1 && derrota[0].facciones == vec![1], "{derrota:?}");
    assert_eq!(n.faccion(1).unwrap().derrota, Some(politica::faccion::Derrota::Colapso), "derrotada sin que nadie la derrotara (5C)");
    let canto = de("cronica.entrada").into_iter().find(|e| e.valores.iter().any(|(_, d)| d == &nucleo::Dato::Texto("asentamiento.ruinas".into()))).expect("la crónica canta las ruinas");
    assert!(canto.publico && canto.facciones.is_empty());

    // La plaza desapareció y liberó todo lo suyo.
    assert!(!n.estado().asentamientos.contains_key(&id));
    assert!(n.estado().parcelas_ocupadas.values().all(|&d| d != id));
    assert!(n.estado().nodos_reclamados.values().all(|&d| d != id));
    // El paso de minuto ya programado se invalidó (generación nueva) y sale descartado de la cola; la otra plaza sigue viva.
    assert!(n.estado().generaciones.actual(id) > gen_antes);
    n.avanzar_hasta(n.ahora() + 2 * MIN);
    // Entre lo descartado está ese Minuto, con otras citas que la ruina deja sin objeto (desde que el fundador entra al fundar, hay más gente dentro).
    assert!(n.eventos_descartados() > descartados_antes, "el Minuto siguiente de la plaza arruinada se descartó");
    let (eventos_antes, desde) = (n.metricas().eventos, n.ahora());
    // El plazo global de los títulos (5F) vence como mucho una vez en diez minutos.
    let titulos = n.estado().titulos_en.filter(|&x| x > desde && x <= desde + 10 * MIN).map_or(0, |_| 1);
    n.avanzar_hasta(n.ahora() + 10 * MIN);
    // Y las citas de fin de obra de la otra plaza, que con el arranque rápido (2026-10-28) acaban en minutos: una por instante con algo completado.
    let citas: std::collections::BTreeSet<i64> = ["construccion.edificio_completado", "construccion.mejora_completada"]
        .iter()
        .flat_map(|c| eventos(&n, c))
        .filter(|h| h.0 > desde && h.0 <= desde + 10 * MIN && h.1.contains(&otra))
        .map(|h| h.0)
        .collect();
    assert_eq!(n.metricas().eventos - eventos_antes, 20 + titulos + citas.len() as u64, "solo queda el reloj de la otra plaza: un paso por minuto, el de la tabla de precios y sus fines de obra");
    assert!(n.economia(otra).is_some(), "la otra plaza sigue viva");
    // Y el mundo arruinado sobrevive a serializar y recuperar.
    let bytes = n.estado().serializar();
    let e2 = Estado::deserializar(&bytes, &Reglas::default(), m.0.hash()).unwrap();
    assert_eq!(e2.hash(), n.hash_estado());
}

// ───────────────────────────── La economía en el estado (sin mundo) ─────────────────────────────

fn estado_con_una_plaza() -> Estado {
    let mut s = Estado::nuevo(Reglas::default(), "h".into(), 1, 0);
    let eco = &s.reglas.economia.datos;
    let economia = asentamiento::asentamiento::Asentamiento::fundar(eco, 0, &eco.materiales_iniciales, eco.viviendas_iniciales);
    let urbe = nucleo::urbanismo::Urbe::fundar(&s.reglas.economia, 7, 1);
    s.asentamientos.insert(1, nucleo::Asentamiento { id: 1, faccion: 1, posicion: Punto::new(1000, 2000), fundado_en: 0, radio: 6_000, parcelas: Default::default(), version: 0, economia, urbe, protegida_hasta: None, conquistada_hasta: None, ocupada_hasta: None, puerta: Default::default(), cargos: Default::default(), nombre: String::new(), capital_de: None, de_la_faccion_desde: 0, resto_tributo: 0, permite_reabastecer_aliados: false, almacen_cerrado_a_ciudadanos: false, reclutamiento_cerrado_a_ciudadanos: true, fundadores: Vec::new(), forja: nucleo::Forja::de_partida(&s.reglas.economia.militar.objetos.forja), estilo: tecnologia::estilo::Estilo::BASE });
    s
}

#[test]
fn la_economia_se_serializa_de_ida_y_vuelta_y_cualquier_campo_cambia_el_hash() {
    use asentamiento::asentamiento::Ascenso;
    use asentamiento::edificio::{Edificio, Estado as EstadoEdificio, Fuente, Mejora};
    use asentamiento::politicas::Activa;
    use asentamiento::recintos::{Mejora as MejoraDeRecinto, Recinto};
    use trazado::{Celda, CeldaMuro, ClaseCelda};
    // Un recinto de cuatro celdas, a medio levantar y con una mejora en curso; cada variante cambia un solo campo.
    fn anillo(f: fn(&mut Recinto)) -> Recinto {
        let celdas = [(ClaseCelda::Puerta, 0), (ClaseCelda::Muro, 1), (ClaseCelda::Torre, 2), (ClaseCelda::Muro, 3)].map(|(clase, col)| CeldaMuro { celda: Celda::new(col, -7), clase });
        let mut r = Recinto { id: 1, nivel: 1, celdas: celdas.to_vec(), red_de_puertas: vec![trazado::CeldaDeRed { celda: Celda::new(3, -2), camino: true }], tras_pieza: 11, avance: 3, mejora: Some(MejoraDeRecinto { nivel: 2, avance: 0 }), siguiente_celda_en: Some(31), comprometido_en: 5, completado_en: Some(9) };
        f(&mut r);
        r
    }
    let reglas = Reglas::default();
    let base = estado_con_una_plaza();
    let bytes = base.serializar();
    let vuelta = Estado::deserializar(&bytes, &reglas, "h").unwrap();
    assert_eq!(vuelta.serializar(), bytes, "serializar → deserializar → serializar es idéntico");
    assert_eq!(vuelta.asentamientos, base.asentamientos);
    // Una economía rica de verdad (todos los campos en uso) también da la vuelta.
    let mut rica = Estado::deserializar(&bytes, &reglas, "h").unwrap();
    {
        let a = rica.asentamientos.get_mut(&1).unwrap();
        a.parcelas.insert(4);
        let e = &mut a.economia;
        let mut ed = Edificio::nuevo(40, Tipo::Lenera, EstadoEdificio::EnConstruccion);
        ed.completa_en = Some(123_456);
        ed.fuente = Some(Fuente::Parcela(8));
        ed.mejora = Some(Mejora { nivel_objetivo: 2, completa_en: 99 });
        e.edificios.push(ed);
        e.politicas = asentamiento::Politicas::desde_activas(vec![Activa { id: "aranceles".into(), cargo: Cargo::Tesorero, expira_en: 777 }]);
        e.ascenso = Some(Ascenso { nivel_objetivo: 2, iniciado_en: 5, completa_en: 6 });
        e.recetas_pausadas = vec![Recurso::Cuero, Recurso::ArmaBronce];
        e.consumo_pausado = vec![Recurso::Carne, Recurso::Vino];
        e.reserva_manual[3] = 42;
        (e.poblacion.restos, e.poblacion.recuperando) = ([250, -400, 999], true);
        e.recintos = vec![anillo(|_| {}), anillo(|r| (r.id, r.nivel, r.avance, r.mejora, r.completado_en) = (2, 2, 1, None, None))];
        a.urbe.set_recintos(asentamiento::recintos::proyeccion(&a.economia.recintos));
        (a.forja.neutrales.abierta, a.forja.enemigos.recargo_pct, a.forja.fondo) = (true, 500, 1_750);
    }
    rica.yacimientos.insert(3, nucleo::economia::StockNodo { stock: 5, vacio_desde: Some(77) });
    let rb = rica.serializar();
    let rica2 = Estado::deserializar(&rb, &reglas, "h").unwrap();
    assert_eq!(rica2.serializar(), rb);
    assert_eq!(rica2.asentamientos, rica.asentamientos);
    assert_eq!(rica2.yacimientos, rica.yacimientos);

    // Cada campo de la economía (y del stock) cambia el hash.
    type Cambio = (&'static str, Box<dyn Fn(&mut Estado)>);
    let eco = |f: fn(&mut asentamiento::asentamiento::Asentamiento)| -> Box<dyn Fn(&mut Estado)> { Box::new(move |s| f(&mut s.asentamientos.get_mut(&1).unwrap().economia)) };
    let cambios: Vec<Cambio> = vec![
        ("fundado_en", eco(|e| e.fundado_en += 1)),
        ("nivel", eco(|e| e.nivel += 1)),
        ("medidor.valor", eco(|e| e.medidor.valor -= 1)),
        ("medidor.racha", eco(|e| e.medidor.racha += 1)),
        ("medidor.nivel_actual", eco(|e| e.medidor.nivel_actual += 1)),
        ("poblacion.pesants", eco(|e| e.poblacion.pesants += 1)),
        ("poblacion.artesanos", eco(|e| e.poblacion.artesanos += 1)),
        ("poblacion.nobleza", eco(|e| e.poblacion.nobleza += 1)),
        ("poblacion.resto_pesants", eco(|e| e.poblacion.restos[0] += 1)),
        ("poblacion.resto_artesanos", eco(|e| e.poblacion.restos[1] += 1)),
        ("poblacion.resto_nobleza", eco(|e| e.poblacion.restos[2] += 1)),
        ("poblacion.recuperando", eco(|e| e.poblacion.recuperando = true)),
        ("poblacion.nutricion", eco(|e| e.poblacion.nutricion -= 1)),
        ("almacen.cantidad", eco(|e| e.almacen.poner(Recurso::Hierro, 1_000))),
        ("almacen.resto", eco(|e| {
            e.almacen.producir(Recurso::Hierro, 1);
        })),
        ("almacen.capacidad", eco(|e| e.almacen.ampliar(Recurso::Hierro, 1))),
        ("politicas", eco(|e| e.politicas = asentamiento::Politicas::desde_activas(vec![Activa { id: "x".into(), cargo: Cargo::General, expira_en: 1 }]))),
        ("edificio.estado", eco(|e| e.edificios[1].estado = EstadoEdificio::EnCola)),
        ("edificio.completa_en", eco(|e| e.edificios[1].completa_en = Some(5))),
        ("edificio.prioridad", eco(|e| e.edificios[1].prioridad += 1)),
        ("edificio.nivel_interno", eco(|e| e.edificios[1].nivel_interno += 1)),
        ("edificio.mejora", eco(|e| e.edificios[1].mejora = Some(Mejora { nivel_objetivo: 2, completa_en: 1 }))),
        ("edificio.mejora_en_cola", eco(|e| e.edificios[1].mejora_en_cola = true)),
        ("edificio.danado", eco(|e| e.edificios[1].danado = true)),
        ("edificio.fuente", eco(|e| e.edificios[1].fuente = Some(Fuente::Parcela(2)))),
        ("edificio.pausado_por_almacen", eco(|e| e.edificios[1].pausado_por_almacen = true)),
        ("edificio.tipo", eco(|e| e.edificios[1].tipo = Tipo::Almacen)),
        ("edificio.nuevo", eco(|e| e.edificios.push(Edificio::nuevo(77, Tipo::Granja, EstadoEdificio::EnCola)))),
        ("siguiente_edificio", eco(|e| e.siguiente_edificio += 1)),
        ("ascenso", eco(|e| e.ascenso = Some(Ascenso { nivel_objetivo: 2, iniciado_en: 1, completa_en: 2 }))),
        ("recetas_pausadas", eco(|e| e.recetas_pausadas.push(Recurso::Cuero))),
        ("consumo_pausado", eco(|e| e.consumo_pausado.push(Recurso::Pan))),
        ("auto_pausada", eco(|e| e.auto_pausada = true)),
        ("reserva_manual", eco(|e| e.reserva_manual[7] = 1)),
        ("ocupado", eco(|e| e.ocupado = true)),
        ("completados_pendientes", eco(|e| e.completados_pendientes += 1)),
        ("destruido", eco(|e| e.destruido = true)),
        ("ultimo_minuto", eco(|e| e.ultimo_minuto += 1)),
        ("recintos.nuevo", eco(|e| e.recintos.push(anillo(|_| {})))),
        ("recintos.id", eco(|e| e.recintos.push(anillo(|r| r.id = 2)))),
        ("recintos.nivel", eco(|e| e.recintos.push(anillo(|r| r.nivel = 2)))),
        ("recintos.celda", eco(|e| e.recintos.push(anillo(|r| r.celdas[1].celda.col += 1)))),
        ("recintos.clase", eco(|e| e.recintos.push(anillo(|r| r.celdas[1].clase = ClaseCelda::Torre)))),
        ("recintos.avance", eco(|e| e.recintos.push(anillo(|r| r.avance = 2)))),
        ("recintos.mejora", eco(|e| e.recintos.push(anillo(|r| r.mejora = None)))),
        ("recintos.mejora.avance", eco(|e| e.recintos.push(anillo(|r| r.mejora = Some(MejoraDeRecinto { nivel: 2, avance: 1 }))))),
        ("recintos.siguiente_celda_en", eco(|e| e.recintos.push(anillo(|r| r.siguiente_celda_en = None)))),
        ("recintos.comprometido_en", eco(|e| e.recintos.push(anillo(|r| r.comprometido_en = 6)))),
        ("recintos.completado_en", eco(|e| e.recintos.push(anillo(|r| r.completado_en = None)))),
        ("yacimientos", Box::new(|s| {
            s.yacimientos.insert(0, nucleo::economia::StockNodo { stock: 1, vacio_desde: None });
        })),
        ("forja.abierta", Box::new(|s| s.asentamientos.get_mut(&1).unwrap().forja.aliados.abierta = true)),
        ("forja.recargo", Box::new(|s| s.asentamientos.get_mut(&1).unwrap().forja.enemigos.recargo_pct = 200)),
        ("forja.fondo", Box::new(|s| s.asentamientos.get_mut(&1).unwrap().forja.fondo = 100)),
    ];
    let h0 = base.hash();
    let mut vistos = std::collections::HashSet::from([h0]);
    for (nombre, f) in cambios {
        let mut s = Estado::deserializar(&bytes, &reglas, "h").unwrap();
        f(&mut s);
        assert!(vistos.insert(s.hash()), "el hash no cambió (o coincidió con otro cambio) al tocar {nombre}");
    }
}

#[test]
fn las_fotos_se_niegan_con_otras_reglas_de_economia() {
    let base = estado_con_una_plaza();
    let bytes = base.serializar();
    let mut otras = Reglas::default();
    // Las reglas se identifican por el documento del que salen: una huella distinta se rechaza.
    let mut sucias = bytes.clone();
    let huella = otras.economia.huella().as_bytes().to_vec();
    let pos = sucias.windows(huella.len()).position(|w| w == &huella[..]).expect("la foto lleva la huella");
    sucias[pos] = if sucias[pos] == b'0' { b'1' } else { b'0' };
    assert!(Estado::deserializar(&sucias, &otras, "h").is_err());
    otras.viveres_bajos_pct += 1;
    assert!(Estado::deserializar(&bytes, &otras, "h").is_err());
}

// ───────────────────────────── Rendimiento ─────────────────────────────

/// Funda hasta `plazas` plazas (una Facción cada una) en una rejilla de 31 u; devuelve cuántas se fundaron.
fn poblar(n: &mut Nucleo, m: &Mundo, plazas: usize) -> usize {
    let (ancho, alto) = m.tamano();
    let paso = 31_000;
    let mut fundadas = 0;
    'fuera: for y in (paso..alto).step_by(paso as usize) {
        for x in (paso..ancho).step_by(paso as usize) {
            let faccion = fundadas as u32 + 1;
            let e = n.crear_ejercito(0, "ana", faccion, Punto::new(x, y), 500, 100_000).unwrap();
            n.aplicar_en(0, admin(&format!("c{x}-{y}"), Comando::DarCaravanaFundacion { ejercito: e }));
            if n.aplicar_en(0, ana(&format!("f{x}-{y}"), Comando::Fundar { ejercito: e })).aceptada() {
                fundadas += 1;
                if fundadas == plazas {
                    break 'fuera;
                }
            }
        }
    }
    fundadas
}

/// Mide el coste de un paso de minuto con muchas plazas. En `cargo test` corre pequeño; el de 1.000 plazas × 3 días es
/// `cargo test --release -p nucleo --test asentamientos rendimiento -- --ignored --nocapture` (con y sin sesiones: el paso de minuto cuesta lo mismo y deja la misma versión).
fn medir(plazas: usize, dias: i64, con_sesiones: bool) {
    let m = con_mundo!();
    let mut n = nuevo(m);
    if con_sesiones {
        // Como con un actor de sesiones delante: el núcleo lleva las pertenencias, pero el paso de minuto no marca nada (el interior tiene su propia secuencia).
        n.seguir_pertenencias();
    }
    let fundadas = poblar(&mut n, &m.0, plazas);
    assert!(fundadas >= plazas.min(30), "se fundaron {fundadas}");
    let (e0, t0) = (n.metricas().eventos, std::time::Instant::now());
    n.avanzar_hasta(dias * DIA);
    let (pasos, pared) = (n.metricas().eventos - e0, t0.elapsed());
    let vivas = n.estado().asentamientos.len();
    println!("{fundadas} plazas, {dias} días: {pasos} pasos en {:.2} s = {:.1} µs por paso; {vivas} siguen vivas; versión {}", pared.as_secs_f64(), pared.as_secs_f64() * 1e6 / pasos as f64, n.version());
    assert!(pasos >= (vivas as u64) * (dias as u64 * 1440).saturating_sub(1) / 2);
}

#[test]
fn rendimiento_de_muchas_plazas_pequeno() {
    medir(30, 1, false);
}

#[test]
#[ignore = "mide 1.000 plazas × 3 días; en release"]
fn rendimiento_de_mil_plazas_tres_dias() {
    medir(1_000, 3, false);
}

#[test]
#[ignore = "mide 1.000 plazas × 3 días con sesiones; en release"]
fn rendimiento_de_mil_plazas_tres_dias_con_sesiones() {
    medir(1_000, 3, true);
}


// ───────────────────── Economía por minuto con fines exactos (2026-10-22) ─────────────────────

/// Los instantes de las citas de fin (obra, mejora, ascenso) y de caducidad de política que siguen vigentes en la cola de la plaza, sin repetidos.
fn citas_de_la_plaza(n: &Nucleo, id: u64) -> (Vec<Instante>, Vec<Instante>) {
    let e = n.estado();
    let vigentes: Vec<_> = e.cola.volcar().into_iter().filter(|ev| ev.clave.entidad == id && e.generaciones.es_vigente(ev.clave)).collect();
    let de = |carga: nucleo::Carga| {
        let mut v: Vec<Instante> = vigentes.iter().filter(|ev| ev.carga == carga).map(|ev| ev.instante).collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    (de(nucleo::Carga::FinDeObras), de(nucleo::Carga::CaducaPolitica))
}

/// Invariante: todo lo que está en curso (obra, mejora, ascenso, política) y aún no vencido tiene su cita en la cola, y no hay citas sin nada que cumplir.
fn las_citas_cuadran(n: &Nucleo, id: u64) {
    let ahora = n.ahora();
    let eco = n.economia(id).unwrap();
    let mut fines: Vec<Instante> = eco.edificios.iter().filter_map(|e| e.completa_en.filter(|_| e.estado == asentamiento::edificio::Estado::EnConstruccion)).collect();
    fines.extend(eco.edificios.iter().filter_map(|e| e.mejora.map(|m| m.completa_en)));
    fines.extend(eco.ascenso.map(|a| a.completa_en));
    fines.retain(|&f| f > ahora);
    fines.sort_unstable();
    fines.dedup();
    let mut caducan: Vec<Instante> = eco.politicas.activas().iter().map(|p| p.expira_en).filter(|&f| f > ahora).collect();
    caducan.sort_unstable();
    caducan.dedup();
    assert_eq!(citas_de_la_plaza(n, id), (fines, caducan), "citas de la plaza en {ahora}");
}

/// Una plaza que no construye ni mejora por su cuenta (auto-construcción pausada y una reserva manual al máximo, que bloquea las mejoras
/// automáticas), con recursos de sobra para lo que se encargue a mano, fundada en una fase que no es múltiplo de minuto.
fn plaza_quieta(m: &M, fundada: Instante) -> (Nucleo, u64) {
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, fundada, "a", 1, p);
    assert!(n.aplicar_en(fundada, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    for (recurso, cantidad) in [(Recurso::Madera, 300_000), (Recurso::Piedra, 300_000)] {
        assert!(n.aplicar_en(fundada, admin(&format!("dar-{recurso:?}"), Comando::DarRecursos { asentamiento: id, recurso, cantidad })).aceptada());
        assert!(n.aplicar_en(fundada, ana(&format!("res-{recurso:?}"), Comando::CalibrarReserva { asentamiento: id, recurso, valor: 999_000 })).aceptada());
    }
    (n, id)
}

fn dato(d: &[(&str, i64)], k: &str) -> Option<i64> {
    d.iter().find(|(c, _)| *c == k).map(|&(_, v)| v)
}

fn minutos_de(n: &Nucleo, tipo: Tipo) -> i64 {
    n.estado().reglas.economia.datos.catalogo.tipo(tipo).tiempo_minutos
}

#[test]
fn una_obra_encargada_a_mano_arranca_al_clic_y_acaba_en_su_milisegundo_agrandando_la_zona() {
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 90_123);
    let clic = 10 * MIN + 777;
    n.avanzar_hasta(clic);
    let r = n.aplicar_en(clic, ana("v", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda }));
    assert!(r.aceptada(), "{r:?}");
    let v = r.creadas[0] as u32;
    let fin = clic + minutos_de(&n, Tipo::Vivienda) * MIN;
    // Arranca en el instante de la orden, no en el paso de minuto siguiente.
    let e = n.economia(id).unwrap().edificio(v).unwrap();
    assert_eq!((e.estado, e.completa_en), (asentamiento::edificio::Estado::EnConstruccion, Some(fin)));
    let iniciadas = eventos(&n, "construccion.obra_iniciada");
    assert_eq!(iniciadas.iter().map(|(en, _, d)| (*en, dato(d, "edificio"), dato(d, "completaEn"))).collect::<Vec<_>>(), vec![(clic, Some(v as i64), Some(fin))]);
    las_citas_cuadran(&n, id);
    assert_eq!(citas_de_la_plaza(&n, id).0, vec![fin], "una cita de fin, a su instante");

    // Un milisegundo antes sigue en obra; en su milisegundo está activa y la zona ya creció.
    let radio = n.radio_zona(id).unwrap();
    n.avanzar_hasta(fin - 1);
    assert_eq!(n.economia(id).unwrap().edificio(v).unwrap().estado, asentamiento::edificio::Estado::EnConstruccion);
    assert_eq!((n.radio_zona(id).unwrap(), eventos(&n, "construccion.edificio_completado").len()), (radio, 0));
    n.avanzar_hasta(fin);
    assert!(n.economia(id).unwrap().edificio(v).unwrap().activo());
    let hechas = eventos(&n, "construccion.edificio_completado");
    assert_eq!(hechas.iter().map(|(en, _, d)| (*en, dato(d, "edificio"))).collect::<Vec<_>>(), vec![(fin, Some(v as i64))], "completado en su milisegundo");
    assert_eq!(n.radio_zona(id).unwrap(), radio + n.estado().reglas.territorio.crecimiento_por_edificio, "la zona crece en ese mismo instante");
    las_citas_cuadran(&n, id);
    assert_eq!(citas_de_la_plaza(&n, id).0, Vec::<Instante>::new(), "la cita se cumplió y no queda ninguna recurrente");
}

#[test]
fn la_cuadrilla_liberada_arranca_la_siguiente_obra_de_la_cola_en_ese_mismo_instante() {
    use asentamiento::edificio::Estado as E;
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 0);
    let clic = 3 * MIN + 41;
    n.avanzar_hasta(clic);
    // Dos cuadrillas: las dos primeras viviendas arrancan al clic y la tercera espera en la cola.
    let ids: Vec<u32> = (0..3).map(|k| n.aplicar_en(clic, ana(&format!("v{k}"), Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda })).creadas[0] as u32).collect();
    let fin = clic + minutos_de(&n, Tipo::Vivienda) * MIN;
    let estado = |n: &Nucleo, i: u32| n.economia(id).unwrap().edificio(i).unwrap().estado;
    assert_eq!((estado(&n, ids[0]), estado(&n, ids[1]), estado(&n, ids[2])), (E::EnConstruccion, E::EnConstruccion, E::EnCola));
    las_citas_cuadran(&n, id);
    n.avanzar_hasta(fin - 1);
    assert_eq!(estado(&n, ids[2]), E::EnCola, "mientras haya obras en curso la cola espera");
    n.avanzar_hasta(fin);
    assert_eq!((estado(&n, ids[0]), estado(&n, ids[1])), (E::Activo, E::Activo));
    let e3 = n.economia(id).unwrap().edificio(ids[2]).unwrap();
    assert_eq!((e3.estado, e3.completa_en), (E::EnConstruccion, Some(fin + minutos_de(&n, Tipo::Vivienda) * MIN)), "la tercera arranca en el milisegundo en que se libera la cuadrilla");
    let iniciada = eventos(&n, "construccion.obra_iniciada").into_iter().find(|(_, _, d)| dato(d, "edificio") == Some(ids[2] as i64)).expect("arrancó");
    assert_eq!(iniciada.0, fin);
    las_citas_cuadran(&n, id);
    let fin3 = e3.completa_en.unwrap();
    assert_eq!(citas_de_la_plaza(&n, id).0, vec![fin3], "y tiene su propia cita");
    n.avanzar_hasta(fin3);
    assert!(n.economia(id).unwrap().edificio(ids[2]).unwrap().activo());
}

#[test]
fn una_mejora_y_una_politica_acaban_en_su_milisegundo() {
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 0);
    // La Granja ya no sube de nivel (2026-11-11): se mejora un Granero, que se levanta antes y cuyo nivel 2 pide la plaza en el 2 (y madera y piedra de
    // sobra para el mantenimiento de esas horas).
    assert!(n.aplicar_en(0, admin("nivel", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 2 })).aceptada());
    for (recurso, cantidad) in [(Recurso::Madera, 3_000_000), (Recurso::Piedra, 3_000_000)] {
        assert!(n.aplicar_en(0, admin(&format!("mas-{recurso:?}"), Comando::DarRecursos { asentamiento: id, recurso, cantidad })).aceptada());
    }
    let r = n.aplicar_en(0, ana("granero", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Granero }));
    assert!(r.aceptada(), "{r:?}");
    let granja = r.creadas[0] as u32;
    let listo = n.economia(id).unwrap().edificio(granja).unwrap().completa_en.expect("en obra");
    let clic = listo + 5 * MIN + 903;
    n.avanzar_hasta(clic);
    assert!(n.economia(id).unwrap().edificio(granja).unwrap().activo());
    let r = n.aplicar_en(clic, ana("mej", Comando::MejorarEdificio { asentamiento: id, edificio: granja }));
    assert!(r.aceptada(), "{r:?}");
    let r = n.aplicar_en(clic + 7, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "aranceles".into(), cargo: Cargo::Tesorero }));
    assert!(r.aceptada(), "{r:?}");
    let eco = n.economia(id).unwrap();
    let fin_mejora = eco.edificio(granja).unwrap().mejora.expect("mejorando").completa_en;
    let expira = eco.politicas.activas()[0].expira_en;
    assert_eq!(expira, clic + 7 + 150 * MIN);
    let promesa = eventos(&n, "construccion.mejora_iniciada");
    assert_eq!(promesa.iter().map(|(en, _, d)| (*en, dato(d, "completaEn"))).collect::<Vec<_>>(), vec![(clic, Some(fin_mejora))]);
    las_citas_cuadran(&n, id);
    assert_eq!(citas_de_la_plaza(&n, id), (vec![fin_mejora], vec![expira]));

    // La mejora (40 min, la del Granero) acaba antes que la política caduca (150 min).
    n.avanzar_hasta(fin_mejora - 1);
    assert_eq!(n.economia(id).unwrap().edificio(granja).unwrap().nivel_interno, 1);
    n.avanzar_hasta(fin_mejora);
    assert_eq!(n.economia(id).unwrap().edificio(granja).unwrap().nivel_interno, 2);
    assert_eq!(eventos(&n, "construccion.mejora_completada").iter().map(|(en, ..)| *en).collect::<Vec<_>>(), vec![fin_mejora]);
    assert_eq!(n.economia(id).unwrap().edificios.iter().filter(|e| e.ocupa_cuadrilla()).count(), 0, "la cuadrilla queda libre");
    las_citas_cuadran(&n, id);

    n.avanzar_hasta(expira - 1);
    assert_eq!(n.economia(id).unwrap().politicas.activas().len(), 1);
    n.avanzar_hasta(expira);
    assert!(n.economia(id).unwrap().politicas.activas().is_empty());
    assert_eq!(eventos(&n, "politica.expirada").iter().map(|(en, ..)| *en).collect::<Vec<_>>(), vec![expira]);
    las_citas_cuadran(&n, id);
}

#[test]
fn una_ruina_descarta_las_citas_de_la_plaza() {
    let m = con_mundo!();
    // Primera pasada: cuándo cae en ruinas una plaza sin Leñera (sin madera no paga el mantenimiento) y sin construir nada.
    let preparar = || {
        let mut n = nuevo(m);
        let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
        let id = fundar_en(&mut n, 0, "a", 1, p);
        assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
        (n, id)
    };
    let (mut n, id) = preparar();
    let mut dia = 0;
    while n.economia(id).is_some() {
        dia += 1;
        assert!(dia <= 60, "debería haber caído en ruinas");
        n.avanzar_hasta(dia * DIA);
    }
    let caida = eventos(&n, "asentamiento.ruinas")[0].0;

    // Segunda pasada, idéntica: a dos minutos de la caída se activa una política (cuesta nada y dura 150 min), que no llega a caducar.
    let (mut n, id) = preparar();
    let clic = caida - 2 * MIN;
    n.avanzar_hasta(clic);
    assert!(n.economia(id).is_some(), "todavía en pie");
    let r = n.aplicar_en(clic, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "aranceles".into(), cargo: Cargo::Tesorero }));
    assert!(r.aceptada(), "{r:?}");
    let expira = clic + 150 * MIN;
    las_citas_cuadran(&n, id);
    assert_eq!(citas_de_la_plaza(&n, id).1, vec![expira]);
    let descartados = n.eventos_descartados();
    n.avanzar_hasta(expira + 2 * MIN);
    assert!(n.economia(id).is_none(), "la plaza cayó en ruinas con la política vigente");
    assert!(eventos(&n, "politica.expirada").is_empty(), "la política de una plaza arruinada no caduca");
    assert_eq!(citas_de_la_plaza(&n, id), (vec![], vec![]), "la generación nueva invalida las citas");
    assert!(n.eventos_descartados() >= descartados + 2, "se descartaron el paso de minuto y la cita de caducidad");
}

#[test]
fn la_foto_a_mitad_de_obra_conserva_las_citas_y_recuperar_no_cambia_el_mundo() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    // Las mismas órdenes en instantes que no son de minuto: dos obras, una en cola y una política en curso en el momento de la foto.
    let arrancar = |n: &mut Nucleo| {
        let p = sitio(n, &m.0, 0, 50_000, 0, 1, true);
        let id = fundar_en(n, 0, "a", 1, p);
        assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
        n.avanzar_hasta(4 * MIN + 55);
        for (recurso, cantidad) in [(Recurso::Madera, 300_000), (Recurso::Piedra, 300_000)] {
            n.aplicar_en(4 * MIN + 55, admin(&format!("dar-{recurso:?}"), Comando::DarRecursos { asentamiento: id, recurso, cantidad }));
        }
        for k in 0..3 {
            assert!(n.aplicar_en(4 * MIN + 55, ana(&format!("v{k}"), Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda })).aceptada());
        }
        assert!(n.aplicar_en(4 * MIN + 56, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "aranceles".into(), cargo: Cargo::Tesorero })).aceptada());
        id
    };
    let sin_parar = {
        let mut n = Nucleo::nuevo(con(ajustes.clone()));
        let id = arrancar(&mut n);
        n.avanzar_hasta(DIA);
        (n.hash_estado(), n.economia(id).unwrap().edificios.len())
    };
    let (id, a_mitad, citas) = {
        let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let id = arrancar(&mut n);
        // A mitad de la tercera Vivienda: las dos primeras toman las dos cuadrillas a la vez (con la auto-construcción apagada no hay mejora automática que ocupe una).
        n.avanzar_hasta(20 * MIN + 17);
        las_citas_cuadran(&n, id);
        let citas = citas_de_la_plaza(&n, id);
        assert!(!citas.0.is_empty() && !citas.1.is_empty(), "obras y política en curso: {citas:?}");
        n.foto_ahora();
        n.apagar().unwrap();
        (id, n.hash_estado(), citas)
    };
    let mut n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo");
    assert_eq!(citas_de_la_plaza(&n, id), citas, "las citas de fin vuelven con la foto");
    las_citas_cuadran(&n, id);
    n.avanzar_hasta(DIA);
    assert_eq!((n.hash_estado(), n.economia(id).unwrap().edificios.len()), sin_parar, "recuperar a mitad de obra no cambia el mundo");
    n.apagar().unwrap();
}

#[test]
fn con_ordenes_fuera_de_minuto_el_modo_normal_el_acelerado_y_a_trozos_dan_el_mismo_mundo() {
    let m = con_mundo!();
    let correr = |avanzar: &dyn Fn(&mut Nucleo, Instante)| {
        let mut n = Nucleo::nuevo(arranque(m, 5));
        let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
        let id = fundar_en(&mut n, 31_000, "a", 1, p);
        for hora in 1..=2 * 24 {
            let t = hora * HORA + 13_579; // nunca coincide con un paso de minuto de la plaza
            avanzar(&mut n, t);
            n.aplicar_en(t, ana(&format!("asc-{hora}"), Comando::SolicitarAscenso { asentamiento: id }));
            if hora % 3 == 0 {
                n.aplicar_en(t + 9, ana(&format!("viv-{hora}"), Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda }));
            }
            if hora == 5 {
                n.aplicar_en(t + 11, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "aranceles".into(), cargo: Cargo::Tesorero }));
            }
        }
        avanzar(&mut n, 2 * DIA + 2 * HORA);
        n.avanzar_hasta(2 * DIA + 3 * HORA);
        (n.hash_estado(), eventos(&n, "construccion.edificio_completado").len(), eventos(&n, "construccion.obra_iniciada").len())
    };
    let normal = correr(&|n, t| n.avanzar_hasta(t));
    assert!(normal.1 > 3 && normal.2 > 3, "hubo obras: {normal:?}");
    assert_eq!(normal, correr(&|n, t| n.avanzar_hasta(t)), "repetible");
    assert_eq!(normal, correr(&|_, _| {}), "acelerado de un golpe: solo avanza lo que pide cada orden al entrar");
    let a_trozos = correr(&|n, t| {
        let ahora = n.ahora();
        for s in 1..=7 {
            n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 49);
        }
    });
    assert_eq!(normal, a_trozos);
}

#[test]
fn las_citas_de_fin_viajan_en_la_foto_y_cambian_el_hash() {
    use nucleo::Carga;
    let reglas = Reglas::default();
    let base = estado_con_una_plaza();
    let bytes = base.serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let con = |carga: Carga, prioridad: u8, en: Instante| {
        let mut s = Estado::deserializar(&bytes, &reglas, "h").unwrap();
        let clave = s.generaciones.clave(1);
        s.cola.programar(en, prioridad, clave, carga);
        s
    };
    let (fin, caduca, fin2) = (con(Carga::FinDeObras, nucleo::PRIO_FIN_DE_OBRAS, 5_000), con(Carga::CaducaPolitica, nucleo::PRIO_CADUCA_POLITICA, 5_000), con(Carga::FinDeObras, nucleo::PRIO_FIN_DE_OBRAS, 5_001));
    let hashes = [base.hash(), fin.hash(), caduca.hash(), fin2.hash()];
    assert!(hashes.iter().collect::<std::collections::HashSet<_>>().len() == 4, "cada cita y cada instante cambian el hash");
    for s in [&fin, &caduca] {
        let b = s.serializar();
        let vuelta = Estado::deserializar(&b, &reglas, "h").unwrap();
        assert_eq!(vuelta.serializar(), b);
        assert_eq!(vuelta.cola.volcar().iter().filter(|e| matches!(e.carga, Carga::FinDeObras | Carga::CaducaPolitica)).count(), 1);
    }
}


// ───────────────────── El interior de la plaza para las sesiones (4H T3c) ─────────────────────

#[test]
fn el_paso_de_minuto_guarda_su_tendencia_y_no_sube_la_version_con_o_sin_sesiones() {
    let m = con_mundo!();
    let mut n = nuevo(m);
    let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
    let id = fundar_en(&mut n, 0, "a", 1, p);
    assert!(n.aplicar_en(0, admin("pausa", Comando::AlternarAutoConstruccion { asentamiento: id, pausada: true })).aceptada());
    n.avanzar_hasta(5 * MIN);
    let estado = |n: &Nucleo| {
        let e = n.economia(id).unwrap();
        let (a, b, c) = e.poblacion.enteros();
        (asentamiento::recurso::TODOS.map(|r| e.almacen.disponible(r)), [a, b, c])
    };

    // Sin sesiones: el paso guarda lo que cambió cada recurso (lo exacto, con su resto oculto: C3b) y cada clase de la población, y no sube la versión.
    let ((almacen, poblacion), v0) = (estado(&n), n.version());
    n.avanzar_hasta(6 * MIN);
    let ((almacen2, poblacion2), t) = (estado(&n), n.estado().asentamientos[&id].economia.tendencia);
    assert!((0..29).all(|i| t.almacen[i] == almacen2[i] - almacen[i]) && (0..3).all(|i| t.poblacion[i] == poblacion2[i] - poblacion[i]), "la tendencia es el neto del último paso: {t:?}");
    assert!(t.almacen.iter().any(|&x| x != 0), "algo cambia en un minuto: la granja produce y la población come");
    assert_eq!(n.version(), v0, "sin sesiones el paso de minuto no cierra versión");
    // Lo producido y lo consumido van por separado (mecánica 60): del trigo, la Granja y la comida; su diferencia es el neto. Sin guarnición, en todos los recursos.
    let trigo = asentamiento::Recurso::Trigo.indice();
    assert!(t.producido[trigo] > 0 && t.consumido[trigo] > 0, "la Granja produce trigo y la población lo come: {t:?}");
    assert!((0..29).all(|i| t.producido[i] - t.consumido[i] == t.almacen[i]), "producido − consumido = neto: {t:?}");
    let interior = nucleo::proyeccion::interior::asentamiento(&n, id).unwrap();
    let e = &interior.almacen["trigo"];
    assert_eq!((e.producido_por_minuto, e.consumido_por_minuto, e.cantidad.as_ref().unwrap().por_minuto), (t.producido[trigo], t.consumido[trigo], t.almacen[trigo]), "el interior los lleva");
    assert!((0..29).all(|i| t.produccion[i] >= t.producido[i]), "la producción cuenta lo que entró y lo que no cupo: {t:?}");
    assert_eq!(e.produccion_por_minuto, t.produccion[trigo], "el interior la lleva");

    // La tendencia viaja en la foto y se rechaza la del formato anterior (que no la traía).
    let bytes = n.estado().serializar();
    let reglas = Reglas::default();
    let vuelta = Estado::deserializar(&bytes, &reglas, &m.0.hash().to_string()).expect("la foto vuelve");
    assert_eq!(vuelta.asentamientos[&id].economia.tendencia.produccion, [0; asentamiento::recurso::N], "la producción quepa o no, no viaja en la foto");
    assert_eq!(vuelta.asentamientos[&id].economia.tendencia, t, "y no cuenta en la igualdad");
    assert_eq!(vuelta.serializar(), bytes);

    // Con sesiones, igual (decisión del autor 2026-10-23): el paso de minuto no marca el interior ni sube la versión, y la secuencia propia de la plaza (`version_interior`) avanza de uno en uno,
    // los mismos pasos con sesiones que sin ellas.
    assert_eq!(n.version_interior(id), Some(6), "seis pasos de minuto desde la fundación en el instante 0");
    n.seguir_pertenencias();
    let v1 = n.version();
    n.avanzar_hasta(7 * MIN);
    assert_eq!(n.version(), v1, "con sesiones el paso de minuto tampoco cierra versión");
    assert_eq!(n.version_interior(id), Some(7));
    n.avanzar_hasta(9 * MIN + 59_999);
    assert_eq!(n.version_interior(id), Some(9), "los pasos de los minutos 8 y 9; el décimo aún no llegó");
    assert_eq!(n.version_interior(id + 1000), None, "una plaza que no existe no tiene secuencia");
    let (almacen3, tendencia3) = (estado(&n).0, n.estado().asentamientos[&id].economia.tendencia);
    assert_ne!(almacen3, almacen2);
    assert!(tendencia3.almacen.iter().any(|&x| x != 0), "la tendencia es la del último paso");
}

// ───────────────────── Economía entera (C3b, 2026-10-24) ─────────────────────

#[test]
fn el_almacen_va_en_unidades_enteras_y_la_foto_conserva_el_resto_oculto() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 11) };
    let almacen = |n: &Nucleo, id: u64| {
        let (c, k, r) = n.economia(id).unwrap().almacen.partes();
        (*c, *k, *r)
    };
    let (id, a_mitad, partes) = {
        let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let p = sitio(&n, &m.0, 0, 50_000, 0, 1, true);
        let id = fundar_en(&mut n, 0, "a", 1, p);
        n.avanzar_hasta(3 * HORA + 17 * MIN);
        let (cantidad, _, resto) = almacen(&n, id);
        assert!(cantidad.iter().all(|c| c % 1_000 == 0), "lo visible va en unidades enteras: {cantidad:?}");
        assert!(resto.iter().all(|r| (-999..1_000).contains(r)), "el resto oculto está en (−1000, 1000): {resto:?}");
        assert!(resto.iter().any(|&r| r != 0), "con la comida, la recaudación y el mantenimiento algún resto queda a medias: {resto:?}");
        assert!(n.fracciones_almacenadas().is_empty());
        n.foto_ahora();
        n.apagar().unwrap();
        (id, n.hash_estado(), almacen(&n, id))
    };
    let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!((n.hash_estado(), almacen(&n, id)), (a_mitad, partes), "la foto trae cantidades, capacidades y restos");
    // Seguir desde la foto o sin haber parado da lo mismo: el resto oculto entra en el hash y en la foto.
    n.avanzar_hasta(9 * HORA);
    let sin_parar = {
        let mut s = Nucleo::nuevo(con(ajustes));
        let p = sitio(&s, &m.0, 0, 50_000, 0, 1, true);
        fundar_en(&mut s, 0, "a", 1, p);
        s.avanzar_hasta(9 * HORA);
        s.hash_estado()
    };
    assert_eq!(n.hash_estado(), sin_parar);
    n.apagar().unwrap();
}

#[test]
fn la_faccion_lleva_su_cap_y_sus_cupos_de_nivel_con_lo_ocupado_y_el_nivel_4_tiene_cupo() {
    // 2026-11-04 (decisión del autor): cupos de nivel 4 y 5 (como mucho tres plazas en el 4 y una en el 5); la Facción propia los lleva con lo ocupado, para su ventana.
    let m = con_mundo!();
    let mut n = nuevo(m);
    assert!(n.aplicar_en(0, admin("niv", Comando::FijarNivelFaccion { faccion: 1, nivel: 5 })).aceptada());
    let pa = sitio(&n, &m.0, 0, 40_000, 0, 1, false);
    let a = fundar_en(&mut n, 0, "a", 1, pa);
    let pb = sitio(&n, &m.0, 0, 40_000, 180, 1, false);
    let b = fundar_en(&mut n, 0, "b", 1, pb);
    let c = n.cupos_de_faccion(1);
    assert_eq!((c.cap, c.plazas, c.caravanas), (4, 2, 0), "Facción de nivel 5: cap 4");
    assert_eq!(c.niveles, vec![(2, 3, 0), (3, 1, 0), (4, 1, 0), (5, 0, 0)]);

    let v = n.version_de(nucleo::Clase::Faccion, 1);
    assert!(n.aplicar_en(MIN, admin("na", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 4 })).aceptada());
    assert!(n.version_de(nucleo::Clase::Faccion, 1) > v, "un nivel de plaza nuevo toca la Facción");
    assert!(n.aplicar_en(MIN, admin("nb", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 3 })).aceptada());
    assert_eq!(n.cupos_de_faccion(1).niveles, vec![(2, 3, 0), (3, 1, 1), (4, 1, 1), (5, 0, 0)]);
    // El nivel 4 ya no es libre: con su único puesto ocupado, la subida de B al 4 se rechaza por el cupo (entre otros bloqueos).
    let r = n.aplicar_en(2 * MIN, ana("sb", Comando::SolicitarAscenso { asentamiento: b }));
    match &r.resultado {
        Resultado::Rechazada { mensaje, .. } => assert!(mensaje.contains("la Facción no tiene cupo para ese nivel"), "{mensaje}"),
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }

    // La Facción propia lo proyecta; la forma pública, no.
    let f = nucleo::proyeccion::propios::faccion(&n, 1);
    let cap = f.cap_fundacion.expect("cap en la propia");
    assert_eq!((cap.cap, cap.plazas, cap.caravanas), (4, 2, 0));
    assert_eq!(f.cupos_de_nivel.iter().map(|x| (x.nivel, x.cupo, x.ocupadas)).collect::<Vec<_>>(), vec![(2, 3, 0), (3, 1, 1), (4, 1, 1), (5, 0, 0)]);
    let p = nucleo::proyeccion::propios::faccion_publica(&n, 1);
    assert!(p.cap_fundacion.is_none() && p.cupos_de_nivel.is_empty());
}

#[test]
fn quitar_de_la_cola_una_mejora_deja_el_edificio_en_pie_con_su_pieza_y_devuelve_lo_pagado() {
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 0);
    assert!(n.aplicar_en(0, admin("nivel", Comando::FijarNivelAsentamiento { asentamiento: id, nivel: 2 })).aceptada());
    for (recurso, cantidad) in [(Recurso::Madera, 3_000_000), (Recurso::Piedra, 3_000_000)] {
        assert!(n.aplicar_en(0, admin(&format!("mas-{recurso:?}"), Comando::DarRecursos { asentamiento: id, recurso, cantidad })).aceptada());
    }
    let r = n.aplicar_en(0, ana("granero", Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Granero }));
    assert!(r.aceptada(), "{r:?}");
    let granero = r.creadas[0] as u32;
    let listo = n.economia(id).unwrap().edificio(granero).unwrap().completa_en.expect("en obra");
    n.avanzar_hasta(listo + MIN);
    assert!(n.economia(id).unwrap().edificio(granero).unwrap().activo());
    // Las dos cuadrillas, ocupadas: la mejora espera en la cola.
    for i in 0..2 {
        assert!(n.aplicar_en(listo + MIN, ana(&format!("viv{i}"), Comando::AnadirEdificio { asentamiento: id, tipo: Tipo::Vivienda })).aceptada());
    }
    let madera = n.economia(id).unwrap().almacen.cantidad(Recurso::Madera);
    let r = n.aplicar_en(listo + MIN, ana("mej", Comando::MejorarEdificio { asentamiento: id, edificio: granero }));
    assert!(r.aceptada(), "{r:?}");
    assert!(n.economia(id).unwrap().edificio(granero).unwrap().mejora_en_cola, "sin cuadrilla, en cola");
    assert!(n.economia(id).unwrap().almacen.cantidad(Recurso::Madera) < madera, "pagada al encolar");
    let r = n.aplicar_en(listo + MIN, ana("quitar", Comando::QuitarDeCola { asentamiento: id, edificio: granero }));
    assert!(r.aceptada(), "{r:?}");
    let e = n.economia(id).unwrap().edificio(granero).unwrap();
    assert!(e.activo() && !e.mejora_en_cola && e.mejora.is_none());
    assert_eq!(n.economia(id).unwrap().almacen.cantidad(Recurso::Madera), madera, "devuelve lo pagado");
    assert!(n.estado().asentamientos[&id].urbe.ciudad().pieza(granero).is_some(), "su pieza sigue ocupando suelo");
    assert!(eventos(&n, "construccion.desencolada").is_empty(), "no se anuncia como un edificio que se va");
}

/// El orden público de la plaza en la proyección (2026-12-13): quien está dentro lo trae entero (efectivo, hacia dónde va, tramo, factores y los factores del tramo); desde fuera, ni
/// la ficha ni la plaza propia de otro héroe de la Facción llevan nada del orden.
#[test]
fn el_orden_publico_viaja_dentro_de_la_plaza_y_no_desde_fuera() {
    use nucleo::proyeccion::propios::{proyectar, Espectador};
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 0);
    let gobernador = comun::gobernador_de_oficio(&mut n, "ana", id);
    let r = n.aplicar_en(0, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "presion_fiscal".into(), cargo: Cargo::Tesorero }));
    assert!(r.aceptada(), "{r:?}");
    n.avanzar_hasta(2 * MIN);
    let o = nucleo::proyeccion::interior::asentamiento(&n, id).expect("existe").orden_publico.expect("dentro, el orden viaja");
    let eco = n.economia(id).unwrap();
    assert_eq!((o.efectivo, o.hacia, o.sin_tope_de_comida, o.estado.as_str()), (eco.orden.efectivo, 10_000, 10_000, "normalidad"));
    assert_eq!(o.sin_incidentes, 10_000, "sin campamentos, igual que hacia");
    assert_eq!(o.factores.iter().map(|f| (f.id.as_str(), f.puntos)).collect::<Vec<_>>(), vec![("politica:presion_fiscal", -20_000)]);
    assert_eq!((o.guarnicion, o.guarnicion_requerida, o.factor_produccion, o.factor_demografico), (eco.orden.calculo.guarnicion, eco.orden.calculo.requerida, 1_000_000, 1_000_000));
    for quien in [Espectador::Heroe(None), Espectador::Heroe(Some(gobernador))] {
        for (_, _, cuerpo) in proyectar(&n, quien, nucleo::Clase::Asentamiento, id).existen {
            let contrato::v1::entidad::Cuerpo::Asentamiento(a) = cuerpo else { panic!("se esperaba la plaza") };
            assert!(a.orden_publico.is_none(), "desde fuera no viaja nada del orden");
        }
    }
}

/// Al cruzar un umbral del medidor se avisa `orden.tramo_cambio` una sola vez, con el índice del tramo de antes y el de ahora; mientras el tramo no cambia, no se avisa. Con la Presión Fiscal
/// (−20) el objetivo es 10 y el efectivo baja 0,1 por minuto desde 30: pasa de normalidad (desde 20) a tensión (desde −10) en el minuto 101.
#[test]
fn el_cambio_de_tramo_del_orden_se_avisa_una_sola_vez_a_quien_esta_dentro_y_a_los_cargos() {
    let m = con_mundo!();
    let (mut n, id) = plaza_quieta(m, 0);
    let gobernador = comun::gobernador_de_oficio(&mut n, "ana", id);
    let r = n.aplicar_en(0, ana("pol", Comando::ActivarPolitica { asentamiento: id, politica: "presion_fiscal".into(), cargo: Cargo::Tesorero }));
    assert!(r.aceptada(), "{r:?}");
    n.avanzar_hasta(100 * MIN);
    assert_eq!(n.economia(id).unwrap().orden.efectivo, 20_000, "justo en el umbral sigue en normalidad");
    assert!(eventos(&n, "orden.tramo_cambio").is_empty(), "sin cruzar el umbral no se avisa");
    n.avanzar_hasta(140 * MIN);
    assert!(n.economia(id).unwrap().orden.efectivo < 20_000);
    let hechos = eventos(&n, "orden.tramo_cambio");
    assert_eq!(hechos.len(), 1, "una sola vez: {hechos:?}");
    let (en, plazas, datos) = &hechos[0];
    assert_eq!((en / MIN, plazas.clone()), (101, vec![id]));
    assert_eq!((dato(datos, "plaza"), dato(datos, "antes"), dato(datos, "ahora")), (Some(id as i64), Some(2), Some(3)));
    let aviso = n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).find(|e| e.codigo == "orden.tramo_cambio").unwrap();
    assert!(aviso.heroes.contains(&gobernador), "el titular de un cargo lo oye aunque esté fuera: {:?}", aviso.heroes);
}

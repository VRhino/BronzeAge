//! Utilidades de las pruebas: una retícula sintética como mundo y un escenario aleatorio determinista.
#![allow(dead_code)]

use asentamiento::pueblos::Cultivo;
use base::{Instante, Punto, Rng};
use contrato::v1::{AristaGrafo, GrafoNavegacion, NodoGrafo, Punto as PuntoPb};
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas};
use rutas::Rutas;
use std::sync::Arc;

pub mod mercenarios;
pub mod real;
pub mod sesion;

pub const ESP: i64 = 8_000;

/// Centro de la celda `(x, y)` de la retícula.
pub fn c(x: i64, y: i64) -> Punto {
    Punto::new(x * ESP + ESP / 2, y * ESP + ESP / 2)
}

/// Retícula `w × h` abierta con 8 vecinos (como la de las pruebas de `rutas`).
pub fn reticula(w: i64, h: i64) -> Arc<Rutas> {
    let mut g = GrafoNavegacion { espaciado_min: ESP as u32, ..Default::default() };
    for y in 0..h {
        for x in 0..w {
            let p = c(x, y);
            g.nodos.push(NodoGrafo { id: (y * w + x) as u32, posicion: Some(PuntoPb { x: p.x, y: p.y }) });
        }
    }
    for y in 0..h {
        for x in 0..w {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let (x2, y2) = (x + dx, y + dy);
                if !(0..w).contains(&x2) || !(0..h).contains(&y2) {
                    continue;
                }
                g.aristas.push(AristaGrafo {
                    a: (y * w + x) as u32,
                    b: (y2 * w + x2) as u32,
                    coste_milesimas: if dx != 0 && dy != 0 { 1414 } else { 1000 },
                    vado: false,
                });
            }
        }
    }
    Arc::new(Rutas::desde_grafo(&g))
}

pub fn arranque(rutas: Arc<Rutas>) -> Arranque {
    Arranque { reglas: reglas(), ajustes: Ajustes::default(), semilla: 42, inicio: 0, rutas, mundo_hash: "hash-de-prueba".into(), mundo: None }
}

pub fn nucleo(w: i64, h: i64) -> Nucleo {
    Nucleo::nuevo(arranque(reticula(w, h)))
}

pub fn marchar(actor: &str, id: &str, ejercito: u64, destino: Punto) -> Peticion {
    Peticion::nueva(actor, id, Comando::MarcharA { ejercito, destino })
}

/// Escenario aleatorio determinista sobre una retícula de `w × h`: `n` columnas y `pasos` órdenes (marchar o estacionar) en
/// instantes crecientes, con avances intercalados. Devuelve el instante final.
pub struct Escenario {
    pub w: i64,
    pub h: i64,
    pub n: u64,
    pub semilla: u64,
}

impl Escenario {
    pub fn crear(&self, nucleo: &mut Nucleo) -> Vec<u64> {
        let mut rng = Rng::derivado(self.semilla, "crear");
        (0..self.n)
            .map(|i| {
                let p = c(rng.por_debajo(self.w as u64) as i64, rng.por_debajo(self.h as u64) as i64);
                // Una columna come 13 por minuto en marcha y el aviso salta a 350: unas se quedan sin víveres y otras cruzan el aviso.
                let viveres = if i % 2 == 0 { 2 + rng.por_debajo(30) as i64 } else { 355 + rng.por_debajo(70) as i64 };
                nucleo
                    .crear_ejercito(0, &format!("c{}", i % 7), (i % 4) as u32, p, 2_000 + rng.por_debajo(4_000) as i64, viveres)
                    .expect("alta")
            })
            .collect()
    }

    /// Órdenes `desde..hasta` (índices de paso); cada paso a `t = paso × 3.000 ms`. `avanzar` decide cómo se mueve el reloj
    /// entre órdenes (para probar que no importa cómo se trocee el avance).
    pub fn ordenes(&self, nucleo: &mut Nucleo, ids: &[u64], desde: u64, hasta: u64, avanzar: &dyn Fn(&mut Nucleo, Instante)) {
        let mut rng = Rng::derivado(self.semilla, "ordenes");
        for _ in 0..desde * 4 {
            rng.siguiente(); // mismo flujo que si se hubieran ejecutado los pasos anteriores
        }
        for paso in desde..hasta {
            let t: Instante = paso as i64 * 3_000;
            avanzar(nucleo, t);
            let id = ids[rng.por_debajo(ids.len() as u64) as usize];
            let accion = rng.por_debajo(8);
            let destino = c(rng.por_debajo(self.w as u64) as i64, rng.por_debajo(self.h as u64) as i64);
            let lider = nucleo.estado().ejercitos[&id].columna.lider;
            let actor = nucleo.estado().militar.heroes[&lider].cuenta.clone();
            let comando = if accion == 0 { Comando::Estacionar { ejercito: id } } else { Comando::MarcharA { ejercito: id, destino } };
            nucleo.aplicar_en(t, Peticion::nueva(&actor, &format!("p{paso}"), comando));
        }
    }
}

/// `BRONZEAGE_SIN_ANDAMIAJE=1` apaga [`mandaba`] y [`como_dueno`]: todas las órdenes de plaza pasan la matriz real (5E). Sirve para medir qué pruebas dependen todavía del andamiaje
/// (5I, 5E-10): `BRONZEAGE_SIN_ANDAMIAJE=1 cargo test -p nucleo --no-fail-fast`.
pub fn sin_andamiaje() -> bool {
    std::env::var_os("BRONZEAGE_SIN_ANDAMIAJE").is_some()
}

/// Los contadores de los logros (6B) que salen de hechos —combate, caravanas, bandidos, animales y reclutas: ni los flujos de la economía (lo extraído y lo fabricado) ni los récords de
/// plazas por nivel—, los que no son cero, en el orden del enum. Con él cada prueba de una vía comprueba que su hecho cuenta lo suyo **una vez** y nada más (D18).
pub fn logros_de_hechos(n: &Nucleo) -> Vec<(tecnologia::Contador, u64)> {
    use tecnologia::Contador::*;
    let flujo = |c: &tecnologia::Contador| matches!(c, ExtraidoCobre | ExtraidoHierro | ExtraidoPiedra | ExtraidoEstano | FabricadoEquipoBronce | FabricadoArmaduraBronce);
    tecnologia::Contador::TODOS.into_iter().filter(|c| !c.es_record() && !flujo(c)).map(|c| (c, n.tecnologia().contador(c))).filter(|&(_, x)| x > 0).collect()
}

/// Un hecho `heroe.botin` (entradas 67, 68 y 70), leído: el héroe, de dónde, y lo que fue a la mochila, al almacén de objetos y lo que se perdió, cada cosa como (objeto, cantidad).
#[derive(Debug, PartialEq, Eq)]
pub struct Botin {
    pub heroe: u64,
    pub origen: String,
    pub mochila: Vec<(String, u32)>,
    pub almacen: Vec<(String, u32)>,
    pub perdido: Vec<(String, u32)>,
}

/// El resultado de una batalla de caravana o del saqueo de una: un objetivo por carro (todos para el ganador); si no, una bandera.
pub fn objetivos_de_batalla(b: &combate::ciclo::Batalla, ganador: combate::resolucion::Lado) -> Vec<(String, Option<combate::resolucion::Lado>)> {
    match &b.ticket.contexto {
        combate::ciclo::Contexto::Caravana { caravanas, .. } | combate::ciclo::Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().flat_map(|k| (0..k.carros).map(move |i| (format!("car-{}:{i}", k.id), Some(ganador)))).collect(),
        _ => vec![("bandera".into(), Some(ganador))],
    }
}

/// Los objetivos de un ticket de Unity: un id por carro del ticket si es de caravana o el saqueo de una; si no, una bandera.
pub fn objetivos_del_ticket(ticket: &contrato::v1::BattleTicket) -> Vec<String> {
    use contrato::v1::contexto_estrategico::Tipo;
    match ticket.contexto_estrategico.as_ref().and_then(|c| c.tipo.as_ref()) {
        Some(Tipo::Caravana(c)) => c.caravanas.iter().flat_map(|k| &k.carros).map(|x| x.carro_id.clone()).collect(),
        Some(Tipo::SaqueoCaravana(c)) => c.caravanas.iter().flat_map(|k| &k.carros).map(|x| x.carro_id.clone()).collect(),
        _ => vec!["bandera".to_string()],
    }
}

/// Los hechos `heroe.botin` del registro de cambios que se conserva (desde la foto, si el núcleo salió de una), en orden.
pub fn botines(n: &Nucleo) -> Vec<Botin> {
    use nucleo::Dato;
    let valor = |e: &nucleo::EventoNucleo, k: &str| e.valores.iter().find(|(c, _)| *c == k).map(|(_, d)| d.clone()).unwrap_or_else(|| panic!("heroe.botin sin «{k}»"));
    let lista = |e: &nucleo::EventoNucleo, k: &str| match valor(e, k) {
        Dato::Lista(l) => l
            .into_iter()
            .map(|d| match d {
                Dato::Lista(par) => match par.as_slice() {
                    [Dato::Texto(o), Dato::Numero(c)] => (o.clone(), *c as u32),
                    otro => panic!("{otro:?}"),
                },
                otro => panic!("{otro:?}"),
            })
            .collect(),
        otro => panic!("{otro:?}"),
    };
    let desde = (0..=n.version()).find(|&v| n.cambios_desde(v).is_some()).expect("el registro de cambios llega a la versión de ahora");
    // Lleno, el registro ya tiró versiones por la retención y se contaría de menos sin avisar (revisión del motor, 2026-11-29, hallazgo 86).
    assert!(n.version() - desde < nucleo::Ajustes::default().retencion_cambios as u64, "el registro de cambios ya recortó versiones: se contaría de menos");
    n.cambios_desde(desde)
        .unwrap()
        .flat_map(|c| c.eventos.iter())
        .filter(|e| e.codigo == "heroe.botin")
        .map(|e| Botin {
            heroe: e.dato("heroe").unwrap() as u64,
            origen: match valor(e, "origen") {
                Dato::Texto(o) => o,
                otro => panic!("{otro:?}"),
            },
            mochila: lista(e, "mochila"),
            almacen: lista(e, "almacen"),
            perdido: lista(e, "perdido"),
        })
        .collect()
}

/// Las reglas con el Liderazgo de un héroe de nivel 30 desde que nace (Heroe_Y_Tropa §5: nace en 14 y sube 3 por nivel hasta 100), para las pruebas que sacan más tropa de la
/// que cabe en 14: el héroe sube «tocando» las reglas del estado, ya que ningún comando da experiencia.
pub fn con_liderazgo_de_tope(mut r: Reglas) -> Reglas {
    let l = &mut Arc::make_mut(&mut r.economia.militar).liderazgo;
    l.base = l.tope;
    r
}

/// Las reglas sin que nazcan mercenarios del motor (ni el mínimo por campamento ni uno por humano que entra): para las pruebas que miden otra cosa y cuentan héroes o ids.
/// Las de `mercenarios_aparicion.rs` miden justo eso y no la usan.
pub fn sin_aparicion(mut r: Reglas) -> Reglas {
    let a = &mut Arc::make_mut(&mut r.economia.contratos).aparicion;
    (a.minimo, a.por_humano) = (0, 0);
    r
}

/// Las reglas de `arranque`.
pub fn reglas() -> Reglas {
    Reglas { viveres_bajos_pct: 1, ..Reglas::default() }
}

/// Andamiaje de los escenarios (5E): ¿mandaba la cuenta en la plaza de esta orden con la autorización de antes del sistema 5 (`manda_en`: un héroe suyo ciudadano de la Facción de la
/// plaza)? Entonces la orden de plaza —las que piden un cargo, residir y estar dentro o fijar la puerta— se da como administración: estas pruebas miden otra cosa y se escribieron con
/// aquella regla (decisión 9 del plan del sistema 5: el andamiaje de administración se queda para montar escenarios). Quien no mandaba sigue siendo un jugador y la matriz real le rechaza.
/// Quién puede darlas de verdad lo prueba `tests/cargos.rs`.
///
/// Revisado en 5I (2026-10-25, 5E-10): con [`sin_andamiaje`] fallan sin él 179 pruebas en 20 binarios (escenarios montados con «manda quien es ciudadano»: pasarlos a la regla
/// real es nombrar Gobernador y Tesorero en cada uno); los 10 binarios que pasaban sin él ya no lo usan (`admin`, `ambitos`, `eventos`, `fundacion`, `niebla`, `ordenes_mundo`,
/// `politica`, `reanudacion`, `taberna`, `vista`). La lista está en el plan del sistema 5, «Avance de 5I».
pub fn mandaba(n: &Nucleo, actor: &str, c: &Comando) -> bool {
    if actor == "admin" || !c.autoriza().es_de_plaza() || sin_andamiaje() {
        return false;
    }
    // Unas ruinas de ciudadela sin dueño las repara un ciudadano de la Facción que tiene ahora su zona (la orden lo mira).
    if let Comando::RepararAvanzada { avanzada, .. } = c {
        if n.avanzada(*avanzada).is_some_and(|(madre, _)| madre.is_none()) {
            return n.heroes().any(|h| h.cuenta == actor && h.faccion.is_some());
        }
    }
    let plaza = |id: u64| n.estado().asentamientos.get(&id).map(|a| a.faccion);
    let origen = |caravana: u64| n.caravana(caravana).and_then(|x| plaza(u64::from(x.origen)));
    let faccion = match c {
        Comando::AnadirEdificio { asentamiento, .. }
        | Comando::QuitarDeCola { asentamiento, .. }
        | Comando::MoverEnCola { asentamiento, .. }
        | Comando::MejorarEdificio { asentamiento, .. }
        | Comando::AlternarAutoConstruccion { asentamiento, .. }
        | Comando::AlternarReceta { asentamiento, .. }
        | Comando::CalibrarReserva { asentamiento, .. }
        | Comando::SolicitarAscenso { asentamiento }
        | Comando::ActivarPolitica { asentamiento, .. }
        | Comando::ComprometerRecinto { asentamiento, .. }
        | Comando::MejorarRecinto { asentamiento, .. }
        | Comando::AbandonarRecinto { asentamiento, .. }
        | Comando::ColocarOrdenMercado { asentamiento, .. }
        | Comando::CrearCaravana { asentamiento }
        | Comando::MarcarPueblo { asentamiento, .. }
        | Comando::MarcarAldea { asentamiento, .. }
        | Comando::ColocarAvanzada { asentamiento, .. }
        | Comando::FijarPuerta { asentamiento, .. }
        | Comando::VetarJugador { asentamiento, .. }
        | Comando::AsignarCargoLocal { asentamiento, .. }
        | Comando::AlternarReabastecerAliados { asentamiento, .. } => plaza(*asentamiento),
        Comando::ProponerTrueque { a, .. } => plaza(*a),
        Comando::AceptarTrueque { acuerdo } | Comando::RechazarTrueque { acuerdo } => n.estado().comercio.acuerdos.iter().find(|x| x.id == *acuerdo).and_then(|x| plaza(u64::from(x.b))),
        Comando::RetirarTrueque { acuerdo } => n.estado().comercio.acuerdos.iter().find(|x| x.id == *acuerdo).and_then(|x| plaza(u64::from(x.a))),
        Comando::CancelarOrdenMercado { orden } => n.estado().comercio.libro.buscar(*orden).and_then(|o| plaza(u64::from(o.asentamiento))),
        Comando::AnadirCarro { caravana, .. }
        | Comando::AnadirAnimal { caravana, .. }
        | Comando::ReservarCaravana { caravana, .. }
        | Comando::PrepararCaravana { caravana, .. }
        | Comando::CancelarCaravana { caravana }
        | Comando::MoverCargaAparcada { caravana, .. }
        | Comando::EnviarCaravanaAlOrigen { caravana } => origen(*caravana),
        Comando::MoverCarro { de, .. } => origen(*de),
        Comando::DestruirPueblo { pueblo } | Comando::ReponerCarro { pueblo } | Comando::MejorarAldea { pueblo } => n.pueblo(*pueblo).and_then(|(m, _)| plaza(m)),
        Comando::MejorarAvanzada { avanzada, .. }
        | Comando::RepararAvanzada { avanzada, .. }
        | Comando::DestruirAvanzada { avanzada, .. }
        | Comando::CancelarObraDeAvanzada { avanzada, .. }
        | Comando::ElegirTropaDeAvanzada { avanzada, .. } => n.avanzada(*avanzada).and_then(|(m, _)| m).and_then(plaza),
        _ => None,
    };
    faccion.is_some_and(|f| n.heroes().any(|h| h.cuenta == actor && h.faccion == Some(f)))
}

/// Los cargos de la plaza con los que sus órdenes pasan la matriz real (5E): Gobernador, Tesorero y Maestro de Obras para `heroe`, que reside en ella (Q4). Los designa la administración (el
/// andamiaje); el héroe tiene que estar dentro para ejercerlos.
pub fn gobierna(n: &mut Nucleo, plaza: u64, heroe: u64) {
    use asentamiento::Cargo::*;
    for (i, cargo) in [Gobernador, Tesorero, MaestroObras].into_iter().enumerate() {
        let p = Peticion::nueva("admin", &format!("cargo-{plaza}-{heroe}-{i}"), Comando::AsignarCargoLocal { heroe, asentamiento: plaza, cargo, designado: heroe }).de_admin();
        let t = n.ahora();
        let r = n.aplicar_en(t, p);
        assert!(r.aceptada() || r.resultado == nucleo::Resultado::SinCambios, "{cargo:?} para {heroe} en as-{plaza}: {r:?}");
    }
}

/// La puerta por relación de antes de 5E (lo que daba el alias `FijarAcceso`, retirado en 5H, 5E-12): cerrada a los grupos que van a `false` (aliados, neutrales, enemigos) y abierta a los
/// demás, los Aedas incluidos. Es una `FijarPuerta` sin héroe: para darla como administración (o por una cuenta que mandaba, [`mandaba`]). Sigue siendo andamiaje (5I): sus
/// escenarios meten visitantes neutrales; con la puerta real habría que aliar las Facciones, y eso cambia quién defiende.
pub fn acceso(asentamiento: u64, aliados: bool, neutrales: bool, enemigos: bool) -> Comando {
    use politica::Grupo;
    let cerradas = [(Grupo::Aliados, aliados), (Grupo::Neutrales, neutrales), (Grupo::Enemigos, enemigos)].into_iter().filter(|(_, abierta)| !abierta).map(|(g, _)| g);
    Comando::FijarPuerta { heroe: 0, asentamiento, cerrada_a: politica::Grupos::de(cerradas) }
}

/// Andamiaje de 5E-1: `heroe` puede colocar avanzadas de la plaza (reside en ella y es su Maestro de Obras, lo nombra la administración); desde el 2026-11-04 tiene que estar dentro de ella,
/// como para marcar la aldea.
pub fn coloca_avanzadas(n: &mut Nucleo, plaza: u64, heroe: u64) {
    for (i, c) in [
        Comando::FijarResidencia { heroe, residencia: Some(militar::heroe::Residencia::Asentamiento(plaza as u32)) },
        Comando::AsignarCargoLocal { heroe, asentamiento: plaza, cargo: asentamiento::Cargo::MaestroObras, designado: heroe },
    ]
    .into_iter()
    .enumerate()
    {
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("maestro-{plaza}-{heroe}-{i}"), c).de_admin());
        assert!(r.aceptada() || r.resultado == nucleo::Resultado::SinCambios, "{r:?}");
    }
}

/// ¿Le falta a la plaza un Gobernador que la gobierne desde dentro? Sin titular, o con el de oficio del fundador (5E-3) fuera de ella (su columna sigue en el mapa): los escenarios de las
/// pruebas dan entonces el cargo al primer residente que está dentro.
pub fn sin_gobernador_dentro(n: &Nucleo, plaza: u64) -> bool {
    n.estado().asentamientos[&plaza].cargos.titular(asentamiento::Cargo::Gobernador).is_none_or(|g| n.heroe(g).is_none_or(|h| h.heroe.presencia.ubicacion != militar::presencia::Ubicacion::Asentamiento(plaza as u32)))
}

/// Un Gobernador de oficio de `cuenta` en la plaza (5E): un héroe de campo suyo nuevo que reside en ella, entra (su columna se deshace dentro) y recibe sus cargos ([`gobierna`]). Las órdenes de
/// plaza de la cuenta que no nombran héroe pasan entonces la matriz real con él; el héroe de la sesión de la cuenta sigue siendo el de antes (el de id menor). Devuelve su id.
pub fn gobernador_de_oficio(n: &mut Nucleo, cuenta: &str, plaza: u64) -> u64 {
    let (faccion, puerta) = { let a = &n.estado().asentamientos[&plaza]; (a.faccion, a.posicion) };
    let t = n.ahora();
    let col = n.crear_ejercito(t, cuenta, faccion, puerta, 500, 100_000).unwrap();
    let heroe = n.ejercito(col).unwrap().columna.lider;
    for (i, c) in [
        Comando::FijarResidencia { heroe, residencia: Some(militar::heroe::Residencia::Asentamiento(plaza as u32)) },
        Comando::Guarnecer { asentamiento: plaza, heroe },
    ]
    .into_iter()
    .enumerate()
    {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("oficio-{plaza}-{heroe}-{i}"), c).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    gobierna(n, plaza, heroe);
    heroe
}

/// Andamiaje de las pruebas cuya cuenta es siempre la dueña de la plaza (5E): sus órdenes de plaza se dan como administración, como si mandara con la regla de antes del sistema 5 (ver
/// [`mandaba`]).
pub fn como_dueno(p: Peticion) -> Peticion {
    if p.comando.autoriza().es_de_plaza() && !sin_andamiaje() {
        p.de_admin()
    } else {
        p
    }
}

/// Marca un pueblo de cantera en el primer nodo de piedra que ofrece el panel de la plaza y le entrega los materiales con una columna de `cuenta`
/// (desde el 2026-11-01 la Cantera ya no se construye en la plaza: la piedra sale de un pueblo extractor). Devuelve el pueblo, ya en obra. Los materiales los da
/// la administración: la plaza no los paga.
pub fn levantar_cantera(n: &mut Nucleo, cuenta: &str, plaza: u64) -> Option<u64> {
    let faccion = n.estado().asentamientos[&plaza].faccion;
    let nodo = n.candidatos_de_pueblo(plaza).into_iter().find(|c| c.1 == asentamiento::catalogo::Tipo::Cantera)?.0;
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-{plaza}-{nodo}"), Comando::MarcarPueblo { asentamiento: plaza, nodo }).de_admin());
    assert!(r.aceptada(), "el nodo del panel se acepta: {r:?}");
    let pueblo = r.creadas[0];
    let sitio = n.posicion_de_pueblo(pueblo).expect("el pueblo recién marcado tiene sitio");
    let col = n.crear_ejercito(t, cuenta, faccion, sitio, 500, 100_000).expect("la columna de materiales nace en el sitio del pueblo");
    for (recurso, cantidad) in n.pueblo(pueblo)?.1.falta() {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-sum-{pueblo}-{recurso:?}"), Comando::DarSuministro { ejercito: col, recurso, cantidad }).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-ent-{pueblo}"), Comando::EntregarMateriales { ejercito: col, pueblo }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    Some(pueblo)
}

/// Andamiaje de las mecánicas 50 y 51: marca la aldea agrícola de la plaza en el sitio que propone el panel (`sitio_de_aldea`), lleva una columna de
/// `cuenta` con todo el material (lo da la administración: la plaza no lo paga) y lo entrega. La obra queda en marcha; devuelve el pueblo.
pub fn levantar_aldea(n: &mut Nucleo, cuenta: &str, plaza: u64) -> Option<u64> {
    levantar_aldea_de(n, cuenta, plaza, Cultivo::Trigo)
}

/// Como [`levantar_aldea`], de `cultivo` (la plaza ya tiene el nivel que pide).
pub fn levantar_aldea_de(n: &mut Nucleo, cuenta: &str, plaza: u64, cultivo: Cultivo) -> Option<u64> {
    let faccion = n.estado().asentamientos[&plaza].faccion;
    let punto = n.sitio_de_aldea(plaza, cultivo)?;
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-{plaza}-{}-{}-{}", cultivo.nombre(), punto.x, punto.y), Comando::MarcarAldea { asentamiento: plaza, punto, cultivo }).de_admin());
    assert!(r.aceptada(), "el sitio del panel se acepta: {r:?}");
    let pueblo = r.creadas[0];
    let sitio = n.posicion_de_pueblo(pueblo).expect("el pueblo recién marcado tiene sitio");
    let col = n.crear_ejercito(t, cuenta, faccion, sitio, 500, 100_000).expect("la columna de materiales nace en el sitio del pueblo");
    for (recurso, cantidad) in n.pueblo(pueblo)?.1.falta() {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-sum-{pueblo}-{recurso:?}"), Comando::DarSuministro { ejercito: col, recurso, cantidad }).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-ent-{pueblo}"), Comando::EntregarMateriales { ejercito: col, pueblo }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    Some(pueblo)
}

/// Desde que la columna que funda entra en la plaza (Fundacion_Y_Refundacion §5.5, 2026-11-02), su Líder queda dentro como Gobernador de oficio. Los escenarios que fundan con una
/// columna de andamiaje y dan el gobierno a otro residente lo llevan al último campamento
/// de mercenarios (fuera de la plaza, sin columna que coma de ella); sigue siendo Gobernador, pero no está dentro.
#[allow(dead_code)]
pub fn fundador_sale(n: &mut Nucleo, plaza: u64) {
    let dentro = militar::presencia::Ubicacion::Asentamiento(plaza as u32);
    // El último campamento de mercenarios: lejos de los que usan las pruebas (0-3).
    let ultimo = n.campamentos_para_elegir().iter().map(|c| c.0).max().expect("hay campamentos");
    let presentes: Vec<u64> = n.estado().militar.residentes_de(plaza).map(|h| h.heroe.id).filter(|&h| n.heroe(h).is_some_and(|x| x.heroe.presencia.ubicacion == dentro)).collect();
    for heroe in presentes {
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("fundador-sale-{plaza}-{heroe}"), Comando::ColocarHeroe { heroe, ubicacion: militar::presencia::Ubicacion::Mercenarios(ultimo) }).de_admin());
        assert!(r.aceptada(), "el fundador {heroe} sale de as-{plaza}: {r:?}");
    }
}

/// El tramo de un `plan` fuera de toda zona de plaza y antes de pasar a ≤ `radioAtaqueCaravana` (más 1 u de margen) de ningún campamento de bandidos de
/// los que hay: su primer instante y el último, a pasos de 10 s. Las pruebas que atacan o emboscan algo «a mitad de camino» lo hacen dentro de él: dónde caen
/// las zonas y los bandidos depende del mundo, y así no se fija a mano. `None` si el plan no sale de las zonas antes de pasar junto a unos bandidos.
pub fn tramo_libre(n: &Nucleo, plan: &base::Plan) -> Option<(Instante, Instante)> {
    let radio = n.estado().reglas.economia.combate.bandidos.radio_ataque_caravana + 1_000;
    // Los interiores solo actúan dentro de la zona de su plaza (Orden_Publico §7.1), y este tramo es fuera de toda zona.
    let campamentos: Vec<Punto> = n.campamentos_de_bandidos().filter(|b| !matches!(b.origen, nucleo::OrigenBandidos::Fundacional(_) | nucleo::OrigenBandidos::Descontento(_))).map(|b| b.posicion).collect();
    let (desde, hasta) = (plan.inicio()?, plan.fin()?);
    let acosado = |t: Instante| plan.posicion_en(t).is_some_and(|p| campamentos.iter().any(|b| b.dist(p) <= radio));
    let fuera = |t: Instante| plan.posicion_en(t).is_some_and(|p| n.estado().asentamientos.values().all(|a| a.posicion.dist(p) > a.radio));
    let inicio = (desde..=hasta).step_by(10_000).find(|&t| fuera(t))?;
    if (desde..inicio).step_by(10_000).any(acosado) {
        return None;
    }
    // Acaba en el primer acoso o al volver a entrar en una zona (la de la plaza de destino): antes solo se miraba el primer instante y el punto del 60 % podía
    // caer ya dentro de la zona de llegada (revisión del motor, 2026-11-29).
    let fin = (inicio..=hasta).step_by(10_000).find(|&t| acosado(t) || !fuera(t)).unwrap_or(hasta) - 10_000;
    (inicio < fin).then_some((inicio, fin))
}

/// [`tramo_libre`] del plan de la caravana.
pub fn tramo_libre_de_la_caravana(n: &Nucleo, caravana: u64) -> Option<(Instante, Instante)> {
    tramo_libre(n, n.caravana(caravana)?.plan.as_ref()?)
}


/// Las reglas `r` sin los bandidos que aparecen solos (los de cada plaza, `porPlaza`, y los de los anillos de los campamentos de mercenarios); siguen los del
/// artefacto (junto a las vetas) y los que coloque la administración, y el acoso con su radio. Para las pruebas de una caravana a mitad de camino: el campamento de
/// la plaza cae en su bosque libre más cercano, que según el mundo queda junto a la salida de la caravana.
pub fn sin_bandidos_que_aparecen(mut r: Reglas) -> Reglas {
    let b = &mut Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.por_plaza, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    // Tampoco los fundacionales de cada plaza: saquean a las caravanas que salen de ella pasadas sus primeras 24 h (Orden_Publico §7.1).
    Arc::make_mut(&mut r.economia.datos).orden.fundacionales_cantidad = 0;
    r
}


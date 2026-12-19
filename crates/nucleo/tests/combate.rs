//! El combate con números en el núcleo (fase 4D; Combate §2-§11, Generacion_Del_Mundo §13): `atacar` con sus objetivos y sus consecuencias, la conquista con
//! su protección y su ocupación, los bandidos en el espacio, el saqueo de un pueblo y los ganchos de la caravana. Las pruebas de la primera mitad corren sobre
//! la retícula sintética de `comun` (columnas de administración con escuadras de `DarEscuadra`, sin mundo); las de la segunda, sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`) y se omiten si no está.

mod comun;

use asentamiento::Recurso::{self, *};
use base::{Instante, Punto, Rng, MS_POR_MINUTO};
use comun::{c, nucleo};
use militar::catalogo::Tropa;
use nucleo::{rechazos, Comando, Nucleo, ObjetivoAtaque, Peticion, Relacion, Resultado, Respuesta};
use tecnologia::Contador;

const MIN: Instante = MS_POR_MINUTO;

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

fn mc() -> combate::Reglas {
    combate::Reglas::cargar()
}

/// Una columna de la cuenta en `p`: devuelve (columna, héroe).
fn columna(n: &mut Nucleo, cuenta: &str, faccion: u32, p: Punto) -> (u64, u64) {
    columna_en(n, n.ahora(), cuenta, faccion, p)
}

fn columna_en(n: &mut Nucleo, t: Instante, cuenta: &str, faccion: u32, p: Punto) -> (u64, u64) {
    let id = n.crear_ejercito(t, cuenta, faccion, p, 500, 350_000).unwrap();
    (id, n.ejercito(id).unwrap().columna.lider)
}

/// Le da al héroe una escuadra completa de esa tropa (a bordo de su columna) y devuelve su id.
fn dar(n: &mut Nucleo, id: &str, heroe: u64, tropa: Tropa, cantidad: i64) -> u64 {
    let r = n.aplicar_en(n.ahora(), admin(id, Comando::DarEscuadra { heroe, tropa, cantidad }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

fn atacar(n: &mut Nucleo, t: Instante, actor: &str, id: &str, heroe: u64, objetivo: ObjetivoAtaque, guerra: bool) -> Respuesta {
    n.aplicar_en(t, Peticion::nueva(actor, id, Comando::Atacar { heroe, objetivo, declara_guerra: guerra }))
}

fn en_guerra(n: &mut Nucleo, a: u32, b: u32) {
    let r = n.aplicar_en(n.ahora(), admin(&format!("guerra-{a}-{b}"), Comando::FijarRelacion { a, b, relacion: Some(Relacion::Guerra) }));
    assert!(r.aceptada(), "{r:?}");
}

fn soldados(n: &Nucleo, heroe: u64, escuadra: u64) -> i64 {
    n.heroe(heroe).unwrap().heroe.escuadra(escuadra).unwrap().cantidad
}

/// El estado del generador de la partida tras `k` tiradas desde el principio (la semilla de `comun::arranque` es 42).
fn rng_tras(k: usize) -> u64 {
    let mut r = Rng::derivado(42, "nucleo");
    (0..k).for_each(|_| {
        r.siguiente();
    });
    r.estado()
}

fn rastro(n: &Nucleo) -> (u64, [u8; 32], u64, u64) {
    (n.version(), n.hash_estado(), n.estado().rng.estado(), n.estado().siguiente_id)
}

/// Dos columnas de Facciones distintas, a menos de `radioEncuentro` una de otra y en guerra. La de «ana» (F1) lleva espadachines y arqueros; la de «beto»
/// (F2), una milicia: gana ana con holgura.
struct Choque {
    n: Nucleo,
    ana: (u64, u64),
    beto: (u64, u64),
    fuerte: Vec<u64>,
    debil: u64,
}

fn choque() -> Choque {
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    let beto = columna(&mut n, "beto", 2, Punto::new(c(10, 2).x + 1_000, c(10, 2).y));
    let fuerte = vec![dar(&mut n, "d1", ana.1, Tropa::EspadachinesBronce, completa(Tropa::EspadachinesBronce)), dar(&mut n, "d2", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto))];
    let debil = dar(&mut n, "d3", beto.1, Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros));
    en_guerra(&mut n, 1, 2);
    Choque { n, ana, beto, fuerte, debil }
}

// ───────────────────────────── 1. Columna contra columna ─────────────────────────────

#[test]
fn una_columna_ataca_a_otra_y_el_derrotado_queda_herido_pierde_la_mitad_del_carro_y_el_ganador_cobra_botin_y_chatarra() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    // Beto lleva un carro con trigo y madera; ana, uno vacío.
    for (id, r, q) in [("s1", Trigo, 100_000), ("s2", Madera, 41_000)] {
        assert!(x.n.aplicar_en(x.n.ahora(), admin(id, Comando::DarSuministro { ejercito: beto.0, recurso: r, cantidad: q })).aceptada());
    }
    let (antes_a, antes_d) = (soldados(&x.n, ana.1, x.fuerte[0]), soldados(&x.n, beto.1, x.debil));
    // Lo que vence antes del ataque (los títulos de prestigio, a los 10 minutos: 5F) no es de la orden.
    x.n.avanzar_hasta(10 * MIN);
    let (v, rng0) = (x.n.version(), x.n.estado().rng.estado());
    assert_eq!(rng0, rng_tras(0), "nada gastó una tirada antes");

    let r = atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(x.n.version(), v + 1, "una orden aceptada sube la versión una vez");
    assert_eq!(x.n.estado().rng.estado(), rng_tras(2), "un combate entre columnas gasta exactamente dos tiradas");

    let h = &hechos(&x.n, "combate.resuelto");
    assert_eq!(h.len(), 1);
    let h = &h[0];
    assert_eq!((h.0, h.1.clone(), dato(h, "ganaElAtacante")), (10 * MIN, vec![ana.0, beto.0], 1));
    // Los logros (6B), contados en origen: una batalla librada y en campo abierto (el `combate.encuentro`), sin hoplitas; y combaten los Reyes (Tecnologia_Aedas §2.1: el primer ciudadano de
    // cada Facción de administración lo es).
    assert_eq!(comun::logros_de_hechos(&x.n), vec![(Contador::BatallasLibradas, 1), (Contador::BatallasCampoAbierto, 1), (Contador::BatallasConRey, 1)]);
    // Las bajas del perdedor van de 30 % a 70 % y el ganador pierde entre el 5 % y el 20 %.
    let (despues_a, despues_d) = (soldados(&x.n, ana.1, x.fuerte[0]), soldados(&x.n, beto.1, x.debil));
    let perdidos_d = antes_d - despues_d;
    assert!((antes_d * 30 / 100..=antes_d * 70 / 100 + 1).contains(&perdidos_d), "el derrotado perdió {perdidos_d} de {antes_d}");
    assert!(antes_a - despues_a <= antes_a * 20 / 100 + 1, "el ganador perdió poco: {} de {antes_a}", antes_a - despues_a);
    assert_eq!((dato(h, "bajasDefensor"), dato(h, "bajasAtacante")), (perdidos_d, antes_a - despues_a + (completa(Tropa::ArquerosCompuesto) - soldados(&x.n, ana.1, x.fuerte[1]))));
    // La experiencia: 1 punto por ganar y medio por perder.
    let xp = |h: u64, e: u64| x.n.heroe(h).unwrap().heroe.escuadra(e).unwrap().experiencia;
    assert_eq!((xp(ana.1, x.fuerte[0]), xp(ana.1, x.fuerte[1]), xp(beto.1, x.debil)), (1_000, 1_000, 500));
    // Todos los héroes del derrotado quedan heridos; el vencedor no.
    assert!(x.n.heroe_herido(beto.1) && !x.n.heroe_herido(ana.1));
    assert_eq!(x.n.heroe(beto.1).unwrap().heroe.herido_hasta, Some(10 * MIN + 2 * MIN), "heridoMinutos = 2");
    // El carro del derrotado pierde la mitad (hacia abajo) de cada recurso y el ganador se la queda con la chatarra de las bajas, hasta donde le cabe.
    let carga = |col: u64| x.n.ejercito(col).unwrap().columna.carga.clone();
    assert_eq!((carga(beto.0)[&Trigo], carga(beto.0)[&Madera]), (50_000, 21_000));
    let ganada = carga(ana.0);
    assert_eq!((ganada[&Trigo], ganada[&Madera]), (50_000, 20_000));
    let chatarra: i64 = ganada.iter().filter(|(r, _)| matches!(r, ChatarraCobre | ChatarraBronce | ChatarraHierro)).map(|(_, n)| n).sum();
    assert_eq!(chatarra, dato(h, "chatarra"), "la chatarra de las bajas de los dos bandos va al carro del ganador");
    assert!(chatarra > 0 && dato(h, "botin") == 70_000 + chatarra);
    // Intocable: sin ningún héroe sano ni se le ataca ni ataca.
    let rastro0 = rastro(&x.n);
    assert_eq!(codigo(&atacar(&mut x.n, 11 * MIN, "ana", "a2", ana.1, ObjetivoAtaque::Ejercito(beto.0), false)), rechazos::COMBATE_SIN_HEROE_SANO);
    assert_eq!(codigo(&atacar(&mut x.n, 11 * MIN, "beto", "b1", beto.1, ObjetivoAtaque::Ejercito(ana.0), false)), rechazos::HEROE_HERIDO);
    assert_eq!(rastro(&x.n).2, rastro0.2, "ninguno de los dos gastó una tirada");
    // Y se cura al cabo de dos minutos, sin evento.
    x.n.avanzar_hasta(12 * MIN);
    assert!(!x.n.heroe_herido(beto.1));
}

/// La experiencia de un héroe (milésimas).
fn experiencia_de(n: &Nucleo, heroe: u64) -> i64 {
    n.heroe(heroe).unwrap().heroe.experiencia
}

#[test]
fn con_numeros_el_heroe_gana_lo_que_su_bando_una_vez_por_combate_y_ejercito_permanente_solo_a_sus_escuadras() {
    // Combate §4.3: ana gana con dos escuadras y cobra 1 una vez, no una por escuadra; beto pierde y cobra 0,5.
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    assert!(atacar(&mut x.n, MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    assert_eq!((experiencia_de(&x.n, ana.1), experiencia_de(&x.n, beto.1)), (1_000, 500));

    // Con Ejército permanente en la Facción de ana, sus escuadras ganan 1,1 y ella, 1.
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    assert!(x.n.aplicar_en(0, admin("t", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["ejercito_permanente".into()] })).aceptada());
    assert!(atacar(&mut x.n, MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let xp = |h: u64, e: u64| x.n.heroe(h).unwrap().heroe.escuadra(e).unwrap().experiencia;
    assert_eq!((xp(ana.1, x.fuerte[0]), xp(ana.1, x.fuerte[1]), xp(beto.1, x.debil)), (1_100, 1_100, 500));
    assert_eq!((experiencia_de(&x.n, ana.1), experiencia_de(&x.n, beto.1)), (1_000, 500));
}

/// Las monedas de un héroe.
fn monedas_de(n: &Nucleo, heroe: u64) -> i64 {
    n.heroe(heroe).unwrap().heroe.monedas
}

#[test]
fn con_numeros_la_columna_con_caballeria_que_gana_a_campo_abierto_cuenta_los_contadores_de_las_eras_iv_y_v() {
    // Ana suma carros de guerra (Caballerizas, escalón 4) a sus espadachines (Barracón) y arqueros (Galería de tiro).
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    dar(&mut x.n, "d4", ana.1, Tropa::CarrosGuerra, completa(Tropa::CarrosGuerra));
    assert!(atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
    let c = |k: Contador| x.n.tecnologia().contador(k);
    // Combaten los Reyes: el primer ciudadano de cada Facción de administración lo es.
    let suben = [Contador::BatallasArmasCombinadas, Contador::BatallasCampoAbiertoConCaballeria, Contador::BatallasCampoAbiertoConCaballeriaElite, Contador::PersecucionesDeCaballeria, Contador::BatallasConRey];
    assert_eq!(suben.map(c), [1; 5]);
    assert_eq!([Contador::BatallasContraCoalicion, Contador::BatallasConTresHeroes, Contador::BatallasGanadasEnInferioridad].map(c), [0; 3]);
}

#[test]
fn un_combate_entre_dos_facciones_paga_monedas_al_heroe_ganador_y_al_perdedor() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    let (m0_ana, m0_beto) = (monedas_de(&x.n, ana.1), monedas_de(&x.n, beto.1));
    let r = atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(dato(&hechos(&x.n, "combate.resuelto")[0], "ganaElAtacante"), 1, "ana gana");
    // Las cuantías de `MONEDAS` (Combate §7): 500 al ganador y 150 al perdedor, con la primera vez del par a factor completo.
    let monedas = mc().monedas;
    assert_eq!((monedas_de(&x.n, ana.1) - m0_ana, monedas_de(&x.n, beto.1) - m0_beto), (monedas.ganador, monedas.perdedor));
    assert_eq!(x.n.estado().combate.encuentros.get(&(1, 2)), Some(&vec![10 * MIN]), "el encuentro del par queda anotado, con la Facción menor primero");
}

#[test]
fn el_mismo_par_de_facciones_paga_con_rendimientos_decrecientes_hasta_que_la_ventana_deja_de_pagar() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    let r = mc().monedas;
    let factor = |v: i64| (1_000_000 - r.rendimientos.caida_por_cada * (v - r.rendimientos.completas).max(0)).max(0) * i64::from(v < r.rendimientos.solo_experiencia_desde);
    let (mut cobrado, mut esperado) = (vec![], vec![]);
    for k in 1..=r.rendimientos.solo_experiencia_desde + 1 {
        let (m_ana, m_beto) = (monedas_de(&x.n, ana.1), monedas_de(&x.n, beto.1));
        // Cada tres minutos (el herido se cura a los dos): ana ataca a beto.
        let res = atacar(&mut x.n, (10 + 3 * k) * MIN, "ana", &format!("a{k}"), ana.1, ObjetivoAtaque::Ejercito(beto.0), false);
        assert!(res.aceptada(), "{res:?}");
        let gana_ana = dato(hechos(&x.n, "combate.resuelto").last().unwrap(), "ganaElAtacante") == 1;
        let (de_ana, de_beto) = if gana_ana { (r.ganador, r.perdedor) } else { (r.perdedor, r.ganador) };
        cobrado.push((monedas_de(&x.n, ana.1) - m_ana, monedas_de(&x.n, beto.1) - m_beto));
        esperado.push((de_ana * factor(k) / 1_000_000, de_beto * factor(k) / 1_000_000));
    }
    assert_eq!(cobrado, esperado);
    assert!(cobrado[0].0 > 0 && cobrado[r.rendimientos.completas as usize].0 < cobrado[0].0, "baja después de las completas");
    assert_eq!(cobrado[r.rendimientos.solo_experiencia_desde as usize - 1..], [(0, 0), (0, 0)], "desde `soloExperienciaDesde`, nada");
}

#[test]
fn un_heroe_sin_faccion_no_cobra_monedas() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    // El héroe de beto se queda sin Facción sin que su columna cambie de bando: sigue siendo un enemigo al que atacar, pero el diseño pide dos Facciones.
    assert!(x.n.aplicar_en(x.n.ahora(), admin("f", Comando::FijarFaccionDeHeroe { heroe: beto.1, faccion: None })).aceptada());
    let (m0_ana, m0_beto) = (monedas_de(&x.n, ana.1), monedas_de(&x.n, beto.1));
    let r = atacar(&mut x.n, 10 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(hechos(&x.n, "combate.resuelto").len(), 1);
    assert_eq!((monedas_de(&x.n, ana.1), monedas_de(&x.n, beto.1)), (m0_ana, m0_beto));
    assert!(x.n.estado().combate.encuentros.is_empty(), "y no anota ningún encuentro");
}

#[test]
fn las_ordenes_que_no_valen_se_rechazan_sin_rastro_y_en_su_orden() {
    let mut x = choque();
    let (ana, beto) = (x.ana, x.beto);
    let ataque = |o: ObjetivoAtaque, h: u64| Comando::Atacar { heroe: h, objetivo: o, declara_guerra: false };
    let otra = columna(&mut x.n, "gus", 3, c(10, 2));
    let lejana = columna(&mut x.n, "hugo", 2, c(30, 2));
    let personal_f2 = columna(&mut x.n, "ivan", 2, c(10, 2));
    x.n.avanzar_hasta(20 * MIN);
    let con = |x: &mut Choque, actor: &str, id: &str, c: Comando| {
        let antes = rastro(&x.n);
        let r = x.n.aplicar_en(20 * MIN, Peticion::nueva(actor, id, c));
        assert_eq!(rastro(&x.n), antes, "el rechazo «{id}» dejó rastro");
        codigo(&r)
    };
    // Autorización y existencia.
    assert_eq!(con(&mut x, "beto", "r1", ataque(ObjetivoAtaque::Ejercito(beto.0), ana.1)), rechazos::NO_AUTORIZADO, "el héroe es de otro");
    assert_eq!(con(&mut x, "ana", "r2", ataque(ObjetivoAtaque::Ejercito(beto.0), 9_999)), rechazos::HEROE_DESCONOCIDO);
    assert_eq!(con(&mut x, "ana", "r3", ataque(ObjetivoAtaque::Ejercito(9_999), ana.1)), rechazos::EJERCITO_DESCONOCIDO);
    assert_eq!(con(&mut x, "ana", "r4", ataque(ObjetivoAtaque::Ejercito(ana.0), ana.1)), rechazos::COMBATE_PROPIA, "no se ataca a la propia columna");
    // Alcance: a más de radioEncuentro (3).
    assert_eq!(con(&mut x, "ana", "r5", ataque(ObjetivoAtaque::Ejercito(lejana.0), ana.1)), rechazos::COMBATE_LEJOS);
    // Los míos y los aliados.
    assert_eq!(con(&mut x, "ana", "r6", ataque(ObjetivoAtaque::Ejercito(otra.0), ana.1)), rechazos::GUERRA_CONFIRMAR, "sin guerra no se ataca a otra Facción");
    // A la propia vasalla (o a la señora), ni con declaración (5D: la vasalla se rebela, la señora la libera). A un aliado, `declara_guerra` es una traición (`tests/diplomacia.rs`).
    assert!(x.n.aplicar_en(20 * MIN, admin("vasallaje", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(Relacion::Vasallaje) })).aceptada());
    assert_eq!(con(&mut x, "ana", "r7", Comando::Atacar { heroe: ana.1, objetivo: ObjetivoAtaque::Ejercito(otra.0), declara_guerra: true }), rechazos::COMBATE_VASALLAJE, "ni con declaración se ataca a la propia vasalla");
    // La clase: un ejército y una columna personal no combaten entre sí (las de administración nacen ejército).
    x.n.aplicar_en(20 * MIN, admin("sale", Comando::Estacionar { ejercito: personal_f2.0 }));
    // Avanzada: todavía no existe ninguna.
    assert_eq!(con(&mut x, "ana", "r8", ataque(ObjetivoAtaque::Avanzada(1), ana.1)), rechazos::COMBATE_AVANZADA_NO_EXISTE);
    // Una caravana, un campamento, una plaza y un pueblo que no existen.
    assert_eq!(con(&mut x, "ana", "r9", ataque(ObjetivoAtaque::Caravana(7), ana.1)), rechazos::CARAVANA_DESCONOCIDA);
    assert_eq!(con(&mut x, "ana", "r10", ataque(ObjetivoAtaque::Campamento(7), ana.1)), rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO);
    assert_eq!(con(&mut x, "ana", "r11", ataque(ObjetivoAtaque::Asentamiento(7), ana.1)), rechazos::ASENTAMIENTO_DESCONOCIDO);
    assert_eq!(con(&mut x, "ana", "r12", ataque(ObjetivoAtaque::Pueblo(7), ana.1)), rechazos::PUEBLO_DESCONOCIDO);
    // Una columna apartada por una batalla no se ataca ni ataca.
    assert!(x.n.columna_entra_en_batalla(20 * MIN, beto.0));
    assert_eq!(con(&mut x, "ana", "r13", ataque(ObjetivoAtaque::Ejercito(beto.0), ana.1)), rechazos::COMBATE_A_CUBIERTO);
    assert_eq!(con(&mut x, "beto", "r14", ataque(ObjetivoAtaque::Ejercito(ana.0), beto.1)), rechazos::COLUMNA_EN_BATALLA);
    assert!(x.n.columna_sale_de_batalla(20 * MIN, beto.0));
    // Todo lo que se rechazó dejó la partida como estaba: las tiradas siguen en cero.
    assert_eq!(x.n.estado().rng.estado(), rng_tras(0));
    // Al fin, sí.
    assert!(atacar(&mut x.n, 21 * MIN, "ana", "ok", ana.1, ObjetivoAtaque::Ejercito(beto.0), false).aceptada());
}

#[test]
fn declarar_la_guerra_al_atacar_la_deja_en_guerra_pero_solo_si_la_orden_vale() {
    let mut n = nucleo(40, 5);
    let (ana, beto) = (columna(&mut n, "ana", 1, c(10, 2)), columna(&mut n, "beto", 2, Punto::new(c(10, 2).x + 1_000, c(10, 2).y)));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto));
    assert_eq!(n.relacion(1, 2), None);
    // Una orden que falla por otra cosa no declara nada.
    let lejos = columna(&mut n, "gus", 3, c(30, 2));
    assert_eq!(codigo(&atacar(&mut n, MIN, "ana", "a0", ana.1, ObjetivoAtaque::Ejercito(lejos.0), true)), rechazos::COMBATE_LEJOS);
    assert_eq!(n.relacion(1, 3), None, "no se declaró la guerra");
    // Sin la declaración, no.
    assert_eq!(codigo(&atacar(&mut n, MIN, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), false)), rechazos::GUERRA_CONFIRMAR);
    // Con ella, ataca y la guerra queda.
    let r = atacar(&mut n, MIN, "ana", "a2", ana.1, ObjetivoAtaque::Ejercito(beto.0), true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!((n.relacion(1, 2), n.relacion(2, 1)), (Some(Relacion::Guerra), Some(Relacion::Guerra)));
    let g = hechos(&n, "diplomacia.guerra_declarada");
    assert_eq!((g.len(), dato(&g[0], "atacante"), dato(&g[0], "contra")), (1, 1, 2));
    // La guerra ya existe: los siguientes ataques no la vuelven a declarar.
    assert!(atacar(&mut n, 20 * MIN, "ana", "a3", ana.1, ObjetivoAtaque::Ejercito(beto.0), true).resultado != Resultado::Duplicada);
    assert_eq!(hechos(&n, "diplomacia.guerra_declarada").len(), 1);
}

#[test]
fn un_encuentro_exacto_de_dos_columnas_enemigas_se_convierte_en_combate_cuando_una_orden_lo_pide() {
    let mut n = nucleo(40, 5);
    let (ana, beto) = (columna(&mut n, "ana", 1, c(0, 2)), columna(&mut n, "beto", 2, c(39, 2)));
    dar(&mut n, "d1", ana.1, Tropa::EspadachinesBronce, completa(Tropa::EspadachinesBronce));
    dar(&mut n, "d2", beto.1, Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros));
    assert!(n.aplicar_en(0, comun::marchar("ana", "m1", ana.0, c(39, 2))).aceptada());
    assert!(n.aplicar_en(0, comun::marchar("beto", "m2", beto.0, c(0, 2))).aceptada());
    while hechos(&n, "ejercito.encuentro").is_empty() {
        n.avanzar_hasta(n.ahora() + 1_000);
        assert!(n.ahora() < 30 * MIN, "el encuentro no llegó");
    }
    let e = hechos(&n, "ejercito.encuentro");
    assert_eq!(e.len(), 1, "el encuentro es solo un hecho: nadie ataca por llegar");
    assert_eq!(n.estado().rng.estado(), rng_tras(0));
    // Un segundo después del cruce las dos siguen a ≤ radioEncuentro: la orden lo convierte en combate.
    let t = e[0].0 + 1_000;
    n.avanzar_hasta(t);
    let r = atacar(&mut n, t, "ana", "a1", ana.1, ObjetivoAtaque::Ejercito(beto.0), true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(hechos(&n, "combate.resuelto").len(), 1);
    assert_eq!(n.estado().rng.estado(), rng_tras(2));
}

// ───────────────────────────── 2. Campamentos de bandidos ─────────────────────────────

fn colocar(n: &mut Nucleo, id: &str, p: Punto, nivel: u8) -> u64 {
    let r = n.aplicar_en(n.ahora(), admin(id, Comando::ColocarBandidos { posicion: p, nivel }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

#[test]
fn atacar_un_campamento_de_bandidos_no_exige_guerra_gasta_una_tirada_y_su_oro_va_al_carro() {
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto));
    let cerca = Punto::new(c(10, 2).x + 1_000, c(10, 2).y);
    let b = colocar(&mut n, "b1", cerca, 2);
    assert_eq!(n.campamento_de_bandidos(b).map(|b| (b.nivel, b.posicion)), Some((2, cerca)));
    assert_eq!(n.cosas_en_el_espacio(), 2, "la columna y el campamento, una cosa fija del espacio");
    n.avanzar_hasta(5 * MIN);
    let rastro0 = rastro(&n);
    // El administrador solo; el nivel de 1 a 3.
    assert_eq!(codigo(&n.aplicar_en(5 * MIN, Peticion::nueva("ana", "x1", Comando::ColocarBandidos { posicion: cerca, nivel: 1 }))), rechazos::NO_AUTORIZADO);
    assert_eq!(codigo(&n.aplicar_en(5 * MIN, admin("x2", Comando::ColocarBandidos { posicion: cerca, nivel: 4 }))), rechazos::BANDIDOS_NIVEL_INVALIDO);
    assert_eq!(rastro(&n), rastro0);

    let r = atacar(&mut n, 5 * MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(b), false);
    assert!(r.aceptada(), "{r:?}");
    // Una tirada el ataque y una por entrada la tabla de objetos de su nivel (`BOTIN_OBJETOS.bandidos`, ninguna de `soloSiGana`).
    let tabla = objetos::Catalogo::default().botin.bandidos[&2].0.len();
    assert_eq!(n.estado().rng.estado(), rng_tras(1 + tabla), "el ataque a un campamento gasta una tirada, más las de su botín de objetos");
    let h = &hechos(&n, "combate.campamento_destruido")[0];
    assert_eq!((dato(h, "campamento"), dato(h, "nivel"), dato(h, "heridos")), (b as i64, 2, 0));
    assert!(n.campamento_de_bandidos(b).is_none(), "el campamento cae");
    // Nivel 2 (Generacion_Del_Mundo §13): 7 de madera y de piedra, 1 de trigo y 75 monedas para el héroe.
    let r = combate::Reglas::cargar();
    let nivel2 = &r.bandidos.niveles[1];
    let carga = &n.estado().ejercitos[&ana.0].columna.carga;
    assert_eq!([Madera, Piedra, Trigo].map(|x| carga[&x]), [nivel2.botin_por_heroe, nivel2.botin_por_heroe, nivel2.trigo_por_heroe], "el botín por héroe del nivel 2");
    assert!(!carga.contains_key(&Oro), "los bandidos ya no dan oro");
    assert_eq!(["madera", "piedra", "trigo"].map(|k| dato(h, k)), [nivel2.botin_por_heroe, nivel2.botin_por_heroe, nivel2.trigo_por_heroe]);
    assert_eq!((dato(h, "monedas"), n.heroe(ana.1).unwrap().heroe.monedas), (nivel2.monedas_por_heroe, militar::Reglas::cargar().heroe.monedas_iniciales + nivel2.monedas_por_heroe));
    assert_eq!(comun::logros_de_hechos(&n), vec![(Contador::BandidosCampamentosDestruidos, 1)], "el logro cuenta el campamento destruido (6B)");
    assert_eq!(n.cosas_en_el_espacio(), 1, "ya no está en el espacio");
    // Ya no existe.
    assert_eq!(codigo(&atacar(&mut n, 6 * MIN, "ana", "a2", ana.1, ObjetivoAtaque::Campamento(b), false)), rechazos::CAMPAMENTO_DE_BANDIDOS_DESCONOCIDO);
}

#[test]
fn un_heroe_solo_ataca_a_los_bandidos_pero_no_basta_para_un_campamento_de_nivel_uno_y_la_derrota_cuesta_heridas_y_la_mitad_del_carro() {
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    assert!(n.aplicar_en(0, admin("s", Comando::DarSuministro { ejercito: ana.0, recurso: Piedra, cantidad: 31_000 })).aceptada());
    // 15 de poder con tirada de ±15 %: como mucho 17,25 contra los 20 del nivel 1.
    let b = colocar(&mut n, "b1", Punto::new(c(10, 2).x, c(10, 2).y + 1_000), 1);
    let r = atacar(&mut n, MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(b), false);
    assert!(r.aceptada(), "{r:?}");
    let h = &hechos(&n, "combate.ataque_campamento_fallido")[0];
    assert_eq!((dato(h, "heridos"), dato(h, "carroPerdido"), dato(h, "monedas")), (1, 15_000, 0));
    assert!(n.campamento_de_bandidos(b).is_some(), "el campamento aguanta");
    assert!(n.heroe_herido(ana.1));
    assert_eq!(n.estado().ejercitos[&ana.0].columna.carga[&Piedra], 16_000, "pierde la mitad del carro, hacia abajo, y nadie se la queda");
}

#[test]
fn el_botin_de_los_bandidos_da_todo_a_los_ocho_primeros_de_la_ventana_y_desde_el_noveno_solo_monedas() {
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto));
    let r = combate::Reglas::cargar();
    let (completas, nivel1) = (r.bandidos.completas, &r.bandidos.niveles[0]);
    let madera = |n: &Nucleo| n.estado().ejercitos[&ana.0].columna.carga.get(&Madera).copied().unwrap_or(0);
    let monedas = |n: &Nucleo| n.heroe(ana.1).unwrap().heroe.monedas;
    let (mut maderas, mut pagas) = (vec![], vec![]);
    for k in 0..15 {
        let b = colocar(&mut n, &format!("b{k}"), Punto::new(c(10, 2).x + 1_000, c(10, 2).y), 1);
        let (m0, p0) = (madera(&n), monedas(&n));
        let res = atacar(&mut n, (k + 1) * MIN, "ana", &format!("a{k}"), ana.1, ObjetivoAtaque::Campamento(b), false);
        assert!(res.aceptada(), "{res:?}");
        maderas.push(madera(&n) - m0);
        pagas.push(monedas(&n) - p0);
    }
    assert_eq!(completas, 8);
    assert_eq!(maderas, (1..=15).map(|v| if v <= completas { nivel1.botin_por_heroe } else { 0 }).collect::<Vec<_>>(), "la madera, solo en las 8 primeras");
    assert_eq!(pagas, vec![nivel1.monedas_por_heroe; 15], "las monedas del nivel, siempre: ni caída del 9.º al 13.º ni «nada» desde el 14.º");
    // Pasadas 24 h desde las primeras, vuelve a dar todo.
    let b = colocar(&mut n, "bz", Punto::new(c(10, 2).x + 1_000, c(10, 2).y), 1);
    let antes = madera(&n);
    assert!(atacar(&mut n, 25 * 60 * MIN, "ana", "az", ana.1, ObjetivoAtaque::Campamento(b), false).aceptada());
    assert_eq!(madera(&n) - antes, nivel1.botin_por_heroe, "la ventana de 24 h se desliza");
}

/// Entrada 70 (Objetos_Del_Heroe §3.7): cada campamento destruido da al héroe la tabla de objetos de su nivel, tirada con el rng del estado justo
/// después del ataque, pero solo dentro de las destrucciones completas de su ventana de 24 h (`rendimientos.completas`); las siguientes ya no tiran la tabla.
#[test]
fn los_bandidos_dan_la_tabla_de_objetos_de_su_nivel_solo_dentro_de_las_completas_de_la_ventana() {
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto));
    let completas = combate::Reglas::cargar().bandidos.completas as usize;
    let tablas = objetos::Catalogo::default().botin.bandidos;
    let mut esperado = Vec::new();
    for k in 0..completas + 2 {
        let nivel = (k % 2 + 1) as u8;
        let b = colocar(&mut n, &format!("b{k}"), Punto::new(c(10, 2).x + 1_000, c(10, 2).y), nivel);
        let mut rng = Rng::nuevo(n.estado().rng.estado());
        rng.siguiente();
        if k < completas {
            let sale = tablas[&nivel].tirar(false, &mut rng);
            if !sale.is_empty() {
                esperado.push(comun::Botin { heroe: ana.1, origen: "bandidos".into(), mochila: sale, almacen: vec![], perdido: vec![] });
            }
        }
        let r = atacar(&mut n, (k as i64 + 1) * MIN, "ana", &format!("a{k}"), ana.1, ObjetivoAtaque::Campamento(b), false);
        assert!(r.aceptada() && n.campamento_de_bandidos(b).is_none(), "{r:?}");
        assert_eq!(n.estado().rng.estado(), rng.estado(), "destrucción {}: la tirada del ataque y, si es completa, las de su tabla", k + 1);
    }
    assert!(!esperado.is_empty(), "con esta semilla sale algo");
    assert_eq!(comun::botines(&n), esperado);
    let piezas: u32 = n.heroe(ana.1).unwrap().heroe.mochila.casillas.values().map(|c| c.cantidad).sum();
    assert_eq!(piezas, esperado.iter().flat_map(|b| &b.mochila).map(|(_, c)| c).sum::<u32>(), "todo a su mochila");
}

#[test]
fn un_campamento_de_bandidos_no_se_ataca_ni_se_coloca_junto_a_otro_combate_prohibido() {
    // Sin mundo no hay campamentos de mercenarios: la protección se prueba en las pruebas del mundo real; aquí, la distancia.
    let mut n = nucleo(40, 5);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    let lejos = colocar(&mut n, "b1", c(30, 2), 3);
    let r = n.aplicar_en(MIN, Peticion::nueva("ana", "a1", Comando::Atacar { heroe: ana.1, objetivo: ObjetivoAtaque::Campamento(lejos), declara_guerra: false }));
    assert_eq!(codigo(&r), rechazos::COMBATE_LEJOS);
}

// ───────────────────────────── 3. Foto, hash y determinismo ─────────────────────────────

#[test]
fn el_estado_del_combate_va_en_la_foto_y_cualquier_campo_cambia_el_hash() {
    use nucleo::{CampamentoBandidos, GuarnicionDePueblo, OrigenBandidos, Reglas};
    let reglas = Reglas::default();
    let mut base = nucleo::Estado::nuevo(reglas.clone(), "h".into(), 1, 0);
    base.combate.bandidos.insert(1, CampamentoBandidos { id: 1, posicion: Punto::new(10, 20), nivel: 2, origen: OrigenBandidos::Plaza(4), bosque: Some(3), ultimo_saqueo: Some(8_000) });
    base.combate.bandidos.insert(2, CampamentoBandidos { id: 2, posicion: Punto::new(-10, 20), nivel: 3, origen: OrigenBandidos::Anillo(1), bosque: None, ultimo_saqueo: None });
    base.combate.bandidos.insert(3, CampamentoBandidos { id: 3, posicion: Punto::new(0, 0), nivel: 1, origen: OrigenBandidos::Veta(5), bosque: None, ultimo_saqueo: None });
    base.combate.bandidos.insert(4, CampamentoBandidos { id: 4, posicion: Punto::new(1, 1), nivel: 1, origen: OrigenBandidos::Admin, bosque: None, ultimo_saqueo: None });
    base.combate.bandidos.insert(5, CampamentoBandidos { id: 5, posicion: Punto::new(2, 2), nivel: 1, origen: OrigenBandidos::Fundacional(4), bosque: None, ultimo_saqueo: None });
    base.combate.bandidos.insert(6, CampamentoBandidos { id: 6, posicion: Punto::new(3, 3), nivel: 1, origen: OrigenBandidos::Descontento(4), bosque: None, ultimo_saqueo: None });
    base.combate.siguiente_bandidos = 7;
    base.combate.reaparecen.insert(4, 3_600_000);
    base.combate.anillos.insert(1, 600_000);
    base.combate.guarniciones.insert(9, GuarnicionDePueblo { escuadra: combate::pueblo::guarnicion_de_serie(&mc(), 12, false, 0), repone_en: Some(7_000) });
    base.combate.destruidos.insert(6, vec![100, 200]);
    base.combate.descontento.insert(4, nucleo::PlazosDeDescontento { ancla: Some(1_000), reintento_en: Some(2_000), aparece_en: Some(3_000), dispersa_en: Some(4_000) });
    base.combate.encuentros.insert((1, 2), vec![300, 400]);
    base.combate.encuentros.insert((2, 5), vec![500]);
    let bytes = base.serializar();
    assert_eq!(&bytes[..5], b"BAN90");
    let vuelta = nucleo::Estado::deserializar(&bytes, &reglas, "h").unwrap();
    assert_eq!(vuelta.combate, base.combate);
    assert_eq!(vuelta.serializar(), bytes, "serializar → deserializar → serializar es idéntico");
    let mut vistos = std::collections::HashSet::from([base.hash()]);
    type Cambio = Box<dyn Fn(&mut nucleo::EstadoCombate)>;
    let cambios: Vec<(&str, Cambio)> = vec![
        ("posición del campamento", Box::new(|c| c.bandidos.get_mut(&1).unwrap().posicion = Punto::new(11, 20))),
        ("nivel", Box::new(|c| c.bandidos.get_mut(&1).unwrap().nivel = 3)),
        ("origen", Box::new(|c| c.bandidos.get_mut(&1).unwrap().origen = OrigenBandidos::Plaza(5))),
        ("bosque", Box::new(|c| c.bandidos.get_mut(&1).unwrap().bosque = None)),
        ("último saqueo", Box::new(|c| c.bandidos.get_mut(&1).unwrap().ultimo_saqueo = None)),
        ("un campamento menos", Box::new(|c| drop(c.bandidos.remove(&4)))),
        ("origen interior", Box::new(|c| c.bandidos.get_mut(&5).unwrap().origen = OrigenBandidos::Descontento(4))),
        ("plaza del origen interior", Box::new(|c| c.bandidos.get_mut(&6).unwrap().origen = OrigenBandidos::Descontento(5))),
        ("contador de ids", Box::new(|c| c.siguiente_bandidos = 8)),
        ("reaparición de la plaza", Box::new(|c| c.reaparecen.insert(4, 3_600_001).map(drop).unwrap())),
        ("cita del anillo", Box::new(|c| c.anillos.insert(1, 600_001).map(drop).unwrap())),
        ("ancla de descontento", Box::new(|c| c.descontento.get_mut(&4).unwrap().ancla = None)),
        ("reintento de descontento", Box::new(|c| c.descontento.get_mut(&4).unwrap().reintento_en = None)),
        ("cita de aparición de descontento", Box::new(|c| c.descontento.get_mut(&4).unwrap().aparece_en = None)),
        ("cita de dispersión de descontento", Box::new(|c| c.descontento.get_mut(&4).unwrap().dispersa_en = None)),
        ("plazos de descontento de otra plaza", Box::new(|c| drop(c.descontento.remove(&4)))),
        ("guarnición del pueblo", Box::new(|c| c.guarniciones.get_mut(&9).unwrap().escuadra.cantidad -= 1)),
        ("reposición de la guarnición", Box::new(|c| c.guarniciones.get_mut(&9).unwrap().repone_en = None)),
        ("héroe que destruyó", Box::new(|c| c.destruidos.get_mut(&6).unwrap().push(300))),
        ("instante de un encuentro", Box::new(|c| c.encuentros.get_mut(&(1, 2)).unwrap().push(600))),
        ("par de Facciones de un encuentro", Box::new(|c| drop(c.encuentros.remove(&(2, 5))))),
    ];
    for (nombre, f) in cambios {
        let mut s = nucleo::Estado::deserializar(&bytes, &reglas, "h").unwrap();
        f(&mut s.combate);
        assert!(vistos.insert(s.hash()), "el hash no cambió (o coincidió con otro cambio) al tocar {nombre}");
    }
    // Una carga nueva de la cola va y vuelve.
    let mut con_cola = nucleo::Estado::deserializar(&bytes, &reglas, "h").unwrap();
    for (i, s) in [nucleo::SucesoCombate::BandidosDeLaPlaza, nucleo::SucesoCombate::BandidosDelAnillo, nucleo::SucesoCombate::FinProteccion, nucleo::SucesoCombate::FinOcupacion, nucleo::SucesoCombate::ReponeGuarnicion, nucleo::SucesoCombate::DescontentoAparece, nucleo::SucesoCombate::DescontentoDispersa].into_iter().enumerate() {
        con_cola.cola.programar(100 + i as i64, nucleo::PRIO_BANDIDOS, con_cola.generaciones.clave(i as u64 + 1), nucleo::Carga::Combate(s));
    }
    let bytes = con_cola.serializar();
    let otra = nucleo::Estado::deserializar(&bytes, &reglas, "h").unwrap();
    assert_eq!(otra.serializar(), bytes);
    assert_eq!(otra.cola.len(), 7);
}

// ═════════════════════════════ El mundo real ═════════════════════════════

use asentamiento::catalogo::Tipo;
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::Mundo;
use nucleo::{Ajustes, Arranque, Reglas};
use rutas::Rutas;
use std::sync::Arc;

const HORA: Instante = 60 * MIN;
/// La convocatoria de 30 s con la que empieza un saqueo (`ORDEN_PUBLICO.saqueo`, Orden_Publico §7.6): la caravana se para y, al acabar, se decide.
const CONVOCATORIA: Instante = 30_000;
const DIA: Instante = 24 * HORA;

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

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

/// El campamento de mercenarios más cercano a `p` (índice del artefacto).
fn campamento_mas_cercano(m: &Mundo, p: Punto) -> u32 {
    (0..m.campamentos().len()).min_by_key(|&i| campamento(m, i).dist2(p)).unwrap() as u32
}

/// Un sitio verde con mucho bosque junto al campamento `i`, con campo abierto al este ([`comun::real::sitio_rico`]): una plaza que no cae en ruinas por falta de
/// madera y de la que se sale sin cruzar el anillo de bandidos del campamento.
fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    comun::real::sitio_rico(n, m, i, faccion)
}

fn fundar(n: &mut Nucleo, t: Instante, nombre: &str, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, admin(&format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e })).aceptada());
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("f-{nombre}"), Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

/// Dos plazas de Facciones distintas (F1 con «ana» junto al campamento 0, F2 con «beto» junto al 3). El tiempo corre solo cuando se pide.
struct Esc {
    n: Nucleo,
    a: u64,
    b: u64,
    cuenta: u64,
    /// El instante de las órdenes que se dan, si no es el de ahora (los guiones dan sus órdenes en instantes fijos, sea cual sea el modo de avanzar).
    fijo: Option<Instante>,
}

impl Esc {
    fn t(&self) -> Instante {
        self.fijo.unwrap_or(self.n.ahora())
    }
    fn peticion(&mut self, actor: &str, c: Comando) -> Peticion {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        // Andamiaje (5E): una orden de plaza de quien mandaba en ella antes del sistema 5 se da como administración (`comun::mandaba`).
        if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) {
            p.de_admin()
        } else {
            p
        }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        let (t, p) = (self.t(), self.peticion(actor, c));
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn rechazada(&mut self, actor: &str, c: Comando) -> &'static str {
        let r = self.ord(actor, c);
        codigo(&r)
    }
    /// Da las órdenes que siguen en el instante `t`, sin mover el reloj antes.
    fn en(&mut self, t: Instante) -> &mut Self {
        self.fijo = Some(t);
        self
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    /// Deja pasar el día de protección con que nacen las plazas (Doc 1.2): fundadas en el instante 0, se pueden asediar desde `DIA`.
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
    /// Un héroe de la cuenta, ciudadano de `faccion`, que reside en la plaza y está dentro. Nace en el campamento más cercano.
    fn heroe_en(&mut self, m: &Mundo, cuenta: &str, faccion: u32, plaza: u64) -> u64 {
        let campamento = campamento_mas_cercano(m, self.pos(plaza));
        let h = self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        h
    }
    /// Una escuadra completa de esa tropa para el héroe, en su campamento, y su loadout activo (el «Default») la lleva: defiende en persona.
    fn defensor(&mut self, heroe: u64, tropas: &[Tropa]) -> Vec<u64> {
        let ids: Vec<u64> = tropas.iter().map(|&t| self.ok("admin", Comando::DarEscuadra { heroe, tropa: t, cantidad: completa(t) }).creadas[0]).collect();
        let loadout = self.n.heroe(heroe).unwrap().heroe.loadouts[0].id;
        self.ok("admin", Comando::GuardarLoadout { heroe, loadout: Some(loadout), nombre: "Default".into(), escuadras: ids.clone(), activo: Some(true) });
        ids
    }
    /// Un ejército de administración de `cuenta`/`faccion` a 2 u de `p`, con las tropas dadas.
    fn ejercito(&mut self, cuenta: &str, faccion: u32, p: Punto, tropas: &[Tropa]) -> (u64, u64) {
        let t = self.t();
        let (col, h) = columna_en(&mut self.n, t, cuenta, faccion, Punto::new(p.x + 1_000, p.y));
        for &t in tropas {
            self.ok("admin", Comando::DarEscuadra { heroe: h, tropa: t, cantidad: completa(t) });
        }
        (col, h)
    }
    fn atacar(&mut self, actor: &str, heroe: u64, objetivo: ObjetivoAtaque, guerra: bool) -> Respuesta {
        let t = self.t();
        self.cuenta += 1;
        atacar(&mut self.n, t, actor, &format!("o{}", self.cuenta), heroe, objetivo, guerra)
    }
}

fn montar(m: &M, semilla: u64, con_mercado: bool) -> Esc {
    montar_sobre(Nucleo::nuevo(arranque(m, semilla)), m, con_mercado)
}

/// Como [`montar`], con la plaza B de la misma Facción que la A (una caravana sin encargo solo va a plazas de su Facción).
fn montar_hermanas(m: &M, semilla: u64, con_mercado: bool) -> Esc {
    montar_en(Nucleo::nuevo(arranque(m, semilla)), m, con_mercado, 0, 1)
}

/// Como [`montar`], con la plaza B junto al campamento 3, lejos de la A (un camino largo entre las dos, fuera de toda zona a mitad), y de la misma Facción que la A.
fn montar_hermanas_lejos(m: &M, semilla: u64, con_mercado: bool) -> Esc {
    montar_en(Nucleo::nuevo(arranque(m, semilla)), m, con_mercado, 3, 1)
}

fn montar_sobre(n: Nucleo, m: &M, con_mercado: bool) -> Esc {
    montar_en(n, m, con_mercado, 0, 2)
}

/// Las dos plazas: la A junto al campamento 0 y la B junto al campamento `campamento_b`. Por defecto vecinas (el 0): la que se conquista queda cerca de la capital del conquistador
/// (desde 5C su mantenimiento crece con la distancia a ella, y a más de 1.000 u cae en ruinas en horas). La B es de la Facción `faccion_b`.
fn montar_en(mut n: Nucleo, m: &M, con_mercado: bool, campamento_b: usize, faccion_b: u32) -> Esc {
    if faccion_b == 1 {
        assert!(n.aplicar_en(0, admin("nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 })).aceptada());
    }
    let pa = sitio_rico(&n, &m.0, 0, 1);
    let a = fundar(&mut n, 0, "a", "ana", 1, pa);
    let pb = sitio_rico(&n, &m.0, campamento_b, faccion_b);
    let b = fundar(&mut n, 0, "b", "beto", faccion_b, pb);
    let mut e = Esc { n, a, b, cuenta: 0, fijo: None };
    // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
    for plaza in [a, b] {
        e.ok("admin", comun::acceso(plaza, true, true, false));
    }
    if con_mercado {
        for plaza in [a, b] {
            e.dar(plaza, Madera, 350_000);
            e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
        }
        e.avanzar(9 * HORA);
        for plaza in [a, b] {
            assert!(e.n.economia(plaza).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Mercado && x.activo()), "el Mercado de as-{plaza} debería estar activo");
        }
    } else {
        e.avanzar(2 * HORA);
    }
    e
}

fn almacen(n: &Nucleo, plaza: u64, r: Recurso) -> i64 {
    n.economia(plaza).unwrap().almacen.cantidad(r)
}

// ───────────────────────────── 4. Asedio y conquista ─────────────────────────────

/// La plaza B con su dueño «beto» dentro, que la defiende en persona con su loadout, y un ejército de «ana» a su puerta.
struct Asedio {
    e: Esc,
    beto: u64,
    ana: (u64, u64),
}

fn asedio(m: &'static M, semilla: u64, defensa: &[Tropa], ataque: &[Tropa]) -> Asedio {
    // La caída de la B deja a la Facción de «beto» sin plazas, y sus residentes sin plaza suben la demanda del anillo del campamento 0, que crea uno en el mismo
    // instante (desde 2026-11-03 el anillo arranca con 5 y la demanda pide 8). Con el máximo en el mínimo el anillo no se mueve y la cuenta de tiradas es solo la
    // del asedio; la subida de la demanda la prueban las del anillo.
    let mut reglas = Reglas::default();
    let combate = Arc::make_mut(&mut reglas.economia.combate);
    combate.bandidos.anillo_maximo = combate.bandidos.anillo_minimo;
    // El defensor lleva más de lo que cabe en los 14 con que nace un héroe.
    let mut e = montar_sobre(Nucleo::nuevo(Arranque { reglas: comun::con_liderazgo_de_tope(reglas), ..arranque(m, semilla) }), m, false);
    e.sin_proteccion();
    let b = e.b;
    let beto = e.heroe_en(&m.0, "beto", 2, b);
    if !defensa.is_empty() {
        e.defensor(beto, defensa);
    }
    let ana = e.ejercito("ana", 1, e.pos(b), ataque);
    Asedio { e, beto, ana }
}

#[test]
fn un_asedio_que_gana_conquista_la_plaza_la_deja_protegida_y_ocupada_y_desaloja_a_los_defensores() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (b, beto, ana) = (s.e.b, s.beto, s.ana);
    let vieja_zona = s.e.n.radio_zona(b).unwrap();
    let poblacion = s.e.n.economia(b).unwrap().poblacion.clone();
    let edificios_activos = s.e.n.economia(b).unwrap().edificios.iter().filter(|x| x.activo()).count();
    let t = s.e.n.ahora();
    let (v0, rastro0) = (s.e.n.version(), rastro(&s.e.n));

    // Sin guerra no se asedia; con la declaración, sí.
    assert_eq!(codigo(&s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::GUERRA_CONFIRMAR);
    assert_eq!(rastro(&s.e.n), rastro0, "el rechazo no dejó rastro");
    let rng_antes = s.e.n.estado().rng.estado();
    let r = s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(s.e.n.version(), v0 + 1);
    // Abrir el asedio no tira nada: se resuelve con números al acabar su convocatoria de 30 s (M8).
    assert_eq!((s.e.n.estado().rng.estado(), s.e.n.estado().asentamientos[&b].faccion), (rng_antes, 2));
    tras_la_convocatoria(&mut s.e.n);
    let t = t + 30_000;
    let mut espejo = Rng::nuevo(rng_antes);
    (0..2).for_each(|_| {
        espejo.siguiente();
    });
    assert_eq!(s.e.n.estado().rng.estado(), espejo.estado(), "un asedio con defensores gasta dos tiradas");

    // La ciudad cambia de dueño y se saquea (Combate §8).
    let a = &s.e.n.estado().asentamientos[&b];
    assert_eq!(a.faccion, 1);
    assert_eq!((a.protegida_hasta, a.ocupada_hasta), (Some(t + 24 * HORA), Some(t + 90 * MIN)));
    assert!(a.economia.ocupado && s.e.n.plaza_protegida(b));
    assert_eq!(nucleo::proyeccion::ficha_de_asentamiento(a, &[], None).protegida_hasta_ms, Some(t + 24 * HORA), "la protección tras la conquista también se ve desde fuera");
    assert!(a.economia.poblacion.pesants <= poblacion.pesants * 3 / 4 && a.economia.poblacion.restos == [0; 3], "pierde el 25 % y queda en personas enteras, sin restos");
    assert!(a.economia.edificios.iter().any(|x| x.danado), "algún edificio queda dañado");
    assert!(a.economia.edificios.iter().filter(|x| x.activo()).count() < edificios_activos);
    assert_eq!(a.radio, vieja_zona, "la zona no cambia");
    // El hecho del asedio y el de la conquista.
    let h = &hechos(&s.e.n, "combate.asedio_conquista")[0];
    assert_eq!((h.1.clone(), dato(h, "faccionAtacante"), dato(h, "faccionDefensora")), (vec![ana.0], 1, 2));
    let c = &hechos(&s.e.n, "asentamiento.conquistada")[0];
    assert_eq!((c.2.clone(), dato(c, "faccion"), dato(c, "faccionAnterior"), dato(c, "ocupadaHasta")), (vec![b], 1, 2, t + 90 * MIN));
    assert_eq!(hechos(&s.e.n, "faccion.derrotada").iter().map(|f| dato(f, "faccion")).collect::<Vec<_>>(), vec![2], "era la única plaza de la Facción 2");
    // `derrotadaPor` (5C) y la experiencia de la conquista para el conquistador (10).
    assert_eq!(s.e.n.faccion(2).unwrap().derrota, Some(politica::faccion::Derrota::Por(1)));
    let conquista: Vec<(i64, i64)> = hechos(&s.e.n, "faccion.experiencia").iter().filter(|h| dato(h, "motivo") == 5).map(|h| (dato(h, "faccion"), dato(h, "cantidad"))).collect();
    assert_eq!(conquista, vec![(1, 10_000)]);
    // Y la del combate, si fue digno (el más débil con la mitad del poder del más fuerte o más): 2,5 por héroe que combatió, a su Facción.
    let (pa, pd) = (dato(h, "poderAtacante"), dato(h, "poderDefensor"));
    let digno = pa.min(pd) as i128 * 2 >= pa.max(pd) as i128;
    let combate: Vec<(i64, i64)> = hechos(&s.e.n, "faccion.experiencia").iter().filter(|h| dato(h, "motivo") == 2).map(|h| (dato(h, "faccion"), dato(h, "cantidad"))).collect();
    assert_eq!(combate, if digno { vec![(1, 2_500), (2, 2_500)] } else { vec![] }, "poderes {pa} y {pd}");
    // El defensor herido (defendió en persona y la plaza cayó), desalojado: reside en el campamento más cercano, nace una columna personal con lo que le
    // sobrevivió y la Facción de la plaza, a la puerta, y su campamento queda a 0.
    let h = s.e.n.heroe(beto).unwrap();
    assert!(s.e.n.heroe_herido(beto));
    assert_eq!(h.heroe.residencia, Some(Residencia::Campamento(campamento_mas_cercano(&m.0, s.e.pos(b)))));
    let Ubicacion::Columna(salida) = h.heroe.presencia.ubicacion else { panic!("sale a la calle: {:?}", h.heroe.presencia.ubicacion) };
    let col = s.e.n.ejercito(salida).unwrap();
    assert_eq!((col.columna.faccion, col.columna.participantes.len(), col.posicion), (Some(2), 1, s.e.n.al_borde(s.e.pos(b))));
    assert_eq!(col.columna.escuadras.len(), 1);
    assert!(s.e.n.soldados_de_columna(salida).unwrap() > 0 && col.columna.carga.is_empty());
    assert_eq!(hechos(&s.e.n, "heroe.desalojado").len(), 2, "beto y el fundador, que reside en ella desde la fundación (5B)");
    // Los plazos son eventos: la ocupación acaba a la hora y media y la protección a las 24 h.
    assert!(s.e.n.plaza_protegida(b));
    s.e.n.avanzar_hasta(t + 90 * MIN - 1);
    assert!(s.e.n.estado().asentamientos[&b].economia.ocupado);
    s.e.n.avanzar_hasta(t + 90 * MIN);
    let a = &s.e.n.estado().asentamientos[&b];
    assert!(!a.economia.ocupado && a.ocupada_hasta.is_none() && a.protegida_hasta.is_some());
    assert_eq!(hechos(&s.e.n, "asentamiento.ocupacion_terminada")[0].0, t + 90 * MIN);
    // Mientras está protegida, un tercero no la asedia (aunque esté en guerra): ni deja rastro ni gasta una tirada.
    let gus = s.e.ejercito("gus", 3, s.e.pos(b), &[Tropa::EspadachinesBronce]);
    s.e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(Relacion::Guerra) });
    let rastro1 = rastro(&s.e.n);
    assert_eq!(codigo(&s.e.atacar("gus", gus.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::COMBATE_PLAZA_PROTEGIDA);
    assert_eq!(rastro(&s.e.n), rastro1);
    s.e.n.avanzar_hasta(t + 24 * HORA - 1);
    assert!(s.e.n.plaza_protegida(b));
    s.e.n.avanzar_hasta(t + 24 * HORA);
    assert!(!s.e.n.plaza_protegida(b) && s.e.n.estado().asentamientos[&b].protegida_hasta.is_none());
    assert_eq!(hechos(&s.e.n, "asentamiento.proteccion_terminada").iter().filter(|h| h.2 == vec![b]).map(|h| h.0).collect::<Vec<_>>(), vec![DIA, t + 24 * HORA], "la de la fundación y la de la conquista");
    // Pasadas las 24 h, sí: y la propia plaza de ana no se asedia.
    assert_eq!(codigo(&s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::COMBATE_PLAZA_PROPIA);
}

/// Una plaza recién fundada nace protegida un día, como una recién conquistada (Doc 1.2, 5.12.9; decisión del autor, 2026-10-24): el mismo plazo y el mismo evento.
#[test]
fn una_plaza_recien_fundada_nace_protegida_un_dia_y_luego_se_la_puede_asediar() {
    let m = con_mundo!();
    let mut e = montar(m, 7, false);
    let b = e.b;
    assert_eq!((e.n.estado().asentamientos[&b].fundado_en, e.n.protegida_hasta(b)), (0, Some(DIA)));
    assert!(e.n.plaza_protegida(b) && e.n.ocupada_hasta(b).is_none(), "protegida, sin ventana de ocupación");
    let ana = e.ejercito("ana", 1, e.pos(b), &[Tropa::EspadachinesBronce]);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let rastro0 = rastro(&e.n);
    assert_eq!(codigo(&e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::COMBATE_PLAZA_PROTEGIDA);
    assert_eq!(rastro(&e.n), rastro0, "rebota sin rastro ni tirada");
    e.n.avanzar_hasta(DIA - 1);
    assert!(e.n.plaza_protegida(b));
    e.n.avanzar_hasta(DIA);
    assert!(!e.n.plaza_protegida(b) && e.n.protegida_hasta(b).is_none());
    assert_eq!(hechos(&e.n, "asentamiento.proteccion_terminada").iter().filter(|h| h.2 == vec![b]).map(|h| h.0).collect::<Vec<_>>(), vec![DIA]);
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), false).aceptada(), "pasado el día, sí");
    tras_la_convocatoria(&mut e.n);
}

/// Combate §8.1: la conquista con números se lleva el 30 % del oro de la plaza sin Tesoro y llega directo a la plaza de residencia del héroe atacante (hasta donde quepa).
#[test]
fn la_conquista_con_numeros_se_lleva_el_30_por_ciento_del_oro_a_la_plaza_de_residencia_del_atacante() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (a, b, ana) = (s.e.a, s.e.b, s.ana);
    s.e.dar(b, Oro, 800_000);
    s.e.ok("admin", Comando::FijarResidencia { heroe: ana.1, residencia: Some(Residencia::Asentamiento(a as u32)) });
    let (oro_a, oro_b) = (almacen(&s.e.n, a, Oro), almacen(&s.e.n, b, Oro));
    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    assert_eq!(s.e.n.estado().asentamientos[&b].faccion, 1, "la plaza cae");
    let robado = oro_b * 3 / 10 / 1_000 * 1_000;
    assert_eq!(almacen(&s.e.n, b, Oro), oro_b - robado);
    assert_eq!(almacen(&s.e.n, a, Oro), oro_a + robado.min(s.e.n.economia(a).unwrap().almacen.capacidad(Oro) - oro_a), "llega directo; lo que no cabe, se pierde");
    assert!(robado > 0 && s.e.n.ejercito(ana.0).unwrap().columna.carga.get(&Oro).is_none_or(|&o| o == 0), "no va en carros");
    assert_eq!(s.e.n.estado().asentamientos[&b].economia.tesoro_sin_saqueo_hasta, Some(s.e.n.ahora() + 24 * HORA));
}

#[test]
fn un_asedio_que_pierde_hiere_a_todo_el_ejercito_y_la_chatarra_se_queda_en_la_plaza() {
    let m = con_mundo!();
    // Semilla 10: con el mundo sin bandidos fijos junto a los campamentos (2026-10-28), en la 7 la tirada daba la plaza por perdida.
    let mut s = asedio(m, 10, &[Tropa::ArquerosCompuesto], &[Tropa::EspadachinesBronce]);
    let (b, beto, ana) = (s.e.b, s.beto, s.ana);
    // Un segundo héroe en el ejército de ana: también queda herido, hayan entrado en la batalla o no.
    let segundo = {
        let campamento = campamento_mas_cercano(&m.0, s.e.pos(b));
        let h = s.e.ok("carla", Comando::CrearHeroe { cuenta: "carla".into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        s.e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        s.e.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Columna(ana.0) });
        h
    };
    let metal0: i64 = [ChatarraCobre, ChatarraBronce, ChatarraHierro].iter().map(|&r| almacen(&s.e.n, b, r)).sum();
    let r = s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true);
    assert!(r.aceptada(), "{r:?}");
    tras_la_convocatoria(&mut s.e.n);
    let h = &hechos(&s.e.n, "combate.asedio_resistido")[0];
    assert!(dato(h, "poderDefensor") > dato(h, "poderAtacante"), "{h:?}");
    assert_eq!(h.2, vec![b], "se cuenta a la plaza si resiste");
    let a = &s.e.n.estado().asentamientos[&b];
    assert_eq!((a.faccion, a.protegida_hasta, a.ocupada_hasta, a.economia.ocupado), (2, None, None, false), "la plaza no cae");
    assert!(s.e.n.heroe_herido(ana.1) && s.e.n.heroe_herido(segundo), "todos los participantes del ejército quedan heridos");
    assert!(!s.e.n.heroe_herido(beto), "los defensores no");
    assert_eq!(s.e.n.heroe(beto).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(b as u32));
    // La chatarra de las bajas de los dos bandos va al almacén de la plaza que resiste.
    let metal: i64 = [ChatarraCobre, ChatarraBronce, ChatarraHierro].iter().map(|&r| almacen(&s.e.n, b, r)).sum();
    assert_eq!(metal - metal0, dato(h, "chatarra"));
    assert!(dato(h, "chatarra") > 0, "los espadachines de bronce que caen dejan chatarra");
    assert_eq!(s.e.n.estado().ejercitos[&ana.0].columna.carga.len(), 0);
}

/// Sin servidores de batalla, el asedio abre la misma convocatoria de 30 s que con Unity (Batalla_Unity_Ciclo §4 y §7; calibración del sistema 4, M8): otra columna de la Facción a
/// `radioEncuentro` se une con `UnirseABatalla` y, al vencer la convocatoria, se resuelve con números con todas. La de ana sola no basta (el asedio de arriba lo resiste beto).
#[test]
fn un_asedio_con_numeros_abre_30_s_de_convocatoria_y_cae_con_todas_las_columnas_que_se_unen() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::ArquerosCompuesto], &[Tropa::EspadachinesBronce]);
    let (b, ana) = (s.e.b, s.ana);
    let carla = s.e.ejercito("carla", 1, s.e.pos(b), &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let t = s.e.n.ahora();
    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    let id = s.e.n.batallas_activas().next().expect("el asedio abre su batalla").id;
    assert_eq!(s.e.n.batalla(id).unwrap().convocatoria_hasta, Some(t + 30_000));
    assert!(s.e.n.estado().ejercitos[&ana.0].en_batalla, "la columna queda apartada mientras dura la convocatoria");
    assert_eq!(s.e.n.estado().asentamientos[&b].faccion, 2, "abrir no resuelve");
    s.e.n.avanzar_hasta(t + 10_000);
    s.e.ok("carla", Comando::UnirseABatalla { heroe: carla.1, batalla: id, lado: None, escuadras: vec![] });
    s.e.n.avanzar_hasta(t + 30_000 - 1);
    assert!(hechos(&s.e.n, "combate.asedio_conquista").is_empty() && hechos(&s.e.n, "combate.asedio_resistido").is_empty());
    s.e.n.avanzar_hasta(t + 30_000);
    let h = &hechos(&s.e.n, "combate.asedio_conquista")[0];
    assert_eq!((h.0, dato(h, "columnas"), h.1.clone()), (t + 30_000, 2, vec![ana.0, carla.0]), "cae con las dos columnas");
    assert_eq!(s.e.n.estado().asentamientos[&b].faccion, 1);
    let batalla = s.e.n.batalla(id).unwrap();
    assert_eq!((batalla.estado, batalla.resultado.is_none()), (combate::ciclo::EstadoBatalla::Aplicada, true), "aplicada sin resultado de Unity");
    assert_eq!(hechos(&s.e.n, "batalla.aplicada").len(), 1);
    assert!(!s.e.n.estado().ejercitos[&ana.0].en_batalla && !s.e.n.estado().ejercitos[&carla.0].en_batalla, "vuelven al mundo");
    // Pasada la convocatoria ya no se entra: la batalla está cerrada.
    let tarde = s.e.ejercito("dario", 1, s.e.pos(b), &[Tropa::EspadachinesBronce]);
    assert_eq!(codigo(&s.e.ord("dario", Comando::UnirseABatalla { heroe: tarde.1, batalla: id, lado: None, escuadras: vec![] })), rechazos::BATALLA_NO_EXISTE);
}

#[test]
fn una_plaza_sin_defensores_con_soldados_cae_sin_combate_ni_tirada_y_sin_heridos() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[], &[Tropa::EspadachinesBronce]);
    let (b, beto, ana) = (s.e.b, s.beto, s.ana);
    // Un héroe sin escuadras no basta para defender; uno sin tropa no abre un asedio.
    let sin_soldados = s.e.ejercito("ivan", 1, s.e.pos(b), &[]);
    assert_eq!(codigo(&s.e.atacar("ivan", sin_soldados.1, ObjetivoAtaque::Asentamiento(b), true)), rechazos::COMBATE_SIN_ATACANTES);
    let rng0 = s.e.n.estado().rng.estado();
    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    assert_eq!(s.e.n.estado().rng.estado(), rng0, "sin defensores no hay tirada");
    assert_eq!(s.e.n.estado().asentamientos[&b].faccion, 1);
    assert!(!s.e.n.heroe_herido(beto), "sin combate no hiere a nadie");
    assert!(!s.e.n.heroe_herido(ana.1));
    // Beto estaba dentro y no trajo columna: sale a la calle sin escuadras.
    assert!(matches!(s.e.n.heroe(beto).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_)));
}

// ───────────────────────────── 5. Caravanas: aguante (B) y disputa de carros (A) ─────────────────────────────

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
    fn carga_de_columna(&self, columna: u64, r: Recurso) -> i64 {
        self.n.ejercito(columna).unwrap().columna.carga.get(&r).copied().unwrap_or(0)
    }
}

#[test]
fn una_caravana_atacada_dentro_de_su_zona_es_un_aguante_pierde_el_70_por_ciento_y_la_mitad_de_los_carros_y_su_escolta_vuelve_a_casa_a_cero() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7, true);
    let a = e.a;
    // Dos carros y una escolta de milicia cedida por un héroe residente.
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    // En el instante de salir está en la puerta de su plaza: zona del dueño.
    assert_eq!(e.n.zona_de_caravana(ca, t0), Some(combate::caravana::Zona::DelDuenoOAliado));
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let (v0, rng0) = (e.n.version(), e.n.estado().rng.estado());
    let r = e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.version(), v0 + 1);
    let mut espejo = Rng::nuevo(rng0);
    espejo.siguiente();
    assert_eq!(e.n.estado().rng.estado(), espejo.estado(), "el asalto a una caravana gasta una tirada");
    let h = &hechos(&e.n, "combate.caravana_interceptada")[0];
    assert_eq!((dato(h, "caravana"), dato(h, "aguante"), dato(h, "carros"), dato(h, "destruida")), (ca as i64, 1, 1, 0));
    assert!(dato(h, "poderAtacante") > dato(h, "defensa"), "la escolta de milicia, con la ventaja del aguante, no basta");
    assert_eq!(h.2, vec![a]);
    // Los logros (6B): la caravana capturada y los dos bueyes comprados al armarla.
    assert_eq!(comun::logros_de_hechos(&e.n), vec![(Contador::CaravanasDestruidasOCapturadas, 1), (Contador::AnimalesComprados, 2)]);
    // Asaltar una caravana también da experiencia de Facción si fue digno (5C-3): 2,5 al héroe atacante; la caravana no lleva héroes.
    let (pa, pd) = (dato(h, "poderAtacante"), dato(h, "defensa"));
    let combate: Vec<(i64, i64)> = hechos(&e.n, "faccion.experiencia").iter().filter(|x| dato(x, "motivo") == 2).map(|x| (dato(x, "faccion"), dato(x, "cantidad"))).collect();
    assert_eq!(combate, if pa.min(pd) as i128 * 2 >= pa.max(pd) as i128 { vec![(2, 2_500)] } else { vec![] }, "poderes {pa} y {pd}");
    // El dueño pierde la mitad de los carros y el 70 % de la carga; el 30 % se salva; el atacante se lleva el 70 %.
    let k = e.n.caravana(ca).unwrap();
    assert_eq!((k.carros.len(), k.contenido[&Cobre]), (1, 30_000));
    assert_eq!(e.carga_de_columna(atacante.0, Cobre), 70_000);
    assert_eq!(dato(h, "botin"), 70_000);
    // La escolta cae: queda a 0 y vuelve al campamento de su héroe, y la caravana ya no la lleva.
    let s = e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap();
    assert_eq!((s.cantidad, s.contenedor), (0, Contenedor::Campamento));
    assert!(k.escolta.is_empty());
    // El atacante gana: no queda herido.
    assert!(!e.n.heroe_herido(atacante.1));
}

#[test]
fn una_columna_con_caballeria_que_ataca_una_caravana_cuenta_una_persecucion() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::JinetesAsirios]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    // `persecuciones.deCaballeria` (Tecnologia_Aedas §2.1); un asalto a una caravana no es una batalla librada, así que no suma los demás de batalla.
    assert_eq!(e.n.tecnologia().contador(Contador::PersecucionesDeCaballeria), 1);
    assert_eq!(e.n.tecnologia().contador(Contador::BatallasLibradas), 0);
}

#[test]
fn una_caravana_atacada_fuera_de_toda_zona_es_una_disputa_de_carros_y_sin_carros_que_quedar_se_destruye() {
    let m = con_mundo!();
    // Sin los bandidos que aparecen solos; los del artefacto pueden caer en el camino, así que se ataca en el tramo fuera de toda zona y antes de ellos.
    let mut ar = arranque(m, 10);
    ar.reglas = comun::sin_bandidos_que_aparecen(ar.reglas);
    let mut e = montar_en(Nucleo::nuevo(ar), m, true, 3, 1);
    let (a, b) = (e.a, e.b);
    let ca = e.caravana("ana", a, 2);
    e.lanzar(ca);
    let (desde, hasta) = comun::tramo_libre_de_la_caravana(&e.n, ca).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    // Lejos de las dos plazas, no hay zona de nadie.
    e.n.avanzar_hasta((desde + hasta) / 2);
    let t = e.n.ahora();
    let donde = e.n.posicion_de_caravana(ca, t).unwrap();
    assert_eq!(e.n.zona_de_caravana(ca, t), Some(combate::caravana::Zona::Ninguna), "fuera de las plazas no hay zona de nadie");
    let atacante = e.ejercito("beto", 2, donde, &[Tropa::ArquerosCompuesto]);
    let r = e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true);
    assert!(r.aceptada(), "{r:?}");
    let h = &hechos(&e.n, "combate.caravana_interceptada")[0];
    assert_eq!((dato(h, "aguante"), dato(h, "carros"), dato(h, "destruida")), (0, 1, 0));
    let k = e.n.caravana(ca).unwrap();
    assert_eq!(k.carros.len(), 1, "pierde la mitad de los carros, con su animal");
    assert_eq!(k.contenido[&Cobre], 50_000, "y la carga que llevaba ese carro");
    assert_eq!(e.carga_de_columna(atacante.0, Cobre), 50_000);
    // Una caravana de un solo carro lo pierde entero: desaparece (sin aguante no se salva nada) con un hecho de pérdida. La plaza espera su `cooldownMinutos` para
    // construir otra.
    e.avanzar(e.n.estado().reglas.economia.comercio.flota.cooldown_creacion);
    let cb = e.caravana("ana", a, 1);
    e.dar(a, Cobre, 100_000);
    e.ok("ana", Comando::PrepararCaravana { caravana: cb, destino: b, carga: vec![(Cobre, 50_000)], salir_en: None, escolta: None });
    while e.n.caravana(cb).unwrap().estado != EstadoCaravana::EnTransito {
        e.avanzar(MIN);
    }
    let (desde, hasta) = comun::tramo_libre_de_la_caravana(&e.n, cb).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    e.n.avanzar_hasta((desde + hasta) / 2);
    let donde = e.n.posicion_de_caravana(cb, e.n.ahora()).unwrap();
    let otro = e.ejercito("beto", 2, donde, &[Tropa::ArquerosCompuesto]);
    assert!(e.atacar("beto", otro.1, ObjetivoAtaque::Caravana(cb), false).aceptada(), "ya hay guerra");
    assert!(e.n.caravana(cb).is_none());
    assert!(hechos(&e.n, "comercio.caravana_perdida").iter().any(|h| dato(h, "caravana") == cb as i64));
    assert_eq!(e.carga_de_columna(otro.0, Cobre), 50_000);
}

#[test]
fn si_la_caravana_resiste_el_atacante_pierde_el_25_por_ciento_y_sus_heroes_quedan_heridos_y_una_adjunta_o_parada_no_se_ataca() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    // Parada en su plaza no es presa: no está en el mapa.
    let solo = e.ejercito("beto", 2, e.pos(a), &[]);
    assert_eq!(codigo(&e.atacar("beto", solo.1, ObjetivoAtaque::Caravana(ca), true)), rechazos::COMBATE_A_CUBIERTO);
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    // Un héroe solo (15 de poder, 17,25 como mucho) no vence a los carreteros (26).
    let rastro0 = rastro(&e.n);
    assert_eq!(codigo(&e.atacar("beto", solo.1, ObjetivoAtaque::Caravana(ca), false)), rechazos::GUERRA_CONFIRMAR);
    assert_eq!(rastro(&e.n), rastro0, "sin guerra no se ataca y no deja rastro");
    let r = e.atacar("beto", solo.1, ObjetivoAtaque::Caravana(ca), true);
    assert!(r.aceptada(), "{r:?}");
    let h = &hechos(&e.n, "combate.caravana_resiste")[0];
    assert_eq!((dato(h, "carros"), dato(h, "heridos"), dato(h, "botin")), (0, 1, 0));
    assert_eq!((dato(h, "aguante"), dato(h, "defensa")), (1, 32_500), "la defensa base es 26 y con aguante 32,5: {h:?}");
    assert!(e.n.heroe_herido(solo.1));
    assert_eq!(e.n.tecnologia().contador(Contador::CaravanasDestruidasOCapturadas), 0, "la caravana que resiste no cuenta");
    let k = e.n.caravana(ca).unwrap();
    assert_eq!((k.carros.len(), k.contenido[&Cobre]), (2, 100_000), "no se pierde nada");
    // Una adjunta a un ejército se ataca al ejército.
    e.avanzar(2 * HORA);
    let cb = e.caravana("ana", a, 1);
    let col = e.ejercito("ana", 1, e.pos(a), &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::AdjuntarCaravana { caravana: cb, ejercito: col.0 });
    let tercero = e.ejercito("gus", 3, e.pos(a), &[Tropa::MiliciaLanceros]);
    assert_eq!(codigo(&e.atacar("gus", tercero.1, ObjetivoAtaque::Caravana(cb), true)), rechazos::COMBATE_CARAVANA_ADJUNTA);
}

#[test]
fn con_numeros_la_columna_derrotada_pierde_la_mitad_de_los_carros_de_cada_caravana_adjunta() {
    let m = con_mundo!();
    let mut e = montar(m, 7, true);
    let a = e.a;
    let una = e.caravana("ana", a, 1);
    e.avanzar(10 * MIN); // el cooldown de creación de la plaza
    let dos = e.caravana("ana", a, 2);
    let col = e.ejercito("ana", 1, e.pos(a), &[Tropa::MiliciaLanceros]);
    for k in [una, dos] {
        e.ok("admin", Comando::AdjuntarCaravana { caravana: k, ejercito: col.0 });
    }
    let fuerte = e.ejercito("gus", 3, e.pos(a), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::EspadachinesBronce]);
    assert!(e.atacar("gus", fuerte.1, ObjetivoAtaque::Ejercito(col.0), true).aceptada());
    let r = &hechos(&e.n, "combate.resuelto")[0];
    assert_eq!(dato(r, "ganaElAtacante"), 1, "gana la columna fuerte");
    // La de un carro lo pierde y desaparece; la de dos pierde uno (la mitad, hacia arriba) y sigue adjunta.
    assert!(e.n.caravana(una).is_none());
    assert_eq!(e.n.caravana(dos).map(|k| k.carros.len()), Some(1));
    assert_eq!(e.n.ejercito(col.0).unwrap().caravanas_adjuntas, vec![dos]);
    let h = &hechos(&e.n, "ejercito.caravanas_perdidas")[0];
    assert_eq!((dato(h, "caravanas"), dato(h, "carros")), (2, 2));
}

// ───────────────────────────── 6. Pueblos extractores ─────────────────────────────

use asentamiento::pueblos::EstadoPueblo;

/// Un sitio fundable, verde y con mucho bosque, a `r` del punto `c`.
/// Con tierra de cultivo en la zona inicial (algo de fertilidad a 6 u o menos): sin ella las Granjas no dan nada y la plaza se queda sin gente.
fn fertil(m: &Mundo, p: Punto) -> bool {
    (0..40).map(|i: i32| comun::real::hacia(p, 1_200 * i64::from(i % 5), i * 9)).any(|q| m.fertilidad_en(q.x, q.y).is_some_and(|f| f >= 77))
}

fn sitio_junto_a(n: &Nucleo, m: &Mundo, c: Punto, r: i64) -> Option<Punto> {
    (0..36).map(|g| comun::real::hacia(c, r, (g * 10) as i32)).find(|&p| {
        n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3 && !v.condenada) && fertil(m, p)
    })
}

/// La plaza madre de «ana» (F1, nivel 2) con un pueblo de cobre levantado y activo, y su carro. `Esc.b` no se usa.
fn con_pueblo(m: &M, semilla: u64) -> (Esc, u64) {
    let (mut e, pueblo) = con_pueblo_marcado(m, semilla);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let col = e.n.crear_ejercito(0, "ana", 1, sitio, 500, 100_000).unwrap();
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 100_000 });
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 12_000 });
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo });
    let EstadoPueblo::EnObra { completa_en } = e.n.pueblo(pueblo).unwrap().1.estado else { panic!("debía estar en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    assert!(e.n.pueblo(pueblo).unwrap().1.activo());
    (e, pueblo)
}

/// Como [`con_pueblo`], con el pueblo solo marcado: una obra a la espera de sus materiales.
fn con_pueblo_marcado(m: &M, semilla: u64) -> (Esc, u64) {
    // El almacén local de antes (500, el del carro): desde el 2026-11-05 mide 1.000 y su mitad protegida es justo lo que llena el carro, así que el pueblo apenas pasa de ella.
    let mut arr = arranque(m, semilla);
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
    let a = fundar(&mut n, 0, "m", "ana", 1, sitio);
    let mut e = Esc { n, a, b: 0, cuenta: 0, fijo: None };
    e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
    // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
    e.ok("admin", comun::acceso(a, true, true, false));
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 2 });
    for _ in 0..9 {
        e.ok("admin", Comando::AgrandarZona { asentamiento: a });
    }
    let pueblo = e.ok("ana", Comando::MarcarPueblo { asentamiento: a, nodo: cobre }).creadas[0];
    (e, pueblo)
}

/// Revisión del 2026-11-29 (hallazgo 110): un pueblo que aún es una obra no tiene almacén ni guarnición: no se ataca (`combate.pueblo_inactivo`), y el rechazo no deja rastro.
#[test]
fn un_pueblo_que_aun_es_una_obra_no_se_ataca() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo_marcado(m, 7);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::EspadachinesBronce]);
    let rastro0 = rastro(&e.n);
    assert_eq!(codigo(&e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true)), rechazos::COMBATE_PUEBLO_INACTIVO);
    assert_eq!(rastro(&e.n), rastro0);
}

/// Una columna personal de `cuenta`, ciudadana de `faccion`: su héroe nace en el campamento 0 y sale de él sin tropas (las de administración nacen ejército).
fn columna_personal(n: &mut Nucleo, cuenta: &str, faccion: u32) -> (u64, u64) {
    let t = n.ahora();
    let pedir = |n: &mut Nucleo, id: &str, c: Comando| {
        let r = n.aplicar_en(t, if id == "pf" { admin(id, c) } else { Peticion::nueva(cuenta, id, c) });
        assert!(r.aceptada(), "{r:?}");
        r.creadas.first().copied()
    };
    let h = pedir(n, "ph", Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).unwrap();
    pedir(n, "pf", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(faccion) });
    let col = pedir(n, "ps", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: vec![], carga: vec![], politica: militar::columna::Politica::Rechazar, caravana_fundacion: None }).unwrap();
    assert_eq!(n.ejercito(col).unwrap().columna.tipo, militar::columna::TipoColumna::Personal);
    (col, h)
}

#[test]
fn una_columna_personal_no_asedia_ni_saquea_ni_combate_con_un_ejercito() {
    // Hallazgo 44: COMBATE_SOLO_UN_EJERCITO y COMBATE_CLASE_DISTINTA no tenían ninguna prueba.
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 7);
    let (plaza, sitio) = (e.a, e.n.posicion_de_pueblo(pueblo).unwrap());
    let ejercito = e.ejercito("beto", 2, sitio, &[Tropa::MiliciaLanceros]);
    let (_, ivan) = columna_personal(&mut e.n, "ivan", 3);
    let rastro0 = rastro(&e.n);
    assert_eq!(codigo(&e.atacar("ivan", ivan, ObjetivoAtaque::Asentamiento(plaza), true)), rechazos::COMBATE_SOLO_UN_EJERCITO);
    assert_eq!(codigo(&e.atacar("ivan", ivan, ObjetivoAtaque::Pueblo(pueblo), true)), rechazos::COMBATE_SOLO_UN_EJERCITO);
    assert_eq!(codigo(&e.atacar("ivan", ivan, ObjetivoAtaque::Ejercito(ejercito.0), true)), rechazos::COMBATE_CLASE_DISTINTA);
    assert_eq!(rastro(&e.n), rastro0);
}

#[test]
fn saquear_un_pueblo_se_lleva_lo_que_hay_por_encima_de_la_mitad_y_la_guarnicion_de_serie_se_repone_minero_a_minero() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 7);
    let madre = e.a;
    // A 10 por minuto (desde el 2026-11-09), en media hora pasa de la mitad sin llenar el carro (500), que se lo llevaría.
    e.avanzar(30 * MIN);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let guardado = e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre);
    assert!(guardado > 250_000 && guardado < 500_000, "tras media hora hay más de la mitad: {guardado}");
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let solo = e.ejercito("gus", 3, sitio, &[]);
    assert_eq!(e.n.estado().combate.guarniciones.len(), 0, "la guarnición de serie nace la primera vez que se la necesita");
    // Un héroe sin soldados no saquea; sin guerra tampoco; el pueblo propio, menos.
    assert_eq!(codigo(&e.atacar("gus", solo.1, ObjetivoAtaque::Pueblo(pueblo), true)), rechazos::COMBATE_SIN_ATACANTES);
    let rastro0 = rastro(&e.n);
    assert_eq!(codigo(&e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), false)), rechazos::GUERRA_CONFIRMAR);
    assert_eq!(codigo(&e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(9_999), true)), rechazos::PUEBLO_DESCONOCIDO);
    assert_eq!(rastro(&e.n), rastro0, "los rechazos no dejan rastro (ni la guarnición de serie)");
    let rng0 = e.n.estado().rng.estado();
    let t = e.n.ahora();
    let r = e.atacar("beto", saqueador.1, ObjetivoAtaque::Pueblo(pueblo), true);
    assert!(r.aceptada(), "{r:?}");
    let mut espejo = Rng::nuevo(rng0);
    (0..2).for_each(|_| {
        espejo.siguiente();
    });
    assert_eq!(e.n.estado().rng.estado(), espejo.estado(), "un saqueo con guarnición gasta dos tiradas");
    // El atacante se lleva solo lo que está por encima de la mitad; el pueblo conserva la mitad protegida; no cambia de dueño.
    let h = &hechos(&e.n, "combate.pueblo_saqueado")[0];
    assert_eq!((dato(h, "pueblo"), h.2.clone()), (pueblo as i64, vec![madre]));
    // Saquear un pueblo también da experiencia de Facción si fue digno (5C-3): los mineros no son de nadie, así que solo gana la del saqueador.
    let (pa, pd) = (dato(h, "poderAtacante"), dato(h, "poderDefensor"));
    let combate: Vec<(i64, i64)> = hechos(&e.n, "faccion.experiencia").iter().filter(|x| dato(x, "motivo") == 2).map(|x| (dato(x, "faccion"), dato(x, "cantidad"))).collect();
    assert_eq!(combate, if pa.min(pd) as i128 * 2 >= pa.max(pd) as i128 { vec![(2, 2_500)] } else { vec![] }, "poderes {pa} y {pd}");
    assert_eq!(dato(h, "saqueado"), guardado - 250_000);
    assert_eq!(e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre), 250_000);
    assert_eq!(e.carga_de_columna(saqueador.0, Cobre), guardado - 250_000);
    assert_eq!(e.n.estado().asentamientos[&madre].faccion, 1);
    // Los mineros: caen entre un 30 % y un 70 % y vuelven uno a uno, uno cada 12 minutos desde la baja (una cita por minero, ninguna por pueblo ocioso).
    let mineros = |e: &Esc| e.n.estado().combate.guarniciones[&pueblo].escuadra.cantidad;
    let quedan = mineros(&e);
    assert!((1..30).contains(&quedan), "quedan mineros: {quedan}");
    assert_eq!(e.n.estado().combate.guarniciones[&pueblo].repone_en, Some(t + 12 * MIN));
    e.n.avanzar_hasta(t + 12 * MIN - 1);
    assert_eq!(mineros(&e), quedan);
    e.n.avanzar_hasta(t + 12 * MIN);
    assert_eq!((mineros(&e), e.n.estado().combate.guarniciones[&pueblo].repone_en), (quedan + 1, Some(t + 24 * MIN)), "vuelve uno y se cita el siguiente");
    let completa = t + (30 - quedan) * 12 * MIN;
    e.n.avanzar_hasta(completa - 1);
    assert_eq!(mineros(&e), 29);
    e.n.avanzar_hasta(completa);
    let g = &e.n.estado().combate.guarniciones[&pueblo];
    assert_eq!((g.escuadra.cantidad, g.repone_en), (30, None));
    assert!(g.escuadra.experiencia > 0, "conserva la experiencia que ganó");
    let repuesta = hechos(&e.n, "pueblo.guarnicion_repuesta");
    assert_eq!((repuesta.len(), repuesta[0].0), (1, completa), "un solo hecho, al quedar completa");
}

#[test]
fn un_heroe_solo_pierde_contra_los_mineros_y_sin_ellos_el_pueblo_cae_sin_combate() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 9);
    e.avanzar(HORA);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let guardado = e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre);
    // Los mineros (30 de poder, con la ventaja del aguante) ganan siempre a un héroe con una milicia mínima... y a uno solo, sin que se pueda ni intentar.
    let debil = e.ejercito("gus", 3, sitio, &[]);
    e.ok("admin", Comando::DarEscuadra { heroe: debil.1, tropa: Tropa::Lenadores, cantidad: 3 });
    let r = e.atacar("gus", debil.1, ObjetivoAtaque::Pueblo(pueblo), true);
    assert!(r.aceptada(), "{r:?}");
    let h = &hechos(&e.n, "combate.pueblo_resiste")[0];
    assert!(dato(h, "poderDefensor") > dato(h, "poderAtacante"), "{h:?}");
    assert_eq!((dato(h, "saqueado"), dato(h, "heridos")), (0, 1));
    assert!(e.n.heroe_herido(debil.1));
    assert_eq!(e.n.pueblo(pueblo).unwrap().1.almacen.cantidad(Cobre), guardado, "no se llevó nada");
    // Un ejército fuerte los va deshaciendo; con la guarnición a 0 esperando su reposición, el pueblo se saquea sin combate ni tirada.
    let fuerte = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::Hequetai]);
    for _ in 0..30 {
        if e.n.estado().combate.guarniciones[&pueblo].escuadra.cantidad == 0 {
            break;
        }
        assert!(e.atacar("beto", fuerte.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    }
    assert_eq!(e.n.estado().combate.guarniciones[&pueblo].escuadra.cantidad, 0, "los mineros acaban cayendo");
    let (rng0, saqueos) = (e.n.estado().rng.estado(), hechos(&e.n, "combate.pueblo_saqueado").len());
    assert!(e.atacar("beto", fuerte.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    assert_eq!(e.n.estado().rng.estado(), rng0, "sin defensores no hay tirada");
    assert_eq!(hechos(&e.n, "combate.pueblo_saqueado").len(), saqueos + 1);
}

#[test]
fn la_guarnicion_que_deja_un_jugador_defiende_el_pueblo_aunque_hayan_caido_los_mineros() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 9);
    e.avanzar(HORA);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let fuerte = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::Hequetai]);
    for _ in 0..30 {
        if e.n.estado().combate.guarniciones.get(&pueblo).is_some_and(|g| g.escuadra.cantidad == 0) {
            break;
        }
        assert!(e.atacar("beto", fuerte.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    }
    assert_eq!(e.n.estado().combate.guarniciones[&pueblo].escuadra.cantidad, 0);
    // Ana entra con una milicia en su columna, la deja de guarnición y sale: el pueblo ya no cae sin combate.
    let t = e.t();
    let (_, ana) = columna_en(&mut e.n, t, "ana", 1, sitio);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: ana });
    e.ok("ana", Comando::GuarnecerPueblo { heroe: ana, pueblo, escuadras: vec![milicia] });
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: ana });
    let rng0 = e.n.estado().rng.estado();
    assert!(e.atacar("beto", fuerte.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    assert_ne!(e.n.estado().rng.estado(), rng0, "con defensores hay tirada");
    let h = hechos(&e.n, "combate.pueblo_saqueado").into_iter().chain(hechos(&e.n, "combate.pueblo_resiste")).max_by_key(|h| h.0).unwrap();
    assert!(dato(&h, "poderDefensor") > 0, "{h:?}");
    let s = e.n.heroe(ana).unwrap().heroe.escuadra(milicia).unwrap();
    assert!(s.cantidad < 25, "la milicia de Ana combatió: {s:?}");
}

// ───────────────────────────── 7. Bandidos en el espacio ─────────────────────────────

fn de_combate_pendientes(n: &Nucleo) -> Vec<(Instante, nucleo::SucesoCombate)> {
    let e = n.estado();
    e.cola.volcar().into_iter().filter(|x| e.generaciones.es_vigente(x.clave)).filter_map(|x| if let nucleo::Carga::Combate(s) = x.carga { Some((x.instante, s)) } else { None }).collect()
}

#[test]
fn la_partida_nace_con_los_campamentos_de_las_vetas_y_cinco_en_el_anillo_de_cada_campamento_de_mercenarios() {
    let m = con_mundo!();
    let mut n = Nucleo::nuevo(arranque(m, 11));
    let del_mundo = m.0.bandidos_iniciales();
    assert!(!del_mundo.is_empty());
    assert_eq!(n.campamentos_de_bandidos().count(), del_mundo.len(), "los de las vetas nacen con la partida");
    for (i, b) in del_mundo.iter().enumerate() {
        let p = b.posicion.as_ref().unwrap();
        assert!(n.campamentos_de_bandidos().any(|c| c.posicion == Punto::new(p.x, p.y) && c.origen == nucleo::OrigenBandidos::Veta(i as u32) && c.nivel as u32 == b.nivel.clamp(1, 3)));
    }
    assert_eq!(de_combate_pendientes(&n).len(), m.0.campamentos().len(), "una cita por anillo, y nada más");
    n.avanzar_hasta(1);
    // El mínimo de golpe (2026-11-03): cinco campamentos de bandidos en el anillo de cada campamento de mercenarios (12 a 25 u), en tierra firme y fuera de toda zona.
    let del_anillo = |n: &Nucleo, c: usize| n.campamentos_de_bandidos().filter(|b| b.origen == nucleo::OrigenBandidos::Anillo(c as u32)).cloned().collect::<Vec<_>>();
    for c in 0..m.0.campamentos().len() {
        assert_eq!(del_anillo(&n, c).len(), 5, "los cinco del mínimo, de golpe (campamento {c})");
    }
    // Cada cita se renueva a los 10 minutos para mirar si aún falta alguno, y se detiene cuando no falta ninguno.
    assert!(de_combate_pendientes(&n).iter().all(|&(t, s)| t == 10 * MIN && s == nucleo::SucesoCombate::BandidosDelAnillo));
    // Sin residentes sin plaza le tocan los cinco del mínimo: la cita de los 10 minutos ve que no falta ninguno y se detiene.
    n.avanzar_hasta(11 * MIN);
    for c in 0..m.0.campamentos().len() {
        let suyos = del_anillo(&n, c);
        assert_eq!(suyos.len(), 5, "sin residentes sin plaza, el mínimo es cinco (campamento {c})");
        for b in &suyos {
            let d = b.posicion.dist(campamento(&m.0, c));
            assert!((12_000..=25_000).contains(&d), "{d}");
            assert!(!n.en_proteccion_de_campamento(b.posicion));
        }
    }
    assert!(de_combate_pendientes(&n).is_empty(), "satisfechos los anillos, no queda nada pendiente: nada recurre por cosa ociosa");
    assert_eq!(n.campamentos_de_bandidos().count(), del_mundo.len() + 5 * m.0.campamentos().len());
    // Misma semilla, mismos campamentos.
    let mut otro = Nucleo::nuevo(arranque(m, 11));
    otro.avanzar_hasta(11 * MIN);
    assert_eq!(otro.hash_estado(), n.hash_estado());
    let mut distinto = Nucleo::nuevo(arranque(m, 12));
    distinto.avanzar_hasta(11 * MIN);
    assert_ne!(distinto.hash_estado(), n.hash_estado(), "otra semilla, otros niveles y otros puntos");
}

/// Diez de golpe cada dos horas (decisión del autor del 2026-11-02; antes uno por plaza, que reaparecía a las 6 h).
#[test]
fn toda_plaza_tiene_diez_campamentos_en_bosques_libres_y_su_oleada_a_las_2_horas_repone_de_golpe_los_que_faltan() {
    let m = con_mundo!();
    let mut e = montar(m, 7, false);
    e.sin_proteccion();
    let (a, b) = (e.a, e.b);
    let por_plaza = e.n.estado().reglas.economia.combate.bandidos.por_plaza as usize;
    assert_eq!(por_plaza, 10);
    let suyos = |e: &Esc, plaza: u64| e.n.campamentos_de_bandidos().filter(|c| c.origen == nucleo::OrigenBandidos::Plaza(plaza)).cloned().collect::<Vec<_>>();
    let (ca, cb) = (suyos(&e, a), suyos(&e, b));
    assert_eq!((ca.len(), cb.len()), (por_plaza, por_plaza), "las dos plazas tienen los diez al fundarse");
    let bosques: std::collections::BTreeSet<u32> = ca.iter().chain(&cb).map(|c| c.bosque.expect("en un bosque")).collect();
    assert_eq!(bosques.len(), 2 * por_plaza, "un campamento por bosque");
    let inicial = e.n.estado().reglas.territorio.radio_inicial;
    for (p, c) in ca.iter().map(|c| (a, c)).chain(cb.iter().map(|c| (b, c))) {
        let bosque = &m.0.bosques()[c.bosque.unwrap() as usize];
        let centro = Punto::new(bosque.centro.as_ref().unwrap().x, bosque.centro.as_ref().unwrap().y);
        assert_eq!(c.posicion, centro);
        // El margen se mide al aparecer, contra la zona de entonces; la zona crece después (dos unidades por edificio, hasta su techo). Así que, como poco, contra el radio inicial.
        let margen = e.n.estado().reglas.economia.combate.bandidos.margen_zona_plaza;
        assert_eq!(margen, 5_000, "margenZonaPlaza: 5 u desde el 2026-11-05");
        for q in e.n.estado().asentamientos.values() {
            assert!(q.posicion.dist(centro) >= inicial + margen, "el campamento de as-{p} está a ≥ 5 u de la zona inicial de as-{}", q.id);
        }
        // Ya no se mira la zona de ahora: con el margen de 5 (desde el 2026-11-05) y la zona creciendo 2 por edificio, la zona de nivel 1 (hasta 20) puede llegar a cubrirlo.
    }
    let pa = e.n.estado().asentamientos[&a].posicion;
    let lejos = ca.iter().map(|c| c.posicion.dist(pa)).max().unwrap();
    println!("el más lejano de los diez de as-{a} está a {} u de la plaza", lejos / 1_000);
    let apariciones = hechos(&e.n, "bandidos.campamento_aparece");
    assert_eq!(apariciones.iter().filter(|h| h.2 == vec![a]).count(), por_plaza + 3, "los diez exteriores y los tres fundacionales");
    assert!(ca.iter().all(|c| apariciones.iter().any(|h| h.2 == vec![a] && dato(h, "campamento") == c.id as i64 && dato(h, "nivel") == c.nivel as i64)));
    assert!(de_combate_pendientes(&e.n).is_empty(), "plazas y anillos satisfechos: no queda ninguna cita pendiente");
    let cola0 = e.n.eventos_en_cola();
    e.avanzar(10 * HORA);
    assert!(e.n.eventos_en_cola() <= cola0 + 2, "los campamentos quietos no programan nada ({cola0} → {})", e.n.eventos_en_cola());

    // Destruido uno (por quien sea), la oleada llega a las 2 horas exactas, y no antes.
    let tropas = [Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce];
    let atacante = e.ejercito("gus", 3, ca[0].posicion, &tropas);
    let t = e.n.ahora();
    assert!(e.atacar("gus", atacante.1, ObjetivoAtaque::Campamento(ca[0].id), false).aceptada());
    assert_eq!(suyos(&e, a).len(), por_plaza - 1);
    assert_eq!(e.n.estado().combate.reaparecen[&a], t + 2 * HORA);
    let reaparece = |n: &Nucleo| nucleo::proyeccion::interior::asentamiento(n, a).unwrap().bandidos_reaparecen_en_ms;
    assert_eq!(reaparece(&e.n), Some(t + 2 * HORA), "el plazo viaja en la plaza (paridad P7)");
    assert_eq!(de_combate_pendientes(&e.n), vec![(t + 2 * HORA, nucleo::SucesoCombate::BandidosDeLaPlaza)]);
    // Otro que cae antes de que llegue no la retrasa ni programa otra: la misma oleada repone los dos.
    e.n.avanzar_hasta(t + HORA);
    let otro = e.ejercito("hugo", 4, ca[1].posicion, &tropas);
    assert!(e.atacar("hugo", otro.1, ObjetivoAtaque::Campamento(ca[1].id), false).aceptada());
    assert_eq!(suyos(&e, a).len(), por_plaza - 2);
    assert_eq!(e.n.estado().combate.reaparecen[&a], t + 2 * HORA);
    assert_eq!(de_combate_pendientes(&e.n), vec![(t + 2 * HORA, nucleo::SucesoCombate::BandidosDeLaPlaza)]);
    e.n.avanzar_hasta(t + 2 * HORA - 1);
    assert_eq!(suyos(&e, a).len(), por_plaza - 2);
    e.n.avanzar_hasta(t + 2 * HORA);
    let ahora = suyos(&e, a);
    assert_eq!(ahora.len(), por_plaza, "llegan de golpe los dos que faltaban");
    assert!(ahora.iter().all(|c| c.id != ca[0].id && c.id != ca[1].id));
    assert!(e.n.estado().combate.reaparecen.get(&a).is_none());
    assert_eq!(reaparece(&e.n), None);
    let tiempos: Vec<i64> = hechos(&e.n, "bandidos.campamento_aparece").iter().filter(|h| h.2 == vec![a]).map(|h| h.0).collect();
    assert_eq!((tiempos.iter().filter(|&&x| x == 0).count(), tiempos.iter().filter(|&&x| x == t + 2 * HORA).count(), tiempos.len()), (por_plaza + 3, 2, por_plaza + 5), "al fundar, los diez y los tres fundacionales; a las 2 h, los dos repuestos");
    assert!(de_combate_pendientes(&e.n).is_empty());
}

/// Orden_Publico §6.1: al fundar, tres campamentos de nivel 1 dentro de la zona, aparte de los diez de siempre; combatibles desde el inicio, sin reaparecer.
#[test]
fn al_fundar_la_plaza_recibe_tres_fundacionales_de_nivel_1_dentro_de_su_zona_que_se_atacan_y_no_reaparecen() {
    use nucleo::OrigenBandidos::{Fundacional, Plaza};
    let m = con_mundo!();
    let mut e = montar(m, 7, false);
    e.sin_proteccion();
    let a = e.a;
    let por_plaza = e.n.estado().reglas.economia.combate.bandidos.por_plaza as usize;
    let de = |e: &Esc, origen| e.n.campamentos_de_bandidos().filter(|c| c.origen == origen).cloned().collect::<Vec<_>>();
    let interiores = de(&e, Fundacional(a));
    assert_eq!(interiores.len(), 3);
    assert_eq!(de(&e, Plaza(a)).len(), por_plaza, "los diez exteriores siguen, y los interiores no cuentan entre ellos");
    let pa = e.pos(a);
    for c in &interiores {
        assert!(c.nivel == 1 && c.bosque.is_none(), "{c:?}");
        assert!(e.n.en_zona(a, c.posicion), "dentro de la zona de la plaza");
        assert!(c.posicion.dist(pa) > 0);
    }
    assert!(interiores.iter().enumerate().all(|(i, x)| interiores[i + 1..].iter().all(|y| x.posicion.dist(y.posicion) > 5_000)), "repartidos, no apilados");
    // La proyección dice qué son y de qué plaza: a quien ve el campamento en el mapa.
    let proyectado = nucleo::proyeccion::propios::campamento_bandidos(&e.n, &interiores[0]);
    assert_eq!((proyectado.origen(), proyectado.asentamiento_id.as_deref()), (contrato::v1::OrigenCampamento::OrigenFundacional, Some(nucleo::proyeccion::ids::asentamiento(a).as_str())));
    let exterior = e.n.campamentos_de_bandidos().find(|c| c.origen == Plaza(a)).unwrap();
    assert_eq!(nucleo::proyeccion::propios::campamento_bandidos(&e.n, exterior).origen(), contrato::v1::OrigenCampamento::NoEspecificado);
    // Se atacan desde el principio, con el botín general (monedas del nivel, y recursos entre las 8 primeras del héroe), y al caer no reaparecen.
    let tropas = [Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce];
    let atacante = e.ejercito("gus", 3, interiores[0].posicion, &tropas);
    assert!(e.atacar("gus", atacante.1, ObjetivoAtaque::Campamento(interiores[0].id), false).aceptada());
    assert!(e.n.campamento_de_bandidos(interiores[0].id).is_none());
    let destruido = hechos(&e.n, "combate.campamento_destruido");
    let h = destruido.iter().find(|h| dato(h, "campamento") == interiores[0].id as i64).expect("el fundacional cae");
    assert!(dato(h, "monedas") > 0 && dato(h, "madera") + dato(h, "piedra") + dato(h, "trigo") > 0, "{h:?}");
    assert!(e.n.estado().combate.reaparecen.get(&a).is_none(), "no programa la oleada de los exteriores");
    e.avanzar(3 * HORA);
    assert_eq!((de(&e, Fundacional(a)).len(), de(&e, Plaza(a)).len()), (2, por_plaza));
}

/// Fuerza el cruce de la caravana de A con el primer fundacional de la plaza, que se pone a mano en un punto de su camino dentro (o fuera) de la zona de A y a ≥ 12 u de la plaza
/// (técnica de `retocado`, que no reprograma al mover el campamento: lo que habría agendado `poner_bandidos` al nacer ahí). Con `retocar` se cambia además el estado antes (el origen
/// del campamento, el orden de la plaza...). Devuelve cuántos saqueos hizo y lo que le queda de cobre a la caravana (llevaba 100 000).
fn cruce_forzado(m: &'static M, espera: Instante, dentro: bool, retocar: impl FnOnce(&mut nucleo::Estado, u64, u64)) -> (usize, i64) {
    let mut e = montar_hermanas(m, 7, true);
    e.avanzar(espera);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    e.lanzar(ca);
    let (pa, t0) = (e.pos(a), e.n.ahora());
    let (t, donde) = (t0..t0 + 2 * HORA).step_by(1_000).find_map(|t| e.n.caravana(ca).unwrap().plan.as_ref().unwrap().posicion_en(t).filter(|p| p.dist(pa) >= 12_000 && e.n.en_zona(a, *p) == dentro).map(|p| (t, p))).expect("un tramo del camino en ese lado de la zona");
    let id = e.n.campamentos_de_bandidos().find(|c| c.origen == nucleo::OrigenBandidos::Fundacional(a)).unwrap().id;
    let (n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| {
        s.combate.bandidos.get_mut(&id).unwrap().posicion = donde;
        let (campamento, caravana) = (nucleo::entidad_bandidos(id), nucleo::entidad_caravana(ca));
        let otra_generacion = s.generaciones.actual(caravana);
        s.cola.programar(t, nucleo::PRIO_BANDIDOS, s.generaciones.clave(campamento), nucleo::Carga::Encuentro { otra: caravana, otra_generacion });
        retocar(s, a, id);
    });
    e.n = n;
    let version = e.n.version();
    e.n.avanzar_hasta(t + CONVOCATORIA + 10_000);
    let saqueos = e.n.cambios_desde(version).unwrap().flat_map(|c| c.eventos.iter()).filter(|h| h.codigo == "bandidos.caravana_saqueada" && h.dato("campamento") == Some(id as i64)).count();
    (saqueos, lleva(&e.n, ca, Cobre))
}

/// Orden_Publico §6.1: un fundacional no saquea en sus primeras 24 h y, pasadas, roba con el tramo más suave (15 %).
#[test]
fn un_fundacional_no_saquea_en_sus_primeras_24_horas_y_despues_roba_el_15() {
    let m = con_mundo!();
    assert_eq!(cruce_forzado(m, 0, true, |_, _, _| {}), (0, 100_000), "recién fundada, el fundacional deja pasar a la caravana");
    assert_eq!(cruce_forzado(m, DIA, true, |_, _, _| {}), (1, 85_000), "pasadas las 24 h roba el 15 %");
}

/// Orden_Publico §7.1 y §7.2: un campamento de descontento roba el porcentaje del tramo de orden de su plaza (15 / 20 / 25 / 30 %) y, con la plaza en −10 o más, no roba.
#[test]
fn un_campamento_de_descontento_roba_el_porcentaje_del_tramo_de_orden_de_su_plaza() {
    let m = con_mundo!();
    for (efectivo, restante) in [(-5_000, 100_000), (-15_000, 85_000), (-30_000, 80_000), (-50_000, 75_000), (-80_000, 70_000)] {
        let r = cruce_forzado(m, 0, true, |s, a, id| {
            s.combate.bandidos.get_mut(&id).unwrap().origen = nucleo::OrigenBandidos::Descontento(a);
            s.asentamientos.get_mut(&a).unwrap().economia.orden.efectivo = efectivo;
        });
        assert_eq!(r, (usize::from(restante < 100_000), restante), "con el orden de la plaza en {efectivo}");
    }
}

/// Orden_Publico §7.1: un interior solo saquea dentro de la zona de su plaza y un exterior no saquea dentro de ninguna zona.
#[test]
fn un_interior_saquea_dentro_de_su_zona_y_no_fuera_y_un_exterior_no_saquea_dentro_de_zonas() {
    let m = con_mundo!();
    let descontento = |s: &mut nucleo::Estado, a: u64, id: u64| {
        s.combate.bandidos.get_mut(&id).unwrap().origen = nucleo::OrigenBandidos::Descontento(a);
        s.asentamientos.get_mut(&a).unwrap().economia.orden.efectivo = -30_000;
    };
    assert_eq!(cruce_forzado(m, 0, true, descontento), (1, 80_000), "dentro de su zona");
    assert_eq!(cruce_forzado(m, 0, false, descontento), (0, 100_000), "fuera de su zona");
    assert_eq!(cruce_forzado(m, DIA, true, |s, _, id| s.combate.bandidos.get_mut(&id).unwrap().origen = nucleo::OrigenBandidos::Admin), (0, 100_000), "un exterior no saquea dentro de una zona");
}

#[test]
fn la_cita_del_anillo_se_rehace_cuando_llega_o_se_va_un_residente() {
    let m = con_mundo!();
    let mut n = Nucleo::nuevo(arranque(m, 11));
    n.avanzar_hasta(11 * MIN);
    assert!(de_combate_pendientes(&n).is_empty(), "satisfechos los anillos, sin citas");
    let del_anillo = |n: &Nucleo| n.campamentos_de_bandidos().filter(|b| b.origen == nucleo::OrigenBandidos::Anillo(0)).count();
    assert_eq!(del_anillo(&n), 5);
    // Llegan tres residentes sin Facción al campamento 0: le tocan 3 × 4 = 12, topado a 10. Con el segundo ya pide 8 y la cita vuelve en ese instante (su plazo
    // ya venció): la siguiente orden la encuentra vencida, crea uno y la deja a los 10 minutos.
    let t = n.ahora();
    let heroes: Vec<u64> = (0..3)
        .map(|i| {
            let r = n.aplicar_en(t, admin(&format!("h{i}"), Comando::CrearHeroe { cuenta: format!("res{i}"), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }));
            assert!(r.aceptada(), "{r:?}");
            r.creadas[0]
        })
        .collect();
    assert_eq!(de_combate_pendientes(&n), vec![(t + 10 * MIN, nucleo::SucesoCombate::BandidosDelAnillo)], "una sola cita, aunque llegaran tres");
    assert_eq!(del_anillo(&n), 6, "uno en el instante en que sube la demanda");
    // Se van antes de que venza: la demanda vuelve a 5, el anillo ya los tiene y la cita muere.
    for (i, &h) in heroes.iter().enumerate() {
        assert!(n.aplicar_en(t, admin(&format!("fuera{i}"), Comando::FijarResidencia { heroe: h, residencia: None })).aceptada());
    }
    assert!(de_combate_pendientes(&n).is_empty(), "con la demanda cubierta no queda cita");
    // Vuelven: el anillo gana los cuatro campamentos que faltan hasta el máximo, uno cada 10 minutos, en el sitio que permita el sorteo.
    for (i, &h) in heroes.iter().enumerate() {
        assert!(n.aplicar_en(t, admin(&format!("vuelta{i}"), Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Campamento(0)) })).aceptada());
    }
    n.avanzar_hasta(t + HORA);
    assert_eq!(del_anillo(&n), 10, "el residente que llega adelanta la cita (y nunca pasa de 10)");
}

/// Cal-5 (decisión del autor del 2026-10-24): el botín (recursos, monedas y objetos) de los bandidos del anillo de un campamento de mercenarios solo lo cobra entero un héroe
/// **sin plaza** (reside en un campamento y su Facción no tiene plazas); uno con plaza destruye el campamento igual y cobra **solo las monedas** del nivel (2026-12-11), y esa
/// destrucción no cuenta en su ventana. El de una plaza paga a todos.
#[test]
fn el_botin_de_los_bandidos_del_anillo_solo_lo_cobra_un_heroe_sin_plaza() {
    let m = con_mundo!();
    let mut e = montar(m, 7, false);
    let del_anillo: Vec<(u32, nucleo::CampamentoBandidos)> = e.n.campamentos_de_bandidos().filter_map(|b| if let nucleo::OrigenBandidos::Anillo(c) = b.origen { Some((c, b.clone())) } else { None }).collect();
    let ((_, b1), (c2, b2)) = (del_anillo[0].clone(), del_anillo[1].clone());
    let tropas = [Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto];
    // (madera, piedra, trigo, monedas) que cobró el héroe al destruir ese campamento.
    let botin = |e: &Esc, camp: u64| {
        hechos(&e.n, "combate.campamento_destruido").iter().find(|h| dato(h, "campamento") == camp as i64).map(|h| ["madera", "piedra", "trigo", "monedas"].map(|k| dato(h, k)))
    };
    let reglas = combate::Reglas::cargar();
    let del_nivel = |nivel: u8| {
        let n = &reglas.bandidos.niveles[nivel as usize - 1];
        [n.botin_por_heroe, n.botin_por_heroe, n.trigo_por_heroe, n.monedas_por_heroe]
    };
    // Con plaza: de la Facción 1, que tiene la plaza A, y residente en ella.
    let con = e.ejercito("ana", 1, b1.posicion, &tropas);
    let plaza = e.a as u32;
    e.ok("admin", Comando::FijarResidencia { heroe: con.1, residencia: Some(Residencia::Asentamiento(plaza)) });
    assert!(e.atacar("ana", con.1, ObjetivoAtaque::Campamento(b1.id), false).aceptada());
    assert_eq!(botin(&e, b1.id), Some([0, 0, 0, del_nivel(b1.nivel)[3]]), "con plaza, el anillo paga solo las monedas del nivel");
    assert_eq!(e.n.heroe(con.1).unwrap().heroe.monedas, militar::Reglas::cargar().heroe.monedas_iniciales + del_nivel(b1.nivel)[3], "y van al héroe");
    assert!(!e.n.estado().combate.destruidos.contains_key(&con.1), "y no cuenta en su ventana");
    assert!(comun::botines(&e.n).iter().all(|b| b.heroe != con.1), "ni objetos (entrada 70)");
    assert_eq!(e.n.estado().combate.destruidos.get(&con.1), None);
    // Sin plaza: de una Facción sin plazas y residente en un campamento de mercenarios.
    let sin = e.ejercito("gus", 3, b2.posicion, &tropas);
    e.ok("admin", Comando::FijarResidencia { heroe: sin.1, residencia: Some(Residencia::Campamento(c2)) });
    assert!(e.atacar("gus", sin.1, ObjetivoAtaque::Campamento(b2.id), false).aceptada());
    assert_eq!(botin(&e, b2.id), Some(del_nivel(b2.nivel)), "sin plaza, el botín de su nivel");
    assert_eq!(e.n.heroe(sin.1).unwrap().heroe.monedas, militar::Reglas::cargar().heroe.monedas_iniciales + del_nivel(b2.nivel)[3], "y sus monedas, en el héroe");
    // El de una plaza paga también al que tiene plaza.
    let suyo = e.n.campamentos_de_bandidos().find(|b| b.origen == nucleo::OrigenBandidos::Plaza(e.b)).cloned().expect("la plaza B tiene su campamento");
    let otra = e.ejercito("ana", 1, suyo.posicion, &tropas);
    e.ok("admin", Comando::FijarResidencia { heroe: otra.1, residencia: Some(Residencia::Asentamiento(plaza)) });
    assert!(e.atacar("ana", otra.1, ObjetivoAtaque::Campamento(suyo.id), false).aceptada());
    assert_eq!(botin(&e, suyo.id), Some(del_nivel(suyo.nivel)));
}

#[test]
fn una_plaza_sin_bosque_libre_recibe_su_campamento_en_cuanto_se_libera_uno() {
    let m = con_mundo!();
    let mut n = Nucleo::nuevo(arranque(m, 7));
    let por_plaza = n.estado().reglas.economia.combate.bandidos.por_plaza as usize;
    // Plazas hasta agotar los bosques: la primera a la que le faltan se queda esperando los suyos, sin cita.
    let (ancho, alto) = m.0.tamano();
    let cuantos = |n: &Nucleo, plaza: u64| n.campamentos_de_bandidos().filter(|c| c.origen == nucleo::OrigenBandidos::Plaza(plaza)).count();
    let esperan = |n: &Nucleo| n.estado().asentamientos.keys().copied().filter(|&p| cuantos(n, p) < por_plaza).collect::<Vec<_>>();
    let mut faccion = 0;
    'poblar: for y in (31_000..alto).step_by(31_000) {
        for x in (31_000..ancho).step_by(31_000) {
            faccion += 1;
            let e = n.crear_ejercito(0, "ana", faccion, Punto::new(x, y), 500, 100_000).unwrap();
            n.aplicar_en(0, admin(&format!("c{x}-{y}"), Comando::DarCaravanaFundacion { ejercito: e }));
            n.aplicar_en(0, Peticion::nueva("ana", &format!("f{x}-{y}"), Comando::Fundar { ejercito: e }));
            n.avanzar_hasta(0);
            if !esperan(&n).is_empty() {
                break 'poblar;
            }
        }
    }
    let espera = esperan(&n)[0];
    let tenia = cuantos(&n, espera);
    assert!(!de_combate_pendientes(&n).iter().any(|&(_, s)| s == nucleo::SucesoCombate::BandidosDeLaPlaza), "sin bosque que valga no se reintenta por tiempo");
    // Se destruye un campamento de otra plaza cuyo bosque sigue fuera de toda zona: queda libre y la que esperaba lo recibe en ese instante (la dueña del destruido espera su
    // oleada, a las 2 h).
    let valido = |n: &Nucleo, c: &nucleo::CampamentoBandidos| n.estado().asentamientos.values().all(|a| a.posicion.dist(c.posicion) >= a.radio + 10_000) && !n.en_proteccion_de_campamento(c.posicion);
    let libre = n.campamentos_de_bandidos().find(|c| matches!(c.origen, nucleo::OrigenBandidos::Plaza(p) if p != espera) && valido(&n, c)).cloned().expect("un campamento de plaza con su bosque válido");
    let (a, b) = (*n.estado().asentamientos.keys().next().unwrap(), espera);
    let mut e = Esc { n, a, b, cuenta: 0, fijo: None };
    // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
    for plaza in [a, b] {
        e.ok("admin", comun::acceso(plaza, true, true, false));
    }
    let atacante = e.ejercito("gus", 9_999, libre.posicion, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    let t = e.n.ahora();
    assert!(e.atacar("gus", atacante.1, ObjetivoAtaque::Campamento(libre.id), false).aceptada());
    e.n.avanzar_hasta(t + 1);
    assert_eq!(cuantos(&e.n, espera), tenia + 1, "la plaza que esperaba recibe el bosque que quedó libre");
    let nuevo = e.n.campamentos_de_bandidos().filter(|c| c.origen == nucleo::OrigenBandidos::Plaza(espera)).max_by_key(|c| c.id).cloned().unwrap();
    assert_eq!((nuevo.bosque, nuevo.posicion), (libre.bosque, libre.posicion));
    // Todo pasa en el instante 0: los que tenía y el nuevo, cada uno con su aparición.
    assert_eq!(hechos(&e.n, "bandidos.campamento_aparece").iter().filter(|h| h.2 == vec![espera] && h.0 == t).count(), tenia + 1 + 3, "con los tres fundacionales de la plaza");
}

#[test]
fn nadie_inicia_un_combate_junto_a_un_campamento_de_mercenarios() {
    let m = con_mundo!();
    let mut e = montar(m, 7, false);
    let c0 = campamento(&m.0, 0);
    let ana = e.ejercito("gus", 1, c0, &[Tropa::EspadachinesBronce]);
    let beto = e.ejercito("hugo", 2, Punto::new(c0.x + 1_000, c0.y), &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    assert!(e.n.en_proteccion_de_campamento(c0));
    assert_eq!(codigo(&e.atacar("gus", ana.1, ObjetivoAtaque::Ejercito(beto.0), false)), rechazos::COMBATE_PROTECCION_DE_CAMPAMENTO, "ni desde allí");
    // Ni contra lo que está allí: un atacante a 12 u del campamento contra uno que está dentro de su radio.
    let fuera = e.ejercito("ivan", 1, Punto::new(c0.x + 9_500, c0.y), &[Tropa::EspadachinesBronce]);
    let dentro = columna(&mut e.n, "jose", 2, Punto::new(c0.x + 9_500, c0.y));
    assert_eq!(codigo(&e.atacar("ivan", fuera.1, ObjetivoAtaque::Ejercito(dentro.0), false)), rechazos::COMBATE_PROTECCION_DE_CAMPAMENTO, "ni contra lo que esté allí");
    // Ni se colocan bandidos allí.
    assert_eq!(e.rechazada("admin", Comando::ColocarBandidos { posicion: Punto::new(c0.x + 5_000, c0.y), nivel: 1 }), rechazos::BANDIDOS_SOBRE_UNA_ZONA);
    // Ni se colocan dentro de una zona de influencia.
    let a = e.a;
    assert_eq!(e.rechazada("admin", Comando::ColocarBandidos { posicion: e.pos(a), nivel: 1 }), rechazos::BANDIDOS_SOBRE_UNA_ZONA);
}

/// Un campamento de bandidos de ese nivel en la ruta de la caravana, a `parte` décimas de ese tramo `(desde, hasta)` del viaje fuera de toda zona y antes de los que ya había
/// ([`comun::tramo_libre_de_la_caravana`]). Devuelve su id y el instante exacto en que el plan de la caravana entra por primera vez a ≤ 7 u de él.
fn bandidos_en(e: &mut Esc, caravana: u64, nivel: u8, (desde, hasta): (Instante, Instante), parte: i64) -> (u64, Instante) {
    let donde = e.n.caravana(caravana).unwrap().plan.as_ref().unwrap().posicion_en(desde + (hasta - desde) * parte / 10).unwrap();
    let id = e.ok("admin", Comando::ColocarBandidos { posicion: donde, nivel }).creadas[0];
    let radio = mc().bandidos.radio_ataque_caravana;
    let mut t = e.n.ahora();
    let llegada = loop {
        if e.n.caravana(caravana).unwrap().plan.as_ref().unwrap().posicion_en(t).unwrap().dist(donde) <= radio {
            break t;
        }
        t += 1_000;
    };
    (id, llegada)
}

/// Un campamento de bandidos de ese nivel al 60 % del tramo del viaje de la caravana fuera de toda zona y antes de los que ya había (dónde caen depende del mundo).
fn bandidos_en_la_ruta(e: &mut Esc, caravana: u64, nivel: u8) -> (u64, Instante) {
    let tramo = comun::tramo_libre_de_la_caravana(&e.n, caravana).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    bandidos_en(e, caravana, nivel, tramo, 6)
}

#[test]
/// La escolta que vence a los bandidos que la acosan los destruye (2026-11-06, pedido del autor): su botín: los recursos, para la caravana, y las monedas, para el héroe de la escolta; la escolta sufre el 5 %.
fn una_escolta_que_gana_el_acoso_destruye_el_campamento_y_su_botin_viaja_en_la_caravana() {
    let m = con_mundo!();
    let mut e = montar_hermanas_lejos(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let escolta: Vec<u64> = [(Tropa::ArquerosCompuesto, 12), (Tropa::EspadachinesBronce, 12)].iter().map(|&(t, cantidad)| e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: t, cantidad }).creadas[0]).collect();
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: escolta.clone() });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    e.lanzar(ca);
    let en_la_caravana = |e: &Esc, r| e.n.caravana(ca).unwrap().contenido.get(&r).copied().unwrap_or(0);
    let antes = [Madera, Piedra, Trigo, Oro].map(|r| en_la_caravana(&e, r));
    let monedas0 = e.n.heroe(carla).unwrap().heroe.monedas;
    let (b1, llegada) = bandidos_en_la_ruta(&mut e, ca, 1);
    e.n.avanzar_hasta(llegada + CONVOCATORIA + 1_000);
    let suyos = |codigo: &str| -> Vec<Hecho> { hechos(&e.n, codigo).into_iter().filter(|h| dato(h, "campamento") == b1 as i64).collect() };
    assert_eq!(suyos("bandidos.saqueo_rechazado").len(), 1, "{:?}", suyos("bandidos.saqueo_rechazado"));
    let vencido = suyos("bandidos.campamento_vencido");
    assert_eq!(vencido.len(), 1, "el campamento cae");
    assert!(e.n.campamento_de_bandidos(b1).is_none());
    assert_eq!(e.n.caravana(ca).unwrap().protegida_hasta, None, "la protección solo se concede tras un saqueo, no tras una defensa");
    assert!(dato(&vencido[0], "madera") > 0 && dato(&vencido[0], "monedas") > 0, "el nivel 1 da recursos y monedas");
    // Por el camino puede vencer también a alguno de los de la plaza: cada victoria cuenta, trae su botín y cuesta el 5 % de la escolta.
    let todos = hechos(&e.n, "bandidos.campamento_vencido");
    assert_eq!(e.n.tecnologia().contador(Contador::BandidosCampamentosDestruidos), todos.len() as u64);
    let suma = |k: &str| todos.iter().map(|h| dato(h, k)).sum::<i64>();
    let despues = [Madera, Piedra, Trigo, Oro].map(|r| en_la_caravana(&e, r));
    assert_eq!(despues, [antes[0] + suma("madera"), antes[1] + suma("piedra"), antes[2] + suma("trigo"), antes[3]], "los recursos viajan en la caravana, sin oro");
    assert_eq!(e.n.heroe(carla).unwrap().heroe.monedas, monedas0 + suma("monedas"), "y las monedas son del héroe de la escolta");
    let quedan: Vec<i64> = escolta.iter().map(|&s| e.n.heroe(carla).unwrap().heroe.escuadra(s).unwrap().cantidad).collect();
    let tras = (0..todos.len()).fold(12, |n, _| n - (n * 5 + 50) / 100);
    assert_eq!(quedan, vec![tras, tras], "el 5 % de bajas por combate (redondeado)");
}

/// Los saqueos de ese campamento a cualquier caravana.
fn saqueos_de(n: &Nucleo, campamento: u64) -> Vec<Hecho> {
    hechos(n, "bandidos.caravana_saqueada").into_iter().filter(|h| dato(h, "campamento") == campamento as i64).collect()
}

/// Lo que lleva la caravana de ese recurso.
fn lleva(n: &Nucleo, caravana: u64, r: Recurso) -> i64 {
    n.caravana(caravana).unwrap().contenido.get(&r).copied().unwrap_or(0)
}

/// El saqueo (Orden_Publico §7, 2026-12-13): sin escolta no hay tirada. Un campamento exterior roba, en el instante exacto del cruce, el 15 / 20 / 30 % de la carga según su nivel; la
/// caravana sigue su viaje (no se pierde, con sus carros), queda protegida 60 minutos y el campamento no vuelve a robarla.
#[test]
fn una_caravana_sin_escolta_que_cruza_el_radio_de_un_campamento_es_saqueada_sin_tirada_en_ese_instante_exacto() {
    let m = con_mundo!();
    // Con las plazas lejos: entre vecinas el 40 % del camino puede caer dentro de una zona, donde los exteriores no actúan.
    for (nivel, porcentaje) in [(3u8, 30), (1, 15)] {
        let mut e = montar_hermanas_lejos(m, 7, true);
        let a = e.a;
        let ca = e.caravana("ana", a, 2);
        e.lanzar(ca);
        let (b, llegada) = bandidos_en_la_ruta(&mut e, ca, nivel);
        e.n.avanzar_hasta(llegada - 1_000);
        assert!(saqueos_de(&e.n, b).is_empty() && lleva(&e.n, ca, Cobre) == 100_000, "aún no ha llegado al radio");
        // En el cruce exacto del plan con el radio la caravana se para y empieza la convocatoria; no pierde nada hasta que acaba.
        e.n.avanzar_hasta(llegada + 1_000);
        assert!(saqueos_de(&e.n, b).is_empty() && lleva(&e.n, ca, Cobre) == 100_000 && e.n.caravana(ca).unwrap().estado == EstadoCaravana::EnBatalla, "parada, en su convocatoria");
        e.n.avanzar_hasta(llegada + CONVOCATORIA + 1_000);
        let h = saqueos_de(&e.n, b);
        assert_eq!(h.len(), 1, "{h:?}");
        let en = h[0].0;
        assert!(en > llegada + CONVOCATORIA - 1_000 && en <= llegada + CONVOCATORIA, "el saqueo se decide al acabar la convocatoria: {en} frente a {llegada}");
        assert_eq!(h[0].2, vec![a], "lo oye la plaza de origen");
        let datos = ["caravana", "origen", "nivel", "porcentaje", "robado", "directo"].map(|k| dato(&h[0], k));
        assert_eq!(datos, [ca as i64, a as i64, nivel as i64, porcentaje * 10_000, porcentaje * 1_000, 1], "directo: sin escolta no hay tirada");
        let k = e.n.caravana(ca).expect("la caravana no se pierde");
        assert_eq!((k.contenido[&Cobre], k.estado, k.carros.len(), k.protegida_hasta), (100_000 - porcentaje * 1_000, EstadoCaravana::EnTransito, 2, Some(en + 60 * MIN)));
        assert_eq!(e.n.campamento_de_bandidos(b).unwrap().ultimo_saqueo, Some(en), "el intervalo del campamento empieza al resolverse");
        assert_eq!((e.n.tecnologia().contador(Contador::CaravanasDestruidasOCapturadas), hechos(&e.n, "comercio.caravana_perdida").len()), (0, 0), "no se pierde la caravana");
        // La foto conserva la protección de la caravana y el intervalo del campamento.
        let vuelta = nucleo::Estado::deserializar(&e.n.estado().serializar(), &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
        assert_eq!((vuelta.comercio.caravana(ca).unwrap().protegida_hasta, vuelta.combate.bandidos[&b].ultimo_saqueo), (Some(en + 60 * MIN), Some(en)));
        // Y no la vuelve a robar mientras el viaje siga.
        let fin = e.n.caravana(ca).unwrap().plan.as_ref().unwrap().fin().unwrap();
        e.n.avanzar_hasta(fin + MIN);
        assert_eq!(saqueos_de(&e.n, b).len(), 1);
    }
}

/// Orden_Publico §7.1 y §7.4: la protección de 60 minutos de un saqueo vale frente a cualquier campamento (y el que la respeta no gasta su intervalo), y pasada la protección otro
/// robo se aplica a lo que queda: dos robos del 30 % dejan el 49 %.
#[test]
fn la_proteccion_de_60_minutos_vale_frente_a_otro_campamento_y_dos_robos_del_30_dejan_el_49() {
    let m = con_mundo!();
    // El tramo del viaje fuera de toda zona dura menos de una hora: la protección (`ORDEN_PUBLICO.saqueo.proteccionMinutos`) se acorta a 10 minutos para que quepan dos robos.
    let mut arr = arranque(m, 7);
    std::sync::Arc::make_mut(&mut arr.reglas.economia.datos).orden.saqueo.proteccion = 10 * MIN;
    let mut e = montar_en(Nucleo::nuevo(arr), m, true, 3, 1);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    e.lanzar(ca);
    let tramo = comun::tramo_libre_de_la_caravana(&e.n, ca).expect("un tramo del viaje fuera de toda zona y sin bandidos");
    let ((b1, l1), (b2, l2), (b3, l3)) = (bandidos_en(&mut e, ca, 3, tramo, 2), bandidos_en(&mut e, ca, 3, tramo, 3), bandidos_en(&mut e, ca, 3, tramo, 9));
    assert!(l2 - l1 < 10 * MIN && l3 - l1 > 10 * MIN, "el segundo cae dentro de la protección y el tercero fuera: {} y {} min", (l2 - l1) / MIN, (l3 - l1) / MIN);
    e.n.avanzar_hasta(l3 + 2 * CONVOCATORIA + 1_000);
    assert_eq!([b1, b2, b3].map(|b| saqueos_de(&e.n, b).len()), [1, 0, 1]);
    assert_eq!(e.n.campamento_de_bandidos(b2).unwrap().ultimo_saqueo, None, "el que respeta la protección no gasta su intervalo");
    assert_eq!(lleva(&e.n, ca, Cobre), 49_000, "el segundo 30 % se aplica a lo que quedaba");
}

/// Orden_Publico §7.1: el intervalo mínimo del campamento (30 min el de nivel 3) empieza al resolverse el saqueo: una segunda caravana que cruza antes no se toca, y no gasta
/// ni su carga ni su protección; otra que cruza pasado el intervalo, sí se roba.
#[test]
fn un_campamento_no_vuelve_a_saquear_hasta_cumplir_su_intervalo_minimo() {
    let m = con_mundo!();
    for (espera, saqueada) in [(10 * MIN, false), (45 * MIN, true)] {
        let mut e = montar_hermanas_lejos(m, 7, true);
        let a = e.a;
        let ca1 = e.caravana("ana", a, 1);
        e.lanzar(ca1);
        let (b, _) = bandidos_en_la_ruta(&mut e, ca1, 3);
        e.avanzar(espera);
        let ca2 = e.caravana("ana", a, 1);
        e.lanzar(ca2);
        // Hasta que cruza el radio del campamento: más allá del tramo libre pueden esperarla otros.
        let (donde, radio) = (e.n.campamento_de_bandidos(b).unwrap().posicion, mc().bandidos.radio_ataque_caravana);
        let plan = e.n.caravana(ca2).unwrap().plan.clone().unwrap();
        let cruce = (e.n.ahora()..).step_by(1_000).find(|&t| plan.posicion_en(t).unwrap().dist(donde) <= radio).unwrap();
        e.n.avanzar_hasta(cruce + CONVOCATORIA + 1_000);
        let robadas: Vec<i64> = saqueos_de(&e.n, b).iter().map(|h| dato(h, "caravana")).collect();
        let (cobre, protegida) = (lleva(&e.n, ca2, Cobre), e.n.caravana(ca2).unwrap().protegida_hasta.is_some());
        assert_eq!((robadas, cobre, protegida), if saqueada { (vec![ca1 as i64, ca2 as i64], 70_000, true) } else { (vec![ca1 as i64], 100_000, false) }, "tras {} min", espera / MIN);
    }
}

/// Orden_Publico §7.1: un carro vacío no se asalta ni gasta el intervalo del campamento.
#[test]
fn un_carro_vacio_no_se_asalta_ni_gasta_el_intervalo_del_campamento() {
    let m = con_mundo!();
    let mut e = montar_hermanas_lejos(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    e.lanzar(ca);
    // Se le vacía la carga (la foto es lo que lo permite).
    let (n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| s.comercio.flota.iter_mut().filter(|c| c.id == ca).for_each(|c| c.contenido.clear()));
    e.n = n;
    let (b, llegada) = bandidos_en_la_ruta(&mut e, ca, 3);
    let version = e.n.version();
    e.n.avanzar_hasta(llegada + 1_000);
    let hechos_de_saqueo = e.n.cambios_desde(version).unwrap().flat_map(|c| c.eventos.iter()).filter(|h| h.codigo.starts_with("bandidos.") && h.dato("campamento") == Some(b as i64)).count();
    assert_eq!(hechos_de_saqueo, 0);
    assert_eq!((e.n.campamento_de_bandidos(b).unwrap().ultimo_saqueo, e.n.caravana(ca).unwrap().protegida_hasta), (None, None));
}

/// Orden_Publico §7.3 punto 3: si la escolta pierde, los bandidos roban el porcentaje y la caravana sigue; la escolta sufre las bajas normales (el 25 %) y no queda a 0.
#[test]
fn una_escolta_debil_pierde_los_bandidos_roban_y_la_caravana_sigue_con_su_escolta_diezmada() {
    let m = con_mundo!();
    let mut e = montar_hermanas_lejos(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 4 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    e.lanzar(ca);
    let (b, llegada) = bandidos_en_la_ruta(&mut e, ca, 3);
    e.n.avanzar_hasta(llegada + CONVOCATORIA + 1_000);
    let h = saqueos_de(&e.n, b);
    assert_eq!(h.len(), 1, "{h:?}");
    assert_eq!((dato(&h[0], "directo"), dato(&h[0], "bajasEscolta")), (0, 1), "con tirada, y el 25 % de 4 soldados es 1");
    let s = e.n.heroe(carla).unwrap().heroe.escuadra(milicia).unwrap();
    assert_eq!((s.cantidad, s.contenedor), (3, militar::escuadra::Contenedor::Escolta(ca)), "la escolta sigue cedida a la caravana");
    let k = e.n.caravana(ca).unwrap();
    assert_eq!((k.contenido[&Cobre], k.protegida_hasta.is_some(), k.escolta.len()), (70_000, true, 1));
    assert!(e.n.campamento_de_bandidos(b).is_some() && hechos(&e.n, "bandidos.campamento_vencido").is_empty(), "el campamento sigue");
    aviso(&e.n, milicia, carla, 4, ca);
    informe_oido_por(&e.n, "bandidos.caravana_saqueada", carla);
}

#[test]
/// La columna y su escolta defienden juntas a la caravana adjunta en una emboscada con números (Orden_Publico §7.3 punto 2; desde el 2026-11-06 es un combate): la columna sufre
/// las bajas del combate (25 % si pierde, 5 % si gana). Si ganan los bandidos roban a la caravana el 30 % de su carga (nivel 3) y ella sigue enganchada y protegida; si gana la columna,
/// el campamento cae y la caravana no pierde nada ni queda protegida.
fn una_caravana_adjunta_a_un_ejercito_se_defiende_en_una_emboscada_con_bajas_y_si_gana_la_columna_el_campamento_cae() {
    let m = con_mundo!();
    for (tropas, gana_el_bandido) in [(&[Tropa::MiliciaLanceros][..], true), (&[Tropa::ArquerosCompuesto][..], false)] {
        // Lejos, como en la anterior: el acoso es fuera de toda zona. Sin los campamentos que levanta el sistema (anillo y por plaza): con las zonas de 24 u
        // (2026-11-23) uno de ellos caía en el camino y emboscaba antes que el de la prueba.
        let mut arr = arranque(m, 7);
        let b = &mut std::sync::Arc::make_mut(&mut arr.reglas.economia.combate).bandidos;
        (b.anillo_minimo, b.anillo_maximo, b.por_plaza) = (0, 0, 0);
        let mut e = montar_en(Nucleo::nuevo(arr), m, true, 3, 2);
        let (a, b) = (e.a, e.b);
        let ca = e.caravana("ana", a, 1);
        let col = e.ejercito("ana", 1, e.pos(a), tropas);
        e.ok("admin", Comando::AdjuntarCaravana { caravana: ca, ejercito: col.0 });
        e.dar(a, Piedra, 100_000);
        e.ok("ana", Comando::CargarCaravana { ejercito: col.0, caravana: ca, asentamiento: a, recurso: Piedra, cantidad: 40_000 });
        let lleno = e.n.capacidad_de_carga(col.0).unwrap();
        e.ok("admin", Comando::DarSuministro { ejercito: col.0, recurso: Madera, cantidad: lleno });
        let soldados0 = e.n.soldados_de_columna(col.0).unwrap();
        e.ok("ana", Comando::MarcharA { ejercito: col.0, destino: e.pos(b) });
        // En el tramo de la marcha fuera de toda zona y antes de los bandidos del artefacto (dónde caen depende del mundo).
        let (desde, hasta) = comun::tramo_libre(&e.n, &e.n.ejercito(col.0).unwrap().plan).expect("un tramo de la marcha fuera de toda zona y sin bandidos");
        let donde = e.n.ejercito(col.0).unwrap().plan.posicion_en(desde + (hasta - desde) * 6 / 10).unwrap();
        let mio = e.ok("admin", Comando::ColocarBandidos { posicion: donde, nivel: 3 }).creadas[0];
        // Hasta el final de ese tramo: pasado el suyo y antes de los demás.
        e.n.avanzar_hasta(hasta);
        let suyos = |codigo: &str| -> Vec<Hecho> { hechos(&e.n, codigo).into_iter().filter(|h| dato(h, "campamento") == mio as i64).collect() };
        let (saqueada, rechazado) = (suyos("bandidos.caravana_saqueada"), suyos("bandidos.saqueo_rechazado"));
        assert_eq!((saqueada.len(), rechazado.len()), (gana_el_bandido as usize, !gana_el_bandido as usize), "{tropas:?}: {saqueada:?} {rechazado:?}");
        let k = e.n.caravana(ca).expect("la caravana nunca se pierde");
        assert_eq!((k.contenido[&Piedra], k.protegida_hasta.is_some()), (if gana_el_bandido { 28_000 } else { 40_000 }, gana_el_bandido), "{tropas:?}: el 30 % de la carga si ganan los bandidos");
        let bajas = if gana_el_bandido { 25 } else { 5 };
        assert_eq!(e.n.soldados_de_columna(col.0).unwrap(), soldados0 - (soldados0 * bajas + 50) / 100, "{tropas:?}: el {bajas} % de bajas");
        assert_eq!(e.n.estado().combate.bandidos.contains_key(&mio), gana_el_bandido, "{tropas:?}: el campamento cae si gana la columna");
        assert_eq!(suyos("bandidos.campamento_vencido").len(), !gana_el_bandido as usize);
        assert!(e.n.ejercito(col.0).unwrap().caravanas_adjuntas.contains(&ca), "sigue enganchada");
        assert_eq!(e.n.tecnologia().contador(Contador::CaravanasDestruidasOCapturadas), 0);
        let lleva: i64 = e.n.ejercito(col.0).unwrap().columna.carga.values().sum();
        let cabe = e.n.capacidad_de_carga(col.0).unwrap();
        assert_eq!((lleva, cabe), (lleno, lleno + if gana_el_bandido { 12_000 } else { 0 }), "{tropas:?}: lo robado es hueco que vuelve a tener la caravana");
    }
}

// ───────────────────────────── 8. Conquista con visitantes, foto y determinismo ─────────────────────────────

#[test]
fn solo_defiende_quien_esta_dentro_el_visitante_con_su_columna_si_y_la_de_la_misma_faccion_a_la_puerta_no() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (b, beto, ana) = (s.e.b, s.beto, s.ana);
    // Un héroe de la Facción 2 llega de visita con su columna y entra con todo (queda dentro, fuera del mapa); defiende con ella, en el cupo que dejan los residentes.
    let visita = s.e.ejercito("carla", 2, s.e.pos(b), &[Tropa::MiliciaLanceros]);
    s.e.ok("carla", Comando::Guarnecer { asentamiento: b, heroe: visita.1 });
    let hq = s.e.n.heroe(visita.1).unwrap().heroe.escuadras[0].id;
    assert_eq!(s.e.n.heroe(visita.1).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(b as u32));
    assert!(!s.e.n.en_el_mapa(visita.0), "la columna que entró no está en el mapa");
    let antes = s.e.n.heroe(visita.1).unwrap().heroe.escuadra(hq).unwrap().cantidad;
    // Otro héroe de la Facción 2 se queda con su columna en el mapa, a la puerta, sin entrar: no está dentro y no defiende (2026-10-22).
    let a_la_puerta = s.e.ejercito("fede", 2, s.e.pos(b), &[Tropa::MiliciaLanceros]);
    let hf = s.e.n.heroe(a_la_puerta.1).unwrap().heroe.escuadras[0].id;
    let antes_fuera = s.e.n.heroe(a_la_puerta.1).unwrap().heroe.escuadra(hf).unwrap().cantidad;

    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    let h = &hechos(&s.e.n, "combate.asedio_conquista");
    assert_eq!(h.len(), 1, "la plaza cae pese a la ayuda");
    let tras = s.e.n.heroe(visita.1).unwrap();
    assert!(tras.heroe.escuadra(hq).unwrap().cantidad < antes, "la escuadra de la columna que entró sufrió bajas: defendió");
    let fuera = s.e.n.heroe(a_la_puerta.1).unwrap();
    assert_eq!(fuera.heroe.escuadra(hf).unwrap().cantidad, antes_fuera, "la columna de la misma Facción a la puerta, en el mapa, no defendió: ni una baja");
    assert!(!s.e.n.heroe_herido(a_la_puerta.1) && s.e.n.en_el_mapa(a_la_puerta.0));
    assert!(s.e.n.heroe_herido(visita.1) && s.e.n.heroe_herido(beto), "los dos defensores en persona quedan heridos");
    // Sale con la columna con la que entró, que ya está otra vez en el mapa, y no es residente: no cambia de casa.
    assert_eq!(tras.heroe.presencia.ubicacion, Ubicacion::Columna(visita.0));
    assert!(s.e.n.en_el_mapa(visita.0));
    assert_ne!(tras.heroe.residencia, s.e.n.heroe(beto).unwrap().heroe.residencia);
    assert_eq!(s.e.n.ejercito(visita.0).unwrap().columna.faccion, Some(2));
}

#[test]
fn dentro_defienden_la_misma_faccion_los_aliados_y_los_vasallos_y_los_neutrales_y_los_enemigos_no_y_salen_intactos_al_caer_la_plaza() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (b, ana) = (s.e.b, s.ana);
    // La plaza B es de la Facción 2: la 4 es su aliada, la 5 su vasalla, la 3 no tiene relación con ella y la 6 está en guerra con ella.
    for (x, r) in [(4, Relacion::Alianza), (5, Relacion::Vasallaje), (6, Relacion::Guerra)] {
        s.e.ok("admin", Comando::FijarRelacion { a: 2, b: x, relacion: Some(r) });
    }
    // Por defecto la puerta se cierra a los enemigos; «beto», que manda en la plaza, se la abre al de la Facción 6 para comprobar que ni dentro defiende.
    let (cuentas, mut dentro) = ([("alia", 4), ("vasa", 5), ("pepe", 2), ("nora", 3), ("enri", 6)], vec![]);
    let enemigo_cerrado = s.e.ejercito("cerr", 6, s.e.pos(b), &[Tropa::MiliciaLanceros]);
    assert_eq!(s.e.rechazada("cerr", Comando::Guarnecer { asentamiento: b, heroe: enemigo_cerrado.1 }), rechazos::PUERTA_CERRADA, "por defecto la puerta se cierra a los enemigos");
    s.e.ok("beto", comun::acceso(b, true, true, true));
    for (cuenta, faccion) in cuentas {
        let col = s.e.ejercito(cuenta, faccion, s.e.pos(b), &[Tropa::MiliciaLanceros]);
        s.e.ok(cuenta, Comando::Guarnecer { asentamiento: b, heroe: col.1 });
        let escuadra = s.e.n.heroe(col.1).unwrap().heroe.escuadras[0].id;
        assert!(!s.e.n.en_el_mapa(col.0), "{cuenta} está dentro");
        dentro.push((cuenta, faccion, col, escuadra, soldados(&s.e.n, col.1, escuadra)));
    }
    let a_la_puerta = s.e.ejercito("fede", 4, s.e.pos(b), &[Tropa::MiliciaLanceros]);
    let hf = s.e.n.heroe(a_la_puerta.1).unwrap().heroe.escuadras[0].id;

    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    assert_eq!(hechos(&s.e.n, "combate.asedio_conquista").len(), 1, "la plaza cae pese a la ayuda de los suyos");
    for (cuenta, faccion, col, escuadra, antes) in dentro {
        let h = s.e.n.heroe(col.1).unwrap();
        let ahora = h.heroe.escuadra(escuadra).unwrap().cantidad;
        // Salen al mapa con su columna (nadie queda en una plaza conquistada); los que defendieron, con las bajas y heridos; los demás, intactos.
        assert_eq!((h.heroe.presencia.ubicacion, s.e.n.en_el_mapa(col.0)), (nucleo_ubicacion_columna(col.0), true), "{cuenta} sale al mapa con su columna");
        if matches!(faccion, 2 | 4 | 5) {
            assert!(ahora < antes && s.e.n.heroe_herido(col.1), "{cuenta} (F{faccion}) defendió: bajas {antes} -> {ahora} y herido");
        } else {
            assert!(ahora == antes && !s.e.n.heroe_herido(col.1), "{cuenta} (F{faccion}) no defiende nunca, aunque estuviera dentro: sale sin perder nada ({antes} -> {ahora})");
        }
    }
    assert_eq!(soldados(&s.e.n, a_la_puerta.1, hf), completa(Tropa::MiliciaLanceros), "la aliada a la puerta, en el mapa, no defendió");
    assert!(!s.e.n.heroe_herido(a_la_puerta.1));
}

fn nucleo_ubicacion_columna(c: u64) -> militar::presencia::Ubicacion {
    militar::presencia::Ubicacion::Columna(c)
}

/// El mismo guion de dos asedios con bandidos y un anillo a su alrededor, con las órdenes en instantes fijos: `avanzar` solo decide cómo se mueve el reloj entre
/// ellas.
fn primera_mitad(e: &mut Esc, m: &'static M) -> (u64, (u64, u64)) {
    e.sin_proteccion();
    let (a, b) = (e.a, e.b);
    let base = e.n.ahora();
    e.en(base + MIN);
    let beto = e.heroe_en(&m.0, "beto", 2, b);
    e.defensor(beto, &[Tropa::MiliciaLanceros]);
    let ana = e.ejercito("ana", 1, e.pos(b), &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    e.en(base + 10 * MIN);
    assert!(e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut e.n);
    e.fijo = None;
    let _ = a;
    (beto, ana)
}

fn segunda_mitad(e: &mut Esc, m: &'static M, beto: u64, avanzar: &dyn Fn(&mut Esc, Instante)) {
    let a = e.a;
    let _ = (m, beto);
    let base = DIA;
    avanzar(e, base + 2 * HORA);
    let suyo = e.n.campamentos_de_bandidos().find(|c| c.origen == nucleo::OrigenBandidos::Plaza(a)).cloned().expect("la plaza A tiene su campamento");
    e.en(base + 2 * HORA);
    let gus = e.ejercito("gus", 3, suyo.posicion, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    assert!(e.atacar("gus", gus.1, ObjetivoAtaque::Campamento(suyo.id), false).aceptada());
    avanzar(e, base + 4 * HORA);
    e.en(base + 4 * HORA);
    let hugo = e.ejercito("hugo", 3, e.pos(e.b), &[Tropa::EspadachinesBronce]);
    e.ok("admin", Comando::FijarRelacion { a: 3, b: 1, relacion: Some(Relacion::Guerra) });
    assert_eq!(codigo(&e.atacar("hugo", hugo.1, ObjetivoAtaque::Asentamiento(e.b), false)), rechazos::COMBATE_PLAZA_PROTEGIDA);
    avanzar(e, base + 30 * HORA);
    e.fijo = None;
    e.n.avanzar_hasta(base + 30 * HORA);
}

fn guion(m: &'static M, semilla: u64, avanzar: &dyn Fn(&mut Esc, Instante)) -> Esc {
    let mut e = montar(m, semilla, false);
    let (beto, _) = primera_mitad(&mut e, m);
    segunda_mitad(&mut e, m, beto, avanzar);
    e
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let m = con_mundo!();
    let normal = guion(m, 3, &|e, t| e.n.avanzar_hasta(t));
    assert_eq!(normal.n.hash_estado(), guion(m, 3, &|e, t| e.n.avanzar_hasta(t)).n.hash_estado(), "repetible");
    assert_eq!(normal.n.hash_estado(), guion(m, 3, &|_, _| {}).n.hash_estado(), "acelerado de un golpe");
    let a_trozos = guion(m, 3, &|e, t| {
        let ahora = e.n.ahora();
        for s in 1..=5 {
            e.n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.n.hash_estado(), a_trozos.n.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    assert_ne!(normal.n.hash_estado(), guion(m, 4, &|e, t| e.n.avanzar_hasta(t)).n.hash_estado(), "otra semilla, otro mundo");
    // El guion hizo de verdad lo que se espera.
    for h in ["combate.asedio_conquista", "combate.campamento_destruido", "asentamiento.conquistada", "asentamiento.ocupacion_terminada", "asentamiento.proteccion_terminada", "bandidos.campamento_aparece"] {
        assert!(!hechos(&normal.n, h).is_empty(), "el guion no produjo «{h}»");
    }
    // Pasadas 28 horas desde el guion no queda ninguna cita de combate pendiente que no sea la reaparición del campamento destruido (ya vencida).
    assert!(de_combate_pendientes(&normal.n).is_empty());
}

#[test]
fn una_foto_con_la_conquista_en_proteccion_recupera_el_mismo_mundo_y_los_plazos_vencen_a_su_hora() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    let sin_parar = {
        let mut e = montar(m, 9, false);
        let (beto, _) = primera_mitad(&mut e, m);
        e.n.avanzar_hasta(e.n.ahora() + 30 * MIN);
        segunda_mitad(&mut e, m, beto, &|e, t| e.n.avanzar_hasta(t));
        (e.n.hash_estado(), e.n.estado().combate.clone())
    };
    let (a_mitad, beto, cuenta, fijo) = {
        let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let mut e = montar_sobre(n, m, false);
        let (beto, _) = primera_mitad(&mut e, m);
        assert!(e.n.metricas().ordenes_aceptadas > 8, "las órdenes de combate entran al registro");
        // La foto se hace con la plaza protegida y ocupada y sus dos plazos en la cola.
        e.n.avanzar_hasta(e.n.ahora() + 30 * MIN);
        assert!(e.n.plaza_protegida(e.b) && e.n.ocupada_hasta(e.b).is_some());
        e.n.foto_ahora();
        e.n.avanzar_hasta(e.n.ahora() + 5 * MIN);
        e.n.apagar().unwrap();
        (e.n.hash_estado(), beto, e.cuenta, e.fijo)
    };
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo, con la protección y la ocupación a medias");
    let (a, b) = (*n.estado().asentamientos.keys().next().unwrap(), *n.estado().asentamientos.keys().last().unwrap());
    let mut e = Esc { n, a, b, cuenta, fijo };
    assert!(e.n.plaza_protegida(b), "sigue protegida");
    let t_ocupacion = e.n.ocupada_hasta(b).expect("sigue ocupada");
    e.n.avanzar_hasta(t_ocupacion - 1);
    assert!(e.n.estado().asentamientos[&b].economia.ocupado);
    e.n.avanzar_hasta(t_ocupacion);
    assert!(!e.n.estado().asentamientos[&b].economia.ocupado, "la ocupación vence a su hora aunque se recuperara de una foto");
    segunda_mitad(&mut e, m, beto, &|e, t| e.n.avanzar_hasta(t));
    let (tras, antes) = (&e.n.estado().combate, &sin_parar.1);
    for (id, b) in &antes.bandidos {
        assert_eq!(tras.bandidos.get(id), Some(b), "el campamento {id} recuperado es el del mundo que no se interrumpió");
    }
    assert_eq!((tras.bandidos.len(), tras.siguiente_bandidos), (antes.bandidos.len(), antes.siguiente_bandidos));
    assert_eq!((&tras.reaparecen, &tras.anillos, &tras.destruidos), (&antes.reaparecen, &antes.anillos, &antes.destruidos), "los plazos y la historia de los bandidos coinciden");
    assert_eq!(tras.guarniciones, antes.guarniciones);
    assert_eq!(e.n.hash_estado(), sin_parar.0);
    e.n.apagar().unwrap();
}

// ───────────────────────────── 9. Defender un pueblo desde dentro (Entrar con todo, 2026-10-22) ─────────────────────────────

/// Tropa de élite para el que defiende: con ella dentro, el pueblo resiste a un ejército que sin ella saquea.
const ELITE: [Tropa; 4] = [Tropa::Shardana, Tropa::Shardana, Tropa::Hequetai, Tropa::Hequetai];

/// Un héroe de esa Facción, con sus tropas, entra en el pueblo con su columna: (columna, héroe).
fn entra_en_el_pueblo(e: &mut Esc, cuenta: &str, faccion: u32, pueblo: u64, tropas: &[Tropa]) -> (u64, u64) {
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let (col, h) = e.ejercito(cuenta, faccion, sitio, tropas);
    e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
    (col, h)
}

fn saqueo(e: &mut Esc, pueblo: u64) -> (u64, u64) {
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let saqueador = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    saqueador
}

#[test]
fn en_un_pueblo_defienden_los_de_dentro_de_la_faccion_de_la_madre_y_los_aliados_y_no_los_neutrales_ni_los_que_estan_a_la_puerta() {
    let m = con_mundo!();
    // Referencia: solo con los mineros, el mismo ejército lo saquea.
    {
        let (mut e, pueblo) = con_pueblo(m, 7);
        let beto = saqueo(&mut e, pueblo);
        assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Pueblo(pueblo), false).aceptada());
        assert_eq!(hechos(&e.n, "combate.pueblo_saqueado").len(), 1, "sin nadie dentro, los mineros no bastan");
    }
    // 1. Un aliado dentro defiende con la tropa de su columna: el pueblo resiste, el atacante queda herido y él no.
    for (cuenta, faccion, relacion, defiende) in [("alia", 3, Some(Relacion::Alianza), true), ("vasa", 3, Some(Relacion::Vasallaje), true), ("propia", 1, None, true), ("neu", 3, None, false)] {
        let (mut e, pueblo) = con_pueblo(m, 7);
        if let Some(r) = relacion {
            e.ok("admin", Comando::FijarRelacion { a: 1, b: faccion, relacion: Some(r) });
        }
        let amigo = entra_en_el_pueblo(&mut e, cuenta, faccion, pueblo, &ELITE);
        let soldados0 = e.n.soldados_de_columna(amigo.0).unwrap();
        assert!(!e.n.en_el_mapa(amigo.0));
        let beto = saqueo(&mut e, pueblo);
        assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Pueblo(pueblo), false).aceptada());
        let (resiste, saquea) = (hechos(&e.n, "combate.pueblo_resiste").len(), hechos(&e.n, "combate.pueblo_saqueado").len());
        assert_eq!((resiste, saquea), (defiende as usize, !defiende as usize), "{cuenta}: ¿defiende dentro del pueblo?");
        // El pueblo no cae nunca: quien está dentro sigue dentro. Quien defendió sufre bajas; el que no, ni una.
        assert_eq!(e.n.heroe(amigo.1).unwrap().heroe.presencia.ubicacion, Ubicacion::Pueblo(pueblo));
        assert_eq!(e.n.soldados_de_columna(amigo.0).unwrap() < soldados0, defiende, "{cuenta}: bajas solo si defendió");
        assert_eq!(e.n.heroe_herido(beto.1), defiende, "el atacante queda herido si pierde");
        assert!(!e.n.heroe_herido(amigo.1), "{cuenta}: quien defiende y gana no queda herido, y el neutral no pierde nada");
    }
    // 2. A la puerta, en el mapa, no se defiende aunque sea de la propia Facción y esté a un paso.
    {
        let (mut e, pueblo) = con_pueblo(m, 7);
        let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
        let fuera = e.ejercito("pro", 1, sitio, &ELITE);
        let beto = saqueo(&mut e, pueblo);
        let soldados0 = e.n.soldados_de_columna(fuera.0).unwrap();
        assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Pueblo(pueblo), false).aceptada());
        assert_eq!(hechos(&e.n, "combate.pueblo_saqueado").len(), 1, "la columna a la puerta no defiende");
        assert_eq!((e.n.soldados_de_columna(fuera.0).unwrap(), e.n.heroe_herido(fuera.1), e.n.en_el_mapa(fuera.0)), (soldados0, false, true));
    }
}

#[test]
fn el_residente_y_el_visitante_amigo_que_defienden_un_pueblo_y_pierden_quedan_heridos_y_pierden_la_mitad_del_carro() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 7);
    let madre = e.a;
    e.avanzar(HORA);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(Relacion::Alianza) });
    // Dentro del pueblo: un residente de la madre con tropa floja y 31 000 de madera en el carro, y un aliado visitante con tropa floja y 31 000 de piedra.
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let res = e.ejercito("res", 1, sitio, &[Tropa::Lenadores]);
    e.ok("admin", Comando::FijarResidencia { heroe: res.1, residencia: Some(Residencia::Asentamiento(madre as u32)) });
    e.ok("admin", Comando::DarSuministro { ejercito: res.0, recurso: Madera, cantidad: 31_000 });
    let vis = e.ejercito("vis", 3, sitio, &[Tropa::Lenadores]);
    e.ok("admin", Comando::DarSuministro { ejercito: vis.0, recurso: Piedra, cantidad: 31_000 });
    for (cuenta, h) in [("res", res.1), ("vis", vis.1)] {
        e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
    }
    let beto = saqueo(&mut e, pueblo);
    let t = e.n.ahora();
    assert!(e.atacar("beto", beto.1, ObjetivoAtaque::Pueblo(pueblo), false).aceptada());
    let h = &hechos(&e.n, "combate.pueblo_saqueado")[0];
    assert_eq!((h.0, dato(h, "pueblo"), dato(h, "heridos")), (t, pueblo as i64, 2), "gana el atacante y los dos defensores en persona quedan heridos");
    // El pueblo no cae: siguen dentro, con su columna. Los dos pierden la mitad (hacia abajo) de lo que llevaban: el residente la madera y el visitante amigo la piedra, misma regla para todos.
    assert_eq!((e.n.heroe(res.1).unwrap().heroe.presencia.ubicacion, e.n.heroe(vis.1).unwrap().heroe.presencia.ubicacion), (Ubicacion::Pueblo(pueblo), Ubicacion::Pueblo(pueblo)));
    assert_eq!(e.carga_de_columna(res.0, Madera), 31_000 - 15_000);
    assert_eq!(e.carga_de_columna(vis.0, Piedra), 31_000 - 15_000, "el visitante amigo que defendió también pierde la mitad");
    assert!(e.n.heroe_herido(res.1) && e.n.heroe_herido(vis.1) && !e.n.heroe_herido(beto.1));
    // Lo robado es del vencedor, hasta donde le quepa: el saqueo del almacén y la chatarra ya llenan parte de su carro.
    assert_eq!(dato(h, "carroPerdido"), 30_000, "15 000 de madera y 15 000 de piedra");
    assert!(e.carga_de_columna(beto.0, Madera) + e.carga_de_columna(beto.0, Piedra) >= 15_000, "la mitad robada va a su carro, hasta donde quepa");
}

#[test]
fn quien_esta_dentro_de_la_plaza_asediada_no_se_une_al_ataque_aunque_sea_de_la_faccion_atacante() {
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[Tropa::MiliciaLanceros], &[Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto]);
    let (b, ana) = (s.e.b, s.ana);
    // Un héroe de la Facción atacante (F1) entra en la plaza B como neutral (la puerta se cierra solo a los enemigos) con tropa de élite: ni defiende ni ataca desde dentro.
    let dentro = s.e.ejercito("olga", 1, s.e.pos(b), &ELITE);
    s.e.ok("olga", Comando::Guarnecer { asentamiento: b, heroe: dentro.1 });
    assert!(!s.e.n.en_el_mapa(dentro.0));
    let soldados0 = s.e.n.soldados_de_columna(dentro.0).unwrap();
    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    // La plaza cae con los atacantes de siempre: la élite de dentro no combatió en ningún bando, y sale al mapa con su columna intacta.
    assert_eq!(hechos(&s.e.n, "combate.asedio_conquista").len(), 1);
    assert_eq!((s.e.n.soldados_de_columna(dentro.0).unwrap(), s.e.n.heroe_herido(dentro.1), s.e.n.en_el_mapa(dentro.0)), (soldados0, false, true));
    let h = &hechos(&s.e.n, "combate.asedio_conquista")[0];
    assert_eq!((dato(h, "faccionAtacante"), dato(h, "faccionDefensora")), (1, 2));
}

/// Un asedio con números se resuelve al acabar su convocatoria de 30 s (calibración del sistema 4, M8): deja pasar las que haya abiertas.
fn tras_la_convocatoria(n: &mut Nucleo) {
    let fin = n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max();
    if let Some(h) = fin {
        n.avanzar_hasta(h);
    }
}

#[test]
fn a_una_plaza_se_la_ataca_desde_su_borde() {
    // Tamaños y distancias del mapa, bloque C (2026-11-23): `radioEncuentro` se mide desde el contorno de la plaza, no desde su centro.
    let m = con_mundo!();
    let mut s = asedio(m, 7, &[], &[Tropa::EspadachinesBronce]);
    let b = s.e.b;
    let (centro, radio) = (s.e.pos(b), s.e.n.radio_en(s.e.pos(b)));
    let alcance = s.e.n.estado().reglas.economia.militar.logistica.radio_encuentro;
    assert!(radio > 0);
    // El ayudante pone la columna 1 u al este del punto que se le da.
    let junto = s.e.ejercito("cai", 1, Punto::new(centro.x + radio + alcance - 1_000, centro.y), &[Tropa::EspadachinesBronce]);
    let lejos = s.e.ejercito("dan", 1, Punto::new(centro.x + radio + alcance - 1_000 + 10, centro.y), &[Tropa::EspadachinesBronce]);
    assert_eq!(codigo(&s.e.atacar("cai", junto.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::GUERRA_CONFIRMAR, "a su alcance del borde: solo falta la guerra");
    assert_eq!(codigo(&s.e.atacar("dan", lejos.1, ObjetivoAtaque::Asentamiento(b), false)), rechazos::COMBATE_LEJOS, "un poco más allá, lejos");
}

// ───────────────────────────── 8. Aviso de la tropa cedida que combate (Peticiones del playtest 2026-12-07, §8) ─────────────────────────────

/// Los hechos `codigo` enteros, con quién los oye.
fn eventos(n: &Nucleo, codigo: &str) -> Vec<nucleo::EventoNucleo> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
}

/// El único `escuadra.combatio` de la escuadra: solo lo oye su dueño y dice dónde estaba (`lugar` 1 plaza, 2 pueblo, 3 avanzada, 4 caravana). Devuelve (ganó su bando, bajas, experiencia, aniquilada).
fn aviso(n: &Nucleo, escuadra: u64, dueno: u64, lugar: i64, donde: u64) -> (bool, i64, i64, bool) {
    let todos: Vec<_> = eventos(n, "escuadra.combatio").into_iter().filter(|e| e.dato("escuadra") == Some(escuadra as i64)).collect();
    assert_eq!(todos.len(), 1, "un aviso por combate: {todos:?}");
    let e = &todos[0];
    assert_eq!((e.heroes.clone(), e.ejercitos.is_empty(), e.asentamientos.is_empty(), e.facciones.is_empty(), e.publico), (vec![dueno], true, true, true, false), "solo a su dueño: {e:?}");
    assert_eq!((e.dato("lugar"), e.dato("donde")), (Some(lugar), Some(donde as i64)), "{e:?}");
    assert_eq!(e.valores.iter().find(|(k, _)| *k == "tropa").map(|(_, v)| v.clone()), Some(nucleo::Dato::Texto(n.escuadra(escuadra).unwrap().1.tropa.nombre().into())));
    (e.dato("gana").unwrap() == 1, e.dato("bajas").unwrap(), e.dato("experiencia").unwrap(), e.dato("aniquilada").unwrap() == 1)
}

/// El informe del combate (el hecho que lo resuelve, el último de ese código) lo oye el dueño nombrado, como quien combatió.
fn informe_oido_por(n: &Nucleo, codigo: &str, dueno: u64) {
    let e = eventos(n, codigo).pop().unwrap_or_else(|| panic!("no hay {codigo}"));
    assert!(e.heroes.contains(&dueno), "el dueño de la tropa cedida oye el informe de {codigo}: {e:?}");
}

#[test]
fn la_guarnicion_cedida_de_un_pueblo_que_combate_avisa_a_su_dueno_y_este_oye_el_informe() {
    let m = con_mundo!();
    let (mut e, pueblo) = con_pueblo(m, 9);
    e.avanzar(HORA);
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let fuerte = e.ejercito("beto", 2, sitio, &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::Hequetai]);
    let t = e.t();
    let (_, ana) = columna_en(&mut e.n, t, "ana", 1, sitio);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: ana });
    e.ok("ana", Comando::GuarnecerPueblo { heroe: ana, pueblo, escuadras: vec![milicia] });
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: ana });
    for _ in 0..30 {
        if eventos(&e.n, "escuadra.combatio").iter().any(|a| a.dato("escuadra") == Some(milicia as i64)) {
            break;
        }
        assert!(e.atacar("beto", fuerte.1, ObjetivoAtaque::Pueblo(pueblo), true).aceptada());
    }
    let (gana, bajas, xp, aniquilada) = aviso(&e.n, milicia, ana, 2, pueblo);
    let s = e.n.heroe(ana).unwrap().heroe.escuadra(milicia).unwrap();
    assert_eq!((bajas, aniquilada, xp > 0), (25 - s.cantidad, s.cantidad == 0, true));
    let resiste = hechos(&e.n, "combate.pueblo_resiste").len() == 1;
    assert_eq!(gana, resiste, "gana el bando de la tropa si el pueblo resiste");
    informe_oido_por(&e.n, if resiste { "combate.pueblo_resiste" } else { "combate.pueblo_saqueado" }, ana);
    assert!(eventos(&e.n, "escuadra.combatio").iter().all(|a| a.heroes != vec![fuerte.1]), "el atacante no tiene aviso");
}

#[test]
fn la_guarnicion_cedida_de_una_plaza_asediada_avisa_a_su_dueno_que_no_combatia_en_persona_y_este_oye_el_informe() {
    let m = con_mundo!();
    let mut s = asedio(m, 10, &[Tropa::ArquerosCompuesto], &[Tropa::EspadachinesBronce]);
    let (b, ana) = (s.e.b, s.ana);
    // Un Barracón activo en B: sin él la guarnición no tiene cupo.
    s.e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: b, nivel: 2 });
    s.e.dar(b, Madera, 1_000_000);
    s.e.ok("admin", Comando::AnadirEdificio { asentamiento: b, tipo: Tipo::Barracon });
    for _ in 0..80 {
        if s.e.n.economia(b).unwrap().edificios.iter().any(|x| x.tipo == Tipo::Barracon && x.activo()) {
            break;
        }
        s.e.avanzar(HORA);
    }
    // «carla», de la plaza B, deja una escuadra de guarnición y se va a un campamento de mercenarios: no está dentro, no combate.
    let carla = s.e.heroe_en(&m.0, "carla", 2, b);
    let lanceros = s.e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::Lenadores, cantidad: completa(Tropa::Lenadores) }).creadas[0];
    s.e.ok("carla", Comando::AsignarGuarnicion { heroe: carla, escuadra: lanceros });
    s.e.ok("admin", Comando::ColocarHeroe { heroe: carla, ubicacion: Ubicacion::Mercenarios(0) });
    assert!(s.e.atacar("ana", ana.1, ObjetivoAtaque::Asentamiento(b), true).aceptada());
    tras_la_convocatoria(&mut s.e.n);
    let (gana, bajas, xp, aniquilada) = aviso(&s.e.n, lanceros, carla, 1, b);
    let esc = s.e.n.heroe(carla).unwrap().heroe.escuadra(lanceros).unwrap();
    assert_eq!((bajas, aniquilada, xp > 0), (completa(Tropa::Lenadores) - esc.cantidad, esc.cantidad == 0, true));
    let cae = hechos(&s.e.n, "combate.asedio_conquista").len() == 1;
    assert_eq!(gana, !cae);
    informe_oido_por(&s.e.n, if cae { "combate.asedio_conquista" } else { "combate.asedio_resistido" }, carla);
    assert!(eventos(&s.e.n, "escuadra.combatio").iter().all(|a| a.heroes == vec![carla]), "ningún otro héroe tiene aviso");
}

#[test]
fn la_escolta_cedida_de_una_caravana_asaltada_avisa_a_su_dueno_y_este_oye_el_informe() {
    let m = con_mundo!();
    let mut e = montar_hermanas(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let milicia = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: vec![milicia] });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    let t0 = e.lanzar(ca);
    e.n.avanzar_hasta(t0);
    let atacante = e.ejercito("beto", 2, e.pos(a), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce]);
    assert!(e.atacar("beto", atacante.1, ObjetivoAtaque::Caravana(ca), true).aceptada());
    // La escolta pierde (el atacante intercepta), sufre sus bajas y queda a 0 al volver a casa.
    let (gana, bajas, xp, aniquilada) = aviso(&e.n, milicia, carla, 4, ca);
    assert_eq!((gana, bajas > 0, xp, aniquilada), (false, true, 500, bajas == 25));
    informe_oido_por(&e.n, "combate.caravana_interceptada", carla);
    assert!(eventos(&e.n, "escuadra.combatio").iter().all(|a| a.heroes == vec![carla]), "el atacante no tiene aviso");
}

#[test]
fn la_escolta_cedida_que_gana_el_acoso_de_unos_bandidos_avisa_a_su_dueno_y_este_oye_el_informe() {
    let m = con_mundo!();
    let mut e = montar_hermanas_lejos(m, 7, true);
    let a = e.a;
    let ca = e.caravana("ana", a, 2);
    let carla = e.heroe_en(&m.0, "carla", 1, a);
    let escolta: Vec<u64> = [(Tropa::ArquerosCompuesto, 12), (Tropa::EspadachinesBronce, 12)].iter().map(|&(t, cantidad)| e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa: t, cantidad }).creadas[0]).collect();
    e.ok("admin", Comando::LlevarCaravanaAlTaller { caravana: ca });
    e.ok("carla", Comando::AsignarEscolta { caravana: ca, heroe: carla, escuadras: escolta.clone() });
    e.ok("admin", Comando::TerminarCaravana { caravana: ca });
    e.lanzar(ca);
    let (_, llegada) = bandidos_en_la_ruta(&mut e, ca, 1);
    e.n.avanzar_hasta(llegada + CONVOCATORIA + 1_000);
    for &s in &escolta {
        let (gana, bajas, xp, aniquilada) = aviso(&e.n, s, carla, 4, ca);
        assert_eq!((gana, bajas > 0, xp, aniquilada), (true, true, 1_000, false), "la escolta gana el acoso (5 % de bajas)");
    }
    informe_oido_por(&e.n, "bandidos.saqueo_rechazado", carla);
}

/// DISENO_CARAVANAS 9.7: con números, el ejército derrotado que lleva una caravana de fundación la pierde entera (se destruye).
#[test]
fn con_numeros_la_columna_derrotada_pierde_su_caravana_de_fundacion() {
    let m = con_mundo!();
    let mut e = montar(m, 7, true);
    let a = e.a;
    let col = e.ejercito("ana", 1, e.pos(a), &[Tropa::MiliciaLanceros]);
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col.0 });
    assert!(e.n.estado().fundacion.de_columna(col.0).is_some());
    let fuerte = e.ejercito("gus", 3, e.pos(a), &[Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce, Tropa::EspadachinesBronce]);
    assert!(e.atacar("gus", fuerte.1, ObjetivoAtaque::Ejercito(col.0), true).aceptada());
    assert_eq!(dato(&hechos(&e.n, "combate.resuelto")[0], "ganaElAtacante"), 1);
    assert!(e.n.estado().fundacion.caravanas.is_empty(), "se destruye");
    assert_eq!(hechos(&e.n, "fundacion.caravana_perdida").len(), 1);
}

fn botin_de_auditoria(objeto: &str, cantidad: u32) -> comun::Botin {
    use objetos::datos::{Entrada, Tabla};
    let mut a = comun::arranque(comun::reticula(40, 5));
    let cat = &mut std::sync::Arc::make_mut(&mut a.reglas.economia.militar).objetos;
    let fija = |id: &str, n| Entrada::Fija { objeto: id.into(), cantidad: n, probabilidad: 1_000_000, solo_si_gana: false };
    cat.botin.bandidos.insert(1, Tabla(vec![fija("crisol", 1), fija(objeto, cantidad)]));
    let mut n = Nucleo::nuevo(a);
    let ana = columna(&mut n, "ana", 1, c(10, 2));
    dar(&mut n, "d1", ana.1, Tropa::ArquerosCompuesto, completa(Tropa::ArquerosCompuesto));
    let b = colocar(&mut n, "b1", Punto::new(c(10, 2).x + 1_000, c(10, 2).y), 1);
    let r = atacar(&mut n, MIN, "ana", "a1", ana.1, ObjetivoAtaque::Campamento(b), false);
    assert!(r.aceptada() && n.campamento_de_bandidos(b).is_none());
    let mut hechos = comun::botines(&n);
    assert_eq!(hechos.len(), 1);
    let hecho = hechos.pop().unwrap();
    assert_eq!(hecho.heroe, ana.1);
    assert_eq!(hecho.mochila, [("crisol".into(), 1)]);
    assert!(hecho.almacen.is_empty());
    let h = &n.heroe(ana.1).unwrap().heroe;
    assert_eq!(h.mochila.casillas.len(), 1);
    assert_eq!(h.mochila.casillas[&0].cantidad, 1);
    assert!(h.almacen_objetos.casillas.is_empty());
    hecho
}

#[test]
fn obj_06_un_lote_que_no_cabe_en_ningun_destino_se_pierde() {
    let cat = objetos::Catalogo::default();
    let lote = 1 + cat.casillas_mochila.max(cat.casillas_almacen);
    assert_eq!(botin_de_auditoria("dagas_inicio", lote).perdido, [("dagas_inicio".into(), lote)]);
}

#[test]
fn obj_06_una_referencia_invalida_no_es_perdida_por_espacio() {
    // Se inyecta el error después de cargar el catálogo.
    let hecho = botin_de_auditoria("objeto_inexistente", 1);
    assert!(hecho.perdido.is_empty(), "{:?}", hecho.perdido);
}

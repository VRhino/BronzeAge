//! Quién entra en la batalla y el comandante en el ticket (entrada 82; Combate §3.1, Batalla_Unity_Ciclo §4): con más héroes que plazas entran
//! primero los humanos, luego los mercenarios de los Séquitos por rondas (uno por comandante presente, en la prioridad que cada uno fijó) y al final los demás bots; un bando sin humanos se
//! ordena como siempre. El comando `priorizar_sequito` fija esa prioridad. La ordenación es pura (`combate::seleccion`) y se prueba con datos; las pruebas sobre el mundo real (artefacto
//! `generador/salida/mundo/mundo-*.bin`; se omiten si no está) montan un combate con números en campo abierto y la batalla de Unity.

mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use combate::seleccion::{seleccionar, Candidato};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::Controlador;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{batalla, ids};
use combate::resolucion::Lado;
use contrato::v1::{self as pb, entidad::Cuerpo};
use nucleo::{rechazos, Clase, Comando, Estado, Nucleo, ObjetivoAtaque, PagarCon};

const MIN: Instante = MS_POR_MINUTO;

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

// ───────────────────────────── 1. La ordenación, con datos ─────────────────────────────

fn humano(heroe: u64, nivel: u32, poder: i64) -> Candidato {
    Candidato { heroe, nivel, poder, humano: true, sequito: None }
}

fn bot(heroe: u64, nivel: u32, poder: i64) -> Candidato {
    Candidato { heroe, nivel, poder, humano: false, sequito: None }
}

/// Un mercenario del Séquito de `comandante`, en el puesto `puesto` de su prioridad.
fn mercenario(heroe: u64, nivel: u32, poder: i64, comandante: u64, puesto: usize) -> Candidato {
    Candidato { heroe, nivel, poder, humano: false, sequito: Some((comandante, puesto)) }
}

/// El orden de siempre (Combate §3.1), tal como estaba antes del Séquito: nivel, poder, id.
fn orden_de_siempre(candidatos: &[Candidato], tope: usize) -> (Vec<u64>, Vec<u64>) {
    let mut v = candidatos.to_vec();
    v.sort_by(|a, b| b.nivel.cmp(&a.nivel).then(b.poder.cmp(&a.poder)).then(a.heroe.cmp(&b.heroe)));
    let fuera = v.split_off(tope.min(v.len()));
    (v.iter().map(|c| c.heroe).collect(), fuera.iter().map(|c| c.heroe).collect())
}

fn entran(candidatos: &[Candidato], tope: usize) -> Vec<u64> {
    seleccionar(candidatos, tope).entran
}

#[test]
fn los_humanos_entran_primero_y_entre_ellos_en_el_orden_de_siempre() {
    // El bot es el de más nivel y más poder; aun así, con dos humanos y un solo hueco más allá de ellos, es el que se aparta.
    let cs = [bot(1, 9, 900), humano(2, 1, 10), humano(3, 3, 5), humano(4, 3, 50)];
    let s = seleccionar(&cs, 3);
    assert_eq!(s.entran, vec![4, 3, 2], "humanos por nivel, luego poder, luego id");
    assert_eq!(s.apartados, vec![1]);
}

#[test]
fn los_mercenarios_de_los_sequitos_entran_por_rondas_en_la_prioridad_de_cada_comandante_y_los_demas_bots_al_final() {
    // A (nivel 5) y B (nivel 4); el Séquito de A, con su prioridad (el de id 22 primero); el de B; y un bot suelto, el de más nivel de todos.
    let cs = [
        humano(11, 4, 10),
        humano(10, 5, 10),
        mercenario(20, 1, 1, 10, 1),
        mercenario(21, 1, 1, 10, 2),
        mercenario(22, 1, 1, 10, 0),
        mercenario(30, 1, 1, 11, 0),
        mercenario(31, 1, 1, 11, 1),
        bot(40, 99, 999),
    ];
    let s = seleccionar(&cs, 15);
    // Humanos (A, B); ronda 1: el primero de A y el primero de B; ronda 2: el segundo de cada uno; ronda 3: el tercero de A; los demás bots.
    assert_eq!(s.entran, vec![10, 11, 22, 30, 20, 31, 21, 40]);
    assert!(s.apartados.is_empty());
}

#[test]
fn dos_comandantes_en_campo_abierto_entran_los_dos_y_tres_mercenarios_dos_del_primero_y_uno_del_segundo() {
    let cs = [
        bot(40, 99, 999),
        humano(10, 2, 10),
        humano(11, 1, 10),
        mercenario(20, 9, 99, 10, 0),
        mercenario(21, 9, 99, 10, 1),
        mercenario(30, 9, 99, 11, 0),
        mercenario(31, 9, 99, 11, 1),
    ];
    let s = seleccionar(&cs, 5);
    assert_eq!(s.entran, vec![10, 11, 20, 30, 21], "dos humanos y, en rondas, el primero de cada uno y el segundo del primero");
    assert_eq!(s.apartados, vec![31, 40]);
}

#[test]
fn un_comandante_con_cuatro_mercenarios_llena_su_bando_de_campo_abierto() {
    let mut cs = vec![humano(10, 1, 1), bot(40, 99, 999)];
    cs.extend((0..4).map(|i| mercenario(20 + i, 1, 1, 10, i as usize)));
    assert_eq!(entran(&cs, 5), vec![10, 20, 21, 22, 23]);
}

#[test]
fn el_que_falta_cede_su_ronda_al_siguiente_de_su_comandante() {
    // Del Séquito de A solo están el segundo y el tercero de su prioridad (el primero está destacado en otra parte): entran en las rondas 1 y 2.
    let cs = [humano(10, 1, 1), humano(11, 1, 1), mercenario(21, 1, 1, 10, 1), mercenario(22, 1, 1, 10, 2), mercenario(30, 1, 1, 11, 0)];
    assert_eq!(entran(&cs, 15), vec![10, 11, 21, 30, 22]);
}

#[test]
fn un_mercenario_sin_su_comandante_en_el_bando_va_con_los_demas_bots() {
    // El comandante 10 no está entre los candidatos (herido, o su mercenario va destacado sin él): su mercenario no es del Séquito aquí, y entra por nivel y poder con los bots.
    let cs = [humano(11, 1, 1), mercenario(20, 5, 5, 10, 0), mercenario(30, 1, 1, 11, 0), bot(40, 3, 3)];
    assert_eq!(entran(&cs, 15), vec![11, 30, 20, 40]);
}

#[test]
fn un_bando_sin_humanos_se_ordena_exactamente_como_hoy() {
    // Cientos de bandos de bots (mercenarios de Séquito incluidos, con comandantes que no están en el bando), con todos los topes: el mismo orden y los mismos apartados que antes.
    let mut semilla = 0x2545_f491_u64;
    let mut azar = |n: u64| {
        semilla = semilla.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (semilla >> 33) % n
    };
    for _ in 0..300 {
        let cuantos = azar(12) as usize;
        let cs: Vec<Candidato> = (0..cuantos)
            .map(|i| {
                let (heroe, nivel, poder) = (100 + azar(30), 1 + azar(4) as u32, azar(5) as i64 * 10);
                match azar(3) {
                    0 => mercenario(heroe, nivel, poder, 7 + i as u64, azar(4) as usize),
                    _ => bot(heroe, nivel, poder),
                }
            })
            .collect();
        for tope in [0, 1, 3, 5, 15] {
            let s = seleccionar(&cs, tope);
            assert_eq!((s.entran, s.apartados), orden_de_siempre(&cs, tope), "tope {tope}, candidatos {cs:?}");
        }
    }
}

#[test]
fn con_humanos_pero_sin_sequitos_van_los_humanos_y_luego_los_bots_en_el_orden_de_siempre() {
    let cs = [bot(1, 9, 9), humano(2, 1, 1), bot(3, 5, 5), humano(4, 2, 1), bot(5, 5, 6)];
    assert_eq!(entran(&cs, 15), vec![4, 2, 1, 5, 3]);
}

// ───────────────────────────── 2. El mundo real ─────────────────────────────

/// Facción 1 (humana) con su Rey y su plaza, y la plaza de la Facción 2 en guerra con ella.
struct E {
    n: Nucleo,
}

impl E {
    fn nuevo(m: &M, ajustar: impl FnOnce(&mut nucleo::Reglas)) -> Self {
        let mut n = mc::nucleo_con(m, ajustar);
        mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        fundar(&mut n, "fundador", 1, sa);
        fundar(&mut n, "gus", 2, sb);
        mc::ok(&mut n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
        E { n }
    }

    /// Un jugador de la Facción 1 con oro en el carro a la puerta del campamento 0.
    fn comandante(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// El jugador `cmd` contrata a un mercenario nuevo a siete días para su Séquito.
    fn con_mercenario(&mut self, cmd: u64) -> u64 {
        let cuenta = self.n.heroe(cmd).unwrap().cuenta.clone();
        let nombre = format!("bot-{cuenta}-{}", self.n.sequito_de(cmd).len());
        let bot = mc::mercenario_ofrecido(&mut self.n, &nombre, 0);
        let r = mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(7), None);
        assert!(r.aceptada(), "{r:?}");
        bot
    }

    /// Como [`E::con_mercenario`], pero con una escuadra de espadachines: el motor lo lleva «Contigo» a la columna de su comandante, con su escuadra, y devuelve (mercenario, escuadra).
    fn con_mercenario_de_campo(&mut self, cmd: u64) -> (u64, u64) {
        let cuenta = self.n.heroe(cmd).unwrap().cuenta.clone();
        let nombre = format!("bot-{cuenta}-{}", self.n.sequito_de(cmd).len());
        let bot = mc::mercenario_ofrecido(&mut self.n, &nombre, 0);
        let unidades = militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades;
        let escuadra = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::EspadachinesBronce, cantidad: unidades }).creadas[0];
        // Quien va en la columna de otro no paga con su carro: paga con monedas.
        mc::ok(&mut self.n, "admin", Comando::DarMonedas { heroe: cmd, cantidad: 1_000_000 });
        let r = mc::dar(&mut self.n, &cuenta, Comando::ContratarMercenario { heroe: cmd, mercenario: bot, trabajo: Trabajo::ServicioPersonal, objetivo: Objetivo::Heroe(cmd), plazo: Some(7), residencia: None, pagar_con: Some(PagarCon::Monedas) });
        assert!(r.aceptada(), "{r:?}");
        self.n.avanzar_hasta(self.n.ahora());
        (bot, escuadra)
    }

    /// La cuenta de `h`; un mercenario no la tiene y quien lo mueve es la administración.
    fn cuenta(&self, h: u64) -> String {
        let cuenta = self.n.heroe(h).expect("existe").cuenta.clone();
        if cuenta.is_empty() { "admin".to_owned() } else { cuenta }
    }

    /// Da a `heroe` una escuadra de `tropa` y la saca del campamento 0 en su propia columna.
    fn salir(&mut self, heroe: u64, tropa: Tropa, politica: Politica) -> u64 {
        let cuenta = self.cuenta(heroe);
        let unidades = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
        // Un firmante espera a la puerta, en su columna; un bot ofrecido ya está dentro.
        if self.n.heroe(heroe).unwrap().columna.is_some() {
            mc::ok(&mut self.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe });
        }
        let escuadra = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe, tropa, cantidad: unidades }).creadas[0];
        mc::ok(&mut self.n, &cuenta, Comando::SalirDelCampamento { campamento: 0, heroe, escuadras: vec![escuadra], carga: vec![], politica, caravana_fundacion: None });
        escuadra
    }

    /// La columna se aleja del campamento y un ejército de la Facción 2 le sale al paso. Devuelve el héroe enemigo.
    fn enemigo_al_paso(&mut self, m: &M, columna: u64) -> u64 {
        let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
        let cuenta = self.cuenta(self.n.ejercito(columna).unwrap().columna.lider);
        mc::ok(&mut self.n, &cuenta, Comando::MarcharA { ejercito: columna, destino: lejos });
        let t = self.n.ahora();
        let atacante = self.n.crear_ejercito(t, "otro", 2, Punto::new(lejos.x + 1_000, lejos.y), 500, 350_000).unwrap();
        let lider = self.n.ejercito(atacante).unwrap().columna.lider;
        mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades });
        self.n.avanzar_hasta(t + 10 * MIN);
        lider
    }

    /// `heroe` (jugador o bot) sale con su escuadra y se une a la columna `columna`.
    fn unir(&mut self, heroe: u64, tropa: Tropa, columna: u64) -> u64 {
        let escuadra = self.salir(heroe, tropa, Politica::Rechazar);
        let cuenta = self.cuenta(heroe);
        mc::ok(&mut self.n, &cuenta, Comando::UnirseEnCampo { heroe, ejercito: columna });
        escuadra
    }
}

/// Una columna de tres jugadores con un mercenario cada uno y un bot suelto de la Facción 1, y un ejército de la Facción 2 al lado. Con el tope de 5 héroes de campo abierto entran los tres
/// jugadores y dos mercenarios; los mercenarios y el bot suelto llevan tropa más fuerte que los jugadores: con el orden de siempre entrarían ellos.
struct Cruce {
    humanos: [u64; 3],
    mercenarios: Vec<u64>,
    escuadras: Vec<(u64, u64)>,
    columna: u64,
    atacante: u64,
}

fn cruce(m: &M) -> (Nucleo, Cruce) {
    let mut e = E::nuevo(m, |_| {});
    let humanos = ["a", "b", "c"].map(|c| e.comandante(c));
    let suelto = mc::firmante(&mut e.n, "suelto", 1, 0, mc::ORO, Controlador::Bot);
    al_cruce(e, m, humanos, &humanos, Some(suelto), |_, _| {})
}

/// Los jugadores `humanos` en una columna con los mercenarios que contratan sus `duenos` (uno por mercenario, en ese orden) y el bot `suelto`, lejos del campamento y con el ejército enemigo al
/// lado. Los mercenarios se contratan con la columna ya formada y el motor los une a ella; `tras_contratar` ve el núcleo y los mercenarios antes de que se aleje.
fn al_cruce(mut e: E, m: &M, humanos: [u64; 3], duenos: &[u64], suelto: Option<u64>, tras_contratar: impl FnOnce(&mut Nucleo, &[u64])) -> (Nucleo, Cruce) {
    // El jugador «a» abre la columna, con la tropa más débil; los demás se le unen.
    let primera = e.salir(humanos[0], Tropa::MiliciaLanceros, Politica::Aceptar);
    let columna = e.n.heroe(humanos[0]).unwrap().columna.unwrap();
    let mut escuadras = vec![(humanos[0], primera)];
    for &h in &humanos[1..] {
        escuadras.push((h, e.unir(h, Tropa::MiliciaLanceros, columna)));
    }
    let mut mercenarios = vec![];
    for &dueno in duenos {
        let (bot, escuadra) = e.con_mercenario_de_campo(dueno);
        escuadras.push((bot, escuadra));
        mercenarios.push(bot);
    }
    tras_contratar(&mut e.n, &mercenarios);
    if let Some(suelto) = suelto {
        escuadras.push((suelto, e.unir(suelto, Tropa::EspadachinesBronce, columna)));
    }
    let atacante = e.enemigo_al_paso(m, columna);
    (e.n, Cruce { humanos, mercenarios, escuadras, columna, atacante })
}

/// Quiénes de la columna combatieron al atacarla el ejército enemigo en `n` (los que cambiaron de escuadra), por id.
fn combatieron(n: &mut Nucleo, c: &Cruce) -> Vec<u64> {
    let escuadra = |n: &Nucleo, h: u64, s: u64| n.heroe(h).unwrap().heroe.escuadras.iter().find(|x| x.id == s).cloned();
    let antes: Vec<_> = c.escuadras.iter().map(|&(h, s)| (h, s, escuadra(n, h, s))).collect();
    mc::ok(n, "otro", Comando::Atacar { heroe: c.atacante, objetivo: ObjetivoAtaque::Ejercito(c.columna), declara_guerra: false });
    let mut v: Vec<u64> = antes.iter().filter(|(h, s, a)| escuadra(n, *h, *s) != *a).map(|(h, ..)| *h).collect();
    v.sort_unstable();
    v
}

#[test]
fn en_campo_abierto_entran_los_humanos_luego_sus_mercenarios_por_rondas_y_al_final_los_demas_bots() {
    let m = con_mundo!();
    let (mut n, c) = cruce(m);
    assert_eq!(n.ejercito(c.columna).unwrap().columna.participantes.len(), 7, "tres jugadores, sus tres mercenarios y el bot suelto");
    let mut esperados = c.humanos.to_vec();
    esperados.extend([c.mercenarios[0], c.mercenarios[1]]);
    esperados.sort_unstable();
    assert_eq!(combatieron(&mut n, &c), esperados, "los tres jugadores y, de las rondas, el mercenario de a y el de b; el de c y el bot suelto se apartan");
}

#[test]
fn el_orden_de_los_comandantes_en_la_ronda_es_el_de_los_humanos() {
    // Si «c» sube de nivel, pasa a ser el primero de los jugadores: su mercenario abre la ronda y el del último (ahora «b») queda fuera.
    let m = con_mundo!();
    let (n, c) = cruce(m);
    let [a, b, cc] = c.humanos;
    let (mut n, _dir) = mc::retocado(m, &n, |estado| estado.militar.heroes.get_mut(&cc).unwrap().heroe.nivel = 5);
    let mut esperados = vec![a, b, cc, c.mercenarios[2], c.mercenarios[0]];
    esperados.sort_unstable();
    assert_eq!(combatieron(&mut n, &c), esperados);
}

#[test]
fn con_dos_mercenarios_entra_el_que_su_comandante_puso_primero() {
    // «a» tiene el Mando 10 y dos mercenarios; «b», uno. Con cinco plazas entran los tres jugadores y una ronda: el primero de «a» y el de «b».
    let m = con_mundo!();
    for el_segundo_primero in [false, true] {
        let mut e = E::nuevo(m, |_| {});
        let humanos = ["a", "b", "c"].map(|c| e.comandante(c));
        let [a, b, _] = humanos;
        let (n, _dir) = mc::retocado(m, &e.n, |estado| {
            estado.contratos.mando.insert(a, 1_620);
        });
        e.n = n;
        let (mut n, c) = al_cruce(e, m, humanos, &[a, a, b], None, |n, mercenarios| {
            if el_segundo_primero {
                assert!(priorizar(n, a, &[mercenarios[1], mercenarios[0]]).aceptada());
            }
        });
        let (uno, otro, de_b) = (c.mercenarios[0], c.mercenarios[1], c.mercenarios[2]);
        let mut esperados = humanos.to_vec();
        esperados.extend([if el_segundo_primero { otro } else { uno }, de_b]);
        esperados.sort_unstable();
        assert_eq!(combatieron(&mut n, &c), esperados, "el segundo de «a» se aparta");
    }
}

// ───────────────────────────── 3. El comando de prioridad ─────────────────────────────

/// Un jugador con el Mando 25 (tres plazas) y su Séquito lleno.
fn con_tres(m: &M) -> (Nucleo, tempfile::TempDir, u64, [u64; 3]) {
    let mut e = E::nuevo(m, |_| {});
    let cmd = e.comandante("cmd");
    let (n, dir) = mc::retocado(m, &e.n, |estado| {
        estado.contratos.mando.insert(cmd, 7_920);
    });
    e.n = n;
    let sequito = [(); 3].map(|()| e.con_mercenario(cmd));
    (e.n, dir, cmd, sequito)
}

fn su_heroe(n: &Nucleo, id: u64) -> pb::Heroe {
    match propios::proyectar(n, Espectador::Heroe(Some(id)), Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

fn priorizar(n: &mut Nucleo, cmd: u64, lista: &[u64]) -> nucleo::Respuesta {
    let cuenta = n.heroe(cmd).unwrap().cuenta.clone();
    mc::dar(n, &cuenta, Comando::PriorizarSequito { heroe: cmd, mercenarios: lista.to_vec() })
}

fn priorizar_rechazado(n: &mut Nucleo, quien: u64, cmd: u64, lista: &[u64]) -> &'static str {
    let cuenta = n.heroe(quien).unwrap().cuenta.clone();
    mc::rechazo(n, &cuenta, Comando::PriorizarSequito { heroe: cmd, mercenarios: lista.to_vec() })
}

#[test]
fn el_comandante_fija_el_orden_de_su_sequito_y_lo_ve_en_ese_orden() {
    let m = con_mundo!();
    let (mut n, _dir, cmd, [a, b, c]) = con_tres(m);
    assert_eq!(n.sequito_de(cmd), vec![a, b, c], "sin fijar, por id");
    let r = priorizar(&mut n, cmd, &[c, a, b]);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(n.sequito_de(cmd), vec![c, a, b]);
    assert_eq!(su_heroe(&n, cmd).sequito.iter().map(|x| x.mercenario_id.clone()).collect::<Vec<_>>(), vec![ids::heroe(c), ids::heroe(a), ids::heroe(b)], "la foto del comandante lo lleva en su orden");
    // Lo mismo otra vez no cambia nada; otro orden, sí.
    mc::sin_cambios(&mut n, "cmd", Comando::PriorizarSequito { heroe: cmd, mercenarios: vec![c, a, b] });
    assert!(priorizar(&mut n, cmd, &[b, c, a]).aceptada());
    assert_eq!(n.sequito_de(cmd), vec![b, c, a]);
    // Quien deja el Séquito sale de la lista y los demás conservan su orden.
    assert!(mc::dar(&mut n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: c }).aceptada());
    assert_eq!(n.sequito_de(cmd), vec![b, a]);
}

#[test]
fn la_lista_ha_de_ser_el_sequito_entero_sin_repetidos_y_solo_la_fija_su_comandante() {
    let m = con_mundo!();
    let (mut n, _dir, cmd, [a, b, c]) = con_tres(m);
    let otro = mc::firmante(&mut n, "otro", 1, 0, mc::ORO, Controlador::Humano);
    let ajeno = mc::mercenario_ofrecido(&mut n, "ajeno", 0);
    for lista in [vec![a, b], vec![], vec![a, b, c, ajeno], vec![a, b, ajeno], vec![a, a, b], vec![a, b, c, c], vec![a, b, c, otro]] {
        assert_eq!(priorizar_rechazado(&mut n, cmd, cmd, &lista), rechazos::MERCENARIO_LISTA_INVALIDA, "{lista:?}");
    }
    // Quien no es comandante (sin Séquito) no fija nada, ni siquiera con la lista de otro; un bot, tampoco; ni se fija el Séquito de otro.
    assert_eq!(priorizar_rechazado(&mut n, otro, otro, &[a, b, c]), rechazos::MERCENARIO_LISTA_INVALIDA);
    assert_eq!(priorizar_rechazado(&mut n, otro, otro, &[]), rechazos::MERCENARIO_LISTA_INVALIDA);
    let bot = mc::firmante(&mut n, "bot-libre", 1, 0, mc::ORO, Controlador::Bot);
    assert_eq!(priorizar_rechazado(&mut n, bot, bot, &[a]), rechazos::MERCENARIO_SOLO_JUGADORES);
    assert_eq!(priorizar_rechazado(&mut n, otro, cmd, &[c, b, a]), rechazos::NO_AUTORIZADO);
    assert_eq!(n.sequito_de(cmd), vec![a, b, c], "ningún rechazo toca el orden");
}

#[test]
fn el_orden_de_prioridad_da_la_vuelta_por_la_foto() {
    let m = con_mundo!();
    let (mut n, _dir, cmd, [a, b, c]) = con_tres(m);
    assert!(priorizar(&mut n, cmd, &[b, c, a]).aceptada());
    let bytes = n.estado().serializar();
    assert_eq!(&bytes[..5], b"BAN78");
    let vuelta = Estado::deserializar(&bytes, &n.estado().reglas.clone(), n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.contratos, n.estado().contratos);
    assert_eq!(vuelta.contratos.prioridad_sequito[&cmd], vec![b, c, a]);
    assert_eq!(vuelta.serializar(), bytes);
    let (reabierto, _dir) = mc::retocado(m, &n, |_| {});
    assert_eq!(reabierto.sequito_de(cmd), vec![b, c, a]);
}

// ───────────────────────────── 4. El ticket de Unity ─────────────────────────────

#[test]
fn el_ticket_dice_el_comandante_de_cada_mercenario_y_la_composicion_se_cierra_al_abrir() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, |r| r.batallas_en_unity = true);
    let cmd = e.comandante("a");
    let tardio = e.comandante("tardio");
    e.salir(cmd, Tropa::MiliciaLanceros, Politica::Aceptar);
    let columna = e.n.heroe(cmd).unwrap().columna.unwrap();
    let (merc, _) = e.con_mercenario_de_campo(cmd);
    e.salir(tardio, Tropa::MiliciaLanceros, Politica::Aceptar);
    let columna_tardia = e.n.heroe(tardio).unwrap().columna.unwrap();
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(&mut e.n, "a", Comando::MarcharA { ejercito: columna, destino: lejos });
    mc::ok(&mut e.n, "tardio", Comando::MarcharA { ejercito: columna_tardia, destino: lejos });
    let t = e.n.ahora();
    let atacante = e.n.crear_ejercito(t, "otro", 2, Punto::new(lejos.x + 1_000, lejos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades });
    e.n.avanzar_hasta(t + 10 * MIN);
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
    let id = e.n.batallas().next().expect("se abrió una batalla").id;

    // El ticket: el mercenario nombra a su comandante; el comandante y el héroe del enemigo, no.
    let t = batalla::ticket(&e.n, e.n.batalla(id).unwrap());
    let comandante = |lado: &pb::BattleSide, h: u64| lado.participantes.iter().find(|p| p.heroe_id == ids::heroe(h)).unwrap_or_else(|| panic!("{h} no está")).comandante_id.clone();
    let (atacante_, defensor) = (t.atacante.as_ref().unwrap(), t.defensor.as_ref().unwrap());
    assert_eq!(comandante(defensor, merc), Some(ids::heroe(cmd)));
    assert_eq!(comandante(defensor, cmd), None);
    assert_eq!(comandante(atacante_, lider), None);

    // La composición se cierra al abrir: una batalla campal no admite a nadie de fuera, aunque sea un humano de la misma Facción, y quien ya combate, mercenario o no, no está en dos batallas: su columna queda bloqueada.
    let cuenta_tardio = e.cuenta(tardio);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta_tardio, Comando::UnirseABatalla { heroe: tardio, batalla: id, lado: Some(Lado::Defensor), escuadras: vec![] }), rechazos::BATALLA_NADIE_DE_FUERA);
    let cuenta_cmd = e.cuenta(cmd);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta_cmd, Comando::UnirseABatalla { heroe: cmd, batalla: id, lado: None, escuadras: vec![] }), rechazos::BATALLA_YA_COMBATE);
    assert!(e.n.heroe_en_batalla(merc) && e.n.heroe_en_batalla(cmd));
    assert_eq!(mc::rechazo(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false }), rechazos::BATALLA_BLOQUEADO);
    let b = e.n.batalla(id).unwrap();
    assert_eq!(b.ticket.defensor.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), vec![cmd, merc]);
    assert!(b.incorporaciones.is_empty());
}

/// Los héroes del bando defensor en el ticket de la batalla que abre el ataque de `atacante` a `columna`, en su orden.
fn defensores_del_ticket(n: &mut Nucleo, atacante: u64, columna: u64) -> Vec<u64> {
    mc::ok(n, "otro", Comando::Atacar { heroe: atacante, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
    n.batallas().next().expect("se abrió una batalla").ticket.defensor.participantes.iter().map(|p| p.heroe).collect()
}

#[test]
fn el_ticket_de_unity_lleva_al_bando_con_humanos_en_el_orden_de_entrada() {
    // La columna va a, b, c, sus mercenarios y el bot suelto; «c» tiene más nivel y pasa a ser el primero de los jugadores, y su mercenario, el primero de la ronda.
    let m = con_mundo!();
    let mut e = E::nuevo(m, |r| r.batallas_en_unity = true);
    let humanos = ["a", "b", "c"].map(|c| e.comandante(c));
    let suelto = mc::firmante(&mut e.n, "suelto", 1, 0, mc::ORO, Controlador::Bot);
    let (n, c) = al_cruce(e, m, humanos, &humanos, Some(suelto), |_, _| {});
    let [a, b, cc] = c.humanos;
    let (mut n, _dir) = mc::retocado(m, &n, |estado| estado.militar.heroes.get_mut(&cc).unwrap().heroe.nivel = 5);
    assert_eq!(n.ejercito(c.columna).unwrap().columna.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), [vec![a, b, cc], c.mercenarios.clone(), vec![suelto]].concat());
    assert_eq!(defensores_del_ticket(&mut n, c.atacante, c.columna), vec![cc, a, b, c.mercenarios[2], c.mercenarios[0], c.mercenarios[1], suelto]);
}

#[test]
fn el_ticket_de_unity_de_un_bando_sin_humanos_va_como_venia() {
    // Dos bots en una columna: el segundo tiene más nivel, y aun así el ticket los lleva en el orden de la columna.
    let m = con_mundo!();
    let mut e = E::nuevo(m, |r| r.batallas_en_unity = true);
    let [uno, otro] = ["uno", "otro-bot"].map(|c| mc::firmante(&mut e.n, c, 1, 0, mc::ORO, Controlador::Bot));
    e.salir(uno, Tropa::MiliciaLanceros, Politica::Aceptar);
    let columna = e.n.heroe(uno).unwrap().columna.unwrap();
    e.unir(otro, Tropa::EspadachinesBronce, columna);
    let atacante = e.enemigo_al_paso(m, columna);
    let (mut n, _dir) = mc::retocado(m, &e.n, |estado| estado.militar.heroes.get_mut(&otro).unwrap().heroe.nivel = 5);
    assert_eq!(defensores_del_ticket(&mut n, atacante, columna), vec![uno, otro]);
}

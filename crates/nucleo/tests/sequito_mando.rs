//! El Mando del comandante (entrada 82; Mercenarios_Por_Contrato §8.4): la XP que gana por las batallas, los asedios, las defensas y las escoltas en que participan él y
//! algún mercenario de su Séquito, la curva de niveles, las plazas que abre, lo que ve el jugador y la foto. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las
//! pruebas se omiten si no está.

mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::Recurso;
use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, Instancia};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comercio::caravana::{Animal, TipoCarro};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::{Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::vista;
use nucleo::{rechazos, Clase, Comando, Dato, Estado, EventoNucleo, Nucleo, ObjetivoAtaque, Peticion, Relacion, Respuesta};

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;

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

/// La XP de cada fila de la tabla de §8.4, tal como la dicen las reglas.
const BATALLA: u32 = 100;
const VICTORIA_BATALLA: u32 = 50;
const ASEDIO: u32 = 200;
const VICTORIA_ASEDIO: u32 = 100;
const DEFENSA: u32 = 100;
const ESCOLTA: u32 = 75;
const BANDIDOS: u32 = 25;
const VICTORIA_BANDIDOS: u32 = 10;

/// La Facción 1 (humana) con su Rey «rey», su plaza junto al campamento 3 y la plaza de la Facción 2 (de «gus»), con la guerra entre las dos.
struct E {
    n: Nucleo,
    plaza: u64,
    ajena: u64,
}

impl E {
    /// Con las batallas en servidores (Unity) o con números.
    fn nuevo(m: &M, unity: bool) -> Self {
        let mut n = mc::nucleo_con(m, |r| r.batallas_en_unity = unity);
        mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        let ajena = fundar(&mut n, "gus", 2, sb);
        mc::ok(&mut n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
        E { n, plaza, ajena }
    }

    /// Un comandante de la Facción 1 con 500 de oro en el carro a la puerta del campamento 0, con su Mando en `xp`: pasa por la foto como un reinicio del servidor (nada da XP sin batallar).
    fn comandante_con_mando(&mut self, m: &M, cuenta: &str, xp: u32) -> (u64, tempfile::TempDir) {
        let cmd = mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano);
        let (n, dir) = mc::retocado(m, &self.n, |s| {
            s.contratos.mando.insert(cmd, xp);
        });
        self.n = n;
        (cmd, dir)
    }

    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// `cmd` contrata, con su cuenta, el servicio personal de `bot` siete días.
    fn contrata(&mut self, cmd: u64, bot: u64) -> Respuesta {
        mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Some(7), None)
    }

    /// Un comandante de la Facción 1 con un mercenario de Séquito a siete días: (comandante, mercenario). Sus cuentas son `cuenta` y `bot-<cuenta>`.
    fn con_sequito(&mut self, cuenta: &str) -> (u64, u64) {
        let cmd = mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano);
        let bot = self.bot(&format!("bot-{cuenta}"));
        let r = self.contrata(cmd, bot);
        assert!(r.aceptada(), "{r:?}");
        (cmd, bot)
    }

    /// La XP de Mando del comandante.
    fn xp(&self, cmd: u64) -> u32 {
        self.n.estado().contratos.mando.get(&cmd).copied().unwrap_or(0)
    }

    /// El comandante ordena a su mercenario.
    fn ordenar(&mut self, cmd: u64, bot: u64, tipo: TipoOrden, objetivo: Objetivo) {
        let cuenta = self.n.heroe(cmd).unwrap().cuenta.clone();
        mc::ok(&mut self.n, &cuenta, Comando::OrdenarMercenario { heroe: cmd, mercenarios: vec![bot], tipo, objetivo });
    }

    /// El comandante sale de su campamento al mando de una columna con una escuadra de lanceros y los mercenarios «Contigo» salen con él, con la suya, y se unen a ella solos. Devuelve la columna.
    fn salen(&mut self, cuenta: &str, cmd: u64, bots: &[u64]) -> u64 {
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut self.n, cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
        let de_cmd = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
        for &bot in bots {
            mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
        }
        mc::ok(&mut self.n, cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![de_cmd], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
        let columna = self.n.heroe(cmd).unwrap().columna.unwrap();
        self.n.avanzar_hasta(self.n.ahora());
        for &bot in bots {
            assert_eq!(self.n.heroe(bot).unwrap().columna, Some(columna), "el motor lleva al mercenario con su comandante");
        }
        columna
    }

    /// Un ejército de la Facción 2, con un humano al mando y una escuadra de espadachines, junto a `donde`: devuelve su líder.
    fn rival(&mut self, donde: Punto) -> u64 {
        let ejercito = self.n.crear_ejercito(self.n.ahora(), "otro", 2, Punto::new(donde.x + 1_000, donde.y), 500, 350_000).unwrap();
        let lider = self.n.ejercito(ejercito).unwrap().columna.lider;
        mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades });
        mc::ok(&mut self.n, "admin", Comando::FijarControlador { heroe: lider, controlador: Controlador::Humano });
        lider
    }
}

/// Un mensaje del servidor de batalla: se acepta.
fn del_servidor(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) {
    let r = n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando));
    assert!(r.aceptada(), "{r:?}");
}

/// Un resultado de la batalla `id` en el que gana `ganador` y todos los héroes que combaten participan.
fn resultado(n: &Nucleo, id: u64, ganador: Lado) -> ResultadoDeBatalla {
    let b = n.batalla(id).unwrap();
    ResultadoDeBatalla {
        resultado_id: format!("res-{id}"),
        revision: b.ticket.revision,
        intento: "a1".into(),
        inicio: 1_000,
        fin: 61_000,
        ganador,
        razon: Razon::ObjetivosCapturados,
        objetivos: vec![("bandera".into(), Some(ganador))],
        por_escuadra: b.escuadras_de().map(|e| ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos, muertos: 0 }).collect(),
        por_heroe: b.heroes_que_combaten().map(|h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
        empate: false,
    }
}

/// Abre en el servidor de batalla la batalla `id` sin humanos, un minuto después. Devuelve el instante en que empieza.
fn empezar(n: &mut Nucleo, id: u64) -> Instante {
    let t = n.ahora() + MIN;
    let revision = n.batalla(id).unwrap().ticket.revision;
    let instancia = Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() };
    let asignacion = Asignacion { intento: "a1".into(), servidor: "ignorado: lo pone el actor".into(), revision, instancia, tokens: vec![] };
    del_servidor(n, t, "asignacion", Comando::RegistrarAsignacion { batalla: id, asignacion });
    del_servidor(n, t, "inicio", Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision });
    t
}

/// Cierra la batalla `id` con `resultado` un minuto después de `desde`.
fn cerrar(n: &mut Nucleo, id: u64, desde: Instante, ganador: Lado) -> Respuesta {
    let res = resultado(n, id, ganador);
    n.aplicar_en(desde + MIN, Peticion::de_servidor_de_batalla("srv", "resultado", Comando::AplicarResultado { batalla: id, resultado: res }))
}

/// Un campo abierto: la columna de `cmd` (con los `bots` que van) es atacada por un ejército de la Facción 2. `antes` toca el mundo justo antes del ataque. Devuelve la batalla abierta.
fn abrir_campo(e: &mut E, m: &M, cuenta: &str, cmd: u64, bots: &[u64], antes: impl FnOnce(&mut Nucleo)) -> u64 {
    let columna = e.salen(cuenta, cmd, bots);
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(&mut e.n, cuenta, Comando::MarcharA { ejercito: columna, destino: lejos });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    let donde = e.n.ejercito(columna).unwrap().posicion_en(llegada);
    let lider = e.rival(donde);
    antes(&mut e.n);
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
    e.n.batallas().next().expect("se abrió una batalla").id
}

/// Juega la batalla `id` y la cierra con la victoria de `ganador`: devuelve la respuesta del resultado.
fn jugar(n: &mut Nucleo, id: u64, ganador: Lado) -> Respuesta {
    let t = empezar(n, id);
    cerrar(n, id, t, ganador)
}

/// Un campo abierto entero, con el rival atacando: gana `ganador`.
fn batalla_de_campo(e: &mut E, m: &M, cuenta: &str, cmd: u64, bots: &[u64], ganador: Lado) -> u64 {
    let id = abrir_campo(e, m, cuenta, cmd, bots, |_| {});
    let r = jugar(&mut e.n, id, ganador);
    assert!(r.aceptada(), "{r:?}");
    id
}

/// Los hechos de Mando que ha oído el comandante: `mando_xp` (su XP, su total y los mercenarios que estuvieron) y `mando_nivel`.
fn hechos_de_xp(n: &Nucleo) -> Vec<EventoNucleo> {
    mc::hechos(n, "mercenarios.mando_xp")
}

fn mercenarios_del_hecho(h: &EventoNucleo) -> Vec<i64> {
    match h.valores.iter().find(|(k, _)| *k == "mercenarios") {
        Some((_, Dato::Lista(l))) => l.iter().map(|d| if let Dato::Numero(x) = d { *x } else { panic!("{d:?}") }).collect(),
        otro => panic!("el hecho nombra a los mercenarios: {otro:?}"),
    }
}

// ───────────────────────────── La XP de cada actividad ─────────────────────────────

#[test]
fn una_batalla_contra_otra_faccion_da_cien_y_cincuenta_mas_si_gana_y_la_derrota_conserva_la_base() {
    let m = con_mundo!();
    // El rival ataca la columna del comandante: si gana el atacante, el comandante pierde.
    for (ganador, esperada) in [(Lado::Defensor, BATALLA + VICTORIA_BATALLA), (Lado::Atacante, BATALLA)] {
        let mut e = E::nuevo(m, true);
        let (cmd, bot) = e.con_sequito("cmd");
        assert_eq!(e.xp(cmd), 0);
        batalla_de_campo(&mut e, m, "cmd", cmd, &[bot], ganador);
        assert_eq!(e.xp(cmd), esperada, "{ganador:?}");

        // Lo cuenta un hecho que oye solo el comandante, con los mercenarios que estuvieron.
        let h = hechos_de_xp(&e.n);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].dato("comandante"), h[0].dato("xp"), h[0].dato("total"), h[0].dato("nivel")), (Some(cmd as i64), Some(i64::from(esperada)), Some(i64::from(esperada)), Some(2)));
        assert_eq!((h[0].heroes.clone(), h[0].facciones.clone(), mercenarios_del_hecho(&h[0])), (vec![cmd], vec![], vec![bot as i64]));
        // Con 100 XP o más cruza el nivel 2, que no abre plaza todavía: lo dice otro hecho.
        let nivel = mc::hechos(&e.n, "mercenarios.mando_nivel");
        assert_eq!(nivel.len(), 1);
        assert_eq!((nivel[0].dato("nivel"), nivel[0].dato("plazas"), nivel[0].heroes.clone()), (Some(2), Some(1), vec![cmd]));
    }
}

// ───────────────────────────── Las condiciones ─────────────────────────────

#[test]
fn sin_un_mercenario_del_sequito_en_la_batalla_o_sin_el_comandante_no_hay_xp() {
    let m = con_mundo!();
    // Sin ningún mercenario en la batalla (va a guardar la plaza), y con el mercenario pero con el comandante herido, que no entra.
    for herido in [false, true] {
        let mut e = E::nuevo(m, true);
        let (cmd, bot) = e.con_sequito("cmd");
        let van = [bot];
        if !herido {
            // Sin ir con él: el mercenario guarda la plaza y no sale con la columna.
            let plaza = e.plaza;
            e.ordenar(cmd, bot, TipoOrden::Guardar, Objetivo::Plaza(plaza));
        }
        let id = abrir_campo(&mut e, m, "cmd", cmd, if herido { &van } else { &[] }, |n| {
            if herido {
                mc::ok(n, "admin", Comando::HerirHeroe { heroe: cmd });
            }
        });
        let combaten: Vec<u64> = e.n.batalla(id).unwrap().heroes_que_combaten().collect();
        assert_eq!((combaten.contains(&cmd), combaten.contains(&bot)), (!herido, herido), "herido {herido}: {combaten:?}");
        assert!(jugar(&mut e.n, id, Lado::Defensor).aceptada());
        assert_eq!(e.xp(cmd), 0, "herido {herido}");
        assert!(hechos_de_xp(&e.n).is_empty());
    }
}

#[test]
fn un_comandante_desconectado_no_gana_xp_y_conectado_si() {
    let m = con_mundo!();
    for desconectado in [false, true] {
        let mut e = E::nuevo(m, true);
        let (cmd, bot) = e.con_sequito("cmd");
        let id = abrir_campo(&mut e, m, "cmd", cmd, &[bot], |_| {});
        if desconectado {
            // La gracia de la caída (150 s) sigue corriendo cuando acaba la batalla: no está conectado.
            mc::ok(&mut e.n, "cmd", Comando::Desconectarse { heroe: cmd });
        }
        assert!(jugar(&mut e.n, id, Lado::Defensor).aceptada());
        assert_eq!(e.xp(cmd), if desconectado { 0 } else { BATALLA + VICTORIA_BATALLA }, "desconectado {desconectado}");
    }
}

#[test]
fn no_se_multiplica_por_los_mercenarios_y_cada_batalla_cuenta_una_sola_vez() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    // Con el Mando 10 caben dos mercenarios: los dos van en la columna y la XP es la de uno.
    let (cmd, _dir) = e.comandante_con_mando(m, "cmd", 1_620);
    let (uno, otro) = (e.bot("bot-uno"), e.bot("bot-otro"));
    assert!(e.contrata(cmd, uno).aceptada() && e.contrata(cmd, otro).aceptada());
    let id = abrir_campo(&mut e, m, "cmd", cmd, &[uno, otro], |_| {});
    let t = empezar(&mut e.n, id);
    assert!(cerrar(&mut e.n, id, t, Lado::Defensor).aceptada());
    assert_eq!(e.xp(cmd), 1_620 + BATALLA + VICTORIA_BATALLA, "una sola vez la de la batalla, no por mercenario");
    let h = hechos_de_xp(&e.n);
    assert_eq!((h.len(), mercenarios_del_hecho(&h[0])), (1, vec![uno as i64, otro as i64]), "el hecho nombra a los dos");

    // El mismo resultado otra vez no cuenta nada: ni cambia la XP ni da otro hecho.
    let _ = cerrar(&mut e.n, id, t, Lado::Defensor);
    assert_eq!((e.xp(cmd), hechos_de_xp(&e.n).len()), (1_620 + BATALLA + VICTORIA_BATALLA, 1));
}

// ───────────────────────────── Asedio y defensa ─────────────────────────────

/// Los soldados de una escuadra completa de esa tropa.
fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

#[test]
fn un_asedio_da_doscientos_y_cien_mas_si_se_gana_y_no_suma_la_batalla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd");
    let ajena = e.ajena;
    e.n.avanzar_hasta(e.n.protegida_hasta(ajena).expect("la fundación la protege"));
    // El comandante y su mercenario marchan juntos a la plaza de la Facción 2, sin defensores, y la toman al acabar la convocatoria del asedio.
    let columna = e.salen("cmd", cmd, &[bot]);
    let puerta = pisable(&m.0, e.n.estado().asentamientos[&ajena].posicion, 1_000, 0);
    mc::ok(&mut e.n, "cmd", Comando::MarcharA { ejercito: columna, destino: puerta });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    mc::ok(&mut e.n, "cmd", Comando::Atacar { heroe: cmd, objetivo: ObjetivoAtaque::Asentamiento(ajena), declara_guerra: false });
    let convocatoria = e.n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max().expect("un asedio convoca");
    assert_eq!(e.xp(cmd), 0, "mientras se asedia no ha ganado nada");
    e.n.avanzar_hasta(convocatoria);
    assert_eq!(e.n.estado().asentamientos[&ajena].faccion, 1, "la plaza cambió de dueño");
    assert_eq!(e.xp(cmd), ASEDIO + VICTORIA_ASEDIO);
    assert_eq!(hechos_de_xp(&e.n).len(), 1, "un solo hecho: asedio y batalla no se suman");
}

/// Un ejército de la Facción 2 con esas tropas asedia la plaza de la Facción 1 y el asedio se resuelve con números al acabar su convocatoria. La plaza ha de haber pasado su día de protección.
fn asediar_la_plaza(e: &mut E, tropas: &[Tropa]) {
    let pos = e.n.estado().asentamientos[&e.plaza].posicion;
    let atacante = e.n.crear_ejercito(e.n.ahora(), "otro", 2, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    for &tropa in tropas {
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: completa(tropa) });
    }
    let plaza = e.plaza;
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: false });
    let convocatoria = e.n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max().expect("un asedio convoca");
    e.n.avanzar_hasta(convocatoria);
}

/// `heroe` sale de su campamento con una escuadra de lanceros en su propia columna, va a la plaza de la Facción 1 y entra.
fn a_la_plaza(e: &mut E, heroe: u64, plaza: u64) {
    let cuenta = e.n.heroe(heroe).unwrap().cuenta.clone();
    if e.n.estado().ejercito_de_heroe(heroe).is_some() {
        mc::ok(&mut e.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe });
    }
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe, tropa: Tropa::MiliciaLanceros, cantidad: completa(Tropa::MiliciaLanceros) }).creadas[0];
    mc::ok(&mut e.n, &cuenta, Comando::SalirDelCampamento { campamento: 0, heroe, escuadras: vec![escuadra], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    let columna = e.n.estado().ejercito_de_heroe(heroe).expect("sale en su columna");
    let destino = e.n.estado().asentamientos[&plaza].posicion;
    mc::ok(&mut e.n, &cuenta, Comando::MarcharA { ejercito: columna, destino });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada + 1_000);
    if e.n.ejercito(columna).unwrap().columna.participantes.len() > 1 {
        mc::ok(&mut e.n, &cuenta, Comando::Guarnecer { asentamiento: plaza, heroe });
    } else {
        mc::ok(&mut e.n, &cuenta, Comando::EntrarEnAsentamiento { asentamiento: plaza, heroe });
    }
}

#[test]
fn defender_la_plaza_con_guardar_suma_la_defensa_al_asedio_y_sin_guardar_o_sin_ganar_no() {
    let m = con_mundo!();
    let fuertes = [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto, Tropa::MiliciaLanceros, Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto];
    // (tropas que asedian, ¿el mercenario guarda la plaza?, lo que cobra el comandante): las dos lanceros del comandante y el mercenario resisten a una escuadra y caen ante cinco.
    let casos = [
        (&[Tropa::MiliciaLanceros][..], true, ASEDIO + VICTORIA_ASEDIO + DEFENSA),
        (&[Tropa::MiliciaLanceros][..], false, ASEDIO + VICTORIA_ASEDIO),
        (&fuertes[..], true, ASEDIO),
    ];
    for (ataque, guarda, esperada) in casos {
        let mut e = E::nuevo(m, false);
        let (cmd, bot) = e.con_sequito("cmd");
        let plaza = e.plaza;
        e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 500_000 });
        // Cada uno sale con una escuadra de lanceros, va a la plaza y entra: defienden como visitantes de la Facción.
        // El mercenario sale con su escuadra y el motor lo lleva con su comandante: entran juntos.
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: completa(Tropa::MiliciaLanceros) });
        a_la_plaza(&mut e, cmd, plaza);
        let dentro = |e: &E, h: u64| e.n.heroe(h).unwrap().heroe.presencia.ubicacion == Ubicacion::Asentamiento(plaza as u32);
        assert!(dentro(&e, cmd) && dentro(&e, bot), "los dos están dentro");
        if guarda {
            e.ordenar(cmd, bot, TipoOrden::Guardar, Objetivo::Plaza(plaza));
        }

        asediar_la_plaza(&mut e, ataque);
        let resiste = e.n.estado().asentamientos[&plaza].faccion == 1;
        assert_eq!(resiste, esperada > ASEDIO, "asedian {} escuadras", ataque.len());
        assert_eq!(e.xp(cmd), esperada, "guarda {guarda}, resiste {resiste}");
    }
}

// ───────────────────────────── Bandidos ─────────────────────────────

fn claro(e: &E, m: &M) -> Punto {
    pisable(&m.0, campamento(&m.0, 0), e.n.estado().reglas.economia.militar.mercenarios.radio_proteccion + 8_000, 0)
}

/// Un campamento de bandidos de ese nivel lo más cerca que se pueda de `centro` sin caer en una zona de influencia ni junto a un campamento de mercenarios.
fn bandidos(e: &mut E, m: &M, centro: Punto, nivel: u8) -> u64 {
    for radio in (0..40).map(|k| 4_000 + 2_000 * k) {
        for grado in (0..360).step_by(45) {
            let p = pisable(&m.0, comun::real::hacia(centro, radio as i64, grado), 0, 0);
            let r = mc::dar(&mut e.n, "admin", Comando::ColocarBandidos { posicion: p, nivel });
            if r.aceptada() {
                return r.creadas[0];
            }
        }
    }
    panic!("sin sitio para unos bandidos cerca de {centro:?}");
}

#[test]
fn una_batalla_contra_bandidos_da_veinticinco_y_diez_mas_si_los_destruyen() {
    let m = con_mundo!();
    // Una escuadra de lanceros del comandante destruye un campamento de nivel 1 y no puede con el de nivel 3.
    for (nivel, destruye) in [(1, true), (3, false)] {
        let mut e = E::nuevo(m, false);
        let (cmd, bot) = e.con_sequito("cmd");
        let donde = claro(&e, m);
        let campamento = bandidos(&mut e, m, donde, nivel);
        let sitio = e.n.campamento_de_bandidos(campamento).unwrap().posicion;
        let columna = e.salen("cmd", cmd, &[bot]);
        mc::ok(&mut e.n, "cmd", Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, sitio, 1_000, 0) });
        let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        e.n.avanzar_hasta(llegada);

        mc::ok(&mut e.n, "cmd", Comando::Atacar { heroe: cmd, objetivo: ObjetivoAtaque::Campamento(campamento), declara_guerra: false });
        assert_eq!(e.n.campamento_de_bandidos(campamento).is_none(), destruye, "nivel {nivel}");
        assert_eq!(e.xp(cmd), BANDIDOS + if destruye { VICTORIA_BANDIDOS } else { 0 }, "nivel {nivel}");
    }
}

// ───────────────────────────── Escolta ─────────────────────────────

/// Una segunda plaza de la Facción 1, donde puede llegar una caravana sin encargo (solo va a plazas de su Facción).
fn hermana(e: &mut E, m: &M) -> u64 {
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    let sitio = sitio_rico(&e.n, &m.0, 0, 1);
    fundar(&mut e.n, "fundador-2", 1, sitio)
}

/// Los Mercados de las dos plazas en pie y una caravana de la Facción 1 con un buey, fuera del reparto automático.
fn caravana_para_comerciar(e: &mut E) -> u64 {
    let (plaza, ajena) = (e.plaza, e.ajena);
    for p in [plaza, ajena] {
        mc::ok(&mut e.n, "admin", Comando::DarRecursos { asentamiento: p, recurso: Recurso::Madera, cantidad: 350_000 });
        mc::ok(&mut e.n, "admin", Comando::AnadirEdificio { asentamiento: p, tipo: Tipo::Mercado });
    }
    e.n.avanzar_hasta(e.n.ahora() + 9 * HORA);
    for recurso in [Recurso::Cobre, Recurso::Madera] {
        // Sin exigir que entre: tras 9 horas la madera puede estar ya en su tope.
        let _ = mc::dar(&mut e.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad: 100_000 });
    }
    let k = mc::ok(&mut e.n, "admin", Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::ReservarCaravana { caravana: k, reservada: true });
    mc::ok(&mut e.n, "admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
    mc::ok(&mut e.n, "admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
    mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
    k
}

#[test]
fn una_caravana_que_llega_da_setenta_y_cinco_al_comandante_de_quien_la_guarda_con_su_orden_este_o_no_con_ella() {
    let m = con_mundo!();
    // El comandante manda al mercenario guardar la caravana, o no; en cada caso el mercenario le cede una milicia de escolta y la caravana llega a otra plaza de la Facción 1.
    for (guarda, esperada) in [(true, ESCOLTA), (false, 0)] {
        let mut e = E::nuevo(m, false);
        let (cmd, bot) = e.con_sequito("cmd");
        let plaza = e.plaza;
        let hermana = hermana(&mut e, m);
        let k = caravana_para_comerciar(&mut e);
        // Con orden de guardar la caravana, o de guardar la plaza (que no es escoltar).
        if guarda {
            e.ordenar(cmd, bot, TipoOrden::Guardar, Objetivo::Caravana(k));
        } else {
            e.ordenar(cmd, bot, TipoOrden::Guardar, Objetivo::Plaza(plaza));
        }
        mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: bot, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        // Lo que el motor lo hubiera sacado a hacer, vuelve a la puerta para colocarlo en la plaza.
        if let Some(columna) = e.n.estado().ejercito_de_heroe(bot) {
            if e.n.ejercito(columna).unwrap().columna.participantes.len() > 1 {
                mc::ok(&mut e.n, "admin", Comando::SepararseDelEjercito { heroe: bot });
            }
            mc::ok(&mut e.n, "admin", Comando::EntrarEnCampamento { campamento: 0, heroe: bot });
        }
        mc::ok(&mut e.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        let milicia = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 20 }).creadas[0];
        // La guarda mira la orden antes que la autorización (la administración no la pasa): sin orden de guardar la caravana lo dice, y con ella solo falta ser quien manda.
        let codigo = mc::rechazo(&mut e.n, "cmd", Comando::AsignarEscolta { caravana: k, heroe: bot, escuadras: vec![milicia] });
        assert_eq!(codigo, if guarda { "no_autorizado" } else { rechazos::MERCENARIO_SIN_ORDEN });
        if guarda {
            mc::ok(&mut e.n, "admin", Comando::LlevarCaravanaAlTaller { caravana: k });
            mc::ok(&mut e.n, "admin", Comando::AsignarEscolta { caravana: k, heroe: bot, escuadras: vec![milicia] });
            mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
        }
        mc::ok(&mut e.n, "admin", Comando::PrepararCaravana { caravana: k, destino: hermana, carga: vec![(Recurso::Cobre, 10_000)], salir_en: None, escolta: None });
        let sale = e.n.ahora() + 2 * MIN;
        e.n.avanzar_hasta(sale);
        let llegada = e.n.caravana(k).and_then(|c| c.plan.as_ref()?.fin()).expect("sale y viaja");
        e.n.avanzar_hasta(llegada - 1);
        assert_eq!(e.xp(cmd), 0, "mientras viaja no ha ganado nada");
        e.n.avanzar_hasta(llegada);
        assert_eq!(e.xp(cmd), esperada, "guarda {guarda}");
        if guarda {
            let h = hechos_de_xp(&e.n);
            assert_eq!((h.len(), h[0].dato("xp"), mercenarios_del_hecho(&h[0])), (1, Some(i64::from(ESCOLTA)), vec![bot as i64]));
        }
    }
}

// ───────────────────────────── Las plazas del Séquito ─────────────────────────────

#[test]
fn el_sequito_admite_el_segundo_mercenario_al_llegar_a_mando_diez_y_lo_rechaza_antes() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    // A 150 XP de abrir la segunda plaza: el nivel 9, con una sola.
    let (cmd, _dir) = e.comandante_con_mando(m, "cmd", 1_500);
    let (uno, otro, tercero) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    assert_eq!(e.n.plazas_de_sequito(cmd), 1);
    assert!(e.contrata(cmd, uno).aceptada());
    let rechazo = |e: &mut E, bot: u64| mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::ServicioPersonal, Some(7), None);
    assert_eq!(rechazo(&mut e, otro), rechazos::MERCENARIO_SEQUITO_LLENO);

    // Gana una batalla con su mercenario: 150 XP llevan su Mando al 10 y se abre la segunda plaza, que se oye.
    batalla_de_campo(&mut e, m, "cmd", cmd, &[uno], Lado::Defensor);
    assert_eq!((e.xp(cmd), e.n.plazas_de_sequito(cmd)), (1_650, 2));
    let nivel = mc::hechos(&e.n, "mercenarios.mando_nivel");
    assert_eq!(nivel.len(), 1);
    assert_eq!((nivel[0].dato("nivel"), nivel[0].dato("plazas"), nivel[0].heroes.clone()), (Some(10), Some(2), vec![cmd]));

    // De vuelta en el campamento, contrata al segundo; el tercero no cabe hasta el Mando 25.
    let columna = e.n.heroe(cmd).unwrap().columna.unwrap();
    mc::ok(&mut e.n, "cmd", Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, campamento(&m.0, 0), 500, 0) });
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada + 1_000);
    let r = e.contrata(cmd, otro);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.sequito_de(cmd), vec![uno, otro]);
    assert_eq!(rechazo(&mut e, tercero), rechazos::MERCENARIO_SEQUITO_LLENO);
}

#[test]
fn las_plazas_siguen_al_mando_y_el_mando_nunca_baja() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (cmd, _dir) = e.comandante_con_mando(m, "cmd", 7_920);
    assert_eq!(e.n.plazas_de_sequito(cmd), 3, "el Mando 25 abre la tercera");
    let bot = e.bot("bot-1");
    assert!(e.contrata(cmd, bot).aceptada());

    // Despedir al mercenario, quedarse sin Séquito, cambiar de Facción o salir de ella no tocan el Mando ni sus plazas.
    let r = mc::dar(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
    assert!(r.aceptada(), "{r:?}");
    assert!(e.n.sequito_de(cmd).is_empty());
    for faccion in [Some(2), None] {
        mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: cmd, faccion });
        assert_eq!((e.xp(cmd), e.n.plazas_de_sequito(cmd)), (7_920, 3), "facción {faccion:?}");
    }
}

// ───────────────────────────── Lo que se ve y la foto ─────────────────────────────

fn heroe_de(n: &Nucleo, espectador: Espectador, id: u64) -> pb::Heroe {
    match propios::proyectar(n, espectador, Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn el_jugador_ve_su_mando_en_su_heroe_y_en_admin_y_nadie_mas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (cmd, _dir) = e.comandante_con_mando(m, "cmd", 1_650);
    let bot = e.bot("bot-1");
    assert!(e.contrata(cmd, bot).aceptada());
    let esperado = Some(pb::Mando { xp: 1_650, nivel: 10, plazas: 2 });
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).mando, esperado);
    assert_eq!(heroe_de(&e.n, Espectador::Admin, cmd).mando, esperado);
    // El público no lo ve (el héroe de otro solo llega por la `VISTA`); un jugador sin XP lo ve en su carrera de partida; un bot, nunca.
    let otro = mc::firmante(&mut e.n, "otro-cmd", 1, 0, mc::ORO, Controlador::Humano);
    assert_eq!(vista::heroe_publico(&e.n, cmd, true).mando, None);
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(otro)), otro).mando, Some(pb::Mando { xp: 0, nivel: 1, plazas: 1 }));
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(bot)), bot).mando, None);

    // Al ganar XP el héroe cambia: el comandante lo ve al momento.
    let antes = e.xp(cmd);
    batalla_de_campo(&mut e, m, "cmd", cmd, &[bot], Lado::Defensor);
    let ahora = antes + BATALLA + VICTORIA_BATALLA;
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).mando, Some(pb::Mando { xp: ahora, nivel: 10, plazas: 2 }));
}

#[test]
fn el_mando_da_la_vuelta_por_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (cmd, _dir) = e.comandante_con_mando(m, "cmd", 7_920);
    let (otro, bot) = e.con_sequito("otro");
    batalla_de_campo(&mut e, m, "otro", otro, &[bot], Lado::Defensor);

    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let reglas = e.n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&bytes, &reglas, e.n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.contratos.mando, e.n.estado().contratos.mando);
    assert_eq!((vuelta.contratos.mando[&cmd], vuelta.contratos.mando[&otro]), (7_920, BATALLA + VICTORIA_BATALLA));
    assert_eq!(vuelta.serializar(), bytes);
}

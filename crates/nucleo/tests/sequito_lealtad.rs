//! Renovación a distancia y automática, avisos y lealtad con sus descuentos (entrada 82; Mercenarios_Por_Contrato §3.5 y §8.5): el comandante renueva su contrato
//! personal en persona o a distancia, lo deja renovarse solo, se le avisa antes del vencimiento, y cada pareja de comandante y mercenario gana lealtad, que se conserva y rebaja el contrato
//! personal. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO, UNIDAD};
use combate::ciclo::{Asignacion, Instancia};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::contrato::duracion;
use mercenarios::lealtad::{con_descuento, Lealtad};
use mercenarios::{Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::Controlador;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::vista;
use nucleo::{rechazos, Clase, Comando, Estado, Nucleo, ObjetivoAtaque, PagarCon, Peticion, Relacion, Respuesta};

const MIN: Instante = MS_POR_MINUTO;
const HORA: Instante = 60 * MIN;
const DIA: Instante = 24 * HORA;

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

/// La Facción 1 (humana) con su Rey «rey», que espera con oro a la puerta del campamento 0, su plaza junto al campamento 3 y la plaza de la Facción 2 (de «gus»), con la guerra entre las dos.
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    /// Los directorios de las fotos de [`E::retocar`], que han de vivir lo que viva la prueba.
    _dirs: Vec<tempfile::TempDir>,
}

impl E {
    /// Con las batallas en servidores (Unity) o con números.
    fn nuevo(m: &M, unity: bool) -> Self {
        let mut n = mc::nucleo_con(m, |r| r.batallas_en_unity = unity);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        mc::residir_en(&mut n, rey, plaza);
        fundar(&mut n, "gus", 2, sb);
        mc::ok(&mut n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
        E { n, rey, plaza, _dirs: vec![] }
    }

    /// Un ciudadano de la Facción 1 con 500 de oro en el carro a la puerta del campamento 0: un comandante.
    fn comandante(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un bot en el tablón del campamento 0.
    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// La cuenta de `h`; un mercenario no la tiene y quien lo mueve es la administración.
    fn cuenta(&self, h: u64) -> String {
        let cuenta = self.n.heroe(h).expect("existe").cuenta.clone();
        if cuenta.is_empty() { "admin".to_owned() } else { cuenta }
    }

    /// `cmd` contrata, con su cuenta, el servicio personal de `bot` a `plazo` días.
    fn personal(&mut self, cmd: u64, bot: u64, plazo: u8) -> Respuesta {
        mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(plazo), None)
    }

    /// Un comandante con un mercenario de Séquito a `plazo` días: (comandante, mercenario). Sus cuentas son `cuenta` y `bot-<cuenta>`.
    fn con_sequito(&mut self, cuenta: &str, plazo: u8) -> (u64, u64) {
        let (cmd, bot) = (self.comandante(cuenta), self.bot(&format!("bot-{cuenta}")));
        let r = self.personal(cmd, bot, plazo);
        assert!(r.aceptada(), "{r:?}");
        (cmd, bot)
    }

    fn prorrogar(&mut self, cmd: u64, bot: u64, plazo: u8, pagar_con: Option<PagarCon>) -> Respuesta {
        let cuenta = self.cuenta(cmd);
        mc::dar(&mut self.n, &cuenta, Comando::ProrrogarContrato { heroe: cmd, mercenario: bot, plazo, pagar_con })
    }

    fn prorrogar_rechazado(&mut self, cmd: u64, bot: u64, plazo: u8, pagar_con: Option<PagarCon>) -> &'static str {
        let cuenta = self.cuenta(cmd);
        mc::rechazo(&mut self.n, &cuenta, Comando::ProrrogarContrato { heroe: cmd, mercenario: bot, plazo, pagar_con })
    }

    fn renovacion(&mut self, cmd: u64, bot: u64, plazo: Option<u8>) -> Respuesta {
        let cuenta = self.cuenta(cmd);
        mc::dar(&mut self.n, &cuenta, Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo })
    }

    /// Cambia el estado de lo que ningún comando da todavía (una lealtad, las monedas exactas de un héroe): pasa por la foto, como un reinicio del servidor.
    fn retocar(&mut self, m: &M, retocar: impl FnOnce(&mut Estado)) {
        let (n, dir) = mc::retocado(m, &self.n, retocar);
        self.n = n;
        self._dirs.push(dir);
    }

    /// Deja a cada héroe con exactamente esas monedas.
    fn fijar_monedas(&mut self, m: &M, monedas: &[(u64, i64)]) {
        self.retocar(m, |s| monedas.iter().for_each(|&(h, x)| s.militar.heroes.get_mut(&h).expect("existe").heroe.monedas = x));
    }

    fn lealtad_de(&mut self, m: &M, parejas: &[(u64, u64, u8)]) {
        self.retocar(m, |s| {
            for &(c, b, valor) in parejas {
                s.contratos.lealtad.insert((c, b), Lealtad { valor, ..Lealtad::default() });
            }
        });
    }

    fn monedas(&self, h: u64) -> i64 {
        self.n.heroe(h).unwrap().heroe.monedas
    }

    fn vence(&self, bot: u64) -> Instante {
        mc::contrato(&self.n, bot).and_then(|c| c.vence).expect("un contrato temporal vigente")
    }

    /// La lealtad de la pareja.
    fn lealtad(&self, cmd: u64, bot: u64) -> u8 {
        self.n.estado().contratos.lealtad.get(&(cmd, bot)).map_or(0, |l| l.valor)
    }

    /// La columna de `cmd` marcha lejos del campamento 0, a más de la puerta de cualquier campamento.
    fn lejos(&mut self, m: &M, cmd: u64) {
        let cuenta = self.cuenta(cmd);
        let columna = self.n.heroe(cmd).unwrap().columna.expect("sale con su columna");
        mc::ok(&mut self.n, &cuenta, Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, campamento(&m.0, 0), 20_000, 0) });
        let llegada = self.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        self.n.avanzar_hasta(llegada);
    }

    /// Da a `bot` una escuadra completa de lanceros: su valor, y con él su tarifa, deja de ser el de un héroe sin tropa.
    fn con_tropa(&mut self, bot: u64) {
        let cantidad = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad });
    }

    /// El comandante sale de su campamento al mando de una columna con una escuadra de lanceros y los mercenarios «Contigo» se unen a ella solos. Devuelve la columna.
    fn salen(&mut self, m: &M, cmd: u64, bots: &[u64]) -> u64 {
        let cuenta = self.cuenta(cmd);
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut self.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
        let de_cmd = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
        for &bot in bots {
            mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
        }
        mc::ok(&mut self.n, &cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![de_cmd], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
        let columna = self.n.heroe(cmd).unwrap().columna.unwrap();
        self.n.avanzar_hasta(self.n.ahora());
        for &bot in bots {
            assert_eq!(self.n.heroe(bot).unwrap().columna, Some(columna), "el motor lleva al mercenario con su comandante");
        }
        // Junto a un campamento de mercenarios nadie inicia un combate: la columna se aleja.
        self.lejos(m, cmd);
        columna
    }

    /// Un ejército de la Facción 2 de la cuenta `cuenta`, con un humano al mando y una escuadra de espadachines, junto a `donde`: ataca la columna `objetivo` y devuelve la batalla que abre.
    fn ataca(&mut self, cuenta: &str, objetivo: u64) -> u64 {
        let donde = self.n.ejercito(objetivo).unwrap().posicion_en(self.n.ahora());
        let ejercito = self.n.crear_ejercito(self.n.ahora(), cuenta, 2, base::Punto::new(donde.x + 1_000, donde.y), 500, 350_000).unwrap();
        let lider = self.n.ejercito(ejercito).unwrap().columna.lider;
        mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades });
        mc::ok(&mut self.n, "admin", Comando::FijarControlador { heroe: lider, controlador: Controlador::Humano });
        mc::ok(&mut self.n, cuenta, Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(objetivo), declara_guerra: false });
        self.n.batallas().map(|b| b.id).max().expect("se abrió una batalla")
    }
}

/// Un mensaje del servidor de batalla: se acepta.
fn del_servidor(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) {
    let r = n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando));
    assert!(r.aceptada(), "{r:?}");
}

/// Juega la batalla `id` (sin humanos, un minuto después) y la cierra otro minuto después con la victoria de `ganador` y todos los héroes participando.
fn jugar(n: &mut Nucleo, id: u64, ganador: Lado) {
    let t = n.ahora() + MIN;
    let b = n.batalla(id).unwrap();
    let revision = b.ticket.revision;
    let instancia = Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() };
    let asignacion = Asignacion { intento: "a1".into(), servidor: "ignorado: lo pone el actor".into(), revision, instancia, tokens: vec![] };
    del_servidor(n, t, &format!("asignacion-{id}"), Comando::RegistrarAsignacion { batalla: id, asignacion });
    del_servidor(n, t, &format!("inicio-{id}"), Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision });
    let b = n.batalla(id).unwrap();
    let resultado = ResultadoDeBatalla {
        resultado_id: format!("res-{id}"),
        revision,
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
    };
    del_servidor(n, t + MIN, &format!("resultado-{id}"), Comando::AplicarResultado { batalla: id, resultado });
}

/// El comandante y sus mercenarios, ya en una columna, son atacados por un ejército de la Facción 2 (de la cuenta `rival`) y la batalla acaba con la victoria de `ganador`.
fn batalla(e: &mut E, rival: &str, cmd: u64, ganador: Lado) {
    let columna = e.n.heroe(cmd).unwrap().columna.expect("el comandante va en una columna");
    let id = e.ataca(rival, columna);
    jugar(&mut e.n, id, ganador);
}

/// Un pago en oro de la tarifa de `bot` por siete días con las monedas del comandante: las que salen de él.
fn gasto_de_contratar(e: &mut E, cmd: u64, bot: u64, plazo: u8) -> i64 {
    let antes = e.monedas(cmd);
    let cuenta = e.cuenta(cmd);
    mc::ok(&mut e.n, &cuenta, Comando::ContratarMercenario { heroe: cmd, mercenario: bot, trabajo: Trabajo::ServicioPersonal, objetivo: Objetivo::Heroe(cmd), plazo: Some(plazo), residencia: None, pagar_con: Some(PagarCon::Monedas) });
    antes - e.monedas(cmd)
}

fn monedas_por_oro(n: &Nucleo) -> i64 {
    i64::from(n.estado().reglas.economia.contratos.monedas_por_oro)
}

// ───────────────────────────── Renovar ─────────────────────────────

#[test]
fn renovar_antes_de_tiempo_suma_el_plazo_al_vencimiento_que_ya_habia() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let vence = e.vence(bot);
    e.n.avanzar_hasta(e.n.ahora() + DIA);
    let r = e.prorrogar(cmd, bot, 3, None);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.vence(bot), vence + duracion(3), "el plazo se añade al vencimiento de antes, no a hoy");
}

#[test]
fn a_distancia_el_contrato_personal_se_renueva_con_monedas_y_nunca_con_el_carro_ni_el_contrato_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    // El Rey contrata para la Facción a otro bot, con su cargo y en persona, y los dos se marchan lejos.
    let (rey, plaza, otro) = (e.rey, e.plaza, e.bot("bot-rey"));
    let r = mc::contratar(&mut e.n, rey, otro, Trabajo::Defender, Objetivo::Plaza(plaza), Some(3), None);
    assert!(r.aceptada(), "{r:?}");
    // El del Séquito espera en la puerta del campamento (con «Contigo» iría con su comandante).
    mc::ok(&mut e.n, "cmd", Comando::OrdenarMercenario { heroe: cmd, mercenarios: vec![bot], tipo: TipoOrden::IrA, objetivo: Objetivo::Punto(campamento(&m.0, 0)) });
    mc::recoger(&mut e.n, bot);
    e.lejos(m, cmd);
    e.lejos(m, rey);
    e.fijar_monedas(m, &[(rey, 1_000), (cmd, 0)]);
    let del_rey = mc::contrato(&e.n, otro).unwrap().vence;

    // La Facción se prorroga solo en persona, también con monedas.
    assert_eq!(e.prorrogar_rechazado(rey, otro, 3, Some(PagarCon::Monedas)), rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA);
    assert_eq!(mc::contrato(&e.n, otro).unwrap().vence, del_rey);

    // El personal, a distancia, solo con monedas: sin ellas, no hay renovación; el carro y el almacén personal no llegan hasta allí.
    let vence = e.vence(bot);
    assert_eq!(e.prorrogar_rechazado(cmd, bot, 3, None), rechazos::HEROE_SIN_MONEDAS);
    e.fijar_monedas(m, &[(cmd, 1_000)]);
    for forma in [PagarCon::Carro, PagarCon::AlmacenPersonal, PagarCon::AlmacenPlaza, PagarCon::FondoPlaza] {
        assert_eq!(e.prorrogar_rechazado(cmd, bot, 3, Some(forma)), rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA, "{forma:?}");
    }
    let (antes, carro) = (e.monedas(cmd), mc::oro_del_carro(&e.n, cmd));
    for forma in [None, Some(PagarCon::Monedas)] {
        let r = e.prorrogar(cmd, bot, 1, forma);
        assert!(r.aceptada(), "{forma:?}: {r:?}");
    }
    assert_eq!(e.vence(bot), vence + 2 * duracion(1));
    assert_eq!(antes - e.monedas(cmd), 2 * (2_000 / UNIDAD) * monedas_por_oro(&e.n), "dos días a dos de oro cada uno, en monedas");
    assert_eq!(mc::oro_del_carro(&e.n, cmd), carro, "el carro no se toca");
    assert_eq!(mc::hechos(&e.n, "mercenarios.prorrogado").len(), 2);
}

// ───────────────────────────── Renovación automática ─────────────────────────────

#[test]
fn la_renovacion_automatica_viene_apagada_y_la_enciende_el_comandante_por_mercenario_con_un_plazo_de_la_tabla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    assert!(e.n.estado().contratos.renovacion_auto.is_empty(), "apagada de serie");
    let r = e.renovacion(cmd, bot, Some(7));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.estado().contratos.renovacion_auto.get(&bot), Some(&7));
    // Repetirla no cambia nada, y un plazo que no es de la tabla se rechaza.
    let cuenta = e.cuenta(cmd);
    mc::sin_cambios(&mut e.n, &cuenta, Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo: Some(7) });
    assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo: Some(2) }), rechazos::MERCENARIO_PLAZO_INVALIDO);
    // Cambiar de plazo y apagarla.
    assert!(e.renovacion(cmd, bot, Some(1)).aceptada());
    assert_eq!(e.n.estado().contratos.renovacion_auto.get(&bot), Some(&1));
    assert!(e.renovacion(cmd, bot, None).aceptada());
    assert!(e.n.estado().contratos.renovacion_auto.is_empty());
    mc::sin_cambios(&mut e.n, &cuenta, Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo: None });
}

#[test]
fn solo_el_comandante_y_solo_sobre_su_contrato_personal_configura_la_renovacion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let otro = e.comandante("otro");
    let (rey, plaza, de_la_faccion) = (e.rey, e.plaza, e.bot("bot-rey"));
    assert!(mc::contratar(&mut e.n, rey, de_la_faccion, Trabajo::Defender, Objetivo::Plaza(plaza), Some(3), None).aceptada());
    // Otro comandante, un mercenario de la Facción (ni el Rey que lo firmó) y uno sin contrato no son de su cuenta.
    for (quien, mercenario) in [(otro, bot), (rey, de_la_faccion), (cmd, otro)] {
        let cuenta = e.cuenta(quien);
        assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ConfigurarRenovacion { heroe: quien, mercenario, plazo: Some(1) }), rechazos::MERCENARIO_SIN_CONTRATO, "{quien} sobre {mercenario}");
    }
    // Ni con la cuenta de otro.
    assert_eq!(mc::rechazo(&mut e.n, "otro", Comando::ConfigurarRenovacion { heroe: cmd, mercenario: bot, plazo: Some(1) }), rechazos::NO_AUTORIZADO);
    assert!(e.n.estado().contratos.renovacion_auto.is_empty());
}

#[test]
fn al_vencer_se_renueva_sola_si_hay_monedas_y_si_no_el_contrato_vence_sin_mas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let por_dia = (2_000 / UNIDAD) * monedas_por_oro(&e.n);
    // Con monedas para una sola renovación, sin ninguna, y con monedas pero con la renovación apagada.
    let ((a, bot_a), (b, bot_b), (c, bot_c)) = (e.con_sequito("a", 1), e.con_sequito("b", 1), e.con_sequito("c", 1));
    e.fijar_monedas(m, &[(a, por_dia + por_dia / 2), (b, 0), (c, 10 * por_dia)]);
    for (cmd, bot) in [(a, bot_a), (b, bot_b), (c, bot_c)] {
        assert!(e.renovacion(cmd, bot, Some(1)).aceptada());
    }
    assert!(e.renovacion(c, bot_c, None).aceptada());
    let vence = [bot_a, bot_b, bot_c].map(|b| e.vence(b));

    // Al vencer el primer día: a se renueva sola y paga; b no tiene con qué y c la apagó.
    let primero = *vence.iter().max().unwrap();
    e.n.avanzar_hasta(primero);
    assert_eq!(e.vence(bot_a), vence[0] + duracion(1), "se renueva sola un día más");
    assert_eq!(e.monedas(a), por_dia / 2, "paga la tarifa del plazo con sus monedas");
    let retenido = |b: u64| mc::contrato(&e.n, b).is_some_and(|c| c.retenido_hasta.is_some());
    assert!(retenido(bot_b) && retenido(bot_c), "sin fondos o sin la renovación encendida no se renueva: queda retenido (§3.5)");
    assert_eq!(e.monedas(c), 10 * por_dia, "la apagada no cobra");
    let h = &mc::hechos(&e.n, "mercenarios.prorrogado")[0];
    assert_eq!((h.dato("comandante"), h.dato("mercenario"), h.dato("firmante"), h.dato("plazo")), (Some(a as i64), Some(bot_a as i64), Some(a as i64), Some(1)));
    // Con poca lealtad la retención dura poco más de 6 h: medio día después b y c ya han acabado.
    e.n.avanzar_hasta(primero + 12 * HORA);
    let terminados = mc::hechos(&e.n, "mercenarios.terminado");
    assert_eq!(terminados.len(), 2, "b y c");
    assert!(terminados.iter().all(|t| t.valores.iter().any(|(k, v)| *k == "motivo" && matches!(v, nucleo::Dato::Texto(s) if s == "plazo"))));
    assert!(e.n.estado().contratos.renovacion_auto.contains_key(&bot_a) && !e.n.estado().contratos.renovacion_auto.contains_key(&bot_b), "la renovación acaba con el contrato");

    // Al día siguiente a ya no tiene monedas para otra: vence y, pasada la retención, acaba.
    e.n.avanzar_hasta(vence[0] + duracion(1) + 48 * HORA);
    assert!(mc::contrato(&e.n, bot_a).is_none());
    assert!(e.n.estado().contratos.renovacion_auto.is_empty());
}

// ───────────────────────────── Avisos ─────────────────────────────

#[test]
fn se_avisa_al_comandante_24_horas_y_1_hora_antes_del_vencimiento_y_nadie_mas_se_entera() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let vence = e.vence(bot);
    let avisos = |e: &E| mc::hechos(&e.n, "mercenarios.aviso_vencimiento");
    e.n.avanzar_hasta(vence - 24 * HORA - 1);
    assert!(avisos(&e).is_empty());
    e.n.avanzar_hasta(vence - 24 * HORA);
    e.n.avanzar_hasta(vence - HORA - 1);
    let h = avisos(&e);
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].dato("horas"), h[0].dato("comandante"), h[0].dato("mercenario")), (Some(24), Some(cmd as i64), Some(bot as i64)));
    assert_eq!((h[0].heroes.clone(), h[0].facciones.clone()), (vec![cmd], vec![]), "solo el comandante");
    e.n.avanzar_hasta(vence - HORA);
    assert_eq!(avisos(&e).iter().map(|h| h.dato("horas")).collect::<Vec<_>>(), [Some(24), Some(1)]);
    // Vencido, queda retenido como mucho 48 h y después acaba.
    e.n.avanzar_hasta(vence + 48 * HORA);
    assert!(mc::contrato(&e.n, bot).is_none());
    assert_eq!(avisos(&e).len(), 2, "tras el vencimiento no hay más");
}

#[test]
fn renovar_mueve_los_avisos_con_el_vencimiento_y_no_los_duplica_y_un_contrato_de_un_dia_solo_avisa_a_la_hora() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let viejo = e.vence(bot);
    e.n.avanzar_hasta(e.n.ahora() + DIA / 2);
    assert!(e.prorrogar(cmd, bot, 3, None).aceptada());
    let nuevo = e.vence(bot);
    assert_eq!(nuevo, viejo + duracion(3));
    // Pasan los avisos del vencimiento de antes: ninguno, porque ya no faltan 24 h ni 1 h para el de ahora.
    e.n.avanzar_hasta(viejo + 1);
    assert!(mc::hechos(&e.n, "mercenarios.aviso_vencimiento").is_empty());
    // Y los del nuevo, una vez cada uno.
    e.n.avanzar_hasta(nuevo - HORA);
    assert_eq!(mc::hechos(&e.n, "mercenarios.aviso_vencimiento").iter().map(|h| h.dato("horas")).collect::<Vec<_>>(), [Some(24), Some(1)]);
    e.n.avanzar_hasta(nuevo - 1);
    assert_eq!(mc::hechos(&e.n, "mercenarios.aviso_vencimiento").len(), 2);

    // Un contrato de un día ya está a 24 h al firmarlo: solo queda el aviso de la hora.
    let (_, un_dia) = e.con_sequito("otro", 1);
    let vence = e.vence(un_dia);
    e.n.avanzar_hasta(vence);
    let h = mc::hechos(&e.n, "mercenarios.aviso_vencimiento");
    assert_eq!((h.len(), h[2].dato("horas"), h[2].dato("mercenario")), (3, Some(1), Some(un_dia as i64)));
}

#[test]
fn un_contrato_de_la_faccion_no_avisa() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (rey, plaza, bot) = (e.rey, e.plaza, e.bot("bot-rey"));
    assert!(mc::contratar(&mut e.n, rey, bot, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    let vence = e.vence(bot);
    e.n.avanzar_hasta(vence);
    assert!(mc::contrato(&e.n, bot).is_none());
    assert!(mc::hechos(&e.n, "mercenarios.aviso_vencimiento").is_empty());
}

// ───────────────────────────── Ganar lealtad ─────────────────────────────

#[test]
fn una_victoria_conjunta_suma_tres_el_primer_dia_y_una_derrota_solo_el_dia_de_servicio() {
    let m = con_mundo!();
    // Sin servicio activo no hay lealtad, y empieza en 0.
    for (ganador, esperada) in [(Lado::Defensor, 3), (Lado::Atacante, 1)] {
        let mut e = E::nuevo(m, true);
        let (cmd, bot) = e.con_sequito("cmd", 7);
        assert_eq!(e.lealtad(cmd, bot), 0);
        e.salen(m, cmd, &[bot]);
        batalla(&mut e, "otro", cmd, ganador);
        assert_eq!(e.lealtad(cmd, bot), esperada, "{ganador:?}: +1 el día de servicio y +2 la victoria");
        // Lo ven los dos en su héroe, y el comandante con el descuento que da.
        let esperado = pb::LealtadSequito { mercenario_id: format!("heroe-{bot}"), comandante_id: format!("heroe-{cmd}"), valor: u32::from(esperada), descuento_pct: 0 };
        assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).lealtades, vec![esperado.clone()]);
        assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(bot)), bot).lealtad_con_comandante, Some(esperado));
    }
}

#[test]
fn el_dia_de_servicio_cuenta_una_vez_al_dia_y_las_victorias_hasta_tres_al_dia() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    e.salen(m, cmd, &[bot]);
    // El mismo día: cuatro victorias dan el día de servicio (1) y tres victorias (6); la cuarta no suma.
    let hoy = e.n.ahora().div_euclid(DIA);
    for (i, esperada) in [3, 5, 7, 7].into_iter().enumerate() {
        batalla(&mut e, &format!("otro-{i}"), cmd, Lado::Defensor);
        assert_eq!(e.n.ahora().div_euclid(DIA), hoy, "las cuatro caen en el mismo día");
        assert_eq!(e.lealtad(cmd, bot), esperada, "batalla {}", i + 1);
    }
    // Al día siguiente vuelve a contar todo, y la derrota solo el día de servicio.
    e.n.avanzar_hasta((hoy + 1) * DIA + MIN);
    batalla(&mut e, "otro-4", cmd, Lado::Defensor);
    assert_eq!(e.lealtad(cmd, bot), 10);
    e.n.avanzar_hasta((hoy + 2) * DIA + MIN);
    batalla(&mut e, "otro-5", cmd, Lado::Atacante);
    assert_eq!(e.lealtad(cmd, bot), 11);
}

#[test]
fn la_lealtad_tambien_se_gana_con_un_cedido_y_devolverlo_al_pool_no_la_toca() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (rey, plaza) = (e.rey, e.plaza);
    let cmd = e.comandante("cmd");
    // Un permanente de la Facción que reside en el campamento 0 (su base), cedido a `cmd`: sale con su tropa y se une a su columna como cualquier mercenario.
    let perm = e.bot("bot-perm");
    let r = mc::contratar(&mut e.n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: perm, residencia: Some(militar::heroe::Residencia::Campamento(0)) });
    mc::ok(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: perm, a: cmd });
    mc::ok(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true });
    assert_eq!(mc::contrato(&e.n, perm).unwrap().cedido_a, Some(cmd));

    e.salen(m, cmd, &[perm]);
    batalla(&mut e, "otro", cmd, Lado::Defensor);
    assert_eq!(e.lealtad(cmd, perm), 3);
    // Devolverlo al pool no resta nada ni se la lleva.
    mc::ok(&mut e.n, "cmd", Comando::AcabarCesion { heroe: cmd, mercenario: perm });
    assert_eq!(mc::contrato(&e.n, perm).unwrap().cedido_a, None);
    assert_eq!(e.lealtad(cmd, perm), 3);
}

#[test]
fn renovar_el_contrato_personal_suma_dos_una_vez_al_dia_a_mano_o_sola() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    e.fijar_monedas(m, &[(cmd, 100_000)]);
    assert_eq!(e.lealtad(cmd, bot), 0, "contratar no suma");
    assert!(e.prorrogar(cmd, bot, 1, None).aceptada());
    assert_eq!(e.lealtad(cmd, bot), 2);
    assert!(e.prorrogar(cmd, bot, 1, None).aceptada());
    assert_eq!(e.lealtad(cmd, bot), 2, "la segunda renovación del mismo día no suma");
    // Al día siguiente, otra más a mano; y la automática, al vencer el plazo, otra.
    let hoy = e.n.ahora().div_euclid(DIA);
    e.n.avanzar_hasta((hoy + 1) * DIA);
    assert!(e.prorrogar(cmd, bot, 1, None).aceptada());
    assert_eq!(e.lealtad(cmd, bot), 4);
    assert!(e.renovacion(cmd, bot, Some(1)).aceptada());
    e.n.avanzar_hasta(e.vence(bot));
    assert_eq!(e.lealtad(cmd, bot), 6, "otro día, otra renovación: la automática también suma");
    // Una renovación de un contrato de la Facción no suma nada a nadie.
    let (rey, plaza, de_la_faccion) = (e.rey, e.plaza, e.bot("bot-rey"));
    assert!(mc::contratar(&mut e.n, rey, de_la_faccion, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    assert!(e.prorrogar(rey, de_la_faccion, 1, None).aceptada());
    assert!(e.n.estado().contratos.lealtad.keys().all(|&(c, _)| c == cmd));
}

#[test]
fn despedir_un_personal_resta_diez_sin_bajar_de_cero_y_el_vencimiento_y_la_inactividad_no_restan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (a, bot_a) = e.con_sequito("a", 3);
    let (b, bot_b) = e.con_sequito("b", 3);
    let (c, bot_c) = e.con_sequito("c", 1);
    e.lealtad_de(m, &[(a, bot_a, 25), (b, bot_b, 4), (c, bot_c, 40)]);
    for (cmd, bot) in [(a, bot_a), (b, bot_b)] {
        let cuenta = e.cuenta(cmd);
        mc::ok(&mut e.n, &cuenta, Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
        assert!(mc::contrato(&e.n, bot).is_none());
    }
    assert_eq!((e.lealtad(a, bot_a), e.lealtad(b, bot_b)), (15, 0), "−10, sin bajar de 0; y se conserva al acabar el contrato");
    // El contrato de c vence por su plazo y pasan diez días sin hacer nada: la lealtad sigue igual.
    e.n.avanzar_hasta(e.n.ahora() + 10 * DIA);
    assert!(mc::contrato(&e.n, bot_c).is_none());
    assert_eq!(e.lealtad(c, bot_c), 40);
    assert_eq!(e.lealtad(a, bot_a), 15);
}

// ───────────────────────────── El descuento ─────────────────────────────

#[test]
fn el_descuento_sigue_los_tramos_de_la_tabla_en_el_contrato_personal() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let tramos = [(0, 0), (24, 0), (25, 5), (49, 5), (50, 10), (74, 10), (75, 15), (99, 15), (100, 20)];
    let parejas: Vec<(u64, u64)> = tramos
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let (cmd, bot) = (e.comandante(&format!("cmd-{i}")), e.bot(&format!("bot-{i}")));
            e.con_tropa(bot);
            (cmd, bot)
        })
        .collect();
    // Cada mercenario nace con su clase y su tarifa: el descuento se mide sobre la suya, en oro entero hacia arriba.
    let bases: Vec<i64> = parejas.iter().map(|&(_, bot)| (mc::tarifa(&e.n, 0, bot, Some(7)) + UNIDAD - 1) / UNIDAD).collect();
    assert!(bases.iter().all(|&b| b >= 20), "con tropa, la tarifa de siete días es de {bases:?} de oro: el descuento se nota");
    e.lealtad_de(m, &parejas.iter().zip(&tramos).map(|(&(c, b), &(valor, _))| (c, b, valor)).collect::<Vec<_>>());
    e.fijar_monedas(m, &parejas.iter().map(|&(c, _)| (c, 100_000)).collect::<Vec<_>>());
    let pagos: Vec<i64> = parejas.iter().map(|&(cmd, bot)| gasto_de_contratar(&mut e, cmd, bot, 7)).collect();
    for ((pago, &(valor, descuento)), base) in pagos.iter().zip(&tramos).zip(&bases) {
        let esperado = (base * (100 - descuento) + 99) / 100;
        assert_eq!(*pago, esperado * monedas_por_oro(&e.n), "lealtad {valor}: {descuento} % de {base}");
    }
}

#[test]
fn el_descuento_no_toca_a_la_faccion_y_si_a_la_renovacion_a_mano_y_a_la_automatica() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (rey, plaza) = (e.rey, e.plaza);
    // Dos bots iguales para el Rey (lealtad 100 con uno, 0 con otro) y dos comandantes (lealtad 100 y 0) con su bot cada uno.
    let (leal, normal) = (e.bot("bot-leal"), e.bot("bot-normal"));
    let (c100, b100, c0, b0) = (e.comandante("c100"), e.bot("bot-c100"), e.comandante("c0"), e.bot("bot-c0"));
    for b in [leal, normal, b100, b0] {
        e.con_tropa(b);
    }
    // Cada mercenario nace con su clase y su tarifa: lo que se compara es contra la suya.
    let tarifas: Vec<i64> = [leal, normal, b100, b0].iter().map(|&b| mc::tarifa(&e.n, 0, b, Some(7))).collect();
    for (c, b) in [(c100, b100), (c0, b0)] {
        let r = e.personal(c, b, 1);
        assert!(r.aceptada(), "{r:?}");
    }
    e.lealtad_de(m, &[(rey, leal, 100), (c100, b100, 100)]);
    e.fijar_monedas(m, &[(c100, 100_000), (c0, 100_000)]);

    // Para la Facción, el mismo precio con y sin lealtad.
    let carro = mc::oro_del_carro(&e.n, rey);
    assert!(mc::contratar(&mut e.n, rey, leal, Trabajo::Defender, Objetivo::Plaza(plaza), Some(7), None).aceptada());
    let (gasto_leal, carro) = (carro - mc::oro_del_carro(&e.n, rey), mc::oro_del_carro(&e.n, rey));
    assert!(mc::contratar(&mut e.n, rey, normal, Trabajo::Defender, Objetivo::Plaza(plaza), Some(7), None).aceptada());
    assert_eq!((gasto_leal, carro - mc::oro_del_carro(&e.n, rey)), (tarifas[0], tarifas[1]), "la Facción no tiene descuento");

    // Renovar a mano siete días: con lealtad 100, un 20 % menos (hacia arriba, a oro entero).
    let (antes_100, antes_0) = (e.monedas(c100), e.monedas(c0));
    let monedas = Some(PagarCon::Monedas);
    assert!(e.prorrogar(c100, b100, 7, monedas).aceptada() && e.prorrogar(c0, b0, 7, monedas).aceptada());
    let (pago_100, pago_0) = (antes_100 - e.monedas(c100), antes_0 - e.monedas(c0));
    let (oro_100, oro_0) = ((tarifas[2] + UNIDAD - 1) / UNIDAD, (tarifas[3] + UNIDAD - 1) / UNIDAD);
    assert!(oro_0 >= 20);
    assert_eq!((pago_100, pago_0), ((oro_100 * 80 + 99) / 100 * monedas_por_oro(&e.n), oro_0 * monedas_por_oro(&e.n)));

    // La automática al vencer paga con el mismo descuento.
    for (c, b) in [(c100, b100), (c0, b0)] {
        assert!(e.renovacion(c, b, Some(7)).aceptada());
    }
    let (antes_100, antes_0) = (e.monedas(c100), e.monedas(c0));
    e.n.avanzar_hasta(e.vence(b100).max(e.vence(b0)));
    let (auto_100, auto_0) = (antes_100 - e.monedas(c100), antes_0 - e.monedas(c0));
    assert_eq!((auto_100, auto_0), (pago_100, pago_0));
}

#[test]
fn la_lealtad_se_conserva_al_acabar_el_contrato_y_rebaja_si_el_jugador_lo_contrata_otra_vez() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    let (cmd, bot) = e.con_sequito("cmd", 1);
    e.con_tropa(bot);
    e.lealtad_de(m, &[(cmd, bot, 100)]);
    // Con lealtad 100 queda retenido 48 h antes de acabar.
    e.n.avanzar_hasta(e.vence(bot) + 48 * HORA);
    assert!(mc::contrato(&e.n, bot).is_none());
    assert_eq!(e.lealtad(cmd, bot), 100, "vencer no la toca");
    // De vuelta en el tablón, contratarlo otra vez cuesta el 80 % de la tarifa de siempre.
    mc::espera_a_que_se_ofrezca(&mut e.n, bot);
    let otro = e.comandante("otro");
    e.fijar_monedas(m, &[(cmd, 100_000), (otro, 100_000)]);
    let (con, sin) = (gasto_de_contratar(&mut e, cmd, bot, 7), {
        let (b2, c2) = (e.bot("bot-2"), otro);
        e.con_tropa(b2);
        gasto_de_contratar(&mut e, c2, b2, 7)
    });
    let oro = sin / monedas_por_oro(&e.n);
    assert!(con < sin, "{con} < {sin}");
    assert_eq!(con, con_descuento(oro * UNIDAD, 20) / UNIDAD * monedas_por_oro(&e.n));
}

// ───────────────────────────── Lo que se ve y la foto ─────────────────────────────

fn heroe_de(n: &Nucleo, espectador: Espectador, id: u64) -> pb::Heroe {
    match propios::proyectar(n, espectador, Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn el_comandante_ve_la_lealtad_con_cada_integrante_y_la_renovacion_automatica_y_el_mercenario_la_suya() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    // Mando 10: dos plazas.
    let cmd = e.comandante("cmd");
    let (uno, otro) = (e.bot("bot-1"), e.bot("bot-2"));
    e.retocar(m, |s| {
        s.contratos.mando.insert(cmd, 1_620);
        s.contratos.lealtad.insert((cmd, uno), Lealtad { valor: 30, ..Lealtad::default() });
        s.contratos.lealtad.insert((cmd, otro), Lealtad { valor: 100, ..Lealtad::default() });
    });
    assert!(e.personal(cmd, uno, 3).aceptada() && e.personal(cmd, otro, 3).aceptada());
    assert!(e.renovacion(cmd, otro, Some(3)).aceptada());

    let pareja = |m: u64, valor, descuento_pct| pb::LealtadSequito { mercenario_id: format!("heroe-{m}"), comandante_id: format!("heroe-{cmd}"), valor, descuento_pct };
    let suyo = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd);
    assert_eq!(suyo.lealtades, vec![pareja(uno, 30, 5), pareja(otro, 100, 20)], "en el orden de su Séquito");
    assert_eq!(suyo.sequito.iter().map(|c| c.renovacion_automatica_dias).collect::<Vec<_>>(), [None, Some(3)]);
    assert_eq!(heroe_de(&e.n, Espectador::Admin, cmd).lealtades.len(), 2);
    // Cada mercenario ve la suya con su comandante y si su renovación está encendida.
    let del_bot = heroe_de(&e.n, Espectador::Heroe(Some(otro)), otro);
    assert_eq!(del_bot.lealtad_con_comandante, Some(pareja(otro, 100, 20)));
    assert_eq!(del_bot.contrato.unwrap().renovacion_automatica_dias, Some(3));
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(uno)), uno).contrato.unwrap().renovacion_automatica_dias, None);

    // Apagarla se ve al momento; el público, otro jugador y un héroe sin Séquito no ven nada de esto.
    assert!(e.renovacion(cmd, otro, None).aceptada());
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[1].renovacion_automatica_dias, None);
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(otro)), otro).contrato.unwrap().renovacion_automatica_dias, None);
    let ajeno = e.comandante("ajeno");
    let publico = vista::heroe_publico(&e.n, cmd);
    assert_eq!((publico.lealtades.len(), publico.lealtad_con_comandante), (0, None));
    let sin = heroe_de(&e.n, Espectador::Heroe(Some(ajeno)), ajeno);
    assert_eq!((sin.lealtades.len(), sin.lealtad_con_comandante), (0, None));
    let libre = e.bot("bot-libre");
    assert_eq!(heroe_de(&e.n, Espectador::Heroe(Some(libre)), libre).lealtad_con_comandante, None);
}

#[test]
fn la_lealtad_y_la_renovacion_automatica_con_sus_avisos_dan_la_vuelta_por_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, true);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    assert!(e.renovacion(cmd, bot, Some(3)).aceptada());
    e.salen(m, cmd, &[bot]);
    batalla(&mut e, "otro", cmd, Lado::Defensor);
    assert_eq!(e.lealtad(cmd, bot), 3);
    assert!(e.n.estado().contratos.lealtad[&(cmd, bot)].servicio);

    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], b"BAN78");
    let reglas = e.n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&bytes, &reglas, e.n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.contratos.lealtad, e.n.estado().contratos.lealtad);
    assert_eq!(vuelta.contratos.renovacion_auto, e.n.estado().contratos.renovacion_auto);
    assert_eq!(vuelta.serializar(), bytes, "también la cola, con los avisos por dar");

    // Recuperado de la foto, el núcleo da los avisos que quedaban.
    let (mut n, _dir) = mc::retocado(m, &e.n, |_| {});
    let vence = mc::contrato(&n, bot).and_then(|c| c.vence).unwrap();
    n.avanzar_hasta(vence - HORA);
    assert_eq!(mc::hechos(&n, "mercenarios.aviso_vencimiento").len(), 2);
}

/// 2026-12-03: el comandante ve en su Séquito lo que le cuesta hoy renovar cada plazo y juramentar, con su descuento de lealtad, y es lo que paga.
#[test]
fn el_sequito_lleva_el_precio_de_renovar_y_juramentar_con_el_descuento_y_es_lo_que_se_cobra() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, false);
    // Lo que cobra en el tablón, antes de contratarlo.
    let (cmd, bot) = (e.comandante("cmd"), e.bot("bot-cmd"));
    e.con_tropa(bot);
    let d = e.n.estado().reglas.economia.contratos.clone();
    let dias: Vec<u8> = d.plazos.iter().map(|p| p.dias).chain([d.juramento_dias]).collect();
    let sin: Vec<i64> = d.plazos.iter().map(|p| mc::tarifa(&e.n, 0, bot, Some(p.dias))).collect();
    assert!(e.personal(cmd, bot, 3).aceptada());
    e.lealtad_de(m, &[(cmd, bot, 50)]);
    e.fijar_monedas(m, &[(cmd, 100_000)]);
    let tarifas = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tarifas.clone();
    assert_eq!(tarifas.iter().map(|t| t.plazo_dias.unwrap() as u8).collect::<Vec<_>>(), dias, "cada plazo de la tabla y el juramento");
    for (t, &sin) in tarifas.iter().zip(&sin) {
        assert_eq!(t.oro, con_descuento(sin, 10), "lealtad 50: un 10 %");
        assert_eq!(t.monedas, t.oro / UNIDAD * monedas_por_oro(&e.n));
    }
    // Renovar tres días cuesta lo que dice la de tres días.
    let antes = e.monedas(cmd);
    assert!(e.prorrogar(cmd, bot, 3, Some(PagarCon::Monedas)).aceptada());
    let tres = tarifas.iter().find(|t| t.plazo_dias == Some(3)).unwrap();
    assert_eq!(antes - e.monedas(cmd), tres.monedas);
    // Con la lealtad al tope, juramentar cuesta lo que dice la del juramento; y juramentado, ya no hay nada que renovar.
    e.lealtad_de(m, &[(cmd, bot, 100)]);
    let tarifas = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tarifas.clone();
    let antes = e.monedas(cmd);
    mc::ok(&mut e.n, "cmd", Comando::Juramentar { heroe: cmd, mercenario: bot, pagar_con: Some(PagarCon::Monedas) });
    assert_eq!(antes - e.monedas(cmd), tarifas.last().unwrap().monedas);
    assert!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tarifas.is_empty());
}

//! La entrega de recursos del comandante a su Séquito (entrada 82; Mercenarios_Por_Contrato §3.6): del carro del comandante al almacén personal de un mercenario
//! suyo (personal o cedido), estando juntos (en la misma columna, con las columnas a la puerta una de otra o dentro del mismo lugar), entera o nada. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use asentamiento::Recurso;
use base::{Mil, UNIDAD};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use nucleo::{rechazos, Comando, Nucleo};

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

/// Diez unidades de oro, lo que entregan las pruebas si no dicen otra cosa.
const DIEZ: Mil = 10 * UNIDAD;

/// La Facción 1 (humana) con su Rey «rey», que espera con oro a la puerta del campamento 0, y su plaza junto al campamento 3.
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        E { n, rey, plaza }
    }

    /// Un comandante con un mercenario de Séquito a tres días: (comandante, mercenario). Sus cuentas son `cuenta` y `bot-<cuenta>`. El comandante espera con oro a la puerta del campamento 0
    /// y el mercenario, dentro.
    fn con_sequito(&mut self, cuenta: &str) -> (u64, u64) {
        let cmd = mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano);
        let bot = mc::bot_ofrecido(&mut self.n, &format!("bot-{cuenta}"), 0);
        let r = mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(3), None);
        assert!(r.aceptada(), "{r:?}");
        (cmd, bot)
    }

    fn cuenta(&self, h: u64) -> String {
        self.n.heroe(h).expect("existe").cuenta.clone()
    }

    /// El mercenario sale del campamento 0 con su propia columna, a la puerta como la del comandante.
    fn sale(&mut self, bot: u64) {
        let cuenta = self.cuenta(bot);
        mc::ok(&mut self.n, &cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    }

    /// El comandante sale del campamento 0 al mando de una columna con una escuadra de lanceros y 2 de oro en el carro, y el mercenario sale con la suya y se une a ella.
    fn se_unen(&mut self, cmd: u64, bot: u64) {
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        let (de_cmd, del_bot) = (self.cuenta(cmd), self.cuenta(bot));
        mc::ok(&mut self.n, &de_cmd, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
        mc::dar(&mut self.n, &de_cmd, Comando::VaciarCarro { heroe: cmd });
        mc::ok(&mut self.n, "admin", Comando::DarAlmacenPersonal { heroe: cmd, recurso: Recurso::Oro, cantidad: 2 * UNIDAD });
        let escuadra = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
        mc::ok(&mut self.n, &de_cmd, Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![escuadra], carga: vec![(Recurso::Oro, 2 * UNIDAD)], politica: Politica::Aceptar, caravana_fundacion: None });
        let escuadra = mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
        mc::ok(&mut self.n, &del_bot, Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![escuadra], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
        let columna = self.n.heroe(cmd).unwrap().columna.expect("el comandante va en su columna");
        mc::ok(&mut self.n, &del_bot, Comando::UnirseEnCampo { heroe: bot, ejercito: columna });
    }

    /// La columna de `h` marcha lejos del campamento 0, a más de la puerta de cualquier campamento.
    fn lejos(&mut self, m: &M, h: u64) {
        let cuenta = self.cuenta(h);
        let columna = self.n.heroe(h).unwrap().columna.expect("va en su columna");
        mc::ok(&mut self.n, &cuenta, Comando::MarcharA { ejercito: columna, destino: pisable(&m.0, campamento(&m.0, 0), 20_000, 0) });
        let llegada = self.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        self.n.avanzar_hasta(llegada);
    }

    /// El oro que lleva el comandante: el de la columna en que va o que conserva, o el de su carro.
    fn oro_que_lleva(&self, h: u64) -> Mil {
        let hn = self.n.heroe(h).unwrap();
        let carga = match hn.columna.and_then(|c| self.n.ejercito(c)) {
            Some(e) => &e.columna.carga,
            None => &hn.carro,
        };
        carga.get(&Recurso::Oro).copied().unwrap_or(0)
    }

    fn entrega(&mut self, cmd: u64, bot: u64, cantidad: Mil) -> nucleo::Respuesta {
        let cuenta = self.cuenta(cmd);
        mc::dar(&mut self.n, &cuenta, Comando::EntregarAlMercenario { heroe: cmd, mercenario: bot, recurso: Recurso::Oro, cantidad })
    }

    fn entrega_rechazada(&mut self, quien: u64, bot: u64, cantidad: Mil) -> &'static str {
        let cuenta = self.cuenta(quien);
        mc::rechazo(&mut self.n, &cuenta, Comando::EntregarAlMercenario { heroe: quien, mercenario: bot, recurso: Recurso::Oro, cantidad })
    }

    /// Entrega `cantidad` y exige que pase de un carro al otro, con el hecho para los dos.
    fn entrega_y_cuenta(&mut self, cmd: u64, bot: u64, cantidad: Mil) {
        let (carro, almacen, hechos) = (self.oro_que_lleva(cmd), mc::oro_personal(&self.n, bot), mc::hechos(&self.n, "mercenarios.recursos_entregados").len());
        let r = self.entrega(cmd, bot, cantidad);
        assert!(r.aceptada(), "{r:?}");
        assert_eq!(self.oro_que_lleva(cmd), carro - cantidad);
        assert_eq!(mc::oro_personal(&self.n, bot), almacen + cantidad);
        let nuevos = mc::hechos(&self.n, "mercenarios.recursos_entregados");
        assert_eq!(nuevos.len(), hechos + 1);
        let hecho = nuevos.last().unwrap();
        assert_eq!(hecho.heroes, vec![cmd, bot]);
        assert!(hecho.datos.contains(&("cantidad", cantidad)), "{hecho:?}");
    }
}

#[test]
fn en_la_misma_columna_el_oro_pasa_del_carro_al_almacen_personal_y_se_cuenta_a_los_dos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.se_unen(cmd, bot);
    assert_eq!(e.n.heroe(cmd).unwrap().columna, e.n.heroe(bot).unwrap().columna);
    e.entrega_y_cuenta(cmd, bot, UNIDAD);
}

#[test]
fn con_las_columnas_a_la_puerta_una_de_otra_tambien_se_entrega() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.sale(bot);
    assert_ne!(e.n.heroe(cmd).unwrap().columna, e.n.heroe(bot).unwrap().columna);
    e.entrega_y_cuenta(cmd, bot, DIEZ);
}

#[test]
fn dentro_del_mismo_lugar_se_entrega_con_el_carro_que_conserva() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    let cuenta = e.cuenta(cmd);
    mc::ok(&mut e.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    e.entrega_y_cuenta(cmd, bot, DIEZ);
}

#[test]
fn lejos_el_mercenario_no_recibe_nada() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.lejos(m, cmd);
    assert_eq!(e.entrega_rechazada(cmd, bot, DIEZ), rechazos::CAMPAMENTO_FUERA_DE_LA_PUERTA);
}

#[test]
fn solo_el_comandante_entrega_y_solo_a_un_mercenario_de_su_sequito() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    let (otro, bot_de_otro) = e.con_sequito("otro");
    assert_eq!(e.entrega_rechazada(otro, bot, DIEZ), rechazos::MERCENARIO_SIN_CONTRATO, "otro comandante");
    assert_eq!(e.entrega_rechazada(cmd, bot_de_otro, DIEZ), rechazos::MERCENARIO_SIN_CONTRATO, "mercenario de otro");
    assert_eq!(e.entrega_rechazada(cmd, otro, DIEZ), rechazos::MERCENARIO_SIN_CONTRATO, "alguien sin contrato");
    // Un permanente de la Facción que nadie ha cedido no tiene comandante: ni su Rey le entrega.
    let (rey, plaza) = (e.rey, e.plaza);
    let perm = mc::bot_ofrecido(&mut e.n, "bot-perm", 0);
    let r = mc::contratar(&mut e.n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.entrega_rechazada(rey, perm, DIEZ), rechazos::MERCENARIO_SIN_CONTRATO);
}

#[test]
fn se_entrega_entero_o_nada_y_la_cantidad_es_positiva() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.sale(bot);
    let lleva = e.oro_que_lleva(cmd);
    assert_eq!(e.entrega_rechazada(cmd, bot, lleva + UNIDAD), rechazos::CARRO_NO_LLEVA);
    assert_eq!(e.entrega_rechazada(cmd, bot, 0), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!(e.entrega_rechazada(cmd, bot, -DIEZ), rechazos::CANTIDAD_NO_POSITIVA);
    // Con sitio para cinco, diez no se entregan ni a medias.
    let capacidad = e.n.estado().reglas.economia.comercio.mercenarios.capacidad_almacen_personal;
    let hay = mc::oro_personal(&e.n, bot);
    mc::ok(&mut e.n, "admin", Comando::DarAlmacenPersonal { heroe: bot, recurso: Recurso::Oro, cantidad: capacidad - hay - 5 * UNIDAD });
    assert_eq!(e.entrega_rechazada(cmd, bot, DIEZ), rechazos::ALMACEN_PERSONAL_LLENO);
    assert!(mc::hechos(&e.n, "mercenarios.recursos_entregados").is_empty());
    // Y cinco sí caben.
    e.entrega_y_cuenta(cmd, bot, 5 * UNIDAD);
    assert_eq!(e.entrega_rechazada(cmd, bot, UNIDAD), rechazos::ALMACEN_PERSONAL_LLENO);
}

#[test]
fn a_un_cedido_tambien_se_le_entrega() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let cmd = mc::firmante(&mut e.n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
    let perm = mc::bot_ofrecido(&mut e.n, "bot-perm", 0);
    let r = mc::contratar(&mut e.n, rey, perm, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
    assert!(r.aceptada(), "{r:?}");
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: perm, residencia: Some(Residencia::Campamento(0)) });
    mc::ok(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: perm, a: cmd });
    mc::ok(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true });
    e.se_unen(cmd, perm);
    e.entrega_y_cuenta(cmd, perm, UNIDAD);
    // Devuelto al pool, deja de ser de su Séquito.
    mc::ok(&mut e.n, "cmd", Comando::AcabarCesion { heroe: cmd, mercenario: perm });
    assert_eq!(e.entrega_rechazada(cmd, perm, DIEZ), rechazos::MERCENARIO_SIN_CONTRATO);
}

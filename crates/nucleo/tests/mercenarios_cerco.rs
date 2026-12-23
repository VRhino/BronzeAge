mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, Instancia};
use combate::resolucion::Lado;
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::Trabajo;
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Comando, Nucleo, Peticion, Relacion};

const MIN: Instante = MS_POR_MINUTO;

struct E {
    n: Nucleo,
    plaza: u64,
    puerta: Punto,
    cmd: u64,
    bot: u64,
    lider: u64,
    cerco: u64,
    batalla: u64,
}

fn lanceros() -> i64 {
    militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades
}

fn salir(n: &mut Nucleo, cuenta: &str, cmd: u64, bot: u64) {
    mc::ok(n, cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    let escuadra = mc::ok(n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros() }).creadas[0];
    mc::ok(n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros() });
    mc::ok(n, cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    n.avanzar_hasta(n.ahora());
}

fn montar(m: &M) -> E {
    let mut n = mc::nucleo_con(m, |r| r.batallas_en_unity = true);
    mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
    let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
    fundar(&mut n, "fundador", 1, sa);
    let plaza = fundar(&mut n, "gus", 2, sb);
    mc::ok(&mut n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    n.avanzar_hasta(n.ahora() + 25 * 60 * MIN);
    let cmd = mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano);
    let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
    let r = mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    salir(&mut n, "cmd", cmd, bot);
    let puerta = n.estado().asentamientos[&plaza].posicion;
    let marcha = n.estado().ejercito_de_heroe(cmd).unwrap();
    mc::ok(&mut n, "cmd", Comando::MarcharA { ejercito: marcha, destino: Punto::new(puerta.x + 3_000, puerta.y) });
    n.avanzar_hasta(n.ejercito(marcha).unwrap().plan.fin().expect("marcha"));
    let columna = n.crear_ejercito(n.ahora(), "leo", 1, Punto::new(puerta.x + 3_000, puerta.y), 500, 100_000).unwrap();
    let lider = n.ejercito(columna).unwrap().columna.lider;
    mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::MiliciaLanceros, cantidad: lanceros() });
    let batalla = comun::cerco::asaltar(&mut n, "leo", lider, plaza);
    let cerco = n.cercos_de(plaza).next().unwrap().id;
    E { n, plaza, puerta, cmd, bot, lider, cerco, batalla }
}

impl E {
    fn entra_al_campamento(&mut self, heroe: u64) {
        mc::ok(&mut self.n, "admin", Comando::EntrarEnCerco { cerco: self.cerco, heroe });
        self.n.avanzar_hasta(self.n.ahora());
    }

    fn humanos(&mut self, cuantos: usize) {
        for i in 0..cuantos {
            let donde = Punto::new(self.puerta.x + 3_000, self.puerta.y);
            let columna = self.n.crear_ejercito(self.n.ahora(), &format!("h{i}"), 1, donde, 50, 100_000).unwrap();
            let heroe = self.n.ejercito(columna).unwrap().columna.lider;
            mc::ok(&mut self.n, "admin", Comando::FijarControlador { heroe, controlador: Controlador::Humano });
            self.entra_al_campamento(heroe);
            self.unir(&format!("h{i}"), heroe);
        }
    }

    fn unir(&mut self, cuenta: &str, heroe: u64) {
        mc::ok(&mut self.n, cuenta, Comando::UnirseABatalla { heroe, batalla: self.batalla, lado: None, escuadras: vec![] });
    }

    fn cerrar_convocatoria(&mut self) {
        let en = self.n.batalla(self.batalla).unwrap().convocatoria_hasta.unwrap();
        self.n.avanzar_hasta(en);
    }

    fn en_el_ataque(&self, heroe: u64) -> bool {
        let b = self.n.batalla(self.batalla).unwrap();
        b.lado_de(heroe) == Some(Lado::Atacante)
    }

    fn servidor(&mut self, id: &str, comando: Comando) {
        let r = self.n.aplicar_en(self.n.ahora(), Peticion::de_servidor_de_batalla("srv", id, comando));
        assert!(r.aceptada(), "{r:?}");
    }

    fn empezar(&mut self) {
        let revision = self.n.batalla(self.batalla).unwrap().ticket.revision;
        let instancia = Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() };
        let asignacion = Asignacion { intento: "a1".into(), servidor: "s".into(), revision, instancia, tokens: vec![] };
        self.servidor("asignacion", Comando::RegistrarAsignacion { batalla: self.batalla, asignacion });
        self.servidor("inicio", Comando::ConfirmarInicio { batalla: self.batalla, intento: "a1".into(), revision });
    }

    fn agotar(&mut self) {
        let expira = self.n.batalla(self.batalla).unwrap().expira_en;
        self.n.avanzar_hasta(expira);
    }
}

#[test]
fn el_sequito_contigo_del_comandante_unido_entra_al_cerrar_la_convocatoria_sin_quitar_plaza_a_un_humano() {
    let m = con_mundo!();
    for (otros, entra) in [(12, true), (13, false)] {
        let mut e = montar(m);
        let (cmd, bot) = (e.cmd, e.bot);
        e.entra_al_campamento(cmd);
        e.unir("cmd", cmd);
        assert!(!e.en_el_ataque(bot), "antes de cerrar la convocatoria no ocupa plaza");
        e.humanos(otros);
        e.cerrar_convocatoria();
        assert!(e.en_el_ataque(cmd) && e.en_el_ataque(e.lider));
        assert_eq!(e.en_el_ataque(bot), entra, "con {} humanos", otros + 2);
    }
}

#[test]
fn sin_su_comandante_en_el_asalto_no_entra() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot) = (e.cmd, e.bot);
    e.entra_al_campamento(cmd);
    assert_eq!(e.n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Cerco(e.cerco));
    e.cerrar_convocatoria();
    assert!(!e.en_el_ataque(bot) && !e.en_el_ataque(cmd));
}

#[test]
fn si_el_comandante_se_une_con_la_batalla_abierta_su_sequito_entra_con_el() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot) = (e.cmd, e.bot);
    e.cerrar_convocatoria();
    e.entra_al_campamento(cmd);
    e.unir("cmd", cmd);
    assert!(e.en_el_ataque(bot));
}

#[test]
fn el_contigo_que_estaba_fuera_entra_en_el_campamento_de_su_comandante() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot, cerco) = (e.cmd, e.bot, e.cerco);
    e.entra_al_campamento(cmd);
    mc::ok(&mut e.n, "admin", Comando::SalirDeCerco { cerco, heroe: bot });
    e.n.avanzar_hasta(e.n.ahora() + MIN);
    assert_eq!(e.n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Cerco(cerco));
}

#[test]
fn el_sequito_sale_del_mundo_con_su_comandante_y_vuelve_con_el_al_campamento() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot, cerco) = (e.cmd, e.bot, e.cerco);
    e.entra_al_campamento(cmd);
    let donde = |e: &E| [cmd, bot].map(|h| e.n.heroe(h).unwrap().heroe.presencia.ubicacion);
    mc::ok(&mut e.n, "cmd", Comando::CerrarSesion { heroe: cmd });
    e.n.avanzar_hasta(e.n.ahora() + MIN);
    assert_eq!(donde(&e), [Ubicacion::Desconectado(e.n.cerco(cerco).unwrap().posicion); 2]);
    mc::ok(&mut e.n, "cmd", Comando::Conectarse { heroe: cmd });
    assert_eq!(donde(&e), [Ubicacion::Cerco(cerco); 2]);
    e.unir("cmd", cmd);
    e.cerrar_convocatoria();
    assert!(e.en_el_ataque(bot));
}

#[test]
fn el_mercenario_que_combate_no_sale_del_mundo_con_su_comandante() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot, batalla) = (e.cmd, e.bot, e.batalla);
    e.entra_al_campamento(cmd);
    e.unir("cmd", cmd);
    e.cerrar_convocatoria();
    mc::ok(&mut e.n, "cmd", Comando::BajarseDeBatalla { heroe: cmd, batalla });
    mc::ok(&mut e.n, "cmd", Comando::CerrarSesion { heroe: cmd });
    assert!(matches!(e.n.heroe(cmd).unwrap().heroe.presencia.ubicacion, Ubicacion::Desconectado(_)));
    assert!(e.en_el_ataque(bot) && e.n.heroe(bot).unwrap().heroe.presencia.ubicacion == Ubicacion::Cerco(e.cerco));
}

#[test]
fn un_mercenario_de_la_faccion_no_ataca_la_plaza() {
    let m = con_mundo!();
    let mut e = montar(m);
    let perm = mc::mercenario_ofrecido(&mut e.n, "perm", 0);
    let casa = e.n.estado().asentamientos.values().find(|a| a.faccion == 1).unwrap().id;
    let rey = e.n.faccion(1).unwrap().rey.unwrap();
    let cuenta = e.n.heroe(rey).unwrap().cuenta.clone();
    mc::ok(&mut e.n, &cuenta, Comando::ContratarMercenario { heroe: rey, mercenario: perm, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(casa), pagar_con: None });
    mc::ok(&mut e.n, "admin", Comando::SalirDelCampamento { campamento: 0, heroe: perm, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    e.entra_al_campamento(perm);
    let batalla = e.batalla;
    let codigo = mc::rechazo(&mut e.n, "perm", Comando::UnirseABatalla { heroe: perm, batalla, lado: None, escuadras: vec![] });
    assert_eq!(codigo, rechazos::MERCENARIO_SIN_ORDEN);
}

#[test]
fn el_mercenario_no_cuenta_para_jugado_de_verdad() {
    let m = con_mundo!();
    for (otros, descanso) in [(2, false), (3, true)] {
        let mut e = montar(m);
        let (cmd, bot) = (e.cmd, e.bot);
        e.entra_al_campamento(cmd);
        e.unir("cmd", cmd);
        e.humanos(otros);
        e.cerrar_convocatoria();
        assert!(e.en_el_ataque(bot));
        e.empezar();
        e.agotar();
        let hay = e.n.estado().cercos.plazas.get(&e.plaza).is_some_and(|p| p.descanso.is_some());
        assert_eq!(hay, descanso, "con {} héroes no mercenarios", otros + 2);
    }
}

#[test]
fn un_asalto_con_solo_mercenarios_cuenta_como_no_presentado() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (cmd, bot, lider, batalla) = (e.cmd, e.bot, e.lider, e.batalla);
    e.entra_al_campamento(cmd);
    e.unir("cmd", cmd);
    e.cerrar_convocatoria();
    mc::ok(&mut e.n, "cmd", Comando::BajarseDeBatalla { heroe: cmd, batalla });
    mc::ok(&mut e.n, "leo", Comando::BajarseDeBatalla { heroe: lider, batalla });
    assert!(e.en_el_ataque(bot));
    e.empezar();
    e.agotar();
    let acabado = mc::hechos(&e.n, "cerco.acabado");
    assert_eq!(acabado[0].dato("motivo"), Some(4));
}

//! El contrato personal del Séquito (entrada 82; Mercenarios_Por_Contrato §3.4): un héroe jugador, con o sin Facción y con o sin cargo, contrata a un bot del tablón
//! para sí, con su dinero, y entra en su Séquito, que tiene una plaza. No es ciudadano (lleva la marca `sequito` mientras su comandante tiene Facción), solo le ordena su comandante, le sigue si
//! cambia de Facción, no usa los almacenes de las plazas ni da memoria de mapa a la Facción, y su espera de recontrato y su valoración son por contratante. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, Instancia};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::contrato::duracion;
use mercenarios::{Ambito, Contratante, Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{ids, interior, vista};
use nucleo::{rechazos, Clase, Comando, Dato, Estado, ObjetivoAtaque, Nucleo, Peticion, Respuesta};
use politica::Marca;
use contrato::v1::{self as pb, entidad::Cuerpo};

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

/// Lo que vale por nivel un héroe sin tropa, con su equipo propio de tier I a precio de catálogo, en oro: la tarifa de la Facción, la misma del tablón (Mercenarios_Por_Contrato §3.4, multiplicador 1,0).
const UN_DIA: i64 = 2_000;
const TRES_DIAS: i64 = 3_000;
const SIETE_DIAS: i64 = 6_000;

/// La Facción 1 (humana) con su Rey «rey», que espera con 500 de oro en el carro de su columna a la puerta del campamento 0; su plaza, junto al campamento 3, y la plaza de la Facción 2 (de «gus»).
/// Los comandantes y los mercenarios los pone cada prueba.
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    ajena: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::sobre(m, mc::nucleo(m))
    }

    fn sobre(m: &M, mut n: Nucleo) -> Self {
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        mc::residir_en(&mut n, rey, plaza);
        let ajena = fundar(&mut n, "gus", 2, sb);
        E { n, rey, plaza, ajena }
    }

    /// Un bot en el tablón del campamento 0.
    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// Un ciudadano de la Facción 1, sin cargo, con 500 de oro en el carro a la puerta del campamento 0: un comandante con Facción.
    fn comandante(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un héroe jugador sin Facción, con 500 de oro en el carro a la puerta del campamento 0: un comandante sin Facción.
    fn sin_faccion(&mut self, cuenta: &str) -> u64 {
        let h = mc::heroe_en(&mut self.n, cuenta, 0, Controlador::Humano);
        mc::ok(&mut self.n, "admin", Comando::DarAlmacenPersonal { heroe: h, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
        mc::salir_con_oro(&mut self.n, cuenta, h, 0, mc::ORO);
        h
    }

    fn cuenta(&self, h: u64) -> String {
        self.n.heroe(h).expect("existe").cuenta.clone()
    }

    /// `cmd` contrata, con su cuenta, el servicio personal de `bot` a `plazo` días.
    fn personal(&mut self, cmd: u64, bot: u64, plazo: Option<u8>) -> Respuesta {
        mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), plazo, None)
    }

    /// Lo mismo, exigiendo un rechazo que no deje rastro: devuelve su código.
    fn personal_rechazado(&mut self, cmd: u64, bot: u64, plazo: Option<u8>) -> &'static str {
        mc::contratar_rechazado(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), plazo, None)
    }

    /// Un comandante con Facción que ya tiene a `bot` en su Séquito, a `plazo` días.
    fn con_sequito(&mut self, cuenta: &str, plazo: u8) -> (u64, u64) {
        let (cmd, bot) = (self.comandante(cuenta), self.bot(&format!("bot-{cuenta}")));
        let r = self.personal(cmd, bot, Some(plazo));
        assert!(r.aceptada(), "{r:?}");
        (cmd, bot)
    }

    fn ordenar(&mut self, quien: u64, bots: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::OrdenarMercenario { heroe: quien, mercenarios: bots.to_vec(), tipo, objetivo })
    }

    fn ordenar_rechazado(&mut self, quien: u64, bots: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> &'static str {
        let cuenta = self.cuenta(quien);
        mc::rechazo(&mut self.n, &cuenta, Comando::OrdenarMercenario { heroe: quien, mercenarios: bots.to_vec(), tipo, objetivo })
    }

    fn despedir(&mut self, quien: u64, bot: u64) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::DespedirMercenario { heroe: quien, mercenario: bot })
    }

    /// La orden vigente del mercenario: su tipo y su objetivo.
    fn que_hace(&self, bot: u64) -> Option<(TipoOrden, Objetivo)> {
        mc::contrato(&self.n, bot).and_then(|c| c.orden).map(|o| (o.tipo, o.objetivo))
    }

    fn marca(&self, h: u64) -> Option<Marca> {
        self.n.estado().politica.facciones.marca_de(h)
    }

    fn faccion_de(&self, h: u64) -> Option<u32> {
        self.n.heroe(h).expect("existe").faccion
    }
}

/// El motivo que lleva un hecho `mercenarios.terminado` o `mercenarios.orden_caducada`.
fn motivo(h: &nucleo::EventoNucleo) -> &str {
    h.valores.iter().find_map(|(k, v)| match v {
        Dato::Texto(t) if *k == "motivo" => Some(t.as_str()),
        _ => None,
    }).expect("el hecho lleva su motivo")
}

/// El mercenario, sin Facción, sin contrato y sin marca.
fn libre(e: &E, bot: u64) {
    assert!(mc::contrato(&e.n, bot).is_none(), "sigue con contrato");
    assert_eq!((e.faccion_de(bot), e.marca(bot)), (None, None));
}

// ───────────────────────────── 1. Quién contrata y qué deja el contrato ─────────────────────────────

#[test]
fn un_jugador_sin_cargo_contrata_para_si_y_el_mercenario_entra_en_su_sequito_sin_ser_ciudadano() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = (e.comandante("cmd"), e.bot("bot-1"));
    let carro = mc::oro_del_carro(&e.n, cmd);
    let tablon = interior::campamento_por_dentro(&e.n, 0, Espectador::Admin).expect("el campamento").tablon;
    let del_bot = tablon.iter().find(|o| o.heroe_id == ids::heroe(bot)).expect("en el tablón");
    assert_eq!(del_bot.tarifas.iter().find(|t| t.plazo_dias == Some(3)).map(|t| t.oro), Some(TRES_DIAS), "la tarifa del tablón es la de la Facción");
    let tarifa = TRES_DIAS;
    assert!(e.n.sequito_de(cmd).is_empty());

    let r = e.personal(cmd, bot, Some(3));
    assert!(r.aceptada(), "{r:?}");
    let t = e.n.ahora();
    // El contrato es suyo, sin cargo ni plaza: el objetivo es él y la orden inicial, acompañarle.
    let c = mc::contrato(&e.n, bot).expect("contratado");
    assert_eq!((c.contratante, c.comandante(), c.faccion(), c.trabajo, c.objetivo, c.plazo), (Contratante::Heroe(cmd), Some(cmd), None, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(3)));
    assert_eq!((c.firmado_por, c.puesto_firma, c.ambito, c.vence), (cmd, None, Ambito::Personal, Some(t + duracion(3))));
    let o = c.orden.expect("nace con orden");
    assert_eq!((o.tipo, o.objetivo, o.dada_por, o.puesto, o.vence), (TipoOrden::Unirse, Objetivo::Heroe(cmd), cmd, None, None));
    // Entra en su Séquito, que tiene una plaza y ya está llena.
    assert_eq!((e.n.sequito_de(cmd), e.n.plazas_de_sequito(cmd)), (vec![bot], 1));
    assert!(!mc::ofrecido(&e.n, bot));
    // Paga él, con el oro de su carro, y el oro desaparece: no entra en el almacén del mercenario.
    assert_eq!((carro - mc::oro_del_carro(&e.n, cmd), mc::oro_personal(&e.n, bot)), (tarifa, 0));
    // Marca `sequito` en la Facción de su comandante, que no lo cuenta como ciudadano ni como miembro y no le da cargos.
    assert_eq!((e.marca(bot), e.faccion_de(bot)), (Some(Marca::Sequito), Some(1)));
    let f = e.n.faccion(1).expect("la Facción 1");
    assert!(f.ciudadanos.contains(&bot) && f.sin_marca().all(|h| h != bot));
    assert!(e.n.miembros_de(1).iter().all(|x| x.heroe != bot), "no es miembro");
    let (rey, plaza) = (e.rey, e.plaza);
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::AsignarCargoLocal { heroe: rey, asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, designado: bot }), rechazos::MERCENARIO_MARCADO);
    // El hecho lo oyen él y su comandante, no la Facción.
    let h = &mc::hechos(&e.n, "mercenarios.contratado")[0];
    assert_eq!((h.dato("comandante"), h.dato("mercenario"), h.dato("firmante"), h.dato("faccion")), (Some(cmd as i64), Some(bot as i64), Some(cmd as i64), None));
    assert_eq!((h.heroes.clone(), h.facciones.clone()), ({ let mut v = vec![bot, cmd]; v.sort(); v }, vec![]));
}

#[test]
fn el_jugador_paga_con_monedas_o_con_su_almacen_personal_y_nunca_con_el_almacen_ni_el_fondo_de_una_plaza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (con_monedas, con_almacen, cmd) = (e.comandante("monedas"), e.comandante("almacen"), e.comandante("carro"));
    let (a, b, c) = (e.bot("bot-a"), e.bot("bot-b"), e.bot("bot-c"));
    let por_oro = i64::from(e.n.estado().reglas.economia.contratos.monedas_por_oro);
    let pago = |heroe, mercenario, pagar_con| Comando::ContratarMercenario { heroe, mercenario, trabajo: Trabajo::ServicioPersonal, objetivo: Objetivo::Heroe(heroe), plazo: Some(1), residencia: None, pagar_con };
    let monedas = |n: &Nucleo, h: u64| n.heroe(h).unwrap().heroe.monedas;
    // En el campamento no hay almacén ni fondo de plaza que valga.
    for forma in [nucleo::PagarCon::AlmacenPlaza, nucleo::PagarCon::FondoPlaza] {
        assert_eq!(mc::rechazo(&mut e.n, "carro", pago(cmd, a, Some(forma))), rechazos::ORDEN_FORMA_INVALIDA, "{forma:?}");
    }
    // Con monedas: salen de él y no llegan al mercenario; el carro no se toca.
    let (suyas, del_bot, carro) = (monedas(&e.n, con_monedas), monedas(&e.n, a), mc::oro_del_carro(&e.n, con_monedas));
    mc::ok(&mut e.n, "monedas", pago(con_monedas, a, Some(nucleo::PagarCon::Monedas)));
    assert_eq!((suyas - monedas(&e.n, con_monedas), monedas(&e.n, a) - del_bot, mc::oro_del_carro(&e.n, con_monedas)), (UN_DIA / base::UNIDAD * por_oro, 0, carro));
    // Con el almacén personal, dentro de su campamento: entra y vuelve a salir con su oro.
    mc::ok(&mut e.n, "almacen", Comando::EntrarEnCampamento { campamento: 0, heroe: con_almacen });
    mc::ok(&mut e.n, "admin", Comando::DarAlmacenPersonal { heroe: con_almacen, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
    let antes = mc::oro_personal(&e.n, con_almacen);
    mc::ok(&mut e.n, "almacen", pago(con_almacen, b, Some(nucleo::PagarCon::AlmacenPersonal)));
    assert_eq!(antes - mc::oro_personal(&e.n, con_almacen), UN_DIA);
    // Sin `pagar_con`, el carro de su columna.
    let antes = mc::oro_del_carro(&e.n, cmd);
    mc::ok(&mut e.n, "carro", pago(cmd, c, None));
    assert_eq!(antes - mc::oro_del_carro(&e.n, cmd), UN_DIA);
    assert_eq!(e.n.sequito_de(cmd), vec![c]);
}

#[test]
fn los_plazos_son_los_de_la_tabla_con_la_tarifa_de_la_faccion_y_no_hay_permanente_personal() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    for (plazo, tarifa) in [(1, UN_DIA), (3, TRES_DIAS), (7, SIETE_DIAS)] {
        let (cmd, bot) = (e.comandante(&format!("cmd-{plazo}")), e.bot(&format!("bot-{plazo}")));
        let carro = mc::oro_del_carro(&e.n, cmd);
        assert!(e.personal(cmd, bot, Some(plazo)).aceptada(), "{plazo} días");
        assert_eq!(carro - mc::oro_del_carro(&e.n, cmd), tarifa, "{plazo} días");
        assert_eq!(mc::contrato(&e.n, bot).unwrap().vence, Some(e.n.ahora() + duracion(plazo)));
    }
    let (cmd, bot, plaza) = (e.comandante("cmd"), e.bot("bot-x"), e.plaza);
    // Ni sin plazo (el permanente) ni con un plazo que no es de la tabla; ni el trabajo permanente con él por objetivo.
    assert_eq!(e.personal_rechazado(cmd, bot, None), rechazos::MERCENARIO_PLAZO_INVALIDO);
    assert_eq!(e.personal_rechazado(cmd, bot, Some(2)), rechazos::MERCENARIO_PLAZO_INVALIDO);
    assert_eq!(mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::Permanente, Objetivo::Heroe(cmd), None, Some(plaza)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    // El objetivo es siempre él mismo; el servicio no reside en una plaza.
    let (otro, rey) = (e.comandante("otro"), e.rey);
    for objetivo in [Objetivo::Heroe(otro), Objetivo::Faccion(1), Objetivo::Plaza(plaza)] {
        assert_eq!(mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::ServicioPersonal, objetivo, Some(1), None), rechazos::MERCENARIO_OBJETIVO_INVALIDO, "{objetivo:?}");
    }
    assert_eq!(mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), Some(plaza)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    // Un trabajo de la Facción no admite al héroe como objetivo, ni siquiera al Rey.
    assert_eq!(mc::contratar_rechazado(&mut e.n, rey, bot, Trabajo::Acompanar, Objetivo::Heroe(rey), Some(1), None), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    // Y nada de lo rechazado lo sacó del tablón.
    assert!(mc::ofrecido(&e.n, bot) && e.n.sequito_de(cmd).is_empty());
}

#[test]
fn solo_un_jugador_contrata_un_sequito_y_un_bot_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let bot = e.bot("bot-1");
    // Con Facción y sin ella.
    let con = mc::firmante(&mut e.n, "bot-f", 1, 0, mc::ORO, Controlador::Bot);
    assert_eq!(e.personal_rechazado(con, bot, Some(1)), rechazos::MERCENARIO_SOLO_JUGADORES);
    let sin = mc::heroe_en(&mut e.n, "bot-s", 0, Controlador::Bot);
    mc::ok(&mut e.n, "admin", Comando::DarAlmacenPersonal { heroe: sin, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
    mc::salir_con_oro(&mut e.n, "bot-s", sin, 0, mc::ORO);
    assert_eq!(e.personal_rechazado(sin, bot, Some(1)), rechazos::MERCENARIO_SOLO_JUGADORES);
    assert!(mc::ofrecido(&e.n, bot));
}

#[test]
fn el_sequito_tiene_una_plaza_y_se_libera_al_acabar_el_contrato() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, primero) = e.con_sequito("cmd", 7);
    let segundo = e.bot("bot-2");
    assert_eq!(e.personal_rechazado(cmd, segundo, Some(1)), rechazos::MERCENARIO_SEQUITO_LLENO);
    // Otro comandante tiene su propia plaza: la del primero no le ocupa nada.
    let (otro, tercero) = (e.comandante("otro"), e.bot("bot-3"));
    assert!(e.personal(otro, tercero, Some(1)).aceptada());
    // Al despedirle queda libre.
    assert!(e.despedir(cmd, primero).aceptada());
    assert!(e.n.sequito_de(cmd).is_empty());
    assert!(e.personal(cmd, segundo, Some(1)).aceptada());
    assert_eq!(e.n.sequito_de(cmd), vec![segundo]);
}

// ───────────────────────────── 2. Sin Facción y cambiando de Facción ─────────────────────────────

#[test]
fn un_comandante_sin_faccion_contrata_y_su_mercenario_solo_le_acompana_sin_marca_ni_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot, plaza) = (e.sin_faccion("sin"), e.bot("bot-1"), e.plaza);
    assert!(e.personal(cmd, bot, Some(3)).aceptada());
    assert_eq!((e.faccion_de(cmd), e.faccion_de(bot), e.marca(bot)), (None, None, None), "ni marca ni Facción");
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd))));
    assert_eq!(e.n.sequito_de(cmd), vec![bot]);
    // No hay nada que guardar: ni la plaza de la Facción 1 ni la de otra. Ir a un punto, sí; acompañarle, lo de siempre.
    for objetivo in [Objetivo::Plaza(plaza), Objetivo::Plaza(e.ajena)] {
        assert_eq!(e.ordenar_rechazado(cmd, &[bot], TipoOrden::Guardar, objetivo), rechazos::MERCENARIO_OBJETIVO_INVALIDO, "{objetivo:?}");
    }
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    assert!(e.ordenar(cmd, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)).aceptada());
    assert_eq!(e.que_hace(bot), Some((TipoOrden::IrA, Objetivo::Punto(punto))));
    // Si funda o entra en una Facción, su mercenario recibe la marca de ella y le puede guardar sus cosas.
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: cmd, faccion: Some(1) });
    assert_eq!((e.faccion_de(bot), e.marca(bot)), (Some(1), Some(Marca::Sequito)));
    assert!(e.n.faccion(1).unwrap().sin_marca().all(|h| h != bot));
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)).aceptada());
    assert_eq!(mc::contrato(&e.n, bot).unwrap().orden.unwrap().puesto, None, "sin cargo ni rango");
}

#[test]
fn si_el_comandante_cambia_de_faccion_el_mercenario_le_sigue_con_su_contrato_y_sus_ordenes_de_guardar_caducan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    let (plaza, ajena) = (e.plaza, e.ajena);
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)).aceptada());
    let contrato = mc::contrato(&e.n, bot).unwrap();
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Guardar, Objetivo::Plaza(plaza))));

    // A la Facción 2: la marca se muda con él, el contrato sigue y la orden de guardar la plaza de la Facción 1 caduca; vuelve la inicial.
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: cmd, faccion: Some(2) });
    assert_eq!((e.faccion_de(cmd), e.faccion_de(bot), e.marca(bot)), (Some(2), Some(2), Some(Marca::Sequito)));
    assert!(e.n.faccion(1).unwrap().ciudadanos.iter().all(|&h| h != bot) && e.n.faccion(2).unwrap().sin_marca().all(|h| h != bot));
    let c = mc::contrato(&e.n, bot).expect("el contrato sigue");
    assert_eq!((c.contratante, c.vence, c.firmado_en), (contrato.contratante, contrato.vence, contrato.firmado_en));
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd))));
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0])), (1, "objetivo"));
    assert!(h[0].heroes.contains(&bot) && h[0].heroes.contains(&cmd));
    // Ya puede guardar lo de su nueva Facción, y lo de la vieja no.
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(ajena)).aceptada());
    assert_eq!(e.ordenar_rechazado(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);

    // Si se queda sin Facción, el mercenario se queda sin marca ni Facción y la orden de guardar caduca otra vez.
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: cmd, faccion: None });
    assert_eq!((e.faccion_de(cmd), e.faccion_de(bot), e.marca(bot)), (None, None, None));
    assert!(mc::contrato(&e.n, bot).is_some());
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd))));
    assert_eq!(mc::hechos(&e.n, "mercenarios.orden_caducada").len(), 2);
}

// ───────────────────────────── 3. Solo manda el comandante ─────────────────────────────

#[test]
fn ningun_cargo_ordena_despide_muda_ni_prorroga_al_del_sequito_y_el_comandante_si() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let (rey, plaza) = (e.rey, e.plaza);
    // Un Gobernador de la plaza y el Rey: ninguno tiene contrato con él.
    let gob = e.comandante("gob");
    mc::con_cargo(&mut e.n, "rey", rey, plaza, asentamiento::Cargo::Gobernador, gob);
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    let antes = e.que_hace(bot);
    for quien in [rey, gob] {
        assert_eq!(e.ordenar_rechazado(quien, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)), rechazos::MERCENARIO_SIN_CONTRATO);
        assert_eq!(e.ordenar_rechazado(quien, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)), rechazos::MERCENARIO_SIN_CONTRATO);
        let cuenta = e.cuenta(quien);
        assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::DespedirMercenario { heroe: quien, mercenario: bot }), rechazos::MERCENARIO_SIN_CONTRATO);
        assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::MudarMercenario { heroe: quien, mercenario: bot, plaza }), rechazos::MERCENARIO_SIN_CONTRATO);
        assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ProrrogarContrato { heroe: quien, mercenario: bot, plazo: 1, pagar_con: None }), rechazos::MERCENARIO_SIN_CONTRATO);
    }
    assert_eq!(e.que_hace(bot), antes);
    // Un ordenante mezclado con uno de la Facción tampoco: no entra ninguna.
    let de_la_faccion = e.bot("bot-f");
    assert!(mc::contratar(&mut e.n, rey, de_la_faccion, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada());
    assert_eq!(e.ordenar_rechazado(rey, &[de_la_faccion, bot], TipoOrden::IrA, Objetivo::Punto(punto)), rechazos::MERCENARIO_SIN_CONTRATO);
    // El comandante, sin cargo, sí; y a los de la Facción no les ordena.
    assert!(e.ordenar(cmd, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)).aceptada());
    assert_eq!(e.ordenar_rechazado(cmd, &[de_la_faccion], TipoOrden::IrA, Objetivo::Punto(punto)), rechazos::MERCENARIO_SIN_ALCANCE, "sin cargo, no alcanza a los de la Facción");
    // Prorroga en persona: en el campamento base o con su columna junto a la del mercenario.
    let vence = mc::contrato(&e.n, bot).unwrap().vence.unwrap();
    mc::ok(&mut e.n, "cmd", Comando::ProrrogarContrato { heroe: cmd, mercenario: bot, plazo: 7, pagar_con: None });
    assert_eq!(mc::contrato(&e.n, bot).unwrap().vence, Some(vence + duracion(7)));
    let h = &mc::hechos(&e.n, "mercenarios.prorrogado")[0];
    assert_eq!((h.dato("comandante"), h.dato("faccion")), (Some(cmd as i64), None));
}

#[test]
fn el_comandante_da_al_mercenario_acompanar_guardar_de_su_faccion_e_ir_a_y_no_atacar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    let (plaza, ajena, otro) = (e.plaza, e.ajena, e.comandante("otro"));
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    // Acompañar es la inicial y se repite sin cambios; acompañar a otro no vale.
    mc::sin_cambios(&mut e.n, "cmd", Comando::OrdenarMercenario { heroe: cmd, mercenarios: vec![bot], tipo: TipoOrden::Unirse, objetivo: Objetivo::Heroe(cmd) });
    assert_eq!(e.ordenar_rechazado(cmd, &[bot], TipoOrden::Unirse, Objetivo::Heroe(otro)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    // Guardar lo de su Facción, sin cargo, sin rango; lo de otra no. Dar otra orden la sustituye siempre.
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)).aceptada());
    let o = mc::contrato(&e.n, bot).unwrap().orden.unwrap();
    assert_eq!((o.tipo, o.objetivo, o.dada_por, o.puesto, o.vence), (TipoOrden::Guardar, Objetivo::Plaza(plaza), cmd, None, None));
    assert_eq!(e.ordenar_rechazado(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(ajena)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    let h = mc::hechos(&e.n, "mercenarios.ordenado");
    assert_eq!(h.len(), 1);
    assert!(h[0].heroes.contains(&bot) && h[0].heroes.contains(&cmd) && h[0].facciones.is_empty(), "lo oyen él y su comandante, no la Facción");
    // Ir a un punto caduca con su plazo, como siempre, y vuelve la inicial.
    assert!(e.ordenar(cmd, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)).aceptada());
    let plazo = e.n.estado().reglas.economia.contratos.plazo_orden;
    e.n.avanzar_hasta(e.n.ahora() + plazo + MIN);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd))));
    // Atacar no es del Séquito: ni a bandidos, ni a una plaza en guerra, ni a un ejército.
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    for objetivo in [Objetivo::Plaza(ajena), Objetivo::Bandidos(1)] {
        let codigo = e.ordenar_rechazado(cmd, &[bot], TipoOrden::Atacar, objetivo);
        assert!(codigo == rechazos::MERCENARIO_ORDEN_FUERA_DE_CONTRATO || codigo == rechazos::MERCENARIO_OBJETIVO_INVALIDO, "{objetivo:?}: {codigo}");
    }
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd))));
}

// ───────────────────────────── 4. El fin, la espera y la valoración ─────────────────────────────

#[test]
fn despedir_abre_la_espera_solo_para_su_comandante_y_valorar_es_suyo_durante_72_horas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    let (rey, plaza) = (e.rey, e.plaza);
    let t = e.n.ahora();
    assert!(e.despedir(cmd, bot).aceptada());
    libre(&e, bot);
    assert!(e.n.sequito_de(cmd).is_empty());
    let (espera, valoracion) = (e.n.estado().reglas.economia.contratos.espera_recontrato, e.n.estado().reglas.economia.contratos.valoracion);
    assert_eq!(espera, 72 * 60 * MIN);
    assert_eq!(e.n.estado().contratos.esperas.get(&(bot, Contratante::Heroe(cmd))), Some(&(t + espera)));
    assert!(e.n.estado().contratos.esperas.get(&(bot, Contratante::Faccion(1))).is_none());
    // El hecho lo oyen el mercenario y su comandante, no la Facción.
    let fin = &mc::hechos(&e.n, "mercenarios.terminado")[0];
    assert_eq!((motivo(fin), fin.dato("comandante"), fin.dato("faccion")), ("despido", Some(cmd as i64), None));
    assert!(fin.heroes.contains(&bot) && fin.heroes.contains(&cmd) && fin.facciones.is_empty());

    // Él no lo recontrata hasta que pasan las 72 h (de vuelta en el tablón: lo ofrece quien lo lleva); otro comandante o la Facción, enseguida.
    mc::ok(&mut e.n, "bot-cmd", Comando::OfrecerseComoMercenario { heroe: bot });
    assert_eq!(e.personal_rechazado(cmd, bot, Some(1)), rechazos::MERCENARIO_RECONTRATO_EN_ESPERA);
    let otro = e.comandante("otro");
    assert!(e.personal(otro, bot, Some(1)).aceptada(), "otro comandante lo contrata enseguida");
    assert!(e.despedir(otro, bot).aceptada());
    mc::ok(&mut e.n, "bot-cmd", Comando::OfrecerseComoMercenario { heroe: bot });
    assert!(mc::contratar(&mut e.n, rey, bot, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None).aceptada(), "la espera es por contratante: la Facción no la tiene");
    assert!(e.despedir(rey, bot).aceptada());
    mc::ok(&mut e.n, "bot-cmd", Comando::OfrecerseComoMercenario { heroe: bot });
    e.n.avanzar_hasta(t + espera);
    assert!(e.personal(cmd, bot, Some(1)).aceptada(), "pasadas las 72 h, sí");

    // Valoración: el comandante, una sola vez y dentro de las 72 h; ni la Facción ni otro.
    let (cmd2, bot2) = e.con_sequito("cmd2", 1);
    e.n.avanzar_hasta(mc::contrato(&e.n, bot2).unwrap().vence.unwrap());
    // Vence el plazo: se queda retenido, y al acabar la retención el contrato termina por plazo.
    e.n.avanzar_hasta(mc::contrato(&e.n, bot2).unwrap().retenido_hasta.expect("retenido"));
    libre(&e, bot2);
    assert_eq!(mc::hechos(&e.n, "mercenarios.terminado").iter().filter(|h| motivo(h) == "plazo" && h.dato("comandante") == Some(cmd2 as i64)).count(), 1);
    let t_fin = e.n.ahora();
    assert_eq!(e.n.estado().contratos.terminados[&(bot2, Contratante::Heroe(cmd2))].valorable_hasta, t_fin + valoracion);
    for quien in [rey, otro] {
        let cuenta = e.cuenta(quien);
        assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ValorarMercenario { heroe: quien, mercenario: bot2, buena: true }), rechazos::MERCENARIO_SIN_VALORACION);
    }
    mc::ok(&mut e.n, "cmd2", Comando::ValorarMercenario { heroe: cmd2, mercenario: bot2, buena: true });
    let h = mc::hechos(&e.n, "mercenarios.valorado");
    assert_eq!((h.len(), h[0].dato("comandante"), h[0].dato("faccion")), (1, Some(cmd2 as i64), None));
    assert_eq!(mc::rechazo(&mut e.n, "cmd2", Comando::ValorarMercenario { heroe: cmd2, mercenario: bot2, buena: true }), rechazos::MERCENARIO_SIN_VALORACION, "una sola vez");
    // Fuera de las 72 h ya no.
    let (cmd3, bot3) = e.con_sequito("cmd3", 1);
    e.n.avanzar_hasta(mc::contrato(&e.n, bot3).unwrap().vence.unwrap());
    e.n.avanzar_hasta(mc::contrato(&e.n, bot3).unwrap().retenido_hasta.expect("retenido"));
    e.n.avanzar_hasta(e.n.ahora() + valoracion);
    assert_eq!(mc::rechazo(&mut e.n, "cmd3", Comando::ValorarMercenario { heroe: cmd3, mercenario: bot3, buena: true }), rechazos::MERCENARIO_SIN_VALORACION);
}

// ───────────────────────────── 5. Con la Facción: plazas, almacenes y mapa ─────────────────────────────

/// La columna del héroe marcha a `destino` y llega.
fn andar(n: &mut Nucleo, cuenta: &str, heroe: u64, destino: Punto) {
    let ejercito = n.estado().ejercito_de_heroe(heroe).expect("va en una columna");
    mc::ok(n, cuenta, Comando::MarcharA { ejercito, destino });
    let fin: Instante = n.ejercito(ejercito).expect("la columna existe").plan.fin().expect("marcha");
    n.avanzar_hasta(fin + 1_000);
}

#[test]
fn el_mercenario_del_sequito_entra_en_las_plazas_de_la_faccion_de_su_comandante_y_no_usa_su_almacen() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot, plaza) = {
        let (cmd, bot) = e.con_sequito("cmd", 7);
        (cmd, bot, e.plaza)
    };
    let puerta = e.n.estado().asentamientos[&plaza].posicion;
    // Sale de su campamento y va a la puerta de la plaza de la Facción 1, a cuyo bando pertenece como subordinado: entra y se queda dentro.
    mc::salir_con_oro(&mut e.n, "bot-cmd", bot, 0, 0);
    let suya = e.n.estado().ejercito_de_heroe(bot).expect("sale en su columna");
    assert_eq!(e.n.ejercito(suya).unwrap().columna.faccion, Some(1));
    andar(&mut e.n, "bot-cmd", bot, puerta);
    mc::ok(&mut e.n, "bot-cmd", Comando::EntrarEnAsentamiento { asentamiento: plaza, heroe: bot });
    assert_eq!(e.n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(plaza as u32));

    // Pero ni recluta, ni carga, ni deja, ni reposta del almacén de la plaza: reclutar y reponer es en su campamento.
    let tropa = Tropa::MiliciaLanceros;
    for c in [
        Comando::ReclutarTropa { asentamiento: plaza, heroe: bot, tropa },
        Comando::CargarDePlaza { heroe: bot, asentamiento: plaza, recurso: asentamiento::Recurso::Trigo, cantidad: 1_000 },
        Comando::DejarEnPlaza { heroe: bot, asentamiento: plaza, recurso: asentamiento::Recurso::Trigo, cantidad: 1_000 },
        Comando::Repostar { heroe: bot, asentamiento: plaza },
    ] {
        assert_eq!(mc::rechazo(&mut e.n, "bot-cmd", c.clone()), rechazos::MERCENARIO_PROHIBIDO, "{c:?}");
    }
    // Y como a cualquier marcado: ni Facción propia ni cambiar de residencia.
    assert_eq!(mc::rechazo(&mut e.n, "bot-cmd", Comando::CrearFaccion { heroe: bot, nombre: "Mia".into(), sigilo: None }), rechazos::MERCENARIO_PROHIBIDO);
    assert_eq!(mc::rechazo(&mut e.n, "bot-cmd", Comando::DejarResidencia { heroe: bot }), rechazos::MERCENARIO_PROHIBIDO);
    // Su comandante, que es de la Facción, sí usa el almacén (la prohibición es del subordinado).
    let r = mc::dar(&mut e.n, "cmd", Comando::Repostar { heroe: cmd, asentamiento: plaza });
    assert!(!matches!(r.resultado, nucleo::Resultado::Rechazada { codigo: rechazos::MERCENARIO_PROHIBIDO, .. }), "{r:?}");
}

#[test]
fn lo_que_ve_el_mercenario_del_sequito_es_suyo_y_no_alimenta_la_memoria_de_mapa_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    let puerta = campamento(&m.0, 0);
    let lejos = comun::real::en_tierra(&m.0, puerta, 90_000, 0);
    let sabe = |n: &Nucleo, f: u32, p: Punto| n.estado().memoria.exploracion.get(&f).is_some_and(|x| x.explorado_en(p));
    let suya = |n: &Nucleo, h: u64, p: Punto| n.estado().memoria.personal.get(&h).is_some_and(|x| x.explorado_en(p));
    mc::salir_con_oro(&mut e.n, "bot-cmd", bot, 0, 0);
    assert!(!suya(&e.n, bot, lejos));
    andar(&mut e.n, "bot-cmd", bot, lejos);
    assert!(suya(&e.n, bot, lejos), "lo que ve es suyo");
    assert!(!sabe(&e.n, 1, lejos), "y no de la Facción de su comandante");
    // Su comandante, en cambio, sí le da a su Facción lo que ve.
    andar(&mut e.n, "cmd", cmd, lejos);
    assert!(sabe(&e.n, 1, lejos));
}

// ───────────────────────────── 6. Columna común y batalla ─────────────────────────────

/// Un mensaje del servidor de batalla: se acepta.
fn del_servidor(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) {
    let r = n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando));
    assert!(r.aceptada(), "{r:?}");
}

/// Juega la batalla `batalla` sin humanos y la cierra un minuto después, con la victoria del atacante y sin bajas.
fn cerrar_batalla(n: &mut Nucleo, batalla: u64) {
    let t = n.ahora() + MIN;
    let revision = n.batalla(batalla).unwrap().ticket.revision;
    let instancia = Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() };
    let asignacion = Asignacion { intento: "a1".into(), servidor: "ignorado: lo pone el actor".into(), revision, instancia, tokens: vec![] };
    del_servidor(n, t, "asignacion", Comando::RegistrarAsignacion { batalla, asignacion });
    del_servidor(n, t, "inicio", Comando::ConfirmarInicio { batalla, intento: "a1".into(), revision });
    let b = n.batalla(batalla).unwrap();
    let por_escuadra = b.escuadras_de().map(|e| ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos, muertos: 0 }).collect();
    let por_heroe = b.heroes_que_combaten().map(|h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect();
    let resultado = ResultadoDeBatalla {
        resultado_id: format!("res-{batalla}"),
        revision,
        intento: "a1".into(),
        inicio: 1_000,
        fin: 61_000,
        ganador: Lado::Atacante,
        razon: Razon::ObjetivosCapturados,
        objetivos: vec![("bandera".into(), Some(Lado::Atacante))],
        por_escuadra,
        por_heroe,
        version_servidor: "v1".into(),
        carros_perdidos: vec![],
    };
    del_servidor(n, t, "resultado", Comando::AplicarResultado { batalla, resultado });
}

#[test]
fn comandante_y_mercenario_viajan_en_una_columna_comun_y_con_el_comandante_herido_combate_solo_el_sano() {
    let m = con_mundo!();
    let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let (cmd, bot) = e.con_sequito("cmd", 1);
    // El comandante sale al mando de un ejército que acepta a todos, con tropa; el mercenario, con la suya en una columna personal, y se une con la orden de acompañarle.
    let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    mc::ok(&mut e.n, "cmd", Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    let de_cmd = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
    let del_bot = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
    // Sin la orden de acompañarle (con otra), no se une a su columna.
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    mc::ok(&mut e.n, "cmd", Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![de_cmd], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    let columna = e.n.heroe(cmd).unwrap().columna.unwrap();
    mc::ok(&mut e.n, "bot-cmd", Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![del_bot], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    assert!(e.ordenar(cmd, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)).aceptada());
    assert_eq!(mc::rechazo(&mut e.n, "bot-cmd", Comando::UnirseEnCampo { heroe: bot, ejercito: columna }), rechazos::MERCENARIO_SIN_ORDEN);
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Unirse, Objetivo::Heroe(cmd)).aceptada());
    mc::ok(&mut e.n, "bot-cmd", Comando::UnirseEnCampo { heroe: bot, ejercito: columna });
    let va: Vec<u64> = e.n.ejercito(columna).unwrap().columna.participantes.iter().map(|p| p.heroe).collect();
    assert_eq!(va, vec![cmd, bot], "una columna normal: víveres y carro comunes");
    assert_eq!(e.n.ejercito(columna).unwrap().columna.faccion, Some(1));

    // Casi al final del plazo se alejan del campamento y el comandante queda herido: un ejército de la Facción 2 los ataca y combaten los sanos.
    e.n.avanzar_hasta(mc::contrato(&e.n, bot).unwrap().vence.unwrap() - 11 * MIN);
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(&mut e.n, "cmd", Comando::MarcharA { ejercito: columna, destino: lejos });
    let t = e.n.ahora();
    let atacante = e.n.crear_ejercito(t, "otro", 2, Punto::new(lejos.x + 1_000, lejos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades });
    e.n.avanzar_hasta(t + 10 * MIN);
    mc::ok(&mut e.n, "admin", Comando::HerirHeroe { heroe: cmd });
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
    let batalla = e.n.batallas().next().expect("se abrió una batalla").id;
    let combaten: Vec<u64> = e.n.batalla(batalla).unwrap().heroes_que_combaten().collect();
    assert!(combaten.contains(&bot) && !combaten.contains(&cmd), "{combaten:?}: los sanos entran y el comandante herido no");

    // El plazo vence en mitad de la batalla: el contrato personal sigue retenido, sin acabar, y al acabar la batalla también; acaba al pasar la retención.
    e.n.avanzar_hasta(mc::contrato(&e.n, bot).unwrap().vence.unwrap() + 1_000);
    let hasta = mc::contrato(&e.n, bot).unwrap().retenido_hasta.expect("retenido");
    assert_eq!(mc::contrato(&e.n, bot).map(|c| c.fin_aplazado), Some(None));
    assert_eq!((e.marca(bot), e.n.sequito_de(cmd)), (Some(Marca::Sequito), vec![bot]));
    cerrar_batalla(&mut e.n, batalla);
    assert!(mc::contrato(&e.n, bot).is_some());
    e.n.avanzar_hasta(hasta);
    libre(&e, bot);
    assert!(e.n.sequito_de(cmd).is_empty());
    assert_eq!(mc::hechos(&e.n, "mercenarios.terminado").iter().map(motivo).collect::<Vec<_>>(), vec!["plazo"]);
}

#[test]
fn un_comandante_sin_faccion_y_su_mercenario_viajan_en_una_columna_con_lo_comun_y_atacan_juntos_a_los_bandidos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = (e.sin_faccion("sin"), e.bot("bot-sin"));
    assert!(e.personal(cmd, bot, Some(3)).aceptada());
    let reglas = militar::Reglas::cargar();
    let (lanceros, arqueros) = (Tropa::MiliciaLanceros, Tropa::ArquerosCompuesto);
    mc::ok(&mut e.n, "sin", Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    let de_cmd = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: lanceros, cantidad: reglas.tropas.tropa(lanceros).unidades }).creadas[0];
    let del_bot = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: arqueros, cantidad: reglas.tropas.tropa(arqueros).unidades }).creadas[0];
    mc::ok(&mut e.n, "sin", Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![de_cmd], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    mc::ok(&mut e.n, "bot-sin", Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![del_bot], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    let (columna, del_mercenario) = (e.n.heroe(cmd).unwrap().columna.unwrap(), e.n.heroe(bot).unwrap().columna.unwrap());
    let (v_cmd, v_bot) = (e.n.velocidad_de_ejercito(columna).unwrap(), e.n.velocidad_de_ejercito(del_mercenario).unwrap());
    let antes = |n: &Nucleo, c: u64| {
        let col = &n.ejercito(c).unwrap().columna;
        (col.viveres.valor_en(n.ahora()), col.carga.get(&asentamiento::Recurso::Oro).copied().unwrap_or(0))
    };
    let (viveres, oro) = (antes(&e.n, columna), antes(&e.n, del_mercenario));
    assert_ne!(v_cmd, v_bot, "dos velocidades distintas para ver cuál manda");

    // Quien no es su mercenario no entra en la columna de un comandante sin Facción: sin Facción no hay compañeros, salvo el Séquito.
    let libre = mc::heroe_en(&mut e.n, "libre", 0, Controlador::Humano);
    let del_libre = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: libre, tropa: lanceros, cantidad: reglas.tropas.tropa(lanceros).unidades }).creadas[0];
    mc::ok(&mut e.n, "libre", Comando::SalirDelCampamento { campamento: 0, heroe: libre, escuadras: vec![del_libre], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    assert_eq!(mc::rechazo(&mut e.n, "libre", Comando::UnirseEnCampo { heroe: libre, ejercito: columna }), rechazos::COLUMNA_OTRA_FACCION);
    // Y el mercenario solo entra con la orden de acompañarle (la inicial; con otra, no).
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    assert!(e.ordenar(cmd, &[bot], TipoOrden::IrA, Objetivo::Punto(punto)).aceptada());
    assert_eq!(mc::rechazo(&mut e.n, "bot-sin", Comando::UnirseEnCampo { heroe: bot, ejercito: columna }), rechazos::MERCENARIO_SIN_ORDEN);
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Unirse, Objetivo::Heroe(cmd)).aceptada());
    mc::ok(&mut e.n, "bot-sin", Comando::UnirseEnCampo { heroe: bot, ejercito: columna });

    let c = &e.n.ejercito(columna).unwrap().columna;
    assert_eq!((c.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), c.faccion), (vec![cmd, bot], None));
    assert_eq!(antes(&e.n, columna), (viveres.0 + oro.0, viveres.1 + oro.1), "los víveres y el carro son comunes");
    assert_eq!(e.n.velocidad_de_ejercito(columna), Some(v_cmd.min(v_bot)), "la del más lento");

    // Combaten juntos: un campamento de bandidos al lado, que cae, y el botín de monedas es de los dos.
    let (monedas_cmd, monedas_bot) = (e.n.heroe(cmd).unwrap().heroe.monedas, e.n.heroe(bot).unwrap().heroe.monedas);
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    mc::ok(&mut e.n, "sin", Comando::MarcharA { ejercito: columna, destino: lejos });
    e.n.avanzar_hasta(e.n.ahora() + 120 * MIN);
    let aqui = e.n.ejercito(columna).unwrap().posicion_en(e.n.ahora());
    let b = mc::ok(&mut e.n, "admin", Comando::ColocarBandidos { posicion: Punto::new(aqui.x + 1_000, aqui.y), nivel: 1 }).creadas[0];
    mc::ok(&mut e.n, "sin", Comando::Atacar { heroe: cmd, objetivo: ObjetivoAtaque::Campamento(b), declara_guerra: false });
    assert!(e.n.campamento_de_bandidos(b).is_none(), "el campamento cae");
    assert!(e.n.heroe(cmd).unwrap().heroe.monedas > monedas_cmd && e.n.heroe(bot).unwrap().heroe.monedas > monedas_bot, "los dos combatieron");
}

/// Comandante y mercenario salen del campamento 0 y el mercenario se une a la columna del comandante, que acepta a todos: devuelve su id.
fn salen_juntos(e: &mut E, cmd: u64, bot: u64) -> u64 {
    let (cuenta, de_bot) = (e.cuenta(cmd), e.cuenta(bot));
    let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    mc::ok(&mut e.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    let de_cmd = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: cmd, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
    let del_bot = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
    mc::ok(&mut e.n, &cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![de_cmd], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    mc::ok(&mut e.n, &de_bot, Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![del_bot], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    let columna = e.n.heroe(cmd).unwrap().columna.unwrap();
    mc::ok(&mut e.n, &de_bot, Comando::UnirseEnCampo { heroe: bot, ejercito: columna });
    columna
}

#[test]
fn el_del_sequito_no_saca_ni_mete_en_los_almacenes_de_la_faccion_ni_en_los_de_sus_pueblos_y_avanzadas_y_su_comandante_si() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let columna = salen_juntos(&mut e, cmd, bot);
    let (plaza, trigo, mil) = (e.plaza, asentamiento::Recurso::Trigo, 1_000);
    let ordenes = [
        Comando::CargarDePlaza { heroe: bot, asentamiento: plaza, recurso: trigo, cantidad: mil },
        Comando::DejarEnPlaza { heroe: bot, asentamiento: plaza, recurso: trigo, cantidad: mil },
        Comando::Repostar { heroe: bot, asentamiento: plaza },
        Comando::CargarDePueblo { heroe: bot, pueblo: 9_999, recurso: trigo, cantidad: mil },
        Comando::DejarEnPueblo { heroe: bot, pueblo: 9_999, recurso: trigo, cantidad: mil },
        Comando::RepostarEnAvanzada { heroe: bot, avanzada: 9_999 },
        Comando::CargarCaravana { ejercito: columna, caravana: 9_999, asentamiento: plaza, recurso: trigo, cantidad: mil },
        Comando::DepositarEnAvanzada { ejercito: columna, avanzada: 9_999, recurso: trigo, cantidad: mil },
    ];
    let de_bot = e.cuenta(bot);
    for o in ordenes {
        assert_eq!(mc::rechazo(&mut e.n, &de_bot, o.clone()), rechazos::MERCENARIO_PROHIBIDO, "{o:?}");
    }
    // Lo mismo, de quien no es del Séquito: lo que falla es que no existen (el pueblo, la avanzada), no que se lo prohíban.
    for o in [
        Comando::CargarDePueblo { heroe: cmd, pueblo: 9_999, recurso: trigo, cantidad: mil },
        Comando::DejarEnPueblo { heroe: cmd, pueblo: 9_999, recurso: trigo, cantidad: mil },
        Comando::RepostarEnAvanzada { heroe: cmd, avanzada: 9_999 },
        Comando::CargarCaravana { ejercito: columna, caravana: 9_999, asentamiento: plaza, recurso: trigo, cantidad: mil },
        Comando::DepositarEnAvanzada { ejercito: columna, avanzada: 9_999, recurso: trigo, cantidad: mil },
    ] {
        assert_ne!(mc::rechazo(&mut e.n, "cmd", o.clone()), rechazos::MERCENARIO_PROHIBIDO, "{o:?}");
    }
}

#[test]
fn si_el_comandante_deja_de_ser_jugador_su_sequito_acaba_como_si_venciera_sin_espera() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: cmd, controlador: Controlador::Bot });
    libre(&e, bot);
    assert!(e.n.sequito_de(cmd).is_empty());
    assert_eq!(mc::hechos(&e.n, "mercenarios.terminado").iter().map(motivo).collect::<Vec<_>>(), vec!["plazo"]);
    // Sin espera de recontrato: si vuelve a ser jugador y el bot se ofrece de nuevo, lo contrata en el acto.
    mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: cmd, controlador: Controlador::Humano });
    mc::ok(&mut e.n, "bot-cmd", Comando::OfrecerseComoMercenario { heroe: bot });
    assert!(e.personal(cmd, bot, Some(1)).aceptada());
}

const CATALOGO: &str = r#"{
  "asentamiento": [
    {"id":"I1","duracion":"dia","tipo":"individual","limiteSemanal":3,"condiciones":{"salidas":1},"participacion":1,"recompensas":[{"tipo":"xp","cantidad":1}],"titulo":"t","texto":"t","explicacion":"e"}
  ],
  "faccion": [
    {"id":"FG","duracion":"semana","tipo":"grupal","condiciones":{"salidas":9},"xp":1,"titulo":"t","texto":"t","explicacion":"e"}
  ]
}"#;

#[test]
fn el_del_sequito_no_cuenta_en_las_misiones_colectivas_de_la_faccion_de_su_comandante() {
    let m = con_mundo!();
    let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.economia.recurrentes = std::sync::Arc::new(nucleo::recurrentes::Catalogo::desde_texto(CATALOGO, &[], &r.economia.militar).unwrap())));
    let (cmd, bot) = e.con_sequito("cmd", 3);
    salen_juntos(&mut e, cmd, bot);
    let Some(nucleo::recurrentes::Progreso::Grupal { aportes, .. }) = e.n.tablon_de(nucleo::misiones::Dueno::Faccion(1)).unwrap().misiones.iter().find(|m| m.def.id == "FG").map(|m| m.progreso.clone()) else { panic!("la grupal de la Facción") };
    assert!(aportes.contains_key(&cmd) && !aportes.contains_key(&bot), "{aportes:?}: sale el comandante y cuenta; sale su mercenario y no");
}

#[test]
fn lo_publico_dice_sequito_aunque_el_comandante_no_tenga_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = (e.sin_faccion("sin"), e.bot("bot-sin"));
    assert!(e.personal(cmd, bot, Some(3)).aceptada());
    assert_eq!((e.marca(bot), vista::heroe_publico(&e.n, bot).contratado.as_deref()), (None, Some("sequito")), "sale del contrato, no de la marca");
    assert_eq!(vista::heroe_publico(&e.n, cmd).contratado, None, "el comandante no es mercenario");
}

#[tokio::test]
async fn la_sesion_del_del_sequito_abre_su_heroe_y_no_la_faccion_de_su_comandante() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let w = comun::sesion::arrancar_con(e.n).await;
    let mut abiertos = Vec::new();
    for cuenta in ["cmd", "bot-cmd"] {
        let (c, b, _) = w.conectar(servidor::prueba::hola(&format!("ok:{cuenta}"), contrato::v1::TipoCliente::ClienteBot)).await;
        abiertos.push(b.ambitos.iter().map(|a| contrato::almacen::clave_de_ambito(&a.ambito)).collect::<Vec<_>>());
        c.cerrar().await;
    }
    let faccion = "FACCION:";
    assert!(abiertos[0].iter().any(|k| k.starts_with(faccion)), "el comandante sí recibe la suya: {:?}", abiertos[0]);
    assert!(abiertos[1].iter().all(|k| !k.starts_with(faccion)) && abiertos[1].contains(&format!("HEROE:{}", ids::heroe(bot))), "{:?} ({cmd})", abiertos[1]);
    w.parar().await;
}

// ───────────────────────────── 7. Lo que se ve y la foto ─────────────────────────────

fn su_heroe(n: &Nucleo, quien: u64, id: u64) -> pb::Heroe {
    match propios::proyectar(n, Espectador::Heroe(Some(quien)), Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn el_comandante_ve_su_sequito_el_mercenario_ve_a_su_comandante_y_la_faccion_no_ve_el_contrato() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 3);
    let plaza = e.plaza;
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)).aceptada());
    let vence = mc::contrato(&e.n, bot).unwrap().vence;

    // El comandante: quién, hasta cuándo y qué orden lleva.
    let h = su_heroe(&e.n, cmd, cmd);
    assert_eq!(h.sequito.len(), 1);
    let c = &h.sequito[0];
    assert_eq!((c.mercenario_id.as_str(), c.trabajo.as_str(), c.comandante_id.as_deref(), c.faccion_id.as_str(), c.vence_en_ms, c.puesto_firma.as_str()), (ids::heroe(bot).as_str(), "servicio_personal", Some(ids::heroe(cmd).as_str()), "", vence, ""));
    let o = c.orden.as_ref().expect("su orden");
    assert_eq!((o.tipo.as_str(), o.puesto.as_deref(), o.dada_por_id.as_str()), ("guardar", None, ids::heroe(cmd).as_str()));
    // El mercenario: su contrato con el comandante, el objetivo que es un héroe y, sin Séquito propio, nada más.
    let h = su_heroe(&e.n, bot, bot);
    let c = h.contrato.expect("su contrato");
    assert_eq!(c.comandante_id.as_deref(), Some(ids::heroe(cmd).as_str()));
    assert_eq!(c.objetivo.and_then(|o| o.tipo), Some(pb::objetivo_mercenario::Tipo::HeroeId(ids::heroe(cmd))));
    assert!(h.sequito.is_empty());
    // El público ve la marca, no el contrato; y la Facción no lo lista ni lo cuenta como miembro.
    assert_eq!(vista::heroe_publico(&e.n, bot).contratado.as_deref(), Some("sequito"));
    assert!(vista::heroe_publico(&e.n, bot).contrato.is_none() && vista::heroe_publico(&e.n, bot).sequito.is_empty());
    assert!(interior::asentamiento(&e.n, e.plaza).unwrap().contratos.is_empty(), "el Séquito no es de ninguna plaza");
    let f = propios::faccion(&e.n, 1);
    assert!(f.miembros.iter().all(|x| x.heroe_id != ids::heroe(bot)));
    let rey = e.rey;
    assert!(su_heroe(&e.n, rey, rey).sequito.is_empty(), "cada uno ve el suyo");
}

#[test]
fn el_sequito_vivo_da_la_vuelta_por_la_foto_y_conserva_marca_orden_y_espera() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd", 7);
    let plaza = e.plaza;
    assert!(e.ordenar(cmd, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)).aceptada());
    let (otro, despedido) = (e.sin_faccion("sin"), e.bot("bot-2"));
    assert!(e.personal(otro, despedido, Some(1)).aceptada());
    assert!(e.despedir(otro, despedido).aceptada());

    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], b"BAN73");
    let reglas = e.n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&bytes, &reglas, e.n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.contratos, e.n.estado().contratos);
    assert_eq!(vuelta.politica.facciones.marca_de(bot), Some(Marca::Sequito));
    assert_eq!(vuelta.serializar(), bytes);
    let c = &vuelta.contratos.contratos[&bot];
    assert_eq!((c.contratante, c.puesto_firma, c.orden.map(|o| (o.tipo, o.puesto))), (Contratante::Heroe(cmd), None, Some((TipoOrden::Guardar, None))));
    assert!(vuelta.contratos.esperas.contains_key(&(despedido, Contratante::Heroe(otro))) && vuelta.contratos.terminados.contains_key(&(despedido, Contratante::Heroe(otro))));
}

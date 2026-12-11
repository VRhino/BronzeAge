//! La cesión de un permanente del pool al Séquito de un ciudadano (entrada 82; Mercenarios_Por_Contrato §6.7): quién propone y a quién, la propuesta de 48 h,
//! aceptar (gratis, con plaza libre, cancela las órdenes, se aplaza en batalla) o rechazar, quién manda al cedido, revocar y devolver sin espera, el comandante que deja la Facción, el cambio de Rey,
//! el fin del contrato permanente, lo que ven los miembros y la foto. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use base::{Instante, Punto, MS_POR_MINUTO};
use combate::ciclo::{Asignacion, Instancia};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use comun::mercenarios as mc;
use comun::real::{campamento, fundar, pisable, sitio_rico, M};
use mercenarios::{Contratante, Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::ids;
use nucleo::{rechazos, Clase, Comando, Estado, ObjetivoAtaque, Nucleo, Peticion, Respuesta};
use politica::Marca;
use contrato::v1::entidad::Cuerpo;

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

const CESION: Instante = 48 * 60 * MS_POR_MINUTO;

/// La Facción 1 con su Rey «rey», que espera con oro a la puerta del campamento 0, y su plaza; la Facción 2, con su plaza. Los ciudadanos, los permanentes y los cargos los pone cada prueba.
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

    /// Un ciudadano de la Facción 1, sin cargo, con oro en el carro a la puerta del campamento 0: puede tener Séquito.
    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un permanente de la Facción 1, contratado por el Rey: sigue en el pool.
    fn permanente(&mut self, cuenta: &str) -> u64 {
        let bot = mc::mercenario_ofrecido(&mut self.n, cuenta, 0);
        let (rey, plaza) = (self.rey, self.plaza);
        let r = mc::contratar(&mut self.n, rey, bot, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza));
        assert!(r.aceptada(), "{r:?}");
        bot
    }

    /// La cuenta de `h`; un mercenario no la tiene y quien lo mueve es la administración.
    fn cuenta(&self, h: u64) -> String {
        let cuenta = self.n.heroe(h).expect("existe").cuenta.clone();
        if cuenta.is_empty() { "admin".to_owned() } else { cuenta }
    }

    fn proponer(&mut self, quien: u64, bot: u64, a: u64) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::ProponerCesion { heroe: quien, mercenario: bot, a })
    }

    fn proponer_rechazado(&mut self, quien: u64, bot: u64, a: u64) -> &'static str {
        let cuenta = self.cuenta(quien);
        mc::rechazo(&mut self.n, &cuenta, Comando::ProponerCesion { heroe: quien, mercenario: bot, a })
    }

    fn responder(&mut self, quien: u64, bot: u64, acepta: bool) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::ResponderCesion { heroe: quien, mercenario: bot, acepta })
    }

    fn acabar(&mut self, quien: u64, bot: u64) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::AcabarCesion { heroe: quien, mercenario: bot })
    }

    fn acabar_rechazado(&mut self, quien: u64, bot: u64) -> &'static str {
        let cuenta = self.cuenta(quien);
        mc::rechazo(&mut self.n, &cuenta, Comando::AcabarCesion { heroe: quien, mercenario: bot })
    }

    /// Propone el Rey y acepta `a`: `bot` queda cedido a `a`.
    fn ceder(&mut self, bot: u64, a: u64) {
        let rey = self.rey;
        assert!(self.proponer(rey, bot, a).aceptada());
        let r = self.responder(a, bot, true);
        assert!(r.aceptada(), "{r:?}");
    }

    fn ordenar(&mut self, quien: u64, bot: u64, tipo: TipoOrden, objetivo: Objetivo) -> Respuesta {
        let cuenta = self.cuenta(quien);
        mc::dar(&mut self.n, &cuenta, Comando::OrdenarMercenario { heroe: quien, mercenarios: vec![bot], tipo, objetivo })
    }

    /// El comandante del contrato del mercenario y su orden vigente.
    fn comandante_y_orden(&self, bot: u64) -> (Option<u64>, Option<(TipoOrden, Objetivo)>) {
        let c = mc::contrato(&self.n, bot).expect("contratado");
        (c.comandante(), c.orden.map(|o| (o.tipo, o.objetivo)))
    }

    fn marca(&self, h: u64) -> Option<Marca> {
        self.n.estado().politica.facciones.marca_de(h)
    }

    fn permanentes(&self) -> usize {
        self.n.faccion(1).unwrap().permanentes()
    }

    fn propuestas(&self) -> usize {
        self.n.estado().contratos.cesiones.len()
    }
}

/// Un mismo permanente, ya devuelto al pool: ciudadano marcado de la Facción, sin comandante y con su contrato intacto.
fn en_el_pool(e: &E, bot: u64) {
    let c = mc::contrato(&e.n, bot).expect("sigue contratado");
    assert_eq!((c.cedido_a, c.devolucion_aplazada, c.trabajo, c.faccion(), e.marca(bot)), (None, false, Trabajo::Permanente, Some(1), Some(Marca::Permanente)));
    assert!(e.n.estado().contratos.esperas.is_empty(), "sin espera de recontrato");
}

// ───────────────────────────── 1. Proponer ─────────────────────────────

#[test]
fn solo_el_rey_o_el_embajador_proponen_ceder_un_permanente_del_pool_a_un_ciudadano_jugador_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let (cmd, gob, emb, ajeno) = (e.ciudadano("cmd"), e.ciudadano("gob"), e.ciudadano("emb"), mc::firmante(&mut e.n, "otro", 2, 0, mc::ORO, Controlador::Humano));
    let sin_faccion = mc::heroe_en(&mut e.n, "sin", 0, Controlador::Humano);
    mc::con_cargo(&mut e.n, "rey", rey, plaza, asentamiento::Cargo::Gobernador, gob);
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: emb });
    let (perm, otro, temporal) = (e.permanente("bot-1"), e.permanente("bot-2"), mc::mercenario_ofrecido(&mut e.n, "bot-t", 0));
    assert!(mc::contratar(&mut e.n, rey, temporal, Trabajo::Defender, Objetivo::Plaza(plaza), Some(3), None).aceptada());
    let bot_ciudadano = mc::mercenario_ofrecido(&mut e.n, "bot-c", 0);
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: bot_ciudadano, faccion: Some(1) });

    // Quién propone: ni un Gobernador ni un ciudadano sin cargo; el Rey y el Embajador, sí.
    assert_eq!(e.proponer_rechazado(gob, perm, cmd), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.proponer_rechazado(cmd, perm, cmd), rechazos::MERCENARIO_SIN_ALCANCE);
    // Qué: un permanente con contrato vigente de la Facción, no un temporal ni uno ajeno.
    assert_eq!(e.proponer_rechazado(rey, temporal, cmd), rechazos::MERCENARIO_TIPO_DE_CONTRATO);
    assert_eq!(e.proponer_rechazado(rey, ajeno, cmd), rechazos::MERCENARIO_SIN_CONTRATO);
    // A quién: un jugador ciudadano de la Facción, no un bot, ni uno de otra Facción, ni uno sin Facción.
    assert_eq!(e.proponer_rechazado(rey, perm, otro), rechazos::MERCENARIO_SOLO_JUGADORES);
    assert_eq!(e.proponer_rechazado(rey, perm, bot_ciudadano), rechazos::MERCENARIO_SOLO_JUGADORES);
    assert_eq!(e.proponer_rechazado(rey, perm, ajeno), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    assert_eq!(e.proponer_rechazado(rey, perm, sin_faccion), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    assert_eq!(e.propuestas(), 0, "ningún rechazo deja propuesta");

    let t = e.n.ahora();
    let r = e.proponer(rey, perm, cmd);
    assert!(r.aceptada(), "{r:?}");
    // Una propuesta no mueve nada: el mercenario sigue en el pool, sin plaza reservada, y la oyen él, quien la hizo y a quien se hizo.
    let c = e.n.estado().contratos.cesiones[&perm];
    assert_eq!((c.a, c.por, c.hasta, c.aceptada), (cmd, rey, t + CESION, false));
    assert_eq!(e.comandante_y_orden(perm).0, None);
    assert!(e.n.sequito_de(cmd).is_empty());
    let h = &mc::hechos(&e.n, "mercenarios.cesion_propuesta")[0];
    assert_eq!((h.dato("mercenario"), h.dato("comandante"), h.dato("propone"), h.dato("vence")), (Some(perm as i64), Some(cmd as i64), Some(rey as i64), Some(t + CESION)));
    assert!([perm, cmd, rey].iter().all(|x| h.heroes.contains(x)));
    // Una propuesta por mercenario.
    assert_eq!(e.proponer_rechazado(rey, perm, gob), rechazos::MERCENARIO_CEDIDO);
    // El Embajador también propone, y el Rey puede ceder a sí mismo.
    assert!(e.proponer(emb, otro, gob).aceptada());
    let tercero = e.permanente("bot-3");
    assert!(e.proponer(rey, tercero, rey).aceptada());
}

#[test]
fn la_propuesta_caduca_a_las_48_horas_y_el_mercenario_vuelve_a_estar_disponible() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let perm = e.permanente("bot-1");
    let t = e.n.ahora();
    assert!(e.proponer(rey, perm, cmd).aceptada());
    e.n.avanzar_hasta(t + CESION - 1);
    assert_eq!(e.propuestas(), 1);
    assert!(mc::hechos(&e.n, "mercenarios.cesion_caducada").is_empty());
    e.n.avanzar_hasta(t + CESION);
    assert_eq!(e.propuestas(), 0);
    let h = &mc::hechos(&e.n, "mercenarios.cesion_caducada")[0];
    assert_eq!((h.en, h.dato("mercenario")), (t + CESION, Some(perm as i64)));
    // Ya no se puede contestar, y el Rey puede volver a proponer.
    let cuenta = e.cuenta(cmd);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true }), rechazos::MERCENARIO_SIN_CESION);
    assert!(e.proponer(rey, perm, cmd).aceptada());
}

// ───────────────────────────── 2. Responder ─────────────────────────────

#[test]
fn rechazar_la_propuesta_la_borra_y_deja_al_mercenario_en_el_pool() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, otro) = (e.rey, e.ciudadano("cmd"), e.ciudadano("otro"));
    let perm = e.permanente("bot-1");
    assert!(e.proponer(rey, perm, cmd).aceptada());
    // Solo contesta a quien se propuso.
    let cuenta = e.cuenta(otro);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ResponderCesion { heroe: otro, mercenario: perm, acepta: true }), rechazos::MERCENARIO_SIN_CESION);
    let r = e.responder(cmd, perm, false);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.propuestas(), 0);
    en_el_pool(&e, perm);
    assert!(e.n.sequito_de(cmd).is_empty());
    let h = &mc::hechos(&e.n, "mercenarios.cesion_respondida")[0];
    assert_eq!((h.dato("acepta"), h.dato("reservada")), (Some(0), Some(0)));
    assert!(e.proponer(rey, perm, otro).aceptada(), "queda disponible");
}

#[test]
fn aceptar_es_gratis_cancela_las_ordenes_de_antes_y_el_cedido_cuenta_una_vez_en_el_tope_de_permanentes() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let (perm, punto) = (e.permanente("bot-1"), pisable(&m.0, campamento(&m.0, 0), 10_000, 0));
    { let r = e.ordenar(rey, perm, TipoOrden::IrA, Objetivo::Punto(punto)); assert!(r.aceptada(), "{r:?}"); }
    assert_eq!(e.comandante_y_orden(perm).1, Some((TipoOrden::IrA, Objetivo::Punto(punto))));
    let (oro, permanentes, ciudadanos) = (mc::oro_del_carro(&e.n, cmd), e.permanentes(), e.n.faccion(1).unwrap().ciudadanos.len());
    assert!(e.proponer(rey, perm, cmd).aceptada());
    let (t, r) = (e.n.ahora(), e.responder(cmd, perm, true));
    assert!(r.aceptada(), "{r:?}");

    // Gratis, con su Séquito (una plaza) ocupado, la orden de antes cancelada y empezando a acompañarle.
    assert_eq!((mc::oro_del_carro(&e.n, cmd), mc::oro_personal(&e.n, cmd)), (oro, 0));
    assert_eq!(e.n.sequito_de(cmd), vec![perm]);
    assert_eq!(e.comandante_y_orden(perm), (Some(cmd), Some((TipoOrden::Unirse, Objetivo::Heroe(cmd)))));
    assert_eq!(e.propuestas(), 0);
    // Sigue siendo el permanente de la Facción y cuenta una sola vez en su tope.
    let c = mc::contrato(&e.n, perm).unwrap();
    assert_eq!((c.cedido_a, c.contratante, c.trabajo, e.marca(perm), e.n.heroe(perm).unwrap().faccion), (Some(cmd), Contratante::Faccion(1), Trabajo::Permanente, Some(Marca::Permanente), Some(1)));
    assert_eq!((e.permanentes(), e.n.faccion(1).unwrap().ciudadanos.len()), (permanentes, ciudadanos));
    let h = &mc::hechos(&e.n, "mercenarios.cedido")[0];
    assert_eq!((h.en, h.dato("mercenario"), h.dato("comandante"), h.dato("faccion")), (t, Some(perm as i64), Some(cmd as i64), Some(1)));
    // Con la plaza ocupada, no se acepta otra ni se contrata un personal.
    let otro = e.permanente("bot-2");
    assert!(e.proponer(rey, otro, cmd).aceptada());
    let cuenta = e.cuenta(cmd);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ResponderCesion { heroe: cmd, mercenario: otro, acepta: true }), rechazos::MERCENARIO_SEQUITO_LLENO);
    assert_eq!(e.propuestas(), 1, "la propuesta sigue abierta");
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-p", 0);
    assert_eq!(mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None), rechazos::MERCENARIO_SEQUITO_LLENO);
}

#[test]
fn con_la_plaza_ocupada_por_un_personal_no_se_acepta_y_con_el_cedido_dentro_no_se_acepta_otra_cesion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let (personal, perm) = (mc::mercenario_ofrecido(&mut e.n, "bot-p", 0), e.permanente("bot-1"));
    assert!(mc::contratar(&mut e.n, cmd, personal, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None).aceptada());
    assert!(e.proponer(rey, perm, cmd).aceptada(), "proponer no mira la plaza");
    let cuenta = e.cuenta(cmd);
    assert_eq!(mc::rechazo(&mut e.n, &cuenta, Comando::ResponderCesion { heroe: cmd, mercenario: perm, acepta: true }), rechazos::MERCENARIO_SEQUITO_LLENO);
}

// ───────────────────────────── 3. Quién manda al cedido ─────────────────────────────

#[test]
fn ningun_cargo_ordena_ni_muda_al_cedido_y_su_comandante_le_ordena_menos_atacar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let (cmd, gob) = (e.ciudadano("cmd"), e.ciudadano("gob"));
    mc::con_cargo(&mut e.n, "rey", rey, plaza, asentamiento::Cargo::Gobernador, gob);
    let (perm, punto) = (e.permanente("bot-1"), pisable(&m.0, campamento(&m.0, 0), 10_000, 0));
    // En el pool lo ordena el Gobernador; cedido, ni él ni el Rey.
    { let r = e.ordenar(gob, perm, TipoOrden::IrA, Objetivo::Punto(punto)); assert!(r.aceptada(), "{r:?}"); }
    e.ceder(perm, cmd);
    let antes = e.comandante_y_orden(perm);
    for (quien, cuenta) in [(gob, "gob"), (rey, "rey")] {
        let c = Comando::OrdenarMercenario { heroe: quien, mercenarios: vec![perm], tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza) };
        assert_eq!(mc::rechazo(&mut e.n, cuenta, c), rechazos::MERCENARIO_SIN_ALCANCE);
    }
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: perm, plaza }), rechazos::MERCENARIO_CEDIDO);
    assert_eq!(e.comandante_y_orden(perm), antes);
    // Su comandante sí le ordena, y se cuenta como suya; pero no atacar.
    let r = e.ordenar(cmd, perm, TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert!(r.aceptada(), "{r:?}");
    let o = mc::contrato(&e.n, perm).unwrap().orden.unwrap();
    assert_eq!((o.tipo, o.dada_por, o.puesto), (TipoOrden::Guardar, cmd, None));
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let ajena = e.ajena;
    assert_eq!(mc::rechazo(&mut e.n, "cmd", Comando::OrdenarMercenario { heroe: cmd, mercenarios: vec![perm], tipo: TipoOrden::Atacar, objetivo: Objetivo::Plaza(ajena) }), rechazos::MERCENARIO_ORDEN_FUERA_DE_CONTRATO);
}

// ───────────────────────────── 4. Revocar y devolver ─────────────────────────────

#[test]
fn el_rey_el_embajador_o_el_comandante_acaban_la_cesion_sin_espera_y_nadie_mas() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, emb, otro) = (e.rey, e.ciudadano("cmd"), e.ciudadano("emb"), e.ciudadano("otro"));
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: emb });
    let perm = e.permanente("bot-1");
    // Sin cesión no hay qué acabar.
    assert_eq!(e.acabar_rechazado(rey, perm), rechazos::MERCENARIO_SIN_CESION);
    e.ceder(perm, cmd);
    // Un ciudadano sin cargo ni mando sobre él no la acaba.
    assert_eq!(e.acabar_rechazado(otro, perm), rechazos::MERCENARIO_SIN_ALCANCE);
    // El comandante la devuelve: vuelve al pool, sin despido ni espera, con la orden de su contrato y sin que se toque su Facción ni el tope.
    let permanentes = e.permanentes();
    let (t, r) = (e.n.ahora(), e.acabar(cmd, perm));
    assert!(r.aceptada(), "{r:?}");
    en_el_pool(&e, perm);
    assert!(e.n.sequito_de(cmd).is_empty());
    assert_eq!((e.comandante_y_orden(perm).0, e.permanentes()), (None, permanentes));
    let h = &mc::hechos(&e.n, "mercenarios.cesion_acabada")[0];
    assert_eq!((h.en, h.dato("mercenario"), h.dato("comandante"), h.dato("faccion")), (t, Some(perm as i64), Some(cmd as i64), Some(1)));
    assert!(mc::hechos(&e.n, "mercenarios.terminado").is_empty());
    // Ya no está cedido: acabar otra vez se rechaza. El Rey y el Embajador revocan una cesión nueva, a la que el comandante vuelve a poder contratar su personal.
    assert_eq!(e.acabar_rechazado(cmd, perm), rechazos::MERCENARIO_SIN_CESION);
    for quien in [rey, emb] {
        e.ceder(perm, cmd);
        let r = e.acabar(quien, perm);
        assert!(r.aceptada(), "{r:?}");
        en_el_pool(&e, perm);
        assert!(e.n.sequito_de(cmd).is_empty());
    }
    assert_eq!(mc::hechos(&e.n, "mercenarios.cesion_acabada").len(), 3);
}

// ───────────────────────────── 5. Lo que cambia con la Facción ─────────────────────────────

#[test]
fn el_comandante_que_deja_la_faccion_o_sale_de_ella_devuelve_al_cedido_al_pool() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, otro) = (e.rey, e.ciudadano("cmd"), e.ciudadano("otro"));
    let (a, b) = (e.permanente("bot-1"), e.permanente("bot-2"));
    e.ceder(a, cmd);
    e.ceder(b, otro);
    let cuenta = e.cuenta(cmd);
    // El cedido va con su comandante en su columna: entran al campamento antes de dejar la Facción.
    mc::ok(&mut e.n, &cuenta, Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    mc::ok(&mut e.n, &cuenta, Comando::DejarFaccion { heroe: cmd });
    en_el_pool(&e, a);
    assert!(e.n.sequito_de(cmd).is_empty());
    // Expulsado por la administración: lo mismo.
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: otro, faccion: None });
    en_el_pool(&e, b);
    assert_eq!(mc::hechos(&e.n, "mercenarios.cesion_acabada").len(), 2);
    assert!(mc::hechos(&e.n, "mercenarios.terminado").is_empty());
    // Y siguen a las órdenes del Rey.
    let punto = pisable(&m.0, campamento(&m.0, 0), 10_000, 0);
    { let r = e.ordenar(rey, a, TipoOrden::IrA, Objetivo::Punto(punto)); assert!(r.aceptada(), "{r:?}"); }
}

#[test]
fn si_cambia_el_rey_la_cesion_sigue_en_pie() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let perm = e.permanente("bot-1");
    e.ceder(perm, cmd);
    mc::ok(&mut e.n, "rey", Comando::AsignarRey { heroe: rey, faccion: 1, designado: cmd });
    let c = mc::contrato(&e.n, perm).unwrap();
    assert_eq!((c.cedido_a, e.n.sequito_de(cmd)), (Some(cmd), vec![perm]));
    // El nuevo Rey, que es su comandante, y el anterior, sin cargo, ya no puede revocarla.
    assert_eq!(e.acabar_rechazado(rey, perm), rechazos::MERCENARIO_SIN_ALCANCE);
}

#[test]
fn si_el_comandante_deja_de_ser_jugador_el_cedido_vuelve_al_pool() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let cmd = e.ciudadano("cmd");
    let perm = e.permanente("bot-1");
    e.ceder(perm, cmd);
    mc::ok(&mut e.n, "admin", Comando::FijarControlador { heroe: cmd, controlador: Controlador::Bot });
    let c = mc::contrato(&e.n, perm).expect("sigue siendo permanente de la Facción");
    assert_eq!((c.cedido_a, e.n.sequito_de(cmd)), (None, vec![]));
}

#[test]
fn al_acabar_el_contrato_permanente_el_cedido_sale_del_sequito_y_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let (perm, otro) = (e.permanente("bot-1"), e.permanente("bot-2"));
    e.ceder(perm, cmd);
    assert!(e.proponer(rey, otro, cmd).aceptada());
    // El Rey lo despide: acaba el contrato y con él la cesión.
    let r = mc::dar(&mut e.n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario: perm });
    assert!(r.aceptada(), "{r:?}");
    assert!(mc::contrato(&e.n, perm).is_none());
    assert_eq!((e.n.heroe(perm).unwrap().faccion, e.marca(perm)), (None, None));
    assert!(e.n.sequito_de(cmd).is_empty());
    let h = &mc::hechos(&e.n, "mercenarios.terminado")[0];
    assert!(h.heroes.contains(&cmd), "el comandante se entera de que lo pierde");
    // La propuesta abierta de un permanente que acaba, también se cae.
    mc::ok(&mut e.n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario: otro });
    assert_eq!(e.propuestas(), 0);
}

// ───────────────────────────── 6. Batalla ─────────────────────────────

fn del_servidor(n: &mut Nucleo, t: Instante, id: &str, comando: Comando) {
    let r = n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", id, comando));
    assert!(r.aceptada(), "{r:?}");
}

/// Juega la batalla `batalla` sin humanos y la cierra un minuto después, con la victoria del atacante y sin bajas.
fn cerrar_batalla(n: &mut Nucleo, batalla: u64) {
    let t = n.ahora() + MS_POR_MINUTO;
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
        empate: false,
    };
    del_servidor(n, t, "resultado", Comando::AplicarResultado { batalla, resultado });
}

/// El permanente `perm` sale con su tropa y un ejército de la Facción 2 lo ataca: devuelve la batalla abierta, con él dentro.
fn en_batalla(e: &mut E, m: &M, perm: u64) -> u64 {
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: perm, tropa: Tropa::MiliciaLanceros, cantidad: lanceros }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: perm, residencia: Some(Residencia::Campamento(0)) });
    let lejos = pisable(&m.0, campamento(&m.0, 0), 20_000, 0);
    let columna = match e.comandante_y_orden(perm).0 {
        // Cedido, va con la columna de su comandante, que sale de marcha.
        Some(_) => {
            let columna = e.n.estado().ejercito_de_heroe(perm).expect("va con su comandante");
            mc::ok(&mut e.n, "admin", Comando::MarcharA { ejercito: columna, destino: lejos });
            columna
        }
        // En el pool, el Rey lo manda lejos (sin orden el motor lo devolvería a su campamento), el motor lo saca y la administración lo vuelve a poner a la puerta para salir como ejército.
        None => {
            let rey = e.rey;
            let r = e.ordenar(rey, perm, TipoOrden::IrA, Objetivo::Punto(lejos));
            assert!(r.aceptada(), "{r:?}");
            mc::recoger(&mut e.n, perm);
            mc::ok(&mut e.n, "admin", Comando::SalirDelCampamento { campamento: 0, heroe: perm, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
            let columna = e.n.heroe(perm).unwrap().columna.unwrap();
            mc::ok(&mut e.n, "admin", Comando::MarcharA { ejercito: columna, destino: lejos });
            columna
        }
    };
    let llegada = e.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
    e.n.avanzar_hasta(llegada);
    let t = e.n.ahora();
    let atacante = e.n.crear_ejercito(t, "otro", 2, Punto::new(lejos.x + 1_000, lejos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    let espadas = militar::Reglas::cargar().tropas.tropa(Tropa::EspadachinesBronce).unidades;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: espadas });
    e.n.avanzar_hasta(t + 10 * MS_POR_MINUTO);
    mc::ok(&mut e.n, "otro", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Ejercito(columna), declara_guerra: false });
    let batalla = e.n.batallas().next().expect("se abrió una batalla").id;
    assert!(e.n.heroe_en_batalla(perm));
    batalla
}

#[test]
fn aceptar_en_batalla_reserva_la_plaza_y_la_cesion_se_hace_al_acabar() {
    let m = con_mundo!();
    let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let perm = e.permanente("bot-1");
    let batalla = en_batalla(&mut e, m, perm);
    assert!(e.proponer(rey, perm, cmd).aceptada());
    let r = e.responder(cmd, perm, true);
    assert!(r.aceptada(), "{r:?}");
    // Aceptada pero no hecha: sigue en el pool y la plaza queda reservada, así que no cabe un personal.
    assert_eq!(e.comandante_y_orden(perm).0, None);
    assert!(e.n.estado().contratos.cesiones[&perm].aceptada);
    assert!(e.n.sequito_de(cmd).is_empty());
    assert_eq!(mc::hechos(&e.n, "mercenarios.cesion_respondida")[0].dato("reservada"), Some(1));
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-p", 0);
    assert_eq!(mc::contratar_rechazado(&mut e.n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None), rechazos::MERCENARIO_SEQUITO_LLENO);
    // Al cerrarse la batalla se hace.
    cerrar_batalla(&mut e.n, batalla);
    assert_eq!((e.comandante_y_orden(perm).0, e.n.sequito_de(cmd)), (Some(cmd), vec![perm]));
    assert_eq!(e.propuestas(), 0);
    assert_eq!(mc::hechos(&e.n, "mercenarios.cedido").len(), 1);
}

#[test]
fn devolver_o_revocar_en_batalla_se_aplaza_hasta_que_acaba() {
    let m = con_mundo!();
    let mut e = E::sobre(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
    let (rey, cmd) = (e.rey, e.ciudadano("cmd"));
    let perm = e.permanente("bot-1");
    e.ceder(perm, cmd);
    let batalla = en_batalla(&mut e, m, perm);
    let r = e.acabar(cmd, perm);
    assert!(r.aceptada(), "{r:?}");
    // Sigue cedido hasta que acabe, y repetirlo no cambia nada.
    let c = mc::contrato(&e.n, perm).unwrap();
    assert_eq!((c.cedido_a, c.devolucion_aplazada), (Some(cmd), true));
    assert!(mc::hechos(&e.n, "mercenarios.cesion_acabada").is_empty());
    let cuenta = e.cuenta(rey);
    mc::sin_cambios(&mut e.n, &cuenta, Comando::AcabarCesion { heroe: rey, mercenario: perm });
    cerrar_batalla(&mut e.n, batalla);
    en_el_pool(&e, perm);
    assert!(e.n.sequito_de(cmd).is_empty());
    assert_eq!(mc::hechos(&e.n, "mercenarios.cesion_acabada")[0].dato("mercenario"), Some(perm as i64));
}

// ───────────────────────────── 7. Lo que se ve y la foto ─────────────────────────────

#[test]
fn los_miembros_ven_quien_tiene_cedido_a_quien_y_el_destinatario_ve_su_propuesta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, otro) = (e.rey, e.ciudadano("cmd"), e.ciudadano("otro"));
    let (perm, pendiente) = (e.permanente("bot-1"), e.permanente("bot-2"));
    assert!(e.proponer(rey, pendiente, otro).aceptada());
    let plaza_de = |e: &E, quien: u64| match propios::proyectar(&e.n, Espectador::Heroe(Some(quien)), Clase::Asentamiento, e.plaza).existen.into_iter().next() {
        Some((_, _, Cuerpo::Asentamiento(a))) => a,
        otro => panic!("se esperaba la plaza: {otro:?}"),
    };
    let heroe_de = |e: &E, quien: u64| match propios::proyectar(&e.n, Espectador::Heroe(Some(quien)), Clase::Heroe, quien).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    };
    // La propuesta la ve a quien se hizo, en su héroe, y nadie más en el suyo.
    let p = &heroe_de(&e, otro).cesiones;
    assert_eq!((p.len(), p[0].mercenario_id.as_str(), p[0].comandante_id.as_str(), p[0].aceptada), (1, ids::heroe(pendiente).as_str(), ids::heroe(otro).as_str(), false));
    assert!(heroe_de(&e, cmd).cesiones.is_empty());
    // Cedido, lo ve cualquier miembro en los contratos de su plaza, con su comandante.
    e.ceder(perm, cmd);
    for quien in [rey, cmd, otro] {
        let f = plaza_de(&e, quien);
        let c = f.contratos.iter().find(|c| c.mercenario_id == ids::heroe(perm)).expect("el contrato del cedido");
        assert_eq!((c.comandante_id.as_deref(), c.trabajo.as_str()), (Some(ids::heroe(cmd).as_str()), "permanente"));
        let libre = f.contratos.iter().find(|c| c.mercenario_id == ids::heroe(pendiente)).expect("el del pool");
        assert_eq!(libre.comandante_id, None);
    }
    // Y el comandante lo tiene en su Séquito.
    let h = heroe_de(&e, cmd);
    assert_eq!(h.sequito.iter().map(|c| c.mercenario_id.clone()).collect::<Vec<_>>(), vec![ids::heroe(perm)]);
}

#[test]
fn la_cesion_y_la_propuesta_dan_la_vuelta_por_la_foto() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, cmd, otro) = (e.rey, e.ciudadano("cmd"), e.ciudadano("otro"));
    let (cedido, pendiente) = (e.permanente("bot-1"), e.permanente("bot-2"));
    e.ceder(cedido, cmd);
    assert!(e.proponer(rey, pendiente, otro).aceptada());
    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], b"BAN78");
    let reglas = e.n.estado().reglas.clone();
    let vuelta = Estado::deserializar(&bytes, &reglas, e.n.mundo_hash()).expect("la foto se lee");
    assert_eq!(vuelta.contratos, e.n.estado().contratos);
    assert_eq!(vuelta.serializar(), bytes);
    assert_eq!(vuelta.contratos.contratos[&cedido].cedido_a, Some(cmd));
    assert_eq!(vuelta.contratos.cesiones[&pendiente].a, otro);
}

//! Las órdenes de mando y mudar al permanente (BAN54, entrada 48; Mercenarios_Por_Contrato §6): un cargo da la misma orden a entre 1 y 16 mercenarios de su Facción con el alcance y
//! el rango de §6.5, el trabajo del contrato limita qué admite (§6.4) y la orden acaba cumplida, caducada o sustituida (§6.3) con la vuelta de la inicial. Lo que cada orden deja en el
//! estado, los hechos con sus destinatarios y que ningún rechazo deja rastro. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use asentamiento::Cargo;
use base::{Instante, Punto, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{campamento, en_tierra, fundar, pisable, sitio_rico, M};
use mercenarios::{Objetivo, Orden, Puesto, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::{Controlador, Residencia};
use std::sync::Arc;
use nucleo::proyeccion::ids;
use nucleo::{rechazos, Comando, Dato, EventoNucleo, Nucleo, Relacion, Respuesta, Resultado};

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

const HORA: Instante = 60 * MS_POR_MINUTO;
/// El plazo de `atacar` en las pruebas que lo dejan vencer: menos de lo que tarda en llegar a unos [`bandidos_lejos`] (más de ocho minutos).
const PLAZO_CORTO: Instante = 3 * MS_POR_MINUTO;

/// La Facción 1 (humana) con su Rey «rey», que espera con 500 de oro en el carro de su columna a la puerta del campamento 0; su plaza, fundada por «fundador» (su Gobernador de oficio, dentro
/// de ella con su ejército), y la plaza de la Facción 2 (de «gus»). Los mercenarios y los demás cargos los pone cada prueba.
struct E {
    n: Nucleo,
    rey: u64,
    fundador: u64,
    plaza: u64,
    ajena: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::sobre(mc::nucleo(m), m)
    }

    /// Lo mismo sobre el núcleo dado.
    fn sobre(mut n: Nucleo, m: &M) -> Self {
        // El primer ciudadano de la Facción 1 es su Rey.
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let (sa, sb) = (sitio_rico(&n, &m.0, 3, 1), sitio_rico(&n, &m.0, 0, 2));
        let plaza = fundar(&mut n, "fundador", 1, sa);
        mc::residir_en(&mut n, rey, plaza);
        let ajena = fundar(&mut n, "gus", 2, sb);
        let fundador = n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey)).expect("el fundador es ciudadano");
        // El fundador ya está dentro con su ejército: la columna que funda entra en la plaza (Fundacion_Y_Refundacion §5.5).
        E { n, rey, fundador, plaza, ajena }
    }

    /// Lo mismo, con el plazo de la orden `atacar` acortado a [`PLAZO_CORTO`]: así vence antes de que quien sale a atacar unos [`bandidos_lejos`] llegue a ellos.
    fn con_plazo_corto(m: &M) -> Self {
        Self::sobre(mc::nucleo_con(m, |r| Arc::make_mut(&mut r.economia.contratos).plazo_orden = PLAZO_CORTO), m)
    }

    /// Una segunda plaza de la Facción 1 (sube su nivel para que el cap de fundación lo permita), fundada por «fundador-2».
    fn otra_plaza(&mut self, m: &M) -> u64 {
        mc::ok(&mut self.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
        let sitio = sitio_rico(&self.n, &m.0, 1, 1);
        fundar(&mut self.n, "fundador-2", 1, sitio)
    }

    /// Un bot en el tablón del campamento 0.
    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    /// Un ciudadano de la Facción 1 con 500 de oro en el carro a la puerta del campamento 0, sin cargo.
    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    /// Un Gobernador de la plaza, nombrado por el Rey (en lugar del Gobernador de oficio), a la puerta del campamento 0 con 500 de oro.
    fn gobernador(&mut self, cuenta: &str) -> u64 {
        let g = self.ciudadano(cuenta);
        let (rey, plaza) = (self.rey, self.plaza);
        mc::con_cargo(&mut self.n, "rey", rey, plaza, Cargo::Gobernador, g);
        g
    }

    /// Un residente de la plaza, a la puerta del campamento 0 con 500 de oro, con un cargo local que le da el Gobernador de oficio.
    fn con_cargo(&mut self, cuenta: &str, cargo: Cargo) -> u64 {
        let h = self.ciudadano(cuenta);
        let (fundador, plaza) = (self.fundador, self.plaza);
        mc::con_cargo(&mut self.n, "fundador", fundador, plaza, cargo, h);
        h
    }

    /// `firmante` contrata, con su cuenta, un trabajo temporal (sin plaza donde residir).
    fn contratar(&mut self, firmante: u64, mercenario: u64, trabajo: Trabajo, plazo: Option<u8>) -> Respuesta {
        mc::contratar(&mut self.n, firmante, mercenario, trabajo, plazo, None)
    }

    /// El Rey contrata a un permanente que reside en la plaza.
    fn permanente(&mut self, mercenario: u64, plaza: u64) {
        let rey = self.rey;
        let r = mc::contratar(&mut self.n, rey, mercenario, Trabajo::Permanente, None, Some(plaza));
        assert!(r.aceptada(), "{r:?}");
    }

    /// `quien` da la orden con su cuenta.
    fn ordenar(&mut self, quien: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> Respuesta {
        let cuenta = self.n.heroe(quien).expect("quien ordena existe").cuenta.clone();
        mc::dar(&mut self.n, &cuenta, Comando::OrdenarMercenario { heroe: quien, mercenarios: mercenarios.to_vec(), tipo, objetivo })
    }

    /// Lo mismo, exigiendo que se acepte.
    fn ordena(&mut self, quien: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) {
        let r = self.ordenar(quien, mercenarios, tipo, objetivo);
        assert!(r.aceptada(), "{r:?}");
    }

    /// Lo mismo, exigiendo un rechazo que no deje rastro: devuelve su código y su mensaje.
    fn rechazada(&mut self, quien: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> (&'static str, String) {
        self.n.avanzar_hasta(self.n.ahora());
        let antes = (self.n.version(), self.n.hash_estado());
        let r = self.ordenar(quien, mercenarios, tipo, objetivo);
        assert_eq!((self.n.version(), self.n.hash_estado()), antes, "el rechazo {r:?} dejó rastro");
        match r.resultado {
            Resultado::Rechazada { codigo, mensaje, .. } => (codigo, mensaje),
            otro => panic!("se esperaba un rechazo: {otro:?}"),
        }
    }

    /// El código del rechazo, sin más.
    fn codigo(&mut self, quien: u64, mercenarios: &[u64], tipo: TipoOrden, objetivo: Objetivo) -> &'static str {
        self.rechazada(quien, mercenarios, tipo, objetivo).0
    }

    /// La orden vigente del mercenario.
    fn orden(&self, mercenario: u64) -> Option<Orden> {
        mc::contrato(&self.n, mercenario).expect("tiene contrato").orden
    }

    /// El tipo y el objetivo de su orden vigente.
    fn que_hace(&self, mercenario: u64) -> Option<(TipoOrden, Objetivo)> {
        self.orden(mercenario).map(|o| (o.tipo, o.objetivo))
    }
}

/// Lo que dura una orden `atacar`: `plazoOrdenHoras`.
fn plazo_orden(n: &Nucleo) -> Instante {
    n.estado().reglas.economia.contratos.plazo_orden
}

/// Los héroes que oyen un hecho, ordenados como los deja el núcleo.
fn oyen(ids: &[u64]) -> Vec<u64> {
    let mut v = ids.to_vec();
    v.sort_unstable();
    v
}

/// Un hecho de una orden lo oyen el mercenario y quien la dio, y nadie más: ni una Facción, ni una plaza, ni una columna.
fn solo_ellos(h: &EventoNucleo, mercenario: u64, ordenante: u64) {
    assert_eq!((h.dato("mercenario"), h.dato("ordenante")), (Some(mercenario as i64), Some(ordenante as i64)));
    assert_eq!((h.heroes.clone(), h.facciones.clone(), h.asentamientos.clone(), h.ejercitos.clone()), (oyen(&[mercenario, ordenante]), vec![], vec![], vec![]), "{h:?}");
}

/// El motivo de un `orden_caducada`.
fn motivo(h: &EventoNucleo) -> Option<&str> {
    h.valores.iter().find_map(|(k, v)| if let (&"motivo", Dato::Texto(s)) = (k, v) { Some(s.as_str()) } else { None })
}

/// Un campamento de bandidos de ese nivel lo más cerca que se pueda de `centro` sin caer en una zona de influencia ni junto a un campamento de mercenarios.
fn bandidos(e: &mut E, m: &M, centro: Punto, nivel: u8) -> u64 {
    for radio in (0..40).map(|k| 4_000 + 2_000 * k) {
        for grado in (0..360).step_by(45) {
            let p = pisable(&m.0, comun::real::hacia(centro, radio as i64, grado as i32), 0, 0);
            let r = mc::dar(&mut e.n, "admin", Comando::ColocarBandidos { posicion: p, nivel });
            if r.aceptada() {
                return r.creadas[0];
            }
        }
    }
    panic!("sin sitio para unos bandidos cerca de {centro:?}");
}

/// El dato `tipo` de los hechos de una orden `guardar`.
const GUARDAR: i64 = 0;
/// El dato `tipo` de los hechos de una orden `atacar`.
const ATACAR: i64 = 2;
/// El dato `tipo` de los hechos de una orden `unirse`.
const UNIRSE: i64 = 3;

/// Unos bandidos de nivel 1 a 400 u del campamento 0: quien sale a atacarlos tarda más de ocho minutos en llegar, más que el [`PLAZO_CORTO`] de una orden `atacar`.
fn bandidos_lejos(e: &mut E, m: &M) -> u64 {
    let centro = en_tierra(&m.0, campamento(&m.0, 0), 400_000, 0);
    bandidos(e, m, centro, 1)
}

#[test]
fn una_orden_lleva_quien_la_dio_con_que_puesto_y_cuando_y_un_guardar_no_caduca() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (bot, gob, rey, plaza) = (e.bot("bot-1"), e.gobernador("gob"), e.rey, e.plaza);
    assert!(e.contratar(gob, bot, Trabajo::Temporal, Some(3)).aceptada());
    assert_eq!(e.orden(bot), None, "un temporal nace sin orden");
    let plazo = plazo_orden(&e.n);
    assert_eq!(plazo, 24 * HORA);

    // El Rey, a distancia y una hora después, le manda guardar la plaza.
    e.n.avanzar_hasta(e.n.ahora() + HORA);
    let t = e.n.ahora();
    e.ordena(rey, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(e.orden(bot), Some(Orden { tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza), dada_por: rey, puesto: Some(Puesto::Rey), dada_en: t, vence: None, unido: false }));
    let h = mc::hechos(&e.n, "mercenarios.ordenado");
    assert_eq!((h.len(), h[0].dato("tipo")), (1, Some(GUARDAR)));
    solo_ellos(&h[0], bot, rey);

    // Guardar no caduca con el tiempo.
    e.n.avanzar_hasta(t + plazo + HORA);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Guardar, Objetivo::Plaza(plaza))));
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());
}

#[test]
fn un_atacar_caduca_pasado_su_plazo_sin_atacar_y_deja_sin_orden_y_una_orden_nueva_deja_vieja_la_cita_de_la_anterior() {
    let m = con_mundo!();
    mc::motor_libre();
    let mut e = E::con_plazo_corto(m);
    let (bot, rey, plaza) = (e.bot("bot-1"), e.rey, e.plaza);
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(7)).aceptada());
    let (t0, plazo) = (e.n.ahora(), plazo_orden(&e.n));
    let lejos = bandidos_lejos(&mut e, m);
    e.ordena(rey, &[bot], TipoOrden::Atacar, Objetivo::Bandidos(lejos));
    assert_eq!(e.orden(bot).map(|o| (o.tipo, o.vence)), Some((TipoOrden::Atacar, Some(t0 + plazo))));

    // A mitad del plazo, guardar la plaza: no caduca, y el plazo de la orden de atacar pasa sin tocarla.
    e.n.avanzar_hasta(t0 + plazo / 2);
    e.ordena(rey, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(e.orden(bot).map(|o| (o.tipo, o.vence)), Some((TipoOrden::Guardar, None)));
    e.n.avanzar_hasta(t0 + plazo + plazo / 2);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Guardar, Objetivo::Plaza(plaza))));
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());

    // Un atacar nuevo tiene su propio plazo; vencido, el de plaza queda sin orden (no tiene inicial).
    let t1 = e.n.ahora();
    e.ordena(rey, &[bot], TipoOrden::Atacar, Objetivo::Bandidos(lejos));
    e.n.avanzar_hasta(t1 + plazo - 1);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Atacar, Objetivo::Bandidos(lejos))));
    e.n.avanzar_hasta(t1 + plazo);
    assert_eq!(e.orden(bot), None);
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0]), h[0].dato("tipo")), (1, Some("plazo"), Some(ATACAR)));
    solo_ellos(&h[0], bot, rey);
    assert!(mc::hechos(&e.n, "mercenarios.orden_cumplida").is_empty(), "caducar no es cumplir");
}

#[test]
fn una_orden_a_tres_mercenarios_entra_para_los_tres_con_un_hecho_para_cada_uno() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let bots = [e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3")];
    for b in bots {
        assert!(e.contratar(rey, b, Trabajo::Temporal, Some(1)).aceptada());
    }
    let t = e.n.ahora();
    e.ordena(rey, &bots, TipoOrden::Guardar, Objetivo::Plaza(plaza));
    for b in bots {
        assert_eq!(e.orden(b), Some(Orden { tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza), dada_por: rey, puesto: Some(Puesto::Rey), dada_en: t, vence: None, unido: false }));
    }
    let h = mc::hechos(&e.n, "mercenarios.ordenado");
    assert_eq!(h.len(), 3);
    for (h, b) in h.iter().zip(bots) {
        solo_ellos(h, b, rey);
    }
}

#[test]
fn con_un_mercenario_fuera_de_alcance_la_orden_no_entra_para_ninguno_y_el_rechazo_lo_nombra() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, gob, plaza) = (e.rey, e.gobernador("gob"), e.plaza);
    let otra = e.otra_plaza(m);
    let (a, b, fuera) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    // Los dos primeros, de la plaza (los firma el Gobernador); el tercero, de la otra plaza (lo firma el Rey, que reside en ella): el Gobernador no lo alcanza.
    assert!(e.contratar(gob, a, Trabajo::Temporal, Some(1)).aceptada());
    assert!(e.contratar(gob, b, Trabajo::Temporal, Some(1)).aceptada());
    mc::residir_en(&mut e.n, rey, otra);
    assert!(e.contratar(rey, fuera, Trabajo::Temporal, Some(1)).aceptada());
    let antes = [e.orden(a), e.orden(b), e.orden(fuera)];

    let (codigo, mensaje) = e.rechazada(gob, &[a, fuera, b], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(codigo, rechazos::MERCENARIO_SIN_ALCANCE);
    assert!(mensaje.contains(&ids::heroe(fuera)) && !mensaje.contains(&ids::heroe(a)) && !mensaje.contains(&ids::heroe(b)), "el rechazo nombra a quien falla: {mensaje}");
    assert_eq!([e.orden(a), e.orden(b), e.orden(fuera)], antes, "no entra ninguna");
    assert!(mc::hechos(&e.n, "mercenarios.ordenado").is_empty());
    // Sin él, entra para los dos.
    e.ordena(gob, &[a, b], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 2);
}

#[test]
fn la_lista_lleva_de_uno_a_dieciseis_mercenarios_sin_repetir() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let bots: Vec<u64> = (0..17).map(|i| e.bot(&format!("bot-{i}"))).collect();
    for &b in &bots {
        assert!(e.contratar(rey, b, Trabajo::Temporal, Some(1)).aceptada());
    }
    let (guardar, destino) = (TipoOrden::Guardar, Objetivo::Plaza(plaza));
    let lista = rechazos::MERCENARIO_LISTA_INVALIDA;
    assert_eq!(e.codigo(rey, &[], guardar, destino), lista, "vacía");
    assert_eq!(e.codigo(rey, &bots, guardar, destino), lista, "de diecisiete");
    assert_eq!(e.codigo(rey, &[bots[0], bots[1], bots[0]], guardar, destino), lista, "con un repetido");
    assert_eq!(e.codigo(rey, &[bots[2], bots[2]], guardar, destino), lista, "con todos repetidos");
    assert!(bots.iter().all(|&b| e.orden(b).is_none()), "ninguna lista mala deja orden");

    // De uno, entra; de dieciséis, también.
    e.ordena(rey, &bots[..1], guardar, destino);
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 1);
    e.ordena(rey, &bots[1..], guardar, destino);
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 17);
}

#[test]
fn quien_ya_tiene_esa_orden_se_queda_como_esta_y_si_la_tienen_todos_no_cambia_nada() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let otra = e.otra_plaza(m);
    let (a, b) = (e.bot("bot-1"), e.bot("bot-2"));
    for x in [a, b] {
        assert!(e.contratar(rey, x, Trabajo::Temporal, Some(3)).aceptada());
    }
    let destino = Objetivo::Plaza(plaza);
    e.ordena(rey, &[a], TipoOrden::Guardar, destino);
    let de_a = e.orden(a);
    // Una hora después se la da a los dos: «a» no se toca (ni su instante), «b» la recibe.
    e.n.avanzar_hasta(e.n.ahora() + HORA);
    e.ordena(rey, &[a, b], TipoOrden::Guardar, destino);
    assert_eq!(e.orden(a), de_a);
    assert_eq!(e.orden(b).map(|o| (o.tipo, o.objetivo, o.dada_en)), Some((TipoOrden::Guardar, destino, e.n.ahora())));
    let h = mc::hechos(&e.n, "mercenarios.ordenado");
    assert_eq!(h.len(), 2, "uno por mercenario que cambió: «a» la primera vez y «b» la segunda");
    solo_ellos(&h[1], b, rey);
    // Si ya la tienen los dos, no cambia nada: ni versión ni hecho.
    let cuenta = e.n.heroe(rey).unwrap().cuenta.clone();
    mc::sin_cambios(&mut e.n, &cuenta, Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![a, b], tipo: TipoOrden::Guardar, objetivo: destino });
    // Otra plaza es otra orden.
    e.ordena(rey, &[a, b], TipoOrden::Guardar, Objetivo::Plaza(otra));
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 4);
}

#[test]
fn ordenar_pide_un_contrato_con_la_faccion_de_quien_ordena_y_un_objetivo_que_exista_y_valga_para_esa_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, ajena) = (e.rey, e.plaza, e.ajena);
    let (bot, sin_contrato, de_otra) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(1)).aceptada());
    // La Facción 3 contrata a su mercenario.
    let rey3 = mc::firmante(&mut e.n, "rey-3", 3, 0, mc::ORO, Controlador::Humano);
    let sitio3 = sitio_rico(&e.n, &m.0, 1, 3);
    let plaza3 = fundar(&mut e.n, "fundador-3", 3, sitio3);
    mc::residir_en(&mut e.n, rey3, plaza3);
    assert!(mc::contratar(&mut e.n, rey3, de_otra, Trabajo::Temporal, Some(1), None).aceptada());

    let sin = rechazos::MERCENARIO_SIN_CONTRATO;
    let guardar_la_plaza = (TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(e.codigo(rey, &[sin_contrato], guardar_la_plaza.0, guardar_la_plaza.1), sin, "en el tablón, sin contrato");
    assert_eq!(e.codigo(rey, &[de_otra], guardar_la_plaza.0, guardar_la_plaza.1), sin, "con el contrato de otra Facción");
    assert_eq!(e.codigo(rey, &[999_999], guardar_la_plaza.0, guardar_la_plaza.1), sin, "que no existe");

    let invalido = rechazos::MERCENARIO_OBJETIVO_INVALIDO;
    let (guardar, atacar) = (TipoOrden::Guardar, TipoOrden::Atacar);
    assert_eq!(e.codigo(rey, &[bot], guardar, Objetivo::Plaza(999_999)), invalido, "que no existe");
    assert_eq!(e.codigo(rey, &[bot], guardar, Objetivo::Plaza(ajena)), invalido, "guardar lo de otra Facción");
    assert_eq!(e.codigo(rey, &[bot], guardar, Objetivo::Bandidos(1)), invalido, "guardar una clase que no se guarda");
    assert_eq!(e.codigo(rey, &[bot], atacar, Objetivo::Bandidos(999_999)), invalido, "unos bandidos que no existen");
    assert_eq!(e.codigo(rey, &[bot], atacar, Objetivo::Plaza(ajena)), invalido, "una Facción en paz no se ataca");
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    assert_eq!(e.codigo(rey, &[bot], atacar, Objetivo::Plaza(ajena)), invalido, "atacar solo es de bandidos, aunque haya guerra");
    assert_eq!(e.codigo(rey, &[bot], atacar, Objetivo::Plaza(plaza)), invalido, "ni lo propio");
    assert_eq!(e.codigo(rey, &[bot], TipoOrden::Unirse, Objetivo::Plaza(plaza)), invalido, "unirse pide una convocatoria o un ejército");
    // La misma Facción, el mismo mercenario: todo lo anterior no dejó orden ni hecho.
    assert_eq!(e.orden(bot), None);
    assert!(mc::hechos(&e.n, "mercenarios.ordenado").is_empty());
}

#[test]
fn el_alcance_de_cada_cargo_sigue_la_tabla_de_la_seccion_6_5() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza, ajena) = (e.rey, e.fundador, e.plaza, e.ajena);
    let otra = e.otra_plaza(m);
    let general = e.con_cargo("gen", Cargo::General);
    let maestro = e.con_cargo("maestro", Cargo::MaestroCaravanas);
    let sin_cargo = e.ciudadano("ana");
    let (de_la_plaza, de_la_otra, permanente) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    // Un temporal de la plaza (lo firma el General), otro de la otra plaza (lo firma el Rey cuando reside en ella) y un permanente que reside en la plaza.
    assert!(e.contratar(general, de_la_plaza, Trabajo::Temporal, Some(1)).aceptada());
    mc::residir_en(&mut e.n, rey, otra);
    assert!(e.contratar(rey, de_la_otra, Trabajo::Temporal, Some(1)).aceptada());
    mc::residir_en(&mut e.n, rey, plaza);
    e.permanente(permanente, plaza);
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let (sin_alcance, invalido) = (rechazos::MERCENARIO_SIN_ALCANCE, rechazos::MERCENARIO_OBJETIVO_INVALIDO);
    let (guardar, atacar) = (TipoOrden::Guardar, TipoOrden::Atacar);

    // Quien no tiene cargo, nada.
    assert_eq!(e.codigo(sin_cargo, &[de_la_plaza], guardar, Objetivo::Plaza(plaza)), sin_alcance);
    // El General y el Gobernador no alcanzan a un contrato de otra plaza...
    for quien in [general, fundador] {
        assert_eq!(e.codigo(quien, &[de_la_otra], guardar, Objetivo::Plaza(plaza)), sin_alcance, "un contrato de otra plaza es de sus cargos y del Rey");
    }
    // ...ni, con un permanente que reside en su plaza, a guardar una plaza que no es la suya.
    for quien in [general, fundador] {
        assert_eq!(e.codigo(quien, &[permanente], guardar, Objetivo::Plaza(otra)), sin_alcance, "fuera de su plaza");
    }
    // El Gobernador y el General atacan bandidos, no una plaza enemiga.
    assert_eq!(e.codigo(fundador, &[de_la_plaza], atacar, Objetivo::Plaza(ajena)), invalido, "atacar solo es de bandidos");
    assert_eq!(e.codigo(general, &[de_la_plaza], atacar, Objetivo::Plaza(ajena)), invalido, "atacar solo es de bandidos");
    let lejos = bandidos_lejos(&mut e, m);
    e.ordena(fundador, &[de_la_plaza], atacar, Objetivo::Bandidos(lejos));
    assert_eq!(e.orden(de_la_plaza).map(|o| (o.tipo, o.puesto)), Some((atacar, Some(Puesto::Gobernador(plaza)))));
    e.ordena(general, &[de_la_plaza], guardar, Objetivo::Plaza(plaza));
    // El Maestro de caravanas alcanza a los contratos de su plaza, pero solo da la orden de guardar una caravana: nada de plazas ni de atacar.
    for destino in [de_la_plaza, permanente] {
        assert_eq!(e.codigo(maestro, &[destino], guardar, Objetivo::Plaza(plaza)), sin_alcance);
        assert_eq!(e.codigo(maestro, &[destino], atacar, Objetivo::Bandidos(lejos)), sin_alcance);
    }
    assert_eq!(e.codigo(maestro, &[de_la_otra], guardar, Objetivo::Plaza(plaza)), sin_alcance);
    // El Rey, a todos.
    e.ordena(rey, &[de_la_plaza, de_la_otra, permanente], guardar, Objetivo::Plaza(plaza));
    // La de la plaza ya guardaba la plaza por orden del General: a ésa no le cambia nada y no hay hecho.
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 2 + 2);
}

#[test]
fn el_trabajo_del_contrato_limita_las_ordenes_el_temporal_y_el_permanente_admiten_guardar_unirse_y_atacar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, ajena) = (e.rey, e.plaza, e.ajena);
    let (temporal, permanente) = (e.bot("bot-1"), e.bot("bot-2"));
    assert!(e.contratar(rey, temporal, Trabajo::Temporal, Some(1)).aceptada());
    e.permanente(permanente, plaza);
    let ejercito = e.n.crear_ejercito(e.n.ahora(), "capi", 1, campamento(&m.0, 1), 500, 100_000).unwrap();
    let lejos = bandidos_lejos(&mut e, m);
    for bot in [temporal, permanente] {
        for (tipo, objetivo) in [(TipoOrden::Guardar, Objetivo::Plaza(plaza)), (TipoOrden::Atacar, Objetivo::Bandidos(lejos)), (TipoOrden::Unirse, Objetivo::Ejercito(ejercito))] {
            e.ordena(rey, &[bot], tipo, objetivo);
            assert_eq!(e.que_hace(bot), Some((tipo, objetivo)));
        }
    }
    // Atacar una plaza enemiga, ni en guerra: atacar solo es de bandidos.
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    assert_eq!(e.codigo(rey, &[temporal], TipoOrden::Atacar, Objetivo::Plaza(ajena)), rechazos::MERCENARIO_OBJETIVO_INVALIDO);
}

#[test]
fn el_gobernador_no_sustituye_la_orden_del_rey_y_el_general_si_la_del_gobernador() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza) = (e.rey, e.fundador, e.plaza);
    let general = e.con_cargo("gen", Cargo::General);
    let bot = e.bot("bot-1");
    // Lo contrata el General, así que es un contrato de la plaza: lo alcanzan el Gobernador, el General y el Rey.
    assert!(e.contratar(general, bot, Trabajo::Temporal, Some(7)).aceptada());
    let lejos = bandidos_lejos(&mut e, m);
    let (guardar, guardar_la_plaza) = (TipoOrden::Guardar, Objetivo::Plaza(plaza));
    let (atacar, atacar_a) = (TipoOrden::Atacar, Objetivo::Bandidos(lejos));
    let mas_rango = rechazos::MERCENARIO_ORDEN_DE_MAS_RANGO;

    e.ordena(fundador, &[bot], guardar, guardar_la_plaza);
    assert_eq!(e.orden(bot).map(|o| (o.dada_por, o.puesto)), Some((fundador, Some(Puesto::Gobernador(plaza)))));
    // El General (mismo rango) la sustituye: manda la última. Y el Gobernador, la suya.
    e.ordena(general, &[bot], atacar, atacar_a);
    assert_eq!(e.orden(bot).map(|o| (o.objetivo, o.dada_por, o.puesto)), Some((atacar_a, general, Some(Puesto::General(plaza)))));
    e.ordena(fundador, &[bot], guardar, guardar_la_plaza);
    assert_eq!(e.orden(bot).map(|o| (o.objetivo, o.puesto)), Some((guardar_la_plaza, Some(Puesto::Gobernador(plaza)))));

    // El Rey sustituye a ambos. Después, ni el Gobernador ni el General la sustituyen, y el rechazo nombra al mercenario.
    e.ordena(rey, &[bot], atacar, atacar_a);
    let del_rey = e.orden(bot);
    for quien in [fundador, general] {
        let (codigo, mensaje) = e.rechazada(quien, &[bot], guardar, guardar_la_plaza);
        assert_eq!(codigo, mas_rango);
        assert!(mensaje.contains(&ids::heroe(bot)), "{mensaje}");
    }
    assert_eq!(e.orden(bot), del_rey);
    // Si la orden del Rey ya es esa misma, no hay nada que sustituir: no cambia nada y no se queja del rango.
    let cuenta = e.n.heroe(fundador).unwrap().cuenta.clone();
    mc::sin_cambios(&mut e.n, &cuenta, Comando::OrdenarMercenario { heroe: fundador, mercenarios: vec![bot], tipo: atacar, objetivo: atacar_a });
    // Y si el Rey la termina, no queda orden con rango: el Gobernador ya puede.
    mc::ok(&mut e.n, "rey", Comando::TerminarOrdenMercenario { heroe: rey, mercenarios: vec![bot] });
    assert_eq!(e.orden(bot), None);
    e.ordena(fundador, &[bot], guardar, guardar_la_plaza);
}

#[test]
fn el_general_de_la_plaza_manda_al_permanente_que_firmo_el_rey_y_reside_en_ella_y_el_gobernador_de_otra_plaza_no_lo_alcanza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza) = (e.rey, e.fundador, e.plaza);
    // El fundador de la otra plaza es su Gobernador de oficio, y ya está dentro (entró al fundarla).
    let otra = e.otra_plaza(m);
    let de_otra = e.n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey && h != fundador)).expect("quien fundó la otra plaza");
    assert!(e.n.estado().asentamientos[&otra].cargos.es_titular(Cargo::Gobernador, de_otra));
    let general = e.con_cargo("gen", Cargo::General);
    let bot = e.bot("bot-1");
    e.permanente(bot, plaza);
    assert_eq!(e.orden(bot), None, "lo firmó el Rey y nace sin orden");

    // El General de la plaza donde reside lo alcanza aunque lo firmara el Rey.
    let t = e.n.ahora();
    e.ordena(general, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(e.orden(bot), Some(Orden { tipo: TipoOrden::Guardar, objetivo: Objetivo::Plaza(plaza), dada_por: general, puesto: Some(Puesto::General(plaza)), dada_en: t, vence: None, unido: false }));
    let h = mc::hechos(&e.n, "mercenarios.ordenado");
    assert_eq!(h.len(), 1);
    solo_ellos(&h[0], bot, general);

    // El Gobernador de otra plaza no lo alcanza, ni para guardar la plaza donde reside ni la suya.
    let sin_alcance = rechazos::MERCENARIO_SIN_ALCANCE;
    assert_eq!(e.codigo(de_otra, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)), sin_alcance);
    assert_eq!(e.codigo(de_otra, &[bot], TipoOrden::Guardar, Objetivo::Plaza(otra)), sin_alcance);
    // Mudado a la otra plaza, es él quien lo alcanza, y ya no el General de la primera.
    mc::ok(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza: otra });
    assert_eq!(e.codigo(general, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)), sin_alcance);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Guardar, Objetivo::Plaza(otra))), "su guardar lo sigue a la plaza nueva");
    let cuenta = e.n.heroe(de_otra).expect("existe").cuenta.clone();
    mc::ok(&mut e.n, &cuenta, terminar(de_otra, &[bot]));
    assert_eq!(e.orden(bot), None);
    e.ordena(de_otra, &[bot], TipoOrden::Guardar, Objetivo::Plaza(otra));
    assert_eq!(e.orden(bot).map(|o| (o.dada_por, o.puesto)), Some((de_otra, Some(Puesto::Gobernador(otra)))));
}

#[test]
fn la_orden_de_un_gobernador_destituido_sigue_vigente_hasta_que_acaba_o_la_sustituye_otra() {
    let m = con_mundo!();
    let mut e = E::con_plazo_corto(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let (bot, otro, gob) = (e.bot("bot-1"), e.bot("bot-2"), e.gobernador("gob"));
    for b in [bot, otro] {
        assert!(e.contratar(gob, b, Trabajo::Temporal, Some(7)).aceptada());
    }
    let t = e.n.ahora();
    let lejos = bandidos_lejos(&mut e, m);
    e.ordena(gob, &[bot, otro], TipoOrden::Atacar, Objetivo::Bandidos(lejos));
    let suya = e.orden(bot).unwrap();
    assert_eq!((suya.dada_por, suya.puesto), (gob, Some(Puesto::Gobernador(plaza))));

    // El Rey nombra a otro Gobernador: «gob» deja de serlo y ya no ordena a nadie.
    let nuevo = e.ciudadano("gob-2");
    mc::con_cargo(&mut e.n, "rey", rey, plaza, Cargo::Gobernador, nuevo);
    assert!(!e.n.estado().asentamientos[&plaza].cargos.es_titular(Cargo::Gobernador, gob));
    assert_eq!(e.codigo(gob, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza)), rechazos::MERCENARIO_SIN_ALCANCE);
    // Su orden sigue vigente, con el puesto con el que se dio: nada la anuló ni se avisó de nada.
    assert_eq!((e.orden(bot), e.orden(otro)), (Some(suya), Some(suya)));
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());
    // El nuevo Gobernador, del mismo rango y a mitad del plazo, sustituye una...
    e.n.avanzar_hasta(t + PLAZO_CORTO / 2);
    e.ordena(nuevo, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    assert_eq!(e.orden(bot).map(|o| (o.dada_por, o.puesto)), Some((nuevo, Some(Puesto::Gobernador(plaza)))));
    // ...y la otra sigue hasta su hora, cuando caduca y no queda orden (el de plaza no tiene inicial).
    e.n.avanzar_hasta(t + plazo_orden(&e.n));
    assert_eq!(e.orden(otro), None);
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0])), (1, Some("plazo")));
    solo_ellos(&h[0], otro, gob);
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Guardar, Objetivo::Plaza(plaza))), "la del nuevo Gobernador sigue");
}

#[test]
fn el_rey_muda_a_un_permanente_de_plaza_sin_cooldown_y_su_guardar_la_sigue() {
    let m = con_mundo!();
    let mut e = E::con_plazo_corto(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let otra = e.otra_plaza(m);
    let bot = e.bot("bot-1");
    e.permanente(bot, plaza);
    assert_eq!(e.orden(bot), None, "un permanente nace sin orden");
    e.ordena(rey, &[bot], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    let guardar = e.orden(bot).expect("guarda su plaza");
    let reside = |e: &E| e.n.heroe(bot).unwrap().heroe.residencia;
    assert_eq!(reside(&e), Some(Residencia::Asentamiento(plaza as u32)));

    // A distancia y sin esperar: reside en la otra plaza y guarda la otra plaza, con la misma orden de antes (quién la dio y cuándo).
    mc::ok(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza: otra });
    assert_eq!(reside(&e), Some(Residencia::Asentamiento(otra as u32)));
    assert_eq!(e.n.heroe(bot).unwrap().residencia_cambiada_en, None, "mudarlo no estrena el cooldown de residencia");
    assert_eq!(e.orden(bot), Some(Orden { objetivo: Objetivo::Plaza(otra), ..guardar }));
    let h = mc::hechos(&e.n, "mercenarios.mudado");
    assert_eq!((h.len(), h[0].dato("plaza")), (1, Some(otra as i64)));
    solo_ellos(&h[0], bot, rey);
    assert_eq!(mc::hechos(&e.n, "mercenarios.ordenado").len(), 1, "mudarlo no es dar una orden");
    // Otra vez, de vuelta, en el acto.
    mc::sin_cambios(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza: otra });
    mc::ok(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza });
    assert_eq!((reside(&e), e.que_hace(bot)), (Some(Residencia::Asentamiento(plaza as u32)), Some((TipoOrden::Guardar, Objetivo::Plaza(plaza)))));

    // Si su orden es otra, no se toca; y al caducar no queda ninguna (el permanente no tiene inicial).
    let t = e.n.ahora();
    let lejos = bandidos_lejos(&mut e, m);
    e.ordena(rey, &[bot], TipoOrden::Atacar, Objetivo::Bandidos(lejos));
    let atacar = e.orden(bot);
    mc::ok(&mut e.n, "rey", Comando::MudarMercenario { heroe: rey, mercenario: bot, plaza: otra });
    assert_eq!(e.orden(bot), atacar);
    e.n.avanzar_hasta(t + plazo_orden(&e.n));
    assert_eq!(e.orden(bot), None);
    // El Embajador también muda.
    let embajador = e.ciudadano("emba");
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: embajador });
    mc::ok(&mut e.n, "emba", Comando::MudarMercenario { heroe: embajador, mercenario: bot, plaza });
    assert_eq!(reside(&e), Some(Residencia::Asentamiento(plaza as u32)));
    assert_eq!(mc::hechos(&e.n, "mercenarios.mudado").len(), 4);
}

#[test]
fn mudar_pide_un_contrato_de_la_faccion_un_cargo_de_alcance_un_permanente_y_una_plaza_de_la_faccion() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza, ajena) = (e.rey, e.fundador, e.plaza, e.ajena);
    let otra = e.otra_plaza(m);
    let (permanente, temporal, sin_contrato) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"));
    e.permanente(permanente, plaza);
    assert!(e.contratar(rey, temporal, Trabajo::Temporal, Some(1)).aceptada());
    let general = e.con_cargo("gen", Cargo::General);
    let mudar = |heroe, mercenario, plaza| Comando::MudarMercenario { heroe, mercenario, plaza };

    assert_eq!(mc::rechazo(&mut e.n, "rey", mudar(rey, sin_contrato, otra)), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(mc::rechazo(&mut e.n, "rey", mudar(rey, 999_999, otra)), rechazos::MERCENARIO_SIN_CONTRATO);
    // Solo el Rey y el Embajador: ni el Gobernador ni el General de la plaza donde reside.
    assert_eq!(mc::rechazo(&mut e.n, "fundador", mudar(fundador, permanente, otra)), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(mc::rechazo(&mut e.n, "gen", mudar(general, permanente, otra)), rechazos::MERCENARIO_SIN_ALCANCE);
    // Solo al permanente.
    assert_eq!(mc::rechazo(&mut e.n, "rey", mudar(rey, temporal, otra)), rechazos::MERCENARIO_TIPO_DE_CONTRATO);
    // A una plaza de la Facción que exista.
    assert_eq!(mc::rechazo(&mut e.n, "rey", mudar(rey, permanente, ajena)), rechazos::MERCENARIO_OBJETIVO_INVALIDO, "una plaza de otra Facción");
    assert_eq!(mc::rechazo(&mut e.n, "rey", mudar(rey, permanente, 999_999)), rechazos::MERCENARIO_OBJETIVO_INVALIDO, "una plaza que no existe");
    // A la misma en la que reside, nada cambia.
    mc::sin_cambios(&mut e.n, "rey", mudar(rey, permanente, plaza));
    assert!(mc::hechos(&e.n, "mercenarios.mudado").is_empty());
}

/// Un claro cerca del campamento 0, a salvo de su protección (junto a un campamento de mercenarios nadie inicia un combate).
fn claro(e: &E, m: &M) -> Punto {
    pisable(&m.0, campamento(&m.0, 0), e.n.estado().reglas.economia.militar.mercenarios.radio_proteccion + 8_000, 0)
}

/// Un líder («capi») de la Facción 1 con una escuadra y su convocatoria abierta a quien quiera en el campamento 0: (héroe, convocatoria).
fn convocatoria_de_capi(e: &mut E) -> (u64, u64) {
    let lider = mc::heroe_en(&mut e.n, "capi", 0, Controlador::Humano);
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: lider, faccion: Some(1) });
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    let convocatoria = mc::ok(&mut e.n, "capi", Comando::ConvocarEjercito { heroe: lider, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar }).creadas[0];
    (lider, convocatoria)
}

#[test]
fn unirse_se_apunta_al_verle_dentro_y_caduca_si_sale_o_si_la_convocatoria_se_cancela_y_deja_sin_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, bot) = (e.rey, e.bot("bot-1"));
    let (lider, conv) = convocatoria_de_capi(&mut e);
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(7)).aceptada());
    assert_eq!(e.orden(bot), None);
    // El Rey lo manda a la convocatoria: el motor lo une y la orden se apunta al verle dentro.
    e.ordena(rey, &[bot], TipoOrden::Unirse, Objetivo::Convocatoria(conv));
    e.n.avanzar_hasta(e.n.ahora());
    let o = e.orden(bot).unwrap();
    assert_eq!((o.tipo, o.objetivo, o.dada_por, o.vence, o.unido), (TipoOrden::Unirse, Objetivo::Convocatoria(conv), rey, None, true));
    assert!(e.n.convocatoria(conv).unwrap().integrantes.iter().any(|i| i.heroe == bot));
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());

    // Si sale, la orden caduca y no queda ninguna: no vuelve a unirse solo.
    mc::ok(&mut e.n, "admin", Comando::SepararseDeConvocatoria { heroe: bot });
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0]), h[0].dato("tipo")), (1, Some("salida"), Some(UNIRSE)));
    solo_ellos(&h[0], bot, rey);
    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(e.orden(bot), None);
    assert!(e.n.estado().militar.convocatoria_de(bot).is_none());

    // Otra vez a la convocatoria; el Líder la cancela: el objetivo desaparece y queda sin orden.
    e.ordena(rey, &[bot], TipoOrden::Unirse, Objetivo::Convocatoria(conv));
    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(e.orden(bot).map(|o| o.unido), Some(true));
    mc::ok(&mut e.n, "capi", Comando::CancelarConvocatoria { heroe: lider });
    assert_eq!(e.orden(bot), None);
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[1])), (2, Some("objetivo")));
    solo_ellos(&h[1], bot, rey);
}

#[test]
fn si_la_convocatoria_parte_el_contrato_y_la_orden_unirse_siguen_con_el_ejercito_nuevo_hasta_que_sale() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, dentro) = (e.rey, e.bot("bot-1"));
    let (lider, conv) = convocatoria_de_capi(&mut e);
    assert!(e.contratar(rey, dentro, Trabajo::Temporal, Some(7)).aceptada());
    e.ordena(rey, &[dentro], TipoOrden::Unirse, Objetivo::Convocatoria(conv));
    e.n.avanzar_hasta(e.n.ahora());
    let antes_dentro = e.orden(dentro).unwrap();
    assert!(antes_dentro.unido);

    // La convocatoria parte: el ejército que nace es aquello que acompañaban. Sigue el contrato, que es de la Facción, y la orden pasa a él; no caduca nada.
    let ejercito = mc::ok(&mut e.n, "capi", Comando::PartirConvocatoria { heroe: lider, caravana_fundacion: None }).creadas[0];
    let nuevo = Objetivo::Ejercito(ejercito);
    assert_eq!(mc::contrato(&e.n, dentro).map(|c| (c.trabajo, c.objetivo)), Some((Trabajo::Temporal, Objetivo::Faccion(1))));
    assert_eq!(e.orden(dentro), Some(Orden { objetivo: nuevo, ..antes_dentro }));
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());
    assert!(e.n.ejercito(ejercito).is_some_and(|x| x.columna.participa(dentro)), "«dentro» partió con él");

    // Al separarse después del ejército, la orden caduca por salida y no queda ninguna.
    mc::ok(&mut e.n, "admin", Comando::SepararseDelEjercito { heroe: dentro });
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0]), h[0].dato("tipo")), (1, Some("salida"), Some(UNIRSE)));
    solo_ellos(&h[0], dentro, rey);
    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(e.orden(dentro), None);
}

#[test]
fn al_disolverse_un_ejercito_la_orden_unirse_de_quien_iba_en_el_acaba_y_no_queda_ninguna() {
    const SALE_A_LOS: i64 = 150_000;
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, bot) = (e.rey, e.bot("bot-1"));
    let (lider, conv) = convocatoria_de_capi(&mut e);
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(7)).aceptada());
    e.ordena(rey, &[bot], TipoOrden::Unirse, Objetivo::Convocatoria(conv));
    let ejercito = mc::ok(&mut e.n, "capi", Comando::PartirConvocatoria { heroe: lider, caravana_fundacion: None }).creadas[0];
    assert_eq!(e.que_hace(bot), Some((TipoOrden::Unirse, Objetivo::Ejercito(ejercito))));
    // El Líder se desconecta y sale del mundo; después, él: el ejército se disuelve.
    let t = e.n.ahora();
    mc::ok(&mut e.n, "capi", Comando::Desconectarse { heroe: lider });
    e.n.avanzar_hasta(t + SALE_A_LOS);
    mc::ok(&mut e.n, "admin", Comando::Desconectarse { heroe: bot });
    e.n.avanzar_hasta(t + 2 * SALE_A_LOS);
    assert!(e.n.ejercito(ejercito).is_none(), "se disolvió");
    assert_eq!(e.orden(bot), None);
    let h = mc::hechos(&e.n, "mercenarios.orden_caducada");
    assert_eq!((h.len(), motivo(&h[0]), h[0].dato("tipo")), (1, Some("objetivo"), Some(UNIRSE)));
}

#[test]
fn el_general_que_convoca_manda_unirse_a_su_convocatoria_a_un_mercenario_del_pool_y_el_gobernador_no() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador) = (e.rey, e.fundador);
    let general = e.con_cargo("gen", Cargo::General);
    let (del_pool, otro) = (e.bot("bot-1"), e.bot("bot-2"));
    for b in [del_pool, otro] {
        assert!(e.contratar(rey, b, Trabajo::Temporal, Some(7)).aceptada());
    }
    assert_eq!(e.orden(del_pool), None, "en el pool, sin orden");
    mc::ok(&mut e.n, "admin", Comando::EntrarEnCampamento { campamento: 0, heroe: general });
    // El General convoca un ejército en el campamento 0 y suma a su convocatoria al del pool; la de otro Líder no es suya.
    let escuadra = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: general, tropa: Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    let suya = mc::ok(&mut e.n, "gen", Comando::ConvocarEjercito { heroe: general, escuadras: vec![escuadra], carga: vec![], politica: Politica::Aceptar }).creadas[0];
    let (_, de_capi) = convocatoria_de_capi(&mut e);
    assert_eq!(e.codigo(general, &[del_pool], TipoOrden::Unirse, Objetivo::Convocatoria(de_capi)), rechazos::MERCENARIO_SIN_ALCANCE, "la del Líder de otro, no");
    assert_eq!(e.codigo(fundador, &[del_pool], TipoOrden::Unirse, Objetivo::Convocatoria(suya)), rechazos::MERCENARIO_SIN_ALCANCE, "el Gobernador no manda unirse");
    e.ordena(general, &[del_pool], TipoOrden::Unirse, Objetivo::Convocatoria(suya));
    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(e.orden(del_pool).map(|o| (o.tipo, o.objetivo, o.dada_por, o.puesto, o.unido)), Some((TipoOrden::Unirse, Objetivo::Convocatoria(suya), general, Some(Puesto::General(e.plaza)), true)));
    assert!(e.n.convocatoria(suya).unwrap().integrantes.iter().any(|i| i.heroe == del_pool), "el del pool se une a la convocatoria del General");
    assert_eq!(e.orden(otro), None);
}

// ───────────────────────────── Terminar la orden ─────────────────────────────

fn terminar(heroe: u64, mercenarios: &[u64]) -> Comando {
    Comando::TerminarOrdenMercenario { heroe, mercenarios: mercenarios.to_vec() }
}

#[test]
fn terminar_la_orden_de_un_contrato_de_plaza_lo_deja_sin_orden_y_avisa_a_quien_la_dio_y_al_mercenario() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, gob) = (e.rey, e.plaza, e.gobernador("gob"));
    let (a, b) = (e.bot("bot-1"), e.bot("bot-2"));
    for x in [a, b] {
        assert!(e.contratar(rey, x, Trabajo::Temporal, Some(7)).aceptada());
    }
    e.ordena(gob, &[a], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    e.ordena(rey, &[b], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    // Quien tiene rango para sustituir una orden, la termina; la del Rey, no el Gobernador.
    mc::ok(&mut e.n, "gob", terminar(gob, &[a]));
    assert_eq!(e.orden(a), None, "sin orden: vuelve a ser un disponible de su plaza");
    let h = mc::hechos(&e.n, "mercenarios.orden_terminada");
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].dato("mercenario"), h[0].dato("ordenante"), h[0].dato("tipo")), (Some(a as i64), Some(gob as i64), Some(GUARDAR)));
    assert_eq!((h[0].heroes.clone(), h[0].facciones.clone()), (oyen(&[a, gob]), vec![]));
    assert_eq!(mc::rechazo(&mut e.n, "gob", terminar(gob, &[b])), rechazos::MERCENARIO_ORDEN_DE_MAS_RANGO);
    assert!(e.orden(b).is_some());
    // El Rey, sí; y se oye a quien la dio, que es él.
    mc::ok(&mut e.n, "rey", terminar(rey, &[b]));
    assert_eq!(e.orden(b), None);
    assert_eq!(mc::hechos(&e.n, "mercenarios.orden_terminada").len(), 2);
}

#[test]
fn terminar_pide_lista_contrato_alcance_y_orden_y_es_todo_o_nada() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza, gob) = (e.rey, e.plaza, e.gobernador("gob"));
    let otra = e.otra_plaza(m);
    let sin_cargo = e.ciudadano("ana");
    let (con_orden, otro_con_orden, sin_orden, sin_contrato, de_la_otra) = (e.bot("bot-1"), e.bot("bot-2"), e.bot("bot-3"), e.bot("bot-4"), e.bot("bot-5"));
    for b in [con_orden, otro_con_orden, sin_orden] {
        assert!(e.contratar(rey, b, Trabajo::Temporal, Some(7)).aceptada());
    }
    mc::residir_en(&mut e.n, rey, otra);
    assert!(e.contratar(rey, de_la_otra, Trabajo::Temporal, Some(7)).aceptada());
    mc::residir_en(&mut e.n, rey, plaza);
    e.ordena(rey, &[con_orden, otro_con_orden], TipoOrden::Guardar, Objetivo::Plaza(plaza));
    e.ordena(rey, &[de_la_otra], TipoOrden::Guardar, Objetivo::Plaza(otra));

    let lista = rechazos::MERCENARIO_LISTA_INVALIDA;
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[])), lista, "vacía");
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[con_orden, con_orden])), lista, "con un repetido");
    let bots: Vec<u64> = (0..17).map(|k| 1_000 + k).collect();
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &bots)), lista, "de diecisiete");
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[sin_contrato])), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[999_999])), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(mc::rechazo(&mut e.n, "ana", terminar(sin_cargo, &[con_orden])), rechazos::MERCENARIO_SIN_ALCANCE, "sin cargo ni haberlo contratado");
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[sin_orden])), rechazos::MERCENARIO_SIN_ORDEN, "no tiene orden que terminar");
    assert_eq!(mc::rechazo(&mut e.n, "gob", terminar(gob, &[de_la_otra])), rechazos::MERCENARIO_SIN_ALCANCE, "el contrato de otra plaza no es suyo");
    // Todo o nada: con uno que falla en la lista, no se termina ninguna.
    let (mensaje, antes) = (e.n.version(), [e.orden(con_orden), e.orden(otro_con_orden)]);
    assert_eq!(mc::rechazo(&mut e.n, "rey", terminar(rey, &[con_orden, sin_orden, otro_con_orden])), rechazos::MERCENARIO_SIN_ORDEN);
    assert_eq!([e.orden(con_orden), e.orden(otro_con_orden)], antes);
    assert_eq!(e.n.version(), mensaje);
    assert!(mc::hechos(&e.n, "mercenarios.orden_terminada").is_empty());
    // Sin el que falla, las termina las dos.
    mc::ok(&mut e.n, "rey", terminar(rey, &[con_orden, otro_con_orden]));
    assert_eq!([e.orden(con_orden), e.orden(otro_con_orden)], [None, None]);
    assert_eq!(mc::hechos(&e.n, "mercenarios.orden_terminada").len(), 2);
}

#[test]
fn terminar_unirse_saca_al_mercenario_de_la_convocatoria_y_no_vuelve_a_unirse() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, bot) = (e.rey, e.bot("bot-1"));
    let (_, conv) = convocatoria_de_capi(&mut e);
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(7)).aceptada());
    e.ordena(rey, &[bot], TipoOrden::Unirse, Objetivo::Convocatoria(conv));
    e.n.avanzar_hasta(e.n.ahora());
    assert!(e.n.convocatoria(conv).unwrap().integrantes.iter().any(|i| i.heroe == bot));

    mc::ok(&mut e.n, "rey", terminar(rey, &[bot]));
    assert_eq!(e.orden(bot), None);
    assert!(e.n.estado().militar.convocatoria_de(bot).is_none(), "sale de la convocatoria");
    e.n.avanzar_hasta(e.n.ahora() + 10 * MS_POR_MINUTO);
    assert!(e.n.convocatoria(conv).unwrap().integrantes.iter().all(|i| i.heroe != bot), "no vuelve a unirse");
    assert_eq!(mc::hechos(&e.n, "mercenarios.orden_terminada").len(), 1);
}

#[test]
fn al_cumplir_un_ataque_a_bandidos_el_mercenario_queda_sin_orden() {
    let m = con_mundo!();
    mc::motor_libre();
    let mut e = E::nuevo(m);
    let (rey, bot) = (e.rey, e.bot("bot-1"));
    let donde = claro(&e, m);
    let bandidos = bandidos(&mut e, m, donde, 1);
    assert!(e.contratar(rey, bot, Trabajo::Temporal, Some(7)).aceptada());
    e.ordena(rey, &[bot], TipoOrden::Atacar, Objetivo::Bandidos(bandidos));
    for _ in 0..2400 {
        if !mc::hechos(&e.n, "mercenarios.orden_cumplida").is_empty() {
            break;
        }
        e.n.avanzar_hasta(e.n.ahora() + HORA / 60);
    }
    // El motor ataca al llegar; con eso se cumple la orden, se destruyan los bandidos o no.
    let h = mc::hechos(&e.n, "mercenarios.orden_cumplida");
    assert_eq!(h.len(), 1);
    solo_ellos(&h[0], bot, rey);
    assert_eq!(h[0].dato("tipo"), Some(ATACAR));
    assert_eq!(e.orden(bot), None);
    assert!(mc::hechos(&e.n, "mercenarios.orden_caducada").is_empty());
}

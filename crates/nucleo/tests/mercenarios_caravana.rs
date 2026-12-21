//! Los mercenarios en la escolta de una caravana: un solo ente (Peticiones del playtest del 2026-12-07, §7; Mercenarios_Por_Contrato §6.9). Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::Recurso;
use base::{Instante, Punto, MS_POR_MINUTO};
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Objetivo, TipoOrden, Trabajo};
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use militar::catalogo::Tropa;
use std::sync::Arc;
use nucleo::{rechazos, Comando, Nucleo, ObjetivoAtaque};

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

const MIN: Instante = MS_POR_MINUTO;

/// La Facción 1 con su Rey, su plaza (junto al campamento 0) y otra plaza suya más lejos, a donde van las caravanas.
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    destino: u64,
    mercados: bool,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::con(m, mc::nucleo(m))
    }

    fn con(m: &M, mut n: Nucleo) -> Self {
        mc::motor_libre();
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 0, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        mc::ok(&mut n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let destino = fundar(&mut n, "fundador-b", 1, sitio);
        E { n, rey, plaza, destino, mercados: false }
    }

    /// Una caravana de la plaza, en el taller (donde se arma su escolta), con un carro con buey, fuera del reparto automático y con cobre en el almacén para cargarla.
    fn caravana(&mut self) -> u64 {
        let plaza = self.plaza;
        if !self.mercados {
            for p in [plaza, self.destino] {
                mc::ok(&mut self.n, "admin", Comando::DarRecursos { asentamiento: p, recurso: Recurso::Madera, cantidad: 350_000 });
                mc::ok(&mut self.n, "admin", Comando::AnadirEdificio { asentamiento: p, tipo: Tipo::Mercado });
            }
            self.n.avanzar_hasta(self.n.ahora() + 9 * 60 * MIN);
            self.mercados = true;
        }
        mc::ok(&mut self.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Cobre, cantidad: 100_000 });
        self.n.avanzar_hasta(self.n.ahora() + 11 * MIN);
        let k = mc::ok(&mut self.n, "admin", Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
        mc::ok(&mut self.n, "admin", Comando::ReservarCaravana { caravana: k, reservada: true });
        mc::ok(&mut self.n, "admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
        mc::ok(&mut self.n, "admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
        k
    }

    /// Un mercenario que el Rey contrata siete días y manda guardar `caravana`.
    fn escolta(&mut self, cuenta: &str, caravana: u64) -> u64 {
        let bot = mc::mercenario_ofrecido(&mut self.n, cuenta, 0);
        let r = mc::contratar(&mut self.n, self.rey, bot, Trabajo::Temporal, Some(7), None);
        assert!(r.aceptada(), "{r:?}");
        let rey = self.rey;
        let r = mc::dar(&mut self.n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![bot], tipo: TipoOrden::Guardar, objetivo: Objetivo::Caravana(caravana) });
        assert!(r.aceptada(), "{r:?}");
        bot
    }

    fn hasta(&mut self, listo: impl Fn(&Nucleo) -> bool) {
        for _ in 0..2400 {
            if listo(&self.n) {
                return;
            }
            self.n.avanzar_hasta(self.n.ahora() + MIN);
        }
        panic!("no llegó a cumplirse en 40 horas de mundo");
    }

    fn donde(&self, h: u64) -> Ubicacion {
        self.n.heroe(h).unwrap().heroe.presencia.ubicacion
    }

    fn lleva(&self, k: u64) -> Vec<u64> {
        self.n.estado().comercio.caravana(k).unwrap().escolta_mercenarios.clone()
    }

    /// Una columna de la Facción 2 con la tropa dada, junto a `p`, que ataca a `caravana` declarando la guerra: devuelve la respuesta.
    fn asalta(&mut self, caravana: u64, p: Punto) -> nucleo::Respuesta {
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, "beto", 2, Punto::new(p.x + 1_000, p.y), 500, 350_000).unwrap();
        let heroe = self.n.ejercito(col).unwrap().columna.lider;
        for tropa in [Tropa::ArquerosCompuesto, Tropa::EspadachinesBronce] {
            mc::ok(&mut self.n, "admin", Comando::DarEscuadra { heroe, tropa, cantidad: 15 });
        }
        mc::dar(&mut self.n, "beto", Comando::Atacar { heroe, objetivo: ObjetivoAtaque::Caravana(caravana), declara_guerra: true })
    }

    /// Una caravana en ruta con `bot` dentro, ya con su tropa: el mercenario de la plaza se mete con `anadir` antes de salir.
    fn sale_con(&mut self, k: u64, bot: u64) {
        self.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
        self.sale(k);
    }

    fn sale(&mut self, k: u64) {
        if self.n.estado().comercio.caravana(k).unwrap().estado == EstadoCaravana::EnTaller {
            mc::ok(&mut self.n, "admin", Comando::TerminarCaravana { caravana: k });
        }
        let r = mc::ok(&mut self.n, "admin", Comando::PrepararCaravana { caravana: k, destino: self.destino, carga: vec![(Recurso::Cobre, 1_000)], salir_en: None, escolta: None });
        assert!(r.aceptada());
        self.hasta(|n| n.estado().comercio.caravana(k).unwrap().estado == EstadoCaravana::EnTransito);
    }
}

#[test]
fn el_mercenario_presente_entra_con_la_caravana_parada_y_se_quita_y_se_pone_por_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, k) = (e.rey, e.caravana());
    let bot = e.escolta("bot-a", k);
    let ajeno = mc::firmante(&mut e.n, "otro", 1, 0, mc::ORO, Controlador::Humano);
    let anadir = |heroe, mercenario| Comando::AnadirMercenarioACaravana { heroe, caravana: k, mercenario };
    let quitar = |heroe, mercenario| Comando::QuitarMercenarioDeCaravana { heroe, caravana: k, mercenario };

    // Aún en su campamento: no está presente en la plaza.
    assert_eq!(mc::rechazo(&mut e.n, "rey", anadir(rey, bot)), rechazos::MERCENARIO_NO_ESTA_PRESENTE);
    assert!(e.lleva(k).is_empty());

    // Llega a la plaza y, con la caravana parada en su origen, entra directamente (camino 2).
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Caravana(k), vec![bot]));
    let columna = e.n.estado().ejercito_de_heroe(bot).expect("conserva su columna");
    assert!(!e.n.en_el_mapa(columna), "su columna sale del mapa con el ente");
    assert_eq!(mc::hechos(&e.n, "mercenarios.entra_en_caravana").len(), 1);

    // Quitarlo: solo quien lo puso. Un ajeno no lo alcanza; el Rey lo deja en la plaza.
    assert_eq!(mc::rechazo(&mut e.n, "otro", quitar(ajeno, bot)), rechazos::MERCENARIO_SIN_ALCANCE);
    mc::ok(&mut e.n, "rey", quitar(rey, bot));
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Asentamiento(e.plaza as u32), vec![]));
    assert_eq!(mc::rechazo(&mut e.n, "rey", quitar(rey, bot)), rechazos::MERCENARIO_NO_VA_EN_LA_CARAVANA);
    assert_eq!(mc::hechos(&e.n, "mercenarios.sale_de_caravana").len(), 1);

    // Ponerlo: el ajeno no puede mandarlo; el Rey sí; y a quien ya va dentro no se le vuelve a meter.
    assert_eq!(mc::rechazo(&mut e.n, "otro", anadir(ajeno, bot)), rechazos::MERCENARIO_SIN_ALCANCE);
    mc::ok(&mut e.n, "rey", anadir(rey, bot));
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Caravana(k), vec![bot]));
    mc::sin_cambios(&mut e.n, "rey", anadir(rey, bot));

    // Con la caravana ya en ruta no se arma: ni se mete ni se saca en el origen.
    e.sale(k);
    let otro = e.escolta("bot-b", k);
    assert_eq!(mc::rechazo(&mut e.n, "rey", anadir(rey, otro)), rechazos::CARAVANA_NO_DISPONIBLE);
}


#[test]
fn descartar_la_caravana_del_taller_deja_a_su_mercenario_en_la_plaza_y_sin_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    mc::ok(&mut e.n, "admin", Comando::DisolverCaravana { caravana: k });
    assert!(e.n.caravana(k).is_none());
    assert_eq!(e.donde(bot), Ubicacion::Asentamiento(e.plaza as u32), "sale en la plaza, no al mapa");
    assert_eq!(mc::contrato(&e.n, bot).unwrap().orden, None, "ya no guarda una caravana que no existe");
}

#[test]
fn terminar_la_orden_de_guardar_la_caravana_lo_saca_de_ella_y_lo_deja_sin_orden() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, k) = (e.rey, e.caravana());
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Caravana(k), vec![bot]));

    mc::ok(&mut e.n, "rey", Comando::TerminarOrdenMercenario { heroe: rey, mercenarios: vec![bot] });
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Asentamiento(e.plaza as u32), vec![]), "sale de la caravana como si lo quitaran");
    assert_eq!(mc::contrato(&e.n, bot).unwrap().orden, None, "un temporal no tiene orden inicial");
    assert_eq!(mc::hechos(&e.n, "mercenarios.sale_de_caravana").len(), 1);
    assert_eq!(mc::hechos(&e.n, "mercenarios.orden_terminada").len(), 1);
}

#[test]
fn en_ruta_el_mercenario_alcanza_la_caravana_y_entra_a_radio_de_encuentro_y_sale_al_mapa_donde_esta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    e.sale(k);
    let fin0 = e.n.estado().comercio.caravana(k).unwrap().plan.as_ref().unwrap().fin().unwrap();
    let bot = e.escolta("bot-a", k);
    assert!(e.lleva(k).is_empty());

    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    let t = e.n.ahora();
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Caravana(k), vec![bot]));
    assert!(e.n.estado().comercio.caravana(k).unwrap().escolta.is_empty(), "ya no cede tropa: entra con su columna");
    let columna = e.n.estado().ejercito_de_heroe(bot).unwrap();
    assert!(!e.n.en_el_mapa(columna), "fuera del mapa: nadie la ve ni la ataca");
    let radio = e.n.estado().reglas.economia.militar.logistica.radio_encuentro;
    let (aqui, ella) = (e.n.ejercito(columna).unwrap().posicion, e.n.posicion_de_caravana(k, t).unwrap());
    assert!(aqui.dist(ella) <= radio + 30_000, "entró al alcanzarla, a {} de ella (radio {radio})", aqui.dist(ella));
    // Su columna es más rápida que el carro: la caravana sigue a su ritmo.
    assert_eq!(e.n.estado().comercio.caravana(k).unwrap().plan.as_ref().unwrap().fin(), Some(fin0));

    // Quitarlo en ruta lo deja en el mapa, donde está la caravana, con su columna.
    let rey = e.rey;
    mc::ok(&mut e.n, "rey", Comando::QuitarMercenarioDeCaravana { heroe: rey, caravana: k, mercenario: bot });
    assert!(matches!(e.donde(bot), Ubicacion::Columna(_)) && e.n.en_el_mapa(columna));
    assert!(e.n.ejercito(columna).unwrap().posicion.dist(e.n.posicion_de_caravana(k, e.n.ahora()).unwrap()) <= 1_000);
}

#[test]
fn la_caravana_viaja_a_la_velocidad_del_mas_lento_y_reescala_su_plan_al_salir_uno() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (k, otra) = (e.caravana(), e.caravana());
    // El mercenario, con la tropa más lenta del catálogo, entra con la caravana parada.
    let reglas = militar::Reglas::cargar();
    let lenta = *militar::catalogo::TROPAS.iter().min_by_key(|&&t| reglas.tropas.tropa(t).velocidad).unwrap();
    let bot = e.escolta("bot-a", k);
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: lenta, cantidad: 10 });
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    e.sale(k);
    e.sale(otra);
    let duracion = |e: &E, c: u64| {
        let p = e.n.estado().comercio.caravana(c).unwrap().plan.as_ref().unwrap();
        p.fin().unwrap() - p.inicio().unwrap()
    };
    assert!(duracion(&e, k) > duracion(&e, otra), "con el más lento dentro tarda más que la misma caravana sola: {} contra {}", duracion(&e, k), duracion(&e, otra));
    let fin1 = e.n.estado().comercio.caravana(k).unwrap().plan.as_ref().unwrap().fin().unwrap();
    let rey = e.rey;
    mc::ok(&mut e.n, "rey", Comando::QuitarMercenarioDeCaravana { heroe: rey, caravana: k, mercenario: bot });
    let fin2 = e.n.estado().comercio.caravana(k).unwrap().plan.as_ref().unwrap().fin().unwrap();
    assert!(fin2 < fin1, "al salir se reescala a la del carro: {fin1} -> {fin2}");
}

#[test]
fn en_viaje_suelto_sale_en_la_plaza_al_volver_y_no_vuelve_a_entrar_y_come_de_su_columna() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.sale_con(k, bot);
    let columna = e.n.estado().ejercito_de_heroe(bot).unwrap();
    // Come de los víveres de su propia columna mientras va dentro.
    let v0 = e.n.ejercito(columna).unwrap().columna.viveres.valor_en(e.n.ahora());
    e.n.avanzar_hasta(e.n.ahora() + 30 * MIN);
    assert!(e.n.ejercito(columna).unwrap().columna.viveres.valor_en(e.n.ahora()) < v0, "sus víveres bajan");
    assert_eq!(e.lleva(k), vec![bot]);

    // Al volver a casa sale dentro de la plaza; sin su orden, no vuelve a entrar aunque la vea parada.
    e.hasta(|n| n.estado().comercio.caravana(k).unwrap().estado == EstadoCaravana::Disponible);
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Asentamiento(e.plaza as u32), vec![]));
    e.n.avanzar_hasta(e.n.ahora() + 60 * MIN);
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Asentamiento(e.plaza as u32), vec![]));
}

#[test]
fn con_encargo_sigue_dentro_vuelta_tras_vuelta_y_sale_en_la_plaza_al_acabar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    let parada = |recoger: &[(Recurso, i64)]| comercio::encargo::Parada {
        recoger: recoger.iter().map(|&(recurso, cantidad)| comercio::encargo::LineaRecoger { recurso, cantidad, precio_max: None }).collect(),
        ..Default::default()
    };
    let destino = e.destino;
    mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
    mc::ok(&mut e.n, "admin", Comando::EncargarCaravana { caravana: k, destino, modo: comercio::encargo::Modo::Ruta, salir_en: None, en_origen: parada(&[(Recurso::Cobre, 1_000)]), en_destino: Default::default(), mas: vec![] });
    // Dos vueltas completas: vuelve a esperar en su origen con el encargo y el mercenario sigue dentro.
    for _ in 0..2 {
        e.hasta(|n| n.estado().comercio.caravana(k).unwrap().estado == EstadoCaravana::EnTransito);
        e.hasta(|n| {
            let c = n.estado().comercio.caravana(k).unwrap();
            c.estado == EstadoCaravana::Esperando && c.encargo.as_ref().is_some_and(|x| x.punta == comercio::encargo::Punta::Origen)
        });
        assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Caravana(k), vec![bot]));
    }
    // Al acabar el encargo sale dentro de la plaza.
    mc::ok(&mut e.n, "admin", Comando::CancelarEncargo { caravana: k });
    assert_eq!((e.donde(bot), e.lleva(k)), (Ubicacion::Asentamiento(e.plaza as u32), vec![]));
}

#[test]
fn si_su_contrato_acaba_en_ruta_sale_al_mapa_donde_esta_la_caravana() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.sale_con(k, bot);
    e.n.avanzar_hasta(e.n.ahora() + 20 * MIN);
    let columna = e.n.estado().ejercito_de_heroe(bot).unwrap();
    let rey = e.rey;
    mc::ok(&mut e.n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario: bot });
    assert!(e.lleva(k).is_empty(), "ya no va en la caravana");
    assert!(!matches!(e.donde(bot), Ubicacion::Caravana(_)));
    let _ = columna;
}

#[test]
fn el_mercenario_defiende_con_la_escolta_en_el_combate_numerico_y_cuenta_como_escolta_de_heroe() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    let sin = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 15 }).creadas[0];
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    e.sale(k);
    let aqui = e.n.posicion_de_caravana(k, e.n.ahora()).unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let antes = e.n.heroe(bot).unwrap().heroe.escuadra(sin).unwrap().cantidad;
    let r = e.asalta(k, aqui);
    assert!(r.aceptada(), "{r:?}");
    let hecho = mc::hechos(&e.n, "combate.caravana_interceptada").into_iter().chain(mc::hechos(&e.n, "combate.caravana_resiste")).next().expect("hubo combate");
    let dato = |c: &str| hecho.datos.iter().find(|(k, _)| *k == c).map(|(_, v)| *v).unwrap();
    assert!(dato("defensa") > 0, "defiende la tropa del mercenario");
    assert!(e.n.heroe(bot).unwrap().heroe.escuadra(sin).unwrap().cantidad < antes, "y sufre bajas como la escolta");
}

#[test]
fn la_foto_lleva_a_los_mercenarios_de_la_caravana_y_su_ubicacion_sin_cambiar_la_magia() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    let reglas = e.n.estado().reglas.clone();
    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let vuelta = nucleo::Estado::deserializar(&bytes, &reglas, &e.n.estado().mundo_hash.clone()).unwrap();
    assert_eq!(vuelta.comercio.caravana(k).unwrap().escolta_mercenarios, vec![bot]);
    assert_eq!(vuelta.militar.heroes[&bot].heroe.presencia.ubicacion, Ubicacion::Caravana(k));
    assert_eq!(vuelta.serializar(), bytes);
}

#[test]
fn en_una_batalla_de_unity_el_ticket_lleva_al_mercenario_con_su_tropa_y_su_columna_en_el_bloqueo() {
    let m = con_mundo!();
    let mut e = E::con(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 15 });
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    e.sale(k);
    let aqui = e.n.posicion_de_caravana(k, e.n.ahora()).unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let r = e.asalta(k, aqui);
    assert!(r.aceptada(), "{r:?}");
    let b = e.n.batallas().next().expect("se abrió una batalla");
    let columna = e.n.estado().ejercito_de_heroe(bot).unwrap();
    let defensor = b.ticket.defensor.participantes.iter().find(|p| p.heroe == bot).expect("el mercenario defiende");
    assert!(defensor.escuadras.iter().any(|x| x.efectivos > 0), "con su tropa");
    assert!(b.bloqueo.ejercitos.contains(&columna), "su columna queda bloqueada con la batalla");
}

#[test]
fn una_caravana_con_mercenario_cuenta_como_escoltada_para_el_acoso_de_bandidos_y_su_tropa_sufre_bajas() {
    let m = con_mundo!();
    let radio = combate::Reglas::cargar().bandidos.radio_ataque_caravana;
    let mut e = E::con(m, mc::nucleo_con(m, |r| Arc::make_mut(&mut r.economia.combate).bandidos.radio_ataque_caravana = radio));
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 15 });
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    e.sale(k);
    // Un campamento de bandidos en el camino, al 40 % del plan (fuera de toda zona).
    let plan = e.n.estado().comercio.caravana(k).unwrap().plan.clone().unwrap();
    let (ini, fin) = (plan.inicio().unwrap(), plan.fin().unwrap());
    let donde = plan.posicion_en(ini + (fin - ini) * 4 / 10).unwrap();
    mc::ok(&mut e.n, "admin", Comando::ColocarBandidos { posicion: donde, nivel: 1 });
    e.hasta(|n| !mc::hechos(n, "bandidos.caravana_saqueada").is_empty() || !mc::hechos(n, "bandidos.saqueo_rechazado").is_empty());
    let hecho = mc::hechos(&e.n, "bandidos.caravana_saqueada").into_iter().chain(mc::hechos(&e.n, "bandidos.saqueo_rechazado")).next().unwrap();
    let bajas = hecho.datos.iter().find(|(c, _)| *c == "bajasEscolta").map(|(_, v)| *v).unwrap();
    assert!(bajas > 0, "defendió su tropa: {hecho:?}");
}

#[test]
fn si_la_caravana_se_destruye_el_mercenario_sale_al_mapa_donde_estaba() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 5 });
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    e.sale(k);
    // A mitad de camino, fuera de toda zona, una columna fuerte la asalta: su único carro cae y la caravana desaparece.
    let plan = e.n.estado().comercio.caravana(k).unwrap().plan.clone().unwrap();
    let (ini, fin) = (plan.inicio().unwrap(), plan.fin().unwrap());
    e.n.avanzar_hasta(ini + (fin - ini) / 2);
    let aqui = e.n.posicion_de_caravana(k, e.n.ahora()).unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    let r = e.asalta(k, aqui);
    assert!(r.aceptada(), "{r:?}");
    assert!(e.n.estado().comercio.caravana(k).is_none(), "la caravana ya no existe");
    let columna = e.n.estado().ejercito_de_heroe(bot).unwrap();
    assert!(matches!(e.donde(bot), Ubicacion::Columna(_)) && e.n.en_el_mapa(columna));
    assert!(e.n.ejercito(columna).unwrap().posicion.dist(aqui) <= 5_000, "donde estaba la caravana");
}

#[test]
fn si_la_plaza_se_conquista_el_mercenario_de_su_caravana_sale_al_mapa_y_no_pasa_al_conquistador() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    // El Rey reside en la otra plaza: su contrato no acaba con la caída de la del origen, y solo la conquista saca al mercenario de la caravana.
    let (rey, destino) = (e.rey, e.destino);
    mc::residir_en(&mut e.n, rey, destino);
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    // La plaza (protegida el primer día) cae en manos de la Facción 2 con la caravana parada dentro.
    let plaza = e.plaza;
    e.n.avanzar_hasta(e.n.protegida_hasta(plaza).expect("la fundación la protege"));
    let pos = e.n.estado().asentamientos[&plaza].posicion;
    let atacante = e.n.crear_ejercito(e.n.ahora(), "beto", 2, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(atacante).unwrap().columna.lider;
    for tropa in [Tropa::EspadachinesBronce, Tropa::ArquerosCompuesto] {
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa, cantidad: militar::Reglas::cargar().tropas.tropa(tropa).unidades });
    }
    mc::ok(&mut e.n, "beto", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    let convocatoria = e.n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max().expect("un asedio convoca");
    e.n.avanzar_hasta(convocatoria);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2, "la plaza cambió de dueño");
    assert!(e.lleva(k).is_empty(), "la caravana traspasada ya no lleva al mercenario");
    assert!(matches!(e.donde(bot), Ubicacion::Columna(_)), "sale al mapa, ni en la plaza enemiga ni en la caravana: {:?}", e.donde(bot));
}

#[test]
fn una_caravana_con_mercenarios_dentro_no_se_engancha_a_un_ejercito() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let k = e.caravana();
    let bot = e.escolta("bot-a", k);
    e.hasta(|n| matches!(n.heroe(bot).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_)));
    let pos = e.n.estado().asentamientos[&e.plaza].posicion;
    let ej = e.n.crear_ejercito(e.n.ahora(), "ana", 1, Punto::new(pos.x + 1_000, pos.y), 500, 350_000).unwrap();
    let lider = e.n.ejercito(ej).unwrap().columna.lider;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: lider, tropa: Tropa::EspadachinesBronce, cantidad: 10 });
    mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });
    assert_eq!(mc::rechazo(&mut e.n, "admin", Comando::AdjuntarCaravana { caravana: k, ejercito: ej }), rechazos::CARAVANA_CON_MERCENARIOS);
}

/// En el asalto a una caravana sola, las columnas mercenarias que van en ella no son el «ejército atacado» (ese es el segundo del bloqueo solo en ejército contra ejército): todas se tratan igual
/// y ninguna queda obligada a pelear.
#[test]
fn en_el_asalto_a_una_caravana_sola_ninguna_columna_mercenaria_es_el_ejercito_atacado() {
    let m = con_mundo!();
    let mut e = E::con(m, mc::nucleo_con(m, |r| r.batallas_en_unity = true));
    let k = e.caravana();
    let (a, b) = (e.escolta("bot-a", k), e.escolta("bot-b", k));
    for bot in [a, b] {
        mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 15 });
    }
    e.hasta(|n| [a, b].iter().all(|&h| matches!(n.heroe(h).unwrap().heroe.presencia.ubicacion, Ubicacion::Caravana(_))));
    e.sale(k);
    let aqui = e.n.posicion_de_caravana(k, e.n.ahora()).unwrap();
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Guerra) });
    assert!(e.asalta(k, aqui).aceptada());
    let bt = e.n.batallas().next().expect("se abrió una batalla");
    assert_eq!(bt.bloqueo.ejercitos.len(), 3, "el atacante y las dos columnas mercenarias");
    let id = bt.id;
    let t = e.n.ahora();
    for h in [a, b] {
        let r = e.n.aplicar_en(t, nucleo::Peticion::nueva("admin", &format!("baja-{h}"), Comando::BajarseDeBatalla { heroe: h, batalla: id }).de_admin());
        let rechazada = matches!(&r.resultado, nucleo::Resultado::Rechazada { codigo, .. } if *codigo == rechazos::BATALLA_OBLIGADA_A_PELEAR);
        assert!(!rechazada, "{h} no es el ejército atacado: {r:?}");
    }
}

mod comun;

use asentamiento::catalogo::Tipo;
use asentamiento::{Cargo, Recurso};
use base::{Punto, MS_POR_MINUTO};
use comercio::caravana::{Animal, TipoCarro};
use comun::mercenarios as mc;
use comun::real::{campamento, en_tierra, fundar, sitio_rico, M};
use mercenarios::{Objetivo, TipoOrden, Trabajo};
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::misiones::Dueno;
use nucleo::recurrentes::{Catalogo, Progreso};
use nucleo::{rechazos, Comando, Nucleo, ObjetivoAtaque, Relacion};
use std::collections::BTreeMap;
use std::sync::Arc;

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

struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    ajena: u64,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::con(m, mc::nucleo(m))
    }

    fn con(m: &M, mut n: Nucleo) -> Self {
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 0, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let sitio = sitio_rico(&n, &m.0, 0, 2);
        let ajena = fundar(&mut n, "gus", 2, sitio);
        E { n, rey, plaza, ajena }
    }

    fn contratado(&mut self, cuenta: &str, orden: Option<(TipoOrden, Objetivo)>) -> u64 {
        let bot = mc::mercenario_ofrecido(&mut self.n, cuenta, 0);
        let r = mc::contratar(&mut self.n, self.rey, bot, Trabajo::Temporal, Some(7), None);
        assert!(r.aceptada(), "{orden:?}: {r:?}");
        if let Some((tipo, objetivo)) = orden {
            let rey = self.rey;
            mc::ok(&mut self.n, "rey", Comando::OrdenarMercenario { heroe: rey, mercenarios: vec![bot], tipo, objetivo });
            mc::recoger(&mut self.n, bot);
        }
        bot
    }

    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        let heroe = mc::heroe_en(&mut self.n, cuenta, 0, Controlador::Humano);
        mc::ok(&mut self.n, "admin", Comando::FijarFaccionDeHeroe { heroe, faccion: Some(1) });
        heroe
    }

    fn ejercito(&mut self, cuenta: &str) -> (u64, u64) {
        let heroe = self.ciudadano(cuenta);
        let columna = mc::ok(&mut self.n, cuenta, Comando::SalirDelCampamento { campamento: 0, heroe, escuadras: vec![], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
        (heroe, columna)
    }

    fn sale_y_llega(&mut self, bot: u64, destino: Punto) -> u64 {
        self.n.avanzar_hasta(self.n.ahora());
        let columna = match self.n.estado().ejercito_de_heroe(bot) {
            Some(columna) => columna,
            None => mc::ok(&mut self.n, "admin", Comando::SalirDelCampamento { campamento: 0, heroe: bot, escuadras: vec![], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0],
        };
        mc::ok(&mut self.n, "admin", Comando::MarcharA { ejercito: columna, destino });
        let fin = self.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
        self.n.avanzar_hasta(fin);
        columna
    }

    fn caravanas(&mut self, cuantas: usize) -> Vec<u64> {
        let plaza = self.plaza;
        mc::ok(&mut self.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Madera, cantidad: 350_000 });
        mc::ok(&mut self.n, "admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
        self.n.avanzar_hasta(self.n.ahora() + 9 * 60 * MS_POR_MINUTO);
        mc::ok(&mut self.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Cobre, cantidad: 100_000 * cuantas as i64 });
        mc::dar(&mut self.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso: Recurso::Madera, cantidad: 100_000 * cuantas as i64 });
        (0..cuantas)
            .map(|_| {
                self.n.avanzar_hasta(self.n.ahora() + 11 * MS_POR_MINUTO);
                let k = mc::ok(&mut self.n, "admin", Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
                mc::ok(&mut self.n, "admin", Comando::ReservarCaravana { caravana: k, reservada: true });
                mc::ok(&mut self.n, "admin", Comando::AnadirCarro { caravana: k, tipo: TipoCarro::Basico });
                mc::ok(&mut self.n, "admin", Comando::AnadirAnimal { caravana: k, carro: 0, animal: Animal::Buey });
                mc::ok(&mut self.n, "admin", Comando::TerminarCaravana { caravana: k });
                k
            })
            .collect()
    }

    fn atalaya(&mut self) -> (u64, Punto) {
        let plaza = self.plaza;
        mc::ok(&mut self.n, "admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 2 });
        for _ in 0..14 {
            mc::dar(&mut self.n, "admin", Comando::AgrandarZona { asentamiento: plaza });
        }
        mc::ok(&mut self.n, "admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
        let centro = self.n.estado().asentamientos[&plaza].posicion;
        let sitio = Punto::new(centro.x + 16_000, centro.y);
        let columna = self.n.crear_ejercito(self.n.ahora(), "obrero", 1, sitio, 500, 100_000).unwrap();
        let maestro = self.n.ejercito(columna).unwrap().columna.lider;
        mc::ok(&mut self.n, "admin", Comando::FijarResidencia { heroe: maestro, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        mc::ok(&mut self.n, "admin", Comando::AsignarCargoLocal { heroe: maestro, asentamiento: plaza, cargo: Cargo::MaestroObras, designado: maestro });
        let av = mc::ok(&mut self.n, "admin", Comando::ColocarAvanzada { asentamiento: plaza, heroe: maestro, posicion: sitio }).creadas[0];
        while let Some(falta) = self.n.avanzada(av).and_then(|(_, a)| a.obra.as_ref().map(|o| o.falta())).filter(|f| !f.is_empty()) {
            for (recurso, cantidad) in falta {
                mc::dar(&mut self.n, "admin", Comando::DarSuministro { ejercito: columna, recurso, cantidad });
            }
            mc::ok(&mut self.n, "admin", Comando::EntregarMaterialesAAvanzada { ejercito: columna, avanzada: av });
        }
        let fin = self.n.avanzada(av).and_then(|(_, a)| a.obra.as_ref().and_then(|o| o.completa_en)).expect("la obra arrancó");
        self.hasta(fin);
        (av, sitio)
    }

    fn hasta(&mut self, fin: i64) {
        let plaza = self.plaza;
        while self.n.ahora() < fin {
            self.n.avanzar_hasta(fin.min(self.n.ahora() + 60 * MS_POR_MINUTO));
            for recurso in [Recurso::Madera, Recurso::Piedra, Recurso::Oro, Recurso::Trigo] {
                mc::dar(&mut self.n, "admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad: 400_000 });
            }
        }
    }

    fn se_desconecta(&mut self, cuenta: &str, heroe: u64, t: i64) {
        self.n.avanzar_hasta(t);
        mc::ok(&mut self.n, cuenta, Comando::Desconectarse { heroe });
    }

    fn mete_en(&mut self, bot: u64, plaza: u64) {
        self.n.avanzar_hasta(self.n.ahora());
        if let Some(columna) = self.n.estado().ejercito_de_heroe(bot) {
            let puerta = self.n.estado().asentamientos[&plaza].posicion;
            mc::ok(&mut self.n, "admin", Comando::MarcharA { ejercito: columna, destino: puerta });
            let fin = self.n.ejercito(columna).unwrap().plan.fin().expect("marcha");
            self.n.avanzar_hasta(fin);
            if self.n.estado().ejercito_de_heroe(bot).is_some() {
                mc::ok(&mut self.n, "admin", Comando::EntrarEnAsentamiento { asentamiento: plaza, heroe: bot });
            }
        } else {
            mc::ok(&mut self.n, "admin", Comando::ColocarHeroe { heroe: bot, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
        }
    }
}

#[test]
fn atacar_y_perseguir_piden_la_orden_atacar_de_ese_objetivo_y_atacar_declarando_la_guerra_se_rechaza_siempre() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (plaza, ajena) = (e.plaza, e.ajena);
    mc::ok(&mut e.n, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(Relacion::Guerra) });
    let aqui = en_tierra(&m.0, campamento(&m.0, 0), 40_000, 0);
    let t = e.n.ahora();
    let (x1, x2) = (e.n.crear_ejercito(t, "gus", 2, Punto::new(aqui.x + 500, aqui.y), 500, 100_000).unwrap(), e.n.crear_ejercito(t, "gus-2", 2, Punto::new(aqui.x - 500, aqui.y), 500, 100_000).unwrap());
    let mut bandidos = |posicion| mc::ok(&mut e.n, "admin", Comando::ColocarBandidos { posicion, nivel: 1 }).creadas[0];
    let (b1, b2) = (bandidos(en_tierra(&m.0, campamento(&m.0, 1), 40_000, 0)), bandidos(en_tierra(&m.0, campamento(&m.0, 2), 40_000, 0)));
    let (atacante, defensor) = (e.contratado("bot-a", Some((TipoOrden::Atacar, Objetivo::Bandidos(b1)))), e.contratado("bot-c", Some((TipoOrden::Guardar, Objetivo::Plaza(plaza)))));
    let atacar = |heroe, objetivo| Comando::Atacar { heroe, objetivo, declara_guerra: false };
    let perseguir = |heroe, objetivo| Comando::Perseguir { heroe, objetivo: militar::inspeccion::Objetivo::Ejercito(objetivo) };
    let sin_orden = rechazos::MERCENARIO_SIN_ORDEN;

    assert_eq!(mc::rechazo(&mut e.n, "bot-a", atacar(atacante, ObjetivoAtaque::Campamento(b2))), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-a", atacar(atacante, ObjetivoAtaque::Ejercito(x1))), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-a", atacar(atacante, ObjetivoAtaque::Asentamiento(ajena))), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-a", perseguir(atacante, x2)), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-c", atacar(defensor, ObjetivoAtaque::Campamento(b1))), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-a", atacar(atacante, ObjetivoAtaque::Campamento(b1))), rechazos::NO_AUTORIZADO);
}

#[test]
fn unirse_a_un_ejercito_o_a_una_convocatoria_pide_la_orden_unirse_de_ese_y_de_ningun_otro() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (plaza, rey) = (e.plaza, e.rey);
    let ((_, ej1), (_, ej2)) = (e.ejercito("ana"), e.ejercito("beto"));
    let sin_orden = rechazos::MERCENARIO_SIN_ORDEN;

    let bot = e.contratado("bot-1", Some((TipoOrden::Unirse, Objetivo::Ejercito(ej1))));
    assert_eq!(mc::rechazo(&mut e.n, "bot-1", Comando::UnirseEnCampo { heroe: bot, ejercito: ej2 }), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-1", Comando::UnirseEnCampo { heroe: bot, ejercito: ej1 }), rechazos::NO_AUTORIZADO);

    let perm = mc::mercenario_ofrecido(&mut e.n, "bot-2", 0);
    mc::ok(&mut e.n, "rey", Comando::ContratarMercenario { heroe: rey, mercenario: perm, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(plaza), pagar_con: None });
    let unirse = Comando::UnirseAEjercito { asentamiento: plaza, heroe: perm, ejercito: ej2, escuadras: vec![], carga: vec![] };
    assert_eq!(mc::rechazo(&mut e.n, "bot-2", unirse), sin_orden);

    let carla = e.ciudadano("carla");
    let c1 = mc::ok(&mut e.n, "carla", Comando::ConvocarEjercito { heroe: carla, escuadras: vec![], carga: vec![], politica: Politica::Aceptar }).creadas[0];
    let acompanante = e.contratado("bot-3", Some((TipoOrden::Unirse, Objetivo::Convocatoria(c1))));
    let con_ejercito = e.contratado("bot-4", Some((TipoOrden::Unirse, Objetivo::Ejercito(ej2))));
    let unirse = |heroe| Comando::UnirseAConvocatoria { heroe, convocatoria: c1, escuadras: vec![], carga: vec![] };
    assert_eq!(mc::rechazo(&mut e.n, "bot-4", unirse(con_ejercito)), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-3", unirse(acompanante)), rechazos::NO_AUTORIZADO);
}

#[test]
fn unirse_a_una_batalla_solo_con_la_orden_de_guardar_o_atacar() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (_, de_ana) = e.ejercito("ana");
    let acompana = e.contratado("bot-e", Some((TipoOrden::Unirse, Objetivo::Ejercito(de_ana))));
    let une = Comando::UnirseABatalla { heroe: acompana, batalla: 0, lado: None, escuadras: vec![] };
    assert_eq!(mc::rechazo(&mut e.n, "bot-e", une), rechazos::MERCENARIO_SIN_ORDEN);
}

#[test]
fn escoltar_una_caravana_pide_la_orden_guardar_de_esa_caravana() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let plaza = e.plaza;
    let [k, otra]: [u64; 2] = e.caravanas(2).try_into().unwrap();
    let sin_orden = rechazos::MERCENARIO_SIN_ORDEN;

    let defensor = e.contratado("bot-c", Some((TipoOrden::Guardar, Objetivo::Plaza(plaza))));

    let cede = e.contratado("bot-d", Some((TipoOrden::Guardar, Objetivo::Caravana(otra))));
    let escoltar = |caravana, heroe| Comando::AsignarEscolta { caravana, heroe, escuadras: vec![] };
    assert_eq!(mc::rechazo(&mut e.n, "bot-d", escoltar(k, cede)), sin_orden, "la orden es de otra caravana");
    assert_eq!(mc::rechazo(&mut e.n, "bot-c", escoltar(otra, defensor)), sin_orden, "guardar una plaza no es escoltar");
    assert_eq!(mc::rechazo(&mut e.n, "bot-d", escoltar(otra, cede)), rechazos::NO_AUTORIZADO);
    let partir = |caravana, heroe| Comando::PartirConvocatoria { heroe, caravana_fundacion: None, caravanas: vec![(caravana, vec![])] };
    assert_eq!(mc::rechazo(&mut e.n, "bot-d", partir(k, cede)), sin_orden, "sacarla al partir pide guardarla");
    assert_ne!(mc::rechazo(&mut e.n, "bot-d", partir(otra, cede)), sin_orden);
}

#[test]
fn guarnecer_una_avanzada_pide_guardarla() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (avanzada, _) = e.atalaya();
    let sin_orden = rechazos::MERCENARIO_SIN_ORDEN;
    let guarnecer = |heroe| Comando::GuarnecerAvanzada { heroe, avanzada, escuadras: vec![] };

    let guarda = e.contratado("bot-a", Some((TipoOrden::Guardar, Objetivo::Avanzada(avanzada))));
    let otro = e.contratado("bot-b", Some((TipoOrden::Guardar, Objetivo::Plaza(e.plaza))));
    assert_eq!(mc::rechazo(&mut e.n, "bot-b", guarnecer(otro)), sin_orden);
    assert_eq!(mc::rechazo(&mut e.n, "bot-a", guarnecer(guarda)), rechazos::NO_AUTORIZADO);
}

#[test]
fn al_acabar_su_contrato_el_temporal_deja_la_avanzada_que_guarnecia_y_la_escolta_que_cedio() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (plaza, rey) = (e.plaza, e.rey);
    let [k]: [u64; 1] = e.caravanas(1).try_into().unwrap();
    let (avanzada, sitio) = e.atalaya();

    let guarda = e.contratado("bot-a", Some((TipoOrden::Guardar, Objetivo::Avanzada(avanzada))));
    e.sale_y_llega(guarda, sitio);
    let de_guarda = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: guarda, tropa: Tropa::MiliciaLanceros, cantidad: 20 }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::GuarnecerAvanzada { heroe: guarda, avanzada, escuadras: vec![de_guarda] });
    let escolta = e.contratado("bot-b", Some((TipoOrden::Guardar, Objetivo::Caravana(k))));
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: escolta, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    e.mete_en(escolta, plaza);
    let de_escolta = mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: escolta, tropa: Tropa::MiliciaLanceros, cantidad: 20 }).creadas[0];
    mc::ok(&mut e.n, "admin", Comando::LlevarCaravanaAlTaller { caravana: k });
    mc::ok(&mut e.n, "admin", Comando::AsignarEscolta { caravana: k, heroe: escolta, escuadras: vec![de_escolta] });
    mc::ok(&mut e.n, "admin", Comando::TerminarCaravana { caravana: k });

    for bot in [guarda, escolta] {
        mc::ok(&mut e.n, "rey", Comando::DespedirMercenario { heroe: rey, mercenario: bot });
        assert_eq!(e.n.heroe(bot).unwrap().faccion, None);
    }
    assert_eq!(e.n.heroe(guarda).unwrap().heroe.escuadra(de_guarda).unwrap().contenedor, Contenedor::Campamento, "la avanzada");
    assert_eq!(e.n.heroe(escolta).unwrap().heroe.escuadra(de_escolta).unwrap().contenedor, Contenedor::Campamento, "la escolta");
    assert!(e.n.estado().comercio.caravana(k).unwrap().escolta.iter().all(|x| x.id != de_escolta), "la caravana ya no la lleva");
}

#[test]
fn el_mando_de_un_ejercito_no_se_cede_a_un_mercenario_y_la_sucesion_automatica_lo_deja_para_el_final() {
    const SALE_A_LOS: i64 = 150_000;
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (ana, ej) = e.ejercito("ana");
    let bots: Vec<u64> = (1..=3).map(|k| e.contratado(&format!("bot-{k}"), Some((TipoOrden::Unirse, Objetivo::Ejercito(ej))))).collect();
    let (beto, carla) = (e.ciudadano("beto"), e.ciudadano("carla"));
    e.n.avanzar_hasta(e.n.ahora() + 10 * MS_POR_MINUTO);
    for (cuenta, heroe) in [("beto", beto), ("carla", carla)] {
        mc::ok(&mut e.n, cuenta, Comando::SalirDelCampamento { campamento: 0, heroe, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
        mc::ok(&mut e.n, cuenta, Comando::UnirseEnCampo { heroe, ejercito: ej });
    }
    let lider = |e: &E| e.n.ejercito(ej).unwrap().columna.lider;
    assert_eq!(lider(&e), ana);

    let t0 = e.n.ahora();
    e.se_desconecta("ana", ana, t0);
    e.n.avanzar_hasta(t0 + SALE_A_LOS);
    assert_eq!(lider(&e), beto);
    assert_eq!(mc::rechazo(&mut e.n, "beto", Comando::CederLiderazgo { heroe: beto, sucesor: bots[0] }), rechazos::MERCENARIO_MARCADO);
    mc::ok(&mut e.n, "beto", Comando::CederLiderazgo { heroe: beto, sucesor: carla });
    assert_eq!(lider(&e), carla);

    let t1 = e.n.ahora();
    e.se_desconecta("carla", carla, t1);
    e.se_desconecta("beto", beto, t1 + 60_000);
    e.se_desconecta("admin", bots[0], t1 + 120_000);
    e.n.avanzar_hasta(t1 + SALE_A_LOS);
    assert_eq!(lider(&e), beto);
    e.n.avanzar_hasta(t1 + 60_000 + SALE_A_LOS);
    assert_eq!(lider(&e), bots[1]);
    e.se_desconecta("admin", bots[1], t1 + 215_000);
    e.se_desconecta("admin", bots[2], t1 + 220_000);
    e.n.avanzar_hasta(t1 + 215_000 + SALE_A_LOS);
    assert_eq!(lider(&e), bots[2]);
}

#[test]
fn la_politica_no_da_a_un_marcado_trono_embajada_ni_cargo_ni_le_deja_irse_y_la_sucesion_del_trono_lo_salta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (plaza, rey) = (e.plaza, e.rey);
    let fundador = e.n.faccion(1).unwrap().ciudadanos[1];
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: fundador, faccion: None });
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-1", 0);
    mc::ok(&mut e.n, "rey", Comando::ContratarMercenario { heroe: rey, mercenario: bot, trabajo: Trabajo::Permanente, plazo: None, residencia: Some(plaza), pagar_con: None });
    let carla = e.ciudadano("carla");
    assert_eq!(e.n.faccion(1).unwrap().ciudadanos, vec![rey, bot, carla]);

    let marcado = rechazos::MERCENARIO_MARCADO;
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::AsignarRey { heroe: rey, faccion: 1, designado: bot }), marcado);
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: bot }), marcado);
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::AsignarCargoLocal { heroe: rey, asentamiento: plaza, cargo: Cargo::Gobernador, designado: bot }), marcado);
    mc::ok(&mut e.n, "rey", Comando::AsignarEmbajador { heroe: rey, faccion: 1, designado: carla });
    mc::con_cargo(&mut e.n, "rey", rey, plaza, Cargo::Gobernador, carla);

    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: rey, faccion: None });
    assert_eq!(e.n.faccion(1).unwrap().rey, Some(carla));
    mc::ok(&mut e.n, "admin", Comando::FijarFaccionDeHeroe { heroe: carla, faccion: None });
    assert_eq!(e.n.faccion(1).unwrap().rey, None);
    assert_eq!(e.n.faccion(1).unwrap().ciudadanos, Vec::<u64>::new());
    assert_eq!(mc::contrato(&e.n, bot), None);
}

const CATALOGO: &str = r#"{
  "asentamiento": [
    {"id":"I1","duracion":"dia","tipo":"individual","limiteSemanal":3,"condiciones":{"salidas":1},"participacion":1,"recompensas":[{"tipo":"xp","cantidad":1}],"titulo":"t","texto":"t","explicacion":"e"},
    {"id":"G1","duracion":"dia","tipo":"grupal","condiciones":{"salidas":9},"participacion":1,"recompensas":[{"tipo":"xp","cantidad":1}],"titulo":"t","texto":"t","explicacion":"e"},
    {"id":"G2","duracion":"dia","tipo":"grupal","condiciones":{"salidas":2},"participacion":20,"recompensas":[{"tipo":"xp","cantidad":1}],"titulo":"t","texto":"t","explicacion":"e"}
  ],
  "faccion": [
    {"id":"FG","duracion":"semana","tipo":"grupal","condiciones":{"salidas":9},"xp":1,"titulo":"t","texto":"t","explicacion":"e"}
  ]
}"#;

fn aportes(n: &Nucleo, d: Dueno, id: &str) -> BTreeMap<u64, u64> {
    let t = n.ahora();
    match &n.tablon_de(d).unwrap().misiones.iter().find(|m| m.def.id == id && m.vigente(t)).unwrap().progreso {
        Progreso::Grupal { aportes, .. } => aportes.clone(),
        otro => panic!("{otro:?}"),
    }
}

#[test]
fn un_marcado_cuenta_en_las_grupales_de_su_faccion_y_de_la_plaza_de_su_contrato_o_su_residencia_sin_repetir() {
    let m = con_mundo!();
    let mut e = E::con(m, mc::nucleo_con(m, |r| r.economia.recurrentes = Arc::new(Catalogo::desde_texto(CATALOGO, &[], &r.economia.militar).unwrap())));
    let (plaza, rey) = (e.plaza, e.rey);
    let (pa, f1) = (Dueno::Asentamiento(plaza), Dueno::Faccion(1));
    let gob = mc::firmante(&mut e.n, "gob", 1, 0, mc::ORO, Controlador::Humano);
    mc::con_cargo(&mut e.n, "rey", rey, plaza, Cargo::Gobernador, gob);

    let bot = mc::mercenario_ofrecido(&mut e.n, "bot-1", 0);
    let r = mc::contratar(&mut e.n, gob, bot, Trabajo::Temporal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    let bot2 = mc::mercenario_ofrecido(&mut e.n, "bot-2", 0);
    let r = mc::contratar(&mut e.n, gob, bot2, Trabajo::Temporal, Some(7), None);
    assert!(r.aceptada(), "{r:?}");
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: bot2, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    let bot3 = e.contratado("bot-3", None);

    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(aportes(&e.n, pa, "G1"), BTreeMap::from([(bot, 1), (bot2, 1), (bot3, 1)]));
    let de_la_faccion = aportes(&e.n, f1, "FG");
    assert_eq!([bot, bot2, bot3].map(|h| de_la_faccion.get(&h).copied()), [Some(1); 3]);
}

#[test]
fn al_reclamar_una_grupal_la_participacion_se_reparte_solo_entre_quienes_la_ganan() {
    let m = con_mundo!();
    let mut e = E::con(m, mc::nucleo_con(m, |r| r.economia.recurrentes = Arc::new(Catalogo::desde_texto(CATALOGO, &[], &r.economia.militar).unwrap())));
    let (plaza, rey) = (e.plaza, e.rey);
    let pa = Dueno::Asentamiento(plaza);
    let carla = e.ciudadano("carla");
    let bot = e.contratado("bot-1", None);
    for heroe in [carla, bot] {
        mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    }
    mc::ok(&mut e.n, "carla", Comando::SalirDelCampamento { campamento: 0, heroe: carla, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    e.n.avanzar_hasta(e.n.ahora());
    assert_eq!(aportes(&e.n, pa, "G2"), BTreeMap::from([(carla, 1), (bot, 1)]), "los dos aportan");

    mc::ok(&mut e.n, "admin", Comando::ReclamarRecompensa { heroe: rey, dueno: pa, mision: "G2".into() });
    assert_eq!(e.n.participacion_en(plaza).cloned().unwrap_or_default(), BTreeMap::from([(carla, 20)]));
}

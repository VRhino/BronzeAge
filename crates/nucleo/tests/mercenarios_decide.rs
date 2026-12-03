//! Lo que decide quien manda a un mercenario (diseño «mercenarios al motor», paso 8, partes 1 y 3): la pieza de 1 entre 3 que se ofrece al completar un contrato (72 h; si no, la del peor hueco)
//! y los puntos de atributo que gana a su servicio (los reparte quien manda; los que quedan al acabar el contrato se reparten solos según su clase). Manda el comandante o, en un contrato de plaza,
//! quien lo firmó mientras tenga cargo. Sobre el artefacto de mundo real; se omiten si no está.

mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use mercenarios::{Eleccion, Objetivo, Trabajo};
use militar::heroe::Controlador;
use nucleo::proyeccion::propios;
use nucleo::{rechazos, Comando, Nucleo};
use objetos::datos::Hueco;
use objetos::Pieza;
use tempfile::TempDir;

const HORAS_72: Instante = 72 * 60 * MS_POR_MINUTO;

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

/// La Facción 1 con su Rey «rey» (reside en su plaza, con oro en el carro a la puerta del campamento 0) y su Gobernador de oficio «fundador».
struct E {
    n: Nucleo,
    rey: u64,
    fundador: u64,
    plaza: u64,
    _dir: Option<TempDir>,
}

impl E {
    fn nuevo(m: &M, n: Nucleo) -> Self {
        let mut n = n;
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let fundador = n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey)).expect("el fundador es ciudadano");
        E { n, rey, fundador, plaza, _dir: None }
    }

    /// Cambia el estado por una foto retocada.
    fn retocar(&mut self, m: &M, retocar: impl FnOnce(&mut nucleo::Estado)) {
        let (n, dir) = mc::retocado(m, &self.n, retocar);
        (self.n, self._dir) = (n, Some(dir));
    }

    /// Un mercenario de bot ofrecido, contratado por el Rey para su servicio personal a un día, y puesto en el nivel 10 (tier II) para que haya piezas que ofrecerle.
    fn personal_de_nivel_10(&mut self, m: &M) -> u64 {
        let bot = mc::mercenario_ofrecido(&mut self.n, "bot", 0);
        let r = mc::contratar(&mut self.n, self.rey, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(self.rey), Some(1), None);
        assert!(r.aceptada(), "{r:?}");
        self.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.nivel = 10);
        bot
    }

    fn completar(&mut self, bot: u64) -> Instante {
        let vence = mc::contrato(&self.n, bot).unwrap().vence.unwrap();
        self.n.avanzar_hasta(vence);
        // El personal queda retenido junto a su comandante antes de acabar (§3.5): el contrato se completa al acabar la retención.
        let acaba = mc::contrato(&self.n, bot).and_then(|c| c.retenido_hasta).unwrap_or(vence);
        assert!(acaba == vence || self.eleccion(bot).is_none(), "retenido, aún no ha completado el contrato: no se ofrece nada");
        self.n.avanzar_hasta(acaba);
        assert!(mc::contrato(&self.n, bot).is_none());
        acaba
    }

    fn eleccion(&self, bot: u64) -> Option<Eleccion> {
        self.n.estado().contratos.elecciones.get(&bot).cloned()
    }

    fn forjadas(&self, bot: u64) -> Vec<Hueco> {
        let h = &self.n.heroe(bot).unwrap().heroe;
        Hueco::TODOS.into_iter().filter(|&x| h.equipo.pieza_en(x).is_some_and(|p| p.forjada.is_some())).collect()
    }
}

#[test]
fn al_completar_el_contrato_se_ofrecen_tres_piezas_de_huecos_distintos_a_su_comandante_y_se_ven_en_su_vista() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = e.personal_de_nivel_10(m);
    let acaba = e.completar(bot);
    let el = e.eleccion(bot).expect("elección pendiente");
    assert_eq!((el.decide, el.plaza, el.vence, el.candidatas.len()), (e.rey, None, acaba + HORAS_72, 3));
    let huecos: Vec<Hueco> = el.candidatas.iter().map(|(h, _)| *h).collect();
    assert_eq!(huecos[0], Hueco::Casco, "la primera es la del peor hueco: el casco vacío");
    assert!(huecos.iter().enumerate().all(|(i, h)| !huecos[..i].contains(h)), "huecos distintos: {huecos:?}");
    assert_eq!(e.forjadas(bot), vec![], "hasta que elija no se pone nada");
    assert_eq!(mc::hechos(&e.n, "mercenarios.eleccion_pieza").len(), 1);
    // Su vista lleva las tres piezas con sus cifras; la de otro no lleva nada.
    let vista = propios::heroe(&e.n, e.n.heroe(e.rey).unwrap());
    assert_eq!((vista.elecciones_pieza.len(), vista.elecciones_pieza[0].candidatas.len()), (1, 3));
    assert!(vista.elecciones_pieza[0].candidatas.iter().all(|c| c.pieza.as_ref().is_some_and(|p| !p.estadisticas.is_empty()) || c.hueco == "montura"));
    assert!(propios::heroe(&e.n, e.n.heroe(e.fundador).unwrap()).elecciones_pieza.is_empty());
}

#[test]
fn quien_manda_elige_una_se_la_pone_y_las_otras_se_descartan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = e.personal_de_nivel_10(m);
    e.completar(bot);
    let el = e.eleccion(bot).unwrap();
    let (hueco, pieza) = el.candidatas[1].clone();
    mc::ok(&mut e.n, "rey", Comando::ElegirPiezaDeMercenario { heroe: e.rey, mercenario: bot, hueco });
    assert_eq!(e.n.heroe(bot).unwrap().heroe.equipo.pieza_en(hueco), Some(&pieza), "la elegida");
    assert_eq!(e.forjadas(bot), vec![hueco], "ninguna otra");
    assert!(e.eleccion(bot).is_none());
    let hecho = &mc::hechos(&e.n, "mercenarios.pieza_elegida")[0];
    assert_eq!(hecho.dato("mercenario"), Some(bot as i64));
    // Pasadas las 72 h no pasa nada más: la cita quedó vieja.
    e.n.avanzar_hasta(el.vence + 1);
    assert_eq!(e.forjadas(bot), vec![hueco]);
}

#[test]
fn sin_elegir_en_72_horas_se_pone_la_del_peor_hueco() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = e.personal_de_nivel_10(m);
    e.completar(bot);
    let el = e.eleccion(bot).unwrap();
    e.n.avanzar_hasta(el.vence - 1);
    assert!(e.eleccion(bot).is_some(), "aún hay tiempo");
    e.n.avanzar_hasta(el.vence);
    assert!(e.eleccion(bot).is_none());
    assert_eq!(e.n.heroe(bot).unwrap().heroe.equipo.casco.as_ref(), Some(&el.candidatas[0].1));
    assert_eq!(e.forjadas(bot), vec![Hueco::Casco]);
}

#[test]
fn solo_elige_quien_manda_y_con_una_de_las_piezas_que_se_ofrecen() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = e.personal_de_nivel_10(m);
    e.completar(bot);
    let el = e.eleccion(bot).unwrap();
    let ofrecidos: Vec<Hueco> = el.candidatas.iter().map(|(h, _)| *h).collect();
    let otro = *Hueco::TODOS.iter().find(|h| !ofrecidos.contains(h)).unwrap();
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::ElegirPiezaDeMercenario { heroe: e.rey, mercenario: bot, hueco: otro }), rechazos::MERCENARIO_PIEZA_INVALIDA);
    assert_eq!(mc::rechazo(&mut e.n, "fundador", Comando::ElegirPiezaDeMercenario { heroe: e.fundador, mercenario: bot, hueco: ofrecidos[0] }), rechazos::MERCENARIO_SIN_ELECCION, "otro ciudadano, ni con cargo");
    assert_eq!(mc::rechazo(&mut e.n, "rey", Comando::ElegirPiezaDeMercenario { heroe: e.rey, mercenario: e.fundador, hueco: ofrecidos[0] }), rechazos::MERCENARIO_SIN_ELECCION, "no hay pieza de ese héroe");
    assert!(e.eleccion(bot).is_some(), "los rechazos no la tocan");
}

#[test]
fn en_un_contrato_de_plaza_decide_quien_lo_firmo_si_conserva_el_cargo_y_si_no_se_aplica_la_automatica() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot", 0);
    let r = mc::contratar(&mut e.n, e.rey, bot, Trabajo::Defender, Objetivo::Plaza(e.plaza), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    let plaza = e.plaza;
    e.retocar(m, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.nivel = 10);
    e.completar(bot);
    let el = e.eleccion(bot).expect("decide el Rey, que lo firmó");
    assert_eq!((el.decide, el.plaza), (e.rey, Some(plaza)));
    // Quien firmó sin cargo sobre la plaza no decide: la elección que le dejaron no la puede resolver.
    let ciudadano = mc::firmante(&mut e.n, "ciudadano", 1, 0, mc::ORO, Controlador::Humano);
    e.retocar(m, |s| s.contratos.elecciones.get_mut(&bot).unwrap().decide = ciudadano);
    assert_eq!(mc::rechazo(&mut e.n, "ciudadano", Comando::ElegirPiezaDeMercenario { heroe: ciudadano, mercenario: bot, hueco: Hueco::Casco }), rechazos::MERCENARIO_SIN_ELECCION);
    // Y si el firmante ya no tiene cargo al acabar el contrato, se aplica la automática en el acto.
    let otro = mc::mercenario_ofrecido(&mut e.n, "bot2", 0);
    let r = mc::contratar(&mut e.n, e.rey, otro, Trabajo::Defender, Objetivo::Plaza(plaza), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    e.retocar(m, |s| {
        s.militar.heroes.get_mut(&otro).unwrap().heroe.nivel = 10;
        s.contratos.contratos.get_mut(&otro).unwrap().firmado_por = ciudadano;
    });
    e.completar(otro);
    assert!(e.eleccion(otro).is_none());
    assert_eq!(e.forjadas(otro), vec![Hueco::Casco], "la del peor hueco, sin esperar");
}

#[test]
fn si_vuelve_a_ser_contratado_antes_de_elegir_se_pone_la_automatica_en_ese_momento() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo(m));
    let bot = mc::mercenario_ofrecido(&mut e.n, "bot", 0);
    let rey = e.rey;
    let pieza = Pieza::del_catalogo("casco_media_cobre");
    let candidatas = vec![(Hueco::Casco, pieza.clone())];
    e.retocar(m, |s| {
        s.contratos.elecciones.insert(bot, Eleccion { decide: rey, plaza: None, candidatas, vence: 10 * HORAS_72 });
    });
    let r = mc::contratar(&mut e.n, rey, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(rey), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    assert!(e.eleccion(bot).is_none());
    assert_eq!(e.n.heroe(bot).unwrap().heroe.equipo.casco, Some(pieza));
}

/// Los de un motor sin cuenta: la Facción 1 con Rey y plaza, y la aparición de las reglas.
fn con_motor(m: &M) -> (E, u64) {
    let mut e = E::nuevo(m, mc::nucleo_con_aparicion(m, |_| {}));
    let mercenario = e.n.estado().contratos.ofertas.iter().find(|(_, o)| o.campamento == 0).map(|(&h, _)| h).expect("hay ofrecidos en el campamento 0");
    let r = mc::contratar(&mut e.n, e.rey, mercenario, Trabajo::ServicioPersonal, Objetivo::Heroe(e.rey), Some(1), None);
    assert!(r.aceptada(), "{r:?}");
    (e, mercenario)
}

fn repartidos(e: &E, m: u64) -> [i64; 4] {
    let r = e.n.heroe(m).unwrap().heroe.puntos_repartidos;
    [r.fuerza, r.destreza, r.armadura, r.vitalidad]
}

#[test]
fn quien_manda_reparte_los_puntos_que_gano_con_las_reglas_del_heroe_y_los_ve_por_repartir() {
    let m = con_mundo!();
    let (mut e, merc) = con_motor(m);
    e.retocar(m, |s| s.militar.heroes.get_mut(&merc).unwrap().heroe.puntos_de_atributo = 3);
    let rey = e.rey;
    let reparto = |fuerza, vitalidad| Comando::RepartirPuntosDeMercenario { heroe: rey, mercenario: merc, fuerza, destreza: 0, armadura: 0, vitalidad };
    let vista = |e: &E| propios::heroe(&e.n, e.n.heroe(rey).unwrap()).sequito[0].puntos_por_repartir;
    assert_eq!(vista(&e), 3, "la vista de quien manda dice cuántos tiene");
    assert_eq!(mc::rechazo(&mut e.n, "rey", reparto(3, 1)), rechazos::HEROE_PUNTOS_INSUFICIENTES);
    assert_eq!(mc::rechazo(&mut e.n, "rey", reparto(-1, 1)), rechazos::HEROE_PUNTOS_NEGATIVOS);
    assert_eq!(mc::rechazo(&mut e.n, "rey", reparto(0, 0)), rechazos::HEROE_NINGUN_PUNTO);
    assert_eq!(mc::rechazo(&mut e.n, "rey", reparto(1_000_000, 0)), rechazos::HEROE_TOPE_DE_ATRIBUTO);
    let fundador = e.fundador;
    assert_eq!(mc::rechazo(&mut e.n, "fundador", Comando::RepartirPuntosDeMercenario { heroe: fundador, mercenario: merc, fuerza: 1, destreza: 0, armadura: 0, vitalidad: 0 }), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(repartidos(&e, merc), [0; 4], "los rechazos no tocan nada");
    mc::ok(&mut e.n, "rey", reparto(2, 1));
    assert_eq!((repartidos(&e, merc), e.n.heroe(merc).unwrap().heroe.puntos_de_atributo, vista(&e)), ([2, 0, 0, 1], 0, 0));
    assert_eq!(mc::hechos(&e.n, "mercenarios.puntos_repartidos").len(), 1);
    assert_eq!(mc::rechazo(&mut e.n, "rey", reparto(1, 0)), rechazos::HEROE_PUNTOS_INSUFICIENTES, "ya no le quedan");
}

#[test]
fn al_acabar_el_contrato_los_puntos_sin_repartir_se_reparten_solos_segun_su_clase() {
    let m = con_mundo!();
    let (mut e, merc) = con_motor(m);
    e.retocar(m, |s| s.militar.heroes.get_mut(&merc).unwrap().heroe.puntos_de_atributo = 6);
    let (clase, pesos) = {
        let s = e.n.estado();
        let clase = e.n.heroe(merc).unwrap().heroe.clase(&s.reglas.economia.militar).to_owned();
        let pesos = s.reglas.economia.contratos.reparto_atributos[&clase];
        (clase, pesos)
    };
    e.completar(merc);
    let h = &e.n.heroe(merc).unwrap().heroe;
    assert_eq!(h.puntos_de_atributo, 0, "{clase}");
    let r = repartidos(&e, merc);
    assert_eq!(r.iter().sum::<i64>(), 6);
    // El reparto sigue la proporción de los pesos: el de más peso lleva, como mínimo, tanto como cualquier otro, y el de peso 0 nada.
    let mayor = (0..4).max_by_key(|&a| pesos[a]).unwrap();
    assert!((0..4).all(|a| r[mayor] >= r[a]), "{clase}: {r:?} con pesos {pesos:?}");
    assert!((0..4).all(|a| pesos[a] > 0 || r[a] == 0), "{clase}: {r:?} con pesos {pesos:?}");
}

#[test]
fn todas_las_clases_del_catalogo_tienen_reparto_automatico() {
    let m = con_mundo!();
    let n = mc::nucleo(m);
    let s = n.estado();
    for clase in s.reglas.economia.militar.objetos.clases.keys() {
        assert!(s.reglas.economia.contratos.reparto_atributos.contains_key(clase), "sin reparto la clase {clase}");
    }
}

#[test]
fn si_el_mercenario_se_retira_del_mundo_con_una_eleccion_pendiente_esta_se_descarta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m, mc::nucleo_con_aparicion(m, |r| {
        let a = &mut std::sync::Arc::make_mut(&mut r.economia.contratos).aparicion;
        (a.minimo, a.maximo, a.por_humano) = (3, 3, 1);
    }));
    let ids: Vec<u64> = e.n.estado().contratos.ofertas.iter().filter(|(_, o)| o.campamento == 0).map(|(&h, _)| h).collect();
    let (peor, rey) = (ids[0], e.rey);
    let candidatas = vec![(Hueco::Casco, Pieza::del_catalogo("casco_media_cobre"))];
    e.retocar(m, |s| {
        for &o in &ids[1..] {
            s.militar.heroes.get_mut(&o).unwrap().heroe.nivel = 5;
        }
        s.contratos.elecciones.insert(peor, Eleccion { decide: rey, plaza: None, candidatas, vence: 10 * HORAS_72 });
    });
    // Un humano que entra hace nacer uno de más en el campamento 0 y se va el menos apto: el de la elección.
    mc::heroe_en(&mut e.n, "ana", 0, Controlador::Humano);
    assert!(e.n.heroe(peor).is_none());
    assert!(e.eleccion(peor).is_none());
    assert!(propios::heroe(&e.n, e.n.heroe(rey).unwrap()).elecciones_pieza.is_empty());
}

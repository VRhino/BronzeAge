mod comun;

use asentamiento::Cargo;
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::{Medalla, Trabajo};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{ids, interior};
use nucleo::{rechazos, Clase, Comando, Nucleo};
use tempfile::TempDir;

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

fn escuadras(n: &Nucleo, heroe: u64) -> Vec<(Tropa, i64)> {
    n.heroe(heroe).unwrap().heroe.escuadras.iter().map(|e| (e.tropa, e.cantidad)).collect()
}

fn completa(tropa: Tropa) -> i64 {
    militar::Reglas::cargar().tropas.tropa(tropa).unidades
}

fn premios(n: &Nucleo, mercenario: u64) -> u8 {
    n.estado().contratos.fichas[&mercenario].premios
}

struct E {
    n: Nucleo,
    rey: u64,
    fundador: u64,
    plaza: u64,
    _dirs: Vec<TempDir>,
}

impl E {
    fn nuevo(m: &M) -> Self {
        Self::con(m, |_| {})
    }

    fn con(m: &M, ajustar: impl FnOnce(&mut nucleo::Reglas)) -> Self {
        let mut n = mc::nucleo_con(m, ajustar);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let fundador = n.faccion(1).and_then(|f| f.ciudadanos.iter().copied().find(|&h| h != rey)).expect("el fundador es ciudadano");
        E { n, rey, fundador, plaza, _dirs: vec![] }
    }

    fn bot(&mut self, cuenta: &str) -> u64 {
        mc::mercenario_ofrecido(&mut self.n, cuenta, 0)
    }

    fn ciudadano(&mut self, cuenta: &str) -> u64 {
        mc::firmante(&mut self.n, cuenta, 1, 0, mc::ORO, Controlador::Humano)
    }

    fn con_sequito(&mut self, cuenta: &str) -> (u64, u64) {
        let (cmd, bot) = (self.ciudadano(cuenta), self.bot(&format!("bot-{cuenta}")));
        let r = mc::contratar(&mut self.n, cmd, bot, Trabajo::ServicioPersonal, Some(1), None);
        assert!(r.aceptada(), "{r:?}");
        let plaza = self.plaza;
        mc::residir_en(&mut self.n, cmd, plaza);
        (cmd, bot)
    }

    fn con_rango(&mut self, m: &M, mercenario: u64, rango: u8) {
        let (n, dir) = mc::retocado(m, &self.n, |e| {
            let d = e.reglas.economia.contratos.clone();
            e.contratos.fichas.get_mut(&mercenario).unwrap().sumar_renombre(&d, d.rangos[usize::from(rango) - 1].renombre);
        });
        self.n = n;
        self._dirs.push(dir);
    }

    fn elegir(&mut self, cuenta: &str, heroe: u64, mercenario: u64, tropa: Tropa) -> nucleo::Respuesta {
        mc::dar(&mut self.n, cuenta, Comando::ElegirPremioDeTropa { heroe, mercenario, tropa })
    }

    fn rechazo(&mut self, cuenta: &str, heroe: u64, mercenario: u64, tropa: Tropa) -> &'static str {
        mc::rechazo(&mut self.n, cuenta, Comando::ElegirPremioDeTropa { heroe, mercenario, tropa })
    }
}

fn heroe_de(n: &Nucleo, espectador: Espectador, id: u64) -> pb::Heroe {
    match propios::proyectar(n, espectador, Clase::Heroe, id).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    }
}

#[test]
fn un_premio_por_rango_y_otro_por_cada_grado_nuevo_de_medalla_y_se_acumulan_en_la_ficha() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 3);
    assert_eq!(premios(&e.n, bot), 2, "los rangos 2 y 3");
    let d = e.n.estado().reglas.economia.contratos.clone();
    let [bronce, plata, _] = d.umbrales(Medalla::Muralla);
    let (n, _dir) = mc::retocado(m, &e.n, |s| {
        let f = s.contratos.fichas.get_mut(&bot).unwrap();
        assert_eq!(f.contar(&d, Medalla::Muralla, bronce), Some(1));
        assert_eq!(f.contar(&d, Medalla::Muralla, plata - bronce), Some(2));
        assert_eq!(f.contar(&d, Medalla::Leal, 1), None, "sin cruzar un umbral no hay grado ni premio");
    });
    assert_eq!(premios(&n, bot), 4, "dos de rango y dos grados de medalla, acumulados");
    let sequito = heroe_de(&n, Espectador::Heroe(Some(cmd)), cmd).sequito;
    assert_eq!(sequito[0].premios, 4);
    assert_eq!(heroe_de(&n, Espectador::Heroe(Some(bot)), bot).ficha_mercenario.unwrap().premios, 4);
}

#[test]
fn el_comandante_gasta_un_premio_en_una_tropa_de_su_plaza_y_el_mercenario_recibe_una_escuadra_completa_y_suya() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    assert_eq!(premios(&e.n, bot), 1);

    let r = e.elegir("cmd", cmd, bot, Tropa::MiliciaLanceros);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros))]);
    let s = &e.n.heroe(bot).unwrap().heroe.escuadras[0];
    assert_eq!(r.creadas, vec![s.id], "la orden devuelve la escuadra nueva");
    assert_eq!(premios(&e.n, bot), 0);
    let hecho = &mc::hechos(&e.n, "mercenarios.premio_reclamado")[0];
    assert_eq!((hecho.dato("heroe"), hecho.dato("manda"), hecho.dato("plaza"), hecho.dato("nueva")), (Some(bot as i64), Some(cmd as i64), Some(e.plaza as i64), Some(1)));
    assert_eq!((hecho.heroes.clone(), hecho.facciones.clone()), (vec![cmd.min(bot), cmd.max(bot)], vec![]), "lo oyen el mercenario y quien manda");
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_PREMIO);
}

#[test]
fn con_la_escuadra_ya_en_su_poder_el_premio_se_la_completa_y_con_ella_completa_no_se_gasta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
    e.con_rango(m, bot, 3);
    let id = e.n.heroe(bot).unwrap().heroe.escuadras[0].id;
    let elegibles = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tropas_de_premio.clone();
    assert!(elegibles.contains(&Tropa::Granjeros.nombre().to_owned()) && !elegibles.contains(&Tropa::MiliciaLanceros.nombre().to_owned()), "no ofrece la que ya tiene: {elegibles:?}");

    let r = e.elegir("cmd", cmd, bot, Tropa::MiliciaLanceros);
    assert!(r.aceptada() && r.creadas.is_empty(), "{r:?}");
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::MiliciaLanceros, completa(Tropa::MiliciaLanceros))]);
    assert_eq!((e.n.heroe(bot).unwrap().heroe.escuadras[0].id, premios(&e.n, bot)), (id, 1));
    assert_eq!(mc::hechos(&e.n, "mercenarios.premio_reclamado")[0].dato("nueva"), Some(0));
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::MERCENARIOS_AL_TOPE);
    assert_eq!(premios(&e.n, bot), 1);
}

#[test]
fn una_escuadra_en_batalla_no_recibe_el_premio_y_este_no_se_gasta() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: bot, tropa: Tropa::MiliciaLanceros, cantidad: 10 });
    e.con_rango(m, bot, 2);
    let (n, _dir) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras[0].reserva_batalla = Some(1));
    e.n = n;
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::ESCUADRA_EN_BATALLA);
    assert_eq!(premios(&e.n, bot), 1);
}

#[test]
fn solo_se_eligen_tropas_que_se_entrenan_hoy_en_la_plaza_de_quien_manda_y_hasta_el_escalon_del_rango() {
    let m = con_mundo!();
    let mut e = E::con(m, |r| std::sync::Arc::make_mut(&mut r.economia.contratos).rangos[1].escalon = 1);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::LancerosMimbre), rechazos::MERCENARIO_FUERA_DE_LICENCIA);
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::MiliciaLanceros), rechazos::MERCENARIO_FUERA_DE_LICENCIA);
    assert_eq!(premios(&e.n, bot), 1);
    let elegibles = heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tropas_de_premio.clone();
    assert!(elegibles.contains(&Tropa::Granjeros.nombre().to_owned()) && !elegibles.contains(&Tropa::MiliciaLanceros.nombre().to_owned()), "{elegibles:?}");
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
}

#[test]
fn sin_plaza_donde_resida_quien_manda_no_se_gasta_y_el_premio_espera() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    e.con_rango(m, bot, 2);
    mc::ok(&mut e.n, "admin", Comando::FijarResidencia { heroe: cmd, residencia: Some(Residencia::Campamento(0)) });
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIOS_SIN_PLAZA);
    assert_eq!(premios(&e.n, bot), 1);
    assert!(heroe_de(&e.n, Espectador::Heroe(Some(cmd)), cmd).sequito[0].tropas_de_premio.is_empty());
    let plaza = e.plaza;
    mc::residir_en(&mut e.n, cmd, plaza);
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
}

#[test]
fn otro_ciudadano_no_gasta_el_premio_y_sin_contrato_se_acumulan() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, bot) = e.con_sequito("cmd");
    let otro = e.ciudadano("otro");
    e.con_rango(m, bot, 2);
    assert_eq!(e.rechazo("otro", otro, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.rechazo("otro", cmd, bot, Tropa::Granjeros), rechazos::NO_AUTORIZADO);
    assert_eq!(premios(&e.n, bot), 1);

    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: bot });
    assert!(mc::contrato(&e.n, bot).is_none());
    assert_eq!(e.rechazo("cmd", cmd, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(premios(&e.n, bot), 1);
}

#[test]
fn en_un_contrato_de_plaza_el_premio_lo_gasta_quien_firmo_y_se_entrena_en_la_plaza_del_contrato() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, fundador, plaza) = (e.rey, e.fundador, e.plaza);
    let (a, b) = (e.bot("bot-a"), e.bot("bot-b"));
    let gobernador = e.ciudadano("gob");
    mc::con_cargo(&mut e.n, "rey", rey, plaza, Cargo::Gobernador, gobernador);
    assert!(mc::contratar(&mut e.n, gobernador, a, Trabajo::Temporal, Some(1), None).aceptada());
    assert!(mc::contratar(&mut e.n, rey, b, Trabajo::Temporal, Some(1), None).aceptada());
    e.con_rango(m, a, 2);
    e.con_rango(m, b, 2);

    assert_eq!(e.rechazo("rey", rey, a, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(e.rechazo("fundador", fundador, a, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert_eq!(premios(&e.n, a), 1);
    let vista = interior::asentamiento(&e.n, plaza).expect("la plaza existe").contratos;
    let de_a = vista.iter().find(|c| c.mercenario_id == ids::heroe(a)).expect("la plaza lo enseña");
    assert_eq!(de_a.premios, 1);
    assert!(de_a.tropas_de_premio.contains(&Tropa::Granjeros.nombre().to_owned()), "{:?}", de_a.tropas_de_premio);
    assert!(e.elegir("gob", gobernador, a, Tropa::Granjeros).aceptada());
    assert_eq!(escuadras(&e.n, a), vec![(Tropa::Granjeros, completa(Tropa::Granjeros))]);
    assert_eq!(premios(&e.n, a), 0);
    assert!(e.elegir("rey", rey, b, Tropa::Mineros).aceptada());
    assert_eq!(escuadras(&e.n, b), vec![(Tropa::Mineros, completa(Tropa::Mineros))]);
    let hecho = &mc::hechos(&e.n, "mercenarios.premio_reclamado")[1];
    assert_eq!((hecho.dato("manda"), hecho.dato("plaza")), (Some(rey as i64), Some(plaza as i64)));
}

#[test]
fn el_cedido_lo_gasta_su_comandante_en_la_plaza_donde_reside() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (rey, plaza) = (e.rey, e.plaza);
    let cmd = e.ciudadano("cmd");
    let bot = e.bot("bot-p");
    mc::ok(&mut e.n, "admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 });
    assert!(mc::contratar(&mut e.n, rey, bot, Trabajo::Permanente, None, Some(plaza)).aceptada());
    mc::ok(&mut e.n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: bot, a: cmd });
    mc::ok(&mut e.n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: bot, acepta: true });
    e.con_rango(m, bot, 2);
    mc::residir_en(&mut e.n, cmd, plaza);

    assert_eq!(e.rechazo("rey", rey, bot, Tropa::Granjeros), rechazos::MERCENARIO_SIN_ALCANCE);
    assert!(e.elegir("cmd", cmd, bot, Tropa::Granjeros).aceptada());
    assert_eq!(escuadras(&e.n, bot), vec![(Tropa::Granjeros, completa(Tropa::Granjeros))]);
}

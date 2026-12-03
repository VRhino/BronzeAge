//! La reposición pagada del Séquito (entrada 86; Mercenarios_Por_Contrato §3.6): el comandante paga con sus monedas para dejar completas las escuadras propias de su mercenario, juntos en su residencia;
//! cuánto cuesta (la tabla por escalón), todo o nada, y lo que no se puede reponer (no es de su Séquito, no están juntos, escuadras completas, en batalla o prestadas). Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::M;
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use contrato::v1::entidad::Cuerpo;
use nucleo::proyeccion::ids;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::{rechazos, Clase, Comando, Dato, Estado, Nucleo};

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

const MONEDAS: i64 = 1_000;

/// El comandante «cmd» y su mercenario personal «bot», juntos en el campamento 0 donde residen, con `MONEDAS` en el bolsillo de él y dos escuadras del mercenario (lanceros y arqueros) con un solo soldado cada una.
struct E {
    n: Nucleo,
    cmd: u64,
    bot: u64,
    _dir: tempfile::TempDir,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let cmd = mc::heroe_en(&mut n, "cmd", 0, Controlador::Humano);
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: cmd, recurso: asentamiento::Recurso::Oro, cantidad: mc::ORO });
        let bot = mc::mercenario_ofrecido(&mut n, "bot", 0);
        let r = mc::contratar(&mut n, cmd, bot, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None);
        assert!(r.aceptada(), "{r:?}");
        for tropa in [Tropa::MiliciaLanceros, Tropa::Arqueros] {
            mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: bot, tropa, cantidad: 1 });
        }
        let mut e = E { n, cmd, bot, _dir: tempfile::tempdir().unwrap() };
        e.retocar(m, |s, _, cmd, _| {
            s.militar.heroes.get_mut(&cmd).unwrap().heroe.monedas = MONEDAS;
        });
        e
    }

    /// Cambia el estado por la foto retocada: `f(estado, m, comandante, mercenario)`.
    fn retocar(&mut self, m: &M, f: impl FnOnce(&mut Estado, &M, u64, u64)) {
        let (cmd, bot) = (self.cmd, self.bot);
        let (n, dir) = mc::retocado(m, &self.n, |s| f(s, m, cmd, bot));
        (self.n, self._dir) = (n, dir);
    }

    fn reponer(&mut self, escuadra: Option<u64>) -> nucleo::Respuesta {
        mc::dar(&mut self.n, "cmd", Comando::ReponerMercenario { heroe: self.cmd, mercenario: self.bot, escuadra })
    }

    fn rechazo(&mut self, escuadra: Option<u64>) -> &'static str {
        mc::rechazo(&mut self.n, "cmd", Comando::ReponerMercenario { heroe: self.cmd, mercenario: self.bot, escuadra })
    }

    fn monedas(&self) -> i64 {
        self.n.heroe(self.cmd).unwrap().heroe.monedas
    }

    /// Las escuadras del mercenario: (id, soldados que le faltan, lo que cuesta reponerlas).
    fn faltas(&self) -> Vec<(u64, i64, i64)> {
        let r = &self.n.estado().reglas.economia;
        self.n.heroe(self.bot).unwrap().heroe.escuadras.iter().map(|s| {
            let t = r.militar.tropas.tropa(s.tropa);
            let faltan = t.unidades - s.cantidad;
            (s.id, faltan, faltan * i64::from(r.contratos.reposicion_por_soldado[usize::from(t.escalon) - 1]))
        }).collect()
    }
}

#[test]
fn repone_una_escuadra_con_su_id_y_cobra_su_precio() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (id, faltan, precio) = e.faltas()[0];
    assert!(faltan > 0 && precio > 0);
    let r = e.reponer(Some(id));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.monedas(), MONEDAS - precio);
    let despues = e.faltas();
    assert_eq!(despues[0].1, 0, "la pedida queda completa");
    assert!(despues[1..].iter().all(|f| f.1 > 0), "las demás no se tocan");
}

#[test]
fn sin_escuadra_repone_todas_y_el_hecho_lo_oyen_los_dos() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let antes = e.faltas();
    let total: i64 = antes.iter().map(|f| f.2).sum();
    assert!(antes.len() > 1);
    assert!(e.reponer(None).aceptada());
    assert_eq!(e.monedas(), MONEDAS - total);
    assert!(e.faltas().iter().all(|f| f.1 == 0));
    let hechos = mc::hechos(&e.n, "sequito.repuesto");
    assert_eq!(hechos.len(), 1);
    let h = &hechos[0];
    assert!(h.heroes.contains(&e.cmd) && h.heroes.contains(&e.bot), "{:?}", h.heroes);
    assert_eq!(h.datos, vec![("comandante", e.cmd as i64), ("mercenario", e.bot as i64), ("monedas", total)]);
    let Some((_, Dato::Lista(lineas))) = h.valores.iter().find(|(k, _)| *k == "escuadras") else { panic!("{h:?}") };
    assert_eq!(lineas.len(), antes.len());
    // Lo que quedó por reponer ahora es nada: repetirlo se rechaza.
    assert_eq!(e.rechazo(None), rechazos::SEQUITO_NADA_QUE_REPONER);
}

#[test]
fn quien_no_lo_manda_no_repone() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let otro = mc::heroe_en(&mut e.n, "otro", 0, Controlador::Humano);
    let antes = e.faltas();
    let c = Comando::ReponerMercenario { heroe: otro, mercenario: e.bot, escuadra: None };
    assert_eq!(mc::rechazo(&mut e.n, "otro", c), rechazos::MERCENARIO_SIN_CONTRATO);
    assert_eq!(e.faltas(), antes);
}

#[test]
fn si_no_estan_juntos_en_su_residencia_se_rechaza() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    e.retocar(m, |s, _, _, bot| s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Mercenarios(1));
    assert_eq!(e.rechazo(None), rechazos::SEQUITO_NO_ESTAN_JUNTOS);
    assert_eq!(e.monedas(), MONEDAS);
}

#[test]
fn nada_que_reponer_si_esta_completa_en_batalla_prestada_o_no_existe() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let id = e.faltas()[0].0;
    assert_eq!(e.rechazo(Some(9_999_999)), rechazos::SEQUITO_NADA_QUE_REPONER, "no existe");
    for (nombre, f) in [
        ("completa", (|x: &mut militar::escuadra::Escuadra, c: i64| x.cantidad = c) as fn(&mut _, i64)),
        ("en batalla", |x, _| x.reserva_batalla = Some(1)),
        ("prestada", |x, _| x.prestada = Some(0)),
    ] {
        let (mut e, id) = (E::nuevo(m), id);
        let completas = e.n.estado().reglas.economia.militar.tropas.clone();
        e.retocar(m, |s, _, _, bot| s.militar.heroes.get_mut(&bot).unwrap().heroe.escuadras.iter_mut().for_each(|x| f(x, completas.tropa(x.tropa).unidades)));
        assert_eq!(e.rechazo(None), rechazos::SEQUITO_NADA_QUE_REPONER, "{nombre}");
        assert_eq!(e.rechazo(Some(id)), rechazos::SEQUITO_NADA_QUE_REPONER, "{nombre}");
    }
}

#[test]
fn sin_monedas_para_el_total_no_repone_ninguna() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let total: i64 = e.faltas().iter().map(|f| f.2).sum();
    e.retocar(m, |s, _, cmd, _| s.militar.heroes.get_mut(&cmd).unwrap().heroe.monedas = total - 1);
    let antes = e.faltas();
    assert_eq!(e.rechazo(None), rechazos::HEROE_SIN_MONEDAS);
    assert_eq!((e.monedas(), e.faltas()), (total - 1, antes));
}

/// El comandante reside en una plaza y su mercenario lo visita con su columna: se repone lo que va en ella, y nada de lo que dejó en su campamento base. La columna es la de verdad (sale con su
/// comandante, que lo acompaña); la plaza y la residencia se ponen a mano, que la regla solo mira que los dos estén dentro de aquella donde reside el comandante.
#[test]
fn de_visita_en_su_plaza_repone_lo_que_va_en_su_columna() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let politica = militar::columna::Politica::Rechazar;
    mc::ok(&mut e.n, "cmd", Comando::SalirDelCampamento { campamento: 0, heroe: e.cmd, escuadras: vec![], carga: vec![], politica, caravana_fundacion: None });
    let columna = e.n.estado().ejercito_de_heroe(e.bot).expect("sale con su comandante");
    let en_la_columna = |e: &E| -> Vec<u64> {
        let h = &e.n.heroe(e.bot).unwrap().heroe;
        h.escuadras.iter().filter(|x| x.contenedor == militar::escuadra::Contenedor::Ejercito(columna)).map(|x| x.id).collect()
    };
    let suyas = en_la_columna(&e);
    let (con_el, en_casa): (Vec<_>, Vec<_>) = e.faltas().into_iter().partition(|f| suyas.contains(&f.0));
    assert!(!con_el.is_empty(), "lleva tropa con faltas en la columna: {:?}", e.faltas());
    e.retocar(m, |s, _, cmd, bot| {
        let plaza = 1;
        let c = &mut s.militar.heroes.get_mut(&cmd).unwrap().heroe;
        (c.residencia, c.presencia.ubicacion) = (Some(militar::heroe::Residencia::Asentamiento(plaza)), Ubicacion::Asentamiento(plaza));
        s.militar.heroes.get_mut(&bot).unwrap().heroe.presencia.ubicacion = Ubicacion::Asentamiento(plaza);
    });
    let total: i64 = con_el.iter().map(|f| f.2).sum();
    let heroe = match propios::proyectar(&e.n, Espectador::Heroe(Some(e.cmd)), Clase::Heroe, e.cmd).existen.into_iter().next() {
        Some((_, _, Cuerpo::Heroe(h))) => h,
        otro => panic!("se esperaba el héroe: {otro:?}"),
    };
    let contrato = heroe.sequito.into_iter().find(|c| c.mercenario_id == ids::heroe(e.bot)).expect("va en su Séquito");
    let precios: Vec<_> = contrato.escuadras.iter().filter_map(|s| Some((s.id.clone(), s.precio_reponer?))).collect();
    let esperados: Vec<_> = con_el.iter().map(|f| (ids::escuadra(f.0), f.2)).collect();
    assert_eq!((precios, contrato.precio_reponer_todo), (esperados, Some(total)), "la vista enseña solo el precio de lo que va en su columna");
    assert!(e.reponer(None).aceptada());
    assert_eq!(e.monedas(), MONEDAS - total);
    let despues = e.faltas();
    assert!(despues.iter().filter(|f| suyas.contains(&f.0)).all(|f| f.1 == 0), "lo de su columna queda completo");
    assert_eq!(despues.into_iter().filter(|f| !suyas.contains(&f.0)).collect::<Vec<_>>(), en_casa, "lo que está en su campamento base no se toca");
}

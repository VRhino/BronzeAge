//! Lo que el comandante ve de cada mercenario de su Séquito para equiparlo, fijar su loadout y saber si están juntos (Mercenarios_Por_Contrato §10): su mochila, sus escuadras, su Liderazgo y
//! dónde está, solo en el `Heroe.sequito` del comandante. Que no le llega a nadie más (ni al mercenario, ni a la Facción, ni a otro ciudadano, ni a la `VISTA`), que se va con el contrato o la cesión
//! y que lo que cambia del mercenario le llega al comandante. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::{Objetivo, Trabajo};
use militar::catalogo::Tropa;
use militar::heroe::Controlador;
use nucleo::proyeccion::ambito::Ambito;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{audiencia, ids, vista};
use nucleo::{Clase, Comando, Nucleo};
use objetos::Pieza;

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

/// La Facción 1 con su Rey y dos ciudadanos, «cmd» y «otro», a la puerta del campamento 0. «cmd» tiene en su Séquito un personal (`personal`, con una pieza en la mochila y una escuadra) y un
/// permanente cedido (`cedido`).
struct E {
    n: Nucleo,
    rey: u64,
    plaza: u64,
    cmd: u64,
    otro: u64,
    personal: u64,
    cedido: u64,
    _dir: tempfile::TempDir,
}

impl E {
    fn nuevo(m: &M) -> Self {
        let mut n = mc::nucleo(m);
        let rey = mc::firmante(&mut n, "rey", 1, 0, mc::ORO, Controlador::Humano);
        let sitio = sitio_rico(&n, &m.0, 3, 1);
        let plaza = fundar(&mut n, "fundador", 1, sitio);
        mc::residir_en(&mut n, rey, plaza);
        let (cmd, otro) = (mc::firmante(&mut n, "cmd", 1, 0, mc::ORO, Controlador::Humano), mc::firmante(&mut n, "otro", 1, 0, mc::ORO, Controlador::Humano));
        let cedido = mc::bot_ofrecido(&mut n, "bot-1", 0);
        assert!(mc::contratar(&mut n, rey, cedido, Trabajo::Permanente, Objetivo::Faccion(1), None, Some(plaza)).aceptada());
        mc::ok(&mut n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: cedido, a: cmd });
        mc::ok(&mut n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: cedido, acepta: true });
        let personal = mc::bot_ofrecido(&mut n, "bot-2", 0);
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: personal, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
        // Con Mando para dos plazas.
        let (mut n, _dir) = mc::retocado(m, &n, |s| {
            s.contratos.mando.insert(cmd, 1_620);
            let cat = s.reglas.economia.militar.objetos.clone();
            s.militar.heroes.get_mut(&personal).unwrap().heroe.mochila.meter(&cat, Pieza::del_catalogo("casco_pesada_cobre"), 1).unwrap();
        });
        assert!(mc::contratar(&mut n, cmd, personal, Trabajo::ServicioPersonal, Objetivo::Heroe(cmd), Some(1), None).aceptada());
        E { n, rey, plaza, cmd, otro, personal, cedido, _dir }
    }

    fn su_heroe(&self, id: u64) -> pb::Heroe {
        match propios::proyectar(&self.n, Espectador::Heroe(Some(id)), Clase::Heroe, id).existen.into_iter().next() {
            Some((_, _, Cuerpo::Heroe(h))) => h,
            otro => panic!("se esperaba el héroe: {otro:?}"),
        }
    }

    /// La plaza de la Facción como la recibe `quien`, un ciudadano suyo: con el pool de mercenarios que cuelgan de ella.
    fn plaza_de(&self, quien: u64) -> pb::Asentamiento {
        match propios::proyectar(&self.n, Espectador::Heroe(Some(quien)), Clase::Asentamiento, self.plaza).existen.into_iter().next() {
            Some((_, _, Cuerpo::Asentamiento(a))) => a,
            otro => panic!("se esperaba la plaza: {otro:?}"),
        }
    }

    /// El contrato de `mercenario` en el `Heroe.sequito` del comandante.
    fn del_sequito(&self, mercenario: u64) -> Option<pb::Contrato> {
        self.su_heroe(self.cmd).sequito.into_iter().find(|c| c.mercenario_id == ids::heroe(mercenario))
    }
}

/// ¿Lleva el contrato algo de lo que solo ve el comandante?
fn con_detalle(c: &pb::Contrato) -> bool {
    !c.mochila.is_empty() || !c.escuadras.is_empty() || c.liderazgo.is_some() || c.ubicacion.is_some() || c.equipamiento.is_some()
}

#[test]
fn el_comandante_ve_la_mochila_las_escuadras_el_liderazgo_y_donde_esta_cada_mercenario_de_su_sequito() {
    let m = con_mundo!();
    let e = E::nuevo(m);
    for mercenario in [e.personal, e.cedido] {
        let c = e.del_sequito(mercenario).expect("va en su Séquito");
        let suyo = e.su_heroe(mercenario);
        assert_eq!((&c.mochila, c.liderazgo, &c.ubicacion), (&suyo.inventario, Some(suyo.liderazgo_base), &suyo.ubicacion));
        assert_eq!(c.escuadras.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), suyo.escuadrones_ids);
    }
    let c = e.del_sequito(e.personal).unwrap();
    assert_eq!(c.mochila.iter().map(|p| p.item_definition_id.as_str()).collect::<Vec<_>>(), vec!["casco_pesada_cobre"]);
    let r = militar::Reglas::cargar();
    let s = &c.escuadras[0];
    let esperada = (Tropa::MiliciaLanceros.nombre(), r.tropas.tropa(Tropa::MiliciaLanceros).unidades as u32, false, militar::liderazgo::coste(&r, Tropa::MiliciaLanceros) as u32, false);
    assert_eq!((s.tropa_id.as_str(), s.cantidad, s.prestada, s.liderazgo, s.en_loadout_activo), esperada);
}

#[test]
fn nadie_mas_ve_lo_del_mercenario_ni_el_propio_mercenario_ni_la_faccion_ni_otro_ciudadano_ni_la_vista() {
    let m = con_mundo!();
    let e = E::nuevo(m);
    // El héroe del comandante solo va a su `HEROE`.
    assert_eq!(audiencia::de(e.n.estado(), Clase::Heroe, e.cmd), vec![Ambito::Heroe(e.cmd)]);
    for mercenario in [e.personal, e.cedido] {
        let suyo = e.su_heroe(mercenario).contrato.expect("su contrato");
        assert!(!con_detalle(&suyo), "el mercenario no lo recibe en su contrato: {suyo:?}");
        assert!(vista::heroe_publico(&e.n, mercenario).contrato.is_none());
    }
    // El cedido va en los contratos de su plaza, que ven todos los miembros: sin nada de esto.
    for quien in [e.rey, e.cmd, e.otro] {
        let p = e.plaza_de(quien);
        let c = p.contratos.iter().find(|c| c.mercenario_id == ids::heroe(e.cedido)).expect("el contrato del cedido");
        assert!(!con_detalle(c), "la plaza no lo recibe: {c:?}");
        assert!(p.contratos.iter().all(|c| c.mercenario_id != ids::heroe(e.personal)), "el personal no es de ninguna plaza");
    }
    for quien in [e.rey, e.otro] {
        assert!(e.su_heroe(quien).sequito.is_empty());
    }
    assert!(vista::heroe_publico(&e.n, e.cmd).sequito.is_empty());
}

#[test]
fn al_acabar_el_contrato_o_la_cesion_deja_de_verlo() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, personal, cedido) = (e.cmd, e.personal, e.cedido);
    mc::ok(&mut e.n, "cmd", Comando::AcabarCesion { heroe: cmd, mercenario: cedido });
    assert!(e.del_sequito(cedido).is_none());
    assert!(e.plaza_de(cmd).contratos.iter().all(|c| !con_detalle(c)));
    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: personal });
    assert!(e.su_heroe(cmd).sequito.is_empty());
}

#[test]
fn lo_que_cambia_del_mercenario_le_llega_al_comandante() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, personal) = (e.cmd, e.personal);
    let antes = e.n.version_de(Clase::Heroe, cmd);
    let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: personal, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
    assert!(e.n.version_de(Clase::Heroe, cmd) > antes, "el HEROE del comandante se vuelve a mandar");
    assert_eq!(e.del_sequito(personal).unwrap().escuadras.len(), 2);
}

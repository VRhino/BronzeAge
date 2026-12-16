//! Lo que el comandante ve de cada mercenario de su Séquito para equiparlo, fijar su loadout y saber si están juntos (Mercenarios_Por_Contrato §10): sus escuadras, su Liderazgo y
//! dónde está, solo en el `Heroe.sequito` del comandante. Que no le llega a nadie más (ni al mercenario, ni a la Facción, ni a otro ciudadano, ni a la `VISTA`), que se va con el contrato o la cesión
//! y que lo que cambia del mercenario le llega al comandante. Sobre el artefacto de mundo real (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico, M};
use contrato::v1::{self as pb, entidad::Cuerpo};
use mercenarios::Trabajo;
use militar::catalogo::Tropa;
use militar::columna::Politica;
use militar::heroe::Controlador;
use militar::presencia::Ubicacion;
use nucleo::proyeccion::ambito::Ambito;
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{audiencia, ids, vista};
use nucleo::{Clase, Comando, Nucleo};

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

/// La Facción 1 con su Rey y dos ciudadanos, «cmd» y «otro», a la puerta del campamento 0. «cmd» tiene en su Séquito un personal (`personal`, con una escuadra) y un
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
        let cedido = mc::mercenario_ofrecido(&mut n, "bot-1", 0);
        assert!(mc::contratar(&mut n, rey, cedido, Trabajo::Permanente, None, Some(plaza)).aceptada());
        mc::ok(&mut n, "rey", Comando::ProponerCesion { heroe: rey, mercenario: cedido, a: cmd });
        mc::ok(&mut n, "cmd", Comando::ResponderCesion { heroe: cmd, mercenario: cedido, acepta: true });
        let personal = mc::mercenario_ofrecido(&mut n, "bot-2", 0);
        let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        mc::ok(&mut n, "admin", Comando::DarEscuadra { heroe: personal, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
        // Con Mando para dos plazas.
        let (mut n, _dir) = mc::retocado(m, &n, |s| {
            s.contratos.mando.insert(cmd, 1_620);
        });
        assert!(mc::contratar(&mut n, cmd, personal, Trabajo::ServicioPersonal, Some(1), None).aceptada());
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
/// Lo que solo ve el comandante. Dónde está (`ubicacion`) no: va también en `Asentamiento.contratos` (2026-12-12).
fn con_detalle(c: &pb::Contrato) -> bool {
    !c.escuadras.is_empty() || c.liderazgo.is_some() || c.equipamiento.is_some()
}

#[test]
fn el_comandante_ve_las_escuadras_el_liderazgo_y_donde_esta_cada_mercenario_de_su_sequito() {
    let m = con_mundo!();
    let e = E::nuevo(m);
    for mercenario in [e.personal, e.cedido] {
        let c = e.del_sequito(mercenario).expect("va en su Séquito");
        let suyo = e.su_heroe(mercenario);
        assert_eq!((c.liderazgo, &c.ubicacion), (Some(suyo.liderazgo_base), &suyo.ubicacion));
        assert_eq!(c.escuadras.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), suyo.escuadrones_ids);
    }
    let c = e.del_sequito(e.personal).unwrap();
    let r = militar::Reglas::cargar();
    let s = &c.escuadras[0];
    let esperada = (Tropa::MiliciaLanceros.nombre(), r.tropas.tropa(Tropa::MiliciaLanceros).unidades as u32, militar::liderazgo::coste(&r, Tropa::MiliciaLanceros) as u32, false);
    assert_eq!((s.tropa_id.as_str(), s.cantidad, s.liderazgo, s.en_loadout_activo), esperada);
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
        assert!(vista::heroe_publico(&e.n, mercenario, true).contrato.is_none());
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
    assert!(vista::heroe_publico(&e.n, e.cmd, true).sequito.is_empty());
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

/// El comandante entra en su campamento, donde ya está su mercenario personal, y a las dos escuadras de este le faltan tres y dos soldados. Devuelve lo que cuesta cada una, en monedas, por la tabla de las reglas.
fn con_faltas(m: &M, e: &mut E) -> [i64; 2] {
    mc::ok(&mut e.n, "cmd", Comando::EntrarEnCampamento { campamento: 0, heroe: e.cmd });
    let (personal, tropa) = (e.personal, Tropa::MiliciaLanceros);
    let r = militar::Reglas::cargar();
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: personal, tropa, cantidad: r.tropas.tropa(tropa).unidades });
    let faltas = [3, 2];
    let (n, dir) = mc::retocado(m, &e.n, |s| {
        for (escuadra, faltan) in s.militar.heroes.get_mut(&personal).unwrap().heroe.escuadras.iter_mut().zip(faltas) {
            escuadra.cantidad -= faltan;
        }
    });
    (e.n, e._dir) = (n, dir);
    let por_soldado = i64::from(e.n.estado().reglas.economia.contratos.reposicion_por_soldado[usize::from(r.tropas.tropa(tropa).escalon) - 1]);
    faltas.map(|f| f * por_soldado)
}

#[test]
fn el_comandante_ve_lo_que_cuesta_reponer_cada_escuadra_y_todas_juntas_cuando_los_dos_estan_en_su_campamento() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let precios = con_faltas(m, &mut e);
    assert!(precios.iter().all(|&p| p > 0));
    let p = e.del_sequito(e.personal).unwrap();
    let unidades = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades as u32;
    assert_eq!(p.escuadras.iter().map(|s| (s.unidades, s.precio_reponer)).collect::<Vec<_>>(), precios.map(|x| (unidades, Some(x))));
    assert_eq!(p.precio_reponer_todo, Some(precios.iter().sum()));
    // El cedido reside en la plaza, no en el campamento del comandante: no se le repone nada.
    assert_eq!(e.del_sequito(e.cedido).unwrap().precio_reponer_todo, None);
}

#[test]
fn el_precio_se_va_cuando_uno_de_los_dos_sale_y_vuelve_al_entrar_y_el_comandante_lo_recibe() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    con_faltas(m, &mut e);
    let (cmd, personal) = (e.cmd, e.personal);
    let con_precio = |e: &E| e.del_sequito(personal).unwrap().precio_reponer_todo.is_some();
    assert!(con_precio(&e));
    // El comandante sale y su mercenario lo sigue (su orden es acompañarlo): al salir se le toca y el precio se va; al volver a entrar, vuelve.
    let antes = e.n.version_de(Clase::Heroe, cmd);
    mc::ok(&mut e.n, "cmd", Comando::SalirDelCampamento { campamento: 0, heroe: cmd, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    assert!(e.n.version_de(Clase::Heroe, cmd) > antes, "el HEROE del comandante se vuelve a mandar al salir");
    assert!(!con_precio(&e), "fuera del campamento no hay precio");
    let antes = e.n.version_de(Clase::Heroe, cmd);
    mc::ok(&mut e.n, "cmd", Comando::EntrarEnCampamento { campamento: 0, heroe: cmd });
    assert!(e.n.version_de(Clase::Heroe, cmd) > antes, "y al volver a entrar");
    assert!(con_precio(&e));
    // Con el mercenario en otra parte tampoco hay precio.
    let (n, dir) = mc::retocado(m, &e.n, |s| s.militar.heroes.get_mut(&personal).unwrap().heroe.presencia.ubicacion = Ubicacion::Desconectado(Default::default()));
    (e.n, e._dir) = (n, dir);
    assert!(!con_precio(&e));
}

#[test]
fn nadie_mas_ve_el_precio_de_reponer() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    con_faltas(m, &mut e);
    let con_precio = |c: &pb::Contrato| c.precio_reponer_todo.is_some() || c.escuadras.iter().any(|s| s.precio_reponer.is_some());
    assert!(con_precio(&e.del_sequito(e.personal).unwrap()));
    for mercenario in [e.personal, e.cedido] {
        let suyo = e.su_heroe(mercenario).contrato.expect("su contrato");
        assert!(!con_precio(&suyo), "ni el propio mercenario: {suyo:?}");
        assert!(vista::heroe_publico(&e.n, mercenario, true).contrato.is_none());
    }
    for quien in [e.rey, e.cmd, e.otro] {
        assert!(e.plaza_de(quien).contratos.iter().all(|c| !con_precio(c)), "ni la plaza ni la Facción");
    }
    for quien in [e.rey, e.otro] {
        assert!(e.su_heroe(quien).sequito.is_empty());
    }
    assert!(vista::heroe_publico(&e.n, e.cmd, true).sequito.is_empty());
}

/// La tira del grupo (Grupos_Y_Chat): cada miembro lleva los mercenarios que manda, con nombre, nivel y rango; y un cambio del mercenario vuelve a mandar el grupo
/// (`tocar_comandantes` toca al comandante y `tocar_grupos`, a su grupo).
#[test]
fn el_grupo_ensena_los_mercenarios_de_cada_miembro_y_se_vuelve_a_mandar_si_cambian() {
    let m = con_mundo!();
    let mut e = E::nuevo(m);
    let (cmd, otro, personal, cedido) = (e.cmd, e.otro, e.personal, e.cedido);
    // «otro» nació sin nombre (`heroe_en`); se invita por nombre
    let (n, _dir) = mc::retocado(m, &e.n, |s| {
        s.militar.nombres.insert(otro, "Otro".into());
    });
    e.n = n;
    mc::ok(&mut e.n, "cmd", Comando::InvitarAGrupo { heroe: cmd, nombre: "Otro".into() });
    let g = e.n.estado().grupos.invitaciones.iter().find(|i| i.para == otro).expect("invitación").grupo;
    mc::ok(&mut e.n, "otro", Comando::ResponderInvitacionGrupo { heroe: otro, grupo: g, si: true });
    let grupo = |e: &E| match propios::proyectar(&e.n, Espectador::Heroe(Some(otro)), Clase::Grupo, g).existen.into_iter().next() {
        Some((_, _, Cuerpo::Grupo(x))) => x,
        r => panic!("se esperaba el grupo: {r:?}"),
    };
    let x = grupo(&e);
    let del = |id: u64| x.miembros.iter().find(|y| y.heroe_id == ids::heroe(id)).unwrap();
    let mercs: Vec<_> = del(cmd).mercenarios.iter().map(|y| y.heroe_id.clone()).collect();
    assert_eq!(mercs.len(), 2);
    assert!(mercs.contains(&ids::heroe(personal)) && mercs.contains(&ids::heroe(cedido)));
    let p = del(cmd).mercenarios.iter().find(|y| y.heroe_id == ids::heroe(personal)).unwrap();
    assert!(!p.nombre.is_empty() && p.nivel > 0 && (1..=5).contains(&p.rango), "{p:?}");
    assert!(del(otro).mercenarios.is_empty());
    let antes = e.n.version_de(Clase::Grupo, g);
    let lanceros = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
    mc::ok(&mut e.n, "admin", Comando::DarEscuadra { heroe: personal, tropa: Tropa::MiliciaLanceros, cantidad: lanceros });
    assert!(e.n.version_de(Clase::Grupo, g) > antes, "el grupo se vuelve a mandar");
    mc::ok(&mut e.n, "cmd", Comando::DespedirMercenario { heroe: cmd, mercenario: personal });
    assert_eq!(grupo(&e).miembros.iter().find(|y| y.heroe_id == ids::heroe(cmd)).unwrap().mercenarios.len(), 1);
}

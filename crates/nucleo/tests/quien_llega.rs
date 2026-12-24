mod comun;

use base::{Instante, MS_POR_MINUTO};
use comun::mercenarios as mc;
use comun::real::{fundar, sitio_rico};
use militar::heroe::Controlador;
use nucleo::misiones::{Dueno, Rama};
use nucleo::proyeccion::interior::{self, CampamentoVisto, CampamentosRepartidos};
use nucleo::proyeccion::propios::{self, Espectador};
use nucleo::proyeccion::{ids, vista};
use nucleo::{rechazos, Comando, LadoDelFondo, Nucleo};

const HORA: Instante = 60 * MS_POR_MINUTO;

fn heroe(n: &mut Nucleo, cuenta: &str) -> u64 {
    mc::heroe_en(n, cuenta, 0, Controlador::Humano)
}

fn crear_faccion(n: &mut Nucleo, cuenta: &str, h: u64) -> u32 {
    mc::ok(n, cuenta, Comando::CrearFaccion { heroe: h, nombre: format!("casa de {cuenta}"), sigilo: None });
    n.heroe(h).unwrap().faccion.unwrap()
}

fn entra(n: &mut Nucleo, cuenta: &str, h: u64, rey: (&str, u64), f: u32) {
    mc::ok(n, cuenta, Comando::SolicitarIngreso { heroe: h, faccion: f });
    mc::ok(n, rey.0, Comando::ResponderSolicitud { heroe: rey.1, faccion: f, solicitante: h, aceptar: true });
}

fn elegir(h: u64, rama: Rama) -> Comando {
    Comando::ElegirRama { heroe: h, rama }
}

fn saltar(h: u64, capitulo: u8) -> Comando {
    Comando::SaltarCapitulo { heroe: h, capitulo }
}

fn reclamar(h: u64, mision: &str) -> Comando {
    Comando::ReclamarRecompensa { heroe: h, dueno: Dueno::Heroe(h), mision: mision.into() }
}

fn cumplida(n: &Nucleo, h: u64, id: &str) -> bool {
    let r = &n.estado().reglas.economia.misiones;
    n.misiones_de(Dueno::Heroe(h)).is_some_and(|x| x.cumplidas.iter().any(|&i| r.misiones[i as usize].id == id))
}

fn propio(n: &Nucleo, h: u64) -> contrato::v1::Heroe {
    propios::heroe(n, n.heroe(h).unwrap())
}

#[test]
fn la_carta_se_cambia_hasta_tener_faccion_y_despues_ya_no() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (ana, beto) = (heroe(&mut n, "ana"), heroe(&mut n, "beto"));
    assert_eq!((propio(&n, ana).rama, propio(&n, ana).capitulo), (None, Some(1)));
    mc::ok(&mut n, "ana", elegir(ana, Rama::Unirse));
    mc::sin_cambios(&mut n, "ana", elegir(ana, Rama::Unirse));
    mc::ok(&mut n, "ana", elegir(ana, Rama::Fundar));
    mc::ok(&mut n, "ana", elegir(ana, Rama::Unirse));
    assert_eq!((propio(&n, ana).rama.as_deref(), propio(&n, ana).rama_fija), (Some("unirse"), false));
    let f = crear_faccion(&mut n, "ana", ana);
    assert_eq!((propio(&n, ana).rama.as_deref(), propio(&n, ana).rama_fija), (Some("fundar"), true), "fundar la fija");
    assert_eq!(mc::rechazo(&mut n, "ana", elegir(ana, Rama::Unirse)), rechazos::TUTORIAL_RAMA_FIJADA);
    mc::ok(&mut n, "beto", elegir(beto, Rama::Fundar));
    entra(&mut n, "beto", beto, ("ana", ana), f);
    assert_eq!((propio(&n, beto).rama.as_deref(), propio(&n, beto).rama_fija), (Some("unirse"), true), "entrar la fija");
    mc::ok(&mut n, "beto", Comando::DejarFaccion { heroe: beto });
    assert_eq!(mc::rechazo(&mut n, "beto", elegir(beto, Rama::Fundar)), rechazos::TUTORIAL_RAMA_FIJADA, "salir no la suelta");
    let ajeno = mc::rechazo(&mut n, "beto", elegir(ana, Rama::Fundar));
    assert_eq!(ajeno, rechazos::NO_AUTORIZADO);
}

#[test]
fn saltar_pasa_de_capitulo_sin_cobrarlo_y_cambiar_de_carta_no_lo_reabre() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let h = heroe(&mut n, "ana");
    assert_eq!(mc::rechazo(&mut n, "ana", saltar(h, 2)), rechazos::TUTORIAL_CAPITULO, "solo el que toca");
    mc::ok(&mut n, "ana", saltar(h, 1));
    mc::ok(&mut n, "ana", saltar(h, 2));
    assert_eq!(mc::rechazo(&mut n, "ana", saltar(h, 2)), rechazos::TUTORIAL_CAPITULO);
    assert_eq!(mc::rechazo(&mut n, "ana", reclamar(h, "C1")), rechazos::MISION_NO_CUMPLIDA);
    mc::ok(&mut n, "ana", elegir(h, Rama::Unirse));
    mc::ok(&mut n, "ana", saltar(h, 3));
    mc::ok(&mut n, "ana", elegir(h, Rama::Fundar));
    assert_eq!((propio(&n, h).capitulo, propio(&n, h).capitulos_saltados), (Some(4), vec![1, 2, 3]));
    crear_faccion(&mut n, "ana", h);
    for (recurso, cantidad) in n.costo_refundacion() {
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: h, recurso, cantidad });
        mc::ok(&mut n, "ana", Comando::AportarARefundacion { heroe: h, recurso, cantidad, lado: LadoDelFondo::Almacen });
    }
    mc::ok(&mut n, "ana", Comando::ComprarCaravanaDeRefundacion { heroe: h });
    assert!(!cumplida(&n, h, "C3F"), "el capítulo 3 ya lo saltó por la otra carta");
    assert_eq!(mc::hechos(&n, "mision.saltada").len(), 3);
}

#[test]
fn cada_encargo_del_campamento_se_cobra_una_vez_y_deja_el_tablon() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let h = heroe(&mut n, "ana");
    let quien = Espectador::Heroe(Some(h));
    let encargos = |n: &Nucleo| interior::campamento_por_dentro(n, 0, quien).expect("dentro").encargos.into_iter().map(|x| x.id).collect::<Vec<_>>();
    assert_eq!(encargos(&n), ["T1", "T2", "T3"]);
    assert!(interior::campamento(&n, 0).unwrap().encargos.is_empty(), "son de cada héroe");
    crear_faccion(&mut n, "ana", h);
    let antes = CampamentoVisto::de(&n, 0, quien);
    let monedas = n.heroe(h).unwrap().heroe.monedas;
    let costo: Vec<_> = n.costo_refundacion().into_iter().collect();
    for &(recurso, cantidad) in &costo {
        mc::ok(&mut n, "admin", Comando::DarAlmacenPersonal { heroe: h, recurso, cantidad });
    }
    mc::ok(&mut n, "ana", Comando::AportarARefundacion { heroe: h, recurso: costo[0].0, cantidad: costo[0].1, lado: LadoDelFondo::Almacen });
    mc::ok(&mut n, "ana", reclamar(h, "T3"));
    assert_eq!(n.heroe(h).unwrap().heroe.monedas, monedas + 100);
    assert_eq!(mc::rechazo(&mut n, "ana", reclamar(h, "T3")), rechazos::MISION_YA_RECLAMADA);
    assert_eq!(n.heroe(h).unwrap().heroe.monedas, monedas + 100);
    assert_eq!(encargos(&n), ["T1", "T2"]);
    let (cambio, _) = CampamentosRepartidos::default().cambio(&n, 0, antes.as_ref(), quien);
    assert!(cambio.expect("el campamento cambia").campos.iter().any(|c| c == "encargos"));
}

#[test]
fn el_tablon_ensena_las_facciones_que_buscan_las_pequenas_primero_y_sin_inflar_los_de_hoy() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let sitio = sitio_rico(&n, &m.0, 3, 1);
    let plaza = fundar(&mut n, "grande", 1, sitio);
    let rey1 = n.estado().politica.facciones.get(1).unwrap().rey.unwrap();
    let socio = heroe(&mut n, "socio");
    entra(&mut n, "socio", socio, ("grande", rey1), 1);
    let sola = heroe(&mut n, "sola");
    let chica = crear_faccion(&mut n, "sola", sola);
    let timida = heroe(&mut n, "timida");
    let cerrada = crear_faccion(&mut n, "timida", timida);
    mc::ok(&mut n, "timida", Comando::FijarPuertaDeFaccion { heroe: timida, faccion: cerrada, puerta: politica::Admision::Cerrada });
    let robot = mc::heroe_en(&mut n, "robot", 0, Controlador::Bot);
    crear_faccion(&mut n, "robot", robot);

    let nuevo = heroe(&mut n, "nuevo");
    let visto = interior::campamento_por_dentro(&n, 0, Espectador::Heroe(Some(nuevo))).unwrap().facciones_que_buscan;
    assert_eq!(visto.iter().map(|f| f.id.clone()).collect::<Vec<_>>(), [ids::faccion(chica), ids::faccion(1)], "ni cerradas ni de bots, la pequeña primero");
    let p = n.estado().asentamientos[&plaza].posicion;
    assert_eq!(visto.iter().map(|f| f.ciudad.map(|c| (c.x, c.y))).collect::<Vec<_>>(), [None, Some((p.x, p.y))]);
    assert_eq!(visto.iter().map(|f| f.conectados_hoy).collect::<Vec<_>>(), [1, 2]);
    assert!(interior::campamento(&n, 0).unwrap().facciones_que_buscan.is_empty(), "solo quien está dentro");

    mc::ok(&mut n, "socio", Comando::Desconectarse { heroe: socio });
    n.avanzar_hasta(n.ahora() + 26 * HORA);
    assert_eq!(propios::facciones_que_buscan(&n).iter().map(|f| f.conectados_hoy).collect::<Vec<_>>(), [1, 1], "quien lleva un día fuera no cuenta");
}

#[test]
fn quien_sale_o_es_expulsado_sabe_hasta_cuando_espera_y_en_ese_instante_ya_puede() {
    let m = con_mundo!();
    let mut n = mc::nucleo(m);
    let (ana, beto, cai) = (heroe(&mut n, "ana"), heroe(&mut n, "beto"), heroe(&mut n, "cai"));
    let f = crear_faccion(&mut n, "ana", ana);
    entra(&mut n, "beto", beto, ("ana", ana), f);
    entra(&mut n, "cai", cai, ("ana", ana), f);
    mc::ok(&mut n, "beto", Comando::DejarFaccion { heroe: beto });
    mc::ok(&mut n, "admin", Comando::ExpulsarDeFaccion { heroe: ana, faccion: f, expulsado: cai });
    let libre = n.ahora() + 24 * HORA;
    for h in [beto, cai] {
        assert_eq!(propio(&n, h).faccion_libre_en_ms, Some(libre));
        assert_eq!(vista::heroe_publico(&n, h, false).faccion_libre_en_ms, None, "un tercero no lo ve");
    }
    assert_eq!(propio(&n, ana).faccion_libre_en_ms, None);
    n.avanzar_hasta(libre - 1);
    let pedir = Comando::SolicitarIngreso { heroe: beto, faccion: f };
    assert_eq!(mc::rechazo(&mut n, "beto", pedir.clone()), rechazos::FACCION_COOLDOWN_INGRESO);
    n.avanzar_hasta(libre);
    assert_eq!(propio(&n, beto).faccion_libre_en_ms, None);
    mc::ok(&mut n, "beto", pedir);
    assert_eq!(propio(&n, cai).rama.as_deref(), Some("unirse"));
    assert_eq!(vista::heroe_publico(&n, cai, false).rama, None, "la carta es suya");
}

//! Amigos y bloqueados en el núcleo (Grupos_Y_Chat §5): pedir, aceptar, rechazar y quitar amistad, los topes, bloquear (rompe la amistad y quita las solicitudes), el bloqueo que no se
//! nota, `bloquea` en los dos sentidos, los bots fuera, la foto y la proyección (solo al dueño). Sobre el artefacto de mundo real; las pruebas se omiten si no está.

mod comun;

use comun::mercenarios as mc;
use comun::sesion::{arrancar_con, orden_de, silencio};
use std::collections::BTreeMap;
use contrato::v1::{self as pb, entidad::Cuerpo, mensaje_de_cliente as mc_, mensaje_de_servidor as ms, orden, TipoCliente};
use militar::heroe::Controlador;
use nucleo::proyeccion::{ids, propios, vista};
use nucleo::social::Relaciones;
use nucleo::{rechazos, Comando, Estado, Nucleo};
use servidor::prueba::{hola, ClientePrueba};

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

fn heroe(n: &mut Nucleo, cuenta: &str, nombre: &str, controlador: Controlador) -> u64 {
    let actor = if controlador == Controlador::Bot { "admin" } else { cuenta };
    mc::ok(n, actor, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador, nombre: Some(nombre.into()), clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
}

/// Ana, Beto, Cai y Dora, jugadores, y un bot.
struct E {
    n: Nucleo,
    ana: u64,
    beto: u64,
    cai: u64,
    dora: u64,
    bot: u64,
}

impl E {
    fn nuevo(m: &comun::real::M) -> Self {
        let mut n = mc::nucleo(m);
        let ana = heroe(&mut n, "ana", "Ana", Controlador::Humano);
        let beto = heroe(&mut n, "beto", "Beto", Controlador::Humano);
        let cai = heroe(&mut n, "cai", "Cai", Controlador::Humano);
        let dora = heroe(&mut n, "dora", "Dora", Controlador::Humano);
        let bot = heroe(&mut n, "robot", "Robot", Controlador::Bot);
        Self { n, ana, beto, cai, dora, bot }
    }
}

fn pedir(de: u64, nombre: &str) -> Comando {
    Comando::PedirAmistad { heroe: de, nombre: nombre.into() }
}
fn responder(heroe: u64, de: u64, si: bool) -> Comando {
    Comando::ResponderAmistad { heroe, de, si }
}
fn rel(n: &Nucleo, h: u64) -> Relaciones {
    n.estado().social.get(&h).cloned().unwrap_or_default()
}
fn conj<const N: usize>(v: [u64; N]) -> std::collections::BTreeSet<u64> {
    v.into()
}

#[test]
fn pedir_y_aceptar_hace_amigos_a_los_dos() {
    let m = con_mundo!();
    let E { mut n, ana, beto, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    assert_eq!((rel(&n, ana).enviadas, rel(&n, beto).recibidas), (conj([beto]), conj([ana])));
    assert!(rel(&n, ana).amigos.is_empty() && rel(&n, beto).amigos.is_empty());
    mc::sin_cambios(&mut n, "ana", pedir(ana, "beto"));
    assert_eq!(mc::rechazo(&mut n, "ana", responder(ana, beto, true)), rechazos::SOCIAL_SIN_SOLICITUD, "ella no tiene solicitud de él");
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    assert_eq!((rel(&n, ana), rel(&n, beto)), (Relaciones { amigos: conj([beto]), ..Default::default() }, Relaciones { amigos: conj([ana]), ..Default::default() }));
    assert_eq!(mc::rechazo(&mut n, "ana", pedir(ana, "Beto")), rechazos::SOCIAL_YA_AMIGOS);
    assert_eq!(mc::rechazo(&mut n, "beto", pedir(beto, "Ana")), rechazos::SOCIAL_YA_AMIGOS);
}

#[test]
fn se_pide_amistad_a_quien_no_esta_en_el_mundo() {
    let m = con_mundo!();
    let E { mut n, ana, cai, .. } = E::nuevo(m);
    mc::ok(&mut n, "cai", Comando::CerrarSesion { heroe: cai });
    n.avanzar_hasta(n.ahora());
    assert!(n.heroe(cai).unwrap().heroe.presencia.fuera, "Cai ya no está en el mundo");
    mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    assert_eq!(rel(&n, cai).recibidas, conj([ana]));
    // Y quien está fuera también contesta.
    mc::ok(&mut n, "cai", responder(cai, ana, true));
    assert_eq!(rel(&n, ana).amigos, conj([cai]));
}

#[test]
fn rechazar_borra_la_solicitud_sin_hacer_amigos_y_se_puede_volver_a_pedir() {
    let m = con_mundo!();
    let E { mut n, ana, beto, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, false));
    assert!(n.estado().social.is_empty(), "nadie guarda nada: {:?}", n.estado().social);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    assert_eq!(rel(&n, beto).recibidas, conj([ana]));
}

#[test]
fn si_los_dos_se_piden_queda_hecha() {
    let m = con_mundo!();
    let E { mut n, ana, beto, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", pedir(beto, "ana"));
    assert_eq!((rel(&n, ana), rel(&n, beto)), (Relaciones { amigos: conj([beto]), ..Default::default() }, Relaciones { amigos: conj([ana]), ..Default::default() }));
}

#[test]
fn cualquiera_de_los_dos_rompe_la_amistad_y_quitar_retira_tu_solicitud() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    mc::ok(&mut n, "beto", Comando::QuitarAmistad { heroe: beto, otro: ana });
    assert!(n.estado().social.is_empty());
    mc::sin_cambios(&mut n, "beto", Comando::QuitarAmistad { heroe: beto, otro: ana });
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    mc::ok(&mut n, "ana", Comando::QuitarAmistad { heroe: ana, otro: beto });
    assert!(n.estado().social.is_empty());
    // Quitar a quien no ha contestado retira la solicitud enviada, no la que él te mandó a ti.
    mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    mc::ok(&mut n, "cai", pedir(cai, "Beto"));
    mc::ok(&mut n, "ana", Comando::QuitarAmistad { heroe: ana, otro: cai });
    assert_eq!((rel(&n, ana).enviadas.len(), rel(&n, cai).recibidas.len(), rel(&n, cai).enviadas), (0, 0, conj([beto])));
}

#[test]
fn los_topes_de_amigos_solicitudes_y_bloqueados_son_100() {
    let m = con_mundo!();
    let E { n, ana, beto, cai, .. } = E::nuevo(m);
    let falsos = || (1_000..1_100).collect::<std::collections::BTreeSet<u64>>();
    let (mut n, _dir) = mc::retocado(m, &n, |e: &mut Estado| {
        e.social.insert(ana, Relaciones { amigos: falsos(), enviadas: falsos(), bloqueados: falsos(), ..Default::default() });
        e.social.insert(cai, Relaciones { recibidas: falsos(), ..Default::default() });
    });
    assert_eq!(mc::rechazo(&mut n, "ana", pedir(ana, "Beto")), rechazos::SOCIAL_TOPE_SOLICITUDES);
    assert_eq!(mc::rechazo(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Beto".into() }), rechazos::SOCIAL_TOPE_BLOQUEADOS);
    // Con 100 amigos, la amistad no se hace: se rechaza al aceptar y la solicitud sigue ahí.
    mc::ok(&mut n, "beto", pedir(beto, "Ana"));
    assert_eq!(mc::rechazo(&mut n, "ana", responder(ana, beto, true)), rechazos::SOCIAL_TOPE_AMIGOS);
    assert_eq!(rel(&n, ana).recibidas, conj([beto]));
    // La bandeja llena de quien recibe no se nota: quien pide la ve enviada y a Cai no le llega.
    mc::ok(&mut n, "beto", pedir(beto, "Cai"));
    assert_eq!((rel(&n, beto).enviadas.contains(&cai), rel(&n, cai).recibidas.len(), rel(&n, cai).recibidas.contains(&beto)), (true, 100, false));
}

#[test]
fn bloquear_rompe_la_amistad_y_quita_las_solicitudes_en_los_dos_sentidos() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    mc::ok(&mut n, "cai", pedir(cai, "Ana"));
    mc::ok(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "beto".into() });
    assert_eq!((rel(&n, ana).amigos.len(), rel(&n, ana).bloqueados, rel(&n, beto)), (0, conj([beto]), Relaciones::default()));
    mc::ok(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Cai".into() });
    assert_eq!((rel(&n, ana), rel(&n, cai)), (Relaciones { bloqueados: conj([beto, cai]), ..Default::default() }, Relaciones::default()));
    // Y la solicitud que tú enviaste, si es el otro quien bloquea.
    mc::ok(&mut n, "beto", pedir(beto, "Cai"));
    mc::ok(&mut n, "cai", Comando::Bloquear { heroe: cai, nombre: "Beto".into() });
    assert_eq!((rel(&n, beto), rel(&n, cai)), (Relaciones::default(), Relaciones { bloqueados: conj([beto]), ..Default::default() }));
    mc::sin_cambios(&mut n, "cai", Comando::Bloquear { heroe: cai, nombre: "Beto".into() });
    mc::ok(&mut n, "cai", Comando::Desbloquear { heroe: cai, otro: beto });
    mc::sin_cambios(&mut n, "cai", Comando::Desbloquear { heroe: cai, otro: beto });
    assert!(!n.estado().social.contains_key(&cai));
}

#[test]
fn quien_te_bloquea_no_recibe_tu_solicitud_y_no_lo_notas() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, .. } = E::nuevo(m);
    // Lo que ve quien pide a un héroe cualquiera...
    let normal = mc::ok(&mut n, "beto", pedir(beto, "Cai"));
    // ...y a quien le ha bloqueado: la misma respuesta.
    mc::ok(&mut n, "cai", Comando::Bloquear { heroe: cai, nombre: "Ana".into() });
    let r = mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    assert_eq!((r.resultado, r.creadas, r.tipo_creadas), (normal.resultado, normal.creadas, normal.tipo_creadas));
    assert_eq!((rel(&n, ana).enviadas, rel(&n, cai).recibidas), (conj([cai]), conj([beto])), "ella la ve enviada; a él no le llega");
    assert_eq!(mc::rechazo(&mut n, "cai", responder(cai, ana, true)), rechazos::SOCIAL_SIN_SOLICITUD);
    mc::sin_cambios(&mut n, "ana", pedir(ana, "Cai"));
    // Quien bloquea sí sabe que bloqueó.
    assert_eq!(mc::rechazo(&mut n, "cai", pedir(cai, "Ana")), rechazos::SOCIAL_BLOQUEADO);
    // Al desbloquear, la que no llegó no aparece sola: hay que volver a pedirla.
    mc::ok(&mut n, "cai", Comando::Desbloquear { heroe: cai, otro: ana });
    assert!(!rel(&n, cai).recibidas.contains(&ana));
    mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    assert_eq!(rel(&n, cai).recibidas, conj([beto, ana]));
}

/// Ana pide a Cai, que la tiene bloqueada (no le llega); Cai desbloquea y le pide él; Ana acepta: no queda colgada la que Ana mandó.
#[test]
fn hacerse_amigos_quita_las_solicitudes_en_los_dos_sentidos() {
    let m = con_mundo!();
    let E { mut n, ana, cai, .. } = E::nuevo(m);
    mc::ok(&mut n, "cai", Comando::Bloquear { heroe: cai, nombre: "Ana".into() });
    mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    mc::ok(&mut n, "cai", Comando::Desbloquear { heroe: cai, otro: ana });
    mc::ok(&mut n, "cai", pedir(cai, "Ana"));
    mc::ok(&mut n, "ana", responder(ana, cai, true));
    for (h, otro) in [(ana, cai), (cai, ana)] {
        let r = rel(&n, h);
        assert_eq!((r.amigos, r.enviadas, r.recibidas), (conj([otro]), conj([]), conj([])), "{h}");
    }
}

#[test]
fn bloquea_vale_en_los_dos_sentidos() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, .. } = E::nuevo(m);
    assert!(!n.bloquea(ana, beto) && !n.bloquea(beto, ana));
    mc::ok(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Beto".into() });
    assert!(n.bloquea(ana, beto) && n.bloquea(beto, ana));
    assert!(!n.bloquea(ana, cai) && !n.bloquea(cai, beto));
    mc::ok(&mut n, "ana", Comando::Desbloquear { heroe: ana, otro: beto });
    assert!(!n.bloquea(ana, beto) && !n.bloquea(beto, ana));
}

#[test]
fn los_bots_uno_mismo_el_desconocido_y_el_ajeno_se_rechazan() {
    let m = con_mundo!();
    let E { mut n, ana, beto, bot, .. } = E::nuevo(m);
    assert_eq!(mc::rechazo(&mut n, "ana", pedir(ana, "Robot")), rechazos::SOCIAL_ES_BOT);
    assert_eq!(mc::rechazo(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Robot".into() }), rechazos::SOCIAL_ES_BOT);
    assert_eq!(mc::rechazo(&mut n, "robot", pedir(bot, "Ana")), rechazos::SOCIAL_ES_BOT, "un bot tampoco pide");
    assert_eq!(mc::rechazo(&mut n, "ana", pedir(ana, "ANA")), rechazos::SOCIAL_UNO_MISMO);
    assert_eq!(mc::rechazo(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Ana".into() }), rechazos::SOCIAL_UNO_MISMO);
    assert_eq!(mc::rechazo(&mut n, "ana", pedir(ana, "Nadie")), rechazos::SOCIAL_HEROE_DESCONOCIDO);
    assert_eq!(mc::rechazo(&mut n, "beto", pedir(ana, "Beto")), rechazos::NO_AUTORIZADO, "el héroe es de otra cuenta");
    assert!(n.estado().social.is_empty());
    let _ = beto;
}

#[test]
fn la_foto_guarda_amigos_solicitudes_y_bloqueados() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    mc::ok(&mut n, "ana", pedir(ana, "Cai"));
    mc::ok(&mut n, "beto", Comando::Bloquear { heroe: beto, nombre: "Cai".into() });
    mc::ok(&mut n, "cai", pedir(cai, "Ana"));
    assert!(!n.estado().social.is_empty());
    let (n2, _dir) = mc::retocado(m, &n, |_| {});
    assert_eq!(n2.estado().social, n.estado().social);
    assert_eq!(n2.hash_estado(), n.hash_estado());
}

#[test]
fn la_proyeccion_lleva_las_cuatro_listas_en_el_heroe_propio_y_ninguna_en_el_publico() {
    let m = con_mundo!();
    let E { mut n, ana, beto, cai, dora, .. } = E::nuevo(m);
    mc::ok(&mut n, "ana", pedir(ana, "Beto"));
    mc::ok(&mut n, "beto", responder(beto, ana, true));
    mc::ok(&mut n, "dora", pedir(dora, "Ana"));
    mc::ok(&mut n, "beto", pedir(beto, "Dora"));
    mc::ok(&mut n, "ana", Comando::Bloquear { heroe: ana, nombre: "Cai".into() });
    let propio = |h: u64| propios::heroe(&n, n.heroe(h).unwrap());
    let h = |x: u64| ids::heroe(x);
    let (a, b) = (propio(ana), propio(beto));
    assert_eq!((a.amigos, a.solicitudes_amistad_recibidas, a.solicitudes_amistad_enviadas, a.bloqueados), (vec![h(beto)], vec![h(dora)], vec![], vec![h(cai)]));
    assert_eq!((b.amigos, b.solicitudes_amistad_recibidas, b.solicitudes_amistad_enviadas, b.bloqueados), (vec![h(ana)], vec![], vec![h(dora)], vec![]));
    for suyo in [true, false] {
        let p = vista::heroe_publico(&n, ana, suyo);
        assert!(p.amigos.is_empty() && p.solicitudes_amistad_recibidas.is_empty() && p.solicitudes_amistad_enviadas.is_empty() && p.bloqueados.is_empty());
    }
}

/// Entra como `cuenta` y devuelve el cliente con los nombres de héroe que le llegaron con la `Bienvenida` y sus fotos.
async fn entrar_con_nombres(w: &comun::sesion::Servicio, cuenta: &str) -> (ClientePrueba, BTreeMap<String, String>) {
    let mut c = ClientePrueba::conectar(w.srv.direccion).await;
    c.enviar(mc_::Cuerpo::Hola(hola(&format!("ok:{cuenta}"), TipoCliente::ClienteUnity))).await;
    let m = c.esperar().await;
    let Some(ms::Cuerpo::Bienvenida(b)) = m.cuerpo else { panic!("se esperaba Bienvenida") };
    let mut nombres = m.nombres_heroes;
    for _ in b.ambitos.iter().filter(|a| a.decision != pb::DecisionReanudacion::ReanudaSinNovedad as i32) {
        nombres.extend(c.esperar().await.nombres_heroes);
    }
    (c, nombres)
}

/// Da una orden por el contrato y devuelve lo que llegó hasta su resultado.
async fn dar_con_nombres(c: &mut ClientePrueba, id: &str, cuerpo: orden::Cuerpo) -> (Vec<pb::MensajeDeServidor>, pb::ResultadoOrden) {
    c.enviar(orden_de(id, cuerpo)).await;
    let mut antes = Vec::new();
    loop {
        let m = c.esperar().await;
        if let Some(ms::Cuerpo::Resultado(r)) = m.cuerpo {
            return (antes, r);
        }
        antes.push(m);
    }
}

/// Los héroes que lleva un mensaje de servidor en sus cambios.
fn heroes_de(m: &pb::MensajeDeServidor) -> Vec<&pb::Heroe> {
    let Some(ms::Cuerpo::Delta(d)) = &m.cuerpo else { return vec![] };
    d.cambios.iter().filter_map(|c| c.datos.as_ref()).filter_map(|e| if let Some(Cuerpo::Heroe(h)) = &e.cuerpo { Some(h) } else { None }).collect()
}

#[tokio::test]
async fn por_el_contrato_cada_uno_recibe_lo_suyo_con_los_nombres_y_nadie_mas_se_entera() {
    let m = con_mundo!();
    let E { n, ana, beto, .. } = E::nuevo(m);
    let w = arrancar_con(n).await;
    let (mut ca, mut nombres_ana) = entrar_con_nombres(&w, "ana").await;
    let (mut cb, mut nombres_beto) = entrar_con_nombres(&w, "beto").await;
    let (mut cc, _) = entrar_con_nombres(&w, "cai").await;

    let (antes, r) = dar_con_nombres(&mut ca, "p1", orden::Cuerpo::PedirAmistad(pb::OrdenPedirAmistad { nombre: "Beto".into() })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let suyo: Vec<_> = antes.iter().flat_map(heroes_de).collect();
    assert_eq!(suyo.len(), 1);
    assert_eq!((suyo[0].id.as_str(), suyo[0].solicitudes_amistad_enviadas.as_slice()), (ids::heroe(ana).as_str(), [ids::heroe(beto)].as_slice()));
    antes.iter().for_each(|m| nombres_ana.extend(m.nombres_heroes.clone()));
    assert_eq!(nombres_ana.get(&ids::heroe(beto)).map(String::as_str), Some("Beto"), "la sesión le da el nombre del héroe que nombran sus listas");
    // A Beto le llega su `HEROE` con la solicitud y el nombre de Ana; a Cai, nada.
    let m = cb.esperar().await;
    let recibido = heroes_de(&m);
    assert_eq!((recibido.len(), recibido[0].id.as_str(), recibido[0].solicitudes_amistad_recibidas.as_slice()), (1, ids::heroe(beto).as_str(), [ids::heroe(ana)].as_slice()));
    nombres_beto.extend(m.nombres_heroes);
    assert_eq!(nombres_beto.get(&ids::heroe(ana)).map(String::as_str), Some("Ana"));
    silencio(&mut cc).await;

    let (_, r) = dar_con_nombres(&mut cb, "p2", orden::Cuerpo::ResponderAmistad(pb::OrdenResponderAmistad { heroe_id: ids::heroe(ana), si: true })).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let m = ca.esperar().await;
    assert_eq!(heroes_de(&m)[0].amigos, [ids::heroe(beto)]);
    silencio(&mut cc).await;
    w.parar().await;
}

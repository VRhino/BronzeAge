//! La recuperación del servicio de sesiones cuando la réplica de un repartidor se separa del núcleo (`sesiones`, «Hilos»): en condiciones normales no pasa nunca, así que aquí se fuerza con un
//! generador «traidor». Cada réplica inicial lleva una copia desleal que, UNA vez, hace algo que el original no hace (la réplica cierra una versión de más, o cambia el estado sin cambiar
//! la versión); el repartidor lo nota al comparar con el núcleo, el principal le manda una réplica nueva (sus copias son leales: salen del original) y sus sesiones reciben `Foto` de todos
//! sus ámbitos. Lo que llegó entretanto (el resultado de la orden que lo provocó) espera y se entrega después, y la orden siguiente funciona con normalidad.
//! Con `BRONZEAGE_REPARTIDORES` a 1 o a 3 (todas las réplicas iniciales son desleales, así que se rehacen todas).

mod comun;

use base::Punto;
use comun::sesion::*;
use comun::*;
use contrato::v1::{self as pb, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden, orden_marchar_a, OrdenControlarReloj, OrdenMarcharA, TipoCliente};
use nucleo::{Cx, EventoNucleo, GeneradorDeEventos};
use servidor::prueba::{hola, ClientePrueba};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// El original es leal. Su réplica sale desleal si `desleales` está a `true` en ese momento; la desleal, la primera vez que una columna cambia de plan, programa para ese mismo instante un
/// evento propio que el original no programa: al vencer (en el siguiente paso que repite la réplica, antes de aplicar lo suyo) cierra una versión de más. Con `solo_estado` apunta en cambio un
/// contacto de visión: cambia el estado sin cambiar la versión.
struct Traidor {
    desleales: Arc<AtomicBool>,
    desleal: bool,
    solo_estado: bool,
}

impl GeneradorDeEventos for Traidor {
    fn replica(&self) -> Box<dyn GeneradorDeEventos> {
        Box::new(Traidor { desleales: self.desleales.clone(), desleal: self.desleales.load(Ordering::SeqCst), solo_estado: self.solo_estado })
    }
    fn plan_cambiado(&mut self, cx: &mut Cx<'_>, ejercito: u64, _plan: &base::Plan) {
        if std::mem::take(&mut self.desleal) {
            if self.solo_estado {
                cx.contactos_vision().insert((7, 7));
            } else {
                cx.programar(cx.ahora(), 5, ejercito, 1, 0, 0);
            }
        }
    }
    fn al_vencer(&mut self, cx: &mut Cx<'_>, _entidad: u64, _tipo: u16, _a: u64, _b: u64) {
        cx.emitir(EventoNucleo::nuevo("traidor.extra", cx.ahora(), vec![]));
    }
}

/// Dos jugadores, y el servicio lanzado con las réplicas iniciales desleales (las de después, las de rehacer, salen del original: leales).
async fn arrancar(solo_estado: bool) -> Servicio {
    let desleales = Arc::new(AtomicBool::new(true));
    let mut n = nucleo(30, 30);
    n.crear_ejercito(0, "ana", 1, c(1, 1), 4_000, 350_000).unwrap(); // ej-1, con el héroe 2
    n.crear_ejercito(0, "beto", 2, c(10, 10), 4_000, 350_000).unwrap(); // ej-3, con el héroe 4
    n.agregar_generador(Box::new(Traidor { desleales: desleales.clone(), desleal: false, solo_estado }));
    let w = arrancar_con(n).await;
    desleales.store(false, Ordering::SeqCst); // las réplicas iniciales se sacan dentro de `lanzar`, de forma síncrona
    w
}

fn marchar_a(heroe: &str, p: Punto) -> orden::Cuerpo {
    orden::Cuerpo::MarcharA(OrdenMarcharA {
        heroe_id: heroe.into(),
        objetivo: Some(orden_marchar_a::Objetivo { tipo: Some(orden_marchar_a::objetivo::Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }),
    })
}

/// A dónde va la columna que lleva la entidad (el último vértice de su plan).
fn destino(e: &pb::Entidad) -> Option<(i64, i64)> {
    ejercito(e).plan.as_ref()?.vertices.last()?.p.as_ref().map(|p| (p.x, p.y))
}

/// Lo que `c` recibe tras la separación: una `Foto` de cada uno de sus ámbitos (`n`), la del héroe aparte.
async fn fotos(c: &mut ClientePrueba, n: usize) -> Vec<pb::Foto> {
    let mut fotos = Vec::new();
    for _ in 0..n {
        fotos.push(foto(c).await);
    }
    fotos
}

fn foto_del_heroe(fotos: &[pb::Foto]) -> &pb::Foto {
    fotos.iter().find(|f| f.ambito.as_ref().is_some_and(|a| a.tipo == pb::AmbitoTipo::AmbitoHeroe as i32)).expect("la foto del héroe")
}

fn reloj_orden(peticion: &str, accion: &str) -> mc::Cuerpo {
    orden_de(peticion, orden::Cuerpo::ControlarReloj(OrdenControlarReloj { accion: accion.into(), factor_milesimas: None, hasta_ms: None }))
}

#[tokio::test]
async fn con_la_replica_separada_las_sesiones_reciben_foto_y_la_orden_siguiente_funciona() {
    let w = arrancar(false).await;
    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, b, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut beto, bb, _) = w.conectar(hola("ok:beto", TipoCliente::ClienteUnity)).await;

    // El reloj parado: el mundo no avanza por su cuenta y cada paso que repite la réplica es una orden, así que se sabe en cuál se nota la deslealtad.
    admin.enviar(reloj_orden("r1", "pausar")).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    for c in [&mut admin, &mut ana, &mut beto] {
        assert_eq!(aviso(c).await.codigo, "reloj.cambiado");
    }

    // La primera marcha de ana es la que la réplica desleal toma por su cuenta (programa su hecho de más): hasta aquí las dos versiones van iguales y todo llega como siempre.
    let (deltas, r1) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(r1.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(destino(del_heroe(&deltas)[0].cambios[0].datos.as_ref().unwrap()), Some((c(9, 1).x, c(9, 1).y)));

    // En la siguiente orden de ana la réplica vence ese hecho antes de aplicarla y se queda una versión por delante: lo que llega es la `Foto` de cada ámbito de ana (con la orden ya
    // aplicada: la marcha va en la foto, sin `Delta`) y, DESPUÉS, su resultado, que esperó a la réplica nueva.
    ana.enviar(orden_de("m2", marchar_a("heroe-2", c(1, 9)))).await;
    let recibidas = fotos(&mut ana, b.ambitos.len()).await;
    let r2 = resultado(&mut ana).await;
    assert_eq!((r2.peticion_id.as_str(), r2.resultado), ("m2", pb::Resultado::OrdenAceptada as i32));
    let mut ambitos: Vec<_> = recibidas.iter().map(|f| f.ambito.as_ref().unwrap().id.as_str()).collect();
    ambitos.sort();
    assert_eq!(ambitos, ["f-1", "heroe-2"], "foto de todos sus ámbitos");
    assert!(recibidas.iter().all(|f| f.version == r2.version_tras), "la foto sale del núcleo con la orden ya aplicada");
    let f_heroe = foto_del_heroe(&recibidas);
    assert_eq!(destino(&f_heroe.entidades[0]), Some((c(1, 9).x, c(1, 9).y)), "la foto ya lleva la marcha nueva");

    // Beto no hizo nada, pero su repartidor también se separó (todas las réplicas iniciales eran desleales): foto de todo lo suyo, y nada más.
    fotos(&mut beto, bb.ambitos.len()).await;
    silencio(&mut beto).await;

    // La orden siguiente va por la réplica nueva: su `Delta` continúa donde acaba la foto y llega antes del resultado, como siempre.
    let (deltas, r3) = dar(&mut ana, "m3", marchar_a("heroe-2", c(5, 5))).await;
    assert_eq!(r3.resultado, pb::Resultado::OrdenAceptada as i32);
    let d = del_heroe(&deltas)[0];
    assert_eq!(d.desde, f_heroe.version, "la delta continúa donde acaba la foto");
    assert!(d.hasta <= r3.version_tras);
    assert_eq!(destino(d.cambios[0].datos.as_ref().unwrap()), Some((c(5, 5).x, c(5, 5).y)));
    silencio(&mut beto).await;

    // Lo que ana tiene (foto + delta) coincide con el núcleo.
    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].plan.vertices.last().map(|v| v.p), Some(c(5, 5)));
}

/// La misma recuperación cuando la réplica queda en la MISMA versión pero con otro estado: solo lo ve la huella, que va cada 512 tandas de pasos. Para llegar a ellas sin esperar se acelera el reloj
/// y se abre una `VISTA` (con alguna abierta el hilo principal despierta en cada muestreo de visión, y cada despertar es una tanda).
#[tokio::test]
async fn con_el_mismo_numero_de_version_y_otro_estado_la_huella_separa_la_replica() {
    let w = arrancar(true).await;
    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, b, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    admin.enviar(orden_de("r1", orden::Cuerpo::ControlarReloj(OrdenControlarReloj { accion: "fijar_factor".into(), factor_milesimas: Some(600_000), hasta_ms: None }))).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(aviso(&mut ana).await.codigo, "reloj.cambiado");
    ana.enviar(mc::Cuerpo::Vista(pb::CambiarVista {
        rectangulo: Some(pb::Rectangulo { min: Some(pb::Punto { x: 0, y: 0 }), max: Some(pb::Punto { x: 100_000, y: 100_000 }) }),
        ..Default::default()
    }))
    .await;

    // La marcha de ana es la que la réplica desleal toma por su cuenta (apunta un contacto que el original no apunta): las versiones van iguales y ana recibe lo de siempre, hasta que
    // la huella de la tanda 512 las separa. Entonces llega la `Foto` de todos sus ámbitos (los de antes y la `VISTA`) y la orden siguiente va por la réplica nueva.
    let (_, r1) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(r1.resultado, pb::Resultado::OrdenAceptada as i32);
    // Hasta la huella ana no recibe nada, y `esperar` falla tras 5 s de silencio: en Windows el temporizador despierta cada ~15 ms, no cada 1, y las 512 tandas tardan unos 8 s.
    // Se espera a trozos de 4 s (cortar la espera no pierde mensajes), con un tope de 60.
    let mut ambitos = std::collections::BTreeSet::new();
    let tope = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while ambitos.len() < b.ambitos.len() + 1 {
        assert!(std::time::Instant::now() < tope, "la huella no separó la réplica en 60 s");
        if let Ok(Some(ms::Cuerpo::Foto(f))) = tokio::time::timeout(std::time::Duration::from_secs(4), ana.esperar()).await.map(|m| m.cuerpo) {
            let a = f.ambito.unwrap();
            ambitos.insert((a.tipo, a.id));
        }
    }
    let esperados = [(pb::AmbitoTipo::AmbitoHeroe, "heroe-2"), (pb::AmbitoTipo::AmbitoFaccion, "f-1"), (pb::AmbitoTipo::AmbitoVista, "f-1")];
    assert_eq!(ambitos, esperados.iter().map(|(t, id)| (*t as i32, id.to_string())).collect(), "foto de todos sus ámbitos, la vista también");

    // La orden siguiente funciona: su resultado llega aceptado (con el reloj acelerado la llegada de la columna puede cruzarse con él) y la columna acaba donde se le mandó.
    let (deltas, r2) = dar(&mut ana, "m2", marchar_a("heroe-2", c(1, 9))).await;
    assert_eq!(r2.resultado, pb::Resultado::OrdenAceptada as i32);
    if !deltas.iter().any(|d| d.eventos.iter().any(|e| e.codigo == "ejercito.llega")) {
        esperar_hecho(&mut ana, "ejercito.llega").await;
    }
    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].posicion, c(1, 9));
}

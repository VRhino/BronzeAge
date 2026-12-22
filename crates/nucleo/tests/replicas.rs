mod comun;

use base::Punto;
use comun::sesion::*;
use comun::*;
use contrato::v1::{self as pb, mensaje_de_cliente as mc, mensaje_de_servidor as ms, orden, orden_marchar_a, OrdenControlarReloj, OrdenMarcharA, TipoCliente};
use nucleo::{Cx, EventoNucleo, GeneradorDeEventos};
use servidor::prueba::{hola, ClientePrueba};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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

async fn arrancar(solo_estado: bool) -> Servicio {
    let desleales = Arc::new(AtomicBool::new(true));
    let mut n = nucleo(30, 30);
    n.crear_ejercito(0, "ana", 1, c(1, 1), 4_000, 350_000).unwrap();
    n.crear_ejercito(0, "beto", 2, c(10, 10), 4_000, 350_000).unwrap();
    n.agregar_generador(Box::new(Traidor { desleales: desleales.clone(), desleal: false, solo_estado }));
    let w = arrancar_con(n).await;
    desleales.store(false, Ordering::SeqCst);
    w
}

fn marchar_a(heroe: &str, p: Punto) -> orden::Cuerpo {
    orden::Cuerpo::MarcharA(OrdenMarcharA {
        heroe_id: heroe.into(),
        objetivo: Some(orden_marchar_a::Objetivo { tipo: Some(orden_marchar_a::objetivo::Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }),
    })
}

fn destino(e: &pb::Entidad) -> Option<(i64, i64)> {
    ejercito(e).plan.as_ref()?.vertices.last()?.p.as_ref().map(|p| (p.x, p.y))
}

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

    admin.enviar(reloj_orden("r1", "pausar")).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    for c in [&mut admin, &mut ana, &mut beto] {
        assert_eq!(aviso(c).await.codigo, "reloj.cambiado");
    }

    let (deltas, r1) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(r1.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(destino(del_heroe(&deltas)[0].cambios[0].datos.as_ref().unwrap()), Some((c(9, 1).x, c(9, 1).y)));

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

    fotos(&mut beto, bb.ambitos.len()).await;
    silencio(&mut beto).await;

    let (deltas, r3) = dar(&mut ana, "m3", marchar_a("heroe-2", c(5, 5))).await;
    assert_eq!(r3.resultado, pb::Resultado::OrdenAceptada as i32);
    let d = del_heroe(&deltas)[0];
    assert_eq!(d.desde, f_heroe.version, "la delta continúa donde acaba la foto");
    assert!(d.hasta <= r3.version_tras);
    assert_eq!(destino(d.cambios[0].datos.as_ref().unwrap()), Some((c(5, 5).x, c(5, 5).y)));
    silencio(&mut beto).await;

    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].plan.vertices.last().map(|v| v.p), Some(c(5, 5)));
}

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

    let (_, r1) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(r1.resultado, pb::Resultado::OrdenAceptada as i32);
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

    let (deltas, r2) = dar(&mut ana, "m2", marchar_a("heroe-2", c(1, 9))).await;
    assert_eq!(r2.resultado, pb::Resultado::OrdenAceptada as i32);
    if !deltas.iter().any(|d| d.eventos.iter().any(|e| e.codigo == "ejercito.llega")) {
        esperar_hecho(&mut ana, "ejercito.llega").await;
    }
    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].posicion, c(1, 9));
}

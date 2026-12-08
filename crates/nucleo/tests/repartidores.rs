//! El servicio de sesiones con varios repartidores (`sesiones`, «Hilos»): cada sesión va al de su Facción y todos repiten lo que el hilo principal aplica, así que a cada una le llega
//! lo suyo venga de quien venga la orden. Va en su propio binario, con una sola prueba, porque el número de repartidores se lee del entorno del proceso al lanzar el servicio (por
//! defecto depende de la máquina: con pocos núcleos sería uno).

mod comun;

use comun::sesion::*;
use comun::*;
use contrato::v1::{self as pb, orden, orden_marchar_a, OrdenControlarReloj, OrdenMarcharA, TipoCliente};
use servidor::prueba::hola;

fn marchar_a(heroe: &str, p: base::Punto) -> orden::Cuerpo {
    orden::Cuerpo::MarcharA(OrdenMarcharA {
        heroe_id: heroe.into(),
        objetivo: Some(orden_marchar_a::Objetivo { tipo: Some(orden_marchar_a::objetivo::Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }),
    })
}

#[tokio::test]
async fn con_tres_repartidores_cada_sesion_recibe_lo_suyo_y_en_su_orden() {
    std::env::set_var("BRONZEAGE_REPARTIDORES", "3");
    let mut n = nucleo(30, 30);
    n.crear_ejercito(0, "ana", 1, c(1, 1), 4_000, 350_000).unwrap(); // ej-1, con el héroe 2: Facción 1, repartidor 1
    n.crear_ejercito(0, "beto", 2, c(10, 10), 4_000, 350_000).unwrap(); // ej-3, con el héroe 4: Facción 2, repartidor 2
    let w = arrancar_con(n).await;
    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut beto, _, _) = w.conectar(hola("ok:beto", TipoCliente::ClienteUnity)).await;

    // El cambio de reloj se avisa a todas las sesiones, estén en el repartidor que estén. Con el reloj parado el mundo no avanza solo: lo que llegue después es de las órdenes.
    admin.enviar(orden_de("r1", orden::Cuerpo::ControlarReloj(OrdenControlarReloj { accion: "pausar".into(), factor_milesimas: None, hasta_ms: None }))).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    for c in [&mut admin, &mut ana, &mut beto] {
        assert_eq!(aviso(c).await.codigo, "reloj.cambiado");
    }

    // La orden de ana: su `Delta` le llega antes que su resultado (los dos salen por su repartidor, en ese orden)...
    let (deltas, ra) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(ra.resultado, pb::Resultado::OrdenAceptada as i32);
    let d = del_heroe(&deltas)[0];
    assert_eq!(d.hasta, ra.version_tras);
    // ...la administración la ve por el suyo, que repitió la misma orden sin ser de una sesión suya...
    assert_eq!(delta(&mut admin).await.hasta, ra.version_tras);
    // ...y a beto, de otra Facción, no le llega nada.
    silencio(&mut beto).await;

    // La orden de beto sale de la réplica de su repartidor, que va por donde va el núcleo: su `Delta` parte de la versión que tenía y llega a la que dejó su orden.
    let (deltas, rb) = dar(&mut beto, "m2", marchar_a("heroe-4", c(10, 5))).await;
    assert_eq!(rb.resultado, pb::Resultado::OrdenAceptada as i32);
    assert!(rb.version_tras > ra.version_tras);
    assert_eq!(del_heroe(&deltas)[0].hasta, rb.version_tras);
    assert_eq!(delta(&mut admin).await.hasta, rb.version_tras);
    silencio(&mut ana).await;

    let nucleo = w.parar().await;
    assert_eq!(nucleo.estado().ejercitos[&1].plan.vertices.last().map(|v| v.p), Some(c(9, 1)));
    assert_eq!(nucleo.estado().ejercitos[&3].plan.vertices.last().map(|v| v.p), Some(c(10, 5)));
}

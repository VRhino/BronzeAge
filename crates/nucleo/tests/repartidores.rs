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
    n.crear_ejercito(0, "ana", 1, c(1, 1), 4_000, 350_000).unwrap();
    n.crear_ejercito(0, "beto", 2, c(10, 10), 4_000, 350_000).unwrap();
    let w = arrancar_con(n).await;
    let (mut admin, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, _, _) = w.conectar(hola("ok:ana", TipoCliente::ClienteUnity)).await;
    let (mut beto, _, _) = w.conectar(hola("ok:beto", TipoCliente::ClienteUnity)).await;

    admin.enviar(orden_de("r1", orden::Cuerpo::ControlarReloj(OrdenControlarReloj { accion: "pausar".into(), factor_milesimas: None, hasta_ms: None }))).await;
    assert_eq!(resultado(&mut admin).await.resultado, pb::Resultado::OrdenAceptada as i32);
    for c in [&mut admin, &mut ana, &mut beto] {
        assert_eq!(aviso(c).await.codigo, "reloj.cambiado");
    }

    let (deltas, ra) = dar(&mut ana, "m1", marchar_a("heroe-2", c(9, 1))).await;
    assert_eq!(ra.resultado, pb::Resultado::OrdenAceptada as i32);
    let d = del_heroe(&deltas)[0];
    assert_eq!(d.hasta, ra.version_tras);
    assert_eq!(delta(&mut admin).await.hasta, ra.version_tras);
    silencio(&mut beto).await;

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

mod comun;

use base::Punto;
use comun::sesion::*;
use comun::*;
use contrato::v1::{self as pb, orden, TipoCliente, TipoEntidad};
use militar::catalogo::Tropa;
use prost_types::{value::Kind, Struct, Value};

fn texto(x: &str) -> Value {
    Value { kind: Some(Kind::StringValue(x.into())) }
}
fn numero(x: i64) -> Value {
    Value { kind: Some(Kind::NumberValue(x as f64)) }
}
fn punto(p: Punto) -> Value {
    Value { kind: Some(Kind::StructValue(Struct { fields: [("x".to_owned(), numero(p.x)), ("y".to_owned(), numero(p.y))].into() })) }
}

fn admin(codigo: &str, parametros: Vec<(&str, Value)>) -> orden::Cuerpo {
    orden::Cuerpo::Administracion(pb::OrdenDeAdministracion { codigo: codigo.into(), parametros: Some(Struct { fields: parametros.into_iter().map(|(k, v)| (k.to_owned(), v)).collect() }) })
}

fn marchar_a_punto(heroe: &str, p: Punto) -> orden::Cuerpo {
    use pb::orden_marchar_a::{objetivo::Tipo, Objetivo};
    orden::Cuerpo::MarcharA(pb::OrdenMarcharA { heroe_id: heroe.into(), objetivo: Some(Objetivo { tipo: Some(Tipo::Punto(pb::Punto { x: p.x, y: p.y })) }) })
}

fn atacar_ejercito(heroe: &str, objetivo: &str, declara_guerra: Option<bool>) -> orden::Cuerpo {
    use pb::orden_atacar::{objetivo::Tipo, Objetivo};
    orden::Cuerpo::Atacar(pb::OrdenAtacar { heroe_id: heroe.into(), objetivo: Some(Objetivo { tipo: Some(Tipo::EjercitoId(objetivo.into())) }), declara_guerra })
}

fn creadas(r: &pb::ResultadoOrden) -> Vec<(TipoEntidad, &str)> {
    r.creadas.iter().map(|c| (TipoEntidad::try_from(c.entidad).unwrap(), c.id.as_str())).collect()
}

#[tokio::test]
async fn la_administracion_monta_un_mundo_por_el_contrato_y_los_jugadores_lo_juegan_con_sus_ordenes() {
    let mut n = nucleo(30, 30);
    n.avanzar_hasta(10 * 60_000);
    let w = arrancar_con(n).await;
    let (mut admin_c, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (mut ana, f) = w.entrar("ana", TipoCliente::ClienteUnity).await;
    let (mut beto, _) = w.entrar("beto", TipoCliente::ClienteUnity).await;
    assert!(f.entidades.is_empty());

    let crear = |cuenta: &str, faccion: &str, p: Punto| admin("crear_ejercito", vec![("cuenta", texto(cuenta)), ("faccion_id", texto(faccion)), ("posicion", punto(p)), ("velocidad", numero(4_000)), ("viveres", numero(350_000))]);
    let (_, r) = dar(&mut ana, "a0", crear("ana", "f-1", c(10, 10))).await;
    assert_eq!(rechazo(&r), "no_autorizado");

    let (deltas, r) = dar(&mut admin_c, "m1", crear("ana", "f-1", c(10, 10))).await;
    assert_eq!((creadas(&r), deltas.len()), (vec![(TipoEntidad::Ejercito, "ej-1")], 1), "la administración lo ve todo (ámbito ADMIN)");
    let f = foto(&mut ana).await;
    assert_eq!((f.ambito.unwrap().id.as_str(), columnas(&f.entidades).iter().map(|e| e.id.as_str()).collect::<Vec<_>>()), ("heroe-2", vec!["ej-1"]), "la dueña recibe su columna");
    assert_eq!(foto(&mut ana).await.ambito.unwrap().id, "f-1");
    let (_, r) = dar(&mut admin_c, "m2", crear("beto", "f-2", Punto::new(c(10, 10).x + 1_000, c(10, 10).y))).await;
    assert_eq!(creadas(&r), [(TipoEntidad::Ejercito, "ej-3")]);
    assert_eq!(columnas(&foto(&mut beto).await.entidades).iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["ej-3"]);
    assert_eq!(foto(&mut beto).await.ambito.unwrap().id, "f-2");
    esperar_hecho(&mut ana, "ejercito.encuentro").await;
    esperar_hecho(&mut beto, "ejercito.encuentro").await;
    for (peticion, heroe) in [("m3", "heroe-2"), ("m4", "heroe-4")] {
        let cantidad = militar::Reglas::cargar().tropas.tropa(Tropa::MiliciaLanceros).unidades;
        let (_, r) = dar(&mut admin_c, peticion, admin("dar_escuadra", vec![("heroe_id", texto(heroe)), ("tropa_id", texto("milicia_lanceros")), ("cantidad", numero(cantidad))])).await;
        assert_eq!(creadas(&r)[0].0, TipoEntidad::Escuadron);
        delta(if heroe == "heroe-2" { &mut ana } else { &mut beto }).await;
    }
    let (_, r) = dar(&mut admin_c, "m5", admin("fijar_relacion", vec![("faccion_a_id", texto("f-1")), ("faccion_b_id", texto("f-2")), ("relacion", texto("guerra"))])).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    esperar_hecho(&mut ana, "cronica.entrada").await;
    esperar_hecho(&mut beto, "cronica.entrada").await;

    let (deltas, r) = dar(&mut ana, "p1", marchar_a_punto("heroe-2", Punto::new(c(10, 10).x, c(10, 10).y + 4_000))).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!(del_heroe(&deltas).len(), 1);
    assert_eq!(columnas_de(del_heroe(&deltas)[0])[0].estado, pb::EstadoColumna::ColumnaMarchando as i32);
    let (_, r) = dar(&mut beto, "b0", marchar_a_punto("heroe-2", c(1, 1))).await;
    assert_eq!(rechazo(&r), "no_autorizado");
    let (deltas, r) = dar(&mut ana, "p2", orden::Cuerpo::EstacionarEjercito(pb::OrdenEstacionarEjercito { ejercito_id: "ej-1".into() })).await;
    assert_eq!((r.resultado, del_heroe(&deltas).len()), (pb::Resultado::OrdenAceptada as i32, 1));
    assert_eq!(columnas_de(del_heroe(&deltas)[0])[0].estado, pb::EstadoColumna::ColumnaEstacionada as i32);

    let (_, r) = dar(&mut ana, "p3", atacar_ejercito("heroe-2", "ej-3", None)).await;
    assert_eq!(r.resultado, pb::Resultado::OrdenAceptada as i32, "{r:?}");
    let (_, r) = dar(&mut beto, "b1", atacar_ejercito("heroe-2", "ej-3", None)).await;
    assert_eq!(rechazo(&r), "no_autorizado", "beto no manda el héroe de ana");
    let (_, r) = dar(&mut ana, "p4", atacar_ejercito("heroe-2", "heroe-4", None)).await;
    assert_eq!(rechazo(&r), "ejercito.desconocido");
    let n = w.parar().await;
    assert!(!n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo.starts_with("combate.")).collect::<Vec<_>>().is_empty());
}

fn alta_auditoria(cuenta: &str) -> orden::Cuerpo {
    admin("crear_ejercito", vec![("cuenta", texto(cuenta)), ("faccion_id", texto("f-1")),
        ("posicion", punto(c(10, 10))), ("velocidad", numero(4_000)), ("viveres", numero(350_000))])
}

#[tokio::test]
async fn nuc_06_no_aceptar_una_clave_vacia_que_colisiona_con_otra_orden() {
    let w = arrancar_con(nucleo(30, 30)).await;
    let (mut cliente, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (_, a) = dar(&mut cliente, "", alta_auditoria("ana")).await;
    let (_, b) = dar(&mut cliente, "", alta_auditoria("beto")).await;
    let (_, control) = dar(&mut cliente, "otra", alta_auditoria("beto")).await;
    drop(cliente);
    w.parar().await;
    assert_eq!(control.resultado, pb::Resultado::OrdenAceptada as i32);
    assert_eq!((a.resultado, b.resultado), (pb::Resultado::OrdenRechazada as i32, pb::Resultado::OrdenRechazada as i32));
}

#[tokio::test]
async fn nuc_35_reintentar_un_alta_conserva_la_referencia_creada() {
    let w = arrancar_con(nucleo(30, 30)).await;
    let (mut cliente, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (_, a) = dar(&mut cliente, "alta", alta_auditoria("ana")).await;
    cliente.cerrar().await;
    let (mut cliente, _) = w.entrar("admin", TipoCliente::ClienteAdminWeb).await;
    let (_, b) = dar(&mut cliente, "alta", alta_auditoria("ana")).await;
    drop(cliente);
    w.parar().await;
    assert_eq!(creadas(&a).len(), 1);
    assert_eq!(b.resultado, pb::Resultado::OrdenDuplicada as i32);
    assert_eq!(b.version_tras, a.version_tras);
    assert_eq!(creadas(&b), creadas(&a));
}

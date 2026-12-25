use super::pruebas::*;
use super::*;
use crate::estado::Dato;
use crate::estado_cercos::{Brecha, Descanso, HoraDeAsalto, PlazaCercada};
use crate::proyeccion::ambito::Ambito;
use crate::proyeccion::propios::{self, Espectador};
use crate::proyeccion::vista::{Mirada, Perspectiva};
use vision::Rect;
use crate::Comando;
use asentamiento::Recurso;
use base::Punto;
use contrato::v1 as pb;
use pb::entidad::Cuerpo;

const AJENA: u32 = 3;

fn columna(e: &mut Esc, cuenta: &str, faccion: u32, dx: i64) -> u64 {
    let p = e.n.estado().asentamientos[&e.plaza].posicion;
    let c = e.n.crear_ejercito(e.n.ahora(), cuenta, faccion, Punto::new(p.x + dx, p.y), 500, 100_000).unwrap();
    e.n.ejercito(c).unwrap().columna.lider
}

fn como(e: &Esc, heroe: u64, id: u64) -> pb::Cerco {
    match propios::proyectar(&e.n, Espectador::Heroe(Some(heroe)), Clase::Cerco, id).existen.pop() {
        Some((_, _, Cuerpo::Cerco(c))) => c,
        otro => panic!("sin cerco: {otro:?}"),
    }
}

fn en_la_vista(e: &Esc, faccion: u32, heroe: u64) -> Option<pb::Cerco> {
    let todo = Rect { min: Punto::new(-1_000_000_000, -1_000_000_000), max: Punto::new(1_000_000_000, 1_000_000_000) };
    let mirada = Mirada::de(&e.n, Perspectiva::Faccion(faccion));
    let visibles = mirada.contenido(Some(heroe), todo, &Default::default());
    visibles.iter().find(|v| v.clave.0 == pb::TipoEntidad::Cerco as i32).map(|v| match v.cuerpo() {
        Some(Cuerpo::Cerco(c)) => c,
        otro => panic!("{otro:?}"),
    })
}

fn cercado(e: &mut Esc) -> u64 {
    e.con_cerco(|c| {
        c.almacen.insert(Recurso::Trigo, 12_000);
        c.dotacion = (85, 1);
        c.sin_viveres_desde = Some(5);
        (c.armas, c.armando) = ([5, 1, 2], Some((combate::cerco::Arma::Torre, 7)));
    })
}

#[test]
fn el_almacen_el_consumo_y_la_guarnicion_solo_los_ve_el_atacante_y_quien_esta_dentro() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (suyo, defensor, ajeno) = (e.lider, columna(&mut e, "def", DEFENSOR, 4_000), columna(&mut e, "eva", AJENA, 5_000));
    let id = cercado(&mut e);
    let c = como(&e, suyo, id);
    assert_eq!(c.almacen.unwrap().por_id.values().copied().collect::<Vec<_>>(), [12_000]);
    assert!(c.consumo_por_minuto > 0);
    assert_eq!(c.sin_viveres_desde_ms, Some(5));
    assert_eq!((c.armas, c.armando), (Some(pb::ArmasDeAsedio { escalas: 5, arietes: 1, torres: 2 }), Some(pb::ArmaEnObra { arma: pb::ArmaDeAsedio::ArmaTorre as i32, lista_en_ms: 7 })));
    for h in [defensor, ajeno] {
        let c = como(&e, h, id);
        assert_eq!((c.almacen, c.consumo_por_minuto, c.sin_viveres_desde_ms, c.guarnicion_ids.len()), (None, 0, None, 0));
        assert_eq!((c.armas, c.armando), (None, None));
        assert_eq!((c.faccion_atacante_id.as_str(), c.hora), ("f-1", 21), "lo demás es público");
    }
    e.n.estado.militar.heroes.get_mut(&ajeno).unwrap().heroe.presencia.ubicacion = Ubicacion::Cerco(id);
    assert!(como(&e, ajeno, id).almacen.is_some(), "quien está dentro lo ve");
}

#[test]
fn lo_que_daria_cada_final_lo_ve_solo_el_atacante_y_se_rehace_cada_minuto_mientras_elige() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (suyo, defensor) = (e.lider, columna(&mut e, "def", DEFENSOR, 4_000));
    let id = e.con_cerco(|c| c.ampliaciones = 1);
    let c = como(&e, suyo, id);
    assert_eq!((c.ampliaciones_de_almacen, c.opciones_de_fin), (1, None), "sin elección no hay nada que enseñar");
    let (t, mia, plaza) = (e.n.ahora(), e.n.heroe(suyo).unwrap().columna.unwrap(), e.plaza);
    e.n.abrir_eleccion(t, id, vec![mia], vec![]);
    e.n.cerrar_version(t, false);
    let o = como(&e, suyo, id).opciones_de_fin.expect("elige");
    assert_eq!((o.sin_vasallaje, o.nivel_al_arrasar, o.tributo_maximo_por_minuto.is_some()), (None, 0, true));
    let c = como(&e, defensor, id);
    assert_eq!((c.ampliaciones_de_almacen, c.opciones_de_fin), (0, None));
    let antes = e.n.version_de(Clase::Cerco, id);
    e.n.mirar_elecciones(plaza, t);
    e.n.cerrar_version(t, false);
    assert!(e.n.version_de(Clase::Cerco, id) > antes);
}

#[test]
fn el_cerco_llega_a_las_dos_facciones_y_desaparece_al_acabar() {
    let m = con_mundo!();
    let mut e = montar(m);
    e.n.ajustes.auditar_cambios = true;
    e.n.rebasar_auditoria();
    e.n.cerrar_version(e.n.ahora(), true);
    let id = cercado(&mut e);
    let lo_tiene = |e: &Esc, f| e.n.entidades_de(Ambito::Faccion(f)).contains(&(Clase::Cerco, id));
    assert!(lo_tiene(&e, ATACANTE) && lo_tiene(&e, DEFENSOR) && !lo_tiene(&e, AJENA));
    let t = e.n.ahora();
    e.n.desmontar_cerco(t, id, 0);
    e.n.cerrar_version(t, false);
    assert!(!lo_tiene(&e, ATACANTE) && !lo_tiene(&e, DEFENSOR));
    let quita = propios::cambios(&e.n, Espectador::Heroe(Some(e.lider)), Clase::Cerco, id, true);
    assert_eq!((quita.len(), quita[0].tipo), (1, pb::TipoCambio::CambioQuita as i32));
}

#[test]
fn en_la_vista_solo_lo_recibe_quien_ve_el_campamento_o_la_ciudad_o_es_parte() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (suyo, defensor) = (e.lider, columna(&mut e, "def", DEFENSOR, 4_000));
    let lejos = columna(&mut e, "eva", AJENA, 2_000_000);
    cercado(&mut e);
    assert!(en_la_vista(&e, ATACANTE, suyo).unwrap().almacen.is_some());
    assert!(en_la_vista(&e, DEFENSOR, defensor).unwrap().almacen.is_none());
    assert_eq!(en_la_vista(&e, AJENA, lejos), None);
    let cerca = columna(&mut e, "gus", AJENA, 6_000);
    e.n.cerrar_version(e.n.ahora(), true);
    assert!(en_la_vista(&e, AJENA, cerca).unwrap().almacen.is_none());
}

#[test]
fn la_guarnicion_y_el_peso_tocan_el_cerco() {
    let m = con_mundo!();
    let mut e = montar(m);
    let suyo = e.lider;
    let escuadra = e.ok("admin", Comando::DarEscuadra { heroe: suyo, tropa: militar::catalogo::Tropa::MiliciaLanceros, cantidad: 10 }).creadas[0];
    let id = cercado(&mut e);
    e.n.ajustes.auditar_cambios = true;
    e.n.rebasar_auditoria();
    let antes = e.n.version_de(Clase::Cerco, id);
    let t = e.n.ahora();
    e.n.estado.militar.heroes.get_mut(&suyo).unwrap().heroe.escuadras.iter_mut().find(|s| s.id == escuadra).unwrap().contenedor = Contenedor::Cerco(id);
    e.n.tr.tocar(Clase::Heroe, suyo);
    e.n.cerrar_version(t, false);
    let con_guarnicion = e.n.version_de(Clase::Cerco, id);
    assert!(con_guarnicion > antes);
    assert_eq!(como(&e, suyo, id).guarnicion_ids, [crate::proyeccion::ids::escuadra(escuadra)]);
    e.n.estado.politica.facciones.sumar_prestigio(ATACANTE, 10);
    e.n.tr.tocar(Clase::Faccion, u64::from(ATACANTE));
    e.n.cerrar_version(t, false);
    assert!(e.n.version_de(Clase::Cerco, id) > con_guarnicion);
}

#[test]
fn la_ciudad_muestra_brechas_y_descanso_y_el_ticket_las_lleva() {
    let m = con_mundo!();
    let mut e = montar(m);
    let (plaza, suyo) = (e.plaza, e.lider);
    let brecha = Brecha { id: 1, recinto: 2, desde: 3, celdas: 4, abierta_en: 5, cierra_en: Some(6) };
    e.n.estado.cercos.plazas.insert(plaza, PlazaCercada { brechas: vec![brecha], siguiente_brecha: 2, ultima_brecha_en: Some(5), descanso: Some(Descanso { hasta: 70, peso: 3 }), ..Default::default() });
    let Some((_, _, Cuerpo::Asentamiento(a))) = propios::proyectar(&e.n, Espectador::Heroe(Some(suyo)), Clase::Asentamiento, plaza).existen.pop() else { panic!("sin plaza") };
    assert_eq!((a.brechas[0].desde, a.brechas[0].celdas, a.brechas[0].cierra_en_ms), (3, 4, Some(6)));
    assert_eq!(a.brechas[0].recinto_id, crate::proyeccion::ids::recinto(plaza, 2));
    assert_eq!(a.descanso_de_asalto, Some(pb::DescansoDeAsalto { hasta_ms: 70, peso: 3 }));
    let recinto = |id, brechas| combate::ciclo::RecintoCongelado { id, nivel: 1, celdas: vec![], brechas };
    let p = combate::ciclo::PlazaCongelada { layout_version: 1, unidades_por_celda: 1, edificios: vec![], recintos: vec![recinto(1, vec![]), recinto(2, vec![(3, 4)])], ..Default::default() };
    let mapa = crate::proyeccion::batalla::mapa_de_plaza(&e.n, plaza, &p, base::Punto::default(), None);
    assert_eq!(mapa.recintos.iter().map(|r| r.brechas.clone()).collect::<Vec<_>>(), [vec![], vec![pb::TramoDeBrecha { desde: 3, celdas: 4 }]]);
}

#[test]
fn la_faccion_y_el_directorio_dicen_la_hora_y_el_cambio_pendiente() {
    let m = con_mundo!();
    let mut e = montar(m);
    let en = e.n.ahora() + 1_000;
    e.n.estado.cercos.horas.insert(DEFENSOR, HoraDeAsalto { hora: 21, cambio: Some((19, en)) });
    let f = propios::faccion_publica(&e.n, DEFENSOR);
    assert_eq!((f.hora_de_asalto, f.hora_de_asalto_nueva, f.hora_nueva_en_ms), (21, Some(19), Some(en)));
    let d = propios::directorio_facciones(&e.n).into_iter().find(|d| d.id == "f-2").unwrap();
    assert_eq!((d.hora_de_asalto, d.hora_de_asalto_nueva, d.hora_nueva_en_ms), (21, Some(19), Some(en)));
    e.n.estado.cercos.horas.insert(DEFENSOR, HoraDeAsalto { hora: 21, cambio: Some((19, e.n.ahora())) });
    assert_eq!(propios::faccion_publica(&e.n, DEFENSOR).hora_de_asalto_nueva, None, "el cambio ya vigente no está pendiente");
}

#[test]
fn la_cronica_cuenta_el_cerco_a_las_dos_facciones() {
    let m = con_mundo!();
    let mut e = montar(m);
    let id = cercado(&mut e);
    let t = e.n.ahora();
    e.n.desmontar_cerco(t, id, 3);
    e.n.cerrar_version(t, false);
    let entradas: Vec<_> = e.hechos("cronica.entrada").into_iter().filter(|h| h.valores.iter().any(|(k, d)| *k == "tipo" && matches!(d, Dato::Texto(x) if x.starts_with("cerco.")))).collect();
    let dato = |i: usize, clave| entradas[i].valores.iter().find(|(k, _)| *k == clave).map(|(_, d)| d.clone());
    let las_dos = Some(Dato::Lista(vec![Dato::Texto("f-1".into()), Dato::Texto("f-2".into())]));
    assert_eq!(entradas.len(), 2);
    assert_eq!((dato(0, "tipo"), dato(0, "faccionIds")), (Some(Dato::Texto("cerco.plantado".into())), las_dos.clone()));
    assert_eq!((dato(1, "tipo"), dato(1, "faccionIds")), (Some(Dato::Texto("cerco.acabado".into())), las_dos));
    assert_eq!(entradas[1].dato("motivo"), Some(3));
}

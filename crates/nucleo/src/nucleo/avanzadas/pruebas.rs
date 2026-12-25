use super::super::pueblos::pruebas::{alrededor, avanzada, ordenar, puntos_propios};
use super::super::tomada::pruebas::dos_plazas;
use super::*;
use crate::memoria::OrigenIntel;

fn heroe(n: &Nucleo) -> u64 {
    n.heroes().find(|h| h.cuenta == "c0").expect("el fundador").heroe.id
}

fn colocar(n: &mut Nucleo, plaza: u64, posicion: Punto) -> Option<&'static str> {
    let heroe = heroe(n);
    ordenar(n, Comando::ColocarAvanzada { asentamiento: plaza, heroe, posicion })
}

fn subir(n: &mut Nucleo, plaza: u64) {
    assert_eq!(ordenar(n, Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 5 }), None);
}

#[test]
fn la_avanzada_no_pasa_de_donde_llegaria_la_base_de_su_ciudad_sin_rivales() {
    let Some((mut n, a, _)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    subir(&mut n, a);
    n.estado.reglas.territorio.techos = vec![15_000, 18_000, 21_000, 24_000, 27_000];
    n.rehacer_tierra();
    let centro = n.estado.asentamientos[&a].posicion;
    let en_la_base: Vec<bool> = alrededor(centro, 1_000, 60_000).map(|p| n.en_zona(a, p)).collect();
    let empuja = alrededor(centro, 14_000, 30_000).find(|&p| n.en_zona(a, p)).expect("tierra propia");
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas.push(avanzada(9_001, empuja, EstadoAvanzada::Operativa));
    n.rehacer_tierra();
    let ganados: Vec<Punto> = alrededor(centro, 1_000, 60_000).zip(en_la_base).filter(|&(p, antes)| !antes && n.en_zona(a, p)).map(|x| x.0).collect();
    assert!(!ganados.is_empty(), "la ciudadela gana tierra más allá de la base");
    let fuera = ganados.into_iter().any(|p| colocar(&mut n, a, p) == Some(rechazos::AVANZADA_FUERA_DE_LA_BASE));
    assert!(fuera, "en lo ganado por empuje no se encadena otra avanzada");
}

#[test]
fn la_avanzada_llega_hasta_el_ultimo_contorno_de_la_base_por_nivel_aunque_la_ciudad_no_haya_crecido() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    n.estado.asentamientos.remove(&b);
    assert_eq!(ordenar(&mut n, Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 3 }), None);
    n.estado.reglas.territorio.techos = vec![15_000, 20_000, 25_000, 30_000, 35_000];
    n.estado.asentamientos.get_mut(&a).expect("existe").radio = 14_000;
    let plaza = &n.estado.asentamientos[&a];
    let (centro, radio, techo) = (plaza.posicion, plaza.radio, n.estado.reglas.territorio.techo(3));
    assert!(radio < techo, "la ciudad aún no llena su nivel");
    n.rehacer_tierra();
    let bases = crate::proyeccion::interior::asentamiento(&n, a).expect("existe").base_por_nivel;
    assert_eq!(bases.iter().map(|b| b.nivel).collect::<Vec<_>>(), [1, 2, 3]);
    let ultima = &bases[2].zona;
    let empuja = alrededor(centro, 14_000, 30_000).filter(|&p| n.en_zona(a, p)).max_by_key(|p| p.dist(centro)).expect("tierra propia");
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas.push(avanzada(9_001, empuja, EstadoAvanzada::Operativa));
    n.rehacer_tierra();
    let puntos: Vec<Punto> = puntos_propios(&n, a, centro).collect();
    let (mut dentro, mut fuera, mut mas_alla_del_radio) = (0, 0, 0);
    for p in puntos.into_iter().step_by(4) {
        let en_la_base = crate::proyeccion::dentro(ultima, p);
        match colocar(&mut n, a, p) {
            Some(rechazos::AVANZADA_FUERA_DEL_SITIO | rechazos::AVANZADA_JUNTO_AL_RIO | rechazos::AVANZADA_FUERA_DE_LA_ZONA) => continue,
            Some(rechazos::AVANZADA_FUERA_DE_LA_BASE) => {
                assert!(!en_la_base, "{p:?}");
                fuera += 1;
            }
            otra => {
                assert!(en_la_base, "{p:?} {otra:?}");
                (dentro, mas_alla_del_radio) = (dentro + 1, mas_alla_del_radio + usize::from(p.dist(centro) > radio + 2_000));
                if otra.is_none() {
                    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas.truncate(1);
                    n.rehacer_tierra();
                }
            }
        }
    }
    assert!(dentro > 20 && fuera > 0 && mas_alla_del_radio > 0, "{dentro} {fuera} {mas_alla_del_radio}");
}

#[test]
fn la_avanzada_queda_a_8_u_de_todo_lo_de_otra_faccion_terminado_o_no() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    subir(&mut n, a);
    n.estado.asentamientos.get_mut(&b).expect("existe").faccion = 2;
    let centro = n.estado.asentamientos[&a].posicion;
    let sitio = alrededor(centro, 14_000, 30_000)
        .find(|&p| {
            let obra = Punto::new(p.x + 6_000, p.y);
            n.en_zona(a, p) && n.geografia.as_ref().expect("mundo").es_tierra_firme(p) && {
                n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas = vec![avanzada(9_001, obra, EstadoAvanzada::EnConstruccion)];
                n.rehacer_tierra();
                n.en_zona(a, p) && colocar(&mut n, a, p) == Some(rechazos::AVANZADA_CERCA_DE_LO_AJENO)
            }
        })
        .expect("un sitio propio a 6 u de una obra ajena sin terminar");
    let obra = n.estado.asentamientos[&b].economia.avanzadas[0].clone();
    n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas.clear();
    n.estado.combate.huerfanas.insert(obra.id, obra.clone());
    n.rehacer_tierra();
    assert_eq!(colocar(&mut n, a, sitio), Some(rechazos::AVANZADA_CERCA_DE_LO_AJENO), "las ruinas sin dueño también cuentan");
    n.estado.combate.huerfanas.clear();
    n.estado.asentamientos.get_mut(&b).expect("existe").economia.avanzadas = vec![Avanzada { posicion: Punto::new(sitio.x + 8_000, sitio.y), ..obra }];
    n.rehacer_tierra();
    assert_ne!(colocar(&mut n, a, sitio), Some(rechazos::AVANZADA_CERCA_DE_LO_AJENO), "a 8 u ya vale");
}

#[test]
fn el_aviso_de_avanzada_llega_a_quien_ve_la_obra_y_no_a_quien_no_la_ve() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    subir(&mut n, a);
    let centro = n.estado.asentamientos[&a].posicion;
    let vecina = alrededor(centro, 34_000, 34_000).find(|&p| n.geografia.as_ref().expect("mundo").es_tierra_firme(p)).expect("tierra firme");
    let plaza_b = n.estado.asentamientos.get_mut(&b).expect("existe");
    (plaza_b.faccion, plaza_b.posicion) = (2, vecina);
    n.rehacer_tierra();
    let sitios: Vec<Punto> = alrededor(centro, 13_000, 30_000).filter(|&p| n.en_zona(a, p) && p.dist(vecina) > 21_000).collect();
    let empuje = n.estado.reglas.territorio.empuje_avanzada[0];
    let p = sitios
        .into_iter()
        .find(|&p| n.tierra.alcanzaria(a, Pieza { pos: p, radio: empuje, techo: empuje, funciona: true }).contains_key(&2) && colocar(&mut n, a, p).is_none())
        .expect("un sitio que muerde sin que la vecina lo vea");
    let avisos = |n: &Nucleo| n.cambios_desde(0).expect("registro").flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == "zona.avanzada_rival").cloned().collect::<Vec<_>>();
    assert!(avisos(&n).is_empty(), "fuera de sus ojos no se entera");
    let avanzada = n.avanzadas_de(a)[0].id;
    let heroe = heroe(&n);
    assert_eq!(ordenar(&mut n, Comando::DestruirAvanzada { heroe, avanzada }), None);
    n.estado.memoria.miradas.push(crate::memoria::Mirada { id: 1, faccion: 2, origen: OrigenIntel::Plaza(b), centro: p, radio: 2_000, comprada_en: 0, expira_en: i64::MAX, libre_en: 0 });
    let celdas = |n: &Nucleo| n.tierra.celdas_de_plaza(b).map(|p| (p.x, p.y)).collect::<std::collections::BTreeSet<_>>();
    let antes = celdas(&n);
    assert_eq!(colocar(&mut n, a, p), None);
    let avisos = avisos(&n);
    assert_eq!(avisos.len(), 1);
    assert_eq!((&avisos[0].facciones[..], avisos[0].punto), (&[2][..], Some(p)), "solo a la avisada, con la obra");
    assert!(!avisos[0].facciones.contains(&1) && avisos[0].asentamientos.is_empty() && avisos[0].heroes.is_empty(), "la constructora no lo recibe: {:?}", avisos[0]);
    let dto = crate::proyeccion::eventos::evento_dominio(&n, &avisos[0], 1);
    let campos = dto.payload.expect("datos").fields;
    assert_eq!(campos["faccionId"].kind, Some(prost_types::value::Kind::StringValue("f-1".into())));
    assert!(campos.contains_key("avanzadaId") && campos.contains_key("etapa"));
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas[0] = super::super::pueblos::pruebas::avanzada(9_001, p, EstadoAvanzada::Operativa);
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas[0].etapa = Etapa::Atalaya;
    n.rehacer_tierra();
    let perdidas = antes.difference(&celdas(&n)).count();
    assert!(perdidas > 0);
    assert_eq!(campos["tierraPerdida"].kind, Some(prost_types::value::Kind::NumberValue(perdidas as f64)), "lo que pierde al terminarse la obra");
}

#[test]
fn pedir_la_frontera_en_una_avanzada_rival_vista_dice_como_quedara_mi_zona_y_sin_verla_no_contesta() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    subir(&mut n, a);
    let centro = n.estado.asentamientos[&a].posicion;
    let vecina = alrededor(centro, 34_000, 34_000).find(|&p| n.geografia.as_ref().expect("mundo").es_tierra_firme(p)).expect("tierra firme");
    let plaza_b = n.estado.asentamientos.get_mut(&b).expect("existe");
    (plaza_b.faccion, plaza_b.posicion) = (2, vecina);
    n.rehacer_tierra();
    let sitios: Vec<Punto> = alrededor(centro, 13_000, 30_000).filter(|&p| n.en_zona(a, p) && p.dist(vecina) > 21_000).collect();
    let empuje = n.estado.reglas.territorio.empuje_avanzada[0];
    let p = sitios
        .into_iter()
        .find(|&p| n.tierra.alcanzaria(a, Pieza { pos: p, radio: empuje, techo: empuje, funciona: true }).contains_key(&2) && colocar(&mut n, a, p).is_none())
        .expect("un sitio que muerde sin que la vecina lo vea");
    let rival = n.crear_ejercito(n.ahora(), "vecino", 2, vecina, 500, 100_000).expect("columna");
    let rival = n.ejercito(rival).expect("existe").columna.lider;
    let pedir = |p: Punto| contrato::v1::PedirFrontera { asentamiento_id: crate::proyeccion::ids::asentamiento(b), punto: Some(contrato::v1::Punto { x: p.x, y: p.y }), etapa: 1 };
    assert_eq!(n.frontera_prevista(rival, pedir(p)), None, "no la ve");
    n.estado.memoria.miradas.push(crate::memoria::Mirada { id: 1, faccion: 2, origen: OrigenIntel::Plaza(b), centro: p, radio: 2_000, comprada_en: 0, expira_en: i64::MAX, libre_en: 0 });
    let celdas = |n: &Nucleo| n.tierra.celdas_de_plaza(b).map(|p| (p.x, p.y)).collect::<std::collections::BTreeSet<_>>();
    let antes = celdas(&n);
    let perdida = n.tierra.alcanzaria(a, Pieza { pos: p, radio: empuje, techo: empuje, funciona: true })[&2];
    let prevista = n.frontera_prevista(rival, pedir(p)).expect("la ve");
    assert_eq!(prevista.asentamiento_id, crate::proyeccion::ids::asentamiento(b));
    let obra = &mut n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas[0];
    *obra = super::super::pueblos::pruebas::avanzada(9_001, p, EstadoAvanzada::Operativa);
    obra.etapa = Etapa::Atalaya;
    n.rehacer_tierra();
    assert_eq!(antes.difference(&celdas(&n)).count() as u64, perdida);
    assert_eq!(prevista.zona, crate::proyeccion::contornos(&n.lazos_zona(b)), "mi zona con la avanzada terminada");
}

#[test]
fn la_avanzada_muerde_tierra_de_una_aliada_sin_romper_la_alianza_y_de_una_protegida_no_quita_sus_15_u() {
    let Some((mut n, a, b)) = dos_plazas() else { return eprintln!("sin artefacto de mundo real: se omite") };
    subir(&mut n, a);
    let centro = n.estado.asentamientos[&a].posicion;
    let vecina = alrededor(centro, 34_000, 34_000).find(|&p| n.geografia.as_ref().expect("mundo").es_tierra_firme(p)).expect("tierra firme");
    let plaza_b = n.estado.asentamientos.get_mut(&b).expect("existe");
    (plaza_b.faccion, plaza_b.posicion) = (2, vecina);
    assert_eq!(ordenar(&mut n, Comando::FijarRelacion { a: 1, b: 2, relacion: Some(crate::Relacion::Alianza) }), None);
    n.rehacer_tierra();
    let empuje = n.estado.reglas.territorio.empuje_avanzada[0];
    let p = alrededor(centro, 13_000, 30_000)
        .filter(|&p| n.en_zona(a, p) && p.dist(vecina) > 21_000)
        .collect::<Vec<_>>()
        .into_iter()
        .find(|&p| n.tierra.alcanzaria(a, Pieza { pos: p, radio: empuje, techo: empuje, funciona: true }).contains_key(&2) && colocar(&mut n, a, p).is_none())
        .expect("un sitio que muerde a la aliada");
    let celdas = |n: &Nucleo| n.tierra.celdas_de_plaza(b).count();
    let antes = celdas(&n);
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas[0].estado = EstadoAvanzada::Operativa;
    n.rehacer_tierra();
    assert!(celdas(&n) < antes, "muerde");
    assert!(n.estado.politica.relaciones.estan_aliadas(1, 2), "la alianza sigue");

    n.estado.asentamientos.get_mut(&b).expect("existe").protegida_hasta = Some(i64::MAX);
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas.clear();
    n.rehacer_tierra();
    let nucleo_de_b: Vec<Punto> = puntos_propios(&n, b, vecina).filter(|x| x.dist(vecina) <= 15_000).collect();
    let antes = celdas(&n);
    let pegada = Punto::new(p.x + (vecina.x - p.x) / 2, p.y + (vecina.y - p.y) / 2);
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas.push(avanzada(9_002, pegada, EstadoAvanzada::Operativa));
    n.estado.asentamientos.get_mut(&a).expect("existe").economia.avanzadas[0].etapa = Etapa::Atalaya;
    n.rehacer_tierra();
    assert!(celdas(&n) < antes, "también muerde a la protegida");
    assert!(!nucleo_de_b.is_empty() && nucleo_de_b.iter().all(|&x| n.en_zona(b, x)), "sus 15 u no se tocan");
}

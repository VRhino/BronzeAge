use mundo::{validar_relieve, Mundo, OpcionesValidacion, RelieveFino};
use std::collections::HashMap;

#[test]
#[ignore = "requiere MUNDO_BIN y su relieve adyacente"]
fn mun_01_02_03_17_mundo_generado() {
    let ruta = std::path::PathBuf::from(std::env::var_os("MUNDO_BIN").unwrap());
    let m = Mundo::cargar(
        &std::fs::read(&ruta).unwrap(),
        &OpcionesValidacion::default(),
    )
    .unwrap();
    let bosques: HashMap<_, _> = m.bosques().iter().map(|b| (&b.id, b)).collect();
    let (ancho, alto) = m.tamano();
    let mut fuera_radio = 0;
    let mut sin_densidad = 0;
    for p in m.parcelas() {
        let b = bosques[&p.bosque_id];
        let c = b.centro.unwrap();
        let q = p.centro.unwrap();
        assert!((0..ancho).contains(&q.x) && (0..alto).contains(&q.y));
        if (q.x - c.x).pow(2) + (q.y - c.y).pow(2) > b.radio.pow(2) {
            fuera_radio += 1;
        }
        if m.densidad_bosque_en(q.x, q.y) == Some(0) {
            sin_densidad += 1;
        }
    }
    let huerfanos = m
        .bandidos_iniciales()
        .iter()
        .filter(|b| !b.bosque_id.is_empty() && !bosques.contains_key(&b.bosque_id))
        .count();
    println!("hash={} parcelas={} fuera_radio={fuera_radio} sin_densidad={sin_densidad} bandidos_sin_referencia_valida={huerfanos} altura_en_limite={:?}",m.hash(),m.parcelas().len(),m.altura_en(ancho,0));
    let campamentos = m
        .bandidos_iniciales()
        .iter()
        .filter_map(|b| b.campamento_mercenarios_id.as_ref())
        .filter(|id| !m.campamentos().iter().any(|c| &c.id == *id))
        .count();
    let vetas = m
        .bandidos_iniciales()
        .iter()
        .filter_map(|b| b.veta_id.as_ref())
        .filter(|id| !m.vetas().iter().any(|v| &v.id == *id))
        .count();
    let externos = m
        .navegacion()
        .nodos
        .iter()
        .filter(|n| {
            let p = n.posicion.unwrap();
            !(0..ancho).contains(&p.x) || !(0..alto).contains(&p.y)
        })
        .count();
    println!("campamentos_ausentes={campamentos} vetas_ausentes={vetas} nodos_externos={externos}");
    let bytes = std::fs::read(ruta.with_file_name(format!("relieve-{}.bin", m.hash()))).unwrap();
    println!(
        "relieve={}",
        validar_relieve(&bytes, m.hash(), m.tamano()).unwrap()
    );
    let r = RelieveFino::desde(&bytes).unwrap();
    let ((tx, ty), k) = r.donde(0, 0);
    let _ = r.tesela(tx, ty).altura(k);
    assert_eq!(huerfanos, 0);
}

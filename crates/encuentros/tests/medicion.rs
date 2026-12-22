use base::{Plan, Punto, Rng, Vertice};
use encuentros::*;
use std::time::Instant;

fn plan(rng: &mut Rng, ancho: i64, alto: i64) -> Plan {
    let mut p = Punto::new(rng.por_debajo(ancho as u64) as i64, rng.por_debajo(alto as u64) as i64);
    let mut v = vec![Vertice { p, en: 0 }];
    for k in 1..=20 {
        p = Punto::new(p.x + rng.por_debajo(20_001) as i64 - 10_000, p.y + rng.por_debajo(20_001) as i64 - 10_000);
        v.push(Vertice { p, en: k * 60_000 });
    }
    Plan::nuevo(1, v)
}

#[test]
#[ignore = "mide: apuntar, encuentros y quitar con 2.000 y 10.000 móviles, dispersos y concentrados"]
fn medicion_rejilla() {
    for (n, ancho, alto) in [(2_000, 2_667_000, 2_000_000), (2_000, 600_000, 600_000), (10_000, 2_667_000, 2_000_000), (10_000, 600_000, 600_000)] {
        let mut rng = Rng::nuevo(42);
        let planes: Vec<Plan> = (0..n).map(|_| plan(&mut rng, ancho, alto)).collect();
        let mut r = Rejilla::para_mundo_real();
        let t = Instant::now();
        for (i, p) in planes.iter().enumerate() {
            r.apuntar(i as u64, 1, p);
        }
        let apuntar = t.elapsed() / n;
        let t = Instant::now();
        let candidatas: usize = (0..1_000u64).map(|i| r.candidatos(i).len()).sum();
        let buscar = t.elapsed() / 1_000;
        let t = Instant::now();
        let encuentros: usize = (0..1_000u64).map(|i| r.encuentros_de(i, &planes[i as usize], 2_000, Entradas::Todas, 0).len()).sum();
        let consultar = t.elapsed() / 1_000;
        let t = Instant::now();
        (0..1_000u64).for_each(|i| r.quitar(i));
        let quitar = t.elapsed() / 1_000;
        println!("n={n} {ancho}x{alto}: apuntar {apuntar:?}, candidatos {buscar:?} ({} de media), encuentros_de {consultar:?} ({} de media), quitar {quitar:?}", candidatas / 1_000, encuentros as f64 / 1_000.0);
    }
}

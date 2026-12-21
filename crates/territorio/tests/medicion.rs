use base::{Punto, Rng};
use std::time::Instant;
use territorio::*;

#[test]
#[ignore = "mide: validar la fundación con todos los nodos y unir las zonas de una Facción"]
fn medicion_fundacion_y_contornos() {
    let mut rng = Rng::nuevo(42);
    let mut punto = |a: u64, b: u64| Punto::new(rng.por_debajo(a) as i64, rng.por_debajo(b) as i64);
    let d = DistanciasDeFundacion { separacion_plazas: 60_000, exclusion_campamento: 60_000, distancia_nodo: 10_000 };
    let plazas: Vec<Disco> = (0..2_000).map(|_| Disco { centro: punto(2_667_000, 2_000_000), radio: 30_000, faccion: 1 }).collect();
    let nodos: Vec<Punto> = (0..10_000).map(|_| punto(2_667_000, 2_000_000)).collect();
    let fuera = Punto::new(-500_000, -500_000);
    for n in [1_000, 10_000] {
        let t = Instant::now();
        for _ in 0..1_000 {
            assert!(validar(std::hint::black_box(fuera), Terreno::Firme, &plazas, [], nodos[..n].iter().copied(), &d).is_ok());
        }
        println!("validar con 2.000 plazas y {n} nodos: {:?}", t.elapsed() / 1_000);
    }
    for n in [16, 64, 256] {
        let discos: Vec<Disco> = (0..n).map(|i| Disco { centro: Punto::new((i % 16) * 70_000, (i / 16) * 70_000), radio: 30_000, faccion: 1 }).collect();
        let t = Instant::now();
        let zonas: Vec<Vec<Punto>> = discos.iter().flat_map(|a| zona(a, &discos, 48)).collect();
        let dibujar = t.elapsed();
        let t = Instant::now();
        let lazos = contornos(&zonas).len();
        println!("{n} zonas: dibujar {dibujar:?}, contornos {:?} ({lazos} lazos)", t.elapsed());
    }
}

use base::{Punto, Rng};
use std::time::Instant;
use territorio::*;

#[test]
#[ignore = "mide: validar la fundación con todos los nodos"]
fn medicion_fundacion() {
    let mut rng = Rng::nuevo(42);
    let mut punto = |a: u64, b: u64| Punto::new(rng.por_debajo(a) as i64, rng.por_debajo(b) as i64);
    let d = DistanciasDeFundacion { separacion_plazas: 60_000, exclusion_campamento: 60_000, distancia_nodo: 10_000 };
    let plazas: Vec<Punto> = (0..2_000).map(|_| punto(2_667_000, 2_000_000)).collect();
    let nodos: Vec<Punto> = (0..10_000).map(|_| punto(2_667_000, 2_000_000)).collect();
    let fuera = Punto::new(-500_000, -500_000);
    for n in [1_000, 10_000] {
        let t = Instant::now();
        for _ in 0..1_000 {
            assert!(validar(std::hint::black_box(fuera), Terreno::Firme, false, &plazas, [], nodos[..n].iter().copied(), &d).is_ok());
        }
        println!("validar con 2.000 plazas y {n} nodos: {:?}", t.elapsed() / 1_000);
    }
}

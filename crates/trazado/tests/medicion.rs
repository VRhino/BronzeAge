mod comun;

use comun::*;
use std::hint::black_box;
use std::time::Instant;
use trazado::*;

fn por_vez<T>(veces: u32, mut f: impl FnMut() -> T) -> std::time::Duration {
    let t = Instant::now();
    for _ in 0..veces {
        black_box(f());
    }
    t.elapsed() / veces
}

#[test]
#[ignore = "mide: clonar, buscar sitio, reubicar y cargar una ciudad de 40, 140 y 300 piezas"]
fn medicion_ciudad() {
    for n in [40, 140, 300] {
        let s = ciudad_de(100, Perfil::Nucleos, n);
        let c = &s.c;
        let piezas = c.piezas().len();
        let clonar = por_vez(1_000, || c.clone());
        let vivienda = s.pedido(T_VIVIENDA, s.sig_id);
        let almacen = s.pedido(T_ALMACEN, s.sig_id);
        let granja = s.pedido(T_GRANJA, s.sig_id);
        let sitio = |p: &Pedido| por_vez(20, || c.proponer(p, p.id + 1, opciones(p.categoria)));
        let (vivienda, almacen, granja) = (sitio(&vivienda), sitio(&almacen), sitio(&granja));
        let g = c.piezas().iter().find(|p| p.categoria == Categoria::Afueras).unwrap().id;
        let reubicar = por_vez(20, || c.reubicar_por_tamano(g, Huella::new(3, 3), s.perfil, s.radio()));
        let cargar = por_vez(50, || Ciudad::desde_partes(c.semilla(), *c.params(), LAYOUT_VERSION, c.piezas().to_vec(), Vec::new(), None).unwrap());
        let solapes = por_vez(1_000, || c.piezas().iter().enumerate().any(|(k, p)| c.piezas()[..k].iter().any(|q| q.id == p.id || q.rect.solapa(&p.rect))));
        println!("{piezas} piezas: clonar {clonar:?}; sitio vivienda {vivienda:?}, almacén {almacen:?}, granja {granja:?}; reubicar {reubicar:?}; desde_partes {cargar:?} (de ello, la validación por pares {solapes:?})");
    }
}

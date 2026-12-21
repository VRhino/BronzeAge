use super::*;
use std::hint::black_box;
use std::time::Instant;

fn acordado() -> Option<Mundo> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo");
    let f = std::fs::read_dir(&dir).ok()?.flatten().find(|e| e.file_name().to_string_lossy().starts_with("mundo-"))?;
    Some(Mundo::cargar(&std::fs::read(f.path()).ok()?, &mundo::OpcionesValidacion::default()).expect("artefacto válido"))
}

fn lote(m: &Mundo, n: usize) -> Vec<Peticion> {
    let pts: Vec<Punto> = m.campamentos().iter().filter_map(|c| c.posicion.map(|p| Punto::new(p.x, p.y))).collect();
    let mut rng = base::Rng::nuevo(99);
    let mut uno = || pts[rng.por_debajo(pts.len() as u64) as usize];
    (0..n).map(|_| Peticion { origen: uno(), destino: uno(), opciones: Opciones::default() }).collect()
}

fn pasada(r: &Rutas, peticiones: &[Peticion], opciones: &Opciones) -> (f64, Vec<Option<Camino>>) {
    let mut e = Escritorio::nuevo(r.nodos());
    let t = Instant::now();
    let v = peticiones.iter().map(|p| r.ruta_con(&mut e, p.origen, p.destino, opciones)).collect();
    (t.elapsed().as_secs_f64() * 1000.0 / peticiones.len() as f64, v)
}

fn mejor(r: &Rutas, peticiones: &[Peticion], opciones: &Opciones) -> (f64, Vec<Option<Camino>>) {
    let (a, v) = pasada(r, peticiones, opciones);
    let (b, _) = pasada(r, peticiones, opciones);
    (a.min(b), v)
}

#[test]
#[ignore = "mide: la rejilla (construirla, memoria, consultas) y las rutas en lote sobre el mundo acordado"]
fn coste_de_la_rejilla_y_de_las_rutas() {
    let Some(m) = acordado() else {
        eprintln!("sin artefacto: se omite");
        return;
    };
    let (mut copia, mut rutas) = (f64::MAX, f64::MAX);
    for _ in 0..5 {
        let t = Instant::now();
        black_box(Transitable::de(&m));
        copia = copia.min(t.elapsed().as_secs_f64() * 1000.0);
        let t = Instant::now();
        black_box(Rutas::desde_mundo(&m));
        rutas = rutas.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mut r = Rutas::desde_mundo(&m);
    let t = r.transitable.as_ref().unwrap();
    let (c, f) = m.rejilla();
    eprintln!("construir: copia de la rejilla {copia:.2} ms; Rutas entera {rutas:.1} ms");
    eprintln!("memoria de la copia: bits {} B, coste {} B, vados {} B ({} vados); en Mundo: bits {} B, coste {} B",
        t.bits.len() * 8, t.coste.len() * 2, t.vados.len() * std::mem::size_of::<Punto>(), t.vados.len(), (c * f).div_ceil(8), 2 * c * f);

    let mut rng = base::Rng::nuevo(5);
    let (ancho, alto) = m.tamano();
    let puntos: Vec<Punto> = (0..1_000_000).map(|_| Punto::new(rng.por_debajo(ancho as u64) as i64, rng.por_debajo(alto as u64) as i64)).collect();
    let cronometra = |nombre: &str, f: &dyn Fn(Punto) -> u64| {
        let t = Instant::now();
        let suma: u64 = puntos.iter().map(|&p| f(black_box(p))).sum();
        eprintln!("un millón de {nombre}: {:?} (suma {suma})", t.elapsed());
    };
    cronometra("coste_en en la copia", &|p| t.coste_en(p) as u64);
    cronometra("coste_en en Mundo", &|p| m.coste_en(p.x, p.y).unwrap_or(0) as u64);
    cronometra("pisable en la copia", &|p| t.en(p) as u64);
    cronometra("pisable en Mundo", &|p| m.pisable_en(p.x, p.y) as u64);

    let peticiones = lote(&m, 200);
    let (seco, a) = mejor(&r, &peticiones, &Opciones::default());
    let (suave, s) = mejor(&r, &peticiones, &Opciones::de_columna());
    eprintln!("200 rutas: A* {seco:.2} ms/ruta, con suavizado {suave:.2} ms/ruta");

    r.transitable.as_mut().unwrap().vados.extend((0..t_len(&m)).map(|k| Punto::new(-10_000_000 - k as i64, 0)));
    let (seco2, a2) = mejor(&r, &peticiones, &Opciones::default());
    let (suave2, s2) = mejor(&r, &peticiones, &Opciones::de_columna());
    assert!(a == a2 && s == s2);
    eprintln!("RUT-11, con el doble de vados en la lista: A* {seco2:.2} ms/ruta, con suavizado {suave2:.2} ms/ruta");
    r.transitable.as_mut().unwrap().vados.truncate(t_len(&m));

    for n in [100usize, 400, 1200] {
        let cols = (n as f64 * ancho as f64 / alto as f64).sqrt().ceil() as usize;
        let paso = ancho / cols as i64;
        let medir = |radio| {
            let discos = (0..n).map(|k| (Punto::new((k % cols) as i64 * paso + paso / 2, (k / cols) as i64 * paso + paso / 2), radio)).collect();
            mejor(&r, &peticiones, &Opciones { estorbos: Some(Arc::new(Estorbos { discos, factor: 4 })), ..Opciones::de_columna() }).0
        };
        let (rodeando, mirando) = (medir(6_000), medir(HOLGURA_ESTORBO));
        eprintln!("RUT-22, {n} plazas: de 6 u {rodeando:.2} ms/ruta; que se miran pero no estorban {mirando:.2}; sin plazas {suave:.2}");
    }

    for n in [1_000u32, 10_000, 50_000] {
        let at = Atraccion { pesos: (0..n).map(|k| (((k as i64, 0), (k as i64, 1)), 1 + k % 3)).collect(), por_peso: 100_000, minimo: 500_000 };
        let t = Instant::now();
        for _ in 0..100 {
            black_box(black_box(&at).factor_minimo());
        }
        eprintln!("RUT-14, red de {n} aristas: factor_minimo {:?} por ruta", t.elapsed() / 100);
    }
}

fn t_len(m: &Mundo) -> usize {
    m.rios().iter().map(|r| r.vados.len()).sum()
}

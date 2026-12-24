use base::{Punto, Rng};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use territorio::*;

static VIVOS: AtomicUsize = AtomicUsize::new(0);

struct Cuenta;

unsafe impl GlobalAlloc for Cuenta {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        VIVOS.fetch_add(l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        VIVOS.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static CONTADOR: Cuenta = Cuenta;

const R: ReglasTierra = ReglasTierra { exponente_coste: 3, bosque: 1200, rio: 30_000, nucleo: 15_000, sitio: 4_000, bolsa_maxima: 160 };
const CIUDADES: usize = 134;
const SEPARACION: i64 = 60_000;
const CAMBIOS: usize = 100;

fn mb(b: usize) -> f64 {
    b as f64 / 1_048_576.0
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn fila(nombre: &str, mut t: Vec<Duration>) {
    t.sort();
    let pc = |p: usize| ms(t[(t.len() - 1) * p / 100]);
    println!("| {nombre} | {} | {:.2} | {:.2} | {:.2} |", t.len(), pc(50), pc(99), pc(100));
}

fn bytes_de_varint(v: i64) -> usize {
    let z = ((v << 1) ^ (v >> 63)) as u64;
    (64 - z.max(1).leading_zeros() as usize).div_ceil(7)
}

fn bytes_en_cable(lazos: &[Vec<Punto>]) -> (usize, usize) {
    let puntos = lazos.iter().map(Vec::len).sum();
    let bytes = lazos.iter().map(|l| 2 + l.iter().map(|p| 4 + bytes_de_varint(p.x) + bytes_de_varint(p.y)).sum::<usize>()).sum();
    (puntos, bytes)
}

#[test]
#[ignore = "mide: el reparto de la tierra con 134 ciudades en el mundo acordado (--release)"]
fn medicion_tierra() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo");
    let Some(ruta) = std::fs::read_dir(&dir).ok().and_then(|d| d.filter_map(Result::ok).map(|e| e.path()).find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("mundo-")))) else {
        println!("se omite: sin mundo en {}", dir.display());
        return;
    };
    let mundo = mundo::Mundo::cargar(&std::fs::read(ruta).unwrap(), &Default::default()).unwrap();
    let (ancho, alto) = mundo.tamano();

    let base = VIVOS.load(Relaxed);
    let t0 = Instant::now();
    let friccion = Arc::new(Friccion::de(&mundo, &R));
    let t_friccion = t0.elapsed();
    let b_friccion = VIVOS.load(Relaxed) - base;

    let mut rng = Rng::nuevo(42);
    let mut n = |m: i64| rng.por_debajo(m as u64) as i64;
    let firme = |p: Punto| mundo.transitable_en(p.x, p.y) && mundo.terreno_en(p.x, p.y).is_some_and(|c| c != contrato::v1::ClaseTerreno::TerrenoAgua);
    let mut ciudades: Vec<Punto> = Vec::new();
    while ciudades.len() < CIUDADES {
        let p = match ciudades.len() {
            0 => Punto::new(n(ancho), n(alto)),
            k => {
                let a = ciudades[n(k as i64) as usize];
                Punto::new(a.x + n(240_001) - 120_000, a.y + n(240_001) - 120_000)
            }
        };
        if (30_000..ancho - 30_000).contains(&p.x) && (30_000..alto - 30_000).contains(&p.y) && firme(p) && ciudades.iter().all(|c| c.dist(p) >= SEPARACION) {
            ciudades.push(p);
        }
    }
    let capitales: Vec<Punto> = (0..12).map(|i| ciudades[i * CIUDADES / 12 + 5]).collect();
    let faccion = |p: Punto| (0..12).min_by_key(|&i| capitales[i].dist2(p)).unwrap() as u32 + 1;
    let pieza = |pos: Punto, radio: i64| Pieza { pos, radio, techo: radio, funciona: true };
    let mut plazas: Vec<(u64, Plaza)> = Vec::new();
    for (i, &c) in ciudades.iter().enumerate() {
        let f = faccion(c);
        let mut obras = Vec::new();
        while obras.len() < 11 {
            let (lejos, radio) = match obras.len() {
                0..=5 => (45_000, [8_000, 10_000][obras.len() % 2]),
                k => (80_000, [12_000, 18_000, 24_000][k % 3]),
            };
            let p = Punto::new(c.x + n(2 * lejos + 1) - lejos, c.y + n(2 * lejos + 1) - lejos);
            if p.x > 0 && p.y > 0 && p.x < ancho && p.y < alto && firme(p) && p.dist(c) > 12_000 && ciudades.iter().all(|&o| o == c || o.dist(p) > 19_000) {
                obras.push(pieza(p, radio));
            }
        }
        plazas.push((i as u64 + 1, Plaza { faccion: f, ciudad: Pieza { pos: c, radio: 90_000, techo: 90_000, funciona: true }, obras }));
    }

    println!("mundo {}x{} u; fricción {:.0} ms y {:.1} MB; {} ciudades, {} construcciones", ancho / 1000, alto / 1000, ms(t_friccion), mb(b_friccion), CIUDADES, CIUDADES * 11);
    println!("\n| Qué | N | mediana ms | p99 ms | máx ms |\n|---|---:|---:|---:|---:|");
    let campos = |radio: i64, cuales: &[Punto]| cuales.iter().map(|&p| { let t = Instant::now(); std::hint::black_box(Campo::nuevo(&friccion, p, radio)); t.elapsed() }).collect::<Vec<_>>();
    fila("campo de ciudad (r 90)", campos(90_000, &ciudades));
    let avanzadas: Vec<Punto> = plazas.iter().flat_map(|(_, p)| p.obras[6..].iter().map(|o| o.pos)).take(CIUDADES).collect();
    fila("campo de atalaya (r 12)", campos(12_000, &avanzadas));
    fila("campo de ciudadela (r 24)", campos(24_000, &avanzadas));

    let antes = VIVOS.load(Relaxed);
    let todas: Vec<_> = plazas.iter().map(|(i, p)| (*i, Some(p.clone()))).collect();
    let mut tierra = Tierra::nueva(friccion.clone(), R);
    let t0 = Instant::now();
    tierra.actualizar(&todas);
    fila("cargar entero", vec![t0.elapsed()]);
    let b_tierra = VIVOS.load(Relaxed) - antes;

    let (mut crece, mut termina, mut cae) = (Vec::new(), Vec::new(), Vec::new());
    let cambia = |tierra: &mut Tierra, i: usize, p: &Plaza| {
        let cambio = [(plazas[i].0, Some(p.clone()))];
        let t = Instant::now();
        tierra.actualizar(&cambio);
        t.elapsed()
    };
    for _ in 0..CAMBIOS {
        let i = n(CIUDADES as i64) as usize;
        let mut p = plazas[i].1.clone();
        p.ciudad.radio = 88_000;
        cambia(&mut tierra, i, &p);
        p.ciudad.radio = 90_000;
        crece.push(cambia(&mut tierra, i, &p));
        let c = p.ciudad.pos;
        let donde = loop {
            let q = Punto::new(c.x + n(120_001) - 60_000, c.y + n(120_001) - 60_000);
            if q.x > 0 && q.y > 0 && q.x < ancho && q.y < alto && firme(q) && q.dist(c) > 20_000 {
                break q;
            }
        };
        p.obras.push(pieza(donde, 18_000));
        termina.push(cambia(&mut tierra, i, &p));
        p.obras.pop();
        cae.push(cambia(&mut tierra, i, &p));
    }
    fila("ciudad que crece", crece);
    fila("fuerte que se termina", termina);
    fila("fuerte que cae", cae);

    let antes = VIVOS.load(Relaxed);
    let mut replica = tierra.clone();
    let b_replica = VIVOS.load(Relaxed) - antes;
    let todas: Vec<_> = plazas.iter().map(|(i, p)| (*i, Some(Plaza { faccion: p.faccion % 12 + 1, ..p.clone() }))).collect();
    replica.actualizar(&todas);
    let b_replica_entera = VIVOS.load(Relaxed) - antes;

    println!("\n| Memoria | MB |\n|---|---:|");
    println!("| fricción (compartida) | {:.1} |", mb(b_friccion));
    println!("| tierra, campos y contornos | {:.1} |", mb(b_tierra));
    println!("| total del principal | {:.1} |", mb(b_friccion + b_tierra));
    println!("| repartidor: clonar (teselas y campos compartidos) | {:.3} |", mb(b_replica));
    println!("| repartidor: peor caso, todas las teselas propias | {:.1} |", mb(b_replica_entera));

    let mut radios = Vec::new();
    let mut ahora = Vec::new();
    for (id, _) in &plazas {
        ahora.push(bytes_en_cable(&tierra.contorno(*id)));
        radios.push(tierra.radio_que_cubre(*id));
    }
    println!("\n| Contorno por plaza | media puntos | máx puntos | media bytes | máx bytes |\n|---|---:|---:|---:|---:|");
    let (sp, sb): (usize, usize) = ahora.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    println!("| con el cambio | {} | {} | {} | {} |", sp / ahora.len(), ahora.iter().map(|e| e.0).max().unwrap(), sb / ahora.len(), ahora.iter().map(|e| e.1).max().unwrap());
    radios.sort();
    println!("\nradio que cubre: mediana {} u, máximo {} u", radios[radios.len() / 2] / 1000, radios[radios.len() - 1] / 1000);
}

use base::Punto;
use rutas::{Escritorio, Opciones, Rutas};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

struct Contador;
static RESERVAS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        RESERVAS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}

#[global_allocator]
static CONTADOR: Contador = Contador;

#[test]
#[ignore = "mide: reservas de memoria por ruta sobre el mundo acordado"]
fn reservas_por_ruta() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador/salida/mundo");
    let Some(f) = std::fs::read_dir(&dir).ok().and_then(|d| d.flatten().find(|e| e.file_name().to_string_lossy().starts_with("mundo-"))) else {
        eprintln!("sin artefacto en {dir:?}: se omite");
        return;
    };
    let m = mundo::Mundo::cargar(&std::fs::read(f.path()).unwrap(), &mundo::OpcionesValidacion::default()).expect("artefacto válido");
    let r = Rutas::desde_mundo(&m);
    let pts: Vec<Punto> = m.campamentos().iter().filter_map(|c| c.posicion.map(|p| Punto::new(p.x, p.y))).collect();
    let mut e = Escritorio::nuevo(r.nodos());
    for o in [Opciones::default(), Opciones::de_columna()] {
        for p in &pts {
            r.ruta_con(&mut e, pts[0], *p, &o);
        }
        let (r0, b0) = (RESERVAS.load(Relaxed), BYTES.load(Relaxed));
        let n = pts.iter().filter_map(|p| r.ruta_con(&mut e, pts[0], *p, &o)).count() as u64;
        eprintln!("suavizar={}: {} reservas y {} bytes por ruta ({n} rutas)", o.suavizar, (RESERVAS.load(Relaxed) - r0) / n.max(1), (BYTES.load(Relaxed) - b0) / n.max(1));
    }
}

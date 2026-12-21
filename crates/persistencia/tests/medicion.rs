use persistencia::{Almacen, Config, Diario, Foto, Sincronia};
use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::time::Instant;
use tempfile::tempdir;

struct Contador;
static VIVO: AtomicUsize = AtomicUsize::new(0);
static PICO: AtomicUsize = AtomicUsize::new(0);
static PEDIDO: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let v = VIVO.fetch_add(l.size(), SeqCst) + l.size();
        PICO.fetch_max(v, SeqCst);
        PEDIDO.fetch_add(l.size(), SeqCst);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        VIVO.fetch_sub(l.size(), SeqCst);
        System.dealloc(p, l)
    }
}

#[global_allocator]
static MEMORIA: Contador = Contador;

fn leidos() -> u64 {
    let io = fs::read_to_string("/proc/self/io").unwrap_or_default();
    io.lines().find_map(|l| l.strip_prefix("rchar: ")).and_then(|n| n.parse().ok()).unwrap_or(0)
}

fn medir<T>(nombre: &str, f: impl FnOnce() -> T) -> T {
    let (antes, pedido, io) = (VIVO.load(SeqCst), PEDIDO.load(SeqCst), leidos());
    PICO.store(antes, SeqCst);
    let t = Instant::now();
    let r = f();
    let t = t.elapsed();
    let (pico, pedido, io) = (PICO.load(SeqCst) - antes, PEDIDO.load(SeqCst) - pedido, leidos() - io);
    println!("  {nombre:<44} {t:>12.2?}  leídos {io:>11}  pico {pico:>11}  pedidos {pedido:>11}");
    r
}

fn ocupado(dir: &Path, prefijo: &str) -> u64 {
    let propios = fs::read_dir(dir).unwrap().map(Result::unwrap).filter(|e| e.file_name().to_string_lossy().starts_with(prefijo));
    propios.map(|e| e.metadata().unwrap().len()).sum()
}

fn config() -> Config {
    Config { sincronia: Sincronia::Nunca, ..Config::default() }
}

#[test]
#[ignore = "mide: registro, pasadas, bytes y pico al recuperar"]
fn medir_registro() {
    for n in [10_000u64, 100_000] {
        let d = tempdir().unwrap();
        let mut a = Almacen::abrir(d.path(), config()).unwrap();
        for i in 0..n {
            a.registro().anadir(i as i64, 1, &[7; 200]).unwrap();
        }
        drop(a);
        println!("registro: {n} entradas de 200 B, {} bytes en disco", ocupado(d.path(), "registro-"));
        let abierto = medir("abrir_y_recuperar", || Almacen::abrir_y_recuperar(d.path(), config()).unwrap());
        assert_eq!(abierto.1.entradas_posteriores.len() as u64, n);
    }
}

#[test]
#[ignore = "mide: diario, pasadas, bytes y pico al abrir y paginar"]
fn medir_diario() {
    for n in [100_000u64, 1_000_000] {
        let d = tempdir().unwrap();
        let (mut diario, _) = Diario::abrir(d.path(), 64 << 20, 0).unwrap();
        for i in 0..n {
            diario.anadir(i / 2 + 1, i as i64, &[7; 120]).unwrap();
            if i % 8 == 7 {
                diario.confirmar().unwrap();
            }
        }
        diario.sincronizar().unwrap();
        drop(diario);
        println!("diario: {n} entradas de 120 B, {} bytes en disco", ocupado(d.path(), "registro-"));
        let (diario, _) = medir("abrir", || Diario::abrir(d.path(), 64 << 20, u64::MAX).unwrap());
        for (nombre, desde, hasta, limite) in [("últimas 200", None, None, 200), ("1000 hasta la mitad", None, Some(n / 4), 1000), ("200 desde el principio", Some(0), None, 200)] {
            let p = medir(nombre, || diario.pagina(desde, hasta, limite).unwrap());
            assert_eq!(p.apuntes.len() as u64, limite);
        }
    }
}

fn estado(n: u64) -> Vec<u8> {
    (0..n).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8 % 16).collect()
}

#[test]
#[ignore = "mide: fotos grandes, coste de compactar, guardar y podar con dañadas"]
fn medir_fotos() {
    for mib in [10u64, 100] {
        for danadas in [0u64, 3, 10] {
            let d = tempdir().unwrap();
            let a = Almacen::abrir(d.path(), config()).unwrap();
            let datos = estado(mib << 20);
            let guardar = |s| a.fotos().guardar(&Foto::nueva(s, 0, datos.clone())).unwrap();
            guardar(1);
            let una = fs::read(d.path().join("foto-00000000000000000001.zst")).unwrap();
            for s in 2..2 + danadas {
                let mut rota = una.clone();
                rota[4..12].copy_from_slice(&s.to_le_bytes());
                fs::write(d.path().join(format!("foto-{s:020}.zst")), rota).unwrap();
            }
            for s in 100..102 {
                guardar(s);
            }
            println!("fotos: {mib} MiB sin comprimir, {} bytes en disco cada una, 3 válidas + {danadas} dañadas", una.len());
            let foto = Foto::nueva(102, 0, datos.clone());
            medir("guardar (escribir + podar)", || a.fotos().guardar(&foto).unwrap());
            medir("compactar", || a.compactar().unwrap());
            println!("  espacio en fotos tras guardar: {} bytes", ocupado(d.path(), "foto-"));
        }
    }
}

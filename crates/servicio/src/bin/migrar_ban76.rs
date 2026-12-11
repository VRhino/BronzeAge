//! MIGRACIÓN DE UNA SOLA VEZ (2026-12-11, pedido del autor): pasa la partida de Render del 2026-12-08 (foto BAN76, núcleo 0.91.0) a BAN78 sin empezar de cero.
//! No va a main: se borra tras usarla.
//!
//! `migrar-ban76 <origen> <destino> [<mundo>]`: copia la carpeta de datos `origen` (la de una partida parada, con su foto al apagar) en `destino`, la abre con el
//! lector que acepta BAN76, cancela todas las órdenes de mercado activas (antes no apartaban nada), la apaga (foto BAN78), deja solo esa foto y la vuelve a abrir
//! para comprobar que arranca sin repetir nada. `origen` no se toca.

use std::{fs, io, path::Path, process::ExitCode};

use comercio::orden_mercado::EstadoOrden;
use nucleo::{Comando, Nucleo, Peticion};

fn copiar(de: &Path, a: &Path) -> io::Result<()> {
    fs::create_dir_all(a)?;
    for e in fs::read_dir(de)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            copiar(&e.path(), &a.join(e.file_name()))?;
        } else {
            fs::copy(e.path(), a.join(e.file_name()))?;
        }
    }
    Ok(())
}

fn fotos(dir: &Path) -> io::Result<Vec<String>> {
    let mut v: Vec<String> = fs::read_dir(dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("foto-") && n.ends_with(".zst")).collect();
    v.sort();
    Ok(v)
}

fn abrir(dir_mundo: &Path, mundo: &Path) -> Result<Nucleo, String> {
    let fichero = servicio::buscar_mundo(mundo).map_err(|e| format!("artefacto de mundo: {e}"))?;
    let mut a = servicio::arranque_de(&fichero, 42).map_err(|e| format!("artefacto de mundo: {e}"))?.arranque;
    a.reglas.batallas_en_unity = std::env::var("BRONZEAGE_BATALLAS_EN_UNITY").is_ok_and(|v| matches!(v.trim(), "1" | "si" | "sí" | "true"));
    let persistencia = persistencia::Config::default();
    let vision: Vec<Box<dyn nucleo::GeneradorDeEventos>> = vec![Box::new(nucleo::espacial::GeneradorVision::nuevo())];
    let n = Nucleo::con_persistencia_y(a, dir_mundo, persistencia, vision).map_err(|e| format!("abrir la partida: {e}"))?;
    for a in n.avisos_de_recuperacion() {
        println!("  aviso al recuperar: {a:?}");
    }
    Ok(n)
}

fn correr(origen: &Path, destino: &Path, mundo: &Path) -> Result<(), String> {
    if destino.exists() {
        return Err(format!("{} ya existe: elige una carpeta nueva", destino.display()));
    }
    let dir_mundo = destino.join("mundo");
    copiar(origen, destino).map_err(|e| format!("copiar {}: {e}", origen.display()))?;

    // 1. La partida ha de estar parada con su foto al apagar: nada que repetir con las reglas nuevas.
    let rec = persistencia::Almacen::abrir(&dir_mundo, persistencia::Config::default()).and_then(|a| a.recuperar()).map_err(|e| format!("leer {}: {e}", dir_mundo.display()))?;
    let foto = rec.foto.as_ref().ok_or("la carpeta no tiene foto")?;
    let tras_foto = rec.entradas_posteriores.count();
    let formato = String::from_utf8_lossy(&foto.datos[..5.min(foto.datos.len())]).into_owned();
    println!("foto: {formato}, secuencia {}, {} entradas detrás", foto.secuencia, tras_foto);
    if formato != "BAN76" {
        return Err(format!("la foto es {formato}, no BAN76"));
    }
    if tras_foto > 0 {
        return Err("hay entradas tras la foto: arranca la partida con el motor viejo (0.91.0) y apágala, para que haga su foto al apagar".into());
    }

    // 2. Abrirla con el lector que acepta BAN76.
    let mut n = abrir(&dir_mundo, mundo)?;
    let e = n.estado();
    println!(
        "abierta: versión {}, instante {}, {} plazas, {} héroes, {} caravanas",
        n.version(),
        n.ahora(),
        e.asentamientos.len(),
        e.militar.heroes.len(),
        e.comercio.flota.len()
    );

    // 3. Cancelar todas las órdenes de mercado activas, por la vía de la administración (quedan en el registro y avisan a sus plazas).
    let activas: Vec<u64> = e.comercio.libro.ordenes.iter().filter(|o| o.estado == EstadoOrden::Activa).map(|o| u64::from(o.id)).collect();
    for id in &activas {
        let r = n.aplicar(Peticion::nueva("migracion-ban76", &format!("migracion-ban76:cancelar:{id}"), Comando::CancelarOrdenMercado { orden: *id }).de_admin());
        if !r.aceptada() {
            return Err(format!("cancelar la orden {id}: {:?}", r.resultado));
        }
    }
    println!("órdenes de mercado canceladas: {}", activas.len());

    // 4. Apagar: foto BAN78. Fuera las fotos BAN76 (el motor nuevo no las lee).
    n.apagar().map_err(|e| format!("apagar: {e}"))?;
    drop(n);
    let todas = fotos(&dir_mundo).map_err(|e| e.to_string())?;
    let (ultima, viejas) = todas.split_last().ok_or("no quedó ninguna foto")?;
    for v in viejas {
        fs::remove_file(dir_mundo.join(v)).map_err(|e| format!("quitar {v}: {e}"))?;
    }
    println!("foto nueva: {ultima} (quitadas {} viejas)", viejas.len());

    // 5. Comprobar: la partida migrada abre desde la foto nueva sin repetir nada.
    let rec = persistencia::Almacen::abrir(&dir_mundo, persistencia::Config::default()).and_then(|a| a.recuperar()).map_err(|e| e.to_string())?;
    let foto = rec.foto.as_ref().ok_or("la foto nueva no se lee")?;
    let (formato, tras) = (String::from_utf8_lossy(&foto.datos[..5]).into_owned(), rec.entradas_posteriores.count());
    if formato != "BAN78" || tras > 0 {
        return Err(format!("comprobación: foto {formato} con {tras} entradas detrás"));
    }
    let n = abrir(&dir_mundo, mundo)?;
    println!("comprobada: {formato}, versión {}, instante {}, órdenes activas {}", n.version(), n.ahora(), n.estado().comercio.libro.ordenes.iter().filter(|o| o.estado == EstadoOrden::Activa).count());
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (origen, destino, mundo) = match args.as_slice() {
        [o, d] => (o.as_str(), d.as_str(), "generador/salida/mundo"),
        [o, d, m] => (o.as_str(), d.as_str(), m.as_str()),
        _ => {
            eprintln!("uso: migrar-ban76 <carpeta de datos de origen> <carpeta nueva> [<mundo>]");
            return ExitCode::FAILURE;
        }
    };
    println!("migrar-ban76 (núcleo {})", nucleo::VERSION);
    match correr(Path::new(origen), Path::new(destino), Path::new(mundo)) {
        Ok(()) => {
            println!("HECHO");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("migrar-ban76: {e}");
            ExitCode::FAILURE
        }
    }
}

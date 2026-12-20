use std::{fs, path::Path};

#[cfg(windows)]
pub fn impedir_lectura(ruta: &Path) -> impl FnOnce() {
    use std::os::windows::fs::OpenOptionsExt;
    // Permitir escritura y reemplazo para reproducir la pérdida de sesiones.
    let bloqueo = fs::OpenOptions::new().write(true).share_mode(0x2 | 0x4).open(ruta).unwrap();
    assert_eq!(fs::File::open(ruta).unwrap_err().raw_os_error(), Some(32));
    move || drop(bloqueo)
}

#[cfg(target_os = "linux")]
pub fn impedir_lectura(ruta: &Path) -> impl FnOnce() + '_ {
    let apartado = ruta.with_extension("apartado");
    fs::rename(ruta, &apartado).unwrap();
    fs::create_dir(ruta).unwrap();
    move || {
        fs::remove_dir(ruta).unwrap();
        fs::rename(apartado, ruta).unwrap();
    }
}

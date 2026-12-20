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
    use std::os::unix::fs::PermissionsExt;
    let original = fs::metadata(ruta).unwrap().permissions();
    fs::set_permissions(ruta, fs::Permissions::from_mode(0o200)).unwrap();
    let error = fs::File::open(ruta).expect_err("ejecutar ACC-01 con un usuario sin privilegios de lectura");
    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    move || fs::set_permissions(ruta, original).unwrap()
}

use std::{fs, process::Command};

#[test]
fn inf_07_la_cli_convierte_el_ejemplo_y_protege_la_salida_si_el_json_falla() {
    let cli = || Command::new(env!("CARGO_BIN_EXE_informe"));
    assert_eq!(cli().output().unwrap().status.code(), Some(2));

    let dir = std::env::temp_dir().join(format!("informe-cli-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let entrada = dir.join("entrada de prueba.json");
    let salida = dir.join("resultado.html");
    let ejecutar = || cli().arg(&entrada).arg(&salida).output().unwrap();
    fs::write(&entrada, include_str!("../ejemplo/informe_ejemplo.json")).unwrap();
    let valido = ejecutar();
    let html = fs::read_to_string(&salida).unwrap();
    fs::write(&entrada, "{").unwrap();
    let invalido = ejecutar();
    let conservado = fs::read_to_string(&salida).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert!(valido.status.success());
    assert!(html.contains("Mundo y territorio") && html.contains("30 u"));
    assert_eq!(invalido.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&invalido.stderr).contains("JSON"));
    assert_eq!(conservado, html);
}

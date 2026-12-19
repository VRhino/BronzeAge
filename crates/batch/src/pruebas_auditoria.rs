use crate::{armarmil, comun, economia, geo, simmil, simpob, EscenarioMilitar, Informe};
use std::sync::OnceLock;

fn escenario(foto: bool) -> (Informe, [u8; 32], String) {
    let c = comun::mundo();
    let geo = geo::Geo::de(&c.mundo);
    let e = EscenarioMilitar { plazas: 6, dias: 1, semilla: 42, verificar_determinismo: false };
    let corrida = simmil::simular(c, &geo, e.plazas, e.dias, e.semilla, foto);
    assert_eq!(corrida.foto.is_some(), foto);
    if let Some((antes, despues)) = corrida.foto {
        assert_eq!(antes, despues);
    }
    let informe = armarmil::armar(&armarmil::Entrada {
        c, geo: &geo, e: &e, corrida: &corrida, determinismo: None, pared_total: corrida.pared,
    });
    let bytes = corrida.nucleo.estado().serializar();
    (informe, simmil::huella(&corrida), String::from_utf8(bytes[..5].to_vec()).unwrap())
}

fn restaurada() -> &'static (Informe, [u8; 32], String) {
    static FOTO: OnceLock<(Informe, [u8; 32], String)> = OnceLock::new();
    FOTO.get_or_init(|| escenario(true))
}

#[test]
fn bch_05_la_foto_conserva_el_total_de_eventos_del_informe() {
    let eventos = |i: &Informe| i.metricas.iter().find(|m| m.id == "eventos").unwrap().medido.unwrap();
    let (continua, hash, _) = escenario(false);
    let (foto, despues, _) = restaurada();
    assert_eq!(&hash, despues);
    assert!(eventos(&continua) > 0.0);
    assert_eq!(eventos(foto), eventos(&continua));
}

#[test]
fn bch_06_la_huella_distingue_historiales_de_consumo() {
    let c = comun::mundo();
    let mapa = economia::Mapa::de(&c.mundo);
    let mut corrida = simpob::simular(&c.mundo, &mapa, 1, 1, 42, true);
    let huella = simpob::hash_estado;
    let original = huella(&corrida);
    corrida.villas[0].a.poblacion.historial = vec![(0, 1000); 15];
    let hambre = huella(&corrida);
    corrida.villas[0].a.poblacion.historial = vec![(1000, 1000); 15];
    let saciedad = huella(&corrida);
    corrida.villas[0].a.poblacion.nutricion += 1;
    assert_ne!(saciedad, huella(&corrida));
    assert_ne!(hambre, saciedad, "huella inicial {original}");
}

#[test]
fn bch_07_el_tiempo_de_pared_no_se_anuncia_como_cpu() {
    let metrica = restaurada().0.metricas.iter().find(|m| m.id == "cpu_por_dia").unwrap();
    assert!(!metrica.nombre.contains("CPU") || !metrica.nota.as_deref().unwrap_or_default().contains("Pared"),
        "{}: {:?}", metrica.nombre, metrica.nota);
}

#[test]
fn bch_14_la_etiqueta_de_foto_coincide_con_el_formato_serializado() {
    let (informe, _, formato) = restaurada();
    let m = informe.metricas.iter().find(|m| m.id == "determinismo_foto").unwrap();
    assert!(!m.nombre.contains("BAN") || m.nombre.contains(formato), "{} frente a {formato}", m.nombre);
}

#[test]
fn bch_02_las_decisiones_de_territorio_no_sustituyen_el_resumen_militar() {
    let mut i = restaurada().0.clone();
    let antes = i.resumen.clone();
    let territorio = include_str!("../decisiones/territorio.json");
    let resultado = crate::fundir_decisiones(&mut i, territorio);
    assert!(i.resumen == antes, "cambió el resumen militar con decisiones de territorio: {resultado:?}");
}

#[test]
fn bch_16_un_error_al_escribir_html_conserva_el_json_anterior() {
    use std::fs;
    let i = &restaurada().0;
    let dir = std::env::temp_dir().join(format!("batch-publicacion-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let json = dir.join("informe.json");
    fs::write(&json, "{}").unwrap();
    fs::create_dir(dir.join("informe.html")).unwrap();
    let resultado = crate::escribir(i, &dir);
    let anterior = fs::read_to_string(json);
    fs::remove_dir_all(dir).unwrap();
    assert!(resultado.is_err(), "informe.html es un directorio");
    assert!(anterior.unwrap() == "{}", "se reemplazó el JSON pese al fallo del HTML");
}

use crate::{armarmil, economia, geo, simmil, simpob, Cargado, EscenarioMilitar, Informe};
use std::sync::OnceLock;

pub(crate) fn mundo() -> &'static Cargado {
    comun::mundo()
}

mod comun {
    use super::*;

    pub fn mundo() -> &'static Cargado {
        static MUNDO: OnceLock<Cargado> = OnceLock::new();
        MUNDO.get_or_init(|| crate::cargar(&crate::artefacto_en(&crate::carpeta_por_defecto()).unwrap()).unwrap())
    }
}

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
    (informe, simmil::huella(&corrida), String::from_utf8(bytes[..nucleo::FORMATO.len()].to_vec()).unwrap())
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
fn bch_16_un_error_al_escribir_html_conserva_el_json_anterior() {
    use std::fs;
    let i = &restaurada().0;
    let dir = std::env::temp_dir().join(format!("batch-publicacion-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let json = dir.join("informe.json");
    fs::write(&json, "{}").unwrap();
    fs::create_dir(dir.join("informe.html")).unwrap();
    let resultado = crate::escribir(i, &dir, vec![]);
    let anterior = fs::read_to_string(json);
    fs::remove_dir_all(dir).unwrap();
    assert!(resultado.is_err(), "informe.html es un directorio");
    assert!(anterior.unwrap() == "{}", "se reemplazó el JSON pese al fallo del HTML");
}

#[test]
fn bch_16_la_entrega_normal_deja_json_html_y_svg_sin_provisionales() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("batch-entrega-{}", std::process::id()));
    crate::escribir(&restaurada().0, &dir, vec![("ciudad.svg".into(), "<svg/>".into())]).unwrap();
    let mut nombres: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    nombres.sort();
    fs::remove_dir_all(dir).unwrap();
    assert_eq!(nombres, ["ciudad.svg", "informe.html", "informe.json"]);
}

#[test]
fn los_invariantes_de_suelo_miran_tambien_los_pueblos_y_las_avanzadas() {
    let c = comun::mundo();
    let geo = geo::Geo::de(&c.mundo);
    let n = simmil::simular(c, &geo, 6, 1, 42, false).nucleo;
    let (pueblos, avanzadas) = n.estado().asentamientos.values().fold((0, 0), |(p, a), x| (p + x.economia.pueblos.len(), a + x.economia.avanzadas.len()));
    assert!(pueblos > 0, "la corrida no marca ningún pueblo");
    assert_eq!(crate::medidas::obras_en_pie(&n).len(), n.estado().asentamientos.len() + pueblos + avanzadas);
    let m = crate::armar::invariantes_de_suelo(&n);
    assert_eq!(m.map(|x| (x.id, x.medido)), [("inv_suelo_ajeno".to_string(), Some(0.0)), ("inv_quince".to_string(), Some(0.0))]);
}

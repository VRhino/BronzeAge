//! Posiciones de las tecnologías ya guardadas en las fotos.
use tecnologia::Reglas;

#[test]
fn tec_01_08_posiciones_ya_guardadas_en_las_fotos() {
    let ids = "leva_comunal hostigamiento_tribal metalurgia_cobre aleacion_bronce escudos_ligeros
    armamento_palacial arqueria_palacial cria_caballar carros_guerra canteria bronce_calidad_militar
    forja_hierro_temprana panoplia_bronce disciplina_formacion arco_compuesto equitacion_militar
    carpinteria_militar instituciones_civicas ciudadania_militar falange_hoplita pantalla_escaramuzadores
    arqueria_especializada forja_hierro_estandarizada bronce_laminado caballeria_organizada trabajos_asedio
    ejercito_permanente cuerpo_oficiales logistica_campana infanteria_profesional hostigadores_profesionales
    carga_caballeria camino_real reforma_macedonica falange_sarisa cuerpo_hipaspistas formacion_cuna
    companeros_reales acero_templado";
    let r = Reglas::cargar();
    for (i, id) in ids.split_whitespace().enumerate() {
        assert_eq!(r.buscar(id), Some(i as u8), "{id}");
    }
}

//! Auditoría de las posiciones persistidas, contadores y configuración.
use tecnologia::{
    datos::{Parte, TECNOLOGIA_AEDAS},
    itinerantes, Conjunto, Contador, EstadoTecnologia, Reglas,
};

#[test]
fn tec_01_08_posiciones_ya_guardadas_en_las_fotos() {
    // Añadir al final conserva los bits anteriores. Reordenarlos requiere revisar la compatibilidad.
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

#[test]
fn tec_02_los_64_bits_son_independientes() {
    let mut c = Conjunto::VACIO;
    for t in 0..64 {
        c.poner(t);
    }
    assert_eq!(c.0, u64::MAX);
    c.quitar(63);
    assert_eq!(c.iter().collect::<Vec<_>>(), (0..63).collect::<Vec<_>>());
    let mut r = Reglas::cargar();
    r.catalogo.resize(64, r.catalogo[0].clone());
    assert_eq!(r.todas().0, u64::MAX);
}

#[test]
fn tec_03_un_id_fuera_de_rango_no_activa_la_primera_tecnologia() {
    let mut c = Conjunto::VACIO;
    c.poner(64);
    assert_eq!(c, Conjunto::VACIO);
}

#[test]
fn tec_03_quitar_un_id_invalido_no_desactiva_el_ultimo_bit() {
    let mut c = Conjunto::VACIO;
    c.poner(63);
    c.quitar(255);
    assert!(c.contiene(63));
}

#[test]
fn tec_04_09_los_umbrales_del_documento_son_enteros_representables() {
    let v = asentamiento::datos::bloque_de(TECNOLOGIA_AEDAS, "TECNOLOGIAS").unwrap();
    let r = Reglas::cargar();
    for d in &r.catalogo {
        let Some(logro) = d.logro else { continue };
        let l = &v[&d.id]["logro"];
        for (i, p) in logro.partes().enumerate() {
            let parte = if i == 0 { l } else { &l["ademas"] };
            let n = parte[if p.por_plaza { "porPlaza" } else { "umbral" }]
                .as_u64()
                .unwrap();
            assert!(n > 0 && n <= 1 << 53);
            assert_eq!(p.umbral, n);
        }
    }
}

#[test]
fn tec_05_sin_facciones_y_en_el_limite_del_siguiente_aeda() {
    let r = Reglas::cargar();
    let k = r.aedas.facciones_por_aeda;
    let m = r.aedas.minimo_itinerantes.max(1);
    assert!(k > 0);
    assert_eq!(itinerantes::objetivo(&r, 0), 0);
    assert_eq!(itinerantes::objetivo(&r, k * m), m);
    assert_eq!(itinerantes::objetivo(&r, k * m + 1), m + 1);
}

#[test]
fn tec_05_una_configuracion_con_divisor_cero_no_debe_abortar() {
    let mut r = Reglas::cargar();
    r.aedas.facciones_por_aeda = 0;
    let _ = itinerantes::objetivo(&r, 1);
}

#[test]
fn tec_06_dos_mediciones_del_record_no_se_acumulan() {
    let r = Reglas::cargar();
    let mut s = EstadoTecnologia::nuevo(&r, 0);
    let c = Contador::PlazasEnNivel2;
    s.subir_record(&r, c, 5, 0);
    s.subir_record(&r, c, 3, 1);
    assert_eq!(s.contador(c), 5);
    // Llamada por la vía incorrecta. No debe transformar el máximo en una suma.
    s.sumar(&r, c, 3, 2);
    assert_eq!(s.contador(c), 5);
}

#[test]
fn tec_07_el_contador_no_retrocede_al_llegar_al_maximo() {
    let r = Reglas::cargar();
    let mut s = EstadoTecnologia::nuevo(&r, 0);
    let c = Contador::ComercioEntreFacciones;
    s.sumar(&r, c, u64::MAX, 0);
    s.sumar(&r, c, 1, 1);
    assert_eq!(s.contador(c), u64::MAX);
}

#[test]
fn tec_07_un_umbral_por_plaza_no_baja_al_aumentar_las_plazas() {
    let p = Parte {
        contador: Contador::ComercioEntreFacciones,
        umbral: u64::MAX / 2 + 1,
        por_plaza: true,
    };
    assert!(p.umbral_con(2) >= p.umbral_con(1));
}

#[test]
fn tec_07_las_milesimas_de_comercio_no_se_pierden_al_fraccionar() {
    let r = Reglas::cargar();
    let mut a = EstadoTecnologia::nuevo(&r, 0);
    let mut b = a.clone();
    let c = Contador::ComercioEntreFacciones;
    for n in [999, 1, 1999, 1] {
        a.sumar_milesimas(&r, c, n, 1);
    }
    b.sumar_milesimas(&r, c, 3000, 1);
    assert_eq!(a.contador(c), 3);
    assert_eq!(a, b);
}

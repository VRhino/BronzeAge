mod comun;

use comun::*;
use trazado::*;

fn relieve(altura_m: impl Fn(Celda) -> f64) -> Relieve {
    let decimetros: Vec<i16> = celdas_de_la_ventana().map(|c| (altura_m(c) * 10.0).round() as i16).collect();
    Relieve::nuevo(&decimetros).unwrap()
}

fn terraza_y_barranco(c: Celda) -> f64 {
    let hondo = 60.0 / (1.0 + (-f64::from(c.col - 14) / 1.5).exp());
    f64::from(c.row) * 0.3 - hondo
}

fn cuesta_de_las_calles(c: &Ciudad, altura_m: impl Fn(Celda) -> f64) -> f64 {
    let red: std::collections::HashSet<Celda> = c.calles().into_iter().collect();
    let pares = red.iter().flat_map(|&a| [Celda::new(a.col + 1, a.row), Celda::new(a.col, a.row + 1)].map(|b| (a, b))).filter(|(_, b)| red.contains(b));
    let cuestas: Vec<f64> = pares.map(|(a, b)| (altura_m(a) - altura_m(b)).abs() / 13.65).collect();
    cuestas.iter().filter(|&&g| g > 0.15).count() as f64 / cuestas.len() as f64
}

#[test]
fn en_llano_el_relieve_no_cambia_donde_cae_cada_casa_del_nucleo_ni_deja_nada_sin_sitio() {
    for semilla in 0..4 {
        let s = llenar(Sim::en_ladera(semilla, Perfil::TODOS[semilla as usize], 5, relieve(|_| 0.0)), 150);
        assert_eq!(s.fallos, llenar(Sim::nueva(semilla, Perfil::TODOS[semilla as usize], 5), 150).fallos);
        assert!(conexa(&s.c));
    }
}

#[test]
fn los_barrios_se_apartan_del_barranco_y_las_calles_suben_menos() {
    let mut hoy_en_el_barranco = 0;
    for semilla in 0..4 {
        let perfil = Perfil::TODOS[semilla as usize];
        let (hoy, nueva) = (llenar(Sim::nueva(semilla, perfil, 5), 150), llenar(Sim::en_ladera(semilla, perfil, 5, relieve(terraza_y_barranco)), 150));
        let en_el_barranco = |s: &Sim| s.c.piezas().iter().filter(|p| p.categoria.tiene_barrio() && (11..17).contains(&p.rect.col)).count();
        hoy_en_el_barranco += en_el_barranco(&hoy);
        assert_eq!(en_el_barranco(&nueva), 0, "semilla {semilla}");
        assert!(cuesta_de_las_calles(&nueva.c, terraza_y_barranco) < cuesta_de_las_calles(&hoy.c, terraza_y_barranco));
        assert!(conexa(&nueva.c));
        assert!(nueva.fallos <= hoy.fallos);
    }
    assert!(hoy_en_el_barranco > 0);
}

#[test]
fn guardada_y_recargada_con_su_relieve_la_ciudad_tiene_las_mismas_calles_y_sigue_igual() {
    let mut s = llenar(Sim::en_ladera(3, Perfil::Caminera, 5, relieve(terraza_y_barranco)), 120);
    let guardado: Vec<i16> = s.c.relieve().unwrap().decimetros().collect();
    let mut otra = Ciudad::desde_partes(s.c.semilla(), *s.c.params(), LAYOUT_VERSION, s.c.piezas().to_vec(), s.c.recintos().to_vec(), None).unwrap();
    assert_ne!(otra.calles(), s.c.calles());
    otra.poner_relieve(Relieve::nuevo(&guardado).unwrap());
    assert_eq!(otra, s.c);
    let mut copia = Sim { c: otra, sig_id: s.sig_id, perfil: s.perfil, nivel: s.nivel, fallos: 0 };
    for t in [T_VIVIENDA, T_FUNDICION, T_PALACIO] {
        assert_eq!(s.construir(t), copia.construir(t));
    }
    assert_eq!(copia.c, s.c);
}

#[test]
fn un_relieve_que_no_mide_su_ventana_no_vale() {
    assert!(Relieve::nuevo(&[0; 10]).is_none());
}

//! El contorno de la zona de una Facción (`ZonaFaccion`, Niebla_De_Guerra §5.4): la unión de las zonas de sus plazas, que se solapan porque las de la misma Facción no se recortan
//! entre sí. Es presentación, como [`crate::zona`]: no entra en ninguna regla ni en el hash, y usa `f64`. Un hueco que la Facción rodea sin reclamar sale al revés (horario): pintados
//! juntos con la regla `nonzero` el hueco queda recortado solo.

use base::Punto;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;

/// Los lazos cerrados del borde de la unión de `lazos` (exteriores antihorarios, huecos horarios; el último punto enlaza con el primero). Los de menos de 3 puntos no cuentan.
pub fn contornos(lazos: &[Vec<Punto>]) -> Vec<Vec<Punto>> {
    let lazos: Vec<Vec<[f64; 2]>> = lazos.iter().filter(|l| l.len() >= 3).map(|l| l.iter().map(|p| [p.x as f64, p.y as f64]).collect()).collect();
    let nada: Vec<Vec<[f64; 2]>> = Vec::new();
    lazos.overlay(&nada, OverlayRule::Union, FillRule::NonZero).into_iter().flatten().map(|l| l.into_iter().map(|[x, y]| Punto::new(x.round() as i64, y.round() as i64)).collect()).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<Punto> {
        vec![Punto::new(x0, y0), Punto::new(x1, y0), Punto::new(x1, y1), Punto::new(x0, y1)]
    }

    fn area(l: &[Punto]) -> f64 {
        (0..l.len()).map(|i| l[i].x as f64 * l[(i + 1) % l.len()].y as f64 - l[(i + 1) % l.len()].x as f64 * l[i].y as f64).sum::<f64>() / 2.0
    }

    #[test]
    fn la_union_de_dos_que_se_solapan_es_un_solo_lazo_con_su_area() {
        let l = contornos(&[rect(0, 0, 10_000, 10_000), rect(5_000, 5_000, 15_000, 15_000)]);
        assert_eq!(l.len(), 1);
        assert_eq!(area(&l[0]), 175_000_000.0);
    }

    #[test]
    fn dos_que_no_se_tocan_son_dos_lazos_y_uno_dentro_de_otro_desaparece() {
        assert_eq!(contornos(&[rect(0, 0, 10_000, 10_000), rect(20_000, 0, 30_000, 10_000)]).len(), 2);
        let l = contornos(&[rect(0, 0, 10_000, 10_000), rect(2_000, 2_000, 4_000, 4_000)]);
        assert_eq!((l.len(), area(&l[0])), (1, 100_000_000.0));
    }

    #[test]
    fn un_marco_deja_el_hueco_como_un_lazo_al_reves_y_sus_bordes_comunes_una_vez() {
        // Cuatro rectángulos que comparten bordes rectos (mismo sentido en el exterior, sentido opuesto en los solapes).
        let marco = [rect(0, 0, 10_000, 2_000), rect(0, 8_000, 10_000, 10_000), rect(0, 0, 2_000, 10_000), rect(8_000, 0, 10_000, 10_000)];
        let l = contornos(&marco);
        let mut areas: Vec<f64> = l.iter().map(|x| area(x)).collect();
        areas.sort_by(f64::total_cmp);
        assert_eq!(areas, [-36_000_000.0, 100_000_000.0], "el exterior antihorario y el hueco horario");
    }

    #[test]
    fn dos_discos_solapados_dan_un_lazo_cuya_area_es_la_de_la_union() {
        let disco = |cx: f64| (0..48).map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 48.0;
            Punto::new((cx + 100_000.0 * a.cos()).round() as i64, (100_000.0 * a.sin()).round() as i64)
        }).collect::<Vec<_>>();
        let (a, b) = (disco(0.0), disco(120_000.0));
        let l = contornos(&[a.clone(), b.clone()]);
        assert_eq!(l.len(), 1);
        // Área de la unión = A + B − intersección (la de dos polígonos convexos: el lazo de la unión la descuenta una vez).
        let suma = area(&a) + area(&b);
        assert!(area(&l[0]) < suma && area(&l[0]) > suma * 0.7, "{} frente a {suma}", area(&l[0]));
    }
}

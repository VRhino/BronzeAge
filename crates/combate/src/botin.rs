use crate::datos::Reglas;
use asentamiento::datos::UNO;
use base::{entero, Mil, UNIDAD};
use militar::{sumar, total, Carga};

pub fn tras_derrota(r: &Reglas, carga: &mut Carga) -> Carga {
    let mut robado = Carga::new();
    for (&rec, n) in carga.iter_mut() {
        let x = entero((*n as i128 * r.fraccion_robada as i128 / UNO as i128) as Mil);
        if x > 0 {
            robado.insert(rec, x);
            *n -= x;
        }
    }
    carga.retain(|_, n| *n > 0);
    robado
}

pub fn cargar_botin(carga: &mut Carga, botin: &Carga, capacidad: Mil) -> Carga {
    let mut cogido = Carga::new();
    let mut lleva = total(carga);
    for (&rec, &n) in botin {
        let x = entero(n.min((capacidad - lleva).max(0)));
        if x > 0 {
            sumar(carga, rec, x);
            sumar(&mut cogido, rec, x);
            lleva += x;
        }
    }
    cogido
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarroDeColumna {
    pub carga: Carga,
    pub capacidad: Mil,
}

impl CarroDeColumna {
    fn libre(&self) -> Mil {
        self.capacidad - total(&self.carga)
    }
}

pub fn repartir_botin(carros: &mut [CarroDeColumna], botin: &Carga) -> Carga {
    let mut pendiente: Carga = botin.iter().map(|(&r, &n)| (r, entero(n))).filter(|&(_, n)| n > 0).collect();
    let fraccion: Carga = botin.iter().map(|(&r, &n)| (r, n.max(0) - entero(n.max(0)))).filter(|&(_, n)| n > 0).collect();
    for _ in 0..carros.len() {
        let con_sitio: Vec<usize> = (0..carros.len()).filter(|&i| carros[i].libre() > 0).collect();
        if con_sitio.is_empty() || pendiente.is_empty() {
            break;
        }
        let k = con_sitio.len() as i64;
        let de_la_ronda = pendiente.clone();
        for (pos, &i) in con_sitio.iter().enumerate() {
            let parte: Carga = de_la_ronda.iter().map(|(&r, &n)| (r, (n / UNIDAD / k + ((pos as i64) < n / UNIDAD % k) as i64) * UNIDAD)).filter(|&(_, n)| n > 0).collect();
            let cogido = cargar_botin(&mut carros[i].carga, &parte, carros[i].capacidad);
            for (rec, n) in cogido {
                *pendiente.get_mut(&rec).expect("lo cogido salía de lo pendiente") -= n;
            }
        }
        pendiente.retain(|_, n| *n > 0);
    }
    fraccion.into_iter().for_each(|(r, n)| sumar(&mut pendiente, r, n));
    pendiente
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::resolucion::apoyo::r;
    use asentamiento::Recurso::{Madera, Oro, Piedra, Trigo};

    fn carga(v: &[(asentamiento::Recurso, Mil)]) -> Carga {
        v.iter().copied().collect()
    }

    #[test]
    fn el_derrotado_pierde_la_mitad_de_cada_recurso_hacia_abajo() {
        let mut c = carga(&[(Madera, 10_000), (Piedra, 7_000), (Oro, 1_000)]);
        let robado = tras_derrota(r(), &mut c);
        assert_eq!(robado, carga(&[(Madera, 5_000), (Piedra, 3_000)]), "la mitad hacia abajo y en unidades enteras; de 1 no se roba nada");
        assert_eq!(c, carga(&[(Madera, 5_000), (Piedra, 4_000), (Oro, 1_000)]));
        let mut vacio = Carga::new();
        assert!(tras_derrota(r(), &mut vacio).is_empty());
    }

    #[test]
    fn tras_derrota_conserva_el_total() {
        for n in [0, 1, 2, 999, 1000, 123_457] {
            let mut c = carga(&[(Trigo, n * 1_000), (Madera, (n * 3 + 1) * 1_000)]);
            let antes = total(&c);
            let robado = tras_derrota(r(), &mut c);
            assert_eq!(total(&c) + total(&robado), antes);
            assert!(c.values().chain(robado.values()).all(|x| x % 1_000 == 0));
        }
    }

    #[test]
    fn el_ladron_carga_hasta_su_capacidad_y_deja_el_resto() {
        let mut c = carga(&[(Madera, 6_000)]);
        let botin = carga(&[(Oro, 3_000), (Piedra, 5_000)]);
        let cogido = cargar_botin(&mut c, &botin, 10_000);
        assert_eq!(cogido, carga(&[(Piedra, 4_000)]), "cabían 4 en total; el orden de recurso pone la piedra antes que el oro");
        assert_eq!(total(&c), 10_000);
        assert!(cargar_botin(&mut c, &botin, 10_000).is_empty(), "lleno no coge nada");
        assert!(cargar_botin(&mut c, &botin, 5_000).is_empty(), "una capacidad menor que lo que lleva tampoco");
    }

    #[test]
    fn el_reparto_por_rondas_rellena_a_las_que_tienen_sitio() {
        let mut carros = vec![CarroDeColumna { carga: Carga::new(), capacidad: 10_000 }, CarroDeColumna { carga: Carga::new(), capacidad: 1_000_000 }];
        let perdido = repartir_botin(&mut carros, &carga(&[(Madera, 100_000)]));
        assert_eq!(carros[0].carga, carga(&[(Madera, 10_000)]));
        assert_eq!(carros[1].carga, carga(&[(Madera, 90_000)]), "50 en la primera ronda y los 40 que no cupieron a la primera, en la segunda");
        assert!(perdido.is_empty());
    }

    #[test]
    fn lo_que_no_cabe_en_ninguna_se_pierde() {
        let mut carros = vec![CarroDeColumna { carga: Carga::new(), capacidad: 10_000 }, CarroDeColumna { carga: carga(&[(Trigo, 5_000)]), capacidad: 20_000 }];
        let perdido = repartir_botin(&mut carros, &carga(&[(Madera, 100_000)]));
        assert_eq!(perdido, carga(&[(Madera, 75_000)]));
        assert_eq!((total(&carros[0].carga), total(&carros[1].carga)), (10_000, 20_000));
    }

    #[test]
    fn el_resto_de_la_division_va_a_las_primeras_columnas() {
        let mut carros = vec![CarroDeColumna { carga: Carga::new(), capacidad: 100_000 }; 3];
        let perdido = repartir_botin(&mut carros, &carga(&[(Madera, 10_000)]));
        assert!(perdido.is_empty());
        assert_eq!(carros.iter().map(|c| total(&c.carga)).collect::<Vec<_>>(), vec![4_000, 3_000, 3_000], "unidades enteras: la que sobra, a la primera");
    }

    #[test]
    fn la_fraccion_del_botin_no_la_coge_nadie_y_cuenta_como_perdida() {
        let mut carros = vec![CarroDeColumna { carga: Carga::new(), capacidad: 100_000 }; 2];
        let perdido = repartir_botin(&mut carros, &carga(&[(Madera, 5_700)]));
        assert_eq!(carros.iter().map(|c| total(&c.carga)).collect::<Vec<_>>(), vec![3_000, 2_000]);
        assert_eq!(perdido, carga(&[(Madera, 700)]), "lo cogido más lo perdido es el botín");
    }

    #[test]
    fn sin_columnas_o_sin_botin_no_pasa_nada() {
        assert_eq!(repartir_botin(&mut [], &carga(&[(Madera, 5_000)])), carga(&[(Madera, 5_000)]));
        let mut carros = vec![CarroDeColumna { carga: Carga::new(), capacidad: 100_000 }];
        assert!(repartir_botin(&mut carros, &Carga::new()).is_empty());
        assert!(repartir_botin(&mut carros, &carga(&[(Madera, 0), (Oro, -3)])).is_empty());
    }

    #[test]
    fn conserva_el_botin_cogido_mas_perdido() {
        for (cap_a, cap_b, cap_c) in [(0, 0, 0), (5, 5, 5), (1, 50, 3), (100, 100, 100), (7, 0, 20), (2_500, 9_100, 400)] {
            let mut carros: Vec<CarroDeColumna> = [cap_a, cap_b, cap_c].iter().map(|&capacidad| CarroDeColumna { carga: Carga::new(), capacidad: capacidad * 1_000 }).collect();
            let botin = carga(&[(Madera, 37_000), (Piedra, 12_400), (Oro, 5_000)]);
            let perdido = repartir_botin(&mut carros, &botin);
            let cogido: Mil = carros.iter().map(|c| total(&c.carga)).sum();
            assert_eq!(cogido + total(&perdido), total(&botin), "capacidades {cap_a}/{cap_b}/{cap_c}");
            assert!(carros.iter().all(|c| total(&c.carga) <= c.capacidad), "ninguna columna pasa de su capacidad");
            assert!(carros.iter().all(|c| c.carga.values().all(|n| n % 1_000 == 0)), "solo unidades enteras");
        }
    }
}

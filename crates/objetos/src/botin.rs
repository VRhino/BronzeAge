use crate::datos::{Catalogo, Entrada, Tabla, Tipo};
use base::{Mil, Rng};

pub(crate) fn uno_de(lista: &[(String, Mil)], rng: &mut Rng) -> String {
    let mut tirada = rng.por_debajo(1_000_000) as Mil;
    for (objeto, p) in lista {
        if tirada < *p {
            return objeto.clone();
        }
        tirada -= p;
    }
    unreachable!("las probabilidades suman 1.000.000 (comprobado al cargar)")
}

impl Tabla {
    pub fn tirar(&self, gana: bool, rng: &mut Rng) -> Vec<(String, u32)> {
        let mut sale = Vec::new();
        for e in &self.0 {
            match e {
                Entrada::Fija { objeto, cantidad, probabilidad, solo_si_gana } => {
                    if (gana || !solo_si_gana) && (rng.por_debajo(1_000_000) as Mil) < *probabilidad {
                        sale.push((objeto.clone(), *cantidad));
                    }
                }
            }
        }
        sale
    }
}

impl Catalogo {
    pub fn pieza_de_bandidos(&self, nivel: u8, clase: &str, rng: &mut Rng) -> Option<String> {
        let tiers = self.botin.pieza_bandidos.get(&nivel)?;
        let mut tirada = rng.por_debajo(1_000_000) as Mil;
        let tier = tiers.iter().find_map(|(&tier, &p)| {
            let sale = tirada < p;
            tirada -= p;
            sale.then_some(tier)
        })?;
        let admite = &self.clases.get(clase)?.armaduras;
        let piezas: Vec<&String> = self
            .objetos
            .iter()
            .filter(|(_, f)| f.tier == Some(tier) && matches!(&f.tipo, Tipo::Armadura { peso, combate, .. } if admite.contains(peso) && combate.metal != "inicio"))
            .map(|(id, _)| id)
            .collect();
        let sorteada = usize::try_from(rng.por_debajo(piezas.len() as u64)).ok()?;
        piezas.get(sorteada).map(|&pieza| pieza.clone())
    }
}

#[cfg(test)]
mod pruebas {
    use crate::datos::Catalogo;
    use base::Rng;
    use std::collections::BTreeMap;

    #[test]
    fn lo_que_sale_siempre_sale_y_lo_de_ganar_solo_si_gana() {
        let cat = Catalogo::default();
        let mut rng = Rng::nuevo(3);
        assert_eq!(cat.botin.primer_encargo.tirar(false, &mut rng), vec![("crisol".into(), 1), ("medalla_tropa_pequena".into(), 1), ("medalla_heroe_muy_pequena".into(), 1)]);
        for _ in 0..200 {
            let pierde = cat.botin.unity.tirar(false, &mut rng);
            assert_eq!(pierde.iter().filter(|(o, _)| o == "crisol").count(), 1, "un crisol; el otro, solo si gana");
            assert!(!pierde.iter().any(|(o, _)| o.starts_with("medalla") || o == "cofre_monturas"));
            assert_eq!(cat.botin.unity.tirar(true, &mut rng).iter().filter(|(o, _)| o == "crisol").count(), 2);
        }
    }

    #[test]
    fn la_pieza_de_armadura_sale_por_nivel_y_tier_del_peso_de_la_clase_y_nunca_la_de_inicio() {
        let cat = Catalogo::default();
        let mut rng = Rng::nuevo(5);
        assert_eq!((cat.pieza_de_bandidos(1, "dagas", &mut rng), cat.pieza_de_bandidos(2, "dagas", &mut rng)), (None, None));
        for (nivel, esperado) in [(3, [1_000, 400, 50]), (4, [1_500, 600, 100]), (5, [2_000, 800, 200])] {
            let mut tiers = [0u32; 3];
            for _ in 0..10_000 {
                let Some(pieza) = cat.pieza_de_bandidos(nivel, "dagas", &mut rng) else { continue };
                assert!(pieza.contains("_ligera_") && !pieza.ends_with("_inicio"), "{pieza}");
                let tier = cat.objetos[&pieza].tier.unwrap();
                assert!(tier > 1 || pieza.ends_with("_recluta"), "{pieza}");
                tiers[usize::from(tier) - 1] += 1;
            }
            assert!(tiers.iter().zip(esperado).all(|(&v, e): (&u32, u32)| v.abs_diff(e) <= e / 10 + 30), "nivel {nivel}: {tiers:?}");
        }
    }

    #[test]
    fn las_frecuencias_siguen_las_probabilidades() {
        let cat = Catalogo::default();
        let mut rng = Rng::nuevo(11);
        let mut veces: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..10_000 {
            for (o, n) in cat.botin.bandidos[&3].tirar(false, &mut rng).into_iter().chain(cat.botin.alijo.tirar(false, &mut rng)) {
                *veces.entry(o).or_default() += n;
            }
        }
        let cerca = |o: &str, esperado: u32| {
            let v = veces.get(o).copied().unwrap_or(0);
            assert!(v.abs_diff(esperado) <= esperado / 10 + 30, "{o}: {v} veces, se esperaban unas {esperado}");
        };
        cerca("crisol", 5_000 + 30_000);
        cerca("plano_2", 1_000 + 1_000);
        cerca("plano_3", 500 + 500);
        cerca("plano_4", 100 + 100);
        cerca("plano_5", 25 + 25);
        cerca("medalla_tropa_muy_pequena", 1_000);
        cerca("medalla_heroe_muy_pequena", 500);
        cerca("medalla_tropa_grande", 10_000);
    }
}

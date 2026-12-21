use crate::datos::ReglasFlota;
use asentamiento::datos::{ReglasPoliticas, UNO};
use asentamiento::{Catalogo, Politicas, Tipo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FactoresPolitica {
    pub comision_externa: i64,
    pub capacidad: i64,
    pub velocidad: i64,
    pub cupo_caravana_extra: i64,
}

impl FactoresPolitica {
    pub const NINGUNO: FactoresPolitica = FactoresPolitica { comision_externa: UNO, capacidad: UNO, velocidad: UNO, cupo_caravana_extra: 0 };

    pub fn de(p: &Politicas, r: &ReglasPoliticas) -> Self {
        Self {
            comision_externa: p.factor(r, "factorComisionExterna"),
            capacidad: p.factor(r, "factorCapacidadCaravana"),
            velocidad: p.factor(r, "factorVelocidadCaravana"),
            cupo_caravana_extra: p.suma(r, "cupoCaravanaExtra"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cupos {
    pub caravanas: u32,
    pub carros: u32,
    pub escolta: i64,
}

impl Cupos {
    pub const NINGUNO: Cupos = Cupos { caravanas: 0, carros: 0, escolta: 0 };
}

pub fn cupos(catalogo: &Catalogo, flota: &ReglasFlota, nivel_mercado: Option<u8>, nivel_albergue: Option<u8>, f: &FactoresPolitica) -> Cupos {
    let Some(n) = nivel_mercado else { return Cupos::NINGUNO };
    let Some(nivel) = catalogo.tipo(Tipo::Mercado).nivel(n) else { return Cupos::NINGUNO };
    let albergue = nivel_albergue.and_then(|k| catalogo.tipo(Tipo::AlbergueCaravanas).nivel(k));
    let (caravanas, carros) = albergue.map_or((0, 0), |c| (c.cupo_caravanas, c.cupo_carros));
    Cupos {
        caravanas: (nivel.cupo_caravanas as i64 + caravanas as i64 + f.cupo_caravana_extra).max(0) as u32,
        carros: nivel.cupo_carros + carros,
        escolta: escolta_de_nivel(flota, n),
    }
}

pub fn escolta_de_nivel(flota: &ReglasFlota, nivel: u8) -> i64 {
    let t = &flota.liderazgo_por_nivel_mercado;
    t.get((nivel as usize).saturating_sub(1)).or_else(|| t.last()).copied().unwrap_or(0)
}

pub fn cupo_escolta_de_acarreo(flota: &ReglasFlota, nivel_mercado_madre: Option<u8>) -> i64 {
    escolta_de_nivel(flota, nivel_mercado_madre.unwrap_or(1))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::datos::Reglas;
    use asentamiento::politicas::{Activador, Cargo};

    fn activador(cargo: Cargo) -> Activador {
        Activador { cargo, cargo_ocupado: true, nivel_faccion: 1, sala_consejo: false }
    }

    #[test]
    fn los_cupos_del_mercado_por_nivel_interno() {
        let a = asentamiento::Reglas::cargar();
        let f = Reglas::cargar().flota;
        let c = |n| cupos(&a.catalogo, &f, n, None, &FactoresPolitica::NINGUNO);
        assert_eq!(c(Some(1)), Cupos { caravanas: 2, carros: 3, escolta: 100 });
        assert_eq!(c(Some(2)), Cupos { caravanas: 4, carros: 9, escolta: 200 });
        assert_eq!(c(Some(3)), Cupos { caravanas: 6, carros: 18, escolta: 300 });
        assert_eq!(c(None), Cupos::NINGUNO, "sin Mercado activo todo vale 0");
        assert_eq!(c(Some(9)), Cupos::NINGUNO, "un nivel inexistente no da nada");
    }

    #[test]
    fn el_albergue_de_caravanas_suma_sus_cupos_a_los_del_mercado_y_sin_mercado_no_da_nada() {
        let a = asentamiento::Reglas::cargar();
        let f = Reglas::cargar().flota;
        let c = |m, k| cupos(&a.catalogo, &f, m, k, &FactoresPolitica::NINGUNO);
        assert_eq!(c(Some(1), Some(1)), Cupos { caravanas: 2 + 3, carros: 3 + 5, escolta: 100 });
        assert_eq!(c(Some(2), Some(2)), Cupos { caravanas: 4 + 6, carros: 9 + 10, escolta: 200 });
        assert_eq!(c(Some(3), Some(3)), Cupos { caravanas: 6 + 12, carros: 18 + 22, escolta: 300 });
        assert_eq!(c(None, Some(1)), Cupos::NINGUNO, "sin Mercado activo el Albergue no da nada");
    }

    #[test]
    fn ampliacion_de_flota_suma_un_cupo_pero_solo_con_mercado() {
        let a = asentamiento::Reglas::cargar();
        let f = Reglas::cargar().flota;
        let mut p = Politicas::default();
        p.activar(&a.politicas, "cupo_caravana_extra", &activador(Cargo::Tesorero), 0).unwrap();
        let fac = FactoresPolitica::de(&p, &a.politicas);
        assert_eq!(fac.cupo_caravana_extra, 1);
        assert_eq!(cupos(&a.catalogo, &f, Some(1), None, &fac).caravanas, 3);
        assert_eq!(cupos(&a.catalogo, &f, None, None, &fac), Cupos::NINGUNO);
    }

    #[test]
    fn los_factores_de_las_politicas_se_multiplican() {
        let a = asentamiento::Reglas::cargar();
        assert_eq!(FactoresPolitica::de(&Politicas::default(), &a.politicas), FactoresPolitica::NINGUNO);
        let mut p = Politicas::default();
        for (id, cargo) in [("carga_ampliada", Cargo::Tesorero), ("rutas_rapidas", Cargo::Gobernador), ("comercio_abierto", Cargo::Tesorero), ("arterias_comerciales", Cargo::Gobernador)] {
            p.activar(&a.politicas, id, &activador(cargo), 0).unwrap();
        }
        let f = FactoresPolitica::de(&p, &a.politicas);
        assert_eq!((f.capacidad, f.velocidad), (1_500_000, 1_500_000));
        assert_eq!(f.comision_externa, 480_000, "×0,6 y ×0,8 se multiplican");
    }

    #[test]
    fn la_escolta_del_acarreo_es_la_del_mercado_de_la_madre_o_100() {
        let f = Reglas::cargar().flota;
        assert_eq!(cupo_escolta_de_acarreo(&f, None), 100);
        assert_eq!(cupo_escolta_de_acarreo(&f, Some(3)), 300);
        assert_eq!(escolta_de_nivel(&f, 7), 300, "más allá de la tabla, el último");
    }
}

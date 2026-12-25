use crate::datos::ReglasFlota;
use asentamiento::asentamiento::Asentamiento;
use asentamiento::datos::{por, Reglas, UNO};
use asentamiento::{Catalogo, Tipo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FactoresCiudad {
    pub comision_externa: i64,
    pub capacidad: i64,
    pub velocidad: i64,
    pub flota: i64,
}

impl FactoresCiudad {
    pub const NINGUNO: FactoresCiudad = FactoresCiudad { comision_externa: UNO, capacidad: UNO, velocidad: UNO, flota: UNO };

    pub fn de(a: &Asentamiento, r: &Reglas) -> Self {
        Self {
            comision_externa: a.factor(r, "factorComisionExterna"),
            capacidad: a.factor(r, "factorCapacidadCaravana"),
            velocidad: a.factor(r, "factorVelocidadCaravana"),
            flota: a.factor(r, "factorFlota"),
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

pub fn cupos(catalogo: &Catalogo, flota: &ReglasFlota, nivel_mercado: Option<u8>, nivel_albergue: Option<u8>, f: &FactoresCiudad) -> Cupos {
    let Some(n) = nivel_mercado else { return Cupos::NINGUNO };
    let Some(nivel) = catalogo.tipo(Tipo::Mercado).nivel(n) else { return Cupos::NINGUNO };
    let albergue = nivel_albergue.and_then(|k| catalogo.tipo(Tipo::AlbergueCaravanas).nivel(k));
    let (caravanas, carros) = albergue.map_or((0, 0), |c| (c.cupo_caravanas, c.cupo_carros));
    Cupos {
        caravanas: u32::try_from(por(i64::from(nivel.cupo_caravanas + caravanas), f.flota)).unwrap_or(0),
        carros: u32::try_from(por(i64::from(nivel.cupo_carros + carros), f.flota)).unwrap_or(0),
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

    fn plaza(ids: &[&str]) -> Asentamiento {
        let mut a = Asentamiento::fundar(&asentamiento::Reglas::cargar(), 0, &[], 0);
        a.decisiones = (1..).zip(ids.iter().map(|id| id.to_string())).collect();
        a
    }

    #[test]
    fn los_cupos_del_mercado_por_nivel_interno() {
        let a = asentamiento::Reglas::cargar();
        let f = Reglas::cargar().flota;
        let c = |n| cupos(&a.catalogo, &f, n, None, &FactoresCiudad::NINGUNO);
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
        let c = |m, k| cupos(&a.catalogo, &f, m, k, &FactoresCiudad::NINGUNO);
        assert_eq!(c(Some(1), Some(1)), Cupos { caravanas: 2 + 3, carros: 3 + 5, escolta: 100 });
        assert_eq!(c(Some(2), Some(2)), Cupos { caravanas: 4 + 6, carros: 9 + 10, escolta: 200 });
        assert_eq!(c(Some(3), Some(3)), Cupos { caravanas: 6 + 12, carros: 18 + 22, escolta: 300 });
        assert_eq!(c(None, Some(1)), Cupos::NINGUNO, "sin Mercado activo el Albergue no da nada");
    }

    #[test]
    fn la_flota_suma_la_mitad_mas_de_caravanas_y_carros_pero_solo_con_mercado() {
        let a = asentamiento::Reglas::cargar();
        let f = Reglas::cargar().flota;
        let fac = FactoresCiudad::de(&plaza(&["flota"]), &a);
        assert_eq!(cupos(&a.catalogo, &f, Some(1), None, &fac), Cupos { caravanas: 3, carros: 5, escolta: 100 });
        assert_eq!(cupos(&a.catalogo, &f, Some(2), Some(2), &fac), Cupos { caravanas: 15, carros: 29, escolta: 200 });
        assert_eq!(cupos(&a.catalogo, &f, None, None, &fac), Cupos::NINGUNO);
    }

    #[test]
    fn carga_rutas_y_puertos_cambian_capacidad_velocidad_y_comision() {
        let a = asentamiento::Reglas::cargar();
        assert_eq!(FactoresCiudad::de(&plaza(&[]), &a), FactoresCiudad::NINGUNO);
        let de = |id: &str| FactoresCiudad::de(&plaza(&[id]), &a);
        assert_eq!((de("carga").capacidad, de("carga").velocidad), (1_750_000, 850_000));
        assert_eq!((de("rutas").capacidad, de("rutas").velocidad), (850_000, 1_600_000));
        assert_eq!((de("puerto_franco").comision_externa, de("aranceles").comision_externa), (600_000, 1_500_000));
    }

    #[test]
    fn la_escolta_del_acarreo_es_la_del_mercado_de_la_madre_o_100() {
        let f = Reglas::cargar().flota;
        assert_eq!(cupo_escolta_de_acarreo(&f, None), 100);
        assert_eq!(cupo_escolta_de_acarreo(&f, Some(3)), 300);
        assert_eq!(escolta_de_nivel(&f, 7), 300, "más allá de la tabla, el último");
    }
}

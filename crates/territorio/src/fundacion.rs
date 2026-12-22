use crate::zona::Disco;
use base::{Mil, Punto};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terreno {
    FueraDelMapa,
    Agua,
    Empinado,
    NoTransitable,
    BosqueDenso,
    JuntoAlRio,
    Firme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    FueraDelMapa,
    SobreAgua,
    NoTransitable,
    Empinado,
    BosqueDenso,
    JuntoAlRio,
    DentroDeZona,
    CercaDePlaza,
    CercaDeCampamento,
    CercaDeNodo,
}

impl Motivo {
    pub fn codigo(self) -> &'static str {
        match self {
            Motivo::FueraDelMapa => "fundacion.fuera_del_mapa",
            Motivo::SobreAgua => "fundacion.sobre_agua",
            Motivo::Empinado => "fundacion.pendiente",
            Motivo::NoTransitable => "fundacion.no_transitable",
            Motivo::BosqueDenso => "fundacion.bosque_denso",
            Motivo::JuntoAlRio => "fundacion.junto_al_rio",
            Motivo::DentroDeZona => "fundacion.dentro_de_zona",
            Motivo::CercaDePlaza => "fundacion.cerca_de_plaza",
            Motivo::CercaDeCampamento => "fundacion.cerca_de_campamento",
            Motivo::CercaDeNodo => "fundacion.cerca_de_nodo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistanciasDeFundacion {
    pub separacion_plazas: Mil,
    pub exclusion_campamento: Mil,
    pub distancia_nodo: Mil,
}

pub fn validar(p: Punto, terreno: Terreno, plazas: &[Disco], campamentos: impl IntoIterator<Item = Punto>, nodos: impl IntoIterator<Item = Punto>, d: &DistanciasDeFundacion) -> Result<(), Motivo> {
    match terreno {
        Terreno::FueraDelMapa => return Err(Motivo::FueraDelMapa),
        Terreno::Agua => return Err(Motivo::SobreAgua),
        Terreno::NoTransitable => return Err(Motivo::NoTransitable),
        Terreno::Empinado => return Err(Motivo::Empinado),
        Terreno::BosqueDenso => return Err(Motivo::BosqueDenso),
        Terreno::JuntoAlRio => return Err(Motivo::JuntoAlRio),
        Terreno::Firme => {}
    }
    if plazas.iter().any(|a| a.contiene(p)) {
        return Err(Motivo::DentroDeZona);
    }
    if plazas.iter().any(|a| p.dist2(a.centro) < (d.separacion_plazas as i128).pow(2)) {
        return Err(Motivo::CercaDePlaza);
    }
    if campamentos.into_iter().any(|c| p.dist2(c) < (d.exclusion_campamento as i128).pow(2)) {
        return Err(Motivo::CercaDeCampamento);
    }
    if nodos.into_iter().any(|n| p.dist2(n) < (d.distancia_nodo as i128).pow(2)) {
        return Err(Motivo::CercaDeNodo);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viabilidad {
    Verde,
    Ambar,
    Rojo,
}

pub fn viabilidad(valida: bool, parcelas_libres_en_zona: usize, piedra_en_zona: usize) -> Viabilidad {
    match (valida, parcelas_libres_en_zona > 0 && piedra_en_zona > 0) {
        (false, _) => Viabilidad::Rojo,
        (true, true) => Viabilidad::Verde,
        (true, false) => Viabilidad::Ambar,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const D: DistanciasDeFundacion = DistanciasDeFundacion { separacion_plazas: 30_000, exclusion_campamento: 20_000, distancia_nodo: 12_000 };

    fn plaza(x: Mil, y: Mil, r: Mil, f: u32) -> Disco {
        Disco { centro: Punto::new(x, y), radio: r, faccion: f }
    }

    #[test]
    fn terreno_y_mapa() {
        let p = Punto::new(500_000, 500_000);
        for (t, m) in [(Terreno::FueraDelMapa, Motivo::FueraDelMapa), (Terreno::Agua, Motivo::SobreAgua), (Terreno::Empinado, Motivo::Empinado), (Terreno::NoTransitable, Motivo::NoTransitable), (Terreno::BosqueDenso, Motivo::BosqueDenso), (Terreno::JuntoAlRio, Motivo::JuntoAlRio)] {
            assert_eq!(validar(p, t, &[], [], [], &D), Err(m));
        }
        assert_eq!(validar(p, Terreno::Firme, &[], [], [], &D), Ok(()));
    }

    #[test]
    fn zona_y_separacion() {
        let plazas = [plaza(0, 0, 10_000, 1)];
        assert_eq!(validar(Punto::new(10_000, 0), Terreno::Firme, &plazas, [], [], &D), Err(Motivo::DentroDeZona));
        assert_eq!(validar(Punto::new(20_000, 0), Terreno::Firme, &plazas, [], [], &D), Err(Motivo::CercaDePlaza));
        assert_eq!(validar(Punto::new(30_000, 0), Terreno::Firme, &plazas, [], [], &D), Ok(()));
    }

    #[test]
    fn donde_el_rival_recorta_sigue_siendo_dentro_de_zona() {
        let plazas = [plaza(0, 0, 30_000, 1), plaza(40_000, 0, 30_000, 2)];
        assert_eq!(validar(Punto::new(25_000, 0), Terreno::Firme, &plazas, [], [], &D), Err(Motivo::DentroDeZona));
    }

    #[test]
    fn campamentos_a_veinte() {
        let c = [Punto::new(0, 0)];
        assert_eq!(validar(Punto::new(19_999, 0), Terreno::Firme, &[], c, [], &D), Err(Motivo::CercaDeCampamento));
        assert_eq!(validar(Punto::new(20_000, 0), Terreno::Firme, &[], c, [], &D), Ok(()));
    }

    #[test]
    fn ningun_nodo_a_menos_de_doce() {
        let n = [Punto::new(0, 0), Punto::new(500_000, 0)];
        assert_eq!(validar(Punto::new(0, 11_999), Terreno::Firme, &[], [], n, &D), Err(Motivo::CercaDeNodo));
        assert_eq!(validar(Punto::new(0, 12_000), Terreno::Firme, &[], [], n, &D), Ok(()));
        assert_eq!(validar(Punto::new(0, 0), Terreno::Firme, &[], [Punto::new(0, 0)], n, &D), Err(Motivo::CercaDeCampamento));
    }

    #[test]
    fn semaforo_de_viabilidad() {
        assert_eq!(viabilidad(false, 3, 3), Viabilidad::Rojo);
        assert_eq!(viabilidad(true, 3, 1), Viabilidad::Verde);
        assert_eq!(viabilidad(true, 0, 1), Viabilidad::Ambar);
        assert_eq!(viabilidad(true, 3, 0), Viabilidad::Ambar);
    }
}

use serde_json::Value;

use crate::catalogo::{Tropa, TROPAS};

pub const REPOSO: u8 = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamiliaFormacion {
    pub id: String,
    pub nombre: String,
    pub tecnologia: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReglasFormaciones {
    // La foto guarda la posición: una familia nueva se añade siempre al final.
    pub familias: Vec<FamiliaFormacion>,
    por_tropa: Vec<Vec<u8>>,
}

impl ReglasFormaciones {
    pub fn de(v: &Value, tropas: &Value) -> Self {
        let familias: Vec<FamiliaFormacion> = v["familias"]
            .as_array()
            .expect("FORMACIONES.familias")
            .iter()
            .map(|f| FamiliaFormacion {
                id: f["id"].as_str().expect("id de formación").to_owned(),
                nombre: f["nombre"].as_str().expect("nombre de formación").to_owned(),
                tecnologia: f["tecnologia"].as_str().map(str::to_owned),
            })
            .collect();
        assert!(familias.len() <= 32, "caben en una máscara de 32 bits");
        let mut r = Self { familias, por_tropa: vec![vec![]; TROPAS.len()] };
        for x in tropas.as_array().expect("TROPAS_RECLUTABLES es una lista") {
            let tropa = x["id"].as_str().and_then(Tropa::desde_nombre).expect("id de tropa");
            r.por_tropa[tropa as usize] =
                x["formaciones"].as_array().expect("formaciones").iter().map(|f| f.as_str().and_then(|f| r.por_id(f)).unwrap_or_else(|| panic!("{}: formación {f} desconocida", tropa.nombre()))).collect();
        }
        for (t, suyas) in TROPAS.iter().zip(&r.por_tropa) {
            assert!(suyas.first().is_some_and(|&f| r.familias[f as usize].tecnologia.is_none()), "{}: la primera formación no pide tecnología", t.nombre());
        }
        r
    }

    pub fn por_id(&self, id: &str) -> Option<u8> {
        self.familias.iter().position(|f| f.id == id).map(|i| i as u8)
    }

    pub fn id(&self, i: u8) -> &str {
        &self.familias.get(i as usize).unwrap_or(&self.familias[REPOSO as usize]).id
    }

    pub fn de_tropa(&self, tropa: Tropa) -> &[u8] {
        &self.por_tropa[tropa as usize]
    }

    pub fn vigente(&self, tropa: Tropa, elegida: u8) -> u8 {
        let suyas = self.de_tropa(tropa);
        if suyas.contains(&elegida) { elegida } else { suyas[0] }
    }

    pub fn permitida(&self, i: u8, tiene: impl Fn(&str) -> bool) -> bool {
        self.familias.get(i as usize).is_some_and(|f| f.tecnologia.as_deref().is_none_or(&tiene))
    }

    pub fn mascara(&self, tropa: Tropa, tiene: impl Fn(&str) -> bool) -> u32 {
        self.de_tropa(tropa).iter().filter(|&&i| self.permitida(i, &tiene)).fold(0, |m, i| m | 1 << i)
    }

    pub fn de_mascara(&self, mascara: u32) -> Vec<u8> {
        (0..self.familias.len() as u8).filter(|&i| mascara & (1 << i) != 0).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Reglas;

    #[test]
    fn cada_tropa_tiene_sus_formaciones_y_solo_el_muro_de_escudos_pide_disciplina_de_formacion() {
        let f = Reglas::cargar().formaciones;
        let ids: Vec<&str> = f.familias.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["reposo", "linea", "columna", "dispersa", "muro_escudos", "testudo", "cuadro", "cuna", "compacta"]);
        assert_eq!((f.por_id("reposo"), f.por_id("falange"), f.id(99)), (Some(REPOSO), None, "reposo"));
        assert!(!f.permitida(99, |_| true), "una posición que no existe no se permite");
        let suyas = |t, disciplina: bool| f.de_mascara(f.mascara(t, |x| disciplina && x == "disciplina_formacion")).into_iter().map(|i| f.id(i)).collect::<Vec<_>>();
        for (tropa, sin, con_muro, primera) in [
            (Tropa::Granjeros, &["reposo"][..], false, "reposo"),
            (Tropa::MiliciaLanceros, &["reposo", "linea"], false, "reposo"),
            (Tropa::Honderos, &["reposo", "linea", "dispersa"], false, "reposo"),
            (Tropa::HoplitasCiudadanos, &["reposo", "linea", "dispersa"], true, "reposo"),
            (Tropa::Falangitas, &["linea", "dispersa", "cuadro"], false, "linea"),
            (Tropa::Companeros, &["dispersa", "cuna", "compacta"], false, "compacta"),
            (Tropa::CarrosGuerra, &["dispersa", "cuna", "compacta"], false, "compacta"),
        ] {
            assert_eq!(suyas(tropa, false), sin, "{}", tropa.nombre());
            assert_eq!(suyas(tropa, true), [sin, if con_muro { &["muro_escudos"] } else { &[] }].concat(), "{}", tropa.nombre());
            assert_eq!(f.id(f.vigente(tropa, f.por_id("testudo").unwrap())), primera, "{}", tropa.nombre());
        }
        assert!(TROPAS.iter().all(|&t| ["columna", "testudo"].iter().all(|x| !f.de_tropa(t).contains(&f.por_id(x).unwrap()))), "ya no son de ninguna");
    }
}

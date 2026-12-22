#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Recurso {
    Madera,
    Piedra,
    Trigo,
    Cobre,
    Estano,
    Oro,
    Piel,
    Hierro,
    LingoteCobre,
    LingoteEstano,
    LingoteBronce,
    LingoteHierro,
    Cuero,
    CueroCurtido,
    CueroCalidad,
    ArmaMadera,
    ArmaCobre,
    ArmaBronce,
    ArmaBronceCalidad,
    ArmaHierro,
    ArmaHierroCalidad,
    ArmaduraBasica,
    ArmaduraIntermedia,
    ArmaduraBronce,
    ArmaduraBronceCalidad,
    CarroGuerra,
    ChatarraCobre,
    ChatarraBronce,
    ChatarraHierro,
    Harina,
    Pan,
    Carne,
    Leche,
    Queso,
    Uva,
    Aceituna,
    Vino,
    Aceite,
    Cebada,
    Cerveza,
    Sesamo,
    AceiteSesamo,
    Alumbre,
    CobreArsenical,
    CasiteritaPura,
    HierroMeteorico,
    PielDeToro,
}

use Recurso::*;

pub const N: usize = 47;

pub const TODOS: [Recurso; N] = [
    Madera, Piedra, Trigo, Cobre, Estano, Oro, Piel, Hierro, LingoteCobre, LingoteEstano, LingoteBronce, LingoteHierro, Cuero, CueroCurtido,
    CueroCalidad, ArmaMadera, ArmaCobre, ArmaBronce, ArmaBronceCalidad, ArmaHierro, ArmaHierroCalidad, ArmaduraBasica, ArmaduraIntermedia,
    ArmaduraBronce, ArmaduraBronceCalidad, CarroGuerra, ChatarraCobre, ChatarraBronce, ChatarraHierro, Harina, Pan, Carne, Leche, Queso, Uva, Aceituna,
    Vino, Aceite, Cebada, Cerveza, Sesamo, AceiteSesamo, Alumbre, CobreArsenical, CasiteritaPura, HierroMeteorico, PielDeToro,
];

const NOMBRES: [&str; N] = [
    "madera", "piedra", "trigo", "cobre", "estano", "oro", "piel", "hierro", "lingoteCobre", "lingoteEstano", "lingoteBronce", "lingoteHierro",
    "cuero", "cueroCurtido", "cueroCalidad", "armaMadera", "armaCobre", "armaBronce", "armaBronceCalidad", "armaHierro", "armaHierroCalidad",
    "armaduraBasica", "armaduraIntermedia", "armaduraBronce", "armaduraBronceCalidad", "carroGuerra", "chatarraCobre", "chatarraBronce", "chatarraHierro",
    "harina", "pan", "carne", "leche", "queso", "uva", "aceituna", "vino", "aceite", "cebada", "cerveza", "sesamo",
    "aceiteSesamo", "alumbre", "cobreArsenical", "casiteritaPura", "hierroMeteorico", "pielDeToro",
];

impl Recurso {
    pub const fn indice(self) -> usize {
        self as usize
    }

    pub fn nombre(self) -> &'static str {
        NOMBRES[self.indice()]
    }

    pub fn desde_nombre(n: &str) -> Option<Recurso> {
        NOMBRES.iter().position(|x| *x == n).map(|i| TODOS[i])
    }
}

pub type Costo = Vec<(Recurso, base::Mil)>;

pub fn sumar(carga: &mut std::collections::BTreeMap<Recurso, base::Mil>, r: Recurso, n: base::Mil) {
    if n > 0 {
        *carga.entry(r).or_insert(0) += n;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_e_indices_son_coherentes() {
        for (i, r) in TODOS.iter().enumerate() {
            assert_eq!(r.indice(), i);
            assert_eq!(Recurso::desde_nombre(r.nombre()), Some(*r));
        }
        assert_eq!(Recurso::desde_nombre("oro"), Some(Recurso::Oro));
        assert_eq!(Recurso::desde_nombre("mithril"), None);
    }
}

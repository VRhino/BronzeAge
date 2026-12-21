//! Los 47 tipos de recurso de un almacén (`RECURSOS_TIPO`, Economia_Construccion §2): los 29 de siempre, los nueve de la comida de la tanda 69
//! (harina, pan, carne, leche, queso, uva, aceituna, vino y aceite, 2026-11-08), los tres de las zonas húmedas (cebada, cerveza y sésamo,
//! 2026-11-09), el aceite de sésamo (Economia_Construccion §2, 2026-11-12) y los cinco materiales raros (Economia_Construccion §5.2).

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
    // Al final (la foto guarda el recurso por su posición): la comida de la tanda 69.
    Harina,
    Pan,
    Carne,
    Leche,
    Queso,
    Uva,
    Aceituna,
    Vino,
    /// El aceite de oliva («Aceite de oliva»; el id sigue siendo `aceite`, Economia_Construccion §2).
    Aceite,
    // Los cultivos de las zonas húmedas (2026-11-09).
    Cebada,
    Cerveza,
    Sesamo,
    /// El aceite de sésamo, el recurso 42 (Economia_Construccion §2): el de la receta de sésamo de la Prensa.
    AceiteSesamo,
    // Los materiales raros de los extractores (Economia_Construccion §5.2).
    Alumbre,
    CobreArsenical,
    CasiteritaPura,
    HierroMeteorico,
    PielDeToro,
}

use Recurso::*;

/// Cuántos recursos hay: el tamaño de todo lo que guarda una cantidad por recurso.
pub const N: usize = 47;

/// Todos los recursos, en el orden del enum (el índice de `Recurso as usize`).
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

    /// Nombre de los datos de Mechanics (`"lingoteCobre"`).
    pub fn nombre(self) -> &'static str {
        NOMBRES[self.indice()]
    }

    pub fn desde_nombre(n: &str) -> Option<Recurso> {
        NOMBRES.iter().position(|x| *x == n).map(|i| TODOS[i])
    }
}

/// Lo que cuesta algo: recurso y cantidad en milésimas.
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

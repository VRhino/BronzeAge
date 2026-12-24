#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    Gobernador,
    Tesorero,
    General,
    MaestroObras,
    MaestroCaravanas,
}

impl Cargo {
    pub fn clave(self) -> &'static str {
        match self {
            Cargo::Gobernador => "gobernador",
            Cargo::Tesorero => "tesorero",
            Cargo::General => "general",
            Cargo::MaestroObras => "maestroObras",
            Cargo::MaestroCaravanas => "maestroCaravanas",
        }
    }

    pub fn desde_clave(clave: &str) -> Option<Cargo> {
        [Cargo::Gobernador, Cargo::Tesorero, Cargo::General, Cargo::MaestroObras, Cargo::MaestroCaravanas].into_iter().find(|c| c.clave() == clave)
    }
}

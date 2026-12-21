use crate::liga::Liga;
use crate::tipos::FaccionId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TituloId {
    FaccionMasGrande,
    MayorPoderEconomico,
    MayorEjercito,
    GranRey,
    MecenasAedas,
}

impl TituloId {
    pub const TODOS: [TituloId; 5] = [TituloId::FaccionMasGrande, TituloId::MayorPoderEconomico, TituloId::MayorEjercito, TituloId::GranRey, TituloId::MecenasAedas];

    pub fn indice(self) -> u64 {
        TituloId::TODOS.iter().position(|&t| t == self).expect("está") as u64
    }

    pub fn de_indice(i: u64) -> Option<TituloId> {
        TituloId::TODOS.get(i as usize).copied()
    }

    pub fn clave(self) -> &'static str {
        match self {
            TituloId::FaccionMasGrande => "faccionMasGrande",
            TituloId::MayorPoderEconomico => "mayorPoderEconomico",
            TituloId::MayorEjercito => "mayorEjercito",
            TituloId::GranRey => "granRey",
            TituloId::MecenasAedas => "mecenasAedas",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            TituloId::FaccionMasGrande => "Facción más grande",
            TituloId::MayorPoderEconomico => "Mayor poder económico",
            TituloId::MayorEjercito => "Ejército más grande",
            TituloId::GranRey => "Gran Rey",
            TituloId::MecenasAedas => "Mecenas de los Aedas",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Titulo {
    pub id: TituloId,
    pub poseedor: FaccionId,
    pub valor: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Medida {
    pub faccion: FaccionId,
    pub plazas: u32,
    pub poblacion: i64,
    pub oro: i64,
    pub soldados: i64,
    pub mecenas: i64,
}

pub fn calcular(medidas: &[Medida], ligas: &[Liga], anteriores: &[Titulo], margen: i64) -> Vec<Titulo> {
    let mejor = |clave: &dyn Fn(&Medida) -> (i64, i64)| medidas.iter().rev().max_by_key(|m| clave(m)).copied();
    let supera = |a: i64, p: i64| a as i128 * 1_000_000 > p as i128 * (1_000_000 + margen as i128);
    let con_margen = |id: TituloId, clave: &dyn Fn(&Medida) -> (i64, i64)| -> Option<Medida> {
        let m = mejor(clave)?;
        let Some(p) = anteriores.iter().find(|t| t.id == id).and_then(|t| medidas.iter().find(|x| x.faccion == t.poseedor)) else { return Some(m) };
        let ((a1, a2), (p1, p2)) = (clave(&m), clave(p));
        Some(if p.faccion == m.faccion || supera(a1, p1) || (a1 == p1 && supera(a2, p2)) { m } else { *p })
    };
    let Some(grande) = con_margen(TituloId::FaccionMasGrande, &|m| (m.plazas as i64, m.poblacion)) else { return vec![] };
    let rica = con_margen(TituloId::MayorPoderEconomico, &|m| (m.oro, 0)).expect("hay Facciones");
    let ejercito = con_margen(TituloId::MayorEjercito, &|m| (m.soldados, 0)).expect("hay Facciones");
    let mecenas = con_margen(TituloId::MecenasAedas, &|m| (m.mecenas, 0)).expect("hay Facciones");
    let mut t = vec![
        Titulo { id: TituloId::FaccionMasGrande, poseedor: grande.faccion, valor: grande.plazas as i64 },
        Titulo { id: TituloId::MayorPoderEconomico, poseedor: rica.faccion, valor: rica.oro },
        Titulo { id: TituloId::MayorEjercito, poseedor: ejercito.faccion, valor: ejercito.soldados },
    ];
    if let Some(g) = ligas.iter().find_map(|l| l.gran_rey) {
        t.push(Titulo { id: TituloId::GranRey, poseedor: g, valor: 1 });
    }
    if mecenas.mecenas > 0 {
        t.push(Titulo { id: TituloId::MecenasAedas, poseedor: mecenas.faccion, valor: mecenas.mecenas });
    }
    t
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cambio {
    Nace { titulo: TituloId, faccion: FaccionId, valor: i64 },
    CambiaManos { titulo: TituloId, previo: FaccionId, actual: FaccionId },
}

pub fn narrar(anteriores: &[Titulo], actuales: &[Titulo]) -> Vec<Cambio> {
    actuales
        .iter()
        .filter_map(|a| match anteriores.iter().find(|p| p.id == a.id) {
            None => Some(Cambio::Nace { titulo: a.id, faccion: a.poseedor, valor: a.valor }),
            Some(p) if p.poseedor != a.poseedor => Some(Cambio::CambiaManos { titulo: a.id, previo: p.poseedor, actual: a.poseedor }),
            Some(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const GRANDE: Titulo = Titulo { id: TituloId::FaccionMasGrande, poseedor: 1, valor: 3 };

    #[test]
    fn un_titulo_nuevo_nace() {
        assert_eq!(narrar(&[], &[GRANDE]), vec![Cambio::Nace { titulo: TituloId::FaccionMasGrande, faccion: 1, valor: 3 }]);
    }

    #[test]
    fn un_titulo_que_cambia_de_poseedor_cambia_de_manos() {
        let ahora = Titulo { poseedor: 2, valor: 5, ..GRANDE };
        assert_eq!(narrar(&[GRANDE], &[ahora]), vec![Cambio::CambiaManos { titulo: TituloId::FaccionMasGrande, previo: 1, actual: 2 }]);
    }

    #[test]
    fn el_mismo_poseedor_no_canta_nada_y_desaparecer_tampoco() {
        assert!(narrar(&[GRANDE], &[Titulo { valor: 4, ..GRANDE }]).is_empty());
        assert!(narrar(&[GRANDE], &[]).is_empty());
    }

    #[test]
    fn calcula_los_titulos_y_desempata_el_orden_de_las_facciones() {
        let m = [
            Medida { faccion: 1, plazas: 2, poblacion: 10, oro: 5, soldados: 7, mecenas: 0 },
            Medida { faccion: 2, plazas: 2, poblacion: 30, oro: 5, soldados: 9, mecenas: 0 },
        ];
        let liga = Liga { miembros: vec![1, 2], tiene_vasallaje: true, gran_rey: Some(2) };
        let t = calcular(&m, &[liga], &[], 50_000);
        assert_eq!(
            t,
            vec![
                Titulo { id: TituloId::FaccionMasGrande, poseedor: 2, valor: 2 },
                Titulo { id: TituloId::MayorPoderEconomico, poseedor: 1, valor: 5 },
                Titulo { id: TituloId::MayorEjercito, poseedor: 2, valor: 9 },
                Titulo { id: TituloId::GranRey, poseedor: 2, valor: 1 },
            ],
            "a igual oro, la primera; sin épicas no hay Mecenas"
        );
        assert!(calcular(&[], &[], &[], 50_000).is_empty());
        assert_eq!(calcular(&[Medida { faccion: 3, mecenas: 12, ..Default::default() }], &[], &[], 50_000).last().unwrap().id, TituloId::MecenasAedas);
    }
    #[test]
    fn la_aspirante_tiene_que_superar_a_la_poseedora_en_un_cinco_por_ciento() {
        let medida = |faccion, plazas, poblacion, soldados| Medida { faccion, plazas, poblacion, soldados, ..Default::default() };
        let antes = calcular(&[medida(1, 20, 100, 100), medida(2, 10, 50, 50)], &[], &[], 50_000);
        let poseedor = |t: &[Titulo], id| t.iter().find(|x| x.id == id).map(|x| (x.poseedor, x.valor));
        assert_eq!(poseedor(&antes, TituloId::MayorEjercito), Some((1, 100)));
        let ahora = calcular(&[medida(1, 20, 100, 100), medida(2, 21, 50, 105)], &[], &antes, 50_000);
        assert_eq!(poseedor(&ahora, TituloId::MayorEjercito), Some((1, 100)));
        assert_eq!(poseedor(&ahora, TituloId::FaccionMasGrande), Some((1, 20)), "21 asentamientos no superan a 20 en un 5 %");
        let ahora = calcular(&[medida(1, 20, 100, 100), medida(2, 22, 50, 106)], &[], &antes, 50_000);
        assert_eq!(poseedor(&ahora, TituloId::MayorEjercito), Some((2, 106)));
        assert_eq!(poseedor(&ahora, TituloId::FaccionMasGrande), Some((2, 22)), "22 sí");
        let igual = |poblacion| calcular(&[medida(1, 20, 100, 0), medida(2, 20, poblacion, 0)], &[], &antes, 50_000);
        assert_eq!(poseedor(&igual(105), TituloId::FaccionMasGrande), Some((1, 20)));
        assert_eq!(poseedor(&igual(106), TituloId::FaccionMasGrande), Some((2, 20)));
        assert_eq!(poseedor(&calcular(&[medida(1, 20, 100, 100), medida(2, 21, 50, 101)], &[], &antes, 0), TituloId::MayorEjercito), Some((2, 101)));
        assert_eq!(poseedor(&calcular(&[medida(2, 10, 50, 50), medida(3, 10, 50, 51)], &[], &antes, 50_000), TituloId::MayorEjercito), Some((3, 51)));
    }
}

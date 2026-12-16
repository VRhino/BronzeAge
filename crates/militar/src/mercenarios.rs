//! La tropa en un campamento de mercenarios (Campamentos_Mercenarios §4-§6, Doc 5.8 y 1.9b): reclutar con oro y población del campamento.
//! La planta, el mercado y el almacén personal son de otros módulos y sistemas.

use crate::catalogo::{DefTropa, Tropa};
use crate::datos::Reglas;
use crate::escuadra::{Contenedor, Escuadra};
use crate::heroe::Heroe;
use crate::liderazgo;
use crate::tipos::{CampamentoId, ColumnaId, EscuadraId};
use asentamiento::datos::UNO;
use asentamiento::Tipo;
use base::{Instante, Mil, MS_POR_MINUTO};

const MS_POR_HORA: i64 = 60 * MS_POR_MINUTO;
/// El escalón de las levas (leñadores, granjeros y mineros): el campamento las ofrece siempre y las cobra a `oroPorSoldadoDeLeva`.
pub const ESCALON_LEVA: u8 = 1;

/// Los reclutas de un campamento: se guardan como valor e instante y la cantidad de ahora se calcula al mirar (no se escribe por minuto).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reclutas {
    /// Reclutas en `en`, en milésimas.
    pub poblacion: Mil,
    pub en: Instante,
}

impl Reclutas {
    /// Un campamento nace lleno hasta `tope`.
    pub fn llenos(tope: Mil, ahora: Instante) -> Self {
        Self { poblacion: tope, en: ahora }
    }

    /// Reclutas disponibles en `t`, en milésimas: `min(tope, poblacion + horas(t − en) × poblacionPorHora)`.
    pub fn actual(&self, r: &Reglas, tope: Mil, t: Instante) -> Mil {
        let crece = (t - self.en).max(0) as i128 * (r.mercenarios.poblacion_por_hora * 1_000) as i128 / MS_POR_HORA as i128;
        (self.poblacion as i128 + crece).min(tope as i128) as Mil
    }
}

/// El tope de reclutas: viviendas × `poblacionPorVivienda` más `poblacionPorHeroe` por cada héroe que reside en el campamento, en milésimas.
pub fn tope(r: &Reglas, viviendas: usize, residentes: usize) -> Mil {
    (viviendas as i64 * r.mercenarios.poblacion_por_vivienda + residentes as i64 * r.mercenarios.poblacion_por_heroe) * 1_000
}

/// Las tropas que un campamento ofrece (`tropasDelCampamento`): su edificio existe en él (Barracón, Galería de tiro o Caballerizas) o es una
/// leva (`ESCALON_LEVA`, del Centro Urbano, que el campamento no tiene), su nivel entra en `nivelEdificios` y su tecnología está desbloqueada
/// en el campamento (`tecnologia`, del sistema 6).
pub fn tropas_del_campamento(r: &Reglas, edificios: &[Tipo], tecnologia: &dyn Fn(&str) -> bool) -> Vec<Tropa> {
    r.tropas
        .iter()
        .filter(|d| (d.escalon == ESCALON_LEVA || edificios.contains(&d.edificio)) && d.nivel_requerido <= r.mercenarios.nivel_edificios && tecnologia(&d.tecnologia))
        .map(|d| d.tropa)
        .collect()
}

/// Lo que cobra el campamento por reclutar `cantidad` soldados, en oro y en milésimas (siempre unidades enteras de oro). Una leva (`ESCALON_LEVA`)
/// cuesta `oroPorSoldadoDeLeva` por soldado, sin recargo ni descuento; el resto:
/// `base = oroDelEscalón + caballos × oroPorCaballo + unidadesDeEquipo × valorEquipoEnOro`, `× recargo × factorReputación`, y
/// `× descuentoSinAsentamientos` si la Facción no tiene ninguno; el total se redondea hacia arriba. El campamento **cobra todo en oro**: no
/// recibe equipo fabricado. Un héroe sin Facción no tiene recargo por reputación ni descuento (`UNO`, `false`).
pub fn precio(r: &Reglas, def: &DefTropa, cantidad: i64, factor_reputacion: i64, sin_asentamientos: bool) -> Mil {
    if def.escalon == ESCALON_LEVA {
        return r.mercenarios.oro_por_soldado_de_leva * cantidad;
    }
    let equipo: Mil = def.costo_equipo.iter().map(|&(_, n)| n).sum::<Mil>() * r.mercenarios.valor_equipo_en_oro / 1_000;
    let base = r.reclutamiento.oro_por_escalon[def.escalon as usize - 1] + def.caballos * r.reclutamiento.oro_por_caballo + equipo;
    let descuento = if sin_asentamientos { r.mercenarios.descuento_sin_asentamientos } else { UNO };
    let numerador = base as i128 * r.mercenarios.recargo as i128 * factor_reputacion as i128 * descuento as i128 * cantidad as i128;
    let denominador = 1_000 * UNO as i128 * UNO as i128 * UNO as i128;
    ((numerador + denominador - 1) / denominador) as Mil * 1_000
}

/// Lo que cuesta un soldado de `def` antes de redondear (milésimas de oro, truncado): el `base × recargo × factorReputación × descuento` de [`precio`], que cobra
/// `⌈precio_por_soldado × cantidad / 1.000⌉` unidades de oro. Lo enseña el campamento a su residente (2026-10-27).
pub fn precio_por_soldado(r: &Reglas, def: &DefTropa, factor_reputacion: i64, sin_asentamientos: bool) -> Mil {
    if def.escalon == ESCALON_LEVA {
        return r.mercenarios.oro_por_soldado_de_leva;
    }
    let equipo: Mil = def.costo_equipo.iter().map(|&(_, n)| n).sum::<Mil>() * r.mercenarios.valor_equipo_en_oro / 1_000;
    let base = r.reclutamiento.oro_por_escalon[def.escalon as usize - 1] + def.caballos * r.reclutamiento.oro_por_caballo + equipo;
    let descuento = if sin_asentamientos { r.mercenarios.descuento_sin_asentamientos } else { UNO };
    (base as i128 * r.mercenarios.recargo as i128 * factor_reputacion as i128 * descuento as i128 / (UNO as i128 * UNO as i128 * UNO as i128)) as Mil
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorMercenarios {
    /// Solo se recluta en el campamento donde se reside.
    NoResides,
    /// Hay que estar en él: dentro o con la columna a la puerta.
    Lejos,
    /// El campamento no ofrece esa tropa.
    NoDisponible,
    /// Ya tienes una escuadra de esa tropa y no está aquí (campamento, o columna a la puerta): solo se repone donde está.
    YaLaTienesFuera(Contenedor),
    AlTope,
    /// El campamento no tiene tantos reclutas.
    SinReclutas { hacen_falta: i64, hay: i64 },
    SinOro,
    /// La escuadra que se repondría está reservada para una batalla (como al reponer en una plaza).
    Reservada,
}

pub struct Campamento<'a> {
    pub id: CampamentoId,
    /// El tope de reclutas de ahora (`tope`).
    pub tope: Mil,
    pub reclutas: &'a mut Reclutas,
    /// Qué ofrece (`tropas_del_campamento`).
    pub ofrece: &'a [Tropa],
}

pub struct Pedido<'a> {
    pub heroe: &'a mut Heroe,
    pub tropa: Tropa,
    /// Reside en este campamento.
    pub reside: bool,
    /// Está en él: dentro, o con la columna a la puerta.
    pub esta_en_el_campamento: bool,
    /// A cuánto de la puerta del campamento está una columna.
    pub distancia_de_columna: &'a dyn Fn(ColumnaId) -> Option<Mil>,
    /// Oro con el que paga (su almacén personal, o el carro de su columna a la puerta).
    pub oro_disponible: Mil,
    pub factor_reputacion: i64,
    pub sin_asentamientos: bool,
    /// La columna a la puerta de la que es Líder, si la hay: una escuadra nueva que le cabe en el Liderazgo nace directamente en ella.
    pub columna_del_lider: Option<ColumnaId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reclutado {
    pub escuadra: EscuadraId,
    pub cantidad: i64,
    /// Oro cobrado, en milésimas (enteras).
    pub oro: Mil,
    /// La columna a la que se unió la escuadra nueva (para que quien llama la añada a sus ids).
    pub se_une: Option<ColumnaId>,
}

/// `reclutarEnCampamento`. Cuesta **solo oro** y reclutas del campamento: sin equipo fabricado, sin reserva de trigo y sin población de plaza.
/// Una escuadra por tropa en toda la partida: si ya la tiene, repone hasta el tope y solo cobra lo que falta. La escuadra nueva nace en el
/// campamento, salvo que su héroe sea el Líder de una columna a la puerta y le quepa en el Liderazgo contando lo que ya lleva fuera del
/// campamento: entonces se une a la columna, para no obligarle a entrar y volver a salir. Reponer no mueve la escuadra.
pub fn reclutar(r: &Reglas, campamento: Campamento, pedido: Pedido, nuevo_id: impl FnOnce() -> EscuadraId, ahora: Instante) -> Result<Reclutado, ErrorMercenarios> {
    let Pedido { heroe, tropa, reside, esta_en_el_campamento, distancia_de_columna, oro_disponible, factor_reputacion, sin_asentamientos, columna_del_lider } = pedido;
    if !reside {
        return Err(ErrorMercenarios::NoResides);
    }
    if !esta_en_el_campamento {
        return Err(ErrorMercenarios::Lejos);
    }
    if !campamento.ofrece.contains(&tropa) {
        return Err(ErrorMercenarios::NoDisponible);
    }
    let def = r.tropas.tropa(tropa);
    let existente = heroe.escuadra_de(tropa);
    if let Some(e) = existente {
        // Como en una plaza (`reclutamiento.rs`): lo reservado para una batalla no se repone (revisión del motor, 2026-11-29).
        if e.reserva_batalla.is_some() {
            return Err(ErrorMercenarios::Reservada);
        }
        let aqui = match e.contenedor {
            Contenedor::Campamento => true,
            Contenedor::Ejercito(c) => distancia_de_columna(c).is_some_and(|d| d <= r.movimiento.radio_puerta),
            Contenedor::Escolta(_) | Contenedor::Fuera | Contenedor::Avanzada(_) | Contenedor::Pueblo(_) | Contenedor::Plaza(_) => false,
        };
        if !aqui {
            return Err(ErrorMercenarios::YaLaTienesFuera(e.contenedor));
        }
    }
    let cantidad = def.unidades - existente.map_or(0, |e| e.cantidad);
    if cantidad <= 0 {
        return Err(ErrorMercenarios::AlTope);
    }
    let hay = campamento.reclutas.actual(r, campamento.tope, ahora);
    if hay < cantidad * 1_000 {
        return Err(ErrorMercenarios::SinReclutas { hacen_falta: cantidad, hay: hay / 1_000 });
    }
    let oro = precio(r, def, cantidad, factor_reputacion, sin_asentamientos);
    if oro_disponible < oro {
        return Err(ErrorMercenarios::SinOro);
    }

    *campamento.reclutas = Reclutas { poblacion: hay - cantidad * 1_000, en: ahora };
    if let Some(e) = heroe.escuadras.iter_mut().find(|e| e.tropa == tropa) {
        e.cantidad += cantidad;
        return Ok(Reclutado { escuadra: e.id, cantidad, oro, se_une: None });
    }
    let id = nuevo_id();
    let mut nueva = Escuadra::nueva(r, id, heroe.id, tropa, cantidad, None, ahora);
    let fuera = heroe.escuadras.iter().filter(|e| matches!(e.contenedor, Contenedor::Ejercito(_)));
    let se_une = columna_del_lider.filter(|_| liderazgo::puede_llevar(r, heroe.liderazgo_base, fuera.chain(std::iter::once(&nueva))));
    if let Some(c) = se_une {
        nueva.contenedor = Contenedor::Ejercito(c);
    }
    heroe.escuadras.push(nueva);
    Ok(Reclutado { escuadra: id, cantidad, oro, se_une })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::heroe::{Controlador, Residencia};

    fn r() -> Reglas {
        Reglas::cargar()
    }

    fn heroe() -> Heroe {
        let mut h = Heroe::nuevo(&r(), 1, Controlador::Humano, 3, 1, "espada_escudo_mediano").expect("una clase del catálogo");
        h.residencia = Some(Residencia::Campamento(3));
        h
    }

    const TODOS_LOS_EDIFICIOS: [Tipo; 3] = [Tipo::Barracon, Tipo::GaleriaDeTiro, Tipo::Caballerizas];

    fn ofrece(r: &Reglas) -> Vec<Tropa> {
        tropas_del_campamento(r, &TODOS_LOS_EDIFICIOS, &|_| true)
    }

    struct Mundo {
        h: Heroe,
        reclutas: Reclutas,
        ofrece: Vec<Tropa>,
        oro: Mil,
        columna: Option<ColumnaId>,
        columnas: Vec<(ColumnaId, Mil)>,
        reside: bool,
        esta: bool,
    }

    fn mundo() -> Mundo {
        let r = r();
        Mundo { h: heroe(), reclutas: Reclutas::llenos(tope(&r, 10, 0), 0), ofrece: ofrece(&r), oro: 100_000_000, columna: None, columnas: vec![], reside: true, esta: true }
    }

    fn recluta(m: &mut Mundo, tropa: Tropa, ahora: Instante) -> Result<Reclutado, ErrorMercenarios> {
        let r = r();
        let cs = m.columnas.clone();
        let busca = move |c: ColumnaId| cs.iter().find(|(k, _)| *k == c).map(|x| x.1);
        let camp = Campamento { id: 3, tope: tope(&r, 10, 0), reclutas: &mut m.reclutas, ofrece: &m.ofrece };
        let pedido = Pedido {
            heroe: &mut m.h,
            tropa,
            reside: m.reside,
            esta_en_el_campamento: m.esta,
            distancia_de_columna: &busca,
            oro_disponible: m.oro,
            factor_reputacion: UNO,
            sin_asentamientos: false,
            columna_del_lider: m.columna,
        };
        reclutar(&r, camp, pedido, || 50, ahora)
    }

    // ───────────── reclutas del campamento ─────────────

    #[test]
    fn nace_lleno_cien_con_diez_viviendas_y_recupera_treinta_por_hora() {
        let r = r();
        let t = tope(&r, 10, 0);
        assert_eq!(Reclutas::llenos(t, 0).actual(&r, t, 0), 100_000);
        let gastado = Reclutas { poblacion: 20_000, en: 0 };
        assert_eq!(gastado.actual(&r, t, 0), 20_000);
        assert_eq!(gastado.actual(&r, t, MS_POR_HORA / 2), 35_000, "15 recuperados en media hora");
        assert_eq!(gastado.actual(&r, t, 2 * MS_POR_HORA), 80_000);
        assert_eq!(gastado.actual(&r, t, 100 * MS_POR_HORA), 100_000, "no pasa del tope");
        assert_eq!(gastado.actual(&r, tope(&r, 5, 0), 100 * MS_POR_HORA), 50_000, "el tope son las viviendas × 10");
        assert_eq!(gastado.actual(&r, t, -MS_POR_HORA), 20_000, "el tiempo no es negativo");
    }

    #[test]
    fn el_tope_suma_treinta_por_heroe_residente() {
        let r = r();
        assert_eq!(tope(&r, 16, 0), 160_000);
        assert_eq!(tope(&r, 16, 1), 190_000);
        assert_eq!(tope(&r, 16, 4), 280_000);
    }

    #[test]
    fn el_campamento_ofrece_las_tropas_de_sus_edificios_militares_y_las_levas_pero_no_la_milicia() {
        let r = r();
        let todas = ofrece(&r);
        assert!(!todas.contains(&Tropa::MiliciaLanceros), "la milicia la da la misión, no se recluta aquí");
        assert!(todas.contains(&Tropa::Lenadores) && todas.contains(&Tropa::Granjeros) && todas.contains(&Tropa::Mineros), "las tres levas de escalón 1");
        assert!(todas.contains(&Tropa::Arqueros) && todas.contains(&Tropa::ArquerosCompuesto) && todas.contains(&Tropa::CarrosGuerra));
        assert_eq!(todas.len(), 37 - 1, "las 33 tropas de Barracón, Galería y Caballerizas (nivel ≤ 3) y las tres levas");
        let solo_barracon = tropas_del_campamento(&r, &[Tipo::Barracon], &|_| true);
        assert!(solo_barracon.contains(&Tropa::Shardana) && !solo_barracon.contains(&Tropa::Arqueros) && solo_barracon.contains(&Tropa::Mineros));
        let sin_hierro = tropas_del_campamento(&r, &TODOS_LOS_EDIFICIOS, &|t| t != "forja_hierro_temprana" && t != "equitacion_militar");
        assert!(!sin_hierro.contains(&Tropa::GuerrerosFilisteos) && !sin_hierro.contains(&Tropa::JinetesAsirios), "la tecnología tiene que estar desbloqueada en el campamento");
        assert!(sin_hierro.contains(&Tropa::Arqueros));
    }

    // ───────────── el precio ─────────────

    #[test]
    fn el_precio_es_oro_escalon_mas_caballos_mas_equipo_a_ocho_por_recargo() {
        let r = r();
        // Lanceros de mimbre: escalón 2 (2) + 1 arma de madera × 8 = 10; × 1,5 = 15 por soldado; 25 soldados.
        assert_eq!(precio(&r, r.tropas.tropa(Tropa::LancerosMimbre), 25, UNO, false), 375_000);
        // Carros de guerra: escalón 4 (7) + 2 caballos × 5 + (1 carro + 1 arma) × 8 = 33; × 1,5 = 49,5; 15 soldados = 742,5 → 743.
        assert_eq!(precio(&r, r.tropas.tropa(Tropa::CarrosGuerra), 15, UNO, false), 743_000);
    }

    #[test]
    fn una_leva_cuesta_un_oro_por_soldado_sin_recargo_ni_descuento() {
        let r = r();
        for t in [Tropa::Lenadores, Tropa::Granjeros, Tropa::Mineros] {
            let d = r.tropas.tropa(t);
            assert_eq!(precio(&r, d, 30, UNO, false), 30_000, "{t:?}");
            assert_eq!(precio(&r, d, 30, 1_500_000, true), 30_000, "ni la reputación ni la Facción sin plazas la tocan");
            assert_eq!(precio_por_soldado(&r, d, 1_500_000, true), 1_000);
        }
    }

    #[test]
    fn el_precio_por_soldado_por_las_unidades_redondeado_es_el_precio() {
        let r = r();
        for d in r.tropas.iter() {
            for (f, sin) in [(UNO, false), (UNO * 3 / 2, false), (UNO, true)] {
                let por = precio_por_soldado(&r, d, f, sin);
                for n in [1, 7, d.unidades] {
                    assert!((precio(&r, d, n, f, sin) - por * n).abs() < 1_000 + n, "{:?} × {n}", d.tropa);
                }
            }
        }
    }

    #[test]
    fn la_mala_reputacion_recarga_y_la_faccion_sin_asentamientos_tiene_descuento() {
        let r = r();
        let d = r.tropas.tropa(Tropa::LancerosMimbre);
        assert_eq!(precio(&r, d, 25, 1_500_000, false), 563_000, "375 × 1,5 = 562,5 → 563");
        assert_eq!(precio(&r, d, 25, UNO, true), 225_000, "× 0,6");
        assert_eq!(precio(&r, d, 25, 1_500_000, true), 338_000, "375 × 1,5 × 0,6 = 337,5 → 338");
        assert_eq!(precio(&r, d, 0, UNO, false), 0);
    }

    #[test]
    fn el_precio_se_redondea_hacia_arriba_una_sola_vez_sobre_el_total() {
        let r = r();
        // Un soldado de lanceros de mimbre cuesta 15; de espadachines de cobre (esc. 2: 2 + (1 arma + 1 armadura) × 8 = 18 → 27).
        assert_eq!(precio(&r, r.tropas.tropa(Tropa::EspadachinesCobre), 1, UNO, false), 27_000);
        // Con 0,6: 16,2 por soldado → 16,2 × 3 = 48,6 → 49 (y no 3 × 17).
        assert_eq!(precio(&r, r.tropas.tropa(Tropa::EspadachinesCobre), 3, UNO, true), 49_000);
    }

    // ───────────── reclutar ─────────────

    #[test]
    fn recluta_cobra_el_oro_gasta_reclutas_y_deja_la_escuadra_nueva_en_el_campamento() {
        let mut m = mundo();
        let res = recluta(&mut m, Tropa::LancerosMimbre, 0).unwrap();
        assert_eq!(res, Reclutado { escuadra: 50, cantidad: 25, oro: 375_000, se_une: None });
        assert_eq!(m.reclutas, Reclutas { poblacion: 75_000, en: 0 });
        let e = m.h.escuadra(50).unwrap();
        assert_eq!((e.cantidad, e.contenedor, e.plaza_origen), (25, Contenedor::Campamento, None));
    }

    #[test]
    fn no_se_repone_una_escuadra_reservada_para_una_batalla() {
        let mut m = mundo();
        recluta(&mut m, Tropa::LancerosMimbre, 0).unwrap();
        let e = m.h.escuadra_mut(50).unwrap();
        e.cantidad = 15;
        e.reserva_batalla = Some(7);
        assert_eq!(recluta(&mut m, Tropa::LancerosMimbre, 0), Err(ErrorMercenarios::Reservada));
    }

    #[test]
    fn reponer_solo_cobra_lo_que_falta_y_no_mueve_la_escuadra() {
        let mut m = mundo();
        recluta(&mut m, Tropa::LancerosMimbre, 0).unwrap();
        m.h.escuadra_mut(50).unwrap().cantidad = 15;
        let res = recluta(&mut m, Tropa::LancerosMimbre, 0).unwrap();
        assert_eq!((res.cantidad, res.oro, res.se_une, res.escuadra), (10, 150_000, None, 50));
        assert_eq!(m.h.escuadra(50).unwrap().cantidad, 25);
        assert_eq!(recluta(&mut m, Tropa::LancerosMimbre, 0), Err(ErrorMercenarios::AlTope));
    }

    #[test]
    fn solo_se_recluta_donde_se_reside_y_estando_en_el() {
        let mut m = mundo();
        m.reside = false;
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0), Err(ErrorMercenarios::NoResides));
        m.reside = true;
        m.esta = false;
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0), Err(ErrorMercenarios::Lejos));
        m.esta = true;
        assert_eq!(recluta(&mut m, Tropa::MiliciaLanceros, 0), Err(ErrorMercenarios::NoDisponible), "la milicia no se recluta aquí");
    }

    #[test]
    fn reponer_una_leva_cuesta_un_oro_por_soldado_y_gasta_reclutas() {
        let r = r();
        let mut m = mundo();
        m.h.escuadras.push(Escuadra::nueva(&r, 7, 1, Tropa::Mineros, 10, None, 0));
        let res = recluta(&mut m, Tropa::Mineros, 0).unwrap();
        assert_eq!((res.escuadra, res.cantidad, res.oro), (7, 20, 20_000), "faltan 20 de 30: 20 de oro");
        assert_eq!(m.reclutas.poblacion, 100_000 - 20_000);
        assert_eq!(m.h.escuadra(7).unwrap().cantidad, 30);
    }

    #[test]
    fn no_hay_reclutas_ni_oro_no_se_recluta_y_no_se_toca_nada() {
        let mut m = mundo();
        m.reclutas = Reclutas { poblacion: 24_000, en: 0 };
        assert_eq!(recluta(&mut m, Tropa::LancerosMimbre, 0), Err(ErrorMercenarios::SinReclutas { hacen_falta: 25, hay: 24 }));
        assert_eq!(recluta(&mut m, Tropa::LancerosMimbre, MS_POR_HORA / 10), Ok(Reclutado { escuadra: 50, cantidad: 25, oro: 375_000, se_une: None }), "una hora después hay uno más: justo 25");
        let mut m = mundo();
        m.oro = 374_999;
        assert_eq!(recluta(&mut m, Tropa::LancerosMimbre, 0), Err(ErrorMercenarios::SinOro));
        assert_eq!((m.reclutas.poblacion, m.h.escuadras.len()), (100_000, 0));
    }

    #[test]
    fn una_escuadra_que_va_en_una_columna_solo_se_repone_con_la_columna_a_la_puerta() {
        let mut m = mundo();
        recluta(&mut m, Tropa::Arqueros, 0).unwrap();
        m.h.escuadra_mut(50).unwrap().cantidad = 10;
        m.h.escuadra_mut(50).unwrap().contenedor = Contenedor::Ejercito(8);
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0), Err(ErrorMercenarios::YaLaTienesFuera(Contenedor::Ejercito(8))));
        m.columnas = vec![(8, 999)];
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0).map(|x| x.cantidad), Ok(10));
        m.h.escuadra_mut(50).unwrap().cantidad = 1;
        m.h.escuadra_mut(50).unwrap().contenedor = Contenedor::Escolta(2);
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0), Err(ErrorMercenarios::YaLaTienesFuera(Contenedor::Escolta(2))), "en escolta, nunca");
    }

    #[test]
    fn la_escuadra_nueva_se_une_a_la_columna_del_lider_si_le_cabe_en_el_liderazgo() {
        let r = r();
        let mut m = mundo();
        m.columna = Some(8);
        m.h.liderazgo_base = r.liderazgo.tope;
        // Lleva fuera 3 pesadas (96) del Liderazgo de 100 (el del nivel 30): una veterana más (22) no cabe, una leva... tampoco (103); sin nada fuera cabe todo.
        for (i, t) in [Tropa::Shardana, Tropa::Espartiatas, Tropa::LancerosPesados].into_iter().enumerate() {
            let mut e = Escuadra::nueva(&r, 10 + i as u64, 1, t, 15, None, 0);
            e.contenedor = Contenedor::Ejercito(8);
            m.h.escuadras.push(e);
        }
        let res = recluta(&mut m, Tropa::Arqueros, 0).unwrap();
        assert_eq!(res.se_une, None, "96 + 22 > 100: nace en el campamento");
        assert_eq!(m.h.escuadra(50).unwrap().contenedor, Contenedor::Campamento);
        // Sin lo que llevaba fuera, cabe y nace ya en la columna.
        let mut m = mundo();
        m.columna = Some(8);
        m.h.liderazgo_base = r.liderazgo.tope;
        let res = recluta(&mut m, Tropa::Arqueros, 0).unwrap();
        assert_eq!(res.se_une, Some(8));
        assert_eq!(m.h.escuadra(50).unwrap().contenedor, Contenedor::Ejercito(8));
        // Una repuesta no se mueve aunque haya columna.
        m.h.escuadra_mut(50).unwrap().cantidad = 3;
        m.h.escuadra_mut(50).unwrap().contenedor = Contenedor::Campamento;
        assert_eq!(recluta(&mut m, Tropa::Arqueros, 0).map(|x| x.se_une), Ok(None));
        assert_eq!(m.h.escuadra(50).unwrap().contenedor, Contenedor::Campamento);
    }
}

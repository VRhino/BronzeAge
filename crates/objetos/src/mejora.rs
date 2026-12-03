//! La mejora del equipo de quien no lo compra ni lo forja con plano (el equipo propio de un mercenario, Mercenarios_Por_Contrato §3.7): en qué hueco va lo siguiente, qué pieza se le da y si
//! es mejor que la que lleva. Reglas puras: quien llama dice el tier que toca (por nivel y por Era), pone el generador y el id propio de la pieza, y se la pone.

use crate::datos::{Catalogo, Hueco, Tipo};
use crate::equipo::Equipo;
use crate::forja::forjar_pieza;
use crate::inventario::Pieza;
use base::Rng;

/// El tier de lo que lleva una pieza y lo que valen sus cifras (las de la pieza forjada, o las de catálogo): con qué se compara una con otra del mismo hueco y la misma clase.
fn valor(cat: &Catalogo, p: &Pieza) -> (u8, i64) {
    let ficha = &cat.objetos[&p.objeto];
    let total = match (&p.forjada, ficha.de_combate()) {
        (Some(f), _) => f.cifras.total(),
        (None, Some(c)) => c.cifras.total(),
        (None, None) => 0,
    };
    (ficha.tier.unwrap_or(0), total)
}

/// Los huecos de `equipo` del que va peor al que va mejor: por menor tier, luego por menor calidad (lo que valen sus cifras sobre las de catálogo de su objeto) y, si empatan, por el orden del equipo
/// ([`Hueco::TODOS`]). Un hueco vacío va peor que cualquiera.
pub fn huecos_por_peor(cat: &Catalogo, equipo: &Equipo) -> Vec<Hueco> {
    let rango = |h: Hueco| {
        let Some(p) = equipo.pieza_en(h) else { return (0, 0) };
        let (tier, total) = valor(cat, p);
        let base = cat.objetos[&p.objeto].de_combate().map_or(0, |c| c.cifras.total());
        (tier, if base > 0 { total * 1000 / base } else { 1000 })
    };
    let mut huecos = Hueco::TODOS.to_vec();
    huecos.sort_by_key(|&h| rango(h));
    huecos
}

/// El hueco de `equipo` que va peor: el primero de [`huecos_por_peor`].
pub fn peor_hueco(cat: &Catalogo, equipo: &Equipo) -> Hueco {
    huecos_por_peor(cat, equipo)[0]
}

/// La pieza que se le da a `equipo` para `hueco` con el tier `tier`: un arma de su clase o una armadura del peso de su juego de inicio, forjada con el id propio `id` y la calidad tirada con `rng`, o,
/// en la montura, la de catálogo de ese tier (no se forja). `None` si no hay nada que forjar: el tier I no tiene recetas, y el equipo con un arma que no es de ninguna clase no tiene a quién dar. No
/// mira si es mejor que la puesta ([`es_mejor`]).
pub fn candidata(cat: &Catalogo, equipo: &Equipo, hueco: Hueco, tier: u8, id: u64, rng: &mut Rng) -> Option<Pieza> {
    let clase_id = equipo.clase(cat).ok()?;
    let clase = &cat.clases[clase_id];
    let (objeto, _) = cat.objetos.iter().find(|(_, f)| {
        f.tier == Some(tier)
            && match (&f.tipo, hueco) {
                (Tipo::Arma { clase, .. }, Hueco::Arma) => clase == clase_id && f.de_combate().is_some_and(|c| c.forja.is_some()),
                (Tipo::Armadura { hueco: h, peso, combate }, _) => *h == hueco && *peso == clase.armadura_inicial && combate.forja.is_some(),
                (Tipo::Montura, Hueco::Montura) => true,
                _ => false,
            }
    })?;
    if hueco == Hueco::Montura {
        return Some(Pieza::del_catalogo(objeto));
    }
    forjar_pieza(cat, objeto, id, rng).ok().map(|(pieza, _)| pieza)
}

/// ¿Es `nueva` mejor que lo que lleva el hueco (`puesta`; `None`, vacío)? Más tier, o el mismo y más cifras. La montura de catálogo solo mejora de tier.
pub fn es_mejor(cat: &Catalogo, nueva: &Pieza, puesta: Option<&Pieza>) -> bool {
    puesta.is_none_or(|p| valor(cat, nueva) > valor(cat, p))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::inventario::Forjada;

    fn forjada(cat: &Catalogo, objeto: &str, calidad: i64) -> Pieza {
        let cifras = cat.objetos[objeto].de_combate().unwrap().cifras.por_calidad(calidad);
        Pieza { objeto: objeto.to_owned(), forjada: Some(Forjada { id: 1, cifras }) }
    }

    #[test]
    fn el_tier_maximo_de_una_era_es_el_ultimo_que_no_pide_una_mayor() {
        let f = Catalogo::default().forja;
        assert_eq!((1..=6).map(|e| f.tier_maximo(e)).collect::<Vec<_>>(), [2, 2, 3, 4, 5, 5], "el II no pide Era; del III al V, la suya");
        assert_eq!(f.tier_maximo(0), 2, "el II no pide Era");
    }

    #[test]
    fn el_peor_hueco_es_el_vacio_y_luego_el_de_menor_tier_calidad_y_orden() {
        let cat = Catalogo::default();
        let mut e = Equipo::inicial(&cat, "espada_escudo_mediano").unwrap();
        assert_eq!(peor_hueco(&cat, &e), Hueco::Casco, "el casco vacío va peor que todo");
        e.casco = Some(Pieza::del_catalogo("casco_media_recluta"));
        assert_eq!(peor_hueco(&cat, &e), Hueco::Arma, "todo de tier I: el primero del orden del equipo");
        e.arma = forjada(&cat, "espada_escudo_mediano_cobre", 100);
        e.torso = Some(forjada(&cat, "torso_media_cobre", 100));
        assert_eq!(peor_hueco(&cat, &e), Hueco::Casco, "los de tier I van peor que los de tier II");
        // Con todo de tier II, el de menor calidad.
        e.casco = Some(forjada(&cat, "casco_media_cobre", 100));
        e.guantes = Some(forjada(&cat, "guantes_media_cobre", 90));
        e.pantalones = Some(forjada(&cat, "pantalones_media_cobre", 100));
        e.botas = Some(forjada(&cat, "botas_media_cobre", 110));
        e.montura = Some(Pieza::del_catalogo("montura_estepa"));
        assert_eq!(peor_hueco(&cat, &e), Hueco::Guantes);
        e.guantes = Some(forjada(&cat, "guantes_media_cobre", 100));
        assert_eq!(peor_hueco(&cat, &e), Hueco::Arma, "con la misma calidad, el primero del orden");
        e.guantes = Some(forjada(&cat, "guantes_media_cobre", 90));
        e.botas = Some(forjada(&cat, "botas_media_cobre", 95));
        assert_eq!(huecos_por_peor(&cat, &e)[..3], [Hueco::Guantes, Hueco::Botas, Hueco::Arma], "de peor a mejor: por calidad y, a igual, por el orden del equipo");
    }

    #[test]
    fn la_candidata_es_de_su_clase_y_su_peso_y_del_tier_pedido_y_la_montura_no_se_forja() {
        let cat = Catalogo::default();
        let e = Equipo::inicial(&cat, "arco_lanza").unwrap();
        let mut rng = Rng::nuevo(7);
        let arma = candidata(&cat, &e, Hueco::Arma, 3, 40, &mut rng).unwrap();
        assert_eq!((arma.objeto.as_str(), arma.forjada.as_ref().map(|f| f.id)), ("arco_lanza_bronce", Some(40)));
        let casco = candidata(&cat, &e, Hueco::Casco, 2, 41, &mut rng).unwrap();
        assert_eq!(casco.objeto, "casco_ligera_cobre", "la clase del arco empieza con armadura ligera; de los dos metales del tier II, el primero");
        let (min, max) = cat.objetos["casco_ligera_cobre"].de_combate().unwrap().forja.as_ref().unwrap().calidad;
        let base = cat.objetos["casco_ligera_cobre"].de_combate().unwrap().cifras;
        assert!((min..=max).any(|q| base.por_calidad(q) == casco.forjada.as_ref().unwrap().cifras), "sus cifras son las de una calidad de la receta");
        let tiro = rng.clone();
        assert_eq!(candidata(&cat, &e, Hueco::Montura, 4, 42, &mut rng), Some(Pieza::del_catalogo("montura_tesalia")));
        assert_eq!(rng.por_debajo(1000), { let mut t = tiro; t.por_debajo(1000) }, "la montura no tira el generador");
        for (clase, peso) in [("lanza_escudo_redondo", "pesada"), ("hacha_dos_manos", "media"), ("dagas", "ligera")] {
            let torso = candidata(&cat, &Equipo::inicial(&cat, clase).unwrap(), Hueco::Torso, 5, 1, &mut rng).unwrap();
            assert_eq!(torso.objeto, format!("torso_{peso}_bronce_laminado"), "{clase}");
        }
        assert_eq!(candidata(&cat, &e, Hueco::Torso, 1, 1, &mut rng), None, "el tier I no tiene recetas");
        assert_eq!(candidata(&cat, &e, Hueco::Arma, 6, 1, &mut rng), None, "no hay tier VI");
    }

    #[test]
    fn solo_es_mejor_con_mas_tier_o_con_mas_cifras_en_el_mismo() {
        let cat = Catalogo::default();
        let inicio = Pieza::del_catalogo("torso_media_inicio");
        assert!(es_mejor(&cat, &forjada(&cat, "torso_media_cobre", 80), Some(&inicio)), "el tier II, aunque flojo, gana al I");
        assert!(es_mejor(&cat, &inicio, None), "a un hueco vacío, lo que sea");
        let (buena, mala) = (forjada(&cat, "torso_media_cobre", 110), forjada(&cat, "torso_media_cobre", 90));
        assert!(es_mejor(&cat, &buena, Some(&mala)) && !es_mejor(&cat, &mala, Some(&buena)) && !es_mejor(&cat, &buena, Some(&buena)));
        assert!(!es_mejor(&cat, &inicio, Some(&mala)), "nunca baja de tier");
        let tiro = Pieza::del_catalogo("montura_tiro");
        assert!(es_mejor(&cat, &Pieza::del_catalogo("montura_estepa"), Some(&tiro)) && !es_mejor(&cat, &tiro, Some(&tiro)));
    }
}

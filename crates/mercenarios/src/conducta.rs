use crate::tipos::{Objetivo, TipoOrden};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aptitud {
    pub heroe: u64,
    pub nivel: u32,
    pub tropa: i64,
    pub renombre: u32,
}

pub fn faltan(ofrecidos: usize, minimo: usize) -> usize {
    minimo.saturating_sub(ofrecidos)
}

pub fn sobran(ofrecidos: &[Aptitud], maximo: usize) -> Vec<u64> {
    let mut de_peor_a_mejor = ofrecidos.to_vec();
    de_peor_a_mejor.sort_by_key(|a| (a.nivel, a.tropa, a.renombre, a.heroe));
    de_peor_a_mejor.iter().take(ofrecidos.len().saturating_sub(maximo)).map(|a| a.heroe).collect()
}

pub fn nombre(nombres: &[String], k: u64, en_uso: impl Fn(&str) -> bool) -> String {
    let base = &nombres[(k % nombres.len() as u64) as usize];
    std::iter::once(base.clone()).chain((2..).map(|n| format!("{base} {n}"))).find(|x| !en_uso(x)).expect("la cuenta no se acaba")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    Mapa,
    EnSuObjetivo,
    EnOtroLugar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vista {
    pub tipo: TipoOrden,
    pub objetivo: Objetivo,
    pub sitio: Sitio,
    pub al_alcance: bool,
    pub en_marcha: bool,
    pub objetivo_en_marcha: bool,
    pub tropa_libre: bool,
    pub caravana_parada: bool,
    pub unido: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paso {
    Nada,
    Salir,
    Marchar,
    Entrar,
    Guarnecer,
    Escoltar,
    Unirse,
    Atacar,
}

pub fn paso(v: &Vista) -> Paso {
    use Objetivo::*;
    use TipoOrden::*;
    if matches!((v.tipo, v.objetivo), (Unirse, Heroe(_))) {
        return Paso::Nada;
    }
    if v.sitio == Sitio::EnOtroLugar {
        return Paso::Salir;
    }
    let hasta_dentro = |dentro: Paso| match (v.sitio, v.al_alcance, v.en_marcha) {
        (Sitio::EnSuObjetivo, ..) => dentro,
        (_, true, _) => Paso::Entrar,
        (_, false, true) => Paso::Nada,
        (_, false, false) => Paso::Marchar,
    };
    let hasta_el_alcance = |alli: Paso| match (v.al_alcance, v.objetivo_en_marcha, v.en_marcha) {
        (true, ..) => alli,
        (false, true, _) => Paso::Marchar,
        (false, false, true) => Paso::Nada,
        (false, false, false) => Paso::Marchar,
    };
    let con_tropa = |p: Paso| if v.tropa_libre { p } else { Paso::Nada };
    match (v.tipo, v.objetivo) {
        (Guardar, Plaza(_)) => hasta_dentro(Paso::Nada),
        (Guardar, Pueblo(_)) => hasta_dentro(con_tropa(Paso::Guarnecer)),
        (Guardar, Avanzada(_)) => hasta_el_alcance(con_tropa(Paso::Guarnecer)),
        (Guardar, Caravana(_)) if v.unido => Paso::Nada,
        (Guardar, Caravana(_)) if v.caravana_parada => hasta_dentro(Paso::Escoltar),
        (Guardar, Caravana(_)) => hasta_el_alcance(Paso::Escoltar),
        (Atacar, _) => hasta_el_alcance(Paso::Atacar),
        (Unirse, Convocatoria(_)) if v.unido => Paso::Nada,
        (Unirse, Convocatoria(_)) => hasta_dentro(Paso::Unirse),
        (Unirse, Ejercito(_)) if v.unido => Paso::Nada,
        (Unirse, Ejercito(_)) => hasta_el_alcance(Paso::Unirse),
        _ => Paso::Nada,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidata {
    pub id: u64,
    pub escalon: u8,
    pub cantidad: i64,
    pub coste: i64,
}

// shortcut: voraz y no la mejor combinación posible, mejorarlo si un Liderazgo justo deja huecos que se noten.
pub fn que_lleva(candidatas: &[Candidata], liderazgo: i64, fijado: Option<&[u64]>) -> Vec<u64> {
    if let Some(ids) = fijado {
        return ids.iter().copied().filter(|id| candidatas.iter().any(|c| c.id == *id)).collect();
    }
    let mut por_valor = candidatas.to_vec();
    por_valor.sort_by_key(|c| (std::cmp::Reverse(c.escalon), std::cmp::Reverse(c.cantidad), c.id));
    let mut gastado = 0;
    por_valor
        .iter()
        .filter(|c| {
            let cabe = gastado + c.coste <= liderazgo;
            if cabe {
                gastado += c.coste;
            }
            cabe
        })
        .map(|c| c.id)
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn a(heroe: u64, nivel: u32, tropa: i64, renombre: u32) -> Aptitud {
        Aptitud { heroe, nivel, tropa, renombre }
    }

    #[test]
    fn faltan_los_que_hay_hasta_el_minimo_y_ninguno_si_sobran() {
        assert_eq!((faltan(0, 3), faltan(2, 3), faltan(3, 3), faltan(40, 3)), (3, 1, 0, 0));
    }

    #[test]
    fn sin_pasar_del_maximo_no_sobra_nadie() {
        assert!(sobran(&[a(1, 1, 10, 0), a(2, 1, 10, 0)], 2).is_empty());
        assert!(sobran(&[], 0).is_empty());
    }

    #[test]
    fn sobra_primero_el_de_menor_nivel_aunque_lleve_mas_tropa_y_renombre() {
        let hay = [a(1, 5, 0, 0), a(2, 1, 99, 99), a(3, 3, 0, 0)];
        assert_eq!(sobran(&hay, 2), [2]);
        assert_eq!(sobran(&hay, 1), [2, 3], "el siguiente peor es el de nivel 3");
    }

    #[test]
    fn a_igual_nivel_sobra_el_de_menos_tropa_luego_el_de_menos_renombre_y_luego_el_mas_antiguo() {
        assert_eq!(sobran(&[a(1, 2, 40, 0), a(2, 2, 10, 500), a(3, 2, 25, 0)], 2), [2], "menos tropa");
        assert_eq!(sobran(&[a(1, 2, 10, 70), a(2, 2, 10, 5), a(3, 2, 10, 30)], 2), [2], "menos renombre");
        assert_eq!(sobran(&[a(7, 2, 10, 5), a(3, 2, 10, 5), a(9, 2, 10, 5)], 2), [3], "el más antiguo, el de id menor");
    }

    fn vista(tipo: TipoOrden, objetivo: Objetivo) -> Vista {
        Vista { tipo, objetivo, sitio: Sitio::Mapa, al_alcance: false, en_marcha: false, objetivo_en_marcha: false, tropa_libre: true, caravana_parada: false, unido: false }
    }

    #[test]
    fn de_otro_lugar_lo_primero_es_salir_sea_cual_sea_la_orden() {
        for (tipo, objetivo) in [(TipoOrden::Guardar, Objetivo::Plaza(7)), (TipoOrden::Atacar, Objetivo::Bandidos(3)), (TipoOrden::Unirse, Objetivo::Ejercito(4))] {
            assert_eq!(paso(&Vista { sitio: Sitio::EnOtroLugar, ..vista(tipo, objetivo) }), Paso::Salir, "{tipo:?}");
        }
    }

    #[test]
    fn unirse_a_su_comandante_no_es_de_este_paso() {
        let v = vista(TipoOrden::Unirse, Objetivo::Heroe(9));
        assert_eq!([Sitio::Mapa, Sitio::EnOtroLugar, Sitio::EnSuObjetivo].map(|sitio| paso(&Vista { sitio, ..v })), [Paso::Nada; 3]);
    }

    #[test]
    fn guardar_una_plaza_es_ir_entrar_y_quedarse() {
        let v = vista(TipoOrden::Guardar, Objetivo::Plaza(7));
        assert_eq!(paso(&v), Paso::Marchar);
        assert_eq!(paso(&Vista { en_marcha: true, ..v }), Paso::Nada, "ya va");
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Entrar);
        assert_eq!(paso(&Vista { sitio: Sitio::EnSuObjetivo, ..v }), Paso::Nada, "dentro se queda: defiende lo que el motor ya garantiza");
    }

    #[test]
    fn guardar_un_pueblo_es_ir_entrar_y_guarnecer_si_lleva_tropa() {
        let v = vista(TipoOrden::Guardar, Objetivo::Pueblo(5));
        assert_eq!((paso(&v), paso(&Vista { al_alcance: true, ..v })), (Paso::Marchar, Paso::Entrar));
        let dentro = Vista { sitio: Sitio::EnSuObjetivo, ..v };
        assert_eq!(paso(&dentro), Paso::Guarnecer);
        assert_eq!(paso(&Vista { tropa_libre: false, ..dentro }), Paso::Nada, "con la tropa ya en la guarnición no hay nada que dejar");
    }

    #[test]
    fn guardar_una_avanzada_es_ir_y_guarnecer_sin_entrar() {
        let v = vista(TipoOrden::Guardar, Objetivo::Avanzada(5));
        assert_eq!(paso(&v), Paso::Marchar);
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Guarnecer);
        assert_eq!(paso(&Vista { al_alcance: true, tropa_libre: false, ..v }), Paso::Nada);
    }

    #[test]
    fn la_escolta_entra_desde_la_plaza_con_la_caravana_parada_o_la_alcanza_en_ruta() {
        let v = vista(TipoOrden::Guardar, Objetivo::Caravana(2));
        let parada = Vista { caravana_parada: true, ..v };
        assert_eq!((paso(&parada), paso(&Vista { al_alcance: true, ..parada })), (Paso::Marchar, Paso::Entrar));
        assert_eq!(paso(&Vista { sitio: Sitio::EnSuObjetivo, ..parada }), Paso::Escoltar);
        assert_eq!((paso(&v), paso(&Vista { al_alcance: true, ..v })), (Paso::Marchar, Paso::Escoltar), "en ruta entra al alcanzarla, sin entrar en ningún sitio");
        assert_eq!(paso(&Vista { unido: true, ..v }), Paso::Nada, "ya va dentro");
    }

    #[test]
    fn atacar_lo_quieto_es_ir_y_atacar_una_vez_al_alcance() {
        let v = vista(TipoOrden::Atacar, Objetivo::Bandidos(3));
        assert_eq!(paso(&v), Paso::Marchar);
        assert_eq!(paso(&Vista { en_marcha: true, ..v }), Paso::Nada);
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Atacar);
    }

    #[test]
    fn unirse_a_un_ejercito_es_ir_a_su_lado_y_unirse_una_vez() {
        let v = Vista { objetivo_en_marcha: true, ..vista(TipoOrden::Unirse, Objetivo::Ejercito(4)) };
        assert_eq!(paso(&v), Paso::Marchar, "marchando a donde estaba, vuelve a apuntar a donde está");
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Unirse);
        assert_eq!(paso(&Vista { al_alcance: true, unido: true, ..v }), Paso::Nada);
    }

    #[test]
    fn unirse_a_una_convocatoria_es_ir_al_lugar_donde_se_reune_entrar_y_unirse() {
        let v = vista(TipoOrden::Unirse, Objetivo::Convocatoria(6));
        assert_eq!((paso(&v), paso(&Vista { al_alcance: true, ..v })), (Paso::Marchar, Paso::Entrar));
        let dentro = Vista { sitio: Sitio::EnSuObjetivo, ..v };
        assert_eq!((paso(&dentro), paso(&Vista { unido: true, ..dentro })), (Paso::Unirse, Paso::Nada));
    }

    #[test]
    fn el_nombre_sigue_la_lista_y_se_numera_si_ya_lo_lleva_alguien() {
        let lista = ["Aldric".to_owned(), "Brena".to_owned()];
        assert_eq!(nombre(&lista, 0, |_| false), "Aldric");
        assert_eq!(nombre(&lista, 3, |_| false), "Brena", "da la vuelta a la lista");
        assert_eq!(nombre(&lista, 0, |x| x == "Aldric"), "Aldric 2");
        assert_eq!(nombre(&lista, 0, |x| x == "Aldric" || x == "Aldric 2"), "Aldric 3");
    }

    fn candidata(id: u64, escalon: u8, cantidad: i64, coste: i64) -> Candidata {
        Candidata { id, escalon, cantidad, coste }
    }

    #[test]
    fn lleva_lo_mejor_que_cabe_en_su_liderazgo_y_lo_que_no_cabe_no_corta_a_las_de_detras() {
        let c = [candidata(1, 1, 30, 3), candidata(2, 3, 20, 10), candidata(3, 2, 25, 6), candidata(4, 2, 10, 4)];
        assert_eq!(que_lleva(&c, 14, None), [2, 4]);
        assert_eq!(que_lleva(&c, 100, None), [2, 3, 4, 1], "con Liderazgo de sobra, todas, de más escalón a menos");
        assert_eq!(que_lleva(&c, 2, None), Vec::<u64>::new(), "ninguna cabe");
        let iguales = [candidata(9, 2, 10, 4), candidata(5, 2, 10, 4), candidata(7, 2, 12, 4)];
        assert_eq!(que_lleva(&iguales, 8, None), [7, 5]);
    }

    #[test]
    fn con_su_loadout_fijado_lleva_las_de_ese_loadout_en_su_orden_las_que_pueda_sacar() {
        let c = [candidata(1, 1, 30, 3), candidata(2, 3, 20, 10), candidata(3, 2, 25, 6)];
        assert_eq!(que_lleva(&c, 1, Some(&[3, 1, 8])), [3, 1], "el Liderazgo ya lo comprobó quien lo fijó; la 8 ya no está en el campamento");
        assert_eq!(que_lleva(&c, 100, Some(&[])), Vec::<u64>::new(), "un loadout fijado vacío no lleva nada");
    }
}

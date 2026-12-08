//! La conducta del mercenario que crea el motor, sin cuenta ni jugador detrás (Mercenarios_Por_Contrato §3.1; diseño «mercenarios al motor», paso 4): funciones puras que deciden y
//! que el núcleo aplica. Cuántos faltan en un tablón para llegar al mínimo, quién sobra cuando pasa del máximo, el nombre de quien nace qué paso toca para cumplir su orden (`paso`) y qué tropa lleva al salir con su comandante (`que_lleva`).

use crate::tipos::{Objetivo, TipoOrden};

/// Lo que mide qué tan apto es un ofrecido del tablón para quedarse cuando sobran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aptitud {
    pub heroe: u64,
    pub nivel: u32,
    /// Soldados que lleva, de todas sus escuadras.
    pub tropa: i64,
    pub renombre: u32,
}

/// Cuántos han de nacer para que el tablón tenga `minimo` ofrecidos.
pub fn faltan(ofrecidos: usize, minimo: usize) -> usize {
    minimo.saturating_sub(ofrecidos)
}

/// Quién sobra para que queden `maximo`: los menos aptos, el peor primero. El menos apto es el de menor nivel; a igual nivel, el de menos tropa; luego, el de menos renombre; y a lo demás igual, el
/// más antiguo (el de id menor: los ids salen de un contador que solo crece).
pub fn sobran(ofrecidos: &[Aptitud], maximo: usize) -> Vec<u64> {
    let mut de_peor_a_mejor = ofrecidos.to_vec();
    de_peor_a_mejor.sort_by_key(|a| (a.nivel, a.tropa, a.renombre, a.heroe));
    de_peor_a_mejor.iter().take(ofrecidos.len().saturating_sub(maximo)).map(|a| a.heroe).collect()
}

/// El nombre de quien nace: el de la lista que toca a `k` (un número bien mezclado que da el núcleo) y, si alguien lo lleva ya, el primero de «nombre 2», «nombre 3»... que esté libre.
pub fn nombre(nombres: &[String], k: u64, en_uso: impl Fn(&str) -> bool) -> String {
    let base = &nombres[(k % nombres.len() as u64) as usize];
    std::iter::once(base.clone()).chain((2..).map(|n| format!("{base} {n}"))).find(|x| !en_uso(x)).expect("la cuenta no se acaba")
}

/// Dónde está el mercenario respecto de lo que le han mandado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    /// En el mapa, con su columna.
    Mapa,
    /// Dentro del lugar donde ha de estar para cumplir la orden (la plaza o el pueblo que guarda, el lugar donde se reúne la convocatoria a la que se une).
    EnSuObjetivo,
    /// Dentro de otro lugar (su campamento, una plaza, un pueblo...), de donde ha de salir antes de nada.
    EnOtroLugar,
}

/// Lo que el núcleo averigua del mundo para que [`paso`] decida: la orden vigente y dónde está él respecto de su objetivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vista {
    pub tipo: TipoOrden,
    pub objetivo: Objetivo,
    pub sitio: Sitio,
    /// Su columna está donde el paso siguiente se puede dar: a la puerta del lugar al que va a entrar o donde va a dejar su tropa, a tiro de lo que va a atacar, junto al ejército al que se une.
    pub al_alcance: bool,
    /// Su columna marcha, o persigue a alguien.
    pub en_marcha: bool,
    /// Persigue a su objetivo.
    pub persiguiendo: bool,
    /// Su objetivo se mueve (un ejército, una caravana en ruta): marchar a donde está ahora llega tarde.
    pub objetivo_en_marcha: bool,
    /// Lo ve desde su columna: solo lo que se ve se persigue.
    pub a_la_vista: bool,
    /// Lleva tropa que dejar en una guarnición o ceder a una escolta.
    pub tropa_libre: bool,
    /// La caravana que escolta está parada en su plaza de origen (`guardar` caravana: entra en ella desde dentro de la plaza; en ruta, la alcanza).
    pub caravana_parada: bool,
    /// Ya va dentro de lo que acompaña (`unirse`, `guardar` una caravana).
    pub unido: bool,
}

/// Lo que toca hacer ahora para cumplir la orden (Mercenarios_Por_Contrato §6.1, diseño «mercenarios al motor» paso 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paso {
    /// Nada: ya está donde debe, o la orden no es suya (`unirse` a su comandante lo hace el Séquito).
    Nada,
    /// Sale del lugar donde está al mapa.
    Salir,
    /// Marcha hacia su objetivo.
    Marchar,
    /// Va tras su objetivo, que se mueve.
    Perseguir,
    /// Entra en el lugar que guarda, o donde se reúne lo que acompaña.
    Entrar,
    /// Deja su tropa en la guarnición del pueblo o de la avanzada que guarda.
    Guarnecer,
    /// Entra en la caravana que escolta, con su columna entera: desde la plaza de su origen o, en ruta, a `radioEncuentro` de ella.
    Escoltar,
    /// Se une a la convocatoria o al ejército.
    Unirse,
    /// Ataca, una vez.
    Atacar,
}

/// El paso que toca a quien tiene esa orden, según dónde está. Sin estado del núcleo: cada aviso o cita lo vuelve a preguntar.
pub fn paso(v: &Vista) -> Paso {
    use Objetivo::*;
    use TipoOrden::*;
    if matches!((v.tipo, v.objetivo), (Unirse, Heroe(_))) {
        return Paso::Nada;
    }
    if v.sitio == Sitio::EnOtroLugar {
        return Paso::Salir;
    }
    // Ir hasta el lugar y entrar: de lo que ha de guardar dentro o de donde se reúne lo que acompaña.
    let hasta_dentro = |dentro: Paso| match (v.sitio, v.al_alcance, v.en_marcha) {
        (Sitio::EnSuObjetivo, ..) => dentro,
        (_, true, _) => Paso::Entrar,
        (_, false, true) => Paso::Nada,
        (_, false, false) => Paso::Marchar,
    };
    // Ir hasta quedar al alcance, sin entrar, y hacer `alli`: lo que sigue a su objetivo lo vuelve a apuntar en cada aviso.
    let hasta_el_alcance = |alli: Paso| match (v.al_alcance, v.objetivo_en_marcha, v.persiguiendo, v.en_marcha) {
        (true, ..) => alli,
        (false, true, true, _) => Paso::Nada,
        (false, true, false, _) if v.a_la_vista && v.tipo == Atacar => Paso::Perseguir,
        (false, true, ..) => Paso::Marchar,
        (false, false, _, true) => Paso::Nada,
        (false, false, ..) => Paso::Marchar,
    };
    let con_tropa = |p: Paso| if v.tropa_libre { p } else { Paso::Nada };
    match (v.tipo, v.objetivo) {
        (Guardar, Plaza(_)) => hasta_dentro(Paso::Nada),
        (Guardar, Pueblo(_)) => hasta_dentro(con_tropa(Paso::Guarnecer)),
        (Guardar, Avanzada(_)) => hasta_el_alcance(con_tropa(Paso::Guarnecer)),
        (Guardar, Caravana(_)) if v.unido => Paso::Nada,
        (Guardar, Caravana(_)) if v.caravana_parada => hasta_dentro(Paso::Escoltar),
        (Guardar, Caravana(_)) => hasta_el_alcance(Paso::Escoltar),
        (IrA, _) => hasta_el_alcance(Paso::Nada),
        (Atacar, _) => hasta_el_alcance(Paso::Atacar),
        (Unirse, Convocatoria(_)) if v.unido => Paso::Nada,
        (Unirse, Convocatoria(_)) => hasta_dentro(Paso::Unirse),
        (Unirse, Ejercito(_)) if v.unido => Paso::Nada,
        (Unirse, Ejercito(_)) => hasta_el_alcance(Paso::Unirse),
        _ => Paso::Nada,
    }
}

/// Una escuadra que un mercenario puede sacar de su campamento: lo que hace falta para elegir con cuáles sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidata {
    pub id: u64,
    /// El escalón de su tropa: lo que más pesa al elegir.
    pub escalon: u8,
    pub cantidad: i64,
    /// Lo que gasta de su Liderazgo.
    pub coste: i64,
}

/// Las escuadras con las que sale un mercenario del Séquito con su comandante («Contigo»): las de su loadout fijado (`fijado`: sus ids, en su orden) que puede sacar o, sin él, las que quepan en su
/// `liderazgo`, de más escalón a menos, a igual escalón las de más soldados y luego las de id menor. Se llena sin pasarse: una que no cabe no corta a las de detrás.
// shortcut: voraz, no la mejor combinación posible; basta mientras el coste va por escalón y el poder sube con él, y se mejora si un Liderazgo justo deja huecos que se noten.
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

    /// Una vista de quien guarda la plaza 7 desde el mapa, lejos, quieto y con tropa; cada prueba cambia lo que le importa.
    fn vista(tipo: TipoOrden, objetivo: Objetivo) -> Vista {
        Vista { tipo, objetivo, sitio: Sitio::Mapa, al_alcance: false, en_marcha: false, persiguiendo: false, objetivo_en_marcha: false, a_la_vista: false, tropa_libre: true, caravana_parada: false, unido: false }
    }

    #[test]
    fn de_otro_lugar_lo_primero_es_salir_sea_cual_sea_la_orden() {
        for (tipo, objetivo) in [(TipoOrden::Guardar, Objetivo::Plaza(7)), (TipoOrden::IrA, Objetivo::Punto(base::Punto::new(1, 2))), (TipoOrden::Atacar, Objetivo::Bandidos(3)), (TipoOrden::Unirse, Objetivo::Ejercito(4))] {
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
    fn ir_a_un_punto_es_ir_y_quedarse() {
        let v = vista(TipoOrden::IrA, Objetivo::Punto(base::Punto::new(1, 2)));
        assert_eq!(paso(&v), Paso::Marchar);
        assert_eq!(paso(&Vista { en_marcha: true, ..v }), Paso::Nada);
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Nada);
    }

    #[test]
    fn atacar_lo_quieto_es_ir_y_atacar_una_vez_al_alcance() {
        let v = vista(TipoOrden::Atacar, Objetivo::Bandidos(3));
        assert_eq!(paso(&v), Paso::Marchar);
        assert_eq!(paso(&Vista { en_marcha: true, ..v }), Paso::Nada);
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Atacar);
    }

    #[test]
    fn atacar_lo_que_se_mueve_es_apuntar_de_nuevo_hasta_verlo_y_perseguirlo() {
        let v = Vista { objetivo_en_marcha: true, en_marcha: true, ..vista(TipoOrden::Atacar, Objetivo::Ejercito(4)) };
        assert_eq!(paso(&v), Paso::Marchar, "marchando a donde estaba, vuelve a apuntar a donde está");
        assert_eq!(paso(&Vista { a_la_vista: true, ..v }), Paso::Perseguir);
        assert_eq!(paso(&Vista { a_la_vista: true, persiguiendo: true, ..v }), Paso::Nada, "ya lo persigue");
        assert_eq!(paso(&Vista { al_alcance: true, ..v }), Paso::Atacar);
    }

    #[test]
    fn unirse_a_un_ejercito_es_ir_a_su_lado_y_unirse_una_vez() {
        let v = Vista { objetivo_en_marcha: true, ..vista(TipoOrden::Unirse, Objetivo::Ejercito(4)) };
        assert_eq!(paso(&Vista { a_la_vista: true, ..v }), Paso::Marchar, "solo se persigue para atacar");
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
        // Costes 10, 6, 4 y 3; liderazgo 14: la de más escalón (10), no cabe la de 6 (16), sí la de 4 (14) y ya no la de 3.
        let c = [candidata(1, 1, 30, 3), candidata(2, 3, 20, 10), candidata(3, 2, 25, 6), candidata(4, 2, 10, 4)];
        assert_eq!(que_lleva(&c, 14, None), [2, 4]);
        assert_eq!(que_lleva(&c, 100, None), [2, 3, 4, 1], "con Liderazgo de sobra, todas, de más escalón a menos");
        assert_eq!(que_lleva(&c, 2, None), Vec::<u64>::new(), "ninguna cabe");
        // A igual escalón, la de más soldados y, a igual, la de id menor.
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

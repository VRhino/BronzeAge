//! La conducta del mercenario que crea el motor, sin cuenta ni jugador detrás (Mercenarios_Por_Contrato §3.1; diseño «mercenarios al motor», paso 4): funciones puras que deciden y
//! que el núcleo aplica. Por ahora, cuántos faltan en un tablón para llegar al mínimo, quién sobra cuando pasa del máximo y el nombre de quien nace.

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

    #[test]
    fn el_nombre_sigue_la_lista_y_se_numera_si_ya_lo_lleva_alguien() {
        let lista = ["Aldric".to_owned(), "Brena".to_owned()];
        assert_eq!(nombre(&lista, 0, |_| false), "Aldric");
        assert_eq!(nombre(&lista, 3, |_| false), "Brena", "da la vuelta a la lista");
        assert_eq!(nombre(&lista, 0, |x| x == "Aldric"), "Aldric 2");
        assert_eq!(nombre(&lista, 0, |x| x == "Aldric" || x == "Aldric 2"), "Aldric 3");
    }
}

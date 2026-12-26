use crate::caravana::{defensa_de, Defensa};
use crate::datos::{NivelBandidos, Reglas, Rendimientos};
use crate::resolucion::{aplicar_bajas, ganador_de, poder_de_bando, tirada, Baja, Bando, CombateInvalido, Lado};
use asentamiento::datos::UNO;
use asentamiento::Recurso;
use base::{Instante, Mil, Punto, Rng};
use comercio::caravana::EstadoCaravana;
use militar::{sumar, Carga, HeroeId};

pub fn nivel_de(r: &Reglas, nivel: u8) -> &NivelBandidos {
    &r.bandidos.niveles[nivel.clamp(1, 5) as usize - 1]
}

pub fn nivel_maximo(r: &Reglas, era: u32) -> u8 {
    r.bandidos.niveles.iter().zip(1..).filter(|(n, _)| n.desde_era <= era).map(|(_, nivel)| nivel).last().unwrap_or(1)
}

pub fn nivel_al_azar(r: &Reglas, maximo: u8, rng: &mut Rng) -> u8 {
    let niveles = &r.bandidos.niveles[..maximo as usize];
    let altos = niveles.iter().any(|n| n.desde_era > 1);
    let pesos = niveles.iter().map(|n| if altos { n.peso_con_niveles_altos } else { n.peso });
    let mut t = rng.por_debajo(pesos.clone().sum::<i64>().unsigned_abs()) as i64;
    for (i, peso) in pesos.enumerate() {
        t -= peso;
        if t < 0 {
            return i as u8 + 1;
        }
    }
    1
}

pub fn faltan_junto_a_plaza(r: &Reglas, tiene: i64, oleada_en: Option<Instante>, ahora: Instante) -> i64 {
    if oleada_en.is_some_and(|t| ahora < t) {
        return 0;
    }
    (r.bandidos.por_plaza - tiene).max(0)
}

pub fn reaparece_en(r: &Reglas, ahora: Instante) -> Instante {
    ahora + r.bandidos.respawn
}

pub fn campamentos_que_tocan(r: &Reglas, residentes_sin_plaza: i64) -> i64 {
    let b = &r.bandidos;
    (residentes_sin_plaza * b.bandidos_por_residente).clamp(b.anillo_minimo, b.anillo_maximo)
}

pub fn toca_crear_en_el_anillo(r: &Reglas, existentes: i64, residentes_sin_plaza: i64, bandidos_en: Option<Instante>, ahora: Instante) -> bool {
    bandidos_en.is_none_or(|t| ahora >= t) && existentes < campamentos_que_tocan(r, residentes_sin_plaza)
}

pub fn cuantos_crear_en_el_anillo(r: &Reglas, existentes: i64, de_nivel_1: i64, residentes_sin_plaza: i64) -> i64 {
    let por_demanda = if existentes < r.bandidos.anillo_minimo {
        r.bandidos.anillo_minimo - existentes
    } else {
        i64::from(existentes < campamentos_que_tocan(r, residentes_sin_plaza))
    };
    por_demanda.max(r.bandidos.anillo_nivel_1_minimo.min(r.bandidos.anillo_minimo) - de_nivel_1)
}

pub fn proxima_aparicion_en_el_anillo(r: &Reglas, ahora: Instante) -> Instante {
    ahora + r.bandidos.reaparicion_anillo
}

pub const INTENTOS_ANILLO: usize = 20;

pub fn punto_del_anillo(r: &Reglas, centro: Punto, rng: &mut Rng, mut valido: impl FnMut(Punto) -> bool) -> Option<Punto> {
    let (min, max) = (r.bandidos.anillo_min, r.bandidos.anillo_max);
    for _ in 0..INTENTOS_ANILLO {
        let (cos, sen) = trazado::cos_sen_1000(rng.por_debajo(360) as i32);
        let radio = min + rng.por_debajo((max - min + 1) as u64) as i64;
        let p = Punto::new(centro.x + radio * cos as i64 / 1000, centro.y + radio * sen as i64 / 1000);
        if valido(p) {
            return Some(p);
        }
    }
    None
}

pub fn puede_acosar(r: &Reglas, estado: EstadoCaravana, distancia: Mil, en_zona: bool, en_proteccion_de_campamento: bool) -> bool {
    !matches!(estado, EstadoCaravana::Disponible | EstadoCaravana::EnTaller | EstadoCaravana::Preparando | EstadoCaravana::Aparcada | EstadoCaravana::Esperando)
        && !en_zona
        && !en_proteccion_de_campamento
        && distancia <= r.bandidos.radio_ataque_caravana
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emboscada {
    pub gana_el_bandido: bool,
    pub poder_bandido: Mil,
    pub defensa: Mil,
    pub bajas: Vec<Baja>,
}

pub fn resolver_emboscada(r: &Reglas, nivel: u8, columna: Bando, rng: &mut Rng) -> Emboscada {
    resolver_ataque_fijo(r, nivel_de(r, nivel).poder, columna, rng)
}

pub fn resolver_ataque_fijo(r: &Reglas, poder: Mil, bando: Bando, rng: &mut Rng) -> Emboscada {
    let poder = (poder as i128 * tirada(r, rng) as i128 / UNO as i128) as Mil;
    let defensa = poder_de_bando(r, bando.escuadras, bando.heroes.len());
    let gana = ganador_de(poder, defensa) == Lado::Atacante;
    let n = &r.numericas;
    let bajas = aplicar_bajas(r, bando.escuadras, if gana { n.bajas_fijas_perdedor } else { n.bajas_fijas_ganador }, !gana, &mut Carga::new());
    Emboscada { gana_el_bandido: gana, poder_bandido: poder, defensa, bajas }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Acoso {
    pub gana_el_bandido: bool,
    pub poder_bandido: Mil,
    pub defensa: Mil,
    pub bajas_escolta: Vec<Baja>,
}

pub fn resolver_acoso(r: &Reglas, nivel: u8, defensa: Defensa, rng: &mut Rng) -> Acoso {
    let poder = (nivel_de(r, nivel).poder as i128 * tirada(r, rng) as i128 / UNO as i128) as Mil;
    let d = defensa_de(r, &defensa);
    let gana = ganador_de(poder, d) == Lado::Atacante;
    let n = &r.numericas;
    let bajas_escolta = match defensa {
        Defensa::Escolta(e) => {
            aplicar_bajas(r, e, if gana { n.bajas_fijas_perdedor } else { n.bajas_fijas_ganador }, !gana, &mut Carga::new())
        }
        Defensa::Base | Defensa::Ejercito(_) => vec![],
    };
    Acoso { gana_el_bandido: gana, poder_bandido: poder, defensa: d, bajas_escolta }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtaqueACampamento {
    pub destruido: bool,
    pub poder_atacante: Mil,
    pub poder_campamento: Mil,
    pub bajas: Vec<Baja>,
    pub heridos: Vec<HeroeId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtaqueAPoderFijo {
    pub gana_el_atacante: bool,
    pub poder_atacante: Mil,
    pub bajas: Vec<Baja>,
}

pub fn resolver_contra_poder_fijo(r: &Reglas, atacante: Bando, objetivo: Mil, rng: &mut Rng) -> Result<AtaqueAPoderFijo, CombateInvalido> {
    if atacante.escuadras.iter().all(|e| !e.con_soldados()) && atacante.heroes.is_empty() {
        return Err(CombateInvalido::BandoVacio(Lado::Atacante));
    }
    let poder = (poder_de_bando(r, atacante.escuadras, atacante.heroes.len()) as i128 * tirada(r, rng) as i128 / UNO as i128) as Mil;
    let gana = ganador_de(poder, objetivo) == Lado::Atacante;
    let n = &r.numericas;
    let bajas = aplicar_bajas(r, atacante.escuadras, if gana { n.bajas_fijas_ganador } else { n.bajas_fijas_perdedor }, gana, &mut Carga::new());
    Ok(AtaqueAPoderFijo { gana_el_atacante: gana, poder_atacante: poder, bajas })
}

pub fn resolver_campamento(r: &Reglas, atacante: Bando, nivel: u8, rng: &mut Rng) -> Result<AtaqueACampamento, CombateInvalido> {
    let objetivo = nivel_de(r, nivel).poder;
    let heroes = atacante.heroes;
    let a = resolver_contra_poder_fijo(r, atacante, objetivo, rng)?;
    Ok(AtaqueACampamento { destruido: a.gana_el_atacante, poder_atacante: a.poder_atacante, poder_campamento: objetivo, bajas: a.bajas, heridos: if a.gana_el_atacante { vec![] } else { heroes.to_vec() } })
}

pub fn factor_de_rendimiento(r: &Rendimientos, recientes: &mut Vec<Instante>, ahora: Instante) -> i64 {
    recientes.retain(|&t| t > ahora - r.ventana);
    let n = recientes.len() as i64 + 1;
    recientes.push(ahora);
    if n <= r.completas {
        UNO
    } else if n >= r.solo_experiencia_desde {
        0
    } else {
        (UNO - r.caida_por_cada * (n - r.completas)).max(0)
    }
}

pub fn monedas_de_bandidos(r: &Reglas, nivel: u8) -> i64 {
    nivel_de(r, nivel).monedas_por_heroe
}

pub fn botin_de_bandidos(r: &Reglas, recientes: &mut Vec<Instante>, nivel: u8, ahora: Instante) -> (Carga, i64) {
    recientes.retain(|&t| t > ahora - r.bandidos.ventana);
    recientes.push(ahora);
    let n = nivel_de(r, nivel);
    let mut recursos = Carga::new();
    if recientes.len() as i64 <= r.bandidos.completas {
        for (recurso, cantidad) in [(Recurso::Madera, n.madera_por_heroe), (Recurso::Piedra, n.botin_por_heroe), (Recurso::Trigo, n.trigo_por_heroe)] {
            sumar(&mut recursos, recurso, base::entero(cantidad));
        }
    }
    (recursos, n.monedas_por_heroe)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::resolucion::apoyo::*;
    use base::MS_POR_MINUTO;
    use militar::Tropa;

    #[test]
    fn el_nivel_al_azar_usa_una_tirada_y_los_pesos_50_30_20() {
        let r = r();
        let mut rng = Rng::nuevo(11);
        let mut espejo = Rng::nuevo(11);
        let mut cuenta = [0u32; 3];
        for _ in 0..20_000 {
            cuenta[nivel_al_azar(r, nivel_maximo(r, 1), &mut rng) as usize - 1] += 1;
            espejo.siguiente();
        }
        assert_eq!(rng.estado(), espejo.estado(), "una tirada por campamento");
        let pct = cuenta.map(|c| c as f64 / 200.0);
        assert!((pct[0] - 50.0).abs() < 2.0 && (pct[1] - 30.0).abs() < 2.0 && (pct[2] - 20.0).abs() < 2.0, "{pct:?}");
    }

    #[test]
    fn el_poder_de_cada_nivel_sale_de_los_datos() {
        let r = r();
        assert_eq!([1, 2, 3].map(|n| nivel_de(r, n).poder), [20_000, 60_000, 120_000]);
        assert_eq!([4, 5].map(|n| nivel_de(r, n).poder), [240_000, 450_000]);
        assert_eq!(nivel_de(r, 9).poder, 450_000, "un nivel fuera de rango se acota");
    }

    #[test]
    fn la_era_abre_los_niveles_4_y_5_con_sus_pesos() {
        let r = r();
        assert_eq!([1, 2, 3, 4, 5].map(|era| nivel_maximo(r, era)), [3, 4, 5, 5, 5]);
        for (maximo, esperados) in [(4, [41.7, 29.2, 18.8, 10.4, 0.0]), (5, [40.0, 28.0, 18.0, 10.0, 4.0])] {
            let mut rng = Rng::nuevo(11);
            let mut cuenta = [0u32; 5];
            for _ in 0..20_000 {
                cuenta[nivel_al_azar(r, maximo, &mut rng) as usize - 1] += 1;
            }
            let pct = cuenta.map(|c| c as f64 / 200.0);
            assert!(pct.iter().zip(esperados).all(|(p, e)| (p - e).abs() < 1.5), "{maximo}: {pct:?}");
        }
    }

    #[test]
    fn una_plaza_recibe_de_golpe_los_que_le_faltan_hasta_diez_cuando_vence_su_oleada() {
        assert_eq!(faltan_junto_a_plaza(r(), 0, None, 0), 10, "sin oleada pendiente, los diez ya");
        assert_eq!(faltan_junto_a_plaza(r(), 7, None, 0), 3);
        assert_eq!(faltan_junto_a_plaza(r(), 10, None, 0), 0, "con los diez no llega ninguno");
        assert_eq!(faltan_junto_a_plaza(r(), 4, Some(100), 99), 0, "antes de la oleada, nada");
        assert_eq!(faltan_junto_a_plaza(r(), 4, Some(100), 100), 6, "justo al cumplirse el plazo, todos los que faltan");
        assert_eq!(reaparece_en(r(), 5 * MS_POR_MINUTO), 125 * MS_POR_MINUTO, "2 h después");
    }

    #[test]
    fn el_anillo_pide_cuatro_por_residente_sin_plaza_entre_5_y_10() {
        let r = r();
        assert_eq!([0, 1, 2, 3, 4, 40].map(|n| campamentos_que_tocan(r, n)), [5, 5, 8, 10, 10, 10]);
        assert!(toca_crear_en_el_anillo(r, 0, 0, None, 0));
        assert!(!toca_crear_en_el_anillo(r, 5, 1, None, 0), "ya tiene los que le tocan");
        assert!(toca_crear_en_el_anillo(r, 5, 2, None, 0));
        assert!(!toca_crear_en_el_anillo(r, 0, 3, Some(50), 49), "espera su plazo");
        assert!(toca_crear_en_el_anillo(r, 0, 3, Some(50), 50));
        assert_eq!(proxima_aparicion_en_el_anillo(r, 0), 5 * MS_POR_MINUTO);
    }

    #[test]
    fn por_debajo_del_minimo_llegan_de_golpe_y_por_encima_de_uno_en_uno() {
        let r = r();
        assert_eq!(cuantos_crear_en_el_anillo(r, 0, 0, 0), 5, "la partida nace con el mínimo");
        assert_eq!(cuantos_crear_en_el_anillo(r, 3, 3, 0), 2, "cayeron dos: vuelven a la vez");
        assert_eq!(cuantos_crear_en_el_anillo(r, 5, 4, 0), 0, "sin demanda, el mínimo basta");
        assert_eq!(cuantos_crear_en_el_anillo(r, 5, 4, 3), 1, "con demanda, uno cada vez hasta 10");
        assert_eq!(cuantos_crear_en_el_anillo(r, 10, 4, 40), 0, "la demanda no pasa de 10");
        assert_eq!(cuantos_crear_en_el_anillo(r, 5, 1, 0), 3, "nunca faltan los de nivel 1, aunque el anillo esté lleno de otros");
    }

    #[test]
    fn el_punto_del_anillo_cae_entre_los_radios_y_es_reproducible() {
        let r = r();
        let centro = Punto::new(1_000_000, -2_000_000);
        for semilla in 0..300 {
            let p = punto_del_anillo(r, centro, &mut Rng::nuevo(semilla), |_| true).expect("sin restricciones, el primer intento vale");
            let d = p.dist(centro);
            assert!((11_990..=25_010).contains(&d), "{d} (la tabla de senos redondea a la milésima)");
            assert_eq!(Some(p), punto_del_anillo(r, centro, &mut Rng::nuevo(semilla), |_| true));
        }
    }

    #[test]
    fn el_punto_del_anillo_es_uniforme_en_el_radio_como_el_typescript() {
        let r = r();
        let mut rng = Rng::nuevo(5);
        let n = 20_000;
        let cerca = (0..n).filter(|_| punto_del_anillo(r, Punto::default(), &mut rng, |_| true).unwrap().dist(Punto::default()) < 18_500).count();
        let pct = cerca as f64 * 100.0 / n as f64;
        assert!((pct - 50.0).abs() < 1.5, "{pct} %");
    }

    #[test]
    fn sin_sitio_valido_gasta_las_20_tiradas_dobles_y_no_devuelve_nada() {
        let r = r();
        let mut rng = Rng::nuevo(3);
        let mut espejo = Rng::nuevo(3);
        for _ in 0..2 * INTENTOS_ANILLO {
            espejo.siguiente();
        }
        assert_eq!(punto_del_anillo(r, Punto::default(), &mut rng, |_| false), None);
        assert_eq!(rng.estado(), espejo.estado());
    }

    #[test]
    fn solo_acosa_a_una_caravana_en_ruta_cerca_y_fuera_de_toda_zona() {
        let r = r();
        let ok = |e, d, z, p| puede_acosar(r, e, d, z, p);
        assert!(ok(EstadoCaravana::EnTransito, 7_000, false, false), "justo en el radio de ataque (7)");
        assert!(ok(EstadoCaravana::Retornando, 0, false, false));
        assert!(!ok(EstadoCaravana::EnTransito, 7_001, false, false));
        assert!(!ok(EstadoCaravana::EnTransito, 1, true, false), "dentro de una zona (de quien sea)");
        assert!(!ok(EstadoCaravana::EnTransito, 1, false, true), "protección de un campamento de mercenarios");
        for parada in [EstadoCaravana::Disponible, EstadoCaravana::EnTaller, EstadoCaravana::Preparando, EstadoCaravana::Aparcada, EstadoCaravana::Esperando] {
            assert!(!ok(parada, 1, false, false));
        }
    }

    #[test]
    fn contra_la_defensa_base_un_nivel_1_nunca_gana_y_un_nivel_3_casi_siempre() {
        let r = r();
        let (mut n1, mut n3) = (0, 0);
        for semilla in 0..1000 {
            n1 += resolver_acoso(r, 1, Defensa::Base, &mut Rng::nuevo(semilla)).gana_el_bandido as u32;
            n3 += resolver_acoso(r, 3, Defensa::Base, &mut Rng::nuevo(semilla)).gana_el_bandido as u32;
        }
        assert_eq!((n1, n3), (0, 1000), "20 × 1,15 = 23 < 26 < 120 × 0,85");
        let a = resolver_acoso(r, 2, Defensa::Base, &mut Rng::nuevo(1));
        assert_eq!(a.defensa, 26_000);
    }

    #[test]
    fn la_escolta_pierde_el_25_si_gana_el_bandido_y_el_5_si_aguanta() {
        let r = r();
        let mut cae = [escuadra(1, 5, Tropa::MiliciaLanceros)];
        let a = resolver_acoso(r, 3, Defensa::Escolta(&mut cae), &mut Rng::nuevo(1));
        assert!(a.gana_el_bandido);
        assert_eq!(a.bajas_escolta[0].despues, 25 - 6);
        assert_eq!((cae[0].cantidad, a.bajas_escolta[0].experiencia), (25 - 6, 500), "la caravana sigue: la escolta sufre las bajas del 25 % y no queda a 0");

        let mut aguanta = [escuadra(2, 5, Tropa::ArquerosCompuesto), escuadra(3, 5, Tropa::ArquerosCompuesto)];
        let a = resolver_acoso(r, 1, Defensa::Escolta(&mut aguanta), &mut Rng::nuevo(1));
        assert!(!a.gana_el_bandido);
        assert_eq!(a.bajas_escolta.iter().map(|b| b.antes - b.despues).collect::<Vec<_>>(), vec![1, 1]);
        assert_eq!(a.bajas_escolta[0].experiencia, 1_000);
    }

    #[test]
    fn en_la_emboscada_la_columna_combate_con_sus_heroes_y_sufre_bajas() {
        let r = r();
        let unidades = r.militar.tropas.tropa(Tropa::Shardana).unidades;
        let mut fuerte = [escuadra(4, 6, Tropa::Shardana)];
        let (mut rng, mut espejo) = (Rng::nuevo(1), Rng::nuevo(1));
        espejo.siguiente();
        let e = resolver_emboscada(r, 1, Bando { escuadras: &mut fuerte, heroes: &[7] }, &mut rng);
        assert_eq!(rng.estado(), espejo.estado(), "una tirada");
        assert!(!e.gana_el_bandido && e.defensa > e.poder_bandido, "{e:?}");
        assert_eq!(e.bajas[0].antes - e.bajas[0].despues, (unidades * 5 + 50) / 100, "el 5 %");
        let e = resolver_emboscada(r, 3, Bando { escuadras: &mut [], heroes: &[7] }, &mut Rng::nuevo(1));
        assert!(e.gana_el_bandido && e.bajas.is_empty());
        let mut floja = [escuadra(5, 1, Tropa::MiliciaLanceros)];
        let e = resolver_emboscada(r, 3, Bando { escuadras: &mut floja, heroes: &[] }, &mut Rng::nuevo(1));
        assert!(e.gana_el_bandido);
        assert_eq!((e.bajas[0].antes, e.bajas[0].despues, floja[0].cantidad), (25, 25 - 6, 25 - 6));
    }

    #[test]
    fn un_ataque_de_poder_fijo_lleva_la_misma_tirada_y_las_mismas_bajas_que_la_emboscada() {
        let r = r();
        let poder = nivel_de(r, 3).poder;
        let (mut a, mut b) = ([escuadra(5, 1, Tropa::MiliciaLanceros)], [escuadra(5, 1, Tropa::MiliciaLanceros)]);
        let (mut rng, mut espejo) = (Rng::nuevo(1), Rng::nuevo(1));
        let fijo = resolver_ataque_fijo(r, poder, Bando { escuadras: &mut a, heroes: &[] }, &mut rng);
        assert_eq!(fijo, resolver_emboscada(r, 3, Bando { escuadras: &mut b, heroes: &[] }, &mut espejo));
        assert_eq!(rng.estado(), espejo.estado(), "una tirada");
        let e = resolver_ataque_fijo(r, 0, Bando { escuadras: &mut a, heroes: &[] }, &mut Rng::nuevo(2));
        assert!(!e.gana_el_bandido && e.poder_bandido == 0);
    }

    #[test]
    fn el_acoso_consume_una_tirada() {
        let r = r();
        let mut rng = Rng::nuevo(8);
        let mut espejo = Rng::nuevo(8);
        espejo.siguiente();
        resolver_acoso(r, 2, Defensa::Base, &mut rng);
        assert_eq!(rng.estado(), espejo.estado());
    }

    #[test]
    fn un_heroe_solo_no_destruye_ni_el_campamento_mas_flojo() {
        let r = r();
        for semilla in 0..1000 {
            let a = resolver_campamento(r, Bando { escuadras: &mut [], heroes: &[1] }, 1, &mut Rng::nuevo(semilla)).unwrap();
            assert!(!a.destruido, "15 × 1,15 = 17,25 < 20");
            assert_eq!(a.heridos, vec![1]);
        }
    }

    #[test]
    fn una_columna_con_tropa_destruye_el_campamento_y_sufre_el_cinco_por_ciento() {
        let r = r();
        let mut col = [escuadra(1, 1, Tropa::ArquerosCompuesto)];
        let a = resolver_campamento(r, Bando { escuadras: &mut col, heroes: &[1] }, 3, &mut Rng::nuevo(2)).unwrap();
        assert!(a.destruido && a.heridos.is_empty());
        assert_eq!((a.poder_campamento, a.bajas[0].antes - a.bajas[0].despues), (120_000, 1), "round(12 × 0,05) = 1");
        assert_eq!(a.bajas[0].experiencia, 1_000);
    }

    #[test]
    fn si_el_campamento_aguanta_las_bajas_son_del_25_y_los_heroes_se_hieren() {
        let r = r();
        let mut col = [escuadra(1, 1, Tropa::MiliciaLanceros)];
        let a = resolver_campamento(r, Bando { escuadras: &mut col, heroes: &[1, 2] }, 3, &mut Rng::nuevo(2)).unwrap();
        assert!(!a.destruido);
        assert_eq!((a.bajas[0].despues, a.heridos), (25 - 6, vec![1, 2]));
        assert_eq!(a.bajas[0].experiencia, 500);
    }

    #[test]
    fn contra_un_poder_fijo_cualquiera_gana_con_5_y_pierde_con_25_sin_heridos() {
        let r = r();
        let (mut fuerte, mut floja) = ([escuadra(1, 1, Tropa::ArquerosCompuesto)], [escuadra(1, 1, Tropa::MiliciaLanceros)]);
        let g = resolver_contra_poder_fijo(r, Bando { escuadras: &mut fuerte, heroes: &[1] }, 120_000, &mut Rng::nuevo(2)).unwrap();
        assert!(g.gana_el_atacante);
        assert_eq!(g.bajas[0].antes - g.bajas[0].despues, 1, "5 %");
        let p = resolver_contra_poder_fijo(r, Bando { escuadras: &mut floja, heroes: &[1] }, 120_000, &mut Rng::nuevo(2)).unwrap();
        assert!(!p.gana_el_atacante);
        assert_eq!(p.bajas[0].despues, 25 - 6, "25 %");
    }

    #[test]
    fn un_atacante_vacio_o_un_campamento_no_consume_tirada() {
        let r = r();
        let mut rng = Rng::nuevo(1);
        let antes = rng.estado();
        assert_eq!(resolver_campamento(r, Bando { escuadras: &mut [], heroes: &[] }, 1, &mut rng).unwrap_err(), CombateInvalido::BandoVacio(Lado::Atacante));
        assert_eq!(rng.estado(), antes);
    }

    #[test]
    fn los_recursos_son_completos_ocho_veces_y_desde_la_novena_solo_monedas() {
        let r = r();
        let mut hist = vec![];
        let botines: Vec<(Carga, i64)> = (0..15).map(|i| botin_de_bandidos(r, &mut hist, 3, i * 1000)).collect();
        let n3 = nivel_de(r, 3);
        let monedas = n3.monedas_por_heroe;
        let completo: Carga = [(Recurso::Madera, n3.madera_por_heroe), (Recurso::Piedra, n3.botin_por_heroe), (Recurso::Trigo, n3.trigo_por_heroe)].into_iter().collect();
        for (i, (recursos, mon)) in botines.iter().enumerate() {
            let n = i as i64 + 1;
            assert_eq!((recursos, *mon), (&if n <= r.bandidos.completas { completo.clone() } else { Carga::new() }, monedas), "la vez {n}: las monedas siempre; los recursos, solo las 8 primeras");
        }
        assert_eq!(r.bandidos.completas, 8);
        assert_eq!(hist.len(), 15);
    }

    #[test]
    fn el_historial_solo_cuenta_las_ultimas_24_horas() {
        let r = r();
        let mut hist = vec![];
        for i in 0..14 {
            botin_de_bandidos(r, &mut hist, 1, i);
        }
        let ventana = r.bandidos.ventana;
        assert_eq!(botin_de_bandidos(r, &mut hist, 1, ventana + 14).1, nivel_de(r, 1).monedas_por_heroe, "pasadas 24 h vuelve a ser completo");
        assert_eq!(hist.len(), 1, "se podan los antiguos");
        let mut h = vec![0];
        botin_de_bandidos(r, &mut h, 1, ventana);
        assert_eq!(h, vec![ventana]);
    }

    #[test]
    fn cada_nivel_da_madera_piedra_y_trigo_y_sus_monedas_pero_ningun_oro() {
        let r = r();
        for (nivel, madera, piedra, trigo, monedas) in [(1, 15_000, 5_000, 1_000, 50), (2, 20_000, 7_000, 1_000, 75), (3, 25_000, 10_000, 1_000, 100), (4, 30_000, 14_000, 10_000, 150), (5, 40_000, 20_000, 10_000, 250)] {
            let (recursos, mon) = botin_de_bandidos(r, &mut vec![], nivel, 0);
            let quiero: Carga = [(Recurso::Madera, madera), (Recurso::Piedra, piedra), (Recurso::Trigo, trigo)].into_iter().collect();
            assert_eq!((recursos, mon), (quiero, monedas), "nivel {nivel}: madera y piedra, trigo y monedas (Generacion_Del_Mundo §13)");
        }
        assert!(!botin_de_bandidos(r, &mut vec![], 3, 0).0.contains_key(&Recurso::Oro));
    }
}

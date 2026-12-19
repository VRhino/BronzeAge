use asentamiento::catalogo::Tipo;
use asentamiento::edificio::{Edificio, Estado};
use asentamiento::Recurso::{Madera, Trigo};
use base::UNIDAD as U;
use militar::{
    columna::{velocidad, Columna, Politica, TipoColumna},
    heroe::{experiencia_para_nivel, experiencia_para_subir, Controlador, Heroe},
    racion, reclutamiento, Carga, Reglas, Tropa,
};

fn pareja(r: &Reglas, carga: Carga, falta: i64) -> Columna {
    let cap = racion::capacidad_viveres(r, 1);
    let mut c = Columna::salir(
        r,
        1,
        Some(1),
        1,
        TipoColumna::Ejercito,
        Politica::Aceptar,
        vec![10],
        carga,
        cap,
        0,
        &|_| 25,
    );
    c.unirse_en_plaza(r, 2, &[20], Carga::new(), cap - falta, 0, &|_| 50)
        .unwrap();
    c
}
#[test]
fn mil_01_separar_con_menos_de_una_unidad_libre_conserva_los_viveres() {
    let r = Reglas::cargar();
    for falta in [0, U, 2 * U + 1, 1, U - 1] {
        let mut c = pareja(&r, Carga::new(), falta);
        let antes = c.viveres.valor_en(0);
        let sale = c.separarse(&r, 2, &[20], 2, 0, &|_| 25).unwrap();
        let origen = (antes - base::entero(antes / 2)).min(racion::capacidad_viveres(&r, 1));
        assert_eq!(
            (c.viveres.valor_en(0), sale.viveres.valor_en(0)),
            (origen, antes - origen),
            "hueco {falta}"
        );
    }
}
#[test]
fn mil_04_reducir_capacidad_aplica_el_tope_sin_recuperar_el_excedente() {
    let r = Reglas::cargar();
    let cap = racion::capacidad_viveres(&r, 1);
    let mut v = racion::viveres(&r, 2, cap + 1, 0);
    racion::con_capacidad(&mut v, 0, cap);
    assert_eq!(v.valor_en(0), cap);
    racion::con_capacidad(&mut v, 0, 2 * cap);
    assert_eq!(v.valor_en(0), cap);
}
#[test]
fn mil_05_resto_determinista_conserva_cada_recurso_en_ambos_ordenes() {
    let r = Reglas::cargar();
    let repartir = |pares| {
        let mut c = pareja(&r, Carga::from(pares), 0);
        let sale = c.separarse(&r, 2, &[20], 2, 0, &|_| 25).unwrap();
        for recurso in [Trigo, Madera] {
            assert_eq!(
                c.carga.get(&recurso).copied().unwrap_or(0)
                    + sale.carga.get(&recurso).copied().unwrap_or(0),
                U
            );
        }
        assert_eq!(militar::total(&sale.carga), U);
        sale.carga
    };
    assert_eq!(
        repartir([(Trigo, U), (Madera, U)]),
        repartir([(Madera, U), (Trigo, U)])
    );
}
#[test]
fn mil_06_reponer_a_distancia_exige_una_cantidad_positiva() {
    let r = Reglas::cargar();
    let edificios = [Edificio {
        nivel_interno: 1,
        ..Edificio::nuevo(0, Tipo::CentroUrbano, Estado::Activo)
    }];
    let admite = |n| {
        reclutamiento::reponer_a_distancia(
            &r,
            Tropa::MiliciaLanceros,
            n,
            true,
            &edificios,
            [100; 3],
            asentamiento::datos::UNO,
        )
        .is_ok()
    };
    assert_eq!([1, 0, -1].map(admite), [true, false, false]);
}
#[test]
fn mil_07_el_heroe_solo_marca_el_paso_sin_otro_medio() {
    let r = Reglas::cargar();
    let rapida = r.movimiento.velocidad_jugador + 1;
    assert_eq!(velocidad(&r, [], [rapida], 1), rapida);
    assert_eq!(velocidad(&r, [], [], 1), rapida - 1);
}
#[test]
fn mil_08_12_la_experiencia_por_tramos_y_de_golpe_da_el_mismo_nivel_y_limita_los_atributos() {
    let r = Reglas::cargar();
    let mut h = Heroe::nuevo(&r, 1, Controlador::Humano, 1, 1, "espada_escudo_mediano").unwrap();
    let mut otro = h.clone();
    let tope = r.progresion.nivel_de_tope;
    for n in 1..=tope + 2 {
        assert!(h.con_experiencia(&r, experiencia_para_subir(&r, n)));
        assert_eq!(h.nivel, n + 1);
    }
    otro.con_experiencia(&r, experiencia_para_nivel(&r, tope + 3));
    assert_eq!(
        (
            h.nivel,
            h.experiencia,
            h.puntos_de_atributo,
            h.liderazgo_base
        ),
        (
            otro.nivel,
            otro.experiencia,
            otro.puntos_de_atributo,
            otro.liderazgo_base
        )
    );
    assert_eq!(h.puntos_de_atributo as u32, tope - 1);
}
#[test]
fn mil_09_la_separacion_confia_en_la_lista_del_llamador() {
    let r = Reglas::cargar();
    let mut c = pareja(&r, Carga::new(), 0);
    // Caracteriza la frontera de la API con una lista incorrecta que no genera el núcleo.
    let sale = c.separarse(&r, 2, &[10], 2, 0, &|_| 25).unwrap();
    assert_eq!((c.escuadras, sale.escuadras), (vec![20], vec![10]));
}

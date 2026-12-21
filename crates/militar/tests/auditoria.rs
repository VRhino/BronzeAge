use base::UNIDAD as U;
use militar::{
    columna::{Columna, Politica, TipoColumna},
    racion, Carga, Reglas,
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

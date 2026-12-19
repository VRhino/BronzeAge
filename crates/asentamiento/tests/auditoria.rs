//! Auditoría del almacén, la reserva y los costes de obra.
use asentamiento::{
    asentamiento::Asentamiento, catalogo::TIPOS, recurso::N, Almacen, Recurso::Madera, Reglas, Tipo,
};

#[test]
fn ase_01_dos_lineas_no_pueden_gastar_dos_veces_la_misma_madera() {
    let mut a = Almacen::nuevo(10000);
    a.poner(Madera, 10000);
    let antes = a.clone();
    let costo = [(Madera, 6000), (Madera, 6000)];
    let puede = a.tiene(&costo);
    let pago = a.pagar(&costo);
    assert_eq!((puede, pago, a.cantidad(Madera)), (false, false, 10000));
    assert_eq!(a, antes);
}

#[test]
fn ase_02_la_reserva_se_comprueba_con_el_importe_que_se_cobrara() {
    let r = Reglas::cargar();
    let mut a = Asentamiento::fundar(&r, 0, &[], 3);
    a.almacen.poner(Madera, 10000);
    let mut reserva = [0; N];
    reserva[Madera.indice()] = 8500;
    let costo = vec![(Madera, 1500)];
    let mut copia = a.almacen.clone();
    assert!(copia.pagar(&costo));
    assert_eq!(copia.cantidad(Madera), 8000);
    assert!(!a.puede_iniciar(&r, Tipo::Vivienda, &costo, &reserva));
}

#[test]
fn ase_05_al_reducir_capacidad_solo_se_recorta_el_exceso() {
    let mut a = Almacen::nuevo(10000);
    a.producir(Madera, 9750);
    a.ampliar(Madera, -3000);
    assert_eq!((a.cantidad(Madera), a.disponible(Madera)), (7000, 7000));
    a.ampliar(Madera, 3000);
    assert_eq!(a.disponible(Madera), 7000);
}

#[test]
fn ase_06_llenar_por_entrega_descarta_la_fraccion_sobrante() {
    let mut a = Almacen::nuevo(10000);
    a.producir(Madera, 9500);
    assert_eq!(a.agregar(Madera, 1000), 1000);
    assert_eq!(a.disponible(Madera), 10000);
    a.quitar(Madera, 1000);
    assert_eq!(a.disponible(Madera), 9000);
}

#[test]
fn ase_11_foto_valida_con_ambos_signos_de_resto() {
    let mut a = Almacen::nuevo(10000);
    a.producir(Madera, 2250);
    a.poner(asentamiento::Recurso::Piedra, 2000);
    a.consumir(asentamiento::Recurso::Piedra, 250);
    let (n, c, r) = a.partes();
    assert!(r.contains(&250) && r.contains(&-250));
    assert_eq!(Almacen::desde_partes(*n, *c, *r), a);
}

#[test]
fn ase_11_una_foto_sin_existencias_no_debe_exponer_deuda_de_consumo() {
    let mut resto = [0; N];
    resto[Madera.indice()] = -1;
    let a = Almacen::desde_partes([0; N], [10000; N], resto);
    assert!(a.cantidad(Madera) >= 0 && a.disponible(Madera) >= 0);
}

#[test]
fn ase_11_el_saldo_restaurado_no_supera_la_capacidad() {
    let a = Almacen::desde_partes([11000; N], [10000; N], [0; N]);
    assert!(a.disponible(Madera) <= a.capacidad(Madera));
}

#[test]
fn ase_14_costes_actuales_de_edificios_y_mejoras_sin_duplicados_ni_fracciones() {
    let r = Reglas::cargar();
    for &tipo in TIPOS {
        let d = r.catalogo.tipo(tipo);
        for costo in std::iter::once(&d.costo).chain(d.niveles.iter().map(|n| &n.costo_mejora)) {
            let mut vistos = [false; N];
            for &(rec, n) in costo {
                assert!(
                    !vistos[rec.indice()] && n >= 0 && n % 1000 == 0,
                    "{tipo:?}: {costo:?}"
                );
                vistos[rec.indice()] = true;
            }
        }
    }
}

//! Auditoría de las fronteras públicas del trazado.
mod comun;
use comun::*;
use trazado::*;

#[test]
fn tra_02_reubicar_sobre_el_centro_conserva_la_ciudad() {
    let mut c = Sim::nueva(2, Perfil::Nucleos, 1).c;
    let antes = c.clone();
    let mut rect = c.piezas()[1].rect;
    rect.col = 0;
    rect.row = 0;
    c.reubicar(
        c.piezas()[1].id,
        Colocacion {
            rect,
            rotado: false,
        },
    );
    assert_eq!(c.piezas(), antes.piezas());
    assert_eq!(c.calles(), antes.calles());
    assert_eq!(c.caminos(), antes.caminos());
}

fn restaurar(c: &Ciudad, piezas: Vec<Pieza>) -> Result<Ciudad, ErrorTrazado> {
    Ciudad::desde_partes(
        c.semilla(),
        *c.params(),
        LAYOUT_VERSION,
        piezas,
        c.recintos().to_vec(),
    )
}

#[test]
fn tra_03_no_restaurar_una_pieza_sin_superficie() {
    let c = Sim::nueva(3, Perfil::Nucleos, 1).c;
    let mut piezas = c.piezas().to_vec();
    piezas[1].rect.ancho = 0;
    assert!(restaurar(&c, piezas).is_err());
}

#[test]
fn tra_04_vector_fijo_de_geometria() {
    assert_eq!(hash(0, "x", &[]), 0x3382_62d8_f096_398f);
}

#[test]
fn tra_09_una_vivienda_de_una_celda_no_puede_ocupar_dos() {
    let mut s = Sim::nueva(9, Perfil::Nucleos, 1);
    let pedido = s.pedido(T_VIVIENDA, s.sig_id);
    assert_eq!(pedido.huella, Huella::new(1, 1));
    let mayor = Pedido {
        huella: Huella::new(2, 1),
        ..pedido.clone()
    };
    let sitio = s.c.siguiente_sitio(&mayor).unwrap();
    s.c.clone().colocar(&mayor, sitio).unwrap();
    assert!(s.c.colocar(&pedido, sitio).is_err());
    assert!(s.c.pieza(pedido.id).is_none());
}

#[test]
fn tra_10_id_repetido_no_altera_la_red() {
    let mut s = Sim::nueva(10, Perfil::Nucleos, 1);
    let pedido = s.pedido(T_VIVIENDA, 1);
    assert!(s.c.siguiente_sitio(&pedido).is_some());
    let antes = s.c.clone();
    assert!(s.c.colocar_siguiente(&pedido).is_none());
    assert_eq!(s.c.piezas(), antes.piezas());
    assert_eq!(s.c.calles(), antes.calles());
}

#[test]
fn tra_11_fundar_con_centro_mayor_que_la_ventana_no_debe_abortar() {
    let e = EntradaFundacion {
        semilla: 11,
        params: Parametros::default(),
        perfil: Perfil::Nucleos,
        primer_id: 1,
        centro: TipoPieza {
            huella: Huella::new(201, 4),
            ..CENTRO
        },
        vivienda: VIVIENDA,
        granja: GRANJA,
    };
    let _ = Ciudad::fundar(&e);
}

#[test]
fn tra_06_08_19_20_21_recintos_sin_filtrar_semillas() {
    let p = ParametrosMuralla {
        franja_de_ronda: 1,
        paso_torres: [0, 8, 5],
        puertas_maximas: 4,
        ancho_maximo_puerta: 2,
        desplazamiento_maximo_puerta: 3,
    };
    let mut rechazadas = Vec::new();
    for k in 0..20 {
        let mut s = ciudad_de(100 + k, Perfil::TODOS[k as usize % 4], 35 + 5 * k as usize);
        verificar(&s.c, s.radio());
        let t = match trazar_recinto(&s.c, &p, 1) {
            Ok(t) => t,
            Err(ErrorMuralla::NoSePuedeCerrar) => {
                rechazadas.push(s.c.semilla());
                continue;
            }
            Err(e) => panic!("semilla {}: {e:?}", s.c.semilla()),
        };
        assert!((1..=4).contains(&t.puertas()));
        assert!(aberturas(&t.celdas).iter().all(|a| a.len() <= 2));
        s.c.set_recintos(vec![Recinto::desde_celdas(
            &t.celdas,
            &t.red_de_puertas,
            t.tras_pieza,
            true,
        )]);
        verificar(&s.c, s.radio());
        let copia = restaurar(&s.c, s.c.piezas().to_vec()).unwrap();
        verificar(&copia, s.radio());
        assert_eq!(copia.calles(), s.c.calles());
        assert_eq!(copia.caminos(), s.c.caminos());
    }
    assert_eq!(rechazadas, [117]);
}

#[test]
fn tra_12_rechazar_intervalo_de_filas_invertido_al_cargar() {
    let c = Sim::nueva(12, Perfil::Nucleos, 1).c;
    let p = Parametros {
        largo_fila_min: 8,
        largo_fila_max: 3,
        ..*c.params()
    };
    assert!(Ciudad::desde_partes(12, p, LAYOUT_VERSION, c.piezas().to_vec(), vec![]).is_err());
}

#[test]
fn tra_17_un_corredor_de_una_celda_requiere_presupuesto() {
    let s = Sim::nueva(17, Perfil::Nucleos, 1);
    let pedido = s.pedido(T_VIVIENDA, s.sig_id);
    let centro = s.c.piezas()[0].clone();
    let conectar = |cap| {
        let p = Parametros {
            cap_corredor_urbano: cap,
            ..*s.c.params()
        };
        let mut c =
            Ciudad::desde_partes(17, p, LAYOUT_VERSION, vec![centro.clone()], vec![]).unwrap();
        let col = c
            .calles()
            .iter()
            .filter(|x| x.row == 0)
            .map(|x| x.col)
            .max()
            .unwrap();
        let sitio = Colocacion {
            rect: Rect::new(col + 2, 0, 1, 1),
            rotado: false,
        };
        let puente = Celda::new(col + 1, 0);
        assert!(!c.es_calle(puente));
        c.colocar(&pedido, sitio).is_ok() && c.es_calle(puente)
    };
    assert!(conectar(1));
    assert!(!conectar(0));
}

#[test]
fn tra_18_23_coordenada_extrema_se_rechaza_sin_desbordar() {
    let mut s = Sim::nueva(23, Perfil::Nucleos, 1);
    let pedido = s.pedido(T_VIVIENDA, s.sig_id);
    let sitio = Colocacion {
        rect: Rect::new(i32::MAX, 0, 1, 1),
        rotado: false,
    };
    assert_eq!(
        s.c.colocar(&pedido, sitio),
        Err(ErrorTrazado::FueraDeVentana)
    );
}

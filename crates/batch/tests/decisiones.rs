use asentamiento::asentamiento::{Asentamiento, Exterior, SitiosLibres};
use asentamiento::catalogo::Tipo;
use asentamiento::datos::{por, Reglas, UNO};
use asentamiento::edificio::{Edificio, Estado};
use asentamiento::produccion::Fuentes;
use asentamiento::recurso::{Recurso, TODOS};
use base::{Mil, MS_POR_MINUTO};
use std::collections::BTreeMap;
use trazado::ClaseCelda;
use comercio::flota::{cupos, FactoresCiudad};

struct Veta;
impl Fuentes for Veta {
    fn densidad_parcela(&self, _: u32) -> i64 {
        UNO
    }
    fn extraer(&mut self, _: u32, pedido: Mil) -> Mil {
        pedido
    }
}

const METRICAS: [&str; 14] = ["trigo", "oro", "poblacion", "orden", "talleres", "-muralla", "comercio", "comision", "-recluta", "guarnicion", "caravanas", "carros", "carga", "velocidad"];

fn simular(r: &Reglas, m: &militar::datos::Reglas, c: &comercio::datos::Reglas, decisiones: &[&str]) -> [i64; 14] {
    let mut a = Asentamiento::fundar(r, 0, &r.materiales_iniciales, r.viviendas_iniciales);
    (a.nivel, a.medidor.nivel_actual) = (5, 5);
    for d in decisiones {
        a.elegir_decision(r, d).unwrap();
    }
    for &rec in TODOS.iter() {
        a.almacen.ampliar(rec, 100_000_000);
        a.almacen.poner(rec, 5_000_000);
    }
    (a.poblacion.pesants, a.poblacion.artesanos, a.poblacion.nobleza) = (30, 10, 0);
    a.auto_pausada = true;
    for (i, tipo) in [Tipo::Granja, Tipo::Granja, Tipo::Fundicion, Tipo::Barracon, Tipo::GaleriaDeTiro, Tipo::Mercado].into_iter().enumerate() {
        a.edificios.push(Edificio::nuevo(900 + i as u32, tipo, Estado::Activo));
    }
    let (mut sitios, mut veta) = (SitiosLibres, Veta);
    let mut x = Exterior { reglas: r, fuentes: &mut veta, sitios: &mut sitios, fertilidad: UNO, tiene_tecnologia: &|_| true, factor_tecnologia: &|_| UNO, nivel_faccion: 1, maravilla_desbloqueada: false, estatuas_permitidas: 0, es_capital: true, sin_gobernador: false, vasalla: false, faccion_tiene_gran_fundicion: false, ciudadanos: 0, distancia_capital: 0, comida_guarnicion: vec![], nutrido: Default::default(), felicidad_extra: UNO, nobleza_extra: UNO, recaudacion_extra: UNO, ocupacion_conquista: false, aedas_residentes: 0, valor_guarnicion: 0, campamentos: 0, cupo_para_recuperar: true, batalla_abierta: false, importado_24h: &|_| 0 };
    for minuto in 1..=60 {
        a.avanzar_hasta(minuto * MS_POR_MINUTO, &mut x);
    }
    let muralla: i64 = a.coste_de_muralla(r, r.muralla.coste_de_celda(ClaseCelda::Muro, 1)).iter().map(|&(_, n)| n).sum();
    let f = FactoresCiudad::de(&a, r);
    let cupo = cupos(&r.catalogo, &c.flota, Some(2), None, &f);
    let espacio = r.catalogo.tipo(Tipo::Mercado).nivel(1).unwrap().espacio_comercio;
    [
        a.almacen.cantidad(Recurso::Trigo),
        a.almacen.cantidad(Recurso::Oro),
        a.poblacion.total(),
        a.orden.calculo.estructural,
        a.almacen.cantidad(Recurso::LingoteCobre) + a.almacen.cantidad(Recurso::LingoteBronce),
        -muralla,
        por(espacio, a.factor(r, "factorEspacioComercio")),
        f.comision_externa,
        -a.factor(r, "factorCostoReclutamiento"),
        militar::guarnicion::cupo(m, &a.edificios, 1, a.factor(r, "factorCupoGuarnicion")),
        i64::from(cupo.caravanas),
        i64::from(cupo.carros),
        f.capacidad,
        f.velocidad,
    ]
}

#[test]
fn en_las_96_ciudades_ninguna_opcion_gana_siempre_a_las_de_su_nivel() {
    let r = Reglas::cargar();
    let (m, c) = (militar::datos::Reglas::cargar(), comercio::datos::Reglas::cargar());
    let niveles: Vec<Vec<&str>> = (1..=5).map(|n| r.decisiones.catalogo.iter().filter(|d| d.nivel == n).map(|d| d.id.as_str()).collect()).collect();
    let mut ciudades: Vec<Vec<&str>> = vec![vec![]];
    for opciones in &niveles {
        ciudades = ciudades.iter().flat_map(|c| opciones.iter().map(move |o| [c.as_slice(), &[*o]].concat())).collect();
    }
    assert_eq!(ciudades.len(), 96);
    let medidas: BTreeMap<Vec<&str>, [i64; 14]> = ciudades.iter().map(|x| (x.clone(), simular(&r, &m, &c, x))).collect();

    println!("{:<15}{}", "opcion", METRICAS.map(|x| format!("{x:>12}")).join(""));
    for opcion in niveles.iter().flatten() {
        let con: Vec<_> = medidas.iter().filter(|(c, _)| c.contains(opcion)).map(|(_, v)| v).collect();
        let media: [String; 14] = std::array::from_fn(|i| format!("{:>12}", con.iter().map(|v| v[i]).sum::<i64>() / con.len() as i64));
        println!("{opcion:<15}{}", media.join(""));
    }

    let gana = |nivel: usize, x: &str, y: &str| {
        let mut mejor = false;
        let siempre = medidas.iter().filter(|(c, _)| c[nivel] == x).all(|(c, vx)| {
            let mut otra = c.clone();
            otra[nivel] = y;
            let vy = &medidas[&otra];
            mejor |= vx.iter().zip(vy).any(|(a, b)| a > b);
            vx.iter().zip(vy).all(|(a, b)| a >= b)
        });
        siempre && mejor
    };
    let mut dominios = vec![];
    for (nivel, opciones) in niveles.iter().enumerate() {
        for x in opciones {
            for y in opciones.iter().filter(|y| *y != x) {
                if gana(nivel, x, y) {
                    dominios.push(format!("{x} gana siempre a {y}"));
                }
            }
        }
    }
    println!("{dominios:?}");
    assert_eq!(dominios, Vec::<String>::new());
}

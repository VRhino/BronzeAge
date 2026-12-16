//! Un asentamiento fundado vive varios días de mundo, minuto a minuto, con un mundo de pruebas (un bosque, un nodo de piedra y
//! uno de ganado). Se vigilan los invariantes de Economia_Construccion §15 y que la economía arranque sola: Leñera, Viviendas,
//! crecimiento y, con el pueblo de cantera y la aldea agrícola que levanta el jugador, la subida al nivel 2.

use asentamiento::asentamiento::{Ascenso, Asentamiento, Evento, Exterior, Gratuito, Sitios, Urbano};
use asentamiento::catalogo::Tipo;
use asentamiento::datos::{Reglas, UNO};
use asentamiento::edificio::{Edificio, Edificios, Estado, Fuente};
use asentamiento::produccion::Fuentes;
use asentamiento::pueblos::Cultivo;
use asentamiento::recurso::{Recurso, TODOS};
use base::{Instante, Mil, Punto, MS_POR_MINUTO};
use std::collections::HashMap;

/// El mundo de pruebas: nodos con stock que se regeneran a los 10 minutos de agotarse y parcelas de bosque.
struct Mundo {
    stock: HashMap<u32, (Mil, Mil)>,
    vacio_desde: HashMap<u32, Instante>,
    ahora: Instante,
}

impl Fuentes for Mundo {
    fn densidad_parcela(&self, _: u32) -> i64 {
        800_000
    }
    fn extraer(&mut self, nodo: u32, pedido: Mil) -> Mil {
        let (stock, inicial) = self.stock[&nodo];
        if stock == 0 {
            match self.vacio_desde.get(&nodo) {
                Some(&desde) if self.ahora - desde >= 10 * MS_POR_MINUTO => {
                    self.vacio_desde.remove(&nodo);
                    self.stock.insert(nodo, (inicial, inicial));
                }
                None => {
                    self.vacio_desde.insert(nodo, self.ahora);
                    return 0;
                }
                _ => return 0,
            }
        }
        let (stock, inicial) = self.stock[&nodo];
        let sale = pedido.min(stock);
        self.stock.insert(nodo, (stock - sale, inicial));
        sale
    }
}

/// Un bosque con 6 parcelas (el nodo de piedra, el 1, es del pueblo de cantera); todo lo demás cabe siempre.
struct Terreno {
    parcelas_libres: Vec<u32>,
}

impl Sitios for Terreno {
    fn proponer(&mut self, tipo: Tipo, _: &Urbano, _: &mut u32, _: &mut Vec<Gratuito>) -> Option<Option<Fuente>> {
        match tipo {
            Tipo::Lenera => self.parcelas_libres.first().map(|&p| Some(Fuente::Parcela(p))),
            Tipo::Cantera | Tipo::Mina | Tipo::MinaCobre | Tipo::MinaEstano | Tipo::MinaHierro => None,
            _ => Some(None),
        }
    }
    fn tomar(&mut self, _: u32, tipo: Tipo, fuente: Option<Fuente>, _: &Urbano, _: &mut u32) -> Option<Vec<Gratuito>> {
        match (tipo, fuente) {
            (Tipo::Lenera, Some(Fuente::Parcela(p))) => self.parcelas_libres.retain(|&x| x != p),
            _ => {}
        }
        Some(vec![])
    }
}

fn correr(dias: i64, semilla_hambre: bool) -> (Asentamiento, Vec<(i64, Evento)>) {
    correr_con(dias, semilla_hambre, None)
}

/// Como [`correr`]; con `apagar_en`, el Gobernador apaga la auto-construcción en ese minuto.
fn correr_con(dias: i64, semilla_hambre: bool, apagar_en: Option<i64>) -> (Asentamiento, Vec<(i64, Evento)>) {
    let reglas = Reglas::cargar();
    let materiales: Vec<(Recurso, Mil)> = vec![(Recurso::Madera, 150_000), (Recurso::Piedra, 60_000), (Recurso::Trigo, 100_000), (Recurso::Oro, 100_000)];
    let mut a = Asentamiento::fundar(&reglas, 0, &materiales, reglas.viviendas_iniciales);
    // Con la fundación de hoy el trigo no llena el almacén en 10 días y nadie pide el Granero: se parte de uno hecho, que es lo que la plaza mejora sola al llegar al nivel 2.
    a.edificios.push(Edificio::nuevo(a.siguiente_edificio, Tipo::Granero, Estado::Activo));
    a.siguiente_edificio += 1;
    if semilla_hambre {
        a.almacen.poner(Recurso::Trigo, 0);
        a.edificios.retain(|e| e.tipo != Tipo::Granja);
        a.auto_pausada = true;
    }
    let mut mundo = Mundo { stock: HashMap::from([(1, (1_000_000, 1_000_000))]), vacio_desde: HashMap::new(), ahora: 0 };
    let mut terreno = Terreno { parcelas_libres: (0..6).collect() };
    let sin_tecnologia = |_: &str| false;
    let sin_bonus = |_: Recurso| UNO;
    let mut eventos = vec![];
    let mut anterior_nivel = a.nivel;
    for minuto in 1..=dias * 1440 {
        let t = minuto * MS_POR_MINUTO;
        mundo.ahora = t;
        if apagar_en == Some(minuto) {
            assert!(a.alternar_auto_construccion(true));
        }
        // La carne llega de fuera (comprada): sin ella la plaza cobra el mínimo de impuestos y no puede subir al nivel 2 (Economia_Construccion §9.2b y Economia_Construccion §11.2).
        if !semilla_hambre {
            a.almacen.poner(Recurso::Carne, 1_000_000);
        }
        let mut x = Exterior {
            reglas: &reglas,
            fuentes: &mut mundo,
            sitios: &mut terreno,
            fertilidad: UNO,
            tiene_tecnologia: &sin_tecnologia,
            factor_tecnologia: &sin_bonus,
            nivel_faccion: 1,
            maravilla_desbloqueada: false,
            estatuas_permitidas: 0,
            es_capital: true,
            faccion_tiene_gran_fundicion: false,
            ciudadanos: 1,
            distancia_capital: 0,
            comida_guarnicion: vec![],
            nutrido: Default::default(),
            felicidad_extra: UNO,
            nobleza_extra: UNO,
            recaudacion_extra: UNO,
            ocupacion_conquista: false,
            aedas_residentes: 0,
            valor_guarnicion: 0,
            campamentos: 0,
            cupo_para_recuperar: true,
            importado_24h: &|_| 0,
        };
        let mut ev = a.avanzar_hasta(t, &mut x);
        // El jugador levanta primero el pueblo de cantera (la piedra del mantenimiento del nivel 2 ya no sale de la plaza) y luego la aldea
        // agrícola, cada uno en cuanto la plaza puede pagarlo: aquí los materiales salen del almacén y llegan a la obra al instante, y el acarreo
        // vuelca lo extraído en la plaza cada minuto (sin columna ni carro, que son del núcleo).
        let carro = vec![(Recurso::Madera, 20_000), (Recurso::Oro, 12_000)];
        let (cantera, aldea) = (Asentamiento::costo_de_pueblo(&reglas, Tipo::Cantera, &carro), Asentamiento::costo_de_aldea(&reglas, &carro));
        if a.pueblos.is_empty() && a.almacen.tiene(&cantera) && a.iniciar_pueblo(&reglas, &sin_tecnologia, 1, Tipo::Cantera, 1, &carro, &mut ev).is_ok() {
            a.almacen.pagar(&cantera);
            let requerido = a.pueblos[0].falta();
            a.entregar_a_pueblo(t, &reglas, 1, &requerido, &mut ev).expect("todo entregado");
        }
        if a.pueblos.len() == 1 && a.almacen.tiene(&aldea) && a.iniciar_aldea(&reglas, 2, Punto::new(5_000, 0), UNO, Cultivo::Trigo, a.nivel, &carro, &mut ev).is_ok() {
            a.almacen.pagar(&aldea);
            let requerido = a.pueblos[1].falta();
            a.entregar_a_pueblo(t, &reglas, 2, &requerido, &mut ev).expect("todo entregado");
        }
        if let Some(p) = a.pueblos.iter_mut().find(|p| p.tipo == Tipo::Cantera) {
            let sacado = p.almacen.quitar(Recurso::Piedra, p.almacen.cantidad(Recurso::Piedra));
            a.almacen.agregar(Recurso::Piedra, sacado);
            a.registrar_acarreo(t, Recurso::Piedra, sacado);
        }
        // Un bot pide la subida en cuanto puede.
        if a.ascenso.is_none() && minuto % 60 == 0 {
            let _ = a.solicitar_ascenso(t, &reglas, false, &mut ev);
        }
        for e in ev {
            eventos.push((minuto, e));
        }
        // Invariantes de §15.
        for &r in TODOS.iter() {
            assert!(a.almacen.cantidad(r) >= 0 && a.almacen.cantidad(r) <= a.almacen.capacidad(r), "almacén fuera de rango: {r:?} en el minuto {minuto}");
        }
        assert!(a.poblacion.pesants >= 0 && a.poblacion.artesanos >= 0 && a.poblacion.nobleza >= 0);
        assert!((0..=100_000).contains(&a.medidor.valor), "medidor {} en el minuto {minuto}", a.medidor.valor);
        assert!(a.nivel >= anterior_nivel && a.nivel_actual() <= a.nivel, "el nivel nunca baja y el operativo no pasa del alcanzado");
        anterior_nivel = a.nivel;
        if a.destruido {
            break;
        }
    }
    (a, eventos)
}

fn primer(ev: &[(i64, Evento)], f: impl Fn(&Evento) -> bool) -> Option<i64> {
    ev.iter().find(|(_, e)| f(e)).map(|(m, _)| *m)
}

#[test]
fn la_economia_arranca_sola_y_sube_al_nivel_2_sin_romper_ningun_invariante() {
    let (a, ev) = correr(10, false);
    assert!(!a.destruido, "no cae en ruinas");
    let leñera = primer(&ev, |e| matches!(e, Evento::EdificioCompletado { tipo: Tipo::Lenera, .. }));
    let cantera = primer(&ev, |e| matches!(e, Evento::PuebloCompletado { id: 1 }));
    let ascenso = primer(&ev, |e| matches!(e, Evento::AscensoIniciado { objetivo: 2, .. }));
    let nivel2 = primer(&ev, |e| matches!(e, Evento::NivelSubio { nivel: 2 }));
    println!("Leñera {leñera:?} · Cantera {cantera:?} · ascenso pedido {ascenso:?} · nivel 2 {nivel2:?} (minutos)");
    println!("pesants {} · viviendas {} · edificios {}", a.poblacion.pesants, a.edificios.en_cualquier_estado(Tipo::Vivienda), a.edificios.len());
    assert!(leñera.is_some() && cantera.is_some(), "construye su Leñera solo y el pueblo de cantera se levanta");
    assert!(nivel2.is_some_and(|m| m < 10 * 1440), "sube al nivel 2 dentro de los 10 días");
    assert_eq!(a.nivel, 2);
    let _: Option<Ascenso> = a.ascenso;
}

/// Pedido del autor del 2026-11-04: con la auto-construcción apagada en la plaza tampoco arrancan las mejoras automáticas (antes la pausa
/// solo paraba la detección de necesidades y las mejoras seguían lanzándose solas).
#[test]
fn con_la_auto_construccion_apagada_no_arranca_ninguna_mejora_automatica() {
    let mejoras = |ev: &[(i64, Evento)]| ev.iter().filter(|(_, e)| matches!(e, Evento::MejoraIniciada { .. })).map(|(m, _)| *m).collect::<Vec<_>>();
    let encendida = mejoras(&correr_con(10, false, None).1);
    println!("mejoras automáticas (minutos): {encendida:?}");
    let apagar = encendida[0];
    // La que ya estaba encolada y pagada (la de ese minuto) sigue su curso; ninguna nueva se encola.
    assert!(encendida.iter().any(|&m| m > apagar), "encendida, la plaza sigue mejorando sola sus edificios");
    let apagada = mejoras(&correr_con(10, false, Some(apagar)).1);
    assert!(apagada.iter().all(|&m| m <= apagar), "apagada, ninguna mejora automática nueva: {apagada:?}");
}

#[test]
fn es_determinista() {
    let (a, ev) = correr(3, false);
    let (b, ev2) = correr(3, false);
    assert_eq!(ev, ev2);
    assert_eq!((a.poblacion, a.edificios.len()), (b.poblacion, b.edificios.len()));
}

#[test]
fn sin_trigo_ni_granja_la_gente_muere_y_la_nutricion_llega_a_cero() {
    let (a, ev) = correr(1, true);
    assert_eq!(a.medidor.nivel_actual, 1);
    assert!(a.poblacion.pesants < 60, "la población se ha reducido: {}", a.poblacion.pesants);
    assert!(primer(&ev, |e| matches!(e, Evento::Hambruna { .. })).is_some());
}

/// Un minuto de una plaza en un mundo sin yacimientos ni sitios (solo importa la comida y el hambre).
fn paso_de_hambre(a: &mut Asentamiento, reglas: &Reglas, minuto: i64) -> Vec<Evento> {
    let (mut mundo, mut terreno) = (Mundo { stock: HashMap::new(), vacio_desde: HashMap::new(), ahora: 0 }, Terreno { parcelas_libres: vec![] });
    let (sin_tecnologia, sin_bonus) = (|_: &str| false, |_: Recurso| UNO);
    let mut x = Exterior {
        reglas,
        fuentes: &mut mundo,
        sitios: &mut terreno,
        fertilidad: UNO,
        tiene_tecnologia: &sin_tecnologia,
        factor_tecnologia: &sin_bonus,
        nivel_faccion: 1,
        maravilla_desbloqueada: false,
        estatuas_permitidas: 0,
        es_capital: true,
        faccion_tiene_gran_fundicion: false,
        ciudadanos: 1,
        distancia_capital: 0,
        comida_guarnicion: vec![],
        nutrido: Default::default(),
        felicidad_extra: UNO,
        nobleza_extra: UNO,
        recaudacion_extra: UNO,
        ocupacion_conquista: false,
        aedas_residentes: 0,
        valor_guarnicion: 0,
        campamentos: 0,
        cupo_para_recuperar: true,
        importado_24h: &|_| 0,
    };
    a.avanzar_hasta(minuto * MS_POR_MINUTO, &mut x)
}

#[test]
fn el_molino_y_el_horno_no_traen_artesanos_y_la_quesera_si() {
    // El molino y el horno son de pesants para pesants (autor, 2026-11-08): con ellos solos la plaza no tiene artesanos. Cualquier taller de artesanos los trae.
    let reglas = Reglas::cargar();
    let mut a = Asentamiento::fundar(&reglas, 0, &[(Recurso::Trigo, 100_000)], 3);
    a.auto_pausada = true;
    for (id, tipo) in [(90, Tipo::Molino), (91, Tipo::Horno), (92, Tipo::Vivienda)] {
        a.edificios.push(asentamiento::edificio::Edificio::nuevo(id, tipo, asentamiento::edificio::Estado::Activo));
    }
    let ev = paso_de_hambre(&mut a, &reglas, 1);
    assert!(!ev.iter().any(|e| matches!(e, Evento::PrimerosArtesanos)) && a.poblacion.artesanos == 0, "artesanos {}: {ev:?}", a.poblacion.artesanos);
    a.edificios.push(asentamiento::edificio::Edificio::nuevo(93, Tipo::Quesera, asentamiento::edificio::Estado::Activo));
    let ev = paso_de_hambre(&mut a, &reglas, 2);
    assert!(ev.iter().any(|e| matches!(e, Evento::PrimerosArtesanos)) && a.poblacion.artesanos == 1, "artesanos {}: {ev:?}", a.poblacion.artesanos);
}

#[test]
fn tras_tocar_cero_de_nutricion_la_plaza_no_crece_hasta_recuperar_cuarenta() {
    let reglas = Reglas::cargar();
    let mut a = Asentamiento::fundar(&reglas, 0, &[(Recurso::Oro, 100_000)], reglas.viviendas_iniciales);
    a.edificios.retain(|e| e.tipo != Tipo::Granja);
    a.auto_pausada = true;
    // Sin trigo la cobertura media cae y la hambruna gasta la nutrición (unos 720 minutos). Al tocar 0 entra en recuperación.
    let mut minuto = 0;
    while !a.poblacion.recuperando {
        minuto += 1;
        assert!(minuto < 1000, "la nutrición {} no llega a 0", a.poblacion.nutricion);
        paso_de_hambre(&mut a, &reglas, minuto);
    }
    assert_eq!(a.poblacion.nutricion, 0);

    // Llega la comida: el primer minuto la cobertura instantánea basta para que no muera nadie más, la media tarda 15 minutos en llegar al 100 % y entonces la
    // nutrición sube 0,25 por minuto hasta 40; en todo ese tiempo la población queda quieta.
    a.almacen.poner(Recurso::Trigo, 1_000_000);
    let quietos = a.poblacion.pesants;
    while a.poblacion.recuperando {
        minuto += 1;
        assert!(minuto < 1400, "la nutrición {} no llega a 40", a.poblacion.nutricion);
        let ev = paso_de_hambre(&mut a, &reglas, minuto);
        assert!(!ev.iter().any(|e| matches!(e, Evento::Hambruna { .. })), "con la cobertura instantánea completa no muere nadie");
        assert_eq!(a.poblacion.pesants, quietos, "minuto {minuto}, nutrición {}", a.poblacion.nutricion);
    }
    assert_eq!(a.poblacion.nutricion, reglas.poblacion.hambre.umbral_recuperacion);
    for _ in 0..30 {
        minuto += 1;
        paso_de_hambre(&mut a, &reglas, minuto);
    }
    assert!(a.poblacion.pesants > quietos, "crece de nuevo: {} frente a {quietos}", a.poblacion.pesants);
}

#[test]
fn la_nutricion_baja_lo_que_fabrican_los_talleres_de_la_plaza() {
    let reglas = Reglas::cargar();
    let fabricado = |nutricion: Mil| {
        let mut a = Asentamiento::fundar(&reglas, 0, &[(Recurso::Trigo, 100_000)], 3);
        a.auto_pausada = true;
        a.edificios.push(asentamiento::edificio::Edificio::nuevo(90, Tipo::Fundicion, asentamiento::edificio::Estado::Activo));
        (a.poblacion.artesanos, a.poblacion.nutricion) = (50, nutricion);
        a.almacen.poner(Recurso::Cobre, 300_000);
        paso_de_hambre(&mut a, &reglas, 1);
        a.almacen.disponible(Recurso::LingoteCobre)
    };
    // La banda [0, 20) multiplica por 0,75 el techo de 5 lingotes por minuto.
    assert_eq!((fabricado(100_000), fabricado(10_000)), (5_000, 3_750));
}

/// Un mundo que anota lo que le dicen que se fabricó (`Fuentes::fabricado`, los logros `fabricado.*` del sistema 6).
#[derive(Default)]
struct Taller {
    fabricado: Vec<(Recurso, Mil)>,
}

impl Fuentes for Taller {
    fn densidad_parcela(&self, _: u32) -> i64 {
        0
    }
    fn extraer(&mut self, _: u32, _: Mil) -> Mil {
        0
    }
    fn fabricado(&mut self, recurso: Recurso, cantidad: Mil) {
        self.fabricado.push((recurso, cantidad));
    }
}

#[test]
fn el_paso_de_minuto_le_dice_al_mundo_lo_que_fabrican_las_recetas_de_bronce() {
    let reglas = Reglas::cargar();
    // El primer taller del catálogo con una receta de armas de bronce, con lo que esa receta consume y artesanos de sobra.
    let (tipo, nivel, receta) = asentamiento::catalogo::TIPOS
        .iter()
        .flat_map(|&t| reglas.catalogo.tipo(t).niveles.iter().enumerate().map(move |(i, n)| (t, i as u8 + 1, n)))
        .find_map(|(t, i, n)| n.recetas.iter().find(|r| r.produce == Recurso::ArmaBronce).map(|r| (t, i, r.clone())))
        .expect("hay una receta de armas de bronce");
    let mut a = Asentamiento::fundar(&reglas, 0, &[(Recurso::Trigo, 100_000)], 3);
    a.auto_pausada = true;
    let mut taller_de_bronce = asentamiento::edificio::Edificio::nuevo(90, tipo, asentamiento::edificio::Estado::Activo);
    taller_de_bronce.nivel_interno = nivel;
    taller_de_bronce.receta = Some(Recurso::ArmaBronce);
    a.edificios.push(taller_de_bronce);
    a.poblacion.artesanos = 50;
    for &(insumo, _) in &receta.consume_por_unidad {
        a.almacen.poner(insumo, 300_000);
    }
    let mut taller = Taller::default();
    let mut terreno = Terreno { parcelas_libres: vec![] };
    let (con_todo, sin_bonus) = (|_: &str| true, |_: Recurso| UNO);
    let mut x = Exterior {
        reglas: &reglas,
        fuentes: &mut taller,
        sitios: &mut terreno,
        fertilidad: UNO,
        tiene_tecnologia: &con_todo,
        factor_tecnologia: &sin_bonus,
        nivel_faccion: 1,
        maravilla_desbloqueada: false,
        estatuas_permitidas: 0,
        es_capital: true,
        faccion_tiene_gran_fundicion: false,
        ciudadanos: 1,
        distancia_capital: 0,
        comida_guarnicion: vec![],
        nutrido: Default::default(),
        felicidad_extra: UNO,
        nobleza_extra: UNO,
        recaudacion_extra: UNO,
        ocupacion_conquista: false,
        aedas_residentes: 0,
        valor_guarnicion: 0,
        campamentos: 0,
        cupo_para_recuperar: true,
        importado_24h: &|_| 0,
    };
    let antes = a.almacen.disponible(Recurso::ArmaBronce);
    a.avanzar_minuto(MS_POR_MINUTO, &mut x);
    let hecho: Mil = taller.fabricado.iter().filter(|(r, _)| *r == Recurso::ArmaBronce).map(|&(_, n)| n).sum();
    assert!(hecho > 0, "la receta fabricó: {:?}", taller.fabricado);
    assert_eq!(a.almacen.disponible(Recurso::ArmaBronce) - antes, hecho, "el mundo oye exactamente lo que entró en el almacén");
}

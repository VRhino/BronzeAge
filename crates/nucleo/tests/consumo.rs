//! El consumo de las plazas con saciedad en el núcleo (Consumo_Y_Saciedad §2-§6): la población y, después, la guarnición comen de los básicos a partes iguales, la ración de
//! la guarnición dividida por la saciedad de la plaza, y lo que comen cuenta en la tendencia «+N/min» de cada recurso. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;
use asentamiento::Recurso::{self, *};
use asentamiento::datos::{por, razon, UNO};
use asentamiento::poblacion::PoliticaAlimentaria;
use base::{Mil, MS_POR_MINUTO};
use comun::real::{fundar, mundo, sitio_rico, M};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas};

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;

/// Ración de trigo por soldado y minuto de la prueba (la de las pruebas de guarnición de `heroes.rs`): con la de serie la Granja llenaba el almacén.
const RACION: Mil = 4_000;

/// Una plaza de «ana» con 30 soldados en guarnición (los leñadores que reclutó su héroe y puso en la guarnición) y 25 de milicia en la base del héroe, que no comen.
fn plaza_con_guarnicion(m: &M) -> (Nucleo, u64) {
    let mut reglas = Reglas::default();
    // Sin acoso ni anillo de bandidos: esto mide otra cosa.
    let b = &mut std::sync::Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    std::sync::Arc::make_mut(&mut reglas.economia.militar).militar.racion_por_soldado = RACION;
    let mut n = Nucleo::nuevo(Arranque { reglas, ajustes: Ajustes::default(), semilla: 7, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) });
    let p = sitio_rico(&n, &m.0, 0, 1);
    let a = fundar(&mut n, "ana", 1, p);
    n.avanzar_hasta(24 * HORA);
    let mut cuenta = 0;
    let mut orden = |n: &mut Nucleo, c: Comando| {
        cuenta += 1;
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("ana", &format!("o{cuenta}"), c).de_admin());
        assert!(r.aceptada(), "{r:?}");
        r
    };
    orden(&mut n, Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
    let h = orden(&mut n, Comando::CrearHeroe { cuenta: "ana".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    orden(&mut n, Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
    orden(&mut n, Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(a as u32)) });
    orden(&mut n, Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(a as u32) });
    // Solo come la guarnición (2026-12-02): con un Barracón (cupo de 7 por héroe) los leñadores pasan de la base del héroe a la guarnición; la milicia se queda en la base y no come.
    orden(&mut n, Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 2 });
    orden(&mut n, Comando::DarRecursos { asentamiento: a, recurso: Madera, cantidad: 1_000_000 });
    orden(&mut n, Comando::AnadirEdificio { asentamiento: a, tipo: asentamiento::catalogo::Tipo::Barracon });
    while !n.economia(a).unwrap().edificios.iter().any(|x| x.tipo == asentamiento::catalogo::Tipo::Barracon && x.activo()) {
        let t = n.ahora();
        n.avanzar_hasta(t + HORA);
    }
    let lenadores = n.heroe(h).unwrap().heroe.escuadra_de(Tropa::Lenadores).expect("nace con sus levas").id;
    orden(&mut n, Comando::ReclutarTropa { asentamiento: a, heroe: h, tropa: Tropa::MiliciaLanceros });
    orden(&mut n, Comando::AsignarGuarnicion { heroe: h, escuadra: lenadores });
    (n, a)
}

fn dar(n: &mut Nucleo, plaza: u64, recurso: Recurso, cantidad: Mil) {
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("dar-{recurso:?}"), Comando::DarRecursos { asentamiento: plaza, recurso, cantidad }).de_admin());
    assert!(r.aceptada(), "{r:?}");
}

#[test]
fn la_guarnicion_come_su_racion_dividida_por_la_saciedad_de_la_plaza_de_los_basicos() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    // Dos mundos idénticos hasta que a uno se le da carne: con trigo y carne la saciedad es 1,15; solo con trigo, 1.
    let ((mut sin, a), (mut con, _)) = (plaza_con_guarnicion(m), plaza_con_guarnicion(m));
    dar(&mut con, a, Carne, 1_000_000);
    dar(&mut sin, a, Trigo, 7_000_000);
    dar(&mut con, a, Trigo, 7_000_000);
    let soldados = con.soldados_de_guarnicion(a);
    assert_eq!(soldados, 30, "la milicia de la base del héroe no es guarnición");
    let racion = soldados * RACION;
    let reglas = Reglas::default();
    let habitantes = con.economia(a).unwrap().poblacion.total();
    let base = por(habitantes * 1000, reglas.economia.datos.poblacion.consumo_por_habitante);
    let (t, carne_antes) = (con.ahora(), con.economia(a).unwrap().almacen.disponible(Carne));
    sin.avanzar_hasta(t + MIN);
    con.avanzar_hasta(t + MIN);
    let (ts, tc) = (sin.economia(a).unwrap().tendencia, con.economia(a).unwrap().tendencia);
    // Sin saciedad: población y guarnición comen su necesidad entera, toda de trigo.
    assert_eq!(ts.consumido[Trigo.indice()], base + racion);
    // Con la carne, la saciedad es 1,15: la población y la guarnición comen una parte menos, mitad trigo y mitad carne (los dos básicos de la plaza).
    let saciedad = UNO + 150_000;
    let (poblacion, guarnicion) = (razon(base, saciedad), razon(racion, saciedad));
    let comida_de_carne = tc.consumido[Carne.indice()];
    assert!((comida_de_carne - (poblacion + guarnicion) / 2).abs() <= 2, "mitad de lo que comen, de carne: {comida_de_carne}");
    assert!((tc.consumido[Trigo.indice()] + comida_de_carne - (poblacion + guarnicion)).abs() <= 2, "y la otra mitad, de trigo");
    assert_eq!(carne_antes - con.economia(a).unwrap().almacen.disponible(Carne), comida_de_carne, "y sale del almacén");
    assert_eq!(tc.almacen[Carne.indice()], -comida_de_carne, "la tendencia de la carne es lo que se come");
    // 2026-12-02: la tendencia guarda lo que comió cada uno, su necesidad y la saciedad, y la plaza lo enseña tal cual.
    assert_eq!((tc.necesidad_poblacion, tc.necesidad_guarnicion, tc.saciedad), (poblacion, guarnicion, saciedad));
    assert_eq!(tc.comida_poblacion[Carne.indice()] + tc.comida_guarnicion[Carne.indice()], comida_de_carne, "lo comido, repartido entre población y guarnición");
    assert_eq!(tc.comida_poblacion[Trigo.indice()] + tc.comida_guarnicion[Trigo.indice()], tc.consumido[Trigo.indice()]);
    let dentro = nucleo::proyeccion::interior::asentamiento(&con, a).unwrap();
    assert_eq!((dentro.necesidad_poblacion, dentro.necesidad_guarnicion, dentro.saciedad), (poblacion, guarnicion, saciedad));
    assert_eq!(dentro.comida_guarnicion.unwrap().por_id.values().sum::<i64>(), tc.comida_guarnicion.iter().sum::<i64>(), "lo que comió de verdad, no la previsión");
}

/// Heroe_Y_Tropa §12.1: la guarnición cobra al día un cuarto de lo que costó reclutarla (por soldado y banda), del oro de la plaza, repartido por minuto.
#[test]
fn la_guarnicion_cobra_su_sueldo_del_oro_de_la_plaza_un_cuarto_del_precio_de_reclutar_por_dia() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let (mut n, a) = plaza_con_guarnicion(m);
    // Oro de sobra para el día: si el almacén ya está lleno, la orden no cambia nada.
    let t = n.ahora();
    n.aplicar_en(t, Peticion::nueva("admin", "oro", Comando::DarRecursos { asentamiento: a, recurso: Oro, cantidad: 1_000_000 }).de_admin());
    assert_eq!(n.soldados_de_guarnicion(a), 30);
    let mut pagado = 0;
    for minuto in 0..24 * 60 {
        // Con trigo de sobra cada minuto, para que nadie deserte de hambre en el día.
        let t = n.ahora();
        n.aplicar_en(t, Peticion::nueva("admin", &format!("trigo-{minuto}"), Comando::DarRecursos { asentamiento: a, recurso: Trigo, cantidad: 7_000_000 }).de_admin());
        n.avanzar_hasta(t + MIN);
        pagado += n.economia(a).unwrap().tendencia.consumido[Oro.indice()];
    }
    assert_eq!(pagado, 30 * 1_000, "30 leñadores (banda 1: 4 de oro al reclutar) cobran 1 de oro cada uno al día");
}

/// 2026-11-10 (decisión del autor): con la carne pausada (`pausarConsumo`, del Gobernador o el Tesorero) ni la población ni la guarnición la comen: se queda entera en el almacén y el
/// trigo pone lo que falta, igual que en el mundo sin carne. Reanudarla la devuelve a la mesa. Lo que no es un bien de consumo no se pausa, y lo pausado se ve dentro y en la plaza propia.
#[test]
fn con_la_carne_pausada_ni_la_poblacion_ni_la_guarnicion_la_comen_y_el_trigo_pone_lo_que_falta() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let ((mut sin, a), (mut pausada, _)) = (plaza_con_guarnicion(m), plaza_con_guarnicion(m));
    dar(&mut pausada, a, Carne, 1_000_000);
    let orden = |n: &mut Nucleo, id: &str, c: Comando| {
        let t = n.ahora();
        n.aplicar_en(t, Peticion::nueva("admin", id, c).de_admin())
    };
    let pausar = |recurso, pausado| Comando::PausarConsumo { asentamiento: a, recurso, pausado };
    let r = orden(&mut pausada, "p1", pausar(Carne, true));
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(orden(&mut pausada, "p2", pausar(Carne, true)).resultado, nucleo::Resultado::SinCambios, "ya estaba pausada");
    let r = orden(&mut pausada, "p3", pausar(Madera, true));
    assert!(format!("{:?}", r.resultado).contains(nucleo::rechazos::CONSUMO_NO_SE_PAUSA), "la madera no se pausa: {r:?}");
    assert_eq!(pausada.economia(a).unwrap().consumo_pausado, vec![Carne]);
    let dentro = nucleo::proyeccion::interior::asentamiento(&pausada, a).unwrap();
    assert_eq!(dentro.consumo_pausado, vec!["carne".to_owned()], "se ve dentro");
    assert_eq!(nucleo::proyeccion::propios::plaza_propia(&pausada, a, Default::default()).consumo_pausado, vec!["carne".to_owned()], "y en la plaza propia");

    // Un minuto: con la carne pausada se come lo mismo que en el mundo sin carne, todo de trigo, y la carne no se mueve.
    let t = pausada.ahora();
    sin.avanzar_hasta(t + MIN);
    pausada.avanzar_hasta(t + MIN);
    let (ts, tp) = (sin.economia(a).unwrap().tendencia, pausada.economia(a).unwrap().tendencia);
    assert_eq!(tp.consumido[Carne.indice()], 0, "ni la población ni la guarnición comen carne");
    assert_eq!(pausada.economia(a).unwrap().almacen.disponible(Carne), 1_000_000, "se queda entera para venderla");
    assert_eq!(tp.consumido[Trigo.indice()], ts.consumido[Trigo.indice()], "el trigo pone lo que pone sin carne");

    // Reanudada, vuelve a comerse.
    let r = orden(&mut pausada, "p5", pausar(Carne, false));
    assert!(r.aceptada(), "{r:?}");
    let t = pausada.ahora();
    pausada.avanzar_hasta(t + MIN);
    assert!(pausada.economia(a).unwrap().tendencia.consumido[Carne.indice()] > 0, "reanudada, se come otra vez");
    assert!(pausada.economia(a).unwrap().consumo_pausado.is_empty());
}

/// Economia_Construccion §9.2: el aceite de sésamo es un bien de consumo más, y `pausarConsumo` lo admite; lo pausado se ve dentro con su id de catálogo.
#[test]
fn el_aceite_de_sesamo_se_pausa_y_se_reanuda_como_los_demas_bienes() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let (mut n, a) = plaza_con_guarnicion(m);
    let pausar = |n: &mut Nucleo, id: &str, pausado| {
        let t = n.ahora();
        n.aplicar_en(t, Peticion::nueva("admin", id, Comando::PausarConsumo { asentamiento: a, recurso: AceiteSesamo, pausado }).de_admin())
    };
    let r = pausar(&mut n, "s1", true);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(n.economia(a).unwrap().consumo_pausado, vec![AceiteSesamo]);
    assert_eq!(nucleo::proyeccion::interior::asentamiento(&n, a).unwrap().consumo_pausado, vec!["aceiteSesamo".to_owned()]);
    assert!(pausar(&mut n, "s2", false).aceptada());
    assert!(n.economia(a).unwrap().consumo_pausado.is_empty());
}

/// Consumo_Y_Saciedad §4: el trigo se pausa como los demás bienes y entonces ni la población ni la guarnición lo comen; con otro básico se alimentan de él y sin nada más
/// la plaza pasa hambre (sin red).
#[test]
fn con_el_trigo_pausado_ni_la_poblacion_ni_la_guarnicion_lo_comen() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let ((mut con_carne, a), (mut sin_nada, _)) = (plaza_con_guarnicion(m), plaza_con_guarnicion(m));
    for n in [&mut con_carne, &mut sin_nada] {
        dar(n, a, Trigo, 7_000_000);
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("admin", "pt", Comando::PausarConsumo { asentamiento: a, recurso: Trigo, pausado: true }).de_admin());
        assert!(r.aceptada(), "{r:?}");
        assert_eq!(n.economia(a).unwrap().consumo_pausado, vec![Trigo]);
    }
    dar(&mut con_carne, a, Carne, 1_000_000);
    let racion = con_carne.soldados_de_guarnicion(a) * RACION;
    let habitantes = con_carne.economia(a).unwrap().poblacion.total();
    let base = por(habitantes * 1000, Reglas::default().economia.datos.poblacion.consumo_por_habitante);
    let t = con_carne.ahora();
    con_carne.avanzar_hasta(t + MIN);
    sin_nada.avanzar_hasta(t + MIN);
    // Solo con carne: único básico, la saciedad es 1,15 y ella pone toda la comida.
    let tc = con_carne.economia(a).unwrap().tendencia;
    assert_eq!(tc.consumido[Trigo.indice()], 0, "el trigo pausado no se toca");
    let esperado = razon(base, UNO + 150_000) + razon(racion, UNO + 150_000);
    assert!((tc.consumido[Carne.indice()] - esperado).abs() <= 2, "la carne pone toda la comida: {} frente a {esperado}", tc.consumido[Carne.indice()]);
    // Sin nada más que comer, la población pasa hambre aunque el almacén tenga trigo.
    let e = sin_nada.economia(a).unwrap();
    assert_eq!(e.tendencia.consumido[Trigo.indice()], 0);
    let cobertura = e.poblacion.cobertura_instantanea(&Reglas::default().economia.datos.poblacion.alimentaria);
    assert_eq!(cobertura, 0, "sin red: no come nada y su cobertura instantánea es 0");
}

/// Economia_Construccion §9.2: la plaza enseña, a quien ve la nutrición, su política y desde cuándo se puede cambiar, el estado alimentario, las coberturas, el tramo de nutrición, la mortalidad,
/// el umbral de recuperación y los multiplicadores. Con Austeridad la recaudación es 0,9 por la del tramo de nutrición; la plaza propia (`FACCION`) lo lleva igual.
#[test]
fn la_plaza_enseña_su_politica_alimentaria_su_estado_y_sus_multiplicadores() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let (mut n, a) = plaza_con_guarnicion(m);
    // Granero lleno: la Granja de la plaza da 2/3 desde el 2026-12-17 y esto mide la cobertura de la política, no la falta de trigo.
    // Con su ventana de cobertura (15 min) ya llena de minutos bien comidos.
    dar(&mut n, a, Recurso::Trigo, 3_000_000);
    let t = n.ahora();
    n.avanzar_hasta(t + 15 * MIN);
    let antes = nucleo::proyeccion::interior::asentamiento(&n, a).unwrap();
    assert_eq!((antes.politica_alimentaria.as_str(), antes.politica_alimentaria_libre_desde_ms, antes.umbral_recuperacion), ("normal", None, 40_000));
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", "pol", Comando::ElegirPoliticaAlimentaria { asentamiento: a, politica: PoliticaAlimentaria::Austeridad }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    n.avanzar_hasta(t + MIN);
    let p = nucleo::proyeccion::interior::asentamiento(&n, a).unwrap();
    assert_eq!((p.politica_alimentaria.as_str(), p.politica_alimentaria_libre_desde_ms), ("austeridad", Some(t + 1440 * MIN)));
    let (tramo, talleres) = (p.tramo_nutricion_desde, p.multiplicador_talleres);
    assert_eq!((tramo, talleres, p.bonus_bonanza, p.mortalidad_activa, p.umbral_recuperacion), (80_000, UNO, UNO, false, 40_000), "nutrición plena: primer tramo, sin Bonanza ni hambre");
    assert_eq!(p.multiplicador_recaudacion, por(UNO, 900_000), "Austeridad: 0,9 de la recaudación del tramo");
    assert_eq!(p.estado_alimentario, "leve", "la cobertura de Austeridad (85 %) es escasez leve");
    assert!((p.cobertura_instantanea - 850_000).abs() < 1_000, "{p:?}");
    assert_eq!(p.multiplicador_crecimiento, 500_000, "escasez leve: crece a la mitad, sin Bonanza");
    let propia = nucleo::proyeccion::propios::plaza_propia(&n, a, Default::default());
    assert_eq!((propia.politica_alimentaria, propia.multiplicador_recaudacion, propia.estado_alimentario), (p.politica_alimentaria, p.multiplicador_recaudacion, p.estado_alimentario));
}

/// La ventana del Estado del cliente (2026-12-07): la plaza enseña lo que pide su mantenimiento por minuto (una plaza sola es su capital: distancia 0) y su mano de obra, pesants
/// (con lo que piden sus pueblos) y artesanos, como los calcula el paso de minuto. La plaza propia (`FACCION`) lo lleva igual.
#[test]
fn la_plaza_enseña_su_mantenimiento_y_su_mano_de_obra() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let (n, a) = plaza_con_guarnicion(m);
    let p = nucleo::proyeccion::interior::asentamiento(&n, a).unwrap();
    let (eco, datos) = (&n.estado().asentamientos[&a].economia, &n.estado().reglas.economia.datos);
    let coste: Vec<(String, Mil)> = eco.coste_mantenimiento(datos, 0).into_iter().filter(|&(_, x)| x != 0).map(|(r, x)| (r.nombre().to_owned(), x)).collect();
    assert!(coste.iter().any(|(r, x)| r == "madera" && *x > 0), "el nivel 1 paga madera: {coste:?}");
    let enviado = p.mantenimiento.clone().unwrap();
    for (r, x) in &coste {
        assert_eq!(enviado.por_id.get(r).copied(), Some(*x), "{r}: {enviado:?}");
    }
    let (mano, pueblos) = eco.mano_de_obra(datos);
    let o = p.mano_de_obra.clone().unwrap();
    assert_eq!((o.ratio_pesants, o.ratio_artesanos, o.requeridos_pesants, o.requeridos_pueblos, o.requeridos_artesanos), (mano.pesants, mano.artesanos, mano.requeridos_pesants, pueblos, mano.requeridos_artesanos));
    assert!(o.requeridos_pesants > 0 && o.ratio_pesants > 0 && o.ratio_pesants <= UNO, "{o:?}");
    let propia = nucleo::proyeccion::propios::plaza_propia(&n, a, Default::default());
    assert_eq!((propia.mantenimiento, propia.mano_de_obra), (p.mantenimiento, p.mano_de_obra));
}

/// La Extracción del cliente (2026-12-07): lo que darían sus Granjas y Leñeras con todos los pesants, con la densidad de cada parcela y la fertilidad de la zona. Por el ratio de
/// pesants es lo que entra de verdad cada minuto (con el almacén sin llenar y sin pueblos que den lo mismo); el catálogo a secas daría de más.
#[test]
fn la_plaza_enseña_lo_que_rinde_su_extraccion_con_todos() {
    let Some(m) = mundo() else {
        eprintln!("sin artefacto de mundo real: se omite");
        return;
    };
    let (n, a) = plaza_con_guarnicion(m);
    let p = nucleo::proyeccion::interior::asentamiento(&n, a).unwrap();
    let eco = &n.estado().asentamientos[&a].economia;
    let con_todos = p.extraccion_con_todos.clone().unwrap();
    let ratio = p.mano_de_obra.clone().unwrap().ratio_pesants;
    let mut vistos = 0;
    for (tipo, r) in [(asentamiento::catalogo::Tipo::Lenera, Madera), (asentamiento::catalogo::Tipo::Granja, Trigo)] {
        let activos: Vec<_> = eco.edificios.iter().filter(|e| e.activo() && e.tipo == tipo).collect();
        if activos.is_empty() || activos.iter().any(|e| e.pausado_por_almacen) || !eco.pueblos.is_empty() {
            continue;
        }
        vistos += 1;
        let enviado = con_todos.por_id.get(r.nombre()).copied().unwrap_or_default();
        let entro = p.almacen[r.nombre()].produccion_por_minuto;
        assert!((por(enviado, ratio) - entro).abs() <= activos.len() as i64, "{r:?}: {enviado} × {ratio} frente a {entro}");
    }
    assert!(vistos > 0, "la plaza de la prueba tiene alguna Granja o Leñera trabajando");
    let propia = nucleo::proyeccion::propios::plaza_propia(&n, a, Default::default());
    assert_eq!(propia.extraccion_con_todos, p.extraccion_con_todos);
}

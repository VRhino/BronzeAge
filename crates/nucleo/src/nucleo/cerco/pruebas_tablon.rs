use super::pruebas::{montar, mundo, Esc, ATACANTE, DEFENSOR};
use super::pruebas_l1::codigo;
use super::pruebas_l4::jugar;
use crate::nucleo::mercado::id32;
use super::*;
use crate::comando::ObjetivoAtaque;
use crate::estado_cercos::{Brecha, Cita, PlazaCercada};
use crate::estado_encargos::{Aceptacion, DuenoEncargo, EncargoDeTablon, ObjetivoEncargo, Paga};
use crate::memoria::Sitio;
use asentamiento::Recurso;
use comercio::caravana::{Caravana, EstadoCaravana};
use militar::catalogo::Tropa;
use militar::heroe::Residencia;

const HORA: Instante = 60 * base::MS_POR_MINUTO;
const U: Mil = base::UNIDAD;

struct Sitiando {
    e: Esc,
    cerco: u64,
    casa: u64,
}

fn residir(e: &mut Esc, heroe: u64, plaza: u64) {
    e.ok("admin", Comando::FijarResidencia { heroe, residencia: Some(Residencia::Asentamiento(id32(plaza))) });
}

fn sitiando(m: &super::pruebas::M) -> Sitiando {
    let mut e = montar(m);
    let casa = e.n.plazas_de(ATACANTE).next().unwrap().id;
    let lider = e.lider;
    e.n.estado.asentamientos.get_mut(&casa).unwrap().cargos.fijar(politica::Cargo::General, Some(lider));
    residir(&mut e, lider, casa);
    let cerco = e.con_cerco(|_| {});
    Sitiando { e, cerco, casa }
}

fn columna_de(e: &Esc, heroe: u64) -> u64 {
    e.n.heroe(heroe).unwrap().columna.unwrap()
}

fn cargar_carro(e: &mut Esc, heroe: u64, recurso: Recurso, n: Mil) {
    let c = columna_de(e, heroe);
    e.n.estado.ejercitos.get_mut(&c).unwrap().columna.carga.insert(recurso, n);
}

fn depositar(s: &mut Sitiando, recurso: Recurso, n: Mil) {
    let (lider, cerco) = (s.e.lider, s.cerco);
    cargar_carro(&mut s.e, lider, recurso, n);
    let ejercito = columna_de(&s.e, lider);
    s.e.ok("leo", Comando::DepositarEnCerco { ejercito, cerco, recurso, cantidad: n });
}

fn puntos(e: &Esc, cerco: u64, defensor: bool, heroe: u64) -> u64 {
    e.n.clasificacion_de_cerco(cerco, defensor).into_iter().find(|(h, _)| *h == heroe).map_or(0, |(_, f)| f.puntos)
}

fn participa(e: &Esc, plaza: u64, heroe: u64) -> u64 {
    e.n.participacion_en(plaza).and_then(|p| p.get(&heroe)).copied().unwrap_or(0)
}

fn colgar(s: &Sitiando, objetivo: ObjetivoEncargo, cantidad: i64, paga: Paga) -> Comando {
    Comando::ColgarEncargo { heroe: s.e.lider, dueno: DuenoEncargo::Cerco(s.cerco), objetivo, cantidad, puestos: 1, plazo: HORA, paga, texto: "a por ello".into() }
}

fn nuevo_en_la_columna(s: &mut Sitiando, cuenta: &str) -> u64 {
    let (lider, posicion, t) = (s.e.lider, s.e.n.cerco(s.cerco).unwrap().posicion, s.e.n.ahora());
    let col = s.e.n.crear_ejercito(t, cuenta, ATACANTE, posicion, 500, 100_000).unwrap();
    let h = s.e.n.ejercito(col).unwrap().columna.lider;
    s.e.pedir("leo", Comando::OrganizarEjercito { heroe: lider, politica: militar::columna::Politica::Aceptar });
    let ejercito = columna_de(&s.e, lider);
    s.e.n.estado.ejercitos.get_mut(&ejercito).unwrap().columna.politica = militar::columna::Politica::Aceptar;
    s.e.ok(cuenta, Comando::UnirseEnCampo { heroe: h, ejercito });
    h
}

#[test]
fn abastecer_guarda_el_resto_y_suma_en_el_momento_y_lo_comido_del_campamento_hay_que_reponerlo() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, casa) = (s.e.lider, s.cerco, s.casa);
    depositar(&mut s, Recurso::Trigo, 150 * U);
    assert_eq!(puntos(&s.e, cerco, false, lider), 0);
    depositar(&mut s, Recurso::Trigo, 50 * U);
    assert_eq!((puntos(&s.e, cerco, false, lider), participa(&s.e, casa, lider)), (10, 10));
    assert_eq!(s.e.hechos("cerco.ayuda").len(), 1);

    let columna = columna_de(&s.e, lider);
    let t = s.e.n.ahora();
    let viveres = &mut s.e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.viveres;
    (viveres.valor_en_t0, viveres.t0) = (0, t);
    s.e.ok("leo", Comando::RepostarEnCerco { heroe: lider, cerco });
    let comido = s.e.n.ejercito(columna).unwrap().columna.viveres.valor_en(t);
    assert!(comido > 0);
    depositar(&mut s, Recurso::Trigo, 200 * U);
    assert_eq!(puntos(&s.e, cerco, false, lider), 10, "lo comido se repone antes de volver a sumar");
    depositar(&mut s, Recurso::Trigo, 400 * U);
    assert_eq!((puntos(&s.e, cerco, false, lider), participa(&s.e, casa, lider)), (30, 30), "600 menos lo comido son dos entregas");
}

#[test]
fn los_materiales_solo_suman_mientras_hagan_falta() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco) = (s.e.lider, s.cerco);
    let pide = |s: &Sitiando| s.e.n.materiales_que_faltan_en_el_campamento(s.e.n.cerco(s.cerco).unwrap());
    assert_eq!(pide(&s).into_iter().collect::<Vec<_>>(), [(Recurso::Madera, 300 * U), (Recurso::Piedra, 150 * U)]);
    depositar(&mut s, Recurso::Piedra, 400 * U);
    assert_eq!(puntos(&s.e, cerco, false, lider), 10, "solo cuentan 150 de piedra");
    depositar(&mut s, Recurso::Madera, 500 * U);
    assert_eq!(puntos(&s.e, cerco, false, lider), 40, "300 de madera más los 50 que sobraron");
    assert!(pide(&s).is_empty());
    depositar(&mut s, Recurso::Madera, 300 * U);
    assert_eq!(puntos(&s.e, cerco, false, lider), 40, "nadie los pide ya");
}

#[test]
fn el_mando_cuelga_hasta_tres_y_su_encargo_se_suma_al_automatico() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, casa, plaza) = (s.e.lider, s.cerco, s.casa, s.e.plaza);
    let trigo = ObjetivoEncargo::Material { recurso: Recurso::Trigo, sitio: Sitio::Plaza(plaza) };
    let c = colgar(&s, trigo, 199 * U, Paga::default());
    assert_eq!(codigo(&s.e.pedir("leo", c)), rechazos::ENCARGO_CIFRAS_INVALIDAS, "no vale pedir una miga");
    s.e.n.estado.asentamientos.get_mut(&plaza).unwrap().forja.fondo = 100;
    for paga in [Paga { medallas_heroe: 1, ..Default::default() }, Paga { monedas: 1, ..Default::default() }] {
        let c = colgar(&s, trigo, 200 * U, paga);
        assert_eq!(codigo(&s.e.pedir("leo", c)), rechazos::ENCARGO_SIN_CUPO, "ni medallas ni monedas del fondo de la cercada");
    }
    let c = colgar(&s, ObjetivoEncargo::Limpieza { campamento: 1 }, 1, Paga::default());
    assert_eq!(codigo(&s.e.pedir("leo", c)), rechazos::ENCARGO_OBJETIVO_INVALIDO);
    let c = colgar(&s, trigo, 200 * U, Paga::default());
    let id = s.e.ok("leo", c).creadas[0];
    for o in [ObjetivoEncargo::Salida, ObjetivoEncargo::Asalto] {
        let c = colgar(&s, o, 1, Paga::default());
        s.e.ok("leo", c);
    }
    let c = colgar(&s, ObjetivoEncargo::Salida, 1, Paga::default());
    assert_eq!(codigo(&s.e.pedir("leo", c)), rechazos::ENCARGO_TOPE_ABIERTOS);
    s.e.ok("leo", Comando::AceptarEncargo { heroe: lider, encargo: id });
    depositar(&mut s, Recurso::Trigo, 200 * U);
    assert_eq!((puntos(&s.e, cerco, false, lider), participa(&s.e, casa, lider)), (20, 20));
    let v = crate::proyeccion::propios::cerco(&s.e.n, s.e.n.cerco(cerco).unwrap(), true, false);
    let fila = &v.clasificacion[0];
    assert_eq!((fila.puntos, fila.abastecer, v.encargos.unwrap().encargos.len(), v.clasificacion_defensora.len()), (20, 1, 2, 0));
    let e = s.e.n.estado();
    let leida = crate::Estado::deserializar(&e.serializar(), &e.reglas, s.e.n.mundo_hash()).expect("la foto se lee");
    assert_eq!(leida.encargos, e.encargos, "los encargos del cerco y la clasificación van en la foto");
    let t = s.e.n.ahora();
    s.e.n.desmontar_cerco(t, cerco, 3);
    s.e.n.cerrar_version(t, false);
    assert!(s.e.n.estado.encargos.encargos.values().all(|e| e.dueno != DuenoEncargo::Cerco(cerco)) && s.e.n.clasificacion_de_cerco(cerco, false).is_empty());
    let h = s.e.hechos("cerco.acabado");
    let primeros = h[0].valores.iter().find(|(k, _)| *k == "primeros").map(|(_, v)| v.clone());
    assert_eq!(primeros, Some(crate::estado::Dato::Lista(vec![crate::estado::Dato::Texto(crate::proyeccion::ids::heroe(lider))])));
    assert!(s.e.hechos("cronica.entrada").iter().any(|h| h.valores.iter().any(|(k, _)| *k == "primeros")));
}

#[test]
fn la_ciudad_cercada_suma_en_su_tablon_lo_que_no_se_llevo_un_encargo_ni_habia_sacado() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (cerco, plaza) = (s.cerco, s.e.plaza);
    let bea = s.e.n.heroes().find(|h| h.heroe.residencia == Some(Residencia::Asentamiento(id32(plaza)))).unwrap().heroe.id;
    let t = s.e.n.ahora();
    let objetivo = ObjetivoEncargo::Material { recurso: Recurso::Trigo, sitio: Sitio::Plaza(plaza) };
    let de_la_ciudad = EncargoDeTablon { dueno: DuenoEncargo::Ciudad(plaza), objetivo, cantidad: 100 * U, puestos: 1, hasta: t + HORA, paga: Paga::default(), texto: String::new(), autor: 0, cargo: 0, faccion: DEFENSOR, pagadora: plaza, obra: false, cerrado: false, aceptaciones: [(bea, Aceptacion::default())].into() };
    s.e.n.estado.encargos.encargos.insert(9_000, de_la_ciudad);
    let entregar = |s: &mut Sitiando, n: Mil| s.e.n.entregar_a_encargos(t, bea, Sitio::Plaza(plaza), Recurso::Trigo, n);
    entregar(&mut s, 300 * U);
    assert_eq!(puntos(&s.e, cerco, true, bea), 10, "100 al encargo y 200 al cerco");
    assert_eq!(participa(&s.e, plaza, bea), 20, "10 del encargo y 10 del cerco");
    s.e.n.sacar_para_encargos(t, bea, plaza, Recurso::Trigo, 200 * U);
    entregar(&mut s, 200 * U);
    assert_eq!(puntos(&s.e, cerco, true, bea), 10);
    entregar(&mut s, 200 * U);
    assert_eq!(puntos(&s.e, cerco, true, bea), 20);
    let c = s.e.n.cerco(cerco).unwrap();
    let publica = crate::proyeccion::propios::cerco(&s.e.n, c, false, false);
    assert!(publica.clasificacion.is_empty() && publica.clasificacion_defensora.is_empty());
    let defiende = |h| crate::proyeccion::propios::del_defensor(&s.e.n, crate::proyeccion::propios::Espectador::Heroe(Some(h)), c);
    assert!(defiende(bea) && !defiende(s.e.lider), "su clasificación solo la ve la Facción defensora");
    assert_eq!(crate::proyeccion::propios::cerco(&s.e.n, c, false, true).clasificacion_defensora.len(), 1);

    s.e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.almacen.agregar(Recurso::Trigo, 5_000 * U);
    let antes = (puntos(&s.e, cerco, true, bea), participa(&s.e, plaza, bea));
    for _ in 0..20 {
        s.e.ok("bea", Comando::CargarDePlaza { heroe: bea, asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 100 * U });
        s.e.ok("bea", Comando::DejarEnPlaza { heroe: bea, asentamiento: plaza, recurso: Recurso::Trigo, cantidad: 100 * U });
    }
    assert_eq!((puntos(&s.e, cerco, true, bea), participa(&s.e, plaza, bea)), antes, "sacar y volver a dejar lo mismo no suma");
}

#[test]
fn en_la_ciudad_los_materiales_suman_lo_que_piden_las_brechas() {
    use asentamiento::recintos::Recinto;
    use trazado::{Celda, CeldaMuro, ClaseCelda};
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (cerco, plaza) = (s.cerco, s.e.plaza);
    let bea = s.e.n.heroes().find(|h| h.heroe.residencia == Some(Residencia::Asentamiento(id32(plaza)))).unwrap().heroe.id;
    let celdas = (0..30).map(|k| CeldaMuro { celda: Celda::new(k, 0), clase: ClaseCelda::Muro }).collect();
    let eco = &mut s.e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    eco.recintos.push(Recinto { id: 1, nivel: 1, celdas, red_de_puertas: vec![], tras_pieza: 0, avance: 30, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: Some(0), arrasado: false });
    for r in asentamiento::recurso::TODOS {
        eco.almacen.quitar(r, i64::MAX);
    }
    let brecha = Brecha { id: 1, recinto: 1, desde: 0, celdas: 30, abierta_en: 0, cierra_en: None };
    s.e.n.estado.cercos.plazas.insert(plaza, PlazaCercada { brechas: vec![brecha], ..Default::default() });
    let pide = s.e.n.materiales_que_faltan_en_la_ciudad(plaza);
    let (recurso, falta) = pide.iter().map(|(&r, &n)| (r, n)).next().expect("la brecha pide material");
    assert!(falta >= 100 * U, "{pide:?}");
    let t = s.e.n.ahora();
    let meter = falta + 500 * U;
    s.e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.almacen.agregar(recurso, meter);
    let guardado = s.e.n.estado.asentamientos[&plaza].economia.almacen.cantidad(recurso);
    s.e.n.entregar_a_encargos(t, bea, Sitio::Plaza(plaza), recurso, guardado);
    assert_eq!(puntos(&s.e, cerco, true, bea), 10 * u64::try_from(falta.min(guardado) / (100 * U)).unwrap());
}

#[test]
fn escoltar_suma_a_quien_llega_con_carga_sin_ser_el_lider_una_vez_al_dia() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco) = (s.e.lider, s.cerco);
    let eli = nuevo_en_la_columna(&mut s, "eli");
    let entrar = Comando::EntrarEnCerco { cerco, heroe: lider };
    let volver_a_juntarse = |s: &mut Sitiando| {
        for (cuenta, h) in [("leo", lider), ("eli", eli)] {
            s.e.ok(cuenta, Comando::SalirDeCerco { cerco, heroe: h });
        }
        s.e.pedir("leo", Comando::OrganizarEjercito { heroe: lider, politica: militar::columna::Politica::Aceptar });
        let ejercito = columna_de(&s.e, lider);
        s.e.n.estado.ejercitos.get_mut(&ejercito).unwrap().columna.politica = militar::columna::Politica::Aceptar;
        s.e.ok("eli", Comando::UnirseEnCampo { heroe: eli, ejercito });
    };
    cargar_carro(&mut s.e, lider, Recurso::Trigo, 199 * U);
    s.e.ok("leo", entrar.clone());
    assert_eq!(puntos(&s.e, cerco, false, eli), 0, "con menos de 200 no hay escolta");
    volver_a_juntarse(&mut s);
    let plaza = s.e.plaza;
    let caravana = caravana_hacia(&mut s, plaza);
    let columna = columna_de(&s.e, lider);
    s.e.n.estado.ejercitos.get_mut(&columna).unwrap().caravanas_adjuntas.push(caravana);
    s.e.ok("leo", entrar.clone());
    assert_eq!(puntos(&s.e, cerco, false, eli), 0, "una caravana vacía no escolta nada");
    volver_a_juntarse(&mut s);
    let columna = columna_de(&s.e, lider);
    s.e.n.estado.ejercitos.get_mut(&columna).unwrap().caravanas_adjuntas = [caravana].into_iter().collect();
    s.e.n.estado.comercio.flota.last_mut().unwrap().contenido.insert(Recurso::Trigo, 100 * U);
    cargar_carro(&mut s.e, lider, Recurso::Trigo, 100 * U);
    s.e.ok("leo", entrar.clone());
    assert_eq!((puntos(&s.e, cerco, false, eli), puntos(&s.e, cerco, false, lider)), (10, 0));
    volver_a_juntarse(&mut s);
    cargar_carro(&mut s.e, lider, Recurso::Trigo, 200 * U);
    s.e.ok("leo", entrar);
    assert_eq!(puntos(&s.e, cerco, false, eli), 10, "una vez al día");
    volver_a_juntarse(&mut s);
    depositar(&mut s, Recurso::Trigo, 200 * U);
    s.e.ok("leo", Comando::LevantarCerco { heroe: lider, cerco });
    let nuevo = s.e.con_cerco(|_| {});
    s.e.ok("leo", Comando::EntrarEnCerco { cerco: nuevo, heroe: lider });
    assert_eq!(puntos(&s.e, nuevo, false, eli), 0, "escoltar lo que salió del campamento no es escoltar");
}

fn caravana_hacia(s: &mut Sitiando, destino: u64) -> u64 {
    let origen = s.e.n.plazas_de(DEFENSOR).next().unwrap().id;
    let posicion = s.e.n.cerco(s.cerco).unwrap().posicion;
    let id = s.e.n.estado.siguiente_id;
    s.e.n.estado.siguiente_id += 1;
    let mut k = Caravana::nueva(id, id32(origen), posicion);
    (k.destino, k.estado) = (Some(id32(destino)), EstadoCaravana::EnTransito);
    s.e.n.estado.comercio.flota.push(k);
    id
}

fn dar_soldados(e: &mut Esc, cuenta: &str, heroe: u64, soldados: i64) -> u64 {
    let columna = columna_de(e, heroe);
    let id = e.ok("admin", Comando::DarEscuadra { heroe, tropa: Tropa::MiliciaLanceros, cantidad: soldados }).creadas[0];
    e.n.estado.militar.heroes.get_mut(&heroe).unwrap().heroe.escuadra_mut(id).unwrap().contenedor = Contenedor::Ejercito(columna);
    e.n.estado.ejercitos.get_mut(&columna).unwrap().columna.escuadras.push(id);
    e.pedir(cuenta, Comando::OrganizarEjercito { heroe, politica: militar::columna::Politica::Aceptar });
    id
}

#[test]
fn cortar_un_convoy_suma_una_vez_al_dia_por_rival_y_cumple_el_encargo_de_cortarlo() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, plaza) = (s.e.lider, s.cerco, s.e.plaza);
    dar_soldados(&mut s.e, "leo", lider, 25);
    let k = caravana_hacia(&mut s, plaza);
    let ajena = caravana_hacia(&mut s, 0);
    s.e.n.estado.comercio.flota.last_mut().unwrap().origen = 0;
    let t = s.e.n.ahora();
    assert!(s.e.n.presas_de_cerco(t, &[::mercenarios::Objetivo::Caravana(ajena)]).is_empty(), "ni va a la ciudad ni sale de ella");
    let c = colgar(&s, ObjetivoEncargo::Ataque { objetivo: ObjetivoAtaque::Caravana(k) }, 1, Paga::default());
    let encargo = s.e.ok("leo", c).creadas[0];
    s.e.ok("leo", Comando::AceptarEncargo { heroe: lider, encargo });
    s.e.ok("leo", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Caravana(k), declara_guerra: true });
    assert_eq!(puntos(&s.e, cerco, false, lider), 30, "15 del convoy y 15 del encargo");
    let t = s.e.n.ahora();
    let presas = s.e.n.presas_de_cerco(t, &[::mercenarios::Objetivo::Caravana(k)]);
    s.e.n.cortar_convoyes(t, &presas, &[lider]);
    assert_eq!(puntos(&s.e, cerco, false, lider), 30, "el mismo rival, una vez al día");
    s.e.n.cortar_convoyes(t + 24 * HORA, &presas, &[lider]);
    assert_eq!(puntos(&s.e, cerco, false, lider), 45);
}

#[test]
fn en_el_cerco_no_cuelga_quien_no_es_rey_general_ni_quien_planto() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let eli = nuevo_en_la_columna(&mut s, "eli");
    let c = Comando::ColgarEncargo { heroe: eli, dueno: DuenoEncargo::Cerco(s.cerco), objetivo: ObjetivoEncargo::Salida, cantidad: 1, puestos: 1, plazo: HORA, paga: Paga::default(), texto: "a por ello".into() };
    assert_eq!(codigo(&s.e.pedir("eli", c)), rechazos::ENCARGO_SIN_CARGO);
}

#[test]
fn como_convoy_cuentan_en_la_zona_las_columnas_de_la_cercada_de_sus_aliados_y_de_los_enemigos_de_la_atacante() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let plaza = s.e.plaza;
    let dentro = s.e.n.estado().asentamientos[&plaza].posicion;
    let t = s.e.n.ahora();
    let columnas: Vec<u64> = [("cercada", DEFENSOR), ("aliada", 3), ("enemiga", 4), ("neutral", 5)].map(|(cuenta, f)| s.e.n.crear_ejercito(t, cuenta, f, dentro, 500, 100_000).unwrap()).to_vec();
    s.e.ok("admin", Comando::FijarRelacion { a: 3, b: DEFENSOR, relacion: Some(crate::Relacion::Alianza) });
    s.e.ok("admin", Comando::FijarRelacion { a: 4, b: ATACANTE, relacion: Some(crate::Relacion::Guerra) });
    let cuentan: Vec<bool> = columnas.iter().map(|&c| !s.e.n.presas_de_cerco(t, &[::mercenarios::Objetivo::Ejercito(c)]).is_empty()).collect();
    assert_eq!(cuentan, [true, true, true, false]);
}

#[test]
fn rechazar_una_salida_suma_a_los_de_dentro_una_vez_al_dia_por_rival() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco) = (s.e.lider, s.cerco);
    dar_soldados(&mut s.e, "leo", lider, 25);
    s.e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    let posicion = s.e.n.cerco(cerco).unwrap().posicion;
    let t = s.e.n.ahora();
    let col = s.e.n.crear_ejercito(t, "eva", DEFENSOR, posicion, 500, 100_000).unwrap();
    let eva = s.e.n.ejercito(col).unwrap().columna.lider;
    dar_soldados(&mut s.e, "eva", eva, 1);
    let atacar = Comando::Atacar { heroe: eva, objetivo: ObjetivoAtaque::Cerco(cerco), declara_guerra: true };
    s.e.ok("eva", atacar.clone());
    assert_eq!((puntos(&s.e, cerco, false, lider), puntos(&s.e, cerco, true, eva)), (10, 0));
    let t = s.e.n.ahora();
    s.e.n.ayuda_de_salida(t, cerco, false, &[lider], eva);
    assert_eq!(puntos(&s.e, cerco, false, lider), 10, "el mismo rival, una vez al día");
    s.e.n.ayuda_de_salida(t, cerco, true, &[eva], eva);
    assert_eq!(puntos(&s.e, cerco, true, eva), 10);
}

#[test]
fn acudir_al_asalto_suma_a_quien_esta_dentro_a_la_hora_de_cada_bando_y_cada_dia() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, plaza) = (s.e.lider, s.cerco, s.e.plaza);
    let bea = s.e.n.heroes().find(|h| h.heroe.residencia == Some(Residencia::Asentamiento(id32(plaza)))).unwrap().heroe.id;
    s.e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    assert_eq!(s.e.n.heroe(bea).unwrap().heroe.presencia.ubicacion, Ubicacion::Asentamiento(id32(plaza)));
    let c = colgar(&s, ObjetivoEncargo::Asalto, 1, Paga::default());
    let encargo = s.e.ok("leo", c).creadas[0];
    s.e.ok("leo", Comando::AceptarEncargo { heroe: lider, encargo });
    let en = s.e.n.ahora() + HORA / 12;
    s.e.n.cerco_mut(cerco).unwrap().cita = Some(Cita { en, fase: 0, fases: 2, peso: 100 });
    let t = s.e.n.ahora();
    s.e.n.mirar_asaltos(plaza, t);
    s.e.n.avanzar_hasta(en - 1);
    assert_eq!(participa(&s.e, plaza, bea), 0, "antes de la hora no");
    s.e.n.avanzar_hasta(en);
    assert_eq!((participa(&s.e, s.casa, lider), participa(&s.e, plaza, bea)), (40, 20));
}

#[test]
fn el_asalto_de_cada_dia_cuenta_una_vez() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco) = (s.e.lider, s.cerco);
    s.e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    let t = s.e.n.ahora();
    for (dia, esperados) in [(1, 20), (1, 20), (2, 40)] {
        s.e.n.cerco_mut(cerco).unwrap().cita = Some(Cita { en: t + dia * 24 * HORA, fase: 0, fases: 2, peso: 100 });
        s.e.n.ayuda_de_asalto(t, cerco);
        assert_eq!(puntos(&s.e, cerco, false, lider), esperados);
    }
}

#[test]
fn en_unity_el_convoy_cortado_suma_al_llegar_el_resultado() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, plaza) = (s.e.lider, s.cerco, s.e.plaza);
    dar_soldados(&mut s.e, "leo", lider, 25);
    let k = caravana_hacia(&mut s, plaza);
    s.e.n.estado.reglas.batallas_en_unity = true;
    s.e.ok("leo", Comando::Atacar { heroe: lider, objetivo: ObjetivoAtaque::Caravana(k), declara_guerra: true });
    let id = s.e.n.batallas().next().expect("abre batalla").id;
    jugar(&mut s.e, id, combate::resolucion::Lado::Atacante);
    assert_eq!(puntos(&s.e, cerco, false, lider), 15);
}

#[test]
fn levantar_el_cerco_y_volver_a_depositar_lo_devuelto_no_suma() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, casa) = (s.e.lider, s.casa);
    depositar(&mut s, Recurso::Trigo, 1_000 * U);
    depositar(&mut s, Recurso::Madera, 300 * U);
    let jugando = participa(&s.e, casa, lider);
    assert_eq!(jugando, 80);
    for _ in 0..10 {
        let cerco = s.cerco;
        s.e.ok("leo", Comando::LevantarCerco { heroe: lider, cerco });
        s.cerco = s.e.con_cerco(|_| {});
        let columna = columna_de(&s.e, lider);
        for (recurso, cantidad) in [(Recurso::Trigo, 1_000 * U), (Recurso::Madera, 300 * U)] {
            let cerco = s.cerco;
            s.e.ok("leo", Comando::DepositarEnCerco { ejercito: columna, cerco, recurso, cantidad });
        }
    }
    assert_eq!(participa(&s.e, casa, lider), jugando, "lo que sale del campamento y vuelve no cuenta");
    let cerco = s.cerco;
    s.e.ok("leo", Comando::LevantarCerco { heroe: lider, cerco });
    s.cerco = s.e.con_cerco(|_| {});
    let devuelto = s.e.n.ejercito(columna_de(&s.e, lider)).unwrap().columna.carga[&Recurso::Trigo];
    depositar(&mut s, Recurso::Trigo, devuelto + 200 * U);
    assert_eq!(participa(&s.e, casa, lider), jugando + 10, "de lo depositado solo cuentan los 200 que no salieron del campamento");
}

#[test]
fn arrasar_y_volver_a_depositar_lo_del_campamento_no_suma() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, casa, cerco) = (s.e.lider, s.casa, s.cerco);
    let plaza = s.e.plaza;
    s.e.n.aplicar_en(s.e.n.ahora(), Peticion::nueva("admin", "nivel3", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 3 }).de_admin());
    depositar(&mut s, Recurso::Trigo, 1_000 * U);
    let jugando = participa(&s.e, casa, lider);
    let columna = columna_de(&s.e, lider);
    let t = s.e.n.ahora();
    s.e.n.abrir_eleccion(t, cerco, vec![columna], vec![]);
    s.e.n.cerrar_version(t, false);
    let rey = s.e.n.faccion(ATACANTE).and_then(|f| f.rey).unwrap_or(lider);
    let cuenta = s.e.n.heroe(rey).unwrap().cuenta.clone();
    s.e.ok(&cuenta, Comando::ElegirFinDeCerco { heroe: rey, cerco, fin: crate::comando::FinDeAsalto::Arrasarla, tributo: None });
    s.cerco = s.e.con_cerco(|_| {});
    let (cerco, columna) = (s.cerco, columna_de(&s.e, lider));
    let devuelto = s.e.n.ejercito(columna).unwrap().columna.carga[&Recurso::Trigo];
    s.e.ok("leo", Comando::DepositarEnCerco { ejercito: columna, cerco, recurso: Recurso::Trigo, cantidad: devuelto });
    assert_eq!(participa(&s.e, casa, lider), jugando);
}

#[test]
fn hacerla_vasalla_marca_lo_que_vuelve_del_campamento_como_sacado() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, cerco, plaza) = (s.e.lider, s.cerco, s.e.plaza);
    depositar(&mut s, Recurso::Trigo, 1_000 * U);
    let columna = columna_de(&s.e, lider);
    let t = s.e.n.ahora();
    s.e.n.abrir_eleccion(t, cerco, vec![columna], vec![]);
    s.e.n.cerrar_version(t, false);
    let rey = s.e.n.faccion(ATACANTE).and_then(|f| f.rey).unwrap_or(lider);
    let cuenta = s.e.n.heroe(rey).unwrap().cuenta.clone();
    s.e.ok(&cuenta, Comando::ElegirFinDeCerco { heroe: rey, cerco, fin: crate::comando::FinDeAsalto::Vasalla, tributo: None });
    let sacado = s.e.n.estado.encargos.sacado.get(&(lider, plaza, Recurso::Trigo)).map_or(0, |x| x.0);
    assert_eq!(sacado, s.e.n.ejercito(columna).unwrap().columna.carga[&Recurso::Trigo]);
}

#[test]
fn el_tablon_del_cerco_no_publica_el_fondo_de_la_cercada() {
    let m = con_mundo!();
    let mut s = sitiando(m);
    let (lider, plaza) = (s.e.lider, s.e.plaza);
    let antes = s.e.n.fondo_publicado(plaza);
    s.e.n.estado.asentamientos.get_mut(&plaza).unwrap().forja.fondo += 100 * U;
    let c = colgar(&s, ObjetivoEncargo::Material { recurso: Recurso::Trigo, sitio: Sitio::Plaza(plaza) }, 200 * U, Paga::default());
    let id = s.e.ok("leo", c).creadas[0];
    s.e.ok("leo", Comando::AceptarEncargo { heroe: lider, encargo: id });
    depositar(&mut s, Recurso::Trigo, 200 * U);
    assert_eq!(s.e.n.fondo_publicado(plaza), antes);
}

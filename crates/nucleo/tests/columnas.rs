mod comun;
use asentamiento::Recurso::{self, *};
use base::{Instante, Punto, MS_POR_MINUTO};
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::Mundo;
use militar::columna::{Politica, TipoColumna};
use militar::convocatoria::Lugar;
use militar::racion::{self, Estado as Marcha};
use nucleo::{rechazos, Ajustes, Arranque, Carga, Comando, Nucleo, Peticion, Reglas, Resultado, Respuesta, SucesoMilitar};
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;

type M = (Arc<Mundo>, Arc<Rutas>);

fn mundo() -> Option<&'static M> {
    comun::real::mundo()
}

macro_rules! con_mundo {
    () => {
        match mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn campamento(m: &Mundo, i: usize) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    Punto::new(p.x, p.y)
}

fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    let c = campamento(m, i);
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r as i64, g);
            if n.viabilidad(p, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return p;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento {i}");
}

fn codigo(r: &Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

type Hecho = (Instante, Vec<u64>, Vec<(&'static str, i64)>);

fn hechos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.asentamientos.clone(), e.datos.clone())).collect()
}

fn dato(h: &Hecho, clave: &str) -> i64 {
    h.2.iter().find(|(k, _)| *k == clave).unwrap_or_else(|| panic!("el hecho no lleva «{clave}»: {h:?}")).1
}

struct Escenario {
    n: Nucleo,
    a: u64,
    cuenta: u64,
}

impl Escenario {
    fn peticion(&mut self, actor: &str, c: Comando) -> Peticion {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) {
            p.de_admin()
        } else {
            p
        }
    }
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        let (t, p) = (self.n.ahora(), self.peticion(actor, c));
        self.n.aplicar_en(t, p)
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn rechazada(&mut self, actor: &str, c: Comando) -> &'static str {
        let r = self.ord(actor, c);
        codigo(&r)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn dar(&mut self, plaza: u64, recurso: Recurso, cantidad: i64) {
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
    fn almacen(&self, recurso: Recurso) -> i64 {
        self.n.economia(self.a).unwrap().almacen.cantidad(recurso)
    }
    fn heroe(&mut self, cuenta: &str, campamento: u32) -> u64 {
        self.ok(cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0]
    }
    fn heroe_en_la_plaza(&mut self, cuenta: &str) -> u64 {
        let h = self.heroe(cuenta, 0);
        let a = self.a as u32;
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        self.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(a)) });
        self.ok("admin", Comando::ColocarHeroe { heroe: h, ubicacion: Ubicacion::Asentamiento(a) });
        h
    }
}


fn fundar(n: &mut Nucleo, t: Instante, dueno: &str, faccion: u32, p: Punto) -> u64 {
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    assert!(n.aplicar_en(t, Peticion::nueva("admin", &format!("c-{e}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin()).aceptada());
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("f-{e}"), Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    r.creadas[0]
}

fn escenario(m: &M, semilla: u64) -> Escenario {
    let mut n = Nucleo::nuevo(arranque(m, semilla));
    let p = sitio_rico(&n, &m.0, 0, 1);
    let a = fundar(&mut n, 0, "ana", 1, p);
    Escenario { n, a, cuenta: 0 }
}

impl Escenario {
    fn con_milicia(&mut self, cuenta: &str) -> (u64, u64) {
        let h = self.heroe_en_la_plaza(cuenta);
        let r = self.ok(cuenta, Comando::ReclutarTropa { asentamiento: self.a, heroe: h, tropa: Tropa::MiliciaLanceros });
        (h, r.creadas[0])
    }
    fn con_levas(&mut self, cuenta: &str, c: u32) -> (u64, Vec<u64>) {
        let h = self.heroe(cuenta, c);
        self.ok("admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        let ids = self.leva(h);
        (h, ids)
    }
    fn leva(&self, h: u64) -> Vec<u64> {
        [Tropa::Granjeros, Tropa::Mineros].map(|t| self.n.heroe(h).unwrap().heroe.escuadra_de(t).expect("nace con sus levas").id).to_vec()
    }
    fn con_barracon(&mut self) {
        let a = self.a;
        self.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 2 });
        self.dar(a, Madera, 1_000_000);
        self.ok("admin", Comando::AnadirEdificio { asentamiento: a, tipo: asentamiento::catalogo::Tipo::Barracon });
        let activo = |e: &Escenario| e.n.economia(a).unwrap().edificios.iter().any(|x| x.tipo == asentamiento::catalogo::Tipo::Barracon && x.activo());
        for _ in 0..80 {
            if activo(self) {
                break;
            }
            self.avanzar(HORA);
        }
        assert!(activo(self), "el Barracón acaba por levantarse");
    }
    fn plaza(&self) -> Punto {
        self.n.estado().asentamientos[&self.a].posicion
    }
    fn ejercito(&self, id: u64) -> &nucleo::Ejercito {
        self.n.ejercito(id).expect("la columna existe")
    }
    fn viveres(&self, id: u64) -> i64 {
        self.ejercito(id).columna.viveres.valor_en(self.n.ahora())
    }
    fn escuadra(&self, h: u64, id: u64) -> militar::escuadra::Escuadra {
        self.n.heroe(h).unwrap().heroe.escuadra(id).unwrap().clone()
    }
}

fn mr() -> militar::Reglas {
    militar::Reglas::cargar()
}

#[test]
fn salir_al_mundo_valida_en_orden_carga_el_carro_llena_los_viveres_y_un_rechazo_no_deja_rastro() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    e.dar(e.a, Trigo, 1_000_000);
    let (h, milicia) = e.con_milicia("ana");
    let a = e.a;
    let salir = |heroe, escuadras: &[u64], carga: &[(Recurso, i64)]| Comando::SalirAlMundo { asentamiento: a, heroe, escuadras: escuadras.to_vec(), carga: carga.to_vec() };
    let beto = e.heroe("beto", 0);
    let (v, hash, ids) = (e.n.version(), e.n.hash_estado(), e.n.estado().siguiente_id);
    assert_eq!(e.rechazada("beto", salir(h, &[], &[])), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::SalirAlMundo { asentamiento: 9_999, heroe: h, escuadras: vec![], carga: vec![] }), rechazos::ASENTAMIENTO_DESCONOCIDO);
    assert_eq!(e.rechazada("ana", salir(99, &[], &[])), rechazos::HEROE_DESCONOCIDO);
    assert_eq!(e.rechazada("beto", salir(beto, &[], &[])), rechazos::SALIDA_SOLO_DE_TU_RESIDENCIA, "solo se sale al mundo desde la propia residencia");
    assert_eq!(e.rechazada("ana", salir(h, &[99_999], &[])), rechazos::ESCUADRA_AJENA);
    assert_eq!(e.rechazada("ana", salir(h, &[milicia, milicia], &[])), rechazos::ESCUADRA_REPETIDA);
    assert_eq!(e.rechazada("ana", salir(h, &[], &[(Madera, -1)])), rechazos::CARGA_NEGATIVA);
    assert_eq!(e.rechazada("ana", salir(h, &[], &[(Madera, 400_000), (Piedra, 101_000)])), rechazos::CARRO_LLENO, "el tope es del total del carro: 500");
    assert_eq!(e.rechazada("ana", salir(h, &[], &[(Hierro, 1_000)])), rechazos::ALMACEN_SIN_EXISTENCIAS);
    assert_eq!((e.n.version(), e.n.hash_estado(), e.n.estado().siguiente_id), (v, hash, ids), "los rechazos no dejan rastro");

    let (madera0, trigo0) = (e.almacen(Madera), e.almacen(Trigo));
    let r = e.ok("ana", salir(h, &[milicia], &[(Madera, 30_000)]));
    let col = r.creadas[0];
    let c = &e.ejercito(col).columna;
    assert_eq!((c.tipo, c.lider, c.politica, c.estado, c.faccion), (TipoColumna::Personal, h, Politica::Rechazar, Marcha::Estacionada, Some(1)));
    assert_eq!((c.participantes.len(), c.escuadras.clone(), c.carga[&Madera]), (1, vec![milicia], 30_000));
    assert_eq!(e.ejercito(col).posicion, e.n.al_borde(e.plaza()), "nace en el contorno de la plaza");
    assert!(!e.ejercito(col).marchando());
    assert_eq!(madera0 - e.almacen(Madera), 30_000, "la carga sale del almacén");
    let llenado = trigo0 - e.almacen(Trigo);
    assert_eq!(e.viveres(col), llenado, "los víveres se llenan de la plaza sin bajar de su reserva");
    assert!(llenado > 0 && llenado <= 35_000);
    assert_eq!(e.escuadra(h, milicia).contenedor, Contenedor::Ejercito(col));
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.columna, hn.heroe.presencia.ubicacion, hn.heroe.viveres), (Some(col), Ubicacion::Columna(col), 0));
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 25, 1, Marcha::Estacionada)));
    assert_eq!(e.n.velocidad_de_ejercito(col), Some(mr().tropas.tropa(Tropa::MiliciaLanceros).velocidad / 60));
    assert_eq!(e.n.alcance_de_vista(col), Some(30_000), "con soldados en pie ve a 30");
    assert_eq!(e.n.soldados_de_columna(col), Some(25));
    let sale = hechos(&e.n, "jugador.sale_al_mundo");
    assert_eq!((sale.len(), sale[0].1.clone(), dato(&sale[0], "escuadras"), dato(&sale[0], "cargaTotal")), (1, vec![a], 1, 30_000));
    assert_eq!(e.rechazada("ana", salir(h, &[], &[])), rechazos::HEROE_YA_EN_COLUMNA, "no se sale dos veces");
}

#[test]
fn con_la_logistica_de_campana_cada_heroe_de_la_faccion_lleva_un_cincuenta_por_ciento_mas_de_viveres() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let a = e.a;
    let salir = |heroe| Comando::SalirAlMundo { asentamiento: a, heroe, escuadras: vec![], carga: vec![] };
    let (antes, despues) = (e.heroe_en_la_plaza("ana"), e.heroe_en_la_plaza("beto"));
    let col = e.ok("ana", salir(antes)).creadas[0];
    assert_eq!(e.ejercito(col).columna.viveres.maximo, Some(mr().logistica.capacidad_viveres), "sin ella, 350 por héroe");
    e.ok("admin", Comando::FijarTecnologias { faccion: 1, tecnologias: vec!["logistica_campana".into()] });
    let col = e.ok("beto", salir(despues)).creadas[0];
    assert_eq!(e.ejercito(col).columna.viveres.maximo, Some(52_500));
}

#[test]
fn salir_al_mundo_deja_al_heroe_la_foto_del_interior_de_su_plaza() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    e.dar(e.a, Trigo, 1_000_000);
    let (h, milicia) = e.con_milicia("ana");
    let a = e.a;
    let lenadores = e.n.heroe(h).unwrap().heroe.escuadra_de(Tropa::Lenadores).expect("nace con sus levas").id;
    e.con_barracon();
    e.ok("ana", Comando::AsignarGuarnicion { heroe: h, escuadra: lenadores });
    e.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: a, pausada: true });
    use asentamiento::catalogo::Tipo as T;
    let encolado = [T::Vivienda, T::Almacen, T::Granero, T::Mercado, T::Barracon, T::Taberna, T::GaleriaDeTiro, T::Lenera]
        .into_iter()
        .map(|tipo| e.ord("ana", Comando::AnadirEdificio { asentamiento: a, tipo }))
        .find(|r| r.aceptada())
        .expect("algún edificio que encolar")
        .creadas[0] as u32;
    let (t, madera) = (e.n.ahora(), e.almacen(Madera));
    e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: vec![milicia], carga: vec![(Madera, 40_000)] });
    let recuerdo = e.n.heroe(h).unwrap().plazas_recordadas[&(a as u32)].clone();
    assert_eq!((recuerdo.visto_en, recuerdo.guarnicion.clone()), (t, vec![lenadores]));
    assert_eq!(e.almacen(Madera), madera - 40_000);
    assert_eq!(recuerdo.almacen[&Madera], e.n.economia(a).unwrap().almacen.visible(Madera));
    assert!(recuerdo.cola.iter().any(|b| b.id == encolado && b.completa_en.is_none()), "el edificio en cola");
    assert!(e.n.economia(a).unwrap().edificios.iter().filter(|b| b.activo()).all(|b| recuerdo.cola.iter().all(|x| x.id != b.id)), "lo activo no se recuerda: viaja vivo en la ficha");
    let p = nucleo::proyeccion::propios::heroe(&e.n, e.n.heroe(h).unwrap());
    let pr = &p.plazas_recordadas[&format!("as-{a}")];
    assert_eq!((pr.visto_en_ms, pr.almacen["madera"].cantidad.as_ref().unwrap().valor_en_t0, pr.guarnicion_escuadrones_ids.clone()), (t, recuerdo.almacen[&Madera], vec![format!("esc-{lenadores}")]));
    assert!(pr.cola.iter().any(|b| b.id == format!("ed-{a}-{encolado}") && b.estado == contrato::v1::EstadoEdificio::EdificioEnCola as i32));
    e.dar(a, Madera, 7_000);
    assert_eq!(e.n.heroe(h).unwrap().plazas_recordadas[&(a as u32)], recuerdo);
    let bytes = e.n.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.militar.heroes[&h].plazas_recordadas[&(a as u32)], recuerdo);
    e.ok("ana", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: h });
    e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: vec![], carga: vec![] });
    assert_eq!(e.n.heroe(h).unwrap().plazas_recordadas[&(a as u32)].almacen[&Madera], e.n.economia(a).unwrap().almacen.visible(Madera));
    e.ok("ana", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: h });
    e.dar(a, Madera, 3_000);
    e.avanzar(MIN);
    let t = e.n.ahora();
    e.ok("ana", Comando::MovilizarEjercito { asentamiento: a, heroe: h, escuadras: vec![milicia], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None });
    let recuerdo = &e.n.heroe(h).unwrap().plazas_recordadas[&(a as u32)];
    assert_eq!((recuerdo.visto_en, recuerdo.almacen[&Madera]), (t, e.n.economia(a).unwrap().almacen.visible(Madera)));
}

#[test]
fn salir_sin_tropa_es_legitimo_y_la_escuadra_en_la_guarnicion_no_sale() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let (h, milicia) = e.con_milicia("ana");
    let a = e.a;
    let lenadores = e.n.heroe(h).unwrap().heroe.escuadra_de(Tropa::Lenadores).expect("nace con sus levas").id;
    e.con_barracon();
    let salir = |escuadras: &[u64]| Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: escuadras.to_vec(), carga: vec![] };
    e.ok("ana", Comando::AsignarGuarnicion { heroe: h, escuadra: lenadores });
    assert_eq!(e.rechazada("ana", salir(&[lenadores])), rechazos::ESCUADRA_EN_LA_GUARNICION);
    let col = e.ok("ana", salir(&[])).creadas[0];
    assert_eq!(e.n.velocidad_de_ejercito(col), Some(66_000 / 60));
    assert_eq!(e.n.alcance_de_vista(col), Some(15_000));
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 0, 1, Marcha::Estacionada)));
    assert_eq!(e.escuadra(h, milicia).contenedor, Contenedor::Campamento, "lo que no se llevó se queda en el campamento");
}

#[test]
fn movilizar_exige_una_escuadra_y_el_ejercito_nace_quieto_con_su_politica() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let (h, milicia) = e.con_milicia("ana");
    let a = e.a;
    let movilizar = |escuadras: &[u64], politica| Comando::MovilizarEjercito { asentamiento: a, heroe: h, escuadras: escuadras.to_vec(), carga: vec![], politica, caravana_fundacion: None };
    assert_eq!(e.rechazada("ana", movilizar(&[], Politica::Aceptar)), rechazos::SALIDA_SIN_ESCUADRAS, "movilizar no sale con las manos vacías");
    let col = e.ok("ana", movilizar(&[milicia], Politica::Preguntar)).creadas[0];
    let c = &e.ejercito(col).columna;
    assert_eq!((c.tipo, c.politica, c.estado, c.lider), (TipoColumna::Ejercito, Politica::Preguntar, Marcha::Estacionada, h));
    assert_eq!(e.ejercito(col).posicion, e.n.al_borde(e.plaza()), "sale quieto en la puerta, en su contorno: su Líder lo dirige con marcharA");
    assert_eq!(hechos(&e.n, "ejercito.movilizado").len(), 1);
}

#[test]
fn el_hambre_de_una_columna_baja_la_moral_y_la_tropa_deserta_en_su_fase_hasta_que_vuelve_la_racion() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (h, ids) = e.con_levas("ana", 0);
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso: Trigo, cantidad: 100_000 });
    let t0 = e.n.ahora();
    let salir = Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: ids.clone(), carga: vec![(Trigo, 100_000)], politica: Politica::Rechazar, caravana_fundacion: None };
    let col = e.ok("ana", salir).creadas[0];
    assert_eq!(e.viveres(col), 35_000);
    assert_eq!(e.n.heroe(h).unwrap().heroe.racion_en, Some(t0));
    assert!(e.n.heroe(h).unwrap().almacen_personal.is_empty());
    assert_eq!(e.ejercito(col).columna.carga[&Trigo], 100_000);
    let consumo = racion::racion_columna(&mr(), 60, 1, Marcha::Estacionada);
    assert_eq!(consumo, 24);
    assert_eq!(e.n.consumo_de_columna(col), Some(consumo));
    let cero = e.ejercito(col).columna.viveres.instante_de_valor(0, t0).unwrap();

    e.n.avanzar_hasta(cero - 1);
    assert!(hechos(&e.n, "ejercito.sin_viveres").is_empty());
    assert!(e.n.estado().cola.volcar().iter().all(|ev| !matches!(ev.carga, Carga::Militar(SucesoMilitar::Desercion))));
    assert_eq!(e.escuadra(h, ids[0]).moral.por_minuto, mr().militar.regeneracion_moral);
    e.n.avanzar_hasta(cero);
    assert_eq!(hechos(&e.n, "ejercito.sin_viveres").len(), 1);
    assert_eq!(e.escuadra(h, ids[0]).moral.por_minuto, -mr().militar.degradacion_moral);
    let m0 = cero + 5 * MIN;
    let desercion = |e: &Escenario| e.n.estado().cola.volcar().iter().filter(|ev| e.n.estado().generaciones.es_vigente(ev.clave)).find(|ev| matches!(ev.carga, Carga::Militar(SucesoMilitar::Desercion))).map(|ev| ev.instante);
    assert_eq!(desercion(&e), Some(m0), "una sola cita: la próxima deserción de cualquiera de sus escuadras");
    e.n.avanzar_hasta(m0 - 1);
    assert_eq!((e.escuadra(h, ids[0]).cantidad, e.escuadra(h, ids[1]).cantidad), (30, 30));
    e.n.avanzar_hasta(m0);
    assert_eq!((e.escuadra(h, ids[0]).cantidad, e.escuadra(h, ids[1]).cantidad), (28, 28));
    assert_eq!(desercion(&e), Some(m0 + MIN));
    e.n.avanzar_hasta(m0 + MIN);
    assert_eq!((e.escuadra(h, ids[0]).cantidad, e.escuadra(h, ids[1]).cantidad), (26, 26));
    let bajas = hechos(&e.n, "tropas.desercion");
    assert_eq!((bajas.len(), dato(&bajas[0], "desertores"), dato(&bajas[0], "heroe")), (4, 2, h as i64));
    assert_eq!(e.n.soldados_de_columna(col), Some(52));
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 52, 1, Marcha::Estacionada)), "el consumo sigue a la tropa que queda");

    e.n.avanzar_hasta(m0 + MIN + 30_000);
    assert_eq!(e.rechazada("ana", Comando::PasarAViveres { heroe: h, cantidad: 0 }), rechazos::CANTIDAD_NO_POSITIVA);
    e.ok("ana", Comando::PasarAViveres { heroe: h, cantidad: 100_000 });
    assert_eq!(e.escuadra(h, ids[0]).moral.por_minuto, mr().militar.regeneracion_moral);
    assert!(desercion(&e).is_none());
    e.avanzar(10 * MIN);
    assert_eq!((e.escuadra(h, ids[0]).cantidad, e.escuadra(h, ids[1]).cantidad), (26, 26));
    assert!(e.escuadra(h, ids[0]).moral_en(e.n.ahora()) > 0);
}

#[test]
fn marchar_come_un_cuarto_de_racion_la_velocidad_es_la_de_la_tropa_mas_lenta_y_al_llegar_acampa() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (h, ids) = e.con_levas("ana", 0);
    let col = e.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: ids.clone(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let (lento, granjeros) = (mr().tropas.tropa(Tropa::Mineros).velocidad.min(mr().tropas.tropa(Tropa::Granjeros).velocidad), mr().tropas.tropa(Tropa::Granjeros).velocidad);
    assert_eq!(e.n.velocidad_de_ejercito(col), Some(lento / 60));
    assert!(granjeros >= lento);
    let destino = e.plaza();
    assert_eq!(e.rechazada("beto", Comando::MarcharA { ejercito: col, destino }), rechazos::NO_AUTORIZADO, "solo su Líder la dirige");
    e.ok("ana", Comando::MarcharA { ejercito: col, destino });
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Marchando)));
    assert!(e.ejercito(col).marchando());
    let fin = e.ejercito(col).plan.fin().unwrap();
    e.n.avanzar_hasta(fin);
    assert!(!e.ejercito(col).marchando());
    assert!((e.ejercito(col).posicion.dist(destino) - e.n.radio_en(destino)).abs() <= 1, "acampa en el contorno de la plaza");
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Estacionada)), "al llegar acampa y come una décima parte");
    e.ok("ana", Comando::MarcharA { ejercito: col, destino: campamento(&m.0, 0) });
    e.avanzar(30_000);
    assert_eq!(e.rechazada("beto", Comando::Estacionar { ejercito: col }), rechazos::NO_AUTORIZADO);
    e.ok("ana", Comando::Estacionar { ejercito: col });
    assert!(!e.ejercito(col).marchando());
}

#[test]
fn la_marcha_forzada_va_un_cincuenta_por_ciento_mas_deprisa_come_el_doble_solo_marchando_y_va_en_la_foto() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (h, ids) = e.con_levas("ana", 0);
    let col = e.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: ids, carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let normal = e.n.velocidad_de_ejercito(col).unwrap();
    let forzada = |activa| Comando::MarchaForzada { ejercito: col, activa };
    assert_eq!(e.rechazada("beto", forzada(true)), rechazos::NO_AUTORIZADO, "solo su Líder la pone");
    assert_eq!(e.rechazada("ana", Comando::MarchaForzada { ejercito: 999_999, activa: true }), rechazos::EJERCITO_DESCONOCIDO);
    assert_eq!(e.ord("ana", forzada(false)).resultado, Resultado::SinCambios, "quitarla sin tenerla no cambia nada");
    let v = e.ejercito(col).version;
    e.ok("ana", forzada(true));
    assert!(e.ejercito(col).columna.forzada);
    assert!(e.ejercito(col).version > v, "la columna cambia de versión");
    assert_eq!(e.ord("ana", forzada(true)).resultado, Resultado::SinCambios, "ponerla dos veces no cambia nada");
    let factor = mr().movimiento.factor_velocidad_forzada;
    assert_eq!(factor, 1_500_000, "factorVelocidadMarchaForzada es 1,5");
    assert_eq!(mr().movimiento.factor_consumo_forzada, 2_000_000, "factorConsumoMarchaForzada es 2");
    assert_eq!(e.n.velocidad_de_ejercito(col), Some(normal * 60 * factor / 1_000_000 / 60));
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Estacionada)), "parada come lo de siempre");
    assert!(nucleo::proyeccion::propios::ejercito(&e.n, e.ejercito(col)).marcha_forzada, "su dueño la ve");
    let destino = e.plaza();
    e.ok("ana", Comando::MarcharA { ejercito: col, destino });
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Marchando) * 2));
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna_forzada(&mr(), 60, 1, Marcha::Marchando, true)));
    e.avanzar(30_000);
    let fin_forzada = e.ejercito(col).plan.fin().unwrap();
    e.ok("ana", forzada(false));
    let fin_normal = e.ejercito(col).plan.fin().unwrap();
    assert!(fin_normal > fin_forzada, "sin forzar llega más tarde: {fin_normal} vs {fin_forzada}");
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Marchando)));
    assert!(!nucleo::proyeccion::propios::ejercito(&e.n, e.ejercito(col)).marcha_forzada);
    e.ok("ana", forzada(true));
    assert!(e.ejercito(col).plan.fin().unwrap() < fin_normal);
    let bytes = e.n.estado().serializar();
    assert!(bytes.starts_with(nucleo::FORMATO.as_bytes()));
    let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
    assert!(vuelta.ejercitos[&col].columna.forzada, "la marcha forzada va en la foto");
    assert_eq!(vuelta.serializar(), bytes);
    let fin = e.ejercito(col).plan.fin().unwrap();
    e.n.avanzar_hasta(fin);
    assert!(!e.ejercito(col).marchando());
    assert!(e.ejercito(col).columna.forzada, "sigue puesta hasta que se quita");
    assert_eq!(e.n.consumo_de_columna(col), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Estacionada)));
}

#[test]
fn entrar_en_la_propia_residencia_deja_el_carro_con_el_heroe_y_en_otra_plaza_la_columna_entra_con_el_visitante() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let (h, milicia) = e.con_milicia("ana");
    let a = e.a;
    let madera0 = e.almacen(Madera);
    let col = e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: vec![milicia], carga: vec![(Madera, 40_000)] }).creadas[0];
    let viveres = e.viveres(col);
    let entrar = Comando::EntrarEnAsentamiento { asentamiento: a, heroe: h };
    e.ok("ana", entrar.clone());
    assert!(e.n.ejercito(col).is_none(), "la columna desaparece");
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.columna, hn.heroe.presencia.ubicacion, hn.heroe.viveres), (None, Ubicacion::Asentamiento(a as u32), viveres), "los víveres siguen con el héroe");
    assert_eq!(hn.carro[&Madera], 40_000, "el carro entra con él");
    assert_eq!(e.escuadra(h, milicia).contenedor, Contenedor::Campamento);
    assert_eq!(e.almacen(Madera), madera0 - 40_000, "el almacén de la plaza no recibe el carro (antes se vaciaba solo)");
    assert_eq!(hechos(&e.n, "jugador.entra_en_asentamiento").iter().filter(|x| dato(x, "heroe") == h as i64).count(), 1, "una entrada suya (la del fundador al fundar es otra)");
    assert_eq!(e.rechazada("ana", entrar.clone()), rechazos::HEROE_SIN_COLUMNA, "dentro de la plaza ya no va en ninguna columna");

    let col2 = e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: vec![], carga: vec![] }).creadas[0];
    assert!(e.viveres(col2) >= viveres.min(35_000));
    assert_eq!((e.ejercito(col2).columna.carga[&Madera], e.n.heroe(h).unwrap().carro.is_empty()), (40_000, true), "sale con el carro que trajo");
    e.ok("ana", entrar.clone());
    e.ok("ana", Comando::VaciarCarro { heroe: h });
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.almacen_personal[&Madera], hn.carro.is_empty()), (40_000, true));
    assert_eq!(e.ord("ana", Comando::VaciarCarro { heroe: h }).resultado, Resultado::SinCambios, "con el carro vacío no hay nada que hacer");
    let col2 = e.ok("ana", Comando::SalirAlMundo { asentamiento: a, heroe: h, escuadras: vec![], carga: vec![] }).creadas[0];
    assert!(e.ejercito(col2).columna.carga.is_empty());

    let (b, ids) = e.con_levas("beto", 0);
    let cb = e.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: b, escuadras: ids.clone(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let destino = e.plaza();
    assert_eq!(e.rechazada("beto", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: b }), rechazos::ASENTAMIENTO_FUERA_DE_LA_PUERTA, "hay que estar a la puerta");
    e.ok("beto", Comando::MarcharA { ejercito: cb, destino });
    let fin = e.ejercito(cb).plan.fin().unwrap();
    e.n.avanzar_hasta(fin);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: b, faccion: Some(2) });
    assert_eq!(e.rechazada("beto", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: b }), rechazos::PUERTA_CERRADA);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: b, faccion: Some(1) });
    e.ok("beto", Comando::EntrarEnAsentamiento { asentamiento: a, heroe: b });
    let hb = e.n.heroe(b).unwrap();
    assert_eq!((hb.columna, hb.heroe.presencia.ubicacion), (Some(cb), Ubicacion::Asentamiento(a as u32)), "su columna sigue siendo suya: entra con él, dentro, fuera del mapa");
    assert!(e.n.ejercito(cb).is_some() && !e.n.en_el_mapa(cb));
    assert_eq!(e.rechazada("beto", Comando::MarcharA { ejercito: cb, destino: campamento(&m.0, 0) }), rechazos::HEROE_DENTRO_DE_UN_LUGAR, "dentro de un lugar no se dirige la columna");
    assert_eq!(e.escuadra(b, ids[0]).contenedor, Contenedor::Ejercito(cb), "la tropa no se mueve de su columna");
    assert_eq!(e.rechazada("ana", Comando::SalirDeAsentamiento { asentamiento: a, heroe: h }), rechazos::SALIDA_DESDE_TU_RESIDENCIA, "desde la propia residencia se sale al mundo");
    e.ok("beto", Comando::SalirDeAsentamiento { asentamiento: a, heroe: b });
    assert_eq!(e.n.heroe(b).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(cb));
    assert_eq!(e.rechazada("beto", Comando::SalirDeAsentamiento { asentamiento: a, heroe: b }), rechazos::HEROE_NO_ESTA_EN_LA_PLAZA);
}

#[test]
fn salir_del_campamento_da_la_racion_gratis_cada_media_hora_y_entrar_en_el_deja_el_carro_con_el_heroe() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (h, ids) = e.con_levas("ana", 0);
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso: Oro, cantidad: 50_000 });
    let salir = |escuadras: &[u64], carga: &[(Recurso, i64)], politica| Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: escuadras.to_vec(), carga: carga.to_vec(), politica, caravana_fundacion: None };
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("beto", salir(&[], &[], Politica::Rechazar)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::SalirDelCampamento { campamento: 9_999, heroe: h, escuadras: vec![], carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }), rechazos::CAMPAMENTO_DESCONOCIDO);
    assert_eq!(e.rechazada("ana", salir(&[], &[(Oro, 51_000)], Politica::Rechazar)), rechazos::ALMACEN_SIN_EXISTENCIAS, "solo se carga lo que hay en el almacén personal");
    assert_eq!(e.rechazada("ana", salir(&[], &[(Oro, 600_000)], Politica::Rechazar)), rechazos::CARRO_LLENO);
    assert_eq!(e.rechazada("ana", salir(&[ids[0], ids[0]], &[], Politica::Rechazar)), rechazos::ESCUADRA_REPETIDA);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));
    let t = e.n.ahora();
    let col = e.ok("ana", salir(&ids, &[(Oro, 20_000)], Politica::Aceptar)).creadas[0];
    assert_eq!((e.ejercito(col).columna.tipo, e.ejercito(col).columna.politica), (TipoColumna::Ejercito, Politica::Aceptar));
    assert_eq!(e.n.heroe(h).unwrap().almacen_personal[&Oro], 30_000);
    assert_eq!((e.viveres(col), e.ejercito(col).posicion), (35_000, e.n.al_borde(campamento(&m.0, 0))));
    assert_eq!(hechos(&e.n, "jugador.sale_de_campamento").len(), 1);

    e.ok("ana", Comando::EntrarEnCampamento { campamento: 0, heroe: h });
    assert!(e.n.ejercito(col).is_none());
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.almacen_personal[&Oro], hn.carro[&Oro], hn.heroe.viveres, hn.heroe.presencia.ubicacion, hn.columna), (30_000, 20_000, 35_000, Ubicacion::Mercenarios(0), None));
    assert_eq!(e.escuadra(h, ids[0]).contenedor, Contenedor::Campamento);
    let col2 = e.ok("ana", salir(&ids, &[], Politica::Rechazar)).creadas[0];
    assert_eq!((e.viveres(col2), e.ejercito(col2).columna.carga[&Oro]), (35_000, 20_000), "los víveres que traía el héroe y el carro con el que entró");
    assert_eq!(e.n.heroe(h).unwrap().heroe.racion_en, Some(t), "la ración no se renovó: no pasaron 30 minutos");

    e.ok("ana", Comando::EntrarEnCampamento { campamento: 0, heroe: h });
    e.ok("admin", Comando::DarAlmacenPersonal { heroe: h, recurso: Oro, cantidad: 1_960_000 });
    assert_eq!(e.n.heroe(h).unwrap().almacen_personal[&Oro], 1_990_000);
    e.ok("ana", Comando::VaciarCarro { heroe: h });
    let h0 = e.n.heroe(h).unwrap();
    assert_eq!((h0.almacen_personal[&Oro], h0.carro[&Oro]), (2_000_000, 10_000), "lleno: lo que no cabe se queda en el carro");
    assert_eq!(e.rechazada("ana", Comando::VaciarCarro { heroe: h }), rechazos::ALMACEN_PERSONAL_LLENO);
    let col3 = e.ok("ana", salir(&ids, &[], Politica::Rechazar)).creadas[0];
    assert_eq!((e.ejercito(col3).columna.escuadras.clone(), e.ejercito(col3).columna.carga[&Oro]), (ids.clone(), 10_000), "se lleva lo que no cupo");
    assert_eq!(e.n.heroe(h).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(col3));
}

type Columna = (u64, u64, Vec<u64>);

fn ejercito_y_viajero(e: &mut Escenario, politica: Politica) -> (Columna, Columna) {
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let ejercito = e.ok("ana", Comando::SalirDelCampamento { campamento: 0, heroe: a, escuadras: ia.clone(), carga: vec![], politica, caravana_fundacion: None }).creadas[0];
    let personal = e.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: b, escuadras: ib.clone(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    ((a, ejercito, ia), (b, personal, ib))
}

#[test]
fn unirse_en_campo_funde_la_columna_con_lo_que_lleva_y_cada_condicion_tiene_su_rechazo() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, ia), (b, per, ib)) = ejercito_y_viajero(&mut e, Politica::Aceptar);
    let unirse = |heroe, ejercito| Comando::UnirseEnCampo { heroe, ejercito };
    assert_eq!(e.rechazada("ana", unirse(b, ej)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("beto", unirse(b, 9_999)), rechazos::EJERCITO_DESCONOCIDO);
    assert_eq!(e.rechazada("beto", unirse(b, per)), rechazos::COLUMNA_YA_VAS_EN_ELLA);
    let (c, ic) = e.con_levas("carla", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: c, faccion: Some(2) });
    e.ok("carla", Comando::SalirDelCampamento { campamento: 0, heroe: c, escuadras: ic, carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    assert_eq!(e.rechazada("carla", unirse(c, ej)), rechazos::COLUMNA_OTRA_FACCION);
    assert_eq!(e.rechazada("ana", unirse(a, per)), rechazos::COLUMNA_NO_ADMITE, "una personal rechaza a todos");
    let (v0, v1) = (e.viveres(ej), e.viveres(per));
    let antes_v = e.n.version();
    e.ok("beto", unirse(b, ej));
    assert!(e.n.ejercito(per).is_none(), "la columna que se une desaparece");
    let c = &e.ejercito(ej).columna;
    assert_eq!((c.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), c.escuadras.clone()), (vec![a, b], [ia.clone(), ib.clone()].concat()));
    assert_eq!(c.viveres.maximo, Some(70_000), "la capacidad es la suma de la de sus héroes");
    assert_eq!(e.viveres(ej), v0 + v1);
    assert_eq!(e.n.consumo_de_columna(ej), Some(racion::racion_columna(&mr(), 120, 2, Marcha::Estacionada)));
    assert_eq!(e.n.capacidad_de_carga(ej), Some(1_000_000), "un carro por héroe");
    let hb = e.n.heroe(b).unwrap();
    assert_eq!((hb.columna, hb.heroe.presencia.ubicacion), (Some(ej), Ubicacion::Columna(ej)));
    assert_eq!(e.escuadra(b, ib[0]).contenedor, Contenedor::Ejercito(ej));
    assert!(e.n.version() > antes_v);
    assert_eq!(hechos(&e.n, "columna.union_en_campo").len(), 1);
    assert_eq!(e.rechazada("beto", Comando::MarcharA { ejercito: ej, destino: e.plaza() }), rechazos::NO_AUTORIZADO);
}

#[test]
fn un_ejercito_se_une_a_otro_por_orden_de_su_lider_y_manda_el_del_que_acepta() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, _), (b, per, _)) = ejercito_y_viajero(&mut e, Politica::Preguntar);
    let (c, ic) = e.con_levas("carla", 0);
    let ej2 = e.ok("carla", Comando::SalirDelCampamento { campamento: 0, heroe: c, escuadras: ic.clone(), carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej2 });
    assert!(e.n.ejercito(per).is_none());
    assert_eq!(e.rechazada("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej }), rechazos::COLUMNA_SOLO_EL_LIDER, "solo el Líder lleva su ejército a otro");
    e.ok("carla", Comando::UnirseEnCampo { heroe: c, ejercito: ej });
    assert!(e.n.ejercito(ej2).is_some(), "preguntar no une todavía");
    e.ok("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: c, aceptar: true });
    assert!(e.n.ejercito(ej2).is_none(), "el ejército que se une desaparece");
    let col = &e.ejercito(ej).columna;
    assert_eq!((col.lider, col.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>()), (a, vec![a, c, b]));
    assert!(ic.iter().all(|&s| e.escuadra(c, s).contenedor == Contenedor::Ejercito(ej)));
    let hb = e.n.heroe(b).unwrap();
    assert_eq!((hb.columna, hb.heroe.presencia.ubicacion), (Some(ej), Ubicacion::Columna(ej)));
}

#[test]
fn con_preguntar_la_peticion_vive_diez_segundos_y_el_silencio_es_un_no() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, _), (b, per, _)) = ejercito_y_viajero(&mut e, Politica::Preguntar);
    let t = e.n.ahora();
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    assert!(e.n.ejercito(per).is_some(), "preguntar no une todavía");
    assert_eq!(e.ejercito(ej).columna.peticiones.len(), 1);
    assert_eq!(e.ejercito(ej).columna.peticiones[0].expira_en, t + 10_000);
    assert_eq!(hechos(&e.n, "columna.union_pedida").len(), 1);
    assert_eq!(e.rechazada("beto", Comando::ResponderPeticionDeUnion { heroe: b, ejercito: ej, solicitante: b, aceptar: true }), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.rechazada("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: 99, aceptar: true }), rechazos::COLUMNA_NO_HAY_PETICION);
    e.ok("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: b, aceptar: false });
    assert!(e.ejercito(ej).columna.peticiones.is_empty());
    assert_eq!(hechos(&e.n, "columna.union_rechazada").len(), 1);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    let t2 = e.n.ahora();
    e.n.avanzar_hasta(t2 + 9_999);
    assert_eq!(e.ejercito(ej).columna.peticiones.len(), 1);
    e.n.avanzar_hasta(t2 + 10_000);
    assert!(e.ejercito(ej).columna.peticiones.is_empty());
    assert_eq!(hechos(&e.n, "columna.peticion_caducada").len(), 1);
    assert_eq!(e.rechazada("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: b, aceptar: true }), rechazos::COLUMNA_NO_HAY_PETICION);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    e.ok("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: b, aceptar: true });
    assert!(e.n.ejercito(per).is_none() && e.ejercito(ej).columna.participa(b));
}

#[test]
fn dos_peticiones_del_mismo_heroe_caducan_cada_una_con_su_aviso() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((_, ej, _), (b, _, _)) = ejercito_y_viajero(&mut e, Politica::Preguntar);
    let (c, ic) = e.con_levas("carla", 0);
    let ej2 = e.ok("carla", Comando::SalirDelCampamento { campamento: 0, heroe: c, escuadras: ic, carga: vec![], politica: Politica::Preguntar, caravana_fundacion: None }).creadas[0];
    let t = e.n.ahora();
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    e.ok_en(t + 3_000, "beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej2 });
    e.n.avanzar_hasta(t + 20_000);
    assert!(e.ejercito(ej).columna.peticiones.is_empty() && e.ejercito(ej2).columna.peticiones.is_empty(), "las dos caducan");
    assert_eq!(hechos(&e.n, "columna.peticion_caducada").len(), 2);
}

#[test]
fn una_columna_apartada_por_una_batalla_no_se_funde() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, _), (b, per, _)) = ejercito_y_viajero(&mut e, Politica::Preguntar);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    let t = e.n.ahora();
    assert!(e.n.columna_entra_en_batalla(t, per));
    assert_eq!(e.rechazada("ana", Comando::ResponderPeticionDeUnion { heroe: a, ejercito: ej, solicitante: b, aceptar: true }), rechazos::COLUMNA_EN_BATALLA);
    assert!(e.n.ejercito(per).is_some() && !e.ejercito(ej).columna.participa(b));
}

#[test]
fn separarse_te_lleva_lo_tuyo_el_lider_cede_antes_y_el_mando_pasa_al_mas_antiguo() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, _), (b, _, ib)) = ejercito_y_viajero(&mut e, Politica::Aceptar);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    e.avanzar(10 * MIN);
    assert_eq!(e.rechazada("ana", Comando::SepararseDelEjercito { heroe: a }), rechazos::COLUMNA_EL_LIDER_NO_PUEDE);
    assert_eq!(e.rechazada("beto", Comando::CederLiderazgo { heroe: b, sucesor: a }), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.rechazada("ana", Comando::CederLiderazgo { heroe: a, sucesor: a }), rechazos::COLUMNA_YA_ERES_EL_LIDER);
    assert_eq!(e.rechazada("ana", Comando::CederLiderazgo { heroe: a, sucesor: 99 }), rechazos::COLUMNA_SUCESOR_FUERA);
    let antes_viveres = e.viveres(ej);
    let ids = e.n.estado().siguiente_id;
    let nueva = e.ok("beto", Comando::SepararseDelEjercito { heroe: b }).creadas[0];
    assert_eq!(nueva, ids, "la columna nueva sale del contador común");
    let n = e.ejercito(nueva);
    assert_eq!((n.columna.tipo, n.columna.lider, n.columna.politica, n.posicion), (TipoColumna::Personal, b, Politica::Rechazar, e.ejercito(ej).posicion));
    assert_eq!(n.columna.escuadras, ib, "se lleva sus escuadras");
    assert_eq!(n.columna.viveres.maximo, Some(35_000));
    let queda = (antes_viveres - base::entero(antes_viveres / 2)).min(35_000);
    assert_eq!((e.viveres(ej), e.viveres(nueva)), (queda, antes_viveres - queda));
    assert_eq!(e.ejercito(ej).columna.viveres.maximo, Some(35_000));
    assert_eq!(e.n.consumo_de_columna(ej), Some(racion::racion_columna(&mr(), 60, 1, Marcha::Estacionada)));
    assert_eq!(e.ejercito(ej).columna.tipo, TipoColumna::Ejercito, "un ejército reducido a uno sigue siéndolo");
    assert_eq!(e.rechazada("ana", Comando::SepararseDelEjercito { heroe: a }), rechazos::COLUMNA_EL_LIDER_NO_PUEDE);
    assert_eq!(e.rechazada("beto", Comando::SepararseDelEjercito { heroe: b }), rechazos::COLUMNA_DE_UNA_PERSONAL_NO_TE_SEPARAS);
    assert_eq!(hechos(&e.n, "columna.separacion").len(), 1);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    e.ok("ana", Comando::CederLiderazgo { heroe: a, sucesor: b });
    assert_eq!(e.ejercito(ej).columna.lider, b);
    assert_eq!(hechos(&e.n, "columna.liderazgo_cedido").len(), 1);
    e.ok("ana", Comando::SepararseDelEjercito { heroe: a });
}

#[test]
fn mil_01_separarse_tras_un_minuto_de_consumo_conserva_los_viveres() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((_, id, _), (b, _, suyas)) = ejercito_y_viajero(&mut e, Politica::Aceptar);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: id });
    e.avanzar(MIN);
    let antes = e.viveres(id);
    let hueco = e.ejercito(id).columna.viveres.maximo.unwrap() - antes;
    assert!((1..base::UNIDAD).contains(&hueco), "hueco {hueco}");
    let nueva = e.ok("beto", Comando::SepararseDelEjercito { heroe: b }).creadas[0];
    assert_eq!(e.ejercito(nueva).columna.escuadras, suyas);
    assert_eq!(e.viveres(id) + e.viveres(nueva), antes);
}

#[test]
fn organizar_un_ejercito_espera_tres_diez_minutos_y_si_no_llega_se_deshace() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let (c, ic) = e.con_levas("carla", 0);
    let personal = |e: &mut Escenario, cuenta, h, ids: &[u64]| e.ok(cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: ids.to_vec(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let ca = personal(&mut e, "ana", a, &ia);
    personal(&mut e, "beto", b, &ib);
    personal(&mut e, "carla", c, &ic);
    assert_eq!(e.rechazada("ana", Comando::OrganizarEjercito { heroe: a, politica: Politica::Rechazar }), rechazos::COLUMNA_POLITICA_INVALIDA);
    let t = e.n.ahora();
    e.ok("ana", Comando::OrganizarEjercito { heroe: a, politica: Politica::Aceptar });
    assert_eq!(e.ejercito(ca).columna.formacion_expira_en, Some(t + 10 * MIN));
    assert_eq!(e.rechazada("ana", Comando::OrganizarEjercito { heroe: a, politica: Politica::Aceptar }), rechazos::COLUMNA_YA_ORGANIZANDO);
    assert_eq!(e.rechazada("ana", Comando::MarcharA { ejercito: ca, destino: e.plaza() }), rechazos::COLUMNA_EN_FORMACION);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ca });
    assert!(e.ejercito(ca).columna.es_formacion() && e.ejercito(ca).columna.tipo == TipoColumna::Personal);
    e.ok("carla", Comando::UnirseEnCampo { heroe: c, ejercito: ca });
    assert_eq!((e.ejercito(ca).columna.tipo, e.ejercito(ca).columna.es_formacion()), (TipoColumna::Ejercito, false));
    assert_eq!(hechos(&e.n, "columna.formacion_completada").len(), 1);
    e.avanzar(30 * MIN);
    assert_eq!(e.ejercito(ca).columna.participantes.len(), 3, "el plazo ya no deshace nada");
    assert_eq!(e.ejercito(ca).columna.tipo, TipoColumna::Ejercito);

    let (d, id_) = e.con_levas("dana", 0);
    let (f, if_) = e.con_levas("fede", 0);
    let cd = personal(&mut e, "dana", d, &id_);
    let cf = personal(&mut e, "fede", f, &if_);
    let t = e.n.ahora();
    e.ok("dana", Comando::OrganizarEjercito { heroe: d, politica: Politica::Preguntar });
    e.ok("fede", Comando::UnirseEnCampo { heroe: f, ejercito: cd });
    assert!(e.n.ejercito(cf).is_some(), "preguntar: aún no está dentro");
    e.ok("dana", Comando::ResponderPeticionDeUnion { heroe: d, ejercito: cd, solicitante: f, aceptar: true });
    assert_eq!(e.ejercito(cd).columna.participantes.len(), 2);
    e.n.avanzar_hasta(t + 10 * MIN - 1);
    assert!(e.ejercito(cd).columna.es_formacion());
    e.n.avanzar_hasta(t + 10 * MIN);
    assert!(!e.ejercito(cd).columna.es_formacion());
    assert_eq!((e.ejercito(cd).columna.tipo, e.ejercito(cd).columna.participantes.len()), (TipoColumna::Personal, 1));
    let suelta = e.n.heroe(f).unwrap().columna.unwrap();
    assert_ne!(suelta, cd);
    assert_eq!(e.ejercito(suelta).columna.escuadras, if_, "se lleva lo suyo");
    assert_eq!(hechos(&e.n, "columna.formacion_disuelta").len(), 1);
    let (g, ig) = e.con_levas("gema", 0);
    let cg = personal(&mut e, "gema", g, &ig);
    e.ok("gema", Comando::OrganizarEjercito { heroe: g, politica: Politica::Aceptar });
    assert_eq!(e.rechazada("beto", Comando::CancelarFormacion { heroe: b }), rechazos::COLUMNA_NO_ES_UNA_FORMACION);
    e.ok("gema", Comando::CancelarFormacion { heroe: g });
    assert!(!e.ejercito(cg).columna.es_formacion());
    e.avanzar(30 * MIN);
}

#[test]
fn quien_se_desconecta_en_campo_se_lleva_lo_suyo_el_mando_pasa_al_mas_antiguo_y_al_volver_nace_su_columna() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, ia), (b, _, _)) = ejercito_y_viajero(&mut e, Politica::Aceptar);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    e.avanzar(5 * MIN);
    let punto = e.ejercito(ej).posicion;
    e.ok("ana", Comando::Desconectarse { heroe: a });
    e.avanzar(60_000);
    e.ok("ana", Comando::Conectarse { heroe: a });
    e.avanzar(10 * MIN);
    assert!(hechos(&e.n, "heroe.sale_del_mundo").is_empty());
    let t = e.n.ahora();
    e.ok("ana", Comando::Desconectarse { heroe: a });
    e.n.avanzar_hasta(t + 150_000 - 1);
    assert!(!e.n.heroe(a).unwrap().heroe.presencia.fuera());
    e.n.avanzar_hasta(t + 150_000);
    let hn = e.n.heroe(a).unwrap();
    assert!(hn.heroe.presencia.fuera() && hn.columna.is_none());
    assert_eq!(hn.heroe.presencia.ubicacion, Ubicacion::Desconectado(punto));
    assert!(ia.iter().all(|&s| e.escuadra(a, s).contenedor == Contenedor::Fuera));
    assert!(hn.heroe.viveres > 0);
    let c = &e.ejercito(ej).columna;
    assert_eq!((c.lider, c.participantes.len(), c.tipo), (b, 1, TipoColumna::Ejercito));
    assert_eq!(c.viveres.maximo, Some(35_000));
    assert_eq!(hechos(&e.n, "columna.liderazgo_cedido").len(), 1);
    assert_eq!(e.rechazada("ana", Comando::Desconectarse { heroe: a }), rechazos::HEROE_FUERA_DEL_MUNDO);
    let nueva = e.ok("ana", Comando::Conectarse { heroe: a }).creadas[0];
    let n = e.ejercito(nueva);
    assert_eq!((n.posicion, n.columna.tipo, n.columna.lider, n.columna.escuadras.clone()), (punto, TipoColumna::Personal, a, ia.clone()));
    assert_eq!(e.escuadra(a, ia[0]).contenedor, Contenedor::Ejercito(nueva));
    assert_eq!(e.n.heroe(a).unwrap().columna, Some(nueva));
    assert_eq!(e.n.heroe(a).unwrap().heroe.viveres, 0);

    e.ok("beto", Comando::Desconectarse { heroe: b });
    e.avanzar(150_000);
    assert!(e.n.ejercito(ej).is_none());
    assert!(e.n.heroe(b).unwrap().heroe.presencia.fuera());
}

#[test]
fn guarnecer_desarma_el_ejercito_en_la_puerta_el_residente_entra_con_su_carro_y_el_de_visita_con_su_columna_dentro() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let (a, milicia) = e.con_milicia("ana");
    let pl = e.a;
    let ej = e.ok("ana", Comando::MovilizarEjercito { asentamiento: pl, heroe: a, escuadras: vec![milicia], carga: vec![(Madera, 20_000)], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    let (b, ib) = e.con_levas("beto", 0);
    let cb = e.ok("beto", Comando::SalirDelCampamento { campamento: 0, heroe: b, escuadras: ib.clone(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let puerta = e.ejercito(ej).posicion;
    e.ok("beto", Comando::MarcharA { ejercito: cb, destino: puerta });
    let fin = e.ejercito(cb).plan.fin().unwrap();
    e.n.avanzar_hasta(fin);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    assert_eq!(e.ejercito(ej).columna.participantes.len(), 2);
    let madera0 = e.almacen(Madera);

    let guarnecer = |heroe| Comando::Guarnecer { asentamiento: pl, heroe };
    assert_eq!(e.rechazada("beto", guarnecer(b)), rechazos::COLUMNA_SOLO_EL_LIDER, "lo ordena su Líder");
    assert_eq!(e.rechazada("ana", Comando::Guarnecer { asentamiento: 9_999, heroe: a }), rechazos::ASENTAMIENTO_DESCONOCIDO);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    e.ok("ana", guarnecer(a));
    assert_ne!((v, hash), (e.n.version(), e.n.hash_estado()));
    let hn = e.n.heroe(a).unwrap();
    assert_eq!((hn.columna, hn.heroe.presencia.ubicacion), (None, Ubicacion::Asentamiento(pl as u32)));
    assert_eq!(e.escuadra(a, milicia).contenedor, Contenedor::Campamento);
    assert!(e.n.ejercito(ej).is_none());
    assert_eq!((e.almacen(Madera), e.n.heroe(a).unwrap().carro[&Madera]), (madera0, 10_000), "el carro se reparte entre los dos héroes y el de ana se queda con ella");
    let hb = e.n.heroe(b).unwrap();
    let suya = hb.columna.expect("su columna sigue siendo suya");
    assert_eq!(e.ejercito(suya).columna.carga[&Madera], 10_000);
    assert_eq!(hb.heroe.presencia.ubicacion, Ubicacion::Asentamiento(pl as u32));
    assert_eq!((e.ejercito(suya).columna.tipo, e.ejercito(suya).columna.escuadras.clone()), (TipoColumna::Personal, ib));
    assert_eq!(hechos(&e.n, "ejercito.guarnece").len(), 1);
    assert!(!e.n.en_el_mapa(suya), "su columna está dentro, fuera del mapa");
    assert_eq!(e.rechazada("ana", guarnecer(a)), rechazos::HEROE_SIN_COLUMNA);

    e.ok("ana", Comando::SalirAlMundo { asentamiento: pl, heroe: a, escuadras: vec![], carga: vec![] });
    assert_eq!(e.rechazada("ana", guarnecer(a)), rechazos::COLUMNA_NO_ES_EJERCITO);
}

#[test]
fn un_ejercito_entra_entero_en_su_campamento_con_todo() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let ((a, ej, ia), (b, _, ib)) = ejercito_y_viajero(&mut e, Politica::Aceptar);
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ej });
    let entrar = |heroe| Comando::EntrarEnCampamento { campamento: 0, heroe };
    assert_eq!(e.rechazada("beto", entrar(b)), rechazos::COLUMNA_SOLO_EL_LIDER);
    assert_eq!(e.rechazada("ana", Comando::EntrarEnCampamento { campamento: 9_999, heroe: a }), rechazos::CAMPAMENTO_DESCONOCIDO);
    e.ok("ana", entrar(a));
    assert!(e.n.ejercito(ej).is_none());
    for (h, ids) in [(a, &ia), (b, &ib)] {
        let hn = e.n.heroe(h).unwrap();
        assert_eq!((hn.columna, hn.heroe.presencia.ubicacion), (None, Ubicacion::Mercenarios(0)));
        assert!(ids.iter().all(|&s| e.escuadra(h, s).contenedor == Contenedor::Campamento));
    }
    assert_eq!(hechos(&e.n, "ejercito.entra_en_campamento").len(), 1);
}

#[test]
fn unirse_a_un_ejercito_desde_la_plaza_saca_tropa_fresca_y_la_politica_rechazar_cierra_la_puerta() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(96 * HORA);
    e.dar(e.a, Trigo, 1_000_000);
    let (a, milicia) = e.con_milicia("ana");
    let (c, milicia_c) = e.con_milicia("carla");
    let pl = e.a;
    let ej = e.ok("ana", Comando::MovilizarEjercito { asentamiento: pl, heroe: a, escuadras: vec![milicia], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    let unirse = |heroe, escuadras: &[u64]| Comando::UnirseAEjercito { asentamiento: pl, heroe, ejercito: ej, escuadras: escuadras.to_vec(), carga: vec![] };
    assert_eq!(e.rechazada("beto", unirse(c, &[milicia_c])), rechazos::NO_AUTORIZADO);
    let (b, ib) = e.con_levas("beto", 0);
    assert_eq!(e.rechazada("beto", unirse(b, &ib)), rechazos::SALIDA_SOLO_DE_TU_RESIDENCIA, "solo un residente saca tropas de la plaza");
    assert_eq!(e.rechazada("carla", unirse(c, &[])), rechazos::SALIDA_SIN_ESCUADRAS);
    let viveres0 = e.viveres(ej);
    e.ok("carla", unirse(c, &[milicia_c]));
    let col = &e.ejercito(ej).columna;
    assert_eq!((col.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), col.escuadras.clone()), (vec![a, c], vec![milicia, milicia_c]));
    assert_eq!(col.viveres.maximo, Some(70_000));
    assert!(e.viveres(ej) > viveres0, "el que se une trae sus víveres, llenados de la plaza");
    assert_eq!(e.escuadra(c, milicia_c).contenedor, Contenedor::Ejercito(ej));
    assert_eq!(e.n.heroe(c).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(ej));
    assert_eq!(hechos(&e.n, "ejercito.refuerzo").len(), 1);
    assert_eq!(e.n.consumo_de_columna(ej), Some(racion::racion_columna(&mr(), 50, 2, Marcha::Estacionada)));
    let (d, _) = e.con_milicia("dana");
    let sola = e.ok("dana", Comando::SalirAlMundo { asentamiento: pl, heroe: d, escuadras: vec![], carga: vec![] }).creadas[0];
    let (f, milicia_f) = e.con_milicia("fede");
    let a_ella = Comando::UnirseAEjercito { asentamiento: pl, heroe: f, ejercito: sola, escuadras: vec![milicia_f], carga: vec![] };
    assert_eq!(e.rechazada("fede", a_ella), rechazos::COLUMNA_NO_ES_EJERCITO);
}

#[test]
fn repostar_llena_los_viveres_en_una_plaza_propia_sin_bajar_de_su_reserva_y_solo_narra_si_iba_por_debajo_de_la_mitad() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    e.dar(e.a, Trigo, 1_000_000);
    let (a, milicia) = e.con_milicia("ana");
    let pl = e.a;
    let col = e.ok("ana", Comando::MovilizarEjercito { asentamiento: pl, heroe: a, escuadras: vec![milicia], carga: vec![], politica: Politica::Aceptar, caravana_fundacion: None }).creadas[0];
    let repostar = Comando::Repostar { heroe: a, asentamiento: pl };
    e.avanzar(5 * HORA);
    let llevaba = e.viveres(col);
    assert!(llevaba < 35_000 && llevaba > 17_500);
    assert_eq!(e.rechazada("beto", repostar.clone()), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", Comando::Repostar { heroe: a, asentamiento: 9_999 }), rechazos::ASENTAMIENTO_DESCONOCIDO);
    let trigo0 = e.almacen(Trigo);
    e.ok("ana", repostar.clone());
    assert!(e.viveres(col) > 34_000 && e.viveres(col) <= 35_000, "{}", e.viveres(col));
    assert_eq!(trigo0 - e.almacen(Trigo), e.viveres(col) - llevaba, "sale del almacén de la plaza");
    assert_eq!((trigo0 - e.almacen(Trigo)) % 1_000, 0, "en unidades enteras");
    assert!(hechos(&e.n, "ejercito.reabastecido").is_empty(), "el goteo no es noticia");
    assert_eq!(e.rechazada("ana", repostar), rechazos::COLUMNA_VIVERES_LLENOS);
    let seca = e.n.crear_ejercito(e.n.ahora(), "carla", 1, e.plaza(), 500, 5_000).unwrap();
    let lider = e.ejercito(seca).columna.lider;
    e.ok("carla", Comando::Repostar { heroe: lider, asentamiento: pl });
    assert_eq!(e.viveres(seca), 35_000);
    assert_eq!(hechos(&e.n, "ejercito.reabastecido").len(), 1);
}

#[test]
fn una_columna_personal_de_la_faccion_reposta_sola_en_la_zona_de_lo_que_sobra_y_algo_mas_rapido_de_lo_que_come() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (pl, centro) = (e.a, e.plaza());
    e.avanzar(24 * HORA);
    e.dar(pl, Trigo, 5_000_000);
    let (a, milicia_a) = e.con_milicia("ana");
    let (b, milicia_b) = e.con_milicia("beto");
    let quieta = e.ok("ana", Comando::SalirAlMundo { asentamiento: pl, heroe: a, escuadras: vec![milicia_a], carga: vec![] }).creadas[0];
    let fuera = e.ok("beto", Comando::SalirAlMundo { asentamiento: pl, heroe: b, escuadras: vec![milicia_b], carga: vec![] }).creadas[0];
    let destino = comun::real::en_tierra(&m.0, centro, 150_000, 0);
    e.ok("beto", Comando::MarcharA { ejercito: fuera, destino });
    let ejercito = e.n.crear_ejercito(e.n.ahora(), "carla", 1, Punto::new(centro.x + 1_000, centro.y), 500, 5_000).unwrap();
    assert_eq!(e.ejercito(ejercito).columna.tipo, TipoColumna::Ejercito);
    let tope = e.ejercito(quieta).columna.viveres.maximo.unwrap();
    e.avanzar(10 * HORA);
    assert!(!e.n.en_zona(pl, e.ejercito(fuera).posicion_en(e.n.ahora())), "la otra acabó fuera de la zona");
    let come = -e.ejercito(quieta).columna.viveres.por_minuto;
    assert!(come * 600 > 5_000, "en diez horas se comería más de 5 unidades: {come}");
    assert!(tope - e.viveres(quieta) < 2_000, "{} de {tope}", e.viveres(quieta));
    assert!(tope - e.viveres(fuera) > 4_000, "{} de {tope}", e.viveres(fuera));
    assert!(e.viveres(ejercito) < 5_000);
    assert!(hechos(&e.n, "ejercito.reabastecido").is_empty(), "el goteo no es noticia");
}

#[test]
fn una_columna_a_la_puerta_de_una_plaza_tomada_no_reposta_sola() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let pl = e.a;
    e.avanzar(24 * HORA);
    e.dar(pl, Trigo, 5_000_000);
    let (a, milicia_a) = e.con_milicia("ana");
    let quieta = e.ok("ana", Comando::SalirAlMundo { asentamiento: pl, heroe: a, escuadras: vec![milicia_a], carga: vec![] }).creadas[0];
    let tope = e.ejercito(quieta).columna.viveres.maximo.unwrap();
    let desde = e.n.ahora();
    let (n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| {
        let eco = &mut s.asentamientos.get_mut(&pl).unwrap().economia;
        eco.tomada = Some(asentamiento::asentamiento::Tomada { desde, suelo_poblacion: 0, nivel_reservado: eco.nivel_actual() });
    });
    e.n = n;
    e.avanzar(10 * HORA);
    assert!(tope - e.viveres(quieta) > 4_000, "tomada, no reposta: {} de {tope}", e.viveres(quieta));
}

#[test]
fn repostar_en_la_zona_no_mueve_nada_con_menos_de_una_unidad_de_sobra_y_sirve_por_id() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let pl = e.a;
    e.avanzar(24 * HORA);
    e.dar(pl, Trigo, 5_000_000);
    let [primera, segunda] = ["ana", "beto"].map(|cuenta| {
        let (h, milicia) = e.con_milicia(cuenta);
        e.ok(cuenta, Comando::SalirAlMundo { asentamiento: pl, heroe: h, escuadras: vec![milicia], carga: vec![] }).creadas[0]
    });
    assert!(primera < segunda);
    let come = -e.ejercito(primera).columna.viveres.por_minuto;
    let factor = mr().logistica.factor_repostaje_en_zona;
    let oferta = ((asentamiento::datos::por(come, factor) + 999) / 1_000).max(1) * 1_000;
    let ahora = e.n.ahora();
    let un_minuto = |trigo: i64, hambrientas: &[u64]| {
        let (mut n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| {
            s.asentamientos.get_mut(&pl).unwrap().economia.almacen.poner(Trigo, trigo);
            for &id in &[primera, segunda] {
                let v = &mut s.ejercitos.get_mut(&id).unwrap().columna.viveres;
                (v.valor_en_t0, v.t0) = (if hambrientas.contains(&id) { 5_000 } else { v.maximo.unwrap() }, ahora);
            }
        });
        n.avanzar_hasta(ahora + 60_000);
        let viveres = [primera, segunda].map(|id| n.ejercito(id).unwrap().columna.viveres.valor_en(n.ahora()));
        (viveres, n.economia(pl).unwrap().almacen.cantidad(Trigo))
    };
    for hambrientas in [&[segunda][..], &[primera, segunda][..]] {
        let (sin_trigo, _) = un_minuto(0, hambrientas);
        let tomado = |trigo| {
            let (v, _) = un_minuto(trigo, hambrientas);
            [v[0] - sin_trigo[0], v[1] - sin_trigo[1]]
        };
        let (mut no, mut si) = (0, 4_000_000);
        assert_ne!(tomado(si), [0, 0]);
        while si - no > 1 {
            let medio = (no + si) / 2;
            if tomado(medio) == [0, 0] {
                no = medio;
            } else {
                si = medio;
            }
        }
        let justo = if hambrientas[0] == primera { [1_000, 0] } else { [0, 1_000] };
        assert_eq!(tomado(si), justo, "una unidad justa va a la de menor id");
        assert_eq!(si % 1_000, 0);
        assert_eq!(un_minuto(si - 1_000, hambrientas).0, sin_trigo, "menos de una unidad de sobra no mueve víveres");
        assert_eq!(un_minuto(si, hambrientas).1, un_minuto(si - 1_000, hambrientas).1, "sale del almacén solo la unidad entera");
        let primero = oferta.min(2_000);
        let dos = if hambrientas.len() == 1 { [0, primero] } else { [primero, (2_000 - primero).min(oferta)] };
        assert_eq!(tomado(si + 1_000), dos);
    }
}

#[test]
#[ignore = "mide: recorridos por plaza y copia del estado con 2.000 héroes; en release"]
fn coste_de_recorridos_y_de_la_replica_con_2000_heroes() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    for k in 0..2_000u32 {
        e.heroe(&format!("c{k}"), k % m.0.campamentos().len() as u32);
    }
    let us = |f: &dyn Fn()| {
        let i0 = std::time::Instant::now();
        (0..1_000).for_each(|_| f());
        i0.elapsed().as_secs_f64() * 1e3
    };
    let plaza = e.a;
    let comensales = us(&|| {
        std::hint::black_box(e.n.soldados_de_guarnicion(plaza));
    });
    let mut s = e.n.estado().clone();
    for i in 0..1_000u64 {
        let campamento = nucleo::CampamentoBandidos { id: i, posicion: Punto::new(0, 0), nivel: 1, origen: nucleo::OrigenBandidos::Descontento(i % 200), bosque: None, ultimo_saqueo: None };
        s.combate.bandidos.insert(i, campamento);
        s.grupos.grupos.insert(i, nucleo::grupos::Grupo { id: i, jefe: 2 * i, miembros: vec![2 * i, 2 * i + 1] });
    }
    for i in 0..2_000u64 {
        use mercenarios::{Ambito, Contratante, Contrato, Objetivo, Trabajo};
        let contrato = Contrato { mercenario: i, contratante: Contratante::Faccion(1), ambito: Ambito::Plaza(i % 200), trabajo: Trabajo::Permanente, objetivo: Objetivo::Faccion(1), plazo: None, firmado_por: 1, puesto_firma: None, firmado_en: 0, vence: None, campamento_base: 0, orden: None, fin_aplazado: None, renombre: 0, cedido_a: None, devolucion_aplazada: false, retenido_hasta: None, juramentado: false };
        s.contratos.contratos.insert(i, contrato);
    }
    let bandidos = us(&|| {
        std::hint::black_box(s.combate.bandidos.values().filter(|b| b.origen == nucleo::OrigenBandidos::Descontento(std::hint::black_box(7))).count());
    });
    let contratos = us(&|| {
        std::hint::black_box(s.contratos.contratos.values().filter(|c| c.ambito == mercenarios::Ambito::Plaza(std::hint::black_box(7))).count());
    });
    let grupo = us(&|| {
        std::hint::black_box(s.grupos.de_heroe(std::hint::black_box(u64::MAX)));
    });
    println!("por llamada: comensales {comensales:.2} µs; descontentos (1.000 campamentos) {bandidos:.2} µs; contratos de una plaza (2.000) {contratos:.2} µs; grupo de un héroe (1.000 grupos) {grupo:.2} µs");
    let rss = || std::fs::read_to_string("/proc/self/statm").ok().and_then(|x| x.split(' ').nth(1)?.parse::<u64>().ok()).unwrap_or(0) * 4;
    let antes = rss();
    let i0 = std::time::Instant::now();
    let copias: Vec<_> = (0..16).map(|_| e.n.estado().clone()).collect();
    let ms = i0.elapsed().as_secs_f64() * 1e3 / 16.0;
    println!("copia del estado: {} KiB de RSS y {ms:.2} ms cada una; foto {} KiB; versión {}", (rss().saturating_sub(antes)) / 16, e.n.estado().serializar().len() / 1024, e.n.version());
    drop(copias);
}

fn convocar(e: &mut Escenario, cuenta: &str, h: u64, ids: &[u64], politica: Politica) -> u64 {
    e.ok(cuenta, Comando::ConvocarEjercito { heroe: h, escuadras: ids.to_vec(), carga: vec![], politica }).creadas[0]
}

fn unirse_a(h: u64, convocatoria: u64, ids: &[u64]) -> Comando {
    Comando::UnirseAConvocatoria { heroe: h, convocatoria, escuadras: ids.to_vec(), carga: vec![] }
}

#[test]
fn convocar_y_unirse_piden_el_mismo_lugar_la_misma_faccion_y_una_salida_posible_y_no_dejan_rastro_al_rechazar() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let (d, id_) = e.con_levas("dana", 0);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: d, faccion: Some(2) });
    let c = e.heroe_en_la_plaza("carla");
    let convocar_ana = |politica, ids: &[u64]| Comando::ConvocarEjercito { heroe: a, escuadras: ids.to_vec(), carga: vec![], politica };
    let (v, hash, ids) = (e.n.version(), e.n.hash_estado(), e.n.estado().siguiente_id);
    assert_eq!(e.rechazada("beto", convocar_ana(Politica::Aceptar, &ia)), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("ana", convocar_ana(Politica::Rechazar, &ia)), rechazos::CONVOCATORIA_POLITICA_INVALIDA);
    assert_eq!(e.rechazada("ana", convocar_ana(Politica::Aceptar, &[99_999])), rechazos::ESCUADRA_AJENA);
    assert_eq!((e.n.version(), e.n.hash_estado(), e.n.estado().siguiente_id), (v, hash, ids), "un rechazo no deja rastro");
    let conv = convocar(&mut e, "ana", a, &ia, Politica::Aceptar);
    assert_eq!(e.rechazada("ana", convocar_ana(Politica::Aceptar, &ia)), rechazos::CONVOCATORIA_YA_EN_ELLA);
    let k = e.n.convocatoria(conv).unwrap();
    assert_eq!((k.lider, k.faccion, k.lugar, k.integrantes.len()), (a, 1, Lugar::Campamento(0), 1));
    assert_eq!(e.n.convocatorias_del_lugar(Lugar::Campamento(0)).len(), 1);
    assert_eq!(e.rechazada("ana", Comando::SalirDelCampamento { campamento: 0, heroe: a, escuadras: ia.clone(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }), rechazos::HEROE_EN_CONVOCATORIA);

    assert_eq!(e.rechazada("carla", unirse_a(c, conv, &[])), rechazos::CONVOCATORIA_OTRO_LUGAR);
    assert_eq!(e.rechazada("dana", unirse_a(d, conv, &id_)), rechazos::CONVOCATORIA_OTRA_FACCION);
    assert_eq!(e.rechazada("beto", unirse_a(b, 9_999, &ib)), rechazos::CONVOCATORIA_DESCONOCIDA);
    assert_eq!(e.rechazada("beto", unirse_a(b, conv, &ia)), rechazos::ESCUADRA_AJENA);
    e.ok("beto", unirse_a(b, conv, &ib));
    assert_eq!(e.n.convocatoria(conv).unwrap().integrantes.iter().map(|i| i.heroe).collect::<Vec<_>>(), vec![a, b]);
    let k = e.n.convocatoria(conv).unwrap();
    let p = nucleo::proyeccion::propios::convocatoria(&e.n, k, nucleo::proyeccion::propios::Espectador::Heroe(Some(a)), 0);
    let de_beto = p.integrantes[1].seleccion.clone().unwrap();
    let tropas: Vec<String> = ib.iter().map(|&s| e.escuadra(b, s).tropa.nombre().to_owned()).collect();
    assert_eq!((de_beto.escuadron_ids.len(), de_beto.tropa_ids), (ib.len(), tropas));
    assert_eq!(de_beto.cantidades, ib.iter().map(|&s| e.escuadra(b, s).cantidad as u32).collect::<Vec<_>>());
    assert_eq!(p.capacidad_carga, 2 * mr().logistica.capacidad_carro);
    let antes = e.n.version_de(nucleo::Clase::Convocatoria, conv);
    e.ok("admin", Comando::DarMonedas { heroe: b, cantidad: 1 });
    assert!(e.n.version_de(nucleo::Clase::Convocatoria, conv) > antes, "lo de un integrante vuelve a mandar la convocatoria");
    assert_eq!(e.rechazada("beto", unirse_a(b, conv, &ib)), rechazos::CONVOCATORIA_YA_EN_ELLA);
    assert_eq!(hechos(&e.n, "convocatoria.unido").len(), 1);
    e.ok("beto", Comando::CambiarSeleccionDeConvocatoria { heroe: b, escuadras: vec![ib[0]], carga: vec![] });
    assert_eq!(e.n.convocatoria(conv).unwrap().integrantes[1].seleccion.escuadras, vec![ib[0]]);
    assert_eq!(e.rechazada("beto", Comando::CancelarConvocatoria { heroe: b }), rechazos::CONVOCATORIA_SOLO_EL_LIDER);
    assert_eq!(e.rechazada("ana", Comando::SepararseDeConvocatoria { heroe: a }), rechazos::CONVOCATORIA_EL_LIDER_CANCELA);
    assert_eq!(e.rechazada("carla", Comando::SepararseDeConvocatoria { heroe: c }), rechazos::CONVOCATORIA_NO_ESTAS);
    e.ok("beto", Comando::SepararseDeConvocatoria { heroe: b });
    assert_eq!(e.n.convocatoria(conv).unwrap().integrantes.len(), 1);
    e.ok("beto", unirse_a(b, conv, &ib));
    e.ok("ana", Comando::CancelarConvocatoria { heroe: a });
    assert!(e.n.convocatoria(conv).is_none());
    assert_eq!(hechos(&e.n, "convocatoria.cancelada").len(), 1);
    assert!(ia.iter().all(|&s| e.escuadra(a, s).contenedor == Contenedor::Campamento));
    assert_eq!(e.n.heroe(b).unwrap().heroe.presencia.ubicacion, Ubicacion::Mercenarios(0));

    let conv = convocar(&mut e, "ana", a, &ia, Politica::Aceptar);
    e.ok("beto", unirse_a(b, conv, &ib));
    let col = e.ok("ana", Comando::PartirConvocatoria { heroe: a, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    let tropas = nucleo::proyeccion::propios::ejercito(&e.n, e.ejercito(col)).tropas;
    let esperadas: Vec<(String, u32)> = [(a, &ia), (b, &ib)].into_iter().flat_map(|(h, ss)| ss.iter().map(move |&s| (h, s))).map(|(h, s)| (e.escuadra(h, s).tropa.nombre().to_owned(), e.escuadra(h, s).cantidad as u32)).collect();
    assert_eq!(tropas.iter().map(|x| (x.tropa_id.clone(), x.cantidad)).collect::<Vec<_>>(), esperadas);
    let antes = e.ejercito(col).version;
    e.ok("admin", Comando::DarMonedas { heroe: b, cantidad: 1 });
    assert!(e.ejercito(col).version > antes, "lo de un integrante vuelve a mandar el ejército");
}

#[test]
fn con_preguntar_la_peticion_a_la_convocatoria_vive_diez_segundos_y_el_silencio_es_un_no() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let conv = convocar(&mut e, "ana", a, &ia, Politica::Preguntar);
    let t = e.n.ahora();
    e.ok("beto", unirse_a(b, conv, &ib));
    assert_eq!(e.n.convocatoria(conv).unwrap().integrantes.len(), 1, "preguntar no mete todavía");
    assert_eq!(e.n.convocatoria(conv).unwrap().peticiones[0].expira_en, t + 10_000);
    assert_eq!(hechos(&e.n, "convocatoria.union_pedida").len(), 1);
    let responder = |aceptar| Comando::ResponderPeticionDeConvocatoria { heroe: a, convocatoria: conv, solicitante: b, aceptar };
    assert_eq!(e.rechazada("beto", Comando::ResponderPeticionDeConvocatoria { heroe: b, convocatoria: conv, solicitante: b, aceptar: true }), rechazos::CONVOCATORIA_SOLO_EL_LIDER);
    e.ok("ana", responder(false));
    assert!(e.n.convocatoria(conv).unwrap().peticiones.is_empty());
    assert_eq!(hechos(&e.n, "convocatoria.union_rechazada").len(), 1);
    let t2 = e.n.ahora();
    e.ok("beto", unirse_a(b, conv, &ib));
    e.n.avanzar_hasta(t2 + 9_999);
    assert_eq!(e.n.convocatoria(conv).unwrap().peticiones.len(), 1);
    e.n.avanzar_hasta(t2 + 10_000);
    assert!(e.n.convocatoria(conv).unwrap().peticiones.is_empty());
    assert_eq!(hechos(&e.n, "convocatoria.peticion_caducada").len(), 1);
    assert_eq!(e.rechazada("ana", responder(true)), rechazos::CONVOCATORIA_NO_HAY_PETICION);
    e.ok("beto", unirse_a(b, conv, &ib));
    e.ok("ana", responder(true));
    assert_eq!(e.n.convocatoria(conv).unwrap().integrantes.len(), 2);
    e.avanzar(MIN);
    assert_eq!(hechos(&e.n, "convocatoria.peticion_caducada").len(), 1);
    assert_eq!(hechos(&e.n, "convocatoria.unido").len(), 1);
}

#[test]
fn partir_es_todo_o_nada_y_sale_un_ejercito_con_lo_que_cada_uno_eligio() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let conv = convocar(&mut e, "ana", a, &ia, Politica::Preguntar);
    e.ok("beto", unirse_a(b, conv, &ib));
    e.ok("ana", Comando::ResponderPeticionDeConvocatoria { heroe: a, convocatoria: conv, solicitante: b, aceptar: true });
    assert_eq!(e.rechazada("beto", Comando::PartirConvocatoria { heroe: b, caravana_fundacion: None, caravanas: vec![] }), rechazos::CONVOCATORIA_SOLO_EL_LIDER);
    e.ok("admin", Comando::FijarResidencia { heroe: b, residencia: None });
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", Comando::PartirConvocatoria { heroe: a, caravana_fundacion: None, caravanas: vec![] }), rechazos::CONVOCATORIA_NO_PUEDE_SALIR);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash), "todo o nada: ni el Líder sale");
    assert!(e.n.convocatoria(conv).is_some());
    e.ok("beto", Comando::SepararseDeConvocatoria { heroe: b });
    let col = e.ok("ana", Comando::PartirConvocatoria { heroe: a, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    let c = &e.ejercito(col).columna;
    assert_eq!((c.tipo, c.politica, c.lider, c.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), c.escuadras.clone()), (TipoColumna::Ejercito, Politica::Preguntar, a, vec![a], ia));
    assert!(e.n.convocatoria(conv).is_none());
    assert_eq!(e.n.heroe(a).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(col));
    assert_eq!(hechos(&e.n, "convocatoria.partio").len(), 1);
    assert_eq!(e.ejercito(col).columna.viveres.maximo, Some(35_000));
    assert_eq!(e.rechazada("ana", Comando::PartirConvocatoria { heroe: a, caravana_fundacion: None, caravanas: vec![] }), rechazos::CONVOCATORIA_NO_ESTAS);
}

#[test]
fn quien_sale_del_lugar_por_su_cuenta_se_queda_fuera_de_la_convocatoria_al_partir() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let (c, ic) = e.con_levas("carla", 0);
    let conv = convocar(&mut e, "ana", a, &ia, Politica::Aceptar);
    e.ok("beto", unirse_a(b, conv, &ib));
    e.ok("carla", unirse_a(c, conv, &ic));
    e.ok("beto", Comando::Desconectarse { heroe: b });
    e.avanzar(150_000);
    let col = e.ok("ana", Comando::PartirConvocatoria { heroe: a, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    let c1 = &e.ejercito(col).columna;
    assert_eq!(c1.participantes.iter().map(|p| p.heroe).collect::<Vec<_>>(), vec![a, c], "el que se fue no parte");
    assert_eq!(c1.escuadras.len(), ia.len() + ic.len());
    let (d, id_) = e.con_levas("dana", 0);
    convocar(&mut e, "dana", d, &id_, Politica::Aceptar);
    e.ok("dana", Comando::Desconectarse { heroe: d });
    e.avanzar(150_000);
    assert!(e.n.heroe(d).unwrap().heroe.presencia.fuera());
    assert_eq!(e.rechazada("dana", Comando::PartirConvocatoria { heroe: d, caravana_fundacion: None, caravanas: vec![] }), rechazos::HEROE_FUERA_DEL_MUNDO);
}

impl Escenario {
    fn ok_en(&mut self, t: Instante, actor: &str, c: Comando) -> Respuesta {
        let p = self.peticion(actor, c);
        let r = self.n.aplicar_en(t, p);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn avanzar_hasta(&mut self, t: Instante) {
        self.n.avanzar_hasta(t);
    }
    fn leva_en(&mut self, t: Instante, cuenta: &str) -> (u64, Vec<u64>) {
        let h = self.ok_en(t, cuenta, Comando::CrearHeroe { cuenta: cuenta.into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
        self.ok_en(t, "admin", Comando::FijarFaccionDeHeroe { heroe: h, faccion: Some(1) });
        let ids = self.leva(h);
        (h, ids)
    }
}

fn formar(e: &mut Escenario, base: Instante, avanzar: &dyn Fn(&mut Escenario, Instante)) -> (u64, u64, u64, u64) {
    let (ana, ia) = e.leva_en(base, "ana");
    let (beto, ib) = e.leva_en(base, "beto");
    let (carla, ic) = e.leva_en(base, "carla");
    let conv = e.ok_en(base, "ana", Comando::ConvocarEjercito { heroe: ana, escuadras: ia, carga: vec![], politica: Politica::Preguntar }).creadas[0];
    e.ok_en(base, "beto", unirse_a(beto, conv, &ib));
    avanzar(e, base + 5_000);
    e.ok_en(base + 5_000, "ana", Comando::ResponderPeticionDeConvocatoria { heroe: ana, convocatoria: conv, solicitante: beto, aceptar: true });
    avanzar(e, base + MIN);
    let col = e.ok_en(base + MIN, "ana", Comando::PartirConvocatoria { heroe: ana, caravana_fundacion: None, caravanas: vec![] }).creadas[0];
    e.ok_en(base + MIN, "carla", Comando::SalirDelCampamento { campamento: 0, heroe: carla, escuadras: ic, carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None });
    (ana, beto, carla, col)
}

fn guion(e: &mut Escenario, avanzar: &dyn Fn(&mut Escenario, Instante)) {
    let base = 24 * HORA;
    avanzar(e, base);
    let (ana, beto, carla, col) = formar(e, base, avanzar);
    e.ok_en(base + MIN, "carla", Comando::UnirseEnCampo { heroe: carla, ejercito: col });
    avanzar(e, base + 2 * MIN);
    e.ok_en(base + 2 * MIN, "carla", Comando::UnirseEnCampo { heroe: carla, ejercito: col });
    e.ok_en(base + 2 * MIN, "ana", Comando::ResponderPeticionDeUnion { heroe: ana, ejercito: col, solicitante: carla, aceptar: true });
    avanzar(e, base + 10 * MIN);
    e.ok_en(base + 10 * MIN, "beto", Comando::Desconectarse { heroe: beto });
    avanzar(e, base + 20 * MIN);
    e.ok_en(base + 20 * MIN, "beto", Comando::Conectarse { heroe: beto });
    avanzar(e, base + 30 * MIN);
    e.ok_en(base + 30 * MIN, "ana", Comando::CederLiderazgo { heroe: ana, sucesor: carla });
    e.ok_en(base + 30 * MIN, "ana", Comando::SepararseDelEjercito { heroe: ana });
    avanzar(e, base + 31 * MIN);
    e.ok_en(base + 31 * MIN, "ana", Comando::EntrarEnCampamento { campamento: 0, heroe: ana });
    avanzar(e, base + 40 * HORA);
    e.ok_en(base + 40 * HORA, "carla", Comando::EntrarEnCampamento { campamento: 0, heroe: carla });
    avanzar(e, base + 42 * HORA);
    e.n.avanzar_hasta(base + 42 * HORA);
}

fn correr(m: &M, semilla: u64, avanzar: &dyn Fn(&mut Escenario, Instante)) -> Nucleo {
    let mut e = escenario(m, semilla);
    guion(&mut e, avanzar);
    e.n
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let m = con_mundo!();
    let normal = correr(m, 3, &|e, t| e.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), correr(m, 3, &|e, t| e.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), correr(m, 3, &|_, _| {}).hash_estado(), "acelerado de un golpe");
    let a_trozos = correr(m, 3, &|e, t| {
        let ahora = e.n.ahora();
        for s in 1..=5 {
            e.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    assert_ne!(normal.hash_estado(), correr(m, 4, &|e, t| e.avanzar_hasta(t)).hash_estado(), "otra semilla, otro mundo");
    let ana = normal.heroe_de_cuenta("ana").unwrap();
    assert_eq!(ana.heroe.presencia.ubicacion, Ubicacion::Mercenarios(0));
    let carla = normal.heroe_de_cuenta("carla").unwrap();
    assert_eq!((carla.columna, carla.heroe.presencia.ubicacion), (None, Ubicacion::Mercenarios(0)), "el ejército entró entero");
    let beto = normal.heroe_de_cuenta("beto").unwrap();
    assert!(beto.columna.is_some_and(|c| normal.ejercito(c).is_some()), "la columna de «beto» sigue en el mapa");
    for h in ["columna.peticion_caducada", "columna.separacion", "columna.liderazgo_cedido", "ejercito.entra_en_campamento", "tropas.desercion", "convocatoria.partio"] {
        assert!(!hechos(&normal, h).is_empty(), "el guion no produjo «{h}»");
    }
    let vigentes = normal.estado().cola.volcar().iter().filter(|ev| normal.estado().generaciones.es_vigente(ev.clave) && matches!(ev.carga, Carga::Militar(SucesoMilitar::Desercion))).count();
    assert!(vigentes <= normal.estado().ejercitos.len(), "{vigentes} deserciones vigentes");
    let mut sin_guion = escenario(m, 3);
    sin_guion.avanzar(42 * HORA);
    assert_ne!(normal.hash_estado(), sin_guion.n.hash_estado());
}

#[test]
fn recuperar_desde_foto_con_una_convocatoria_ya_partida_y_una_peticion_viva_da_el_mismo_mundo() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    let base = 24 * HORA;
    let primera_mitad = |e: &mut Escenario| {
        e.avanzar_hasta(base);
        let (ana, beto, carla, col) = formar(e, base, &|e, t| e.avanzar_hasta(t));
        e.ok_en(base + MIN, "carla", Comando::UnirseEnCampo { heroe: carla, ejercito: col });
        (ana, beto, carla, col)
    };
    let segunda_mitad = |e: &mut Escenario, ana: u64, carla: u64, col: u64| {
        e.avanzar_hasta(base + 3 * MIN);
        assert!(e.ejercito(col).columna.peticiones.is_empty(), "la petición venció tras recuperar");
        e.ok_en(base + 3 * MIN, "carla", Comando::UnirseEnCampo { heroe: carla, ejercito: col });
        e.ok_en(base + 3 * MIN, "ana", Comando::ResponderPeticionDeUnion { heroe: ana, ejercito: col, solicitante: carla, aceptar: true });
        e.ok_en(base + 3 * MIN, "ana", Comando::MarcharA { ejercito: col, destino: e.plaza() });
        e.avanzar_hasta(base + 40 * HORA);
    };

    let sin_parar = {
        let mut e = escenario(m, 9);
        let (ana, _, carla, col) = primera_mitad(&mut e);
        e.avanzar_hasta(base + 2 * MIN);
        segunda_mitad(&mut e, ana, carla, col);
        (e.n.hash_estado(), e.n.estado().serializar())
    };
    let (a_mitad, ana, carla, col, cuenta) = {
        let mut n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        let p = sitio_rico(&n, &m.0, 0, 1);
        let a = fundar(&mut n, 0, "ana", 1, p);
        let mut e = Escenario { n, a, cuenta: 0 };
        let (ana, _, carla, col) = primera_mitad(&mut e);
        assert_eq!(e.ejercito(col).columna.peticiones.len(), 1);
        let bytes = e.n.estado().serializar();
        let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
        assert_eq!((vuelta.serializar(), vuelta.hash()), (bytes, e.n.estado().hash()));
        e.n.foto_ahora();
        e.avanzar_hasta(base + 2 * MIN);
        e.n.apagar().unwrap();
        (e.n.hash_estado(), ana, carla, col, e.cuenta)
    };
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), a_mitad, "foto + registro reconstruyen el mismo mundo, con la columna y la petición viva");
    let a = *n.estado().asentamientos.keys().next().unwrap();
    let mut e = Escenario { n, a, cuenta };
    segunda_mitad(&mut e, ana, carla, col);
    assert_eq!(e.n.hash_estado(), sin_parar.0);
    assert_eq!(e.n.estado().serializar(), sin_parar.1, "el estado recuperado sigue igual que el que no se interrumpió");
    e.n.apagar().unwrap();
}

fn se_mete(plan: &base::Plan, centro: Punto, radio: i64) -> bool {
    plan.vertices.windows(2).any(|w| {
        let (a, b) = (w[0].p, w[1].p);
        let n = (a.dist(b) / 250).max(1);
        (0..=n).any(|k| Punto::new(a.x + (b.x - a.x) * k / n, a.y + (b.y - a.y) * k / n).dist(centro) < radio - 100)
    })
}

#[test]
fn una_columna_que_pasa_junto_a_una_plaza_la_rodea_en_vez_de_cruzarla() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let a = e.a;
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: a, nivel: 5 });
    let (plaza, radio) = (e.plaza(), e.n.radio_en(e.plaza()));
    assert!(radio > 5_000, "la plaza de nivel 5 mide más de 5 u de radio: {radio}");
    let lejos = radio + 6_000;
    let par = (0..16).map(|k| {
        let d = comun::real::hacia(Punto::new(0, 0), lejos, k * 45 / 2);
        let (dx, dy) = (d.x, d.y);
        (Punto::new(plaza.x - dx, plaza.y - dy), Punto::new(plaza.x + dx, plaza.y + dy))
    }).find(|&(o, d)| {
        let recta = e.n.rutas().ruta(o, d, &rutas::Opciones::de_columna());
        recta.is_some_and(|c| se_mete(&c.a_plan(0, 1_000, 0), plaza, radio))
    });
    let Some((origen, destino)) = par else { panic!("no hay dos puntos opuestos con una ruta que cruce la plaza") };
    let col = e.n.crear_ejercito(e.n.ahora(), "ana", 1, origen, 5_000, 100_000).unwrap();
    e.ok("ana", Comando::MarcharA { ejercito: col, destino });
    let plan = e.ejercito(col).plan.clone();
    assert!(!se_mete(&plan, plaza, radio), "la columna rodea la plaza: {:?}", plan.vertices.iter().map(|v| v.p).collect::<Vec<_>>());
    e.n.avanzar_hasta(plan.fin().unwrap());
    assert!(e.ejercito(col).posicion.dist(destino) <= 1, "y llega a donde iba");
}

#[test]
fn en_una_formacion_no_se_deja_la_faccion() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    let (a, ia) = e.con_levas("ana", 0);
    let (b, ib) = e.con_levas("beto", 0);
    let personal = |e: &mut Escenario, cuenta, h, ids: &[u64]| e.ok(cuenta, Comando::SalirDelCampamento { campamento: 0, heroe: h, escuadras: ids.to_vec(), carga: vec![], politica: Politica::Rechazar, caravana_fundacion: None }).creadas[0];
    let ca = personal(&mut e, "ana", a, &ia);
    personal(&mut e, "beto", b, &ib);
    e.ok("ana", Comando::OrganizarEjercito { heroe: a, politica: Politica::Aceptar });
    e.ok("beto", Comando::UnirseEnCampo { heroe: b, ejercito: ca });
    assert_eq!(e.rechazada("beto", Comando::DejarFaccion { heroe: b }), rechazos::FACCION_EN_EJERCITO);
    e.avanzar(10 * MIN);
    assert!(!e.ejercito(ca).columna.es_formacion(), "se deshizo");
    e.ok("beto", Comando::DejarFaccion { heroe: b });
}

#[test]
fn rut_10_marchar_no_permite_salir_por_la_ultima_celda() {
    let m = con_mundo!();
    let (x, alto) = m.0.tamano();
    let y = (2000..alto).step_by(4000).find(|&y| m.0.transitable_en(x - 1500, y)).unwrap();
    for fin in [x - 500, x + 500] {
        let mut e = escenario(m, 7);
        let origen = Punto::new(x - 1500, y);
        let destino = Punto::new(fin, y);
        let col = e.n.crear_ejercito(e.n.ahora(), "ana", 1, origen, 5_000, 100_000).unwrap();
        let r = e.ord("ana", Comando::MarcharA { ejercito: col, destino });
        if r.aceptada() {
            let llegada = e.ejercito(col).plan.fin().unwrap();
            e.n.avanzar_hasta(llegada);
            let final_real = e.ejercito(col).posicion;
            println!("ancho={x} destino={destino:?} llegada={final_real:?}");
            assert!(final_real.x < x);
            assert_eq!(final_real, destino);
        }
        assert_eq!(r.aceptada(), fin < x, "{r:?}");
    }
}

#[test]
fn quien_llega_a_un_campamento_se_para_en_su_puerta_donde_se_puede_pisar_y_puede_volver_a_marchar() {
    let m = con_mundo!();
    let mut e = Escenario { n: Nucleo::nuevo(arranque(m, 7)), a: 0, cuenta: 0 };
    let mut atascadas = Vec::new();
    for i in 0..m.0.campamentos().len() {
        let centro = campamento(&m.0, i);
        for origen in (0..360).step_by(15).map(|g| comun::real::hacia(centro, 20_000, g)) {
            if m.1.ruta(origen, centro, &rutas::Opciones::de_columna()).is_none() {
                continue;
            }
            let col = e.n.crear_ejercito(e.n.ahora(), "ana", 1, origen, 5_000, 100_000).unwrap();
            e.ok("ana", Comando::MarcharA { ejercito: col, destino: centro });
            e.n.avanzar_hasta(e.ejercito(col).plan.fin().unwrap());
            let llega = e.ejercito(col).posicion;
            assert!((2_199..=3_200).contains(&llega.dist(centro)), "a la puerta del campamento {i}: {llega:?}");
            if !e.ord("ana", Comando::MarcharA { ejercito: col, destino: origen }).aceptada() {
                atascadas.push((i, origen, llega));
            }
        }
    }
    assert!(atascadas.is_empty(), "{} columnas no pueden salir de la puerta: {atascadas:?}", atascadas.len());
}

#[test]
fn mil_03_repostar_sin_transferir_una_unidad_no_da_exito_ni_notifica() {
    let m = con_mundo!();
    let mut e = escenario(m, 7);
    e.avanzar(24 * HORA);
    let plaza = e.a;
    e.dar(plaza, Trigo, 1_000_000);
    for i in 0..=e.almacen(Trigo) / base::UNIDAD + 1 {
        let cuenta = format!("repostaje{i}");
        let id = e.n.crear_ejercito(e.n.ahora(), &cuenta, 1, e.plaza(), 500, 5_000).unwrap();
        let heroe = e.ejercito(id).columna.lider;
        let antes = (e.almacen(Trigo), e.viveres(id), hechos(&e.n, "ejercito.reabastecido").len());
        let respuesta = e.ord(&cuenta, Comando::Repostar { heroe, asentamiento: plaza });
        let tomado = antes.0 - e.almacen(Trigo);
        assert_eq!(tomado, e.viveres(id) - antes.1);
        if tomado == 0 {
            assert!(i > 0);
            assert_eq!((respuesta.aceptada(), hechos(&e.n, "ejercito.reabastecido").len()), (false, antes.2), "{respuesta:?}, trigo restante {}", antes.0);
            assert_eq!(codigo(&respuesta), rechazos::REPOSTAR_SIN_EXISTENCIAS);
            return;
        }
        assert!(respuesta.aceptada() && tomado > 0 && tomado % base::UNIDAD == 0);
    }
    panic!("no se agotó el excedente");
}

#[path = "columnas/territorio.rs"]
mod auditoria_territorio;

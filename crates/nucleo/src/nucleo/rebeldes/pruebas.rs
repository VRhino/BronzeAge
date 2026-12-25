use super::*;
use asentamiento::almacen::Almacen;
use asentamiento::pueblos::{Cultivo, EstadoPueblo, Pueblo, Sitio};
use asentamiento::avanzadas::{Avanzada, Estado as EstadoAvanzada};
use asentamiento::catalogo::Tipo;
use base::MS_POR_MINUTO;
use crate::{Ajustes, Arranque, Reglas};
use mundo::{Mundo, OpcionesValidacion};
use persistencia::{Config, Foto, Sincronia};
use rutas::Rutas;
use std::sync::{Arc, OnceLock};
use combate::ciclo::{Asignacion, EstadoBatalla, Instancia, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;
use crate::{Comando, Peticion};

const MIN: Instante = MS_POR_MINUTO;

type M = (Arc<Mundo>, Arc<Rutas>);

fn mundo() -> Option<&'static M> {
    static M: OnceLock<Option<M>> = OnceLock::new();
    M.get_or_init(|| {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
        let hash = mundo::hash_acordado(&raiz).expect("generador/mundo-acordado.json");
        let bin = std::fs::read(raiz.join(format!("salida/mundo/mundo-{hash}.bin"))).ok()?;
        let m = Mundo::cargar(&bin, &OpcionesValidacion::default()).expect("artefacto válido");
        let r = Arc::new(Rutas::desde_mundo(&m));
        Some((Arc::new(m), r))
    })
    .as_ref()
}

fn arranque(m: &M, reglas: Reglas) -> Arranque {
    Arranque { reglas, ajustes: Ajustes::default(), semilla: 48, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

fn nucleo_con(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let l = &mut Arc::make_mut(&mut reglas.economia.militar).liderazgo;
    l.base = l.tope;
    ajustar(&mut reglas);
    Nucleo::nuevo(arranque(m, reglas))
}

fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut crate::Estado)) -> (Nucleo, tempfile::TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = crate::Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    persistencia::Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(arranque(m, reglas), dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

fn sitio_rico(n: &Nucleo, m: &Mundo, faccion: u32) -> Punto {
    let p = m.campamentos()[0].posicion.unwrap();
    let c = Punto::new(p.x, p.y);
    for r in (0..12).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let (co, se) = trazado::cos_sen_1000(g);
            let q = Punto::new(c.x + r * i64::from(co) / 1000, c.y + r * i64::from(se) / 1000);
            if n.viabilidad(q, faccion).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3) {
                return q;
            }
        }
    }
    panic!("sin sitio rico cerca del campamento 0");
}

fn fundar_sin_gobernador(n: &mut Nucleo, dueno: &str, faccion: u32, p: Punto) -> (u64, u64) {
    let t = n.ahora();
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("caravana-{dueno}-{e}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    let lider = n.ejercito(e).unwrap().columna.lider;
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("fundar-{dueno}-{e}"), Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    (r.creadas[0], lider)
}

struct Esc {
    n: Nucleo,
    plaza: u64,
    aldea: u64,
    atalaya: u64,
    cuenta: u64,
    _dir: tempfile::TempDir,
}

fn montar(m: &M, unity: bool) -> Esc {
    let mut n = nucleo_con(m, |r| r.batallas_en_unity = unity);
    let p = sitio_rico(&n, &m.0, 1);
    let (plaza, _) = fundar_sin_gobernador(&mut n, "ana", 1, p);
    let (mut aldea, mut atalaya) = (0, 0);
    let (n, dir) = retocado(m, &n, |e| {
        (aldea, atalaya) = (e.siguiente_id, e.siguiente_id + 1);
        e.siguiente_id += 2;
        let a = e.asentamientos.get_mut(&plaza).unwrap();
        let capacidad = e.reglas.economia.datos.pueblos.capacidad_almacen;
        a.economia.pueblos.push(Pueblo {
            id: aldea,
            tipo: Tipo::Granja,
            sitio: Sitio::Punto { pos: Punto::new(a.posicion.x + 3_000, a.posicion.y), fertilidad: 1_000_000, cultivo: Cultivo::Trigo },
            nivel: 1,
            estado: EstadoPueblo::Activo,
            mejora: None,
            rebano: None,
            almacen: Almacen::nuevo(capacidad),
            carro: None,
            lleno: false,
            nombre: String::new(),
            incidente: None,
            saqueado_hasta: None,
        });
        a.economia.avanzadas.push(Avanzada { id: atalaya, posicion: Punto::new(a.posicion.x - 3_000, a.posicion.y), etapa: Etapa::Atalaya, estado: EstadoAvanzada::Operativa, obra: None, almacen: Almacen::nuevo(0), incidente: None });
    });
    Esc { n, plaza, aldea, atalaya, cuenta: 0, _dir: dir }
}

impl Esc {
    fn ok(&mut self, actor: &str, c: Comando) -> crate::Respuesta {
        self.cuenta += 1;
        let t = self.n.ahora();
        let p = Peticion::nueva(actor, &format!("r{}", self.cuenta), c);
        let r = self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
        assert!(r.aceptada(), "{r:?}");
        r
    }

    fn heroe_con_milicia(&mut self, cuenta: &str) -> (u64, u64) {
        let p = self.n.estado().asentamientos[&self.plaza].posicion;
        self.heroe_en(cuenta, 1, Punto::new(p.x + 3_000, p.y))
    }

    fn heroe_en(&mut self, cuenta: &str, faccion: u32, punto: Punto) -> (u64, u64) {
        let t = self.n.ahora();
        let col = self.n.crear_ejercito(t, cuenta, faccion, punto, 500, 100_000).unwrap();
        let heroe = self.n.ejercito(col).unwrap().columna.lider;
        let tropa = Tropa::MiliciaLanceros;
        let cantidad = militar::Reglas::cargar().tropas.tropa(tropa).unidades;
        let escuadra = self.ok("admin", Comando::DarEscuadra { heroe, tropa, cantidad }).creadas[0];
        (heroe, escuadra)
    }

    fn guarnecer_aldea(&mut self, heroe: u64, escuadra: u64) {
        let pueblo = self.aldea;
        self.ok("admin", Comando::GuarnecerPueblo { heroe, pueblo, escuadras: vec![escuadra] });
    }

    fn guarnecer_atalaya(&mut self, heroe: u64, escuadra: u64) {
        let (plaza, avanzada) = (self.plaza, self.atalaya);
        self.ok("admin", Comando::FijarResidencia { heroe, residencia: Some(militar::heroe::Residencia::Asentamiento(plaza as u32)) });
        self.ok("admin", Comando::GuarnecerAvanzada { heroe, avanzada, escuadras: vec![escuadra] });
    }

    fn entrar_en_aldea(&mut self, heroe: u64) {
        let pueblo = self.aldea;
        self.ok("admin", Comando::EntrarEnPueblo { pueblo, heroe });
    }

    fn intentar(&mut self, estructura: Estructura) {
        let (plaza, t) = (self.plaza, self.n.ahora());
        self.n.intentar_ocupacion(plaza, estructura, 1, t);
        self.n.cerrar_version(t, false);
    }

    fn incidente_aldea(&self) -> Option<Incidente> {
        self.n.pueblo(self.aldea).unwrap().1.incidente
    }

    fn incidente_atalaya(&self) -> Option<Incidente> {
        self.n.avanzada(self.atalaya).unwrap().1.incidente
    }

    fn hechos(&self, codigo: &str) -> Vec<crate::EventoNucleo> {
        let desde = (0..=self.n.version()).find(|&v| self.n.cambios_desde(v).is_some()).expect("el registro llega a ahora");
        self.n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }

    fn escuadra(&self, heroe: u64, id: u64) -> militar::escuadra::Escuadra {
        self.n.heroe(heroe).unwrap().heroe.escuadra(id).unwrap().clone()
    }

    fn batalla(&self) -> u64 {
        let v: Vec<u64> = self.n.batallas().map(|b| b.id).collect();
        assert_eq!(v.len(), 1, "una sola batalla");
        v[0]
    }

    fn foto(&self, m: &M) {
        let bytes = self.n.estado().serializar();
        let vuelta = crate::Estado::deserializar(&bytes, &self.n.estado().reglas, m.0.hash()).unwrap();
        assert_eq!((vuelta.serializar(), vuelta.batallas.clone()), (bytes, self.n.estado().batallas.clone()));
    }

    fn jugar(&mut self, id: u64, ganador: Lado, muertos: i64) {
        let t = self.n.ahora();
        let b = self.n.batalla(id).unwrap();
        let (revision, humanos): (u32, Vec<u64>) = (b.ticket.revision, b.heroes_que_combaten().collect());
        let tokens = humanos.iter().filter(|&&h| b.participante(h).is_some_and(|p| p.controlador == militar::heroe::Controlador::Humano)).map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: 9_999_999 }).collect();
        let a = Asignacion { intento: "a1".into(), servidor: "x".into(), revision, instancia: Instancia { host: "10.0.0.1".into(), puerto: 7777, protocolo: "udp".into() }, tokens };
        let res = ResultadoDeBatalla {
            resultado_id: format!("res-{id}"),
            revision,
            intento: "a1".into(),
            inicio: 1_000,
            fin: 61_000,
            ganador,
            razon: Razon::ObjetivosCapturados,
            objetivos: vec![("bandera".into(), Some(ganador))],
            por_escuadra: b.escuadras_de().map(|e| ResultadoEscuadra { escuadra: e.id, desplegados: e.efectivos, supervivientes_al_cierre: e.efectivos - muertos.min(e.efectivos), muertos: muertos.min(e.efectivos) }).collect(),
            por_heroe: humanos.iter().map(|&h| ResultadoHeroe { heroe: h, participo: true, sobrevivio_al_cierre: true, derrotado: None }).collect(),
            version_servidor: "v1".into(),
            carros_perdidos: vec![],
            empate: false,
        };
        for (k, c) in [Comando::RegistrarAsignacion { batalla: id, asignacion: a }, Comando::ConfirmarInicio { batalla: id, intento: "a1".into(), revision }, Comando::AplicarResultado { batalla: id, resultado: res }].into_iter().enumerate() {
            self.cuenta += 1;
            let r = self.n.aplicar_en(t, Peticion::de_servidor_de_batalla("srv", &format!("s{}-{k}", self.cuenta), c));
            assert!(r.aceptada(), "{r:?}");
        }
    }
}

fn dato(e: &crate::EventoNucleo, k: &str) -> i64 {
    e.dato(k).unwrap_or_else(|| panic!("el hecho no lleva «{k}»: {e:?}"))
}

#[test]
fn sin_nadie_la_ocupacion_sale_directa() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let aldea = e.aldea;
    e.n.asegurar_guarnicion_de_pueblo(aldea, 0);
    e.n.estado.combate.guarniciones.get_mut(&aldea).unwrap().escuadra.cantidad = 0;
    e.intentar(Estructura::Pueblo(aldea));
    assert!(matches!(e.incidente_aldea(), Some(Incidente::Ocupacion { gravedad: 1, .. })), "{:?}", e.incidente_aldea());
    assert_eq!(e.n.batallas().count(), 0);
    let h = e.hechos("orden.ocupacion");
    assert_eq!((h.len(), dato(&h[0], "pueblo"), dato(&h[0], "tipo"), dato(&h[0], "gravedad")), (1, aldea as i64, 1, 1));
}

#[test]
fn solo_la_guarnicion_de_serie_se_decide_con_numeros_y_nunca_aguanta() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let aldea = e.aldea;
    e.intentar(Estructura::Pueblo(aldea));
    assert_eq!(e.n.batallas().count(), 0, "sin convocatoria");
    assert!(matches!(e.incidente_aldea(), Some(Incidente::Ocupacion { gravedad: 1, nivel_plaza, .. }) if nivel_plaza == e.n.estado().asentamientos[&e.plaza].economia.nivel));
    let g = &e.n.estado().combate.guarniciones[&aldea];
    let completa = 30;
    assert_eq!((g.escuadra.cantidad, g.repone_en.is_some()), (completa - (completa * 25 + 50) / 100, true), "cae el 25 %");
    assert_eq!(e.hechos("orden.ocupacion").len(), 1);
}

#[test]
fn un_intento_sobre_una_estructura_ocupada_no_hace_nada() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let aldea = e.aldea;
    e.intentar(Estructura::Pueblo(aldea));
    let antes = e.incidente_aldea();
    e.n.avanzar_hasta(e.n.ahora() + MIN);
    e.intentar(Estructura::Pueblo(aldea));
    assert_eq!((e.incidente_aldea(), e.hechos("orden.ocupacion").len()), (antes, 1), "la primera ocupación manda: ni otra fecha ni otro hecho");
}

#[test]
fn con_jugadores_dentro_y_sin_servidores_se_decide_con_numeros_y_los_jugadores_vuelven_con_sus_bajas() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (hj, sj) = e.heroe_con_milicia("bea");
    e.guarnecer_aldea(hj, sj);
    let (hd, sd) = e.heroe_con_milicia("cora");
    e.entrar_en_aldea(hd);
    let (mon, xp) = (e.n.heroe(hd).unwrap().heroe.monedas, e.n.heroe(hd).unwrap().heroe.experiencia);
    assert_eq!(e.escuadra(hj, sj).contenedor, Contenedor::Pueblo(e.aldea));
    let antes = (e.escuadra(hj, sj).cantidad, e.escuadra(hd, sd).cantidad);
    let aldea = e.aldea;
    e.intentar(Estructura::Pueblo(aldea));
    assert_eq!(e.n.batallas().count(), 0);
    assert!(e.incidente_aldea().is_some(), "ocupada");
    let (s, d) = (e.escuadra(hj, sj), e.escuadra(hd, sd));
    assert_eq!(s.contenedor, Contenedor::Campamento, "la tropa de jugadores vuelve a su campamento");
    assert!(s.cantidad > 0, "con sus bajas, no a 0");
    assert_ne!(e.n.heroe(hd).unwrap().heroe.presencia.ubicacion, Ubicacion::Pueblo(aldea), "el héroe sale a la puerta");
    assert_eq!(e.hechos("orden.ocupacion").len(), 1);
    assert_eq!(e.hechos("heroe.expulsado").iter().filter(|x| dato(x, "motivo") == 4).count(), 1);
    assert!(s.cantidad < antes.0 && d.cantidad < antes.1, "bajas fijas para los dos: el 25 % el que pierde, el 5 % el que gana");
    let h = e.n.heroe(hd).unwrap();
    assert_eq!(h.heroe.monedas, mon, "sin monedas");
    assert!(h.heroe.experiencia > xp, "con experiencia");
}

fn convocada(m: &M) -> (Esc, u64, (u64, u64), (u64, u64), Instante) {
    let mut e = montar(m, true);
    let jugador = e.heroe_con_milicia("bea");
    e.guarnecer_aldea(jugador.0, jugador.1);
    let dentro = e.heroe_con_milicia("cora");
    e.entrar_en_aldea(dentro.0);
    let (aldea, t) = (e.aldea, e.n.ahora());
    e.intentar(Estructura::Pueblo(aldea));
    let id = e.batalla();
    (e, id, dentro, jugador, t)
}

fn unirse(e: &mut Esc, cuenta: &str, heroe: u64, batalla: u64) -> crate::Respuesta {
    e.cuenta += 1;
    let t = e.n.ahora();
    e.n.aplicar_en(t, Peticion::nueva(cuenta, &format!("u{}", e.cuenta), Comando::UnirseABatalla { heroe, batalla, lado: None, escuadras: vec![] }))
}

#[test]
fn con_unity_se_abre_la_convocatoria_y_si_se_agota_el_tiempo_de_la_batalla_gana_el_defensor() {
    let m = con_mundo!();
    let (mut e, id, dentro, jugador, t0) = convocada(m);
    let (aldea, plaza) = (e.aldea, e.plaza);
    let nivel_plaza = e.n.estado().asentamientos[&plaza].economia.nivel;
    let b = e.n.batalla(id).unwrap();
    assert_eq!(b.ticket.contexto, Contexto::IntentoOcupacion { estructura: EstructuraOcupable::Aldea(aldea), nivel: 1, nivel_plaza, gravedad: 1, punto: e.n.posicion_de_pueblo(aldea).unwrap() });
    assert_eq!((b.convocatoria_hasta, b.bloqueo.pueblo, b.ticket.defensor.faccion, b.ticket.atacante.sin_heroe.len(), b.ticket.atacante.participantes.len()), (Some(t0 + 30_000), Some(aldea), Some(1), 0, 0));
    assert_eq!(b.ticket.defensor.sin_heroe.len(), 2, "la serie y la milicia de jugadores; el héroe de dentro se une él");
    assert_eq!(e.incidente_aldea(), None);
    let av = e.hechos("orden.ocupacion_convocada");
    assert_eq!((av.len(), dato(&av[0], "batalla"), dato(&av[0], "pueblo"), dato(&av[0], "tipo"), av[0].facciones.clone()), (1, id as i64, aldea as i64, 1, vec![1]));
    assert_eq!(dato(&av[0], "empiezaEn"), t0 + 30_000);
    let abierta = e.hechos("batalla.abierta");
    assert_eq!((abierta.len(), dato(&abierta[0], "contexto"), dato(&abierta[0], "pueblo"), dato(&abierta[0], "gravedad")), (1, 7, aldea as i64, 1));
    e.intentar(Estructura::Pueblo(aldea));
    assert_eq!(e.n.batallas().count(), 1);
    e.foto(m);
    let r = unirse(&mut e, "cora", dentro.0, id);
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.n.batalla(id).unwrap().lado_de(dentro.0), Some(Lado::Defensor));
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!((e.n.batalla(id).unwrap().estado, e.incidente_aldea()), (EstadoBatalla::Convocando, None));
    e.foto(m);
    let expira = e.n.batalla(id).unwrap().expira_en;
    e.n.avanzar_hasta(expira + 1_000);
    assert_eq!(e.incidente_aldea(), None, "gana el defensor si se agota el tiempo");
    assert_eq!(e.hechos("orden.ocupacion_rechazada").len(), 1);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert_eq!(e.escuadra(jugador.0, jugador.1).contenedor, Contenedor::Pueblo(aldea), "sigue guarneciendo");
    assert_eq!(e.n.bloqueos().pueblos.len(), 0, "ya no está reservada");
}

#[test]
fn si_ganan_los_rebeldes_en_unity_la_estructura_queda_ocupada_con_solo_experiencia() {
    let m = con_mundo!();
    let (mut e, id, dentro, jugador, t0) = convocada(m);
    let (aldea, plaza) = (e.aldea, e.plaza);
    assert!(unirse(&mut e, "cora", dentro.0, id).aceptada());
    e.n.avanzar_hasta(t0 + 31_000);
    let h = e.n.heroe(dentro.0).unwrap().heroe.clone();
    let (monedas, xp, almacen) = (h.monedas, h.experiencia, e.n.estado().asentamientos[&plaza].economia.almacen.clone());
    let xp_escuadra = e.escuadra(dentro.0, dentro.1).experiencia;
    e.jugar(id, Lado::Atacante, 5);
    assert!(matches!(e.incidente_aldea(), Some(Incidente::Ocupacion { gravedad: 1, .. })));
    let s = e.escuadra(jugador.0, jugador.1);
    assert_eq!((s.contenedor, s.cantidad), (Contenedor::Campamento, 25 - 5), "vuelve a su campamento con sus bajas");
    assert_ne!(e.n.heroe(dentro.0).unwrap().heroe.presencia.ubicacion, Ubicacion::Pueblo(aldea), "sale a la puerta");
    let h = e.n.heroe(dentro.0).unwrap();
    assert_eq!(h.heroe.monedas, monedas, "sin monedas");
    assert!(h.heroe.experiencia > xp && e.escuadra(dentro.0, dentro.1).experiencia > xp_escuadra, "con experiencia");
    assert_eq!(e.n.estado().asentamientos[&plaza].economia.almacen, almacen, "sin chatarra para nadie");
    assert_eq!(e.hechos("orden.ocupacion").len(), 1);
    assert_eq!(e.n.bloqueos().pueblos.len(), 0);
}

#[test]
fn si_gana_la_defensa_en_unity_no_cambia_nada_salvo_las_bajas() {
    let m = con_mundo!();
    let (mut e, id, dentro, jugador, t0) = convocada(m);
    let aldea = e.aldea;
    assert!(unirse(&mut e, "cora", dentro.0, id).aceptada());
    e.n.avanzar_hasta(t0 + 31_000);
    e.jugar(id, Lado::Defensor, 3);
    assert_eq!(e.incidente_aldea(), None);
    let s = e.escuadra(jugador.0, jugador.1);
    assert_eq!((s.contenedor, s.cantidad), (Contenedor::Pueblo(aldea), 25 - 3));
    assert_eq!(e.n.heroe(dentro.0).unwrap().heroe.presencia.ubicacion, Ubicacion::Pueblo(aldea));
    assert_eq!(e.hechos("orden.ocupacion_rechazada").len(), 1);
}

#[test]
fn si_nadie_se_une_se_decide_con_numeros_al_acabar_la_convocatoria() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let (hj, sj) = e.heroe_con_milicia("bea");
    e.guarnecer_aldea(hj, sj);
    let (aldea, t0) = (e.aldea, e.n.ahora());
    e.intentar(Estructura::Pueblo(aldea));
    let id = e.batalla();
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert_eq!(e.hechos("orden.ocupacion").len() + e.hechos("orden.ocupacion_rechazada").len(), 1);
    assert_eq!(e.incidente_aldea().is_some(), e.hechos("orden.ocupacion").len() == 1);
    assert!(e.escuadra(hj, sj).cantidad < 25, "bajas fijas");
}

#[test]
fn la_atalaya_ocupada_devuelve_a_los_jugadores_con_sus_bajas() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (hj, sj) = e.heroe_con_milicia("bea");
    e.guarnecer_atalaya(hj, sj);
    assert_eq!(e.escuadra(hj, sj).contenedor, Contenedor::Avanzada(e.atalaya));
    let antes = e.escuadra(hj, sj).cantidad;
    let atalaya = e.atalaya;
    e.intentar(Estructura::Avanzada(atalaya));
    let s = e.escuadra(hj, sj);
    assert!(matches!(e.incidente_atalaya(), Some(Incidente::Ocupacion { gravedad: 1, .. })), "con esta semilla 300 ± 15 % vence");
    assert!(s.cantidad < antes && s.cantidad > 0);
    assert_eq!(s.contenedor, Contenedor::Campamento);
    let h = e.hechos("orden.ocupacion");
    assert_eq!((dato(&h[0], "avanzada"), dato(&h[0], "tipo")), (atalaya as i64, 2));
}

use crate::comando::{rechazos, ObjetivoAtaque, Resultado};

fn codigo(r: &crate::Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

const VENCIBLES: Mil = 1;
const INVENCIBLES: Mil = 1_000_000_000;

impl Esc {
    fn ord(&mut self, actor: &str, c: Comando) -> crate::Respuesta {
        self.cuenta += 1;
        let t = self.n.ahora();
        self.n.aplicar_en(t, Peticion::nueva(actor, &format!("o{}", self.cuenta), c))
    }

    fn con_poder_rebelde(&mut self, poder: Mil) {
        let o = &mut Arc::make_mut(&mut self.n.estado.reglas.economia.datos).orden.rebeldes;
        (o.pueblo_o_aldea, o.atalaya) = (vec![poder; 4], vec![poder; 4]);
    }

    fn ocupar_la_aldea(&mut self) {
        let aldea = self.aldea;
        self.intentar(Estructura::Pueblo(aldea));
        assert!(matches!(self.incidente_aldea(), Some(Incidente::Ocupacion { gravedad: 1, .. })), "{:?}", self.incidente_aldea());
    }

    fn recuperar(&mut self, cuenta: &str, heroe: u64, objetivo: ObjetivoAtaque) -> crate::Respuesta {
        self.ord(cuenta, Comando::RecuperarEstructura { heroe, objetivo })
    }

    fn avanzar(&mut self, ms: Instante) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
}

#[test]
fn recuperar_se_rechaza_si_no_esta_ocupada_no_es_tuya_esta_lejos_o_esta_en_batalla() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (aldea, p) = (e.aldea, e.n.estado().asentamientos[&e.plaza].posicion);
    let (h, _) = e.heroe_con_milicia("bea");
    let r = e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea));
    assert_eq!(codigo(&r), rechazos::ORDEN_NO_OCUPADA);
    e.ocupar_la_aldea();
    let (ajeno, _) = e.heroe_en("dan", 2, Punto::new(p.x + 3_000, p.y));
    let r = e.recuperar("dan", ajeno, ObjetivoAtaque::Pueblo(aldea));
    assert_eq!(codigo(&r), rechazos::ORDEN_NO_ES_TUYA);
    let (lejos, _) = e.heroe_en("eva", 1, Punto::new(p.x + 90_000, p.y));
    let r = e.recuperar("eva", lejos, ObjetivoAtaque::Pueblo(aldea));
    assert_eq!(codigo(&r), rechazos::COMBATE_LEJOS);
    assert_eq!(codigo(&e.recuperar("bea", h, ObjetivoAtaque::Ejercito(1))), rechazos::ORDEN_FORMA_INVALIDA);
    assert_eq!(e.n.batallas().count(), 0, "nada de eso abrió una batalla");
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let (otro, _) = e.heroe_con_milicia("fer");
    assert_eq!(codigo(&e.recuperar("fer", otro, ObjetivoAtaque::Pueblo(aldea))), rechazos::BATALLA_BLOQUEADO);
    assert_eq!(codigo(&e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea))), rechazos::BATALLA_BLOQUEADO);
}

#[test]
fn recuperar_abre_la_convocatoria_se_unen_los_de_la_duena_y_solo_quien_la_lanzo_la_cancela() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (aldea, plaza, p) = (e.aldea, e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    e.ocupar_la_aldea();
    let (h, _) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let id = e.batalla();
    let nivel_plaza = e.n.estado().asentamientos[&plaza].economia.nivel;
    let b = e.n.batalla(id).unwrap();
    assert_eq!(b.ticket.contexto, Contexto::ContraRebeldes { estructura: EstructuraOcupable::Aldea(aldea), nivel: 1, nivel_plaza, gravedad: 1, punto: e.n.posicion_de_pueblo(aldea).unwrap(), recuperacion: true });
    assert_eq!((b.convocatoria_hasta, b.bloqueo.pueblo, b.iniciada_por, b.ticket.atacante.faccion, b.ticket.defensor.faccion), (Some(t0 + 30_000), Some(aldea), h, Some(1), None));
    assert_eq!((b.ticket.defensor.participantes.len(), b.ticket.defensor.sin_heroe.len()), (0, 0), "los rebeldes los compone el servidor de batalla");
    let av = e.hechos("orden.recuperacion_convocada");
    assert_eq!((av.len(), dato(&av[0], "plaza"), dato(&av[0], "pueblo"), dato(&av[0], "tipo"), dato(&av[0], "batalla"), dato(&av[0], "heroe")), (1, plaza as i64, aldea as i64, 1, id as i64, h as i64));
    assert_eq!((dato(&av[0], "empiezaEn"), av[0].facciones.clone()), (t0 + 30_000, vec![1]));
    let abierta = e.hechos("batalla.abierta");
    assert_eq!((dato(&abierta[0], "contexto"), dato(&abierta[0], "pueblo"), dato(&abierta[0], "recuperacion")), (8, aldea as i64, 1));
    e.foto(m);
    let (otro, _) = e.heroe_en("fer", 1, Punto::new(p.x + 3_000, p.y));
    assert_eq!(codigo(&unirse_como(&mut e, "fer", otro, id, Some(Lado::Defensor))), rechazos::BATALLA_LADO_DISTINTO);
    assert!(unirse(&mut e, "fer", otro, id).aceptada());
    assert_eq!(e.n.batalla(id).unwrap().lado_de(otro), Some(Lado::Atacante));
    let (ajeno, _) = e.heroe_en("dan", 2, Punto::new(p.x + 3_000, p.y));
    assert!(!unirse(&mut e, "dan", ajeno, id).aceptada());
    e.foto(m);
    let t = e.n.ahora();
    e.n.liberacion_toca(plaza, t);
    assert!(e.incidente_aldea().is_some(), "reservada");
    let r = e.ord("fer", Comando::CancelarBatalla { heroe: otro, batalla: id });
    assert_eq!(codigo(&r), rechazos::BATALLA_NO_PUEDE_CANCELAR);
    let r = e.ord("bea", Comando::CancelarBatalla { heroe: h, batalla: id });
    assert!(r.aceptada(), "{r:?}");
    assert_eq!((e.n.batalla(id).unwrap().estado, e.n.bloqueos().pueblos.len()), (EstadoBatalla::Cancelada, 0));
    assert!(e.incidente_aldea().is_some(), "cancelarla no libera nada");
    assert_eq!(e.hechos("batalla.cancelada").len(), 1);
    let t = e.n.ahora();
    e.n.liberacion_toca(plaza, t);
    e.n.cerrar_version(t, false);
    assert_eq!(e.incidente_aldea(), None);
    let l = e.hechos("orden.liberada");
    assert_eq!((l.len(), dato(&l[0], "causa")), (1, 0));
}

fn unirse_como(e: &mut Esc, cuenta: &str, heroe: u64, batalla: u64, lado: Option<Lado>) -> crate::Respuesta {
    e.ord(cuenta, Comando::UnirseABatalla { heroe, batalla, lado, escuadras: vec![] })
}

#[test]
fn recuperar_con_numeros_si_ganan_libera_la_estructura_con_solo_experiencia() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (aldea, plaza) = (e.aldea, e.plaza);
    e.ocupar_la_aldea();
    e.con_poder_rebelde(VENCIBLES);
    let (h, s) = e.heroe_con_milicia("bea");
    let (monedas, xp, xp_escuadra, almacen) = (e.n.heroe(h).unwrap().heroe.monedas, e.n.heroe(h).unwrap().heroe.experiencia, e.escuadra(h, s).experiencia, e.n.estado().asentamientos[&plaza].economia.almacen.clone());
    let t0 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let id = e.batalla();
    e.avanzar(29_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Convocando, "aún en la convocatoria");
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert_eq!(e.incidente_aldea(), None, "libre");
    let l = e.hechos("orden.liberada");
    assert_eq!((l.len(), dato(&l[0], "plaza"), dato(&l[0], "pueblo"), dato(&l[0], "tipo"), dato(&l[0], "causa")), (1, plaza as i64, aldea as i64, 1, 3));
    assert_eq!(e.hechos("orden.recuperacion_fallida").len(), 0);
    let (s, hn) = (e.escuadra(h, s), e.n.heroe(h).unwrap());
    assert!(s.cantidad < 25 && s.cantidad >= 25 - 3, "bajas del 5 %: {}", s.cantidad);
    assert!(hn.heroe.experiencia > xp && s.experiencia > xp_escuadra, "con experiencia");
    assert_eq!(hn.heroe.monedas, monedas, "sin monedas");
    assert!(!hn.heroe.esta_herido(e.n.ahora()));
    assert_eq!(e.n.estado().asentamientos[&plaza].economia.almacen, almacen, "sin chatarra");
    assert_eq!(e.n.bloqueos().pueblos.len(), 0);
    assert_eq!(e.hechos("combate.pueblo_saqueado").len() + e.hechos("combate.pueblo_resiste").len(), 0, "no es un saqueo");
    e.foto(m);
}

#[test]
fn recuperar_con_numeros_si_pierden_sigue_ocupada_sin_heridos_y_se_puede_repetir() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (aldea, plaza) = (e.aldea, e.plaza);
    e.ocupar_la_aldea();
    e.con_poder_rebelde(INVENCIBLES);
    let (h, s) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    e.n.avanzar_hasta(t0 + 31_000);
    assert!(matches!(e.incidente_aldea(), Some(Incidente::Ocupacion { .. })), "sigue ocupada");
    assert_eq!(e.escuadra(h, s).cantidad, 25 - 6, "25 % de bajas");
    assert!(!e.n.heroe(h).unwrap().heroe.esta_herido(e.n.ahora()), "sin heridos");
    let f = e.hechos("orden.recuperacion_fallida");
    assert_eq!((f.len(), dato(&f[0], "plaza"), dato(&f[0], "pueblo"), dato(&f[0], "tipo")), (1, plaza as i64, aldea as i64, 1));
    assert_eq!(e.hechos("orden.liberada").len(), 0);
    assert_eq!(e.n.bloqueos().pueblos.len(), 0);
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada(), "se repite enseguida");
}

#[test]
fn recuperar_en_unity_el_tiempo_agotado_lo_gana_el_defensor_y_el_resultado_decide_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let (aldea, plaza) = (e.aldea, e.plaza);
    e.ocupar_la_aldea();
    let (h, _) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let id = e.batalla();
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Convocando, "con héroe y servidores, la partida sigue en Unity");
    e.foto(m);
    let expira = e.n.batalla(id).unwrap().expira_en;
    e.n.avanzar_hasta(expira + 1_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(e.incidente_aldea().is_some(), "gana el defensor");
    assert_eq!(e.hechos("orden.recuperacion_fallida").len(), 1);
    let t1 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let id = e.batalla_abierta();
    e.n.avanzar_hasta(t1 + 31_000);
    e.jugar(id, Lado::Defensor, 4);
    assert!(e.incidente_aldea().is_some());
    assert!(!e.n.heroe(h).unwrap().heroe.esta_herido(e.n.ahora()), "se puede repetir");
    assert_eq!(e.hechos("orden.recuperacion_fallida").len(), 2);
    let (monedas, xp, almacen) = (e.n.heroe(h).unwrap().heroe.monedas, e.n.heroe(h).unwrap().heroe.experiencia, e.n.estado().asentamientos[&plaza].economia.almacen.clone());
    let t2 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea)).aceptada());
    let id = e.batalla_abierta();
    e.n.avanzar_hasta(t2 + 31_000);
    e.jugar(id, Lado::Atacante, 2);
    assert_eq!(e.incidente_aldea(), None);
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.heroe.monedas, hn.heroe.experiencia > xp, e.n.estado().asentamientos[&plaza].economia.almacen == almacen), (monedas, true, true), "solo experiencia");
    let l = e.hechos("orden.liberada");
    assert_eq!((l.len(), dato(&l[0], "causa")), (1, 3));
    e.foto(m);
}

impl Esc {
    fn batalla_abierta(&self) -> u64 {
        let t = self.n.ahora();
        self.n.batallas().filter(|b| b.activa(t)).map(|b| b.id).max().expect("una batalla activa")
    }
}

#[test]
fn recuperar_una_atalaya_ocupada() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (atalaya, plaza, p) = (e.atalaya, e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    e.intentar(Estructura::Avanzada(atalaya));
    assert!(e.incidente_atalaya().is_some(), "ocupada");
    e.con_poder_rebelde(VENCIBLES);
    let (h, _) = e.heroe_en("bea", 1, Punto::new(p.x - 3_000, p.y));
    let t0 = e.n.ahora();
    assert!(e.recuperar("bea", h, ObjetivoAtaque::Avanzada(atalaya)).aceptada());
    let b = e.n.batalla(e.batalla()).unwrap();
    assert_eq!((b.bloqueo.avanzada, b.convocatoria_hasta), (Some(atalaya), Some(t0 + 30_000)));
    let av = e.hechos("orden.recuperacion_convocada");
    assert_eq!((dato(&av[0], "avanzada"), dato(&av[0], "tipo")), (atalaya as i64, 2));
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.incidente_atalaya(), None);
    let l = e.hechos("orden.liberada");
    assert_eq!((dato(&l[0], "plaza"), dato(&l[0], "tipo"), dato(&l[0], "causa")), (plaza as i64, 2, 3));
}

#[test]
fn un_enemigo_que_ataca_un_pueblo_ocupado_lucha_contra_los_rebeldes_y_si_vence_solo_lo_libera() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (aldea, plaza, p) = (e.aldea, e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    e.ocupar_la_aldea();
    let almacen_de_la_aldea = e.n.pueblo(aldea).unwrap().1.almacen.clone();
    let (enemigo, s) = e.heroe_en("dan", 2, Punto::new(p.x + 3_000, p.y));
    let (monedas, xp) = (e.n.heroe(enemigo).unwrap().heroe.monedas, e.n.heroe(enemigo).unwrap().heroe.experiencia);
    e.con_poder_rebelde(INVENCIBLES);
    let r = e.ord("dan", Comando::Atacar { heroe: enemigo, objetivo: ObjetivoAtaque::Pueblo(aldea), declara_guerra: true });
    assert!(r.aceptada(), "{r:?}");
    assert!(e.incidente_aldea().is_some());
    assert_eq!(e.escuadra(enemigo, s).cantidad, 25 - 6);
    assert!(!e.n.heroe(enemigo).unwrap().heroe.esta_herido(e.n.ahora()));
    assert_eq!(e.hechos("orden.recuperacion_fallida").len(), 0, "no era una recuperación");
    e.con_poder_rebelde(VENCIBLES);
    let r = e.ord("dan", Comando::Atacar { heroe: enemigo, objetivo: ObjetivoAtaque::Pueblo(aldea), declara_guerra: true });
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.incidente_aldea(), None, "vuelve a su dueña");
    let l = e.hechos("orden.liberada");
    assert_eq!((l.len(), dato(&l[0], "plaza"), dato(&l[0], "pueblo"), dato(&l[0], "causa")), (1, plaza as i64, aldea as i64, 3));
    assert_eq!(e.n.pueblo(aldea).unwrap().1.almacen, almacen_de_la_aldea, "ni saqueo ni botín");
    assert_eq!(e.hechos("combate.pueblo_saqueado").len() + e.hechos("combate.pueblo_resiste").len(), 0);
    let h = e.n.heroe(enemigo).unwrap();
    assert_eq!((h.heroe.monedas, h.heroe.experiencia > xp), (monedas, true));
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 1);
}

#[test]
fn un_enemigo_que_ataca_una_atalaya_ocupada_en_unity_abre_la_batalla_sin_convocatoria_y_si_vence_no_cae() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let (atalaya, plaza, p) = (e.atalaya, e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    e.intentar(Estructura::Avanzada(atalaya));
    assert!(e.incidente_atalaya().is_some(), "ocupada");
    let (enemigo, _) = e.heroe_en("dan", 2, Punto::new(p.x - 3_000, p.y));
    let (duena, _) = e.heroe_en("bea", 1, Punto::new(p.x - 3_000, p.y));
    let r = e.ord("dan", Comando::Atacar { heroe: enemigo, objetivo: ObjetivoAtaque::Avanzada(atalaya), declara_guerra: true });
    assert!(r.aceptada(), "{r:?}");
    let id = e.batalla();
    let b = e.n.batalla(id).unwrap();
    assert!(matches!(b.ticket.contexto, Contexto::ContraRebeldes { estructura: EstructuraOcupable::Atalaya(x), recuperacion: false, gravedad: 1, .. } if x == atalaya));
    assert_eq!((b.convocatoria_hasta, b.bloqueo.avanzada, b.iniciada_por), (None, Some(atalaya), enemigo));
    assert_eq!(e.hechos("orden.recuperacion_convocada").len(), 0);
    assert!(!unirse_como(&mut e, "bea", duena, id, Some(Lado::Defensor)).aceptada());
    assert!(!unirse_como(&mut e, "bea", duena, id, None).aceptada());
    e.foto(m);
    e.n.avanzar_hasta(e.n.ahora() + 1_000);
    e.jugar(id, Lado::Atacante, 1);
    assert_eq!(e.incidente_atalaya(), None, "liberada");
    let (madre, v) = e.n.avanzada(atalaya).unwrap();
    assert!(madre == Some(plaza) && v.operativa(), "ni cae ni se destruye, y vuelve a su dueña");
    let l = e.hechos("orden.liberada");
    assert_eq!((l.len(), dato(&l[0], "tipo"), dato(&l[0], "causa")), (1, 2, 3));
}

impl Esc {
    fn tomar_la_plaza(&mut self, m: &M, nivel_reservado: u32) {
        let plaza = self.plaza;
        let (n, dir) = retocado(m, &self.n, |e| {
            let a = e.asentamientos.get_mut(&plaza).unwrap();
            a.economia.tomada = Some(asentamiento::asentamiento::Tomada { desde: 0, suelo_poblacion: 0, nivel_reservado });
            a.protegida_hasta = None;
        });
        (self.n, self._dir) = (n, dir);
    }

    fn tomada(&self) -> bool {
        self.n.estado().asentamientos[&self.plaza].economia.tomada.is_some()
    }

    fn retomar(&mut self, cuenta: &str, heroe: u64) -> crate::Respuesta {
        let plaza = self.plaza;
        self.recuperar(cuenta, heroe, ObjetivoAtaque::Asentamiento(plaza))
    }

    fn con_poder_de_plaza(&mut self, plaza_por_nivel: Mil) {
        Arc::make_mut(&mut self.n.estado.reglas.economia.datos).orden.rebeldes.plaza_por_nivel = plaza_por_nivel;
    }
}

#[test]
fn en_una_plaza_tomada_no_se_recupera_una_estructura_ocupada_ni_se_entrega_material_a_sus_obras() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    e.ocupar_la_aldea();
    let (aldea, atalaya) = (e.aldea, e.atalaya);
    e.tomar_la_plaza(m, 1);
    let (h, _) = e.heroe_con_milicia("bea");
    let ejercito = e.n.estado().ejercito_de_heroe(h).unwrap();
    assert_eq!(codigo(&e.recuperar("bea", h, ObjetivoAtaque::Pueblo(aldea))), rechazos::ORDEN_PLAZA_TOMADA);
    assert_eq!(codigo(&e.ord("bea", Comando::EntregarMateriales { ejercito, pueblo: aldea })), rechazos::ORDEN_PLAZA_TOMADA);
    assert_eq!(codigo(&e.ord("bea", Comando::EntregarMaterialesAAvanzada { ejercito, avanzada: atalaya })), rechazos::ORDEN_PLAZA_TOMADA);
    assert_eq!(e.n.batallas().count(), 0);
}

#[test]
fn retomar_se_rechaza_si_no_esta_tomada_no_es_tuya_o_esta_en_batalla_y_un_enemigo_la_asedia_como_siempre() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (plaza, p) = (e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    let (h, _) = e.heroe_con_milicia("bea");
    assert_eq!(codigo(&e.retomar("bea", h)), rechazos::ORDEN_NO_TOMADA);
    e.tomar_la_plaza(m, 1);
    let (h, _) = e.heroe_con_milicia("bea");
    let (ajeno, _) = e.heroe_en("dan", 2, Punto::new(p.x + 3_000, p.y));
    assert_eq!(codigo(&e.retomar("dan", ajeno)), rechazos::ORDEN_NO_ES_TUYA);
    let (lejos, _) = e.heroe_en("eva", 1, Punto::new(p.x + 90_000, p.y));
    assert_eq!(codigo(&e.retomar("eva", lejos)), rechazos::COMBATE_LEJOS);
    assert_eq!(e.n.batallas().count(), 0, "nada de eso abrió una batalla");
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(crate::Relacion::Guerra) });
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ajeno, faccion: None });
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ajeno, faccion: Some(2) });
    let cerco = e.ok("admin", Comando::AbrirAsalto { heroe: ajeno, asentamiento: plaza }).creadas[0];
    let b = e.n.batalla(e.batalla()).unwrap();
    assert_eq!((&b.ticket.contexto, b.bloqueo.asentamiento), (&Contexto::Asedio { asentamiento: plaza as u32, cerco, fase: combate::ciclo::FaseDeAsalto::Unica, con_muralla: false, puerta_abierta: false, armas: [0; 3] }, Some(plaza as u32)));
    assert_eq!(codigo(&e.retomar("bea", h)), rechazos::BATALLA_BLOQUEADO);
}

#[test]
fn retomar_abre_la_convocatoria_se_unen_los_de_la_duena_y_solo_quien_la_lanzo_la_cancela() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let (plaza, p) = (e.plaza, e.n.estado().asentamientos[&e.plaza].posicion);
    e.tomar_la_plaza(m, 3);
    assert_eq!(e.n.estado().asentamientos[&plaza].economia.nivel, 1, "el operativo es otro");
    let (h, _) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    let id = e.batalla();
    let b = e.n.batalla(id).unwrap();
    assert_eq!(b.ticket.contexto, Contexto::Retoma { asentamiento: plaza as u32, nivel_plaza: 3, punto: p });
    assert_eq!((b.convocatoria_hasta, b.bloqueo.asentamiento, b.iniciada_por, b.ticket.atacante.faccion, b.ticket.defensor.faccion), (Some(t0 + 30_000), Some(plaza as u32), h, Some(1), None));
    assert_eq!((b.ticket.defensor.participantes.len(), b.ticket.defensor.sin_heroe.len()), (0, 0), "los rebeldes los compone el servidor de batalla");
    let mapa = crate::proyeccion::batalla::ticket(&e.n, b).mapa;
    assert!(matches!(mapa, Some(contrato::v1::battle_ticket::Mapa::MapaAsentamiento(_))), "la retoma se juega en la ciudad, con sus murallas");
    let cr = &e.n.estado().reglas.economia.combate;
    assert_eq!((b.ticket.contexto.capacidad(cr), b.ticket.contexto.duracion(cr)), (cr.batalla.capacidad_asedio, cr.batalla.duracion_asedio));
    let av = e.hechos("orden.retoma_convocada");
    assert_eq!((av.len(), dato(&av[0], "plaza"), dato(&av[0], "batalla"), dato(&av[0], "heroe"), dato(&av[0], "empiezaEn"), av[0].facciones.clone()), (1, plaza as i64, id as i64, h as i64, t0 + 30_000, vec![1]));
    let abierta = e.hechos("batalla.abierta");
    assert_eq!((dato(&abierta[0], "contexto"), dato(&abierta[0], "plaza"), dato(&abierta[0], "nivelPlaza")), (10, plaza as i64, 3));
    e.foto(m);
    let (otro, _) = e.heroe_en("fer", 1, Punto::new(p.x + 3_000, p.y));
    assert_eq!(codigo(&unirse_como(&mut e, "fer", otro, id, Some(Lado::Defensor))), rechazos::BATALLA_LADO_DISTINTO);
    assert!(unirse(&mut e, "fer", otro, id).aceptada());
    assert_eq!(e.n.batalla(id).unwrap().lado_de(otro), Some(Lado::Atacante));
    let (ajeno, _) = e.heroe_en("dan", 2, Punto::new(p.x + 3_000, p.y));
    assert!(!unirse(&mut e, "dan", ajeno, id).aceptada());
    e.foto(m);
    assert_eq!(codigo(&e.ord("fer", Comando::CancelarBatalla { heroe: otro, batalla: id })), rechazos::BATALLA_NO_PUEDE_CANCELAR);
    assert!(e.ord("bea", Comando::CancelarBatalla { heroe: h, batalla: id }).aceptada());
    assert_eq!((e.n.batalla(id).unwrap().estado, e.n.bloqueos().asentamientos.len(), e.tomada()), (EstadoBatalla::Cancelada, 0, true));
}

#[test]
fn la_ruina_de_una_tomada_espera_a_que_acabe_la_retoma() {
    const SEMANA: Instante = 7 * 24 * 60 * base::MS_POR_MINUTO;
    let m = con_mundo!();
    for (poder, cae) in [(VENCIBLES, false), (INVENCIBLES, true)] {
        let mut e = montar(m, false);
        let plaza = e.plaza;
        e.con_poder_de_plaza(poder);
        let t0 = e.n.ahora();
        e.n.quedar_tomada(t0, plaza);
        e.n.avanzar_hasta(t0 + SEMANA - 10_000);
        let (h, _) = e.heroe_con_milicia("bea");
        assert!(e.retomar("bea", h).aceptada());
        let t = e.n.ahora();
        e.n.avanzar_hasta(t0 + SEMANA);
        assert!(e.n.estado().asentamientos.contains_key(&plaza) && e.tomada(), "la batalla sigue abierta: aún no cae");
        e.n.avanzar_hasta(t + 32_000);
        assert_eq!(e.n.estado().asentamientos.contains_key(&plaza), !cae);
        assert_eq!(e.hechos("orden.plaza_retomada").len(), usize::from(!cae));
    }
}

#[test]
fn retomar_con_numeros_si_ganan_la_plaza_deja_de_estar_tomada_con_solo_experiencia() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let plaza = e.plaza;
    e.tomar_la_plaza(m, 1);
    e.con_poder_de_plaza(VENCIBLES);
    let (h, s) = e.heroe_con_milicia("bea");
    let (monedas, xp, xp_escuadra, almacen) = (e.n.heroe(h).unwrap().heroe.monedas, e.n.heroe(h).unwrap().heroe.experiencia, e.escuadra(h, s).experiencia, e.n.estado().asentamientos[&plaza].economia.almacen.clone());
    let t0 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    let id = e.batalla();
    e.n.avanzar_hasta(t0 + 29_000);
    assert!(e.tomada() && e.n.batalla(id).unwrap().estado == EstadoBatalla::Convocando, "aún en la convocatoria");
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(!e.tomada(), "retomada");
    assert_eq!((e.hechos("orden.plaza_retomada").len(), e.hechos("orden.retoma_fallida").len()), (1, 0));
    let (s, hn) = (e.escuadra(h, s), e.n.heroe(h).unwrap());
    assert!(s.cantidad < 25 && s.cantidad >= 25 - 3, "bajas del 5 %: {}", s.cantidad);
    assert!(hn.heroe.experiencia > xp && s.experiencia > xp_escuadra, "con experiencia");
    assert_eq!(hn.heroe.monedas, monedas, "sin monedas");
    assert!(!hn.heroe.esta_herido(e.n.ahora()));
    assert_eq!(e.n.estado().asentamientos[&plaza].economia.almacen, almacen, "sin chatarra");
    assert_eq!(e.n.bloqueos().asentamientos.len(), 0);
    e.foto(m);
}

#[test]
fn retomar_con_numeros_si_pierden_sigue_tomada_sin_heridos_y_se_puede_repetir() {
    let m = con_mundo!();
    let mut e = montar(m, false);
    let plaza = e.plaza;
    e.tomar_la_plaza(m, 1);
    e.con_poder_de_plaza(INVENCIBLES);
    let (h, s) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    e.n.avanzar_hasta(t0 + 31_000);
    assert!(e.tomada(), "sigue tomada");
    assert_eq!(e.escuadra(h, s).cantidad, 25 - 6, "25 % de bajas");
    assert!(!e.n.heroe(h).unwrap().heroe.esta_herido(e.n.ahora()), "sin heridos");
    let f = e.hechos("orden.retoma_fallida");
    assert_eq!((f.len(), dato(&f[0], "plaza"), e.hechos("orden.plaza_retomada").len()), (1, plaza as i64, 0));
    assert_eq!(e.n.bloqueos().asentamientos.len(), 0);
    assert!(e.retomar("bea", h).aceptada(), "se repite enseguida");
}

#[test]
fn la_fuerza_de_los_rebeldes_en_la_retoma_usa_el_nivel_fijado_al_quedar_tomada() {
    let m = con_mundo!();
    for (reservado, gana) in [(1, true), (3, false)] {
        let mut e = montar(m, false);
        e.tomar_la_plaza(m, reservado);
        let (h, s) = e.heroe_con_milicia("bea");
        let poder = combate::resolucion::poder_de_bando(&e.n.estado().reglas.economia.combate, &[e.escuadra(h, s)], 1);
        e.con_poder_de_plaza(poder / 2);
        let t0 = e.n.ahora();
        assert!(e.retomar("bea", h).aceptada());
        e.n.avanzar_hasta(t0 + 31_000);
        assert_eq!(!e.tomada(), gana, "nivel fijado {reservado}");
    }
}

#[test]
fn retomar_en_unity_el_tiempo_agotado_lo_gana_el_defensor_y_el_resultado_decide_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, true);
    let plaza = e.plaza;
    e.tomar_la_plaza(m, 1);
    let (h, _) = e.heroe_con_milicia("bea");
    let t0 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    let id = e.batalla();
    e.n.avanzar_hasta(t0 + 31_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Convocando, "con héroe y servidores, la partida sigue en Unity");
    e.foto(m);
    let expira = e.n.batalla(id).unwrap().expira_en;
    e.n.avanzar_hasta(expira + 1_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(e.tomada(), "gana el defensor");
    assert_eq!(e.hechos("orden.retoma_fallida").len(), 1);
    let t1 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    let id = e.batalla_abierta();
    e.n.avanzar_hasta(t1 + 31_000);
    e.jugar(id, Lado::Defensor, 4);
    assert!(e.tomada());
    assert!(!e.n.heroe(h).unwrap().heroe.esta_herido(e.n.ahora()), "se puede repetir");
    assert_eq!(e.hechos("orden.retoma_fallida").len(), 2);
    let (monedas, xp, almacen) = (e.n.heroe(h).unwrap().heroe.monedas, e.n.heroe(h).unwrap().heroe.experiencia, e.n.estado().asentamientos[&plaza].economia.almacen.clone());
    let t2 = e.n.ahora();
    assert!(e.retomar("bea", h).aceptada());
    let id = e.batalla_abierta();
    e.n.avanzar_hasta(t2 + 31_000);
    e.jugar(id, Lado::Atacante, 2);
    assert!(!e.tomada());
    let hn = e.n.heroe(h).unwrap();
    assert_eq!((hn.heroe.monedas, hn.heroe.experiencia > xp, e.n.estado().asentamientos[&plaza].economia.almacen == almacen), (monedas, true, true), "solo experiencia");
    assert_eq!(e.hechos("orden.plaza_retomada").len(), 1);
    e.foto(m);
}

#[test]
fn la_guarnicion_que_pelea_una_ocupacion_sin_su_heroe_le_da_cinco_en_la_ciudad_madre() {
    let m = con_mundo!();
    for unity in [false, true] {
        let (e, jugador) = if unity {
            let (mut e, id, dentro, jugador, t0) = convocada(m);
            assert!(unirse(&mut e, "cora", dentro.0, id).aceptada());
            e.n.avanzar_hasta(t0 + 31_000);
            e.jugar(id, Lado::Defensor, 0);
            (e, jugador.0)
        } else {
            let mut e = montar(m, false);
            let (heroe, escuadra) = e.heroe_con_milicia("bea");
            e.guarnecer_aldea(heroe, escuadra);
            let aldea = e.aldea;
            e.intentar(Estructura::Pueblo(aldea));
            (e, heroe)
        };
        assert_eq!(e.hechos("orden.ocupacion_rechazada").len() + e.hechos("orden.ocupacion").len(), 1, "unity {unity}");
        assert_eq!(e.n.participacion_en(e.plaza).and_then(|x| x.get(&jugador)).copied(), Some(5), "unity {unity}");
    }
}

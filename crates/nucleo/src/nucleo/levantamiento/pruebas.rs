//! El levantamiento popular (Orden_Publico §11) sobre el artefacto de mundo real. Los plazos se prueban llamando al paso de minuto de la plaza con el reloj puesto a mano (`en`), sin dejar que
//! corra el resto del paso (que mueve el orden); la batalla, avanzando la cola de verdad. Las ayudas son una copia mínima de las de `rebeldes/pruebas.rs` (no se pueden compartir entre módulos de prueba).

use super::*;
use crate::{Ajustes, Arranque, Comando, Peticion, Reglas};
use crate::estado_combate::{CampamentoBandidos, OrigenBandidos};
use base::MS_POR_MINUTO;
use combate::ciclo::{Asignacion, EstadoBatalla, Instancia, Token};
use combate::resolucion::Lado;
use combate::resultado::{Razon, Resultado as ResultadoDeBatalla, ResultadoEscuadra, ResultadoHeroe};
use militar::catalogo::Tropa;
use militar::escuadra::Escuadra;
use mundo::{Mundo, OpcionesValidacion};
use persistencia::{Config, Foto, Sincronia};
use rutas::Rutas;
use std::sync::{Arc, OnceLock};

const MIN: Instante = MS_POR_MINUTO;

type M = (Arc<Mundo>, Arc<Rutas>);

/// El mundo acordado (`generador/mundo-acordado.json`), cargado una vez; `None` si el artefacto no está.
fn mundo() -> Option<&'static M> {
    static M: OnceLock<Option<M>> = OnceLock::new();
    M.get_or_init(|| {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
        let texto = std::fs::read_to_string(raiz.join("mundo-acordado.json")).expect("generador/mundo-acordado.json");
        let tras = &texto[texto.find("\"hash\"").expect("el acordado lleva «hash»") + 6..];
        let inicio = tras.find('"').expect("hash entre comillas") + 1;
        let hash = &tras[inicio..inicio + tras[inicio..].find('"').expect("hash entre comillas")];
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

/// Un núcleo sobre el mundo real sin anillo de bandidos (nadie estorba) y con el Liderazgo de tope (los héroes llevan toda la milicia que se les da).
fn nucleo_con(m: &M, ajustar: impl FnOnce(&mut Reglas)) -> Nucleo {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let l = &mut Arc::make_mut(&mut reglas.economia.militar).liderazgo;
    l.base = l.tope;
    ajustar(&mut reglas);
    Nucleo::nuevo(arranque(m, reglas))
}

/// Un núcleo con el estado de `n` tras `retocar`, pasando por la foto como un reinicio.
fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut crate::Estado)) -> (Nucleo, tempfile::TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = crate::Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    persistencia::Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(arranque(m, reglas), dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

/// El primer sitio verde con 3 parcelas en el techo, a 50 u o más del campamento 0, donde la Facción `faccion` puede fundar.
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

/// Funda en `p` una plaza de `faccion` de la cuenta `dueno`; devuelve la plaza.
fn fundar_sin_gobernador(n: &mut Nucleo, dueno: &str, faccion: u32, p: Punto) -> (u64, u64) {
    let t = n.ahora();
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("caravana-{dueno}-{e}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    let lider = n.ejercito(e).unwrap().columna.lider;
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("fundar-{dueno}-{e}"), Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    (r.creadas[0], lider)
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


const HORA: Instante = 60 * MIN;
const POCO: i64 = 1;
const MUCHO: i64 = 1_000_000_000_000;

struct Esc {
    n: Nucleo,
    plaza: u64,
    lider: u64,
    escuadra: u64,
    t0: Instante,
    cuenta: u64,
    _dir: tempfile::TempDir,
}

/// Una plaza de la Facción 1, ya sin protección, con el orden en el fondo, cuatro campamentos de descontento y su fundador de residente con una milicia de 25 en la guarnición.
/// `poder` es `rebeldes.poderDePlazaPorNivel`.
fn montar(m: &M, unity: bool, poder: i64) -> Esc {
    montar_con(m, unity, poder, false)
}

/// Lo mismo; `firme`: lo convocado no se cancela solo (el orden y los campamentos evolucionan de verdad cuando la prueba deja correr la cola).
fn montar_con(m: &M, unity: bool, poder: i64, firme: bool) -> Esc {
    let mut n = nucleo_con(m, |r| {
        r.batallas_en_unity = unity;
        let o = &mut Arc::make_mut(&mut r.economia.datos).orden;
        o.rebeldes.plaza_por_nivel = poder;
        if firme {
            (o.levantamiento.cancela_desde, o.levantamiento.cancela_con_menos_de) = (Mil::MAX, 0);
        }
    });
    let p = sitio_rico(&n, &m.0, 1);
    let (plaza, lider) = fundar_sin_gobernador(&mut n, "ana", 1, p);
    let escuadra = 9_001;
    let (n, dir) = retocado(m, &n, |e| {
        let mr = e.reglas.economia.militar.clone();
        let mut s = Escuadra::nueva(&mr, escuadra, lider, Tropa::MiliciaLanceros, 25, None, 0);
        s.cantidad = 25;
        s.en_guarnicion = true;
        e.militar.heroes.get_mut(&lider).unwrap().heroe.escuadras.push(s);
        let a = e.asentamientos.get_mut(&plaza).unwrap();
        a.protegida_hasta = None;
        a.economia.orden.efectivo = -100_000;
        let posicion = a.posicion;
        for k in 0..4 {
            let id = 900 + k;
            e.combate.bandidos.insert(id, CampamentoBandidos { id, posicion, nivel: 1 + (k % 3) as u8, origen: OrigenBandidos::Descontento(plaza), bosque: None, ultimo_saqueo: None });
        }
    });
    let t0 = n.ahora();
    Esc { n, plaza, lider, escuadra, t0, cuenta: 0, _dir: dir }
}

impl Esc {
    fn eco(&mut self) -> &mut asentamiento::asentamiento::Asentamiento {
        &mut self.n.estado.asentamientos.get_mut(&self.plaza).unwrap().economia
    }

    fn efectivo(&mut self, v: Mil) {
        self.eco().orden.efectivo = v;
    }

    /// Quita campamentos hasta que queden `n`.
    fn campamentos(&mut self, n: usize) {
        let plaza = self.plaza;
        let sobran: Vec<u64> = self.n.descontentos_de(plaza).skip(n).collect();
        for id in sobran {
            self.n.estado.combate.bandidos.remove(&id);
        }
    }

    fn plazos(&self) -> PlazosDeLevantamiento {
        self.n.estado.combate.levantamientos.get(&self.plaza).cloned().unwrap_or_default()
    }

    /// El paso de minuto del levantamiento con el reloj en `t0 + horas`.
    fn en(&mut self, minutos: Instante) {
        let t = self.t0 + minutos * MIN;
        self.n.estado.ahora = t;
        let plaza = self.plaza;
        self.n.sincronizar_levantamiento(plaza, t);
        self.n.cerrar_version(t, false);
    }

    fn hechos(&self, codigo: &str) -> Vec<crate::EventoNucleo> {
        let desde = (0..=self.n.version()).find(|&v| self.n.cambios_desde(v).is_some()).expect("el registro llega a ahora");
        self.n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }

    fn escuadra(&self) -> Escuadra {
        self.n.heroe(self.lider).unwrap().heroe.escuadra(self.escuadra).unwrap().clone()
    }

    fn batalla(&self) -> u64 {
        let v: Vec<u64> = self.n.batallas().map(|b| b.id).collect();
        assert_eq!(v.len(), 1, "una sola batalla");
        v[0]
    }

    /// Convoca ya (con las 12 h cumplidas) y deja el reloj en la hora de la batalla menos un minuto.
    fn convocar(&mut self) {
        self.en(0);
        self.en(12 * 60);
        assert!(self.plazos().batalla_en.is_some(), "{:?}", self.plazos());
    }

    fn jugar(&mut self, id: u64, ganador: Lado, muertos: i64) {
        let t = self.n.ahora();
        let b = self.n.batalla(id).unwrap();
        let (revision, humanos): (u32, Vec<u64>) = (b.ticket.revision, b.heroes_que_combaten().collect());
        let tokens = humanos.iter().filter(|&&h| b.participante(h).is_some_and(|p| p.controlador == militar::heroe::Controlador::Humano)).map(|&heroe| Token { heroe, token: format!("t{heroe}"), expira_en: i64::MAX / 2 }).collect();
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

// ───────────────────────────── Los plazos ─────────────────────────────

/// El contador de 12 h empieza al tocar el fondo, no convoca un minuto antes y se borra si el orden sale del fondo antes de convocar; al volver empieza de cero.
#[test]
fn el_contador_de_12_horas_se_reinicia_si_el_orden_sale_del_fondo() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.en(0);
    assert_eq!(e.plazos(), PlazosDeLevantamiento { convoca_en: Some(e.t0 + 12 * HORA), ..Default::default() });
    e.en(12 * 60 - 1);
    assert_eq!(e.plazos().batalla_en, None, "un minuto antes no convoca");
    e.efectivo(-99_999);
    e.en(12 * 60);
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default(), "salir del fondo borra el contador");
    e.efectivo(-100_000);
    e.en(13 * 60);
    assert_eq!(e.plazos().convoca_en, Some(e.t0 + 25 * HORA), "empieza de cero");
    assert_eq!(e.hechos("orden.levantamiento_convocado").len(), 0);
}

/// No convoca con tres campamentos, con cualquier protección en vigor ni en calma; en cuanto falta el impedimento, convoca.
#[test]
fn no_convoca_con_tres_campamentos_con_proteccion_ni_en_calma() {
    let m = con_mundo!();
    // Tres campamentos.
    let mut e = montar(m, false, POCO);
    e.campamentos(3);
    e.en(0);
    e.en(12 * 60);
    assert_eq!(e.plazos().batalla_en, None);
    // Con protección (la de fundar o la de una conquista: basta `protegida_hasta` vigente).
    let mut e = montar(m, false, POCO);
    let t0 = e.t0;
    e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().protegida_hasta = Some(t0 + 13 * HORA);
    e.en(0);
    e.en(12 * 60);
    assert_eq!((e.plazos().batalla_en, e.plazos().convoca_en.is_some()), (None, true), "el contador sigue, no convoca");
    e.en(13 * 60);
    assert!(e.plazos().batalla_en.is_some(), "vencida la protección, convoca");
    // En calma.
    let mut e = montar(m, false, POCO);
    let t0 = e.t0;
    e.n.estado.combate.levantamientos.insert(e.plaza, PlazosDeLevantamiento { en_calma_hasta: Some(t0 + 13 * HORA), ..Default::default() });
    e.en(0);
    e.en(12 * 60);
    assert_eq!(e.plazos().batalla_en, None);
    e.en(13 * 60);
    assert!(e.plazos().batalla_en.is_some(), "vencida la calma, convoca");
}

/// Con todo cumplido convoca: la batalla a las 24 h, el contador se borra y la Facción dueña (solo ella) recibe el hecho con la hora.
#[test]
fn convoca_con_todo_cumplido_y_avisa_a_la_faccion_duena() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    let t = e.t0 + 12 * HORA;
    assert_eq!(e.plazos(), PlazosDeLevantamiento { batalla_en: Some(t + 24 * HORA), ..Default::default() });
    let h = e.hechos("orden.levantamiento_convocado");
    assert_eq!((h.len(), dato(&h[0], "plaza"), dato(&h[0], "batallaEn"), h[0].facciones.clone()), (1, e.plaza as i64, t + 24 * HORA, vec![1]));
    assert!(e.n.levantamiento_convocado(e.plaza));
}

/// Se cancela antes de la batalla a −40 o más (causa 0) y con menos de dos campamentos (causa 1), sin calma; el contador vuelve a empezar de cero.
#[test]
fn se_cancela_con_el_orden_a_menos_40_y_con_un_campamento() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    e.efectivo(-40_001);
    e.en(13 * 60);
    assert!(e.plazos().batalla_en.is_some(), "a −40,001 sigue convocado");
    e.efectivo(-40_000);
    e.en(14 * 60);
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default(), "sin calma");
    let h = e.hechos("orden.levantamiento_cancelado");
    assert_eq!((h.len(), dato(&h[0], "plaza"), dato(&h[0], "causa"), h[0].facciones.clone()), (1, e.plaza as i64, 0, vec![1]));
    e.efectivo(-100_000);
    e.en(15 * 60);
    assert_eq!(e.plazos().convoca_en, Some(e.t0 + 27 * HORA), "el contador vuelve a empezar de cero");

    let mut e = montar(m, false, POCO);
    e.convocar();
    e.campamentos(2);
    e.en(13 * 60);
    assert!(e.plazos().batalla_en.is_some(), "con dos sigue");
    e.campamentos(1);
    e.en(14 * 60);
    assert_eq!(e.plazos().batalla_en, None);
    assert_eq!(dato(&e.hechos("orden.levantamiento_cancelado")[0], "causa"), 1);
}

// ───────────────────────────── La batalla con números ─────────────────────────────

/// A su hora, sin servidores de batalla y con los rebeldes más fuertes: la plaza queda tomada, con el 25 % de bajas para la guarnición, sin herir a nadie y solo con experiencia.
#[test]
fn con_numeros_ganan_los_rebeldes_y_la_plaza_queda_tomada_con_bajas_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, false, MUCHO);
    e.convocar();
    let (monedas, xp) = (e.n.heroe(e.lider).unwrap().heroe.monedas, e.n.heroe(e.lider).unwrap().heroe.experiencia);
    e.en(12 * 60 + 24 * 60 - 1);
    assert!(!e.n.es_tomada(e.plaza));
    e.en(12 * 60 + 24 * 60);
    assert!(e.n.es_tomada(e.plaza), "tomada");
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default());
    let s = e.escuadra();
    assert_eq!(s.cantidad, 25 - (25 * 25 + 50) / 100, "pierde el 25 %");
    let h = e.n.heroe(e.lider).unwrap();
    assert!(!h.heroe.esta_herido(e.n.ahora()), "sin heridos");
    assert_eq!(h.heroe.monedas, monedas);
    assert!(h.heroe.experiencia > xp, "con experiencia");
    assert_eq!(e.hechos("orden.plaza_tomada").len(), 1);
    assert_eq!(e.n.batallas().count(), 0);
}

/// Con los rebeldes más débiles gana el defensor: pierde el 5 %, la plaza se conserva, 48 h sin convocatorias, y el hecho `orden.levantamiento_sofocado`.
#[test]
fn con_numeros_gana_el_defensor_y_hay_48_horas_de_calma() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    e.en(12 * 60 + 24 * 60);
    let t = e.t0 + 36 * HORA;
    assert!(!e.n.es_tomada(e.plaza));
    assert_eq!(e.plazos().batalla_en, None);
    assert_eq!(e.plazos().en_calma_hasta, Some(t + 48 * HORA));
    assert_eq!(e.escuadra().cantidad, 25 - (25 * 5 + 50) / 100, "pierde el 5 %");
    let h = e.hechos("orden.levantamiento_sofocado");
    assert_eq!((h.len(), dato(&h[0], "plaza")), (1, e.plaza as i64));
    // En calma no convoca aunque el orden siga en el fondo y el contador haya vencido.
    e.en(12 * 60 + 24 * 60 + 13 * 60);
    assert_eq!(e.plazos().batalla_en, None);
    e.en(12 * 60 + 24 * 60 + 48 * 60);
    assert!(e.plazos().batalla_en.is_some(), "pasada la calma convoca de nuevo");
}

/// Sin nadie en pie (la guarnición a 0 y ningún héroe dentro) la plaza queda tomada sin tirada, aunque haya servidores de batalla y los rebeldes sean débiles.
#[test]
fn sin_defensores_la_plaza_queda_tomada_sin_tirada() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    let (plaza, lider, escuadra) = (e.plaza, e.lider, e.escuadra);
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.escuadra_mut(escuadra).unwrap().cantidad = 0;
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.presencia.fuera = true;
    e.convocar();
    e.en(12 * 60 + 24 * 60);
    assert!(e.n.es_tomada(plaza));
    assert_eq!(e.n.batallas().count(), 0);
}

// ───────────────────────────── La batalla de Unity ─────────────────────────────

/// Con servidores de batalla y alguien en pie: a su hora abre la convocatoria de 30 s con el contexto del levantamiento, la plaza reservada y el aviso a la dueña; otra vez a su hora no abre una segunda;
/// al agotarse el tiempo gana el defensor, sin heridos y sin contar como asedio resistido; la foto vuelve igual.
#[test]
fn con_unity_abre_la_convocatoria_reserva_la_plaza_y_si_se_agota_el_tiempo_gana_el_defensor() {
    let m = con_mundo!();
    let mut e = montar(m, true, MUCHO);
    e.convocar();
    let hora = e.t0 + 36 * HORA;
    e.en(12 * 60 + 24 * 60);
    let id = e.batalla();
    let b = e.n.batalla(id).unwrap();
    let nivel = e.n.estado.asentamientos[&e.plaza].economia.nivel_actual();
    let posicion = e.n.estado.asentamientos[&e.plaza].posicion;
    assert_eq!(b.ticket.contexto, Contexto::Levantamiento { asentamiento: e.plaza as u32, nivel_plaza: nivel, gravedad: 4, campamentos: vec![1, 2, 3, 1], punto: posicion });
    assert_eq!((b.convocatoria_hasta, b.bloqueo.asentamiento, b.ticket.defensor.faccion, b.ticket.atacante.sin_heroe.len(), b.ticket.atacante.participantes.len(), b.iniciada_por), (Some(hora + 30_000), Some(e.plaza as u32), Some(1), 0, 0, 0));
    assert_eq!(b.ticket.defensor.sin_heroe.len(), 1, "la guarnición; el héroe se une él");
    let av = e.hechos("orden.levantamiento_empieza");
    assert_eq!((av.len(), dato(&av[0], "batalla"), dato(&av[0], "empiezaEn"), av[0].facciones.clone()), (1, id as i64, hora + 30_000, vec![1]));
    assert_eq!(dato(&e.hechos("batalla.abierta")[0], "contexto"), 9);
    assert_eq!(e.plazos().batalla_en.map(|_| ()), Some(()), "sigue convocado mientras dura");
    // Se une la fundadora, de la Facción dueña y dentro; nadie se une a los rebeldes.
    let t = e.n.ahora();
    let r = e.n.aplicar_en(t, Peticion::nueva("ana", "u1", Comando::UnirseABatalla { heroe: e.lider, batalla: id, lado: Some(Lado::Atacante), escuadras: vec![] }));
    assert!(!r.aceptada(), "a los rebeldes no se une nadie");
    let r = e.n.aplicar_en(t, Peticion::nueva("ana", "u2", Comando::UnirseABatalla { heroe: e.lider, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    // La foto guarda la batalla con su contexto (los niveles de los campamentos) y los plazos.
    let bytes = e.n.estado.serializar();
    let vuelta = crate::Estado::deserializar(&bytes, &e.n.estado.reglas, &m.0.hash().to_string()).unwrap();
    assert_eq!((vuelta.serializar(), &vuelta.batallas, &vuelta.combate.levantamientos), (bytes, &e.n.estado.batallas, &e.n.estado.combate.levantamientos));
    // Al minuto siguiente, con la plaza reservada, no abre otra.
    e.en(12 * 60 + 24 * 60 + 1);
    assert_eq!(e.n.batallas().count(), 1);
    e.n.avanzar_hasta(hora + 61_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Convocando, "con un héroe sigue en Unity");
    let expira = e.n.batalla(id).unwrap().expira_en;
    let monedas = e.n.heroe(e.lider).unwrap().heroe.monedas;
    e.n.avanzar_hasta(expira + 1_000);
    assert_eq!(e.n.batalla(id).unwrap().estado, EstadoBatalla::Aplicada);
    assert!(!e.n.es_tomada(e.plaza), "gana el defensor si se agota el tiempo");
    assert_eq!(e.hechos("orden.levantamiento_sofocado").len(), 1);
    assert_eq!(e.hechos("combate.asedio_resistido").len(), 0, "no cuenta como asedio resistido");
    assert!(!e.n.heroe(e.lider).unwrap().heroe.esta_herido(e.n.ahora()));
    assert_eq!(e.n.heroe(e.lider).unwrap().heroe.monedas, monedas);
    assert_eq!(e.n.bloqueos().asentamientos.len(), 0, "la plaza ya no está reservada");
}

/// Ganan los rebeldes en Unity: la plaza queda tomada, sin heridos ni monedas y con solo experiencia; la guarnición pierde lo que dice el resultado.
#[test]
fn si_ganan_los_rebeldes_en_unity_la_plaza_queda_tomada_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    e.convocar();
    e.en(12 * 60 + 24 * 60);
    let id = e.batalla();
    let t = e.n.ahora();
    let r = e.n.aplicar_en(t, Peticion::nueva("ana", "u", Comando::UnirseABatalla { heroe: e.lider, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    e.n.avanzar_hasta(t + 31_000);
    let (monedas, xp) = (e.n.heroe(e.lider).unwrap().heroe.monedas, e.n.heroe(e.lider).unwrap().heroe.experiencia);
    e.jugar(id, Lado::Atacante, 5);
    assert!(e.n.es_tomada(e.plaza));
    assert_eq!(e.escuadra().cantidad, 20);
    let h = e.n.heroe(e.lider).unwrap();
    assert!(!h.heroe.esta_herido(e.n.ahora()), "quien pierde un levantamiento no queda herido");
    assert_eq!(h.heroe.monedas, monedas);
    assert!(h.heroe.experiencia > xp);
    assert_eq!(e.hechos("combate.asedio_resistido").len(), 0);
}

/// Si a su hora la plaza tiene otra batalla (aquí un asedio de otra Facción) no abre y lo vuelve a mirar cada minuto, sin cancelarlo; en cuanto la plaza queda libre, abre. Corre por la cola de verdad.
#[test]
fn con_otra_batalla_en_la_plaza_se_aplaza_al_minuto_siguiente() {
    let m = con_mundo!();
    let mut e = montar_con(m, true, POCO, true);
    e.convocar();
    let (p, hora) = (e.n.estado.asentamientos[&e.plaza].posicion, e.t0 + 36 * HORA);
    e.n.avanzar_hasta(hora - 90_000);
    assert!(e.plazos().batalla_en.is_some(), "{:?}", e.plazos());
    let t = e.n.ahora();
    let col = e.n.crear_ejercito(t, "dan", 2, p, 500, 100_000).unwrap();
    let heroe = e.n.ejercito(col).unwrap().columna.lider;
    let ap = e.n.apertura_de_asedio(t, heroe, col, e.plaza);
    let ajena = e.n.abrir_batalla(t, ap);
    let de_levantamiento = |e: &Esc| e.n.batallas().filter(|b| matches!(b.ticket.contexto, Contexto::Levantamiento { .. })).count();
    e.n.avanzar_hasta(hora + 2 * MIN);
    assert_eq!(de_levantamiento(&e), 0, "no abre con otra batalla encima");
    assert!(e.plazos().batalla_en.is_some(), "aplazado, no cancelado");
    // Se retira la otra batalla (con su candado) y al minuto siguiente abre.
    e.n.estado.batallas.batallas.remove(&ajena).unwrap();
    for h in e.n.estado.militar.heroes.values_mut() {
        h.heroe.escuadras.iter_mut().for_each(|s| s.reserva_batalla = None);
    }
    e.n.avanzar_hasta(hora + 3 * MIN);
    assert_eq!(de_levantamiento(&e), 1, "abre al minuto siguiente");
}

// ───────────────────────────── Limpieza y proyección ─────────────────────────────

/// Una plaza que cae en ruinas con la batalla abierta ya no tiene plazos: al decidirse la batalla no deja nada colgado ni avisa.
#[test]
fn el_levantamiento_de_una_plaza_que_ya_no_existe_no_deja_plazos_ni_avisa() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    let t = e.n.ahora();
    for gana_el_rebelde in [false, true] {
        e.n.concluir_levantamiento(t, 999_999, gana_el_rebelde);
    }
    e.n.cerrar_version(t, false);
    assert!(!e.n.estado.combate.levantamientos.contains_key(&999_999));
    assert_eq!((e.hechos("orden.levantamiento_sofocado").len(), e.hechos("orden.plaza_tomada").len()), (0, 0));
}

/// La conquista cancela el levantamiento convocado (causa 2) y la ruina también (causa 3); sin convocar no avisan de nada.
#[test]
fn la_conquista_y_la_ruina_cancelan_el_levantamiento_convocado() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    let t = e.n.ahora();
    let plaza = e.plaza;
    e.n.levantamiento_tras_conquista(plaza, 1, t);
    e.n.cerrar_version(t, false);
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default());
    let h = e.hechos("orden.levantamiento_cancelado");
    assert_eq!((h.len(), dato(&h[0], "causa"), h[0].facciones.clone()), (1, 2, vec![1]));

    let mut e = montar(m, false, POCO);
    e.convocar();
    let (t, plaza) = (e.n.ahora(), e.plaza);
    let punto = e.n.estado.asentamientos[&plaza].posicion;
    e.n.levantamiento_de_plaza_arruinada(plaza, 1, punto, t);
    e.n.cerrar_version(t, false);
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default());
    assert_eq!(dato(&e.hechos("orden.levantamiento_cancelado")[0], "causa"), 3);
    // Sin convocar no hay nada que avisar.
    e.n.levantamiento_de_plaza_arruinada(plaza, 1, punto, t);
    assert_eq!(e.hechos("orden.levantamiento_cancelado").len(), 1);
}

/// El levantamiento convocado lo ve todo el mundo, pero la hora solo la Facción dueña (la plaza propia y su interior).
#[test]
fn la_proyeccion_ensena_el_levantamiento_a_un_extrano_sin_la_hora() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    let plaza = e.plaza;
    let sin = |n: &Nucleo, hora: bool| crate::proyeccion::propios::levantamiento(n, plaza, hora);
    assert_eq!(sin(&e.n, true), None, "sin convocar no hay nada");
    e.convocar();
    let hora = e.t0 + 36 * HORA;
    assert_eq!(sin(&e.n, false), Some(contrato::v1::LevantamientoConvocado { batalla_en_ms: None }));
    assert_eq!(sin(&e.n, true), Some(contrato::v1::LevantamientoConvocado { batalla_en_ms: Some(hora) }));
    assert_eq!(crate::proyeccion::vista::plaza_avistada(&e.n, plaza).levantamiento, sin(&e.n, false), "el de fuera no lleva la hora");
}

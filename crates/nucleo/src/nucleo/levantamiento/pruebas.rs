use super::*;
use crate::{Ajustes, Arranque, Comando, Peticion, Reglas};
use crate::comando::{rechazos, Resultado};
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

fn montar(m: &M, unity: bool, poder: i64) -> Esc {
    let mut n = nucleo_con(m, |r| {
        r.batallas_en_unity = unity;
        Arc::make_mut(&mut r.economia.datos).orden.rebeldes.plaza_por_nivel = poder;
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

    fn convocar(&mut self) {
        self.en(0);
        assert!(self.plazos().batalla_en.is_some(), "{:?}", self.plazos());
    }

    fn sofocar(&mut self, cuenta: &str) -> crate::Respuesta {
        self.cuenta += 1;
        let t = self.n.ahora();
        self.n.aplicar_en(t, Peticion::nueva(cuenta, &format!("sofocar-{}", self.cuenta), Comando::SofocarLevantamiento { heroe: self.lider, asentamiento: self.plaza }))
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

fn codigo(r: &crate::Respuesta) -> &'static str {
    match &r.resultado {
        Resultado::Rechazada { codigo, .. } => codigo,
        otro => panic!("se esperaba un rechazo: {otro:?}"),
    }
}

fn dato(e: &crate::EventoNucleo, k: &str) -> i64 {
    e.dato(k).unwrap_or_else(|| panic!("el hecho no lleva «{k}»: {e:?}"))
}

#[test]
fn convoca_en_el_minuto_en_que_llega_al_fondo_sin_plazo_ni_campamentos() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.campamentos(0);
    e.efectivo(-99_999);
    e.en(0);
    assert_eq!(e.plazos(), PlazosDeLevantamiento::default(), "a −99,999 no");
    e.efectivo(-100_000);
    e.en(1);
    let t = e.t0 + MIN;
    assert_eq!(e.plazos(), PlazosDeLevantamiento { batalla_en: Some(t + 12 * HORA), ..Default::default() });
    let h = e.hechos("orden.levantamiento_convocado");
    assert_eq!((h.len(), dato(&h[0], "plaza"), dato(&h[0], "batallaEn"), h[0].facciones.clone()), (1, e.plaza as i64, t + 12 * HORA, vec![1]));
    assert!(e.n.levantamiento_convocado(e.plaza));
}

#[test]
fn lo_frena_la_conquista_reciente_y_la_calma_pero_no_la_proteccion_de_fundar() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    let t0 = e.t0;
    e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().protegida_hasta = Some(t0 + 13 * HORA);
    e.convocar();
    let mut e = montar(m, false, POCO);
    let t0 = e.t0;
    e.n.estado.asentamientos.get_mut(&e.plaza).unwrap().conquistada_hasta = Some(t0 + HORA);
    e.en(0);
    assert_eq!(e.plazos().batalla_en, None);
    e.en(60);
    assert!(e.plazos().batalla_en.is_some(), "pasadas las horas de la conquista, convoca");
    let mut e = montar(m, false, POCO);
    let t0 = e.t0;
    e.n.estado.combate.levantamientos.insert(e.plaza, PlazosDeLevantamiento { en_calma_hasta: Some(t0 + HORA), ..Default::default() });
    e.en(0);
    assert_eq!(e.plazos().batalla_en, None);
    e.en(60);
    assert!(e.plazos().batalla_en.is_some(), "vencida la calma, convoca");
}

#[test]
fn convocado_ya_no_se_cancela_aunque_suba_el_orden_o_caigan_los_campamentos() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    e.efectivo(100_000);
    e.campamentos(0);
    e.en(60);
    assert_eq!(e.plazos().batalla_en, Some(e.t0 + 12 * HORA));
    assert!(e.hechos("orden.levantamiento_cancelado").is_empty());
}

#[test]
fn sofocar_abre_la_batalla_ya_con_la_convocatoria_de_siempre() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    e.convocar();
    let t = e.n.ahora();
    let r = e.sofocar("ana");
    assert!(r.aceptada(), "{r:?}");
    let id = e.batalla();
    assert_eq!(e.n.batalla(id).unwrap().convocatoria_hasta, Some(t + 30_000));
    assert_eq!(e.plazos().batalla_en, Some(t), "la hora es la de abrirla");
    assert_eq!(e.hechos("orden.levantamiento_empieza").len(), 1);
    assert_eq!(codigo(&e.sofocar("ana")), rechazos::BATALLA_BLOQUEADO);

    let mut e = montar(m, false, POCO);
    e.convocar();
    let t = e.n.ahora();
    let r = e.sofocar("ana");
    assert!(r.aceptada(), "{r:?}");
    assert_eq!(e.plazos(), PlazosDeLevantamiento { en_calma_hasta: Some(t + 24 * HORA), ..Default::default() }, "con números se decide ya");
}

#[test]
fn sofocar_se_rechaza_sin_levantamiento_desde_fuera_de_otra_faccion_o_sin_defensores() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    assert_eq!(codigo(&e.sofocar("ana")), rechazos::ORDEN_SIN_LEVANTAMIENTO);
    e.convocar();
    assert_eq!(codigo(&e.sofocar("otro")), rechazos::NO_AUTORIZADO);
    let lider = e.lider;
    let heroe = |e: &mut Esc| e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.presencia.ubicacion;
    let dentro = heroe(&mut e);
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.presencia.ubicacion = militar::presencia::Ubicacion::Mercenarios(0);
    assert_eq!(codigo(&e.sofocar("ana")), rechazos::NO_AUTORIZADO, "desde fuera no");
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.presencia.ubicacion = dentro;
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().faccion = Some(2);
    assert_eq!(codigo(&e.sofocar("ana")), rechazos::ORDEN_NO_ES_TUYA);
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().faccion = Some(1);
    let escuadra = e.escuadra;
    let h = &mut e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe;
    h.escuadra_mut(escuadra).unwrap().cantidad = 0;
    h.herido_hasta = Some(i64::MAX);
    assert_eq!(codigo(&e.sofocar("ana")), rechazos::ORDEN_SIN_DEFENSORES);
    assert!(!e.n.es_tomada(e.plaza) && e.plazos().batalla_en.is_some(), "rechazada no toca nada");
}

#[test]
fn con_numeros_ganan_los_rebeldes_y_la_plaza_queda_tomada_con_bajas_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, false, MUCHO);
    e.convocar();
    let (monedas, xp) = (e.n.heroe(e.lider).unwrap().heroe.monedas, e.n.heroe(e.lider).unwrap().heroe.experiencia);
    e.en(12 * 60 - 1);
    assert!(!e.n.es_tomada(e.plaza));
    e.en(12 * 60);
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

#[test]
fn con_numeros_gana_el_defensor_y_hay_24_horas_de_calma() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    e.convocar();
    e.en(12 * 60);
    let t = e.t0 + 12 * HORA;
    assert!(!e.n.es_tomada(e.plaza));
    assert_eq!(e.plazos().batalla_en, None);
    assert_eq!(e.plazos().en_calma_hasta, Some(t + 24 * HORA));
    assert_eq!(e.escuadra().cantidad, 25 - (25 * 5 + 50) / 100, "pierde el 5 %");
    let h = e.hechos("orden.levantamiento_sofocado");
    assert_eq!((h.len(), dato(&h[0], "plaza")), (1, e.plaza as i64));
    e.en(12 * 60 + 23 * 60);
    assert_eq!(e.plazos().batalla_en, None);
    e.en(12 * 60 + 24 * 60);
    assert!(e.plazos().batalla_en.is_some(), "pasada la calma convoca de nuevo");
}

#[test]
fn sin_defensores_la_plaza_queda_tomada_sin_tirada() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    let (plaza, lider, escuadra) = (e.plaza, e.lider, e.escuadra);
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.escuadra_mut(escuadra).unwrap().cantidad = 0;
    e.n.estado.militar.heroes.get_mut(&lider).unwrap().heroe.presencia.fuera_desde = Some(0);
    e.convocar();
    e.en(12 * 60);
    assert!(e.n.es_tomada(plaza));
    assert_eq!(e.n.batallas().count(), 0);
}

fn comprobar_que_se_ve_como_la_visita(n: &Nucleo, b: &Batalla, plaza: u64) {
    use contrato::v1::{battle_ticket::Mapa, EstadoEdificio};
    let Some(Mapa::MapaAsentamiento(m)) = crate::proyeccion::batalla::ticket(n, b).mapa else { panic!("la batalla de una plaza lleva su ciudad") };
    let a = crate::proyeccion::interior::asentamiento(n, plaza).unwrap();
    assert!(m.trazado.as_ref().is_some_and(|t| t.radio_ul > 0 && !t.calles.is_empty()));
    assert_eq!((m.trazado, m.nivel, m.estilo_epoca, m.centro), (a.trazado, a.nivel, a.estilo_epoca, a.posicion));
    let de_la_visita: Vec<_> = a.edificios.iter().filter(|e| e.estado != EstadoEdificio::EdificioEnCola as i32).map(|e| (e.id.clone(), e.posicion, e.receta.clone(), e.buey, e.mejora.is_some())).collect();
    for e in de_la_visita {
        assert!(m.edificios.iter().any(|x| (x.edificio_id.clone(), x.posicion, x.receta.clone(), x.buey, x.mejorando) == e), "{e:?}");
    }
}

#[test]
fn con_unity_abre_la_convocatoria_reserva_la_plaza_y_si_se_agota_el_tiempo_gana_el_defensor() {
    let m = con_mundo!();
    let mut e = montar(m, true, MUCHO);
    e.convocar();
    let hora = e.t0 + 12 * HORA;
    e.en(12 * 60);
    let id = e.batalla();
    let b = e.n.batalla(id).unwrap();
    let nivel = e.n.estado.asentamientos[&e.plaza].economia.nivel_actual();
    let posicion = e.n.estado.asentamientos[&e.plaza].posicion;
    assert_eq!(b.ticket.contexto, Contexto::Levantamiento { asentamiento: e.plaza as u32, nivel_plaza: nivel, gravedad: 4, campamentos: vec![1, 2, 3, 1], punto: posicion });
    assert_eq!((b.convocatoria_hasta, b.bloqueo.asentamiento, b.ticket.defensor.faccion, b.ticket.atacante.sin_heroe.len(), b.ticket.atacante.participantes.len(), b.iniciada_por), (Some(hora + 30_000), Some(e.plaza as u32), Some(1), 0, 0, 0));
    assert_eq!(b.ticket.defensor.sin_heroe.len(), 1, "la guarnición; el héroe se une él");
    comprobar_que_se_ve_como_la_visita(&e.n, b, e.plaza);
    let av = e.hechos("orden.levantamiento_empieza");
    assert_eq!((av.len(), dato(&av[0], "batalla"), dato(&av[0], "empiezaEn"), av[0].facciones.clone()), (1, id as i64, hora + 30_000, vec![1]));
    assert_eq!(dato(&e.hechos("batalla.abierta")[0], "contexto"), 9);
    assert_eq!(e.plazos().batalla_en.map(|_| ()), Some(()), "sigue convocado mientras dura");
    let t = e.n.ahora();
    let r = e.n.aplicar_en(t, Peticion::nueva("ana", "u1", Comando::UnirseABatalla { heroe: e.lider, batalla: id, lado: Some(Lado::Atacante), escuadras: vec![] }));
    assert!(!r.aceptada(), "a los rebeldes no se une nadie");
    let r = e.n.aplicar_en(t, Peticion::nueva("ana", "u2", Comando::UnirseABatalla { heroe: e.lider, batalla: id, lado: None, escuadras: vec![] }));
    assert!(r.aceptada(), "{r:?}");
    let bytes = e.n.estado.serializar();
    let vuelta = crate::Estado::deserializar(&bytes, &e.n.estado.reglas, m.0.hash()).unwrap();
    assert_eq!((vuelta.serializar(), &vuelta.batallas, &vuelta.combate.levantamientos), (bytes, &e.n.estado.batallas, &e.n.estado.combate.levantamientos));
    e.en(12 * 60 + 1);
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

#[test]
fn si_ganan_los_rebeldes_en_unity_la_plaza_queda_tomada_sin_heridos() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    e.convocar();
    e.en(12 * 60);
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

#[test]
fn con_otra_batalla_en_la_plaza_se_aplaza_al_minuto_siguiente() {
    let m = con_mundo!();
    let mut e = montar(m, true, POCO);
    e.convocar();
    let (p, hora) = (e.n.estado.asentamientos[&e.plaza].posicion, e.t0 + 12 * HORA);
    e.n.avanzar_hasta(hora - 90_000);
    assert!(e.plazos().batalla_en.is_some(), "{:?}", e.plazos());
    let t = e.n.ahora();
    let col = e.n.crear_ejercito(t, "dan", 2, p, 500, 100_000).unwrap();
    let heroe = e.n.ejercito(col).unwrap().columna.lider;
    let ap = e.n.apertura_de_retoma(t, heroe, col, e.plaza, 1, p);
    let ajena = e.n.abrir_batalla(t, ap);
    let de_levantamiento = |e: &Esc| e.n.batallas().filter(|b| matches!(b.ticket.contexto, Contexto::Levantamiento { .. })).count();
    e.n.avanzar_hasta(hora + 2 * MIN);
    assert_eq!(de_levantamiento(&e), 0, "no abre con otra batalla encima");
    assert!(e.plazos().batalla_en.is_some(), "aplazado, no cancelado");
    e.n.estado.batallas.batallas.remove(&ajena).unwrap();
    for h in e.n.estado.militar.heroes.values_mut() {
        h.heroe.escuadras.iter_mut().for_each(|s| s.reserva_batalla = None);
    }
    e.n.avanzar_hasta(hora + 3 * MIN);
    assert_eq!(de_levantamiento(&e), 1, "abre al minuto siguiente");
}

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
    e.n.levantamiento_de_plaza_arruinada(plaza, 1, punto, t);
    assert_eq!(e.hechos("orden.levantamiento_cancelado").len(), 1);
}

#[test]
fn la_proyeccion_ensena_el_levantamiento_a_un_extrano_sin_la_hora() {
    let m = con_mundo!();
    let mut e = montar(m, false, POCO);
    let plaza = e.plaza;
    let sin = |n: &Nucleo, hora: bool| crate::proyeccion::propios::levantamiento(n, plaza, hora);
    assert_eq!(sin(&e.n, true), None, "sin convocar no hay nada");
    e.convocar();
    let hora = e.t0 + 12 * HORA;
    assert_eq!(sin(&e.n, false), Some(contrato::v1::LevantamientoConvocado { batalla_en_ms: None }));
    assert_eq!(sin(&e.n, true), Some(contrato::v1::LevantamientoConvocado { batalla_en_ms: Some(hora) }));
    assert_eq!(crate::proyeccion::vista::plaza_avistada(&e.n, plaza).levantamiento, sin(&e.n, false), "el de fuera no lleva la hora");
}

#[test]
fn la_guarnicion_que_pelea_un_levantamiento_sin_su_heroe_le_da_cinco() {
    let m = con_mundo!();
    for unity in [false, true] {
        let mut e = montar(m, unity, POCO);
        let (plaza, lider) = (e.plaza, e.lider);
        let h = e.n.estado.militar.heroes.get_mut(&lider).unwrap();
        h.heroe.residencia = Some(militar::heroe::Residencia::Asentamiento(plaza as u32));
        h.heroe.presencia.ubicacion = militar::presencia::Ubicacion::Mercenarios(0);
        e.convocar();
        e.en(12 * 60);
        if unity {
            let id = e.batalla();
            let mut orden = |k: &str, actor: &str, c: Comando| {
                let p = Peticion::nueva(actor, k, c);
                let r = e.n.aplicar_en(e.n.ahora(), if actor == "admin" { p.de_admin() } else { p });
                assert!(r.aceptada(), "{r:?}");
                r.creadas.first().copied().unwrap_or(0)
            };
            let bea = orden("b1", "bea", Comando::CrearHeroe { cuenta: "bea".into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() });
            orden("b2", "admin", Comando::FijarFaccionDeHeroe { heroe: bea, faccion: Some(1) });
            orden("b3", "admin", Comando::ColocarHeroe { heroe: bea, ubicacion: militar::presencia::Ubicacion::Asentamiento(plaza as u32) });
            orden("b4", "bea", Comando::UnirseABatalla { heroe: bea, batalla: id, lado: None, escuadras: vec![] });
            e.n.avanzar_hasta(e.t0 + 12 * HORA + 61_000);
            e.jugar(id, Lado::Defensor, 0);
        }
        assert_eq!(e.hechos("orden.levantamiento_sofocado").len(), 1, "unity {unity}");
        assert_eq!(e.n.participacion_en(plaza).and_then(|x| x.get(&lider)).copied(), Some(5), "unity {unity}");
    }
}

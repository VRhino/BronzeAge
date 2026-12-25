use super::*;
use crate::estado_cercos::{Brecha, Cita, Descanso, Eleccion, HoraDeAsalto, PlazaCercada, Reconquista};
use crate::{Ajustes, Arranque, Comando, Peticion, Reglas};
use asentamiento::{Costo, Recurso};
use base::{Instante, Punto, MS_POR_MINUTO};
use mundo::{Mundo, OpcionesValidacion};
use persistencia::{Config, Foto, Sincronia};
use rutas::Rutas;
use std::sync::{Arc, OnceLock};

pub(super) type M = (Arc<Mundo>, Arc<Rutas>);

pub(super) fn mundo() -> Option<&'static M> {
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

pub(super) struct Esc {
    pub n: Nucleo,
    pub plaza: u64,
    pub lider: u64,
    cuenta: u64,
    _dir: tempfile::TempDir,
}

const HORA: Instante = 60 * MS_POR_MINUTO;
pub(super) const ATACANTE: u32 = 1;
pub(super) const DEFENSOR: u32 = 2;

fn sitio_rico(n: &Nucleo, m: &Mundo, faccion: u32) -> Punto {
    let p = m.campamentos()[0].posicion.unwrap();
    let c = Punto::new(p.x, p.y);
    for r in (0..30).map(|k| 50_000 + k * 10_000) {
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

fn fundar(n: &mut Nucleo, m: &Mundo, dueno: &str, faccion: u32) -> (u64, u64) {
    let p = sitio_rico(n, m, faccion);
    let t = n.ahora();
    let e = n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("caravana-{dueno}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    let lider = n.ejercito(e).unwrap().columna.lider;
    let r = n.aplicar_en(t, Peticion::nueva(dueno, &format!("fundar-{dueno}"), Comando::Fundar { ejercito: e, calle: None }));
    assert!(r.aceptada(), "{r:?}");
    (r.creadas[0], lider)
}

pub(super) fn retocado(m: &M, n: &Nucleo, retocar: impl FnOnce(&mut crate::Estado)) -> (Nucleo, tempfile::TempDir) {
    let reglas = n.estado().reglas.clone();
    let mut estado = crate::Estado::deserializar(&n.estado().serializar(), &reglas, n.mundo_hash()).expect("la foto del estado se lee");
    retocar(&mut estado);
    let dir = tempfile::tempdir().expect("directorio temporal");
    let config = Config { sincronia: Sincronia::Nunca, ..Config::default() };
    persistencia::Almacen::abrir(dir.path(), config).expect("almacén nuevo").fotos().guardar(&Foto::nueva(0, n.ahora(), estado.serializar())).expect("foto escrita");
    (Nucleo::con_persistencia(arranque(m, reglas), dir.path(), config).expect("el núcleo se recupera de la foto"), dir)
}

pub(super) fn montar(m: &M) -> Esc {
    let mut reglas = Reglas::default();
    let b = &mut Arc::make_mut(&mut reglas.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    let l = &mut Arc::make_mut(&mut reglas.economia.militar).liderazgo;
    l.base = l.tope;
    let mut n = Nucleo::nuevo(arranque(m, reglas));
    fundar(&mut n, &m.0, "ana", ATACANTE);
    let (plaza, _) = fundar(&mut n, &m.0, "bea", DEFENSOR);
    let prestigio = n.estado().reglas.economia.combate.cerco.prestigio_minimo;
    let (mut n, dir) = retocado(m, &n, |e| {
        for f in [ATACANTE, DEFENSOR] {
            let falta = prestigio - e.politica.facciones.get(f).expect("facción fundadora").prestigio;
            e.politica.facciones.sumar_prestigio(f, falta);
        }
    });
    let posicion = n.estado().asentamientos[&plaza].posicion;
    let columna = n.crear_ejercito(n.ahora(), "leo", ATACANTE, Punto::new(posicion.x + 3_000, posicion.y), 500, 100_000).unwrap();
    let lider = n.ejercito(columna).unwrap().columna.lider;
    Esc { n, plaza, lider, cuenta: 0, _dir: dir }
}

impl Esc {
    pub fn pedir(&mut self, actor: &str, c: Comando) -> crate::Respuesta {
        self.cuenta += 1;
        let t = self.n.ahora();
        let p = Peticion::nueva(actor, &format!("r{}", self.cuenta), c);
        self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p })
    }

    pub fn ok(&mut self, actor: &str, c: Comando) -> crate::Respuesta {
        let r = self.pedir(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }

    pub fn con_cerco(&mut self, ajustar: impl FnOnce(&mut Cerco)) -> u64 {
        let id = self.n.estado.siguiente_id;
        self.n.estado.siguiente_id += 1;
        let t = self.n.ahora();
        let posicion = self.n.estado().asentamientos[&self.plaza].posicion;
        let mut cerco = Cerco {
            id,
            plaza: self.plaza,
            atacante: ATACANTE,
            defensor: DEFENSOR,
            lider: self.lider,
            posicion: Punto::new(posicion.x + 3_000, posicion.y),
            plantado_en: t,
            desde: t,
            hora: self.n.estado().reglas.economia.combate.cerco.hora_de_partida,
            primera_hora: t + 48 * HORA,
            pagado: Costo::default(),
            dotacion: (0, 0),
            almacen: Default::default(),
            ampliaciones: 0,
            sin_viveres_desde: None,
            ultima_salida_ganada: None,
            cita: None,
            batalla: None,
            eleccion: None,
            reconquista: false,
            armas: [0; 3],
            armando: None,
        };
        ajustar(&mut cerco);
        self.n.poner_cerco(t, cerco);
        self.n.cerrar_version(t, false);
        id
    }

    pub fn hechos(&self, codigo: &str) -> Vec<crate::EventoNucleo> {
        let desde = (0..=self.n.version()).find(|&v| self.n.cambios_desde(v).is_some()).expect("el registro llega a ahora");
        self.n.cambios_desde(desde).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).cloned().collect()
    }
}

#[test]
fn el_asalto_es_inminente_desde_una_hora_antes_de_la_cita() {
    let m = con_mundo!();
    let mut e = montar(m);
    let plaza = e.plaza;
    let en = e.n.ahora() + 10 * HORA;
    e.con_cerco(|c| c.cita = Some(Cita { en, fase: 0, fases: 1, peso: 100 }));
    assert!(!e.n.asalto_inminente(plaza, en - HORA - 1));
    assert!(e.n.asalto_inminente(plaza, en - HORA));
    let id = e.n.cercos_de(plaza).next().unwrap().id;
    e.n.cerco_mut(id).unwrap().batalla = Some(7);
    assert!(!e.n.asalto_inminente(plaza, en), "abierta la batalla ya no es inminente");
}

#[test]
fn un_cerco_completo_sobrevive_a_la_foto() {
    let m = con_mundo!();
    let mut e = montar(m);
    let id = e.con_cerco(|c| {
        c.pagado = Costo::default();
        c.dotacion = (500, 3);
        c.almacen.insert(Recurso::Trigo, 12_000);
        c.ampliaciones = 2;
        c.sin_viveres_desde = Some(5);
        c.ultima_salida_ganada = Some(6);
        c.cita = Some(Cita { en: 9, fase: 1, fases: 2, peso: 150 });
        c.batalla = Some(8);
        c.eleccion = Some(Eleccion { hasta: 11, columnas: vec![1, 2], lucharon: vec![(3, vec![4, 5])] });
        c.reconquista = true;
        (c.armas, c.armando) = ([5, 2, 4], Some((combate::cerco::Arma::Ariete, 12)));
    });
    let brecha = Brecha { id: 1, recinto: 2, desde: 3, celdas: 4, abierta_en: 5, cierra_en: Some(6) };
    let plaza = e.plaza;
    let s = &mut e.n.estado;
    s.cercos.plazas.insert(plaza, PlazaCercada { brechas: vec![brecha], siguiente_brecha: 2, ultima_brecha_en: Some(5), descanso: Some(Descanso { hasta: 70, peso: 3 }), arrasada_hasta: Some(80), reconquista: Some(Reconquista { faccion: 2, hasta: 90 }) });
    s.cercos.vetos.insert((ATACANTE, plaza), 99);
    s.cercos.horas.insert(DEFENSOR, HoraDeAsalto { hora: 20, cambio: Some((22, 500)) });
    s.cercos.dias_cerrados.insert(DEFENSOR, 4);
    s.desfase_local = 3_600_000;
    let bytes = e.n.estado().serializar();
    let vuelta = crate::Estado::deserializar(&bytes, &e.n.estado().reglas, m.0.hash()).unwrap();
    assert_eq!(vuelta.cercos, e.n.estado().cercos);
    assert_eq!((vuelta.desfase_local, vuelta.serializar()), (3_600_000, bytes));
    assert!(vuelta.cercos.cercos.contains_key(&id));
}

#[test]
fn en_el_campamento_entra_el_atacante_no_el_ajeno_y_el_defensor_no_se_entera() {
    let m = con_mundo!();
    let mut e = montar(m);
    let cerco = e.con_cerco(|_| {});
    let lider = e.lider;
    let posicion = e.n.cerco(cerco).unwrap().posicion;
    let ajeno = {
        let col = e.n.crear_ejercito(e.n.ahora(), "eva", DEFENSOR, posicion, 500, 100_000).unwrap();
        e.n.ejercito(col).unwrap().columna.lider
    };
    let r = e.pedir("eva", Comando::EntrarEnCerco { cerco, heroe: ajeno });
    assert!(matches!(r.resultado, crate::Resultado::Rechazada { codigo: crate::comando::rechazos::CERCO_FACCION_AJENA, .. }), "{r:?}");
    e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    assert_eq!(e.n.heroe(lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Cerco(cerco));
    let h = e.hechos("jugador.entra_en_cerco");
    assert_eq!((h.len(), h[0].asentamientos.len()), (1, 0));
    e.ok("leo", Comando::SalirDeCerco { cerco, heroe: lider });
    assert!(matches!(e.n.heroe(lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_)));
}

#[test]
fn al_salir_del_campamento_cada_heroe_va_en_su_columna_y_se_vuelven_a_juntar() {
    let m = con_mundo!();
    let mut e = montar(m);
    let cerco = e.con_cerco(|_| {});
    let lider = e.lider;
    let posicion = e.n.cerco(cerco).unwrap().posicion;
    let col = e.n.crear_ejercito(e.n.ahora(), "eli", ATACANTE, posicion, 500, 100_000).unwrap();
    let eli = e.n.ejercito(col).unwrap().columna.lider;
    for (cuenta, h) in [("leo", lider), ("eli", eli)] {
        e.ok(cuenta, Comando::EntrarEnCerco { cerco, heroe: h });
    }
    for (cuenta, h) in [("leo", lider), ("eli", eli)] {
        e.ok(cuenta, Comando::SalirDeCerco { cerco, heroe: h });
    }
    let columna = |e: &Esc, h| match e.n.heroe(h).unwrap().heroe.presencia.ubicacion {
        Ubicacion::Columna(c) => c,
        u => panic!("{u:?}"),
    };
    let ejercito = columna(&e, lider);
    assert_ne!(ejercito, columna(&e, eli), "cada uno sale en la suya");
    e.ok("leo", Comando::OrganizarEjercito { heroe: lider, politica: militar::columna::Politica::Aceptar });
    e.ok("eli", Comando::UnirseEnCampo { heroe: eli, ejercito });
    assert_eq!(columna(&e, eli), ejercito);
}

#[test]
fn desmontar_el_cerco_echa_a_los_de_dentro_y_lo_cuenta() {
    let m = con_mundo!();
    let mut e = montar(m);
    let cerco = e.con_cerco(|_| {});
    let lider = e.lider;
    e.ok("leo", Comando::EntrarEnCerco { cerco, heroe: lider });
    let t = e.n.ahora();
    e.n.desmontar_cerco(t, cerco, 3);
    e.n.cerrar_version(t, false);
    assert!(e.n.cerco(cerco).is_none());
    assert!(matches!(e.n.heroe(lider).unwrap().heroe.presencia.ubicacion, Ubicacion::Columna(_)));
    let h = e.hechos("cerco.acabado");
    assert_eq!((h.len(), h[0].dato("motivo")), (1, Some(3)));
    assert_eq!(e.hechos("cerco.plantado").len(), 1);
}

impl Esc {
    pub fn fundar(&mut self, m: &M, dueno: &str, faccion: u32) -> (u64, u64) {
        fundar(&mut self.n, &m.0, dueno, faccion)
    }
}

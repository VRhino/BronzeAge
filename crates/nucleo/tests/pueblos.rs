//! Los pueblos extractores y su carro de acarreo (fase 3C, Economia_Construccion §14, Doc 4.2.2; Comercio_Caravanas segunda §12): la obra de
//! mapa que se marca y se levanta con materiales entregados en el sitio, la extracción contra el almacén local, el carro que sale lleno hacia
//! la plaza madre, la ruina y la conquista de la madre, determinismo y recuperación desde foto. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;
use asentamiento::edificio::Edificios;
use asentamiento::catalogo::Tipo;
use asentamiento::pueblos::{Cultivo, EstadoPueblo};
use asentamiento::Recurso::{self, *};
use base::{Instante, Punto, MS_POR_MINUTO};
use comercio::caravana::{EstadoCaravana, TipoCaravana};
use mundo::Mundo;
use nucleo::economia::Mapa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use nucleo::{rechazos, Ajustes, Arranque, Carga, Comando, Nucleo, Peticion, Reglas, Resultado, Respuesta, SucesoMilitar};
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;

type M = (Arc<Mundo>, Arc<Rutas>);

/// El mundo acordado (`comun::real::mundo`, que se niega con otro; revisión del 2026-11-29, hallazgo 26: esta copia tomaba el primer `mundo-*.bin` de la carpeta).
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

/// Las reglas por defecto sin acoso ni anillo de bandidos: estos tests miden otra cosa y se calibraron sin ellos (los de `combate.rs` miden los bandidos).
fn sin_bandidos() -> Reglas {
    let mut r = Reglas::default();
    let b = &mut std::sync::Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    r
}

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: sin_bandidos(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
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

/// Un sitio fundable, verde y con mucho bosque, a `r` del punto `c`: una plaza que no cae en ruinas por falta de madera.
/// Con tierra de cultivo en la zona inicial (algo de fertilidad a 6 u o menos): sin ella las Granjas no dan nada y la plaza se queda sin gente.
fn fertil(m: &Mundo, p: Punto) -> bool {
    (0..40).map(|i: i32| comun::real::hacia(p, 1_200 * i64::from(i % 5), i * 9)).any(|q| m.fertilidad_en(q.x, q.y).is_some_and(|f| f >= 77))
}

/// Un sitio fundable, verde y rico a `r` del punto `c` (o, si no hay, a 2, 4 o 6 u más: el nodo sigue en la zona inicial de 24 u).
fn sitio_junto_a(n: &Nucleo, m: &Mundo, c: Punto, r: i64) -> Option<Punto> {
    (0..4).flat_map(|k| (0..36).map(move |g| (r + k * 2_000, g * 10))).map(|(r, g)| comun::real::hacia(c, r, g)).find(|&p| {
        n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3 && !v.condenada) && fertil(m, p)
    })
}

/// La plaza madre de Ana (F1) a 13 u de un nodo de cobre (la plaza no se funda a menos de 12 de un nodo), ya de nivel 2, con la auto-construcción parada y la zona agrandada para que el nodo
/// quede dentro. El tiempo corre solo cuando se pide.
struct Escenario {
    n: Nucleo,
    plaza: u64,
    /// Índice (en `Mapa::nodos`) del nodo de cobre junto a la plaza.
    cobre: u32,
    mapa: Arc<Mapa>,
    cuenta: u64,
}

impl Escenario {
    fn peticion(&mut self, actor: &str, c: Comando) -> Peticion {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("o{}", self.cuenta), c);
        // Andamiaje (5E): una orden de plaza de quien mandaba en ella antes del sistema 5 se da como administración (`comun::mandaba`).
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
    fn ok_en(&mut self, t: Instante, actor: &str, c: Comando) -> Respuesta {
        let p = self.peticion(actor, c);
        let r = self.n.aplicar_en(t, p);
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
    fn dar(&mut self, recurso: Recurso, cantidad: i64) {
        let plaza = self.plaza;
        let r = self.ord("admin", Comando::DarRecursos { asentamiento: plaza, recurso, cantidad });
        assert!(r.aceptada() || r.resultado == Resultado::SinCambios, "{r:?}");
    }
    fn almacen(&self, r: Recurso) -> i64 {
        self.n.economia(self.plaza).unwrap().almacen.cantidad(r)
    }
    /// Una columna de `faccion` en `p`.
    fn columna(&mut self, dueno: &str, faccion: u32, p: Punto) -> u64 {
        let t = self.n.ahora();
        self.n.crear_ejercito(t, dueno, faccion, p, 500, 100_000).unwrap()
    }
    /// Marca un pueblo de cobre en el nodo de la plaza.
    fn marcar(&mut self) -> u64 {
        let (plaza, nodo) = (self.plaza, self.cobre);
        self.ok("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo }).creadas[0]
    }
    fn pueblo(&self, id: u64) -> &asentamiento::pueblos::Pueblo {
        self.n.pueblo(id).expect("el pueblo existe").1
    }
    /// Una columna de Ana en la puerta del pueblo con todo el material de su obra (100 de madera y 12 de oro).
    fn llevar_materiales(&mut self, pueblo: u64) -> u64 {
        let sitio = self.n.posicion_de_pueblo(pueblo).unwrap();
        let col = self.columna("ana", 1, sitio);
        self.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 100_000 });
        self.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 12_000 });
        col
    }
    /// Marca un pueblo, lo levanta con todo el material y espera a que acabe la obra. Devuelve su id.
    fn pueblo_levantado(&mut self) -> u64 {
        let id = self.marcar();
        let col = self.llevar_materiales(id);
        self.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
        let EstadoPueblo::EnObra { completa_en } = self.pueblo(id).estado else { panic!("debía estar en obra") };
        self.n.avanzar_hasta(completa_en + MIN);
        assert!(self.pueblo(id).activo());
        id
    }
}

fn montar(m: &M, semilla: u64, nivel: u32) -> Escenario {
    montar_con(Nucleo::nuevo(arranque(m, semilla)), m, nivel)
}

fn montar_con(n: Nucleo, m: &M, nivel: u32) -> Escenario {
    montar_donde(n, m, nivel, |_| true)
}

/// Como [`montar_con`], con una condición más sobre el sitio de la plaza.
fn montar_donde(n: Nucleo, m: &M, nivel: u32, vale: impl Fn(Punto) -> bool) -> Escenario {
    let mapa = Mapa::de(&m.0);
    let (cobre, sitio) = (0..mapa.nodos.len())
        .filter(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre)
        .find_map(|i| sitio_junto_a(&n, &m.0, mapa.nodos[i].pos, 13_000).filter(|&p| vale(p)).map(|p| (i as u32, p)))
        .expect("hay un nodo de cobre junto a un sitio rico");
    montar_en(n, mapa, nivel, cobre, sitio)
}

/// La plaza madre de Ana en el primer sitio fundable de una rejilla de 40 u que cumple `vale`, ya en el nivel `nivel` y con la zona agrandada como en
/// [`montar_en`], pero sin buscar un nodo de cobre al lado (el sésamo, en la tierra húmeda y baja, casi nunca está junto al cobre): su `cobre` es un
/// nodo cualquiera, que estas pruebas no usan.
fn montar_en_rejilla(n: Nucleo, m: &M, nivel: u32, vale: impl Fn(Punto) -> bool) -> Escenario {
    let (ancho, alto) = m.0.tamano();
    let fundable = |p: Punto| n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde && v.parcelas_en_techo >= 3 && !v.condenada);
    let rejilla = (20_000..alto).step_by(40_000).flat_map(|y| (20_000..ancho).step_by(40_000).map(move |x| Punto::new(x, y)));
    let sitio = rejilla.filter(|&p| vale(p)).find(|&p| fundable(p)).expect("hay un sitio fundable que vale");
    let mapa = Mapa::de(&m.0);
    let cobre = (0..mapa.nodos.len()).find(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre).expect("hay cobre en el mundo") as u32;
    let mut e = montar_en(n, mapa, 1, cobre, sitio);
    if nivel > 1 {
        e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: e.plaza, nivel });
        for _ in 0..9 {
            e.ok("admin", Comando::AgrandarZona { asentamiento: e.plaza });
        }
    }
    e
}

/// La plaza madre de Ana fundada en `sitio`, con el nodo `nodo` como el de su pueblo (ver [`montar`]).
fn montar_en(mut n: Nucleo, mapa: Arc<Mapa>, nivel: u32, cobre: u32, sitio: Punto) -> Escenario {
    let e = n.crear_ejercito(0, "ana", 1, sitio, 500, 100_000).unwrap();
    assert!(n.aplicar_en(0, Peticion::nueva("admin", "c", Comando::DarCaravanaFundacion { ejercito: e }).de_admin()).aceptada());
    let lider = n.ejercito(e).unwrap().columna.lider;
    let r = n.aplicar_en(0, Peticion::nueva("ana", "f", Comando::Fundar { ejercito: e }));
    assert!(r.aceptada(), "{r:?}");
    let plaza = r.creadas[0];
    // La plaza nace sin Gobernador (2026-12-11): la administración le da el Líder, como hacía de oficio el motor.
    let g = n.aplicar_en(0, Peticion::nueva("admin", "g", Comando::AsignarCargoLocal { heroe: lider, asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, designado: lider }).de_admin());
    assert!(g.aceptada(), "{g:?}");
    let mut esc = Escenario { n, plaza, cobre, mapa, cuenta: 0 };
    esc.ok("admin", Comando::AlternarAutoConstruccion { asentamiento: plaza, pausada: true });
    // La puerta de antes del sistema 5 (abierta también a los neutrales, que por defecto ya no entran: Q1, 5E): en estas pruebas los neutrales entran.
    esc.ok("admin", comun::acceso(plaza, true, true, false));
    if nivel > 1 {
        esc.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel });
        // El techo de la zona sube con el nivel: se agranda hasta el del nivel 2 (15 u) para tener nodos con los que elegir.
        for _ in 0..9 {
            esc.ok("admin", Comando::AgrandarZona { asentamiento: plaza });
        }
    }
    assert!(esc.n.en_zona(plaza, esc.mapa.nodos[cobre as usize].pos) || nivel == 1, "el nodo de cobre cae en la zona");
    esc
}

#[test]
fn un_pueblo_hereda_el_acceso_de_su_plaza_madre() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.marcar();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    // Un héroe de cada relación con la Facción 1: la propia, una aliada, una sin relación y una en guerra.
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Alianza) });
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 4, relacion: Some(nucleo::Relacion::Guerra) });
    let mut heroes = vec![];
    for (c, f) in [("pro", 1), ("ali", 2), ("neu", 3), ("ene", 4)] {
        let col = e.columna(c, f, sitio);
        heroes.push(e.n.ejercito(col).unwrap().columna.lider);
    }
    let del_pueblo = |e: &Escenario| heroes.iter().map(|&h| e.n.puede_entrar_en_pueblo(h, pueblo)).collect::<Vec<_>>();
    let de_la_madre = |e: &Escenario| heroes.iter().map(|&h| Some(e.n.puede_entrar_en_plaza(h, plaza))).collect::<Vec<_>>();
    // Por defecto entran todos menos los enemigos, y el pueblo dice lo mismo que su plaza madre.
    assert_eq!(del_pueblo(&e), vec![Some(true), Some(true), Some(true), Some(false)]);
    assert_eq!(del_pueblo(&e), de_la_madre(&e));
    // Lo que el dueño de la plaza decide cambia a la vez a la plaza y a su pueblo.
    e.ok("admin", comun::acceso(plaza, true, false, true));
    assert_eq!(del_pueblo(&e), vec![Some(true), Some(true), Some(false), Some(true)]);
    assert_eq!(del_pueblo(&e), de_la_madre(&e));
    e.ok("admin", comun::acceso(plaza, false, false, false));
    assert_eq!(del_pueblo(&e), vec![Some(true), Some(false), Some(false), Some(false)], "la misma Facción entra siempre");
    assert_eq!(e.n.puede_entrar_en_pueblo(heroes[0], 9_999), None, "un pueblo que no existe no tiene puerta");
}

#[test]
fn el_almacen_local_del_pueblo_cabe_al_menos_el_carro_de_acarreo() {
    let r = Reglas::default().economia;
    // Desde el 2026-11-05 el almacén local es el doble que el carro (1.000 y 500): guarda lo que se extrae mientras el carro va y viene.
    assert!(r.datos.pueblos.capacidad_almacen >= comercio::acarreo::capacidad(&comercio::acarreo::nuevo_carro(0, 0, Default::default(), 0), &r.comercio.flota), "con un almacén menor que el carro, «sale lleno» no se dispararía nunca");
}

// ───────────────────────────── 1. La obra de mapa ─────────────────────────────

#[test]
fn una_obra_de_mapa_se_marca_ocupa_cupo_y_no_pasa_por_la_cola_ni_cuesta_nada_a_la_plaza() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    assert!(e.n.candidatos_de_pueblo(plaza).contains(&(cobre, Tipo::MinaCobre)), "el panel ofrece el nodo de cobre de la zona");
    let (madera, edificios) = (e.almacen(Madera), e.n.economia(plaza).unwrap().edificios.len());
    e.columna("beto", 2, Punto::new(1_000, 1_000));
    assert_eq!(e.rechazada("beto", Comando::MarcarPueblo { asentamiento: plaza, nodo: cobre }), rechazos::NO_AUTORIZADO);

    let id = e.marcar();
    let (madre, p) = e.n.pueblo(id).unwrap();
    assert_eq!((madre, p.tipo, p.nodo(), p.carro), (plaza, Tipo::MinaCobre, Some(cobre), None));
    let EstadoPueblo::Pendiente { requerido, entregado } = &p.estado else { panic!("pendiente de materiales") };
    assert_eq!(requerido, &vec![(Madera, 100_000), (Oro, 12_000)], "su extractor (30) + 50 + el carro (20) y el buey (12 de oro)");
    assert!(entregado.iter().all(|&(_, n)| n == 0));
    let eco = e.n.economia(plaza).unwrap();
    assert_eq!((e.almacen(Madera), eco.edificios.len(), eco.pueblos.len()), (madera, edificios, 1), "no pasa por la cola de la ciudad ni paga del almacén");
    assert!(!e.n.candidatos_de_pueblo(plaza).iter().any(|&(n, _)| n == cobre), "el nodo ya está reclamado");
    let h = hechos(&e.n, "pueblo.marcado");
    assert_eq!((h.len(), dato(&h[0], "pueblo"), dato(&h[0], "nodo")), (1, id as i64, cobre as i64));

    // Un nodo ocupado, uno que no existe y uno fuera de la zona se rechazan.
    assert_eq!(e.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: cobre }), rechazos::PUEBLO_NODO_OCUPADO);
    assert_eq!(e.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: u32::MAX }), rechazos::PUEBLO_NODO_DESCONOCIDO);
    let lejos = (0..e.mapa.nodos.len()).find(|&i| e.mapa.nodos[i].tipo == Tipo::MinaEstano && !e.n.en_zona(plaza, e.mapa.nodos[i].pos)).unwrap() as u32;
    assert_eq!(e.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: lejos }), rechazos::PUEBLO_FUERA_DE_LA_ZONA);
}

#[test]
fn un_nodo_sin_ruta_por_tierra_hasta_la_madre_no_admite_pueblo() {
    let m = con_mundo!();
    let n = Nucleo::nuevo(arranque(m, 7));
    let mapa = Mapa::de(&m.0);
    // Un nodo de pueblo y un sitio fundable a unas unidades sin camino por tierra entre los dos (un río o un barranco de por medio).
    let sin_ruta = |i: usize| {
        let nodo = mapa.nodos[i].pos;
        (13..=23).step_by(2).flat_map(|d| (0..24).map(move |g| (d * 1_000, g))).find_map(|(d, g)| {
            let p = comun::real::hacia(nodo, d as i64, (g * 15) as i32);
            (m.1.ruta(nodo, p, &rutas::Opciones::default()).is_none() && n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none())).then_some(p)
        })
    };
    let (nodo, sitio) = (0..mapa.nodos.len()).filter(|&i| mapa.nodos[i].tipo.es_de_pueblo()).find_map(|i| sin_ruta(i).map(|p| (i as u32, p))).expect("algún nodo sin ruta hasta un sitio fundable");
    let mut e = montar_en(n, mapa, 2, nodo, sitio);
    let plaza = e.plaza;
    assert!(e.n.en_zona(plaza, e.mapa.nodos[nodo as usize].pos), "el nodo cae en la zona");
    let rastro = e.n.hash_estado();
    assert_eq!(e.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo }), rechazos::PUEBLO_SIN_RUTA, "su carro no podría acarrear nunca");
    assert_eq!(e.n.hash_estado(), rastro, "el rechazo no deja rastro");
    assert!(e.n.pueblos_de(plaza).is_empty());
}

#[test]
fn vale_desde_el_nivel_1_y_respeta_el_cupo_que_libera_destruirlo_a_mano() {
    let m = con_mundo!();
    // Desde el 2026-10-31 un extractor se funda ya con la madre de nivel 1 (antes pedía el 2); desde el 2026-11-01 el nivel 1 tiene dos huecos.
    let mut uno = montar(m, 7, 1);
    let (plaza, cobre) = (uno.plaza, uno.cobre);
    uno.ok("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: cobre });
    // Revisión del 2026-11-29 (hallazgo 38): antes, con `if let`, la aserción del cupo podía no ejecutarse nunca.
    // Con el extractor y la aldea, el cupo del nivel 1 está lleno: otro nodo que el panel ofrecía antes de la aldea se rechaza por el cupo.
    let punto = uno.n.sitio_de_aldea(plaza, Cultivo::Trigo).expect("hay sitio para la aldea");
    let otro = uno.n.candidatos_de_pueblo(plaza).first().map(|c| c.0).expect("la zona ofrece otro nodo");
    uno.ok("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Trigo });
    assert_eq!(uno.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: otro }), rechazos::PUEBLO_SIN_CUPO, "en el nivel 1 caben dos pueblos, la aldea incluida");

    // Una plaza con al menos otros dos nodos de pueblo a 12 u (la zona de nivel 2 llega a 15): con el relieve de 2026-10-30 no todos los sitios los tienen.
    let mapa = Mapa::de(&m.0);
    let con_nodos = |p: Punto| mapa.nodos.iter().filter(|x| x.tipo.es_de_pueblo() && x.tipo != Tipo::MinaHierro && x.pos.dist(p) >= 12_000 && x.pos.dist(p) <= 24_000).count() >= 3;
    let mut e = montar_donde(Nucleo::nuevo(arranque(m, 7)), m, 2, con_nodos);
    let plaza = e.plaza;
    let primero = e.marcar();
    // Tres pueblos en el nivel 2, la aldea agrícola incluida: el segundo, de lo que ofrezca el panel; con la aldea, el cuarto se rechaza aunque haya candidatos.
    let candidatos = e.n.candidatos_de_pueblo(plaza);
    assert!(candidatos.len() >= 2, "la zona de nivel 2 ofrece nodos para otros dos pueblos: {candidatos:?}");
    assert!(candidatos.iter().all(|c| c.1 != Tipo::MinaHierro), "el hierro pide una tecnología que la Facción no tiene: no es candidato");
    let segundo = e.ok("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: candidatos[0].0 }).creadas[0];
    comun::levantar_aldea(&mut e.n, "ana", plaza).expect("la aldea ocupa el tercer hueco");
    assert_eq!(e.rechazada("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: candidatos[1].0 }), rechazos::PUEBLO_SIN_CUPO);
    // Destruirlo a mano (aunque esté pendiente) libera el cupo y el nodo, y no devuelve nada.
    assert_eq!(e.rechazada("beto", Comando::DestruirPueblo { pueblo: primero }), rechazos::NO_AUTORIZADO);
    e.ok("ana", Comando::DestruirPueblo { pueblo: primero });
    assert!(e.n.pueblo(primero).is_none() && e.n.pueblo(segundo).is_some());
    assert_eq!(e.rechazada("ana", Comando::DestruirPueblo { pueblo: primero }), rechazos::PUEBLO_DESCONOCIDO);
    assert_eq!(hechos(&e.n, "pueblo.destruido").len(), 1);
    e.ok("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: candidatos[1].0 });
    assert_eq!(e.n.pueblos_de(plaza).len(), 3);
}

#[test]
fn los_minerales_y_la_cantera_ya_no_se_construyen_dentro_de_la_ciudad() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    e.dar(Madera, 300_000);
    // Desde el 2026-11-01, tampoco la primera Cantera: la piedra sale de un pueblo extractor, que se funda desde el nivel 1.
    for tipo in [Tipo::Cantera, Tipo::MinaCobre, Tipo::MinaEstano, Tipo::Mina] {
        assert_eq!(e.rechazada("ana", Comando::AnadirEdificio { asentamiento: plaza, tipo }), rechazos::OBRA_SOLO_POR_PUEBLO, "{tipo:?}");
    }
}

// ───────────────────────────── 2. Los materiales y la obra ─────────────────────────────

#[test]
fn los_materiales_se_entregan_en_el_sitio_con_una_columna_de_la_faccion_y_con_todo_entregado_arranca_la_obra() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.marcar();
    let sitio = e.n.posicion_de_pueblo(id).unwrap();
    let col = e.columna("ana", 1, sitio);
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 58_000 }); // con los 2 que entregan abajo carla y ana, 60
    // La puerta, la Facción y el propietario de la columna se comprueban.
    let lejos = e.columna("ana", 1, Punto::new(sitio.x + 20_000, sitio.y));
    e.ok("admin", Comando::DarSuministro { ejercito: lejos, recurso: Madera, cantidad: 10_000 });
    assert_eq!(e.rechazada("ana", Comando::EntregarMateriales { ejercito: lejos, pueblo: id }), rechazos::PUEBLO_FUERA_DE_LA_PUERTA);
    let ajena = e.columna("beto", 2, sitio);
    e.ok("admin", Comando::DarSuministro { ejercito: ajena, recurso: Madera, cantidad: 10_000 });
    assert_eq!(e.rechazada("beto", Comando::EntregarMateriales { ejercito: ajena, pueblo: id }), rechazos::PUEBLO_FACCION_AJENA);
    assert_eq!(e.rechazada("beto", Comando::EntregarMateriales { ejercito: col, pueblo: id }), rechazos::NO_AUTORIZADO);
    let vacia = e.columna("ana", 1, sitio);
    assert_eq!(e.rechazada("ana", Comando::EntregarMateriales { ejercito: vacia, pueblo: id }), rechazos::PUEBLO_NADA_QUE_ENTREGAR);
    // Entregan los ciudadanos de la Facción (Doc 4.2.2), sean o no el Líder: carla va en una columna de ana y entrega lo de ella;
    // al dejar de ser ciudadana (la columna conserva la bandera de su Líder) ya no.
    let de_ana = e.columna("ana", 1, sitio);
    e.ok("admin", Comando::DarSuministro { ejercito: de_ana, recurso: Madera, cantidad: 1_000 });
    let carla = e.ok("carla", Comando::CrearHeroe { cuenta: "carla".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: carla, faccion: Some(1) });
    e.ok("admin", Comando::ColocarHeroe { heroe: carla, ubicacion: Ubicacion::Columna(de_ana) });
    e.ok("carla", Comando::EntregarMateriales { ejercito: de_ana, pueblo: id });
    e.ok("admin", Comando::DarSuministro { ejercito: de_ana, recurso: Madera, cantidad: 1_000 });
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: carla, faccion: None });
    assert_eq!(e.n.ejercito(de_ana).unwrap().columna.faccion, Some(1));
    assert_eq!(e.rechazada("carla", Comando::EntregarMateriales { ejercito: de_ana, pueblo: id }), rechazos::PUEBLO_FACCION_AJENA);
    e.ok("ana", Comando::EntregarMateriales { ejercito: de_ana, pueblo: id });
    assert_eq!(e.pueblo(id).falta(), vec![(Madera, 98_000), (Oro, 12_000)]);

    // Una entrega parcial no arranca nada: se anota lo entregado y el carro de la columna queda vacío.
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    assert_eq!(e.pueblo(id).falta(), vec![(Madera, 40_000), (Oro, 12_000)]);
    assert!(e.n.suministro(col).is_empty());
    // Se completa con una segunda columna; lo que sobra se queda en el carro.
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 50_000 });
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Oro, cantidad: 12_000 });
    let t = e.n.ahora();
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    assert_eq!(e.n.suministro(col)[&Madera], 10_000);
    assert_eq!(e.pueblo(id).estado, EstadoPueblo::EnObra { completa_en: t + 20 * MIN }, "la obra de una mina de cobre dura 20 min");
    assert_eq!(e.rechazada("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id }), rechazos::PUEBLO_NO_ESTA_PENDIENTE);
    assert_eq!((hechos(&e.n, "pueblo.materiales_entregados").len(), hechos(&e.n, "pueblo.obra_iniciada").len()), (4, 1));
    // Mientras se levanta no extrae ni tiene carro; acaba en el primer paso de minuto de la plaza que alcanza su hora (precisión de un minuto).
    e.n.avanzar_hasta(t + 20 * MIN - 1);
    assert!(!e.pueblo(id).activo());
    e.n.avanzar_hasta(t + 20 * MIN + MIN);
    let fin = hechos(&e.n, "pueblo.completado");
    assert_eq!(fin.len(), 1);
    assert!(fin[0].0 >= t + 20 * MIN && fin[0].0 < t + 20 * MIN + MIN, "acaba dentro del minuto de su hora");
    // Nace su carro de acarreo, parado en el pueblo, de la flota de la madre pero sin contar contra sus cupos.
    let carro = e.pueblo(id).carro.expect("nace con su carro");
    let c = e.n.caravana(carro).unwrap();
    assert_eq!((c.tipo, c.estado, c.origen as u64, c.posicion), (TipoCaravana::Acarreo, EstadoCaravana::Disponible, e.plaza, sitio));
    let flota = &e.n.estado().comercio.flota;
    assert_eq!((comercio::caravana::caravanas_comerciales_de(flota, e.plaza as u32), comercio::caravana::carros_en_uso(flota, e.plaza as u32)), (0, 0), "el carro de acarreo no cuenta contra los cupos del Mercado");
}

#[test]
fn una_caravana_adjunta_tambien_lleva_materiales() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    // Un Mercado para tener caravanas; la gracia de mantenimiento de un día cubre las 9 h de obra.
    e.dar(Madera, 350_000);
    e.ok("ana", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    e.dar(Madera, 350_000);
    e.dar(Oro, 100_000);
    let car = e.ok("ana", Comando::CrearCaravana { asentamiento: plaza }).creadas[0];
    e.ok("ana", Comando::AnadirCarro { caravana: car, tipo: comercio::caravana::TipoCarro::Basico });
    e.ok("ana", Comando::AnadirAnimal { caravana: car, carro: 0, animal: comercio::caravana::Animal::Buey });
    e.ok("ana", Comando::TerminarCaravana { caravana: car });
    e.ok("ana", Comando::ReservarCaravana { caravana: car, reservada: true });
    // La columna la engancha y la carga del almacén a la puerta de la plaza.
    let pos = e.n.estado().asentamientos[&plaza].posicion;
    let col = e.columna("ana", 1, Punto::new(pos.x + 1_000, pos.y));
    e.ok("ana", Comando::AdjuntarCaravana { caravana: car, ejercito: col });
    e.ok("ana", Comando::CargarCaravana { ejercito: col, caravana: car, asentamiento: plaza, recurso: Madera, cantidad: 100_000 });
    e.ok("ana", Comando::CargarCaravana { ejercito: col, caravana: car, asentamiento: plaza, recurso: Oro, cantidad: 12_000 });
    // Marca el pueblo; la columna marcha a su puerta y entrega lo que lleva en la caravana (su carro está vacío).
    let id = e.marcar();
    let sitio = e.n.posicion_de_pueblo(id).unwrap();
    e.ok("ana", Comando::MarcharA { ejercito: col, destino: sitio });
    let fin = e.n.estado().ejercitos[&col].plan.fin().expect("marcha");
    e.n.avanzar_hasta(fin);
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    assert!(matches!(e.pueblo(id).estado, EstadoPueblo::EnObra { .. }), "la caravana adjunta puso los 100 de madera y los 12 de oro");
    assert!(e.n.caravana(car).unwrap().contenido.is_empty());
}

// ───────────────────────────── 3. Extraer, llenar y acarrear ─────────────────────────────

#[test]
fn el_pueblo_extrae_contra_su_almacen_y_el_carro_sale_a_la_espera_vuelca_en_la_madre_y_vuelve_vacio() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    let id = e.pueblo_levantado();
    let activo_desde = hechos(&e.n, "pueblo.completado")[0].0;
    let carro = e.pueblo(id).carro.unwrap();
    // Extrae contra el almacén local (no el de la plaza): 10 por minuto (desde el 2026-11-09; antes 5), también el minuto en que se completó.
    e.n.avanzar_hasta(activo_desde + 10 * MIN);
    assert_eq!(e.pueblo(id).almacen.cantidad(Cobre), 110_000);
    assert_eq!(e.almacen(Cobre), 0, "no entra en el almacén de la madre hasta que lo traiga el carro");
    // El logro `extraido.cobre` (6B) cuenta en origen lo que sale del nodo (D17): lo del pueblo, al extraerlo.
    let extraido = |e: &Escenario| e.n.tecnologia().contador(tecnologia::Contador::ExtraidoCobre);
    assert_eq!(extraido(&e), 110);
    // Hasta llenarse: el nodo se agota y espera a regenerarse sin que el pueblo se mude.
    let mut t = activo_desde + 10 * MIN;
    while hechos(&e.n, "acarreo.vuelve").is_empty() {
        t += 10 * MIN;
        assert!(t < activo_desde + 12 * HORA, "el carro debería haber vuelto");
        e.n.avanzar_hasta(t);
        assert!(e.pueblo(id).almacen.cantidad(Cobre) <= 1_000_000, "no pasa de su almacén (1.000)");
    }
    assert_eq!(e.pueblo(id).nodo(), Some(cobre));
    let sale = hechos(&e.n, "acarreo.sale");
    let (sale_en, carga) = (sale[0].0, dato(&sale[0], "carga"));
    // Con lo poco que da el nodo no llena el carro: sale a los 30 minutos de estar disponible (ACARREO.esperaMinutos) con lo que haya.
    assert_eq!(sale_en - activo_desde, 30 * MIN);
    assert!(0 < carga && carga < 500_000, "{carga}");
    assert!(hechos(&e.n, "pueblo.almacen_lleno").iter().all(|h| h.0 > sale_en), "sale antes de que se llene el almacén local");
    // El viaje es el de una caravana: plan por el mapa real a 24 u/min (el buey) hasta la plaza madre, sin la ventaja del camino aunque su ruta
    // ya esté en la red (decisión del autor del 2026-10-29: con ella iba al doble).
    let llega = hechos(&e.n, "acarreo.llega");
    let (llega_en, ingresado, perdido) = (llega[0].0, dato(&llega[0], "carga"), dato(&llega[0], "perdido"));
    let sitio = e.n.posicion_de_pueblo(id).unwrap();
    let pos_plaza = e.n.estado().asentamientos[&plaza].posicion;
    // Del borde del pueblo al de su plaza (bloque E, 2026-11-23): el camino de centro a centro sin lo que va dentro de cada uno.
    let camino = m.1.ruta(sitio, pos_plaza, &rutas::Opciones::default()).unwrap().hasta_el_contorno(pos_plaza, e.n.radio_en(pos_plaza));
    let al_reves = rutas::Camino { puntos: camino.puntos.iter().rev().copied().collect(), costes: camino.costes.iter().rev().copied().collect(), ..camino.clone() };
    let camino = al_reves.hasta_el_contorno(sitio, e.n.radio_en(sitio));
    let esperado = (camino.coste_total() as i128 * m.1.espaciado() as i128 * 60 / 24_000) as i64;
    assert!(e.n.red_de_caminos().ruta(plaza as u32, id as u32).is_some(), "su ruta está en la red de caminos");
    assert!((llega_en - sale_en - esperado).abs() < 1_000, "tarda lo que su ruta a 24 u/min: {} frente a {}", llega_en - sale_en, esperado);
    // El almacén de la madre admite 800 de cada recurso (desde el 2026-11-05): cabe todo.
    assert_eq!((ingresado, perdido), (carga, 0));
    // Lo que el carro vuelca en la madre no se cuenta otra vez: el contador es lo que salió del nodo, en los carros y en el almacén del pueblo.
    // Los carros llevan también el cobre arsenical (1 por cada 30 de cobre); lo que sobra del cobre extraído es solo eso.
    let salido: i64 = hechos(&e.n, "acarreo.sale").iter().map(|h| dato(h, "carga")).sum::<i64>() + e.pueblo(id).almacen.cantidad(Cobre);
    let raro = salido - extraido(&e) as i64 * 1_000;
    assert!(0 < raro && raro <= extraido(&e) as i64 * 1_000 / 30, "cobre arsenical en los carros: {raro}");
    // La ventana de la solvencia guarda lo que traía el carro, también lo que no cupo (2026-11-01), en la hora de la llegada.
    let eco = e.n.economia(plaza).unwrap();
    assert_eq!(eco.ingresos_acarreo.iter().map(|i| (i.recurso, i.hora)).collect::<Vec<_>>(), vec![(Cobre, llega_en / HORA), (CobreArsenical, llega_en / HORA)]);
    assert_eq!(eco.ingresos_acarreo.iter().map(|i| i.cantidad).sum::<i64>(), carga);
    let vuelve = hechos(&e.n, "acarreo.vuelve");
    // Dentro de la madre descarga 2 min (un carro a `tiempoDescarga`, nunca menos de `paradaMinimaMinutos`) y vuelve vacío por la misma ruta, en el mismo tiempo.
    assert_eq!((dato(&vuelve[0], "caravana"), vuelve[0].0 - llega_en), (carro as i64, llega_en - sale_en + 2 * MIN), "descarga 2 min y vuelve en lo que tardó");
    let c = e.n.caravana(carro).unwrap();
    assert_eq!((c.tipo, c.estado), (TipoCaravana::Acarreo, EstadoCaravana::Disponible));
    assert!((c.posicion.dist(sitio) - e.n.radio_en(sitio)).abs() <= 2, "vuelve al borde de su pueblo, donde entra");
    assert!(e.n.caravana(carro).unwrap().contenido.is_empty());
    // Con el carro en casa y el almacén vacío, todo vuelve a empezar; mientras tanto, el almacén de la madre guarda lo que entró.
    assert!(e.almacen(Cobre) + e.almacen(CobreArsenical) >= carga || hechos(&e.n, "acarreo.sale").len() > 1);
}

#[test]
fn con_el_almacen_de_la_madre_lleno_el_acarreo_se_pierde_pero_cuenta_para_la_solvencia() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    e.dar(Cobre, 800_000);
    e.dar(CobreArsenical, 800_000);
    assert_eq!(e.almacen(Cobre), 800_000, "el almacén de la madre admite 800 de cada recurso (desde el 2026-11-05) y queda lleno");
    let id = e.pueblo_levantado();
    let activo_desde = hechos(&e.n, "pueblo.completado")[0].0;
    let mut t = activo_desde;
    while hechos(&e.n, "acarreo.llega").is_empty() {
        t += 10 * MIN;
        assert!(t < activo_desde + 12 * HORA, "el carro debería haber llegado");
        e.n.avanzar_hasta(t);
    }
    let llega = &hechos(&e.n, "acarreo.llega")[0];
    let perdido = dato(llega, "perdido");
    assert_eq!((dato(llega, "carga"), perdido > 0), (0, true), "todo se pierde contra un almacén lleno");
    // Lo que trae el carro cuenta para la solvencia aunque no quepa (decisión del autor del 2026-11-01; antes, solo lo que cupo).
    let traido: i64 = e.n.economia(plaza).unwrap().ingresos_acarreo.iter().map(|i| i.cantidad).sum();
    assert_eq!(traido, perdido, "la plaza con el almacén lleno sigue siendo solvente con su pueblo");
    assert!(e.pueblo(id).carro.is_some());
}

#[test]
fn en_tomada_el_carro_no_sale_ni_se_repone_y_sin_tomar_sale_de_inmediato() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, id) = (e.plaza, e.pueblo_levantado());
    let carro = e.pueblo(id).carro.unwrap();
    let ahora = e.n.ahora();
    // El almacén del pueblo con carga de sobra para llenar el carro: sin tomar sale en el primer minuto.
    let con_carga = |s: &mut nucleo::Estado, tomada: bool| {
        let eco = &mut s.asentamientos.get_mut(&plaza).unwrap().economia;
        eco.pueblos[0].almacen.poner(Cobre, 1_000_000);
        if tomada {
            eco.tomada = Some(asentamiento::asentamiento::Tomada { desde: ahora, suelo_poblacion: 0, nivel_reservado: eco.nivel_actual() });
        }
    };
    let (mut libre, _dl) = comun::mercenarios::retocado(m, &e.n, |s| con_carga(s, false));
    let v = libre.version();
    libre.avanzar_hasta(ahora + 2 * MIN);
    assert!(libre.cambios_desde(v).unwrap().flat_map(|c| c.eventos.iter()).any(|x| x.codigo == "acarreo.sale"), "el control: sin tomar, sale");
    let (mut tomada, _dt) = comun::mercenarios::retocado(m, &e.n, |s| con_carga(s, true));
    let v = tomada.version();
    tomada.avanzar_hasta(ahora + 2 * HORA);
    assert!(!tomada.cambios_desde(v).unwrap().flat_map(|c| c.eventos.iter()).any(|x| x.codigo == "acarreo.sale"), "tomada, no sale");
    assert_eq!(tomada.pueblo(id).unwrap().1.carro, Some(carro));
    // Ni repone el carro perdido.
    let t = tomada.ahora();
    assert!(tomada.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
    tomada.avanzar_hasta(t + 2 * MIN);
    assert_eq!(tomada.pueblo(id).unwrap().1.carro, None, "tomada, no repone carros");
}

#[test]
fn con_poco_en_el_almacen_el_carro_no_sale_antes_de_30_minutos_y_el_que_se_repone_cuenta_desde_que_esta_en_casa() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.pueblo_levantado();
    let desde = hechos(&e.n, "pueblo.completado")[0].0;
    let carro = e.pueblo(id).carro.unwrap();
    assert_eq!(e.n.caravana(carro).unwrap().ultima_salida, desde, "el carro nuevo cuenta desde que está disponible");
    e.n.avanzar_hasta(desde + 30 * MIN - 1);
    assert!(e.pueblo(id).almacen.cantidad(Cobre) > 0 && hechos(&e.n, "acarreo.sale").is_empty(), "con algo pero sin llenar no sale antes");
    e.n.avanzar_hasta(desde + 30 * MIN);
    let sale = hechos(&e.n, "acarreo.sale");
    assert_eq!((sale.len(), sale[0].0), (1, desde + 30 * MIN));
    assert_eq!(e.n.caravana(carro).unwrap().ultima_salida, desde + 30 * MIN, "cada salida reinicia la cuenta");
    // La foto guarda el instante.
    let vuelta = nucleo::Estado::deserializar(&e.n.estado().serializar(), &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.comercio.flota, e.n.estado().comercio.flota);
    // El carro repuesto empieza su cuenta al reponerse.
    let t = e.n.ahora();
    assert!(e.n.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
    e.avanzar(MIN);
    let nuevo = e.pueblo(id).carro.expect("repuesto");
    assert_eq!(e.n.caravana(nuevo).unwrap().ultima_salida, t + MIN, "desde el minuto en que la madre lo repuso");
}

#[test]
fn si_la_espera_vence_con_el_carro_fuera_sale_al_volver_y_nunca_sale_vacio() {
    let m = con_mundo!();
    let mut a = arranque(m, 7);
    // Con una espera de 1 minuto vence siempre durante el viaje (la descarga en la madre ya dura 2).
    std::sync::Arc::make_mut(&mut a.reglas.economia.comercio).flota.espera_acarreo = MIN;
    let mut e = montar_con(Nucleo::nuevo(a), m, 2);
    let id = e.pueblo_levantado();
    e.avanzar(3 * HORA);
    let (sale, vuelve) = (hechos(&e.n, "acarreo.sale"), hechos(&e.n, "acarreo.vuelve"));
    assert!(vuelve.len() >= 2 && sale.len() > vuelve.len() - 1, "{} salidas, {} vueltas", sale.len(), vuelve.len());
    assert_eq!(sale[1].0, vuelve[0].0, "la espera venció fuera: sale en cuanto vuelve");
    assert!(sale.iter().all(|h| dato(h, "carga") > 0), "nunca sale vacío");
    assert!(e.pueblo(id).carro.is_some());
}

#[test]
fn con_el_nodo_agotado_el_pueblo_espera_a_que_se_regenere_y_no_se_muda() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let cobre = e.cobre;
    let id = e.pueblo_levantado();
    let desde = hechos(&e.n, "pueblo.completado")[0].0;
    let inicial = e.mapa.nodos[cobre as usize].inicial;
    // Hasta agotar el nodo extrae 10 por minuto; el stock del nodo es lo que hay (101-299 unidades): se agota antes de llenar el almacén.
    let minutos_en_agotar = inicial / 10_000;
    e.n.avanzar_hasta(desde + minutos_en_agotar * MIN + MIN);
    assert_eq!(e.pueblo(id).almacen.cantidad(Cobre), inicial, "sacó todo el nodo");
    assert_eq!(e.n.estado().yacimientos[&cobre].stock, 0);
    // Espera los 10 minutos del cooldown (el nodo sigue siendo el suyo)...
    e.n.avanzar_hasta(desde + minutos_en_agotar * MIN + 5 * MIN);
    assert_eq!(e.pueblo(id).almacen.cantidad(Cobre), inicial, "agotado, espera");
    // ...y vuelve a extraer cuando se regenera.
    e.n.avanzar_hasta(desde + minutos_en_agotar * MIN + 12 * MIN);
    assert!(e.pueblo(id).almacen.cantidad(Cobre) > inicial, "regeneró y siguió");
    assert_eq!(e.pueblo(id).nodo(), Some(cobre));
}

/// Pierde el carro del pueblo una y otra vez (cada reposición automática cuesta 20 de madera a la madre, que no produce) hasta que la madre ya no
/// puede pagar otro: el pueblo queda sin carro.
fn perder_el_carro_hasta_que_no_se_repone(e: &mut Escenario, pueblo: u64) {
    for _ in 0..10 {
        let Some(carro) = e.pueblo(pueblo).carro else { return };
        let t = e.n.ahora();
        assert!(e.n.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
        e.avanzar(MIN);
    }
    panic!("la madre no deja de reponer el carro");
}

#[test]
fn el_carro_basico_se_mejora_a_reforzado_con_carpinteria_pagando_entero_y_al_perderlo_vuelve_basico() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.pueblo_levantado();
    let plaza = e.plaza;
    let mejorar = Comando::MejorarCarro { pueblo: id };
    let capacidad = |e: &Escenario, id: u64| comercio::acarreo::capacidad(e.n.caravana(e.pueblo(id).carro.unwrap()).unwrap(), &e.n.estado().reglas.economia.comercio.flota);
    assert_eq!(capacidad(&e, id), 500_000);
    // Sin Carpintería en la madre y sin mandar en ella, no.
    assert_eq!(e.rechazada("ana", mejorar.clone()), rechazos::PUEBLO_SIN_CARPINTERIA);
    assert_eq!(e.rechazada("beto", mejorar.clone()), rechazos::NO_AUTORIZADO);
    // Con el carro de viaje (a los 30 minutos sale con lo extraído), tampoco.
    let desde = hechos(&e.n, "pueblo.completado")[0].0;
    e.n.avanzar_hasta(desde + 30 * MIN);
    assert_ne!(e.n.caravana(e.pueblo(id).carro.unwrap()).unwrap().estado, EstadoCaravana::Disponible);
    assert_eq!(e.rechazada("ana", mejorar.clone()), rechazos::PUEBLO_CARRO_DE_VIAJE);
    // Se levanta la Carpintería y se espera a pillar el carro en casa.
    for r in asentamiento::recurso::TODOS {
        e.dar(r, 5_000_000);
    }
    e.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Carpinteria });
    for _ in 0..24 * 60 {
        let en_casa = e.n.caravana(e.pueblo(id).carro.unwrap()).unwrap().estado == EstadoCaravana::Disponible;
        if en_casa && e.n.economia(plaza).unwrap().edificios.activos(Tipo::Carpinteria) > 0 {
            break;
        }
        e.avanzar(MIN);
    }
    // Se paga entero el carro reforzado (40 de madera) y ya es reforzado, de 800, con su buey.
    let madera = e.almacen(Madera);
    e.ok("ana", mejorar.clone());
    assert_eq!(madera - e.almacen(Madera), 40_000);
    assert_eq!(capacidad(&e, id), 800_000);
    assert_eq!(e.rechazada("ana", mejorar.clone()), rechazos::PUEBLO_CARRO_YA_REFORZADO);
    // Si se pierde, la madre lo repone básico y se puede mejorar otra vez.
    let carro = e.pueblo(id).carro.unwrap();
    let t = e.n.ahora();
    assert!(e.n.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
    assert_eq!(e.rechazada("ana", mejorar.clone()), rechazos::PUEBLO_SIN_CARRO);
    e.avanzar(MIN);
    assert_eq!(capacidad(&e, id), 500_000);
    e.ok("ana", mejorar);
    assert_eq!(capacidad(&e, id), 800_000);
}

#[test]
fn sin_carro_el_pueblo_acumula_hasta_llenar_el_almacen_y_para_hasta_que_se_repone() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    let id = e.pueblo_levantado();
    let carro = e.pueblo(id).carro.unwrap();
    // Un ataque destruye el carro (el hook del sistema militar) con el pueblo recién levantado.
    let t = e.n.ahora();
    assert!(e.n.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
    assert!(e.n.caravana(carro).is_none() && e.pueblo(id).carro.is_none());
    // Reponer a mano cuesta el carro y el buey (20 de madera y 12 de oro) de la madre, solo si el pueblo no tiene ninguno y solo a quien manda.
    assert_eq!(e.rechazada("beto", Comando::ReponerCarro { pueblo: id }), rechazos::NO_AUTORIZADO);
    let (madera, oro) = (e.almacen(Madera), e.almacen(Oro));
    e.ok("ana", Comando::ReponerCarro { pueblo: id });
    assert_eq!((madera - e.almacen(Madera), oro - e.almacen(Oro)), (20_000, 12_000));
    let nuevo = e.pueblo(id).carro.expect("tiene carro otra vez");
    assert_ne!(nuevo, carro);
    assert_eq!(e.rechazada("ana", Comando::ReponerCarro { pueblo: id }), rechazos::PUEBLO_YA_TIENE_CARRO);
    // Sin la orden, la madre lo repone sola en su siguiente paso de minuto, mientras pueda pagarlo (2026-10-27).
    let t = e.n.ahora();
    e.n.aplicar_perdida_de_carros(t, nuevo, &[0]).unwrap();
    e.avanzar(MIN);
    let solo = e.pueblo(id).carro.expect("repuesto solo");
    assert_eq!((e.almacen(Madera), hechos(&e.n, "acarreo.carro_repuesto").len()), (madera - 40_000, 2));
    assert_ne!(solo, nuevo);
    // Con 10 de madera ya no puede: sin carro no sale nada, acumula, se llena una sola vez y la extracción para (el nodo no se gasta de más).
    perder_el_carro_hasta_que_no_se_repone(&mut e, id);
    assert!(e.almacen(Madera) < 20_000);
    e.avanzar(8 * HORA);
    assert!(e.pueblo(id).carro.is_none());
    assert_eq!(e.pueblo(id).almacen.cantidad(Cobre), 1_000_000, "el almacén local, 1.000 desde el 2026-11-05");
    assert!(e.pueblo(id).lleno);
    assert_eq!((hechos(&e.n, "pueblo.almacen_lleno").len(), hechos(&e.n, "acarreo.sale").len()), (1, 0));
    let stock_nodo = e.n.estado().yacimientos.get(&cobre).map(|s| s.stock);
    e.avanzar(30 * MIN);
    assert_eq!(e.n.estado().yacimientos.get(&cobre).map(|s| s.stock), stock_nodo, "lleno, no gasta el yacimiento");
    // En cuanto tiene la madera, lo repone en el siguiente paso de minuto y el carro sale al instante con el almacén lleno.
    e.dar(Madera, 20_000);
    e.avanzar(MIN);
    let ultimo = e.pueblo(id).carro.expect("repuesto en cuanto pudo");
    assert_eq!(e.n.caravana(ultimo).unwrap().estado, EstadoCaravana::EnTransito);
    assert_eq!((e.pueblo(id).almacen.cantidad(Cobre), e.n.caravana(ultimo).unwrap().contenido[&Cobre]), (500_000, 500_000), "el carro se lleva 500 y quedan otros 500");
    // Un pueblo aún sin levantar no tiene carro que reponer.
    let otro = e.n.candidatos_de_pueblo(plaza).into_iter().find(|c| c.1 == Tipo::Cantera).unwrap().0;
    let pendiente = e.ok("ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: otro }).creadas[0];
    assert_eq!(e.rechazada("ana", Comando::ReponerCarro { pueblo: pendiente }), rechazos::PUEBLO_NO_ESTA_ACTIVO);
}

#[test]
fn el_pueblo_paga_mantenimiento_a_la_madre_y_no_deja_eventos_recurrentes_por_pueblo_ocioso() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, datos) = (e.plaza, Reglas::default().economia.datos);
    let sin_pueblos = e.n.economia(plaza).unwrap().coste_mantenimiento(&datos, 0);
    let id = e.marcar();
    assert_eq!(e.n.economia(plaza).unwrap().coste_mantenimiento(&datos, 0), sin_pueblos, "pendiente o en obra, aún no cuenta");
    let col = e.llevar_materiales(id);
    let en_cola_base = e.n.eventos_en_cola(); // el paso de minuto de la plaza y los umbrales de víveres de la columna
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(id).estado else { panic!("en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    assert!(e.n.economia(plaza).unwrap().coste_mantenimiento(&datos, 0)[0].1 > sin_pueblos[0].1, "activo, cuenta como un edificio más de la madre");
    // Sin carro y con el almacén lleno el pueblo no programa nada: solo quedan el paso de minuto de la plaza y lo que ya había.
    perder_el_carro_hasta_que_no_se_repone(&mut e, id);
    e.avanzar(8 * HORA);
    assert!(e.pueblo(id).lleno);
    assert_eq!(e.n.eventos_en_cola(), en_cola_base, "ni el pueblo ocioso ni el carro ausente tienen eventos propios");
}

#[test]
fn la_planta_del_pueblo_es_una_funcion_de_su_id_y_no_se_guarda() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.pueblo_levantado();
    let hash = e.n.hash_estado();
    let planta = e.n.planta_de_pueblo(id).expect("la planta del pueblo");
    assert_eq!(planta, e.n.planta_de_pueblo(id).unwrap());
    assert_eq!(planta.piezas[0].tipo, Tipo::MinaCobre, "la mina es el ancla");
    assert!(planta.piezas.iter().any(|p| p.tipo == Tipo::Almacen) && planta.piezas.iter().any(|p| p.tipo == Tipo::Corral));
    assert_eq!(e.n.hash_estado(), hash, "es presentación: no toca el estado");
    assert!(e.n.planta_de_pueblo(u64::MAX).is_none());
    // La guarnición de serie la pone el sistema militar; su dato (30 mineros, uno cada 12 min) está en las reglas.
    let p = Reglas::default().economia.datos.pueblos.clone();
    assert_eq!((p.mineros, p.minutos_por_minero), (30, 12));
}

// ───────────────────────────── 4. Destruirlo, la ruina y la conquista de la madre ─────────────────────────────

/// Avanza de minuto en minuto hasta que el carro del pueblo esté en camino a la madre.
fn hasta_que_el_carro_vaya_cargado(e: &mut Escenario, pueblo: u64) -> u64 {
    let carro = e.pueblo(pueblo).carro.unwrap();
    let limite = e.n.ahora() + 12 * HORA;
    while e.n.caravana(carro).unwrap().estado != EstadoCaravana::EnTransito {
        e.avanzar(MIN);
        assert!(e.n.ahora() < limite, "el carro debería haber salido");
    }
    carro
}

/// Orden_Publico §7.1: valen todas las caravanas, también el carro de acarreo de un pueblo. Un fundacional de la madre (sin su espera de 24 h) cruza el camino del carro dentro de la
/// zona y le roba el 15 % de cada recurso (la técnica de `combate.rs`: se pone a mano en un punto del camino y se agenda el cruce); el carro sigue y queda protegido.
#[test]
fn el_carro_de_acarreo_de_un_pueblo_tambien_es_saqueado() {
    let m = con_mundo!();
    // Sin la espera de 24 h del fundacional: en un día sin cuidar la plaza se arruina.
    let mut arr = arranque(m, 7);
    Arc::make_mut(&mut arr.reglas.economia.datos).orden.saqueo.fundacional_inactivo = 0;
    let mut e = montar_con(Nucleo::nuevo(arr), m, 2);
    let (plaza, pueblo) = (e.plaza, e.pueblo_levantado());
    let carro = hasta_que_el_carro_vaya_cargado(&mut e, pueblo);
    let antes = e.n.caravana(carro).unwrap().contenido.clone();
    assert!(!antes.is_empty() && e.n.caravana(carro).unwrap().tipo == comercio::caravana::TipoCaravana::Acarreo);
    let plan = e.n.caravana(carro).unwrap().plan.clone().unwrap();
    let t = e.n.ahora() + 30_000;
    let donde = plan.posicion_en(t).expect("el carro sigue en camino");
    let id = e.n.campamentos_de_bandidos().find(|c| c.origen == nucleo::OrigenBandidos::Fundacional(plaza)).expect("la plaza fundó con campamentos").id;
    let (n, _dir) = comun::mercenarios::retocado(m, &e.n, |s| {
        s.combate.bandidos.get_mut(&id).unwrap().posicion = donde;
        let (campamento, caravana) = (nucleo::entidad_bandidos(id), nucleo::entidad_caravana(carro));
        let otra_generacion = s.generaciones.actual(caravana);
        s.cola.programar(t, nucleo::PRIO_BANDIDOS, s.generaciones.clave(campamento), nucleo::Carga::Encuentro { otra: caravana, otra_generacion });
    });
    e.n = n;
    let version = e.n.version();
    e.n.avanzar_hasta(t + 40_000);
    let saqueos: Vec<_> = e.n.cambios_desde(version).unwrap().flat_map(|c| c.eventos.iter()).filter(|h| h.codigo == "bandidos.caravana_saqueada").collect();
    assert_eq!(saqueos.len(), 1, "{saqueos:?}");
    assert_eq!((saqueos[0].dato("caravana"), saqueos[0].dato("directo")), (Some(carro as i64), Some(1)));
    let k = e.n.caravana(carro).expect("el carro no se pierde");
    let esperado: std::collections::BTreeMap<_, _> = antes.iter().map(|(&r, &n)| (r, n - (n * 15 / 100) / 1_000 * 1_000)).filter(|&(_, n)| n > 0).collect();
    assert_eq!((&k.contenido, k.protegida_hasta), (&esperado, Some(t + 30_000 + 60 * MIN)));
}

#[test]
fn la_ruta_del_carro_se_traza_una_vez_al_levantarse_entra_en_la_red_y_se_olvida_con_el_pueblo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let id = e.pueblo_levantado();
    // Al levantarse se traza y se guarda, y entra en la red de caminos como una ruta madre → pueblo (2026-10-27).
    let guardada = e.n.estado().comercio.rutas_acarreo.get(&id).expect("ruta guardada al levantarse").clone();
    assert_eq!(guardada.faccion, 1);
    assert_eq!((guardada.trazado.puntos.first(), guardada.trazado.puntos.last()), (e.n.posicion_de_pueblo(id).as_ref(), Some(&e.n.estado().asentamientos[&plaza].posicion)));
    assert!(e.n.rutas_vigentes().any(|r| (u64::from(r.origen), u64::from(r.destino)) == (plaza, id)));
    let aristas = e.n.red_de_caminos().aristas().count();
    assert!(aristas > 0);
    // Cada viaje va por la ruta guardada, sin trazarla otra vez, y renueva la ruta en la red.
    let carro = hasta_que_el_carro_vaya_cargado(&mut e, id);
    // Va por la guardada, cortada en el borde de su pueblo y en el de su plaza (bloque E, 2026-11-23).
    let ruta = e.n.caravana(carro).unwrap().ruta.clone();
    let (sitio, pos_plaza) = (e.n.posicion_de_pueblo(id).unwrap(), e.n.estado().asentamientos[&plaza].posicion);
    assert!((ruta[0].dist(sitio) - e.n.radio_en(sitio)).abs() <= 2 && (ruta.last().unwrap().dist(pos_plaza) - e.n.radio_en(pos_plaza)).abs() <= 2, "{ruta:?}");
    assert!(ruta[1..ruta.len() - 1].iter().all(|p| guardada.trazado.puntos.contains(p)), "los puntos de en medio son los de la guardada");
    let lanzada = e.n.red_de_caminos().ruta(plaza as u32, id as u32).unwrap().ultimo_lanzamiento;
    assert_eq!(lanzada, e.n.ahora());
    assert_eq!(e.n.estado().comercio.rutas_acarreo[&id], guardada);
    // La foto la guarda.
    let bytes = e.n.estado().serializar();
    let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.comercio.rutas_acarreo, e.n.estado().comercio.rutas_acarreo);
    // Destruido el pueblo, su ruta se olvida y sale de la red (las aristas, que ya son camino, se quedan).
    e.ok("ana", Comando::DestruirPueblo { pueblo: id });
    assert!(e.n.estado().comercio.rutas_acarreo.is_empty());
    assert!(!e.n.rutas_vigentes().any(|r| u64::from(r.destino) == id));
    assert_eq!(e.n.red_de_caminos().aristas().count(), aristas);
}

#[test]
fn el_carro_de_acarreo_desaparece_del_mapa_mientras_descarga_dentro_de_su_plaza_y_sale_a_los_dos_minutos() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.pueblo_levantado();
    let carro = hasta_que_el_carro_vaya_cargado(&mut e, id);
    assert!(nucleo::Nucleo::caravana_en_el_mapa(e.n.caravana(carro).unwrap(), e.n.ahora()), "de camino se ve");
    let limite = e.n.ahora() + 2 * HORA;
    while hechos(&e.n, "acarreo.llega").is_empty() {
        e.avanzar(MIN / 4);
        assert!(e.n.ahora() < limite, "el carro debería haber llegado");
    }
    // Entra por el borde de la plaza (bloque E, 2026-11-23): dentro no está en el mapa, y no se le puede salir al paso.
    let llega = hechos(&e.n, "acarreo.llega")[0].0;
    e.n.avanzar_hasta(llega + MIN);
    let c = e.n.caravana(carro).unwrap();
    assert_eq!(c.estado, EstadoCaravana::Retornando);
    assert!(!nucleo::Nucleo::caravana_en_el_mapa(c, e.n.ahora()), "descarga dentro de su plaza");
    // A los 2 min sale de vuelta y vuelve a verse.
    e.n.avanzar_hasta(llega + 2 * MIN);
    assert!(nucleo::Nucleo::caravana_en_el_mapa(e.n.caravana(carro).unwrap(), e.n.ahora()), "sale de la plaza");
}

#[test]
fn un_residente_de_la_madre_cede_a_mano_escolta_al_carro_de_acarreo_y_viaja_con_el() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    // La madre no tiene Mercado: el carro de acarreo admite igualmente 100 de escolta (Doc 3.13.8; con Mercado, el cupo de su nivel).
    let id = e.pueblo_levantado();
    let carro = e.pueblo(id).carro.unwrap();
    // Carla reside en la madre y está dentro: cede una escuadra de su campamento al carro parado en el pueblo. No hay escolta automática.
    assert!(e.n.caravana(carro).unwrap().escolta.is_empty());
    let carla = e.ok("carla", Comando::CrearHeroe { cuenta: "carla".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: carla, faccion: Some(1) });
    e.ok("admin", Comando::FijarResidencia { heroe: carla, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    e.ok("admin", Comando::ColocarHeroe { heroe: carla, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let tropa = militar::catalogo::Tropa::MiliciaLanceros;
    let escuadra = e.ok("admin", Comando::DarEscuadra { heroe: carla, tropa, cantidad: 25 }).creadas[0];
    e.ok("carla", Comando::AsignarEscolta { caravana: carro, heroe: carla, escuadras: vec![escuadra] });
    assert_eq!(e.n.caravana(carro).unwrap().escolta.iter().map(|x| x.id).collect::<Vec<_>>(), vec![escuadra]);
    assert_eq!(hechos(&e.n, "comercio.caravana_escolta_cedida").len(), 1);
    // Sale lleno con su escolta, vuelca en la madre y vuelve con ella.
    hasta_que_el_carro_vaya_cargado(&mut e, id);
    assert_eq!(e.n.caravana(carro).unwrap().escolta.len(), 1);
    let limite = e.n.ahora() + 2 * HORA;
    while hechos(&e.n, "acarreo.vuelve").is_empty() {
        e.avanzar(MIN);
        assert!(e.n.ahora() < limite, "el carro debería haber vuelto");
    }
    assert_eq!(e.n.caravana(carro).unwrap().escolta.iter().map(|x| x.id).collect::<Vec<_>>(), vec![escuadra], "la escolta sigue con el carro al viaje siguiente");
    assert_eq!(e.n.heroe(carla).unwrap().heroe.escuadra(escuadra).unwrap().contenedor, militar::escuadra::Contenedor::Escolta(carro));
    // Con el carro en casa (su pueblo), Carla se la quita y vuelve a su campamento.
    e.ok("carla", Comando::QuitarEscolta { caravana: carro, heroe: carla, escuadras: None });
    assert!(e.n.caravana(carro).unwrap().escolta.is_empty());
    assert_eq!(e.n.heroe(carla).unwrap().heroe.escuadra(escuadra).unwrap().contenedor, militar::escuadra::Contenedor::Campamento);
}

#[test]
fn destruir_a_mano_un_pueblo_con_el_carro_en_camino_pierde_el_carro_su_carga_y_libera_el_nodo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    let id = e.pueblo_levantado();
    let carro = hasta_que_el_carro_vaya_cargado(&mut e, id);
    let cobre_madre = e.almacen(Cobre);
    e.ok("ana", Comando::DestruirPueblo { pueblo: id });
    assert!(e.n.pueblo(id).is_none() && e.n.caravana(carro).is_none(), "se pierde el pueblo y su carro con lo que llevaba");
    assert!(!e.n.estado().nodos_reclamados.contains_key(&cobre), "el nodo vuelve a estar libre");
    e.avanzar(3 * HORA);
    assert_eq!(e.almacen(Cobre), cobre_madre, "lo que iba en el carro no llegó nunca");
    assert!(hechos(&e.n, "acarreo.llega").is_empty());
    assert!(e.n.candidatos_de_pueblo(plaza).iter().any(|&(n, _)| n == cobre), "y vuelve a ser candidato");
}

#[test]
fn la_ruina_de_la_madre_se_lleva_sus_pueblos_y_sus_carros_y_libera_los_nodos() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    let id = e.pueblo_levantado();
    let carro = e.pueblo(id).carro.unwrap();
    // Sin auto-construcción ni madera que repongan el mantenimiento, la plaza acaba cayendo en ruinas.
    for dia in 1..=150 {
        let t = e.n.ahora().max(dia * 24 * HORA);
        e.n.avanzar_hasta(t);
        if e.n.economia(plaza).is_none() {
            break;
        }
    }
    assert!(e.n.economia(plaza).is_none(), "la plaza cayó en ruinas");
    assert!(e.n.pueblo(id).is_none() && e.n.pueblos_de(plaza).is_empty());
    assert!(e.n.caravana(carro).is_none(), "su carro, con la madre por origen, se pierde en la cascada de comercio");
    assert!(hechos(&e.n, "comercio.caravana_perdida").iter().any(|h| dato(h, "caravana") == carro as i64));
    assert!(!e.n.estado().nodos_reclamados.contains_key(&cobre), "el nodo queda libre");
    assert!(e.n.estado().comercio.flota.iter().all(|c| c.tipo != TipoCaravana::Acarreo));
}

#[test]
fn la_conquista_de_la_madre_deja_los_pueblos_con_la_plaza_y_el_carro_en_camino_sigue() {
    let m = con_mundo!();
    // Sin el día de protección con que nace la plaza (Doc 1.2): lo que se mide es la conquista con el carro aún en camino.
    let montar_sin_proteccion = || {
        let mut reglas = sin_bandidos();
        std::sync::Arc::make_mut(&mut reglas.economia.combate).ocupacion.proteccion = 0;
        let mut e = montar_con(Nucleo::nuevo(Arranque { reglas, ..arranque(m, 7) }), m, 2);
        let id = e.pueblo_levantado();
        (e, id)
    };
    // El asedio cae al acabar su convocatoria de 30 s y el viaje del carro es más corto: una primera pasada dice cuándo sale, y en la segunda (el mismo mundo) el asedio se
    // abre 28 s antes.
    let sale = {
        let (mut e, id) = montar_sin_proteccion();
        hasta_que_el_carro_vaya_cargado(&mut e, id);
        e.n.ahora()
    };
    let (mut e, id) = montar_sin_proteccion();
    let plaza = e.plaza;
    let nombres = (e.n.estado().asentamientos[&plaza].nombre.clone(), e.pueblo(id).nombre.clone());
    assert!(!nombres.0.is_empty() && !nombres.1.is_empty());
    e.n.avanzar_hasta(sale - 28_000);
    // La conquista de verdad: el ejército de Beto (F2) asedia la madre, que no tiene quien la defienda, y cae sin combate.
    let p = e.n.estado().asentamientos[&plaza].posicion;
    let beto = e.columna("beto", 2, Punto::new(p.x + 1_000, p.y));
    let heroe = e.n.ejercito(beto).unwrap().columna.lider;
    let arqueros = militar::catalogo::Tropa::ArquerosCompuesto;
    e.ok("admin", Comando::DarEscuadra { heroe, tropa: arqueros, cantidad: militar::Reglas::cargar().tropas.tropa(arqueros).unidades });
    e.ok("beto", Comando::Atacar { heroe, objetivo: nucleo::ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    tras_la_convocatoria(&mut e.n);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2);
    let carro = e.pueblo(id).carro.unwrap();
    // Los pueblos son de la plaza: pasan con ella (y su zona) al conquistador, y la flota traspasada, también el carro de acarreo.
    assert!(e.n.pueblo(id).is_some_and(|(madre, p)| madre == plaza && p.carro == Some(carro)));
    assert_eq!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::EnTransito);
    assert_eq!((e.n.estado().asentamientos[&plaza].nombre.clone(), e.pueblo(id).nombre.clone()), nombres, "la conquista conserva el nombre de la plaza y el de sus pueblos");
    assert_eq!(hechos(&e.n, "comercio.flota_traspasada").len(), 1);
    e.avanzar(HORA);
    assert!(!hechos(&e.n, "acarreo.llega").is_empty(), "el carro entrega en la plaza ya conquistada");
}

/// §6 de las peticiones del playtest del 2026-12-07: el pueblo nace con un nombre libre de la lista de las ciudades, uno solo con las plazas, y solo el Gobernador de la madre lo cambia.
#[test]
fn el_pueblo_nace_con_nombre_libre_y_solo_el_gobernador_de_la_madre_lo_cambia() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let en_la_lista = |n: &str| politica::nombres::NOMBRES_DE_CIUDADES.contains(&n);
    // El nombre que le tocaría sobre una partida con la plaza como está; si la plaza ya lo llevara, elegiría otro: la plaza lo toma antes de marcar.
    let siguiente = e.n.estado().siguiente_id;
    let previsto = politica::nombres::ciudad_libre([e.n.estado().asentamientos[&plaza].nombre.as_str()], &nucleo::proyeccion::ids::pueblo(siguiente)).unwrap();
    let yo = e.n.estado().militar.residentes_de(plaza).next().unwrap().heroe.id;
    e.ok("ana", Comando::RenombrarAsentamiento { heroe: yo, asentamiento: plaza, nombre: previsto.to_uppercase() });
    let id = e.marcar();
    let nombre = e.pueblo(id).nombre.clone();
    assert!(en_la_lista(&nombre) && !nombre.eq_ignore_ascii_case(previsto), "{nombre}: de la lista y distinto del de la plaza ({previsto})");
    let vista = |e: &Escenario| nucleo::proyeccion::propios::pueblo(&e.n, plaza, e.pueblo(id)).nombre;
    assert_eq!(vista(&e), nombre, "la proyección lo lleva");
    // Un solo espacio de nombres: ni el de la plaza ni el de otro pueblo (sin tildes ni mayúsculas).
    let renombrar = |e: &mut Escenario, actor: &str, heroe: u64, n: &str| e.ord(actor, Comando::RenombrarPueblo { heroe, pueblo: id, nombre: n.into() });
    let de_la_plaza = e.n.estado().asentamientos[&plaza].nombre.clone();
    assert_eq!(codigo(&renombrar(&mut e, "ana", yo, &de_la_plaza.to_lowercase())), rechazos::ASENTAMIENTO_NOMBRE_DUPLICADO);
    assert_eq!(codigo(&renombrar(&mut e, "ana", yo, &"x".repeat(33))), rechazos::ASENTAMIENTO_NOMBRE_LARGO);
    assert_eq!(codigo(&renombrar(&mut e, "ana", yo, "Ti
rinto")), rechazos::ASENTAMIENTO_NOMBRE_CONTROL);
    // La plaza, a su vez, no puede tomar el del pueblo.
    let r = e.ord("ana", Comando::RenombrarAsentamiento { heroe: yo, asentamiento: plaza, nombre: nombre.to_uppercase() });
    assert_eq!(codigo(&r), rechazos::ASENTAMIENTO_NOMBRE_DUPLICADO, "{nombre} es de un pueblo");
    // El Gobernador lo cambia, recortado y sin límite de veces; lo mismo no cambia nada; vacío lo deja sin nombre.
    for n in ["  Nueva Tirinto ", "Otra Más"] {
        let r = renombrar(&mut e, "ana", yo, n);
        assert!(r.aceptada(), "{r:?}");
        assert_eq!(e.pueblo(id).nombre, n.trim());
        assert_eq!(vista(&e), n.trim());
    }
    assert_eq!(renombrar(&mut e, "ana", yo, "Otra Más").resultado, Resultado::SinCambios);
    let h = hechos(&e.n, "pueblo.renombrado");
    assert_eq!((h.len(), dato(&h[1], "pueblo"), dato(&h[1], "asentamiento")), (2, id as i64, plaza as i64));
    assert!(renombrar(&mut e, "ana", yo, "  ").aceptada() && e.pueblo(id).nombre.is_empty());
    // Quien no es el Gobernador de la madre, aunque resida en ella o sea de la Facción, no puede: ni al pueblo ni a la plaza.
    let sitio = e.n.estado().asentamientos[&plaza].posicion;
    let col = e.columna("otro", 1, sitio);
    let otro = e.n.ejercito(col).unwrap().columna.lider;
    e.ok("otro", Comando::CambiarResidencia { heroe: otro, asentamiento: plaza });
    assert_eq!(codigo(&renombrar(&mut e, "otro", otro, "Ajeno")), rechazos::NO_AUTORIZADO);
    assert_eq!(e.rechazada("otro", Comando::RenombrarAsentamiento { heroe: otro, asentamiento: plaza, nombre: "Ajeno".into() }), rechazos::NO_AUTORIZADO);
    assert_eq!(e.pueblo(id).nombre, "");
}

/// El nombre del pueblo viaja en la foto (sin cambiar la magia, que sube el autor al integrar) y mueve el hash.
#[test]
fn la_foto_guarda_y_lee_el_nombre_del_pueblo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.marcar();
    let yo = e.n.estado().militar.residentes_de(e.plaza).next().unwrap().heroe.id;
    e.ok("ana", Comando::RenombrarPueblo { heroe: yo, pueblo: id, nombre: "Tirinto Baja".into() });
    let (reglas, hash) = (Reglas::default(), m.0.hash().to_string());
    let bytes = e.n.estado().serializar();
    let s = nucleo::Estado::deserializar(&bytes, &reglas, &hash).unwrap();
    assert_eq!(s.asentamientos[&e.plaza].economia.pueblos[0].nombre, "Tirinto Baja");
    assert_eq!(s.hash(), e.n.hash_estado());
    let mut otro = nucleo::Estado::deserializar(&bytes, &reglas, &hash).unwrap();
    otro.asentamientos.get_mut(&e.plaza).unwrap().economia.pueblos[0].nombre = "Otro".into();
    assert_ne!(otro.hash(), s.hash());
}

// ───────────────────────────── 5. Determinismo y recuperación ─────────────────────────────

/// Un guion con pueblos: marca, entrega, se levanta, pierde el carro (el primero de la flota), la madre lo repone sola en su paso de minuto y marca otro pueblo. Las órdenes
/// llevan su instante: `avanzar` solo decide cómo se mueve el reloj entre ellas.
fn guion(e: &mut Escenario, avanzar: &dyn Fn(&mut Escenario, Instante)) {
    let plaza = e.plaza;
    let id = e.marcar();
    let otro = e.n.candidatos_de_pueblo(plaza)[0].0;
    let col = e.llevar_materiales(id);
    avanzar(e, 20 * MIN);
    e.ok_en(20 * MIN, "ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    avanzar(e, 8 * HORA);
    // `car-2`: el 1 es la Caravana de Fundación con que la administración fundó la plaza (5G-b: toma su id del contador de las caravanas).
    e.n.aplicar_perdida_de_carros(8 * HORA, 2, &[0]).expect("el carro del pueblo");
    avanzar(e, 12 * HORA);
    e.ok_en(12 * HORA, "ana", Comando::MarcarPueblo { asentamiento: plaza, nodo: otro });
    avanzar(e, 20 * HORA);
}

fn correr(m: &M, semilla: u64, avanzar: &dyn Fn(&mut Escenario, Instante)) -> Nucleo {
    let mut e = montar(m, semilla, 2);
    guion(&mut e, avanzar);
    e.n.avanzar_hasta(20 * HORA);
    e.n
}

#[test]
fn mismas_ordenes_dan_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let m = con_mundo!();
    let normal = correr(m, 3, &|e, t| e.n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), correr(m, 3, &|e, t| e.n.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), correr(m, 3, &|_, _| {}).hash_estado(), "acelerado de un golpe");
    let a_trozos = correr(m, 3, &|e, t| {
        let ahora = e.n.ahora();
        for s in 1..=5 {
            e.n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    assert_ne!(normal.hash_estado(), correr(m, 4, &|e, t| e.n.avanzar_hasta(t)).hash_estado(), "otra semilla, otro mundo");
    // El guion hizo de verdad lo que se espera.
    assert!(!hechos(&normal, "acarreo.llega").is_empty() && hechos(&normal, "pueblo.completado").len() == 1 && hechos(&normal, "acarreo.carro_repuesto").len() == 1);
}

#[test]
fn una_foto_a_mitad_de_obra_y_otra_con_el_carro_en_camino_recuperan_el_mismo_mundo() {
    let m = con_mundo!();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    // Dos cortes: con la obra a medias (3 h de 6) y con el carro cargado y en camino.
    for (nombre, carro_en_camino) in [("a mitad de obra", false), ("con el carro en camino", true)] {
        let dir = tempfile::tempdir().unwrap();
        // Sin parar: la referencia.
        let referencia = {
            let mut e = montar(m, 9, 2);
            let id = e.marcar();
            let col = e.llevar_materiales(id);
            e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
            e.avanzar(10 * HORA);
            e.avanzar(10 * HORA);
            (e.n.hash_estado(), e.n.estado().comercio.clone())
        };
        let (a_mitad, cuenta, plaza, id, ahora) = {
            let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
            let mut e = montar_con(n, m, 2);
            let id = e.marcar();
            let col = e.llevar_materiales(id);
            e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
            if carro_en_camino {
                e.avanzar(21 * MIN);
                let carro = hasta_que_el_carro_vaya_cargado(&mut e, id);
                assert_eq!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::EnTransito, "la foto pilla el viaje en mitad");
            } else {
                e.avanzar(10 * MIN);
                assert!(matches!(e.pueblo(id).estado, EstadoPueblo::EnObra { .. }), "la foto pilla la obra en mitad");
            }
            e.n.foto_ahora();
            e.avanzar(10 * MIN);
            e.n.apagar().unwrap();
            (e.n.hash_estado(), e.cuenta, e.plaza, id, e.n.ahora())
        };
        let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
        assert!(n.recuperado());
        assert_eq!(n.hash_estado(), a_mitad, "{nombre}: foto + registro reconstruyen el mismo mundo");
        let cobre = n.pueblo(id).unwrap().1.nodo().unwrap();
        let mut e = Escenario { n, plaza, cobre, mapa: Mapa::de(&m.0), cuenta };
        e.avanzar(20 * HORA - ahora);
        assert_eq!(e.n.hash_estado(), referencia.0, "{nombre}: el mundo recuperado sigue igual que el que no se interrumpió");
        assert_eq!(e.n.estado().comercio, referencia.1);
        e.n.apagar().unwrap();
    }
}

// ───────────────────────────── 6. Entrar en un pueblo (Entrar con todo, 2026-10-22) ─────────────────────────────

impl Escenario {
    /// Una columna de esa Facción (un ejército de un héroe) en la puerta del pueblo: (columna, héroe).
    fn visita(&mut self, cuenta: &str, faccion: u32, pueblo: u64) -> (u64, u64) {
        let sitio = self.n.posicion_de_pueblo(pueblo).unwrap();
        let col = self.columna(cuenta, faccion, sitio);
        (col, self.n.ejercito(col).unwrap().columna.lider)
    }
    fn ubicacion(&self, heroe: u64) -> Ubicacion {
        self.n.heroe(heroe).unwrap().heroe.presencia.ubicacion
    }
    fn viveres(&self, columna: u64) -> i64 {
        self.n.ejercito(columna).unwrap().columna.viveres.valor_en(self.n.ahora())
    }
    fn carga(&self, columna: u64) -> std::collections::BTreeMap<Recurso, i64> {
        self.n.ejercito(columna).unwrap().columna.carga.clone()
    }
}

#[test]
fn se_entra_en_un_pueblo_con_todo_con_el_acceso_de_la_madre_se_come_de_los_viveres_y_se_sale_con_todo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.marcar();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let (c0, h0) = e.visita("ana", 1, pueblo);
    // Una obra no tiene puerta: hasta que se levanta no se entra.
    assert_eq!(e.rechazada("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 }), rechazos::PUEBLO_NO_ESTA_ACTIVO);
    let materiales = e.llevar_materiales(pueblo);
    e.ok("ana", Comando::EntregarMateriales { ejercito: materiales, pueblo });
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(pueblo).estado else { panic!("debía estar en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Alianza) });
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 4, relacion: Some(nucleo::Relacion::Guerra) });

    // Los rechazos, en su orden y sin dejar rastro.
    let lejos = e.columna("lia", 1, Punto::new(sitio.x + 5_000, sitio.y));
    let lia = e.n.ejercito(lejos).unwrap().columna.lider;
    let (_, enemigo) = e.visita("eno", 4, pueblo);
    e.avanzar(0); // lo que ya vencía en este instante, procesado: así «sin rastro» mide solo las órdenes
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", Comando::EntrarEnPueblo { pueblo: 9_999, heroe: h0 }), rechazos::PUEBLO_DESCONOCIDO);
    assert_eq!(e.rechazada("beto", Comando::EntrarEnPueblo { pueblo, heroe: h0 }), rechazos::NO_AUTORIZADO, "el héroe es de otro");
    assert_eq!(e.rechazada("lia", Comando::EntrarEnPueblo { pueblo, heroe: lia }), rechazos::PUEBLO_FUERA_DE_LA_PUERTA, "a más de radioPuerta no se entra");
    assert_eq!(e.rechazada("eno", Comando::EntrarEnPueblo { pueblo, heroe: enemigo }), rechazos::PUERTA_CERRADA, "la plaza madre no abre su puerta a los enemigos");
    assert_eq!(e.rechazada("ana", Comando::SalirDePueblo { pueblo, heroe: h0 }), rechazos::HEROE_NO_ESTA_EN_EL_PUEBLO);
    assert_eq!(e.rechazada("ana", Comando::SalirDePueblo { pueblo: 9_999, heroe: h0 }), rechazos::PUEBLO_DESCONOCIDO);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));

    // Entra con todo lo suyo: tropa, carro y víveres quedan en su columna, que sigue existiendo pero fuera del mapa.
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Madera, cantidad: 30_000 });
    let escuadra = e.ok("admin", Comando::DarEscuadra { heroe: h0, tropa: militar::catalogo::Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0];
    let (carga0, viveres0) = (e.carga(c0), e.viveres(c0));
    let t = e.n.ahora();
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 });
    assert_eq!(e.ubicacion(h0), Ubicacion::Pueblo(pueblo));
    assert!(!e.n.en_el_mapa(c0), "dentro no está en el mapa: nadie la ve ni la ataca");
    assert_eq!((e.carga(c0), e.n.ejercito(c0).unwrap().columna.escuadras.clone()), (carga0.clone(), vec![escuadra]));
    let h = &hechos(&e.n, "jugador.entra_en_pueblo")[0];
    assert_eq!((h.0, h.1.clone(), dato(h, "heroe"), dato(h, "pueblo"), dato(h, "ejercito")), (t, vec![plaza], h0 as i64, pueblo as i64, c0 as i64));
    e.avanzar(HORA);
    assert!(e.viveres(c0) < viveres0, "come de sus propios víveres, como un ejército acampado");
    let dentro = e.viveres(c0);
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: h0 });
    assert_eq!(e.ubicacion(h0), Ubicacion::Columna(c0));
    assert!(e.n.en_el_mapa(c0));
    assert_eq!((e.carga(c0), e.n.ejercito(c0).unwrap().posicion, e.viveres(c0)), (carga0, sitio, dentro), "sale con todo, a la puerta");
    assert_eq!(dato(&hechos(&e.n, "jugador.sale_de_pueblo")[0], "pueblo"), pueblo as i64);
    assert_eq!(e.rechazada("ana", Comando::SalirDePueblo { pueblo, heroe: h0 }), rechazos::HEROE_NO_ESTA_EN_EL_PUEBLO);

    // El aliado y quien no tiene relación entran (por defecto la puerta solo se cierra a los enemigos); un ejército entero entra por orden de su Líder y se desarma.
    let (_, aliado) = e.visita("alia", 2, pueblo);
    let (cn, neutral) = e.visita("neu", 3, pueblo);
    let segundo = e.ok("bia", Comando::CrearHeroe { cuenta: "bia".into(), campamento: 0, controlador: militar::heroe::Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() }).creadas[0];
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: segundo, faccion: Some(3) });
    e.ok("admin", Comando::ColocarHeroe { heroe: segundo, ubicacion: Ubicacion::Columna(cn) });
    e.ok("alia", Comando::EntrarEnPueblo { pueblo, heroe: aliado });
    assert_eq!(e.rechazada("bia", Comando::EntrarEnPueblo { pueblo, heroe: segundo }), rechazos::COLUMNA_SOLO_EL_LIDER, "un ejército entra por orden de su Líder");
    e.ok("neu", Comando::EntrarEnPueblo { pueblo, heroe: neutral });
    assert_eq!((e.ubicacion(aliado), e.ubicacion(neutral), e.ubicacion(segundo)), (Ubicacion::Pueblo(pueblo), Ubicacion::Pueblo(pueblo), Ubicacion::Pueblo(pueblo)));
    let ej = hechos(&e.n, "ejercito.entra_en_pueblo").into_iter().find(|h| dato(h, "ejercito") == cn as i64).expect("el ejército de «neu»");
    assert_eq!((dato(&ej, "heroes"), dato(&ej, "pueblo")), (2, pueblo as i64));
    let c2 = e.n.heroe(segundo).unwrap().columna.expect("al desarmarse cada héroe conserva su columna");
    assert!(c2 != cn && !e.n.en_el_mapa(c2) && !e.n.en_el_mapa(cn));
    e.ok("bia", Comando::SalirDePueblo { pueblo, heroe: segundo });
    assert!(e.n.en_el_mapa(c2) && !e.n.en_el_mapa(cn), "cada uno sale por su cuenta");
}

#[test]
fn cerrar_la_puerta_de_la_plaza_saca_tambien_de_su_pueblo_a_quien_ya_no_puede_entrar_y_destruirlo_saca_a_los_demas() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.pueblo_levantado();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let centro = e.n.estado().asentamientos[&plaza].posicion;
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Alianza) });
    // Dentro del pueblo: un neutral (F3), un aliado (F2), uno de la propia Facción (F1) y un residente de la plaza (F1). Dentro de la plaza: otro neutral.
    let mut dentro = std::collections::BTreeMap::new();
    for (cuenta, faccion) in [("neu", 3), ("alia", 2), ("pro", 1), ("res", 1)] {
        let (col, h) = e.visita(cuenta, faccion, pueblo);
        e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 10_000 });
        if cuenta == "res" {
            e.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
        }
        e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
        dentro.insert(cuenta, (col, h));
    }
    let colp = e.columna("nep", 3, centro);
    let nep = e.n.ejercito(colp).unwrap().columna.lider;
    e.ok("nep", Comando::Guarnecer { asentamiento: plaza, heroe: nep });
    assert_eq!(e.ubicacion(nep), Ubicacion::Asentamiento(plaza as u32));

    // Se cierra a los neutrales: salen el del pueblo y el de la plaza, cada uno con su columna y su carga y a la puerta de su sitio; los demás siguen.
    let t = e.n.ahora();
    e.ok("ana", comun::acceso(plaza, true, false, false));
    let (col_n, neu) = dentro["neu"];
    assert_eq!((e.ubicacion(neu), e.n.en_el_mapa(col_n), e.n.ejercito(col_n).unwrap().posicion, e.carga(col_n).get(&Madera).copied()), (Ubicacion::Columna(col_n), true, sitio, Some(10_000)));
    assert_eq!((e.ubicacion(nep), e.n.en_el_mapa(colp), e.n.ejercito(colp).unwrap().posicion), (Ubicacion::Columna(colp), true, centro));
    for cuenta in ["alia", "pro", "res"] {
        assert_eq!(e.ubicacion(dentro[cuenta].1), Ubicacion::Pueblo(pueblo), "{cuenta} sigue dentro");
    }
    let echados = hechos(&e.n, "heroe.expulsado");
    assert_eq!(echados.iter().map(|h| (dato(h, "heroe"), dato(h, "lugar"), dato(h, "sitio"), dato(h, "motivo"), h.0, h.1.clone())).collect::<Vec<_>>(), vec![(nep as i64, 0, plaza as i64, 0, t, vec![plaza]), (neu as i64, 1, pueblo as i64, 0, t, vec![plaza])]);

    // Se cierra también a los aliados: sale «alia»; la misma Facción y el residente se quedan.
    e.ok("ana", comun::acceso(plaza, false, false, false));
    assert_eq!(e.ubicacion(dentro["alia"].1), Ubicacion::Columna(dentro["alia"].0));
    assert_eq!((e.ubicacion(dentro["pro"].1), e.ubicacion(dentro["res"].1)), (Ubicacion::Pueblo(pueblo), Ubicacion::Pueblo(pueblo)));

    // Destruir el pueblo a mano saca a los que quedan con lo suyo, a su puerta.
    e.ok("ana", Comando::DestruirPueblo { pueblo });
    assert!(e.n.pueblo(pueblo).is_none());
    for cuenta in ["pro", "res"] {
        let (col, h) = dentro[cuenta];
        assert_eq!((e.ubicacion(h), e.n.en_el_mapa(col), e.n.ejercito(col).unwrap().posicion, e.carga(col).get(&Madera).copied()), (Ubicacion::Columna(col), true, sitio, Some(10_000)), "{cuenta}");
    }
    let ultimos: Vec<_> = hechos(&e.n, "heroe.expulsado").into_iter().filter(|h| dato(h, "motivo") == 3).collect();
    assert_eq!(ultimos.iter().map(|h| (dato(h, "lugar"), dato(h, "sitio"))).collect::<Vec<_>>(), vec![(1, pueblo as i64); 2], "el lugar se destruye");
}

#[test]
fn si_la_madre_cae_en_ruinas_salen_todos_de_su_pueblo_y_si_es_conquistada_solo_los_que_el_acceso_heredado_ya_no_deja_entrar() {
    let m = con_mundo!();
    // Ruina: sin auto-construcción ni madera que repongan el mantenimiento, la plaza acaba cayendo en ruinas.
    let mut e = montar(m, 7, 2);
    let (plaza, cobre) = (e.plaza, e.cobre);
    let pueblo = e.pueblo_levantado();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let (col, h) = e.visita("neu", 3, pueblo);
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 10_000 });
    e.ok("neu", Comando::EntrarEnPueblo { pueblo, heroe: h });
    for dia in 1..=150 {
        let t = e.n.ahora().max(dia * 24 * HORA);
        e.n.avanzar_hasta(t);
        if e.n.economia(plaza).is_none() {
            break;
        }
    }
    assert!(e.n.economia(plaza).is_none() && e.n.pueblo(pueblo).is_none(), "la plaza cayó en ruinas y se llevó su pueblo");
    assert!(!e.n.estado().nodos_reclamados.contains_key(&cobre));
    assert_eq!((e.ubicacion(h), e.n.en_el_mapa(col), e.n.ejercito(col).unwrap().posicion, e.carga(col).get(&Madera).copied()), (Ubicacion::Columna(col), true, sitio, Some(10_000)));
    let echado = &hechos(&e.n, "heroe.expulsado")[0];
    assert_eq!((dato(echado, "motivo"), dato(echado, "lugar"), dato(echado, "sitio"), echado.1.clone()), (1, 1, pueblo as i64, vec![]), "el hecho no nombra a la plaza que ya no está");

    // Conquista: el pueblo pasa al conquistador (F2) con la puerta heredada, que vuelve a la de por defecto (Q1, 5E: cerrada a neutrales y enemigos). Dentro hay un neutral (F3, al que la
    // madre abrió la puerta), un aliado del conquistador (F5) y un enemigo suyo (F4, en guerra con F2): salen los que ya no podrían entrar, el neutral y el enemigo.
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.pueblo_levantado();
    e.ok("admin", Comando::FijarRelacion { a: 2, b: 5, relacion: Some(nucleo::Relacion::Alianza) });
    e.ok("admin", Comando::FijarRelacion { a: 2, b: 4, relacion: Some(nucleo::Relacion::Guerra) });
    let mut visitas = vec![];
    for (cuenta, faccion) in [("neu", 3), ("alia", 5), ("ene", 4)] {
        let (col, h) = e.visita(cuenta, faccion, pueblo);
        e.ok(cuenta, Comando::EntrarEnPueblo { pueblo, heroe: h });
        visitas.push((col, h));
    }
    let p = e.n.estado().asentamientos[&plaza].posicion;
    let beto = e.columna("beto", 2, Punto::new(p.x + 1_000, p.y));
    let heroe = e.n.ejercito(beto).unwrap().columna.lider;
    let arqueros = militar::catalogo::Tropa::ArquerosCompuesto;
    e.ok("admin", Comando::DarEscuadra { heroe, tropa: arqueros, cantidad: militar::Reglas::cargar().tropas.tropa(arqueros).unidades });
    sin_proteccion(&mut e.n, plaza);
    e.ok("beto", Comando::Atacar { heroe, objetivo: nucleo::ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    tras_la_convocatoria(&mut e.n);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2);
    assert!(e.n.pueblo(pueblo).is_some_and(|(madre, _)| madre == plaza));
    let [(col_neu, neu), (col_alia, alia), (col_ene, ene)] = visitas[..] else { unreachable!() };
    assert_eq!(e.ubicacion(alia), Ubicacion::Pueblo(pueblo), "el aliado del conquistador se queda dentro");
    assert!(!e.n.en_el_mapa(col_alia));
    assert_eq!((e.ubicacion(ene), e.n.en_el_mapa(col_ene)), (Ubicacion::Columna(col_ene), true), "el enemigo del conquistador sale al mapa con la columna con la que entró");
    assert_eq!((e.ubicacion(neu), e.n.en_el_mapa(col_neu)), (Ubicacion::Columna(col_neu), true), "y el neutral, con la puerta de por defecto");
    let echados = hechos(&e.n, "heroe.expulsado");
    assert_eq!(echados.len(), 2);
    for x in &echados {
        assert_eq!((dato(x, "motivo"), dato(x, "lugar"), x.1.clone()), (2, 1, vec![plaza]), "cambia de dueño");
    }
}

/// Al conquistar la plaza su puerta vuelve a la de por defecto (Q1, 5E: cerrada a neutrales y enemigos, respecto al dueño nuevo): lo que decidía el dueño viejo ya no cuenta, el aliado suyo que
/// estaba dentro del pueblo es ahora un neutral y sale, y el dueño nuevo la cambia luego cuando quiere (abrirla a los neutrales le deja volver a entrar).
#[test]
fn al_conquistar_la_madre_su_acceso_vuelve_al_de_por_defecto_y_el_pueblo_lo_hereda() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.pueblo_levantado();
    // F3 es aliada del dueño (F1): entra aunque se cierre a los neutrales; con F2, que no tiene relación con ella, es neutral.
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(nucleo::Relacion::Alianza) });
    e.ok("ana", comun::acceso(plaza, true, false, false));
    let (col, h) = e.visita("alia", 3, pueblo);
    e.ok("alia", Comando::EntrarEnPueblo { pueblo, heroe: h });
    assert_eq!(e.ubicacion(h), Ubicacion::Pueblo(pueblo));
    let p = e.n.estado().asentamientos[&plaza].posicion;
    let beto = e.columna("beto", 2, Punto::new(p.x + 1_000, p.y));
    let heroe = e.n.ejercito(beto).unwrap().columna.lider;
    let arqueros = militar::catalogo::Tropa::ArquerosCompuesto;
    e.ok("admin", Comando::DarEscuadra { heroe, tropa: arqueros, cantidad: militar::Reglas::cargar().tropas.tropa(arqueros).unidades });
    sin_proteccion(&mut e.n, plaza);
    e.ok("beto", Comando::Atacar { heroe, objetivo: nucleo::ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    tras_la_convocatoria(&mut e.n);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2);
    assert_eq!(e.n.estado().asentamientos[&plaza].puerta, Default::default(), "la puerta vuelve a la de por defecto");
    assert_eq!((e.ubicacion(h), e.n.en_el_mapa(col)), (Ubicacion::Columna(col), true), "con la puerta de por defecto el neutral (respecto al dueño nuevo) sale al mapa con lo suyo");
    // El dueño nuevo la cambia cuando quiere: abierta a los neutrales, puede volver a entrar.
    assert_eq!(e.n.puede_entrar_en_pueblo(h, pueblo), Some(false));
    e.ok("beto", comun::acceso(plaza, true, true, false));
    assert_eq!(e.n.puede_entrar_en_pueblo(h, pueblo), Some(true));
}

/// El acceso reiniciado sigue cerrando la puerta a los enemigos del dueño nuevo: el visitante del pueblo que está en guerra con el conquistador sale al mapa con lo suyo.
#[test]
fn al_conquistar_la_madre_con_el_acceso_por_defecto_salen_del_pueblo_los_enemigos_del_conquistador() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.pueblo_levantado();
    e.ok("admin", Comando::FijarRelacion { a: 1, b: 3, relacion: Some(nucleo::Relacion::Alianza) });
    e.ok("admin", Comando::FijarRelacion { a: 2, b: 3, relacion: Some(nucleo::Relacion::Guerra) });
    let (col, h) = e.visita("alia", 3, pueblo);
    e.ok("alia", Comando::EntrarEnPueblo { pueblo, heroe: h });
    assert_eq!(e.ubicacion(h), Ubicacion::Pueblo(pueblo));
    let p = e.n.estado().asentamientos[&plaza].posicion;
    let beto = e.columna("beto", 2, Punto::new(p.x + 1_000, p.y));
    let heroe = e.n.ejercito(beto).unwrap().columna.lider;
    let arqueros = militar::catalogo::Tropa::ArquerosCompuesto;
    e.ok("admin", Comando::DarEscuadra { heroe, tropa: arqueros, cantidad: militar::Reglas::cargar().tropas.tropa(arqueros).unidades });
    sin_proteccion(&mut e.n, plaza);
    e.ok("beto", Comando::Atacar { heroe, objetivo: nucleo::ObjetivoAtaque::Asentamiento(plaza), declara_guerra: true });
    tras_la_convocatoria(&mut e.n);
    assert_eq!(e.n.estado().asentamientos[&plaza].faccion, 2);
    assert_eq!((e.ubicacion(h), e.n.en_el_mapa(col)), (Ubicacion::Columna(col), true), "el acceso por defecto no deja entrar a los enemigos del dueño nuevo: sale con lo suyo");
}

// ───────────────────────────── 7. Un guion con héroes dentro: determinismo y foto ─────────────────────────────

/// Un guion con un pueblo y gente dentro: se levanta, un aliado y un neutral entran con su columna, se cierra la puerta a los neutrales (sale uno) y el aliado sale por su cuenta.
/// Cada orden lleva su instante: `avanzar` solo decide cómo se mueve el reloj entre ellas.
fn guion_con_gente(e: &mut Escenario, avanzar: &dyn Fn(&mut Escenario, Instante)) {
    let plaza = e.plaza;
    let id = e.marcar();
    let col = e.llevar_materiales(id);
    e.ok_en(0, "ana", Comando::EntregarMateriales { ejercito: col, pueblo: id });
    e.ok_en(0, "admin", Comando::FijarRelacion { a: 1, b: 2, relacion: Some(nucleo::Relacion::Alianza) });
    // Las columnas de los visitantes nacen al principio, en el mismo instante sea cual sea el modo de avanzar.
    let (_, aliado) = e.visita("alia", 2, id);
    let (_, neutral) = e.visita("neu", 3, id);
    avanzar(e, 8 * HORA);
    e.ok_en(8 * HORA, "alia", Comando::EntrarEnPueblo { pueblo: id, heroe: aliado });
    e.ok_en(8 * HORA, "neu", Comando::EntrarEnPueblo { pueblo: id, heroe: neutral });
    avanzar(e, 9 * HORA);
    e.ok_en(9 * HORA, "ana", comun::acceso(plaza, true, false, false));
    avanzar(e, 10 * HORA);
    e.ok_en(10 * HORA, "alia", Comando::SalirDePueblo { pueblo: id, heroe: aliado });
    avanzar(e, 20 * HORA);
}

fn correr_con_gente(m: &M, semilla: u64, avanzar: &dyn Fn(&mut Escenario, Instante)) -> Nucleo {
    let mut e = montar(m, semilla, 2);
    guion_con_gente(&mut e, avanzar);
    e.n.avanzar_hasta(20 * HORA);
    e.n
}

#[test]
fn entrar_y_salir_de_un_pueblo_da_el_mismo_hash_normal_acelerado_y_a_trozos() {
    let m = con_mundo!();
    let normal = correr_con_gente(m, 3, &|e, t| e.n.avanzar_hasta(t));
    assert_eq!(normal.hash_estado(), correr_con_gente(m, 3, &|e, t| e.n.avanzar_hasta(t)).hash_estado(), "repetible");
    assert_eq!(normal.hash_estado(), correr_con_gente(m, 3, &|_, _| {}).hash_estado(), "acelerado de un golpe");
    let a_trozos = correr_con_gente(m, 3, &|e, t| {
        let ahora = e.n.ahora();
        for s in 1..=5 {
            e.n.avanzar_hasta(ahora + (t - ahora).max(0) * s * s / 25);
        }
    });
    assert_eq!(normal.hash_estado(), a_trozos.hash_estado(), "en pasos pequeños e irregulares, como el modo en vivo");
    // El guion hizo de verdad lo que se espera.
    assert_eq!(hechos(&normal, "jugador.entra_en_pueblo").len(), 2);
    assert_eq!(hechos(&normal, "heroe.expulsado").len(), 1);
    assert_eq!(hechos(&normal, "jugador.sale_de_pueblo").len(), 1);
    // Nada recurre por una entidad ociosa: como mucho un evento de deserción vigente por columna, esté dentro de un pueblo o en el mapa.
    let vigentes = normal.estado().cola.volcar().iter().filter(|ev| normal.estado().generaciones.es_vigente(ev.clave) && matches!(ev.carga, Carga::Militar(SucesoMilitar::Desercion))).count();
    assert!(vigentes <= normal.estado().ejercitos.len(), "{vigentes} deserciones vigentes");
}

#[test]
fn una_foto_con_un_heroe_dentro_de_un_pueblo_se_recupera_y_la_anterior_se_rechaza() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let con = |ajustes: Ajustes| Arranque { ajustes, ..arranque(m, 9) };
    let n = Nucleo::con_persistencia(con(ajustes.clone()), dir.path(), Default::default()).unwrap();
    let mut e = montar_con(n, m, 2);
    let pueblo = e.pueblo_levantado();
    let (col, h) = e.visita("neu", 3, pueblo);
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Madera, cantidad: 10_000 });
    e.ok("neu", Comando::EntrarEnPueblo { pueblo, heroe: h });
    let bytes = e.n.estado().serializar();
    assert_eq!(&bytes[..5], nucleo::FORMATO.as_bytes());
    let vuelta = nucleo::Estado::deserializar(&bytes, &Reglas::default(), &e.n.estado().mundo_hash).unwrap();
    assert_eq!(vuelta.militar.heroes[&h].heroe.presencia.ubicacion, Ubicacion::Pueblo(pueblo));
    assert_eq!(vuelta.nodos_reclamados.get(&e.cobre), Some(&e.plaza), "el nodo del pueblo se vuelve a reclamar al leer la foto");
    assert_eq!((vuelta.serializar(), vuelta.hash()), (bytes.clone(), e.n.estado().hash()));
    // Foto + registro: se recupera con el héroe dentro y sigue igual que el que no se interrumpió.
    e.n.foto_ahora();
    e.avanzar(HORA);
    let (hash, ubicacion, plaza, cuenta) = (e.n.hash_estado(), e.ubicacion(h), e.plaza, e.cuenta);
    e.n.apagar().unwrap();
    assert_eq!(ubicacion, Ubicacion::Pueblo(pueblo));
    let n = Nucleo::con_persistencia(con(ajustes), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), hash, "foto + registro reconstruyen el mismo mundo, con el héroe dentro del pueblo");
    let cobre = n.pueblo(pueblo).unwrap().1.nodo().unwrap();
    let mut e = Escenario { n, plaza, cobre, mapa: Mapa::de(&m.0), cuenta };
    assert_eq!(e.ubicacion(h), Ubicacion::Pueblo(pueblo));
    e.ok("neu", Comando::SalirDePueblo { pueblo, heroe: h });
    assert!(e.n.en_el_mapa(col));
    e.n.apagar().unwrap();
}

// ───────────────────────────── La niebla: el pueblo ajeno se recuerda «como una ciudad» (4H T3d) ─────────────────────────────

#[test]
fn el_pueblo_ajeno_que_se_vio_en_obra_se_recuerda_en_obra_aunque_despues_se_termine() {
    use nucleo::memoria::{EstadoSitio, Sitio};
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let pueblo = e.marcar();
    let col = e.llevar_materiales(pueblo);
    e.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo });
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(pueblo).estado else { panic!("debía estar en obra") };
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    // Una columna de F2 lo ve en obra al pasar y se va lejos antes de que acabe.
    let tierra = |r: i64| (0..36).map(|g| comun::real::hacia(sitio, r, (g * 10) as i32)).find(|q| m.0.transitable_en(q.x, q.y)).expect("tierra");
    let (junto, lejos) = (tierra(10_000), tierra(60_000));
    let beto = e.columna("beto", 2, junto);
    e.avanzar(MIN);
    e.ok("beto", Comando::MarcharA { ejercito: beto, destino: lejos });
    let ficha = |n: &Nucleo| n.estado().memoria.fichas[&2][&Sitio::Pueblo(pueblo)].datos.estado;
    assert_eq!(ficha(&e.n), EstadoSitio::EnObra, "lo vio en obra");
    let fin = e.n.ejercito(beto).unwrap().plan.fin().unwrap();
    e.n.avanzar_hasta(fin.max(completa_en) + MIN);
    assert!(e.pueblo(pueblo).activo());
    assert_eq!(ficha(&e.n), EstadoSitio::EnObra, "se recuerda como estaba cuando se vio, no como está");
}

#[test]
fn el_pueblo_ajeno_se_recuerda_como_una_ciudad_y_se_olvida_cuando_se_vuelve_a_mirar_su_sitio_y_ya_no_esta() {
    use contrato::v1::{entidad::Cuerpo, TipoEntidad};
    use nucleo::memoria::Sitio;
    use nucleo::proyeccion::vista::{Mirada, Perspectiva};
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let pueblo = e.pueblo_levantado();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    // Una columna de F2 (un héroe solo: ve 15) espera a 10 u del pueblo, fuera de lo que ocupa cualquier plaza (allí se quedaría en su contorno), y se va lejos.
    let plazas: Vec<(Punto, i64)> = e.n.estado().asentamientos.values().map(|a| (a.posicion, e.n.radio_de_plaza(a))).collect();
    let libre = |q: &Punto| plazas.iter().all(|&(c, r)| q.dist(c) > r + 1_000);
    let tierra = |r: i64| (0..36).map(|g| comun::real::hacia(sitio, r, (g * 10) as i32)).find(|q| m.0.transitable_en(q.x, q.y) && libre(q)).expect("tierra");
    let (junto, lejos) = (tierra(10_000), tierra(60_000));
    let col = e.columna("beto", 2, junto);
    e.avanzar(MIN);
    e.ok("beto", Comando::MarcharA { ejercito: col, destino: lejos });
    let fin = e.n.ejercito(col).unwrap().plan.fin().unwrap();
    e.n.avanzar_hasta(fin + MIN);
    let ficha = e.n.estado().memoria.fichas[&2][&Sitio::Pueblo(pueblo)].clone();
    assert_eq!((ficha.datos.faccion, ficha.datos.posicion), (1, sitio), "lo vio al pasar y lo recuerda");
    let id = nucleo::proyeccion::ids::pueblo(pueblo);
    let recordado = |n: &Nucleo| {
        let rect = vision::Rect { min: Punto::new(0, 0), max: Punto::new(2_667_000, 2_000_000) };
        Mirada::de(n, Perspectiva::Faccion(2)).contenido(None, rect, &Default::default()).into_iter().filter_map(|v| v.cuerpo()).find(|c| matches!(c, Cuerpo::FichaConocida(f) if f.asentamiento_id == id))
    };
    let Some(Cuerpo::FichaConocida(f)) = recordado(&e.n) else { panic!("la vista lo recuerda") };
    assert_eq!((f.tipo, f.faccion_id.as_str(), f.nivel, f.radio_potencial, f.estado), (TipoEntidad::Pueblo as i32, "f-1", 0, None, contrato::v1::EstadoSitio::SitioActivo as i32));

    // Ana lo destruye: mientras F2 no vuelva a mirar el sitio, la foto vieja se queda.
    e.ok("ana", Comando::DestruirPueblo { pueblo });
    assert!(e.n.estado().memoria.fichas[&2].contains_key(&Sitio::Pueblo(pueblo)));
    assert!(recordado(&e.n).is_some());
    // La columna vuelve a su sitio: ya no está, y se olvida (una ciudad que no existe no es vieja, es falsa).
    e.ok("beto", Comando::MarcharA { ejercito: col, destino: junto });
    let fin = e.n.ejercito(col).unwrap().plan.fin().unwrap();
    e.n.avanzar_hasta(fin + MIN);
    assert!(e.n.estado().memoria.fichas.get(&2).is_none_or(|f| !f.contains_key(&Sitio::Pueblo(pueblo))), "olvidado");
    assert!(recordado(&e.n).is_none());
}

/// Un asedio con números se resuelve al acabar su convocatoria de 30 s (calibración del sistema 4, M8): deja pasar las que haya abiertas.
fn tras_la_convocatoria(n: &mut Nucleo) {
    let fin = n.batallas_activas().filter_map(|b| b.convocatoria_hasta).max();
    if let Some(h) = fin {
        n.avanzar_hasta(h);
    }
}

/// Deja pasar el día de protección con que nace la plaza (Doc 1.2): después se la puede asediar.
fn sin_proteccion(n: &mut Nucleo, plaza: u64) {
    if let Some(h) = n.protegida_hasta(plaza) {
        let t = h.max(n.ahora());
        n.avanzar_hasta(t);
    }
}


// ───────────────────────────── 8. La aldea agrícola y su rebaño (mecánicas 50 y 51, 2026-10-27) ─────────────────────────────

impl Escenario {
    /// Una columna de Ana en la puerta del pueblo con lo que le falta a su obra (o a su mejora), que lo entrega.
    fn entregar_lo_que_falta(&mut self, pueblo: u64) {
        let sitio = self.n.posicion_de_pueblo(pueblo).unwrap();
        let col = self.columna("ana", 1, sitio);
        for (recurso, cantidad) in self.pueblo(pueblo).falta() {
            self.ok("admin", Comando::DarSuministro { ejercito: col, recurso, cantidad });
        }
        self.ok("ana", Comando::EntregarMateriales { ejercito: col, pueblo });
    }
}

#[test]
fn las_aldeas_van_por_anillos_las_del_cupo_del_nivel_1_hasta_30_u_y_la_siguiente_en_el_anillo_que_suma_el_nivel_2() {
    let m = con_mundo!();
    // Decisión del autor del 2026-10-31: la aldea número k va en el anillo que añade a la zona el primer nivel cuyo cupo llega a k, para que no se levanten
    // todas juntas. Con el cupo 2 / 3 / 4 / 5 / 6 y los techos 30 / 50 / 70 / 80 / 90 u (desde el 2026-11-23), las dos primeras hasta 30 u y la tercera de 30 a 50 u.
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let centro = e.n.estado().asentamientos[&plaza].posicion;
    // Cada punto que propone el panel sale de la tabla entera de seno y coseno, no de la de la máquina: el mismo en Windows y en Linux (revisión del 2026-11-29).
    let separacion = e.n.estado().reglas.economia.datos.pueblos.aldea.separacion_a_plaza;
    let en_la_tabla = |punto: Punto| {
        (0..200).flat_map(|k| (0..24).map(move |g| (separacion + 500 + k * 500, g))).any(|(d, g)| {
            let (co, se) = trazado::cos_sen_1000(g * 15);
            punto == Punto::new(centro.x + d * i64::from(co) / 1000, centro.y + d * i64::from(se) / 1000)
        })
    };
    let mut puestas = vec![];
    for k in 1..=2 {
        let punto = e.n.sitio_de_aldea(plaza, Cultivo::Trigo).expect("hay tierra fértil a 30 u o menos");
        assert!(centro.dist(punto) <= 30_000, "la aldea {k} va a 30 u o menos: {}", centro.dist(punto));
        e.ok("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Trigo });
        puestas.push(punto);
    }
    // La tercera ya no cabe en el primer anillo: el anillo se mira antes que la cercanía a las otras aldeas, y el rechazo no deja rastro.
    let rastro = e.n.hash_estado();
    assert_eq!(e.rechazada("ana", Comando::MarcarAldea { asentamiento: plaza, punto: puestas[0], cultivo: Cultivo::Trigo }), rechazos::PUEBLO_FUERA_DE_SU_ANILLO);
    assert_eq!(e.n.hash_estado(), rastro);
    let punto = e.n.sitio_de_aldea(plaza, Cultivo::Trigo).expect("hay tierra fértil de 30 a 50 u");
    let d = centro.dist(punto);
    assert!(d > 30_000 && d <= 50_000, "el panel propone el anillo del nivel 2: {d}");
    e.ok("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Trigo });
    assert_eq!(e.n.pueblos_de(plaza).iter().filter(|p| p.es_aldea()).count(), 3);
    puestas.push(punto);
    assert!(puestas.iter().all(|&p| en_la_tabla(p)), "{puestas:?}");
}

/// Los puntos transitables del entorno de `centro` (anillos de 0,5 u y 24 rumbos, desde 15,5 u, donde ya caben aldeas) cuya fertilidad en las capas de trigo y de vid (u8, en ese orden) cumple `vale`.
fn puntos_con_capas(m: &Mundo, centro: Punto, vale: impl Fn(u8, u8) -> bool) -> Vec<Punto> {
    (0..24)
        .flat_map(|k| (0..30).map(move |g| (15_500 + k * 500, g)))
        .map(|(d, g)| {
            comun::real::hacia(centro, d as i64, (g * 15) as i32)
        })
        .filter(|q| m.transitable_en(q.x, q.y) && vale(m.fertilidad_en(q.x, q.y).unwrap_or(0), m.fertilidad_vid_en(q.x, q.y).unwrap_or(0)))
        .collect()
}

/// Un sitio de plaza con tierra para la vid y para la oliva en el primer anillo de aldeas (de 15,5 a 26 u): la oliva es escasa en el mundo (la capa del generador la
/// pone en pocos sitios), así que no toda plaza tiene donde plantar una aldea de oliva.
fn con_vid_y_oliva(m: &Mundo) -> impl Fn(Punto) -> bool + '_ {
    move |c| {
        let hay = |capa: fn(&Mundo, i64, i64) -> Option<u8>| {
            (0..24).flat_map(|k| (0..24).map(move |g| (15_500 + k * 450, g))).any(|(d, g)| {
                let q = comun::real::hacia(c, d as i64, (g * 15) as i32);
                m.transitable_en(q.x, q.y) && capa(m, q.x, q.y).is_some_and(|f| f >= 77)
            })
        };
        hay(Mundo::fertilidad_vid_en) && hay(Mundo::fertilidad_oliva_en)
    }
}

#[test]
fn la_vid_y_la_oliva_piden_el_nivel_de_su_cultivo_en_alguna_plaza_de_la_faccion() {
    let m = con_mundo!();
    // PUEBLOS_EXTRACTORES.aldea.cultivos: la vid desde el nivel 3 y la oliva desde el 4, en alguna plaza de la Facción (aquí, la única es la madre).
    let mut e = montar_donde(Nucleo::nuevo(arranque(m, 7)), m, 2, con_vid_y_oliva(&m.0));
    let plaza = e.plaza;
    let marcar = |e: &mut Escenario, cultivo: Cultivo| {
        let punto = e.n.sitio_de_aldea(plaza, cultivo).expect("hay tierra fértil para el cultivo en la zona");
        Comando::MarcarAldea { asentamiento: plaza, punto, cultivo }
    };
    let rastro = e.n.hash_estado();
    for cultivo in [Cultivo::Vid, Cultivo::Oliva] {
        let c = marcar(&mut e, cultivo);
        assert_eq!(e.rechazada("ana", c), rechazos::PUEBLO_CULTIVO_BLOQUEADO, "con la Facción en el nivel 2");
    }
    assert_eq!(e.n.hash_estado(), rastro, "el rechazo no deja rastro");
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 3 });
    let c = marcar(&mut e, Cultivo::Oliva);
    assert_eq!(e.rechazada("ana", c), rechazos::PUEBLO_CULTIVO_BLOQUEADO, "la oliva sigue bloqueada en el nivel 3");
    let c = marcar(&mut e, Cultivo::Vid);
    e.ok("ana", c);
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 4 });
    let c = marcar(&mut e, Cultivo::Oliva);
    e.ok("ana", c);
    let cultivos: Vec<_> = e.n.pueblos_de(plaza).iter().filter_map(|p| p.cultivo()).collect();
    assert_eq!(cultivos, vec![Cultivo::Vid, Cultivo::Oliva]);
}

/// Funda otra plaza de Ana (F1) lejos de las que hay, en la rejilla de 31 u, y devuelve su id.
fn otra_plaza_de_la_faccion(e: &mut Escenario, m: &Mundo) -> u64 {
    let (ancho, alto) = m.tamano();
    let paso = 31_000;
    // El cap de plazas de la Facción sube con su nivel (la Facción de nivel 1 solo tiene una).
    e.ok("admin", Comando::FijarNivelFaccion { faccion: 1, nivel: 3 });
    for y in (paso..alto).step_by(paso as usize) {
        for x in (paso..ancho).step_by(paso as usize) {
            let p = Punto::new(x, y);
            if !e.n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde) {
                continue;
            }
            let col = e.columna("ana", 1, p);
            e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
            let r = e.ord("ana", Comando::Fundar { ejercito: col });
            if r.aceptada() {
                return r.creadas[0];
            }
        }
    }
    panic!("no cabe otra plaza en la rejilla");
}

#[test]
fn el_cultivo_lo_desbloquea_la_plaza_de_mayor_nivel_de_la_faccion_aunque_la_madre_sea_de_nivel_2() {
    let m = con_mundo!();
    // Decisión del autor del 2026-11-09: el nivel que cuenta es el alcanzado por cualquier plaza de la Facción, no el de la madre.
    let mut e = montar_donde(Nucleo::nuevo(arranque(m, 7)), m, 2, con_vid_y_oliva(&m.0));
    let (madre, rastro) = (e.plaza, e.n.hash_estado());
    let marcar = |e: &mut Escenario, cultivo: Cultivo| {
        let punto = e.n.sitio_de_aldea(madre, cultivo).expect("hay tierra fértil para el cultivo en la zona");
        Comando::MarcarAldea { asentamiento: madre, punto, cultivo }
    };
    let c = marcar(&mut e, Cultivo::Vid);
    assert_eq!(e.rechazada("ana", c), rechazos::PUEBLO_CULTIVO_BLOQUEADO, "ninguna plaza de la Facción llega al nivel 3");
    assert_eq!(e.n.hash_estado(), rastro);
    // Otra plaza de la misma Facción sube al nivel 3: la vid se abre a la madre de nivel 2, y la oliva (nivel 4) sigue cerrada.
    let hermana = otra_plaza_de_la_faccion(&mut e, &m.0);
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: hermana, nivel: 3 });
    assert_eq!(e.n.estado().asentamientos[&madre].nivel(), 2, "la madre sigue en el nivel 2");
    let c = marcar(&mut e, Cultivo::Oliva);
    assert_eq!(e.rechazada("ana", c), rechazos::PUEBLO_CULTIVO_BLOQUEADO, "la oliva pide el nivel 4");
    let c = marcar(&mut e, Cultivo::Vid);
    e.ok("ana", c);
    assert_eq!(e.n.pueblos_de(madre).iter().filter_map(|p| p.cultivo()).collect::<Vec<_>>(), vec![Cultivo::Vid]);
    // Con el nivel 4 en la hermana, la oliva también.
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: hermana, nivel: 4 });
    let c = marcar(&mut e, Cultivo::Oliva);
    e.ok("ana", c);
    assert_eq!(e.n.pueblos_de(madre).iter().filter_map(|p| p.cultivo()).collect::<Vec<_>>(), vec![Cultivo::Vid, Cultivo::Oliva]);
}

#[test]
fn el_nivel_de_otra_faccion_no_desbloquea_el_cultivo() {
    let m = con_mundo!();
    let mut e = montar_donde(Nucleo::nuevo(arranque(m, 7)), m, 2, con_vid_y_oliva(&m.0));
    let madre = e.plaza;
    let (ancho, alto) = m.0.tamano();
    let ajena = (1..).map(|k| k * 31_000).take_while(|&x| x < ancho).find_map(|x| {
        let col = e.columna("beto", 2, Punto::new(x, alto / 2));
        e.ok("admin", Comando::DarCaravanaFundacion { ejercito: col });
        let r = e.ord("beto", Comando::Fundar { ejercito: col });
        r.aceptada().then(|| r.creadas[0])
    });
    let ajena = ajena.expect("cabe una plaza de otra Facción");
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: ajena, nivel: 4 });
    let punto = e.n.sitio_de_aldea(madre, Cultivo::Vid).expect("hay tierra para la vid");
    assert_eq!(e.rechazada("ana", Comando::MarcarAldea { asentamiento: madre, punto, cultivo: Cultivo::Vid }), rechazos::PUEBLO_CULTIVO_BLOQUEADO);
}

/// Una capa de fertilidad del mundo, como `Mundo::fertilidad_cebada_en`.
type Capa = fn(&Mundo, i64, i64) -> Option<u8>;

/// Un sitio de plaza con tierra para el cultivo de `capa` (≥ 77 de 255) en el primer anillo de aldeas (de 15,5 a 26 u).
fn con_capa(m: &Mundo, capa: Capa) -> impl Fn(Punto) -> bool + '_ {
    move |c| {
        (0..24).flat_map(|k| (0..24).map(move |g| (15_500 + k * 450, g))).any(|(d, g)| {
            let q = comun::real::hacia(c, d as i64, (g * 15) as i32);
            m.transitable_en(q.x, q.y) && capa(m, q.x, q.y).is_some_and(|f| f >= 77)
        })
    }
}

#[test]
fn la_cebada_y_el_sesamo_se_marcan_desde_los_niveles_3_y_4_con_la_fertilidad_de_su_capa() {
    let m = con_mundo!();
    // 2026-11-09: la cebada, en la tierra húmeda y alta, desde el nivel 3; el sésamo, en la húmeda y baja, desde el 4. Cada aldea mira su capa del mundo.
    let casos: [(Cultivo, Capa, u32); 2] = [(Cultivo::Cebada, Mundo::fertilidad_cebada_en, 3), (Cultivo::Sesamo, Mundo::fertilidad_sesamo_en, 4)];
    for (cultivo, capa, nivel) in casos {
        let mut e = montar_en_rejilla(Nucleo::nuevo(arranque(m, 7)), m, nivel - 1, con_capa(&m.0, capa));
        let plaza = e.plaza;
        let punto = e.n.sitio_de_aldea(plaza, cultivo).expect("hay tierra para el cultivo en la zona");
        let marcar = Comando::MarcarAldea { asentamiento: plaza, punto, cultivo };
        assert_eq!(e.rechazada("ana", marcar.clone()), rechazos::PUEBLO_CULTIVO_BLOQUEADO, "{cultivo:?} en el nivel {}", nivel - 1);
        e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel });
        let id = e.ok("ana", marcar).creadas[0];
        let asentamiento::pueblos::Sitio::Punto { fertilidad, cultivo: de_la_aldea, .. } = e.pueblo(id).sitio else { panic!("una aldea está en un punto") };
        assert_eq!((fertilidad, de_la_aldea), (capa(&m.0, punto.x, punto.y).unwrap() as i64 * 1_000_000 / 255, cultivo));
    }
}

#[test]
fn la_fertilidad_de_la_aldea_es_la_de_la_capa_de_su_cultivo() {
    let m = con_mundo!();
    // Con vid y con tierra buena para el trigo y mala para la vid en el anillo de las aldeas (unos cuantos puntos: los hay junto al río).
    let vid = con_vid_y_oliva(&m.0);
    let vale = |c: Punto| vid(c) && puntos_con_capas(&m.0, c, |trigo, vid| trigo >= 77 && vid <= 76).len() >= 8;
    // El mínimo se mira en la capa del cultivo: donde el trigo llega (≥ 77 de 255, el 30 %) y la vid no (≤ 76), la aldea de vid se rechaza y la de trigo se acepta.
    // Esos puntos suelen estar junto al río: con la orilla de la plaza a 8 u (2026-11-25) la plaza puede quedar tan cerca del cauce que todos ellos caen en él,
    // así que se prueba cada sitio de plaza que vale hasta dar con uno que tenga alguno fuera del cauce.
    let mapa = Mapa::de(&m.0);
    let sitios = (0..mapa.nodos.len())
        .filter(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre)
        .filter_map(|i| sitio_junto_a(&Nucleo::nuevo(arranque(m, 7)), &m.0, mapa.nodos[i].pos, 13_000).filter(|&p| vale(p)).map(|p| (i as u32, p)));
    let (mut e, punto) = sitios
        .take(20)
        .find_map(|(cobre, sitio)| {
            let mut e = montar_en(Nucleo::nuevo(arranque(m, 7)), mapa.clone(), 3, cobre, sitio);
            let plaza = e.plaza;
            let centro = e.n.estado().asentamientos[&plaza].posicion;
            let punto = puntos_con_capas(&m.0, centro, |trigo, vid| trigo >= 77 && vid <= 76).into_iter().find(|&punto| {
                let r = e.ord("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Vid });
                matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo == rechazos::PUEBLO_FERTILIDAD_INSUFICIENTE)
            })?;
            Some((e, punto))
        })
        .expect("hay un punto fértil para el trigo y pobre para la vid");
    let plaza = e.plaza;
    let id = e.ok("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Trigo }).creadas[0];
    let (trigo, vid) = (m.0.fertilidad_en(punto.x, punto.y).unwrap() as i64, m.0.fertilidad_vid_en(punto.x, punto.y).unwrap() as i64);
    assert!(trigo > vid);
    let asentamiento::pueblos::Sitio::Punto { fertilidad, .. } = e.pueblo(id).sitio else { panic!("una aldea está en un punto") };
    assert_eq!(fertilidad, trigo * 1_000_000 / 255, "la aldea de trigo guarda la fertilidad de la capa del trigo");
    // La de vid guarda la de la capa de la vid, en el sitio que propone el panel (el más fértil de esa capa).
    e.ok("admin", Comando::DestruirPueblo { pueblo: id });
    let punto = e.n.sitio_de_aldea(plaza, Cultivo::Vid).expect("hay tierra para la vid");
    let id = e.ok("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Vid }).creadas[0];
    let asentamiento::pueblos::Sitio::Punto { fertilidad, cultivo, .. } = e.pueblo(id).sitio else { panic!("una aldea está en un punto") };
    assert_eq!((fertilidad, cultivo), (m.0.fertilidad_vid_en(punto.x, punto.y).unwrap() as i64 * 1_000_000 / 255, Cultivo::Vid));
}

#[test]
fn la_aldea_de_vid_da_uva_no_tiene_corrales_y_su_carro_lleva_uva() {
    let m = con_mundo!();
    let mut e = montar_donde(Nucleo::nuevo(arranque(m, 7)), m, 3, con_vid_y_oliva(&m.0));
    let plaza = e.plaza;
    let id = comun::levantar_aldea_de(&mut e.n, "ana", plaza, Cultivo::Vid).expect("hay tierra para la vid en la zona");
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(id).estado else { panic!("con todo entregado, en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    assert!(e.pueblo(id).activo());
    assert!(e.pueblo(id).rebano.is_none(), "una aldea de vid no cría");
    e.avanzar(3 * MIN);
    let p = e.pueblo(id);
    assert!(p.almacen.cantidad(Uva) > 0, "sus granjas dan uva");
    assert_eq!((p.almacen.cantidad(Trigo), p.almacen.cantidad(Piel), p.almacen.cantidad(Leche)), (0, 0, 0));
    assert_eq!(p.recursos(&e.n.estado().reglas.economia.datos), vec![Uva]);
    let vista = nucleo::proyeccion::propios::pueblo(&e.n, plaza, p);
    assert_eq!(vista.almacen_por_recurso.keys().map(String::as_str).collect::<Vec<_>>(), vec!["uva"]);
    // Su carro sale lleno de uva y la trae a la madre.
    let limite = e.n.ahora() + 12 * HORA;
    while !e.n.economia(plaza).unwrap().ingresos_acarreo.iter().any(|i| i.recurso == Uva) {
        e.avanzar(10 * MIN);
        assert!(e.n.ahora() < limite, "el carro debería haber traído uva");
    }
    assert!(e.n.economia(plaza).unwrap().ingresos_acarreo.iter().all(|i| i.recurso == Uva), "solo uva");
}

#[test]
fn la_aldea_se_marca_en_tierra_fertil_la_ganadera_nace_con_su_rebano_y_sus_carros_llevan_trigo_y_ganado_a_la_madre() {
    let m = con_mundo!();
    let ajustes = Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() };
    let dir = tempfile::tempdir().unwrap();
    let n = Nucleo::con_persistencia(Arranque { ajustes: ajustes.clone(), ..arranque(m, 7) }, dir.path(), Default::default()).unwrap();
    // Un sitio con tierra pobre en algún punto de su zona de nivel 2 (de 3,5 a 15 u), para probar el rechazo.
    let pobre_cerca = |c: Punto| (0..24).flat_map(|k| (0..24).map(move |g| (3_500 + k * 500, g))).any(|(d, g)| {
        let q = comun::real::hacia(c, d as i64, (g * 15) as i32);
        m.0.transitable_en(q.x, q.y) && m.0.fertilidad_en(q.x, q.y).is_some_and(|f| f <= 76)
    });
    let mut e = montar_donde(n, m, 2, pobre_cerca);
    let plaza = e.plaza;
    let centro = e.n.estado().asentamientos[&plaza].posicion;
    // Junto a la plaza, fuera de la zona, o en tierra pobre: no.
    assert_eq!(e.rechazada("ana", Comando::MarcarAldea { asentamiento: plaza, punto: Punto::new(centro.x + 1_000, centro.y), cultivo: Cultivo::Trigo }), rechazos::PUEBLO_DEMASIADO_CERCA);
    assert_eq!(e.rechazada("ana", Comando::MarcarAldea { asentamiento: plaza, punto: Punto::new(centro.x + 400_000, centro.y), cultivo: Cultivo::Trigo }), rechazos::PUEBLO_FUERA_DE_LA_ZONA);
    let pobre = (0..24).flat_map(|k| (0..24).map(move |g| (3_500 + k * 500, g))).any(|(d, g)| {
        let punto = comun::real::hacia(centro, d as i64, (g * 15) as i32);
        // Solo donde el artefacto dice que la tierra es pobre: en uno fértil se marcaría la aldea.
        if !m.0.transitable_en(punto.x, punto.y) || m.0.fertilidad_en(punto.x, punto.y).is_none_or(|f| f > 76) {
            return false;
        }
        let r = e.ord("ana", Comando::MarcarAldea { asentamiento: plaza, punto, cultivo: Cultivo::Trigo });
        matches!(r.resultado, Resultado::Rechazada { codigo, .. } if codigo == rechazos::PUEBLO_FERTILIDAD_INSUFICIENTE)
    });
    assert!(pobre, "en la tierra pobre de la zona no se marca la aldea");
    assert!(e.n.pueblos_de(plaza).is_empty(), "los rechazos no dejan rastro");

    let id = comun::levantar_aldea(&mut e.n, "ana", plaza).expect("hay tierra fértil en la zona");
    // (Con persistencia, la crónica no se lee desde el principio: se miran los estados.)
    let p = e.pueblo(id);
    assert!(p.es_aldea() && p.nodo().is_none() && p.rebano.is_none());
    let EstadoPueblo::EnObra { completa_en } = p.estado else { panic!("con todo entregado, en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    let p = e.pueblo(id);
    assert!(p.activo());
    assert!(p.rebano.is_none(), "la de trigo no tiene corrales ni rebaño (2026-11-11)");
    // La ganadera (2026-11-11), en la misma tierra: nace con el pie de cría de su corral.
    let id = comun::levantar_aldea_de(&mut e.n, "ana", plaza, Cultivo::Ganado).expect("hay sitio para la ganadera en la zona");
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(id).estado else { panic!("con todo entregado, en obra") };
    // Su obra dice su cultivo (2026-12-09): el cliente la pintaba como la de trigo.
    let obra = nucleo::proyeccion::propios::obra_de_pueblo(&e.n, plaza, e.pueblo(id)).expect("la aldea en obra es una obra de mapa");
    assert_eq!((obra.tipo, obra.cultivo.as_deref()), (contrato::v1::TipoObra::ObraAldea as i32, Some("ganado")));
    e.n.avanzar_hasta(completa_en + MIN);
    let p = e.pueblo(id);
    assert!(p.activo() && p.cultivo() == Some(Cultivo::Ganado));
    assert_eq!(p.rebano.as_ref().map(|r| (r.especie.as_str(), r.cabezas / 1_000)), Some(("vacuno", 20)), "nace con el pie de cría de su corral");
    assert!(e.n.economia(plaza).unwrap().aldeas_activas() == 2);
    // El rebaño se ve también desde fuera, sin el almacén ni el nivel (decisión del autor del 2026-11-25).
    let Some(contrato::v1::entidad::Cuerpo::Pueblo(fuera)) = nucleo::proyeccion::vista::pueblo_desde_dentro(&e.n, plaza, id, false) else { panic!("la aldea se ve desde dentro") };
    assert_eq!((fuera.rebano_especie.as_deref(), fuera.rebano_cabezas, fuera.nivel_aldea, fuera.almacen_por_recurso.is_empty()), (Some("vacuno"), p.rebano.as_ref().map(|r| r.cabezas), None, true));

    // El carro de la de trigo sale con trigo y el de la ganadera con la leche del rebaño y, cuando este pasa del pie de cría, también con piel y
    // carne; los cuatro entran en el almacén de la madre.
    let limite = e.n.ahora() + 12 * HORA;
    let trae = |e: &Escenario, r: Recurso| e.n.economia(plaza).unwrap().ingresos_acarreo.iter().any(|i| i.recurso == r);
    while !([Trigo, Piel, Carne, Leche].iter().all(|&r| trae(&e, r))) {
        e.avanzar(10 * MIN);
        assert!(e.n.ahora() < limite, "el carro debería haber traído trigo, piel, carne y leche: {:?}", e.n.economia(plaza).unwrap().ingresos_acarreo);
    }

    // Sube de nivel con otra obra de mapa: sigue produciendo mientras espera los materiales.
    e.ok("ana", Comando::MejorarAldea { pueblo: id });
    assert!(matches!(e.pueblo(id).mejora, Some(EstadoPueblo::Pendiente { .. })));
    assert_eq!(e.rechazada("ana", Comando::MejorarAldea { pueblo: id }), rechazos::PUEBLO_MEJORA_EN_CURSO);
    assert!(e.pueblo(id).activo());
    e.entregar_lo_que_falta(id);
    let Some(EstadoPueblo::EnObra { completa_en }) = e.pueblo(id).mejora.clone() else { panic!("la mejora, en obra") };

    // Una foto con la mejora en obra y el rebaño criando recupera el mismo mundo.
    e.n.foto_ahora();
    e.avanzar(10 * MIN);
    let (hash, cuenta, ahora) = (e.n.hash_estado(), e.cuenta, e.n.ahora());
    e.n.apagar().unwrap();
    let n = Nucleo::con_persistencia(Arranque { ajustes, ..arranque(m, 7) }, dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), hash, "foto + registro reconstruyen la aldea, su mejora y su rebaño");
    let mut e = Escenario { n, plaza, cobre: e.cobre, mapa: e.mapa.clone(), cuenta };
    assert_eq!(e.n.ahora(), ahora);
    e.n.avanzar_hasta(completa_en);
    assert_eq!(e.pueblo(id).nivel, 2);
    assert_eq!(e.pueblo(id).mejora, None);
    assert_eq!(e.n.pueblo(id).map(|(madre, _)| madre), Some(plaza));
    e.n.apagar().unwrap();
}

// ───────────────────────────── 9. Dentro del pueblo: guarnición, almacén local, escolta y mejora (§14.0.1, 2026-10-29) ─────────────────────────────

use militar::catalogo::Tropa;
use militar::escuadra::Contenedor;

/// Liderazgo de una escuadra de `tropa`.
fn coste(tropa: Tropa) -> i64 {
    militar::liderazgo::coste(&militar::Reglas::cargar(), tropa)
}

impl Escenario {
    /// Una orden sin el andamiaje de [`Escenario::peticion`]: pasa la autorización real aunque la cuenta tenga héroes de la Facción dueña.
    fn real(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let (t, p) = (self.n.ahora(), Peticion::nueva(actor, &format!("o{}", self.cuenta), c));
        self.n.aplicar_en(t, p)
    }
    fn milicia(&mut self, heroe: u64) -> u64 {
        self.ok("admin", Comando::DarEscuadra { heroe, tropa: Tropa::MiliciaLanceros, cantidad: 25 }).creadas[0]
    }
    fn contenedor(&self, heroe: u64, escuadra: u64) -> Contenedor {
        self.n.heroe(heroe).unwrap().heroe.escuadra(escuadra).unwrap().contenedor
    }
    fn en_columna(&self, columna: u64) -> Vec<u64> {
        self.n.ejercito(columna).unwrap().columna.escuadras.clone()
    }
}

#[test]
fn dentro_un_ciudadano_de_la_faccion_deja_escuadras_de_su_columna_de_guarnicion_con_su_cupo_y_las_recoge() {
    let m = con_mundo!();
    // Ana saca más milicia de la que cabe en el Liderazgo de un héroe de nivel 1 (14).
    let a = arranque(m, 7);
    let mut e = montar_con(Nucleo::nuevo(Arranque { reglas: comun::con_liderazgo_de_tope(a.reglas.clone()), ..a }), m, 2);
    let pueblo = e.pueblo_levantado();
    let cupo = e.n.cupo_de_guarnicion_de_pueblo(pueblo).unwrap();
    assert_eq!(cupo, 30, "un extractor de nivel 1");
    let caben = (cupo / coste(Tropa::MiliciaLanceros)) as usize;
    assert!(caben >= 1);
    let (c0, h0) = e.visita("ana", 1, pueblo);
    let escuadras: Vec<u64> = (0..=caben).map(|_| e.milicia(h0)).collect();
    let (_, neutral) = e.visita("neu", 3, pueblo);
    let suya = e.milicia(neutral);
    e.ok("neu", Comando::EntrarEnPueblo { pueblo, heroe: neutral });

    // Los rechazos, sin rastro.
    e.avanzar(0);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    let guarnecer = |escuadras: &[u64]| Comando::GuarnecerPueblo { heroe: h0, pueblo, escuadras: escuadras.to_vec() };
    assert_eq!(e.rechazada("neu", Comando::GuarnecerPueblo { heroe: neutral, pueblo, escuadras: vec![suya] }), rechazos::PUEBLO_FACCION_AJENA, "solo los ciudadanos de la Facción de la madre");
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 });
    e.avanzar(0);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", guarnecer(&escuadras)), rechazos::GUARNICION_SUPERA_EL_CUPO);
    assert_eq!(e.rechazada("ana", guarnecer(&[])), rechazos::SALIDA_SIN_ESCUADRAS);
    assert_eq!(e.rechazada("ana", guarnecer(&[escuadras[0], escuadras[0]])), rechazos::ESCUADRA_REPETIDA);
    assert_eq!(e.rechazada("ana", guarnecer(&[suya])), rechazos::ESCUADRA_AJENA);
    assert_eq!(e.rechazada("ana", Comando::RetirarDePueblo { heroe: h0, pueblo, escuadras: vec![escuadras[0]] }), rechazos::PUEBLO_ESCUADRA_NO_ESTA);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));

    // Las que caben en su cupo salen de la columna a la guarnición; la que sobra sigue en la columna.
    e.ok("ana", guarnecer(&escuadras[..caben]));
    assert!(escuadras[..caben].iter().all(|&s| e.contenedor(h0, s) == Contenedor::Pueblo(pueblo)));
    assert_eq!(e.en_columna(c0), vec![escuadras[caben]]);
    assert_eq!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).len(), caben);
    let h = &hechos(&e.n, "pueblo.guarnecido")[0];
    assert_eq!((dato(h, "pueblo"), dato(h, "heroe"), dato(h, "escuadras")), (pueblo as i64, h0 as i64, caben as i64));
    assert_eq!(e.rechazada("ana", guarnecer(&escuadras[caben..])), rechazos::GUARNICION_SUPERA_EL_CUPO, "el cupo es de todo lo suyo en el pueblo");
    assert_eq!(e.rechazada("ana", guarnecer(&escuadras[..1])), rechazos::PUEBLO_ESCUADRA_FUERA_DE_TU_COLUMNA);

    // El cupo es por héroe: otro ciudadano deja la suya aunque el de Ana esté lleno.
    let (_, lia) = e.visita("lia", 1, pueblo);
    let de_lia = e.milicia(lia);
    e.ok("lia", Comando::EntrarEnPueblo { pueblo, heroe: lia });
    e.ok("lia", Comando::GuarnecerPueblo { heroe: lia, pueblo, escuadras: vec![de_lia] });
    assert_eq!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).len(), caben + 1);

    // Recoge una a la columna con la que entró; la guarnición se queda aunque su héroe salga.
    e.ok("ana", Comando::RetirarDePueblo { heroe: h0, pueblo, escuadras: vec![escuadras[0]] });
    assert_eq!(e.contenedor(h0, escuadras[0]), Contenedor::Ejercito(c0));
    assert_eq!(e.en_columna(c0), vec![escuadras[caben], escuadras[0]]);
    assert_eq!(dato(&hechos(&e.n, "pueblo.guarnicion_retirada")[0], "escuadras"), 1);
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: h0 });
    e.ok("lia", Comando::SalirDePueblo { pueblo, heroe: lia });
    assert_eq!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).len(), caben);

    // Si su héroe deja la Facción de la madre, su guarnición vuelve intacta a su campamento; la de los demás se queda.
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: lia, faccion: Some(2) });
    assert_eq!(e.contenedor(lia, de_lia), Contenedor::Campamento);
    assert_eq!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).len(), caben - 1);
    // Y si el pueblo desaparece, también.
    e.ok("ana", Comando::DestruirPueblo { pueblo });
    assert!(escuadras[1..caben].iter().all(|&s| e.contenedor(h0, s) == Contenedor::Campamento));
    assert!(e.n.heroe(h0).unwrap().heroe.escuadras.iter().all(|s| s.cantidad == 25), "intactas");
}

#[test]
fn a_la_puerta_con_su_columna_tambien_se_deja_y_se_recoge_la_guarnicion_del_pueblo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let pueblo = e.pueblo_levantado();
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    let (c0, h0) = e.visita("ana", 1, pueblo);
    let suya = e.milicia(h0);
    let (_, neutral) = e.visita("neu", 3, pueblo);
    let de_neutral = e.milicia(neutral);
    let radio = e.n.estado().reglas.economia.militar.movimiento.radio_puerta;
    let borde = e.n.radio_en(sitio);
    let lejos = e.columna("leo", 1, Punto { x: sitio.x + borde + 3 * radio, y: sitio.y });
    let leo = e.n.ejercito(lejos).unwrap().columna.lider;
    let de_leo = e.milicia(leo);

    // Los rechazos, sin rastro: la columna lejos de la puerta y quien no es de la Facción de la madre.
    e.avanzar(0);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("leo", Comando::GuarnecerPueblo { heroe: leo, pueblo, escuadras: vec![de_leo] }), rechazos::HEROE_NO_ESTA_EN_EL_PUEBLO, "lejos de la puerta, no");
    assert_eq!(e.rechazada("neu", Comando::GuarnecerPueblo { heroe: neutral, pueblo, escuadras: vec![de_neutral] }), rechazos::PUEBLO_FACCION_AJENA);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));

    // A la puerta, sin entrar: la escuadra sale de su columna a la guarnición y vuelve a ella.
    e.ok("ana", Comando::GuarnecerPueblo { heroe: h0, pueblo, escuadras: vec![suya] });
    assert_eq!(e.ubicacion(h0), Ubicacion::Columna(c0), "sin entrar");
    assert_eq!(e.contenedor(h0, suya), Contenedor::Pueblo(pueblo));
    assert!(e.en_columna(c0).is_empty());
    assert_eq!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).len(), 1);
    e.ok("ana", Comando::RetirarDePueblo { heroe: h0, pueblo, escuadras: vec![suya] });
    assert_eq!(e.contenedor(h0, suya), Contenedor::Ejercito(c0));
    assert_eq!(e.en_columna(c0), vec![suya]);
    assert!(e.n.guarnicion_de_jugadores_de_pueblo(pueblo).is_empty());
}

#[test]
fn dentro_se_deja_en_el_almacen_local_solo_lo_que_produce_el_pueblo_y_se_carga_lo_que_haya_hasta_llenar_el_carro() {
    let m = con_mundo!();
    // Con el almacén local del tamaño del carro de la columna (500, el de antes del 2026-11-05), para dejarlo lleno de una vez y cargarlo entero.
    let mut a = arranque(m, 7);
    std::sync::Arc::make_mut(&mut a.reglas.economia.datos).pueblos.capacidad_almacen = 500_000;
    let mut e = montar_con(Nucleo::nuevo(a), m, 2);
    let pueblo = e.pueblo_levantado();
    let carro = e.pueblo(pueblo).carro.unwrap();
    let capacidad = e.n.estado().reglas.economia.datos.pueblos.capacidad_almacen;
    let (c0, h0) = e.visita("ana", 1, pueblo);
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Cobre, cantidad: capacidad });
    let dejar = |recurso, cantidad| Comando::DejarEnPueblo { heroe: h0, pueblo, recurso, cantidad };
    let cargar = |recurso, cantidad| Comando::CargarDePueblo { heroe: h0, pueblo, recurso, cantidad };
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 });
    e.avanzar(0);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", dejar(Madera, 1_000)), rechazos::PUEBLO_RECURSO_AJENO, "solo se deja lo que produce el pueblo");
    assert_eq!(e.rechazada("ana", dejar(Cobre, 0)), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!(e.rechazada("ana", cargar(Madera, 1_000)), rechazos::PUEBLO_NADA_QUE_CARGAR);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash));

    // Con el carro de acarreo en casa, dejar hasta llenar el almacén lo hace salir con todo.
    let habia = e.pueblo(pueblo).almacen.cantidad(Cobre);
    assert_eq!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::Disponible, "en casa");
    e.ok("ana", dejar(Cobre, capacidad));
    let h = &hechos(&e.n, "pueblo.dejado")[0];
    assert_eq!((dato(h, "cantidad"), dato(h, "heroe")), (capacidad - habia, h0 as i64));
    assert_eq!(e.carga(c0).get(&Cobre).copied().unwrap_or(0), habia, "lo que no cupo se queda en el carro");
    assert_eq!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::EnTransito, "el almacén lleno hace salir el carro");
    assert_eq!(e.pueblo(pueblo).almacen.cantidad(Cobre), 0);

    // Sin el carro en casa se llena y se queda lleno.
    let falta = capacidad - habia;
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Cobre, cantidad: falta });
    e.ok("ana", dejar(Cobre, 2 * capacidad));
    assert_eq!(e.pueblo(pueblo).almacen.cantidad(Cobre), capacidad);
    assert!(e.carga(c0).is_empty());
    assert_eq!(e.rechazada("ana", dejar(Cobre, 1_000)), rechazos::PUEBLO_NADA_QUE_DEJAR);
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Cobre, cantidad: 1_000 });
    assert_eq!(e.rechazada("ana", dejar(Cobre, 1_000)), rechazos::PUEBLO_ALMACEN_SIN_SITIO);

    // Se carga lo que haya hasta donde quepa en el carro de la columna.
    e.ok("ana", cargar(Cobre, 2 * capacidad));
    assert_eq!(e.carga(c0)[&Cobre], capacidad, "el carro de la columna admite lo mismo que el almacén");
    assert_eq!(e.pueblo(pueblo).almacen.cantidad(Cobre), 1_000);
    assert_eq!(dato(&hechos(&e.n, "pueblo.cargado")[0], "cantidad"), capacidad - 1_000);
    assert_eq!(e.rechazada("ana", cargar(Cobre, 1_000)), rechazos::CARRO_LLENO);
    // Y sale con ello.
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: h0 });
    assert_eq!(e.carga(c0)[&Cobre], capacidad);
    // A la puerta (2026-11-19) se carga y se deja como dentro (aquí ya no cabe nada en el carro; en el almacén, lo que se sacó).
    assert_eq!(e.rechazada("ana", cargar(Cobre, 1_000)), rechazos::CARRO_LLENO, "a la puerta vale: lo que falla es el sitio del carro");
    e.ok("ana", dejar(Cobre, 1_000));
    assert_eq!((e.carga(c0)[&Cobre], e.pueblo(pueblo).almacen.cantidad(Cobre)), (capacidad - 1_000, 2_000), "a la puerta se deja");
}

/// Revisión del 2026-11-29 (hallazgo 1): el almacén del pueblo solo mueve unidades enteras y el carro gana o pierde lo mismo que él. Antes
/// `CargarDePueblo { cantidad: 999 }` sacaba 0 del pueblo y metía 999 en el carro, y `DejarEnPueblo { cantidad: 1500 }` metía 1 y quitaba 1,5.
#[test]
fn cargar_y_dejar_en_un_pueblo_con_fracciones_no_crea_ni_destruye_mercancia() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let pueblo = e.pueblo_levantado();
    let (c0, h0) = e.visita("ana", 1, pueblo);
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Cobre, cantidad: 3_000 });
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 });
    e.avanzar(0);
    let suma = |e: &Escenario| e.carga(c0).get(&Cobre).copied().unwrap_or(0) + e.pueblo(pueblo).almacen.cantidad(Cobre);
    let total = suma(&e);
    e.ok("ana", Comando::DejarEnPueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 1_500 });
    assert_eq!((e.carga(c0)[&Cobre], suma(&e)), (2_000, total), "deja una unidad y el carro pierde una");
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", Comando::CargarDePueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 999 }), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!(e.rechazada("ana", Comando::DejarEnPueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 999 }), rechazos::CANTIDAD_NO_POSITIVA);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash), "menos de una unidad no deja rastro");
    e.ok("ana", Comando::CargarDePueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 1_999 });
    assert_eq!((e.carga(c0)[&Cobre], suma(&e)), (3_000, total), "carga una unidad y el carro gana una");
}

#[test]
fn dentro_un_ciudadano_de_la_faccion_escolta_el_carro_de_acarreo_con_escuadras_de_su_columna_y_se_las_lleva_al_quitarla() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    // El cupo de escolta es el del Mercado de la madre, como desde la plaza.
    e.dar(Madera, 350_000);
    e.ok("ana", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
    e.avanzar(9 * HORA);
    let pueblo = e.pueblo_levantado();
    let carro = e.pueblo(pueblo).carro.unwrap();
    // Carla no reside en la madre: le basta con ser de su Facción y estar dentro con su columna.
    let (c0, carla) = e.visita("carla", 1, pueblo);
    let escuadra = e.milicia(carla);
    let (_, neutral) = e.visita("neu", 3, pueblo);
    let suya = e.milicia(neutral);
    e.ok("neu", Comando::EntrarEnPueblo { pueblo, heroe: neutral });
    assert_eq!(e.rechazada("neu", Comando::AsignarEscolta { caravana: carro, heroe: neutral, escuadras: vec![suya] }), rechazos::PUEBLO_FACCION_AJENA);
    e.ok("carla", Comando::EntrarEnPueblo { pueblo, heroe: carla });
    e.ok("carla", Comando::AsignarEscolta { caravana: carro, heroe: carla, escuadras: vec![escuadra] });
    assert_eq!(e.n.caravana(carro).unwrap().escolta.iter().map(|x| x.id).collect::<Vec<_>>(), vec![escuadra]);
    assert_eq!(e.contenedor(carla, escuadra), Contenedor::Escolta(carro));
    assert!(e.en_columna(c0).is_empty());
    // Al quitarla desde dentro vuelve a la columna con la que entró, no a un campamento.
    e.ok("carla", Comando::QuitarEscolta { caravana: carro, heroe: carla, escuadras: None });
    assert!(e.n.caravana(carro).unwrap().escolta.is_empty());
    assert_eq!(e.contenedor(carla, escuadra), Contenedor::Ejercito(c0));
    assert_eq!(e.en_columna(c0), vec![escuadra]);
}

#[test]
fn el_gobernador_o_el_maestro_de_obras_de_la_madre_mejora_la_aldea_desde_dentro_y_sube_su_cupo_de_guarnicion() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let aldea = comun::levantar_aldea(&mut e.n, "ana", plaza).expect("hay tierra fértil en la zona");
    let EstadoPueblo::EnObra { completa_en } = e.pueblo(aldea).estado else { panic!("con todo entregado, en obra") };
    e.n.avanzar_hasta(completa_en + MIN);
    assert_eq!(e.n.cupo_de_guarnicion_de_pueblo(aldea), Some(30));
    // Mara reside en la madre y es su Maestra de Obras; fuera de la plaza solo puede mandarlo dentro de la aldea.
    let (_, mara) = e.visita("mara", 1, aldea);
    e.ok("admin", Comando::FijarResidencia { heroe: mara, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    let mejorar = Comando::MejorarAldea { pueblo: aldea };
    assert_eq!(codigo(&e.real("mara", mejorar.clone())), rechazos::NO_AUTORIZADO, "sin cargo, no");
    e.ok("mara", Comando::EntrarEnPueblo { pueblo: aldea, heroe: mara });
    assert_eq!(codigo(&e.real("mara", mejorar.clone())), rechazos::NO_AUTORIZADO, "dentro y sin cargo, tampoco");
    e.ok("mara", Comando::SalirDePueblo { pueblo: aldea, heroe: mara });
    e.ok("admin", Comando::AsignarCargoLocal { heroe: mara, asentamiento: plaza, cargo: asentamiento::Cargo::MaestroObras, designado: mara });
    assert_eq!(codigo(&e.real("mara", mejorar.clone())), rechazos::NO_AUTORIZADO, "con cargo pero fuera de la plaza y de la aldea, no");
    e.ok("mara", Comando::EntrarEnPueblo { pueblo: aldea, heroe: mara });
    let r = e.real("mara", mejorar);
    assert!(r.aceptada(), "{r:?}");
    assert!(matches!(e.pueblo(aldea).mejora, Some(EstadoPueblo::Pendiente { .. })));
    // En la aldea se deja trigo (o ganado), no lo que no produce.
    let col = e.n.heroe(mara).unwrap().columna.unwrap();
    e.ok("admin", Comando::DarSuministro { ejercito: col, recurso: Trigo, cantidad: 10_000 });
    assert_eq!(e.rechazada("mara", Comando::DejarEnPueblo { heroe: mara, pueblo: aldea, recurso: Cobre, cantidad: 1_000 }), rechazos::PUEBLO_RECURSO_AJENO);
    e.ok("mara", Comando::DejarEnPueblo { heroe: mara, pueblo: aldea, recurso: Trigo, cantidad: 10_000 });
    // Con la mejora hecha, el cupo de guarnición de cada héroe sube 15.
    e.entregar_lo_que_falta(aldea);
    let Some(EstadoPueblo::EnObra { completa_en }) = e.pueblo(aldea).mejora.clone() else { panic!("la mejora, en obra") };
    e.n.avanzar_hasta(completa_en);
    assert_eq!(e.pueblo(aldea).nivel, 2);
    assert_eq!(e.n.cupo_de_guarnicion_de_pueblo(aldea), Some(45));
}

// ───────────────────────────── La orilla del río (ORILLA_RIO, 2026-11-18) ─────────────────────────────

/// Un punto en tierra transitable a 1 u del trazo de un río (junto a un vértice) y un sitio fundable a 7-13 u con ruta hasta él.
fn punto_en_la_orilla(n: &Nucleo, m: &M) -> (Punto, Punto) {
    let sitio_cerca = |q: Punto| {
        (7..=13).step_by(2).flat_map(|d| (0..24).map(move |g| (d * 1_000, g))).find_map(|(d, g)| {
            let p = comun::real::hacia(q, d as i64, (g * 15) as i32);
            (n.viabilidad(p, 1).is_some_and(|v| v.motivo.is_none()) && m.1.ruta(q, p, &rutas::Opciones::default()).is_some()).then_some(p)
        })
    };
    let orillas = m.0.rios().iter().flat_map(|r| r.puntos.iter().step_by(25)).flat_map(|v| [(1_000, 0), (-1_000, 0), (0, 1_000), (0, -1_000)].map(|(dx, dy)| Punto::new(v.x + dx, v.y + dy)));
    orillas.filter(|q| m.0.transitable_en(q.x, q.y)).find_map(|q| sitio_cerca(q).map(|p| (q, p))).expect("algún punto de orilla con un sitio fundable al lado")
}

#[test]
fn ni_el_pueblo_ni_la_aldea_se_marcan_donde_su_maqueta_quedaria_dentro_del_cauce() {
    // Víctor, 2026-11-18: en Render un bot levantó una aldea encima del río. El río solo cierra las celdas que pisa su trazo (y ninguna en el
    // hueco de un vado), así que «tierra firme» no bastaba; la orilla mide la distancia al trazo.
    let m = con_mundo!();
    let n = Nucleo::nuevo(arranque(m, 7));
    let mapa = Mapa::de(&m.0);
    // Desde el 2026-11-29 el mundo no tiene nodos en la orilla (el generador los aparta y el validador los rechaza): el pueblo no se puede probar con uno real, y la
    // red del motor (`candidatos_de_pueblo` y `MarcarPueblo`) queda para un mundo de antes.
    let orilla = n.estado().reglas.economia.datos.orilla;
    let en_la_orilla = |p: Punto| {
        let (d, navegable) = comun::real::distancia_al_rio(&m.0, p);
        d < (if navegable { orilla.media_anchura_navegable } else { orilla.media_anchura } + orilla.pueblo) as f64
    };
    assert!(!mapa.nodos.iter().any(|x| x.tipo.es_de_pueblo() && en_la_orilla(x.pos)), "ningún nodo de pueblo en la orilla");
    let (pos, sitio) = punto_en_la_orilla(&n, m);
    let cobre = (0..mapa.nodos.len()).find(|&i| mapa.nodos[i].tipo == Tipo::MinaCobre).expect("hay cobre en el mundo") as u32;
    // De nivel 2 con la zona agrandada, como `montar_en_rejilla` (el cobre es uno cualquiera: no se usa).
    let mut e = montar_en(n, mapa, 1, cobre, sitio);
    let plaza = e.plaza;
    e.ok("admin", Comando::FijarNivelAsentamiento { asentamiento: plaza, nivel: 2 });
    for _ in 0..9 {
        e.ok("admin", Comando::AgrandarZona { asentamiento: plaza });
    }
    assert!(e.n.en_zona(plaza, pos), "el punto cae en la zona");
    let rastro = e.n.hash_estado();
    assert_eq!(e.rechazada("ana", Comando::MarcarAldea { asentamiento: plaza, punto: pos, cultivo: Cultivo::Trigo }), rechazos::PUEBLO_JUNTO_AL_RIO);
    assert_eq!(e.n.hash_estado(), rastro, "los rechazos no dejan rastro");
    // El sitio que propone el panel de la aldea queda con sus campos fuera del cauce.
    let p = e.n.sitio_de_aldea(plaza, Cultivo::Trigo).expect("el panel propone un sitio");
    let (d, navegable) = comun::real::distancia_al_rio(&m.0, p);
    assert!(d >= (if navegable { orilla.media_anchura_navegable } else { orilla.media_anchura } + orilla.aldea) as f64, "a {d} del río");
}

// ───────────────────────────── Cancelar la obra de un pueblo o su mejora (2026-11-19) ─────────────────────────────

#[test]
fn la_mejora_de_un_pueblo_se_cancela_pendiente_o_en_obra_sin_devolver_nada_y_quien_la_cancela_puede_estar_a_su_puerta() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let plaza = e.plaza;
    let pueblo = e.pueblo_levantado();
    assert_eq!(e.rechazada("admin", Comando::CancelarObraDePueblo { pueblo }), rechazos::PUEBLO_SIN_OBRA, "levantado y sin mejora, no hay obra");

    // Pendiente de materiales: se cancela y el pueblo sigue en su nivel.
    e.ok("ana", Comando::MejorarAldea { pueblo });
    assert!(matches!(e.pueblo(pueblo).mejora, Some(EstadoPueblo::Pendiente { .. })));
    e.ok("admin", Comando::CancelarObraDePueblo { pueblo });
    assert_eq!((e.pueblo(pueblo).mejora.clone(), e.pueblo(pueblo).nivel), (None, 1));
    let h = &hechos(&e.n, "pueblo.mejora_cancelada")[0];
    assert_eq!((dato(h, "pueblo") as u64, dato(h, "nivel")), (pueblo, 2));

    // En obra, con todo entregado: también, y lo entregado se pierde.
    e.ok("ana", Comando::MejorarAldea { pueblo });
    e.entregar_lo_que_falta(pueblo);
    let Some(EstadoPueblo::EnObra { completa_en }) = e.pueblo(pueblo).mejora.clone() else { panic!("la mejora, en obra") };
    e.ok("admin", Comando::CancelarObraDePueblo { pueblo });
    e.n.avanzar_hasta(completa_en + MIN);
    assert_eq!((e.pueblo(pueblo).mejora.clone(), e.pueblo(pueblo).nivel), (None, 1), "cancelada, no sube");

    // Con su columna a la puerta del pueblo: el Maestro de Obras de la madre sí; una ciudadana sin cargo, no.
    e.ok("ana", Comando::MejorarAldea { pueblo });
    let (_, leo) = e.visita("leo", 1, pueblo);
    let (_, eva) = e.visita("eva", 1, pueblo);
    for h in [leo, eva] {
        e.ok("admin", Comando::FijarResidencia { heroe: h, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    }
    e.ok("admin", Comando::AsignarCargoLocal { heroe: leo, asentamiento: plaza, cargo: asentamiento::Cargo::Gobernador, designado: leo });
    e.ok("admin", Comando::AsignarCargoLocal { heroe: leo, asentamiento: plaza, cargo: asentamiento::Cargo::MaestroObras, designado: leo });
    assert_eq!(e.rechazada("eva", Comando::CancelarObraDePueblo { pueblo }), rechazos::NO_AUTORIZADO);
    e.ok("leo", Comando::CancelarObraDePueblo { pueblo });
    assert!(e.pueblo(pueblo).mejora.is_none());
}

#[test]
fn cancelar_la_obra_de_un_pueblo_que_aun_no_se_levanta_lo_quita_como_destruirlo() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let pueblo = e.marcar();
    e.ok("admin", Comando::CancelarObraDePueblo { pueblo });
    assert!(e.n.pueblo(pueblo).is_none());
    assert_eq!(hechos(&e.n, "pueblo.destruido").len(), 1);
    assert_eq!(e.rechazada("admin", Comando::CancelarObraDePueblo { pueblo }), rechazos::PUEBLO_DESCONOCIDO);
}

// ───────────────────────────── 9. La resistencia y la ocupación rebelde de un pueblo (Orden_Publico §8) ─────────────────────────────

/// Pone, cambia o quita el incidente del pueblo `id` de `e`, pasando por la foto: nadie crea incidentes todavía. El directorio temporal ha de vivir lo que viva el núcleo.
fn con_incidente(m: &M, e: &mut Escenario, id: u64, incidente: Option<asentamiento::orden::Incidente>) -> tempfile::TempDir {
    let (n, dir) = comun::mercenarios::retocado(m, &e.n, |s| s.asentamientos.values_mut().flat_map(|a| a.economia.pueblos.iter_mut()).filter(|p| p.id == id).for_each(|p| p.incidente = incidente));
    e.n = n;
    dir
}

fn ocupacion(e: &Escenario) -> Option<asentamiento::orden::Incidente> {
    Some(asentamiento::orden::Incidente::Ocupacion { desde: e.n.ahora(), gravedad: 3, nivel_plaza: 2 })
}

#[test]
fn el_carro_de_un_pueblo_ocupado_no_sale_ni_se_repone_y_al_liberarlo_todo_vuelve() {
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let id = e.pueblo_levantado();
    let carro = e.pueblo(id).carro.unwrap();
    // Sin carro y ocupado: ni la madre lo repone sola ni se repone a mano.
    let t = e.n.ahora();
    assert!(e.n.aplicar_perdida_de_carros(t, carro, &[0]).unwrap().destruida);
    let incidente = ocupacion(&e);
    let _a = con_incidente(m, &mut e, id, incidente);
    e.avanzar(3 * MIN);
    assert!(e.pueblo(id).carro.is_none(), "ocupado, la madre no le repone el carro");
    assert_eq!(e.rechazada("ana", Comando::ReponerCarro { pueblo: id }), rechazos::ORDEN_ESTRUCTURA_OCUPADA);
    let _b = con_incidente(m, &mut e, id, None);
    e.avanzar(MIN);
    let carro = e.pueblo(id).carro.expect("liberado, la madre se lo repone");
    // Con el carro en casa y algo en el almacén, ocupado no sale ni extrae.
    let almacen = e.pueblo(id).almacen.cantidad(Cobre);
    let incidente = ocupacion(&e);
    let _c = con_incidente(m, &mut e, id, incidente);
    e.avanzar(40 * MIN);
    assert_eq!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::Disponible, "pasada la espera de 30 min, sigue en casa");
    assert_eq!(e.pueblo(id).almacen.cantidad(Cobre), almacen, "ocupado no extrae");
    let _d = con_incidente(m, &mut e, id, None);
    e.avanzar(2 * MIN);
    assert_ne!(e.n.caravana(carro).unwrap().estado, EstadoCaravana::Disponible, "liberado, sale con lo que había (la plaza está a 13 u: ya puede venir de vuelta)");
}

#[test]
fn a_un_pueblo_ocupado_no_se_entra_ni_se_guarnece_ni_se_retira_ni_se_carga_ni_se_deja() {
    let m = con_mundo!();
    let a = arranque(m, 7);
    let mut e = montar_con(Nucleo::nuevo(Arranque { reglas: comun::con_liderazgo_de_tope(a.reglas.clone()), ..a }), m, 2);
    let pueblo = e.pueblo_levantado();
    let (c0, h0) = e.visita("ana", 1, pueblo);
    let (guardada, otra) = (e.milicia(h0), e.milicia(h0));
    e.ok("ana", Comando::GuarnecerPueblo { heroe: h0, pueblo, escuadras: vec![guardada] });
    e.ok("admin", Comando::DarSuministro { ejercito: c0, recurso: Cobre, cantidad: 1_000 });
    let incidente = ocupacion(&e);
    let _a = con_incidente(m, &mut e, pueblo, incidente);
    let ocupado = rechazos::ORDEN_ESTRUCTURA_OCUPADA;
    e.avanzar(0);
    let (v, hash) = (e.n.version(), e.n.hash_estado());
    assert_eq!(e.rechazada("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 }), ocupado);
    assert_eq!(e.rechazada("ana", Comando::GuarnecerPueblo { heroe: h0, pueblo, escuadras: vec![otra] }), ocupado);
    assert_eq!(e.rechazada("ana", Comando::RetirarDePueblo { heroe: h0, pueblo, escuadras: vec![guardada] }), ocupado);
    assert_eq!(e.rechazada("ana", Comando::DejarEnPueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 1_000 }), ocupado);
    assert_eq!(e.rechazada("ana", Comando::CargarDePueblo { heroe: h0, pueblo, recurso: Cobre, cantidad: 1_000 }), ocupado);
    assert_eq!((e.n.version(), e.n.hash_estado()), (v, hash), "sin rastro");
    // «Destruir» sigue permitido; antes, liberado, todo vuelve.
    let _b = con_incidente(m, &mut e, pueblo, None);
    e.ok("ana", Comando::RetirarDePueblo { heroe: h0, pueblo, escuadras: vec![guardada] });
    e.ok("ana", Comando::EntrarEnPueblo { pueblo, heroe: h0 });
    e.ok("ana", Comando::SalirDePueblo { pueblo, heroe: h0 });
    let incidente = ocupacion(&e);
    let _c = con_incidente(m, &mut e, pueblo, incidente);
    e.ok("ana", Comando::DestruirPueblo { pueblo });
}

#[test]
fn el_incidente_del_pueblo_viaja_en_su_proyeccion_propia_y_en_la_ajena() {
    use contrato::v1::{entidad::Cuerpo, Incidente, TipoIncidente};
    use nucleo::proyeccion::vista::{Mirada, Perspectiva};
    let m = con_mundo!();
    let mut e = montar(m, 7, 2);
    let (plaza, pueblo) = (e.plaza, e.pueblo_levantado());
    let sitio = e.n.posicion_de_pueblo(pueblo).unwrap();
    // Una columna de F2 a 10 u del pueblo, fuera de lo que ocupa cualquier plaza: lo ve desde fuera.
    let plazas: Vec<(Punto, i64)> = e.n.estado().asentamientos.values().map(|a| (a.posicion, e.n.radio_de_plaza(a))).collect();
    let libre = |q: &Punto| plazas.iter().all(|&(c, r)| q.dist(c) > r + 1_000);
    let junto = (0..36).map(|g| comun::real::hacia(sitio, 10_000, (g * 10) as i32)).find(|q| m.0.transitable_en(q.x, q.y) && libre(q)).expect("tierra");
    e.columna("beto", 2, junto);
    let id = nucleo::proyeccion::ids::pueblo(pueblo);
    let propio = |e: &Escenario| nucleo::proyeccion::propios::pueblo(&e.n, plaza, e.pueblo(pueblo)).incidente;
    let desde_dentro = |e: &Escenario| match nucleo::proyeccion::vista::pueblo_desde_dentro(&e.n, plaza, pueblo, false) {
        Some(Cuerpo::Pueblo(p)) => p.incidente,
        otro => panic!("el pueblo visto desde dentro: {otro:?}"),
    };
    let avistado = |e: &Escenario| {
        let rect = vision::Rect { min: Punto::new(0, 0), max: Punto::new(2_667_000, 2_000_000) };
        let visto = Mirada::de(&e.n, Perspectiva::Faccion(2)).contenido(None, rect, &Default::default()).into_iter().filter_map(|v| v.cuerpo()).find_map(|c| match c {
            Cuerpo::Pueblo(p) if p.id == id => Some(p),
            _ => None,
        });
        visto.expect("F2 ve el pueblo desde su columna").incidente
    };
    assert_eq!((propio(&e), desde_dentro(&e), avistado(&e)), (None, None, None), "sin incidente, nada");

    let resistencia = Incidente { tipo: TipoIncidente::Resistencia as i32, gravedad: 0, desde: 5 * MIN, nivel_plaza: 0 };
    let _a = con_incidente(m, &mut e, pueblo, Some(asentamiento::orden::Incidente::Resistencia { desde: 5 * MIN }));
    assert_eq!((propio(&e), desde_dentro(&e), avistado(&e)), (Some(resistencia.clone()), Some(resistencia.clone()), Some(resistencia)), "la resistencia, a la vista de todos");

    let ocupado = Incidente { tipo: TipoIncidente::Ocupacion as i32, gravedad: 3, desde: 7 * MIN, nivel_plaza: 2 };
    let _b = con_incidente(m, &mut e, pueblo, Some(asentamiento::orden::Incidente::Ocupacion { desde: 7 * MIN, gravedad: 3, nivel_plaza: 2 }));
    assert_eq!((propio(&e), desde_dentro(&e), avistado(&e)), (Some(ocupado.clone()), Some(ocupado.clone()), Some(ocupado)), "la ocupación, con su gravedad y el nivel de la plaza");
}

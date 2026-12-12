//! Llamar a casa a una caravana comercial (Movimiento_Ejercitos §9, 2026-12-11): `llamarCaravanaACasa` y `responderLlamadaDeCaravana`. Un cargo de la plaza de origen la llama; si va adjunta
//! a una columna se le pregunta al Líder (30 s, se entrega si no contesta); aparcada en otra plaza vuelve sin preguntar. Sobre el artefacto de mundo real
//! (`generador/salida/mundo/mundo-*.bin`); las pruebas se omiten si no está.

mod comun;
use asentamiento::catalogo::Tipo;
use asentamiento::Recurso::*;
use base::{Instante, Punto, MS_POR_MINUTO};
use comercio::caravana::{Animal, EstadoCaravana, TipoCarro};
use mundo::Mundo;
use nucleo::proyeccion::{ids, propios};
use nucleo::{rechazos, Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas, Resultado, Respuesta};
use rutas::Rutas;
use std::sync::Arc;

const MIN: i64 = MS_POR_MINUTO;
const HORA: i64 = 60 * MIN;
const PLAZO: i64 = 30_000;

type M = (Arc<Mundo>, Arc<Rutas>);

macro_rules! con_mundo {
    () => {
        match comun::real::mundo() {
            Some(m) => m,
            None => {
                eprintln!("sin artefacto de mundo real: se omite");
                return;
            }
        }
    };
}

/// Las reglas sin acoso ni anillo de bandidos y sin preparación mínima: estas pruebas miden otra cosa (como `caravanas.rs`).
fn sin_bandidos() -> Reglas {
    let mut r = Reglas::default();
    let b = &mut Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.radio_ataque_caravana, b.anillo_minimo, b.anillo_maximo, b.por_plaza) = (0, 0, 0, 0);
    Arc::make_mut(&mut r.economia.comercio).flota.preparacion_minima = 0;
    r
}

fn arranque(m: &M, semilla: u64) -> Arranque {
    Arranque { reglas: sin_bandidos(), ajustes: Ajustes::default(), semilla, inicio: 0, rutas: m.1.clone(), mundo_hash: m.0.hash().into(), mundo: Some(m.0.clone()) }
}

/// Un sitio verde con mucho bosque a 10 u cerca del campamento `i`: una plaza que no cae en ruinas por falta de madera.
fn sitio_rico(n: &Nucleo, m: &Mundo, i: usize, faccion: u32) -> Punto {
    let p = m.campamentos()[i].posicion.unwrap();
    let c = Punto::new(p.x, p.y);
    for r in (0..8).map(|k| 50_000 + k * 10_000) {
        for g in 0..360 {
            let p = comun::real::hacia(c, r as i64, g as i32);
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

/// Los hechos de ese código: cuándo, a qué héroes se nombran y sus datos.
type Hecho = (Instante, Vec<u64>, Vec<(&'static str, i64)>);

fn hechos(n: &Nucleo, codigo: &str) -> Vec<Hecho> {
    n.cambios_desde(0).unwrap().flat_map(|c| c.eventos.iter()).filter(|e| e.codigo == codigo).map(|e| (e.en, e.heroes.clone(), e.datos.clone())).collect()
}

fn dato(h: &Hecho, clave: &str) -> i64 {
    h.2.iter().find(|(k, _)| *k == clave).unwrap_or_else(|| panic!("el hecho no lleva «{clave}»: {h:?}")).1
}

/// Dos plazas hermanas (Facción 1, «ana») con Mercado activo, una columna de ana a la puerta de la primera con una caravana de esa plaza enganchada y cargada con 60 de cobre, y un héroe de
/// oficio (Gobernador, Tesorero y Maestro de Obras) residente dentro de la primera.
struct Caso {
    n: Nucleo,
    a: u64,
    b: u64,
    cuenta: u64,
    columna: u64,
    lider: u64,
    gobernador: u64,
    caravana: u64,
}

impl Caso {
    fn ord(&mut self, actor: &str, c: Comando) -> Respuesta {
        self.cuenta += 1;
        let (t, p) = (self.n.ahora(), Peticion::nueva(actor, &format!("o{}", self.cuenta), c));
        self.n.aplicar_en(t, if actor == "admin" || comun::mandaba(&self.n, actor, &p.comando) { p.de_admin() } else { p })
    }
    fn ok(&mut self, actor: &str, c: Comando) -> Respuesta {
        let r = self.ord(actor, c);
        assert!(r.aceptada(), "{r:?}");
        r
    }
    fn no(&mut self, actor: &str, c: Comando) -> &'static str {
        let r = self.ord(actor, c);
        codigo(&r)
    }
    fn avanzar(&mut self, ms: i64) {
        let t = self.n.ahora() + ms;
        self.n.avanzar_hasta(t);
    }
    fn llamar(&mut self, heroe: u64) -> Respuesta {
        let caravana = self.caravana;
        self.ord("ana", Comando::LlamarCaravanaACasa { heroe, caravana })
    }
    fn responder(&mut self, heroe: u64, entregar: bool) -> Respuesta {
        let caravana = self.caravana;
        self.ord("ana", Comando::ResponderLlamadaDeCaravana { heroe, caravana, entregar })
    }
    fn caravana(&self) -> &comercio::caravana::Caravana {
        self.n.caravana(self.caravana).expect("existe la caravana")
    }
    fn adjuntas(&self) -> Vec<u64> {
        self.n.estado().ejercitos[&self.columna].caravanas_adjuntas.clone()
    }
    fn cobre_de(&self, plaza: u64) -> i64 {
        self.n.economia(plaza).unwrap().almacen.cantidad(Cobre)
    }
    fn cobre_del_mundo(&self) -> i64 {
        let e = self.n.estado();
        e.asentamientos.values().map(|a| a.economia.almacen.cantidad(Cobre)).sum::<i64>()
            + e.ejercitos.values().map(|c| c.columna.carga.get(&Cobre).copied().unwrap_or(0)).sum::<i64>()
            + e.comercio.flota.iter().map(|c| c.contenido.get(&Cobre).copied().unwrap_or(0)).sum::<i64>()
    }
    fn pregunta(&self) -> Vec<(String, String, i64)> {
        let h = propios::heroe(&self.n, self.n.heroe(self.lider).unwrap());
        h.llamadas_caravana.into_iter().map(|l| (l.caravana_id, l.llamada_por_heroe_id, l.vence_en_ms)).collect()
    }
    fn fin_del_plan(&self) -> Instante {
        self.caravana().plan.as_ref().and_then(|p| p.fin()).expect("la caravana tiene plan")
    }
    /// Sale con la columna hacia la otra plaza y espera `minutos`: en mundo abierto.
    fn salir_al_mapa(&mut self, minutos: i64) {
        let pb = self.n.estado().asentamientos[&self.b].posicion;
        let columna = self.columna;
        self.ok("ana", Comando::MarcharA { ejercito: columna, destino: Punto::new(pb.x + 1_000, pb.y) });
        self.avanzar(minutos * MIN);
    }
    /// Su Líder entra con la columna en `plaza` (la administración salta la puerta).
    fn entrar_en(&mut self, plaza: u64) {
        let lider = self.lider;
        self.ok("admin", Comando::Guarnecer { asentamiento: plaza, heroe: lider });
    }
}

fn caso(m: &M, semilla: u64) -> Caso {
    caso_sobre(Nucleo::nuevo(arranque(m, semilla)), m)
}

fn caso_sobre(mut n: Nucleo, m: &M) -> Caso {
    assert!(n.aplicar_en(0, Peticion::nueva("admin", "nivel", Comando::FijarNivelFaccion { faccion: 1, nivel: 2 }).de_admin()).aceptada());
    let (pa, pb) = (sitio_rico(&n, &m.0, 0, 1), sitio_rico(&n, &m.0, 3, 1));
    let fundar = |n: &mut Nucleo, nombre: &str, dueno: &str, p: Punto| {
        let e = n.crear_ejercito(0, dueno, 1, p, 500, 100_000).unwrap();
        assert!(n.aplicar_en(0, Peticion::nueva("admin", &format!("c-{nombre}"), Comando::DarCaravanaFundacion { ejercito: e }).de_admin()).aceptada());
        let r = n.aplicar_en(0, Peticion::nueva(dueno, &format!("f-{nombre}"), Comando::Fundar { ejercito: e }));
        assert!(r.aceptada(), "{r:?}");
        r.creadas[0]
    };
    let (a, b) = (fundar(&mut n, "a", "ana", pa), fundar(&mut n, "b", "beto", pb));
    let mut k = Caso { n, a, b, cuenta: 0, columna: 0, lider: 0, gobernador: 0, caravana: 0 };
    for plaza in [a, b] {
        k.ok("admin", Comando::DarRecursos { asentamiento: plaza, recurso: Madera, cantidad: 350_000 });
        k.ok("admin", Comando::AnadirEdificio { asentamiento: plaza, tipo: Tipo::Mercado });
    }
    k.avanzar(9 * HORA);
    k.ok("admin", Comando::DarRecursos { asentamiento: a, recurso: Cobre, cantidad: 100_000 });
    k.gobernador = comun::gobernador_de_oficio(&mut k.n, "ana", a);
    k.caravana = k.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    let c = k.caravana;
    k.ok("ana", Comando::ReservarCaravana { caravana: c, reservada: true });
    k.ok("ana", Comando::AnadirCarro { caravana: c, tipo: TipoCarro::Basico });
    k.ok("ana", Comando::AnadirAnimal { caravana: c, carro: 0, animal: Animal::Buey });
    k.ok("ana", Comando::TerminarCaravana { caravana: c });
    let (t, p) = (k.n.ahora(), k.n.estado().asentamientos[&a].posicion);
    k.columna = k.n.crear_ejercito(t, "ana", 1, Punto::new(p.x + 1_000, p.y), 500, 100_000).unwrap();
    k.lider = k.n.ejercito(k.columna).unwrap().columna.lider;
    let columna = k.columna;
    k.ok("ana", Comando::AdjuntarCaravana { caravana: c, ejercito: columna });
    k.ok("ana", Comando::CargarCaravana { ejercito: columna, caravana: c, asentamiento: a, recurso: Cobre, cantidad: 60_000 });
    assert_eq!(k.caravana().contenido[&Cobre], 60_000);
    k
}

#[test]
fn un_cargo_llama_el_lider_entrega_y_la_caravana_vuelve_y_llega_disponible_con_su_carga_en_el_almacen() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (a, c, lider, gobernador) = (k.a, k.caravana, k.lider, k.gobernador);
    k.salir_al_mapa(5);
    let (t0, cobre_a, cobre_mundo) = (k.n.ahora(), k.cobre_de(a), k.cobre_del_mundo());
    let donde = k.n.estado().ejercitos[&k.columna].posicion_en(t0);
    assert!(donde.dist(k.n.estado().asentamientos[&a].posicion) > 10_000, "la columna va por el mapa");

    // Quien no tiene cargo en la plaza de origen no la llama.
    assert_eq!(codigo(&k.llamar(lider)), rechazos::NO_AUTORIZADO);
    // El Gobernador sí, y al Líder le llega la pregunta con 30 s.
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    assert_eq!((k.caravana().estado, k.adjuntas()), (EstadoCaravana::Adjunta, vec![c]), "no se suelta al instante");
    assert_eq!(k.pregunta(), vec![(ids::caravana(c), ids::heroe(gobernador), t0 + PLAZO)]);
    assert_eq!(codigo(&k.llamar(gobernador)), rechazos::CARAVANA_LLAMADA_PENDIENTE);
    let h = hechos(&k.n, "caravana.llamada_a_casa");
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].0, h[0].1.clone(), dato(&h[0], "caravana"), dato(&h[0], "heroe"), dato(&h[0], "vence")), (t0, vec![lider.min(gobernador), lider.max(gobernador)], c as i64, gobernador as i64, t0 + PLAZO));

    // Solo contesta el Líder, y solo mientras la pregunta vive.
    assert_eq!(codigo(&k.responder(gobernador, true)), rechazos::COLUMNA_SOLO_EL_LIDER);
    k.ok("ana", Comando::ResponderLlamadaDeCaravana { heroe: lider, caravana: c, entregar: true });
    assert_eq!(codigo(&k.responder(lider, true)), rechazos::CARAVANA_SIN_LLAMADA);
    assert!(k.pregunta().is_empty() && k.adjuntas().is_empty(), "la pregunta se cierra y la caravana se desengancha");
    let (plan, origen) = (k.caravana().plan.clone().expect("viaja con plan"), k.n.estado().asentamientos[&a].posicion);
    assert_eq!((k.caravana().estado, plan.vertices.first().unwrap().p, plan.vertices.last().unwrap().p), (EstadoCaravana::Retornando, donde, origen), "sale desde donde está la columna");
    assert_eq!(k.caravana().contenido[&Cobre], 60_000, "vuelve con su carga");
    let entregada = hechos(&k.n, "caravana.entregada");
    assert_eq!((entregada.len(), entregada[0].0, dato(&entregada[0], "plazo"), dato(&entregada[0], "heroe")), (1, t0, 0, gobernador as i64));

    // Llega sola a casa: `disponible` en su flota y su carga, en el almacén.
    k.n.avanzar_hasta(k.fin_del_plan() - 1);
    assert_eq!(k.caravana().estado, EstadoCaravana::Retornando);
    k.n.avanzar_hasta(k.fin_del_plan());
    assert_eq!((k.caravana().estado, k.caravana().contenido.is_empty(), k.caravana().posicion), (EstadoCaravana::Disponible, true, origen));
    assert_eq!(k.cobre_de(a), cobre_a + 60_000);
    assert_eq!(k.cobre_del_mundo(), cobre_mundo, "no se crea ni se pierde nada");
    assert_eq!(hechos(&k.n, "comercio.caravana_en_casa").len(), 1);
}

#[test]
fn si_el_lider_no_contesta_en_30_segundos_se_entrega() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (c, lider, gobernador) = (k.caravana, k.lider, k.gobernador);
    k.salir_al_mapa(5);
    let t0 = k.n.ahora();
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    k.n.avanzar_hasta(t0 + PLAZO - 1);
    assert_eq!((k.caravana().estado, k.pregunta().len()), (EstadoCaravana::Adjunta, 1), "aún hay tiempo");
    k.n.avanzar_hasta(t0 + PLAZO);
    assert_eq!((k.caravana().estado, k.adjuntas(), k.pregunta()), (EstadoCaravana::Retornando, vec![], vec![]));
    assert!(k.n.estado().comercio.llamadas.is_empty());
    let entregada = hechos(&k.n, "caravana.entregada");
    assert_eq!((entregada.len(), entregada[0].0, dato(&entregada[0], "plazo"), entregada[0].1.clone()), (1, t0 + PLAZO, 1, vec![lider.min(gobernador), lider.max(gobernador)]));
    // Contestar tarde ya no vale.
    assert_eq!(codigo(&k.responder(lider, false)), rechazos::CARAVANA_SIN_LLAMADA);
}

#[test]
fn si_el_lider_dice_que_sigue_con_ella_se_queda_enganchada_y_se_avisa_a_quien_llamo() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (c, lider, gobernador) = (k.caravana, k.lider, k.gobernador);
    k.salir_al_mapa(5);
    let t0 = k.n.ahora();
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    k.ok("ana", Comando::ResponderLlamadaDeCaravana { heroe: lider, caravana: c, entregar: false });
    assert_eq!((k.caravana().estado, k.adjuntas(), k.pregunta()), (EstadoCaravana::Adjunta, vec![c], vec![]));
    let retenida = hechos(&k.n, "caravana.retenida");
    assert_eq!((retenida.len(), retenida[0].1.clone(), dato(&retenida[0], "heroe")), (1, vec![lider.min(gobernador), lider.max(gobernador)], gobernador as i64));
    // El aviso del plazo ya no encuentra nada, y se puede volver a llamar.
    k.n.avanzar_hasta(t0 + PLAZO + 1);
    assert_eq!(k.caravana().estado, EstadoCaravana::Adjunta);
    assert!(hechos(&k.n, "caravana.entregada").is_empty());
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    assert_eq!(k.pregunta().len(), 1);
}

#[test]
fn la_pregunta_caduca_sin_efecto_si_la_caravana_deja_de_estar_adjunta_antes_del_plazo() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (a, c, gobernador) = (k.a, k.caravana, k.gobernador);
    let t0 = k.n.ahora();
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    // La columna entra en la plaza de origen: la caravana vuelve a su flota por su cuenta.
    k.entrar_en(a);
    assert_eq!((k.caravana().estado, k.adjuntas()), (EstadoCaravana::Disponible, vec![]));
    assert!(k.pregunta().is_empty(), "la pregunta ya no se enseña");
    k.n.avanzar_hasta(t0 + PLAZO + 1);
    assert_eq!(k.caravana().estado, EstadoCaravana::Disponible);
    assert!(k.n.estado().comercio.llamadas.is_empty());
    assert!(hechos(&k.n, "caravana.entregada").is_empty() && hechos(&k.n, "caravana.retenida").is_empty(), "sin efecto");
}

#[test]
fn si_quien_llama_es_el_propio_lider_se_entrega_sin_preguntar() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (a, lider) = (k.a, k.lider);
    k.salir_al_mapa(5);
    // El Líder, residente de la plaza y con cargo, está fuera de ella: llama desde el mapa.
    k.ok("admin", Comando::FijarResidencia { heroe: lider, residencia: Some(militar::heroe::Residencia::Asentamiento(a as u32)) });
    comun::gobierna(&mut k.n, a, lider);
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: lider, caravana: k.caravana });
    assert_eq!((k.caravana().estado, k.adjuntas(), k.pregunta()), (EstadoCaravana::Retornando, vec![], vec![]));
    assert!(k.n.estado().comercio.llamadas.is_empty());
    assert_eq!((hechos(&k.n, "caravana.llamada_a_casa").len(), hechos(&k.n, "caravana.entregada").len()), (1, 1));
}

#[test]
fn aparcada_en_otra_plaza_vuelve_a_casa_sin_pregunta() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (a, b, c, lider, gobernador, columna) = (k.a, k.b, k.caravana, k.lider, k.gobernador, k.columna);
    let (cobre_a, cobre_mundo) = (k.cobre_de(a), k.cobre_del_mundo());
    // Su Líder entra con la columna en la otra plaza hermana y la suelta allí: aparcada.
    k.entrar_en(b);
    k.ok("admin", Comando::SoltarCaravana { ejercito: columna, caravana: c, heroe: lider });
    assert_eq!(k.caravana().estado, EstadoCaravana::Aparcada);
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    let pb = k.n.estado().asentamientos[&b].posicion;
    let plan = k.caravana().plan.clone().expect("sale ya de vuelta");
    assert_eq!((k.caravana().estado, plan.vertices.first().unwrap().p), (EstadoCaravana::Retornando, pb), "sale de la plaza que la hospeda");
    assert!(k.pregunta().is_empty() && k.n.estado().comercio.llamadas.is_empty(), "sin pregunta");
    assert_eq!(hechos(&k.n, "caravana.llamada_a_casa").len(), 1);
    k.n.avanzar_hasta(k.fin_del_plan());
    assert_eq!((k.caravana().estado, k.cobre_de(a)), (EstadoCaravana::Disponible, cobre_a + 60_000));
    assert_eq!(k.cobre_del_mundo(), cobre_mundo);
}

#[test]
fn con_la_columna_dentro_de_otra_plaza_la_caravana_sale_de_esa_plaza() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (b, c, lider, gobernador) = (k.b, k.caravana, k.lider, k.gobernador);
    // La columna entra con todo en la otra plaza: ya no está en el mapa y la caravana sigue enganchada.
    k.entrar_en(b);
    assert_eq!((k.caravana().estado, k.adjuntas()), (EstadoCaravana::Adjunta, vec![c]));
    k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
    k.ok("ana", Comando::ResponderLlamadaDeCaravana { heroe: lider, caravana: c, entregar: true });
    let (pb, plan) = (k.n.estado().asentamientos[&b].posicion, k.caravana().plan.clone().expect("viaja"));
    assert_eq!((k.caravana().estado, k.adjuntas(), plan.vertices.first().unwrap().p), (EstadoCaravana::Retornando, vec![], pb), "sale de la plaza en la que está la columna");
}

#[test]
fn rechazos_de_llamar_a_casa() {
    let m = con_mundo!();
    let mut k = caso(m, 7);
    let (a, b, c, gobernador, columna) = (k.a, k.b, k.caravana, k.gobernador, k.columna);
    assert_eq!(k.no("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: 999 }), rechazos::CARAVANA_DESCONOCIDA);
    // El héroe ha de ser de la cuenta que da la orden.
    assert_eq!(k.no("beto", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c }), rechazos::NO_AUTORIZADO, "el héroe no es de su cuenta");
    // En casa: disponible (otra caravana, pasado el cooldown de crearla).
    k.avanzar(24 * HORA);
    let libre = k.ok("ana", Comando::CrearCaravana { asentamiento: a }).creadas[0];
    k.ok("ana", Comando::ReservarCaravana { caravana: libre, reservada: true });
    assert_eq!(k.no("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: libre }), rechazos::CARAVANA_YA_EN_CASA);
    // En una ruta: sale ya hacia la otra plaza con un carro.
    k.ok("ana", Comando::AnadirCarro { caravana: libre, tipo: TipoCarro::Basico });
    k.ok("ana", Comando::AnadirAnimal { caravana: libre, carro: 0, animal: Animal::Buey });
    k.ok("ana", Comando::TerminarCaravana { caravana: libre });
    k.ok("ana", Comando::PrepararCaravana { caravana: libre, destino: b, carga: vec![(Cobre, 5_000)], salir_en: None, escolta: None });
    assert_eq!(k.n.caravana(libre).unwrap().estado, EstadoCaravana::EnTransito);
    assert_eq!(k.no("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: libre }), rechazos::CARAVANA_EN_RUTA);
    // Un rechazo no deja rastro.
    assert!(k.n.estado().comercio.llamadas.is_empty() && hechos(&k.n, "caravana.llamada_a_casa").is_empty());
    assert_eq!(k.n.estado().ejercitos[&columna].caravanas_adjuntas, vec![c]);
}

#[test]
fn la_pregunta_pendiente_va_a_la_foto_y_sigue_viva_al_recuperar() {
    let m = con_mundo!();
    let dir = tempfile::tempdir().unwrap();
    let con = || Arranque { ajustes: Ajustes { foto_cada: 0, latido_ms: 0, ..Ajustes::default() }, ..arranque(m, 7) };
    let (hash, ids_de_la_partida, t0, cuenta) = {
        let n = Nucleo::con_persistencia(con(), dir.path(), Default::default()).unwrap();
        // `caso` monta su propio núcleo; aquí se repite su arranque sobre el de persistencia.
        let mut k = caso_sobre(n, m);
        let (c, gobernador) = (k.caravana, k.gobernador);
        let t0 = k.n.ahora();
        k.ok("ana", Comando::LlamarCaravanaACasa { heroe: gobernador, caravana: c });
        k.n.foto_ahora();
        k.n.apagar().unwrap();
        (k.n.hash_estado(), (k.a, k.b, k.columna, k.lider, k.gobernador, k.caravana), t0, k.cuenta)
    };
    let n = Nucleo::con_persistencia(con(), dir.path(), Default::default()).unwrap();
    assert!(n.recuperado());
    assert_eq!(n.hash_estado(), hash);
    let (a, b, columna, lider, gobernador, caravana) = ids_de_la_partida;
    let mut k = Caso { n, a, b, cuenta, columna, lider, gobernador, caravana };
    assert_eq!(k.pregunta(), vec![(ids::caravana(caravana), ids::heroe(gobernador), t0 + PLAZO)], "la pregunta sigue pendiente");
    // El plazo también se recupera: sin contestar, se entrega.
    k.n.avanzar_hasta(t0 + PLAZO);
    assert_eq!(k.caravana().estado, EstadoCaravana::Retornando);
    k.n.apagar().unwrap();
}

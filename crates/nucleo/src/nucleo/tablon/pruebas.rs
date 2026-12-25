use super::*;
use crate::{Ajustes, Arranque, Comando, Peticion, Reglas};
use base::{Punto, MS_POR_MINUTO};
use militar::catalogo::Tropa;
use militar::heroe::{Controlador, Residencia};
use militar::presencia::Ubicacion;
use mundo::{Mundo, OpcionesValidacion};

const HORA: Instante = 60 * MS_POR_MINUTO;

pub(in crate::nucleo) struct Esc {
    pub n: Nucleo,
    pub plaza: u64,
    pub ana: u64,
    cuenta: u64,
}

impl Esc {
    pub fn ok(&mut self, actor: &str, c: Comando) -> u64 {
        self.cuenta += 1;
        let p = Peticion::nueva(actor, &format!("t{}", self.cuenta), c);
        let t = self.n.ahora();
        let r = self.n.aplicar_en(t, if actor == "admin" { p.de_admin() } else { p });
        assert!(r.aceptada(), "{r:?}");
        r.creadas.first().copied().unwrap_or(0)
    }

    pub fn aceptado(&mut self, objetivo: ObjetivoEncargo) -> u64 {
        let (plaza, ana, t) = (self.plaza, self.ana, self.n.ahora());
        let e = EncargoDeTablon { dueno: DuenoEncargo::Ciudad(plaza), objetivo, cantidad: 1, puestos: 1, hasta: t + HORA, paga: Paga::default(), texto: String::new(), autor: 0, cargo: 0, faccion: 1, pagadora: plaza, obra: false, cerrado: false, aceptaciones: [(ana, Aceptacion::default())].into() };
        self.n.publicar_encargo(t, e)
    }

    fn cumplido(&self, id: u64) -> bool {
        self.n.estado.encargos.encargos[&id].aceptaciones[&self.ana].cumplida
    }
}

pub(in crate::nucleo) fn montar() -> Option<Esc> {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../generador");
    let hash = mundo::hash_acordado(&raiz).expect("generador/mundo-acordado.json");
    let bin = std::fs::read(raiz.join(format!("salida/mundo/mundo-{hash}.bin"))).ok()?;
    let m = std::sync::Arc::new(Mundo::cargar(&bin, &OpcionesValidacion::default()).expect("artefacto válido"));
    let rutas = std::sync::Arc::new(rutas::Rutas::desde_mundo(&m));
    let mut n = Nucleo::nuevo(Arranque { reglas: Reglas::default(), ajustes: Ajustes::default(), semilla: 48, inicio: 0, rutas, mundo_hash: m.hash().into(), mundo: Some(m.clone()) });
    let centro = m.campamentos()[0].posicion.unwrap();
    let sitio = (5..30)
        .flat_map(|r| (0..360).map(move |g| (i64::from(r) * 10_000, trazado::cos_sen_1000(g))))
        .map(|(r, (co, se))| Punto::new(centro.x + r * i64::from(co) / 1000, centro.y + r * i64::from(se) / 1000))
        .find(|&q| n.viabilidad(q, 1).is_some_and(|v| v.motivo.is_none() && v.color == territorio::Viabilidad::Verde))
        .expect("sitio fundable");
    let columna = n.crear_ejercito(0, "gob", 1, sitio, 500, 100_000).unwrap();
    let mut e = Esc { n, plaza: 0, ana: 0, cuenta: 0 };
    e.ok("admin", Comando::DarCaravanaFundacion { ejercito: columna });
    e.plaza = e.ok("gob", Comando::Fundar { ejercito: columna, calle: None });
    e.ana = e.ok("ana", Comando::CrearHeroe { cuenta: "ana".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() });
    let (plaza, ana) = (e.plaza, e.ana);
    e.ok("admin", Comando::FijarFaccionDeHeroe { heroe: ana, faccion: Some(1) });
    e.ok("admin", Comando::FijarResidencia { heroe: ana, residencia: Some(Residencia::Asentamiento(plaza as u32)) });
    Some(e)
}

#[test]
fn el_campamento_de_bandidos_que_cae_cumple_la_limpieza_de_quien_lo_venció() {
    let Some(mut e) = montar() else { return };
    let (plaza, ana) = (e.plaza, e.ana);
    let p = e.n.estado().asentamientos[&plaza].posicion;
    let sitio = Punto::new(p.x + 40_000, p.y);
    let campamento = e.ok("admin", Comando::ColocarBandidos { posicion: sitio, nivel: 1 });
    let k = e.aceptado(ObjetivoEncargo::Limpieza { campamento });
    let lejos = Punto::new(p.x, p.y + 40_000);
    let segundo = e.ok("admin", Comando::ColocarBandidos { posicion: lejos, nivel: 1 });
    let otro = e.aceptado(ObjetivoEncargo::Limpieza { campamento: segundo });
    e.ok("admin", Comando::ColocarHeroe { heroe: ana, ubicacion: Ubicacion::Asentamiento(plaza as u32) });
    let escuadra = e.ok("admin", Comando::DarEscuadra { heroe: ana, tropa: Tropa::Honderos, cantidad: 20 });
    e.ok("ana", Comando::SalirAlMundo { asentamiento: plaza, heroe: ana, escuadras: vec![escuadra], carga: vec![] });
    e.n.estado.combate.bandidos.get_mut(&campamento).unwrap().posicion = p;
    e.ok("ana", Comando::Atacar { heroe: ana, objetivo: ObjetivoAtaque::Campamento(campamento), declara_guerra: false });
    assert!(!e.n.estado.combate.bandidos.contains_key(&campamento), "lo vence");
    assert!(e.cumplido(k));
    assert!(!e.cumplido(otro), "solo el campamento marcado");
}

#[test]
fn la_escolta_se_cumple_cuando_la_caravana_llega_con_el_heroe() {
    let Some(mut e) = montar() else { return };
    let (plaza, ana) = (e.plaza, e.ana);
    let posicion = e.n.estado().asentamientos[&plaza].posicion;
    let id = e.n.estado.siguiente_id;
    e.n.estado.siguiente_id += 1;
    e.n.estado.comercio.flota.push(comercio::caravana::Caravana::nueva(id, plaza as u32, posicion));
    let k = e.aceptado(ObjetivoEncargo::Escolta { caravana: id });
    let t = e.n.ahora();
    e.n.escolta_llega(t, id);
    assert!(!e.cumplido(k), "no iba con ella");
    e.n.estado.comercio.flota.last_mut().unwrap().escolta.push(comercio::caravana::Escuadra { id: 1, heroe: ana, liderazgo: 1 });
    e.n.escolta_llega(t, id);
    assert!(e.cumplido(k));
}

#[test]
fn el_ataque_solo_se_cumple_ganando_al_objetivo_marcado() {
    let Some(mut e) = montar() else { return };
    let ana = e.ana;
    let k = e.aceptado(ObjetivoEncargo::Ataque { objetivo: ObjetivoAtaque::Asentamiento(900) });
    let t = e.n.ahora();
    for (atacada, gana_atacante, empate, sale) in [(900, false, false, false), (900, true, true, false), (901, true, false, false), (900, true, false, true)] {
        let atacados = [::mercenarios::Objetivo::Plaza(atacada)];
        e.n.tras_batalla(t, &crate::nucleo::contratos::puerta::Desenlace { atacados: &atacados, atacantes: &[ana], defensores: &[], tropa_defensora: &[], gana_atacante, empate, jugada: false, nivel_bandidos: None });
        assert_eq!(e.cumplido(k), sale, "{atacada} {gana_atacante} {empate}");
    }
}

#[test]
fn los_borradores_salen_de_lo_que_espera_una_obra_y_de_las_brechas_abiertas() {
    use asentamiento::avanzadas::{Avanzada, Estado, Etapa, Obra, TipoObra};
    use asentamiento::recintos::Recinto;
    use trazado::{Celda, CeldaMuro, ClaseCelda};
    use crate::estado_cercos::{Brecha, PlazaCercada};
    let Some(mut e) = montar() else { return };
    let plaza = e.plaza;
    let eco = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    let posicion = Punto::new(0, 0);
    let obra = Obra { tipo: TipoObra::Construir, requerido: vec![(Recurso::Madera, 90 * base::UNIDAD)], entregado: vec![(Recurso::Madera, 30 * base::UNIDAD)], completa_en: None };
    eco.avanzadas.push(Avanzada { id: 800, posicion, etapa: Etapa::Atalaya, estado: Estado::EnConstruccion, obra: Some(obra), almacen: eco.almacen.clone(), incidente: None });
    let celdas = (0..4).map(|k| CeldaMuro { celda: Celda::new(k, 0), clase: ClaseCelda::Muro }).collect();
    eco.recintos.push(Recinto { id: 1, nivel: 1, celdas, red_de_puertas: vec![], tras_pieza: 0, avance: 3, mejora: None, siguiente_celda_en: None, comprometido_en: 0, completado_en: Some(0), arrasado: false });
    for recurso in asentamiento::recurso::TODOS {
        eco.almacen.quitar(recurso, i64::MAX);
    }
    let brecha = Brecha { id: 1, recinto: 1, desde: 0, celdas: 4, abierta_en: 0, cierra_en: None };
    e.n.estado.cercos.plazas.insert(plaza, PlazaCercada { brechas: vec![brecha], ..Default::default() });
    let borradores = e.n.borradores(plaza);
    let de = |sitio| borradores.iter().filter(move |b| matches!(b.0, ObjetivoEncargo::Material { sitio: s, .. } if s == sitio));
    assert_eq!(de(Sitio::Avanzada(800)).map(|b| (b.1, b.2)).collect::<Vec<_>>(), [(20 * base::UNIDAD, 3)], "lo que falta, entre tres");
    assert!(de(Sitio::Plaza(plaza)).count() > 0, "{borradores:?}");
}

#[test]
fn lo_que_deja_de_valer_se_cierra_al_tocar_solo_lo_suyo() {
    use asentamiento::avanzadas::{Avanzada, Estado, Etapa};
    use asentamiento::pueblos::{EstadoPueblo, Pueblo, Sitio as SitioDePueblo};
    let Some(mut e) = montar() else { return };
    let plaza = e.plaza;
    let otra = e.n.estado.siguiente_id;
    e.n.estado.siguiente_id += 1;
    let mut clon = e.n.estado.asentamientos[&plaza].clone();
    clon.id = otra;
    e.n.estado.asentamientos.insert(otra, clon);
    let punto = Punto::new(0, 0);
    let eco = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    eco.avanzadas.push(Avanzada { id: 800, posicion: punto, etapa: Etapa::Atalaya, estado: Estado::Operativa, obra: None, almacen: eco.almacen.clone(), incidente: None });
    let sitio = SitioDePueblo::Punto { pos: punto, fertilidad: 1_000_000, cultivo: asentamiento::pueblos::Cultivo::Trigo };
    eco.pueblos.push(Pueblo { id: 900, tipo: asentamiento::Tipo::Granja, sitio, nivel: 1, estado: EstadoPueblo::Activo, mejora: None, rebano: None, almacen: eco.almacen.clone(), carro: None, lleno: false, nombre: String::new(), incidente: None, saqueado_hasta: None });
    let porte = |destino, origen| ObjetivoEncargo::Porte { recurso: Recurso::Piedra, destino, origen };
    let encargos = [porte(otra, None), ObjetivoEncargo::Guarnicion { sitio: Sitio::Avanzada(800) }, ObjetivoEncargo::Guarnicion { sitio: Sitio::Pueblo(900) }].map(|o| e.aceptado(o));
    let vivos = |e: &Esc| encargos.map(|k| e.n.estado.encargos.encargos.contains_key(&k));
    let t = e.n.ahora();
    let cambia = |e: &mut Esc, clase, id| {
        e.n.tr.tocados = Default::default();
        e.n.tr.tocar(clase, id);
        e.n.vigilar_encargos(t);
    };
    e.n.estado.asentamientos.get_mut(&otra).unwrap().faccion = 2;
    cambia(&mut e, Clase::Asentamiento, otra);
    assert_eq!(vivos(&e), [false, true, true]);
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.avanzadas.clear();
    cambia(&mut e, Clase::Avanzada, 800);
    assert_eq!(vivos(&e), [false, false, true]);
    e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia.pueblos.clear();
    cambia(&mut e, Clase::Pueblo, 900);
    assert_eq!(vivos(&e), [false, false, false]);
}

#[test]
fn a_medianoche_se_toca_la_ciudad_que_gasto_cupo_para_que_fuera_no_se_quede_en_el_de_ayer() {
    let dia = crate::estado::DIA;
    for (gasto, hasta) in [(Cupo { heroe: 3, ..Default::default() }, dia), (Cupo { planos_2: 1, ..Default::default() }, 7 * dia)] {
        let Some(mut e) = montar() else { return };
        let (plaza, t) = (e.plaza, e.n.ahora());
        e.n.estado.encargos.cupos.insert(plaza, gasto);
        e.n.cerrar_version(t, true);
        e.n.avanzar_hasta(hasta - 1);
        let v = e.n.version();
        e.n.avanzar_hasta(hasta);
        assert!(e.n.cambios_desde(v).expect("registro").any(|c| c.tocados.de(Clase::Asentamiento).contains(&plaza)), "{gasto:?}");
    }
}

#[test]
fn la_ruina_no_deja_ni_el_fondo_ni_la_experiencia_del_tablon() {
    let Some(mut e) = montar() else { return };
    let (plaza, t) = (e.plaza, e.n.ahora());
    e.n.estado.encargos.fondos.insert(plaza, 7);
    e.n.estado.encargos.experiencia.insert((false, plaza), (0, 1));
    e.n.arruinar(t, plaza, crate::nucleo::construccion::MotivoRuina::Abandonada, None);
    assert!(!e.n.estado.encargos.fondos.contains_key(&plaza));
    assert!(!e.n.estado.encargos.experiencia.contains_key(&(false, plaza)));
}

#[test]
fn la_nueva_duena_no_ve_el_fondo_que_publico_la_vieja() {
    for conquista in [true, false] {
        let Some(mut e) = montar() else { return };
        let (plaza, t) = (e.plaza, e.n.ahora());
        let rival = e.ok("rival", Comando::CrearHeroe { cuenta: "rival".into(), campamento: 0, controlador: Controlador::Humano, nombre: None, clase: "espada_escudo_mediano".into(), aspecto: Default::default() });
        e.ok("rival", Comando::CrearFaccion { heroe: rival, nombre: "Otra".into(), sigilo: None });
        let otra = e.n.heroe(rival).unwrap().faccion.unwrap();
        let real = u64::try_from(e.n.estado().asentamientos[&plaza].forja.fondo).unwrap();
        e.n.estado.encargos.fondos.insert(plaza, 7_777);
        if conquista {
            e.n.conquistar_plaza(t, plaza, otra, 0, &[]);
        } else {
            e.n.trasladar(t, &politica::traslado::Plan { origen: 1, destino: otra, cambios: vec![] }, false);
        }
        assert_eq!(e.n.estado().asentamientos[&plaza].faccion, otra, "conquista {conquista}");
        assert_eq!(e.n.fondo_publicado(plaza), real, "conquista {conquista}");
    }
}

fn cumplio_el_capitulo_6(e: &Esc) -> bool {
    let r = &e.n.estado.reglas.economia.misiones;
    e.n.misiones_de(crate::misiones::Dueno::Heroe(e.ana)).is_some_and(|x| x.cumplidas.iter().any(|&i| r.misiones[i as usize].id == "C6"))
}

fn en_el_capitulo_6() -> Option<Esc> {
    let mut e = montar()?;
    let ana = e.ana;
    for capitulo in 1..=5 {
        e.ok("ana", Comando::SaltarCapitulo { heroe: ana, capitulo });
    }
    assert!(!cumplio_el_capitulo_6(&e));
    Some(e)
}

#[test]
fn escoltar_una_caravana_hasta_que_llega_cumple_gente() {
    let Some(mut e) = en_el_capitulo_6() else { return };
    let (plaza, ana) = (e.plaza, e.ana);
    let posicion = e.n.estado().asentamientos[&plaza].posicion;
    let mut k = comercio::caravana::Caravana::nueva(e.n.estado.siguiente_id, plaza as u32, posicion);
    e.n.estado.siguiente_id += 1;
    k.escolta.push(comercio::caravana::Escuadra { id: 1, heroe: ana, liderazgo: 1 });
    let id = k.id;
    e.n.estado.comercio.flota.push(k);
    let t = e.n.ahora();
    e.n.escolta_llega(t, id);
    assert!(cumplio_el_capitulo_6(&e));
}

#[test]
fn combatir_contra_otros_heroes_cumple_gente_y_contra_nadie_no() {
    let Some(mut e) = en_el_capitulo_6() else { return };
    let ana = e.ana;
    let gob = e.n.heroes().find(|h| h.cuenta == "gob").unwrap().heroe.id;
    let t = e.n.ahora();
    for (defensores, cumple) in [(vec![], false), (vec![gob], true)] {
        e.n.tras_batalla(t, &crate::nucleo::contratos::puerta::Desenlace { atacados: &[], atacantes: &[ana], defensores: &defensores, tropa_defensora: &[], gana_atacante: false, empate: false, jugada: false, nivel_bandidos: None });
        assert_eq!(cumplio_el_capitulo_6(&e), cumple);
    }
}

#[test]
fn los_planos_3_no_tienen_cupo_hasta_la_era_iii() {
    let Some(mut e) = montar() else { return };
    let plaza = e.plaza;
    let a = &mut e.n.estado.asentamientos.get_mut(&plaza).unwrap().economia;
    (a.nivel, a.medidor.nivel_actual) = (5, 5);
    let t = e.n.ahora();
    let desde = e.n.estado.reglas.economia.encargos.planos_3_desde_era;
    for orden in [desde - 1, desde] {
        e.n.estado.tecnologia.era = e.n.estado.reglas.economia.tecnologia.eras.iter().position(|x| x.orden == orden).unwrap() as u8;
        assert_eq!(e.n.cupo_restante(plaza, t)[3] > 0, orden == desde, "era {orden}");
    }
    assert_eq!(desde, 3);
}

#[test]
fn el_botin_del_primer_encargo_se_da_una_vez_al_dia() {
    let Some(mut e) = montar() else { return };
    let ana = e.ana;
    let botines = |e: &Esc| e.n.tr.eventos.iter().filter(|x| x.codigo == "heroe.botin" && x.valores.iter().any(|(k, v)| *k == "origen" && *v == crate::estado::Dato::Texto("encargo".into()))).count();
    let cumplir = |e: &mut Esc, t: Instante| {
        let id = e.aceptado(ObjetivoEncargo::Ataque { objetivo: ObjetivoAtaque::Asentamiento(900) });
        e.n.cumplir_encargo(t, id, ana);
    };
    let t = e.n.ahora();
    cumplir(&mut e, t);
    let primero = botines(&e);
    cumplir(&mut e, t);
    assert_eq!((primero, botines(&e)), (1, 1));
    let antes = botines(&e);
    cumplir(&mut e, t + 24 * HORA);
    assert_eq!(botines(&e), antes + 1);
}

#[test]
fn la_medalla_activa_solo_la_proyecta_el_heroe_propio() {
    let Some(mut e) = montar() else { return };
    let ana = e.ana;
    let de = |e: &Esc| {
        let h = crate::proyeccion::propios::heroe(&e.n, e.n.heroe(ana).unwrap());
        (h.medalla_experiencia_pct, h.medalla_queda_ms, h.medalla_vence_en_ms)
    };
    let ajena = |e: &Esc| {
        let h = crate::proyeccion::vista::heroe_publico(&e.n, ana, false);
        (h.medalla_experiencia_pct, h.medalla_queda_ms, h.medalla_vence_en_ms)
    };
    assert_eq!(de(&e), (None, None, None));
    let medalla = &mut e.n.estado.militar.heroes.get_mut(&ana).unwrap().medalla;
    *medalla = Some(crate::estado_militar::MedallaActiva { pct: 25, queda: HORA, desde: None });
    assert_eq!((de(&e), ajena(&e)), ((Some(25), Some(HORA), None), (None, None, None)));
    e.n.estado.militar.heroes.get_mut(&ana).unwrap().medalla.as_mut().unwrap().desde = Some(7);
    assert_eq!((de(&e), ajena(&e)), ((Some(25), None, Some(7 + HORA)), (None, None, None)));
}

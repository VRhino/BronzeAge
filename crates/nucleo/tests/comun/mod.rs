#![allow(dead_code)]

use asentamiento::pueblos::Cultivo;
use base::{Instante, Punto, Rng};
use contrato::v1::{AristaGrafo, GrafoNavegacion, NodoGrafo, Punto as PuntoPb};
use nucleo::{Ajustes, Arranque, Comando, Nucleo, Peticion, Reglas};
use rutas::Rutas;
use std::sync::Arc;

pub mod cerco;
pub mod mercenarios;
pub mod real;
pub mod sesion;

pub const ESP: i64 = 8_000;

pub fn c(x: i64, y: i64) -> Punto {
    Punto::new(x * ESP + ESP / 2, y * ESP + ESP / 2)
}

pub fn reticula(w: i64, h: i64) -> Arc<Rutas> {
    let mut g = GrafoNavegacion { espaciado_min: ESP as u32, ..Default::default() };
    for y in 0..h {
        for x in 0..w {
            let p = c(x, y);
            g.nodos.push(NodoGrafo { id: (y * w + x) as u32, posicion: Some(PuntoPb { x: p.x, y: p.y }) });
        }
    }
    for y in 0..h {
        for x in 0..w {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let (x2, y2) = (x + dx, y + dy);
                if !(0..w).contains(&x2) || !(0..h).contains(&y2) {
                    continue;
                }
                g.aristas.push(AristaGrafo {
                    a: (y * w + x) as u32,
                    b: (y2 * w + x2) as u32,
                    coste_milesimas: if dx != 0 && dy != 0 { 1414 } else { 1000 },
                    vado: false,
                });
            }
        }
    }
    Arc::new(Rutas::desde_grafo(&g))
}

pub fn arranque(rutas: Arc<Rutas>) -> Arranque {
    Arranque { reglas: reglas(), ajustes: Ajustes::default(), semilla: 42, inicio: 0, rutas, mundo_hash: "hash-de-prueba".into(), mundo: None }
}

pub fn nucleo(w: i64, h: i64) -> Nucleo {
    Nucleo::nuevo(arranque(reticula(w, h)))
}

pub fn marchar(actor: &str, id: &str, ejercito: u64, destino: Punto) -> Peticion {
    Peticion::nueva(actor, id, Comando::MarcharA { ejercito, destino })
}

pub struct Escenario {
    pub w: i64,
    pub h: i64,
    pub n: u64,
    pub semilla: u64,
}

impl Escenario {
    pub fn crear(&self, nucleo: &mut Nucleo) -> Vec<u64> {
        let mut rng = Rng::derivado(self.semilla, "crear");
        (0..self.n)
            .map(|i| {
                let p = c(rng.por_debajo(self.w as u64) as i64, rng.por_debajo(self.h as u64) as i64);
                let viveres = if i % 2 == 0 { 2 + rng.por_debajo(30) as i64 } else { 355 + rng.por_debajo(70) as i64 };
                nucleo
                    .crear_ejercito(0, &format!("c{}", i % 7), (i % 4) as u32, p, 2_000 + rng.por_debajo(4_000) as i64, viveres)
                    .expect("alta")
            })
            .collect()
    }

    pub fn ordenes(&self, nucleo: &mut Nucleo, ids: &[u64], desde: u64, hasta: u64, avanzar: &dyn Fn(&mut Nucleo, Instante)) {
        let mut rng = Rng::derivado(self.semilla, "ordenes");
        for _ in 0..desde * 4 {
            rng.siguiente();
        }
        for paso in desde..hasta {
            let t: Instante = paso as i64 * 3_000;
            avanzar(nucleo, t);
            let id = ids[rng.por_debajo(ids.len() as u64) as usize];
            let accion = rng.por_debajo(8);
            let destino = c(rng.por_debajo(self.w as u64) as i64, rng.por_debajo(self.h as u64) as i64);
            let lider = nucleo.estado().ejercitos[&id].columna.lider;
            let actor = nucleo.estado().militar.heroes[&lider].cuenta.clone();
            let comando = if accion == 0 { Comando::Estacionar { ejercito: id } } else { Comando::MarcharA { ejercito: id, destino } };
            nucleo.aplicar_en(t, Peticion::nueva(&actor, &format!("p{paso}"), comando));
        }
    }
}

pub fn sin_andamiaje() -> bool {
    std::env::var_os("BRONZEAGE_SIN_ANDAMIAJE").is_some()
}

pub fn logros_de_hechos(n: &Nucleo) -> Vec<(tecnologia::Contador, u64)> {
    use tecnologia::Contador::*;
    let flujo = |c: &tecnologia::Contador| matches!(c, ExtraidoCobre | ExtraidoHierro | ExtraidoPiedra | ExtraidoEstano | FabricadoEquipoBronce | FabricadoArmaduraBronce);
    tecnologia::Contador::TODOS.into_iter().filter(|c| !c.es_record() && !flujo(c)).map(|c| (c, n.tecnologia().contador(c))).filter(|&(_, x)| x > 0).collect()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Botin {
    pub heroe: u64,
    pub origen: String,
    pub mochila: Vec<(String, u32)>,
    pub almacen: Vec<(String, u32)>,
    pub perdido: Vec<(String, u32)>,
}

pub fn objetivos_de_batalla(b: &combate::ciclo::Batalla, ganador: combate::resolucion::Lado) -> Vec<(String, Option<combate::resolucion::Lado>)> {
    match &b.ticket.contexto {
        combate::ciclo::Contexto::Caravana { caravanas, .. } | combate::ciclo::Contexto::SaqueoCaravana { caravanas, .. } => caravanas.iter().flat_map(|k| (0..k.carros).map(move |i| (format!("car-{}:{i}", k.id), Some(ganador)))).collect(),
        _ => vec![("bandera".into(), Some(ganador))],
    }
}

pub fn objetivos_del_ticket(ticket: &contrato::v1::BattleTicket) -> Vec<String> {
    use contrato::v1::contexto_estrategico::Tipo;
    match ticket.contexto_estrategico.as_ref().and_then(|c| c.tipo.as_ref()) {
        Some(Tipo::Caravana(c)) => c.caravanas.iter().flat_map(|k| &k.carros).map(|x| x.carro_id.clone()).collect(),
        Some(Tipo::SaqueoCaravana(c)) => c.caravanas.iter().flat_map(|k| &k.carros).map(|x| x.carro_id.clone()).collect(),
        _ => vec!["bandera".to_string()],
    }
}

pub fn botines(n: &Nucleo) -> Vec<Botin> {
    use nucleo::Dato;
    let valor = |e: &nucleo::EventoNucleo, k: &str| e.valores.iter().find(|(c, _)| *c == k).map(|(_, d)| d.clone()).unwrap_or_else(|| panic!("heroe.botin sin «{k}»"));
    let lista = |e: &nucleo::EventoNucleo, k: &str| match valor(e, k) {
        Dato::Lista(l) => l
            .into_iter()
            .map(|d| match d {
                Dato::Lista(par) => match par.as_slice() {
                    [Dato::Texto(o), Dato::Numero(c)] => (o.clone(), *c as u32),
                    otro => panic!("{otro:?}"),
                },
                otro => panic!("{otro:?}"),
            })
            .collect(),
        otro => panic!("{otro:?}"),
    };
    let desde = (0..=n.version()).find(|&v| n.cambios_desde(v).is_some()).expect("el registro de cambios llega a la versión de ahora");
    assert!(n.version() - desde < nucleo::Ajustes::default().retencion_cambios as u64, "el registro de cambios ya recortó versiones: se contaría de menos");
    n.cambios_desde(desde)
        .unwrap()
        .flat_map(|c| c.eventos.iter())
        .filter(|e| e.codigo == "heroe.botin")
        .map(|e| Botin {
            heroe: e.dato("heroe").unwrap() as u64,
            origen: match valor(e, "origen") {
                Dato::Texto(o) => o,
                otro => panic!("{otro:?}"),
            },
            mochila: lista(e, "mochila"),
            almacen: lista(e, "almacen"),
            perdido: lista(e, "perdido"),
        })
        .collect()
}

pub fn con_liderazgo_de_tope(mut r: Reglas) -> Reglas {
    let l = &mut Arc::make_mut(&mut r.economia.militar).liderazgo;
    l.base = l.tope;
    r
}

pub fn sin_aparicion(mut r: Reglas) -> Reglas {
    let a = &mut Arc::make_mut(&mut r.economia.contratos).aparicion;
    (a.minimo, a.por_humano) = (0, 0);
    r
}

pub fn reglas() -> Reglas {
    Reglas { viveres_bajos_pct: 1, ..Reglas::default() }
}

pub fn mandaba(n: &Nucleo, actor: &str, c: &Comando) -> bool {
    if actor == "admin" || !c.autoriza().es_de_plaza() || sin_andamiaje() {
        return false;
    }
    if let Comando::RepararAvanzada { avanzada, .. } = c {
        if n.avanzada(*avanzada).is_some_and(|(madre, _)| madre.is_none()) {
            return n.heroes().any(|h| h.cuenta == actor && h.faccion.is_some());
        }
    }
    let plaza = |id: u64| n.estado().asentamientos.get(&id).map(|a| a.faccion);
    let origen = |caravana: u64| n.caravana(caravana).and_then(|x| plaza(u64::from(x.origen)));
    let faccion = match c {
        Comando::AnadirEdificio { asentamiento, .. }
        | Comando::QuitarDeCola { asentamiento, .. }
        | Comando::MoverEnCola { asentamiento, .. }
        | Comando::MejorarEdificio { asentamiento, .. }
        | Comando::AlternarAutoConstruccion { asentamiento, .. }
        | Comando::AlternarReceta { asentamiento, .. }
        | Comando::CalibrarReserva { asentamiento, .. }
        | Comando::SolicitarAscenso { asentamiento }
        | Comando::ActivarPolitica { asentamiento, .. }
        | Comando::ComprometerRecinto { asentamiento, .. }
        | Comando::MejorarRecinto { asentamiento, .. }
        | Comando::AbandonarRecinto { asentamiento, .. }
        | Comando::ColocarOrdenMercado { asentamiento, .. }
        | Comando::CrearCaravana { asentamiento }
        | Comando::MarcarPueblo { asentamiento, .. }
        | Comando::MarcarAldea { asentamiento, .. }
        | Comando::ComprarCabezas { asentamiento, .. }
        | Comando::ColocarAvanzada { asentamiento, .. }
        | Comando::FijarPuerta { asentamiento, .. }
        | Comando::VetarJugador { asentamiento, .. }
        | Comando::AsignarCargoLocal { asentamiento, .. }
        | Comando::AlternarReabastecerAliados { asentamiento, .. } => plaza(*asentamiento),
        Comando::ProponerTrueque { a, .. } => plaza(*a),
        Comando::AceptarTrueque { acuerdo } | Comando::RechazarTrueque { acuerdo } => n.estado().comercio.acuerdos.iter().find(|x| x.id == *acuerdo).and_then(|x| plaza(u64::from(x.b))),
        Comando::RetirarTrueque { acuerdo } => n.estado().comercio.acuerdos.iter().find(|x| x.id == *acuerdo).and_then(|x| plaza(u64::from(x.a))),
        Comando::CancelarOrdenMercado { orden } => n.estado().comercio.libro.buscar(*orden).and_then(|o| plaza(u64::from(o.asentamiento))),
        Comando::AnadirCarro { caravana, .. }
        | Comando::AnadirAnimal { caravana, .. }
        | Comando::ReservarCaravana { caravana, .. }
        | Comando::PrepararCaravana { caravana, .. }
        | Comando::CancelarCaravana { caravana }
        | Comando::MoverCargaAparcada { caravana, .. }
        | Comando::EnviarCaravanaAlOrigen { caravana } => origen(*caravana),
        Comando::MoverCarro { de, .. } => origen(*de),
        Comando::DestruirPueblo { pueblo } | Comando::ReponerCarro { pueblo } | Comando::MejorarAldea { pueblo } => n.pueblo(*pueblo).and_then(|(m, _)| plaza(m)),
        Comando::MejorarAvanzada { avanzada, .. }
        | Comando::RepararAvanzada { avanzada, .. }
        | Comando::DestruirAvanzada { avanzada, .. }
        | Comando::CancelarObraDeAvanzada { avanzada, .. }
        | Comando::ElegirTropaDeAvanzada { avanzada, .. } => n.avanzada(*avanzada).and_then(|(m, _)| m).and_then(plaza),
        _ => None,
    };
    faccion.is_some_and(|f| n.heroes().any(|h| h.cuenta == actor && h.faccion == Some(f)))
}

pub fn gobierna(n: &mut Nucleo, plaza: u64, heroe: u64) {
    use asentamiento::Cargo::*;
    for (i, cargo) in [Gobernador, Tesorero, MaestroObras].into_iter().enumerate() {
        let p = Peticion::nueva("admin", &format!("cargo-{plaza}-{heroe}-{i}"), Comando::AsignarCargoLocal { heroe, asentamiento: plaza, cargo, designado: heroe }).de_admin();
        let t = n.ahora();
        let r = n.aplicar_en(t, p);
        assert!(r.aceptada() || r.resultado == nucleo::Resultado::SinCambios, "{cargo:?} para {heroe} en as-{plaza}: {r:?}");
    }
}

pub fn acceso(asentamiento: u64, aliados: bool, neutrales: bool, enemigos: bool) -> Comando {
    use politica::Grupo;
    let cerradas = [(Grupo::Aliados, aliados), (Grupo::Neutrales, neutrales), (Grupo::Enemigos, enemigos)].into_iter().filter(|(_, abierta)| !abierta).map(|(g, _)| g);
    Comando::FijarPuerta { heroe: 0, asentamiento, cerrada_a: politica::Grupos::de(cerradas) }
}

pub fn coloca_avanzadas(n: &mut Nucleo, plaza: u64, heroe: u64) {
    for (i, c) in [
        Comando::FijarResidencia { heroe, residencia: Some(militar::heroe::Residencia::Asentamiento(plaza as u32)) },
        Comando::AsignarCargoLocal { heroe, asentamiento: plaza, cargo: asentamiento::Cargo::MaestroObras, designado: heroe },
    ]
    .into_iter()
    .enumerate()
    {
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("maestro-{plaza}-{heroe}-{i}"), c).de_admin());
        assert!(r.aceptada() || r.resultado == nucleo::Resultado::SinCambios, "{r:?}");
    }
}

pub fn sin_gobernador_dentro(n: &Nucleo, plaza: u64) -> bool {
    n.estado().asentamientos[&plaza].cargos.titular(asentamiento::Cargo::Gobernador).is_none_or(|g| n.heroe(g).is_none_or(|h| h.heroe.presencia.ubicacion != militar::presencia::Ubicacion::Asentamiento(plaza as u32)))
}

pub fn gobernador_de_oficio(n: &mut Nucleo, cuenta: &str, plaza: u64) -> u64 {
    let (faccion, puerta) = { let a = &n.estado().asentamientos[&plaza]; (a.faccion, a.posicion) };
    let t = n.ahora();
    let col = n.crear_ejercito(t, cuenta, faccion, puerta, 500, 100_000).unwrap();
    let heroe = n.ejercito(col).unwrap().columna.lider;
    for (i, c) in [
        Comando::FijarResidencia { heroe, residencia: Some(militar::heroe::Residencia::Asentamiento(plaza as u32)) },
        Comando::Guarnecer { asentamiento: plaza, heroe },
    ]
    .into_iter()
    .enumerate()
    {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("oficio-{plaza}-{heroe}-{i}"), c).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    gobierna(n, plaza, heroe);
    heroe
}

pub fn como_dueno(p: Peticion) -> Peticion {
    if p.comando.autoriza().es_de_plaza() && !sin_andamiaje() {
        p.de_admin()
    } else {
        p
    }
}

pub fn levantar_cantera(n: &mut Nucleo, cuenta: &str, plaza: u64) -> Option<u64> {
    let faccion = n.estado().asentamientos[&plaza].faccion;
    let nodo = n.candidatos_de_pueblo(plaza).into_iter().find(|c| c.1 == asentamiento::catalogo::Tipo::Cantera)?.0;
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-{plaza}-{nodo}"), Comando::MarcarPueblo { asentamiento: plaza, nodo }).de_admin());
    assert!(r.aceptada(), "el nodo del panel se acepta: {r:?}");
    let pueblo = r.creadas[0];
    let sitio = n.posicion_de_pueblo(pueblo).expect("el pueblo recién marcado tiene sitio");
    let col = n.crear_ejercito(t, cuenta, faccion, sitio, 500, 100_000).expect("la columna de materiales nace en el sitio del pueblo");
    for (recurso, cantidad) in n.pueblo(pueblo)?.1.falta() {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-sum-{pueblo}-{recurso:?}"), Comando::DarSuministro { ejercito: col, recurso, cantidad }).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("cantera-ent-{pueblo}"), Comando::EntregarMateriales { ejercito: col, pueblo }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    Some(pueblo)
}

pub fn levantar_aldea(n: &mut Nucleo, cuenta: &str, plaza: u64) -> Option<u64> {
    levantar_aldea_de(n, cuenta, plaza, Cultivo::Trigo)
}

pub fn levantar_aldea_de(n: &mut Nucleo, cuenta: &str, plaza: u64, cultivo: Cultivo) -> Option<u64> {
    let faccion = n.estado().asentamientos[&plaza].faccion;
    let punto = n.sitio_de_aldea(plaza, cultivo)?;
    let t = n.ahora();
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-{plaza}-{}-{}-{}", cultivo.nombre(), punto.x, punto.y), Comando::MarcarAldea { asentamiento: plaza, punto, cultivo }).de_admin());
    assert!(r.aceptada(), "el sitio del panel se acepta: {r:?}");
    let pueblo = r.creadas[0];
    let sitio = n.posicion_de_pueblo(pueblo).expect("el pueblo recién marcado tiene sitio");
    let col = n.crear_ejercito(t, cuenta, faccion, sitio, 500, 100_000).expect("la columna de materiales nace en el sitio del pueblo");
    for (recurso, cantidad) in n.pueblo(pueblo)?.1.falta() {
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-sum-{pueblo}-{recurso:?}"), Comando::DarSuministro { ejercito: col, recurso, cantidad }).de_admin());
        assert!(r.aceptada(), "{r:?}");
    }
    let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("aldea-ent-{pueblo}"), Comando::EntregarMateriales { ejercito: col, pueblo }).de_admin());
    assert!(r.aceptada(), "{r:?}");
    Some(pueblo)
}

#[allow(dead_code)]
pub fn fundador_sale(n: &mut Nucleo, plaza: u64) {
    let dentro = militar::presencia::Ubicacion::Asentamiento(plaza as u32);
    let ultimo = n.campamentos_para_elegir().iter().map(|c| c.0).max().expect("hay campamentos");
    let presentes: Vec<u64> = n.estado().militar.residentes_de(plaza).map(|h| h.heroe.id).filter(|&h| n.heroe(h).is_some_and(|x| x.heroe.presencia.ubicacion == dentro)).collect();
    for heroe in presentes {
        let t = n.ahora();
        let r = n.aplicar_en(t, Peticion::nueva("admin", &format!("fundador-sale-{plaza}-{heroe}"), Comando::ColocarHeroe { heroe, ubicacion: militar::presencia::Ubicacion::Mercenarios(ultimo) }).de_admin());
        assert!(r.aceptada(), "el fundador {heroe} sale de as-{plaza}: {r:?}");
    }
}

pub fn tramo_libre(n: &Nucleo, plan: &base::Plan) -> Option<(Instante, Instante)> {
    let radio = n.estado().reglas.economia.combate.bandidos.radio_ataque_caravana + 1_000;
    let campamentos: Vec<Punto> = n.campamentos_de_bandidos().filter(|b| !matches!(b.origen, nucleo::OrigenBandidos::Fundacional(_) | nucleo::OrigenBandidos::Descontento(_))).map(|b| b.posicion).collect();
    let (desde, hasta) = (plan.inicio()?, plan.fin()?);
    let acosado = |t: Instante| plan.posicion_en(t).is_some_and(|p| campamentos.iter().any(|b| b.dist(p) <= radio));
    let fuera = |t: Instante| plan.posicion_en(t).is_some_and(|p| n.estado().asentamientos.values().all(|a| a.posicion.dist(p) > a.radio));
    let inicio = (desde..=hasta).step_by(10_000).find(|&t| fuera(t))?;
    if (desde..inicio).step_by(10_000).any(acosado) {
        return None;
    }
    let fin = (inicio..=hasta).step_by(10_000).find(|&t| acosado(t) || !fuera(t)).unwrap_or(hasta) - 10_000;
    (inicio < fin).then_some((inicio, fin))
}

pub fn tramo_libre_de_la_caravana(n: &Nucleo, caravana: u64) -> Option<(Instante, Instante)> {
    tramo_libre(n, n.caravana(caravana)?.plan.as_ref()?)
}


pub fn sin_bandidos_que_aparecen(mut r: Reglas) -> Reglas {
    let b = &mut Arc::make_mut(&mut r.economia.combate).bandidos;
    (b.por_plaza, b.anillo_minimo, b.anillo_maximo) = (0, 0, 0);
    Arc::make_mut(&mut r.economia.datos).orden.fundacionales_cantidad = 0;
    r
}

